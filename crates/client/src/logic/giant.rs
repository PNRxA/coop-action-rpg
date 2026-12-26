//! What Old Fathom gives back (docs/OLD_FATHOM.md, "Rewards"): how a fight is shared out, what a win and a
//! loss bring, the gifts in their order, and what a call costs. Pure rules, unit-tested; they are handed
//! out in `nodes/game/giant_pay.rs`. The fight itself is elsewhere.
//!
//! - A fight is paid once for each character, by its number, whatever reconnects.
//! - The first win of a day pays in full and brings the next gift this character lacks, so none can be
//!   missed. More wins on the same day pay less a minute than any zone.
//! - Five of the gifts belong to the account, like all looks, titles and companions. A character whose account
//!   has one already gets the next instead ([`sync`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::account::Account;
use super::character::Character;
use super::cosmetic_catalog::{SourceKind, catalog};
use super::deeds::notes;
use super::items::DefId;

/// Coins for sending a light down the line; one player pays for all.
pub const CALL_COINS: u32 = 400;
/// Seconds after a defeat in which the next call is free.
pub const FREE_AFTER_LOSS: u64 = 900;
/// Fights remembered as settled.
const SETTLED_KEPT: usize = 32;

/// What a player did in one fight.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    /// Seconds there while it was fought.
    pub present: f32,
    /// Damage of theirs on its parts, as a share of what one player's fair share is (1.0: a full fair
    /// share for the whole fight).
    pub blows: f32,
    /// Seconds at a winch.
    pub turned: f32,
    /// Lost lanterns brought to the Low Lamp.
    pub carried: u32,
    /// Ravels felled.
    pub guarded: u32,
    /// Friends got up.
    pub raised: u32,
}

/// How a fight ended.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outcome {
    pub won: bool,
    pub secs: f32,
    /// What was left of its hold, 0..1.
    pub hold: f32,
    pub level: u16,
    /// How dark the world was in which it ended.
    pub dusk: u8,
}

/// Whoever did nothing and was there for less than this took no part.
const MIN_PRESENT: f32 = 30.0;
/// The least time that what somebody did is measured by: one blow at the very end is not a fight's work.
const LEAST_TIME: f32 = 60.0;
/// The most that one kind of work counts for: two kinds, or a bit of three, make a full effort.
const KIND_CAP: f32 = 0.6;
/// Of a player's time, how much at a winch is a full part of that work (the haul is one part of three).
const TURN_PART: f32 = 0.2;
/// Lanterns and ravels a minute that are a full part.
const LANTERNS_A_MINUTE: f32 = 0.5;
const RAVELS_A_MINUTE: f32 = 1.0;
/// Friends got up that are one, whenever it was.
const FRIENDS_UP: f32 = 3.0;

fn sound(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

impl Mine {
    fn idle(&self) -> bool {
        sound(self.blows) <= 0.0
            && sound(self.turned) <= 0.0
            && self.carried == 0
            && self.guarded == 0
            && self.raised == 0
    }

    /// 0..1: what they did for the time they were there, every kind up to its cap.
    fn effort(&self, secs: f32) -> f32 {
        let there = sound(self.present).max(LEAST_TIME);
        let whole = sound(secs).max(LEAST_TIME);
        let minutes = there / 60.0;
        let parts = [
            sound(self.blows) / (there / whole).min(1.0),
            sound(self.turned) / (there * TURN_PART),
            self.carried as f32 / (minutes * LANTERNS_A_MINUTE),
            self.guarded as f32 / (minutes * RAVELS_A_MINUTE),
            self.raised as f32 / FRIENDS_UP,
        ];
        let sum: f32 = parts.iter().map(|p| p.min(1.0) * KIND_CAP).sum();
        sum.min(1.0)
    }
}

/// Which part of the pay is theirs: None if they took no part, else 0.5 to 1.2. A half for being
/// there, a half for the effort, and up to a fifth more for having kept it up from beginning to end.
pub fn share(m: &Mine, o: &Outcome) -> Option<f32> {
    if m.idle() && sound(m.present) < MIN_PRESENT {
        return None;
    }
    let effort = m.effort(o.secs);
    let stayed = (sound(m.present) / sound(o.secs).max(LEAST_TIME)).min(1.0);
    let kept_up = stayed * (effort / KIND_CAP).min(1.0);
    Some((0.5 + 0.5 * effort + 0.2 * kept_up).clamp(0.5, 1.2))
}

/// What it has kept for somebody. The order is the one they come in: the first three together with the
/// first win ever, then one with the first win of each day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gift {
    /// *the Fathomed*.
    Title,
    /// A furnishing.
    Thumbprint,
    /// The named coat (1733).
    DeepPockets,
    /// Someone's Kettle (hip look).
    Kettle,
    /// The companion.
    Ravel,
    /// The named cape (1734).
    OwedAndPaid,
    /// Crooked Chimney (hat look).
    Chimney,
    /// Rope-Bound Coat (top look).
    RopeCoat,
    /// Beard of Lines (cape look).
    LineCape,
    /// A furnishing.
    LostDoor,
}

