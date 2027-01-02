//! Mini-bosses and rare foes, the rules that need no engine (docs/MINIBOSSES.md): what they are called,
//! and what they are worth. (Where and when they stand in a zone: `coop_sim::minis`.)

use coop_protocol::Rarity;

pub use coop_sim::minis::*;

use super::account::Account;
use super::balance::balance;
use super::character::Character;
use super::compendium::title_name;
use super::cosmetic_catalog::{catalog as cosmetics, key_wear};
use super::cosmetics::dye;
use super::enemy_ai::{Archetype, AttackId, EnemyBrain, EnemyDef, catalog};
use super::items::{DefId, Item, equip_slot_name, item_def};
use super::kit::drops::{KitSource, roll_kit_drops};
use super::kit::{RELIC_ITEM_BASE, kit};
use super::loot::{Drop, KillCtx, Rng, roll_equipment, roll_kill_in};
use super::math::V2;
use super::world::WorldDef;

/// Every mini-boss (the Ferrymaster and the Assayer too), in the order one meets them.
pub fn mini_kinds() -> impl Iterator<Item = &'static EnemyDef> {
    REWARDS.iter().filter_map(|r| catalog().by_name(r.0))
}

/// A move of `def` in words, for the captions (other foes: as it is called).
pub fn move_words(def: &EnemyDef, attack: AttackId) -> &'static str {
    match attack {
        AttackId::Reap => return "the lamp-post, low along the floor",
        AttackId::Plant => return "lamps out of the floor",
        AttackId::Knell => return "the great bell, down before her",
        AttackId::Furl => return "plumes all round",
        AttackId::Landfall => return "the whole tower, down before it",
        AttackId::Foghorn => return "three blasts along the floor",
        AttackId::Lend => return "the day, out along the floor and back",
        AttackId::Settle => return "itself, from up there",
        AttackId::Blow => return "glass, one low and one high",
        AttackId::Shut => return "fire from both ends of the hall",
        _ if def.is_mini() => {}
        // (Those whose name in the code isn't what one sees.)
        AttackId::Snuff => return "drop",
        AttackId::Broom => return "sweep",
        AttackId::Reach => return "cap",
        AttackId::TurnOut => return "turn out",
        AttackId::SpringClean => return "spring clean",
        _ => return attack.name(),
    }
    match attack {
        AttackId::Cleave => "a wide blow",
        AttackId::Quake => "a wave along the floor",
        AttackId::Nova => "a ring all round",
        AttackId::Rush => "a rush",
        AttackId::Hail => "lobbed shots",
        AttackId::Barrage => "a burst of shots",
        AttackId::Downpour => "blows from marked spots",
        AttackId::Vault => "a leap",
        AttackId::Plunge => "a plunge",
        AttackId::Own => OWN_WORDS
            .iter()
            .find(|w| w.0 == def.key)
            .map_or("its own trick", |w| w.1),
        _ => attack.name(),
    }
}

/// What each one's own move looks like.
const OWN_WORDS: &[(&str, &str)] = &[
    ("tollbar", "an overhead smash"),
    ("tangle", "a deep drink"),
    ("clapper", "a spin across the floor"),
    ("siphon", "a great breath in"),
    ("eavesdrop", "a blow to both sides"),
    ("wickweaver", "a swing on its thread"),
    ("sevenfold", "the three change places"),
    ("echoheron", "three notes"),
    ("clutchstone", "a slam all round"),
    ("snuffer", "the lights go out"),
    ("grist", "a burst of steam"),
    ("slagwife", "a ladle of slag"),
    ("wheeze", "a blast of hot wind"),
    ("strongbox", "embers from the open door"),
    ("gantry", "a run along the rail"),
    ("kiteabbot", "a sweep on the string"),
    ("weathercock", "a whirl all round"),
    ("cantor", "three bursts in a row"),
    ("standard", "the banner"),
    ("heldbreath", "the held breath bursts"),
    ("saintnobody", "a thrown hand"),
    ("saltwidow", "a step out of a statue"),
    ("sluicejaw", "a rush of water"),
    ("figurehead", "the anchor"),
    ("divernought", "rising bubbles"),
    ("stairwright", "a trowel of mortar"),
    ("upstairs", "a fall to the ceiling"),
    ("linewalker", "a run along the line"),
    ("deadweight", "the great swing"),
    ("bellpull", "its fringe flies round"),
    ("wingchair", "a scoop with both wings"),
    ("housemartlet", "it settles in its nest"),
    ("tallboy", "three drawers, one by one"),
    ("halfpast", "a swing with its whole weight"),
];

