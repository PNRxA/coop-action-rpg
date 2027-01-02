//! What the mini-bosses of the Eaves do to our player: the Good Chair keeps whoever it scooped up, the
//! Tallboy's open drawers are steps. Here too: the Lodger's nest as something to strike, and the sounds that
//! are no move's.

use std::collections::BTreeMap;

use coop_protocol::EntityId;
use godot::classes::StaticBody2D;
use godot::prelude::*;

use super::super::{Game, Session};
use super::deep::Worn;
use crate::logic::enemy_ai::champion::own_eaves::{
    FRONT, NEST, OUT, TOPS, drawers, holds, nest, pinched, rod, rung, until_turn,
};
use crate::logic::enemy_ai::projectile_id;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::nodes::{audio, layers};

/// Whoever is within this of where it shut its wings is in it (px).
const IN_IT: f32 = 40.0;
/// The seat, from its middle to the front.
const SEAT: f32 = 10.0;
/// Pulled onto it this fast.
const PULLED: f32 = 260.0;
/// A pinch, as a share of its blow (percent).
const PINCH_PCT: i32 = 50;
/// The tock of a turn carries this far.
const HEARD: f32 = 420.0;

#[derive(Default)]
pub struct State {
    /// The chair we sit in, and how often it has pinched us.
    seat: Option<(EntityId, u8)>,
    /// Those whose wings are shut, us in it or not.
    shut: BTreeMap<EntityId, bool>,
    /// The drawers of a Tallboy as steps, and how many are out.
    steps: BTreeMap<EntityId, (usize, Worn)>,
    rung: BTreeMap<EntityId, bool>,
    nests: BTreeMap<EntityId, bool>,
    /// Seconds to the next turn of each one that swings.
    turns: BTreeMap<EntityId, f32>,
}

/// The lowest `n` drawers of one that faces `facing`: one-way boards for players alone.
fn boards(parent: &mut Gd<Node2D>, feet: V2, facing: i8, n: usize) -> Worn {
    let mut node = Node2D::new_alloc();
    node.set_position(Vector2::new(feet.x, feet.y));
    for top in &TOPS[..n.min(TOPS.len())] {
        let long = OUT - FRONT;
        let mid = (FRONT + OUT) * 0.5 * f32::from(facing);
        let mut shape = crate::nodes::props::rect_shape([0.0, 0.0, long, 4.0], [long * 0.5, 0.0]);
        shape.set_one_way_collision(true);
        let mut body = StaticBody2D::new_alloc();
        body.set_collision_layer(layers::DUST);
        body.set_collision_mask(0);
        body.set_position(Vector2::new(mid, -top));
        body.add_child(&shape);
        node.add_child(&body);
    }
    parent.add_child(&node);
    Worn(node)
}

impl Game {
    /// In the chair only striking is left to us.
    pub(super) fn minis_eaves_input(s: &Session, input: MoveInput) -> MoveInput {
        if s.minis.eaves.seat.is_none() {
            return input;
        }
        MoveInput {
            x: 0.0,
            jump_pressed: false,
            jump_held: false,
            dash_pressed: false,
            ..input
        }
    }

    pub(super) fn minis_eaves_tick(&mut self, s: &mut Session, _dt: f32) {
        self.chair_tick(s);
        Self::drawers_tick(s);
        Self::nests_tick(s);
        Self::eaves_sounds(s);
    }

