//! What foes have shot. Every client flies them too, from the same start, and judges what they do to its
//! own player; the zone knows of them for whoever comes in, and for foes that count theirs.

use super::ZoneSim;
use crate::enemy_ai::champion;
use crate::enemy_ai::defs::Own;
use crate::enemy_ai::{projectile_def, projectile_id};
use crate::math::{Rect, V2};
use crate::projectile::{MOST_OF_ONE, Projectile, Step};
use crate::zone::{TILE, ZoneDef};
use coop_protocol::{EntityId, GameEvent, PlayerId, ShotSnap};

/// Steps of the count between two seconds of the clock ([`Shots::new`]).
const A_SECOND: u32 = 1024;

struct Shot {
    seq: u32,
    owner: EntityId,
    p: Projectile,
    /// As it was fired.
    pos: V2,
    vel: V2,
    delay: f32,
    age: f32,
}

pub struct Shots {
    seq: u32,
    /// By their numbers.
    list: Vec<Shot>,
}

/// Rock anywhere in the box.
fn rock(zone: &ZoneDef, r: &Rect) -> bool {
    // (Touching is not enough: `Rect::intersects`.)
    let first = |a: f32| (a / TILE).floor() as i32;
    let last = |b: f32| (b / TILE).ceil() as i32 - 1;
    let (x0, x1) = (first(r.pos.x), last(r.pos.x + r.size.x));
    let (y0, y1) = (first(r.pos.y), last(r.pos.y + r.size.y));
    // (Out of the map there is none. Bounded, for what is far out of it.)
    let (x0, x1) = (x0.max(0), x1.min(zone.width - 1));
    let (y0, y1) = (y0.max(0), y1.min(zone.height - 1));
    (y0..=y1).any(|y| (x0..=x1).any(|x| zone.solid(x, y)))
}

impl Shots {
    /// Whoever hears a zone that was made again in the middle may still see shots of before: their numbers
    /// go on from the clock (`unix`), so none is taken for another.
    pub fn new(unix: u64) -> Self {
        Self {
            seq: (unix as u32).wrapping_mul(A_SECOND),
            list: Vec::new(),
        }
    }

    pub fn snaps(&self) -> Vec<ShotSnap> {
        let snap = |s: &Shot| ShotSnap {
            seq: s.seq,
            owner: s.owner,
            kind: s.p.kind,
            pos: s.pos.arr(),
            vel: s.vel.arr(),
            delay: s.delay,
            age: s.age,
        };
        self.list.iter().map(snap).collect()
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }
}

impl ZoneSim {
    /// `owner` shoots: numbered, told to everybody, and in the air from now on.
    pub(super) fn fire(&mut self, owner: EntityId, kind: u8, pos: V2, vel: V2, delay: f32) {
        let Some(def) = projectile_def(kind) else {
            return;
        };
        // (Nobody would fly any more of them.)
        if self.shots.list.len() >= MOST_OF_ONE {
            return;
        }
        let delay = delay.max(0.0);
        self.shots.seq = self.shots.seq.wrapping_add(1);
        let seq = self.shots.seq;
        self.shots.list.push(Shot {
            seq,
            owner,
            p: Projectile::new(def, pos, vel, delay),
            pos,
            vel,
            delay,
            age: 0.0,
        });
        self.say(GameEvent::ProjectileFired {
            seq,
            owner,
            kind,
            pos: pos.arr(),
            vel: vel.arr(),
            delay,
        });
    }

    /// Somebody says that a shot is gone: it hit them, or they `struck` it out of the air.
    pub(super) fn shot_gone(&mut self, by: PlayerId, seq: u32, struck: bool) {
        if by != PlayerId::ZONE {
            // (Thrown back by a player: their games see to those.)
            return;
        }
        let Some(i) = self.shots.list.iter().position(|s| s.seq == seq) else {
            return;
        };
        let s = self.shots.list.remove(i);
        if struck
            && let Some(f) = self.foes.get_mut(&s.owner)
            && let Some(d) = projectile_def(s.p.kind)
        {
            champion::struck(&mut f.brain, &d.key);
        }
    }

    pub(super) fn shots_tick(&mut self, dt: f32) {
        // Closed gates stop shots like walls (a sealed arena's shockwaves stay inside it).
        let gates = self.terrain.closed_gate_rects();
        let zone = &self.zone;
        self.shots.list.retain_mut(|s| {
            s.age += dt;
            let solid = |r: &Rect| rock(zone, r) || gates.iter().any(|g| g.intersects(r));
            s.p.step_through(dt, solid) == Step::Flying
        });
    }

    /// Foes that pour pools are told where those still burn (x, seconds left).
    pub(super) fn spots_tick(&mut self) {
        for (id, f) in &mut self.foes {
            if f.brain.def.own() != Own::Pools {
                continue;
            }
            let pool = projectile_id("slagwife_pool");
            let spots = &mut f.brain.mini.spots;
            spots.clear();
            let mine = self.shots.list.iter();
            let mine = mine.filter(|s| s.p.kind == pool && s.owner == *id);
            spots.extend(mine.map(|s| {
                let left = s.p.delay.max(0.0) + s.p.life - s.p.age;
                V2::new(s.p.pos.x, left)
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    /// A box meets the same rock cell by cell as in the merged runs every client flies through.
    #[test]
    fn rock_by_cell_is_the_levels_rock() {
        let c = Content::built_in();
        let z = c.zone("rootwound").unwrap();
        let level = crate::level::Level::from_zone(&z);
        let size = level.pixel_size();
        let mut n = 0;
        for i in 0..4000u32 {
            let at = |k: u32, span: f32| {
                let h = crate::enemy_ai::defs::mix(i * 2 + k) % 100_000;
                // (Off the map, and right on the seams, too.)
                (h as f32 / 100_000.0 * (span + 64.0) - 32.0).round()
            };
            let r = Rect::new(at(0, size.x), at(1, size.y), 1.0 + (i % 40) as f32, 8.0);
            let merged = level.solids.iter().any(|s| s.intersects(&r));
            assert_eq!(rock(&z, &r), merged, "{r:?}");
            n += u32::from(merged);
        }
        assert!((400..3600).contains(&n), "{n}");
    }
}
