//! Darker worlds (docs/DUSK.md): what each step of the dark means for the foes of a world.
//!
//! The world's founder sets the step, the server keeps it. Everything here follows from that one number,
//! so all who know it agree. Trials, dives and lodgings don't know it.

use std::collections::BTreeMap;

use coop_protocol::EntityId;

use super::balance::zone_level;
use super::enemy_ai::defs::mix;
use super::enemy_ai::{EnemyDef, catalog};
use super::math::V2;

/// As dark as it gets; 0 is the usual world.
pub const DARKEST: u8 = coop_protocol::store::MAX_DUSK;

/// What one step means. The first row is the usual world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub name: &'static str,
    /// No foe is of a lower level, and foes of high levels go up by `more`.
    pub floor: u16,
    more: u16,
    /// On top of what the level makes of their health and their blows.
    pub hp: f32,
    pub harm: f32,
    /// Bosses' health instead of `hp`.
    pub boss: f32,
    /// Combat level and gear level (the mean of what is worn) somebody should have.
    pub combat: u16,
    pub gear: u16,
    /// Added to the chance that a foe is an elite.
    pub elites: f32,
    /// Percent of the ordinary foes with another one in their place, from elsewhere in the world.
    strays: u32,
    /// Percent on top of the odds of named gear.
    pub luck: u32,
    /// Ambient light left.
    pub light: f32,
    /// Seconds between two falls of the dark in a boss's arena, and how many come one after another.
    falls: (f32, u8),
}

const STEPS: [Step; DARKEST as usize + 1] = [
    Step {
        name: "Lamplight",
        floor: 1,
        more: 0,
        hp: 1.0,
        harm: 1.0,
        boss: 1.0,
        combat: 1,
        gear: 1,
        elites: 0.0,
        strays: 0,
        luck: 100,
        light: 1.0,
        falls: (0.0, 0),
    },
    Step {
        name: "Dusk",
        floor: 54,
        more: 2,
        hp: 1.3,
        harm: 1.3,
        boss: 1.6,
        combat: 45,
        gear: 45,
        elites: 0.06,
        strays: 25,
        luck: 150,
        light: 0.92,
        falls: (13.0, 1),
    },
    Step {
        name: "Nightfall",
        floor: 60,
        more: 4,
        hp: 1.5,
        harm: 1.55,
        boss: 2.1,
        combat: 50,
        gear: 54,
        elites: 0.10,
        strays: 40,
        luck: 200,
        light: 0.84,
        falls: (11.0, 2),
    },
    Step {
        name: "Moonless",
        floor: 66,
        more: 6,
        hp: 1.75,
        harm: 1.85,
        boss: 2.3,
        combat: 50,
        gear: 60,
        elites: 0.14,
        strays: 55,
        luck: 250,
        light: 0.76,
        falls: (10.0, 3),
    },
];

pub fn step(n: u8) -> &'static Step {
    &STEPS[usize::from(n.min(DARKEST))]
}

/// Whether a zone goes by the world's step: not the rooms made for one run, nor lodgings.
pub fn reaches(zone: &str) -> bool {
    !coop_protocol::is_run_zone(zone) && !super::lodge::is_lodge(zone)
}

/// The level of `zone`'s foes in a world of step `n`. Easy places stay easier than hard ones, a little.
pub fn foe_level_at(zone: &str, n: u8) -> u16 {
    let base = zone_level(zone);
    if n == 0 || !reaches(zone) || base <= 1 {
        return base;
    }
    let s = step(n);
    (base + s.more).max(s.floor + base / 11)
}

/// Foes' health and harm on top of their level.
pub fn muls(n: u8) -> (f32, f32) {
    (step(n).hp, step(n).harm)
}

/// The level of what those foes leave behind: never above the last zone's of the usual world, so the dark
/// brings named pieces oftener, and nothing stronger.
pub fn loot_level_at(zone: &str, n: u8) -> u16 {
    let level = foe_level_at(zone, n);
    if reaches(zone) {
        loot_cap(level)
    } else {
        level
    }
}

/// The arena of the last act's boss: nothing in the usual world is of a higher level.
pub const LAST_ARENA: &str = "last_shutter";

/// The same for a foe of `level`.
pub fn loot_cap(level: u16) -> u16 {
    level.min(zone_level(LAST_ARENA))
}

/// Ordinary kinds that may turn up away from home: they need nothing of the place but a floor.
const STRAYS: [&str; 16] = [
    "shellgrub",
    "stonehorn",
    "bloomspitter",
    "anvilback",
    "cinderpot",
    "reelhook",
    "cairnwarden",
    "ballastback",
    "oarsman",
    "brinechoir",
    "thudkin",
    "lacuna",
    "lintelhob",
    "lodehulk",
    "castor",
    "pincushion",
];

pub fn may_stray(def: &EnemyDef) -> bool {
    STRAYS.contains(&def.key.as_str())
}

