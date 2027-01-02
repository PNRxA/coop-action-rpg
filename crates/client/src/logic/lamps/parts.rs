//! What a lamp is made of (docs/OWN_LAMPS.md): feet, heads, lights and things to hang, and by what each comes to somebody.
//! Worlds and saves keep the place in these lists: **append only**.

use coop_protocol::LampDesign;
use coop_sim::zone::Biome;

use super::LampSave;
use crate::logic::character::Character;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Foot,
    Head,
    Glass,
    Hung,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Foot, Kind::Head, Kind::Glass, Kind::Hung];

    pub const fn word(self) -> &'static str {
        match self {
            Kind::Foot => "Foot",
            Kind::Head => "Head",
            Kind::Glass => "Light",
            Kind::Hung => "Hung on it",
        }
    }

    pub fn parts(self) -> &'static [Part] {
        match self {
            Kind::Foot => FEET,
            Kind::Head => HEADS,
            Kind::Glass => GLASSES,
            Kind::Hung => HUNG,
        }
    }
}

/// How one comes by a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Start,
    /// The first lamp put right in a region.
    Region(Biome),
    /// So many posts put right.
    Lamps(usize),
    /// A skill at this level.
    Skill(&'static str, u16),
    Quest(&'static str),
    Boss(&'static str),
    /// So many charts followed to the end.
    Charts(u32),
    /// A journey along the Dead Mile brought home.
    Mile,
    /// So many other people's lamps one has warmed one's hands at.
    Hands(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Its picture, and its name in saves.
    pub key: &'static str,
    pub name: &'static str,
    pub from: From,
    /// What is read aloud or shown when it is chosen.
    pub about: &'static str,
}

const fn part(key: &'static str, name: &'static str, from: From, about: &'static str) -> Part {
    Part {
        key,
        name,
        from,
        about,
    }
}

pub const FEET: &[Part] = &[
    part(
        "iron_post",
        "Iron Post",
        From::Start,
        "Cast by the dozen for the towns along the road.",
    ),
    part(
        "cut_stone",
        "Cut Stone",
        From::Start,
        "Two blocks. They agreed on the spot.",
    ),
    part(
        "branch",
        "Good Branch",
        From::Start,
        "Nobody had a post, and there was this branch.",
    ),
    part(
        "milestone",
        "Milestone",
        From::Region(Biome::Ruins),
        "It says how far. Not from where.",
    ),
    part(
        "crystal_stem",
        "Crystal Stem",
        From::Region(Biome::Crystal),
        "Grown, not built. It may not be done.",
    ),
    part(
        "flue_pipe",
        "Flue Pipe",
        From::Region(Biome::Foundry),
        "Warm in the mornings, for no reason left.",
    ),
    part(
        "spindle",
        "Wind Spindle",
        From::Region(Biome::Gale),
        "It hums on two notes, one for each weather.",
    ),
    part(
        "bollard",
        "Bollard",
        From::Region(Biome::Tide),
        "Off a quay that isn't there, rope and all.",
    ),
    part(
        "plumb_pillar",
        "Level Pillar",
        From::Region(Biome::Dusk),
        "Dead straight. Everything else looks tilted.",
    ),
    part(
        "table_leg",
        "Table Leg",
        From::Region(Biome::Eaves),
        "Turned by hand, for a very large table.",
    ),
];

pub const HEADS: &[Part] = &[
    part(
        "street",
        "Street Lantern",
        From::Start,
        "Four panes, one door, and a draught.",
    ),
    part(
        "jar",
        "Jar",
        From::Start,
        "Mott would want it back, if Mott counted.",
    ),
    part(
        "paper",
        "Paper Lantern",
        From::Start,
        "Folded from a letter that had been read.",
    ),
    part(
        "globe",
        "Ring and Globe",
        From::Skill("anvilwork", 15),
        "The ring turns if one blows.",
    ),
    part(
        "prism",
        "Prism",
        From::Boss("colossus"),
        "A splinter off the Colossus. It means well now.",
    ),
    part(
        "kiln_door",
        "Kiln Door",
        From::Boss("wraith"),
        "It closes by itself when it has had enough.",
    ),
    part(
        "weathercock",
        "Weathercock",
        From::Quest("first_breath"),
        "It points to wherever it is going.",
    ),
    part(
        "lighthouse",
        "Little Lighthouse",
        From::Boss("falselight"),
        "As tall as a cat, and honest.",
    ),
    part(
        "moon_dial",
        "Moon Dial",
        From::Boss("counterpoise"),
        "It tells the time at night, to nobody in a hurry.",
    ),
    part(
        "night_light",
        "Night-Light",
        From::Quest("still_in_use"),
        "Do not put away.",
    ),
    part(
        "kettle",
        "Kettle",
        From::Skill("hearthcraft", 20),
        "Not for tea. Well, once.",
    ),
    part(
        "patience",
        "Small Patience",
        From::Mile,
        "The cart's lamp, if it had stayed little.",
    ),
];

pub const GLASSES: &[Part] = &[
    part(
        "amber",
        "Lantern Amber",
        From::Start,
        "What a lamp is, if one doesn't say.",
    ),
    part(
        "honey",
        "Honey",
        From::Start,
        "Evenings with nothing left to do.",
    ),
    part(
        "teal",
        "Cave Green-Blue",
        From::Start,
        "The colour of under the ground.",
    ),
    part("rose", "Rose", From::Lamps(3), "Kind to everybody's face."),
    part(
        "violet",
        "Dusk Violet",
        From::Lamps(6),
        "The last of the light, kept.",
    ),
    part(
        "sea",
        "Deep Blue",
        From::Lamps(12),
        "As seen from under water.",
    ),
    part(
        "leaf",
        "Young Leaf",
        From::Lamps(20),
        "Light through the first leaves.",
    ),
    part(
        "moon",
        "Moonlight",
        From::Lamps(35),
        "Cool and even. Moths can't decide.",
    ),
];

pub const HUNG: &[Part] = &[
    part("nothing", "Nothing", From::Start, "A lamp is enough."),
    part(
        "ribbon",
        "Ribbon",
        From::Start,
        "Tied in a bow on the third try.",
    ),
    part(
        "chime",
        "Wind Chime",
        From::Start,
        "Five pipes that never learned a tune.",
    ),
    part(
        "bird_house",
        "Bird House",
        From::Skill("hewing", 10),
        "To let. Seeds included.",
    ),
    part(
        "bell",
        "Little Bell",
        From::Skill("anvilwork", 10),
        "For whoever passes, and for the wind.",
    ),
    part(
        "flower_pot",
        "Flower Pot",
        From::Skill("foraging", 10),
        "It gets all the light it wants.",
    ),
    part(
        "dried_fish",
        "Dried Fish",
        From::Skill("angling", 10),
        "A lamp, and supper.",
    ),
    part(
        "bottle",
        "Blue Bottle",
        From::Skill("stillwork", 10),
        "It holds the light that falls off.",
    ),
    part(
        "spoons",
        "Spoons",
        From::Skill("hearthcraft", 10),
        "Three of them. Tinkle, tinkle, soup.",
    ),
    part(
        "old_boot",
        "Old Boot",
        From::Skill("scrounging", 10),
        "Somebody hopped home.",
    ),
    part(
        "pennant",
        "Pennant",
        From::Charts(5),
        "So they can see it from the other side.",
    ),
    part(
        "mittens",
        "Mittens",
        From::Hands(10),
        "On a string, for cold hands that pass.",
    ),
];

impl From {
    /// Whether `c` has come by it.
    fn is_met(self, c: &Character) -> bool {
        let l: &LampSave = &c.lamps;
        match self {
            From::Start => true,
            From::Region(b) => l.regions().contains(&b),
            From::Lamps(n) => l.mended.len() >= n,
            From::Skill(s, level) => c.skills.level(s) >= level,
            From::Quest(q) => c.quests.is_done(q),
            From::Boss(b) => c.bosses_defeated.contains(b),
            From::Charts(n) => c.charts.done >= n,
            From::Mile => c.haul.done > 0,
            From::Hands(n) => l.hands >= n,
        }
    }

    /// How one comes by it, for a part one hasn't got.
    pub fn hint(self, lamps: &LampSave) -> String {
        match self {
            From::Start => "Yours from the start".to_owned(),
            From::Region(b) => format!("Put a lamp right in {}", region(b)),
            From::Lamps(n) => format!("Put {n} lamps right ({} so far)", lamps.mended.len()),
            From::Skill(s, level) => {
                let name = crate::logic::skills::data::skills()
                    .skill(s)
                    .map_or(s, |d| d.name.as_str());
                format!("{name} {level}")
            }
            From::Quest(q) => {
                let d = crate::logic::quests::data::quests().quest(q);
                format!("Finish \"{}\"", d.map_or(q, |d| d.name.as_str()))
            }
            From::Boss(b) => {
                let k = crate::logic::enemy_ai::kind_id(b);
                let name = k.map_or(b, |k| crate::logic::enemy_ai::enemy_def(k).name.as_str());
                format!("Beat the {}", name.trim_start_matches("The "))
            }
            From::Charts(n) => format!("Follow {n} treasure charts to the end"),
            From::Mile => "Bring Patience to Mile's End".to_owned(),
            From::Hands(n) => {
                format!(
                    "Warm your hands at {n} lamps of others ({} so far)",
                    lamps.hands
                )
            }
        }
    }
}

/// What a region is called when one is told to go there.
pub fn region(b: Biome) -> &'static str {
    match b {
        Biome::Ruins => "the Mossy Ruins",
        Biome::Crystal => "Glimmerdeep",
        Biome::Foundry => "the Cinderworks",
        Biome::Gale => "the Galewell",
        Biome::Tide => "the Slackwater",
        Biome::Dusk => "the Plumbless",
        Biome::Eaves => "the Eaves",
    }
}

/// Number `n` of a kind; one this game doesn't know is the first.
pub fn get(kind: Kind, n: u8) -> &'static Part {
    let all = kind.parts();
    all.get(usize::from(n)).unwrap_or(&all[0])
}

pub fn has(c: &Character, kind: Kind, n: u8) -> bool {
    (kind.parts().get(usize::from(n))).is_some_and(|p| p.from.is_met(c))
}

/// The parts somebody has come by, those of the start left out, as (kind, number).
pub fn earned(c: &Character) -> Vec<(Kind, u8)> {
    let all = Kind::ALL
        .into_iter()
        .flat_map(|k| (0..k.parts().len() as u8).map(move |n| (k, n)));
    all.filter(|(k, n)| get(*k, *n).from != From::Start && has(c, *k, *n))
        .collect()
}

/// The next part of a kind from `n` on that `c` has, `by` +1 or -1.
pub fn step(c: &Character, kind: Kind, n: u8, by: i32) -> u8 {
    let len = kind.parts().len() as i32;
    let mut at = i32::from(n).clamp(0, len - 1);
    for _ in 0..len {
        at = (at + by.signum()).rem_euclid(len);
        if has(c, kind, at as u8) {
            return at as u8;
        }
    }
    n
}

/// A design as this game can show it: numbers it doesn't know are the first of their kind.
pub fn known(d: &LampDesign) -> LampDesign {
    let tame = |k: Kind, n: u8| {
        if usize::from(n) < k.parts().len() {
            n
        } else {
            0
        }
    };
    LampDesign {
        foot: tame(Kind::Foot, d.foot),
        head: tame(Kind::Head, d.head),
        glass: tame(Kind::Glass, d.glass),
        words: d.words.clone(),
    }
}

/// Lines for whoever has no keyboard at hand, or no words.
pub const LINES: &[&str] = &[
    "Nearly there.",
    "Mind the drop.",
    "Somebody was here.",
    "Sit down a while.",
    "It's not as dark as it looks.",
    "Left on for you.",
    "Back soon.",
    "The view is better with company.",
    "Take the other way home.",
    "You came this far.",
    "For whoever comes next.",
    "Still burning.",
];
