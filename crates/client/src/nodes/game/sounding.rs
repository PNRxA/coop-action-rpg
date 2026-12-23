//! The Sounding (the endgame) in play. Rules: `logic/sounding.rs`; design: docs/ENDGAME.md.
//!
//! - The well (Windbreak Gallery) starts a run: a new room id for this week (server clock) and
//!   a run number from the clock; anyone can follow a party member down with travel-to-ally.
//! - A room is built from its id on demand (`sounding_ensure`) and its rules set before its
//!   foes spawn (`sounding_entered`). When every foe is down, the fathom is clear: the reward
//!   (once per run and depth), records, milestones; then Up at the line goes deeper.
//! - Landings: votes and the decision are shared prop state (`sounding/vote/<id>`,
//!   `sounding/decision`), so late joiners and every descender agree on the next room.

use std::collections::BTreeMap;

use coop_protocol::{ClientMsg, GameEvent};
use godot::classes::Label;
use godot::prelude::*;

use super::travel::{Arrival, MenuOpt};
use super::trials::week_now;
use super::{Game, Session};
use crate::logic::inbound;
use crate::logic::math::V2;
use crate::logic::sounding::{
    self as sd, DECISION_PROP, MILESTONES, Modifier, RoomId, Scaling, TITLE, VOTE_PROP,
};

/// The rest stop the well is in, and where "climb out" returns to.
const WELL_ZONE: &str = "windbreak_gallery";

#[derive(Default)]
pub(super) struct SoundingSession {
    /// The room we are in (None outside the Sounding).
    pub room: Option<RoomId>,
    /// Landing votes seen (voter player id -> option index).
    votes: BTreeMap<u32, u8>,
    my_vote: Option<u8>,
    /// The landing's decision (option index), once someone went down.
    decision: Option<u8>,
    /// This fathom's clear was handled (reward, toast).
    cleared: bool,
    /// Seconds in this room (the clear needs the room built and settled).
    t: f32,
    label: Option<Gd<Label>>,
    /// Test hook `--sounding-bot`: keep descending (to this depth).
    pub bot_to: Option<u16>,
    /// Test hook `--sounding-seed=<week>:<run>`: the dive's week and run instead of the clock's
    /// (makes a dive reproducible).
    pub seed: Option<(u32, u16)>,
}

impl SoundingSession {
    /// A session with the test hook's target depth (`--sounding-bot=<depth>`).
    pub fn new(bot_to: Option<u16>) -> Self {
        Self {
            bot_to,
            ..Default::default()
        }
    }

    /// The current room's rules (none outside the Sounding).
    pub fn scaling(&self) -> Scaling {
        self.room.map_or(Scaling::NONE, |r| r.scaling())
    }
}

impl Game {
    /// Builds a Sounding room into the local world if `zone` is one and it isn't there yet.
    pub(super) fn sounding_ensure(&mut self, s: &mut Session, zone: &str) {
        if s.zone.world.zone(zone).is_some() {
            return;
        }
        let Some(r) = RoomId::parse(zone) else {
            return;
        };
        let Some(base) = s.zone.world.zone(r.base_zone()).cloned() else {
            godot_error!("[sounding] base zone {} missing", r.base_zone());
            return;
        };
        let room = sd::build_room(&base, &r);
        godot_print!(
            "[sounding] built {} from {} ({} foes, mods [{}])",
            room.id,
            base.id,
            room.enemy_spawners().len(),
            sd::modifiers(r.mods)
                .iter()
                .map(|m| m.name())
                .collect::<Vec<_>>()
                .join(", ")
        );
        std::rc::Rc::make_mut(&mut s.zone.world)
            .zones
            .insert(room.id.clone(), room);
    }