/// Whether another foe stands in at spawner `id`, where a foe of `kind` lives, and which. `seed`: the
/// zone's for this rest.
pub fn stray(n: u8, seed: u32, id: u32, kind: u16) -> Option<&'static EnemyDef> {
    let h = mix(mix(seed ^ 0xda_2c) ^ id.wrapping_mul(0x9e37_79b9));
    if h % 100 >= step(n).strays {
        return None;
    }
    let key = STRAYS[mix(h ^ 0x57a1) as usize % STRAYS.len()];
    catalog().by_name(key).filter(|d| d.id != kind)
}

/// A Warding elite covers foes this near, and what of a blow gets through to them.
pub const WARD_RADIUS: f32 = 112.0;
pub const WARD_PCT: i32 = 50;
/// A Smouldering elite leaves a flame this often while it moves, and so far from the last one.
pub const FLAME_EVERY: f32 = 0.55;
pub const FLAME_APART: f32 = 20.0;

/// Whether foe `id` at `at` stands near one of `wards`, the Warding elites (not its own ward).
pub fn covered(id: EntityId, at: V2, wards: &[(EntityId, V2)]) -> bool {
    wards
        .iter()
        .any(|(w, p)| *w != id && (*p - at).length() <= WARD_RADIUS)
}

/// The flames Smouldering elites leave where they go: seconds to the next one of each, and where its
/// last one burns.
#[derive(Debug, Clone, Default)]
pub struct Flames(BTreeMap<EntityId, (f32, V2)>);

impl Flames {
    /// `dt` later, with those that are awake at `hot`. Where new flames burn goes into `lit`, who has
    /// just begun to leave them into `new`.
    pub fn tick(
        &mut self,
        dt: f32,
        hot: &[(EntityId, V2)],
        lit: &mut Vec<(EntityId, V2)>,
        new: &mut Vec<EntityId>,
    ) {
        self.0.retain(|id, _| hot.iter().any(|(h, _)| h == id));
        for &(id, at) in hot {
            let f = self.0.entry(id).or_insert_with(|| {
                new.push(id);
                (0.0, V2::new(-1e6, 0.0))
            });
            f.0 -= dt;
            if f.0 <= 0.0 && (f.1 - at).length() >= FLAME_APART {
                *f = (FLAME_EVERY, at);
                lit.push((id, at));
            }
        }
    }
}

/// How long the ground shows where the dark falls.
pub const FALL_WARNS: f32 = 1.15;
/// Between two falls in a row.
const FALL_BEAT: f32 = 0.7;
/// The next one of a row comes where somebody will be, if they go on as they did.
const FALL_AHEAD: f32 = 0.55;

/// The dark that falls in a boss's arena: one mark under every player's feet, and in darker worlds more of
/// them after it, ahead of whoever runs. Standing still is what it punishes.
#[derive(Debug, Clone, Default)]
pub struct Falls {
    t: f32,
    /// Falls of this row to come.
    left: u8,
    last: Vec<V2>,
    apart: f32,
}

