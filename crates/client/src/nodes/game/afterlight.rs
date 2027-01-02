//! The afterlight before a boss's hall, and the fights it is lit for (docs/REMATCHES.md).
//!
//! It stands outside the arena's gate (`prop afterlight` in the zone's file) for whoever has beaten the boss,
//! and for everybody while it is lit. What it says goes to the zone as a prop and comes back as the zone's word
//! (`coop_sim::zone_sim::afterlight`), so that a whole party sees the same.

use coop_protocol::{ClientMsg, EntityId, GameEvent};
use coop_sim::zone_sim::afterlight::{LIT, PROP};
use godot::prelude::*;

use super::travel::MenuOpt;
use super::{Game, Session};
use crate::logic::afterlight::{best_line, clock};
use crate::logic::audio::ev;
use crate::logic::enemy_ai::{EnemyDef, catalog};
use crate::logic::interact::{Candidate, Source};
use crate::logic::math::V2;
use crate::nodes::lighting::{self, LightSize};
use crate::nodes::sheet_sprite::{PROPS_MANIFEST, SheetSprite};
use crate::nodes::{audio, gv};

/// A zone that hasn't exchanged its boss by then doesn't know how: its host plays an older version (s).
const ANSWER: f32 = 2.5;

/// What one can do at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    Light,
    Out,
}

/// Of the zone we are in.
#[derive(Default)]
pub(super) struct AfterlightSession {
    at: Option<V2>,
    sprite: Option<SheetSprite>,
    lit: bool,
    /// It was lit so long ago, and its boss is still the other one.
    asked: Option<f32>,
    /// The fight under way began with us in it, at this moment of ours.
    began: Option<f32>,
}

impl Game {
    /// The zone was just built.
    pub(super) fn afterlight_build(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        s.afterlight = AfterlightSession::default();
        let Some(at) = super::giant::spot(s.zone.zone(), PROP) else {
            return;
        };
        if Self::afterlight_boss(s).is_none() {
            return;
        }
        if let Some(mut p) = SheetSprite::new(PROPS_MANIFEST, PROP, "asleep") {
            p.sprite.set_position(gv(at));
            p.sprite.set_z_index(crate::nodes::zone_view::z::DECOR);
            p.sprite.set_visible(false);
            root.add_child(&p.sprite);
            s.afterlight.sprite = Some(p);
        }
        s.afterlight.at = Some(at);
    }

    /// The zone's own boss as it is now, what it counts as, and its afterlit form.
    fn afterlight_boss(s: &Session) -> Option<(EntityId, bool, &'static EnemyDef)> {
        let mut all = s.enemies.iter();
        let (id, e) = all.find(|(id, e)| e.bind().is_boss() && !super::dev::is_dev_enemy(**id))?;
        let d = e.bind().brain().def;
        Some((
            *id,
            d.remembers.is_some(),
            catalog().afterlit(d.counts_as())?,
        ))
    }

    /// Whether it shows for us: to who has beaten the boss, and to everybody while it burns.
    fn afterlight_shows(&self, s: &Session) -> bool {
        let known = |d: &EnemyDef| self.character.bosses_defeated.contains(d.counts_as());
        s.afterlight.at.is_some()
            && (s.afterlight.lit || Self::afterlight_boss(s).is_some_and(|(_, _, d)| known(d)))
    }

    /// How it stands, by the zone's word.
    pub(super) fn afterlight_told(&mut self, s: &mut Session, id: &str, state: u8) -> bool {
        if id != PROP {
            return false;
        }
        let lit = state == LIT;
        if lit == s.afterlight.lit {
            return true;
        }
        s.afterlight.lit = lit;
        // (Somebody else's word may reach us through a host that does nothing with it.)
        s.afterlight.asked = lit.then_some(0.0);
        let (Some(at), Some((eid, _, d))) = (s.afterlight.at, Self::afterlight_boss(s)) else {
            return true;
        };
        godot_print!("[afterlight] {}", if lit { "lit" } else { "out" });
        // (It goes out by itself when its boss falls: the fall says enough.)
        if !s.enemies.get(&eid).is_some_and(|e| e.bind().alive()) {
            return true;
        }
        if lit {
            audio::play_at(ev::CHECKPOINT, at);
            s.toast(format!("The afterlight opens. The {} waits.", d.name));
        } else {
            audio::play_at(ev::TRIAL_LOCK, at);
            s.toast("The afterlight closes. What waits is what is there.");
        }
        true
    }

    pub(super) fn afterlight_candidates(&self, s: &Session, out: &mut Vec<Candidate>) {
        if let Some(at) = s.afterlight.at.filter(|_| self.afterlight_shows(s)) {
            out.push(Candidate::new(Source::Afterlight, 0, at, 14.0).vertical(40.0, 8.0));
        }
    }

    fn afterlight_fights(s: &Session) -> bool {
        Self::afterlight_boss(s)
            .and_then(|(id, ..)| s.enemies.get(&id))
            .is_some_and(|e| e.bind().brain().fight_active())
    }