/// The title of the first win.
pub const TITLE: &str = "the_fathomed";

impl Gift {
    pub const ALL: [Gift; 10] = [
        Gift::Title,
        Gift::Thumbprint,
        Gift::DeepPockets,
        Gift::Kettle,
        Gift::Ravel,
        Gift::OwedAndPaid,
        Gift::Chimney,
        Gift::RopeCoat,
        Gift::LineCape,
        Gift::LostDoor,
    ];
    /// These come together.
    pub const FIRST: [Gift; 3] = [Gift::Title, Gift::Thumbprint, Gift::DeepPockets];

    /// Its name in saves, and in the sources of the looks and the furnishings.
    pub const fn id(self) -> &'static str {
        match self {
            Gift::Title => "title",
            Gift::Thumbprint => "thumbprint",
            Gift::DeepPockets => "deep_pockets",
            Gift::Kettle => "kettle",
            Gift::Ravel => "ravel",
            Gift::OwedAndPaid => "owed_and_paid",
            Gift::Chimney => "chimney",
            Gift::RopeCoat => "rope_coat",
            Gift::LineCape => "line_cape",
            Gift::LostDoor => "lost_door",
        }
    }

    pub fn from_id(id: &str) -> Option<Gift> {
        Gift::ALL.into_iter().find(|g| g.id() == id)
    }

    /// The named piece it is.
    pub const fn item(self) -> Option<DefId> {
        match self {
            Gift::DeepPockets => Some(1733),
            Gift::OwedAndPaid => Some(1734),
            _ => None,
        }
    }

    /// The key of the furnishing it is.
    pub const fn furnishing(self) -> Option<&'static str> {
        match self {
            Gift::Thumbprint => Some("thumbprint"),
            Gift::LostDoor => Some("lost_door"),
            _ => None,
        }
    }

    /// A look, a title or a companion: any character of the account has it.
    pub const fn of_account(self) -> bool {
        self.item().is_none() && self.furnishing().is_none()
    }

    /// The unlock key of the look or companion it is.
    pub fn cosmetic(self) -> Option<String> {
        let mine = |s: &super::cosmetic_catalog::Source| {
            s.kind == SourceKind::Giant && s.gift.as_deref() == Some(self.id())
        };
        let look = catalog().items.iter().find(|i| mine(&i.source));
        let pet = catalog().companions.iter().find(|c| mine(&c.source));
        look.map(|i| format!("item/{}", i.id))
            .or(pet.map(|c| format!("companion/{}", c.id)))
    }

    /// In words, for the results.
    pub fn describe(self) -> String {
        let title = |id| super::compendium::title_name(id).unwrap_or(id);
        if self == Gift::Title {
            return format!("Title: {}", title(TITLE));
        }
        if let Some(d) = self.item().and_then(super::items::item_def) {
            return format!("Named gear: {}", d.name);
        }
        if let Some(key) = self.furnishing() {
            let f = super::lodging::catalog::catalog().get(key);
            return format!("For your lodging: {}", f.map_or(key, |f| f.name.as_str()));
        }
        let key = self.cosmetic().unwrap_or_default();
        let name = super::cosmetic_catalog::key_name(&key).unwrap_or_default();
        if self == Gift::Ravel {
            format!("Companion: {name}")
        } else {
            format!("Look: {name}")
        }
    }

    fn had(self, a: &Account) -> bool {
        if self == Gift::Title {
            return a.titles.contains(TITLE);
        }
        self.cosmetic().is_some_and(|k| a.cosmetics.contains(&k))
    }
}

/// Where title `id` comes from, if from here (the compendium's list of titles).
pub fn title_from(id: &str) -> Option<String> {
    (id == TITLE).then(|| "seeing Old Fathom off".to_owned())
}

