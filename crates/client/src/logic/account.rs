//! The account save: things shared by all of a player's characters on this machine — the stash
//! (items + coins), the compendium, and cosmetic/title unlocks. One versioned JSON file next to
//! the character profile directory (`characters.account.json` for `characters/`), written
//! atomically; loading is tolerant like the character save (missing fields default, unknown
//! fields and unknown item ids are dropped, newer versions refused).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use coop_protocol::Slot;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::character::{Character, SaveError};
use super::compendium::{Compendium, DEFAULT_TITLE, MILESTONES, Milestone, Reward};
use super::cosmetics;
use super::inventory::sort_order;
use super::items::{Item, ItemKind};

pub const ACCOUNT_VERSION: u32 = 1;
/// Stash size before milestone rows.
pub const STASH_BASE_SLOTS: usize = 40;
pub const STASH_ROW: usize = 8;

/// Personal storage: a list of item slots (grows with milestone rewards).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Vec<Option<Item>>", into = "Vec<Option<Item>>")]
pub struct Stash {
    slots: Vec<Option<Item>>,
}

impl From<Vec<Option<Item>>> for Stash {
    fn from(mut slots: Vec<Option<Item>>) -> Self {
        for s in &mut slots {
            if s.as_ref().is_some_and(|i| !i.is_valid()) {
                *s = None;
            }
        }
        Self { slots }
    }
}

impl From<Stash> for Vec<Option<Item>> {
    fn from(s: Stash) -> Self {
        s.slots
    }
}

impl Stash {
    /// Makes sure there are `cap` slots (never drops items).
    pub fn ensure(&mut self, cap: usize) {
        if self.slots.len() < cap {
            self.slots.resize(cap, None);
        }
    }