    /// Entering any zone: the Sounding's rules for its foes (or none), the HUD line.
    pub(super) fn sounding_entered(&mut self, s: &mut Session, zone: &str) {
        let room = RoomId::parse(zone);
        let same_landing = room.is_some() && room == s.sounding.room;
        s.sounding.room = room;
        if !same_landing {
            s.sounding.votes.clear();
            s.sounding.my_vote = None;
            s.sounding.decision = None;
        }
        s.sounding.cleared = false;
        s.sounding.t = 0.0;
        let rules = room.map(|r| r.scaling());
        match &rules {
            Some(r) => crate::logic::enemy_ai::set_room_rules(Some(r)),
            None => crate::logic::dusk::rule(zone),
        }
        if let Some(r) = room {
            let s2 = r.scaling();
            godot_print!(
                "[sounding] fathom {} (landing {}): hp x{:.2} dmg x{:.2} speed x{:.2} respawn {:?}",
                r.depth,
                r.is_landing(),
                s2.hp_mul,
                s2.dmg_mul,
                s2.speed_mul,
                s2.respawn
            );
        }
        self.sounding_label(s);
    }

    /// The HUD line under the zone name while in the Sounding.
    fn sounding_label(&mut self, s: &mut Session) {
        if s.sounding.label.is_none() {
            let mut l = Label::new_alloc();
            l.set_position(Vector2::new(170.0, 22.0));
            l.set_size(Vector2::new(300.0, 14.0));
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.add_theme_font_size_override("font_size", 8);
            l.add_theme_color_override("font_color", crate::nodes::theme::COL_LINK);
            l.add_theme_color_override("font_outline_color", crate::nodes::theme::COL_INK);
            l.add_theme_constant_override("outline_size", 3);
            crate::nodes::theme::text_shadow(&mut l);
            crate::nodes::theme::apply(&mut l);
            if let Some(mut parent) = s.zone.banner.get_parent() {
                parent.add_child(&l);
            }
            s.sounding.label = Some(l);
        }
        let text = match s.sounding.room {
            Some(r) => {
                let mods: Vec<&str> = sd::modifiers(r.mods).iter().map(|m| m.name()).collect();
                let head = if r.is_landing() {
                    format!("Landing - fathom {}", r.depth)
                } else {
                    format!("Fathom {}", r.depth)
                };
                if mods.is_empty() {
                    head
                } else {
                    format!("{head}  -  {}", mods.join(" / "))
                }
            }
            None => String::new(),
        };
        if let Some(l) = &mut s.sounding.label {
            l.set_text(&text);
            l.set_visible(!text.is_empty());
        }
    }

    /// Every living, non-dormant foe of the room is down.
    fn sounding_room_clear(s: &Session) -> (bool, usize) {
        let mut left = 0;
        let mut any = false;
        for e in s.enemies.values() {
            let e = e.bind();
            if e.brain().summon_only {
                continue;
            }
            if super::coop_event::is_pool_id(e.id) {
                continue; // world-event pool (never runs here)
            }
            any = true;
            if e.alive() {
                left += 1;
            }
        }
        (any && left == 0, left)
    }

