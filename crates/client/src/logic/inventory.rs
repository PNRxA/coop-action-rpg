//! Slots for items, for the bag and for the stash: stacking, moving, sorting, filtering. There is no
//! limit: a few slots at the end are always free ([`FREE_SLOTS`]), and empty ones beyond go again.

use std::collections::HashMap;

use coop_protocol::Rarity;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::balance::balance;
use super::items::{DefId, Item, ItemKind};

/// The fewest slots there are (8 columns x 4 rows in the UI; the whole bag before it had no limit).
pub const BAG_SLOTS: usize = 32;
pub const BAG_COLUMNS: usize = 8;
/// So many slots are free behind the last thing, at least.
pub const FREE_SLOTS: usize = 8;

/// In the save a list of items and `null`s, as it always was. When each came is one more field of the
/// item, `got`, which older versions leave out.
#[derive(Debug, Clone)]
pub struct Inventory {
    slots: Vec<Option<Item>>,
    /// For each slot: the how-manieth arrival its item is (0: from before there were numbers).
    got: Vec<u32>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: vec![None; BAG_SLOTS],
            got: vec![0; BAG_SLOTS],
        }
    }
}

/// The same things in the same places, whenever they came.
impl PartialEq for Inventory {
    fn eq(&self, other: &Self) -> bool {
        self.filled() == other.filled()
    }
}

impl Eq for Inventory {}

#[derive(Serialize)]
struct SlotOut<'a> {
    #[serde(flatten)]
    item: &'a Item,
    #[serde(skip_serializing_if = "is_zero")]
    got: u32,
}

#[derive(Deserialize)]
struct SlotIn {
    #[serde(flatten)]
    item: Item,
    #[serde(default)]
    got: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Serialize for Inventory {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.filled().iter().zip(&self.got).map(|(item, got)| {
            item.as_ref().map(|item| SlotOut { item, got: *got })
        }))
    }
}

impl<'de> Deserialize<'de> for Inventory {
    /// Tolerant: unknown and empty items are dropped.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (slots, got) = Vec::<Option<SlotIn>>::deserialize(d)?
            .into_iter()
            .map(|s| match s.filter(|s| s.item.is_valid()) {
                Some(s) => (Some(s.item), s.got),
                None => (None, 0),
            })
            .unzip();
        let mut inv = Self { slots, got };
        inv.tidy();
        Ok(inv)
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

    /// The slots up to the last thing.
    fn filled(&self) -> &[Option<Item>] {
        let end = self.slots.iter().rposition(Option::is_some);
        &self.slots[..end.map_or(0, |i| i + 1)]
    }

    /// Grows and shrinks to whole rows with [`FREE_SLOTS`] behind the last thing.
    pub(super) fn tidy(&mut self) {
        let n = (self.filled().len() + FREE_SLOTS).next_multiple_of(BAG_COLUMNS);
        self.slots.resize(n.max(BAG_SLOTS), None);
        self.got.resize(self.slots.len(), 0);
    }

