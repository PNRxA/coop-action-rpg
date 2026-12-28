use super::*;
use crate::logic::challenges::{self, Challenge, Goal, Set, shop as shelf};
use crate::logic::custody::settle_owed;
use crate::logic::items::{CRAWLER_SHELL, RED_TONIC};
use crate::logic::loot::Rng;
use crate::logic::shop;
use coop_protocol::{EquipSlot, Rarity};

const ORE: u16 = 955;

/// Everything there is of a kind, wherever it lies.
fn items_in(a: &Account, cs: &[&Character]) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let mut add = |it: &Item| {
        let mut one = it.clone();
        one.count = 1;
        *out.entry(serde_json::to_string(&one).unwrap()).or_default() += u32::from(it.count);
    };
    items(a.stash.iter()).for_each(&mut add);
    for c in cs {
        items(c.bag.iter()).for_each(&mut add);
        c.equipment.values().for_each(&mut add);
        c.kit.relics.iter().for_each(&mut add);
        c.coop.custody.owed.iter().for_each(&mut add);
        c.minis_owed.iter().for_each(&mut add);
    }
    out
}

fn coins_in(a: &Account, cs: &[&Character]) -> u64 {
    u64::from(a.stash_coins) + cs.iter().map(|c| u64::from(c.coins)).sum::<u64>()
}

type Side = (BTreeMap<String, u32>, u64, BTreeSet<String>);

/// Both sides, without the order of the slots.
fn sides(a: &Account, c: &Character) -> (Side, Side) {
    let mut known = unlocks(a);
    known.extend(a.looks.iter().map(|l| format!("{l:?}")));
    known.insert(format!("{} glints", a.challenges.glints));
    let own = [format!("{:?} {:?}", c.lodging.owned, c.challenges)];
    let nobody = Account::default();
    (
        (items_in(a, &[]), coins_in(a, &[]), known),
        (items_in(&nobody, &[c]), coins_in(&nobody, &[c]), own.into()),
    )
}

fn saved(a: &Account, c: &Character) -> (Account, Character) {
    (
        Account::from_json(&a.to_json()).unwrap(),
        Character::from_json(&c.to_json()).unwrap(),
    )
}

/// A set whose three challenges are finished and not paid yet.
fn finished(weekly: bool) -> Set {
    let goal = Goal::Elites {
        count: if weekly { 9 } else { 5 },
    };
    let list = (0..3).map(|i| Challenge {
        progress: goal.count(),
        ..Challenge::new(i, goal.clone(), (ORE, 2))
    });
    Set {
        when: if weekly { 2973 } else { 20_812 },
        list: list.collect(),
    }
}

/// Pays the first challenge that is owed.
fn paid(c: &mut Character, a: &mut Account, weekly: bool) {
    let owed = challenges::unpaid(&c.challenges);
    let d = owed.iter().find(|d| d.weekly == weekly).unwrap();
    challenges::pay(a, c, d).unwrap();
}

/// Buys the first piece of a kind that the shelf still has.
fn bought(c: &mut Character, a: &mut Account, what: &str) {
    let all = shelf::all();
    let mut of = all.iter().filter(|p| p.what.name() == what);
    let p = of.find(|p| !shelf::owned(a, c, p)).unwrap();
    assert!(shelf::buy(a, c, &p.key, 7).unwrap() > 0);
    assert!(shelf::owned(a, c, p));
}

/// An account that has its id and a character with some of everything.
fn start() -> (Account, Character) {
    let mut a = Account::default();
    let mut c = Character::new("Ada");
    for (d, n) in [(CRAWLER_SHELL, 30), (ORE, 12)] {
        c.add_item(Item::new(d, n)).unwrap();
        a.stash.add(Item::new(d, 7)).unwrap();
    }
    let mut blade = Item::new(102, 1);
    (blade.rarity, blade.ilvl, blade.upgrades) = (Rarity::Rare, 9, 2);
    c.add_item(blade).unwrap();
    (c.coins, a.stash_coins) = (5000, 700);
    a.challenges.glints = 900;
    c.challenges.daily = vec![finished(false)];
    c.challenges.weekly = vec![finished(true)];
    let r = settle(&mut a, false, &mut [&mut c]);
    assert!(r.new_id && r.account && r.loud.is_empty() && r.chars.is_empty());
    assert!(begin(&mut a, &mut c) && !begin(&mut a, &mut c));
    saved(&a, &c)
}

type Do = fn(&mut Character, &mut Account);

