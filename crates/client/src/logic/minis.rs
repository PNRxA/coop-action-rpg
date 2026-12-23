//! Mini-bosses and rare foes, the rules that need no engine (docs/MINIBOSSES.md): the entity id of a
//! zone's mini-boss, which ordinary foe a rare one stands in for, and what they are worth.

use coop_protocol::Rarity;

use super::account::Account;
use super::balance::balance;
use super::character::Character;
use super::compendium::title_name;
use super::cosmetic_catalog::{catalog as cosmetics, key_wear};
use super::cosmetics::dye;
use super::enemy_ai::defs::mix;
use super::enemy_ai::{Archetype, AttackId, EnemyBrain, EnemyDef, catalog};
use super::items::{DefId, Item, equip_slot_name, item_def};
use super::kit::drops::{KitSource, roll_kit_drops};
use super::kit::{RELIC_ITEM_BASE, kit};
use super::loot::{Drop, KillCtx, Rng, roll_equipment, roll_kill_in};
use super::math::V2;
use super::world::WorldDef;
use super::zone::{TILE, ZoneDef};

/// Entity id of a zone's mini-boss (its spawners count up from 0, world events use 900-911, the
/// developer tools 5000 on).
pub const MINI_ID: u32 = 920;

/// Entering a zone nobody was in, it starts over: no half-fought mini-boss, no hunted rare foe.
pub fn starts_over(def: &EnemyDef) -> bool {
    def.is_mini() || def.is_rare()
}

/// No gate, count or quest waits for this one: a zone's own mini-boss, a rare foe.
pub fn optional(id: u32, def: &EnemyDef) -> bool {
    id == MINI_ID || def.is_rare()
}

/// Every mini-boss (the Ferrymaster and the Assayer too), in the order one meets them.
pub fn mini_kinds() -> impl Iterator<Item = &'static EnemyDef> {
    REWARDS.iter().filter_map(|r| catalog().by_name(r.0))
}

