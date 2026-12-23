//! Tests of the market rules. (That no sale loses or doubles anything: `custody/tests.rs`.)

use super::*;
use crate::logic::items::{COPPER_ORE, HEARTY_DRAUGHT, IRON_ORE};

fn good(id: u64, item: Item, price: u32) -> Good {
    Good {
        id,
        price,
        item,
        seller: PublicId(1),
        seller_name: "Ann".into(),
        at: 0,
        until: 0,
    }
}

fn gear(def: DefId, ilvl: u16, rarity: Rarity) -> Item {
    Item {
        ilvl,
        rarity,
        ..Item::new(def, 1)
    }
}

fn person(coins: u32, items: &[Item]) -> Character {
    let mut c = Character::new("Wanderer");
    c.bag = Default::default();
    c.coins = coins;
    for it in items {
        c.bag.add(it.clone()).unwrap();
    }
    c
}

#[test]
fn what_a_quest_needs_stays_in_the_bag() {
    use crate::logic::quests::{quests, state::QuestProgress};
    let (id, step, item, count) = quests()
        .quests
        .iter()
        .flat_map(|(id, q)| q.steps.iter().enumerate().map(move |(n, s)| (id, n, s)))
        .find_map(|(id, n, s)| {
            s.objectives.iter().find_map(|o| match o.kind {
                ObjKind::Collect { item } | ObjKind::Deliver { item, .. } => {
                    Some((id.clone(), n, item, o.count))
                }
                _ => None,
            })
        })
        .expect("a quest asks for items");
    let mut a = person(0, &[Item::new(item, count as u16 + 2)]);
    assert!(can_part(&a, 0, count as u16).is_ok());
    let p = QuestProgress {
        step,
        ..Default::default()
    };
    a.quests.active.insert(id, p);
    assert!(can_part(&a, 0, 2).is_ok(), "the ones to spare");
    assert!(matches!(
        can_part(&a, 0, 3),
        Err(MarketError::Quest(_, n)) if n == count
    ));
}

#[test]
fn suggested_prices_suit_both_sides() {
    let c = person(0, &[]);
    let level = 20;
    for it in [
        gear(101, level, Rarity::Common),
        gear(203, level, Rarity::Epic),
        Item::new(IRON_ORE, 20),
        Item::new(HEARTY_DRAUGHT, 3),
        Item::new(701, 1),
    ] {
        let p = suggested(&c, &it);
        let sells = crate::logic::shop::sell_price_for(&c, &it);
        let buys = balance().buy_price(&Item::new(it.def, 1), level) * u32::from(it.count);
        let buys = if it.count > 1 {
            buys
        } else {
            balance().buy_price(&it, level)
        };
        let (lo, hi) = bounds(&it);
        assert!(p > sells, "{}: {p} against {sells} from Pell", it.label());
        assert!(p < buys, "{}: {p} against {buys} at Pell's", it.label());
        assert!(lo < p && p < hi);
        let s = price_steps(&it);
        assert!(s[0] < s[1] && s[1] < s[2]);
    }
}