fn slot(it: impl Iterator<Item = (usize, u16)>, def: u16) -> usize {
    it.filter(|(_, d)| *d == def)
        .map(|(i, _)| i)
        .next()
        .unwrap()
}

fn in_bag(c: &Character, def: u16) -> usize {
    slot(c.bag.iter().map(|(i, it)| (i, it.def)), def)
}

fn in_stash(a: &Account, def: u16) -> usize {
    slot(a.stash.iter().map(|(i, it)| (i, it.def)), def)
}

fn moves() -> Vec<(&'static str, Do)> {
    vec![
        ("part in", |c, a| {
            a.deposit_some(c, in_bag(c, CRAWLER_SHELL), 4).unwrap()
        }),
        ("part out", |c, a| {
            a.withdraw_some(c, in_stash(a, CRAWLER_SHELL), 3).unwrap()
        }),
        ("known", |c, a| assert!(a.deposit_known(c) > 10)),
        ("stack out", |c, a| {
            a.withdraw(c, in_stash(a, CRAWLER_SHELL)).unwrap()
        }),
        ("stack in", |c, a| {
            a.deposit(c, in_bag(c, CRAWLER_SHELL)).unwrap()
        }),
        ("gear in", |c, a| a.deposit(c, in_bag(c, 102)).unwrap()),
        ("gear out", |c, a| a.withdraw(c, in_stash(a, 102)).unwrap()),
        ("coins in", |c, a| assert_eq!(a.deposit_coins(c, 100), 100)),
        ("coins out", |c, a| {
            assert_eq!(a.withdraw_coins(c, 250), 250)
        }),
        ("dye", |c, a| {
            shop::buy_dye(c, a, "crimson").unwrap();
        }),
        ("look", |c, a| {
            let (s, v) = *crate::logic::cosmetics::all_looks()
                .iter()
                .find(|(s, v)| !c.owns_look(*s, *v))
                .unwrap();
            shop::buy_look(c, a, s, v).unwrap();
        }),
        ("milestone", |c, a| {
            for z in ["hub", "rootwound", "mossgate_walk"] {
                a.compendium.see_zone(z);
            }
            a.compendium.add_kill("shellgrub");
            let (got, coins) = a.claim_milestones();
            assert!(coins > 0 && !got.is_empty());
            c.coins += coins;
        }),
        ("daily", |c, a| paid(c, a, false)),
        ("weekly", |c, a| paid(c, a, true)),
        ("glint dye", |c, a| bought(c, a, "dye")),
        ("glint title", |c, a| bought(c, a, "title")),
        ("glint look", |c, a| bought(c, a, "look")),
        ("glint badge", |c, a| bought(c, a, "badge")),
        ("glint title style", |c, a| bought(c, a, "title style")),
        ("glint furnishing", |c, a| bought(c, a, "furnishing")),
        ("recipe", |_, a| {
            assert!(crate::logic::prof::craft::learn(a, "cook_bellcap_pie"));
        }),
        ("companion", |_, a| {
            assert!(crate::logic::companion::bond::grant(a, "wickling"));
        }),
    ]
}

/// Whatever version of either file is left, the two come to where the newer one is: the state
/// before or after each move, on both sides.
#[test]
fn any_two_versions_come_together_at_the_newer_one() {
    let (mut a, mut c) = start();
    let mut was = vec![(a.clone(), c.clone())];
    for (name, f) in moves() {
        let at = a.ledger.at;
        both(&mut a, &mut c, f);
        assert_eq!(a.ledger.at, at + 1, "{name}: one move");
        assert_eq!(a.ledger.moves.last(), c.ledger.moves.last(), "{name}");
        was.push(saved(&a, &c));
    }
    for (i, (a, _)) in was.iter().enumerate() {
        for (j, (_, c)) in was.iter().enumerate() {
            let (mut a, mut c) = (a.clone(), c.clone());
            let r = settle(&mut a, true, &mut [&mut c]);
            let (wa, wc) = &was[i.max(j)];
            assert_eq!(
                sides(&a, &c),
                sides(wa, wc),
                "account {i}, character {j}: {r:?}"
            );
            assert!(r.loud.is_empty(), "{i} {j}: {:?}", r.loud);
            assert_eq!((r.account, r.chars.len()), (i < j, usize::from(j < i)));
            // Again: nothing to do. Killed between its two saves: the same.
            for (left, ca) in [
                ("both", (&a, &c)),
                ("account", (&a, &was[j].1)),
                ("character", (&was[i].0, &c)),
            ] {
                let (mut a2, mut c2) = saved(ca.0, ca.1);
                let r = settle(&mut a2, true, &mut [&mut c2]);
                assert_eq!((&a2, &c2), (&a, &c), "{i} {j} {left}");
                assert!(left != "both" || r == Report::default(), "{i} {j}: {r:?}");
            }
        }
    }
}

