//! `--pilot-story[=SECS]`: the human-like pilot plays the main quests as a new player would, from
//! what is on screen: it reads each dialogue line before it goes on, walks to whoever or whatever
//! the quest tracker names, does the tutorial, fights what is in the way, takes Odile's candle
//! quest when it meets her, wears better gear and spends its points in the character menu (real
//! keys), rests when a quest wants more foes than still stand. A test tool for how the first hour
//! feels (docs/FIRST_HOUR.md); smoke stage `first-minutes`.
//!
//! - `--pilot-until=<quest>`: over once that quest is done (else after SECS of game time).
//! - `--story-side=a,b`: side quests it takes when offered (default `candle_ends`).
//! - `--story-gift=bow`: takes that kind off Wick's rack when he offers (else: "Let me think").
//! - `--story-shots=DIR`: a picture every 10 s.
//!
//! Logs `[story] ...`, `[notice] ...` (`nodes/notices.rs`) and `[story-ui] ...` (the layout check,
//! once a second in play).

use std::collections::BTreeSet;

use godot::prelude::*;

use super::menus::Tab;
use super::{Game, Session};
use crate::logic::items::{DefId, ItemKind};
use crate::logic::math::V2;
use crate::logic::pilot::nav::Nav;
use crate::logic::pilot::{Fight, Keys, Order, View};
use crate::logic::quests::data::{Action, DiscoverWhat, ObjKind, OpenScreen};
use crate::logic::quests::quests;
use crate::logic::skills::data::class_key;
use crate::logic::zone::{ObjKind as ZObj, Side, Station, TILE};
use crate::nodes::monkey::MonkeyInput;
use crate::nodes::{notices, ui_check};

/// Reading speed (seconds per character), about 200 words a minute.
const READ_PER_CHAR: f32 = 0.05;
/// Gives up on a goal after this long without any progress.
const STUCK_SECS: f32 = 300.0;

/// What the story wants of the pilot this frame.
pub(super) enum Act {
    /// Exactly these keys.
    Keys(Keys),
    /// Go somewhere, fighting what comes near.
    Order(Order),
    /// Nothing of its own (a boss fight: the pilot's own orders).
    Fight,
}

pub(super) struct Story {
    secs: f32,
    until: Option<String>,
    side: Vec<String>,
    /// The training weapon it wants of Wick; seconds since the last key at his rack.
    gift: Option<DefId>,
    rack_t: f32,
    shots: Option<String>,
    shot_every: f64,
    t: f32,
    /// The goal being worked on, and for how long.
    goal: String,
    goal_t: f32,
    /// What has been said so far (quests finished, for the log).
    done: BTreeSet<String>,
    read: (String, f32),
    /// Tutorial moves: a little clock.
    move_t: f32,
    /// Walking the last steps into an exit: seconds stuck, x last frame, jump left.
    exit: (f32, f32, f32),
    /// The character menu: seconds open, last step, wanted.
    menu_t: f32,
    menu_did: f32,
    menu_seen_skills: bool,
    last_menu: f32,
    /// An action tapped by hand, to be released.
    tapped: Option<&'static str>,
    ui_t: f32,
    ui_seen: BTreeSet<String>,
    ui_last: BTreeSet<String>,
    /// Quests wanted a rest: on the way to a rest point.
    resting: bool,
    /// Where to stand under an exit overhead (zone, exit), and the planner that found it.
    perch: Option<((String, char), V2)>,
    nav: Option<(String, Nav)>,
    /// Points left after the last look into the menu (some can't be spent yet).
    kept: u32,
    /// Seconds stood still on the way somewhere.
    halt: f32,
    /// Seconds spent under an exit overhead of this zone.
    climb: (String, f32),
    last_zone: String,
    over: bool,
}

fn arg(prefix: &str) -> Option<String> {
    godot::classes::Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .find_map(|a| a.to_string().strip_prefix(prefix).map(str::to_owned))
}

fn go(to: V2, tol: f32, tap: Option<u32>) -> Order {
    Order {
        go: Some((to, tol)),
        fight: Fight::Around(130.0),
        tap_up: tap,
        ..Default::default()
    }
}