/// A move of `def` in words, for the captions (other foes: as it is called).
pub fn move_words(def: &EnemyDef, attack: AttackId) -> &'static str {
    if !def.is_mini() {
        return attack.name();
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
pub const REWARDS: [(&str, Reward, &str); 31] = [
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
pub const FINDS: [(&str, Find); 18] = [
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

/// Chance (percent) that a zone holds a rare foe when it starts afresh or after a rest.
pub const RARE_PCT: u32 = 12;

/// The seed of a zone's rare roll: from the zone's elite seed (shared, `Game::enc_zone_elite_seed`), the
/// zone and how many rests the session has heard of, and from nothing else, so whoever knows these three
/// rolls the same.
pub fn rare_seed(elite_seed: u32, zone: &str, rest: u32) -> u32 {
    let z = zone.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    mix(mix(elite_seed ^ 0x5ea1) ^ z ^ mix(rest.wrapping_mul(0x9e37_79b9) ^ 0x7e57))
}

/// One of the zone's spawners as the rare roll sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub id: u32,
    /// The kind standing (or lying) there now, and the one the zone puts there.
    pub kind: u16,
    pub ordinary: u16,
    /// A rare one may stand in here ([`may_stand_in`]).
    pub open: bool,
    /// It is about to come back (a rest called it), or the zone starts afresh.
    pub back: bool,
}

/// What a fresh start or a rest changes: `(spawner, its new kind)`. Rare ones that come back come
/// back as the ordinary foe, and one of those that come back may be a rare one now, unless a rare one
/// still stands in the zone. `stray`: in a darker world, another ordinary foe may stand there instead.
pub fn recast(
    spots: &[Spot],
    roll: impl FnOnce(&[u32]) -> Option<(u32, &'static EnemyDef)>,
    stray: impl Fn(&Spot) -> Option<&'static EnemyDef>,
) -> Vec<(u32, u16)> {
    let one_stands = spots.iter().any(|s| {
        !s.back && s.kind != s.ordinary && catalog().kind(s.kind).is_some_and(EnemyDef::is_rare)
    });
    let open: Vec<u32> = spots
        .iter()
        .filter(|s| s.back && s.open)
        .map(|s| s.id)
        .collect();
    let rare = if one_stands { None } else { roll(&open) };
    // (Of every kind one stays: a quest may want it.)
    let first = |s: &Spot| {
        let same = spots.iter().filter(|o| o.ordinary == s.ordinary);
        same.map(|o| o.id).min() == Some(s.id)
    };
    spots
        .iter()
        .filter(|s| s.back)
        .filter_map(|s| {
            let kind = rare
                .filter(|(at, _)| *at == s.id)
                .map(|(_, k)| k)
                .or_else(|| stray(s).filter(|_| s.open && !first(s)))
                .map_or(s.ordinary, |k| k.id);
            (kind != s.kind).then_some((s.id, kind))
        })
        .collect()
}

/// Kinds a rare one can stand in for: those that live on a floor.
pub fn walks(def: &EnemyDef) -> bool {
    use super::enemy_ai::Archetype as A;
    matches!(
        def.archetype,
        A::Crawler
            | A::Turret
            | A::Brute
            | A::Guard
            | A::Lobber
            | A::Grappler
            | A::Warden
            | A::Summoner
            | A::Roller
            | A::Duelist
            | A::Mender
            | A::Leaper
            | A::Blinker
            | A::Bearer
            | A::Crusher
            | A::Splicer
    )
}

/// The spawners (by entity id) where a rare one may stand in: an ordinary foe of the zone's own, one of
/// several of its kind (a quest may want the only one), with floor (rock or planks) under it and beside
/// it. Never one a room gate waits for (no gate waits for a rare one, so it would open too early or, with
/// nobody else in the room, never), nor in zones where a gate waits for every foe or a boss lives.
pub fn may_stand_in(zone: &ZoneDef) -> Vec<u32> {
    use super::zone::{Cell, GateTrigger, ObjKind};
    let spawners = zone.enemy_spawners();
    let def = |k: &str| catalog().by_name(k);
    let shut = zone.start
        || zone
            .objects
            .iter()
            .any(|o| o.kind == ObjKind::Gate(GateTrigger::Clear))
        || spawners
            .iter()
            .any(|(e, _)| def(&e.kind).is_some_and(|d| d.is_boss()));
    if shut {
        return Vec::new();
    }
    let awaited = |home: V2| {
        zone.objects.iter().any(|g| match g.kind {
            ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) => {
                super::zone::room_cleared(g.feet(), n, &[(home, false)])
            }
            _ => false,
        })
    };
    let plain = |e: &super::zone::EnemySpawn| !e.elite && !e.summon;
    let several = |kind: &str| {
        let same = spawners.iter().filter(|(o, _)| plain(o) && o.kind == kind);
        same.count() > 1
    };
    spawners
        .iter()
        .enumerate()
        .filter(|(_, (e, feet))| {
            let (x, y) = (
                (feet.x / TILE).floor() as i32,
                (feet.y / TILE).floor() as i32,
            );
            plain(e)
                && several(&e.kind)
                && def(&e.kind).is_some_and(walks)
                && (x - 1..=x + 1).all(|x| zone.solid(x, y) || zone.cell(x, y) == Cell::OneWay)
                && !awaited(*feet)
        })
        .map(|(i, _)| i as u32)
        .collect()
}

/// A place for a mini-boss some way from `from` (test flag `--mini`): floor for five tiles, air for four
/// above it, on about the same height.
pub fn place_near(zone: &ZoneDef, from: V2) -> Option<V2> {
    let (cx, cy) = (
        (from.x / TILE).floor() as i32,
        (from.y / TILE).round() as i32,
    );
    let good = |x: i32, y: i32| {
        (x - 2..=x + 2).all(|x| zone.solid(x, y) && (1..=4).all(|h| !zone.solid(x, y - h)))
    };
    (9..40)
        .flat_map(|d| [cx + d, cx - d])
        .flat_map(|x| (-3..=3).map(move |dy| (x, cy + dy)))
        .find(|(x, y)| (4..zone.width - 4).contains(x) && good(*x, *y))
        .map(|(x, y)| V2::new((x as f32 + 0.5) * TILE, y as f32 * TILE))
}

/// Which spawner's foe is a rare one this time, and which: `spots` are the candidates (entity ids of
/// ordinary foes that stand on a floor), `biome` the zone's. `seed` must differ from session to
/// session and from rest to rest. Only the zone's authority rolls; the others see the kind.
pub fn rare_roll(seed: u32, spots: &[u32], biome: &str) -> Option<(u32, &'static EnemyDef)> {
    let kinds: Vec<&EnemyDef> = catalog()
        .kinds
        .iter()
        .filter(|k| k.ai.rare.as_ref().is_some_and(|r| r.biome == biome))
        .collect();
    let h = mix(seed);
    if spots.is_empty() || kinds.is_empty() || h % 100 >= RARE_PCT {
        return None;
    }
    let at = spots[mix(h ^ 0x51ed) as usize % spots.len()];
    Some((at, kinds[mix(h ^ 0xa11c) as usize % kinds.len()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_foes_come_now_and_then_and_every_kind_does() {
        for biome in ["ruins", "crystal", "foundry", "gale", "tide", "dusk"] {
            let hits: Vec<_> = (0..4000u32)
                .filter_map(|s| rare_roll(s, &[2, 5, 9], biome))
                .collect();
            let pct = hits.len() * 100 / 4000;
            assert!((10..=14).contains(&pct), "{biome}: {pct} %");
            let mut kinds: Vec<u16> = hits.iter().map(|(_, k)| k.id).collect();
            kinds.sort_unstable();
            kinds.dedup();
            assert_eq!(kinds.len(), 3, "{biome}");
        }
        assert!((0..500).all(|s| rare_roll(s, &[], "ruins").is_none()));
    }

    #[test]
    fn the_seed_follows_from_world_zone_and_rest_alone() {
        let a = rare_seed(7, "rootwound", 0);
        assert_eq!(a, rare_seed(7, "rootwound", 0));
        assert_ne!(a, rare_seed(8, "rootwound", 0));
        assert_ne!(a, rare_seed(7, "ivy_cistern", 0));
        assert_ne!(a, rare_seed(7, "rootwound", 1));
        // Rest by rest the chance is what it should be, for any world.
        for world in [0, 1, 0xdead_beef] {
            let n = (0..4000)
                .filter(|r| {
                    rare_roll(rare_seed(world, "rootwound", *r), &[1, 2], "ruins").is_some()
                })
                .count();
            assert!((400..=560).contains(&n), "{world}: {n}");
        }
    }

    fn spot(id: u32, kind: u16, back: bool) -> Spot {
        Spot {
            id,
            kind,
            ordinary: 1,
            open: id != 0,
            back,
        }
    }

    fn rare(n: usize) -> &'static EnemyDef {
        let mut all = catalog().kinds.iter().filter(|k| k.ai.rare.is_some());
        all.nth(n).unwrap()
    }

    #[test]
    fn a_rest_turns_the_last_rare_one_back_and_may_bring_another() {
        let r = rare(0);
        // Killed (or gone): it comes back as the ordinary foe.
        let fallen = [spot(1, r.id, true), spot(2, 1, true), spot(3, 1, false)];
        assert_eq!(recast(&fallen, |_| None, |_| None), [(1, 1)]);
        // Another one's turn, among those that come back only.
        let next = rare(1);
        let got = recast(
            &fallen,
            |open| {
                assert_eq!(open, [1, 2]);
                Some((2, next))
            },
            |_| None,
        );
        assert_eq!(got, [(1, 1), (2, next.id)]);
        // The same one again: nothing changes.
        assert_eq!(recast(&fallen, |_| Some((1, r)), |_| None), []);
    }

    #[test]
    fn at_most_one_rare_one_stands_in_a_zone() {
        let r = rare(2);
        let spots = [spot(1, r.id, false), spot(2, 1, true), spot(3, 1, true)];
        assert_eq!(
            recast(&spots, |_| panic!("one stands already"), |_| None),
            []
        );
        // Nobody stands in for a foe that isn't back yet, or where it may not.
        let spots = [spot(0, 1, true), spot(2, 1, false)];
        let none = |open: &[u32]| {
            assert!(open.is_empty());
            None
        };
        recast(&spots, none, |_| None);
    }

    /// Darker worlds: strays stand in where a rare one could, beside it, and go again with a rest.
    #[test]
    fn strays_leave_room_for_a_rare_one() {
        let r = rare(1);
        let stray = catalog().by_name("cinderpot").unwrap();
        let spots = [spot(0, 1, true), spot(1, 1, true), spot(2, 1, true)];
        let got = recast(&spots, |_| Some((1, r)), |_| Some(stray));
        assert_eq!(
            got,
            [(1, r.id), (2, stray.id)],
            "never at 0, which isn't open"
        );
        let got = recast(&spots[1..], |_| None, |_| Some(stray));
        assert_eq!(got, [(2, stray.id)], "one of a kind stays");
        // One of them still standing is no rare one.
        let spots = [spot(1, stray.id, false), spot(2, stray.id, true)];
        let got = recast(&spots, |open| open.first().map(|i| (*i, r)), |_| None);
        assert_eq!(got, [(2, r.id)]);
        let spots = [spot(2, stray.id, true)];
        assert_eq!(recast(&spots, |_| None, |_| None), [(2, 1)]);
    }

    #[test]
    fn rare_ones_stand_in_only_where_they_may() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let world = super::super::world::WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        let mut zones = 0;
        use super::super::zone::{GateTrigger, ObjKind, room_cleared};
        for z in world.zones.values() {
            let spots = may_stand_in(z);
            // Whatever a room gate waits for stays what it is: whichever foe a rare one stands in for,
            // every gate has the same foes to count as without it.
            for g in &z.objects {
                let ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) = g.kind else {
                    continue;
                };
                for (i, (e, home)) in z.enemy_spawners().iter().enumerate() {
                    let counts = !e.summon && room_cleared(g.feet(), n, &[(*home, false)]);
                    assert!(
                        !(counts && spots.contains(&(i as u32))),
                        "{}: gate {} waits for e={i}",
                        z.id,
                        g.id
                    );
                }
            }
            zones += usize::from(!spots.is_empty());
            let spawners = z.enemy_spawners();
            for i in &spots {
                let (e, _) = &spawners[*i as usize];
                assert!(!e.elite && !e.summon, "{} {i}", z.id);
                assert!(walks(catalog().by_name(&e.kind).unwrap()));
            }
            if z.id.ends_with("_arena") || z.id == "hub" || z.id == "assay_room" {
                assert!(spots.is_empty(), "{}", z.id);
            }
        }
        assert!(zones >= 20, "only {zones} zones can have one");
    }

    // -- rewards ---------------------------------------------------------------------------------

    #[test]
    fn every_mini_boss_has_a_reward_and_every_rare_foe_a_find() {
        let minis: Vec<_> = catalog().kinds.iter().filter(|k| k.is_mini()).collect();
        assert_eq!(minis.len(), 31);
        assert_eq!(mini_kinds().count(), 31, "each named once in the table");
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
        assert_eq!(rare_kinds().count(), 18);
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
        assert_eq!(back.compendium.value(Metric::Rares), 18);
        assert_eq!(back.compendium.value(Metric::EnemyKinds), 0);
        assert_eq!(back.compendium.value(Metric::Kills), 18);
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

    /// A once-only reward without room anywhere waits in the save, and comes once.
    #[test]
    fn what_found_no_room_is_owed_until_there_is_some() {
        let relic = reward_of("tollbar")
            .unwrap()
            .item(5, &mut Rng::new(1))
            .unwrap();
        let mut c = Character::new("Full");
        while c.bag.add(Item::new(301, 1)).is_ok() {}
        c.minis_owed.push(relic.clone());
        let mut c = Character::from_json(&c.to_json()).unwrap();
        assert!(c.take_owed().is_empty());
        assert_eq!(c.minis_owed.len(), 1);
        assert!(c.bag.take(0).is_some());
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

    // -- the zone's memory -----------------------------------------------------------------------

    /// What a zone picked up from memory makes of a foe's snapshot.
    fn picked_up(b: &EnemyBrain, now: Option<&EnemyDef>) -> EnemyBrain {
        let def = now.map_or(b.def, |d| catalog().kind(d.id).unwrap());
        let mut n = EnemyBrain::new(def, b.home, b.level);
        n.max_hp = b.max_hp;
        n.hp = b.hp;
        if b.alive() {
            n.restore(&b.wire());
            if starts_over(def) {
                let max = n.base_max_hp();
                n.start_over(max);
            }
        } else {
            n.mark_dead();
            n.set_rested(&b.wire());
        }
        n
    }

    #[test]
    fn an_unfinished_fight_is_over_when_a_zone_is_picked_up() {
        use super::super::enemy_ai::{Mode, champion};
        for d in mini_kinds() {
            let mut b = EnemyBrain::new(d, V2::ZERO, 10);
            b.rescale(b.max_hp * 2);
            b.take_hit_from(b.max_hp / 3, V2::new(60.0, 0.0));
            b.mode = Mode::Attack;
            (b.meter, b.w, b.r, b.t) = (5, 2, 3, 0.4);
            b.spot = Some(V2::new(80.0, 0.0));
            let n = picked_up(&b, None);
            assert_eq!(
                (n.hp, n.max_hp),
                (n.base_max_hp(), n.base_max_hp()),
                "{}",
                d.key
            );
            assert_eq!((n.phase, n.meter, n.w, n.r), (0, 0, 0, 0), "{}", d.key);
            assert!(
                n.mode == Mode::Idle && n.spot.is_none() && !n.aggro,
                "{}",
                d.key
            );
            assert!(!champion::engaged(&n));
            // Beaten since the last rest: it stays beaten.
            b.take_hit_from(i32::MAX / 200, V2::ZERO);
            b.hp = 0;
            b.mark_dead();
            assert!(!picked_up(&b, None).alive(), "{}", d.key);
            // And back after one.
            assert!(b.rest(), "{}", d.key);
            assert!(picked_up(&b, None).rest_pending(), "{}", d.key);
        }
    }

    #[test]
    fn the_rare_one_standing_in_is_in_the_snapshot() {
        let r = rare(3);
        let mut b = EnemyBrain::new(r, V2::ZERO, 10);
        b.take_hit(10);
        let n = picked_up(&b, Some(r));
        assert_eq!(
            (n.def.id, n.hp),
            (r.id, n.base_max_hp()),
            "there again, and calm"
        );
        // A rest marks it while it lies there, with the kind it will come back as.
        let grub = catalog().by_name("shellgrub").unwrap();
        let mut back = EnemyBrain::new(grub, V2::ZERO, 10);
        back.mark_dead();
        assert!(back.rest());
        let n = picked_up(&back, Some(grub));
        assert!(n.rest_pending() && n.def.id == grub.id);
    }
}