/// Doing nothing, or something of the character's alone, is no move.
#[test]
fn what_does_not_touch_the_account_is_not_logged() {
    let (mut a, mut c) = start();
    let was = c.clone();
    both(&mut a, &mut c, |c, a| {
        assert!(a.withdraw(c, 39).is_err());
        a.compendium.see_item(101);
        a.sync_character(c);
        a.compendium.add_kill("shellgrub");
    });
    assert!(a.ledger.moves.is_empty() && c.ledger == was.ledger && a.ledger.at == 0);
    both(&mut a, &mut c, |c, _| c.coins += 9);
    assert_eq!(a.ledger.at, 0);
    let new = Character::new("Bo");
    assert!(!new.to_json().contains("ledger"), "looks as before");
    assert!(!Account::default().to_json().contains("ledger"));
}

#[test]
fn logs_keep_the_last_moves_and_only_valid_items() {
    let (mut a, mut c) = start();
    for _ in 0..KEEP + 9 {
        both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    }
    assert_eq!((a.ledger.moves.len(), c.ledger.moves.len()), (KEEP, KEEP));
    assert_eq!(a.ledger.moves[0].at, 10);
    // One that rests is not forgotten while another plays.
    let mut b = Character::new("Bo");
    b.coins = 100;
    for _ in 0..KEEP + 9 {
        both(&mut a, &mut b, |c, a| a.deposit_coins(c, 1));
    }
    let of = |who| a.ledger.moves.iter().filter(|m| m.who == who).count();
    assert_eq!(
        (of(c.ledger.who), of(b.ledger.who)),
        (KEEP_EACH, KEEP - KEEP_EACH)
    );
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, ORE)).unwrap());
    let text = c.to_json().replace("\"def\": 955", "\"def\": 60000");
    assert!(text.contains("60000"));
    let back = Character::from_json(&text).unwrap();
    assert!(back.ledger.moves.last().unwrap().bag.del.is_empty());
}

/// A main file and its backup, as `savefile` keeps them.
#[derive(Clone, Default)]
struct File {
    main: Option<String>,
    bak: Option<String>,
}

impl File {
    fn write(&mut self, s: String) {
        self.bak = self.main.replace(s);
    }

    /// `main` turns out unreadable, if there is a backup to go on with.
    fn tear(&mut self) -> bool {
        let ok = self.bak.as_ref().is_some_and(|b| !b.is_empty());
        if ok {
            self.main = Some(String::new());
        }
        ok
    }

    fn read(&self) -> &str {
        let text = self.main.as_deref().filter(|s| !s.is_empty());
        text.or(self.bak.as_deref()).unwrap()
    }
}

struct Disk {
    acct: File,
    chars: Vec<File>,
}

impl Disk {
    fn save_account(&mut self, a: &Account) {
        self.acct.write(a.to_json());
    }

    fn save(&mut self, i: usize, c: &Character) {
        self.chars[i].write(c.to_json());
    }

    /// What the game does at its start; dies after `stop` of the saves.
    fn load(&mut self, stop: usize) -> (Account, Vec<Character>, Report) {
        let mut a = Account::from_json(self.acct.read()).unwrap();
        let mut cs: Vec<Character> = self
            .chars
            .iter()
            .map(|f| Character::from_json(f.read()).unwrap())
            .collect();
        let r = settle(&mut a, true, &mut cs.iter_mut().collect::<Vec<_>>());
        let mut saves = 0;
        if r.account && saves < stop {
            self.save_account(&a);
            saves += 1;
        }
        for i in &r.chars {
            if saves < stop {
                self.save(*i, &cs[*i]);
                saves += 1;
            }
        }
        (a, cs, r)
    }
}