/// A key held for the first half of every `period` seconds.
fn pulse(t: f32, period: f32) -> bool {
    t % period < period * 0.5
}

impl Story {
    pub fn from_args() -> Option<Self> {
        let v = arg("--pilot-story")?;
        let gift = arg("--story-gift=").and_then(|v| {
            let mut rack = crate::logic::gift::rack().into_iter();
            let found = rack.find(|d| d.weapon_class().is_some_and(|c| class_key(c) == v));
            if found.is_none() {
                godot_error!("[story] no `{v}` on the rack");
            }
            found.map(|d| d.id)
        });
        let side = arg("--story-side=").unwrap_or_else(|| "candle_ends".into());
        Some(Self {
            secs: v.trim_start_matches('=').parse().unwrap_or(600.0),
            until: arg("--pilot-until="),
            side: side.split(',').map(str::to_owned).collect(),
            gift,
            rack_t: 0.0,
            shots: arg("--story-shots="),
            shot_every: 0.0,
            t: 0.0,
            goal: String::new(),
            goal_t: 0.0,
            done: BTreeSet::new(),
            read: (String::new(), 0.0),
            move_t: 0.0,
            exit: (0.0, 0.0, 0.0),
            menu_t: 0.0,
            menu_did: 0.0,
            menu_seen_skills: false,
            last_menu: -60.0,
            tapped: None,
            ui_t: 0.0,
            ui_seen: BTreeSet::new(),
            ui_last: BTreeSet::new(),
            resting: false,
            perch: None,
            nav: None,
            kept: 0,
            halt: 0.0,
            climb: (String::new(), 0.0),
            last_zone: String::new(),
            over: false,
        })
    }

    fn tap(&mut self, action: &'static str) {
        if self.tapped.is_none() {
            MonkeyInput::send(action, true);
            self.tapped = Some(action);
        }
    }

    fn release(&mut self) {
        if let Some(a) = self.tapped.take() {
            MonkeyInput::send(a, false);
        }
    }
}

impl Game {
    /// One tick of the story in play (dialogues included; menus: [`Self::story_menu_tick`]).
    pub(super) fn story_step(
        &mut self,
        s: &mut Session,
        st: &mut Story,
        view: &View,
        deaths: u32,
        dt: f32,
    ) -> Act {
        st.release();
        st.t += dt;
        st.goal_t += dt;
        st.move_t += dt;
        self.story_watch(s, st, deaths, dt);
        if st.over {
            return Act::Keys(Keys::default());
        }
        if !view.alive {
            return Act::Keys(Keys::default());
        }
        if let Some(a) = self.story_dialogue(s, st, dt) {
            return a;
        }
        let boss_near = view.foes.iter().any(|f| f.boss && f.aggro);
        if boss_near {
            return Act::Fight;
        }
        // A look into the menu when there is something to do there and nobody about.
        let foe_near = view
            .foes
            .iter()
            .any(|f| f.aggro || (f.center - view.feet).length() < 200.0);
        if !foe_near
            && view.on_floor
            && !s.quests.dialogue_open()
            && Self::list_menu_state(s).is_none()
            && self.quests_started()
            && st.t - st.last_menu > 45.0
            && (self.character.skills.unspent_total() > st.kept
                || self.story_better_gear().is_some())
        {
            st.last_menu = st.t;
            st.tap("inventory");
            return Act::Keys(Keys::default());
        }
        let act = self.story_goal(s, st, view, dt);
        // Come to a halt with one foot over an edge, the planner knows no way on: a step back
        // onto the ledge, as anyone would.
        let going = matches!(&act, Act::Order(o) if o.go.is_some_and(|(p, _)| {
            (p - view.feet).length() > 24.0
        }));
        let halted = going && view.on_floor && view.vel.length() < 4.0 && !foe_near;
        let stepping = st.halt > 1.0 && st.halt < 1.2;
        st.halt = if halted || stepping {
            st.halt + dt
        } else {
            0.0
        };
        if st.halt > 1.0 {
            let z = s.zone.zone();
            let (x, y) = (view.feet.x / TILE, (view.feet.y / TILE).round() as i32);
            let right = !z.standable(x.floor() as i32, y) && z.standable(x.floor() as i32 + 1, y);
            let left = !right && (st.t as i32 % 2 == 0 || z.standable(x.floor() as i32 - 1, y));
            return Act::Keys(Keys {
                left,
                right: !left,
                ..Default::default()
            });
        }
        act
    }

