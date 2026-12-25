//! What moves between a character and the account changes two save files, and a crash (or an old
//! backup) can leave one of them behind. So each keeps a short log of the last such moves with
//! both sides of each: whichever file is behind catches up from the other. Pure: the game loads
//! and saves (`nodes/game/econ.rs`).
//!
//! | step | here | then the game |
//! | --- | --- | --- |
//! | first played | [`begin`]: the character gets its id in the logs | saves it, before anything moves |
//! | a move | [`both`]: the change, and the same [`Move`] into both logs | saves both, in any order |
//! | loaded | [`settle`]: what one file has and the other lacks is done there too | saves what changed |
//!
//! `AcctLog::last` says how far the account knows each character, `CharLog::last` how far the
//! character itself is; the difference is what one of them still has to do.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::Slot;
use serde::{Deserialize, Serialize};

use super::account::{Account, Stash};
use super::challenges::MAX_GLINTS;
use super::character::{Character, GEAR_LOOK_SLOTS};
use super::identity::random_id;
use super::inventory::Inventory;
use super::items::{Item, is_gear_look};
use super::lodging::catalog::catalog as furnishings;

/// Moves kept in each log. A file is normally one save behind, two if its backup had to do.
pub const KEEP: usize = 32;
/// The account's log also keeps the last moves of each character, however long others have
/// played since: the backup of one that rests stays as old as it was.
const KEEP_EACH: usize = 16;

fn none<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Items that came and went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Delta {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub del: Vec<Item>,
}

/// One move, with what it did on either side.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Move {
    /// Counts all moves of the account.
    pub at: u64,
    pub who: u64,
    /// `at` of this character's move before (0: its first).
    pub prev: u64,
    #[serde(skip_serializing_if = "none")]
    pub stash: Delta,
    #[serde(skip_serializing_if = "none")]
    pub vault: i64,
    #[serde(skip_serializing_if = "none")]
    pub bag: Delta,
    #[serde(skip_serializing_if = "none")]
    pub purse: i64,
    /// To and from the account's glints.
    #[serde(skip_serializing_if = "none")]
    pub glints: i64,
    /// What the account learned: `dye:crimson`, `title:..`, `cosmetic:..`, `milestone:..`,
    /// `recipe:..`; `challenge:..`, a slot paid (both sides note it); `furnishing:..`, what came
    /// into the character's lodging. Strings, so that one this version doesn't know is no error.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unlocks: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<(Slot, u16)>,
}

/// The character's log (`Character::ledger`, a defaulted field within save v5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharLog {
    /// This character in the logs; 0 until it is played ([`begin`]).
    pub who: u64,
    /// The account it moved things to and from (`AcctLog::id`).
    pub account: u64,
    /// `at` of its last move.
    pub last: u64,
    pub moves: Vec<Move>,
}

/// The account's log (`Account::ledger`, a defaulted field within account version 1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AcctLog {
    /// Random, once per account file; 0: a new file, or one from before the log.
    pub id: u64,
    pub at: u64,
    /// The last move of each character that is in this file.
    pub last: BTreeMap<u64, u64>,
    pub moves: Vec<Move>,
}

fn push(moves: &mut Vec<Move>, m: Move) {
    moves.push(m);
    if moves.len() > KEEP {
        moves.remove(0);
    }
}

fn sanitize(moves: &mut [Move]) {
    for m in moves {
        for v in [
            &mut m.stash.add,
            &mut m.stash.del,
            &mut m.bag.add,
            &mut m.bag.del,
        ] {
            v.retain(Item::is_valid);
        }
    }
}

impl CharLog {
    pub fn is_empty(&self) -> bool {
        none(self)
    }

    pub fn sanitize(&mut self) {
        sanitize(&mut self.moves);
    }
}

impl AcctLog {
    pub fn is_empty(&self) -> bool {
        none(self)
    }

    pub fn sanitize(&mut self) {
        sanitize(&mut self.moves);
    }

