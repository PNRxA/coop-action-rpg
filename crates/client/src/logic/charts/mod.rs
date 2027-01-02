//! Treasure charts (docs/CHARTS.md): a picture of a real place, and something buried there.
//!
//! [`places`] says where a chart can lead, [`sketch`] draws the picture, [`clue`] puts into words what the
//! picture leaves out. Here: the chart itself, how one is made, and what a spade finds. All of it is
//! without an engine; the game's side is `nodes/game/charts.rs`, the zone's `coop_sim::digs`.

pub mod clue;
pub mod friends;
pub mod gifts;
pub mod loot;
pub mod places;
pub mod sketch;

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, VecDeque};

use coop_protocol::Rarity;
use coop_sim::balance::zone_level;
use serde::{Deserialize, Serialize};

use crate::logic::inventory::Inventory;
use crate::logic::items::{DefId, Item, ItemDef, ItemKind};
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::world::WorldDef;
use crate::logic::zone::{TILE, ZoneDef, cell_feet};
use places::{Atlas, Spot, VIEW_W};
use sketch::Look;

/// How much a chart keeps to itself. The better the chart, the less it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Grade {
    /// The cross is where it should be, and the name of the place is on it.
    Plain,
    /// The cross has been rubbed out.
    Faded,
    /// The cross lies, and a note says by how much.
    Crooked,
    /// The part with the cross is torn off.
    Torn,
    /// A piece out of the middle, and a riddle.
    Riddled,
}

impl Grade {
    pub const ALL: [Grade; 5] = [
        Grade::Plain,
        Grade::Faded,
        Grade::Crooked,
        Grade::Torn,
        Grade::Riddled,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn word(self) -> &'static str {
        match self {
            Grade::Plain => "Plain",
            Grade::Faded => "Faded",
            Grade::Crooked => "Crooked",
            Grade::Torn => "Torn",
            Grade::Riddled => "Riddled",
        }
    }

    /// The colour a chart has in a list.
    pub fn rarity(self) -> Rarity {
        match self {
            Grade::Plain => Rarity::Common,
            Grade::Faded => Rarity::Uncommon,
            Grade::Crooked => Rarity::Rare,
            Grade::Torn => Rarity::Epic,
            Grade::Riddled => Rarity::Legendary,
        }
    }

    /// Foes that are buried with it, for one player. Not every dig has them ([`Chart::guards`]).
    fn guards(self) -> u8 {
        match self {
            Grade::Plain => 0,
            Grade::Faded | Grade::Crooked => 2,
            Grade::Torn => 3,
            Grade::Riddled => 4,
        }
    }

    /// How hard the ground is: the tier of the skill check.
    pub fn tier(self) -> u8 {
        self as u8 + 1
    }

    /// Most places a hunt leads through.
    fn legs(self) -> u32 {
        match self {
            Grade::Plain | Grade::Faded => 1,
            Grade::Crooked | Grade::Torn => 2,
            Grade::Riddled => 3,
        }
    }
}

/// A whole chart. It keeps the place itself, not how it was found, so it leads to the same spot in every
/// version of the game that has the zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chart {
    /// Its own number: nobody is paid twice for one.
    #[serde(rename = "n")]
    pub id: u32,
    #[serde(rename = "g")]
    pub grade: Grade,
    #[serde(rename = "z")]
    pub zone: String,
    pub x: i32,
    pub y: i32,
    /// Everything about its picture that is left to chance.
    #[serde(rename = "s")]
    pub seed: u32,
    /// Which place of a longer hunt this is, from 1, and of how many.
    #[serde(rename = "l", default = "one", skip_serializing_if = "is_one")]
    pub leg: u8,
    #[serde(rename = "o", default = "one", skip_serializing_if = "is_one")]
    pub of: u8,
}

fn one() -> u8 {
    1
}

fn is_one(v: &u8) -> bool {
    *v == 1
}

/// What a spade says at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// Here it is.
    Here,
    /// Not here, but the ground sounds hollow.
    Hollow,
    Nothing,
}

/// Tiles to either side of the spot that still hit it.
pub const HIT: f32 = 1.5;
/// Tiles around the spot in which the ground sounds hollow.
const HOLLOW: (f32, f32) = (5.0, 2.5);

impl Chart {
    pub fn spot(&self) -> Spot {
        (self.x, self.y)
    }

    pub fn feet(&self) -> V2 {
        cell_feet(self.x, self.y)
    }

    pub fn level(&self) -> u16 {
        zone_level(&self.zone)
    }