    /// The tutorial has got to the Skills page (before it, a player doesn't know of the menu).
    fn quests_started(&self) -> bool {
        self.character.quests.is_done("moss_and_teeth")
    }

    /// Bag index of a piece better than what is worn in its slot (same weapon class only).
    fn story_better_gear(&self) -> Option<usize> {
        self.character.bag.iter().find_map(|(i, it)| {
            let d = it.def()?;
            if let ItemKind::Relic(_) = d.kind {
                return (self.character.kit.relics.len() < self.character.relic_slots())
                    .then_some(i);
            }
            let slot = self.character.can_equip(it).ok()?;
            let worn = self.character.equipment.get(&slot);
            let same = d.weapon_class().is_none()
                || d.weapon_class() == worn.and_then(|w| w.def()?.weapon_class());
            (same && it.power() > worn.map_or(0, |w| w.power())).then_some(i)
        })
    }

    /// Reads a dialogue at a person's pace, then goes on; takes the quests it wants.
    fn story_dialogue(&mut self, s: &Session, st: &mut Story, dt: f32) -> Option<Act> {
        let want: Vec<String> = st
            .side
            .iter()
            .filter(|q| !self.character.quests.is_active(q) && !self.character.quests.is_done(q))
            .cloned()
            .collect();
        let talk = s.quests.dialogue_view(&want)?;
        let (text, sel, n) = (talk.text, talk.sel, talk.choices);
        if st.read.0 != text {
            st.read = (text.clone(), 0.0);
        }
        st.read.1 += dt;
        let mut k = Keys::default();
        if s.quests.dialogue_typing()
            || st.read.1 < 0.6 + READ_PER_CHAR * text.chars().count() as f32
            || st.read.1 % 0.3 > 0.1
        {
            return Some(Act::Keys(k));
        }
        // The offer, else the first choice (a station's keeper: it opens the station).
        // Wick's rack only for the weapon it came for.
        let pick = match (talk.offer, talk.rack) {
            (Some(i), _) => i,
            (None, Some(i)) if self.story_gift(st).is_some() => i,
            (None, Some(0)) => 1.min(n.saturating_sub(1)),
            _ => 0,
        };
        if n > 0 && sel != pick {
            k.down = sel < pick;
            k.up = sel > pick;
        } else {
            k.jump = true;
        }
        Some(Act::Keys(k))
    }

    /// The training weapon it still wants of Wick.
    fn story_gift(&self, st: &Story) -> Option<DefId> {
        st.gift
            .filter(|_| self.character.quests.training_weapon.is_none())
    }

    pub(super) fn story_wants_rack(&self) -> bool {
        let story = self.pilot.as_ref().and_then(|p| p.story.as_ref());
        story.is_some_and(|st| self.story_gift(st).is_some())
    }

    /// At Wick's rack: looks it over, walks down the list, takes the one it came for.
    fn story_rack(&self, st: &mut Story, want: DefId, at: Option<DefId>, chosen: bool) {
        if st.rack_t == 0.0 {
            // (Reads for a while first.)
            st.rack_t = -3.0;
        }
        st.rack_t += 1.0 / 60.0;
        if st.rack_t < 0.35 {
            return;
        }
        st.rack_t = 0.01;
        self.story_ui(st, "rack");
        st.tap(if chosen || at == Some(want) {
            "ui_accept"
        } else {
            "ui_down"
        });
    }

