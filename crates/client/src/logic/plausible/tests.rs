use std::collections::BTreeMap;

use coop_protocol::Rarity;
use coop_protocol::market::MAX_PRICE;

use super::*;
use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::crafting::{self, CraftOpts, Crafted, Target};
use crate::logic::custody::pack;
use crate::logic::dev::content;
use crate::logic::items::{Affix, DefId, ItemDef, RED_TONIC, item_def, roll_affix_excluding};
use crate::logic::kit::drops::{KitSource, roll_kit_drops};
use crate::logic::loot::{self, Drop, KillCtx, Rng};
use crate::logic::skills::skills;

/// Counts what was looked at; panics at the first thing refused.
#[derive(Default)]
struct Seen(BTreeMap<&'static str, u32>, usize);

impl Seen {
    fn ok(&mut self, road: &'static str, it: &Item) {
        let json = pack(it).unwrap();
        assert_eq!(read(&json).as_ref(), Some(it), "{road}: {json}");
        self.1 = self.1.max(json.len());
        *self.0.entry(road).or_default() += 1;
    }

    fn drops(&mut self, road: &'static str, drops: Vec<Drop>) {
        for d in drops {
            if let Drop::Item(it) = d {
                self.ok(road, &it);
            }
        }
    }
}

fn defs() -> Vec<&'static ItemDef> {
    (0..=u16::MAX).filter_map(item_def).collect()
}

/// As good as a character gets.
fn master() -> Character {
    let mut c = Character::new("Master");
    let cat = skills();
    for s in &cat.skills {
        c.add_skill_xp(&s.id, cat.xp_for_level(cat.max_level));
    }
    for s in &cat.skills {
        c.skills.auto_spend(&s.id);
    }
    c
}

/// A bag with everything `cost` asks for, and nothing else.
fn stocked(c: &mut Character, cost: &crate::logic::balance::Cost) {
    c.bag = Default::default();
    c.coins = u32::MAX;
    for (d, n) in &cost.items {
        c.bag.add(Item::new(*d, *n)).unwrap();
    }
}