    pub fn get(&self, i: usize) -> Option<&Item> {
        self.slots.get(i).and_then(Option::as_ref)
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Item> {
        self.slots.get_mut(i).and_then(Option::as_mut)
    }

    /// (Then [`Self::tidy`].)
    pub(super) fn slots_mut(&mut self) -> &mut [Option<Item>] {
        &mut self.slots
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &Item)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|it| (i, it)))
    }

    /// The first free slot; there always is one.
    pub fn free_slot(&self) -> usize {
        let free = self.slots.iter().position(Option::is_none);
        free.unwrap_or(self.slots.len())
    }

    fn next_got(&self) -> u32 {
        self.got.iter().max().map_or(1, |n| n.saturating_add(1))
    }

    fn set(&mut self, i: usize, item: Item, got: u32) {
        if i >= self.slots.len() {
            self.slots.resize(i + 1, None);
            self.got.resize(i + 1, 0);
        }
        self.slots[i] = Some(item);
        self.got[i] = got;
    }

    /// Adds an item, merging into existing stacks first. It comes back only if this version of the
    /// game doesn't know it.
    pub fn add(&mut self, mut item: Item) -> Result<(), Item> {
        let Some(def) = item.def() else {
            return Err(item);
        };
        let got = self.next_got();
        if def.stackable() {
            for (s, g) in self.slots.iter_mut().zip(&mut self.got) {
                let Some(it) = s else { continue };
                if it.count < def.max_stack && it.stacks_with(&item) {
                    let moved = (def.max_stack - it.count).min(item.count);
                    it.count += moved;
                    item.count -= moved;
                    *g = got;
                    if item.count == 0 {
                        return Ok(());
                    }
                }
            }
        }
        while item.count > 0 {
            let n = item.count.min(def.max_stack.max(1));
            let mut part = item.clone();
            part.count = n;
            item.count -= n;
            self.set(self.free_slot(), part, got);
        }
        self.tidy();
        Ok(())
    }

    /// Puts an item into a specific (empty) slot, or anywhere if that slot is taken.
    pub fn put_at(&mut self, i: usize, item: Item) -> Result<(), Item> {
        // (A slot far behind the end, which has shrunk since: anywhere will do.)
        if self.get(i).is_some() || i > self.slots.len() + BAG_SLOTS || !item.is_valid() {
            return self.add(item);
        }
        let got = self.next_got();
        self.set(i, item, got);
        self.tidy();
        Ok(())
    }

    pub fn take(&mut self, i: usize) -> Option<Item> {
        let it = self.slots.get_mut(i)?.take()?;
        self.tidy();
        Some(it)
    }

    /// Removes one from the stack at `i`.
    pub fn take_one(&mut self, i: usize) -> Option<Item> {
        let it = self.get_mut(i)?;
        if it.count > 1 {
            it.count -= 1;
            let mut one = it.clone();
            one.count = 1;
            Some(one)
        } else {
            self.take(i)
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

    /// Merges stacks and lays everything in the order of `view` (its filter doesn't matter).
    pub fn sort(&mut self, view: View) {
        let got = std::mem::take(&mut self.got);
        let slots = std::mem::take(&mut self.slots);
        let mut items: Vec<(Item, u32)> = Vec::with_capacity(slots.len());
        // Stacks that may take more, by kind.
        let mut open: HashMap<DefId, Vec<usize>> = HashMap::new();
        for (mut it, got) in slots.into_iter().zip(got).filter_map(|(s, g)| Some((s?, g))) {
            if let Some(def) = it.def().filter(|d| d.stackable()) {
                let open = open.entry(it.def).or_default();
                for &i in open.iter() {
                    let (to, when) = &mut items[i];
                    if it.count > 0 && to.count < def.max_stack && to.stacks_with(&it) {
                        let n = (def.max_stack - to.count).min(it.count);
                        to.count += n;
                        it.count -= n;
                        *when = got.max(*when);
                    }
                }
                open.retain(|i| items[*i].0.count < def.max_stack);
                if it.count == 0 {
                    continue;
                }
                open.push(items.len());
            }
            items.push((it, got));
        }
        let order = order(items.iter().map(|(it, got)| (it, *got)), view.sort, view.back);
        let mut items: Vec<Option<(Item, u32)>> = items.into_iter().map(Some).collect();
        for (it, got) in order.into_iter().filter_map(|i| items[i].take()) {
            self.slots.push(Some(it));
            self.got.push(got);
        }
        self.tidy();
    }

    /// The filled slots `view` shows, in its order.
    pub fn view(&self, view: View) -> Vec<usize> {
        let (at, items): (Vec<usize>, Vec<(&Item, u32)>) = self
            .iter()
            .filter(|(_, it)| view.show.shows(it))
            .map(|(i, it)| (i, (it, self.got[i])))
            .unzip();
        let order = order(items.into_iter(), view.sort, view.back);
        order.into_iter().map(|i| at[i]).collect()
    }
}

// ---------------------------------------------------------------------------------------------
// Orders and filters
// ---------------------------------------------------------------------------------------------

/// What a list of items is ordered by. Each begins with what one looks for first ([`Self::says`]);
/// ties are in the order of `Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    /// Equipment by slot, then best first; relics; potions; materials.
    #[default]
    Kind,
    Rarity,
    Level,
    Value,
    Name,
    Newest,
}

impl SortBy {
    pub const ALL: [SortBy; 6] = [
        SortBy::Kind,
        SortBy::Rarity,
        SortBy::Level,
        SortBy::Value,
        SortBy::Name,
        SortBy::Newest,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SortBy::Kind => "Kind",
            SortBy::Rarity => "Rarity",
            SortBy::Level => "Level",
            SortBy::Value => "Value",
            SortBy::Name => "Name",
            SortBy::Newest => "Newest",
        }
    }

    /// The order in words; `back`: turned round.
    pub fn says(self, back: bool) -> &'static str {
        match (self, back) {
            (SortBy::Kind, false) => "weapons first",
            (SortBy::Kind, true) => "materials first",
            (SortBy::Rarity, false) => "rarest first",
            (SortBy::Rarity, true) => "commonest first",
            (SortBy::Level, false) => "highest level first",
            (SortBy::Level, true) => "lowest level first",
            (SortBy::Value, false) => "dearest first",
            (SortBy::Value, true) => "cheapest first",
            (SortBy::Name, false) => "A to Z",
            (SortBy::Name, true) => "Z to A",
            (SortBy::Newest, false) => "newest first",
            (SortBy::Newest, true) => "oldest first",
        }
    }
}

