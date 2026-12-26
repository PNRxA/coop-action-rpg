//! Where named pieces come from, how often, and how bad luck ends. Every player rolls for their own
//! character when their client hears of the kill, the run or the fathom, as for all loot.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{made, of, pieces};
use crate::logic::balance::balance;
use crate::logic::character::Character;
use crate::logic::compendium::Compendium;
use crate::logic::dusk;
use crate::logic::items::{DefId, Item};
use crate::logic::loot::Rng;
use crate::logic::world::WorldDef;

/// One place to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// An act boss, by its kind.
    Boss(&'static str),
    Mini(&'static str),
    Rare(&'static str),
    /// The ordinary foes of a zone.
    Zone(&'static str),
    Trials,
    Sounding,
    /// Any act boss in a world at least this dark (`logic/dusk.rs`).
    Dusk(u8),
    /// Old Fathom gives them back, one after the other: no dice, no luck (`logic/giant.rs`).
    Giant,
}

use Source::{Boss, Dusk, Giant, Mini, Rare, Sounding, Trials, Zone};

/// The odds at a source: a try brings a piece with `per_mille`; after `sure` tries without one the next
/// comes in any case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Odds {
    pub per_mille: u32,
    pub sure: u16,
}

/// An elite counts as so many ordinary foes.
pub const ELITE_TRIES: u16 = 5;
/// Fathoms above this one bring nothing.
pub const SOUNDING_FROM: u16 = 3;

/// Which piece comes from where, and the rumour of it before its source is known.
pub const SOURCES: [(DefId, Source, &str); 34] = [
    (
        1701,
        Rare("cutpurse"),
        "A thief in the ruins is said to steal with one hand and wave with another.",
    ),
    (
        1702,
        Trials,
        "The trial wardens keep a blade for whoever learns to wait.",
    ),
    (
        1703,
        Boss("colossus"),
        "Something huge below the shards lifts its fist like a lid.",
    ),
    (
        1704,
        Mini("weathercock"),
        "Up where the wind turns, someone keeps everybody at a distance.",
    ),
    (
        1705,
        Mini("assayer"),
        "Before you are weighed, there are papers to sign.",
    ),
    (
        1706,
        Boss("kilnwraith"),
        "What is thrown into the great kiln comes back.",
    ),
    (
        1707,
        Mini("upstairs"),
        "Somebody complains about the noise, and rings a bell about it.",
    ),
    (
        1708,
        Boss("counterpoise"),
        "The great scales were tipped once, by a straw.",
    ),
    (
        1709,
        Boss("soughmother"),
        "The wind takes arrows down to the Throat. Some were on their way home.",
    ),
    (
        1710,
        Zone("wreckers_row"),
        "Wreckers mend their own things. Quickly, and at a run.",
    ),
    (
        1711,
        Mini("figurehead"),
        "A wooden lady skips stones across the wrecks at night.",
    ),
    (
        1712,
        Boss("falselight"),
        "A light in the harbour beckons. It isn't the lighthouse.",
    ),
    (
        1713,
        Rare("threadbare"),
        "Something in the Plumbless wears everything its cousins wore.",
    ),
    (
        1714,
        Zone("slag_galleries"),
        "The galleries are never cold. Someone is expecting guests.",
    ),
    (
        1715,
        Boss("falselight"),
        "A drowned keeper locked his door so well that he took it along.",
    ),
    (
        1716,
        Boss("colossus"),
        "The arena had a doorkeeper once. His coat is still on duty.",
    ),
    (
        1717,
        Boss("counterpoise"),
        "Nobody comes down harder than what hangs on the great balance.",
    ),
    (
        1718,
        Sounding,
        "Deep down the line there was a sickroom, and a cap on a nail.",
    ),
    (
        1719,
        Mini("snuffer"),
        "Whoever puts out the lights must sleep under something.",
    ),
    (
        1720,
        Trials,
        "A trial warden walks the rooms at night with a light in a pocket.",
    ),
    (
        1721,
        Rare("tuningtoad"),
        "Something in the caves whispers the next line before you know it.",
    ),
    (
        1722,
        Zone("echo_pools"),
        "In the pools everything is said twice. Someone dressed for it.",
    ),
    (
        1723,
        Mini("standard"),
        "A curtain came down on the bridges and somebody took it for a flag.",
    ),
    (
        1724,
        Rare("windhopper"),
        "Tracks on the Galewell's ledges: one small hole every four yards.",
    ),
    (
        1725,
        Boss("soughmother"),
        "A letter went into the Throat, and flew out again.",
    ),
    (
        1726,
        Zone("whisper_nook"),
        "In the Nook you can hear three soft things going up and down.",
    ),
    (
        1727,
        Sounding,
        "Moths live far down the line. They eat well.",
    ),
    (
        1728,
        Boss("kilnwraith"),
        "Only one ever left the great kiln in time. In very good boots.",
    ),
    (
        1729,
        Mini("ferrymaster"),
        "The ferryman lets his coat stand in for him when the fare is late.",
    ),
    (
        1730,
        Dusk(1),
        "Where a world is let go dark, someone collects its candle ends.",
    ),
    (
        1731,
        Dusk(2),
        "By night the great ones cast a shadow that gets there before them.",
    ),
    (
        1732,
        Dusk(3),
        "On nights without a moon it is hard to say which day it is. A tailor made use of that.",
    ),
    (
        1733,
        Giant,
        "Whatever falls off the world is picked up and put somewhere safe. It must have somewhere to put it.",
    ),
    (
        1734,
        Giant,
        "Below the last landing somebody keeps a very long account of what belongs to whom.",
    ),
];

impl Source {
    pub fn of(id: DefId) -> Option<Source> {
        SOURCES.iter().find(|s| s.0 == id).map(|s| s.1)
    }

    pub fn hint(id: DefId) -> &'static str {
        SOURCES.iter().find(|s| s.0 == id).map_or("", |s| s.2)
    }

    /// What it is counted under in the save.
    pub fn key(self) -> String {
        match self {
            Boss(k) | Mini(k) | Rare(k) => k.to_owned(),
            Zone(z) => format!("zone/{z}"),
            Trials => "trials".to_owned(),
            Sounding => "sounding".to_owned(),
            Dusk(n) => format!("dusk/{n}"),
            Giant => "giant".to_owned(),
        }
    }

    pub const fn odds(self) -> Odds {
        let (per_mille, sure) = match self {
            Boss(_) => (300, 5),
            Mini(_) => (200, 7),
            Rare(_) => (500, 3),
            Zone(_) => (6, 300),
            Trials => (200, 8),
            Sounding => (60, 30),
            Dusk(_) => (150, 8),
            // (Never by chance.)
            Giant => (0, u16::MAX),
        };
        Odds { per_mille, sure }
    }

    pub fn pieces(self) -> impl Iterator<Item = DefId> {
        SOURCES.iter().filter(move |s| s.1 == self).map(|s| s.0)
    }

    /// The name of the place or the foe, in words (`world`: for the zones' names).
    pub fn place(self, world: &WorldDef) -> String {
        let foe = |k: &str| {
            let d = crate::logic::enemy_ai::catalog().by_name(k);
            d.map_or_else(|| k.to_owned(), |d| d.name.clone())
        };
        match self {
            Boss(k) | Mini(k) | Rare(k) => foe(k),
            Zone(z) => world.zone(z).map_or(z.to_owned(), |z| z.name.clone()),
            Trials => "The Lantern Trials".to_owned(),
            Sounding => "The Sounding".to_owned(),
            Dusk(n) => format!("{} and darker", dusk::step(n).name),
            Giant => "Old Fathom".to_owned(),
        }
    }

    /// What one does there for a try, in words.
    pub fn how(self, world: &WorldDef) -> String {
        let p = self.place(world);
        match self {
            Boss(_) => format!("Beat {p}, again and again if need be."),
            Mini(_) => format!("Beat {p}. It is back after a rest."),
            Rare(_) => format!("Catch {p}. A rest may bring one out."),
            Zone(_) => format!("Any foe in {p}; an elite counts as {ELITE_TRIES}."),
            Trials => "Finish a trial that pays.".to_owned(),
            Dusk(n) => format!(
                "Beat any act\'s boss in a world as dark as {} or darker.",
                dusk::step(n).name
            ),
            Giant => "See Old Fathom off, down on the Lowest Landing.".to_owned(),
            Sounding => format!("Clear fathoms, from the {SOUNDING_FROM}rd down."),
        }
    }

    /// Whether this character, or anybody of the account, has been there: then the piece is no rumour any
    /// more.
    pub fn met(self, c: &Character, book: &Compendium) -> bool {
        match self {
            Boss(k) => c.bosses_defeated.contains(k) || book.kills.get(k).is_some_and(|n| *n > 0),
            Mini(k) => c.minis_met.contains(k) || book.minis.contains_key(k),
            Rare(k) => book.rares.contains_key(k),
            Zone(z) => book.zones.contains(z),
            Trials => !c.trials.bests.is_empty(),
            Sounding => c.sounding.best > 0,
            Dusk(n) => c.named.dark >= n,
            Giant => c.giant.met(),
        }
    }
}

/// How far a character's luck is, and what of the named pieces it has had.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedSave {
    /// Tries without a piece, by source.
    pub tries: BTreeMap<String, u16>,
    /// What dropped for this character (or came to it): not before the others of its source again.
    pub had: BTreeSet<DefId>,
    /// The darkest world it has been in.
    pub dark: u8,
}