/// Something at random with the stash, or with the character alone.
fn anything(rng: &mut Rng, c: &mut Character, a: &mut Account) {
    let pick = |rng: &mut Rng, n: usize| rng.below(n.max(1) as u32) as usize;
    let bag: Vec<usize> = c.bag.iter().map(|(i, _)| i).collect();
    let stash: Vec<usize> = a.stash.iter().map(|(i, _)| i).collect();
    let b = bag.get(pick(rng, bag.len())).copied().unwrap_or(0);
    let s = stash.get(pick(rng, stash.len())).copied().unwrap_or(0);
    let n = 1 + rng.below(9);
    match rng.below(10) {
        0 | 1 => both(a, c, |c, a| _ = a.deposit(c, b)),
        2 | 3 => both(a, c, |c, a| _ = a.withdraw(c, s)),
        4 => both(a, c, |c, a| _ = a.deposit_some(c, b, n as u16)),
        5 => both(a, c, |c, a| _ = a.withdraw_some(c, s, n as u16)),
        6 => both(a, c, |c, a| _ = a.deposit_known(c)),
        7 => both(a, c, |c, a| _ = a.deposit_coins(c, n * 10)),
        8 => both(a, c, |c, a| _ = a.withdraw_coins(c, n * 10)),
        _ => match rng.below(4) {
            0 => _ = c.equip(b),
            1 => _ = c.unequip(EquipSlot::ALL[pick(rng, EquipSlot::ALL.len())]),
            2 => c.bag.sort(Default::default()),
            _ => _ = settle_owed(c),
        },
    }
}

/// Characters take turns at the stash, saves come in any order or late, the game dies at any
/// moment, also while it catches up, and now and then a file is torn and its backup has to do:
/// there is always exactly what there was.
#[test]
fn a_long_story_with_many_deaths_loses_and_doubles_nothing() {
    let mut deaths = 0;
    let (mut replayed, mut torn) = (0, 0);
    for seed in 0..36 {
        let mut rng = Rng::new(seed);
        let mut disk = Disk {
            acct: File::default(),
            chars: vec![File::default(); 3],
        };
        let mut a = Account::default();
        let mut cs = Vec::new();
        for n in 0..3u16 {
            let mut c = Character::new(format!("C{n}"));
            c.coins = 1000;
            for (d, k) in [(CRAWLER_SHELL, 40), (ORE, 25), (102 + n, 1), (201, 1)] {
                let mut it = Item::new(d, k);
                it.upgrades = if k == 1 { n as u8 } else { 0 };
                c.add_item(it).unwrap();
            }
            cs.push(c);
        }
        // (Some have more than there was room for once.)
        while seed % 3 == 0 && cs[1].bag.used() < 45 {
            cs[1].add_item(Item::new(301, 1)).unwrap();
        }
        while seed % 4 == 0 && a.stash.used() < 60 {
            a.stash.add(Item::new(401, 1)).unwrap();
        }
        settle(&mut a, false, &mut cs.iter_mut().collect::<Vec<_>>());
        for c in &mut cs {
            begin(&mut a, c);
        }
        for _ in 0..2 {
            disk.save_account(&a);
            for (i, c) in cs.iter().enumerate() {
                disk.save(i, c);
            }
        }
        let all: Vec<&Character> = cs.iter().collect();
        let (things, coins) = (items_in(&a, &all), coins_in(&a, &all));
        for round in 0..60 {
            // Killed while catching up, a few times over.
            while rng.chance(30) {
                let stop = rng.below(4) as usize;
                disk.load(stop);
            }
            let r;
            (a, cs, r) = disk.load(9);
            replayed += usize::from(!r.log.is_empty());
            assert_eq!(r.loud.len(), 0, "{r:?}");
            let all: Vec<&Character> = cs.iter().collect();
            assert_eq!(
                items_in(&a, &all),
                things,
                "seed {seed} round {round}: {:?}",
                r.log
            );
            assert_eq!(
                coins_in(&a, &all),
                coins,
                "seed {seed} round {round}: {:?}",
                r.log
            );

            let mut me = rng.below(3) as usize;
            // One of the two is saved late now and then, for a while.
            let (late_acct, late_char) = (rng.chance(30), rng.chance(20));
            for _ in 0..rng.below(6) {
                if rng.chance(10) {
                    // Another character: the one before is saved, and so is the account.
                    disk.save(me, &cs[me]);
                    disk.save_account(&a);
                    me = rng.below(3) as usize;
                    disk.save(me, &cs[me]);
                }
                anything(&mut rng, &mut cs[me], &mut a);
                if !late_char && rng.chance(50) {
                    disk.save(me, &cs[me]);
                    if !late_acct {
                        disk.save_account(&a);
                    }
                } else {
                    if !late_acct {
                        disk.save_account(&a);
                    }
                    if !late_char {
                        disk.save(me, &cs[me]);
                    }
                }
            }
            // The last move, and death before, between or after its saves.
            anything(&mut rng, &mut cs[me], &mut a);
            let saves = rng.below(3);
            let first = rng.chance(50);
            for k in 0..saves {
                if (k == 0) == first {
                    disk.save(me, &cs[me]);
                } else {
                    disk.save_account(&a);
                }
            }
            deaths += 1;
            if rng.chance(15) {
                let f = match rng.below(4) as usize {
                    3 => &mut disk.acct,
                    i => &mut disk.chars[i],
                };
                torn += usize::from(f.tear());
            }
        }
    }
    println!("{deaths} deaths, {replayed} caught up, {torn} backups");
    assert!(replayed > deaths / 5 && torn > 100);
}