#[test]
fn whatever_the_game_makes_is_taken() {
    let mut seen = Seen::default();
    let mut rng = Rng::new(77);

    // Every item there is, plain (quest rewards, salvage, bounties, harvests, notes, gifts).
    let defs = defs();
    assert!(defs.len() > 250, "{}", defs.len());
    // (But a chart without a picture: those are in `charts/tests.rs`.)
    for d in defs.iter().filter(|d| d.id != crate::logic::charts::CHART) {
        for n in 1..=d.max_stack {
            seen.ok("plain", &Item::new(d.id, n));
        }
    }

    // Kills, elites, chests, finds and kit drops, at every level foes and players have.
    let kinds = &crate::logic::enemy_ai::catalog().kinds;
    for level in 1..=68 {
        for player in [1, 20, 50] {
            for k in kinds {
                for elite in [false, true] {
                    let ctx = KillCtx {
                        kind: Some(&k.key),
                        biome: Some("crystal"),
                        zone_level: level,
                        elite,
                    };
                    let mut v = loot::roll_kill_in(&mut rng, level, player, &ctx);
                    loot::find_bonus(&mut rng, &mut v, &master_bonuses(), &ctx, level);
                    seen.drops("kill", v);
                }
            }
            // Mini-bosses and rare foes: the first win and what comes after.
            for k in &crate::logic::enemy_ai::catalog().kinds {
                use crate::logic::{account::Account, minis};
                let ctx = KillCtx {
                    kind: Some(&k.key),
                    biome: Some("crystal"),
                    zone_level: level,
                    elite: false,
                };
                if k.is_mini() {
                    let (mut c, mut a) = (Character::new("Ann"), Account::default());
                    let won = minis::mini_win(&mut c, &mut a, &k.key, level, &mut rng);
                    seen.drops("mini-boss, first", won.drops);
                    if let Some(it) = won.keep {
                        seen.ok("mini-boss, its own", &it);
                    }
                    let v = minis::repeat_loot(&mut rng, k, level, 50, &ctx);
                    seen.drops("mini-boss, again", v);
                } else if k.is_rare() {
                    let mut a = Account::default();
                    let won = minis::rare_win(&mut a, &k.key, "crystal", level, &mut rng);
                    seen.drops("rare foe", won.drops);
                }
            }
            for _ in 0..20 {
                let mut v = loot::roll_chest(&mut rng, level);
                loot::chest_bonus(&mut rng, &mut v, &master_bonuses(), level);
                seen.drops("chest", v);
                let boss = loot::roll_equipment(&mut rng, level, Rarity::Epic, 40);
                seen.ok("first victory", &boss);
                for src in [KitSource::Elite, KitSource::Boss, KitSource::Chest] {
                    for it in roll_kit_drops(&mut rng, level, src) {
                        seen.ok("kit", &it);
                    }
                }
            }
        }
    }

    // The merchant's rotating gear.
    for day in 0..200 {
        for level in [1, 10, 30, 50] {
            for it in crate::logic::shop::gear_stock("w", day, level) {
                seen.ok("shop", &it);
            }
        }
    }

    // The forge and the other benches: every recipe, plain and fine; then upgraded and rerolled
    // as far as it goes.
    let mut c = master();
    let mut acct = Account::default();
    acct.compendium
        .recipes
        .extend(crafting::recipes().iter().map(|r| r.id.clone()));
    for r in crafting::recipes() {
        for i in 0..40 {
            let cost = crafting::craft_cost(&c, r);
            stocked(&mut c, &cost);
            let opts = CraftOpts {
                fine: i % 2 == 0,
                // (Benches give one more of things that stack, never of gear.)
                extra: if r.out.item.is_some() { i % 3 } else { 0 },
            };
            let Ok(Crafted::Item(made)) = crafting::craft_ex(&mut c, &mut acct, r, &mut rng, opts)
            else {
                break;
            };
            // (As it lies in the bag: an extra one may have begun a new stack.)
            for (_, it) in c.bag.iter() {
                seen.ok("crafted", it);
            }
            if made.def().unwrap().equip_slot().is_some() {
                forge_on(&mut seen, &mut c, &mut rng, made);
            }
        }
    }

    // The console: everything, at every level and rarity it takes.
    for d in defs.iter().filter(|d| d.id != crate::logic::charts::CHART) {
        for level in [1, 50, content::MAX_ITEM_LEVEL] {
            for r in content::RARITIES {
                let mut it = content::make(d.id, content::rarity(r), level, &mut rng);
                seen.ok("console", &it);
                it.count = d.max_stack;
                seen.ok("console", &it);
            }
        }
    }

    // The very best of the best of them, upgraded.
    for d in defs.iter().filter(|d| d.equip_slot().is_some()) {
        let mut it = content::make(
            d.id,
            Some(Rarity::Legendary),
            content::MAX_ITEM_LEVEL,
            &mut rng,
        );
        it.affixes = crate::logic::items::roll_affixes(it.rarity, it.ilvl, |n| n - 1);
        it.upgrades = balance().upgrade.max;
        it.ilvl += u16::from(it.upgrades);
        seen.ok("best", &it);
    }

    // Saves of older builds, and the ready-made characters.
    for t in crate::logic::dev::test_saves::TESTS {
        let (c, _) = crate::logic::dev::test_saves::build(t).unwrap();
        carried(&mut seen, &c);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/saves");
    for e in std::fs::read_dir(dir).unwrap() {
        let file = e.unwrap().path().join("character.json");
        if let Ok(json) = std::fs::read_to_string(&file) {
            carried(&mut seen, &Character::from_json(&json).unwrap());
        }
    }

    println!("{:?}, longest {} bytes", seen.0, seen.1);
    let all: u32 = seen.0.values().sum();
    assert!(all > 50_000, "{all}");
    for road in ["kill", "chest", "kit", "shop", "crafted", "forged", "saved"] {
        assert!(seen.0.get(road).is_some_and(|n| *n > 5), "{road}");
    }
    // The largest is well under what travels.
    assert!(seen.1 * 3 < MAX_ITEM_BYTES, "{}", seen.1);
}

fn master_bonuses() -> crate::logic::kit::relic::Bonuses {
    crate::logic::kit::relic::Bonuses {
        material_find_pct: 100,
        gear_find_pct: 500,
        gem_find_pct: 300,
        ..Default::default()
    }
}

/// Upgrades `it` to the top, rerolling on the way.
fn forge_on(seen: &mut Seen, c: &mut Character, rng: &mut Rng, it: Item) {
    let mut it = it;
    while let Some(cost) = crafting::upgrade_cost_for(c, &it) {
        stocked(c, &cost);
        c.bag.add(it.clone()).unwrap();
        let slot = c.bag.iter().find(|(_, x)| **x == it).unwrap().0;
        crafting::upgrade(c, Target::Bag(slot)).unwrap();
        it = c.bag.get(slot).cloned().unwrap();
        seen.ok("forged", &it);
        if !it.affixes.is_empty() {
            let cost = crafting::reroll_cost_for(c, &it).unwrap();
            stocked(c, &cost);
            c.bag.add(it.clone()).unwrap();
            let slot = c.bag.iter().find(|(_, x)| **x == it).unwrap().0;
            crafting::reroll(c, Target::Bag(slot), 0, rng).unwrap();
            it = c.bag.get(slot).cloned().unwrap();
            seen.ok("forged", &it);
        }
    }
    assert_eq!(it.upgrades, balance().upgrade.max);
}

fn carried(seen: &mut Seen, c: &Character) {
    let worn = c.equipment.values().chain(&c.kit.relics);
    for it in c.bag.iter().map(|(_, it)| it).chain(worn) {
        seen.ok("saved", it);
    }
}

const BLADE: DefId = 101;

fn blade() -> Item {
    Item {
        rarity: Rarity::Rare,
        ..Item::new(BLADE, 1)
    }
}

#[test]
fn the_edges() {
    let l = *limits();
    println!("{l:?}");
    // Twice what the console makes, upgraded; more than twice what anything honest has.
    assert_eq!((l.ilvl, l.upgrades), (224, 20));
    let with = |change: &dyn Fn(&mut Item)| {
        let mut it = blade();
        change(&mut it);
        item(&it)
    };
    assert!(with(&|_| {}));
    assert!(with(&|i| i.ilvl = l.ilvl) && !with(&|i| i.ilvl = l.ilvl + 1));
    assert!(!with(&|i| i.ilvl = 0));
    assert!(with(&|i| i.upgrades = l.upgrades) && !with(&|i| i.upgrades = l.upgrades + 1));
    assert!(!with(&|i| i.count = 0) && !with(&|i| i.count = 2));
    assert!(!with(&|i| i.def = 65_000));
    for s in Stat::ALL {
        let top = l.affix[s.index()];
        let one = |value| with(&|i| i.affixes = vec![Affix { stat: s, value }]);
        assert!(one(1) && one(top) && !one(top + 1) && !one(0) && !one(i32::MIN));
        assert!(
            !with(&|i| i.affixes = vec![Affix { stat: s, value: 1 }; 2]),
            "no stat twice"
        );
        let others: Vec<Stat> = Stat::ALL.into_iter().filter(|o| *o != s).collect();
        let best = roll_affix_excluding(Rarity::Legendary, 109, &others, |n| n - 1).unwrap();
        assert!(
            best.stat == s && best.value * 2 <= top + 8,
            "{best:?} {top}"
        );
    }
    // Stacks: to the brim, and nothing on them that belongs on gear.
    let max = item_def(RED_TONIC).unwrap().max_stack;
    assert!(item(&Item::new(RED_TONIC, max)) && !item(&Item::new(RED_TONIC, max + 1)));
    let mut odd = Item::new(RED_TONIC, 1);
    odd.upgrades = 1;
    assert!(!item(&odd));
    odd.upgrades = 0;
    odd.affixes = vec![Affix {
        stat: Stat::Attack,
        value: 1,
    }];
    assert!(!item(&odd));
}

#[test]
fn parcels_are_taken_whole_or_not_at_all() {
    let good = pack(&blade()).unwrap();
    let parcel = |items: &[&str], coins| Goods {
        items: items.iter().map(|s| (*s).to_owned()).collect(),
        coins,
    };
    assert_eq!(goods(&parcel(&[], 0)), Some(vec![]));
    assert_eq!(goods(&parcel(&[&good], MAX_COINS)), Some(vec![blade()]));
    assert_eq!(goods(&parcel(&[&good], MAX_COINS + 1)), None);
    for bad in ["", "{", r#"{"def":65000}"#, r#"{"def":901,"count":0}"#] {
        assert_eq!(goods(&parcel(&[&good, bad], 0)), None, "{bad}");
    }
    let many = vec![good.as_str(); coop_protocol::store::MAX_GOODS_ITEMS + 1];
    assert_eq!(goods(&parcel(&many[1..], 0)).map(|v| v.len()), Some(16));
    assert_eq!(goods(&parcel(&many, 0)), None);
    // Padded beyond what travels, though it says nothing wrong.
    let padded = format!("{good}{}", " ".repeat(MAX_ITEM_BYTES));
    assert_eq!(read(&padded), None);
    // A seller whose whole stall went at the highest price, sixteen times over.
    let stall = MAX_PRICE * coop_protocol::market::MAX_LISTINGS_EACH as u32;
    assert!(stall * 16 < MAX_COINS);
}
