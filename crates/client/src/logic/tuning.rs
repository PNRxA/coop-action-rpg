//! Data-driven tunables for combat feel, camera, audio mix and co-op combat.
//!
//! Everything a designer may want to tweak lives in one struct, loaded from
//! `res://data/tuning.json` at startup. Every field has a default (the values below), and the
//! file may contain any subset of them, so a missing or partial file is fine.

use super::stats::WeaponClass;
use serde::{Deserialize, Serialize};

/// Path of the tuning file inside the Godot project.
pub const TUNING_PATH: &str = "res://data/tuning.json";

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub hitstop: HitStopTuning,
    pub shake: ShakeTuning,
    pub camera: CameraTuning,
    pub combat: CombatTuning,
    pub coop: CoopTuning,
    pub feedback: FeedbackTuning,
    pub music: MusicTuning,
}

impl Tuning {
    /// Parses a (possibly partial) tuning file.
    pub fn from_json(src: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(src)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// Short freezes of the attacker and the victim when a hit lands (never a global pause).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HitStopTuning {
    pub hit: f32,
    pub crit: f32,
    pub kill: f32,
    /// Freeze of the local player when they get hurt.
    pub hurt: f32,
}

impl Default for HitStopTuning {
    fn default() -> Self {
        Self {
            hit: 0.055,
            crit: 0.085,
            kill: 0.11,
            hurt: 0.07,
        }
    }
}

/// Trauma-model camera shake: offset = max * trauma^exponent * noise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShakeTuning {
    /// Maximum offset in pixels at trauma 1.
    pub max_offset: f32,
    /// Maximum roll in radians at trauma 1.
    pub max_roll: f32,
    /// Trauma lost per second.
    pub decay: f32,
    /// Noise frequency (Hz-ish).
    pub frequency: f32,
    pub exponent: f32,
    pub hit: f32,
    pub crit: f32,
    pub kill: f32,
    pub hurt: f32,
    pub hard_land: f32,
    /// Remote hits/kills shake the camera this much (scaled by distance).
    pub remote_scale: f32,
}

