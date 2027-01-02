//! Collections: what a player has discovered across all their characters (items, looks, enemy
//! kinds, zones, chests, crafts, bounties), milestones with small permanent rewards, and the
//! title catalogue. The data lives in the account file (`account.rs`).

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::Slot;
use serde::{Deserialize, Serialize};

use super::bestiary::Region;
use super::cosmetics::{DYE_CATALOG, all_looks};
use super::items::{DefId, ITEM_DB};

/// Everything discovered, account-wide.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Compendium {
    pub items: BTreeSet<DefId>,
    pub looks: BTreeSet<(Slot, u16)>,
    /// Kills per enemy kind id (`enemies.json` keys).
    pub kills: BTreeMap<String, u32>,
    pub zones: BTreeSet<String>,
    pub chests: u32,
    pub crafts: u32,
    pub bounties: u32,
    /// Best skill numbers any character of the account reached (skills, save v5).
    pub best_total: u32,
    pub best_skill: u32,
    pub best_combat: u32,
    /// Recipes discovered (notes, experiments), account-wide (professions).
    pub recipes: BTreeSet<String>,
    /// Mini-bosses and rare foes beaten, by kind (docs/MINIBOSSES.md): on their own, so `kills` and
    /// the milestones that count its kinds mean what they always did.
    pub minis: BTreeMap<String, u32>,
    pub rares: BTreeMap<String, u32>,
    /// The bestiary (docs/BESTIARY.md): foes met but not beaten yet, and wins over those that are on none of
    /// the lists above (what comes out of Old Fathom's beard, and it itself).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub foes_met: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub others: BTreeMap<String, u32>,
    /// Named gear seen on somebody else, so that the page tells what it is (docs/NAMED_GEAR.md).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub named_seen: BTreeSet<DefId>,
}

/// Enemy kinds tracked by the compendium: (kind id, display name).
pub const ENEMY_KINDS: [(&str, &str); 40] = [
    ("shellgrub", "Shellgrub"),
    ("gloam_moth", "Gloam Moth"),
    ("bloomspitter", "Bloomspitter"),
    ("stonehorn", "Stonehorn"),
    ("driplurk", "Driplurk"),
    ("colossus", "Lantern Colossus"),
    ("anvilback", "Anvilback"),
    ("slagworm", "Slagworm"),
    ("cinderpot", "Cinderpot"),
    ("sparkmite", "Sparkmite"),
    ("kilnwraith", "Kilnwraith"),
    // The Galewell (act 4).
    ("galeshrike", "Galeshrike"),
    ("reelhook", "Reelhook"),
    ("cairnwarden", "Cairnwarden"),
    ("hushpiper", "Hushpiper"),
    ("hushmote", "Hushmote"),
    ("soughmother", "Soughmother"),
    // The Slackwater (act 5).
    ("wicklure", "Wicklure"),
    ("ballastback", "Ballastback"),
    ("knelljelly", "Knelljelly"),
    ("inkcuttle", "Inkcuttle"),
    ("oarsman", "Drowned Oarsman"),
    ("brinechoir", "Brinechoir"),
    ("ferrymaster", "Ferrymaster"),
    ("falselight", "Falselight"),
    // The Plumbless (act 6).
    ("thudkin", "Thudkin"),
    ("glintwing", "Glintwing"),
    ("lacuna", "Lacuna"),
    ("lintelhob", "Lintelhob"),
    ("lodehulk", "Lodehulk"),
    ("splicer", "Splicer"),
    ("assayer", "Assayer"),
    ("counterpoise", "Counterpoise"),
    // The Eaves (act 7).
    ("dustkin", "Dustkin"),
    ("douser", "Douser"),
    ("swathe", "Swathe"),
    ("castor", "Castor"),
    ("pincushion", "Pincushion"),
    ("quarterjack", "Quarterjack"),
    ("caretaker", "Caretaker"),
];
/// How many of [`ENEMY_KINDS`] the first three acts have (the Bestiary trophy; the kinds added
/// later have their own, so nobody loses a plaque they earned).
pub const FIRST_KINDS: usize = 11;
/// How many the first five acts have (the Deep Bestiary ends there, for the same reason).
pub const DEEP_KINDS: usize = 25;
/// How many the first six acts have (the Loose Bestiary ends there, for the same reason).
pub const DUSK_KINDS: usize = 33;

