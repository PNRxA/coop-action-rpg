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
use super::compendium::{Compendium, DEFAULT_TITLE, MILESTONES, Milestone, Reward, STASH_ROWS};
use super::cosmetics;
use super::inventory::Inventory;
use super::items::ItemKind;

pub const ACCOUNT_VERSION: u32 = 1;
/// Personal storage, shared by all characters: like the bag, without a limit.
pub type Stash = Inventory;

/// What the milestones pay that were worth a row of the stash while that had a limit. `milestones` notes
/// which of them were paid like this: older games never look at it, and keep it.
fn row_paid(id: &str) -> String {
    format!("row_paid/{id}")
}

/// Whether `key` is such a note.
pub fn is_row_paid(key: &str) -> bool {
    key.strip_prefix("row_paid/")
        .is_some_and(|id| STASH_ROWS.contains(&id))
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
    pub fn sanitize(&mut self) {
        self.compendium.carry_minis();
        self.regrant();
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

    /// The looks and titles of every milestone that was reached. (An older game keeps the note that one was
    /// reached, but throws out dyes and titles it has never heard of.)
    fn regrant(&mut self) {
        for m in MILESTONES {
            if !self.milestones.contains(m.id) {
                continue;
            }
            match m.reward {
                Reward::Dye(d) => {
                    self.dyes.insert(d.to_owned());
                }
                Reward::Title(t) => {
                    self.titles.insert(t.to_owned());
                }
                Reward::Coins(_) => {}
            }
        }
    }

    /// Shares account unlocks with a character and records what it owns in the compendium.
    /// Call when a character is loaded and after changes.
    pub fn sync_character(&mut self, c: &mut Character) {
        // (What the Dead Mile gave is noted with the character: an older game throws it out of the account.)
        for g in &c.haul.had {
            match g {
                super::haul::Gift::Lamp => self.titles.insert(super::haul::TITLE.to_owned()),
                super::haul::Gift::Dye => self.dyes.insert(super::haul::DYE.to_owned()),
                super::haul::Gift::Bell => false,
            };
        }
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
        self.read_up(c);
        if c.econ
            .title
            .as_ref()
            .is_some_and(|t| !self.titles.contains(t))
        {
            c.econ.title = None;
        }
    }

    /// What a character has been through that the bestiary has no note of: mini-bosses it met, bosses it beat
    /// before there were any notes, Old Fathom.
    fn read_up(&mut self, c: &Character) {
        let book = &mut self.compendium;
        for k in c.minis_met.iter().chain(&c.bosses_defeated) {
            book.meet(k);
        }
        let fathom = super::bestiary::FATHOM;
        if c.giant.met() {
            book.meet(fathom);
        }
        let wins = c.giant.wins;
        if wins > book.kills_of(fathom) {
            book.others.insert(fathom.to_owned(), wins);
        }
    }

    /// Applies every newly reached milestone; returns them with the coins they grant (the
    /// caller adds coins to the active character).
    pub fn claim_milestones(&mut self) -> (Vec<&'static Milestone>, u32) {
        let mut out = Vec::new();
        let mut coins = 0;
        for m in MILESTONES {
            // Reached in a game that paid it with a row of the stash: the coins, once.
            let row = STASH_ROWS.contains(&m.id);
            let had = self.milestones.contains(m.id);
            if had && (!row || self.milestones.contains(&row_paid(m.id)))
                || !had && self.compendium.value(m.metric) < m.target()
            {
                continue;
            }
            self.milestones.insert(m.id.to_owned());
            if row {
                self.milestones.insert(row_paid(m.id));
            }
            match m.reward {
                Reward::Dye(d) => {
                    self.dyes.insert(d.to_owned());
                }
                Reward::Title(t) => {
                    self.titles.insert(t.to_owned());
                }
                Reward::Coins(n) => coins += n,
            }
            out.push(m);
        }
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

    /// [`Self::save_to`] on the background writer, like [`Character::save_to_soon`].
    pub fn save_to_soon(&self, path: &Path) {
        let me = self.clone();
        super::savefile::write_atomic_soon(path, move || me.to_json());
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
        self.stash.add(item).map_err(|item| {
            let _ = c.bag.put_at(i, item);
            StashError::NoItem
        })
    }

    /// Moves stash slot `i` (whole stack) into the bag.
    pub fn withdraw(&mut self, c: &mut Character, i: usize) -> Result<(), StashError> {
        let item = self.stash.take(i).ok_or(StashError::NoItem)?;
        c.add_item(item).map_err(|item| {
            let _ = self.stash.put_at(i, item);
            StashError::NoItem
        })
    }

    /// Moves `n` of the stack in bag slot `i` into the stash.
    pub fn deposit_some(&mut self, c: &mut Character, i: usize, n: u16) -> Result<(), StashError> {
        let stack = c.bag.get_mut(i).ok_or(StashError::NoItem)?;
        if n >= stack.count {
            return self.deposit(c, i);
        }
        let mut part = stack.clone();
        part.count = n;
        self.stash.add(part).map_err(|_| StashError::NoItem)?;
        stack.count -= n;
        Ok(())
    }

    /// Moves `n` of the stack in stash slot `i` into the bag.
    pub fn withdraw_some(&mut self, c: &mut Character, i: usize, n: u16) -> Result<(), StashError> {
        let stack = self.stash.get_mut(i).ok_or(StashError::NoItem)?;
        if n >= stack.count {
            return self.withdraw(c, i);
        }
        let mut part = stack.clone();
        part.count = n;
        c.add_item(part).map_err(|_| StashError::NoItem)?;
        stack.count -= n;
        Ok(())
    }

    /// The bag's materials of kinds the stash already holds: (slot, how many).
    /// Only materials: tonics are carried on purpose.
    pub fn known_materials(&self, c: &Character) -> Vec<(usize, u16)> {
        let stored: BTreeSet<u16> = self.stash.iter().map(|(_, it)| it.def).collect();
        c.bag
            .iter()
            .filter(|(_, it)| {
                stored.contains(&it.def) && it.def().is_some_and(|d| d.kind == ItemKind::Material)
            })
            .map(|(i, it)| (i, it.count))
            .collect()
    }

    /// Puts all of them away; returns how many items moved.
    pub fn deposit_known(&mut self, c: &mut Character) -> u32 {
        let mut moved = 0;
        for (i, n) in self.known_materials(c) {
            if self.deposit(c, i).is_ok() {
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
    /// (Or nothing this version of the game knows.)
    NoItem,
}

impl std::fmt::Display for StashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StashError::NoItem => "nothing there",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::compendium::Metric;
    use crate::logic::items::{CRAWLER_SHELL, Item, RED_TONIC};

    #[test]
    fn stash_shared_between_characters() {
        let mut acct = Account::default();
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
    fn stash_and_bag_take_everything() {
        let mut acct = Account::default();
        let mut c = Character::new("Ada");
        for _ in 0..200 {
            acct.stash.add(Item::new(101, 1)).unwrap();
            c.bag.add(Item::new(102, 1)).unwrap();
        }
        for i in c.bag.view(Default::default()) {
            acct.deposit(&mut c, i).unwrap();
        }
        assert!(c.bag.is_empty() && c.bag.len() == crate::logic::inventory::BAG_SLOTS);
        assert_eq!(acct.stash.count_of(102), 200);
        for i in acct.stash.view(Default::default()) {
            acct.withdraw(&mut c, i).unwrap();
        }
        assert_eq!((c.bag.count_of(101), c.bag.count_of(102)), (200, 200));
        assert!(acct.stash.is_empty());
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
    }

    #[test]
    fn materials_the_stash_holds_are_put_away() {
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
        assert_eq!(acct.deposit_known(&mut c), 10, "and begin a new stack");
        assert_eq!(c.bag.count_of(CRAWLER_SHELL), 0);
        assert_eq!(acct.stash.count_of(CRAWLER_SHELL), u32::from(max) + 6);
        assert!(acct.known_materials(&c).is_empty());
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
        assert_eq!(coins, 25 + 60);
        assert!(acct.claim_milestones().0.is_empty(), "claimed once");
        for d in 0..60 {
            acct.compendium.see_item(d + 100);
        }
        acct.claim_milestones();
        assert!(acct.titles.contains("curio_seeker"));
        assert!(acct.dyes.contains("lantern_gold"));
        assert_eq!(acct.compendium.value(Metric::Zones), 3);
    }

    /// Older versions paid some milestones with a row of the stash.
    #[test]
    fn who_had_a_row_of_the_stash_gets_its_coins_once() {
        let old = r#"{"version":1,"account":{"milestones":["zones_3","kinds_24","kinds_16"]}}"#;
        let mut acct = Account::from_json(old).unwrap();
        let (got, coins) = acct.claim_milestones();
        let ids: Vec<_> = got.iter().map(|m| m.id).collect();
        assert_eq!((ids, coins), (vec!["kinds_24", "zones_3"], 660));
        let mut acct = Account::from_json(&acct.to_json()).unwrap();
        assert_eq!(acct.claim_milestones(), (vec![], 0));
        for id in STASH_ROWS {
            let m = MILESTONES.iter().find(|m| m.id == *id).unwrap();
            assert!(matches!(m.reward, Reward::Coins(_)), "{id}");
        }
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