    /// Whether it could be one: what comes from others is looked at first.
    pub fn sane(&self) -> bool {
        (0..4096).contains(&self.x)
            && (0..4096).contains(&self.y)
            && (1..=32).contains(&self.zone.len())
            && self
                .zone
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && (1..=6).contains(&self.of)
            && (1..=self.of).contains(&self.leg)
    }

    /// Whether `z`, its zone, still has this place.
    pub fn leads_somewhere(&self, z: &ZoneDef) -> bool {
        z.id == self.zone && places::still_there(z, self.spot())
    }

    /// The upper left tile of its picture.
    pub fn frame(&self, z: &ZoneDef) -> Spot {
        places::frame(z, self.spot(), self.seed, self.grade)
    }

    /// What is left of its picture.
    pub fn look(&self, z: &ZoneDef) -> Look {
        let at = self.spot();
        Look {
            cross: match self.grade {
                Grade::Plain => Some(at),
                Grade::Crooked => Some(clue::wrong_cross(z, self)),
                _ => None,
            },
            left: places::left_of(z, at, self.seed, self.grade),
            seed: self.seed,
        }
    }

    /// What somebody who digs at `feet` in `zone` finds.
    pub fn digs(&self, zone: &str, feet: V2) -> Ground {
        if zone != self.zone {
            return Ground::Nothing;
        }
        let d = feet - self.feet();
        let (dx, dy) = ((d.x / TILE).abs(), (d.y / TILE).abs());
        if dx <= HIT && dy <= 0.6 {
            Ground::Here
        } else if dx <= HOLLOW.0 && dy <= HOLLOW.1 {
            Ground::Hollow
        } else {
            Ground::Nothing
        }
    }

    /// Foes buried with it. Under planks there is no room for any.
    pub fn guards(&self, z: &ZoneDef) -> u8 {
        let n = self.grade.guards();
        // (Two of three, and always at the end of a longer hunt.)
        let asleep = self.seed.is_multiple_of(3) && self.leg < self.of.max(2);
        if n == 0 || asleep || places::on_planks(z, self.spot()) {
            0
        } else {
            n
        }
    }

    /// The last place of its hunt.
    pub fn last(&self) -> bool {
        self.leg >= self.of
    }

    pub fn name(&self) -> String {
        let word = self.grade.word();
        if self.of > 1 {
            format!("{word} Halfpace Chart ({}/{})", self.leg, self.of)
        } else {
            format!("{word} Halfpace Chart")
        }
    }
}

/// A new chart of this grade for a character of `level` who has been to the zones `known`. `avoid`: not
/// there (where the last one led). `None`: they know no zone that has a place.
pub fn make(
    w: &WorldDef,
    atlas: &Atlas,
    known: impl Fn(&str) -> bool,
    level: u16,
    grade: Grade,
    avoid: &str,
    rng: &mut Rng,
) -> Option<Chart> {
    let mut zones = places::zones_for(w, &known, level);
    if zones.iter().any(|(z, _)| z.id != avoid) {
        zones.retain(|(z, _)| z.id != avoid);
    }
    while !zones.is_empty() {
        let sum: u32 = zones.iter().map(|z| z.1).sum();
        let mut roll = rng.below(sum);
        let i = zones.iter().position(|z| {
            let hit = roll < z.1;
            roll = roll.saturating_sub(z.1);
            hit
        })?;
        let (z, _) = zones.swap_remove(i);
        let Some((at, seed)) = places::pick(atlas, z, grade, rng) else {
            continue;
        };
        return Some(Chart {
            id: rng.next_u32(),
            grade,
            zone: z.id.clone(),
            x: at.0,
            y: at.1,
            seed,
            leg: 1,
            of: 1 + rng.below(grade.legs()) as u8,
        });
    }
    None
}

/// The next place of the hunt `c` belongs to.
pub fn next_leg(
    w: &WorldDef,
    atlas: &Atlas,
    known: impl Fn(&str) -> bool,
    level: u16,
    c: &Chart,
    rng: &mut Rng,
) -> Option<Chart> {
    if c.last() {
        return None;
    }
    let next = make(w, atlas, known, level, c.grade, &c.zone, rng)?;
    Some(Chart {
        leg: c.leg + 1,
        of: c.of,
        ..next
    })
}

/// Chances of the grades (in hundredths) for somebody who has followed `done` charts to their end: plain
/// ones first, the hard ones once one knows how it goes.
pub fn grade_odds(done: u32) -> [u32; 5] {
    match done {
        0..=1 => [100, 0, 0, 0, 0],
        2..=3 => [40, 60, 0, 0, 0],
        4..=6 => [20, 40, 40, 0, 0],
        7..=10 => [14, 32, 30, 24, 0],
        _ => [10, 24, 28, 24, 14],
    }
}