    fn afterlight_menu(&mut self, s: &mut Session) {
        let Some((_, _, d)) = Self::afterlight_boss(s) else {
            return;
        };
        let usual = catalog().by_name(d.counts_as()).map_or("", |k| &k.name);
        let info = |t: String| (t, MenuOpt::Info);
        let mut opts = Vec::new();
        if Self::afterlight_fights(s) {
            opts.push(info("It is awake. Ask again when it sleeps.".to_owned()));
        } else if s.afterlight.lit {
            opts.push((
                format!("Close it: fight the {usual} as it is now"),
                MenuOpt::Afterlight(Pick::Out),
            ));
            opts.push(info(format!("Open: behind the gate waits the {}", d.name)));
        } else {
            opts.push((
                format!("Open it: fight the {}", d.name),
                MenuOpt::Afterlight(Pick::Light),
            ));
            opts.push(info(format!("Closed: behind the gate waits the {usual}")));
        }
        let wins = self.character.afterlit.of(d.counts_as());
        opts.push(info(best_line(wins)));
        if wins.n == 0 {
            opts.push(info(
                "As it was before it broke: moves nobody has seen in an age.".to_owned(),
            ));
        }
        if s.online() {
            opts.push(info("It counts for everybody here.".to_owned()));
        }
        self.show_list_menu(s, "The Afterlight", opts, 0);
    }

    pub(super) fn afterlight_menu_pick(&mut self, s: &mut Session, pick: Pick) {
        // (The menu was open for a while.)
        if Self::afterlight_fights(s) {
            return s.toast("Too late: it is awake");
        }
        let state = if pick == Pick::Light { LIT } else { 0 };
        s.afterlight.asked = (pick == Pick::Light).then_some(0.0);
        s.send(ClientMsg::Event(GameEvent::PropChanged {
            id: PROP.to_owned(),
            state,
        }));
    }

    pub(super) fn afterlight_tick(&mut self, s: &mut Session, dt: f32) {
        if s.afterlight.at.is_none() {
            return;
        }
        let shows = self.afterlight_shows(s);
        let lit = s.afterlight.lit;
        if let Some(p) = &mut s.afterlight.sprite {
            p.sprite.set_visible(shows);
            p.play(if lit { "lit" } else { "asleep" });
            p.advance(dt);
        }
        if let Some(t) = &mut s.afterlight.asked {
            *t += dt;
            let waited = *t > ANSWER;
            let there = Self::afterlight_boss(s);
            let sleeps = there.and_then(|(id, ..)| s.enemies.get(&id));
            let sleeps = sleeps.is_some_and(|e| e.bind().alive());
            if there.is_some_and(|(_, now, _)| now) {
                s.afterlight.asked = None;
            } else if waited && sleeps {
                s.afterlight.asked = None;
                s.afterlight.lit = false;
                s.toast(
                    "Nothing stirs. Whoever hosts this world plays an older version, which has no afterlight.",
                );
            }
        }
        if s.interact.of(Source::Afterlight).is_some() {
            s.zone.prompt = Some("Up: look into the afterlight");
            if s.interact.pressed_on(Source::Afterlight, 0) {
                self.afterlight_menu(s);
            }
        }
    }

    pub(super) fn afterlight_lights(&self, s: &Session) -> Option<lighting::Source> {
        let at = s.afterlight.at.filter(|_| self.afterlight_shows(s))?;
        let (power, halo, size) = if s.afterlight.lit {
            (0.6, 0.2, LightSize::Medium)
        } else {
            (0.22, 0.08, LightSize::Small)
        };
        Some(
            lighting::Source::new(
                gv(at) + Vector2::new(0.0, -36.0),
                Color::from_rgb(1.0, 0.86, 0.56),
                power,
                size,
            )
            .flicker(0.04)
            .halo(halo),
        )
    }

    // ---- The fight --------------------------------------------------------------------------------

    /// A boss's fight began (`true`) or broke off.
    pub(super) fn afterlight_fight(s: &mut Session, begins: bool) {
        s.afterlight.began = begins.then_some(s.time);
    }

    /// Boss `kind` fell, who was `afterlit`: what the character has of it.
    pub(super) fn afterlight_won(&mut self, s: &mut Session, kind: &str, name: &str) {
        let secs = s.afterlight.began.take().map(|t| s.time - t);
        let players = s.combat.scale_players.max(1);
        let won = self.character.afterlit.won(kind, secs, players);
        let time = won.tenths.map(clock).unwrap_or_default();
        godot_print!(
            "[afterlight] {kind} fell: n={} time={} players={players} first={} record={}",
            self.character.afterlit.of(kind).n,
            if time.is_empty() { "none" } else { &time },
            won.first,
            won.record,
        );
        match (won.tenths, won.record) {
            (Some(_), true) => s.toast(format!("{name} falls in {time}: your best yet.")),
            (Some(_), false) => s.toast(format!("{name} falls in {time}.")),
            _ => s.toast(format!("{name} falls.")),
        }
    }
}