impl NamedSave {
    pub fn is_empty(&self) -> bool {
        self.tries.is_empty() && self.had.is_empty() && self.dark == 0
    }

    pub fn tries_at(&self, src: Source) -> u16 {
        self.tries.get(&src.key()).copied().unwrap_or(0)
    }

    /// `tries` more at `src`: the piece they bring, if any. `more`: percent on top of the odds
    /// (100 = as they are).
    pub fn roll(&mut self, src: Source, tries: u16, more: u32, rng: &mut Rng) -> Option<DefId> {
        let odds = src.odds();
        let n = self.tries.entry(src.key()).or_default();
        let mut hit = false;
        for _ in 0..tries {
            *n = n.saturating_add(1);
            // (Both, always: the dice fall the same whatever the count says.)
            let lucky = rng.below(1000) < odds.per_mille * more / 100;
            hit |= lucky || *n > odds.sure;
        }
        if !hit {
            return None;
        }
        *n = 0;
        let all: Vec<DefId> = src.pieces().collect();
        let fresh: Vec<DefId> = all
            .iter()
            .copied()
            .filter(|d| !self.had.contains(d))
            .collect();
        let pool = if fresh.is_empty() { all } else { fresh };
        let id = *pool.get(rng.below(pool.len() as u32) as usize)?;
        self.had.insert(id);
        Some(id)
    }
}

