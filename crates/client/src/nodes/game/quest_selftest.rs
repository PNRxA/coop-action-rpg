//! Quest test drivers (command-line hooks, used by `scripts/smoke.sh`):
//!
//! - `--quest-bot` (with `--bot --fight`): plays the opening quests end to end — talks to Wick
//!   through the real dialogue box, the fight bot's jumps / dashes / slashes count for the
//!   tutorial, it breaks a pot, fights the Mossgate shellgrubs, opens the Skills tab, meets the
//!   station keepers through their stations, rests, and stops when the main story begins.
//! - `--quest-ff`: fast-forwards the whole main chain: every objective is done through the
//!   game's own hooks or a stand-in (kill / craft events, boss flags, items), zones are walked
//!   into by real travel, and every talk is a real dialogue with the NPC where they stand.
//! - `--quest-play=<side quest>`: plays that one quest the same way, from asking its giver for it
//!   (the dialogue choices that lead to it) to the end, with the same stand-ins.
//! - `--quest-start=a,b`, `--quest-done=a,b`, `--quest-give=item:n,...`, `--quest-flags=a,b`,
//!   `--quest-talk=npc@secs`,
//!   `--quest-choice=N` (the choice scripted dialogues pick): set-up for the co-op stage and
//!   screenshots.
//! - `--quest-shots=DIR` (windowed): PNGs of the dialogue box with choices, the quest log, the
//!   tracker in play, the hub with its NPCs.

use std::path::PathBuf;

use godot::classes::Os;
use godot::prelude::*;

use super::menus::Tab;
use super::travel::Arrival;
use super::{Game, Session};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::options::LaunchOptions;
use crate::logic::quests::data::{Action, DiscoverWhat, ObjKind, OpenScreen};
use crate::logic::quests::dialogue::Run;
use crate::logic::quests::{QuestEvent, quests};
use crate::logic::zone::{ObjKind as ZObj, TILE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    None,
    Opening,
    FastForward,
    /// One side quest, from its giver's offer (`QuestTest::play`).
    Side,
}

pub(super) struct QuestTest {
    mode: Mode,
    /// Choice index scripted dialogues pick.
    choice: usize,
    /// The quest [`Mode::Side`] plays.
    play: String,
    start: Vec<String>,
    give: Vec<(u16, u16)>,
    flags: Vec<String>,
    done: Vec<String>,
    at: Option<(f32, f32)>,
    talk: Option<(String, f32)>,
    shots: Option<PathBuf>,
    shot_step: u32,
    t: f32,
    /// Seconds until the driver acts again.
    wait: f32,
    setup_done: bool,
    finished: bool,
    /// Break a pot: frames of scripted slashing left.
    slash: f32,
    /// Last thing done (log de-duplication).
    last: String,
    stuck: f32,
    /// Frames a menu has been open for (tests close it again).
    menu_frames: u32,
}

fn args() -> Vec<String> {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .map(|s| s.to_string())
        .collect()
}

impl QuestTest {
    /// Scripted dialogues advance by themselves.
    pub fn autopilot(&self) -> bool {
        self.mode != Mode::None
    }

    /// Which of the choices shown (index into the line's own, text) a scripted dialogue picks: the
    /// one that leads to the quest being played, else `--quest-choice`.
    pub fn pick(&self, run: &Run, shown: &[(usize, String)]) -> usize {
        let last = shown.len().saturating_sub(1);
        let offers = self.mode == Mode::Side;
        shown
            .iter()
            .position(|(i, _)| offers && run.offers(quests(), *i, &self.play))
            .unwrap_or(self.choice.min(last))
    }

