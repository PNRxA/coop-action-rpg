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
        // (Never shorter than the bag was while it had a limit.)
        let n = self.filled().len().max(BAG_SLOTS);
        s.collect_seq(
            self.slots[..n]
                .iter()
                .zip(&self.got)
                .map(|(item, got)| item.as_ref().map(|item| SlotOut { item, got: *got })),
        )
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
        self.got[i] = 0;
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
        for (mut it, got) in slots
            .into_iter()
            .zip(got)
            .filter_map(|(s, g)| Some((s?, g)))
        {
            // (A full stack stays as it is, or two would only change places.)
            if let Some(def) = it.def().filter(|d| it.count < d.max_stack) {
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
        let order = order(
            items.iter().map(|(it, got)| (it, *got)),
            view.sort,
            view.back,
        );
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

/// How a page lists items. The order is remembered for each (`prefs::Lists`); what it shows only until
/// the game is closed: next time it would hide what one finds then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub sort: SortBy,
    /// The other way round.
    pub back: bool,
    #[serde(skip_deserializing)]
    pub show: Show,
}

/// What to say when `name` is dropped. What lies on the floor is each player's own, and goes with the
/// zone: nobody should learn that by laying something down for a friend.
pub fn dropped(name: &str, friends: bool) -> String {
    let how = if friends {
        "Your friends can't see it: trade to give it away"
    } else {
        "It is gone once you leave here"
    };
    format!("Dropped {name}. {how}")
}

impl View {
    /// What to say when a list opens with a filter still on: `shown` of `all` are seen.
    pub fn hides(&self, shown: usize, all: usize) -> Option<String> {
        let n = all.checked_sub(shown).filter(|n| *n > 0)?;
        Some(format!(
            "Shows only {}: {n} more in your bag",
            self.show.name()
        ))
    }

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
type KindKey = (
    u8,
    std::cmp::Reverse<Rarity>,
    i32,
    DefId,
    std::cmp::Reverse<u16>,
);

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
    // (Of two that are alike the one before stays before, turned round too: sorting again changes nothing.)
    keys.sort_by(|a, b| {
        let by = (&a.0, &a.1).cmp(&(&b.0, &b.1));
        if back { by.reverse() } else { by }.then(a.2.cmp(&b.2))
    });
    keys.into_iter().map(|(.., i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{HEARTY_DRAUGHT, RED_TONIC};
    use crate::logic::loot::Rng;

    #[test]
    fn a_drop_says_what_becomes_of_it() {
        assert!(dropped("Riveted Helm", true).contains("trade"));
        assert!(dropped("Riveted Helm", false).contains("gone once you leave"));
    }

    /// A filter still on hid the helmet found since.
    #[test]
    fn a_kept_filter_says_what_it_hides() {
        let view = View {
            show: Show::Weapons,
            ..View::default()
        };
        let said = view.hides(1, 4).unwrap();
        assert!(
            said.contains("Weapons") && said.contains("3 more"),
            "{said}"
        );
        assert_eq!(view.hides(4, 4), None);
        assert_eq!(View::default().hides(0, 0), None);
    }
    use std::collections::BTreeMap;

    const VIEWS: usize = SortBy::ALL.len() * 2 * Show::ALL.len();

    fn view(i: usize) -> View {
        View {
            sort: SortBy::ALL[i % SortBy::ALL.len()],
            back: i / SortBy::ALL.len() % 2 == 1,
            show: Show::ALL[i / SortBy::ALL.len() / 2 % Show::ALL.len()],
        }
    }

    /// Something of every kind, gear in all rarities and levels.
    fn random(rng: &mut Rng) -> Item {
        let defs = [
            101,
            102,
            112,
            201,
            204,
            301,
            401,
            RED_TONIC,
            HEARTY_DRAUGHT,
            951,
            952,
            953,
            1201,
        ];
        let kit = crate::logic::kit::kit_item_defs();
        let n = rng.below((defs.len() + kit.len()) as u32) as usize;
        let mut it = Item::new(
            defs.get(n)
                .copied()
                .unwrap_or_else(|| kit[n - defs.len()].id),
            1,
        );
        let def = it.def().unwrap();
        it.count = 1 + rng.below(u32::from(def.max_stack)) as u16;
        if def.equip_slot().is_some() {
            it.ilvl = 1 + rng.below(60) as u16;
            it.rarity = [Rarity::Common, Rarity::Rare, Rarity::Epic][rng.below(3) as usize];
        }
        it
    }

    /// What there is, however it is stacked.
    fn census(inv: &Inventory) -> BTreeMap<String, u32> {
        let mut m = BTreeMap::new();
        for (_, it) in inv.iter() {
            let mut one = it.clone();
            one.count = 1;
            *m.entry(format!("{one:?}")).or_default() += u32::from(it.count);
        }
        m
    }

    fn well_formed(inv: &Inventory) {
        let last = inv.iter().last().map_or(0, |(i, _)| i + 1);
        assert_eq!(inv.slots.len(), inv.got.len());
        assert!(inv.len() >= BAG_SLOTS && inv.len().is_multiple_of(BAG_COLUMNS));
        assert!(
            inv.len() >= last + FREE_SLOTS,
            "always room behind the last"
        );
        assert!(inv.len() < (last + FREE_SLOTS + BAG_COLUMNS).max(BAG_SLOTS + 1));
        assert!(inv.iter().all(|(_, it)| it.is_valid()));
    }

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
    fn it_grows_and_shrinks() {
        let mut inv = Inventory::default();
        for n in 1..=500 {
            inv.add(Item::new(101, 1)).unwrap();
            assert_eq!(inv.used(), n);
            well_formed(&inv);
        }
        // A slot far back is still there for what was in it a moment ago.
        let it = inv.take(499).unwrap();
        inv.put_at(499, it).unwrap();
        assert!(inv.get(499).is_some());
        for i in 0..499 {
            inv.take(i).unwrap();
            assert_eq!(inv.len(), 512, "nothing moves by itself");
        }
        inv.take(499).unwrap();
        assert_eq!(inv.len(), BAG_SLOTS);
        assert!(inv.put_at(90_000, Item::new(101, 1)).is_ok() && inv.len() == BAG_SLOTS);
        assert!(inv.add(Item::new(60_000, 1)).is_err(), "nobody knows it");
    }

    /// Whatever is done, in whatever order: what goes in comes out, once.
    #[test]
    fn nothing_is_lost_or_doubled() {
        let mut rng = Rng::new(11);
        for _ in 0..40 {
            let mut inv = Inventory::default();
            let mut have: BTreeMap<String, u32> = BTreeMap::new();
            let note = |have: &mut BTreeMap<String, u32>, it: &Item, sign: i64| {
                let mut one = it.clone();
                one.count = 1;
                let n = have.entry(format!("{one:?}")).or_default();
                *n = (i64::from(*n) + sign * i64::from(it.count)) as u32;
                have.retain(|_, n| *n > 0);
            };
            for step in 0..400 {
                let slot = rng.below(inv.len() as u32) as usize;
                match rng.below(8) {
                    0..=3 => {
                        let it = random(&mut rng);
                        note(&mut have, &it, 1);
                        inv.add(it).unwrap();
                    }
                    4 => {
                        if let Some(it) = inv.take(slot) {
                            note(&mut have, &it, -1);
                        }
                    }
                    5 => {
                        if let Some(it) = inv.take_one(slot) {
                            note(&mut have, &it, -1);
                        }
                    }
                    6 => {
                        if let Some(it) = inv.take(slot) {
                            inv.put_at(rng.below(80) as usize, it).unwrap();
                        }
                    }
                    _ if step % 3 == 0 => inv.sort(view(rng.below(VIEWS as u32) as usize)),
                    _ => {
                        let json = serde_json::to_string(&inv).unwrap();
                        let back: Inventory = serde_json::from_str(&json).unwrap();
                        assert_eq!((&back, &back.got), (&inv, &inv.got));
                        inv = back;
                    }
                }
                well_formed(&inv);
                assert_eq!(census(&inv), have);
            }
        }
    }

    #[test]
    fn every_order_both_ways() {
        let mut rng = Rng::new(5);
        let mut inv = Inventory::default();
        for _ in 0..300 {
            inv.add(random(&mut rng)).unwrap();
        }
        let key = |inv: &Inventory, i: usize, by: SortBy| -> (i64, String) {
            let it = inv.get(i).unwrap();
            match by {
                SortBy::Kind => (it.def().unwrap().category().into(), String::new()),
                SortBy::Rarity => (-(it.rarity as i64), String::new()),
                SortBy::Level => (-i64::from(level(it)), String::new()),
                SortBy::Value => (-i64::from(balance().sell_price(it)), String::new()),
                SortBy::Name => (0, it.display_name()),
                SortBy::Newest => (-i64::from(inv.got[i]), String::new()),
            }
        };
        for i in 0..VIEWS {
            let v = view(i);
            let before = census(&inv);
            // The page's order, and the bag laid out in it.
            let shown = inv.view(v);
            let all = inv.iter().filter(|(_, it)| v.show.shows(it)).count();
            assert_eq!(shown.len(), all);
            let mut sorted = inv.clone();
            sorted.sort(v);
            assert_eq!(census(&sorted), before);
            assert!(sorted.used() <= inv.used());
            let laid: Vec<usize> = sorted.iter().map(|(i, _)| i).collect();
            assert_eq!(laid, (0..sorted.used()).collect::<Vec<_>>(), "no gaps");
            for (inv, list) in [(&inv, shown), (&sorted, laid)] {
                for w in list.windows(2) {
                    let (a, b) = (key(inv, w[0], v.sort), key(inv, w[1], v.sort));
                    assert!(if v.back { a >= b } else { a <= b }, "{v:?}: {a:?} {b:?}");
                }
            }
            // Sorting again changes nothing.
            let mut again = sorted.clone();
            again.sort(v);
            assert_eq!(again, sorted, "{v:?}");
        }
        // Each thing is of one kind.
        for (_, it) in inv.iter() {
            assert_eq!(
                Show::ALL.iter().filter(|s| s.shows(it)).count(),
                2,
                "{it:?}"
            );
        }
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
        inv.sort(View::default());
        assert_eq!(inv.get(0).unwrap().def, 101, "weapons first");
        assert_eq!(inv.get(1).unwrap(), &rare, "better rarity first");
        assert_eq!(inv.get(2).unwrap().def, 201);
        assert_eq!(inv.get(3).unwrap().def, RED_TONIC);
        assert_eq!(inv.get(3).unwrap().count, 5);
        assert_eq!(inv.used(), 5);
        assert_eq!(inv.len(), BAG_SLOTS);
    }

    #[test]
    fn the_newest_is_what_came_last_also_after_a_save() {
        let newest = View {
            sort: SortBy::Newest,
            ..Default::default()
        };
        // An old save: nothing has a number, so all of it is old, in the order of kinds.
        let old = r#"[{"def":901,"count":4},{"def":101}]"#;
        let mut inv: Inventory = serde_json::from_str(old).unwrap();
        assert_eq!(inv.view(newest), [1, 0]);
        inv.add(Item::new(204, 1)).unwrap();
        assert_eq!(inv.view(newest)[0], 2);
        inv.add(Item::new(901, 1)).unwrap();
        assert_eq!(inv.view(newest)[0], 0, "a stack is as new as its newest");
        inv.sort(View::default());
        let json = serde_json::to_string(&inv).unwrap();
        let back: Inventory = serde_json::from_str(&json).unwrap();
        let first = back.view(newest)[0];
        assert_eq!(back.get(first).unwrap().def, 901);
        // The versions before read the same list and leave out what they don't know.
        let as_before: Vec<Option<Item>> = serde_json::from_str(&json).unwrap();
        assert_eq!(as_before.iter().flatten().count(), inv.used());
    }

    #[test]
    fn pressing_an_order_twice_turns_it_round() {
        let mut v = View::default();
        v.press(SortBy::Name);
        assert_eq!((v.sort, v.back), (SortBy::Name, false));
        v.press(SortBy::Name);
        assert!(v.back);
        v.press(SortBy::Name);
        assert!(!v.back);
        v.press(SortBy::Name);
        v.press(SortBy::Value);
        assert_eq!((v.sort, v.back), (SortBy::Value, false));
        let round = Show::ALL.iter().fold(Show::All, |s, _| s.next(false));
        assert_eq!((round, Show::All.next(true)), (Show::All, Show::Other));
        let kept = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<View>(&kept).unwrap(), v);
    }

    /// Five thousand stacks: seconds would be a mistake in the way it is done, not a slow machine.
    #[test]
    fn five_thousand_stacks() {
        let mut rng = Rng::new(3);
        let mut inv = Inventory::default();
        let t = std::time::Instant::now();
        while inv.used() < 5000 {
            inv.add(random(&mut rng)).unwrap();
        }
        well_formed(&inv);
        let before = census(&inv);
        for i in 0..VIEWS {
            inv.view(view(i));
        }
        for i in 0..SortBy::ALL.len() {
            inv.sort(view(i));
        }
        assert_eq!(census(&inv), before);
        let json = serde_json::to_string(&inv).unwrap();
        assert_eq!(serde_json::from_str::<Inventory>(&json).unwrap(), inv);
        assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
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