impl Default for ShakeTuning {
    fn default() -> Self {
        Self {
            max_offset: 7.0,
            max_roll: 0.03,
            decay: 1.8,
            frequency: 24.0,
            exponent: 2.0,
            hit: 0.18,
            crit: 0.32,
            kill: 0.38,
            hurt: 0.5,
            hard_land: 0.14,
            remote_scale: 0.4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraTuning {
    /// Horizontal look-ahead in pixels in the facing direction while moving.
    pub look_ahead: f32,
    /// Look-ahead while standing still.
    pub look_ahead_idle: f32,
    /// How fast the look-ahead offset moves (1/s, exponential).
    pub look_ahead_speed: f32,
    /// Vertical dead zone above / below the anchor, in pixels.
    pub dead_zone_up: f32,
    pub dead_zone_down: f32,
    /// Exponential smoothing rates (1/s).
    pub smoothing_x: f32,
    pub smoothing_y: f32,
    /// Camera centre relative to the feet.
    pub offset_y: f32,
}

impl Default for CameraTuning {
    fn default() -> Self {
        Self {
            look_ahead: 40.0,
            look_ahead_idle: 14.0,
            look_ahead_speed: 2.5,
            dead_zone_up: 36.0,
            dead_zone_down: 10.0,
            smoothing_x: 9.0,
            smoothing_y: 6.0,
            offset_y: -28.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatTuning {
    /// Knockback velocities applied to enemies, per slash direction (x is along facing).
    pub knockback_side: [f32; 2],
    pub knockback_up: [f32; 2],
    pub knockback_down: [f32; 2],
    pub crit_knockback_mul: f32,
    /// An attack pressed this long before the swing cooldown ends still fires.
    pub attack_buffer: f32,
    /// Dashing makes the player invulnerable.
    pub dash_iframes: bool,
    /// A slash that strikes a projectile within this many seconds of the swing's start deflects
    /// it back at the enemies (otherwise it is just struck down).
    pub parry_window: f32,
    /// Damage multiplier of a deflected projectile.
    pub parry_damage_mul: f32,
    /// Charged heavy swing: damage and knockback multipliers.
    pub heavy_damage_mul: f32,
    pub heavy_knock_mul: f32,
    /// A boss's or mini-boss's body against somebody who shoots or casts ([`Self::body_blow`]):
    /// percent of its harm, and of how far it throws.
    pub clear_harm_pct: i32,
    pub clear_knock_pct: i32,
}

impl CombatTuning {
    /// What the body of a boss or mini-boss does to somebody with a weapon of `class` in hand:
    /// (harm, throw). Who fights from afar has nothing to answer it with that close, so it does less
    /// and throws them clear, back to where their weapon works.
    pub fn body_blow(&self, class: Option<WeaponClass>, harm: i32, knock: f32) -> (i32, f32) {
        if !class.is_some_and(|c| c.is_ranged() || c.is_magic()) || harm <= 0 {
            return (harm, knock);
        }
        let harm = (harm * self.clear_harm_pct / 100).max(1);
        (harm, knock * self.clear_knock_pct as f32 / 100.0)
    }
}

impl Default for CombatTuning {
    fn default() -> Self {
        Self {
            knockback_side: [150.0, -90.0],
            knockback_up: [0.0, -190.0],
            knockback_down: [0.0, 130.0],
            crit_knockback_mul: 1.4,
            attack_buffer: 0.15,
            dash_iframes: true,
            parry_window: 0.1,
            parry_damage_mul: 1.5,
            heavy_damage_mul: 2.2,
            heavy_knock_mul: 1.7,
            clear_harm_pct: 75,
            clear_knock_pct: 130,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoopTuning {
    /// Extra enemy HP per additional player (0.6 = +60% per player).
    pub hp_per_player: f32,
    /// Extra enemy damage per additional player.
    pub damage_per_player: f32,
    /// Scaling stops growing past this many players.
    pub max_scaled_players: u32,
    /// Seconds a downed player can be revived before they fully die.
    pub bleed_out: f32,
    /// Seconds a teammate must hold interact to revive.
    pub revive_time: f32,
    /// Max distance (pixels, feet to feet) for reviving.
    pub revive_radius: f32,
    /// Fraction of max HP restored by a revive.
    pub revive_hp: f32,
    /// Delay before a fully dead player respawns at the spawn point.
    pub respawn_delay: f32,
    /// Unacknowledged hits older than this are forgotten (migration replay window).
    pub hit_ledger_ttl: f32,
}

impl Default for CoopTuning {
    fn default() -> Self {
        Self {
            hp_per_player: 0.6,
            damage_per_player: 0.2,
            max_scaled_players: 8,
            bleed_out: 15.0,
            revive_time: 1.5,
            revive_hp: 0.4,
            revive_radius: 30.0,
            respawn_delay: 2.5,
            hit_ledger_ttl: 4.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FeedbackTuning {
    /// Below this fraction of max HP the low-health vignette + heartbeat kick in.
    pub low_health: f32,
    pub heartbeat_interval: f32,
    pub damage_number_life: f32,
    pub damage_number_rise: f32,
    /// Hit flash length (seconds) for enemies and players.
    pub flash_time: f32,
    /// Minimum landing speed (px/s) for a landing sound + dust.
    pub land_min_speed: f32,
    /// Landing speed counted as a "hard" landing (shake).
    pub hard_land_speed: f32,
    /// Seconds between wall-slide dust puffs.
    pub wall_dust_interval: f32,
}

impl Default for FeedbackTuning {
    fn default() -> Self {
        Self {
            low_health: 0.3,
            heartbeat_interval: 1.1,
            damage_number_life: 0.75,
            damage_number_rise: 26.0,
            flash_time: 0.1,
            land_min_speed: 120.0,
            hard_land_speed: 330.0,
            wall_dust_interval: 0.09,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicTuning {
    /// An aggroed/alive enemy within this distance of the local player counts as a threat.
    pub threat_radius: f32,
    /// Threat must persist this long before the combat theme starts.
    pub enter_delay: f32,
    /// Calm must persist this long before going back to exploration.
    pub exit_delay: f32,
    pub crossfade: f32,
    /// Dealing or taking damage counts as combat for this long.
    pub combat_memory: f32,
    /// Overlap when a track wraps at its loop end.
    pub loop_crossfade: f32,
}

impl Default for MusicTuning {
    fn default() -> Self {
        Self {
            threat_radius: 150.0,
            enter_delay: 0.4,
            exit_delay: 5.0,
            crossfade: 1.6,
            combat_memory: 3.0,
            loop_crossfade: 0.6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_falls_back_to_defaults() {
        let t = Tuning::from_json(r#"{ "hitstop": { "hit": 0.2 }, "coop": {} }"#).unwrap();
        assert_eq!(t.hitstop.hit, 0.2);
        assert_eq!(t.hitstop.crit, HitStopTuning::default().crit);
        assert_eq!(t.coop, CoopTuning::default());
        assert_eq!(Tuning::from_json("{}").unwrap(), Tuning::default());
    }

    #[test]
    fn a_boss_brushes_shooters_and_casters_aside() {
        let t = CombatTuning::default();
        for c in WeaponClass::ALL {
            let far = c.is_ranged() || c.is_magic();
            let want = if far { (30, 1.3) } else { (40, 1.0) };
            assert_eq!(t.body_blow(Some(c), 40, 1.0), want, "{c:?}");
        }
        assert_eq!(t.body_blow(None, 40, 1.0), (40, 1.0));
        // Harmless stays harmless, a scratch stays a scratch.
        assert_eq!(t.body_blow(Some(WeaponClass::Bow), 0, 1.0), (0, 1.0));
        assert_eq!(t.body_blow(Some(WeaponClass::Bow), 1, 1.0).0, 1);
    }

    #[test]
    fn roundtrips() {
        let t = Tuning::default();
        assert_eq!(Tuning::from_json(&t.to_json()).unwrap(), t);
    }

    #[test]
    fn committed_tuning_file_parses() {
        let src = include_str!("../../../../godot/data/tuning.json");
        let t = Tuning::from_json(src).expect("godot/data/tuning.json must parse");
        assert!(t.coop.bleed_out > 0.0);
    }
}