    /// The next thing the tracker asks for.
    fn story_goal(&mut self, s: &mut Session, st: &mut Story, view: &View, _dt: f32) -> Act {
        let cat = quests();
        let q = &self.character.quests;
        // A side quest once taken, else the main one.
        let here = s.zone.zone_id.clone();
        let next = {
            let open = |id: &str| {
                let def = cat.quest(id)?;
                let p = q.active.get(id)?;
                let ready = q.ready(cat, id);
                let step = &def.steps[p.step];
                step.objectives
                    .iter()
                    .enumerate()
                    .filter(|(i, o)| !o.optional && p.counts[*i] < o.count)
                    .find(|(_, o)| !o.is_talk() || ready)
                    .map(|(_, o)| (id.to_owned(), p.step, o.clone()))
            };
            let main = q
                .active
                .keys()
                .find(|k| cat.quest(k).is_some_and(|d| d.is_main()))
                .and_then(|k| open(k));
            let side = st.side.iter().find_map(|k| open(k));
            // (The tutorial first; the side quest lies on the main one's way.)
            match (side, main) {
                (Some(a), Some(m)) if cat.quest(&m.0).is_some_and(|d| d.onboarding) => {
                    if a.0 == "candle_ends" && here == "mossgate_walk" {
                        Some(a)
                    } else {
                        Some(m)
                    }
                }
                (Some(a), _) => Some(a),
                (None, m) => m,
            }
        };
        let Some((id, step, o)) = next else {
            self.story_over(s, st, "nothing left to do");
            return Act::Keys(Keys::default());
        };
        let what = format!("{id} #{step} {}", o.text);
        if what != st.goal {
            godot_print!("[story] {:.0} goal: {what}", notices::clock());
            st.goal = what;
            st.goal_t = 0.0;
            st.resting = false;
        } else if st.goal_t > STUCK_SECS {
            godot_print!("[story] STUCK on {} at {:?} in {here}", st.goal, view.feet);
            self.story_over(s, st, "stuck");
            return Act::Keys(Keys::default());
        }
        let feet = view.feet;
        match &o.kind {
            ObjKind::Talk { npc, .. } | ObjKind::Deliver { npc, .. } => {
                self.story_to_npc(s, st, view, npc)
            }
            ObjKind::Enter { zone } | ObjKind::Race { zone, .. } => {
                self.story_travel(s, st, view, zone)
            }
            ObjKind::Reach { zone, x, y, .. } => {
                if *zone != here {
                    return self.story_travel(s, st, view, zone);
                }
                let mut y = *y;
                while y + 1 < s.zone.zone().height && !s.zone.zone().standable(*x, y + 1) {
                    y += 1;
                }
                Act::Order(go(
                    V2::new((*x as f32 + 0.5) * TILE, (y + 1) as f32 * TILE),
                    8.0,
                    None,
                ))
            }
            ObjKind::Discover {
                what: DiscoverWhat::Waypoint,
                id: Some(z),
            } => {
                if *z != here {
                    return self.story_travel(s, st, view, z);
                }
                match s.zone.zone().waypoint() {
                    Some(w) => Act::Order(go(w.feet(), 6.0, None)),
                    None => Act::Fight,
                }
            }
            ObjKind::Kill {
                kind, boss, zone, ..
            } => {
                if *boss {
                    return self.story_travel(s, st, view, "shardcrown_arena");
                }
                let kind = kind.as_deref();
                let there = zone
                    .clone()
                    .or_else(|| self.story_home_of(s, kind))
                    .unwrap_or_else(|| here.clone());
                if here != there && !st.resting {
                    return self.story_travel(s, st, view, &there);
                }
                let shut = s.zone.props.as_ref().map(|p| p.closed_gate_cells());
                let open = s.zone.zone().open_from(feet, &shut.unwrap_or_default());
                let mut ids: Vec<(f32, u32)> = s
                    .enemies
                    .iter()
                    .filter(|(_, e)| {
                        let e = e.bind();
                        super::combat::bot_fights(&e, false)
                            && !e.brain().summon_only
                            && open.contains(&(
                                (e.center().x / TILE).floor() as i32,
                                (e.center().y / TILE).floor() as i32,
                            ))
                            && kind.is_none_or(|k| e.kind_key() == k)
                    })
                    .map(|(id, e)| ((e.bind().feet() - feet).length(), id.0))
                    .collect();
                ids.sort_by(|a, b| a.0.total_cmp(&b.0));
                if ids.is_empty() {
                    st.resting = true;
                    return self.story_rest(s, st, view);
                }
                st.resting = false;
                Act::Order(Order {
                    fight: Fight::Near(feet, 10_000.0),
                    ..Default::default()
                })
            }
            ObjKind::Break => {
                let done = |i: &str| s.zone.props.as_ref().is_some_and(|p| p.is_done(i));
                let mut counts = std::collections::BTreeMap::new();
                let z = s.zone.zone();
                let at = z
                    .objects
                    .iter()
                    .filter_map(|b| {
                        let k = match b.kind {
                            ZObj::Pot => "pot",
                            ZObj::Crate => "crate",
                            _ => return None,
                        };
                        let n = counts.entry(k).or_insert(0);
                        let id = format!("{}/{k}{n}", z.id);
                        *n += 1;
                        (!done(&id)).then(|| b.feet())
                    })
                    .min_by(|a, b| (*a - feet).length().total_cmp(&(*b - feet).length()));
                let Some(at) = at else { return Act::Fight };
                let dx = at.x - feet.x;
                if dx.abs() < 24.0 && (at.y - feet.y).abs() < 12.0 {
                    return Act::Keys(Keys {
                        left: dx < -14.0,
                        right: dx > 14.0,
                        attack: pulse(st.move_t, 0.5),
                        ..Default::default()
                    });
                }
                Act::Order(go(at, 18.0, None))
            }
            ObjKind::Action { action } => match action {
                Action::Move => Act::Keys(Keys {
                    left: st.move_t % 1.6 < 0.8,
                    right: st.move_t % 1.6 >= 0.8,
                    ..Default::default()
                }),
                Action::Jump => Act::Keys(Keys {
                    jump: pulse(st.move_t, 1.2),
                    ..Default::default()
                }),
                Action::Dash => Act::Keys(Keys {
                    right: true,
                    dash: pulse(st.move_t, 1.0),
                    ..Default::default()
                }),
                Action::Slash => Act::Keys(Keys {
                    attack: st.move_t % 0.7 < 0.1,
                    ..Default::default()
                }),
                Action::SkillsMenu => {
                    if st.move_t > 1.0 {
                        st.move_t = 0.0;
                        st.last_menu = st.t;
                        st.tap("inventory");
                    }
                    Act::Keys(Keys::default())
                }
                Action::Rest => self.story_rest(s, st, view),
                _ => Act::Fight,
            },
            other => {
                godot_print!("[story] can't play {other:?}");
                self.story_over(s, st, "a goal it can't play");
                Act::Keys(Keys::default())
            }
        }
    }