    fn push(&mut self, m: Move) {
        self.at = self.at.max(m.at);
        self.last.insert(m.who, m.at);
        self.moves.push(m);
        while self.moves.len() > KEEP {
            let later = |i: usize| {
                let who = self.moves[i].who;
                self.moves[i + 1..].iter().filter(|m| m.who == who).count()
            };
            let Some(i) = (0..self.moves.len()).find(|i| later(*i) >= KEEP_EACH) else {
                break;
            };
            self.moves.remove(i);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Telling a move by what changed
// ---------------------------------------------------------------------------------------------

/// The same thing but for how many.
fn alike(a: &Item, b: &Item) -> bool {
    a.stacks_with(b)
        || (a.def == b.def
            && a.ilvl == b.ilvl
            && a.rarity == b.rarity
            && a.upgrades == b.upgrades
            && a.affixes == b.affixes)
}

/// What `after` has more and less of than `before`, wherever it lies.
fn delta<'a>(
    before: impl Iterator<Item = &'a Item>,
    after: impl Iterator<Item = &'a Item>,
) -> Delta {
    let mut all: Vec<(&Item, i64)> = Vec::new();
    let signed = before.map(|i| (i, -1)).chain(after.map(|i| (i, 1)));
    for (it, sign) in signed {
        let n = sign * i64::from(it.count);
        match all.iter_mut().find(|(k, _)| alike(k, it)) {
            Some((_, sum)) => *sum += n,
            None => all.push((it, n)),
        }
    }
    let mut d = Delta::default();
    for (it, n) in all {
        let to = if n > 0 { &mut d.add } else { &mut d.del };
        let mut left = n.unsigned_abs();
        while left > 0 {
            let mut part = it.clone();
            part.count = left.min(u64::from(u16::MAX)) as u16;
            left -= u64::from(part.count);
            to.push(part);
        }
    }
    d
}

struct Before {
    stash: Stash,
    vault: u32,
    bag: Inventory,
    purse: u32,
    glints: u32,
    furnishings: BTreeMap<String, u16>,
    unlocks: BTreeSet<String>,
    looks: BTreeSet<(Slot, u16)>,
}

fn unlocks(a: &Account) -> BTreeSet<String> {
    let known = [
        ("dye", &a.dyes),
        ("title", &a.titles),
        ("cosmetic", &a.cosmetics),
        ("milestone", &a.milestones),
        ("recipe", &a.compendium.recipes),
    ]
    .into_iter()
    .flat_map(|(kind, ids)| ids.iter().map(move |id| format!("{kind}:{id}")));
    let paid = a.challenges.paid().map(|k| format!("challenge:{k}"));
    known.chain(paid).collect()
}

impl Before {
    fn of(a: &Account, c: &Character) -> Self {
        Self {
            stash: a.stash.clone(),
            vault: a.stash_coins,
            bag: c.bag.clone(),
            purse: c.coins,
            glints: a.challenges.glints,
            furnishings: c.lodging.owned.clone(),
            unlocks: unlocks(a),
            looks: a.looks.clone(),
        }
    }

    /// What has happened since, if it changed anything of the account that counts.
    fn since(self, a: &Account, c: &Character) -> Option<Move> {
        let mut m = Move {
            vault: i64::from(a.stash_coins) - i64::from(self.vault),
            glints: i64::from(a.challenges.glints) - i64::from(self.glints),
            unlocks: unlocks(a).difference(&self.unlocks).cloned().collect(),
            looks: a.looks.difference(&self.looks).copied().collect(),
            ..Default::default()
        };
        if a.stash != self.stash {
            m.stash = delta(items(self.stash.iter()), items(a.stash.iter()));
        }
        if none(&m) {
            return None;
        }
        m.bag = delta(items(self.bag.iter()), items(c.bag.iter()));
        m.purse = i64::from(c.coins) - i64::from(self.purse);
        for (key, n) in &c.lodging.owned {
            if self.furnishings.get(key).is_none_or(|had| had < n) {
                m.unlocks.push(format!("furnishing:{key}"));
            }
        }
        Some(m)
    }
}

fn items<'a>(it: impl Iterator<Item = (usize, &'a Item)>) -> impl Iterator<Item = &'a Item> {
    it.map(|(_, i)| i)
}