    pub fn from_opts(opts: &LaunchOptions) -> Option<Self> {
        let mut t = QuestTest {
            mode: Mode::None,
            choice: 0,
            play: String::new(),
            start: Vec::new(),
            give: Vec::new(),
            flags: Vec::new(),
            done: Vec::new(),
            at: None,
            talk: None,
            shots: None,
            shot_step: 0,
            t: 0.0,
            wait: 1.0,
            setup_done: false,
            finished: false,
            slash: 0.0,
            last: String::new(),
            stuck: 0.0,
            menu_frames: 0,
        };
        let mut any = false;
        for a in args() {
            let list = |v: &str| -> Vec<String> {
                v.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            if a == "--quest-bot" && opts.bot {
                t.mode = Mode::Opening;
            } else if a == "--quest-ff" {
                t.mode = Mode::FastForward;
            } else if let Some(v) = a.strip_prefix("--quest-play=") {
                t.mode = Mode::Side;
                t.play = v.to_owned();
            } else if let Some(v) = a.strip_prefix("--quest-start=") {
                t.start = list(v);
            } else if let Some(v) = a.strip_prefix("--quest-at=") {
                let (x, y) = v.split_once(',').unwrap_or((v, "0"));
                t.at = Some((x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
            } else if let Some(v) = a.strip_prefix("--quest-done=") {
                t.done = list(v);
            } else if let Some(v) = a.strip_prefix("--quest-flags=") {
                t.flags = list(v);
            } else if let Some(v) = a.strip_prefix("--quest-give=") {
                t.give = list(v)
                    .iter()
                    .filter_map(|p| {
                        let (i, n) = p.split_once(':').unwrap_or((p, "1"));
                        Some((i.parse().ok()?, n.parse().ok()?))
                    })
                    .collect();
            } else if let Some(v) = a.strip_prefix("--quest-talk=") {
                let (npc, at) = v.split_once('@').unwrap_or((v, "3"));
                t.talk = Some((npc.to_owned(), at.parse().unwrap_or(3.0)));
            } else if let Some(v) = a.strip_prefix("--quest-choice=") {
                t.choice = v.parse().unwrap_or(0);
            } else if let Some(v) = a.strip_prefix("--quest-shots=") {
                t.shots = Some(PathBuf::from(v));
            } else {
                continue;
            }
            any = true;
        }
        any.then_some(t)
    }
}

impl Game {
    /// Scripted input while the quest bot breaks a pot.
    pub(super) fn quest_input(&mut self, s: &mut Session, input: MoveInput) -> MoveInput {
        let Some(t) = &mut s.quests.test else {
            return input;
        };
        if t.slash > 0.0 {
            let k = (t.slash * 10.0) as i32;
            return MoveInput {
                attack_pressed: k % 3 == 0,
                ..Default::default()
            };
        }
        input
    }

    pub(super) fn quest_test_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut t) = s.quests.test.take() else {
            return;
        };
        t.t += dt;
        t.slash = (t.slash - dt).max(0.0);
        if !t.setup_done {
            t.setup_done = true;
            for f in &t.flags {
                self.character.quests.flags.insert(f.clone());
            }
            if let Some((x, y)) = t.at {
                s.player
                    .bind_mut()
                    .teleport(V2::new((x + 0.5) * TILE, (y + 1.0) * TILE));
            }
            for q in &t.done {
                self.character.quests.mark_done(quests(), q);
            }
            for (i, n) in &t.give {
                let it = crate::logic::items::Item::new(*i, *n);
                let _ = self.character.add_item(it);
                godot_print!("[quest-test] gave {i}x{n}");
            }
            for q in t.start.clone() {
                s.quests.test = Some(QuestTest { ..t });
                self.quests_effect(s, &crate::logic::quests::data::Effect::Start(q));
                t = s.quests.test.take().expect("put back");
            }
        }
        if let Some((npc, at)) = t.talk.clone()
            && t.t >= at
            && !s.quests.dialogue_open()
        {
            t.talk = None;
            s.quests.test = Some(t);
            self.quest_test_talk(s, &npc);
            t = s.quests.test.take().expect("put back");
        }
        if t.shots.is_some() {
            s.quests.test = Some(t);
            self.quest_test_shots(s, dt);
            return;
        }
        let mode = t.mode;
        s.quests.test = Some(t);
        match mode {
            Mode::None => {}
            Mode::Opening | Mode::FastForward | Mode::Side => self.quest_test_drive(s, dt),
        }
    }

    /// Runs every frame, also while a menu pauses solo play: tests close the menus they open
    /// (after a screenshot in `--quest-shots`). Returns true while it handled a menu.
    pub(super) fn quest_test_menu_frame(&mut self) -> bool {
        if self.rpg.menu.is_none() && !self.station_is_open() {
            return false;
        }
        let Some(t) = self.session.as_mut().and_then(|s| s.quests.test.as_mut()) else {
            return false;
        };
        if t.mode == Mode::None && t.shots.is_none() {
            return false;
        }
        t.menu_frames += 1;
        let frames = t.menu_frames;
        let shots = t.shots.clone();
        if frames == 40
            && self.rpg.menu.is_some()
            && let Some(dir) = &shots
        {
            self.combat_screenshot(&dir.to_string_lossy(), "quest_log");
        }
        // Wick's rack: the first weapon on it.
        if frames == 20
            && let Some((Some(d), _)) = self.station_rack_view()
        {
            use super::station::{Act, Key};
            self.station_run(Key::Gift(d), Act::Take);
        }
        if frames >= 45 || (self.rpg.menu.is_none() && !self.station_is_open()) {
            if let Some(t) = self.session.as_mut().and_then(|s| s.quests.test.as_mut()) {
                t.menu_frames = 0;
                if t.shots.is_some() {
                    t.shot_step = 15;
                    t.wait = 0.5;
                }
            }
            self.close_menu();
        }
        true
    }

    /// Talks to `npc`: walks (teleports) to them, or travels to the zone where they are.
    fn quest_test_talk(&mut self, s: &mut Session, npc: &str) -> bool {
        if s.quests.dialogue_open() || s.zone.fade_active() {
            return false;
        }
        let cat = quests();
        let Some(def) = cat.npc(npc) else {
            return false;
        };
        if let Some(screen) = def.station {
            if s.zone.zone_id != s.zone.world.start {
                let start = s.zone.world.start.clone();
                self.start_travel(s, &start, Arrival::Spawn);
                return false;
            }
            self.quests_station(s, screen);
            return true;
        }
        if let Some(n) = s.quests_npc_here(npc) {
            s.player.bind_mut().teleport(n + V2::new(-22.0, 0.0));
            return self.quests_talk_to(s, npc);
        }
        // Where are they now?
        let candidates: Vec<String> = s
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
            .collect();
        let zone = candidates.into_iter().find(|z| {
            def.appear
                .get(z)
                .is_none_or(|c| self.quests_check_cond(s, c))
        });
        match zone {
            Some(z) => {
                godot_print!("[quest-test] travelling to {z} to find {npc}");
                self.start_travel(s, &z, Arrival::Spawn);
            }
            None => godot_print!("[quest-test] {npc} is nowhere"),
        }
        false
    }

    /// One step of the scripted play-through.
    fn quest_test_drive(&mut self, s: &mut Session, dt: f32) {
        let busy = s.zone.fade_active() || s.quests.dialogue_open() || self.menu_is_open();
        let Some(t) = &mut s.quests.test else { return };
        let mode = t.mode;
        if t.finished {
            return;
        }
        t.wait -= dt;
        if t.wait > 0.0 || busy {
            return;
        }
        t.wait = 0.25;
        let cat = quests();
        let q = &self.character.quests;
        let done_target = match mode {
            Mode::Opening => q.is_active("the_dimming") || q.is_done("the_dimming"),
            Mode::Side => q.is_done(&t.play),
            _ => cat.main_chain().iter().all(|m| q.is_done(&m.id)),
        };
        if done_target {
            godot_print!(
                "[quest-test] {} done (t={:.0}s)",
                match mode {
                    Mode::Opening => "opening",
                    Mode::Side => t.play.as_str(),
                    _ => "main chain",
                },
                s.time
            );
            if let Some(t) = &mut s.quests.test {
                t.finished = true;
            }
            self.save_character();
            self.base().get_tree().quit();
            return;
        }
        if mode == Mode::Side && !q.is_active(&t.play) {
            let play = t.play.clone();
            match cat.quest(&play) {
                Some(d) => {
                    self.quest_test_talk(s, &d.giver);
                }
                None => godot_print!("[quest-test] no quest `{play}`"),
            }
            return;
        }
        // The active main quest, else the first active one (or the one asked for).
        let Some(qid) = q
            .active
            .keys()
            .find(|k| cat.quest(k).is_some_and(|d| d.is_main()))
            .or_else(|| q.active.keys().next())
            .cloned()
            .map(|id| {
                if mode == Mode::Side {
                    t.play.clone()
                } else {
                    id
                }
            })
        else {
            return;
        };
        let def = cat.quest(&qid).expect("active quest exists");
        let p = q.active[&qid].clone();
        let step = &def.steps[p.step];
        let ready = q.ready(cat, &qid);
        // First open required non-talk objective, then the talks.
        let next = step
            .objectives
            .iter()
            .enumerate()
            .filter(|(i, o)| !o.optional && p.counts[*i] < o.count)
            .find(|(_, o)| !o.is_talk() || ready)
            .map(|(i, o)| (i, o.clone()));
        let Some((i, o)) = next else { return };
        let what = format!("{qid} #{} {}", p.step, o.text);
        let fresh = s.quests.test.as_ref().is_some_and(|t| t.last != what);
        if fresh {
            godot_print!("[quest-test] doing {what}");
            if let Some(t) = &mut s.quests.test {
                t.last = what;
                t.stuck = 0.0;
            }
        } else if let Some(t) = &mut s.quests.test {
            t.stuck += 0.25;
            if t.stuck > 90.0 {
                godot_print!("[quest-test] stuck on {}", t.last);
                t.finished = true;
                self.base().get_tree().quit();
                return;
            }
        }
        // (Only the opening is fought and run by the bot itself.)
        let ff = mode != Mode::Opening;
        let here = s.zone.zone_id.clone();
        match &o.kind {
            ObjKind::Talk { npc, .. } | ObjKind::Deliver { npc, .. } => {
                if let ObjKind::Deliver { item, .. } = &o.kind
                    && self.character.bag.count_of(*item) < o.count
                {
                    let _ = self
                        .character
                        .add_item(crate::logic::items::Item::new(*item, o.count as u16));
                }
                let npc = npc.clone();
                self.quest_test_talk(s, &npc);
            }
            ObjKind::Enter { zone } | ObjKind::Race { zone, .. } => {
                if *zone != here {
                    self.start_travel(s, zone, Arrival::Spawn);
                }
            }
            ObjKind::Reach { zone, x, y, .. } => {
                if *zone != here {
                    self.start_travel(s, zone, Arrival::Spawn);
                } else {
                    let at = V2::new((*x as f32 + 0.5) * TILE, (*y + 1) as f32 * TILE);
                    s.player.bind_mut().teleport(at);
                }
            }
            ObjKind::Discover { what, id } => match (what, id) {
                (DiscoverWhat::Waypoint, Some(z)) => {
                    if *z != here {
                        self.start_travel(s, z, Arrival::Spawn);
                    } else if let Some(w) = s.zone.zone().waypoint() {
                        let at = w.feet() + V2::new(8.0, 0.0);
                        s.player.bind_mut().teleport(at);
                    }
                }
                _ => s.quests.push(QuestEvent::Discover {
                    what: *what,
                    zone: id.clone().unwrap_or(here),
                }),
            },
            ObjKind::Kill {
                kind, elite, boss, ..
            } => {
                let k = kind.clone().unwrap_or_else(|| "shellgrub".into());
                if *boss {
                    // Bosses: their own smoke stages fight them; here the flag stands in.
                    self.character.record_boss_defeat(&k);
                    godot_print!("[quest-test] boss {k} marked defeated");
                } else if ff || *elite {
                    s.quests.push(QuestEvent::Kill {
                        kind: k,
                        elite: *elite,
                        boss: false,
                    });
                } else if here != "mossgate_walk" {
                    // The fight bot does the real thing on the Mossgate Walk.
                    self.start_travel(s, "mossgate_walk", Arrival::Spawn);
                }
            }
            ObjKind::Break => {
                // Walk up to a pot / crate and slash it.
                let target = s
                    .zone
                    .zone()
                    .objects
                    .iter()
                    .find_map(|z| matches!(z.kind, ZObj::Pot | ZObj::Crate).then(|| z.feet()));
                if let Some(at) = target {
                    s.player.bind_mut().teleport(at + V2::new(-12.0, 0.0));
                    if let Some(t) = &mut s.quests.test {
                        t.slash = 1.2;
                        t.wait = 1.3;
                    }
                } else {
                    s.quests.push(QuestEvent::Break);
                }
            }
            ObjKind::Action { action } => match action {
                Action::SkillsMenu => {
                    s.quests.open_tab = Some(Tab::Skills);
                }
                Action::KitMenu => s.quests.open_tab = Some(Tab::Abilities),
                Action::QuestLog => s.quests.open_tab = Some(Tab::Quests),
                Action::Rest => {
                    self.world_rest(s);
                }
                // (The chart bot is at it, and really digs.)
                Action::DigUp if self.opts.chart_bot => {}
                // (And the lamp bot, and really mends.)
                Action::LightLamp if s.lamps.bot.sits() => {}
                _ if ff => s.quests.push(QuestEvent::Action(*action)),
                // The fight bot jumps, dashes, slashes and runs; wait for it.
                _ => {}
            },
            ObjKind::Collect { item } => {
                let _ = self
                    .character
                    .add_item(crate::logic::items::Item::new(*item, o.count as u16));
            }
            ObjKind::SkillLevel { skill, level } => {
                let need = crate::logic::skills::skills().xp_for_level(*level);
                let have = self.character.skills.xp(skill);
                self.skills_grant(s, skill, need.saturating_sub(have));
            }
            // Emotes count by what stands near: go there first.
            ObjKind::Emote { zone: Some(z), .. } if *z != here => {
                self.start_travel(s, z, Arrival::Spawn);
            }
            other => {
                if let ObjKind::Emote { near: Some(n), .. } | ObjKind::Music { near: Some(n), .. } =
                    other
                {
                    let zone = s.zone.zone();
                    let at = match n.as_str() {
                        "shrine" => zone.shrine().map(|o| o.feet()),
                        "waypoint" => zone.waypoint().map(|o| o.feet()),
                        _ => None,
                    };
                    if let Some(at) = at {
                        s.player.bind_mut().teleport(at + V2::new(8.0, 0.0));
                    }
                }
                let ev = match other {
                    ObjKind::Gather { skill, item } => QuestEvent::Gather {
                        skill: skill.clone().unwrap_or_else(|| "delving".into()),
                        item: item.unwrap_or(1001),
                        count: o.count,
                    },
                    ObjKind::Craft => QuestEvent::Craft,
                    ObjKind::Upgrade => QuestEvent::Upgrade,
                    ObjKind::Salvage => QuestEvent::Salvage,
                    ObjKind::Buy => QuestEvent::Buy,
                    ObjKind::Sell => QuestEvent::Sell,
                    ObjKind::Revive => QuestEvent::Revive,
                    ObjKind::Chest { .. } => QuestEvent::Chest,
                    ObjKind::BuyNode { skill } => QuestEvent::BuyNode {
                        skill: skill.clone().unwrap_or_else(|| "stride".into()),
                    },
                    ObjKind::Ability { ability } => QuestEvent::Ability {
                        id: ability.clone().unwrap_or_else(|| "cinder_bolt".into()),
                    },
                    ObjKind::Emote { emote, .. } => QuestEvent::Emote {
                        name: emote.clone().unwrap_or_else(|| "wave".into()),
                        near: Vec::new(),
                    },
                    ObjKind::Music { what, tune, .. } => QuestEvent::Music {
                        what: *what,
                        tune: tune.clone().unwrap_or_default(),
                        near: Vec::new(),
                        count: 8,
                    },
                    _ => return,
                };
                s.quests.push(ev);
            }
        }
        let _ = i;
    }

    /// `--quest-shots`: the screens for the previews, one every couple of seconds.
    fn quest_test_shots(&mut self, s: &mut Session, dt: f32) {
        let Some(t) = &mut s.quests.test else { return };
        t.wait -= dt;
        if t.wait > 0.0 {
            return;
        }
        t.wait = 1.2;
        let dir = t.shots.clone().expect("shots mode");
        let step = t.shot_step;
        t.shot_step += 1;
        let dir = dir.to_string_lossy().into_owned();
        let shot = |g: &Game, name: &str| g.combat_screenshot(&dir, name);
        match step {
            0 => {
                // A first look: the zone as it is, with its NPCs.
                shot(self, "zone");
            }
            1 => {
                if let Some((npc, _)) = s.quests.test.as_ref().and_then(|t| t.talk.clone()) {
                    self.quest_test_talk(s, &npc);
                }
            }
            2..=12 => {
                // Advance the open dialogue until it shows choices (or ends), then shoot.
                let has_choices = s.quests.dialogue_has_choices();
                if s.quests.dialogue_open() && !has_choices {
                    self.quests_dialogue_next(s);
                    if let Some(t) = &mut s.quests.test {
                        t.wait = 0.3;
                    }
                } else if s.quests.dialogue_typing() {
                    self.quests_finish_typing(s);
                } else {
                    shot(self, "dialogue");
                    if let Some(t) = &mut s.quests.test {
                        t.shot_step = 13;
                    }
                }
            }
            13 => {
                self.quests_close_dialogue(s);
                s.quests.open_tab = Some(Tab::Quests);
            }
            14 => {}
            15 => {}
            16 => shot(self, "tracker"),
            _ => {
                godot_print!("[quest-test] shots done");
                self.base().get_tree().quit();
            }
        }
        let _ = OpenScreen::Shop;
    }
}

impl Session {
    /// Feet of NPC `id` if it stands (visible) in this zone.
    pub(super) fn quests_npc_here(&self, id: &str) -> Option<V2> {
        self.quests.npc_pos(id)
    }
}