    /// The nearest zone (by exits) where foes of `kind` live.
    fn story_home_of(&self, s: &Session, kind: Option<&str>) -> Option<String> {
        let kind = kind?;
        let w = &s.zone.world;
        let has = |z: &str| {
            w.zone(z).is_some_and(|z| {
                z.objects
                    .iter()
                    .any(|o| matches!(&o.kind, ZObj::Enemy(e) if e.kind == kind && !e.summon))
            })
        };
        let from = if has(&s.zone.zone_id) {
            return Some(s.zone.zone_id.clone());
        } else {
            s.zone.zone_id.clone()
        };
        // Breadth first, by hand: `exit_towards` gives the way, not the goal.
        let mut seen = BTreeSet::from([from.clone()]);
        let mut todo = std::collections::VecDeque::from([from]);
        while let Some(z) = todo.pop_front() {
            if has(&z) {
                return Some(z);
            }
            for e in &w.zone(&z)?.exits {
                if seen.insert(e.target_zone.clone()) {
                    todo.push_back(e.target_zone.clone());
                }
            }
        }
        None
    }

    fn story_to_npc(&mut self, s: &mut Session, st: &mut Story, view: &View, npc: &str) -> Act {
        let cat = quests();
        let Some(def) = cat.npc(npc) else {
            return Act::Fight;
        };
        let here = s.zone.zone_id.clone();
        if let Some(screen) = def.station {
            let start = s.zone.world.start.clone();
            if here != start {
                return self.story_travel(s, st, view, &start);
            }
            let at = s
                .zone
                .zone()
                .objects
                .iter()
                .find(|o| {
                    matches!(
                        (&o.kind, screen),
                        (ZObj::Merchant, OpenScreen::Shop)
                            | (ZObj::Station(Station::Forge), OpenScreen::Forge)
                            | (ZObj::Station(Station::Stash), OpenScreen::Stash)
                            | (ZObj::Station(Station::Board), OpenScreen::Board)
                    )
                })
                .map(|o| o.feet());
            return match at {
                Some(at) => Act::Order(go(at, 8.0, Some(screen as u32 + 10))),
                None => Act::Fight,
            };
        }
        if let Some(at) = s.quests_npc_here(npc) {
            return Act::Order(go(
                at + V2::new(if view.feet.x > at.x { 12.0 } else { -12.0 }, 0.0),
                8.0,
                Some(npc.len() as u32 + 100),
            ));
        }
        let zone = s
            .zone
            .world
            .zones
            .values()
            .filter(|z| {
                z.objects
                    .iter()
                    .any(|o| matches!(&o.kind, ZObj::Npc(id) if id == npc))
            })
            .map(|z| z.id.clone())
            .collect::<Vec<_>>()
            .into_iter()
            .find(|z| {
                def.appear
                    .get(z)
                    .is_none_or(|c| self.quests_check_cond(s, c))
            });
        match zone {
            Some(z) => self.story_travel(s, st, view, &z),
            None => Act::Fight,
        }
    }