    /// Per tick: notice a cleared fathom.
    pub(super) fn sounding_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(r) = s.sounding.room else {
            self.sounding_bot(s);
            return;
        };
        s.sounding.t += dt;
        if r.is_landing() || s.sounding.cleared || s.zone.awaiting_welcome || s.sounding.t < 1.0 {
            self.sounding_bot(s);
            return;
        }
        let (clear, _) = Self::sounding_room_clear(s);
        if clear {
            s.sounding.cleared = true;
            self.sounding_cleared(s, r);
        }
        self.sounding_bot(s);
    }

    fn sounding_cleared(&mut self, s: &mut Session, r: RoomId) {
        let due = self.character.sounding.cleared(&r);
        let rw = r.reward();
        crate::nodes::audio::play(crate::logic::audio::ev::SOUNDING_CLEAR);
        if due {
            self.character.earn(rw.coins);
            self.challenges_deed(s, &crate::logic::challenges::Deed::Fathom);
            let x = crate::logic::skills::skills().xp.zone_new * rw.xp_mul;
            self.skills_flat(s, crate::logic::skills::xp::ids::WAYFARING, x);
            s.toast(format!(
                "Fathom {} clear! +{} coins. The line glows: go deeper.",
                r.depth, rw.coins
            ));
        } else {
            s.toast(format!("Fathom {} clear. The line glows.", r.depth));
        }
        godot_print!(
            "[sounding] fathom {} cleared (reward {}): best {} week {}",
            r.depth,
            due,
            self.character.sounding.best,
            self.character.sounding.week_best(r.week)
        );
        let best = self.character.sounding.best;
        if MILESTONES.contains(&r.depth) && best == r.depth {
            s.toast(format!("New depth record: fathom {best}!"));
        }
        if best >= TITLE.1
            && self.with_account(|_, a| a.titles.insert(TITLE.0.to_owned())) == Ok(true)
        {
            let name = crate::logic::compendium::title_name(TITLE.0).unwrap_or(TITLE.0);
            s.toast(format!("Title unlocked: {name}"));
            self.econ_mark_dirty();
        }
        if due && r.depth >= crate::logic::named::source::SOUNDING_FROM {
            let at = s.player.bind().feet();
            self.named_try(s, crate::logic::named::source::Source::Sounding, 1, at);
        }
        self.save_character_now();
    }

    /// Up at the Sounding well (outside) or a room's lantern line.
    pub(super) fn sounding_open(&mut self, s: &mut Session, _pos: V2) {
        let Some(r) = s.sounding.room else {
            let week = week_now();
            let rec = &self.character.sounding;
            let mut opts = vec![("Descend: start a new dive".to_owned(), MenuOpt::SoundStart)];
            for (label, zone, who) in super::travel::ally_targets_pub(s) {
                if sd::is_room(&zone) {
                    opts.push((label, MenuOpt::Ally(zone, who)));
                }
            }
            opts.push((
                format!(
                    "Deepest: fathom {} (this week: {})",
                    rec.best,
                    rec.week_best(week)
                ),
                MenuOpt::Info,
            ));
            self.show_list_menu(s, &format!("The Sounding - week {week}"), opts, 0);
            return;
        };
        let mut opts = Vec::new();
        if r.is_landing() {
            let offers = r.offers();
            let tallies = self.sounding_tallies(s, offers.len());
            for (i, m) in offers.iter().enumerate() {
                let mine = if s.sounding.my_vote == Some(i as u8) {
                    " *"
                } else {
                    ""
                };
                opts.push((
                    format!(
                        "Vote: {} - {} [{}]{mine}",
                        m.name(),
                        m.describe(),
                        tallies[i]
                    ),
                    MenuOpt::SoundVote(i as u8),
                ));
            }
            let next = match self.sounding_pick(s, &r) {
                Some(m) => format!("Go deeper (with {})", m.name()),
                None => "Go deeper".to_owned(),
            };
            opts.push((next, MenuOpt::SoundDescend));
        } else {
            let (clear, left) = Self::sounding_room_clear(s);
            if clear || s.sounding.cleared {
                opts.push((
                    format!("Go deeper: fathom {}", r.depth + 1),
                    MenuOpt::SoundDescend,
                ));
            } else {
                opts.push((
                    format!("The line won't drop yet: {left} foe(s) left"),
                    MenuOpt::Info,
                ));
            }
        }
        opts.push((
            "Climb out (back to the Windbreak Gallery)".to_owned(),
            MenuOpt::SoundLeave,
        ));
        let title = if r.is_landing() {
            format!("Landing {}: vote what waits below", r.depth)
        } else {
            format!("Fathom {}", r.depth)
        };
        self.show_list_menu(s, &title, opts, 0);
    }

    fn sounding_tallies(&self, s: &Session, n: usize) -> Vec<u32> {
        let mut t = vec![0u32; n];
        for v in s.sounding.votes.values() {
            if let Some(c) = t.get_mut(usize::from(*v)) {
                *c += 1;
            }
        }
        t
    }

    /// The landing's modifier: the decision if someone already went down, else the votes.
    fn sounding_pick(&self, s: &Session, r: &RoomId) -> Option<Modifier> {
        let offers = r.offers();
        let i = s.sounding.decision.or_else(|| {
            let votes: Vec<(u32, u8)> = s.sounding.votes.iter().map(|(k, v)| (*k, *v)).collect();
            sd::tally(&votes, offers.len())
        })?;
        offers.get(usize::from(i)).copied()
    }

    /// Starts a new dive at the well.
    pub(super) fn sounding_start_run(&mut self, s: &mut Session) {
        let now = super::econ::server_now();
        let run = ((now / 60) as u16) ^ (s.my_id.map_or(0, |p| p.0 as u16)).rotate_left(5);
        let (week, run) = s.sounding.seed.unwrap_or((week_now(), run));
        let r = RoomId::first(week, run);
        godot_print!("[sounding] new dive {}", r.zone_id());
        crate::nodes::audio::play("sounding_descend");
        self.start_travel(s, &r.zone_id(), Arrival::Spawn);
    }

    pub(super) fn sounding_vote(&mut self, s: &mut Session, i: u8) {
        let me = s.my_id.map_or(0, |p| p.0);
        s.sounding.my_vote = Some(i);
        s.sounding.votes.insert(me, i);
        crate::nodes::audio::play(crate::logic::audio::ev::SOUNDING_VOTE);
        let id = format!("{VOTE_PROP}{me}");
        s.send(ClientMsg::Event(GameEvent::PropChanged {
            id,
            state: i + 1,
        }));
        godot_print!("[sounding] voted option {i}");
        // Show the updated tally.
        let pos = s.player.bind().feet();
        self.sounding_open(s, pos);
    }

    pub(super) fn sounding_descend(&mut self, s: &mut Session) {
        let Some(r) = s.sounding.room else {
            return;
        };
        let picked = if r.is_landing() {
            let pick = self.sounding_pick(s, &r);
            if s.sounding.decision.is_none() {
                // First one down decides for the landing (shared: everyone follows the same line).
                let i = pick
                    .and_then(|m| r.offers().iter().position(|o| *o == m))
                    .map_or(0, |i| i as u8 + 1);
                s.sounding.decision = Some(i.checked_sub(1).unwrap_or(sd::NO_PICK));
                s.send(ClientMsg::Event(GameEvent::PropChanged {
                    id: DECISION_PROP.to_owned(),
                    state: if i == 0 { 255 } else { i },
                }));
            }
            pick
        } else {
            let (clear, _) = Self::sounding_room_clear(s);
            if !(clear || s.sounding.cleared) {
                return;
            }
            None
        };
        let next = r.next(picked);
        godot_print!(
            "[sounding] descending to {} ({:?})",
            next.zone_id(),
            picked.map(|m| m.name())
        );
        crate::nodes::audio::play("sounding_descend");
        self.start_travel(s, &next.zone_id(), Arrival::Spawn);
    }

    pub(super) fn sounding_leave(&mut self, s: &mut Session) {
        godot_print!("[sounding] climbing out");
        self.start_travel(s, WELL_ZONE, Arrival::Waypoint);
    }

    /// Shared prop state of a landing (votes, the decision). Returns true if it was one.
    pub(super) fn sounding_prop(&mut self, s: &mut Session, id: &str, state: u8) -> bool {
        if let Some(who) = id.strip_prefix(VOTE_PROP) {
            if let (Ok(p), Some(v)) = (who.parse::<u32>(), state.checked_sub(1))
                && s.sounding.votes.len() < inbound::MAX_PEOPLE
            {
                s.sounding.votes.insert(p, v);
            }
            return true;
        }
        if id == DECISION_PROP {
            s.sounding.decision = sd::decided(s.sounding.decision, state);
            return true;
        }
        false
    }

    /// The rules of the room we are in: a Sounding fathom's, a Lantern Trial's modifiers, or
    /// none.
    pub(super) fn room_scaling(s: &Session) -> Scaling {
        match s.trials.scaling() {
            Some(t) if s.sounding.room.is_none() => t,
            _ => s.sounding.scaling(),
        }
    }

    /// Damage we deal, in percent (Glass Lantern).
    pub(super) fn sounding_dealt_pct(s: &Session) -> i32 {
        Self::room_scaling(s).player_dmg_pct
    }

    /// Damage we take, in percent (Glass Lantern).
    pub(super) fn sounding_taken_pct(s: &Session) -> i32 {
        Self::room_scaling(s).player_taken_pct
    }

    /// Healing we receive, in percent (Thin Air).
    pub(super) fn sounding_heal_pct(s: &Session) -> i32 {
        Self::room_scaling(s).heal_pct
    }

    /// Test hook `--sounding-bot=<depth>`: start a dive at once, and go deeper as soon as a
    /// fathom is clear (landings: vote the first offer), until `depth`.
    fn sounding_bot(&mut self, s: &mut Session) {
        let Some(to) = s.sounding.bot_to else {
            return;
        };
        if s.zone.fade_active() || s.zone.awaiting_welcome {
            return;
        }
        let Some(r) = s.sounding.room else {
            if s.time > 2.0 && s.zone.zone_id == WELL_ZONE {
                self.sounding_start_run(s);
            }
            return;
        };
        if r.depth >= to {
            if r.depth == to && (s.sounding.cleared || r.is_landing()) {
                godot_print!("[sounding] bot reached fathom {to}");
                s.sounding.bot_to = None;
            }
            // The last fathom must be cleared too: keep stepping to its foes (the bot used to
            // leave the fight bot alone here, which only finds foes on its own floor, so the
            // stage depended on that week's room).
            if r.depth > to || s.sounding.bot_to.is_none() {
                return;
            }
        }
        if s.sounding.t < 1.5 {
            return;
        }
        if r.is_landing() {
            // With `--shots`: show the landing's vote list a moment and photograph it.
            if let Some(dir) = self.opts.shots.clone()
                && s.sounding.my_vote.is_none()
            {
                if !s.zone.overlay_open() {
                    let pos = s.player.bind().feet();
                    self.sounding_open(s, pos);
                    return;
                }
                if s.sounding.t < 3.0 {
                    return;
                }
                self.combat_screenshot(&dir, "sounding_landing");
                s.zone.close_overlay();
            }
            if s.sounding.my_vote.is_none() {
                s.sounding.my_vote = Some(0);
                let me = s.my_id.map_or(0, |p| p.0);
                s.sounding.votes.insert(me, 0);
                s.send(ClientMsg::Event(GameEvent::PropChanged {
                    id: format!("{VOTE_PROP}{me}"),
                    state: 1,
                }));
                godot_print!("[sounding] bot voted 0");
            } else if s.sounding.t > 4.0 {
                self.sounding_descend(s);
            }
        } else if s.sounding.cleared && s.sounding.t > 2.0 {
            self.sounding_descend(s);
        } else if !s.sounding.cleared && (s.sounding.t % 1.0) < s.sounding.t.min(1.0 / 60.0) * 1.01
        {
            // The fight bot only finds foes on its own floor: every second, unless one is
            // already at hand, step next to the nearest one still standing (test hook only).
            // Under Pack Hunters fallen foes rise again after 25 s, so a bot that took 4 s per
            // foe could never have a room of seven or more down at once (the old flake).
            let me = s.player.bind().feet();
            let target = s
                .enemies
                .values()
                .filter(|e| {
                    let e = e.bind();
                    e.alive() && !e.brain().summon_only
                })
                .map(|e| e.bind().feet())
                .min_by(|a, b| (*a - me).length().total_cmp(&(*b - me).length()));
            if let Some(t) = target
                && (t - me).length() > 40.0
            {
                s.player.bind_mut().teleport(t + V2::new(-18.0, -4.0));
            }
        }
    }
}
