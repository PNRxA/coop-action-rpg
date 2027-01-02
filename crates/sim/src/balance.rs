//! How strong the foes of each zone are.

use std::collections::BTreeMap;
use std::sync::OnceLock;

const LEVELS_JSON: &str = include_str!("../data/zone_levels.json");

/// The level of every zone of the levels (`crates/sim/data/zone_levels.json`).
pub fn zone_levels() -> &'static BTreeMap<String, u16> {
    static L: OnceLock<BTreeMap<String, u16>> = OnceLock::new();
    L.get_or_init(|| serde_json::from_str(LEVELS_JSON).expect("data/zone_levels.json is valid"))
}

/// Level of a zone in the usual world (drives foes, kill XP and loot level). Unknown zones are level 1.
pub fn zone_level(zone: &str) -> u16 {
    if super::sounding::is_room(zone) {
        return super::sounding::LEVEL;
    }
    if super::giant::is_landing(zone) {
        return super::giant::LEVEL;
    }
    // A trial runs at the level its opener chose (their Combat level), carried in its id.
    if let Some(r) = super::trials::RunId::parse(zone) {
        return r.level;
    }
    if let Some(r) = super::haul::HaulId::parse(zone) {
        return r.level;
    }
    zone_levels().get(zone).copied().unwrap_or(1).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_has_a_level() {
        for z in coop_protocol::LEVELS {
            assert!(zone_levels().contains_key(*z), "{z}");
        }
        assert_eq!(zone_levels().len(), coop_protocol::LEVELS.len());
        assert_eq!((zone_level("hub"), zone_level("nowhere")), (1, 1));
        assert_eq!(zone_level("great_balance"), 66);
        let run =
            super::super::trials::RunId::new(super::super::trials::TrialKind::Plates, 3, 37, 0);
        assert_eq!(zone_level(&run.zone_id()), 37);
    }
}