/// Gives the character its place in the account's log. True if it had none: save it (so that its
/// backup has it too) before its first move, or an older file couldn't tell that it is behind.
pub fn begin(a: &mut Account, c: &mut Character) -> bool {
    if a.ledger.id == 0 {
        a.ledger.id = random_id();
    }
    if c.ledger.who != 0 && c.ledger.account == a.ledger.id {
        return false;
    }
    c.ledger = CharLog {
        who: random_id(),
        account: a.ledger.id,
        ..Default::default()
    };
    true
}

/// Runs `f`, which may move things between the character and the account; what it did goes into
/// both logs. Save both files after it. ([`settle`] and [`begin`] first, once.)
pub fn both<R>(
    a: &mut Account,
    c: &mut Character,
    f: impl FnOnce(&mut Character, &mut Account) -> R,
) -> R {
    let before = Before::of(a, c);
    let r = f(c, a);
    let Some(mut m) = before.since(a, c) else {
        return r;
    };
    begin(a, c);
    (m.at, m.who, m.prev) = (a.ledger.at + 1, c.ledger.who, c.ledger.last);
    c.ledger.last = m.at;
    push(&mut c.ledger.moves, m.clone());
    a.ledger.push(m);
    r
}

// ---------------------------------------------------------------------------------------------
// Catching up
// ---------------------------------------------------------------------------------------------

/// What [`settle`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The account changed: save it (first).
    pub account: bool,
    /// ...because it got its id: its backup must have that too before anything moves.
    pub new_id: bool,
    /// The characters that changed: save them.
    pub chars: BTreeSet<usize>,
    /// For the log.
    pub log: Vec<String>,
    /// For the player.
    pub loud: Vec<String>,
}

/// Takes `n` of what is like `like` out of `slots`; returns how many were not there.
fn take_like(slots: &mut [Option<Item>], like: &Item, mut n: u16) -> u16 {
    for s in slots {
        let Some(it) = s.as_mut().filter(|it| alike(it, like)) else {
            continue;
        };
        let k = it.count.min(n);
        it.count -= k;
        n -= k;
        if it.count == 0 {
            *s = None;
        }
        if n == 0 {
            break;
        }
    }
    n
}

fn take_from_list(list: &mut Vec<Item>, like: &Item, n: u16) -> u16 {
    let mut slots: Vec<Option<Item>> = list.drain(..).map(Some).collect();
    let left = take_like(&mut slots, like, n);
    list.extend(slots.into_iter().flatten());
    left
}

fn some_of(it: &Item, n: u16) -> String {
    let mut it = it.clone();
    it.count = n;
    it.label()
}

/// Adds `by` to `coins`; returns how many were not there to take.
fn add_coins(coins: &mut u32, by: i64) -> u64 {
    let sum = i64::from(*coins).saturating_add(by);
    *coins = sum.clamp(0, i64::from(u32::MAX)) as u32;
    sum.min(0).unsigned_abs()
}

/// The account's side of `m`; returns what it should have taken and was not there.
fn on_account(a: &mut Account, m: &Move) -> Vec<String> {
    let mut missing = Vec::new();
    for it in &m.stash.del {
        let left = take_like(a.stash.slots_mut(), it, it.count);
        if left > 0 {
            missing.push(some_of(it, left));
        }
    }
    for it in &m.stash.add {
        a.stash.add_beyond(it.clone());
    }
    let short = add_coins(&mut a.stash_coins, m.vault);
    if short > 0 {
        missing.push(format!("{short} coins"));
    }
    let glints = &mut a.challenges.glints;
    let short = add_coins(glints, m.glints);
    *glints = (*glints).min(MAX_GLINTS);
    if short > 0 {
        missing.push(format!("{short} glints"));
    }
    for u in &m.unlocks {
        let Some((kind, id)) = u.split_once(':') else {
            continue;
        };
        if kind == "challenge" {
            a.challenges.note_paid(id);
        }
        let (known, set) = match kind {
            "dye" => (super::cosmetics::dye(id).is_some(), &mut a.dyes),
            "title" => (super::compendium::title_name(id).is_some(), &mut a.titles),
            "cosmetic" => (super::cosmetic_catalog::key_is_valid(id), &mut a.cosmetics),
            "milestone" => (
                super::compendium::MILESTONES.iter().any(|m| m.id == id)
                    || super::deeds::read_marker(id).is_some(),
                &mut a.milestones,
            ),
            "recipe" => (
                super::crafting::recipe(id).is_some(),
                &mut a.compendium.recipes,
            ),
            _ => continue,
        };
        if known {
            set.insert(id.to_owned());
        }
    }
    a.looks.extend(
        m.looks
            .iter()
            .filter(|(s, v)| GEAR_LOOK_SLOTS.contains(s) && is_gear_look(*s, *v)),
    );
    // (A milestone may have brought a row of slots.)
    a.stash.ensure(a.stash_capacity());
    missing
}