    /// To the nearest rest point, and Rest there.
    fn story_rest(&mut self, s: &mut Session, st: &mut Story, view: &View) -> Act {
        let rest = {
            let z = s.zone.zone();
            let mut all: Vec<V2> = z
                .objects
                .iter()
                .filter(|o| matches!(o.kind, ZObj::Shrine | ZObj::Waypoint))
                .map(|o| o.feet())
                .collect();
            all.sort_by(|a, b| {
                (*a - view.feet)
                    .length()
                    .total_cmp(&(*b - view.feet).length())
            });
            all.first().copied()
        };
        if s.zone.resting.is_some() {
            return Act::Keys(Keys::default());
        }
        match rest {
            Some(at) => {
                let mut o = go(at, 6.0, Some(1));
                o.menu = Some("Rest");
                Act::Order(o)
            }
            None => {
                let goal = {
                    let w = &s.zone.world;
                    w.exit_towards(&s.zone.zone_id, |z| {
                        w.zone(z).is_some_and(|z| {
                            z.objects
                                .iter()
                                .any(|o| matches!(o.kind, ZObj::Shrine | ZObj::Waypoint))
                        })
                    })
                    .map(|e| e.target_zone.clone())
                };
                match goal {
                    Some(z) => self.story_travel(s, st, view, &z),
                    None => Act::Fight,
                }
            }
        }
    }

