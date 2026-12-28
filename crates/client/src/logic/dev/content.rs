//! What the game's data offers to the commands: names for items, skills, quests... and giving
//! items. New content appears by itself; nothing here lists any.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use coop_protocol::Rarity;

use super::names::{Named, Names};
use super::registry::Domain;
use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::cosmetic_catalog::{self as cos, Extra, SourceKind};
use crate::logic::items::{
    DefId, ITEM_DB, Item, ItemDef, ItemKind, PotionEffect, equip_slot_name, item_def, roll_affixes,
};
use crate::logic::loot::Rng;
use crate::logic::prof::data::ConsumableKind;
use crate::logic::prof::prof;
use crate::logic::skills::skills;
use crate::logic::{cosmetics, crafting, hints, kit, lodging, quests};

/// `Tinker's Goggles` -> `tinkers_goggles`.
pub fn snake(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().filter(|c| *c != '\'') {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.is_empty() && !s.ends_with('_') {
            s.push('_');
        }
    }
    s.trim_end_matches('_').to_owned()
}

/// What `give` can hand out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Item(DefId),
    /// A lodging furnishing (its save key).
    Furnishing(&'static str),
}

struct Things {
    names: Vec<Named>,
    by_id: BTreeMap<String, Thing>,
}

fn item_group(d: &ItemDef) -> String {
    match d.kind {
        ItemKind::Equip { slot, .. } => equip_slot_name(slot).to_owned(),
        ItemKind::Relic(_) => "Relics".into(),
        ItemKind::Lorestone(_) => "Lorestones".into(),
        ItemKind::Unlock(_) => "Movement unlocks".into(),
        ItemKind::Material => "Materials".into(),
        ItemKind::Potion(_) => match prof().consumable(d.id).map(|c| c.kind) {
            Some(ConsumableKind::Meal | ConsumableKind::Feast) => "Meals",
            Some(ConsumableKind::Coating) => "Coatings",
            Some(ConsumableKind::Bomb) => "Bombs",
            Some(ConsumableKind::Note) => "Recipe notes",
            Some(ConsumableKind::Tonic) | None => "Tonics",
        }
        .into(),
    }
}

/// Every item and furnishing with a readable id. Items only have numbers in saves: the id is
/// the name; a name used twice gets the number too (from the second one on, so adding an item
/// never changes an older id).
fn things() -> &'static Things {
    static T: OnceLock<Things> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Things {
            names: Vec::new(),
            by_id: BTreeMap::new(),
        };
        let mut add = |name: &str, group: String, extra: String, thing: Thing| {
            let mut id = snake(name);
            if id.is_empty() || t.by_id.contains_key(&id) {
                id = format!("{id}_{extra}").trim_start_matches('_').to_owned();
            }
            t.by_id.insert(id.clone(), thing);
            t.names.push(Named::new(id, name).grouped(group));
        };
        let mut defs: Vec<&'static ItemDef> = ITEM_DB
            .iter()
            .chain(kit::kit_item_defs())
            .chain(prof().defs())
            .chain(crate::logic::mini_gear::MINI_GEAR.iter().map(|g| &g.def))
            .chain(crate::logic::named::pieces().iter().map(|p| &p.def))
            .collect();
        defs.sort_by_key(|d| (d.category(), item_group(d), d.id));
        // (Ids are given in number order, the list is shown by group.)
        let mut by_num = defs.clone();
        by_num.sort_by_key(|d| d.id);
        for d in by_num {
            add(d.name, item_group(d), d.id.to_string(), Thing::Item(d.id));
        }
        for f in lodging::catalog::catalog().all() {
            add(
                &f.name,
                "Furnishings".into(),
                format!("furnishing_{}", f.id),
                Thing::Furnishing(&f.key),
            );
        }
        let rank: BTreeMap<DefId, usize> =
            defs.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
        let by_id = &t.by_id;
        t.names.sort_by_key(|n| match by_id[&n.id] {
            Thing::Item(d) => rank[&d],
            Thing::Furnishing(_) => usize::MAX,
        });
        t
    })
}