/// What a fight pays one player.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pay {
    pub coins: u32,
    /// Skill XP of a flat source: a skill takes it scaled with its level, like a trial's.
    pub xp: u32,
    /// Each as from an elite on the first win of a day, else as from an ordinary foe.
    pub loot_rolls: u32,
    pub gifts: Vec<Gift>,
    pub first_ever: bool,
    pub first_today: bool,
    pub share: f32,
    /// The level of the fight, for the loot, and how dark its world was.
    pub level: u16,
    pub dusk: u8,
    /// There is a gift left for another day.
    pub more: bool,
}

/// Coins and XP of the first win of a day, for each level of the fight: with the loot what twelve to fifteen
/// minutes in the last zones bring (`balance_sim`, `old_fathom_pays_once_a_day_and_is_no_farm`).
const FIRST_COINS: f32 = 68.0;
const FIRST_XP: f32 = 570.0;
/// The same for every other win of that day: with the loot less than a call costs.
const AGAIN_COINS: f32 = 1.9;
const AGAIN_XP: f32 = 60.0;
/// Loot rolls of the first win of a day (each an elite's), and of the others (an ordinary foe's).
const FIRST_ROLLS: u32 = 4;
const AGAIN_ROLLS: u32 = 1;
/// Of another win's coins and XP, what a defeat pays that came within a hair of it.
const LOST: f32 = 0.6;

/// What a character has had of Old Fathom (`Character::giant`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct GiantSave {
    pub wins: u32,
    /// The day of the last first win that was paid.
    pub day: Option<u32>,
    /// The fights that were settled, the newest last.
    pub settled: Vec<u64>,
    pub had: BTreeSet<Gift>,
    /// The next call is free: a fight that this character paid for broke off.
    pub credit: bool,
    /// Until then (unix seconds) a call is free: it hasn't gone far.
    pub free_until: u64,
    /// The fight under way, and what was done in it.
    pub under_way: Option<(u64, Mine)>,
    /// A fight that is won, but hasn't been paid yet: it is as soon as it can be, whatever happens to the game until then.
    pub won: Option<(u64, Outcome)>,
    /// The fight that this character called and paid for, until its end is known.
    pub paid_for: Option<u64>,
}

/// Field by field: one that can't be read, or a gift of a newer game, costs nothing else.
impl From<Value> for GiantSave {
    fn from(v: Value) -> Self {
        fn get<T: serde::de::DeserializeOwned + Default>(v: &Value) -> T {
            T::deserialize(v).unwrap_or_default()
        }
        fn list<T: serde::de::DeserializeOwned>(v: &Value) -> Vec<T> {
            let all = v.as_array().into_iter().flatten();
            all.filter_map(|x| T::deserialize(x).ok()).collect()
        }
        let mut s = Self {
            wins: get(&v["wins"]),
            day: get(&v["day"]),
            settled: list(&v["settled"]),
            had: list(&v["had"]).into_iter().collect(),
            credit: get(&v["credit"]),
            free_until: get(&v["free_until"]),
            under_way: get(&v["under_way"]),
            won: get(&v["won"]),
            paid_for: get(&v["paid_for"]),
        };
        s.forget();
        s
    }
}

impl GiantSave {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn forget(&mut self) {
        let old = self.settled.len().saturating_sub(SETTLED_KEPT);
        self.settled.drain(..old);
    }

    /// This character has been in a fight with it.
    pub fn met(&self) -> bool {
        self.wins > 0 || !self.settled.is_empty() || self.under_way.is_some()
    }

    pub fn is_settled(&self, fight: u64) -> bool {
        self.settled.contains(&fight)
    }

    // -- the fight under way --------------------------------------------------------------------

    /// What was done so far in `fight` (nothing in one that is another or settled).
    pub fn mine(&self, fight: u64) -> Mine {
        match self.under_way {
            Some((n, m)) if n == fight && !self.is_settled(fight) => m,
            _ => Mine::default(),
        }
    }

    /// Keeps `m` for `fight`, so that whoever reconnects goes on with it.
    pub fn keep(&mut self, fight: u64, m: Mine) {
        if !self.is_settled(fight) {
            self.under_way = Some((fight, m));
        }
    }

    // -- calling it -----------------------------------------------------------------------------

    /// What a call costs `now` (unix seconds).
    pub fn call_costs(&self, now: u64) -> u32 {
        if self.credit || self.just_lost(now) {
            0
        } else {
            CALL_COINS
        }
    }

    /// (A clock that was far ahead once must not make calls free for good.)
    fn just_lost(&self, now: u64) -> bool {
        now < self.free_until && self.free_until - now <= FREE_AFTER_LOSS
    }