    /// On foot towards `zone`, through the exits.
    fn story_travel(&mut self, s: &mut Session, st: &mut Story, view: &View, zone: &str) -> Act {
        let world = s.zone.world.clone();
        let Some(z) = world.zone(&s.zone.zone_id) else {
            return Act::Fight;
        };
        let Some(e) = world.exit_towards(&z.id, |x| x == zone) else {
            // There: a boss's arena; walk to the boss.
            let boss = s
                .enemies
                .values()
                .find(|e| e.bind().is_boss() && e.bind().alive())
                .map(|e| e.bind().feet());
            return match boss {
                Some(at) => Act::Order(go(at, 40.0, None)),
                None => Act::Fight,
            };
        };
        // A climb it can't get up in good time (its planner is sloppy on stacked planks): through
        // the exit all the same, and said so in the log.
        if st.climb.0 != z.id {
            st.climb = (z.id.clone(), 0.0);
        }
        let under = e.side == Side::Top && (view.feet.x - e.arrival.x).abs() < 200.0;
        {
            st.climb.1 += if under { 3.0 } else { 1.0 } * view.dt;
            if st.climb.1 > 150.0 {
                let (to, by) = (e.target_zone.clone(), e.target_exit);
                godot_print!("[story] {:.0} helped on to {to}", notices::clock());
                st.climb = (String::new(), 0.0);
                self.start_travel(s, &to, super::travel::Arrival::Exit(by));
                return Act::Keys(Keys::default());
            }
        }
        let (x, mut y) = ((e.arrival.x / TILE) as i32, (e.arrival.y / TILE) as i32 - 1);
        while y + 1 < z.height && !z.standable(x, y + 1) {
            y += 1;
        }
        let mut at = V2::new(e.arrival.x, (y + 1) as f32 * TILE);
        // An exit overhead: the highest place to stand under it that there is a way to.
        if e.side == Side::Top {
            let key = (z.id.clone(), e.digit);
            if st.perch.as_ref().is_none_or(|(k, _)| *k != key) && view.on_floor {
                let bottom = e.cells.iter().map(|c| c.1).max().unwrap_or(0);
                let (x0, x1) = (
                    e.cells.iter().map(|c| c.0).min().unwrap_or(x) - 1,
                    e.cells.iter().map(|c| c.0).max().unwrap_or(x) + 1,
                );
                let nav = st.nav.get_or_insert_with(|| {
                    let mut params = s.player.bind().controller().params;
                    params.wall_jump = false;
                    (z.id.clone(), Nav::new(z, params, &[]))
                });
                if nav.0 != z.id {
                    let mut params = s.player.bind().controller().params;
                    params.wall_jump = false;
                    *nav = (z.id.clone(), Nav::new(z, params, &[]));
                }
                let best = (bottom + 1..bottom + 14)
                    .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
                    .filter(|&(x, y)| !z.standable(x, y) && z.standable(x, y + 1))
                    .map(|(x, y)| V2::new((x as f32 + 0.5) * TILE, (y + 1) as f32 * TILE))
                    .find(|p| nav.1.reaches(view.feet, *p));
                if let Some(p) = best {
                    st.perch = Some((key, p));
                }
            }
            if let Some((_, p)) = &st.perch {
                at = *p;
            }
        }
        let feet = view.feet;
        let near = (feet - at).length() < 24.0
            || (e.side == Side::Top && (feet.x - at.x).abs() < 40.0 && feet.y < at.y - 8.0)
            || (e.side == Side::Bottom && (feet.x - at.x).abs() < 40.0 && feet.y > at.y - 8.0);
        if !near {
            return Act::Order(go(at, 10.0, None));
        }
        // The last steps, as the route bot takes them.
        let (cx, _) = e.cells[e.cells.len() / 2];
        let mut tx = (cx as f32 + 0.5) * TILE;
        match e.side {
            Side::Left => tx -= 32.0,
            Side::Right => tx += 32.0,
            _ => {}
        }
        let (stuck, last, jump) = &mut st.exit;
        *stuck = if (feet.x - *last).abs() < 0.5 {
            *stuck + view.dt
        } else {
            0.0
        };
        *last = feet.x;
        if view.on_floor && *stuck > 0.2 && *jump <= -0.1 {
            *jump = 0.4;
            *stuck = 0.0;
        }
        *jump -= view.dt;
        let dx = tx - feet.x;
        Act::Keys(Keys {
            left: dx < -2.0,
            right: dx > 2.0,
            jump: *jump > 0.0,
            down: e.side == Side::Bottom && !view.on_floor,
            ..Default::default()
        })
    }

    /// What happens around it: quests done, zones, notices, overlaps, pictures, the end.
    fn story_watch(&mut self, s: &mut Session, st: &mut Story, deaths: u32, dt: f32) {
        let now = notices::clock();
        for q in &self.character.quests.done {
            if st.done.insert(q.clone()) {
                godot_print!(
                    "[story] {now:.0} done: {q} (combat {} total {} coins {} deaths {deaths})",
                    self.character.combat_level(),
                    self.character.total_level(),
                    self.character.coins
                );
            }
        }
        if st.last_zone != s.zone.zone_id {
            st.last_zone = s.zone.zone_id.clone();
            st.goal_t = 0.0;
            godot_print!(
                "[story] {now:.0} zone: {} (combat {} deaths {deaths})",
                st.last_zone,
                self.character.combat_level()
            );
        }
        st.ui_t += dt;
        if st.ui_t >= 0.5 {
            st.ui_t = 0.0;
            if !s.zone.fade_active() {
                self.story_ui(st, "play");
            }
        }
        if let Some(dir) = st.shots.clone() {
            // Drawn only around a picture: ten minutes take a tenth of the time in software GL.
            use godot::classes::RenderingServer;
            let due = st.shot_every;
            RenderingServer::singleton().set_render_loop_enabled(now >= due - 0.1);
            if now >= due {
                st.shot_every = now + 10.0;
                self.combat_screenshot(&dir, &format!("t{now:05.0}"));
            }
        }
        let until = st
            .until
            .as_ref()
            .is_some_and(|q| self.character.quests.is_done(q));
        if !st.over && (st.t >= st.secs || until) {
            godot_print!("[story] deaths {deaths}");
            self.story_over(s, st, if until { "goal reached" } else { "time is up" });
        }
    }