pub fn thing(id: &str) -> Option<Thing> {
    things().by_id.get(id).copied()
}

/// The readable id of an item number.
pub fn item_id(def: DefId) -> Option<&'static str> {
    let t = things();
    t.by_id
        .iter()
        .find(|(_, v)| **v == Thing::Item(def))
        .map(|(k, _)| k.as_str())
}

/// A furnishing's save key by its readable id.
pub fn furnishing(id: &str) -> Option<&'static str> {
    match thing(id) {
        Some(Thing::Furnishing(k)) => Some(k),
        _ => None,
    }
}

pub fn is_gear(id: &str) -> bool {
    matches!(thing(id), Some(Thing::Item(d))
        if item_def(d).is_some_and(|d| d.equip_slot().is_some()))
}

/// Skills trained by gathering or making things (the ones `prof` sets).
pub fn professions() -> BTreeSet<&'static str> {
    prof()
        .nodes
        .iter()
        .map(|n| n.skill.as_str())
        .chain(crafting::recipes().iter().map(|r| r.skill.as_str()))
        .filter(|s| skills().skill(s).is_some())
        .collect()
}

/// Extras (patterns, companions...) that aren't free.
const EXTRAS: [(Extra, &str); 5] = [
    (Extra::Pattern, "Patterns"),
    (Extra::Companion, "Companions"),
    (Extra::Badge, "Badges"),
    (Extra::Plate, "Nameplates"),
    (Extra::Stance, "Stances"),
];

/// Every cosmetic that has to be unlocked: its unlock key, its name, its kind.
fn cosmetic_names() -> Vec<Named> {
    let cat = cos::catalog();
    let mut v: Vec<Named> = Vec::new();
    for it in cat
        .items
        .iter()
        .filter(|i| i.source.kind != SourceKind::Free)
    {
        let slot = it.slot.map_or("", |s| s.as_str());
        v.push(Named::new(cos::key_item(&it.id), &it.name).grouped(format!("Looks: {slot}")));
    }
    v.sort_by(|a, b| a.group.cmp(&b.group));
    for (kind, group) in EXTRAS {
        for e in cat.extras(kind) {
            if e.source.kind != SourceKind::Free {
                v.push(Named::new(cos::key_extra(kind, &e.id), &e.name).grouped(group));
            }
        }
    }
    for d in cosmetics::DYE_CATALOG {
        if d.source != cosmetics::DyeSource::Free {
            v.push(Named::new(format!("dye/{}", d.id), d.name).grouped("Dyes"));
        }
    }
    v
}

/// Unlocks one cosmetic by its key. False: it was already.
pub fn unlock_cosmetic(acct: &mut Account, key: &str) -> bool {
    if let Some(d) = key.strip_prefix("dye/") {
        return cosmetics::dye(d).is_some() && acct.dyes.insert(d.to_owned());
    }
    if let Some(it) = key
        .strip_prefix("item/")
        .and_then(|id| cos::catalog().item_by_id(id))
        && it.source.kind == SourceKind::Gear
        && let Some(slot) = it.slot
    {
        return acct.looks.insert((slot, it.variant));
    }
    cos::key_is_valid(key) && acct.cosmetics.insert(key.to_owned())
}

/// Unlocks every cosmetic; how many were new.
pub fn unlock_cosmetics(acct: &mut Account) -> usize {
    cosmetic_names()
        .iter()
        .filter(|n| unlock_cosmetic(acct, &n.id))
        .count()
}

pub fn unlock_titles(acct: &mut Account) -> usize {
    crate::logic::compendium::TITLES
        .iter()
        .filter(|(id, _)| acct.titles.insert((*id).to_owned()))
        .count()
}