    /// It was called `now`: that is fight number `fight`. A credit is only used up where the call wasn't free anyway.
    pub fn called(&mut self, now: u64, fight: u64) {
        if !self.just_lost(now) {
            self.credit = false;
        }
        self.free_until = 0;
        // (One they paid for before, and that never came to its end: the credit is still theirs.)
        self.credit |= self.paid_for.is_some_and(|f| f != fight);
        self.paid_for = Some(fight);
    }

    /// `fight` broke off. True if this character had paid for it: the next call is free.
    pub fn broke_off(&mut self, fight: u64) -> bool {
        let mine = self.paid_for == Some(fight);
        if mine {
            self.paid_for = None;
            self.credit = true;
        }
        mine
    }

    /// `fight` has come to its end, or its caller has gone away from it: it was what they paid for.
    pub fn had_it(&mut self, fight: u64) {
        self.paid_for = self.paid_for.filter(|f| *f != fight);
    }

    /// The fight was lost `now`: for a quarter of an hour a call is free.
    pub fn lost(&mut self, now: u64) {
        self.free_until = now.saturating_add(FREE_AFTER_LOSS);
    }

    // -- the end --------------------------------------------------------------------------------

    /// What comes with the next first win of a day: whatever is lacking, in the order of [`Gift::ALL`].
    fn next(&self) -> Vec<Gift> {
        let lacks = |g: &Gift| !self.had.contains(g);
        let first: Vec<Gift> = Gift::FIRST.into_iter().filter(lacks).collect();
        if first.is_empty() {
            Gift::ALL.into_iter().find(lacks).into_iter().collect()
        } else {
            first
        }
    }

    /// `fight` is over, on `day`: what it pays this character. None if it was settled already, or they
    /// took no part.
    pub fn settle(&mut self, fight: u64, o: &Outcome, m: &Mine, day: u32) -> Option<Pay> {
        if self.is_settled(fight) {
            return None;
        }
        let share = share(m, o)?;
        self.settled.push(fight);
        self.forget();
        if self.under_way.is_some_and(|(n, _)| n == fight) {
            self.under_way = None;
        }
        if self.won.is_some_and(|(n, _)| n == fight) {
            self.won = None;
        }
        let level = f32::from(o.level.max(1));
        let much = |each: f32| (each * level * share).round() as u32;
        let mut pay = Pay {
            share,
            level: o.level.max(1),
            dusk: o.dusk,
            ..Pay::default()
        };
        if !o.won {
            let hold = if o.hold.is_finite() { o.hold } else { 1.0 };
            let down = (1.0 - hold).clamp(0.0, 1.0) * LOST;
            pay.coins = much(AGAIN_COINS * down);
            pay.xp = much(AGAIN_XP * down);
            return Some(pay);
        }
        pay.first_ever = self.wins == 0;
        // (Two clocks make no two days of one: a day that is over is no new one. One far ahead was wrong.)
        pay.first_today = (self.day).is_none_or(|had| day > had || had - day > 7);
        self.wins = self.wins.saturating_add(1);
        if !pay.first_today {
            pay.more = !self.next().is_empty();
            pay.coins = much(AGAIN_COINS);
            pay.xp = much(AGAIN_XP);
            pay.loot_rolls = AGAIN_ROLLS;
            return Some(pay);
        }
        self.day = Some(day);
        pay.coins = much(FIRST_COINS);
        pay.xp = much(FIRST_XP);
        pay.gifts = self.next();
        self.had.extend(&pay.gifts);
        pay.loot_rolls = FIRST_ROLLS + u32::from(pay.gifts.is_empty());
        Some(pay)
    }
}

/// Both files know the same: what the account has counts as had by this character, whose next gift is
/// then one it lacks; and a title of an account that lost it (an older game drops what it doesn't know)
/// comes back. (The looks, the companion and the furnishings follow [`GiantSave::had`] by their
/// sources.) True if the account changed.
pub fn sync(a: &mut Account, c: &mut Character) -> bool {
    for g in Gift::ALL.into_iter().filter(|g| g.of_account()) {
        if !c.giant.had.contains(&g) && g.had(a) {
            c.giant.had.insert(g);
        }
    }
    c.giant.had.contains(&Gift::Title) && a.titles.insert(TITLE.to_owned())
}

/// One of ours brought a lost lantern to the Low Lamp.
pub fn lantern_brought() {
    notes::add("lamp_bearers", 1);
}

/// It waved, and we waved back.
pub fn waved_back() {
    notes::add("it_waved", 1);
}

#[cfg(test)]
mod tests;
