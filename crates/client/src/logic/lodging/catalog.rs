//! The furnishing catalogue (`godot/data/furnishings.json`, generated with the art by
//! `tools/artgen/lodgings_art.py`): what each piece is, its size on the room's grid, where it
//! can go, what it costs against the room's budget, what it does and how it is earned.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::logic::music::Instrument;

/// The catalogue, compiled in (the art tool writes the file and the atlas together).
pub const FURNISHINGS_EMBEDDED: &str = include_str!("../../../../../godot/data/furnishings.json");

/// Where a piece can stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mount {
    /// On the floor.
    Floor,
    /// On the floor or on top of a surface (a table, a crate, a cupboard).
    Small,
    /// Hangs on the back wall (not touching the floor or the ceiling).
    Wall,
    /// Hangs from the ceiling.
    Ceiling,
    /// Lies flat on the floor, under everything else.
    Rug,
}

/// What a piece does besides looking nice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Func {
    /// Up: sit on it.
    Seat,
    /// Small pieces can stand on it.
    Surface,
    /// Up: lie down (sit pose).
    Bed,
    /// Shows one of the owner's saved outfits.
    Mannequin,
    /// Shows up to four weapons the owner owns (display only).
    WeaponRack,
    /// Shows up to four relics the owner owns (display only).
    RelicShelf,
    /// Up: the dressing room, like the hub's mirror.
    Mirror,
    /// The owner's companion naps on it while they are home.
    CompanionBed,
    /// Plays the chosen track for everyone in the room.
    MusicBox,
    /// Up: it rings.
    Bell,
    /// The owner's account stash (the same storage Odile keeps).
    Stash,
    /// Up: play it (whoever owns that instrument).
    Instrument,
}

impl Func {
    /// How many of these one room may hold (`None`: no limit beyond the budget).
    pub fn limit(self) -> Option<usize> {
        match self {
            Func::Mannequin => Some(2),
            Func::WeaponRack | Func::RelicShelf => Some(2),
            Func::Mirror | Func::CompanionBed | Func::MusicBox | Func::Stash => Some(1),
            _ => None,
        }
    }

    /// Takes item ids to display (racks, shelves).
    pub fn displays(self) -> bool {
        matches!(self, Func::WeaponRack | Func::RelicShelf)
    }
}

/// How a piece is earned.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// Every character owns one.
    Starter,
    /// Completing a quest.
    Quest { quest: String },
    /// Bram's cart in Lanternrest, for coins (`price`).
    Vendor,
    /// The trial shop at the Trial Gate, for seals (`price`).
    Seals,
    /// The challenges' glint shelf, for glints (`price`).
    Glints,
    /// A recipe at a station (`furn_<key>` in `recipes.json`).
    Craft {
        skill: String,
        station: String,
        level: u16,
        #[serde(rename = "in")]
        inputs: Vec<(u16, u16)>,
        coins: u32,
    },
    /// The first victory over a boss (`enemies.json` key).
    Boss { boss: String },
    /// The first world event of a kind completed (`vigil`, `hunt`, `glowfall`).
    Event { event: String },
    /// The Sounding: deepest fathom cleared.
    Sounding { depth: u16 },
    /// Owning the instrument (`logic::music`).
    Instrument { instrument: String },
    /// A step of a deed, `<id>/<step>` (`logic::deeds`).
    Deed { deed: String },
    /// Old Fathom gives it back (the id of a `logic::giant::Gift`).
    Giant { gift: String },
    /// In one of Halfpace's caches (its id in `logic/charts/gifts.rs`).
    Chart { gift: String },
    /// Hob Tallow gives it (the id of a `logic::haul::Gift`).
    Haul { gift: String },
}

impl Source {
    /// Where it comes from, for the vendor window and the ledger.
    pub fn describe(&self) -> String {
        match self {
            Source::Starter => "Every lodging starts with one".into(),
            Source::Quest { .. } => "Odile's quest, A Place of Your Own".into(),
            Source::Vendor => "Bram's cart in Lanternrest".into(),
            Source::Seals => "The trial shop (seals)".into(),
            Source::Glints => "The challenges' shelf (glints)".into(),
            Source::Craft { skill, level, .. } => {
                let name = crate::logic::skills::skills()
                    .skill(skill)
                    .map_or_else(|| skill.clone(), |s| s.name.clone());
                format!("Crafted: {name} {level}")
            }
            Source::Boss { boss } => format!("First victory over the {}", boss_name(boss)),
            Source::Event { event } => format!("A {} world event, completed", event_name(event)),
            Source::Sounding { depth } => format!("The Sounding, fathom {depth}"),
            Source::Instrument { instrument } => format!(
                "Comes with your {}",
                Instrument::from_key(instrument).map_or("instrument", |i| i.name())
            ),
            Source::Giant { .. } => "Old Fathom gives it back".into(),
            Source::Chart { .. } => "Treasure charts, now and then in a cache".into(),
            Source::Haul { .. } => "Hob Tallow, for a journey along the Dead Mile".into(),
            Source::Deed { deed } => {
                let of = crate::logic::deeds::read_marker(&format!("deed/{deed}"));
                of.map_or_else(
                    || "A deed".into(),
                    |(d, i)| format!("From {}", crate::logic::deeds::source_text(d, i)),
                )
            }
        }
    }
}

