//! Rules of fighting together that a zone goes by: foes scaled with the number of players, kills
//! numbered so that none counts twice, which foes a snapshot has, a boss's arena.

use std::collections::HashMap;

use coop_protocol::EntityId;

use super::enemy_ai::EnemyDef;
use super::math::V2;
use super::tuning::CoopTuning;
use super::weapon::WeaponClass;

fn effective_players(players: u32, t: &CoopTuning) -> f32 {
    players.clamp(1, t.max_scaled_players.max(1)) as f32
}

/// Enemy max HP for `players` players in the world.
pub fn scaled_max_hp(base: i32, players: u32, t: &CoopTuning) -> i32 {
    let mul = 1.0 + t.hp_per_player * (effective_players(players, t) - 1.0);
    ((base as f32 * mul).round() as i32).max(1)
}

/// The same for a foe of the kind `d`, which may be made for parties in particular (`EnemyDef::party_hp`).
pub fn kind_max_hp(d: &EnemyDef, base: i32, players: u32, t: &CoopTuning) -> i32 {
    let hp_per_player = t.hp_per_player + d.party_hp;
    let t = CoopTuning {
        hp_per_player,
        ..t.clone()
    };
    scaled_max_hp(base, players, &t)
}

/// Enemy damage for `players` players in the world.
pub fn scaled_damage(base: i32, players: u32, t: &CoopTuning) -> i32 {
    let mul = 1.0 + t.damage_per_player * (effective_players(players, t) - 1.0);
    ((base as f32 * mul).round() as i32).max(1)
}

/// Keeps the HP *fraction* when max HP changes. Living enemies stay alive (≥ 1), dead stay dead. (To the nearest
/// point: rounded up, a foe would get better a little each time somebody comes and goes.)
pub fn rescale_hp(hp: i32, old_max: i32, new_max: i32) -> i32 {
    if hp <= 0 {
        return 0;
    }
    if old_max <= 0 {
        return new_max;
    }
    let v = (i64::from(hp) * i64::from(new_max) + i64::from(old_max) / 2) / i64::from(old_max);
    (v as i32).clamp(1, new_max.max(1))
}

pub use coop_protocol::HitStatus;

/// Kill numbering per entity. The zone numbers each death of an entity (1, 2, ...); every
/// client records the numbers it has seen, so a kill is counted exactly once everywhere and a
/// zone made again continues the sequence.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KillBook {
    last: HashMap<EntityId, u32>,
    pub total: u32,
}

impl KillBook {
    /// The zone: number for a new kill of `entity`.
    pub fn next(&mut self, entity: EntityId) -> u32 {
        let n = self.last.get(&entity).copied().unwrap_or(0) + 1;
        self.last.insert(entity, n);
        self.total += 1;
        n
    }

    /// Any client: records a kill reported by the zone. Returns false for a duplicate.
    pub fn observe(&mut self, entity: EntityId, kill_no: u32) -> bool {
        let last = self.last.entry(entity).or_insert(0);
        if kill_no <= *last {
            return false;
        }
        *last = kill_no;
        self.total += 1;
        true
    }

    pub fn kills_of(&self, entity: EntityId) -> u32 {
        self.last.get(&entity).copied().unwrap_or(0)
    }
}

/// Weapon class id sent with `AttackStarted`: 0 = unarmed, else 1 + index in
/// [`WeaponClass::ALL`].
pub fn weapon_class(class: Option<WeaponClass>) -> u8 {
    class
        .and_then(|c| WeaponClass::ALL.iter().position(|x| *x == c))
        .map_or(0, |i| i as u8 + 1)
}

/// Inverse of [`weapon_class`].
pub fn weapon_from_id(id: u8) -> Option<WeaponClass> {
    WeaponClass::ALL
        .get(usize::from(id).checked_sub(1)?)
        .copied()
}

/// Every this many enemy snapshots (15 Hz) one is complete; the others carry only living
/// enemies (protocol v13; snapshots are merged by id). Dead enemies change nothing
/// puppets need between deaths (they count respawns down from the death they saw), and
/// dormant event / boss minions are the bulk of many zones' rosters.
pub const FULL_EVERY: u32 = 15;

/// Whether an enemy goes into snapshot number `send_no`.
pub fn in_snapshot(alive: bool, send_no: u32) -> bool {
    alive || send_no.is_multiple_of(FULL_EVERY)
}

/// A boss arena behind its sealed gate: which side of the gate is inside (where the boss
/// lives). Enemies inside it only see players inside (`Game::combat_enemies`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arena {
    pub gate_x: f32,
    /// -1: the arena is west of the gate, 1: east.
    pub side: f32,
}

impl Arena {
    pub fn new(gate_x: f32, boss_home_x: f32) -> Self {
        Self {
            gate_x,
            side: if boss_home_x < gate_x { -1.0 } else { 1.0 },
        }
    }