/// The item level a piece comes at for `c` in a place of `level`: the place's, the character's own, or
/// that of the furthest boss it has beaten. So an early source is worth a visit at any time.
pub fn made_at(c: &Character, level: u16) -> u16 {
    let arenas = [
        ("colossus", "shardcrown_arena"),
        ("kilnwraith", "wraith_arena"),
        ("soughmother", "sough_arena"),
        ("falselight", "false_harbour"),
        ("counterpoise", "great_balance"),
    ];
    let been = arenas
        .iter()
        .filter(|(k, _)| c.bosses_defeated.contains(*k))
        .map(|(_, z)| balance().zone_level(z))
        .max()
        .unwrap_or(1);
    level.max(c.combat_level()).max(been).max(1)
}

/// `tries` at `src` for `c`: written down, and what they bring.
pub fn drop_from(
    c: &mut Character,
    src: Source,
    tries: u16,
    more: u32,
    level: u16,
    rng: &mut Rng,
) -> Option<Item> {
    let id = c.named.roll(src, tries, more, rng)?;
    made(id, made_at(c, level), rng)
}

/// The source that a fallen foe is, if it is one: act bosses, mini-bosses and rare foes by their kind.
pub fn of_foe(kind: &str) -> Option<Source> {
    SOURCES
        .iter()
        .map(|s| s.1)
        .find(|s| matches!(s, Boss(k) | Mini(k) | Rare(k) if *k == kind))
}

pub fn of_zone(zone: &str) -> Option<Source> {
    SOURCES
        .iter()
        .map(|s| s.1)
        .find(|s| matches!(s, Zone(z) if *z == zone))
}

/// What a player knows about a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Known {
    /// Only the rumour.
    Rumour,
    /// What it does and where it comes from.
    Heard,
    Found,
}

pub fn known(id: DefId, c: &Character, book: &Compendium) -> Known {
    if book.items.contains(&id) || c.named.had.contains(&id) {
        return Known::Found;
    }
    let met = Source::of(id).is_some_and(|s| s.met(c, book));
    if met || book.named_seen.contains(&id) {
        Known::Heard
    } else {
        Known::Rumour
    }
}

/// How many of the pieces are found.
pub fn found(c: &Character, book: &Compendium) -> usize {
    let all = pieces().iter();
    all.filter(|p| known(p.def.id, c, book) == Known::Found)
        .count()
}

/// The odds in words: "1 in 5, certain at the 8th".
pub fn odds_line(src: Source, tries: u16) -> String {
    if src == Giant {
        return "Not a matter of luck: something of yours comes back with your first win, and one more thing \
                with the first win of every other day"
            .to_owned();
    }
    let o = src.odds();
    let one_in = (1000 + o.per_mille / 2) / o.per_mille.max(1);
    let what = match src {
        Boss(_) | Mini(_) | Dusk(_) => ("win", "wins"),
        Rare(_) => ("catch", "catches"),
        Zone(_) => ("foe", "foes"),
        Trials => ("run", "runs"),
        Sounding => ("fathom", "fathoms"),
        Giant => ("win", "wins"),
    };
    let left = o.sure.saturating_sub(tries) + 1;
    let sure = if left == 1 {
        format!("the next {} is sure to bring one", what.0)
    } else {
        format!("sure within {left} {}", what.1)
    };
    format!("About 1 in {one_in}; {sure}")
}

/// Whether anything is known to be wrong with an id's piece (tests, developer tools).
pub fn is_named(id: DefId) -> bool {
    of(id).is_some()
}
