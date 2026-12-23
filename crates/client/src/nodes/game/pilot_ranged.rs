//! `--pilot` with a ranged weapon or a focus (`--weapon=bow|arbalest|sling|wisplamp|spindle|censer`):
//! the character it plays, what a shooter sees beyond `pilot.rs`'s view, its part of the report.
//! Decisions: `logic/pilot/archer.rs`, `mage.rs`.

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::{EnemyBrain, Mode};
use crate::logic::kit::data::{AbilityKind, kit};
use crate::logic::magic;
use crate::logic::math::{Rect, V2};
use crate::logic::pilot::{Arms, Stats, View, archer, preset};
use crate::logic::ranged;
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
    /// With a focus: of the fight, the glow in the gold, gone out, something lit; how often it
    /// went out.
    bright_t: f32,
    dark_t: f32,
    lit_t: f32,
    gutters: u32,
    dark: bool,
}

impl Habits {
    pub(super) fn watch(&mut self, s: &Session, v: &View, st: &Stats, perch: Option<V2>) {
        let made = match (v.ranged.and_then(|w| ranged::ranged(w.class)), &v.magic) {
            (Some(def), _) => st.shots + if def.draw_to_loose { 0 } else { st.full },
            (None, Some(_)) => st.shots,
            _ => return,
        };
        self.since_shot += v.dt;
        self.since_dash += v.dt;
        let dashing = s.player.bind().controller().is_dashing();
        if dashing {
            self.dashes += u32::from(!self.dashing);
            self.since_dash = 0.0;
        }
        self.dashing = dashing;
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
            if let Some(w) = &v.magic {
                self.bright_t += if !w.dark && w.glow >= w.bright_from {
                    v.dt
                } else {
                    0.0
                };
                self.dark_t += if w.dark { v.dt } else { 0.0 };
                self.lit_t += if w.lights > 0 { v.dt } else { 0.0 };
            }
        }
        let dark = v.magic.as_ref().is_some_and(|w| w.dark);
        self.gutters += u32::from(dark && !self.dark);
        self.dark = dark;
    }

    pub(super) fn report(&self, s: &Session, st: &Stats) {
        let share = |n: u32| n as f32 / self.shots.max(1) as f32;
        let of = |t: f32| t / self.fight_t.max(0.1);
        if let Some(w) = s.magic.state() {
            // (What the casts hit is in the log: `scripts/ranged_report.py`.)
            godot_print!(
                "[pilot] magic: weapon={:?} casts={} specials={} dashes={} evades={} gave_up={} fight_secs={:.0} airborne={:.2} dash_every={:.1} still={:.2} bright={:.2} dark={:.2} lit={:.2} gutters={} gutters_min={:.2}",
                w.class,
                st.shots,
                st.full,
                st.dashes,
                st.evades,
                st.gave_up,
                self.fight_t,
                share(self.airborne),
                self.fight_t / self.dashes.max(1) as f32,
                of(self.still_t),
                of(self.bright_t),
                of(self.dark_t),
                of(self.lit_t),
                self.gutters,
                self.gutters as f32 * 60.0 / self.fight_t.max(1.0)
            );
            return;
        }
        let Some(w) = s.ranged.state() else { return };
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
        let shot = s.ranged.state().map(|w| w.class);
        let class = shot.or(s.magic.state().map(|w| w.class))?;
        let p = self.character.combat();
        let reach = p.weapon.reach / class.params().reach;
        let r = ranged::ranged(class)
            .map(|d| d.range)
            .or(magic::magic(class).map(|d| d.focus.range))
            .map_or(0.0, |r| r * reach)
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
