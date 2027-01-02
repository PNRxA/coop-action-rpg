use std::collections::{BTreeMap, BTreeSet};

use super::drops::{self, When};
use super::page::{self, Chapter, Reader, Tone, lines, scenes};
use super::*;
use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::enemy_ai::defs::RareWay;
use crate::logic::enemy_ai::show::{self, Act};
use crate::logic::items::DefId;
use crate::logic::kit::drops::{KitSource, roll_kit_drops};
use crate::logic::loot::{Drop, KillCtx, Rng, roll_kill_in};
use crate::logic::named::source;
use crate::logic::{balance::balance, minis};

fn world() -> WorldDef {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    WorldDef::load_dir(&dir).unwrap()
}

fn won(kind: &str, n: u32) -> Compendium {
    let mut b = Compendium::default();
    b.others.insert(kind.to_owned(), n);
    b
}

fn level(_: &str) -> u16 {
    10
}

/// The book is whole: a foe that is added to the game needs a page (or to be a form on one).
#[test]
fn every_foe_has_a_page() {
    let mut told = BTreeMap::new();
    for e in entries() {
        for k in std::iter::once(&e.key).chain(e.forms.iter().map(|f| &f.key)) {
            assert!(
                told.insert(k.clone(), &e.key).is_none(),
                "{k} is there twice"
            );
        }
    }
    for d in &catalog().kinds {
        assert!(
            told.remove(&d.key).is_some(),
            "{} ({}) has no page: write one in data/bestiary.json",
            d.key,
            d.name
        );
    }
    let left: Vec<_> = told.keys().collect();
    assert_eq!(left, [FATHOM], "pages about nobody");
}

/// Every blow it has is told of, and no blow is told of that it hasn't.
#[test]
fn every_blow_is_told_of() {
    for e in entries() {
        let mut told: BTreeSet<&str> = e.moves.keys().map(String::as_str).collect();
        if let Some(d) = e.def() {
            for phase in 1..=show::phases(d) {
                for act in show::Show::acts(d, phase) {
                    let name = match act {
                        Act::Blow(n) => n.name(),
                        _ => continue,
                    };
                    assert!(e.moves.contains_key(name), "{}: nothing on `{name}`", e.key);
                    told.remove(name);
                }
            }
            if d.ai.rare.as_ref().is_some_and(|r| r.way == RareWay::Flee) {
                assert!(told.remove("walk"), "{}: nothing on how it runs", e.key);
            }
            assert!(told.is_empty(), "{} has no {told:?}", e.key);
        }
        for w in e.moves.values() {
            for t in [&w.name, &w.tell, &w.answer] {
                assert!(!t.is_empty() && t.trim() == t, "{}: {t:?}", e.key);
            }
        }
    }
}

/// Short enough for the page, and nobody is described like somebody else.
#[test]
fn the_texts_are_short_and_all_different() {
    let mut seen = BTreeMap::new();
    for e in entries() {
        let mut all = vec![&e.text, &e.margin];
        all.extend((!e.knack.is_empty()).then_some(&e.knack));
        for w in e.moves.values() {
            assert!(w.name.len() <= 24, "{}: {}", e.key, w.name);
            assert!(
                w.tell.len() + w.answer.len() <= 210,
                "{}: {}",
                e.key,
                w.name
            );
            all.extend([&w.tell, &w.answer]);
        }
        all.extend(e.forms.iter().map(|f| &f.text));
        for t in all {
            assert!((8..=175).contains(&t.len()), "{}: {} {t}", e.key, t.len());
            if let Some(o) = seen.insert(t.clone(), &e.key) {
                panic!("{} and {o} share {t:?}", e.key);
            }
            assert!(t.is_ascii(), "{}: {t}", e.key);
        }
        let r = e.rumour();
        assert!((20..=140).contains(&r.len()), "{}: {r:?}", e.key);
    }
}

/// Where the book puts somebody is where the zones have them.
#[test]
fn regions_are_where_they_live() {
    let w = world();
    for e in entries() {
        let Some(d) = e.def() else { continue };
        if let Some(r) = &d.ai.rare {
            assert_eq!(r.biome, e.region.biome(), "{}", e.key);
            continue;
        }
        if e.region == Region::Landing {
            continue;
        }
        let homes = homes(&w, &e.key);
        let first = homes
            .first()
            .unwrap_or_else(|| panic!("{} lives nowhere", e.key));
        let biome = w.zone(first).unwrap().biome.id();
        assert_eq!(biome, e.region.biome(), "{} in {homes:?}", e.key);
    }
}

