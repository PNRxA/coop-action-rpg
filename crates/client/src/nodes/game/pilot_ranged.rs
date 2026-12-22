//! `--pilot` with a ranged weapon (`--weapon=bow|arbalest|sling`): the character it plays, what a
//! shooter sees beyond `pilot.rs`'s view, its part of the report. Decisions:
//! `logic/pilot/archer.rs`.

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::{EnemyBrain, Mode};
use crate::logic::kit::data::{AbilityKind, kit};
use crate::logic::math::{Rect, V2};
use crate::logic::pilot::{Arms, Stats, View, archer, preset};
use crate::logic::ranged::{self, Tune};
use crate::logic::stats::WeaponClass;

/// `X,Y` of `--pilot-perch`.
pub(super) fn perch(arg: Option<String>) -> Option<V2> {
    let v = arg?;
    let (x, y) = v.split_once(',')?;
    Some(V2::new(x.parse().ok()?, y.parse().ok()?))
}

/// How the pilot fights with a ranged weapon, measured: what `balance_model::PLAY` assumes about
/// a person. Counted while a fight is on (a foe awake, or a shot in the last three seconds).
#[derive(Debug, Default)]
pub(super) struct Habits {
    fight_t: f32,
    still_t: f32,
    /// Shots, those loosed in the air, those in the air or just out of a dash.
    shots: u32,
    airborne: u32,
    fleet: u32,
    dashes: u32,
    counted: u32,
    dashing: bool,
    since_shot: f32,
    /// Of the fight, on the perch asked for.
    perched_t: f32,
    since_dash: f32,
}

impl Habits {
    pub(super) fn watch(&mut self, s: &Session, v: &View, st: &Stats, perch: Option<V2>) {
        let Some(def) = v.ranged.and_then(|w| ranged::ranged(w.class)) else {
            return;
        };
        self.since_shot += v.dt;
        self.since_dash += v.dt;
        let dashing = s.player.bind().controller().is_dashing();
        if dashing {
            self.dashes += u32::from(!self.dashing);
            self.since_dash = 0.0;
        }
        self.dashing = dashing;
        let made = st.shots + if def.draw_to_loose { 0 } else { st.full };
        let new = made - self.counted;
        self.counted = made;
        if new > 0 {
            self.since_shot = 0.0;
            self.shots += new;
            let air = !v.on_floor;
            self.airborne += if air { new } else { 0 };
            // (The same half second for every family, to compare.)
            self.fleet += if air || self.since_dash < 0.5 { new } else { 0 };
        }
        if v.foes.iter().any(|f| f.aggro) || self.since_shot < 3.0 {
            self.fight_t += v.dt;
            if perch.is_some_and(|p| archer::perched(v.feet, p)) {
                self.perched_t += v.dt;
            }
            if v.on_floor && v.vel.x.abs() < 5.0 {
                self.still_t += v.dt;
            }
        }
    }

    pub(super) fn report(&self, s: &Session, st: &Stats) {
        let Some(w) = s.ranged.state() else { return };
        let share = |n: u32| n as f32 / self.shots.max(1) as f32;
        godot_print!(
            "[pilot] ranged: weapon={:?} shots={} full={} dashes={} evades={} gave_up={} fight_secs={:.0} airborne={:.2} fleet={:.2} dash_every={:.1} still={:.2} perched={:.2}",
            w.class,
            st.shots,
            st.full,
            st.dashes,
            st.evades,
            st.gave_up,
            self.fight_t,
            share(self.airborne),
            share(self.fleet),
            self.fight_t / self.dashes.max(1) as f32,
            self.still_t / self.fight_t.max(0.1),
            self.perched_t / self.fight_t.max(0.1)
        );
    }
}

impl Game {
    /// The typical character of `level`, with `--weapon` the one who plays that weapon.
    pub(super) fn pilot_typical(&mut self, level: u16) {
        let class = self
            .weapon_class()
            .filter(|_| self.opts.weapon.is_some())
            .unwrap_or(WeaponClass::ShortBlade);
        preset::typical_with(&mut self.character, level, class);
    }

    /// Nothing a shooter would aim at yet: in hiding, or a boss asleep further off than a shot
    /// touches it (one that roars is only waited for).
    pub(super) fn pilot_hidden(&self, b: &EnemyBrain, feet: V2, me: V2) -> bool {
        !b.untouchable() && (!b.shows_itself() || (b.mode != Mode::Intro && !b.shootable(feet, me)))
    }

    /// What a shooter sees around it: the walls in range, how far its abilities get.
    pub(super) fn pilot_arms(&self, s: &Session, me: V2) -> Option<Arms> {
        let class = s.ranged.state()?.class;
        let p = self.character.combat();
        let reach = Tune::new(class, &p, 1.0, 0.0).reach;
        let r = ranged::ranged(class)
            .map_or(0.0, |d| d.range * reach)
            .min(480.0)
            + 20.0;
        let area = Rect::new(me.x - r, me.y - r, r * 2.0, r * 2.0);
        let gates = s
            .zone
            .props
            .as_ref()
            .map(|p| p.closed_gate_rects())
            .unwrap_or_default();
        let mut casts = [0.0; 3];
        for (to, id) in casts.iter_mut().zip(&self.character.kit.bar) {
            let def = id.as_ref().and_then(|id| kit().ability(id));
            *to = def
                .filter(|a| a.kind.is_offensive())
                .map_or(0.0, |a| match a.kind {
                    AbilityKind::Bolt | AbilityKind::Boomerang => a.range,
                    _ => a.radius,
                });
        }
        Some(Arms {
            reach,
            walls: s
                .level
                .solids
                .iter()
                .chain(&gates)
                .filter(|b| b.intersects(&area))
                .copied()
                .collect(),
            casts,
        })
    }
}