    /// Slots it had to grow beyond `cap` ([`Self::add_beyond`]) go once they are empty.
    fn trim(&mut self, cap: usize) {
        while self.slots.len() > cap && self.slots.last().is_some_and(Option::is_none) {
            self.slots.pop();
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.used() == 0
    }

    pub fn used(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    pub fn get(&self, i: usize) -> Option<&Item> {
        self.slots.get(i).and_then(Option::as_ref)
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &Item)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|it| (i, it)))
    }

    pub fn take(&mut self, i: usize) -> Option<Item> {
        self.slots.get_mut(i).and_then(Option::take)
    }

    /// The filled slots in the order of a sorted bag (a list of dozens in the order they were
    /// put in could not be read).
    pub fn sorted(&self) -> Vec<(usize, &Item)> {
        let mut v: Vec<_> = self.iter().collect();
        v.sort_by(|a, b| sort_order(a.1, b.1));
        v
    }

    /// How many more of `item` fit.
    pub fn room(&self, item: &Item) -> u32 {
        let Some(def) = item.def() else { return 0 };
        let max = u32::from(def.max_stack.max(1));
        self.slots
            .iter()
            .map(|s| match s {
                None => max,
                Some(it) if def.stackable() && it.stacks_with(item) => {
                    max.saturating_sub(u32::from(it.count))
                }
                Some(_) => 0,
            })
            .sum()
    }

    pub fn count_of(&self, def: u16) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|i| i.def == def)
            .map(|i| u32::from(i.count))
            .sum()
    }

    pub(super) fn slots_mut(&mut self) -> &mut [Option<Item>] {
        &mut self.slots
    }

    /// Adds an item in any case, with more slots if there have to be.
    pub(super) fn add_beyond(&mut self, item: Item) {
        while self.room(&item) < u32::from(item.count) && item.is_valid() {
            self.slots.push(None);
        }
        let _ = self.add(item);
    }

    /// Adds an item (merging stacks first). On failure nothing changes and the item comes back.
    pub fn add(&mut self, item: Item) -> Result<(), Item> {
        let Some(def) = item.def() else {
            return Err(item);
        };
        // Check it fits before touching anything.
        if self.room(&item) < u32::from(item.count) {
            return Err(item);
        }
        let mut left = item.count;
        if def.stackable() {
            for it in self.slots.iter_mut().flatten() {
                if it.stacks_with(&item) && it.count < def.max_stack {
                    let n = (def.max_stack - it.count).min(left);
                    it.count += n;
                    left -= n;
                    if left == 0 {
                        return Ok(());
                    }
                }
            }
        }
        while left > 0 {
            let n = left.min(def.max_stack.max(1));
            let mut part = item.clone();
            part.count = n;
            left -= n;
            if let Some(free) = self.slots.iter_mut().find(|s| s.is_none()) {
                *free = Some(part);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub stash: Stash,
    pub stash_coins: u32,
    /// Unlocked dye ids (free dyes are implicit).
    pub dyes: BTreeSet<String>,
    /// Gear looks bought as cosmetics (every character can show them).
    pub looks: BTreeSet<(Slot, u16)>,
    pub titles: BTreeSet<String>,
    pub compendium: Compendium,
    /// Claimed milestone ids.
    pub milestones: BTreeSet<String>,
    /// Cosmetic unlocks (keys from `cosmetic_catalog::key_item` / `key_extra`, e.g.
    /// `item/top_21`, `pattern/checks`, `companion/spark`). Added within account version 1
    /// (older files load with none).
    pub cosmetics: BTreeSet<String>,
    /// Saved outfits (codes), `outfit::OUTFIT_SLOTS` slots; `None` = empty slot.
    pub outfits: Vec<Option<super::outfit::SavedOutfit>>,
    /// Looks saved from other players (inspect panel) or pasted codes.
    pub wishlist: Vec<super::outfit::SavedOutfit>,
    /// Favourite catalogue items (ids) shown first in the dressing room.
    pub favourites: BTreeSet<String>,
    /// The companions met (`companion::bond`): how close, what they are called and wear, by
    /// catalogue id. Added within account version 1 (older files load with none).
    pub companions: BTreeMap<String, super::companion::Bond>,
    /// The last moves between this file and the characters'. Added within account version 1
    /// (older files load with none).
    #[serde(skip_serializing_if = "super::ledger::AcctLog::is_empty")]
    pub ledger: super::ledger::AcctLog,
    /// How far the deeds are (`logic/deeds`): a counter by deed, or by deed and thing. What is done is in
    /// `milestones`. Added within account version 1 (older files load with none, and an older game drops
    /// it: see there).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub deeds: BTreeMap<String, u32>,
    /// Glints and which challenge slots were paid. Added within account version 1 (older files
    /// load with none).
    pub challenges: super::challenges::AcctChallenges,
}

impl Default for Account {
    fn default() -> Self {
        let mut a = Self {
            stash: Stash::default(),
            stash_coins: 0,
            dyes: BTreeSet::new(),
            looks: BTreeSet::new(),
            titles: BTreeSet::new(),
            compendium: Compendium::default(),
            milestones: BTreeSet::new(),
            cosmetics: BTreeSet::new(),
            outfits: Vec::new(),
            wishlist: Vec::new(),
            favourites: BTreeSet::new(),
            companions: BTreeMap::new(),
            deeds: BTreeMap::new(),
            ledger: super::ledger::AcctLog::default(),
            challenges: super::challenges::AcctChallenges::default(),
        };
        a.sanitize();
        a
    }
}

#[derive(Serialize)]
struct AccountFile<'a> {
    version: u32,
    account: &'a Account,
}

/// Account file for a character profile directory: `<dir>.account.json` beside it.
pub fn account_path(profile_dir: &Path) -> PathBuf {
    let name = profile_dir
        .file_name()
        .map_or_else(|| "characters".into(), |n| n.to_string_lossy().into_owned());
    profile_dir.with_file_name(format!("{name}.account.json"))
}

impl Account {
    pub fn stash_capacity(&self) -> usize {
        let rows = MILESTONES
            .iter()
            .filter(|m| m.reward == Reward::StashRow && self.milestones.contains(m.id))
            .count();
        STASH_BASE_SLOTS + rows * STASH_ROW
    }

    pub fn sanitize(&mut self) {
        self.compendium.carry_minis();
        let cap = self.stash_capacity();
        self.stash.ensure(cap);
        self.stash.trim(cap);
        self.ledger.sanitize();
        self.titles.insert(DEFAULT_TITLE.to_owned());
        self.dyes.retain(|d| cosmetics::dye(d).is_some());
        self.looks.retain(|(s, v)| {
            super::character::GEAR_LOOK_SLOTS.contains(s) && super::items::is_gear_look(*s, *v)
        });
        self.titles
            .retain(|t| super::compendium::title_name(t).is_some());
        self.cosmetics
            .retain(|k| super::cosmetic_catalog::key_is_valid(k));
        self.outfits.resize(super::outfit::OUTFIT_SLOTS, None);
        self.wishlist.truncate(40);
        let cat = super::cosmetic_catalog::catalog();
        self.favourites.retain(|id| cat.item_by_id(id).is_some());
        super::companion::bond::sanitize(self);
    }

    /// Shares account unlocks with a character and records what it owns in the compendium.
    /// Call when a character is loaded and after changes.
    pub fn sync_character(&mut self, c: &mut Character) {
        for l in &self.looks {
            c.owned_looks.insert(*l);
        }
        // Cosmetic unlocks: every character of the account may wear them.
        let cat = super::cosmetic_catalog::catalog();
        for k in &self.cosmetics {
            if let Some(it) = k.strip_prefix("item/").and_then(|id| cat.item_by_id(id))
                && let Some(slot) = it.slot
            {
                c.owned_looks.insert((slot, it.variant));
            }
        }
        for &(s, v) in &c.owned_looks {
            self.compendium.see_look(s, v);
        }
        let items: Vec<u16> = c
            .bag
            .iter()
            .map(|(_, i)| i.def)
            .chain(c.equipment.values().map(|i| i.def))
            .collect();
        for d in items {
            self.compendium.see_item(d);
        }
        if c.econ
            .title
            .as_ref()
            .is_some_and(|t| !self.titles.contains(t))
        {
            c.econ.title = None;
        }
    }

    /// Applies every newly reached milestone; returns them with the coins they grant (the
    /// caller adds coins to the active character).
    pub fn claim_milestones(&mut self) -> (Vec<&'static Milestone>, u32) {
        let mut out = Vec::new();
        let mut coins = 0;
        for m in MILESTONES {
            if self.milestones.contains(m.id) || self.compendium.value(m.metric) < m.target() {
                continue;
            }
            self.milestones.insert(m.id.to_owned());
            match m.reward {
                Reward::Dye(d) => {
                    self.dyes.insert(d.to_owned());
                }
                Reward::Title(t) => {
                    self.titles.insert(t.to_owned());
                }
                Reward::StashRow => {}
                Reward::Coins(n) => coins += n,
            }
            out.push(m);
        }
        let cap = self.stash_capacity();
        self.stash.ensure(cap);
        (out, coins)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&AccountFile {
            version: ACCOUNT_VERSION,
            account: self,
        })
        .expect("account serialises")
    }

    pub fn from_json(s: &str) -> Result<Self, SaveError> {
        let v: Value = serde_json::from_str(s)?;
        let version = v.get("version").and_then(Value::as_u64).unwrap_or(1) as u32;
        if version > ACCOUNT_VERSION {
            return Err(SaveError::TooNew(version));
        }
        let mut a: Account = match v.get("account") {
            Some(a) => serde_json::from_value(a.clone())?,
            None => Account::default(),
        };
        a.sanitize();
        Ok(a)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), SaveError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Temp file + fsync + rename; the previous save is kept as `.bak`.
        super::savefile::write_atomic(path, &self.to_json())?;
        Ok(())
    }

    /// Loads the account file; a missing file is a fresh account.
    pub fn load_from(path: &Path) -> Result<Self, SaveError> {
        if !path.exists() && !super::savefile::backup_path(path).exists() {
            return Ok(Self::default());
        }
        super::savefile::read_with_backup(path, Self::from_json, |e| {
            matches!(e, SaveError::TooNew(_))
        })
        .map(|(a, _)| a)
    }

    // -- stash --------------------------------------------------------------------------------

    /// Moves bag slot `i` (whole stack) into the stash.
    pub fn deposit(&mut self, c: &mut Character, i: usize) -> Result<(), StashError> {
        let item = c.bag.take(i).ok_or(StashError::NoItem)?;
        match self.stash.add(item) {
            Ok(()) => Ok(()),
            Err(item) => {
                let _ = c.bag.put_at(i, item);
                Err(StashError::StashFull)
            }
        }
    }

    /// Moves stash slot `i` (whole stack) into the bag.
    pub fn withdraw(&mut self, c: &mut Character, i: usize) -> Result<(), StashError> {
        let item = self.stash.get(i).ok_or(StashError::NoItem)?;
        if !c.bag.can_fit(item) {
            return Err(StashError::BagFull);
        }
        let item = self.stash.take(i).ok_or(StashError::NoItem)?;
        c.add_item(item).map_err(|_| StashError::BagFull)
    }

    /// Moves `n` of the stack in bag slot `i` into the stash.
    pub fn deposit_some(&mut self, c: &mut Character, i: usize, n: u16) -> Result<(), StashError> {
        let stack = c.bag.get_mut(i).ok_or(StashError::NoItem)?;
        if n >= stack.count {
            return self.deposit(c, i);
        }
        let mut part = stack.clone();
        part.count = n;
        self.stash.add(part).map_err(|_| StashError::StashFull)?;
        stack.count -= n;
        Ok(())
    }

    /// Moves `n` of the stack in stash slot `i` into the bag.
    pub fn withdraw_some(&mut self, c: &mut Character, i: usize, n: u16) -> Result<(), StashError> {
        let stack = self.stash.slots.get_mut(i).and_then(Option::as_mut);
        let stack = stack.ok_or(StashError::NoItem)?;
        if n >= stack.count {
            return self.withdraw(c, i);
        }
        let mut part = stack.clone();
        part.count = n;
        if !c.bag.can_fit(&part) {
            return Err(StashError::BagFull);
        }
        c.add_item(part).map_err(|_| StashError::BagFull)?;
        stack.count -= n;
        Ok(())
    }

    /// The bag's materials of kinds the stash already holds and has room for: (slot, how many).
    /// Only materials: tonics are carried on purpose.
    pub fn known_materials(&self, c: &Character) -> Vec<(usize, u16)> {
        c.bag
            .iter()
            .filter(|(_, it)| {
                it.def().is_some_and(|d| d.kind == ItemKind::Material)
                    && self.stash.count_of(it.def) > 0
            })
            .map(|(i, it)| (i, self.stash.room(it).min(u32::from(it.count)) as u16))
            .filter(|(_, n)| *n > 0)
            .collect()
    }

    /// Puts all of them away, as far as they fit; returns how many items moved.
    pub fn deposit_known(&mut self, c: &mut Character) -> u32 {
        let mut moved = 0;
        for (i, _) in self.known_materials(c) {
            // (Asked again: the stack before may have taken the room.)
            let n = c
                .bag
                .get(i)
                .map_or(0, |it| self.stash.room(it).min(u32::from(it.count)) as u16);
            if n > 0 && self.deposit_some(c, i, n).is_ok() {
                moved += u32::from(n);
            }
        }
        moved
    }

    pub fn deposit_coins(&mut self, c: &mut Character, n: u32) -> u32 {
        let n = n.min(c.coins).min(u32::MAX - self.stash_coins);
        c.coins -= n;
        self.stash_coins += n;
        n
    }

    pub fn withdraw_coins(&mut self, c: &mut Character, n: u32) -> u32 {
        let n = n.min(self.stash_coins).min(u32::MAX - c.coins);
        self.stash_coins -= n;
        c.coins += n;
        n
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StashError {
    NoItem,
    StashFull,
    BagFull,
}

impl std::fmt::Display for StashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StashError::NoItem => "nothing there",
            StashError::StashFull => "no room in the stash",
            StashError::BagFull => "no room in your bag",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::compendium::Metric;
    use crate::logic::items::{CRAWLER_SHELL, RED_TONIC};

    #[test]
    fn stash_shared_between_characters() {
        let mut acct = Account::default();
        assert_eq!(acct.stash.len(), STASH_BASE_SLOTS);
        let mut a = Character::new("Ada");
        let mut b = Character::new("Bo");
        a.add_item(Item::new(CRAWLER_SHELL, 5)).unwrap();
        let i = a.bag.find(CRAWLER_SHELL).unwrap();
        acct.deposit(&mut a, i).unwrap();
        assert_eq!(a.bag.count_of(CRAWLER_SHELL), 0);
        a.coins = 100;
        assert_eq!(acct.deposit_coins(&mut a, 250), 100);
        let s = acct.stash.iter().next().unwrap().0;
        acct.withdraw(&mut b, s).unwrap();
        assert_eq!(b.bag.count_of(CRAWLER_SHELL), 5);
        assert_eq!(acct.withdraw_coins(&mut b, 40), 40);
        assert_eq!((a.coins, b.coins, acct.stash_coins), (0, 40, 60));
        assert!(acct.stash.is_empty());
    }

    #[test]
    fn stash_full_and_bag_full_are_safe() {
        let mut acct = Account::default();
        for _ in 0..acct.stash.len() {
            acct.stash.add(Item::new(101, 1)).unwrap();
        }
        let mut c = Character::new("Ada");
        let i = c.bag.find(RED_TONIC).unwrap();
        assert_eq!(acct.deposit(&mut c, i), Err(StashError::StashFull));
        assert_eq!(c.bag.count_of(RED_TONIC), 3, "item returned");
        while c.bag.add(Item::new(102, 1)).is_ok() {}
        assert_eq!(acct.withdraw(&mut c, 0), Err(StashError::BagFull));
        assert_eq!(acct.stash.used(), acct.stash.len());
    }

    #[test]
    fn part_of_a_stack_moves_both_ways() {
        let mut acct = Account::default();
        let mut c = Character::new("Ada");
        c.add_item(Item::new(CRAWLER_SHELL, 10)).unwrap();
        let i = c.bag.find(CRAWLER_SHELL).unwrap();
        acct.deposit_some(&mut c, i, 4).unwrap();
        let count = |c: &Character, a: &Account| {
            (
                c.bag.count_of(CRAWLER_SHELL),
                a.stash.count_of(CRAWLER_SHELL),
            )
        };
        assert_eq!(count(&c, &acct), (6, 4));
        let s = acct.stash.iter().next().unwrap().0;
        acct.withdraw_some(&mut c, s, 1).unwrap();
        assert_eq!(count(&c, &acct), (7, 3));
        // More than there is: all of it.
        acct.withdraw_some(&mut c, s, 99).unwrap();
        assert_eq!(count(&c, &acct), (10, 0));
        assert_eq!(acct.withdraw_some(&mut c, s, 1), Err(StashError::NoItem));
        // No room: nothing moves.
        while acct.stash.add(Item::new(101, 1)).is_ok() {}
        assert_eq!(acct.deposit_some(&mut c, i, 4), Err(StashError::StashFull));
        assert_eq!(count(&c, &acct), (10, 0));
    }

    #[test]
    fn materials_the_stash_holds_are_put_away_as_far_as_they_fit() {
        let mut acct = Account::default();
        let mut c = Character::new("Ada");
        c.add_item(Item::new(CRAWLER_SHELL, 10)).unwrap();
        acct.stash.add(Item::new(RED_TONIC, 1)).unwrap();
        assert_eq!(
            acct.deposit_known(&mut c),
            0,
            "no shells there, tonics stay"
        );
        assert_eq!(c.bag.count_of(RED_TONIC), 3);
        let max = Item::new(CRAWLER_SHELL, 1).def().unwrap().max_stack;
        acct.stash.add(Item::new(CRAWLER_SHELL, max - 4)).unwrap();
        while acct.stash.add(Item::new(101, 1)).is_ok() {}
        assert_eq!(acct.deposit_known(&mut c), 4, "the stack is full then");
        assert_eq!(c.bag.count_of(CRAWLER_SHELL), 6);
        assert_eq!(acct.stash.count_of(CRAWLER_SHELL), u32::from(max));
        assert!(acct.known_materials(&c).is_empty());
        let order: Vec<u16> = acct.stash.sorted().iter().map(|(_, i)| i.def).collect();
        assert_eq!(
            order.last(),
            Some(&CRAWLER_SHELL),
            "gear first, materials last"
        );
    }

    #[test]
    fn coins_never_vanish_in_a_full_purse() {
        let mut acct = Account::default();
        let mut c = Character::new("Ada");
        acct.stash_coins = 50;
        c.coins = u32::MAX - 20;
        assert_eq!(acct.withdraw_coins(&mut c, u32::MAX), 20);
        assert_eq!((acct.stash_coins, c.coins), (30, u32::MAX));
        acct.stash_coins = u32::MAX - 5;
        assert_eq!(acct.deposit_coins(&mut c, 100), 5);
    }

    #[test]
    fn milestones_grant_rewards_once() {
        let mut acct = Account::default();
        for z in ["hub", "rootwound", "mossgate_walk"] {
            acct.compendium.see_zone(z);
        }
        acct.compendium.add_kill("shellgrub");
        let (got, coins) = acct.claim_milestones();
        assert!(got.iter().any(|m| m.id == "zones_3"));
        assert!(got.iter().any(|m| m.id == "kinds_1"));
        assert_eq!(coins, 25);
        assert_eq!(acct.stash.len(), STASH_BASE_SLOTS + STASH_ROW);
        assert!(acct.claim_milestones().0.is_empty(), "claimed once");
        for d in 0..60 {
            acct.compendium.see_item(d + 100);
        }
        acct.claim_milestones();
        assert!(acct.titles.contains("curio_seeker"));
        assert!(acct.dyes.contains("lantern_gold"));
        assert_eq!(acct.compendium.value(Metric::Zones), 3);
    }

    #[test]
    fn sync_shares_looks_and_records_items() {
        let mut acct = Account::default();
        acct.looks.insert((Slot::Cape, 4));
        let mut c = Character::new("Ada");
        c.econ.title = Some("cartographer".into());
        acct.sync_character(&mut c);
        assert!(c.owns_look(Slot::Cape, 4));
        assert!(acct.compendium.items.contains(&RED_TONIC));
        assert!(acct.compendium.looks.contains(&(Slot::Weapon, 1)));
        assert!(c.econ.title.is_none(), "locked title cleared");
    }

    #[test]
    fn save_roundtrip_and_tolerance() {
        let mut acct = Account::default();
        acct.stash.add(Item::new(CRAWLER_SHELL, 7)).unwrap();
        acct.stash_coins = 9;
        acct.dyes.insert("crimson".into());
        acct.compendium.add_kill("shellgrub");
        let dir = std::env::temp_dir().join(format!("coop-acct-test-{}", std::process::id()));
        let path = account_path(&dir.join("characters_x"));
        assert!(path.ends_with("characters_x.account.json"));
        acct.save_to(&path).unwrap();
        assert_eq!(Account::load_from(&path).unwrap(), acct);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            Account::load_from(&dir.join("missing.json")).unwrap(),
            Account::default()
        );
        let odd = r#"{"version":1,"account":{"stash":[{"def":60000},{"def":951,"count":2}],
            "dyes":["crimson","nope"],"future":1,"titles":["bogus"]}}"#;
        let a = Account::from_json(odd).unwrap();
        assert_eq!(a.stash.count_of(951), 2);
        assert!(a.stash.get(0).is_none(), "unknown item dropped");
        assert_eq!(a.dyes.len(), 1);
        assert!(a.titles.contains(DEFAULT_TITLE) && !a.titles.contains("bogus"));
        assert!(matches!(
            Account::from_json(r#"{"version":99}"#),
            Err(SaveError::TooNew(99))
        ));
    }
}