// -- lost, foreign and old files ------------------------------------------------------------

/// A lost or older account file: nothing is done again (it could double), and it is said.
#[test]
fn a_lost_account_file_replays_nothing() {
    let (mut a, mut c) = start();
    let before = a.clone();
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, ORE)).unwrap());
    let old = {
        let mut old = before;
        old.ledger = AcctLog::default();
        old
    };
    for (found, mut a) in [(false, Account::default()), (true, old)] {
        let (stash, mut c, mut other) = (a.stash.clone(), c.clone(), Character::new("Bo"));
        let bag = c.bag.clone();
        let r = settle(&mut a, found, &mut [&mut c, &mut other]);
        assert_eq!((&a.stash, &c.bag), (&stash, &bag));
        assert_eq!(r.loud.len(), 1, "{r:?}");
        assert!(r.account && r.new_id && r.chars.contains(&0) && !r.chars.contains(&1));
        // Killed before the character was saved: said again, nothing else.
        let mut c2 = c.clone();
        assert_eq!(settle(&mut a, true, &mut [&mut c2]), Report::default());
        both(&mut a, &mut c, |c, a| a.deposit_coins(c, 5));
        assert_eq!((c.ledger.account, a.ledger.at), (a.ledger.id, 1));
    }
}

#[test]
fn an_old_account_without_a_log_gets_its_id_quietly() {
    let mut a = Account::default();
    a.stash.add(Item::new(ORE, 5)).unwrap();
    let mut c = Character::new("Ada");
    let was = c.clone();
    let r = settle(&mut a, true, &mut [&mut c]);
    assert!(r.new_id && r.loud.is_empty() && c == was);
    assert_ne!(a.ledger.id, 0);
}

#[test]
fn a_character_from_another_computer_brings_only_itself() {
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, ORE)).unwrap());
    let (mut here, _) = start();
    let was = (here.stash.clone(), c.bag.clone());
    let r = settle(&mut here, true, &mut [&mut c]);
    assert_eq!((&here.stash, &c.bag), (&was.0, &was.1));
    assert!(
        !r.account && r.chars.contains(&0) && r.loud.len() == 1,
        "{r:?}"
    );
    assert!(c.ledger.is_empty());
}

/// A character's save put back from long ago: what the log still has is done, and it is said.
#[test]
fn a_character_behind_by_more_than_the_log_gets_what_there_is() {
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let mut old = c.clone();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1000));
    for _ in 0..KEEP {
        both(&mut a, &mut c, |c, a| a.withdraw_coins(c, 1));
    }
    let r = settle(&mut a, true, &mut [&mut old]);
    assert_eq!(old.coins, 4999 + KEEP as u32);
    assert_eq!(old.ledger.last, a.ledger.at);
    assert_eq!(r.loud.len(), 1, "{r:?}");
    assert_eq!(settle(&mut a, true, &mut [&mut old]), Report::default());
}

#[test]
fn an_account_behind_by_more_than_the_log_gets_what_there_is() {
    let (mut a, mut c) = start();
    let mut old = a.clone();
    for _ in 0..KEEP + 3 {
        both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    }
    let r = settle(&mut old, true, &mut [&mut c]);
    assert_eq!(
        (old.stash_coins, old.ledger.at),
        (700 + KEEP as u32, a.ledger.at)
    );
    assert_eq!(r.loud.len(), 1, "{r:?}");
}