/// Where every mini-boss of the world lives: its zone and where it stands there.
pub fn homes(world: &WorldDef) -> Vec<(&'static EnemyDef, &str, V2)> {
    let mut out = Vec::new();
    for z in world.zones.values() {
        let own = z.miniboss.iter().map(|(k, at)| (k.clone(), *at));
        let placed = z.enemy_spawners().into_iter().map(|(e, at)| (e.kind, at));
        for (kind, at) in own.chain(placed) {
            let def = catalog().by_name(&kind).filter(|d| d.is_mini());
            out.extend(def.map(|d| (d, z.id.as_str(), at)));
        }
    }
    out
}

/// Every rare foe, biome by biome.
pub fn rare_kinds() -> impl Iterator<Item = &'static EnemyDef> {
    catalog().kinds.iter().filter(|k| k.is_rare())
}

/// What a character's first win over a mini-boss brings, once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reward {
    /// A relic (`relics.json` id) that comes from nowhere else.
    Relic(&'static str),
    /// A piece of `mini_gear`.
    Gear(DefId),
    /// A title for the account.
    Title(&'static str),
}

use Reward::{Gear, Relic, Title};

/// Mini-boss, its reward, and what the compendium says of it before it is beaten.
pub const REWARDS: [(&str, Reward, &str); 36] = [
    (
        "tollbar",
        Relic("bent_toll_penny"),
        "Something striped sits by the walk with its arm down. It has all day.",
    ),
    ("tangle", Gear(1601), "One of those roots has a lap."),
    (
        "clapper",
        Relic("cracked_clapper"),
        "The belfry is short one bell. The bell isn't short of a belfry.",
    ),
    (
        "siphon",
        Gear(1602),
        "The cistern keeps draining towards one corner, and then stops when you look.",
    ),
    (
        "eavesdrop",
        Gear(1603),
        "Say something in the Whisper Nook. Now say nothing, and listen to who isn't breathing.",
    ),
    (
        "wickweaver",
        Relic("wick_spinneret"),
        "A lamp hangs in the Hollow on a very long thread. Nobody hung it.",
    ),
    (
        "sevenfold",
        Gear(1604),
        "In the chimney you will meet yourself, six times, politely.",
    ),
    (
        "echoheron",
        Relic("second_tone"),
        "It stands on one leg in the pools. A moment later, it stands on one leg.",
    ),
    (
        "clutchstone",
        Gear(1605),
        "One geode in the Hollow has feet tucked under it.",
    ),
    (
        "snuffer",
        Relic("snuffers_cone"),
        "Someone goes round the Glimmerdeep after hours, putting things out.",
    ),
    (
        "grist",
        Gear(1606),
        "The shift ended years ago. The foreman wasn't told.",
    ),
    (
        "slagwife",
        Relic("slag_ladle"),
        "She's minding a pot in the galleries, and it isn't soup.",
    ),
    (
        "wheeze",
        Gear(1607),
        "The shaft breathes. One part of it breathes a little out of time.",
    ),
    (
        "strongbox",
        Relic("vault_key"),
        "The one chest in the vault that nobody has tried. There's a reason.",
    ),
    (
        "gantry",
        Gear(1608),
        "Look up in the Crucible. The crane is parked. Cranes don't snore.",
    ),
    (
        "kiteabbot",
        Gear(1609),
        "A kite is tied down by the Stair. There's a habit on it, and someone in the habit.",
    ),
    (
        "weathercock",
        Relic("cobs_tailfeather"),
        "The gallery's old weathercock points at whoever has just come in.",
    ),
    (
        "cantor",
        Gear(1610),
        "Eight chimes ring in the Spires. Count again.",
    ),
    (
        "standard",
        Title("last_to_stand"),
        "One banner on the bridges was never struck. Somebody is still holding it.",
    ),
    (
        "heldbreath",
        Relic("held_breath"),
        "In the Breathing Hall, one of the walls hasn't let go of its last one.",
    ),
    (
        "saintnobody",
        Gear(1611),
        "An empty robe kneels in the reliquary. It has more hands than you'd think it needs.",
    ),
    (
        "saltwidow",
        Gear(1612),
        "Three statues on the Weeping Steps. The fourth is new.",
    ),
    (
        "sluicejaw",
        Gear(1613),
        "The third lock sticks. It sticks to whatever is in it.",
    ),
    (
        "figurehead",
        Relic("prow_nail"),
        "A ship went down in the Row and its better half walked away.",
    ),
    (
        "ferrymaster",
        Title("ferrymans_due"),
        "Behind the Pearl Cellar someone is waiting for a fare that never came.",
    ),
    (
        "divernought",
        Gear(1614),
        "Bubbles, down in the Deeps, from a suit that was logged empty.",
    ),
    (
        "stairwright",
        Gear(1615),
        "Somebody is still building the Loose Stair. It would go faster if you stood still.",
    ),
    (
        "upstairs",
        Relic("broom_end"),
        "Upside Row: thump, thump, thump. Second floor. There's only one floor.",
    ),
    (
        "linewalker",
        Gear(1616),
        "Halfway along the Slack Lines someone is asleep standing up, on purpose.",
    ),
    (
        "assayer",
        Title("weighed_and_found"),
        "The Assay Room is locked for stocktaking. You would be stock.",
    ),
    (
        "deadweight",
        Relic("dead_weight"),
        "At the end of the Long Plumb hangs the thing the line was for.",
    ),
    (
        "bellpull",
        Relic("frayed_tassel"),
        "The Long Rope has a tassel at one end. It would like to be pulled. Three times.",
    ),
    (
        "wingchair",
        Gear(1617),
        "In the Covered Rooms stands one chair that nobody was ever allowed to sit in.",
    ),
    (
        "housemartlet",
        Relic("borrowed_teaspoon"),
        "If something of yours is gone, look up. Far along the Rafter Walk somebody has moved in.",
    ),
    (
        "tallboy",
        Gear(1618),
        "The Lumber Room keeps what nobody could bear to throw out. One of the pieces keeps itself.",
    ),
    (
        "halfpast",
        Gear(1619),
        "Behind the Clock Case it is always half past something, and it never stops saying so.",
    ),
];

pub fn reward_of(key: &str) -> Option<Reward> {
    REWARDS.iter().find(|r| r.0 == key).map(|r| r.1)
}

/// The line the compendium has for one not yet beaten (rare foes carry theirs in `enemies.json`).
pub fn hint_of(def: &EnemyDef) -> &str {
    let mini = REWARDS.iter().find(|r| r.0 == def.key).map(|r| r.2);
    mini.or(def.ai.rare.as_ref().map(|r| r.hint.as_str()))
        .unwrap_or("")
}

/// What the first of a rare foe brings to the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Find {
    Dye(&'static str),
    /// An accessory for companions (`cosmetics.json`).
    Wear(&'static str),
    Title(&'static str),
}

/// (See docs/MINIBOSSES.md, "Rare foes".)
pub const FINDS: [(&str, Find); 21] = [
    ("cutpurse", Find::Dye("cutpurse_gold")),
    ("mosswink", Find::Wear("moss_monocle")),
    ("crumbcaller", Find::Title("crumb_trail")),
    ("glasshare", Find::Dye("hare_glass")),
    ("stillshard", Find::Wear("shard_pin")),
    ("tuningtoad", Find::Title("perfect_pitch")),
    ("cinderstoat", Find::Dye("stoat_ember")),
    ("coldcoal", Find::Wear("ember_stud")),
    ("ratchethen", Find::Title("mother_hen")),
    ("windhopper", Find::Dye("hopper_rose")),
    ("prayerleaf", Find::Wear("prayer_tag")),
    ("loftling", Find::Title("small_horn")),
    ("brassshrimp", Find::Dye("shrimp_brass")),
    ("mockpearl", Find::Wear("pearl_drop")),
    ("shoalmother", Find::Title("called_to_supper")),
    ("strayounce", Find::Dye("stray_pewter")),
    ("keyhole", Find::Wear("latch_key")),
    ("threadbare", Find::Title("hanging_by_a_thread")),
    ("silverfish", Find::Dye("silverfish_sheen")),
    ("buttonjar", Find::Wear("odd_button")),
    ("dinnergong", Find::Title("late_for_dinner")),
];

pub fn find_of(key: &str) -> Option<Find> {
    FINDS.iter().find(|f| f.0 == key).map(|f| f.1)
}

/// Where title `id` comes from, naming nobody (the compendium's list of titles).
pub fn title_from(id: &str) -> Option<String> {
    let mini = |r: &Reward| matches!(r, Title(t) if *t == id);
    let find = |f: &Find| matches!(f, Find::Title(t) if *t == id);
    if REWARDS.iter().any(|(_, r, _)| mini(r)) {
        return Some("a mini-boss".to_owned());
    }
    let key = FINDS.iter().find(|(_, f)| find(f))?.0;
    let rare = catalog().by_name(key)?.ai.rare.as_ref()?;
    Some(format!("a rare foe ({})", rare.hint))
}

impl Reward {
    /// In words (toasts, compendium).
    pub fn describe(self) -> String {
        match self {
            Relic(id) => {
                let r = kit().relic_by_id(id);
                format!("{} (relic)", r.map_or(id, |r| r.name.as_str()))
            }
            Gear(id) => item_def(id).map_or(String::new(), |d| {
                let slot = d.equip_slot().map_or("gear", equip_slot_name);
                format!("{} ({})", d.name, slot.to_lowercase())
            }),
            Title(id) => format!("Title: {}", title_name(id).unwrap_or(id)),
        }
    }

    /// Its item, made for a zone of `level` (none for a title).
    pub fn item(self, level: u16, rng: &mut Rng) -> Option<Item> {
        match self {
            Relic(id) => kit()
                .relic_by_id(id)
                .map(|r| Item::new(RELIC_ITEM_BASE + r.num, 1)),
            Gear(id) => super::mini_gear::dropped(id, level, rng),
            Title(_) => None,
        }
    }
}

impl Find {
    pub fn describe(self) -> String {
        match self {
            Find::Dye(id) => format!("Dye: {}", dye(id).map_or(id, |d| d.name)),
            Find::Wear(id) => {
                let a = cosmetics().accessory_by_id(id);
                format!("Companion wear: {}", a.map_or(id, |a| a.name.as_str()))
            }
            Find::Title(id) => format!("Title: {}", title_name(id).unwrap_or(id)),
        }
    }

    fn give(self, acct: &mut Account) {
        match self {
            Find::Dye(id) => acct.dyes.insert(id.to_owned()),
            Find::Wear(id) => acct.cosmetics.insert(key_wear(id)),
            Find::Title(id) => acct.titles.insert(id.to_owned()),
        };
    }
}

/// What a kill brings beyond the ordinary loot of its kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spoils {
    /// The first of its kind (for this character; rare foes: for the account).
    pub first: bool,
    /// The signature reward in words (first only).
    pub what: Option<String>,
    /// Straight into the bag: it comes only once.
    pub keep: Option<Item>,
    /// Bursts out of it like all loot.
    pub drops: Vec<Drop>,
}

/// Coins of a first win, times the zone's level (an act boss: 60).
const FIRST_COINS: u32 = 25;
/// Coins of any rare foe, times the zone's level.
const RARE_COINS: u32 = 6;

/// A win over mini-boss `key` in a zone of `level`: it is written down, and what it brings.
pub fn mini_win(
    c: &mut Character,
    acct: &mut Account,
    key: &str,
    level: u16,
    rng: &mut Rng,
) -> Spoils {
    let wins = c.minis_beaten.entry(key.to_owned()).or_default();
    *wins = wins.saturating_add(1);
    c.minis_met.insert(key.to_owned());
    let Some(reward) = reward_of(key).filter(|_| c.minis_beaten[key] == 1) else {
        return Spoils::default();
    };
    if let Title(id) = reward {
        acct.titles.insert(id.to_owned());
    }
    let piece = roll_equipment(rng, level, Rarity::Rare, 40);
    Spoils {
        first: true,
        what: Some(reward.describe()),
        keep: reward.item(level, rng),
        drops: vec![
            Drop::Item(piece),
            Drop::Coins(FIRST_COINS * u32::from(level.max(1))),
        ],
    }
}

/// Rare foe `key` caught in a zone of `level`. (The compendium counts the kill afterwards.)
pub fn rare_win(acct: &mut Account, key: &str, biome: &str, level: u16, rng: &mut Rng) -> Spoils {
    let first = acct.compendium.kills_of(key) == 0;
    let find = find_of(key).filter(|_| first);
    if let Some(f) = find {
        f.give(acct);
    }
    let loot = &balance().loot;
    let good = loot.biomes.get(biome).filter(|_| rng.chance(50));
    let prize = match good {
        Some(t) => {
            // The dearest thing the biome's own table has.
            let best = t
                .table
                .iter()
                .max_by_key(|(d, _)| balance().material_value(*d));
            best.map(|(d, _)| Item::new(*d, 2))
        }
        None => Some(Item::new(
            loot.gems[rng.below(loot.gems.len() as u32) as usize],
            1,
        )),
    };
    let mut drops = vec![Drop::Coins(RARE_COINS * u32::from(level.max(1)))];
    drops.extend(prize.map(Drop::Item));
    Spoils {
        first,
        what: find.map(Find::describe),
        keep: None,
        drops,
    }
}

/// Kill XP (before the zone's scaling) of the ordinary foes round a mini-boss or a rare one: what
/// both are measured by.
fn ordinary_xp(level: u16) -> f32 {
    12.0 + 0.6 * f32::from(level)
}

/// XP of beating a mini-boss again, before the zone's scaling: by how long it takes (its health
/// against an ordinary foe's), a good deal less a minute than those give (`a_repeat_mini_boss_is_no_farm`).
pub fn repeat_xp(def: &EnemyDef, level: u16) -> u32 {
    const SHARE: f32 = 0.22;
    /// Health of an ordinary foe, as `enemies.json` counts it.
    const FOE: f32 = 100.0;
    let elite = if def.archetype == Archetype::Champion {
        1.0
    } else {
        EnemyBrain::catalog_elite().hp_mul
    };
    (ordinary_xp(level) * def.hp as f32 * elite / FOE * SHARE).round() as u32
}

/// XP of a rare foe, before the zone's scaling: an elite's.
pub fn rare_xp(level: u16) -> u32 {
    (ordinary_xp(level) * EnemyBrain::catalog_elite().xp_mul).round() as u32
}

/// XP of a first win, before the zone's scaling: an elite's worth of what `enemies.json` says.
pub fn first_xp(def: &EnemyDef) -> u32 {
    (def.xp as f32 * EnemyBrain::catalog_elite().xp_mul).round() as u32
}

/// Loot rolls of a mini-boss beaten again, one less if it has less health than [`STURDY`]: like its XP
/// ([`repeat_xp`]), the loot goes by how long it takes.
pub const ROLLS: u32 = 3;
const STURDY: i32 = 800;

/// The loot of beating a mini-boss again: its rolls as from ordinary foes (what its kind has on it
/// once), and an elite's chance of a relic.
pub fn repeat_loot(
    rng: &mut Rng,
    def: &EnemyDef,
    level: u16,
    player_level: u16,
    ctx: &KillCtx,
) -> Vec<Drop> {
    let mut ctx = KillCtx {
        elite: false,
        ..*ctx
    };
    // (The Ferrymaster and the Assayer are over sooner, and so are the least sturdy of the others.)
    let long = def.archetype == Archetype::Champion && def.hp >= STURDY;
    let mut out = Vec::new();
    for i in 0..if long { ROLLS } else { ROLLS - 1 } {
        if i > 0 {
            ctx.kind = None;
        }
        out.extend(roll_kill_in(rng, level, player_level, &ctx));
    }
    let kit = roll_kit_drops(rng, player_level, KitSource::Elite);
    out.extend(kit.into_iter().map(Drop::Item));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mini_boss_has_a_reward_and_every_rare_foe_a_find() {
        let minis: Vec<_> = catalog().kinds.iter().filter(|k| k.is_mini()).collect();
        assert_eq!(minis.len(), 36);
        assert_eq!(mini_kinds().count(), 36, "each named once in the table");
        for d in minis {
            let r = reward_of(&d.key).unwrap_or_else(|| panic!("{}", d.key));
            // What the roster (docs) calls it is what it is.
            let want = &d.ai.mini.as_ref().unwrap().reward;
            assert!(
                r.describe().contains(want.as_str()),
                "{}: {}",
                d.key,
                r.describe()
            );
            let item = r.item(20, &mut Rng::new(5));
            assert_eq!(item.is_none(), matches!(r, Title(_)), "{}", d.key);
            assert!(hint_of(d).len() > 10, "{}", d.key);
            if let Relic(id) = r {
                assert_eq!(kit().relic_by_id(id).unwrap().drop, 0, "{id} only from it");
            }
        }
        assert_eq!(rare_kinds().count(), 21);
        for d in rare_kinds() {
            let f = find_of(&d.key).unwrap_or_else(|| panic!("{}", d.key));
            let known = match f {
                Find::Dye(id) => dye(id).is_some(),
                Find::Wear(id) => cosmetics().accessory_by_id(id).is_some_and(|a| a.found),
                Find::Title(id) => title_name(id).is_some(),
            };
            assert!(known, "{}", d.key);
            assert!(!hint_of(d).is_empty());
        }
    }

    #[test]
    fn the_reward_comes_once_per_character() {
        let (mut c, mut acct) = (Character::new("A"), Account::default());
        let mut rng = Rng::new(9);
        let got = mini_win(&mut c, &mut acct, "tollbar", 3, &mut rng);
        assert!(got.first);
        assert_eq!(got.keep.unwrap().def, RELIC_ITEM_BASE + 48);
        assert!(got.drops.contains(&Drop::Coins(75)));
        assert!(got.drops.iter().any(
            |d| matches!(d, Drop::Item(i) if i.rarity >= Rarity::Rare && i.def().unwrap().equip_slot().is_some())
        ));
        assert_eq!(
            mini_win(&mut c, &mut acct, "tollbar", 3, &mut rng),
            Spoils::default()
        );
        // It is in the save, not in the world: a reload changes nothing.
        let mut back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back.minis_beaten["tollbar"], 2);
        assert!(!mini_win(&mut back, &mut acct, "tollbar", 3, &mut rng).first);
        // Another character of the account, and another one's title.
        let mut d = Character::new("B");
        assert!(mini_win(&mut d, &mut acct, "tollbar", 3, &mut rng).first);
        let t = mini_win(&mut d, &mut acct, "standard", 47, &mut rng);
        assert!(t.first && t.keep.is_none() && acct.titles.contains("last_to_stand"));
    }

    #[test]
    fn the_first_of_a_rare_kind_is_the_accounts() {
        let mut acct = Account::default();
        let mut rng = Rng::new(4);
        for (key, _) in FINDS {
            let got = rare_win(&mut acct, key, "ruins", 10, &mut rng);
            assert!(got.first && got.what.is_some(), "{key}");
            acct.compendium.add_kill(key);
            let again = rare_win(&mut acct, key, "ruins", 10, &mut rng);
            assert!(!again.first && again.what.is_none(), "{key}");
            // Every one: coins and something good.
            for got in [got, again] {
                assert!(
                    got.drops.contains(&Drop::Coins(60)) && got.drops.len() == 2,
                    "{key}"
                );
            }
        }
        assert!(acct.dyes.contains("cutpurse_gold") && acct.titles.contains("mother_hen"));
        assert!(acct.cosmetics.contains("wear/latch_key"));
        // All of it survives the file, and none of it counts as another kind of foe.
        let back = Account::from_json(&acct.to_json()).unwrap();
        assert_eq!(back, acct);
        use super::super::compendium::Metric;
        assert_eq!(back.compendium.value(Metric::Rares), 21);
        assert_eq!(back.compendium.value(Metric::EnemyKinds), 0);
        assert_eq!(back.compendium.value(Metric::Kills), 21);
    }

    #[test]
    fn old_saves_know_no_mini_bosses() {
        let strip = |json: String, keys: &[&str], at: &str| {
            let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
            let o = v.pointer_mut(at).unwrap().as_object_mut().unwrap();
            for k in keys {
                assert!(o.remove(*k).is_some(), "{k}");
            }
            v.to_string()
        };
        let c = strip(
            Character::new("Old").to_json(),
            &["minis_beaten", "minis_met"],
            "/character",
        );
        let c = Character::from_json(&c).unwrap();
        assert!(c.minis_beaten.is_empty() && c.minis_met.is_empty());
        let a = strip(
            Account::default().to_json(),
            &["minis", "rares"],
            "/account/compendium",
        );
        let a = Account::from_json(&a).unwrap();
        assert!(a.compendium.minis.is_empty() && a.compendium.rares.is_empty());
    }

    /// The Ferrymaster and the Assayer were beaten before anyone counted mini-bosses.
    #[test]
    fn old_accounts_keep_the_mini_bosses_they_beat() {
        use super::super::compendium::Metric;
        let mut a = Account::default();
        a.compendium.kills = [("ferrymaster", 5), ("shellgrub", 3)]
            .map(|(k, n)| (k.to_owned(), n))
            .into();
        let mut v: serde_json::Value = serde_json::from_str(&a.to_json()).unwrap();
        let c = v.pointer_mut("/account/compendium").unwrap();
        for k in ["minis", "rares"] {
            c.as_object_mut().unwrap().remove(k).unwrap();
        }
        let mut a = Account::from_json(&v.to_string()).unwrap();
        for _ in 0..2 {
            assert_eq!(a.compendium.minis, [("ferrymaster".to_owned(), 5)].into());
            assert_eq!(a.compendium.value(Metric::Minis), 1);
            assert_eq!(a.compendium.value(Metric::Kills), 8);
            assert_eq!(a.compendium.value(Metric::EnemyKinds), 2);
            a = Account::from_json(&a.to_json()).unwrap();
        }
    }

    /// What an older version still owes, since the bag had a limit there, comes at once and once.
    #[test]
    fn what_found_no_room_before_comes_now() {
        let relic = reward_of("tollbar")
            .unwrap()
            .item(5, &mut Rng::new(1))
            .unwrap();
        let mut c = Character::new("Full");
        for _ in 0..40 {
            c.bag.add(Item::new(301, 1)).unwrap();
        }
        c.minis_owed.push(relic.clone());
        let mut c = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(
            c.take_owed().iter().map(|i| i.def).collect::<Vec<_>>(),
            [relic.def]
        );
        assert!(c.take_owed().is_empty() && c.minis_owed.is_empty());
        assert_eq!(c.bag.count_of(relic.def), 1);
    }

    /// Whoever reads the captions learns what is coming, not the name of a pattern.
    #[test]
    fn every_move_has_words() {
        for d in mini_kinds() {
            for m in d.ai.mini.iter().flat_map(|m| &m.moves) {
                let id = crate::logic::enemy_ai::champion::attack_id(m.pattern);
                let words = move_words(d, id);
                assert!(words != id.name() && words != "its own trick", "{}", d.key);
            }
        }
    }

    /// A crash with coins in the toll box: whichever moment was saved, purse and box add up.
    #[test]
    fn coins_in_the_toll_box_outlive_the_game() {
        let mut c = Character::new("Payer");
        c.coins = 500;
        c.pay_toll(10);
        c.pay_toll(12);
        assert_eq!((c.coins, c.toll_held), (478, 22));
        let mut c = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(c.take_toll_back(), 22);
        assert_eq!((c.coins, c.toll_held, c.take_toll_back()), (500, 0, 0));
        // Never more than there is; and a save from before has an empty box.
        c.pay_toll(9_999);
        assert_eq!((c.coins, c.toll_held), (0, 500));
        let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        let old = v.pointer_mut("/character").unwrap().as_object_mut();
        assert!(old.unwrap().remove("toll_held").is_some());
        assert_eq!(Character::from_json(&v.to_string()).unwrap().toll_held, 0);
    }
}
