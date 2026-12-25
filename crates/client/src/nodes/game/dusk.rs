//! Darker worlds in play (docs/DUSK.md; the rules in `logic/dusk.rs`): the page where the world's owner
//! sets how dark it is, what changes in the zone one stands in when that happens, the dark elites'
//! doings, and the dark that falls in a boss's arena.
//!
//! The step reaches a client in the `Welcome` and in `ServerMsg::Dusk`, alone from the character's save.
//! Everybody builds the zone's foes anew at once; the zone's authority then rolls and sends them, as for a
//! zone nobody had been in.

use std::collections::HashMap;

use coop_protocol::{ClientMsg, DuskRefusal, EntityId, RejectReason, ServerMsg};
use godot::prelude::*;

use super::station::{Act, Entry, Key, Screen};
use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::dusk::{self, Falls, Strength};
use crate::logic::enemy_ai::{Elite, Mode, projectile_id};
use crate::logic::math::V2;
use crate::logic::party;
use crate::net::NetEvent;
use crate::nodes::{audio, theme};

/// The last boss of the story: whoever has beaten it may darken a world.
const STORY_ENDS: &str = "counterpoise";

#[derive(Default)]
pub(super) struct DuskSession {
    falls: Falls,
    /// Smouldering elites: seconds to the next flame, and where the last one burns.
    flames: HashMap<EntityId, (f32, V2)>,
    /// What we last told the server (`ClientMsg::Fighting`).
    fighting: bool,
    look_t: f32,
}

impl Game {
    /// A session begins: how dark its world is, before its first zone is built. (A server that welcomes us
    /// only later says it then.)
    pub(super) fn dusk_begin(&self, online: bool, heard: &[NetEvent]) {
        let step = if online {
            heard.iter().find_map(|e| match e {
                NetEvent::Message(ServerMsg::Welcome(w)) => Some(w.dusk),
                _ => None,
            })
        } else {
            Some(self.opts.dusk.unwrap_or(self.character.dusk))
        };
        dusk::set(step.unwrap_or(0));
        if dusk::now() > 0 {
            godot_print!("[dusk] this world is at step {}", dusk::now());
        }
    }

    /// The darkest world we walk into without being asked: what we are strong enough for, or have just
    /// agreed to.
    pub(super) fn dusk_dares(&self) -> u8 {
        if self.opts.bot || self.pilot.is_some() {
            return dusk::DARKEST;
        }
        Strength::of(&self.character)
            .most()
            .max(self.dusk_agreed.unwrap_or(0))
    }

    /// What the player is told by whom a server turned away for the dark, and how dark it is.
    pub(super) fn dusk_refusal(&self, why: &RejectReason) -> Option<(u8, String)> {
        let RejectReason::Darker { step } = *why else {
            return None;
        };
        let step = step.min(dusk::DARKEST);
        Some((step, dusk::warning(step, Strength::of(&self.character))))
    }

    /// We are weaker than this world asks for: nothing is lost here.
    pub(super) fn dusk_spares(&self) -> bool {
        dusk::now() > 0 && !Strength::of(&self.character).ready(dusk::now())
    }

    /// The world is at `step` now: every foe here is made anew, if that is news.
    pub(super) fn dusk_apply(&mut self, s: &mut Session, step: u8) {
        if dusk::now() == step.min(dusk::DARKEST) {
            return;
        }
        dusk::set(step);
        godot_print!("[dusk] step {} now", dusk::now());
        if dusk::reaches(&s.zone.zone_id) {
            crate::logic::rules::enter(&s.zone.zone_id, None);
            // (Most are built anew below; those of an event under way fight on by the new rules.)
            for e in s.enemies.values_mut() {
                e.bind_mut().heed_rules();
            }
        }
        s.dusk = DuskSession {
            fighting: s.dusk.fighting,
            ..Default::default()
        };
        // (Alone: what we remember of other zones is of another world.)
        s.zone.forget_zones();
        let zone = s.zone.zone().clone();
        s.zone.lighting.set_ambient_of(&zone);
        if !dusk::reaches(&zone.id) {
            return;
        }
        s.enc.shots.clear();
        self.rare_all_anew(s);
        s.combat.rewarded.clear();
        self.forget_hits(s, None);
        if s.is_authority() && !s.zone.awaiting_welcome {
            s.combat.scale_players = 0;
            // (`enc_roll_elites` does it for a zone where nobody is known; an event's foes may be.)
            if s.enemies.values().any(|e| e.bind().known) {
                self.rare_afresh(s);
            }
            self.enc_roll_elites(s);
            s.entity_sends = 0;
        }
    }