#[test]
fn a_copied_character_file_gets_a_log_of_its_own() {
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let mut copy = c.clone();
    let behind = a.clone();
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, ORE)).unwrap());
    for order in [true, false] {
        let (mut a, mut c, mut copy) = (behind.clone(), c.clone(), copy.clone());
        let mut both_files = [&mut copy, &mut c];
        if order {
            both_files.reverse();
        }
        let r = settle(&mut a, true, &mut both_files);
        assert_eq!(a.stash.count_of(ORE), 19, "the one furthest on counts");
        assert!(copy.ledger.is_empty() && !c.ledger.is_empty());
        assert_eq!((r.chars.len(), r.loud.len()), (1, 1), "{r:?}");
        both(&mut a, &mut copy, |c, a| a.deposit_coins(c, 1));
        assert_ne!(copy.ledger.who, c.ledger.who);
        assert_eq!(
            settle(&mut a, true, &mut [&mut copy, &mut c]),
            Report::default()
        );
    }
    // The same twice: one of them.
    let mut twin = copy.clone();
    let r = settle(&mut a, true, &mut [&mut copy, &mut twin]);
    assert!(twin.ledger.is_empty() && r.chars.contains(&1));
}

#[test]
fn what_was_taken_out_reaches_a_bag_with_much_in_it() {
    let (mut a, mut c) = start();
    c.bag.take(in_bag(&c, RED_TONIC));
    let mut old = c.clone();
    both(&mut a, &mut c, |c, a| {
        a.withdraw(c, in_stash(a, ORE)).unwrap()
    });
    old.ledger = CharLog {
        moves: Vec::new(),
        last: 0,
        ..c.ledger.clone()
    };
    old.bag.take(in_bag(&old, ORE));
    for _ in 0..40 {
        old.bag.add(Item::new(101, 1)).unwrap();
    }
    // (An older version left it waiting for room.)
    old.coop.custody.owed.push(Item::new(HD, 2));
    let r = settle(&mut a, true, &mut [&mut old]);
    assert!(r.loud.is_empty(), "{r:?}");
    assert_eq!(old.bag.count_of(ORE), 7);
    assert!(settle_owed(&mut old) && old.coop.custody.owed.is_empty());
    assert_eq!(old.bag.count_of(HD), 2);
}

#[test]
fn a_large_stash_catches_up_too() {
    let (mut a, mut c) = start();
    let mut old = a.clone();
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, 102)).unwrap());
    let had = old.stash.used();
    for _ in 0..100 {
        old.stash.add(Item::new(101, 1)).unwrap();
    }
    settle(&mut old, true, &mut [&mut c]);
    assert_eq!(old.stash.used(), had + 101);
    let old = Account::from_json(&old.to_json()).unwrap();
    assert_eq!(old.stash.count_of(102), 1);
}

const HD: u16 = crate::logic::items::HEARTY_DRAUGHT;

/// The coins for what a milestone paid before are paid once, whichever file is behind.
#[test]
fn coins_for_a_row_of_the_stash_are_paid_once() {
    let (mut a, mut c) = start();
    a.milestones.insert("zones_30".into());
    let (mut old_a, mut old_c) = (a.clone(), c.clone());
    let claim = |c: &mut Character, a: &mut Account| {
        let n = a.claim_milestones().1;
        c.coins += n;
        n
    };
    let had = c.coins;
    let paid = both(&mut a, &mut c, claim);
    assert_eq!((paid, c.coins), (600, had + 600));
    assert_eq!(both(&mut a, &mut c, claim), 0);
    settle(&mut old_a, true, &mut [&mut c]);
    assert_eq!(
        both(&mut old_a, &mut c, claim),
        0,
        "the account knows it again"
    );
    settle(&mut a, true, &mut [&mut old_c]);
    assert_eq!(old_c.coins, had + 600, "the character has them again");
}

/// The account behind, and the character that took the thing out again can't be read: putting it
/// in is not done again, for it is in that character's file. What came after is.
#[test]
fn nothing_from_before_a_hole_is_done_again() {
    let (mut a, mut c) = start();
    let mut b = Character::new("Bo");
    let mut old = a.clone();
    let shells = old.stash.count_of(CRAWLER_SHELL);
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, 102)).unwrap());
    both(&mut a, &mut b, |c, a| {
        a.withdraw(c, in_stash(a, 102)).unwrap()
    });
    both(&mut a, &mut c, |c, a| {
        a.deposit(c, in_bag(c, CRAWLER_SHELL)).unwrap()
    });
    let r = settle(&mut old, true, &mut [&mut c]);
    assert_eq!(old.stash.count_of(102), 0);
    assert_eq!(old.stash.count_of(CRAWLER_SHELL), shells + 30);
    assert_eq!((old.ledger.at, r.loud.len()), (3, 1), "{r:?}");
    assert_eq!(settle(&mut old, true, &mut [&mut c]), Report::default());
    // Its file is back: too late, and said once.
    let r = settle(&mut old, true, &mut [&mut c, &mut b]);
    assert_eq!((old.stash.count_of(102), r.loud.len()), (0, 1), "{r:?}");
    assert_eq!(b.bag.count_of(102), 1);
    assert_eq!(
        settle(&mut old, true, &mut [&mut c, &mut b]),
        Report::default()
    );
}