pub fn unlock_recipes(acct: &mut Account) -> usize {
    crafting::recipes()
        .iter()
        .filter(|r| r.discover != crafting::Discover::Known)
        .filter(|r| crate::logic::prof::craft::learn(acct, &r.id))
        .count()
}

/// Every item, look, enemy kind and zone seen (each kind counts as one kill).
pub fn unlock_compendium(acct: &mut Account, zones: impl Iterator<Item = String>) -> usize {
    let c = &mut acct.compendium;
    let mut n = 0;
    for t in things().by_id.values() {
        if let Thing::Item(d) = t {
            n += usize::from(c.see_item(*d));
        }
    }
    for (slot, v) in cosmetics::all_looks() {
        n += usize::from(c.see_look(slot, v));
    }
    for k in &crate::logic::enemy_ai::catalog().kinds {
        if c.kills_of(&k.key) == 0 {
            c.add_kill(&k.key);
            n += 1;
        }
    }
    for z in zones {
        n += usize::from(c.see_zone(&z));
    }
    n
}

/// Learns every ability and both movement unlocks; how many were new.
pub fn learn_all(c: &mut Character) -> usize {
    let n = kit::kit()
        .abilities
        .iter()
        .filter(|a| c.kit.learn(&a.id))
        .count();
    c.kit.moves.wall_jump = true;
    c.kit.moves.double_jump = true;
    n
}

/// Fills the lists that come from the character's side of the game's data.
pub fn fill(n: &mut Names) {
    super::companion::fill(n);
    let profs = professions();
    n.set(
        Domain::Skill,
        skills()
            .skills
            .iter()
            .map(|s| {
                let group = if s.class.is_some() {
                    "Weapon skills"
                } else if profs.contains(s.id.as_str()) {
                    "Professions"
                } else {
                    "Skills"
                };
                Named::new(&s.id, &s.name).grouped(group)
            })
            .collect(),
    );
    n.set(
        Domain::Ability,
        kit::kit()
            .abilities
            .iter()
            .map(|a| Named::new(&a.id, &a.name))
            .collect(),
    );
    n.set(
        Domain::Relic,
        kit::kit()
            .relics
            .iter()
            .map(|r| Named::new(&r.id, &r.name).grouped(format!("{:?}", r.rarity)))
            .collect(),
    );
    let t = things();
    n.set(Domain::Item, t.names.clone());
    n.set(
        Domain::Furnishing,
        t.names
            .iter()
            .filter(|n| matches!(t.by_id[&n.id], Thing::Furnishing(_)))
            .cloned()
            .collect(),
    );
    n.set(Domain::Cosmetic, cosmetic_names());
    let cat = quests::quests();
    let mut q: Vec<_> = cat.quests.values().collect();
    q.sort_by_key(|q| (q.kind, q.order, q.id.clone()));
    n.set(
        Domain::Quest,
        q.into_iter()
            .map(|q| {
                let group = if q.is_main() {
                    "Main story"
                } else {
                    "Side quests"
                };
                Named::new(&q.id, &q.name).grouped(group)
            })
            .collect(),
    );
    n.set(
        Domain::Deed,
        crate::logic::deeds::DEEDS
            .iter()
            .map(|d| Named::new(d.id, d.name).grouped(d.group.name()))
            .collect(),
    );
    n.set(
        Domain::Npc,
        cat.npcs
            .values()
            .map(|n| Named::new(&n.id, &n.name).grouped(&n.role))
            .collect(),
    );
    n.set(
        Domain::Hint,
        hints::HINTS
            .iter()
            .map(|h| Named::new(h.id, h.title).grouped(h.topic))
            .collect(),
    );
    n.set(
        Domain::TestSave,
        super::test_saves::TESTS
            .iter()
            .map(|t| Named::new(t.id, t.about))
            .collect(),
    );
}

/// Highest level the console rolls gear at.
pub const MAX_ITEM_LEVEL: u16 = 99;

pub const RARITIES: &[&str] = &["common", "uncommon", "rare", "epic", "legendary"];