    pub(super) fn dusk_on_msg(&mut self, s: &mut Session, msg: ServerMsg) {
        match msg {
            ServerMsg::Dusk { step, by } => {
                let step = step.min(dusk::DARKEST);
                let news = dusk::now() != step;
                self.dusk_apply(s, step);
                if news {
                    self.dusk_said(s, &by);
                }
            }
            ServerMsg::DuskRefused(why) => {
                let text = match why {
                    DuskRefusal::NotYours => {
                        "Only whoever made this world can change how dark it is".to_owned()
                    }
                    DuskRefusal::Fight { name } => {
                        format!("Not now: {name} is in a fight. Try again when it is over")
                    }
                    DuskRefusal::NotKept => {
                        "The server doesn't keep this world now, so it can't change".to_owned()
                    }
                };
                self.station_say(text.clone());
                s.toast(text);
            }
            _ => {}
        }
        self.dusk_page_rebuild();
    }

    /// Tells the player that the world changed.
    fn dusk_said(&mut self, s: &mut Session, by: &str) {
        let st = dusk::step(dusk::now());
        s.enc.hud.banner(&st.name.to_uppercase(), 4.0);
        audio::play(if dusk::now() > 0 {
            "boss_roar"
        } else {
            ev::REST
        });
        s.toast(if dusk::now() == 0 {
            format!("{by} has lit the world again. Every foe starts over")
        } else {
            format!(
                "{by} has made the world darker: {}. Every foe starts over",
                st.name
            )
        });
        if self.dusk_spares() {
            s.toast("Its foes are above your strength now. You lose nothing if you fall");
        }
    }

    // -----------------------------------------------------------------------------------------
    // The page
    // -----------------------------------------------------------------------------------------

    /// Whether the pause menu leads here: once the story is over, and wherever it is dark.
    pub(super) fn dusk_offered(&self) -> bool {
        dusk::now() > 0
            || self.character.bosses_defeated.contains(STORY_ENDS)
            || super::ui_tour::fake(|f| f.dusk)
    }

    /// The last boss has fallen for the first time.
    pub(super) fn dusk_story_over(s: &mut Session, boss: &str) {
        if boss == STORY_ENDS {
            s.toast("Whoever made a world can let it get darker now: Pause, Darker worlds");
        }
    }

    pub(super) fn dusk_page_open(&mut self) {
        if let Some(s) = self.session.take() {
            // (Whether we made this world comes with its page.)
            s.send(ClientMsg::AskWorld);
            self.dusk_no = self.dusk_why_not(&s);
            self.session = Some(s);
        }
        self.open_station_here(Screen::Dusk);
    }

    pub(super) fn dusk_page_rebuild(&mut self) {
        let open = self.rpg.econ.station.as_ref();
        if open.is_some_and(|st| st.screen == Screen::Dusk) {
            self.station_rebuild();
        }
    }

    pub(super) fn dusk_entries(&self, out: &mut Vec<Entry>) {
        out.push(Entry::header("How dark this world is"));
        for n in 0..=dusk::DARKEST {
            let st = dusk::step(n);
            let on = n == dusk::now();
            out.push(
                Entry::new(Key::Dusk(n), st.name, if on { "now" } else { "" }).color(if on {
                    theme::COL_ACCENT
                } else {
                    theme::text()
                }),
            );
        }
    }