/// A rumour tells no name, neither its own nor anybody else's; nor does a page of bosses nobody met.
#[test]
fn rumours_keep_it_to_themselves() {
    let book = Compendium::default();
    let w = world();
    let r = Reader {
        book: &book,
        world: Some(&w),
        level,
    };
    for e in entries() {
        assert!(scenes(e, e.step(&book)).is_empty(), "{}", e.key);
        for c in Chapter::ALL {
            let all: Vec<String> = lines(e, c, 0, &r).into_iter().map(|l| l.0).collect();
            let all = all.join("\n").to_lowercase();
            let name = e.name().trim_start_matches("The ").to_lowercase();
            // (A weathercock is called one; everybody in town does.)
            let open = ["weathercock"];
            assert!(
                !all.contains(&name) || open.contains(&name.as_str()),
                "{}: {all}",
                e.key
            );
        }
    }
}

/// A page says more with every step and never less, and nothing of what comes later.
#[test]
fn pages_grow() {
    let w = world();
    for e in entries() {
        let [beaten, known, mastered] = e.kind().steps();
        let mut met = Compendium::default();
        met.meet(&e.key);
        let books = [
            (Compendium::default(), Step::Rumour),
            (met, Step::Seen),
            (won(&e.key, beaten), Step::Beaten),
            (won(&e.key, known - 1), Step::Beaten),
            (won(&e.key, known), Step::Known),
            (won(&e.key, mastered), Step::Mastered),
        ];
        let mut before = (0, 0);
        for (book, step) in &books {
            assert_eq!(e.step(book), *step, "{}", e.key);
            let r = Reader {
                book,
                world: Some(&w),
                level,
            };
            let n = scenes(e, *step).len();
            let text = |c| {
                let all = lines(e, c, 0, &r);
                all.iter()
                    .map(|l| l.0.clone())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let about = text(Chapter::About);
            assert_eq!(about.contains(&e.margin), *step == Step::Mastered);
            let traits = lines(e, Chapter::Habits, 0, &r).len();
            if *step > Step::Rumour {
                assert!(n >= before.0 && traits >= before.1, "{} {step:?}", e.key);
                before = (n, traits);
            }
            if *step < Step::Beaten {
                let what = text(Chapter::Spoils);
                for s in drops::of(e) {
                    assert!(!what.contains(&s.what), "{}: {}", e.key, s.what);
                }
            }
        }
        assert!(e.to_go(&won(&e.key, mastered)).is_none());
        assert_eq!(e.to_go(&won(&e.key, 1)), Some(known - 1));
    }
}

/// Every drop on a page falls in the same rolls that the game makes, and what falls is on the page.
#[test]
fn every_drop_shown_is_real() {
    let b = balance();
    let w = world();
    for e in entries() {
        let Some(d) = e.def() else {
            assert_eq!(drops::of(e).len(), crate::logic::giant::Gift::ALL.len());
            continue;
        };
        let shown = drops::of(e);
        let zone = homes(&w, &e.key);
        let lvl = zone.first().map_or(40, |z| b.zone_level(z));
        let ctx = KillCtx {
            kind: Some(&d.key),
            biome: None,
            zone_level: lvl,
            elite: d.is_rare(),
        };
        // The kind's own table, as it is rolled.
        let mut rng = Rng::new(7 + u32::from(d.id));
        let mut fell: BTreeMap<DefId, u32> = BTreeMap::new();
        const WINS: u32 = 1500;
        for _ in 0..WINS {
            let mut got = Vec::new();
            if d.is_mini() {
                got = minis::repeat_loot(&mut rng, d, lvl, lvl, &ctx);
            } else if d.loot_rolls > 0 {
                let n = if d.is_rare() { 1 } else { d.loot_rolls };
                for _ in 0..n {
                    got.extend(roll_kill_in(&mut rng, lvl, lvl, &ctx));
                }
            }
            if d.is_boss() {
                let kit = roll_kit_drops(&mut rng, lvl, KitSource::Boss);
                got.extend(kit.into_iter().map(Drop::Item));
            }
            let ids: BTreeSet<DefId> = got
                .iter()
                .filter_map(|x| match x {
                    Drop::Item(i) => Some(i.def),
                    Drop::Coins(_) => None,
                })
                .collect();
            for id in ids {
                *fell.entry(id).or_default() += 1;
            }
        }
        for s in &shown {
            let (Some(id), When::Any(pct)) = (s.def, s.when) else {
                continue;
            };
            let n = fell.get(&id).copied().unwrap_or(0) as f32 * 100.0 / WINS as f32;
            // (Gems also fall off anybody.)
            let slack = 5.0 + if b.loot.gems.contains(&id) { 40.0 } else { 0.0 };
            assert!(n > 0.0, "{}: {} never falls", e.key, s.what);
            assert!(
                n > pct - 5.0 && n < pct + slack,
                "{}: {} {pct} % on the page, {n} % in play",
                e.key,
                s.what
            );
        }
        if let Some(t) = b.loot.kinds.get(&d.key).filter(|_| d.loot_rolls > 0) {
            for (id, _) in &t.table {
                assert!(shown.iter().any(|s| s.def == Some(*id)), "{}: {id}", e.key);
            }
        }
        // What comes once: as the first win hands it out.
        let (mut c, mut a) = (Character::default(), Account::default());
        let first = if d.is_mini() {
            minis::mini_win(&mut c, &mut a, &d.key, lvl, &mut rng)
        } else if d.is_rare() {
            minis::rare_win(&mut a, &d.key, e.region.biome(), lvl, &mut rng)
        } else {
            Default::default()
        };
        if let Some(what) = first.what {
            let s = shown.iter().find(|s| s.what == what);
            let s = s.unwrap_or_else(|| panic!("{}: {what} isn't on the page", e.key));
            assert!(matches!(s.when, When::First(_)));
            assert_eq!(s.def, first.keep.map(|i| i.def), "{}", e.key);
        }
        // Looks of bosses: those that the first win unlocks.
        if d.is_boss() {
            let had = a.cosmetics.clone();
            c.record_boss_defeat(&d.key);
            let got = crate::logic::cosmetic_catalog::claim_earned(&mut a, &c);
            assert!(!got.is_empty() && had != a.cosmetics);
            for g in got {
                let on = |s: &drops::Spoil| s.what.ends_with(&format!(": {}", g.name));
                assert!(shown.iter().any(on), "{}: {}", e.key, g.name);
            }
        }
        // Companions that follow somebody home: from this foe, and where the page says.
        for r in Region::PAID {
            let nobody = Account::default();
            let all = crate::logic::cosmetic_catalog::companion_drops(&nobody, r.biome(), d.id);
            for (id, pm) in all {
                let cat = crate::logic::cosmetic_catalog::catalog();
                let name = &cat.companions.iter().find(|c| c.id == id).unwrap().name;
                let what = format!("Companion: {name}, in the {}", r.name());
                let on =
                    |s: &&drops::Spoil| s.what == what && s.when == When::Any(pm as f32 / 10.0);
                assert!(shown.iter().any(|s| on(&s)), "{}: {what}", e.key);
            }
        }
        // Named gear: what its source hands out, sooner or later.
        let named: BTreeSet<DefId> = shown
            .iter()
            .filter(|s| s.when == When::Named)
            .filter_map(|s| s.def)
            .collect();
        let mut got = BTreeSet::new();
        if let Some(src) = source::of_foe(&d.key) {
            for _ in 0..400 {
                got.extend(c.named.roll(src, 1, 100, &mut rng));
            }
        }
        assert_eq!(named, got, "{}", e.key);
    }
}

#[test]
fn filters_and_orders() {
    let mut look = Look::default();
    let none = Compendium::default();
    assert_eq!(look.rows(&none).len(), entries().len());
    let mut sum = 0;
    for r in Region::ALL {
        look.press(0, false);
        assert_eq!(look.region, Some(r));
        let rows = look.rows(&none);
        assert_eq!(rows.len() as u32, tally(r, &none).1);
        sum += rows.len();
    }
    assert_eq!(sum, entries().len());
    look.press(0, false);
    assert_eq!(look.region, None);
    look.press(0, true);
    assert_eq!(look.region, Some(Region::Landing));
    look.press(0, false);
    let mut n = 0;
    for _ in 0..4 {
        look.press(1, false);
        n += look.rows(&none).len();
    }
    assert_eq!(n, entries().len(), "every kind has its button");
    look.press(1, false);
    look.press(2, false);
    assert_eq!(look.order, Order::Name);
    // By name nothing is given away: who hasn't been met comes last, as the book has them.
    let mut b = Compendium::default();
    b.meet("thudkin");
    b.add_kill("anvilback");
    let rows = look.rows(&b);
    assert_eq!(entries()[rows[0]].key, "anvilback");
    assert_eq!(entries()[rows[1]].key, "thudkin");
    assert!(rows[2..].is_sorted());
    look.press(2, false);
    assert_eq!(entries()[look.rows(&b)[0]].key, "anvilback");
    look.press(2, false);
    assert_eq!(entries()[look.rows(&b)[0]].key, "thudkin", "one win to go");
}

#[test]
fn a_hint_when_a_page_grows() {
    let mut b = Compendium::default();
    let mut said = Vec::new();
    for i in 0..40 {
        let before = step_of("shellgrub", &b);
        if i == 0 {
            b.meet("shellgrub");
        } else {
            b.add_kill("shellgrub");
        }
        said.extend(grown("shellgrub", before, &b));
    }
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said[3].contains("inside out"));
    assert!(grown("nobody", Step::Rumour, &b).is_none());
    // A part of Old Fathom is on its page.
    assert_eq!(of("fathom_knot").unwrap().1.key, FATHOM);
}