impl Falls {
    /// `dt` more of a fight in a world of step `n`, with players standing at `feet` (always in the same
    /// order): where the dark begins to fall now.
    pub fn tick(&mut self, dt: f32, n: u8, feet: &[V2]) -> Vec<V2> {
        let (every, row) = step(n).falls;
        if row == 0 {
            return Vec::new();
        }
        self.t += dt;
        self.apart += dt;
        let due = if self.left > 0 { FALL_BEAT } else { every };
        if self.t < due {
            return Vec::new();
        }
        self.t = 0.0;
        let first = self.left == 0;
        self.left = if first { row - 1 } else { self.left - 1 };
        let ahead = |i: usize, at: V2| match self.last.get(i) {
            Some(was) if !first && self.last.len() == feet.len() => {
                let v = (at.x - was.x) / self.apart.max(0.1);
                V2::new(at.x + v.clamp(-160.0, 160.0) * FALL_AHEAD, at.y)
            }
            _ => at,
        };
        let out = feet
            .iter()
            .enumerate()
            .map(|(i, at)| ahead(i, *at))
            .collect();
        self.last = feet.to_vec();
        self.apart = 0.0;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_ai::kind_id;
    use crate::minis;
    use crate::world::WorldDef;

    fn world() -> WorldDef {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        WorldDef::load_dir(std::path::Path::new(dir)).unwrap()
    }

    #[test]
    fn a_usual_world_is_as_it_was() {
        for z in world().zones.values() {
            assert_eq!(foe_level_at(&z.id, 0), zone_level(&z.id));
        }
        assert_eq!(step(0).luck, 100);
        assert!((0..500).all(|i| stray(0, i, i, 1).is_none()));
        assert!(Falls::default().tick(100.0, 0, &[V2::ZERO]).is_empty());
    }

    #[test]
    fn loot_stops_where_the_usual_world_does() {
        let top = world().zones.keys().map(|z| zone_level(z)).max().unwrap();
        assert_eq!(loot_cap(u16::MAX), top);
        for z in world().zones.values() {
            assert_eq!(loot_level_at(&z.id, 0), zone_level(&z.id));
            assert!(loot_level_at(&z.id, DARKEST) <= top);
        }
    }

    #[test]
    fn every_step_is_harder_everywhere_and_hard_places_stay_harder() {
        for z in world().zones.values().filter(|z| zone_level(&z.id) > 1) {
            for n in 1..=DARKEST {
                let (was, is) = (foe_level_at(&z.id, n - 1), foe_level_at(&z.id, n));
                assert!(is > was, "{} step {n}: {was} -> {is}", z.id);
            }
        }
        for n in 1..=DARKEST {
            let at = |z: &str| foe_level_at(z, n);
            assert!(at("rootwound") < at("sough_arena"));
            assert!(at("sough_arena") < at("great_balance"));
            assert!(at("great_balance") < at(LAST_ARENA));
        }
        // Runs and lodgings have rules of their own, and the town no foes.
        for z in ["hub", "lodge-0"] {
            assert_eq!(foe_level_at(z, DARKEST), zone_level(z));
        }
        let room = crate::sounding::RoomId::first(1, 1).zone_id();
        assert_eq!(foe_level_at(&room, DARKEST), zone_level(&room));
    }

    #[test]
    fn strays_live_on_floors_and_come_oftener_the_darker_it_is() {
        for k in STRAYS {
            let d = catalog().by_name(k).expect(k);
            assert!(minis::walks(d) && may_stray(d), "{k}");
        }
        let share = |n: u8| (0..4000).filter(|i| stray(n, 9, *i, 0).is_some()).count() as u32 / 40;
        for n in 1..=DARKEST {
            assert!(share(n).abs_diff(step(n).strays) <= 3, "{n}: {}", share(n));
        }
        let own = kind_id("shellgrub").unwrap();
        assert!((0..4000).all(|i| stray(3, 9, i, own).is_none_or(|d| d.id != own)));
        // The same for everyone who asks.
        assert_eq!(
            stray(2, 7, 3, 1).map(|d| d.id),
            stray(2, 7, 3, 1).map(|d| d.id)
        );
    }

    #[test]
    fn a_smouldering_foe_burns_the_floor_where_it_goes() {
        let (mut f, id) = (Flames::default(), EntityId(4));
        let run = |f: &mut Flames, speed: f32| {
            let (mut lit, mut new) = (Vec::new(), Vec::new());
            for i in 0..120 {
                let at = V2::new(i as f32 * speed, 0.0);
                f.tick(1.0 / 60.0, &[(id, at)], &mut lit, &mut new);
            }
            (lit, new)
        };
        let (lit, new) = run(&mut f, 1.0);
        assert_eq!(new, [id]);
        assert_eq!(lit.len(), 4, "{lit:?}");
        assert!(lit.windows(2).all(|w| w[1].1.x - w[0].1.x >= FLAME_APART));
        // It falls asleep and wakes again. Where it stands still, one is enough.
        f.tick(0.1, &[], &mut Vec::new(), &mut Vec::new());
        let (lit, new) = run(&mut f, 0.0);
        assert_eq!((lit.len(), new.len()), (1, 1));
    }

    #[test]
    fn a_ward_covers_others_nearby() {
        let wards = [(EntityId(1), V2::ZERO)];
        assert!(covered(EntityId(2), V2::new(WARD_RADIUS, 0.0), &wards));
        assert!(!covered(
            EntityId(2),
            V2::new(WARD_RADIUS + 1.0, 0.0),
            &wards
        ));
        assert!(!covered(EntityId(1), V2::ZERO, &wards));
        assert!(!covered(EntityId(2), V2::ZERO, &[]));
    }

    #[test]
    fn the_dark_falls_where_one_stands_then_where_one_runs() {
        let mut f = Falls::default();
        let mut x = 100.0;
        let mut marks = Vec::new();
        for i in 0..(60 * 14) {
            x += 1.5;
            for m in f.tick(1.0 / 60.0, 2, &[V2::new(x, 50.0)]) {
                marks.push((i, m.x - x));
            }
        }
        assert_eq!(marks.len(), 2, "{marks:?}");
        assert!(marks[0].1.abs() < 1.0);
        assert!(marks[1].1 > 30.0, "{marks:?}");
        // Players come and go in the middle of a row.
        let mut f = Falls::default();
        assert_eq!(f.tick(20.0, 3, &[V2::ZERO, V2::ZERO]).len(), 2);
        assert_eq!(f.tick(1.0, 3, &[V2::new(5.0, 0.0)]), [V2::new(5.0, 0.0)]);
        assert!(f.tick(1.0, 3, &[]).is_empty());
    }

    #[test]
    fn the_fallen_come_back_with_a_rest_in_the_dark_too() {
        use crate::enemy_ai::{EnemyBrain, Rules};
        let def = catalog().by_name("shellgrub").unwrap();
        for n in 0..=DARKEST {
            let mut b = EnemyBrain::with_rules(def, V2::ZERO, 10, Rules::of_dusk(n));
            b.take_hit(1_000_000);
            b.rest();
            assert!(b.rest_pending());
        }
    }
}