#[test]
fn what_an_older_save_still_wears_goes_as_well() {
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let blade = c.bag.take(in_bag(&c, 102)).unwrap();
    c.equipment.insert(EquipSlot::Weapon, blade);
    let mut old = c.clone();
    c.unequip(EquipSlot::Weapon).unwrap();
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, 102)).unwrap());
    let r = settle(&mut a, true, &mut [&mut old]);
    assert!(!old.equipment.contains_key(&EquipSlot::Weapon), "{r:?}");
    assert_eq!(items_in(&a, &[&old]), items_in(&a, &[&c]));
}

/// A mini-boss's reward an older save is still owed was handed over and stored since.
#[test]
fn what_an_older_save_is_still_owed_goes_as_well() {
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let blade = c.bag.take(in_bag(&c, 102)).unwrap();
    c.minis_owed.push(blade);
    let mut old = c.clone();
    assert_eq!(c.take_owed().len(), 1);
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, 102)).unwrap());
    let r = settle(&mut a, true, &mut [&mut old]);
    assert!(old.minis_owed.is_empty(), "{r:?}");
    assert_eq!(items_in(&a, &[&old]), items_in(&a, &[&c]));
    // With a hole in the log it is known to be there, and not given twice.
    c.minis_owed.push(crate::logic::items::Item::new(102, 1));
    assert!(is_gear_held(&c, &c.minis_owed[0]));
}

/// Coins in Old Tollbar's box, given back and stored since: they are not paid out once more.
#[test]
fn coins_an_older_save_has_in_the_toll_box_are_not_there_twice() {
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let all = coins_in(&a, &[&c]);
    c.pay_toll(20);
    let mut old = c.clone();
    c.take_toll_back();
    let purse = c.coins;
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, purse));
    settle(&mut a, true, &mut [&mut old]);
    old.take_toll_back();
    assert_eq!((old.coins, old.toll_held), (0, 0));
    assert_eq!(coins_in(&a, &[&old]), all);
}

/// A first win whose reward is a title: the character's file knows the win, the account's the title.
#[test]
fn a_first_wins_title_outlives_the_account_file_being_behind() {
    use crate::logic::minis::mini_win;
    let (mut a, mut c) = start();
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let mut old = a.clone();
    let mut rng = Rng::new(5);
    let won = both(&mut a, &mut c, |c, a| {
        mini_win(c, a, "standard", 47, &mut rng)
    });
    assert!(won.first && a.titles.contains("last_to_stand"));
    settle(&mut old, true, &mut [&mut c]);
    assert!(old.titles.contains("last_to_stand"));
}

#[test]
fn an_unlock_of_a_later_version_is_kept_but_does_nothing() {
    let (mut a, mut c) = start();
    let mut old = a.clone();
    both(&mut a, &mut c, |_, a| a.dyes.insert("crimson".into()));
    c.ledger.moves[0].unlocks.push("dye:ultraviolet".into());
    c.ledger.moves[0].unlocks.push("spell:x".into());
    let r = settle(&mut old, true, &mut [&mut c]);
    assert!(old.dyes.contains("crimson") && !old.dyes.contains("ultraviolet"));
    assert!(r.loud.is_empty());
    let back = Account::from_json(&old.to_json()).unwrap();
    assert_eq!(back.ledger.moves[0].unlocks.len(), 3);
}

/// Bo's move is in no file any more, and Ada's before it are not all done again: what she took
/// out must not stay in the stash as well.
#[test]
fn what_was_taken_out_before_a_hole_is_not_there_twice() {
    let (mut a, mut c) = start();
    let mut bo = Character::new("Bo");
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, 102)).unwrap());
    let mut old = a.clone();
    both(&mut a, &mut c, |c, a| {
        a.withdraw(c, in_stash(a, 102)).unwrap()
    });
    both(&mut a, &mut c, |c, a| a.withdraw_coins(c, 500));
    // In and out again: nothing of the 300 comes out of what else is there.
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 300));
    both(&mut a, &mut c, |c, a| a.withdraw_coins(c, 300));
    both(&mut a, &mut bo, |c, a| a.withdraw_coins(c, 7));
    both(&mut a, &mut c, |c, a| a.deposit_coins(c, 1));
    let vault = old.stash_coins;
    let r = settle(&mut old, true, &mut [&mut c]);
    assert_eq!(old.stash.count_of(102), 0);
    assert_eq!(c.bag.count_of(102), 1);
    assert_eq!(old.stash_coins, vault - 500 + 1);
    assert_eq!(r.loud.len(), 1, "{r:?}");
    // Bo's file is back, with the 7 coins: they leave the stash.
    settle(&mut old, true, &mut [&mut c, &mut bo]);
    assert_eq!(old.stash_coins, vault - 500 + 1 - 7);
    let again = settle(&mut old, true, &mut [&mut c, &mut bo]);
    assert_eq!(again, Report::default());
}

