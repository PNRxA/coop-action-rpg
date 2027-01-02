//! The bestiary (docs/BESTIARY.md): a page for every foe there is, and how much of it a player has
//! learnt by meeting and beating it. The words are in `data/bestiary.json`; whatever can be looked up
//! (where it lives, what it drops, what its hide is like) is looked up in the same data that the game
//! plays by. Engine-free; the pages are drawn in `nodes/game/bestiary.rs`.

pub mod drops;
pub mod felled;
pub mod page;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::compendium::Compendium;
use super::enemy_ai::{EnemyDef, catalog};
use super::world::WorldDef;

const TEXTS: &str = include_str!("../../../data/bestiary.json");
/// Old Fathom is no kind in `enemies.json` (only what is tied round it is).
pub const FATHOM: &str = "fathom";

/// A blow, in words.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Words {
    pub name: String,
    /// What gives it away.
    pub tell: String,
    /// What to do about it.
    pub answer: String,
}

/// Another shape of the same foe: shown on its page, counted for itself. `key` is a kind of
/// `enemies.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Form {
    pub key: String,
    pub name: String,
    pub text: String,
    /// Blows that it has in words of its own; the rest are as the entry's.
    #[serde(default)]
    pub moves: BTreeMap<String, Words>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Entry {
    pub key: String,
    pub region: Region,
    /// What is said of it before it is met (mini-bosses and rare foes: as in `logic/minis.rs`).
    #[serde(default)]
    rumour: String,
    pub text: String,
    /// What is particular about it, and what one does with that.
    #[serde(default)]
    pub knack: String,
    /// A last word, for whoever knows it inside out.
    pub margin: String,
    /// By the attack's name ([`super::enemy_ai::AttackId::name`]); `walk`: of those that only run.
    pub moves: BTreeMap<String, Words>,
    #[serde(default)]
    pub forms: Vec<Form>,
}

/// The chapters of the book, in the order one comes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    Ruins,
    Crystal,
    Foundry,
    Gale,
    Tide,
    Dusk,
    Eaves,
    Landing,
}

impl Region {
    pub const ALL: [Region; 8] = [
        Region::Ruins,
        Region::Crystal,
        Region::Foundry,
        Region::Gale,
        Region::Tide,
        Region::Dusk,
        Region::Eaves,
        Region::Landing,
    ];
    /// Those that pay for being complete.
    pub const PAID: [Region; 7] = [
        Region::Ruins,
        Region::Crystal,
        Region::Foundry,
        Region::Gale,
        Region::Tide,
        Region::Dusk,
        Region::Eaves,
    ];

    /// As the map calls it.
    pub const fn name(self) -> &'static str {
        match self {
            Region::Ruins => "Mossy Ruins",
            Region::Crystal => "Crystal Caverns",
            Region::Foundry => "Cinderworks",
            Region::Gale => "Galewell",
            Region::Tide => "Slackwater",
            Region::Dusk => "Plumbless",
            Region::Eaves => "Eaves",
            Region::Landing => "Lowest Landing",
        }
    }

    /// The biome whose walls and light it has.
    pub const fn biome(self) -> &'static str {
        match self {
            Region::Ruins => "ruins",
            Region::Crystal => "crystal",
            Region::Foundry => "foundry",
            Region::Gale => "gale",
            Region::Tide => "tide",
            Region::Dusk | Region::Landing => "dusk",
            Region::Eaves => "eaves",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Foe,
    Rare,
    Mini,
    Boss,
    Giant,
}

impl Kind {
    pub const fn name(self) -> &'static str {
        match self {
            Kind::Foe => "Foe",
            Kind::Rare => "Rare foe",
            Kind::Mini => "Mini-boss",
            Kind::Boss => "Boss",
            Kind::Giant => "Something else",
        }
    }

    /// What somebody is called whom nobody has met.
    pub const fn unmet(self) -> &'static str {
        match self {
            Kind::Foe => "A foe not met yet",
            Kind::Rare => "A rare foe not met yet",
            Kind::Mini => "A mini-boss not met yet",
            Kind::Boss => "A boss not met yet",
            Kind::Giant => "Nobody knows what",
        }
    }

    /// Wins after which its page says more: beaten, known, mastered.
    pub const fn steps(self) -> [u32; 3] {
        match self {
            Kind::Foe => [1, 8, 30],
            // (One turns up in eight rests, if that.)
            Kind::Rare => [1, 2, 4],
            Kind::Mini | Kind::Boss => [1, 3, 6],
            Kind::Giant => [1, 2, 4],
        }
    }
}