/// Whoever has played for long opens a book that is well filled, and is paid once for what is whole.
#[test]
fn old_saves_are_read_up_on() {
    let old = serde_json::json!({"version": 1, "account": {"compendium": {
        "kills": {"shellgrub": 31, "colossus": 3, "ferrymaster": 1},
        "minis": {"tollbar": 2},
        "rares": {"cutpurse": 1}
    }}});
    let mut a = Account::from_json(&old.to_string()).unwrap();
    let mut c = Character::default();
    c.minis_met.insert("tangle".into());
    c.giant.wins = 2;
    a.sync_character(&mut c);
    let step = |k: &str, a: &Account| step_of(k, &a.compendium);
    assert_eq!(step("shellgrub", &a), Step::Mastered);
    assert_eq!(step("colossus", &a), Step::Known);
    assert_eq!(step("ferrymaster", &a), Step::Beaten);
    assert_eq!(step("tollbar", &a), Step::Beaten);
    assert_eq!(step("cutpurse", &a), Step::Beaten);
    assert_eq!(step("tangle", &a), Step::Seen);
    assert_eq!(step("fathom", &a), Step::Known);
    assert_eq!(step("stonehorn", &a), Step::Rumour);
    // The counts that were there before mean what they did.
    use crate::logic::compendium::Metric;
    assert_eq!(a.compendium.value(Metric::EnemyKinds), 3);
    assert_eq!(a.compendium.value(Metric::Kills), 31 + 3 + 1 + 2 + 1);

    for e in entries().iter().filter(|e| e.region == Region::Ruins) {
        if e.count(&a.compendium) == 0 {
            a.compendium.add_kill(&e.key);
        }
    }
    let paid = |a: &mut Account| {
        let (v, _) = a.claim_milestones();
        v.iter().filter(|m| m.id.starts_with("book_")).count()
    };
    assert_eq!(paid(&mut a), 1);
    assert_eq!(paid(&mut a), 0);
    assert!(a.titles.contains("moss_reader"));
    // An older game has had the file: it keeps the note and throws out the title and the new fields.
    let mut v: serde_json::Value = serde_json::from_str(&a.to_json()).unwrap();
    let acct = &mut v["account"];
    let titles = acct["titles"].as_array_mut().unwrap();
    titles.retain(|t| t != "moss_reader");
    let book = acct["compendium"].as_object_mut().unwrap();
    assert!(book.remove("foes_met").is_some() && book.remove("others").is_some());
    let mut a = Account::from_json(&v.to_string()).unwrap();
    assert!(a.titles.contains("moss_reader"));
    assert_eq!(paid(&mut a), 0);
    a.sync_character(&mut c);
    assert_eq!(step("fathom", &a), Step::Known);
}

