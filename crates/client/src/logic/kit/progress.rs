//! The character's kit (saved with the character, save v4): learned abilities and the 3-slot
//! ability bar, worn relics, and movement unlocks from items (wall jump, double jump). Skill
//! trees grant abilities and movement too (`logic::skills`); those are `granted` here, not
//! saved, and leave again with a respec.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::ability::SLOTS;
use super::data::{AbilityDef, RELIC_ITEM_BASE, kit};
use super::relic::{RelicBonuses, bonuses};
use crate::logic::items::Item;

/// Movement unlocked by items (or kept from an old save's level; the Vaulting tree unlocks
/// them too).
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
    /// Abilities granted by bought skill-tree nodes (derived, see `Character::sync_kit`).
    #[serde(skip)]
    pub granted: BTreeSet<String>,
}

impl KitSave {
    /// Learned (Lorestone, old save) or granted by a skill tree.
    pub fn knows(&self, id: &str) -> bool {
        self.learned.contains(id) || self.granted.contains(id)
    }

    /// Every ability usable now, learned or granted.
    pub fn known(&self) -> BTreeSet<String> {
        self.learned.union(&self.granted).cloned().collect()
    }

    fn put_on_bar(&mut self, id: &str) {
        if !self.bar.iter().any(|s| s.as_deref() == Some(id))
            && let Some(slot) = self.bar.iter_mut().find(|s| s.is_none())
        {
            *slot = Some(id.to_owned());
        }
    }

    /// Learns `id` for good; puts it on the first empty bar slot. False if unknown or already
    /// learned.
    pub fn learn(&mut self, id: &str) -> bool {
        if kit().ability(id).is_none() || !self.learned.insert(id.to_owned()) {
            return false;
        }
        self.put_on_bar(id);
        true
    }

    /// Sets the tree-granted abilities: new ones go on an empty bar slot, ones no longer known
    /// leave the bar. Returns the names of abilities that became known.
    pub fn set_granted(&mut self, granted: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        let new: BTreeSet<String> = granted
            .iter()
            .filter(|id| kit().ability(id).is_some())
            .cloned()
            .collect();
        let old = std::mem::replace(&mut self.granted, new);
        for id in granted {
            if !old.contains(id) && !self.learned.contains(id) && self.granted.contains(id) {
                self.put_on_bar(id);
                if let Some(a) = kit().ability(id) {
                    out.push(a.name.clone());
                }
            }
        }
        for i in 0..SLOTS {
            if self.bar[i].as_ref().is_some_and(|id| !self.knows(id)) {
                self.bar[i] = None;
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
            Some(id) if !self.knows(id) => false,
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

    /// After loading: unknown abilities dropped, bar entries must be known (`granted` = the
    /// tree's abilities), relics beyond `slots` come off. Returns relics that no longer fit
    /// (to go back to the bag).
    pub fn sanitize(&mut self, granted: &[String], slots: usize) -> Vec<Item> {
        let cat = kit();
        self.learned.retain(|id| cat.ability(id).is_some());
        self.granted = granted
            .iter()
            .filter(|id| cat.ability(id).is_some())
            .cloned()
            .collect();
        for i in 0..SLOTS {
            if self.bar[i].as_ref().is_some_and(|id| !self.knows(id)) {
                self.bar[i] = None;
            }
        }
        // A bar can't hold the same ability twice.
        for i in 0..SLOTS {
            if self.bar[i].is_some() && self.bar[..i].contains(&self.bar[i]) {
                self.bar[i] = None;
            }
        }
        for id in granted {
            if self.granted.contains(id) {
                self.put_on_bar(id);
            }
        }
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
        while self.relics.len() > slots.max(1) {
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
    fn granted_abilities_fill_and_leave_the_bar() {
        let mut k = KitSave::default();
        let got = k.set_granted(&["cinder_bolt".into(), "barkward".into()]);
        assert_eq!(got.len(), 2);
        assert!(k.knows("cinder_bolt") && !k.learned.contains("cinder_bolt"));
        assert_eq!(k.bar[0].as_deref(), Some("cinder_bolt"));
        assert!(
            k.set_granted(&["cinder_bolt".into(), "barkward".into()])
                .is_empty()
        );
        // Respec: gone from the bar; a learned one stays.
        k.learn("moonhook");
        k.set_granted(&[]);
        assert!(!k.knows("cinder_bolt"));
        assert_eq!(k.bar.iter().flatten().count(), 1);
        assert!(k.knows("moonhook"));
        assert!(!k.learn("moonhook"));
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
        let spill = k.sanitize(&[], 1);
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
    fn serde_defaults_for_old_saves() {
        let k: KitSave = serde_json::from_str("{}").unwrap();
        assert_eq!(k, KitSave::default());
        let k: KitSave = serde_json::from_str(r#"{"learned":["cinder_bolt"]}"#).unwrap();
        assert!(k.learned.contains("cinder_bolt"));
    }
}
