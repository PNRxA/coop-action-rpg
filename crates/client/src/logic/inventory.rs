//! Bag of item slots: stacking, moving, sorting.

use serde::{Deserialize, Serialize};

use super::items::{DefId, Item};

/// Bag size (8 columns x 4 rows in the UI).
pub const BAG_SLOTS: usize = 32;
pub const BAG_COLUMNS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<Option<Item>>", into = "Vec<Option<Item>>")]
pub struct Inventory {
    slots: Vec<Option<Item>>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: vec![None; BAG_SLOTS],
        }
    }
}

impl From<Vec<Option<Item>>> for Inventory {
    /// Tolerant load: drops unknown/empty items, pads to the bag size, keeps any overflow.
    fn from(mut slots: Vec<Option<Item>>) -> Self {
        for s in &mut slots {
            if s.as_ref().is_some_and(|i| !i.is_valid()) {
                *s = None;
            }
        }
        while slots.len() > BAG_SLOTS && slots.last().is_some_and(Option::is_none) {
            slots.pop();
        }
        if slots.len() < BAG_SLOTS {
            slots.resize(BAG_SLOTS, None);
        }
        Self { slots }
    }
}

impl From<Inventory> for Vec<Option<Item>> {
    fn from(inv: Inventory) -> Self {
        inv.slots
    }
}

impl Inventory {
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.used() == 0
    }

    pub fn used(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    pub fn get(&self, i: usize) -> Option<&Item> {
        self.slots.get(i).and_then(Option::as_ref)
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Item> {
        self.slots.get_mut(i).and_then(Option::as_mut)
    }

    pub(super) fn slots_mut(&mut self) -> &mut [Option<Item>] {
        &mut self.slots
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &Item)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|it| (i, it)))
    }

    /// Whether `item` would fit entirely.
    pub fn can_fit(&self, item: &Item) -> bool {
        let mut left = u32::from(item.count);
        if let Some(def) = item.def() {
            for it in self.slots.iter().flatten() {
                if it.stacks_with(item) {
                    left = left.saturating_sub(u32::from(def.max_stack.saturating_sub(it.count)));
                }
            }
        }
        left == 0 || self.slots.iter().any(Option::is_none)
    }

    /// Adds an item, merging into existing stacks first. On failure returns what didn't fit.
    pub fn add(&mut self, mut item: Item) -> Result<(), Item> {
        let Some(def) = item.def() else {
            return Err(item);
        };
        if def.stackable() {
            for it in self.slots.iter_mut().flatten() {
                if it.stacks_with(&item) && it.count < def.max_stack {
                    let moved = (def.max_stack - it.count).min(item.count);
                    it.count += moved;
                    item.count -= moved;
                    if item.count == 0 {
                        return Ok(());
                    }
                }
            }
        }
        while item.count > 0 {
            let Some(free) = self.slots.iter_mut().find(|s| s.is_none()) else {
                return Err(item);
            };
            let n = item.count.min(def.max_stack.max(1));
            let mut part = item.clone();
            part.count = n;
            item.count -= n;
            *free = Some(part);
        }
        Ok(())
    }

    /// Puts an item into a specific (empty) slot, or anywhere if that slot is taken.
    pub fn put_at(&mut self, i: usize, item: Item) -> Result<(), Item> {
        match self.slots.get_mut(i) {
            Some(s @ None) => {
                *s = Some(item);
                Ok(())
            }
            _ => self.add(item),
        }
    }

    pub fn take(&mut self, i: usize) -> Option<Item> {
        self.slots.get_mut(i).and_then(Option::take)
    }

    /// Removes one from the stack at `i`.
    pub fn take_one(&mut self, i: usize) -> Option<Item> {
        let slot = self.slots.get_mut(i)?;
        let it = slot.as_mut()?;
        if it.count > 1 {
            it.count -= 1;
            let mut one = it.clone();
            one.count = 1;
            Some(one)
        } else {
            slot.take()
        }
    }

    pub fn swap(&mut self, a: usize, b: usize) {
        if a < self.slots.len() && b < self.slots.len() {
            self.slots.swap(a, b);
        }
    }

    pub fn count_of(&self, def: DefId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|i| i.def == def)
            .map(|i| u32::from(i.count))
            .sum()
    }

    pub fn find(&self, def: DefId) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|i| i.def == def))
    }

    /// Merges stacks and orders: equipment by slot, then best first; potions; materials.
    pub fn sort(&mut self) {
        let mut items: Vec<Item> = self.slots.iter_mut().filter_map(Option::take).collect();
        items.sort_by(sort_order);
        let total = self.slots.len();
        self.slots.clear();
        self.slots.resize(total, None);
        for it in items {
            // Cannot fail: merging never needs more slots than before.
            let _ = self.add(it);
        }
    }
}