/// What a foe's blows leave behind is what they leave in play, and most leave nothing.
#[test]
fn only_those_burn_that_do() {
    let says = |k: &str| {
        let all = page::traits(catalog().by_name(k).unwrap());
        all.into_iter().find(|t| t.starts_with("What it deals out"))
    };
    for (k, what) in [
        ("bloomspitter", "poison"),
        ("cinderpot", "burn"),
        ("slagworm", "burn"),
        ("stonehorn", "stagger"),
        ("knelljelly", "stagger"),
        ("inkcuttle", "chill"),
        ("ferrymaster", "burn"),
        ("colossus", "burn and stagger"),
        ("kilnwraith", "burn"),
        ("falselight", "burn"),
    ] {
        let want = format!("What it deals out may {what}.");
        assert_eq!(says(k), Some(want), "{k}");
    }
    let some = entries().iter().filter(|e| says_any(&e.key)).count();
    assert!(some <= 14, "{some}");
    fn says_any(k: &str) -> bool {
        let d = catalog().by_name(k);
        d.is_some_and(|d| {
            page::traits(d)
                .iter()
                .any(|t| t.starts_with("What it deals"))
        })
    }
}

/// What the pages look like (`-- --nocapture`), and that no line is without words.
#[test]
fn every_page_reads() {
    let w = world();
    for e in entries() {
        for n in [1, 99] {
            let book = won(&e.key, n);
            let r = Reader {
                book: &book,
                world: Some(&w),
                level,
            };
            for c in Chapter::ALL {
                let all = if c == Chapter::Blows {
                    scenes(e, e.step(&book)).len()
                } else {
                    1
                };
                for at in 0..all {
                    let page = lines(e, c, at, &r);
                    assert!(page.len() > 1, "{} {c:?} {at}", e.key);
                    assert_eq!(page[0].1, Tone::Title);
                    for (t, _) in &page {
                        assert!(!t.trim().is_empty());
                        if n == 99 {
                            println!("{:10} {c:?}{at}: {t}", e.key);
                        }
                    }
                }
            }
        }
    }
}