/// How well a foe is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Rumour,
    /// Met: what it looks like, what it is, and its first blow.
    Seen,
    /// Beaten: every blow, and what it drops.
    Beaten,
    /// Beaten often: its habits and hide, and the odds.
    Known,
    /// Its numbers, and the last word.
    Mastered,
}

impl Step {
    pub const fn name(self) -> &'static str {
        match self {
            Step::Rumour => "Rumour",
            Step::Seen => "Seen",
            Step::Beaten => "Beaten",
            Step::Known => "Well known",
            Step::Mastered => "Mastered",
        }
    }
}

#[derive(Deserialize)]
struct File {
    entries: Vec<Entry>,
}

/// Every entry, in the order of the book.
pub fn entries() -> &'static [Entry] {
    static BOOK: OnceLock<Vec<Entry>> = OnceLock::new();
    BOOK.get_or_init(|| {
        serde_json::from_str::<File>(TEXTS)
            .expect("bestiary.json")
            .entries
    })
}

/// The entry for a kind, whichever of its forms it is, and its number.
pub fn of(kind: &str) -> Option<(usize, &'static Entry)> {
    let mut all = entries().iter().enumerate();
    all.find(|(_, e)| e.key == kind || e.forms.iter().any(|f| f.key == kind))
}

impl Entry {
    pub fn def(&self) -> Option<&'static EnemyDef> {
        catalog().by_name(&self.key)
    }

    pub fn name(&self) -> &str {
        self.def().map_or("Old Fathom", |d| d.name.as_str())
    }

    pub fn kind(&self) -> Kind {
        match self.def() {
            None => Kind::Giant,
            Some(d) if d.is_boss() => Kind::Boss,
            Some(d) if d.is_mini() => Kind::Mini,
            Some(d) if d.is_rare() => Kind::Rare,
            _ => Kind::Foe,
        }
    }

    /// What one hears before one has met it. No name, and of bosses no more than that.
    pub fn rumour(&self) -> String {
        match self.def() {
            Some(d) if d.is_rare() => {
                format!("What gives it away: {}.", super::minis::hint_of(d))
            }
            Some(d) if d.is_mini() => super::minis::hint_of(d).to_owned(),
            _ => self.rumour.clone(),
        }
    }

    pub fn count(&self, book: &Compendium) -> u32 {
        book.kills_of(&self.key)
    }

    pub fn step(&self, book: &Compendium) -> Step {
        let n = self.count(book);
        let [beaten, known, mastered] = self.kind().steps();
        if n >= mastered {
            Step::Mastered
        } else if n >= known {
            Step::Known
        } else if n >= beaten {
            Step::Beaten
        } else if book.met(&self.key) || self.forms.iter().any(|f| book.met(&f.key)) {
            Step::Seen
        } else {
            Step::Rumour
        }
    }

    /// Wins until its page says more (none: it says all).
    pub fn to_go(&self, book: &Compendium) -> Option<u32> {
        let n = self.count(book);
        let next = self.kind().steps().into_iter().find(|s| *s > n)?;
        Some(next - n)
    }
}

/// How many of a region there are, and how many of them were beaten.
pub fn tally(region: Region, book: &Compendium) -> (u32, u32) {
    let all = entries().iter().filter(|e| e.region == region);
    all.fold((0, 0), |(done, n), e| {
        (done + u32::from(e.count(book) > 0), n + 1)
    })
}

/// Zones in which a kind stands by itself (called helpers don't live there), the lowest first.
pub fn homes(world: &WorldDef, kind: &str) -> Vec<String> {
    let Some(def) = catalog().by_name(kind) else {
        return Vec::new();
    };
    let mut out: Vec<(u16, String)> = world
        .zones
        .values()
        .filter(|z| {
            z.miniboss.as_ref().is_some_and(|(k, _)| def.matches(k))
                || z.enemy_spawns().iter().any(|(k, _)| def.matches(k))
        })
        .map(|z| (super::balance::balance().zone_level(&z.id), z.id.clone()))
        .collect();
    out.sort();
    // (Somebody who only ever comes when called lives where they are called.)
    if out.is_empty() {
        let called = |z: &&super::zone::ZoneDef| {
            let mut all = z.enemy_spawners().into_iter();
            all.any(|(e, _)| def.matches(&e.kind))
        };
        let all = world.zones.values().filter(called);
        out = all
            .map(|z| (super::balance::balance().zone_level(&z.id), z.id.clone()))
            .collect();
        out.sort();
    }
    out.into_iter().map(|(_, z)| z).collect()
}

