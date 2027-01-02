//! What a zone makes of its foes on top of their kind and level: the Sounding's and the trials' numbers,
//! a darker world's. Every brain holds its zone's.

use crate::dusk;
use crate::haul::HaulId;
use crate::sounding::{RoomId, Scaling};
use crate::trials::RunId;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rules {
    pub hp: f32,
    /// What their blows do.
    pub harm: f32,
    /// A boss's health instead of `hp` (no run has one).
    pub boss_hp: f32,
    pub speed: f32,
    /// In a run, whose foes don't answer a rest: seconds until an ordinary one rises again by itself,
    /// infinite for never. `None`: no run.
    pub respawn: Option<f32>,
    /// Test hook (`--respawn=<secs>`): the same out of runs, where otherwise only a rest brings them back.
    pub respawn_hook: Option<f32>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::USUAL
    }
}

impl Rules {
    /// The usual world's.
    pub const USUAL: Self = Self {
        hp: 1.0,
        harm: 1.0,
        boss_hp: 1.0,
        speed: 1.0,
        respawn: None,
        respawn_hook: None,
    };

    /// A room of a dive or a trial.
    pub fn of_room(s: &Scaling) -> Self {
        let mul = |v: f32| if v > 0.0 { v } else { 1.0 };
        Self {
            hp: mul(s.hp_mul),
            harm: mul(s.dmg_mul),
            speed: mul(s.speed_mul),
            respawn: Some(s.respawn.unwrap_or(f32::INFINITY)),
            ..Self::USUAL
        }
    }

    /// A zone of a world of step `n` (docs/DUSK.md): health and harm only. It is no run: the fallen come
    /// back with a rest, as anywhere.
    pub fn of_dusk(n: u8) -> Self {
        let (hp, harm) = dusk::muls(n);
        Self {
            hp,
            harm,
            boss_hp: dusk::step(n).boss,
            ..Self::USUAL
        }
    }

    /// The rules of zone `zone_id` in a world of step `dusk_step`. `scaling`: a run's numbers, if they
    /// aren't those its id stands for.
    pub fn of_zone(
        zone_id: &str,
        dusk_step: u8,
        scaling: Option<&Scaling>,
        respawn_hook: Option<f32>,
    ) -> Self {
        let own = scaling.cloned().or_else(|| {
            let dive = RoomId::parse(zone_id).map(|r| r.scaling());
            let haul = || HaulId::parse(zone_id).map(|r| r.scaling());
            dive.or_else(|| RunId::parse(zone_id).map(|r| r.scaling()))
                .or_else(haul)
        });
        let rules = match own {
            Some(s) => Self::of_room(&s),
            None if dusk::reaches(zone_id) => Self::of_dusk(dusk_step),
            None => Self::USUAL,
        };
        Self {
            respawn_hook: respawn_hook.map(|s| s.max(0.1)),
            ..rules
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{EnemyBrain, catalog};
    use super::*;
    use crate::math::V2;
    use crate::trials::TrialKind;

    fn brain(key: &str, rules: Rules) -> EnemyBrain {
        EnemyBrain::with_rules(catalog().by_name(key).unwrap(), V2::ZERO, 10, rules)
    }

    #[test]
    fn a_zones_rules_follow_from_its_id_and_the_step() {
        let of = |zone: &str, n| Rules::of_zone(zone, n, None, None);
        assert_eq!(of("rootwound", 0), Rules::USUAL);
        assert_eq!(of("rootwound", 2), Rules::of_dusk(2));
        assert_eq!(Rules::of_dusk(0), Rules::default());
        assert_eq!(of("lodge-0", 3), Rules::USUAL);
        // A run knows no dark.
        let dive = RoomId {
            depth: 14,
            ..RoomId::first(3, 1)
        };
        let run = RunId::new(TrialKind::Plates, 1, 20, 0);
        for (id, s) in [
            (dive.zone_id(), dive.scaling()),
            (run.zone_id(), run.scaling()),
        ] {
            assert_eq!(of(&id, 3), Rules::of_room(&s), "{id}");
            assert_eq!(of(&id, 3), of(&id, 0));
            assert!(of(&id, 0).respawn.is_some());
        }
        // Numbers of its own, and the hook.
        let s = Scaling {
            hp_mul: 3.0,
            ..Scaling::NONE
        };
        let r = Rules::of_zone(&dive.zone_id(), 0, Some(&s), Some(0.0));
        assert_eq!((r.hp, r.respawn_hook), (3.0, Some(0.1)));
    }

    #[test]
    fn rules_change_health_harm_speed_and_the_way_back() {
        let usual = brain("shellgrub", Rules::USUAL);
        let harm = |b: &EnemyBrain| b.scale_damage(100);
        let room = Rules {
            hp: 2.0,
            harm: 1.5,
            speed: 1.2,
            respawn: Some(f32::INFINITY),
            ..Rules::USUAL
        };
        let mut b = brain("shellgrub", room);
        assert_eq!((b.max_hp, b.hp), (usual.max_hp * 2, usual.max_hp * 2));
        assert_eq!(harm(&b), (harm(&usual) as f32 * 1.5).round() as i32);
        assert_eq!(b.speed_mul(), 1.2);
        b.take_hit(1_000_000);
        assert!(!b.rest() && b.respawn_secs().is_infinite());
        // Pack Hunters rise again; the hook counts out of runs only, and never for bosses.
        b.rules.respawn = Some(9.0);
        b.rules.respawn_hook = Some(1.0);
        assert_eq!(b.respawn_secs(), 9.0);
        b.rules.respawn = None;
        assert_eq!(b.respawn_secs(), 1.0);
        let boss = brain("colossus", b.rules);
        assert_eq!(Some(boss.respawn_secs()), boss.def.respawn);
        // A boss has a number of its own.
        let calm = brain("colossus", Rules::USUAL).max_hp;
        assert_eq!(brain("colossus", room).max_hp, calm);
        let dark = Rules::of_dusk(3);
        let want = (calm as f32 * dark.boss_hp).round() as i32;
        assert_eq!(brain("colossus", dark).max_hp, want);
        // Two zones at once, each with its own.
        assert_eq!(brain("shellgrub", Rules::USUAL).max_hp, usual.max_hp);
        let mut late = usual.clone();
        late.set_rules(room);
        assert_eq!((late.max_hp, late.hp), (usual.max_hp * 2, usual.max_hp * 2));
    }
}