#[test]
fn filters_offer_what_is_there_and_nothing_else() {
    let goods = [
        good(1, gear(101, 3, Rarity::Common), 50),
        good(2, gear(131, 14, Rarity::Rare), 20),
        good(3, gear(203, 27, Rarity::Epic), 90),
        good(4, Item::new(IRON_ORE, 5), 20),
    ];
    let items: Vec<&Item> = goods.iter().map(|g| &g.item).collect();
    let ids = |f: &Filter| {
        f.view(goods.iter(), 10)
            .iter()
            .map(|g| g.id)
            .collect::<Vec<_>>()
    };
    let mut f = Filter::default();
    assert_eq!(ids(&f), [2, 4, 1, 3], "cheapest first");
    assert!(!f.narrows());
    let mut kinds = Vec::new();
    loop {
        f.cycle(Ask::Kind, &items, false);
        let Some(k) = f.kind else { break };
        kinds.push(k);
        assert!(!ids(&f).is_empty(), "{k:?} is on offer");
    }
    assert_eq!(kinds, [Kind::Weapon, Kind::Head, Kind::Material]);
    // A class picks its kind; every class there is can be asked for.
    f.cycle(Ask::Class, &items, false);
    assert_eq!(f.class, Some(WeaponClass::ShortBlade));
    assert_eq!((f.kind, ids(&f)), (Some(Kind::Weapon), vec![1]));
    f.cycle(Ask::Class, &items, false);
    assert_eq!((f.class, ids(&f)), (Some(WeaponClass::Bow), vec![2]));
    f.cycle(Ask::Kind, &items, false);
    assert_eq!((f.kind, f.class), (Some(Kind::Head), None));
    f = Filter::default();
    f.cycle(Ask::Rarity, &items, false);
    assert_eq!((f.rarity, ids(&f)), (Some(Rarity::Rare), vec![2, 3]));
    f.cycle(Ask::Rarity, &items, true);
    assert_eq!(f, Filter::default());
    let mut levels = Vec::new();
    loop {
        f.cycle(Ask::Level, &items, false);
        if f.level == Level::Any {
            break;
        }
        levels.push((f.label(Ask::Level), ids(&f)));
    }
    assert_eq!(levels[0].0, "I can use");
    assert_eq!(levels[1], ("Lv 1-10".to_owned(), vec![1]));
    assert_eq!(levels[2], ("Lv 11-20".to_owned(), vec![2]));
    assert_eq!(levels[3], ("Lv 21-30".to_owned(), vec![3]));
    f.cycle(Ask::Sort, &items, false);
    assert_eq!(ids(&f), [3, 1, 2, 4]);
    // An answer stays when the last such thing is sold (and can be left).
    f = Filter {
        kind: Some(Kind::Relic),
        ..Filter::default()
    };
    assert!(ids(&f).is_empty() && f.narrows());
    f.cycle(Ask::Kind, &items, false);
    assert_ne!(f.kind, Some(Kind::Relic));
}

#[test]
fn every_weapon_class_can_be_asked_for() {
    for class in WeaponClass::ALL {
        let d = crate::logic::items::ITEM_DB
            .iter()
            .find(|d| d.weapon_class() == Some(class))
            .unwrap();
        let it = Item::new(d.id, 1);
        let mut f = Filter::default();
        f.cycle(Ask::Class, &[&it], false);
        assert_eq!(f.class, Some(class));
        assert!(f.shows(&it, 60) && f.label(Ask::Class) == class.name());
    }
}

#[test]
fn times_read_like_a_person_says_them() {
    let h = 3600;
    for (s, want) in [
        (5, "just now"),
        (130, "2 min ago"),
        (3 * h, "3 h ago"),
        (30 * h, "yesterday"),
        (80 * h, "3 days ago"),
    ] {
        assert_eq!(ago(10_000_000, 10_000_000 + s), want);
    }
    assert_eq!(ago(20, 10), "just now", "clocks that disagree");
}

#[test]
fn a_part_of_a_stack_is_counted_out_and_the_limits_hold() {
    let mut a = person(0, &[Item::new(COPPER_ORE, 30)]);
    let (slot, part) = count_out(&mut a, 0, 12).unwrap();
    assert_eq!((slot, part.count, a.bag.get(0).unwrap().count), (1, 12, 18));
    assert_eq!(a.bag.get(1), Some(&part));
    assert_eq!(count_out(&mut a, 1, 99).unwrap(), (1, part.clone()));
    while a.bag.used() < a.bag.len() {
        a.bag.add(Item::new(112, 1)).unwrap();
    }
    let full = a.clone();
    assert_eq!(count_out(&mut a, 0, 5), Err(MarketError::NoSlot));
    assert_eq!(a, full);
    assert!(count_out(&mut a, 0, 18).is_ok(), "all of it needs no room");
    let (lo, hi) = bounds(&part);
    assert!(check_price(&part, lo).is_ok() && check_price(&part, hi).is_ok());
    for p in [lo - 1, hi + 1] {
        assert_eq!(check_price(&part, p), Err(MarketError::Price(lo, hi)));
    }
    assert!(can_list(&a, 0, 1, MAX_LISTINGS_EACH - 1).is_ok());
    assert_eq!(
        can_list(&a, 0, 1, MAX_LISTINGS_EACH),
        Err(MarketError::StallFull(MAX_LISTINGS_EACH))
    );
    assert_eq!(can_list(&a, 99, 1, 0), Err(MarketError::NoItem));
}