pub fn rarity(word: &str) -> Option<Rarity> {
    Some(match word {
        "common" => Rarity::Common,
        "uncommon" => Rarity::Uncommon,
        "rare" => Rarity::Rare,
        "epic" => Rarity::Epic,
        "legendary" => Rarity::Legendary,
        _ => return None,
    })
}

/// One item as the game would roll it: gear at `level` with the rarity's affixes; tonics and
/// meals above common are "Fine" ones; everything else has a rarity of its own.
pub fn make(def: DefId, rarity: Option<Rarity>, level: u16, rng: &mut Rng) -> Item {
    let mut it = Item::new(def, 1);
    let Some(d) = it.def() else {
        return it;
    };
    match d.kind {
        ItemKind::Equip { .. } => {
            let named = crate::logic::named::of(def).is_some();
            let usual = if named {
                Rarity::Legendary
            } else {
                Rarity::default()
            };
            it.rarity = rarity.unwrap_or(usual);
            it.ilvl = d.made_at(level);
            let strength = match crate::logic::named::of(def) {
                Some(_) => it.rarity.min(crate::logic::named::AFFIXES),
                None => it.rarity,
            };
            it.affixes = roll_affixes(strength, it.ilvl, |n| rng.below(n));
        }
        ItemKind::Potion(e) => {
            let note = matches!(e, PotionEffect::Prof(id)
                if prof().consumable(id).is_some_and(|c| c.kind == ConsumableKind::Note));
            if rarity.is_some_and(|r| r > Rarity::Common) && !note {
                it.rarity = Rarity::Uncommon;
            }
        }
        _ => {}
    }
    it
}

/// Puts `n` of an item in the bag; how many of them.
pub fn give(
    c: &mut Character,
    def: DefId,
    n: u16,
    rarity: Option<Rarity>,
    level: u16,
    rng: &mut Rng,
) -> u16 {
    let stack = item_def(def).map_or(1, |d| d.max_stack.max(1));
    let mut left = n;
    while left > 0 {
        let mut it = make(def, rarity, level, rng);
        it.count = left.min(stack);
        let want = it.count;
        if let Err(rest) = c.add_item(it) {
            left -= want - rest.count;
            break;
        }
        left -= want;
    }
    n - left
}