    /// On the arena's side of the gate (standing on the gate's own column counts as inside:
    /// the rock over a gate is part of the arena's wall).
    pub fn inside(&self, p: V2) -> bool {
        (p.x - self.gate_x) * self.side > -12.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every boss arena is shut while its gate is (nothing gets over it), with the boss on one
    /// side and the way in on the other.
    #[test]
    fn boss_gates_leave_no_gap() {
        use crate::world::WorldDef;
        use crate::zone::{GateTrigger, ObjKind, TILE};
        let mut arenas = 0;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let world = WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        for z in world.zones.values() {
            for g in &z.objects {
                if !matches!(g.kind, ObjKind::Gate(GateTrigger::Boss)) {
                    continue;
                }
                arenas += 1;
                let (x, y) = g.cell;
                let is_boss = |k: &str| {
                    crate::enemy_ai::kind_id(k)
                        .is_some_and(|id| crate::enemy_ai::enemy_def(id).is_boss())
                };
                let (_, boss) = z
                    .enemy_spawners()
                    .into_iter()
                    .find(|(e, _)| is_boss(&e.kind))
                    .expect("a boss behind the gate");
                let a = Arena::new(g.feet().x, boss.x);
                assert!(a.inside(boss) && !a.inside(z.spawn), "{}", z.id);
                // Every cell open to the boss with the gate's three cells shut.
                let cell = |p: V2| ((p.x / TILE) as i32, ((p.y - 1.0) / TILE) as i32);
                let mut open = vec![cell(boss)];
                let mut seen: std::collections::BTreeSet<_> = open.iter().copied().collect();
                while let Some((cx, cy)) = open.pop() {
                    for n in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
                        let gate = n.0 == x && (y - 2..=y).contains(&n.1);
                        if !gate && !z.solid(n.0, n.1) && seen.insert(n) {
                            open.push(n);
                        }
                    }
                }
                assert!(
                    !seen.contains(&cell(z.spawn)),
                    "{}: a way round the gate",
                    z.id
                );
            }
        }
        assert_eq!(arenas, 6);
    }

    #[test]
    fn dead_enemies_only_in_full_snapshots() {
        assert!(in_snapshot(true, 3));
        assert!(!in_snapshot(false, 3));
        assert!(in_snapshot(false, 0) && in_snapshot(false, FULL_EVERY * 4));
    }

    fn t() -> CoopTuning {
        CoopTuning::default()
    }

    #[test]
    fn scaling_grows_with_players_and_caps() {
        let t = t();
        assert_eq!(scaled_max_hp(24, 1, &t), 24);
        assert_eq!(scaled_max_hp(24, 0, &t), 24, "0 players treated as 1");
        assert_eq!(scaled_max_hp(24, 2, &t), 38);
        assert_eq!(scaled_max_hp(24, 3, &t), 53);
        assert_eq!(
            scaled_max_hp(24, 100, &t),
            scaled_max_hp(24, t.max_scaled_players, &t)
        );
        assert_eq!(scaled_damage(4, 1, &t), 4);
        assert_eq!(scaled_damage(4, 2, &t), 5);
        assert_eq!(scaled_damage(4, 4, &t), 6);
        assert!(scaled_damage(1, 1, &t) >= 1);
    }

    #[test]
    fn rescale_keeps_fraction_and_life() {
        assert_eq!(rescale_hp(12, 24, 48), 24);
        assert_eq!(rescale_hp(24, 24, 38), 38);
        assert_eq!(rescale_hp(1, 53, 24), 1, "never kills");
        assert_eq!(rescale_hp(0, 24, 48), 0, "never revives");
        assert_eq!(rescale_hp(5, 0, 10), 10);
        // Round trip up and down lands close to where it started.
        let up = rescale_hp(17, 24, 38);
        assert!((rescale_hp(up, 38, 24) - 17).abs() <= 1);
        // And stays there, however often somebody comes and goes.
        for hp in 1..=306 {
            let comes_and_goes = |hp, _| rescale_hp(rescale_hp(hp, 306, 191), 191, 306);
            let after = (0..50).fold(hp, comes_and_goes);
            assert!((after - hp).abs() <= 1, "{hp} became {after}");
        }
    }

    #[test]
    fn kill_book_counts_each_kill_once() {
        let mut auth = KillBook::default();
        let mut peer = KillBook::default();
        let e = EntityId(3);
        let n1 = auth.next(e);
        let n2 = auth.next(e);
        assert_eq!((n1, n2), (1, 2));
        assert!(peer.observe(e, 1));
        assert!(!peer.observe(e, 1), "duplicate");
        assert!(peer.observe(e, 2));
        assert_eq!(peer.total, 2);
        // A zone made again continues the numbering.
        assert_eq!(peer.next(e), 3);
    }

    #[test]
    fn weapons_keep_their_ids() {
        assert_eq!(weapon_class(None), 0);
        for c in WeaponClass::ALL {
            assert_eq!(weapon_from_id(weapon_class(Some(c))), Some(c));
        }
        assert_eq!(weapon_from_id(0), None);
        assert_eq!(weapon_from_id(200), None);
    }
}