/// An old save that still has the blade, and a log that begins with taking it out again.
#[test]
fn gear_an_old_save_still_has_does_not_come_twice() {
    let (mut a, mut c) = start();
    let mut old = c.clone();
    both(&mut a, &mut c, |c, a| a.deposit(c, in_bag(c, 102)).unwrap());
    both(&mut a, &mut c, |c, a| {
        a.withdraw(c, in_stash(a, 102)).unwrap()
    });
    a.ledger.moves.remove(0);
    let r = settle(&mut a, true, &mut [&mut old]);
    assert_eq!((old.bag.count_of(102), r.loud.len()), (1, 1), "{r:?}");
}

/// A payment is one move with the slot it was for: the account that lacks it does not pay that slot
/// to another, and an older save of the character does not begin the challenge again.
#[test]
fn a_paid_challenge_stays_paid_on_both_sides() {
    let (mut a, mut c) = start();
    let mut other = c.clone();
    (other.name, other.ledger) = ("Bo".into(), CharLog::default());
    let mut old_a = a.clone();
    let mut old_c = c.clone();
    old_c.challenges.daily[0].list[0].progress = 1;
    let ore = c.bag.count_of(ORE);
    both(&mut a, &mut c, |c, a| paid(c, a, false));
    assert_eq!(c.bag.count_of(ORE), ore + 2);

    let r = settle(&mut old_a, true, &mut [&mut c, &mut other]);
    assert!(r.loud.is_empty(), "{r:?}");
    assert_eq!(old_a.challenges, a.challenges);
    assert_eq!(old_a.stash, a.stash);
    let owed = challenges::unpaid(&other.challenges);
    let refused = both(&mut old_a, &mut other, |c, a| {
        challenges::pay(a, c, &owed[0])
    });
    assert_eq!(refused.unwrap_err().by, "Ada");
    assert_eq!(old_a.ledger.at, 1, "a refusal is no move");

    let coins = old_c.coins;
    settle(&mut a, true, &mut [&mut old_c]);
    assert!(old_c.coins > coins);
    let one = &old_c.challenges.daily[0].list[0];
    assert!(one.done() && one.settled);
    assert_eq!(challenges::unpaid(&old_c.challenges).len(), 5);
}

/// What a slot was paid for is kept in the log as it was, whatever the character is called.
#[test]
fn a_paid_slot_is_read_as_it_was_written() {
    let mut a = Account::default();
    a.challenges.note_paid("weekly/2973/2/A/b:c d");
    a.challenges.note_paid("weekly/2973/2/Bo");
    a.challenges.note_paid("monthly/1/2/Bo");
    a.challenges.note_paid("daily/x/2/Bo");
    let all: Vec<String> = a.challenges.paid().collect();
    assert_eq!(all, ["weekly/2973/2/A/b:c d"]);
}

/// Glints before a gap are as the vault's coins: paid out, they are gone, paid in, not done again.
#[test]
fn glints_before_a_hole_only_go() {
    let (mut a, mut c) = start();
    let mut bo = Character::new("Bo");
    let mut old = a.clone();
    both(&mut a, &mut c, |c, a| paid(c, a, false));
    both(&mut a, &mut c, |c, a| bought(c, a, "furnishing"));
    let cost = 910 - a.challenges.glints;
    both(&mut a, &mut bo, |c, a| {
        c.coins = 7;
        a.deposit_coins(c, 7)
    });
    both(&mut a, &mut c, |c, a| paid(c, a, false));
    settle(&mut old, true, &mut [&mut c]);
    assert_eq!(old.challenges.glints, 900 - (cost - 10) + 10);
    assert_eq!(old.challenges.paid().count(), 2);
    let again = settle(&mut old, true, &mut [&mut c]);
    assert_eq!(again, Report::default());
}