    /// The layout check on what is on screen now; each finding once.
    fn story_ui(&self, st: &mut Story, screen: &str) {
        let root = self.base().get_tree().get_root().upcast::<Node>();
        let found = ui_check::check(root);
        // (Only what is still there at the next look: a box is laid out a tick after it opens.)
        let now: BTreeSet<String> = found
            .iter()
            .map(|i| format!("{} {}", i.kind, i.what))
            .collect();
        for i in found {
            let key = format!("{} {}", i.kind, i.what);
            if st.ui_last.contains(&key) && st.ui_seen.insert(key) {
                godot_print!("[story-ui] {:.1} {screen}: {i}", notices::clock());
            }
        }
        st.ui_last = now;
    }

    fn story_over(&mut self, s: &Session, st: &mut Story, why: &str) {
        if st.over {
            return;
        }
        st.over = true;
        godot_print!(
            "[story] over: {why} t={:.0} zone={} combat={} total={} coins={} unspent={} quests={} ui_issues={}",
            notices::clock(),
            s.zone.zone_id,
            self.character.combat_level(),
            self.character.total_level(),
            self.character.coins,
            self.character.skills.unspent_total(),
            self.character.quests.done.len(),
            st.ui_seen.len()
        );
        self.save_character_now();
        self.base().get_tree().quit();
    }

    /// The character menu open (it pauses solo play): wear what is better, look at the Skills,
    /// spend the points, close it. Every frame, before the menu reads its keys.
    pub(super) fn story_menu_tick(&mut self) {
        let Some(mut st) = self.pilot.as_mut().and_then(|p| p.story.take()) else {
            return;
        };
        if let Some((at, chosen)) = self.station_rack_view() {
            st.release();
            if let Some(want) = self.story_gift(&st) {
                self.story_rack(&mut st, want, at, chosen);
            }
        } else if let Some(tab) = self.rpg.menu.as_ref().map(|m| m.tab) {
            let dt = 1.0 / 60.0;
            st.release();
            if st.menu_t == 0.0 {
                st.menu_seen_skills = false;
                st.menu_did = 0.0;
            }
            st.menu_t += dt;
            st.menu_did += dt;
            if st.menu_did > 0.8 {
                st.menu_did = 0.0;
                self.story_ui(&mut st, "menu");
                let gear = self.story_better_gear();
                if let Some(i) = gear.filter(|_| st.menu_t < 20.0) {
                    self.act_equip(i);
                } else if !st.menu_seen_skills && tab != Tab::Skills {
                    st.tap("ui_tab_next");
                } else if !st.menu_seen_skills {
                    st.menu_seen_skills = true;
                    // (Read it for a moment.)
                    st.menu_did = -2.0;
                    let ids: Vec<String> = crate::logic::skills::skills()
                        .skills
                        .iter()
                        .map(|d| d.id.clone())
                        .collect();
                    let n: u32 = ids
                        .iter()
                        .map(|id| self.character.skills.auto_spend(id))
                        .sum();
                    st.kept = self.character.skills.unspent_total();
                    self.character.sync_kit();
                    self.after_change();
                    godot_print!("[story] {:.0} spent {n} points", notices::clock());
                } else {
                    st.tap("inventory");
                }
            }
        } else if st.menu_t > 0.0 {
            st.menu_t = 0.0;
        }
        if let Some(p) = &mut self.pilot {
            p.story = Some(st);
        }
    }
}
