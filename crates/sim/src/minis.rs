//! Mini-bosses and rare foes in a zone (docs/MINIBOSSES.md): the entity id of a zone's mini-boss, which
//! ordinary foe a rare one stands in for, and when. What they are worth is the game's.

use super::enemy_ai::defs::mix;
use super::enemy_ai::{EnemyDef, catalog};
use super::math::V2;
use super::zone::{TILE, ZoneDef};

/// Entity id of a zone's mini-boss (its spawners count up from 0, world events use 900-911, the
/// developer tools 5000 on).
pub const MINI_ID: u32 = 920;

/// Entering a zone nobody was in, it starts over: no half-fought mini-boss, no hunted rare foe.
pub fn starts_over(def: &EnemyDef) -> bool {
    def.is_mini() || def.is_rare()
}

/// No gate, count or quest waits for this one: a zone's own mini-boss, a rare foe.
pub fn optional(id: u32, def: &EnemyDef) -> bool {
    id == MINI_ID || def.is_rare()
}

/// Chance (percent) that a zone holds a rare foe when it starts afresh or after a rest.
pub const RARE_PCT: u32 = 12;

/// The seed of a zone's rare roll: from the zone's elite seed (shared, `Game::enc_zone_elite_seed`), the
/// zone and how many rests the session has heard of, and from nothing else, so whoever knows these three
/// rolls the same.
pub fn rare_seed(elite_seed: u32, zone: &str, rest: u32) -> u32 {
    let z = zone.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    mix(mix(elite_seed ^ 0x5ea1) ^ z ^ mix(rest.wrapping_mul(0x9e37_79b9) ^ 0x7e57))
}

/// One of the zone's spawners as the rare roll sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub id: u32,
    /// The kind standing (or lying) there now, and the one the zone puts there.
    pub kind: u16,
    pub ordinary: u16,
    /// A rare one may stand in here ([`may_stand_in`]).
    pub open: bool,
    /// It is about to come back (a rest called it), or the zone starts afresh.
    pub back: bool,
}

/// What a fresh start or a rest changes: `(spawner, its new kind)`. Rare ones that come back come
/// back as the ordinary foe, and one of those that come back may be a rare one now, unless a rare one
/// still stands in the zone. `stray`: in a darker world, another ordinary foe may stand there instead.
pub fn recast(
    spots: &[Spot],
    roll: impl FnOnce(&[u32]) -> Option<(u32, &'static EnemyDef)>,
    stray: impl Fn(&Spot) -> Option<&'static EnemyDef>,
) -> Vec<(u32, u16)> {
    let one_stands = spots.iter().any(|s| {
        !s.back && s.kind != s.ordinary && catalog().kind(s.kind).is_some_and(EnemyDef::is_rare)
    });
    let open: Vec<u32> = spots
        .iter()
        .filter(|s| s.back && s.open)
        .map(|s| s.id)
        .collect();
    let rare = if one_stands { None } else { roll(&open) };
    // (Of every kind one stays: a quest may want it.)
    let first = |s: &Spot| {
        let same = spots.iter().filter(|o| o.ordinary == s.ordinary);
        same.map(|o| o.id).min() == Some(s.id)
    };
    spots
        .iter()
        .filter(|s| s.back)
        .filter_map(|s| {
            let kind = rare
                .filter(|(at, _)| *at == s.id)
                .map(|(_, k)| k)
                .or_else(|| stray(s).filter(|_| s.open && !first(s)))
                .map_or(s.ordinary, |k| k.id);
            (kind != s.kind).then_some((s.id, kind))
        })
        .collect()
}

/// Kinds a rare one can stand in for: those that live on a floor.
pub fn walks(def: &EnemyDef) -> bool {
    use super::enemy_ai::Archetype as A;
    matches!(
        def.archetype,
        A::Crawler
            | A::Turret
            | A::Brute
            | A::Guard
            | A::Lobber
            | A::Grappler
            | A::Warden
            | A::Summoner
            | A::Roller
            | A::Duelist
            | A::Mender
            | A::Leaper
            | A::Blinker
            | A::Bearer
            | A::Crusher
            | A::Splicer
            | A::Drifter
            | A::Douser
            | A::Rebounder
            | A::Bristler
            | A::Chimer
    )
}

/// The spawners (by entity id) where a rare one may stand in: an ordinary foe of the zone's own, one of
/// several of its kind (a quest may want the only one), with floor (rock or planks) under it and beside
/// it. Never one a room gate waits for (no gate waits for a rare one, so it would open too early or, with
/// nobody else in the room, never), nor in zones where a gate waits for every foe or a boss lives.
pub fn may_stand_in(zone: &ZoneDef) -> Vec<u32> {
    use super::zone::{Cell, GateTrigger, ObjKind};
    let spawners = zone.enemy_spawners();
    let def = |k: &str| catalog().by_name(k);
    let shut = zone.start
        || zone
            .objects
            .iter()
            .any(|o| o.kind == ObjKind::Gate(GateTrigger::Clear))
        || spawners
            .iter()
            .any(|(e, _)| def(&e.kind).is_some_and(|d| d.is_boss()));
    if shut {
        return Vec::new();
    }
    let awaited = |home: V2| {
        zone.objects.iter().any(|g| match g.kind {
            ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) => {
                super::zone::room_cleared(g.feet(), n, &[(home, false)])
            }
            _ => false,
        })
    };
    let plain = |e: &super::zone::EnemySpawn| !e.elite && !e.summon;
    let several = |kind: &str| {
        let same = spawners.iter().filter(|(o, _)| plain(o) && o.kind == kind);
        same.count() > 1
    };
    spawners
        .iter()
        .enumerate()
        .filter(|(_, (e, feet))| {
            let (x, y) = (
                (feet.x / TILE).floor() as i32,
                (feet.y / TILE).floor() as i32,
            );
            plain(e)
                && several(&e.kind)
                && def(&e.kind).is_some_and(walks)
                && (x - 1..=x + 1).all(|x| zone.solid(x, y) || zone.cell(x, y) == Cell::OneWay)
                && !awaited(*feet)
        })
        .map(|(i, _)| i as u32)
        .collect()
}

