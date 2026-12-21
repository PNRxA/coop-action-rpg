//! The character's kit (saved with the character, save v4): learned abilities and the 3-slot
//! ability bar, worn relics, and movement unlocks (wall jump, double jump).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::ability::SLOTS;
use super::data::{AbilityDef, RELIC_ITEM_BASE, kit};
use super::relic::{RelicBonuses, bonuses};
use crate::logic::items::Item;

/// Movement unlocked by items (levels unlock them too, see `abilities.json` `movement`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Moves {
    pub wall_jump: bool,
    pub double_jump: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KitSave {
    /// Ability ids (`abilities.json`).
    pub learned: BTreeSet<String>,
    /// Ability bar: ability id per slot.
    pub bar: [Option<String>; SLOTS],
    /// Worn relics (items, so they go back to the bag unchanged).
    pub relics: Vec<Item>,
    pub moves: Moves,
}

impl KitSave {
    /// Learns `id`; puts it on the first empty bar slot. False if unknown or already known.
    pub fn learn(&mut self, id: &str) -> bool {
        if kit().ability(id).is_none() || !self.learned.insert(id.to_owned()) {
            return false;
        }
        if !self.bar.iter().any(|s| s.as_deref() == Some(id))
            && let Some(slot) = self.bar.iter_mut().find(|s| s.is_none())
        {
            *slot = Some(id.to_owned());
        }
        true
    }

    /// Learns everything unlocked by reaching `level`; returns the new ability names.
    pub fn sync_level(&mut self, level: u16) -> Vec<String> {
        let mut out = Vec::new();
        for a in &kit().abilities {
            if a.unlock.level.is_some_and(|l| l <= level) && self.learn(&a.id) {
                out.push(a.name.clone());
            }
        }
        out
    }

    /// Puts a learned ability (or nothing) on `slot`; if it is on another slot, they swap.
    pub fn set_slot(&mut self, slot: usize, id: Option<&str>) -> bool {
        if slot >= SLOTS {
            return false;
        }
        match id {
            Some(id) if !self.learned.contains(id) => false,
            Some(id) => {
                let prev = self.bar[slot].take();
                if let Some(other) = self.bar.iter_mut().find(|s| s.as_deref() == Some(id)) {
                    *other = prev;
                }
                self.bar[slot] = Some(id.to_owned());
                true
            }
            None => {
                self.bar[slot] = None;
                true
            }
        }
    }

    pub fn slot_def(&self, slot: usize) -> Option<&'static AbilityDef> {
        self.bar
            .get(slot)?
            .as_deref()
            .and_then(|id| kit().ability(id))
    }

    pub fn relic_nums(&self) -> Vec<u16> {
        self.relics
            .iter()
            .filter_map(|it| it.def.checked_sub(RELIC_ITEM_BASE))
            .collect()
    }

    pub fn bonuses(&self) -> RelicBonuses {
        bonuses(&self.relic_nums())
    }

    pub fn has_wall_jump(&self, level: u16) -> bool {
        self.moves.wall_jump || level >= kit().movement.wall_jump_level
    }

    pub fn has_double_jump(&self, level: u16) -> bool {
        self.moves.double_jump || level >= kit().movement.double_jump_level
    }

    /// After loading / levelling: unknown abilities dropped, bar entries must be learned,
    /// level unlocks applied. Returns relics that no longer fit (to go back to the bag).
    pub fn sanitize(&mut self, level: u16) -> Vec<Item> {
        let cat = kit();
        self.learned.retain(|id| cat.ability(id).is_some());
        for s in &mut self.bar {
            if s.as_ref().is_some_and(|id| !self.learned.contains(id)) {
                *s = None;
            }
        }
        // A bar can't hold the same ability twice.
        for i in 0..SLOTS {
            if self.bar[i].is_some() && self.bar[..i].contains(&self.bar[i]) {
                self.bar[i] = None;
            }
        }
        self.sync_level(level);
        let mut spill = Vec::new();
        self.relics.retain(|it| {
            let ok = it
                .def
                .checked_sub(RELIC_ITEM_BASE)
                .and_then(|n| cat.relic_by_num(n))
                .is_some();
            if !ok {
                spill.push(it.clone());
            }
            ok
        });
        let slots = cat.relic_slots_at(level);
        while self.relics.len() > slots {
            spill.extend(self.relics.pop());
        }
        spill.retain(|it| it.def().is_some());
        spill
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_teach_abilities_and_fill_the_bar() {
        let mut k = KitSave::default();
        assert!(k.sync_level(1).is_empty());
        let got = k.sync_level(6);
        assert!(got.len() >= 3, "{got:?}");
        assert!(k.bar.iter().all(Option::is_some), "bar filled: {:?}", k.bar);
        // Re-syncing teaches nothing new.
        assert!(k.sync_level(6).is_empty());
        assert!(!k.learn("cinder_bolt"));
        assert!(!k.learn("no_such_ability"));
    }

    #[test]
    fn slots_swap_and_require_learning() {
        let mut k = KitSave::default();
        k.learn("cinder_bolt");
        k.learn("barkward");
        assert_eq!(k.bar[0].as_deref(), Some("cinder_bolt"));
        assert_eq!(k.bar[1].as_deref(), Some("barkward"));
        assert!(!k.set_slot(2, Some("moonhook")), "not learned");
        assert!(k.set_slot(0, Some("barkward")));
        assert_eq!(k.bar[0].as_deref(), Some("barkward"));
        assert_eq!(k.bar[1].as_deref(), Some("cinder_bolt"), "swapped");
        assert!(k.set_slot(1, None));
        assert!(k.slot_def(1).is_none());
        assert_eq!(k.slot_def(0).unwrap().id, "barkward");
        assert!(!k.set_slot(9, None));
    }

    #[test]
    fn sanitize_repairs_bad_saves() {
        let mut k = KitSave::default();
        k.learned.insert("gone_ability".into());
        k.bar = [
            Some("gone_ability".into()),
            Some("cinder_bolt".into()),
            Some("cinder_bolt".into()),
        ];
        k.learned.insert("cinder_bolt".into());
        k.relics = vec![
            Item::new(RELIC_ITEM_BASE + 1, 1),
            Item::new(RELIC_ITEM_BASE + 5, 1),
            Item::new(RELIC_ITEM_BASE + 98, 1),
        ];
        let spill = k.sanitize(1);
        assert!(!k.learned.contains("gone_ability"));
        assert_eq!(k.bar[0], None);
        assert_eq!(k.bar[1].as_deref(), Some("cinder_bolt"));
        assert_eq!(k.bar[2], None, "no duplicates");
        // One relic slot at level 1: one worn, one back to the bag, the unknown one dropped.
        assert_eq!(k.relics.len(), 1);
        assert_eq!(spill.len(), 1);
        assert_eq!(spill[0].def, RELIC_ITEM_BASE + 5);
    }

    #[test]
    fn movement_unlocks_by_level_or_item() {
        let mut k = KitSave::default();
        let m = &kit().movement;
        assert!(!k.has_wall_jump(1));
        assert!(k.has_wall_jump(m.wall_jump_level));
        assert!(!k.has_double_jump(m.double_jump_level - 1));
        k.moves.double_jump = true;
        assert!(k.has_double_jump(1));
    }

    #[test]
    fn serde_defaults_for_old_saves() {
        let k: KitSave = serde_json::from_str("{}").unwrap();
        assert_eq!(k, KitSave::default());
        let k: KitSave = serde_json::from_str(r#"{"learned":["cinder_bolt"]}"#).unwrap();
        assert!(k.learned.contains("cinder_bolt"));
    }
}