#[test]
fn a_full_bag_counts_what_is_on_its_way() {
    let mut b = person(1000, &[]);
    while b.bag.used() < b.bag.len() - 1 {
        b.bag.add(Item::new(112, 1)).unwrap();
    }
    let g = good(1, gear(204, 6, Rarity::Rare), 30);
    assert_eq!(can_buy(&b, &g, &[]), Ok(()));
    let coming = [gear(205, 6, Rarity::Rare)];
    assert_eq!(can_buy(&b, &g, &coming), Err(MarketError::BagFull));
    b.coins = 3;
    assert_eq!(can_buy(&b, &g, &[]), Err(MarketError::NotEnoughCoins(30)));
}

#[test]
fn listings_that_make_no_sense_are_not_shown() {
    let l = |item: String| MarketListing {
        id: 1,
        item,
        price: 5,
        ..Default::default()
    };
    let j = |it: &Item| serde_json::to_string(it).unwrap();
    assert!(Good::of(&l(j(&Item::new(IRON_ORE, 5)))).is_some());
    let many = Item {
        count: 5,
        ..Item::new(101, 1)
    };
    for bad in ["not an item".into(), j(&Item::new(60000, 1)), j(&many)] {
        assert_eq!(Good::of(&l(bad)), None);
    }
}

#[test]
fn what_arrives_unlocks_its_look() {
    let mut b = person(0, &[]);
    let hat = gear(204, 6, Rarity::Common);
    received(&mut b, std::slice::from_ref(&hat), true);
    assert!(b.owned_looks.contains(&hat.def().unwrap().visual.unwrap()));
    assert!(super::super::shop::bought_here(&b, &hat));
}

#[test]
fn coins_move_in_steps_that_suit_the_purse() {
    for (purse, last) in [(50, 100), (5000, 1000), (90_000, 10_000)] {
        let s = coin_steps(purse);
        assert!(s[0] < s[1] && s[1] < s[2] && s[2] == last);
    }
}

/// Wick gives training weapons away: nobody is told that one is worth a price.
#[test]
fn a_training_weapon_is_not_passed_off_as_worth_something() {
    let c = person(0, &[]);
    for d in crate::logic::items::ITEM_DB
        .iter()
        .filter(|d| d.is_starter())
    {
        let it = Item::new(d.id, 1);
        assert_eq!(worth(&it), 1, "{}", d.name);
        assert!(suggested(&c, &it) <= 3, "{}", d.name);
    }
}

#[test]
fn what_nobody_would_take_is_neither_sold_nor_shown() {
    let mut odd = gear(101, 6, Rarity::Rare);
    odd.ilvl = u16::MAX;
    let c = person(0, &[odd.clone(), gear(101, 6, Rarity::Rare)]);
    assert_eq!(can_part(&c, 0, 1), Err(MarketError::Strange));
    assert!(can_part(&c, 1, 1).is_ok());
    let listing = |it: &Item| MarketListing {
        item: serde_json::to_string(it).unwrap(),
        price: 5,
        ..Default::default()
    };
    assert!(Good::of(&listing(&odd)).is_none());
    assert!(Good::of(&listing(c.bag.get(1).unwrap())).is_some());
}