    /// Whom it has: whoever was nearest to where it shut its wings. Every client answers that for its own.
    fn chair_tick(&mut self, s: &mut Session) {
        let me = s.player.bind().feet();
        let up = s.combat.vitals.is_alive() && s.player.bind().alive();
        let mut seat = None;
        let mut shut = BTreeMap::new();
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            let Some(p) = holds(b) else {
                continue;
            };
            let had = s.minis.eaves.shut.get(id).copied();
            let mine = had.unwrap_or_else(|| {
                let far = (me - p).length();
                let others = s.remotes.values().map(|r| (r.bind().feet() - p).length());
                up && far < IN_IT && others.fold(f32::MAX, f32::min) >= far
            });
            shut.insert(*id, mine);
            if mine && up {
                let to = e.feet() + V2::new(f32::from(b.facing) * SEAT, 0.0);
                seat = Some((*id, pinched(b), to, b.scale_damage(b.def.attack)));
            }
        }
        s.minis.eaves.shut = shut;
        let was = s.minis.eaves.seat;
        let Some((id, pinches, to, blow)) = seat else {
            if was.is_some() {
                s.minis.eaves.seat = None;
                godot_print!("[mini] out of the chair");
            }
            return;
        };
        if was.is_none() {
            godot_print!("[mini] the chair has us");
            s.toast("Shut in! Strike it from inside.");
        }
        s.minis.eaves.seat = Some((id, pinches));
        let d = to.x - me.x;
        if d.abs() > 4.0 {
            let mut p = s.player.bind_mut();
            let v = V2::new((d * 30.0).clamp(-PULLED, PULLED), 0.0);
            p.controller_mut().impulse(v, 0.02);
        }
        if was.is_some_and(|w| w.0 == id && pinches > w.1) {
            let players = s.combat.scale_players.max(1);
            let raw = (blow * PINCH_PCT / 100).max(1);
            let raw = crate::logic::coop::scaled_damage(raw, players, &s.combat.tuning.coop);
            s.combat.hurt_cause = "pinch";
            self.combat_damage_player_knock(s, raw, to.x, Some(id), 0.0);
        }
    }

    fn drawers_tick(s: &mut Session) {
        let open: Vec<_> = s
            .enemies
            .iter()
            .map(|(id, e)| {
                let e = e.bind();
                (*id, drawers(e.brain()), e.feet(), e.brain().facing)
            })
            .filter(|(_, n, ..)| *n > 0)
            .collect();
        let steps = &mut s.minis.eaves.steps;
        steps.retain(|id, (n, _)| open.iter().any(|o| o.0 == *id && o.1 == *n));
        for (id, n, feet, facing) in open {
            steps
                .entry(id)
                .or_insert_with(|| (n, boards(&mut s.world_root, feet, facing, n)));
        }
    }

    /// A nest is a shot that stands still. Once it is scattered none of it is left to strike.
    fn nests_tick(s: &mut Session) {
        let kind = projectile_id(NEST);
        for k in s.enc.shots.keys() {
            let Some(sh) = s.enc.shots.get(&k).filter(|sh| sh.p.kind == kind) else {
                continue;
            };
            let there = s.enemies.get(&sh.owner).is_some_and(|e| {
                nest(e.bind().brain()).is_some_and(|(p, _)| (p - sh.p.pos).length() < 24.0)
            });
            // (Young ones may be ahead of the state that throws them.)
            if !there && sh.p.age > 0.3 {
                s.enc.shots.remove(&k);
            }
        }
    }

    fn eaves_sounds(s: &mut Session) {
        let me = s.player.bind().feet();
        let clock = s.zone.clock;
        let st = &mut s.minis.eaves;
        let mut turns = BTreeMap::new();
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            let at = e.center();
            let rings = rung(b);
            if rings && st.rung.insert(*id, true) != Some(true) {
                audio::play_at("bellpull_rung", at);
            } else if !rings {
                st.rung.remove(id);
            }
            let has = nest(b).is_some();
            let had = st.nests.insert(*id, has).unwrap_or(has);
            // (Dropped, or scattered.)
            if had != has && b.alive() && b.phase > 0 {
                audio::play_at("housemartlet_drop", at);
            }
            if rod(b).is_some() && b.mode != crate::logic::enemy_ai::Mode::Stunned {
                let left = until_turn(clock);
                let before = st.turns.get(id).copied().unwrap_or(0.0);
                if left > before + 1.0 && before > 0.0 && (at - me).length() < HEARD {
                    audio::play_at("halfpast_tock", at);
                }
                turns.insert(*id, left);
            }
        }
        st.turns = turns;
        let alive = |id: &EntityId| s.enemies.contains_key(id);
        st.nests.retain(|id, _| alive(id));
    }
}