/// A place for a mini-boss some way from `from` (test flag `--mini`): floor for five tiles, air for four
/// above it, on about the same height.
pub fn place_near(zone: &ZoneDef, from: V2) -> Option<V2> {
    let (cx, cy) = (
        (from.x / TILE).floor() as i32,
        (from.y / TILE).round() as i32,
    );
    let good = |x: i32, y: i32| {
        (x - 2..=x + 2).all(|x| zone.solid(x, y) && (1..=4).all(|h| !zone.solid(x, y - h)))
    };
    (9..40)
        .flat_map(|d| [cx + d, cx - d])
        .flat_map(|x| (-3..=3).map(move |dy| (x, cy + dy)))
        .find(|(x, y)| (4..zone.width - 4).contains(x) && good(*x, *y))
        .map(|(x, y)| V2::new((x as f32 + 0.5) * TILE, y as f32 * TILE))
}

/// Which spawner's foe is a rare one this time, and which: `spots` are the candidates (entity ids of
/// ordinary foes that stand on a floor), `biome` the zone's. `seed` must differ from session to
/// session and from rest to rest. Only the zone rolls; the players see the kind.
pub fn rare_roll(seed: u32, spots: &[u32], biome: &str) -> Option<(u32, &'static EnemyDef)> {
    let kinds: Vec<&EnemyDef> = catalog()
        .kinds
        .iter()
        .filter(|k| k.ai.rare.as_ref().is_some_and(|r| r.biome == biome))
        .collect();
    let h = mix(seed);
    if spots.is_empty() || kinds.is_empty() || h % 100 >= RARE_PCT {
        return None;
    }
    let at = spots[mix(h ^ 0x51ed) as usize % spots.len()];
    Some((at, kinds[mix(h ^ 0xa11c) as usize % kinds.len()]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_ai::EnemyBrain;

    #[test]
    fn rare_foes_come_now_and_then_and_every_kind_does() {
        for biome in [
            "ruins", "crystal", "foundry", "gale", "tide", "dusk", "eaves",
        ] {
            let hits: Vec<_> = (0..4000u32)
                .filter_map(|s| rare_roll(s, &[2, 5, 9], biome))
                .collect();
            let pct = hits.len() * 100 / 4000;
            assert!((10..=14).contains(&pct), "{biome}: {pct} %");
            let mut kinds: Vec<u16> = hits.iter().map(|(_, k)| k.id).collect();
            kinds.sort_unstable();
            kinds.dedup();
            assert_eq!(kinds.len(), 3, "{biome}");
        }
        assert!((0..500).all(|s| rare_roll(s, &[], "ruins").is_none()));
    }

    #[test]
    fn the_seed_follows_from_world_zone_and_rest_alone() {
        let a = rare_seed(7, "rootwound", 0);
        assert_eq!(a, rare_seed(7, "rootwound", 0));
        assert_ne!(a, rare_seed(8, "rootwound", 0));
        assert_ne!(a, rare_seed(7, "ivy_cistern", 0));
        assert_ne!(a, rare_seed(7, "rootwound", 1));
        // Rest by rest the chance is what it should be, for any world.
        for world in [0, 1, 0xdead_beef] {
            let n = (0..4000)
                .filter(|r| {
                    rare_roll(rare_seed(world, "rootwound", *r), &[1, 2], "ruins").is_some()
                })
                .count();
            assert!((400..=560).contains(&n), "{world}: {n}");
        }
    }

    fn spot(id: u32, kind: u16, back: bool) -> Spot {
        Spot {
            id,
            kind,
            ordinary: 1,
            open: id != 0,
            back,
        }
    }

    fn rare(n: usize) -> &'static EnemyDef {
        let mut all = catalog().kinds.iter().filter(|k| k.ai.rare.is_some());
        all.nth(n).unwrap()
    }

    #[test]
    fn a_rest_turns_the_last_rare_one_back_and_may_bring_another() {
        let r = rare(0);
        // Killed (or gone): it comes back as the ordinary foe.
        let fallen = [spot(1, r.id, true), spot(2, 1, true), spot(3, 1, false)];
        assert_eq!(recast(&fallen, |_| None, |_| None), [(1, 1)]);
        // Another one's turn, among those that come back only.
        let next = rare(1);
        let got = recast(
            &fallen,
            |open| {
                assert_eq!(open, [1, 2]);
                Some((2, next))
            },
            |_| None,
        );
        assert_eq!(got, [(1, 1), (2, next.id)]);
        // The same one again: nothing changes.
        assert_eq!(recast(&fallen, |_| Some((1, r)), |_| None), []);
    }

    #[test]
    fn at_most_one_rare_one_stands_in_a_zone() {
        let r = rare(2);
        let spots = [spot(1, r.id, false), spot(2, 1, true), spot(3, 1, true)];
        assert_eq!(
            recast(&spots, |_| panic!("one stands already"), |_| None),
            []
        );
        // Nobody stands in for a foe that isn't back yet, or where it may not.
        let spots = [spot(0, 1, true), spot(2, 1, false)];
        let none = |open: &[u32]| {
            assert!(open.is_empty());
            None
        };
        recast(&spots, none, |_| None);
    }

    /// Darker worlds: strays stand in where a rare one could, beside it, and go again with a rest.
    #[test]
    fn strays_leave_room_for_a_rare_one() {
        let r = rare(1);
        let stray = catalog().by_name("cinderpot").unwrap();
        let spots = [spot(0, 1, true), spot(1, 1, true), spot(2, 1, true)];
        let got = recast(&spots, |_| Some((1, r)), |_| Some(stray));
        assert_eq!(
            got,
            [(1, r.id), (2, stray.id)],
            "never at 0, which isn't open"
        );
        let got = recast(&spots[1..], |_| None, |_| Some(stray));
        assert_eq!(got, [(2, stray.id)], "one of a kind stays");
        // One of them still standing is no rare one.
        let spots = [spot(1, stray.id, false), spot(2, stray.id, true)];
        let got = recast(&spots, |open| open.first().map(|i| (*i, r)), |_| None);
        assert_eq!(got, [(2, r.id)]);
        let spots = [spot(2, stray.id, true)];
        assert_eq!(recast(&spots, |_| None, |_| None), [(2, 1)]);
    }

    #[test]
    fn rare_ones_stand_in_only_where_they_may() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let world = crate::world::WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        let mut zones = 0;
        use crate::zone::{GateTrigger, ObjKind, room_cleared};
        for z in world.zones.values() {
            let spots = may_stand_in(z);
            // Whatever a room gate waits for stays what it is: whichever foe a rare one stands in for,
            // every gate has the same foes to count as without it.
            for g in &z.objects {
                let ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) = g.kind else {
                    continue;
                };
                for (i, (e, home)) in z.enemy_spawners().iter().enumerate() {
                    let counts = !e.summon && room_cleared(g.feet(), n, &[(*home, false)]);
                    assert!(
                        !(counts && spots.contains(&(i as u32))),
                        "{}: gate {} waits for e={i}",
                        z.id,
                        g.id
                    );
                }
            }
            zones += usize::from(!spots.is_empty());
            let spawners = z.enemy_spawners();
            for i in &spots {
                let (e, _) = &spawners[*i as usize];
                assert!(!e.elite && !e.summon, "{} {i}", z.id);
                assert!(walks(catalog().by_name(&e.kind).unwrap()));
            }
            if z.id.ends_with("_arena") || z.id == "hub" || z.id == "assay_room" {
                assert!(spots.is_empty(), "{}", z.id);
            }
        }
        assert!(zones >= 20, "only {zones} zones can have one");
    }

    /// What a zone picked up from memory makes of a foe's snapshot.
    fn picked_up(b: &EnemyBrain, now: Option<&EnemyDef>) -> EnemyBrain {
        let def = now.map_or(b.def, |d| catalog().kind(d.id).unwrap());
        let mut n = EnemyBrain::new(def, b.home, b.level);
        n.max_hp = b.max_hp;
        n.hp = b.hp;
        if b.alive() {
            n.restore(&b.wire());
            if starts_over(def) {
                let max = n.base_max_hp();
                n.start_over(max);
            }
        } else {
            n.mark_dead();
            n.set_rested(&b.wire());
        }
        n
    }

    #[test]
    fn an_unfinished_fight_is_over_when_a_zone_is_picked_up() {
        use crate::enemy_ai::{Mode, champion};
        for d in catalog().kinds.iter().filter(|k| k.is_mini()) {
            let mut b = EnemyBrain::new(d, V2::ZERO, 10);
            b.rescale(b.max_hp * 2);
            b.take_hit_from(b.max_hp / 3, V2::new(60.0, 0.0));
            b.mode = Mode::Attack;
            (b.meter, b.w, b.r, b.t) = (5, 2, 3, 0.4);
            b.spot = Some(V2::new(80.0, 0.0));
            let n = picked_up(&b, None);
            assert_eq!(
                (n.hp, n.max_hp),
                (n.base_max_hp(), n.base_max_hp()),
                "{}",
                d.key
            );
            assert_eq!((n.phase, n.meter, n.w, n.r), (0, 0, 0, 0), "{}", d.key);
            assert!(
                n.mode == Mode::Idle && n.spot.is_none() && !n.aggro,
                "{}",
                d.key
            );
            assert!(!champion::engaged(&n));
            // Beaten since the last rest: it stays beaten.
            b.take_hit_from(i32::MAX / 200, V2::ZERO);
            b.hp = 0;
            b.mark_dead();
            assert!(!picked_up(&b, None).alive(), "{}", d.key);
            // And back after one.
            assert!(b.rest(), "{}", d.key);
            assert!(picked_up(&b, None).rest_pending(), "{}", d.key);
        }
    }

    #[test]
    fn the_rare_one_standing_in_is_in_the_snapshot() {
        let r = rare(3);
        let mut b = EnemyBrain::new(r, V2::ZERO, 10);
        b.take_hit(10);
        let n = picked_up(&b, Some(r));
        assert_eq!(
            (n.def.id, n.hp),
            (r.id, n.base_max_hp()),
            "there again, and calm"
        );
        // A rest marks it while it lies there, with the kind it will come back as.
        let grub = catalog().by_name("shellgrub").unwrap();
        let mut back = EnemyBrain::new(grub, V2::ZERO, 10);
        back.mark_dead();
        assert!(back.rest());
        let n = picked_up(&back, Some(grub));
        assert!(n.rest_pending() && n.def.id == grub.id);
    }
}