pub fn boss_name(key: &str) -> &str {
    match key {
        "colossus" => "Lantern Colossus",
        "kilnwraith" => "Kilnwraith",
        "soughmother" => "Soughmother",
        "falselight" => "Falselight",
        "counterpoise" => "Counterpoise",
        "caretaker" => "Caretaker",
        other => other,
    }
}

pub fn event_name(key: &str) -> &str {
    match key {
        "vigil" => "Lantern Vigil",
        "hunt" => "Elite Hunt",
        "glowfall" => "Glowfall",
        other => other,
    }
}

/// One furnishing.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FurnDef {
    /// Wire id (append only).
    pub id: u16,
    /// Save key.
    pub key: String,
    pub name: String,
    pub cat: String,
    /// Size in grid cells (8 px).
    pub w: u8,
    pub h: u8,
    pub mount: Mount,
    /// Budget points.
    pub cost: u8,
    #[serde(default)]
    pub func: Option<Func>,
    /// Light colour and size (1 small .. 3 large).
    #[serde(default)]
    pub light: Option<[u8; 4]>,
    pub source: Source,
    /// Coins (vendor), seals (trial shop) or glints (the challenges' shelf).
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub blurb: String,
    /// Rectangle in the atlas: x, y, w, h (px).
    pub atlas: [u16; 4],
}

impl FurnDef {
    pub fn is(&self, f: Func) -> bool {
        self.func == Some(f)
    }

    /// The instrument on this stand.
    pub fn instrument(&self) -> Option<Instrument> {
        match &self.source {
            Source::Instrument { instrument } => Instrument::from_key(instrument),
            _ => None,
        }
    }

    pub fn seat(&self) -> bool {
        matches!(self.func, Some(Func::Seat | Func::Bed))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    pub atlas: String,
    pub walls: Vec<String>,
    pub floors: Vec<String>,
    pub plaques: Vec<String>,
    pub furnishings: Vec<FurnDef>,
    #[serde(skip)]
    by_key: BTreeMap<String, usize>,
    #[serde(skip)]
    by_id: BTreeMap<u16, usize>,
}

impl Catalog {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut c: Catalog = serde_json::from_str(text).map_err(|e| e.to_string())?;
        for (i, f) in c.furnishings.iter().enumerate() {
            if c.by_key.insert(f.key.clone(), i).is_some() {
                return Err(format!("duplicate furnishing key {}", f.key));
            }
            if c.by_id.insert(f.id, i).is_some() {
                return Err(format!("duplicate furnishing id {}", f.id));
            }
        }
        Ok(c)
    }

    pub fn get(&self, key: &str) -> Option<&FurnDef> {
        self.by_key.get(key).map(|&i| &self.furnishings[i])
    }

    pub fn by_id(&self, id: u16) -> Option<&FurnDef> {
        self.by_id.get(&id).map(|&i| &self.furnishings[i])
    }

    pub fn all(&self) -> &[FurnDef] {
        &self.furnishings
    }
}

/// The catalogue (parsed once).
pub fn catalog() -> &'static Catalog {
    static CAT: OnceLock<Catalog> = OnceLock::new();
    CAT.get_or_init(|| Catalog::parse(FURNISHINGS_EMBEDDED).expect("furnishings.json"))
}

/// Lighting moods a room can have (index = `LodgingLayout::mood`).
pub const MOODS: [&str; 4] = ["Lanternlight", "Moonlit", "Bright Morning", "Candle Dusk"];