    pub(super) fn dusk_lines(&self, n: u8) -> Vec<(String, Color)> {
        let mut out = vec![(dusk::step(n).name.to_owned(), theme::COL_ACCENT)];
        out.extend(dusk::says(n).into_iter().map(|l| (l, theme::text())));
        let me = Strength::of(&self.character);
        if !me.ready(n) {
            out.push((
                format!(
                    "You are Combat {}, in gear of level {}: not strong enough yet. Whoever is below its \
                     strength loses nothing when they fall.",
                    me.combat, me.gear
                ),
                theme::bad(),
            ));
        }
        out.push((
            "Your story, your things and the places you know stay as they are. The Trials and the Sounding \
             don't change."
                .to_owned(),
            theme::dim(),
        ));
        if n != dusk::now()
            && let Some(why) = self.dusk_no
        {
            out.push((why.to_owned(), theme::bad()));
        }
        out
    }

    /// Whether we may change it, or why not. (The server has the last word.)
    fn dusk_why_not(&self, s: &Session) -> Option<&'static str> {
        if s.net.is_some() && !s.store.page.as_ref().is_some_and(|p| p.founder) {
            return Some("Only whoever made this world can change it.");
        }
        if !self.character.bosses_defeated.contains(STORY_ENDS) && dusk::now() == 0 {
            return Some("First the story: beat The Counterpoise.");
        }
        if s.net.is_none() && s.online.target.is_some() {
            return Some("The connection to this world is lost.");
        }
        if s.net.is_none() && Self::dusk_fights(s) {
            return Some("Not in a fight.");
        }
        None
    }

    /// Something that decides about that may have changed: the open page says so.
    pub(super) fn dusk_look(&mut self, s: &Session) {
        let open = self.rpg.econ.station.as_ref();
        if open.is_some_and(|st| st.screen == Screen::Dusk) {
            let why = self.dusk_why_not(s);
            if why != std::mem::replace(&mut self.dusk_no, why) {
                self.dusk_page_rebuild();
            }
        }
    }

    pub(super) fn dusk_actions(&self, n: u8) -> Vec<(String, Act)> {
        if n == dusk::now() || self.dusk_no.is_some() {
            return Vec::new();
        }
        let text = if n > dusk::now() {
            "Let it get darker"
        } else if n == 0 {
            "Light the world again"
        } else {
            "Let it get lighter"
        };
        vec![(text.to_owned(), Act::Dusk(n))]
    }

    /// The player chose `n`.
    pub(super) fn dusk_choose(&mut self, n: u8) -> bool {
        let Some(mut s) = self.session.take() else {
            return false;
        };
        // (Asked again: the connection may have gone since the page was opened.)
        self.dusk_no = self.dusk_why_not(&s);
        if self.dusk_no.is_some() {
            self.session = Some(s);
            self.dusk_page_rebuild();
            return false;
        }
        godot_print!("[dusk] asks for step {n}");
        if s.net.is_some() {
            s.send(ClientMsg::SetDusk { step: n });
        } else {
            self.character.dusk = n;
            self.save_character();
            self.dusk_apply(&mut s, n);
            self.dusk_said(&mut s, "You");
        }
        self.session = Some(s);
        self.dusk_page_rebuild();
        true
    }

    // -----------------------------------------------------------------------------------------
    // In play
    // -----------------------------------------------------------------------------------------

    /// We are in a fight, or in a run that nobody may pull the floor from under.
    fn dusk_fights(s: &Session) -> bool {
        party::in_fight(s.enc.boss_active, s.time - s.combat.last_fight_t)
            || s.enc.mini_seen.is_some()
            || !s.combat.vitals.is_alive()
    }

    pub(super) fn dusk_tick(&mut self, s: &mut Session, dt: f32) {
        if let Some((n, _)) = self.opts.dusk_ask.filter(|(_, t)| s.time >= *t) {
            self.opts.dusk_ask = None;
            godot_print!("[dusk] asks for step {n}");
            if s.net.is_some() {
                s.send(ClientMsg::SetDusk { step: n });
            } else {
                self.dusk_apply(s, n);
            }
        }
        // The server lets nobody change the world while anyone fights.
        s.dusk.look_t -= dt;
        if s.dusk.look_t <= 0.0 && s.my_id.is_some() {
            s.dusk.look_t = 0.25;
            self.dusk_look(s);
            let on = Self::dusk_fights(s);
            if on != s.dusk.fighting {
                s.dusk.fighting = on;
                s.send(ClientMsg::Fighting(on));
            }
        }
        if dusk::now() == 0 || !dusk::reaches(&s.zone.zone_id) {
            return;
        }
        // (What only the dark brings is no rumour any more.)
        let been = &mut self.character.named.dark;
        *been = (*been).max(dusk::now());
        self.dusk_wards(s);
        if s.is_authority() {
            self.dusk_flames(s, dt);
            self.dusk_falls(s, dt);
        }
    }

    /// Every client, from what everybody knows: who stands near a Warding elite.
    fn dusk_wards(&self, s: &mut Session) {
        let wards: Vec<(EntityId, V2)> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().alive() && e.bind().elite() == Elite::Warding)
            .map(|(id, e)| (*id, e.bind().feet()))
            .collect();
        for (id, e) in &mut s.enemies {
            let (at, was, plain) = {
                let e = e.bind();
                let d = e.brain().def;
                (e.feet(), e.brain().warded, !d.is_boss() && !d.is_mini())
            };
            let on = plain
                && wards
                    .iter()
                    .any(|(w, p)| w != id && (*p - at).length() <= dusk::WARD_RADIUS);
            if on != was {
                e.bind_mut().set_warded(on);
            }
        }
    }

    fn dusk_flames(&mut self, s: &mut Session, dt: f32) {
        let hot: Vec<(EntityId, V2)> = s
            .enemies
            .iter()
            .filter(|(_, e)| {
                let e = e.bind();
                e.alive() && e.elite() == Elite::Smouldering && e.brain().mode != Mode::Idle
            })
            .map(|(id, e)| (*id, e.bind().feet()))
            .collect();
        s.dusk
            .flames
            .retain(|id, _| hot.iter().any(|(h, _)| h == id));
        let mut lit = Vec::new();
        for (id, at) in hot {
            if !s.dusk.flames.contains_key(&id) {
                godot_print!("[dusk] e={} burns the floor", id.0);
            }
            let f = s.dusk.flames.entry(id).or_insert((0.0, V2::new(-1e6, 0.0)));
            f.0 -= dt;
            if f.0 <= 0.0 && (f.1 - at).length() >= dusk::FLAME_APART {
                *f = (dusk::FLAME_EVERY, at);
                lit.push((id, at));
            }
        }
        for (id, at) in lit {
            let at = at - V2::new(0.0, 6.0);
            self.enc_fire(s, id, projectile_id("ember_trail"), at, V2::ZERO, 0.35);
        }
    }

    fn dusk_falls(&mut self, s: &mut Session, dt: f32) {
        let boss = s.enemies.iter().find(|(_, e)| {
            let e = e.bind();
            e.is_boss() && e.alive() && e.brain().fight_active()
        });
        let Some(boss) = boss.map(|(id, _)| *id) else {
            s.dusk.falls = Falls::default();
            return;
        };
        // (Whoever waits outside the gate is left alone.)
        let arena = Self::sealed_arena(s);
        let mut feet = Vec::new();
        if s.combat.vitals.is_alive() && s.player.bind().alive() {
            feet.push(s.player.bind().feet());
        }
        feet.extend(s.remotes.values().filter_map(|r| {
            let r = r.bind();
            r.last_state().filter(|st| st.hp > 0).map(|_| r.feet())
        }));
        feet.retain(|p| arena.is_none_or(|a| a.inside(*p)));
        let marks = s.dusk.falls.tick(dt, dusk::now(), &feet);
        if !marks.is_empty() {
            godot_print!("[dusk] the dark falls on {} mark(s)", marks.len());
            audio::play(ev::ENEMY_ATTACK);
        }
        for at in marks {
            let at = at - V2::new(0.0, 14.0);
            self.enc_fire(
                s,
                boss,
                projectile_id("dusk_fall"),
                at,
                V2::ZERO,
                dusk::FALL_WARNS,
            );
        }
    }
}