/// What moves put into the stash that can't be done again (one after them may have taken it out
/// already, in a file that is gone). What came out later is taken from here first.
#[derive(Default)]
struct NotThere {
    items: Vec<Item>,
    coins: i64,
    glints: i64,
}

impl NotThere {
    /// `m` without what never got into the stash.
    fn spared(&mut self, m: &Move) -> Move {
        let mut m = m.clone();
        for it in &mut m.stash.del {
            it.count = take_from_list(&mut self.items, it, it.count);
        }
        m.stash.del.retain(|it| it.count > 0);
        for (held, by) in [
            (&mut self.coins, &mut m.vault),
            (&mut self.glints, &mut m.glints),
        ] {
            if *by < 0 {
                let n = (*held).min(-*by);
                *held -= n;
                *by += n;
            }
        }
        m
    }

    /// Only what `m` took out: left in the stash, it would be there twice.
    fn only_out(&mut self, m: &Move) -> Move {
        let mut m = self.spared(m);
        self.items.append(&mut m.stash.add);
        self.coins += m.vault.max(0);
        self.glints += m.glints.max(0);
        (m.vault, m.glints) = (m.vault.min(0), m.glints.min(0));
        m
    }
}

/// The character's side of `m`; returns what it should have taken and was not there, and what
/// found no room (it waits in `custody.owed`).
fn on_character(c: &mut Character, m: &Move) -> (Vec<String>, Vec<String>) {
    let (mut missing, mut waits) = (Vec::new(), Vec::new());
    for it in &m.bag.del {
        let mut left = take_like(c.bag.slots_mut(), it, it.count);
        // The older save may still wear it.
        for slot in coop_protocol::EquipSlot::ALL {
            if left > 0 && c.equipment.get(&slot).is_some_and(|e| alike(e, it)) {
                c.equipment.remove(&slot);
                left -= 1;
            }
        }
        if left > 0 {
            left = take_from_list(&mut c.kit.relics, it, left);
        }
        if left > 0 {
            left = take_from_list(&mut c.coop.custody.owed, it, left);
        }
        if left > 0 {
            left = take_from_list(&mut c.minis_owed, it, left);
        }
        if left > 0 {
            missing.push(some_of(it, left));
        }
    }
    for it in &m.bag.add {
        c.unlock_look(it);
        if let Err(rest) = c.bag.add(it.clone()) {
            waits.push(rest.label());
            c.coop.custody.owed.push(rest);
        }
    }
    for u in &m.unlocks {
        if let Some(key) = u.strip_prefix("challenge:") {
            c.challenges.settle_paid(key);
        }
        // (What crosses the two files is sold once to each character.)
        if let Some(key) = u.strip_prefix("furnishing:")
            && c.lodging.owned_count(furnishings(), key) == 0
        {
            c.lodging.grant(furnishings(), key);
        }
    }
    let short = add_coins(&mut c.coins, m.purse);
    if short > 0 {
        missing.push(format!("{short} coins"));
    }
    (missing, waits)
}

/// Whether the character has this very piece of gear.
fn is_gear_held(c: &Character, it: &Item) -> bool {
    let worn = c.equipment.values().chain(&c.kit.relics);
    let owed = &c.coop.custody.owed;
    it.def().is_some_and(|d| !d.stackable())
        && items(c.bag.iter())
            .chain(worn)
            .chain(owed)
            .chain(&c.minis_owed)
            .any(|h| alike(h, it))
}