/// Which kinds a list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    #[default]
    All,
    Weapons,
    /// All else one wears, trinkets too.
    Armour,
    Relics,
    /// What one eats and drinks.
    Food,
    Materials,
    /// Lorestones and what teaches a move.
    Other,
}

impl Show {
    pub const ALL: [Show; 7] = [
        Show::All,
        Show::Weapons,
        Show::Armour,
        Show::Relics,
        Show::Food,
        Show::Materials,
        Show::Other,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Show::All => "All",
            Show::Weapons => "Weapons",
            Show::Armour => "Armour",
            Show::Relics => "Relics",
            Show::Food => "Food & tonics",
            Show::Materials => "Materials",
            Show::Other => "Other",
        }
    }

    pub fn shows(self, item: &Item) -> bool {
        self == Show::All
            || item.def().is_some_and(|d| {
                self == match d.kind {
                    ItemKind::Equip { class: Some(_), .. } => Show::Weapons,
                    ItemKind::Equip { .. } => Show::Armour,
                    ItemKind::Relic(_) => Show::Relics,
                    ItemKind::Potion(_) => Show::Food,
                    ItemKind::Material => Show::Materials,
                    ItemKind::Lorestone(_) | ItemKind::Unlock(_) => Show::Other,
                }
            })
    }

    /// The next one (`back`: the one before), round and round.
    #[must_use]
    pub fn next(self, back: bool) -> Self {
        let (n, at) = (Self::ALL.len(), self as usize);
        Self::ALL[(at + if back { n - 1 } else { 1 }) % n]
    }
}

/// How a page lists items; remembered for each (`prefs::Lists`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub sort: SortBy,
    /// The other way round.
    pub back: bool,
    pub show: Show,
}

impl View {
    /// The button of `by`: that order, or the one there is turned round.
    pub fn press(&mut self, by: SortBy) {
        self.back = self.sort == by && !self.back;
        self.sort = by;
    }
}

/// The level that counts for `Level`: the item's own if it is worn, else the one it asks for.
fn level(it: &Item) -> u16 {
    match it.def() {
        Some(d) if d.equip_slot().is_some() => it.ilvl,
        Some(d) => d.level_req,
        None => 0,
    }
}

/// Equipment by slot, then best first; potions; materials. Small numbers first.
type KindKey = (u8, std::cmp::Reverse<Rarity>, i32, DefId, std::cmp::Reverse<u16>);

fn kind_key(it: &Item) -> KindKey {
    use std::cmp::Reverse;
    let def = it.def();
    let worn = def.is_some_and(|d| d.equip_slot().is_some());
    (
        def.map_or(255, super::items::ItemDef::category),
        Reverse(it.rarity),
        // (Nothing else has stats.)
        if worn { -it.power() } else { 0 },
        it.def,
        Reverse(it.count),
    )
}

/// The order of `items` (with the number of their arrival) by `sort`, turned round with `back`: their
/// indices.
pub fn order<'a>(
    items: impl Iterator<Item = (&'a Item, u32)>,
    sort: SortBy,
    back: bool,
) -> Vec<usize> {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum First {
        Num(i64),
        Text(String),
    }
    let mut keys: Vec<(First, KindKey, usize)> = items
        .enumerate()
        .map(|(i, (it, got))| {
            let first = match sort {
                SortBy::Kind => First::Num(0),
                SortBy::Rarity => First::Num(-(it.rarity as i64)),
                SortBy::Level => First::Num(-i64::from(level(it))),
                SortBy::Value => First::Num(-i64::from(balance().sell_price(it))),
                SortBy::Name => First::Text(it.display_name()),
                SortBy::Newest => First::Num(-i64::from(got)),
            };
            (first, kind_key(it), i)
        })
        .collect();
    keys.sort_unstable();
    let order = keys.into_iter().map(|(.., i)| i);
    if back {
        order.rev().collect()
    } else {
        order.collect()
    }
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