/// Equipment by slot, then best first; potions; materials.
pub fn sort_order(a: &Item, b: &Item) -> std::cmp::Ordering {
    let category = |it: &Item| it.def().map_or(255, |d| d.category());
    category(a)
        .cmp(&category(b))
        .then(b.rarity.cmp(&a.rarity))
        .then(b.power().cmp(&a.power()))
        .then(a.def.cmp(&b.def))
        .then(b.count.cmp(&a.count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{HEARTY_DRAUGHT, RED_TONIC};
    use coop_protocol::Rarity;

    #[test]
    fn stacks_merge_and_split() {
        let mut inv = Inventory::default();
        inv.add(Item::new(RED_TONIC, 15)).unwrap();
        inv.add(Item::new(RED_TONIC, 10)).unwrap();
        assert_eq!(inv.count_of(RED_TONIC), 25);
        assert_eq!(inv.used(), 2, "20 max per stack");
        assert_eq!(inv.take_one(0).unwrap().count, 1);
        assert_eq!(inv.count_of(RED_TONIC), 24);
    }

    #[test]
    fn full_bag_rejects() {
        let mut inv = Inventory::default();
        for _ in 0..BAG_SLOTS {
            inv.add(Item::new(101, 1)).unwrap();
        }
        assert!(!inv.can_fit(&Item::new(102, 1)));
        assert!(inv.add(Item::new(102, 1)).is_err());
        let taken = inv.take(5).unwrap();
        assert!(inv.can_fit(&taken));
        inv.put_at(5, taken).unwrap();
    }

    #[test]
    fn sort_groups_and_merges() {
        let mut inv = Inventory::default();
        inv.put_at(30, Item::new(RED_TONIC, 2)).unwrap();
        inv.put_at(3, Item::new(HEARTY_DRAUGHT, 1)).unwrap();
        inv.put_at(10, Item::new(RED_TONIC, 3)).unwrap();
        let mut rare = Item::new(201, 1);
        rare.rarity = Rarity::Rare;
        inv.put_at(20, Item::new(201, 1)).unwrap();
        inv.put_at(21, rare.clone()).unwrap();
        inv.put_at(22, Item::new(101, 1)).unwrap();
        inv.sort();
        assert_eq!(inv.get(0).unwrap().def, 101, "weapons first");
        assert_eq!(inv.get(1).unwrap(), &rare, "better rarity first");
        assert_eq!(inv.get(2).unwrap().def, 201);
        assert_eq!(inv.get(3).unwrap().def, RED_TONIC);
        assert_eq!(inv.get(3).unwrap().count, 5);
        assert_eq!(inv.used(), 5);
        assert_eq!(inv.len(), BAG_SLOTS);
    }

    #[test]
    fn tolerant_deserialise() {
        let json = r#"[{"def":101},null,{"def":60000},{"def":901,"count":4}]"#;
        let inv: Inventory = serde_json::from_str(json).unwrap();
        assert_eq!(inv.len(), BAG_SLOTS);
        assert_eq!(inv.used(), 2, "unknown def dropped");
        assert_eq!(inv.count_of(RED_TONIC), 4);
        let back: Inventory = serde_json::from_str(&serde_json::to_string(&inv).unwrap()).unwrap();
        assert_eq!(back, inv);
    }
}