pub fn roll_grade(done: u32, rng: &mut Rng) -> Grade {
    let odds = grade_odds(done);
    let mut roll = rng.below(odds.iter().sum());
    for (g, o) in Grade::ALL.into_iter().zip(odds) {
        if roll < o {
            return g;
        }
        roll -= o;
    }
    Grade::Plain
}

/// Columns a tear leaves at least.
pub(crate) const LEFT_AT_LEAST: i32 = 13;
const _: () = assert!(LEFT_AT_LEAST < VIEW_W);

// ---- In the bag ------------------------------------------------------------------------------------

/// A scrap of a chart. They are all from the same hand, and any of them fit each other.
pub const SCRAP: DefId = 1801;
/// A whole chart ([`Item::chart`] says which).
pub const CHART: DefId = 1802;
/// So many scraps make a chart.
pub const SCRAPS: u16 = 4;

const fn def(id: DefId, name: &'static str, max_stack: u16, blurb: &'static str) -> ItemDef {
    ItemDef {
        id,
        name,
        kind: ItemKind::Chart,
        level_req: 1,
        base: &[],
        base_level: 1,
        visual: None,
        max_stack,
        blurb,
    }
}

pub static DEFS: [ItemDef; 2] = [
    def(
        SCRAP,
        "Halfpace Scrap",
        99,
        "A corner of a chart in brown ink. Halfpace drew half the Underways, tore up most of it, and never \
         once wrote down why.",
    ),
    def(
        CHART,
        "Halfpace Chart",
        1,
        "A small picture of a real place, drawn by somebody with short legs. One of Halfpace's paces is one \
         flagstone.",
    ),
];

/// Worth in coins, each. (Four scraps are worth no less than the chart they make.)
pub fn value(id: DefId) -> u32 {
    if id == CHART { 40 } else { 10 }
}

impl Chart {
    pub fn item(self) -> Item {
        Item {
            rarity: self.grade.rarity(),
            chart: Some(Box::new(self)),
            ..Item::new(CHART, 1)
        }
    }
}

/// The charts in a bag, with their places in it.
pub fn in_bag(bag: &Inventory) -> impl Iterator<Item = (usize, &Chart)> {
    bag.iter()
        .filter_map(|(i, it)| Some((i, it.chart.as_deref()?)))
}

/// "the Mossy Ruins", for a region's name as its tiles have it.
pub fn region(name: &str) -> String {
    format!("the {}", name.strip_prefix("The ").unwrap_or(name))
}

// ---- Showing it to friends -------------------------------------------------------------------------

/// The `rev` of a trade offer that is none: a chart its owner holds up for a friend to see. (Offers are
/// counted from 1. A game that doesn't know charts has no trade open with whoever shows one, and leaves
/// it at that.)
pub const SHOWN: u16 = u16::MAX;

/// The chart another player shows us.
pub fn shown(items: &[String]) -> Option<Chart> {
    let it = crate::logic::plausible::read(items.first()?)?;
    it.chart.map(|c| *c)
}

/// What a character keeps of their charts, in their save.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartBook {
    /// Hunts of their own seen through to the end.
    pub done: u32,
    /// Caches they had a share of, their friends' too.
    pub shares: u32,
    /// Numbers of the last charts they were paid for.
    pub paid: VecDeque<u32>,
    /// Where the last chart of their own led.
    pub last: String,
    /// Ids of the gifts they were given (`gifts::GIFTS`).
    pub had: BTreeSet<String>,
    /// How many of the notes they have read (`gifts::LETTERS`, in order).
    pub letters: u8,
    /// Tamsin's first chart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<Chart>,
}

/// Charts one remembers being paid for.
const REMEMBERED: usize = 200;

impl ChartBook {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Tamsin gives her first chart again to whoever has lost it, as often as they ask. It is always the same one,
    /// so a pile of them in the stash is worth one share. `new`: if this is the first time.
    pub fn from_tamsin(&mut self, new: Chart) -> Chart {
        self.first.get_or_insert(new).clone()
    }

    pub fn was_paid(&self, id: u32) -> bool {
        self.paid.contains(&id)
    }

    /// Notes a share of chart `id`. `false`: they had theirs.
    pub fn pay(&mut self, id: u32) -> bool {
        if self.was_paid(id) {
            return false;
        }
        self.paid.push_back(id);
        while self.paid.len() > REMEMBERED {
            self.paid.pop_front();
        }
        self.shares += 1;
        true
    }
}
