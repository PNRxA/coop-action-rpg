//! Ranged weapon families (bow, arbalest, sling): their data (`godot/data/ranged.json`), the
//! quiver, aiming and the flight every client simulates. Rules: docs/RANGED.md.
//! Engine-free; the session glue is `nodes/game/ranged.rs`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::stats::WeaponClass;

pub const RANGED_EMBEDDED: &str = include_str!("../../../../godot/data/ranged.json");

/// The full-draw special of a family.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SpecialShot {
    /// Shots loosed at once, `spread_deg` apart.
    pub count: u8,
    pub spread_deg: f32,
    /// Shots it takes from the quiver (as many as there are, at least one).
    pub cost: u8,
    /// Foes each shot goes through before it stops.
    pub pierce: u8,
    pub speed_pct: f32,
    /// Shards thrown where it ends.
    #[serde(default)]
    pub burst_shards: u8,
}

/// How one family draws, shoots and refills.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RangedDef {
    /// Holding attack this long is a full draw (the special).
    pub draw_secs: f32,
    /// Looses when attack is let go, by the draw so far; false: looses on the press.
    pub draw_to_loose: bool,
    /// Damage of a shot loosed without any draw, percent (100 at a full draw).
    pub min_power_pct: i32,
    /// Running speed while drawing, percent.
    pub draw_move_pct: f32,
    /// Launch speed without / at a full draw.
    pub speed: [f32; 2],
    pub gravity: f32,
    pub radius: f32,
    /// Length of the flight path.
    pub range: f32,
    /// Closer than `near`: `near_pct` damage.
    pub near: f32,
    pub near_pct: i32,
    /// From `far` to `range` damage falls to `far_pct`.
    pub far: f32,
    pub far_pct: i32,
    /// From `sweet_from` on: `sweet_pct` damage (0 = no such spot).
    #[serde(default)]
    pub sweet_from: f32,
    #[serde(default)]
    pub sweet_pct: i32,
    pub bounces: u8,
    /// Damage added per bounce, percent.
    pub bounce_damage_pct: i32,
    /// Speed kept by a bounce, percent.
    pub bounce_keep_pct: f32,
    /// Foes an ordinary shot goes through before it stops.
    pub pierce: u8,
    /// Seconds per shot coming back, starting `refill_delay` after the last one left.
    pub refill_secs: f32,
    pub refill_delay: f32,
    /// Half angle of the aim assist's cone.
    pub assist_deg: f32,
    /// Extra damage in the air and for `fleet_secs` after a dash, percent.
    pub fleet_pct: i32,
    pub fleet_secs: f32,
    /// Shots a dash hands back.
    pub dash_refund: u8,
    /// Faster refill while standing still, percent.
    pub still_refill_pct: i32,
    /// Shots a hit after a bounce hands back.
    pub bounce_refund: u8,
    pub special: SpecialShot,
}

static CATALOG: OnceLock<BTreeMap<WeaponClass, RangedDef>> = OnceLock::new();

pub fn parse(text: &str) -> Result<BTreeMap<WeaponClass, RangedDef>, String> {
    let mut raw: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).map_err(|e| format!("ranged.json: {e}"))?;
    WeaponClass::RANGED
        .iter()
        .map(|c| {
            let key = super::skills::data::class_key(*c);
            let v = raw
                .remove(key)
                .ok_or_else(|| format!("ranged.json: no {key}"))?;
            let d = serde_json::from_value(v).map_err(|e| format!("ranged.json {key}: {e}"))?;
            Ok((*c, d))
        })
        .collect()
}

/// Installs the data read from `res://` (once at startup, before [`ranged`]).
pub fn install(text: &str) -> Result<(), String> {
    let _ = CATALOG.set(parse(text)?);
    Ok(())
}

/// A family's data; `None` for melee classes.
pub fn ranged(c: WeaponClass) -> Option<&'static RangedDef> {
    CATALOG
        .get_or_init(|| parse(RANGED_EMBEDDED).expect("embedded ranged.json parses"))
        .get(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ranged_class_has_data() {
        for c in WeaponClass::ALL {
            assert_eq!(ranged(c).is_some(), c.is_ranged(), "{c:?}");
        }
    }
}