/// Puts a relic on (worn ones come off, last first, until the game's rules allow it).
/// Returns what came off; `Err`: the character can't wear it at all yet.
pub fn wear_relic(c: &mut Character, id: &str) -> Result<Vec<Item>, String> {
    let def = kit::kit().relic_by_id(id).ok_or("unknown relic")?;
    let worn = c.kit.relics.clone();
    let mut off = Vec::new();
    loop {
        let can = kit::relic::can_wear(
            &c.kit.relic_nums(),
            def.num,
            c.relic_slots(),
            c.combat_level(),
        );
        match can {
            Ok(()) => {
                c.kit
                    .relics
                    .push(Item::new(kit::RELIC_ITEM_BASE + def.num, 1));
                return Ok(off);
            }
            Err(e) => match c.kit.relics.pop() {
                Some(r) => off.push(r),
                None => {
                    c.kit.relics = worn;
                    return Err(format!("can't be worn: {e:?}"));
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::inventory::BAG_SLOTS;
    use crate::logic::items::RED_TONIC;

    #[test]
    fn every_item_has_one_readable_id() {
        let t = things();
        let ids: BTreeSet<&str> = t.names.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids.len(), t.names.len(), "ids are unique");
        let n = ITEM_DB.len()
            + kit::kit_item_defs().len()
            + prof().defs().len()
            + crate::logic::mini_gear::MINI_GEAR.len()
            + crate::logic::named::pieces().len()
            + lodging::catalog::catalog().all().len();
        assert_eq!(t.names.len(), n, "nothing is missing");
        for n in &t.names {
            assert!(
                n.id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{}",
                n.id
            );
            assert!(!n.label.is_empty() && !n.group.is_empty(), "{}", n.id);
        }
        assert_eq!(snake("Tinker's Goggles"), "tinkers_goggles");
        assert_eq!(snake("Lorestone: Gyre Cut"), "lorestone_gyre_cut");
        assert_eq!(thing("red_tonic"), Some(Thing::Item(RED_TONIC)));
        assert_eq!(item_id(RED_TONIC), Some("red_tonic"));
        assert!(is_gear("riveted_helm") && !is_gear("red_tonic"));
        for f in lodging::catalog::catalog().all() {
            assert!(
                t.by_id.values().any(|x| *x == Thing::Furnishing(&f.key)),
                "{}",
                f.key
            );
        }
    }

    #[test]
    fn giving_fills_stacks_then_slots_then_stops() {
        let mut rng = Rng::new(3);
        let mut c = Character::new("G");
        // Three tonics already: 20 a stack.
        assert_eq!(give(&mut c, RED_TONIC, 30, None, 1, &mut rng), 30);
        assert_eq!(c.bag.count_of(RED_TONIC), 33);
        assert_eq!(c.bag.used(), 2);
        // More than the bag holds.
        let got = give(&mut c, RED_TONIC, 999, None, 1, &mut rng);
        assert_eq!(c.bag.count_of(RED_TONIC), (BAG_SLOTS * 20) as u32);
        assert_eq!(u32::from(got) + 33, (BAG_SLOTS * 20) as u32);
        assert_eq!(give(&mut c, 204, 1, None, 1, &mut rng), 0, "full");
        // Gear: one a slot, each rolled.
        c.bag = Default::default();
        assert_eq!(give(&mut c, 204, 40, Some(Rarity::Epic), 20, &mut rng), 32);
        let it = c.bag.get(0).unwrap();
        assert_eq!(
            (it.rarity, it.ilvl, it.affixes.len()),
            (Rarity::Epic, 20, 3)
        );
    }

    #[test]
    fn made_items_keep_the_games_rules() {
        let mut rng = Rng::new(1);
        let helm = make(210, None, 1, &mut rng);
        assert_eq!(helm.ilvl, 12, "never below what it asks for");
        assert!(helm.affixes.is_empty());
        // A relic's rarity is its own.
        let relic = kit::RELIC_ITEM_BASE + kit::kit().relics[0].num;
        assert_eq!(
            make(relic, Some(Rarity::Legendary), 9, &mut rng).rarity,
            kit::kit().relics[0].rarity
        );
        for t in things().by_id.values() {
            if let Thing::Item(d) = t {
                assert!(make(*d, Some(Rarity::Rare), 10, &mut rng).is_valid(), "{d}");
            }
        }
    }

    #[test]
    fn everything_unlocks_and_survives_a_reload() {
        let mut a = Account::default();
        assert!(unlock_cosmetics(&mut a) > 50);
        assert_eq!(unlock_cosmetics(&mut a), 0);
        assert!(unlock_titles(&mut a) > 5);
        assert!(unlock_recipes(&mut a) > 0);
        assert!(unlock_compendium(&mut a, ["hub".to_owned()].into_iter()) > 50);
        let back = Account::from_json(&a.to_json()).unwrap();
        assert_eq!(back, a, "nothing of it is dropped as invalid");
        assert!(!unlock_cosmetic(&mut a, "item/no_such"));
    }

    #[test]
    fn relics_come_off_to_make_room() {
        let mut c = Character::new("R");
        super::super::grow::set_skill(&mut c, None, skills().max_level);
        let slots = c.relic_slots();
        for r in &kit::kit().relics {
            wear_relic(&mut c, &r.id).unwrap_or_else(|e| panic!("{}: {e}", r.id));
            assert!(c.kit.relics.len() <= slots);
            assert!(c.kit.relic_nums().contains(&r.num));
        }
        assert!(wear_relic(&mut c, "nope").is_err());
    }
}