/// Music-box tracks (index = `LodgingLayout::music`; 0 = the room's own quiet hub theme). The
/// names are music manifest names.
pub const MUSIC: [(&str, &str); 8] = [
    ("Lanternrest (no music box)", "exploration_hub"),
    ("Lanternrest", "exploration_hub"),
    ("The Mossy Ruins", "exploration_ruins"),
    ("The Glimmering Caves", "exploration_caverns"),
    ("The Cinderworks", "exploration_foundry"),
    ("The Galewell", "exploration_gale"),
    ("The Title Theme", "title_menu"),
    // (Append only: rooms save the index.)
    ("The Slackwater", "exploration_tide"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_catalogue_is_complete_and_consistent() {
        let c = catalog();
        assert!(c.all().len() >= 60, "{} furnishings", c.all().len());
        let ids: Vec<u16> = c.all().iter().map(|f| f.id).collect();
        // Ids are 1.. in order (append only).
        assert_eq!(ids, (1..=ids.len() as u16).collect::<Vec<_>>());
        for f in c.all() {
            assert!(f.w >= 1 && f.h >= 1 && f.cost >= 1, "{}", f.key);
            assert_eq!(f.atlas[2], u16::from(f.w) * 8, "{} atlas width", f.key);
            assert_eq!(f.atlas[3], u16::from(f.h) * 8, "{} atlas height", f.key);
            match &f.source {
                Source::Vendor => assert!(f.price >= 50, "{} is too cheap", f.key),
                Source::Seals => assert!((15..=60).contains(&f.price), "{}", f.key),
                Source::Glints => assert!((60..=200).contains(&f.price), "{}", f.key),
                _ => assert_eq!(f.price, 0, "{} has a price but no shop", f.key),
            }
            assert_eq!(
                f.is(Func::Instrument),
                f.instrument().is_some(),
                "{}",
                f.key
            );
            if f.func.is_some_and(Func::displays) {
                assert_eq!(f.mount, Mount::Wall, "{}", f.key);
            }
        }
        // Every function is somewhere to be had.
        let funcs: BTreeSet<String> = c
            .all()
            .iter()
            .filter_map(|f| f.func.map(|x| format!("{x:?}")))
            .collect();
        for want in [
            "Seat",
            "Surface",
            "Bed",
            "Mannequin",
            "WeaponRack",
            "RelicShelf",
            "Mirror",
            "CompanionBed",
            "MusicBox",
            "Bell",
            "Stash",
            "Instrument",
        ] {
            assert!(funcs.contains(want), "no {want}");
        }
        assert_eq!(c.walls.len(), 6);
        assert_eq!(c.floors.len(), 6);
    }

    #[test]
    fn every_instrument_has_one_stand() {
        let on: Vec<Instrument> = catalog()
            .all()
            .iter()
            .filter_map(FurnDef::instrument)
            .collect();
        assert_eq!(on.len(), Instrument::ALL.len());
        for i in Instrument::ALL {
            assert!(on.contains(&i), "no stand for the {}", i.name());
        }
    }

    #[test]
    fn furnishings_come_from_all_over_the_game() {
        let c = catalog();
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for f in c.all() {
            let k = match &f.source {
                Source::Starter => "starter",
                Source::Quest { .. } => "quest",
                Source::Vendor => "vendor",
                Source::Seals => "seals",
                Source::Glints => "glints",
                Source::Craft { .. } => "craft",
                Source::Boss { .. } => "boss",
                Source::Event { .. } => "event",
                Source::Sounding { .. } => "sounding",
                Source::Instrument { .. } => "instrument",
                Source::Deed { .. } => "deed",
                Source::Giant { .. } => "giant",
                Source::Chart { .. } => "chart",
                Source::Haul { .. } => "haul",
            };
            *count.entry(k).or_default() += 1;
        }
        for k in [
            "starter",
            "quest",
            "vendor",
            "seals",
            "craft",
            "boss",
            "event",
            "sounding",
            "instrument",
        ] {
            assert!(count.get(k).copied().unwrap_or(0) >= 3, "{k}: {count:?}");
        }
        // Bosses, events and depths named exist; crafted pieces have their recipe.
        for f in c.all() {
            match &f.source {
                Source::Craft { .. } => assert!(
                    crate::logic::crafting::recipe(&format!("furn_{}", f.key)).is_some(),
                    "{} has no recipe",
                    f.key
                ),
                Source::Boss { boss } => {
                    assert!(crate::logic::balance::ARENAS.iter().any(|(k, _)| k == boss))
                }
                Source::Event { event } => {
                    assert!(["vigil", "hunt", "glowfall"].contains(&event.as_str()))
                }
                Source::Sounding { depth } => {
                    assert!(crate::logic::sounding::MILESTONES.contains(depth))
                }
                Source::Chart { gift } => assert_eq!(gift, &f.key),
                Source::Haul { gift } => {
                    let g = crate::logic::haul::Gift::from_id(gift);
                    assert_eq!(g.and_then(|g| g.furnishing()), Some(f.key.as_str()))
                }
                Source::Giant { gift } => {
                    let g = crate::logic::giant::Gift::from_id(gift);
                    assert_eq!(g.and_then(|g| g.furnishing()), Some(f.key.as_str()))
                }
                _ => {}
            }
        }
    }
}