// -- looking through the book -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// Region by region, the way one comes through them.
    #[default]
    Place,
    Name,
    /// The most often beaten first.
    Beaten,
    /// What takes the fewest wins to say more.
    Nearest,
}

impl Order {
    pub const ALL: [Order; 4] = [Order::Place, Order::Name, Order::Beaten, Order::Nearest];
    pub const fn name(self) -> &'static str {
        match self {
            Order::Place => "by place",
            Order::Name => "by name",
            Order::Beaten => "most beaten",
            Order::Nearest => "nearly there",
        }
    }
}

/// What of the book is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub region: Option<Region>,
    pub kind: Option<Kind>,
    pub order: Order,
}

fn turn<T: Copy + PartialEq>(all: &[T], now: Option<T>, back: bool) -> Option<T> {
    let n = all.len() + 1;
    let at = now
        .and_then(|x| all.iter().position(|a| *a == x))
        .map_or(0, |i| i + 1);
    let to = if back { at + n - 1 } else { at + 1 } % n;
    to.checked_sub(1).map(|i| all[i])
}

impl Look {
    /// The button's next (or last) choice: 0 region, 1 kind, 2 order.
    pub fn press(&mut self, button: usize, back: bool) {
        const KINDS: [Kind; 4] = [Kind::Foe, Kind::Rare, Kind::Mini, Kind::Boss];
        match button {
            0 => self.region = turn(&Region::ALL, self.region, back),
            1 => self.kind = turn(&KINDS, self.kind, back),
            _ => {
                let n = Order::ALL.len();
                let at = Order::ALL.iter().position(|o| *o == self.order);
                let at = at.unwrap_or(0) + if back { n - 1 } else { 1 };
                self.order = Order::ALL[at % n];
            }
        }
    }

    /// Entries (by number) that it shows, in its order.
    pub fn rows(&self, book: &Compendium) -> Vec<usize> {
        let fits = |e: &Entry| {
            let kind = match e.kind() {
                Kind::Giant => Kind::Boss,
                k => k,
            };
            self.region.is_none_or(|r| r == e.region) && self.kind.is_none_or(|k| k == kind)
        };
        let all = entries();
        let mut v: Vec<usize> = (0..all.len()).filter(|i| fits(&all[*i])).collect();
        match self.order {
            Order::Place => {}
            // (What one hasn't met has no name yet: at the end, and in no order that tells.)
            Order::Name => v.sort_by_key(|i| {
                let e = &all[*i];
                let met = e.step(book) > Step::Rumour;
                let name = e.name();
                let name = name.strip_prefix("The ").unwrap_or(name).to_lowercase();
                (!met, if met { name } else { String::new() })
            }),
            Order::Beaten => v.sort_by_key(|i| std::cmp::Reverse(all[*i].count(book))),
            Order::Nearest => v.sort_by_key(|i| {
                let e = &all[*i];
                (
                    e.step(book) == Step::Rumour,
                    e.to_go(book).unwrap_or(u32::MAX),
                )
            }),
        }
        v
    }
}

/// A page that says more after a win than before: what to tell the player (`before`: the book as it was).
pub fn grown(kind: &str, before: Step, book: &Compendium) -> Option<String> {
    let (_, e) = of(kind)?;
    let now = e.step(book);
    (now > before).then(|| match now {
        Step::Mastered => format!("Bestiary: {}, known inside out", e.name()),
        Step::Known => format!("Bestiary: {}'s habits and odds", e.name()),
        Step::Beaten => format!("Bestiary: {}'s blows and spoils", e.name()),
        _ => format!("Bestiary: a page for {}", e.name()),
    })
}

/// [`Entry::step`] of the page that a kind is on.
pub fn step_of(kind: &str, book: &Compendium) -> Step {
    of(kind).map_or(Step::Mastered, |(_, e)| e.step(book))
}

#[cfg(test)]
mod tests;