fn describe(m: &Move) -> String {
    let mut out = Vec::new();
    for (sign, v) in [("+", &m.stash.add), ("-", &m.stash.del)] {
        out.extend(v.iter().map(|it| format!("{sign}{}", it.label())));
    }
    if m.vault != 0 {
        out.push(format!("{:+} coins", m.vault));
    }
    if m.glints != 0 {
        out.push(format!("{:+} glints", m.glints));
    }
    out.extend(m.unlocks.iter().cloned());
    out.extend(m.looks.iter().map(|(s, v)| format!("look:{s:?}/{v}")));
    format!("#{} ({})", m.at, out.join(", "))
}

/// Brings the account and the characters together. `found`: there was an account file. Call it
/// after loading, before anything moves, with every character there is the first time; done
/// twice, or stopped between the saves that follow and done again, it comes to the same.
pub fn settle(a: &mut Account, found: bool, chars: &mut [&mut Character]) -> Report {
    let mut r = Report::default();
    the_same_account(a, found, chars, &mut r);
    one_file_each(chars, &mut r);
    account_catches_up(a, chars, &mut r);
    characters_catch_up(a, chars, &mut r);
    r
}

/// Logs that are about another account file are of no use with this one: nothing is replayed.
fn the_same_account(a: &mut Account, found: bool, chars: &mut [&mut Character], r: &mut Report) {
    let lost = a.ledger.id == 0;
    if lost {
        a.ledger = AcctLog {
            id: random_id(),
            ..Default::default()
        };
        (r.account, r.new_id) = (true, true);
        r.log.push(format!("account {:016x} begins", a.ledger.id));
        if chars.iter().any(|c| c.ledger.last > 0) {
            let what = if found { "from before" } else { "missing" };
            r.log
                .push(format!("the account file is {what}: nothing is replayed"));
            r.loud.push(
                if found {
                    "Your stash is an old copy, or an older version of the game saved it: something may be missing"
                } else {
                    "Your stash file is gone: you start with an empty stash"
                }
                .into(),
            );
        }
    }
    for (i, c) in chars.iter_mut().enumerate() {
        if c.ledger.is_empty() || c.ledger.account == a.ledger.id {
            continue;
        }
        r.log.push(format!(
            "{}: its log is about account {:016x}, not {:016x}: starts anew",
            c.name, c.ledger.account, a.ledger.id
        ));
        if !lost && c.ledger.last > 0 {
            r.loud.push(format!(
                "{} comes from another stash: this one stays as it is",
                c.name
            ));
        }
        c.ledger = CharLog::default();
        r.chars.insert(i);
    }
}

/// Of two files of one character (a copy) the one that is furthest on goes on as it.
fn one_file_each(chars: &mut [&mut Character], r: &mut Report) {
    let mut first: BTreeMap<u64, usize> = BTreeMap::new();
    for i in 0..chars.len() {
        let (who, last) = (chars[i].ledger.who, chars[i].ledger.last);
        if who == 0 {
            continue;
        }
        let Some(&j) = first.get(&who) else {
            first.insert(who, i);
            continue;
        };
        let copy = if last > chars[j].ledger.last {
            first.insert(who, i);
            j
        } else {
            i
        };
        chars[copy].ledger = CharLog::default();
        r.chars.insert(copy);
        let text = format!("{} is a copy of another character", chars[copy].name);
        r.log.push(format!("{text}: its log starts anew"));
        r.loud.push(text);
    }
}