/// Number of zones in the world (for "x / N" display; the game passes the real count).
pub const ZONE_COUNT_HINT: usize = 47;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Items,
    Looks,
    EnemyKinds,
    Kills,
    Zones,
    Chests,
    Crafts,
    Bounties,
    /// Highest Total level of any character.
    TotalLevel,
    /// Highest level of any single skill.
    SkillLevel,
    /// Highest Combat level.
    CombatLevel,
    /// Different mini-bosses beaten.
    Minis,
    /// Different rare foes caught.
    Rares,
    /// Foes of a region beaten, of those the bestiary has.
    Book(Region),
}

impl Metric {
    pub fn name(self) -> &'static str {
        match self {
            Metric::Items => "Items found",
            Metric::Looks => "Looks unlocked",
            Metric::EnemyKinds => "Enemy kinds defeated",
            Metric::Kills => "Enemies defeated",
            Metric::Zones => "Zones found",
            Metric::Chests => "Chests opened",
            Metric::Crafts => "Items crafted",
            Metric::Bounties => "Bounties completed",
            Metric::TotalLevel => "Best Total level",
            Metric::SkillLevel => "Best skill level",
            Metric::CombatLevel => "Best Combat level",
            Metric::Minis => "Mini-bosses beaten",
            Metric::Rares => "Rare foes caught",
            Metric::Book(r) => match r {
                Region::Ruins => "Bestiary, Mossy Ruins",
                Region::Crystal => "Bestiary, Crystal Caverns",
                Region::Foundry => "Bestiary, Cinderworks",
                Region::Gale => "Bestiary, Galewell",
                Region::Tide => "Bestiary, Slackwater",
                Region::Dusk => "Bestiary, Plumbless",
                Region::Eaves => "Bestiary, Eaves",
                Region::Landing => "Bestiary, Lowest Landing",
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reward {
    Dye(&'static str),
    Title(&'static str),
    Coins(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Milestone {
    pub id: &'static str,
    pub metric: Metric,
    pub need: u32,
    pub reward: Reward,
}

impl Milestone {
    /// What the metric must reach. Total-level milestones move with the skill list (see
    /// `SkillCatalog::total_shift`), so adding skills grants nothing for free.
    pub fn target(&self) -> u32 {
        match self.metric {
            Metric::TotalLevel => self.need + super::skills::skills().total_shift(),
            // (Every foe of the region, however many there are.)
            Metric::Book(r) => super::bestiary::tally(r, &Compendium::default()).1,
            _ => self.need,
        }
    }
}

const fn ms(id: &'static str, metric: Metric, need: u32, reward: Reward) -> Milestone {
    Milestone {
        id,
        metric,
        need,
        reward,
    }
}

use Metric::*;
use Reward::{Coins, Dye, Title};

/// Milestones that brought a row of the stash until 0.5.1, when that had a limit. Whoever has them from
/// then gets the coins they pay now, once (`Account::claim_milestones`).
pub const STASH_ROWS: &[&str] = &[
    "items_10",
    "kinds_24",
    "zones_3",
    "zones_30",
    "chests_15",
    "bounties_12",
    "total_150",
    "rares_6",
];

/// All milestones, in display order. Ids are saved: never rename.
pub const MILESTONES: &[Milestone] = &[
    ms("items_10", Items, 10, Coins(60)),
    ms("items_20", Items, 20, Title("curio_seeker")),
    ms("items_35", Items, 35, Dye("lantern_gold")),
    ms("items_55", Items, 55, Title("hoarder")),
    ms("looks_12", Looks, 12, Title("dapper")),
    ms("looks_20", Looks, 20, Dye("gloam")),
    ms("looks_32", Looks, 32, Title("trendsetter")),
    ms("looks_41", Looks, 41, Dye("void")),
    ms("kinds_1", EnemyKinds, 1, Coins(25)),
    ms("kinds_3", EnemyKinds, 3, Title("beastwise")),
    ms("kinds_6", EnemyKinds, 6, Title("lantern_warden")),
    ms("kinds_16", EnemyKinds, 16, Coins(400)),
    ms("kinds_24", EnemyKinds, 24, Coins(600)),
    ms("kinds_32", EnemyKinds, 32, Coins(900)),
    ms("kinds_39", EnemyKinds, 39, Coins(1200)),
    ms("kills_25", Kills, 25, Title("grub_squasher")),
    ms("kills_150", Kills, 150, Dye("rootheart")),
    ms("kills_600", Kills, 600, Title("relentless")),
    ms("zones_3", Zones, 3, Coins(60)),
    ms("zones_6", Zones, 6, Title("wayfinder")),
    ms("zones_8", Zones, 8, Dye("prism")),
    ms("zones_10", Zones, 10, Title("cartographer")),
    ms("zones_20", Zones, 20, Coins(400)),
    ms("zones_30", Zones, 30, Coins(600)),
    ms("zones_38", Zones, 38, Coins(900)),
    ms("zones_45", Zones, 45, Coins(1200)),
    ms("chests_3", Chests, 3, Coins(60)),
    ms("chests_8", Chests, 8, Title("treasure_nose")),
    ms("chests_15", Chests, 15, Coins(300)),
    ms("crafts_3", Crafts, 3, Title("forgehand")),
    ms("crafts_12", Crafts, 12, Dye("starsteel")),
    ms("bounties_3", Bounties, 3, Title("notice_regular")),
    ms("bounties_12", Bounties, 12, Coins(300)),
    ms("skill_10", SkillLevel, 10, Coins(120)),
    ms("skill_25", SkillLevel, 25, Title("adept")),
    ms("skill_50", SkillLevel, 50, Title("lanternmaster")),
    ms("total_60", TotalLevel, 60, Title("many_hands")),
    ms("total_150", TotalLevel, 150, Coins(400)),
    ms("total_300", TotalLevel, 300, Title("ember_sage")),
    ms("combat_10", CombatLevel, 10, Coins(150)),
    ms("combat_25", CombatLevel, 25, Title("hearthguard")),
    ms("minis_10", Minis, 10, Title("rude_awakening")),
    ms("minis_31", Minis, 31, Dye("old_bell")),
    ms("rares_6", Rares, 6, Coins(500)),
    // A region of the bestiary, every foe of it beaten.
    ms("book_ruins", Book(Region::Ruins), 1, Title("moss_reader")),
    ms(
        "book_crystal",
        Book(Region::Crystal),
        1,
        Dye("heart_of_geode"),
    ),
    ms(
        "book_foundry",
        Book(Region::Foundry),
        1,
        Title("soot_fingered"),
    ),
    ms("book_gale", Book(Region::Gale), 1, Dye("ray_wing")),
    ms(
        "book_tide",
        Book(Region::Tide),
        1,
        Title("friend_of_shrimps"),
    ),
    ms("book_dusk", Book(Region::Dusk), 1, Dye("splicers_red")),
    ms(
        "book_eaves",
        Book(Region::Eaves),
        1,
        Title("dust_to_meet_you"),
    ),
];

/// Title catalogue: (id, text).
pub const TITLES: &[(&str, &str)] = &[
    ("newcomer", "Newcomer"),
    ("curio_seeker", "Curio Seeker"),
    ("hoarder", "Hoarder of Lanternrest"),
    ("dapper", "the Dapper"),
    ("trendsetter", "Trendsetter"),
    ("beastwise", "Beastwise"),
    ("lantern_warden", "Lantern Warden"),
    ("grub_squasher", "Grub Squasher"),
    ("relentless", "the Relentless"),
    ("wayfinder", "Wayfinder"),
    ("cartographer", "Cartographer"),
    ("treasure_nose", "Treasure Nose"),
    ("forgehand", "Forgehand"),
    ("notice_regular", "Board Regular"),
    ("adept", "the Adept"),
    ("lanternmaster", "Lanternmaster"),
    ("many_hands", "of Many Hands"),
    ("ember_sage", "Ember Sage"),
    ("hearthguard", "Hearthguard"),
    // Quest rewards (`data/quests.json`).
    ("the_kindled", "the Kindled"),
    ("lampbreaker", "Lampbreaker"),
    ("lanternbearer", "Lanternbearer"),
    ("windwarden", "Windwarden"),
    ("harbourmaster", "Harbourmaster"),
    ("plumbwright", "Plumbwright"),
    ("levelheaded", "the Levelheaded"),
    ("nightlight", "Nightlight"),
    ("kept_in_use", "Still In Use"),
    // The challenges' glint shelf.
    ("day_keeper", "Day-Keeper"),
    ("wick_trimmer", "Wick-Trimmer"),
    ("the_everlit", "the Everlit"),
    // Mini-bosses and rare foes (`logic/minis.rs`).
    ("last_to_stand", "Last to Stand"),
    ("ferrymans_due", "Ferryman's Due"),
    ("weighed_and_found", "Weighed and Found"),
    ("rude_awakening", "Rude Awakening"),
    ("crumb_trail", "Crumb Trail"),
    ("perfect_pitch", "Perfect Pitch"),
    ("mother_hen", "Mother Hen"),
    ("small_horn", "Small Horn"),
    ("called_to_supper", "Called to Supper"),
    ("hanging_by_a_thread", "Hanging by a Thread"),
    ("late_for_dinner", "Late for Dinner"),
    // Deeds (`logic/deeds/list.rs`).
    ("long_way_down", "of the Long Way Down"),
    ("back_up_again", "and Back Up Again"),
    ("odd_jobber", "Odd-Jobber"),
    ("wall_walker", "Wall-Walker"),
    ("remembrancer", "the Remembrancer"),
    ("twice_shy", "Twice for Luck"),
    ("return_to_sender", "Return to Sender"),
    ("elsewhere", "Usually Elsewhere"),
    ("jack_of_blades", "Jack of All Blades"),
    ("well_rounded", "the Well-Rounded"),
    ("odd_fish", "Odd Fish"),
    ("no_fixed_floor", "of No Fixed Floor"),
    ("footsore", "the Footsore"),
    ("good_in_a_pinch", "Good in a Pinch"),
    ("good_sport", "Good Sport"),
    ("deep_sounded", "Deep-Sounded"),
    ("gold_standard", "Gold Standard"),
    ("needs_no_lamp", "Needs No Lamp"),
    ("somebodys_person", "Somebody's Person"),
    ("the_storied", "the Storied"),
    // The bestiary, region by region.
    ("moss_reader", "Reader of Moss"),
    ("soot_fingered", "the Soot-Fingered"),
    ("dust_to_meet_you", "Dust to Meet You"),
    ("friend_of_shrimps", "Friend of Shrimps"),
    // Old Fathom (`logic/giant.rs`), and the deeds round it.
    ("the_fathomed", "the Fathomed"),
    ("lamp_carter", "Lamp-Carter"),
    ("finders_keeper", "Finder's Keeper"),
    ("low_lamp", "of the Low Lamp"),
    ("waving_terms", "on Waving Terms"),
    // Lamps of one's own (`logic/deeds/list.rs`).
    ("somebody", "Somebody"),
    ("keeper_of_lamps", "Keeper of Lamps"),
];

/// Title everyone starts with.
pub const DEFAULT_TITLE: &str = "newcomer";

pub fn title_name(id: &str) -> Option<&'static str> {
    TITLES.iter().find(|(i, _)| *i == id).map(|(_, t)| *t)
}

impl Reward {
    pub fn describe(self) -> String {
        match self {
            Reward::Dye(id) => format!("Dye: {}", super::cosmetics::dye(id).map_or(id, |d| d.name)),
            Reward::Title(id) => format!("Title: {}", title_name(id).unwrap_or(id)),
            Reward::Coins(n) => format!("{n} coins"),
        }
    }
}

impl Compendium {
    pub fn value(&self, m: Metric) -> u32 {
        match m {
            Metric::Items => self.items.len() as u32,
            Metric::Looks => self.looks.len() as u32,
            Metric::EnemyKinds => self.kills.values().filter(|n| **n > 0).count() as u32,
            Metric::Kills => {
                let own = |m: &BTreeMap<String, u32>| -> u32 {
                    let n = m.iter().filter(|(k, _)| !self.kills.contains_key(*k));
                    n.map(|(_, n)| *n).sum()
                };
                self.kills.values().sum::<u32>() + own(&self.minis) + own(&self.rares)
            }
            Metric::Minis => self.minis.len() as u32,
            Metric::Rares => self.rares.len() as u32,
            Metric::Book(r) => super::bestiary::tally(r, self).0,
            Metric::Zones => self.zones.len() as u32,
            Metric::Chests => self.chests,
            Metric::Crafts => self.crafts,
            Metric::Bounties => self.bounties,
            Metric::TotalLevel => self.best_total,
            Metric::SkillLevel => self.best_skill,
            Metric::CombatLevel => self.best_combat,
        }
    }

    /// The mini-bosses that were ordinary foes of the lists before (the Ferrymaster, the Assayer): an
    /// old account counted them among `kills` alone. Safe on every load: a count of its own stays.
    pub fn carry_minis(&mut self) {
        for d in super::minis::mini_kinds() {
            if let Some(&n) = self.kills.get(&d.key).filter(|n| **n > 0) {
                self.minis.entry(d.key.clone()).or_insert(n);
            }
        }
    }

    /// Records a character's skill numbers (keeps the best); true if any went up.
    pub fn see_skills(&mut self, total: u32, best_skill: u32, combat: u32) -> bool {
        let before = (self.best_total, self.best_skill, self.best_combat);
        self.best_total = self.best_total.max(total);
        self.best_skill = self.best_skill.max(best_skill);
        self.best_combat = self.best_combat.max(combat);
        before != (self.best_total, self.best_skill, self.best_combat)
    }

    /// Records an item; returns true if it's new.
    pub fn see_item(&mut self, def: DefId) -> bool {
        self.items.insert(def)
    }

    pub fn see_look(&mut self, slot: Slot, variant: u16) -> bool {
        self.looks.insert((slot, variant))
    }

    pub fn see_zone(&mut self, zone: &str) -> bool {
        self.zones.insert(zone.to_owned())
    }

    /// Counts a kill where its kind belongs (the Ferrymaster and the Assayer are foes of the lists
    /// that were there before, and mini-bosses too).
    pub fn add_kill(&mut self, kind: &str) {
        let def = super::enemy_ai::catalog().by_name(kind);
        let add = |m: &mut BTreeMap<String, u32>| *m.entry(kind.to_owned()).or_default() += 1;
        let (mini, rare) = def.map_or((false, false), |d| (d.is_mini(), d.is_rare()));
        if mini {
            add(&mut self.minis);
        }
        if rare {
            add(&mut self.rares);
        }
        if ENEMY_KINDS.iter().any(|(k, _)| *k == kind) {
            add(&mut self.kills);
        } else if !rare && !mini {
            add(&mut self.others);
        }
    }

    /// Notes a foe one has met; true if that is news.
    pub fn meet(&mut self, kind: &str) -> bool {
        !self.met(kind) && self.foes_met.insert(kind.to_owned())
    }

    pub fn met(&self, kind: &str) -> bool {
        self.foes_met.contains(kind) || self.kills_of(kind) > 0
    }

    /// Kills of a kind, wherever they are counted.
    pub fn kills_of(&self, kind: &str) -> u32 {
        [&self.kills, &self.minis, &self.rares, &self.others]
            .iter()
            .find_map(|m| m.get(kind).copied())
            .unwrap_or(0)
    }
}

/// Totals for "found / total" display.
pub fn total(m: Metric, zones: usize) -> Option<u32> {
    match m {
        Metric::Items => Some(ITEM_DB.len() as u32),
        Metric::Looks => Some(all_looks().len() as u32),
        Metric::EnemyKinds => Some(ENEMY_KINDS.len() as u32),
        Metric::Minis => Some(super::minis::mini_kinds().count() as u32),
        Metric::Rares => Some(super::minis::rare_kinds().count() as u32),
        Metric::Book(r) => Some(super::bestiary::tally(r, &Compendium::default()).1),
        Metric::Zones => Some(zones as u32),
        Metric::SkillLevel | Metric::CombatLevel => Some(50),
        Metric::TotalLevel => Some(super::skills::skills().max_total()),
        _ => None,
    }
}

/// Number of dyes in the game (for the looks section).
pub fn dye_total() -> usize {
    DYE_CATALOG.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_are_valid() {
        let ids: BTreeSet<_> = MILESTONES.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), MILESTONES.len());
        for m in MILESTONES {
            match m.reward {
                Reward::Dye(d) => assert!(
                    super::super::cosmetics::dye(d)
                        .is_some_and(|d| d.source == super::super::cosmetics::DyeSource::Reward),
                    "{}",
                    m.id
                ),
                Reward::Title(t) => assert!(title_name(t).is_some(), "{}", m.id),
                _ => {}
            }
            if let Some(t) = total(m.metric, ZONE_COUNT_HINT) {
                assert!(m.target() <= t, "{} is unreachable", m.id);
            }
        }
        // Every reward dye is granted by some milestone, left behind by a rare foe, or given by Hob.
        use super::super::minis::{FINDS, Find};
        for d in DYE_CATALOG
            .iter()
            .filter(|d| d.source == super::super::cosmetics::DyeSource::Reward)
        {
            assert!(
                MILESTONES.iter().any(|m| m.reward == Reward::Dye(d.id))
                    || FINDS.iter().any(|(_, f)| *f == Find::Dye(d.id))
                    || d.id == super::super::haul::DYE,
                "{}",
                d.id
            );
        }
    }

    #[test]
    fn counts() {
        let mut c = Compendium::default();
        assert!(c.see_item(101));
        assert!(!c.see_item(101));
        c.add_kill("shellgrub");
        c.add_kill("shellgrub");
        c.add_kill("stonehorn");
        assert_eq!(c.value(Metric::Kills), 3);
        assert_eq!(c.value(Metric::EnemyKinds), 2);
        assert!(c.see_zone("hub"));
        assert_eq!(c.value(Metric::Zones), 1);
        assert!(c.see_skills(40, 12, 9));
        assert!(!c.see_skills(30, 10, 9), "keeps the best");
        assert_eq!(c.value(Metric::SkillLevel), 12);
        assert_eq!(c.value(Metric::TotalLevel), 40);
    }
}