/// Moves of the characters that the account file doesn't have.
fn account_catches_up(a: &mut Account, chars: &[&mut Character], r: &mut Report) {
    let mut new: Vec<&Move> = Vec::new();
    let mut late: Vec<&Move> = Vec::new();
    for c in chars.iter().filter(|c| c.ledger.who != 0) {
        let log = &c.ledger;
        let seen = a.ledger.last.get(&log.who).copied().unwrap_or(0);
        new.extend(log.moves.iter().filter(|m| m.at > a.ledger.at));
        // The account went on without this character (its file could not be read then).
        let passed = log.moves.iter();
        let passed: Vec<&Move> = passed
            .filter(|m| m.at > seen && m.at <= a.ledger.at)
            .collect();
        if !passed.is_empty() {
            late.extend(&passed);
            let passed: Vec<String> = passed.into_iter().map(describe).collect();
            r.log
                .push(format!("{}: too late for {}", c.name, passed.join(" ")));
            r.loud.push(format!(
                "Some of what {} last moved is not in the stash",
                c.name
            ));
            a.ledger.last.insert(log.who, log.last.min(a.ledger.at));
            r.account = true;
        }
    }
    new.sort_by_key(|m| m.at);
    new.dedup_by_key(|m| m.at);
    // A withdrawal may be missing in a hole: a deposit from before it, done again, would double.
    let (mut from, mut next) = (0, a.ledger.at + 1);
    let mut hole = false;
    for (i, m) in new.iter().enumerate() {
        if m.at != next {
            (from, hole) = (i, true);
        }
        next = m.at + 1;
    }
    late.sort_by_key(|m| m.at);
    late.dedup_by_key(|m| m.at);
    let late: Vec<Move> = late.into_iter().cloned().collect();
    let new: Vec<Move> = new.into_iter().cloned().collect();
    if hole {
        let lost: Vec<String> = new[..from].iter().map(describe).collect();
        r.log.push(format!(
            "moves are missing between #{} and #{}; only what they took out is done: [{}]",
            a.ledger.at,
            new[from].at,
            lost.join(" ")
        ));
        r.loud
            .push("Your stash was behind: some of what moved last is missing".into());
    }
    let mut not_there = NotThere::default();
    for m in &late {
        on_account(a, &not_there.only_out(m));
    }
    let mut missing = Vec::new();
    for (i, m) in new.into_iter().enumerate() {
        r.account = true;
        if i < from {
            on_account(a, &not_there.only_out(&m));
            a.ledger.last.insert(m.who, m.at);
            continue;
        }
        missing.extend(on_account(a, &not_there.spared(&m)));
        r.log
            .push(format!("the account catches up: {}", describe(&m)));
        a.ledger.push(m);
    }
    if !missing.is_empty() {
        let what = missing.join(", ");
        r.log.push(format!("not in the stash: {what}"));
        r.loud
            .push(format!("Taken before, but not in your stash now: {what}"));
    }
}

/// Moves in the account file that a character's file doesn't have.
fn characters_catch_up(a: &Account, chars: &mut [&mut Character], r: &mut Report) {
    for (i, c) in chars.iter_mut().enumerate() {
        let who = c.ledger.who;
        let to = a.ledger.last.get(&who).copied().unwrap_or(0);
        if who == 0 || to <= c.ledger.last {
            continue;
        }
        r.chars.insert(i);
        // (Coins an older save still has in the toll box were back in the purse for these moves.)
        c.take_toll_back();
        let (mut missing, mut waits, mut gap) = (Vec::new(), Vec::new(), false);
        let from = c.ledger.last;
        let moves = a.ledger.moves.iter();
        for m in moves.filter(|m| m.who == who && m.at > from) {
            gap |= m.prev != c.ledger.last;
            let mut now = m.clone();
            if gap {
                // It went in and came out again: the older save still has it.
                now.bag.add.retain(|it| !is_gear_held(c, it));
            }
            let (no, full) = on_character(c, &now);
            missing.extend(no);
            waits.extend(full);
            r.log
                .push(format!("{} catches up: {}", c.name, describe(m)));
            push(&mut c.ledger.moves, m.clone());
            c.ledger.last = m.at;
        }
        if gap || c.ledger.last != to {
            r.log
                .push(format!("{}: moves are missing before #{to}", c.name));
            r.loud.push(format!(
                "{}'s save was old: some of what moved to or from the stash is missing",
                c.name
            ));
            c.ledger.last = to;
        }
        if !missing.is_empty() {
            // (Mostly found after the last save and stored at once: then nothing is wrong.)
            r.log
                .push(format!("{} did not have {}", c.name, missing.join(", ")));
        }
        if !waits.is_empty() {
            r.loud.push(format!(
                "{}'s bag is full: {} waits for room",
                c.name,
                waits.join(", ")
            ));
        }
    }
}

#[cfg(test)]
mod tests;
