use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::body::{self, Body, Now};
use super::herald::{self, Heard, Herald};
use super::notes::Note;
use super::*;
use crate::logic::cosmetic_catalog as cos;
use crate::logic::cosmetics::{DYE_CATALOG, DyeSource};
use crate::logic::items::Item;
use crate::logic::ledger;
use crate::logic::lodging::catalog::{Source, catalog as furnishings};
use crate::logic::math::V2;
use crate::logic::zone::{Biome, TILE};

fn world() -> WorldDef {
    WorldDef::load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels")).unwrap()
}

/// Every number ever given out. Add at the end; never change a line.
const PINNED: &[(u16, &str)] = &[
    (1, "long_way_down"),
    (2, "odd_jobs"),
    (3, "first_names"),
    (4, "small_print"),
    (5, "settled_in"),
    (20, "all_ruins"),
    (21, "all_crystal"),
    (22, "all_foundry"),
    (23, "all_gale"),
    (24, "all_tide"),
    (25, "all_dusk"),
    (26, "bells_listen"),
    (27, "answering_back"),
    (28, "chimney"),
    (29, "against_wind"),
    (30, "rising_tide"),
    (31, "hang_time"),
    (32, "every_beacon"),
    (33, "wallpaper"),
    (50, "colossus"),
    (51, "kilnwraith"),
    (52, "soughmother"),
    (53, "falselight"),
    (54, "counterpoise"),
    (55, "sleeping_things"),
    (56, "blink"),
    (57, "not_a_scratch"),
    (58, "second_helping"),
    (59, "arms_wide"),
    (60, "its_pockets"),
    (61, "road_lamps"),
    (62, "shut_that_door"),
    (63, "for_whom"),
    (64, "fair_warning"),
    (65, "paid_in_full"),
    (66, "as_it_was"),
    (70, "return_to_sender"),
    (71, "not_there"),
    (72, "bounce"),
    (73, "jack"),
    (74, "fine_company"),
    (75, "clean_room"),
    (90, "well_rounded"),
    (91, "master"),
    (92, "larder"),
    (93, "one_of_each"),
    (94, "perfect_timing"),
    (95, "signature_piece"),
    (96, "with_a_name"),
    (97, "matching"),
    (110, "no_floor"),
    (111, "repertoire"),
    (112, "soft_landing"),
    (113, "last_one_off"),
    (114, "worn_soles"),
    (130, "got_you"),
    (131, "you_got_me"),
    (132, "fair_swap"),
    (133, "table_for_all"),
    (134, "in_time"),
    (135, "hold_still"),
    (136, "house_call"),
    (137, "all_hands"),
    (138, "after_you"),
    (139, "manners"),
    (140, "lamp_bearers"),
    (148, "no_hard_feelings"),
    (149, "nothing_personal"),
    (150, "fathoms"),
    (151, "glitters"),
    (152, "surefooted"),
    (153, "daylight"),
    (154, "nothing_to_see_by"),
    (170, "small_feet"),
    (171, "thick_as_thieves"),
    (172, "every_colour"),
    (173, "one_person_band"),
    (174, "own_tune"),
    (175, "windows"),
    (176, "loose_shutters"),
    (177, "somebodys_round"),
    (190, "own_goal"),
    (191, "good_light"),
    (192, "nowhere_to_be"),
    (193, "victory_lap"),
    (194, "head_to_heel"),
    (195, "remorse"),
    (196, "bare_hands"),
    (197, "quicker_down"),
    (198, "last_coin"),
    (199, "it_waved"),
    (34, "all_eaves"),
    (35, "last_of_light"),
    (67, "caretaker"),
    (76, "hats_off"),
    (141, "minding_it"),
];

#[test]
fn numbers_and_ids_are_what_they_always_were() {
    let now: BTreeMap<u16, &str> = DEEDS.iter().map(|d| (d.num, d.id)).collect();
    assert_eq!(now.len(), DEEDS.len(), "a number twice");
    let ids: BTreeSet<&str> = DEEDS.iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), DEEDS.len(), "an id twice");
    for (num, id) in PINNED {
        assert_eq!(now.get(num), Some(id), "deed {num}");
    }
    assert_eq!(PINNED.len(), DEEDS.len(), "pin the new one");
    assert!(by_num(9999).is_none());
    assert!((60..=100).contains(&DEEDS.len()), "{}", DEEDS.len());
    let hidden = DEEDS.iter().filter(|d| d.riddle.is_some()).count();
    assert!((8..=12).contains(&hidden), "{hidden}");
    for d in DEEDS {
        assert_eq!(
            d.group == Group::Secrets,
            d.riddle.is_some(),
            "{} hides",
            d.id
        );
        assert!(d.id.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
    }
}

/// The page groups by heading: a group stands in one piece, in the order of `Group::ALL`.
#[test]
fn the_list_is_in_the_order_of_the_page() {
    let groups: Vec<Group> = DEEDS.iter().map(|d| d.group).collect();
    assert!(groups.is_sorted());
    for g in Group::ALL {
        assert!(groups.contains(&g), "{g:?} is empty");
    }
}

#[test]
fn texts_fit_and_are_plain() {
    let plain = |s: &str| s.is_ascii() && !s.contains("  ") && !s.contains('!');
    let mut names = BTreeSet::new();
    for d in DEEDS {
        assert!(names.insert(d.name), "{} twice", d.name);
        assert!(d.name.len() <= 26, "{}: {}", d.name, d.name.len());
        assert!(
            (20..=125).contains(&d.goal.len()),
            "{}: {}",
            d.id,
            d.goal.len()
        );
        assert!(plain(d.name) && plain(d.goal), "{}", d.id);
        assert!(d.goal.ends_with(['.', ')']), "{}", d.id);
        if let Some(r) = d.riddle {
            assert!((40..=100).contains(&r.len()) && plain(r), "{}", d.id);
        }
        for (step, s) in d.steps.iter().enumerate() {
            let line = herald::line(&Done { num: d.num, step });
            assert!(line.len() <= 100, "{line}");
            assert!(!s.gifts.is_empty(), "{} gives nothing", d.id);
        }
        let needs: Vec<u32> = d.steps.iter().map(|s| s.need).collect();
        assert!(needs[0] > 0 && needs.is_sorted_by(|a, b| a < b), "{}", d.id);
    }
}

#[test]
fn every_gift_exists_and_names_its_deed_and_nothing_else_does() {
    let mut given = BTreeSet::new();
    for d in DEEDS {
        for (i, s) in d.steps.iter().enumerate() {
            let step = format!("{}/{}", d.id, i + 1);
            for g in s.gifts {
                match *g {
                    Gift::Coins(n) => {
                        assert!((20..=400).contains(&n) && n % 10 == 0, "{step}");
                        continue;
                    }
                    Gift::Dye(id) => {
                        let dye = crate::logic::cosmetics::dye(id).unwrap();
                        assert_eq!(dye.source, DyeSource::Deed, "{id}");
                    }
                    Gift::Title(id) => {
                        assert!(crate::logic::compendium::title_name(id).is_some(), "{id}")
                    }
                    Gift::Look(key) => {
                        assert!(cos::key_is_valid(key), "{key}");
                        assert_eq!(look_source(key).as_deref(), Some(step.as_str()), "{key}");
                    }
                    Gift::Furnishing(key) => {
                        let f = furnishings().get(key).unwrap();
                        assert_eq!(f.source, Source::Deed { deed: step.clone() });
                        assert!(f.source.describe().contains(d.name));
                    }
                }
                assert!(given.insert(format!("{g:?}")), "{g:?} twice");
                assert_eq!(source_of(*g).map(|(d, i)| (d.num, i)), Some((d.num, i)));
                assert!(!g.describe().contains('_'), "{}", g.describe());
            }
        }
    }
    let count = |of: &str| given.iter().filter(|g| g.starts_with(of)).count();
    let dyes = DYE_CATALOG.iter().filter(|d| d.source == DyeSource::Deed);
    assert_eq!(count("Dye"), dyes.count(), "a dye that no deed brings");
    let cat = cos::catalog();
    let deed = |s: &cos::Source| s.kind == cos::SourceKind::Deed;
    let extras = [
        cos::Extra::Pattern,
        cos::Extra::Companion,
        cos::Extra::Badge,
        cos::Extra::Plate,
        cos::Extra::Stance,
    ];
    let worn = cat.items.iter().filter(|i| deed(&i.source)).count();
    let other = extras
        .iter()
        .flat_map(|k| cat.extras(*k))
        .filter(|e| deed(&e.source))
        .count();
    assert_eq!(count("Look"), worn + other, "a look that no deed brings");
    let all = furnishings().all().iter();
    let deeds = all.filter(|f| matches!(f.source, Source::Deed { .. }));
    assert_eq!(count("Furnishing"), deeds.count());
}

fn look_source(key: &str) -> Option<String> {
    let cat = cos::catalog();
    let (kind, id) = key.split_once('/')?;
    if kind == "item" {
        return cat.item_by_id(id)?.source.deed.clone();
    }
    let kinds = [cos::Extra::Badge, cos::Extra::Plate, cos::Extra::Stance];
    let k = kinds.into_iter().find(|k| k.key() == kind)?;
    let all = cat.extras(k).iter();
    all.clone().find(|e| e.id == id)?.source.deed.clone()
}

/// Somebody who has seen and done it all, in the save.
fn finished() -> (Account, Character, WorldProgress, WorldDef) {
    let world = world();
    let mut a = Account::default();
    let mut c = Character::new("Vet");
    for k in &crate::logic::enemy_ai::catalog().kinds {
        if let Some(of) = &k.remembers {
            c.afterlit.won(of, Some(200.0), 1);
        }
    }
    for id in crate::logic::quests::quests().quests.keys() {
        c.quests.done.insert(id.clone());
    }
    for id in crate::logic::quests::quests().npcs.keys() {
        c.quests.talked.insert(id.clone(), 1);
    }
    let w = WorldProgress {
        discovered: world.zones.keys().cloned().collect(),
        waypoints: world.zones.keys().cloned().collect(),
        secrets: world
            .zones
            .values()
            .flat_map(|z| (0..secret_groups(z)).map(|i| format!("{}#{i}", z.id)))
            .collect(),
        ..Default::default()
    };
    let stool = c.lodging.room.items[3].clone();
    c.lodging.room.items.extend(vec![stool; 6]);
    for b in measure::BOSSES {
        c.bosses_defeated.insert(b.into());
        a.compendium.kills.insert(b.into(), 2);
    }
    for d in crate::logic::minis::mini_kinds() {
        c.minis_beaten.insert(d.key.clone(), 1);
    }
    for d in crate::logic::minis::rare_kinds() {
        a.compendium.rares.insert(d.key.clone(), 1);
    }
    let skills = crate::logic::skills::skills();
    let top = skills.xp_for_level(50);
    for s in &skills.skills {
        c.skills.xp.insert(s.id.clone(), top);
    }
    for i in 0..skills.relic_slots(c.total_level()) {
        c.kit.relics.push(Item::new(701 + i as u16, 1));
    }
    for f in measure::FISH {
        c.prof.gathered.insert(f, 1);
    }
    for (zone, posts) in coop_sim::lamps::posts() {
        let keys = posts.iter().map(|p| crate::logic::lamps::key(zone, p.id));
        c.lamps.mended.extend(keys);
    }
    let set = crate::logic::named::SetId::NightDoor;
    for p in set.pieces() {
        let slot = p.def.equip_slot().unwrap();
        c.equipment.insert(slot, Item::new(p.def.id, 1));
    }
    let sword = Item {
        upgrades: crate::logic::balance::balance().upgrade.max,
        ..Item::new(101, 1)
    };
    a.stash.add(sword).unwrap();
    for p in crate::logic::named::pieces() {
        a.compendium.items.insert(p.def.id);
    }
    c.sounding.best = 25;
    c.giant.wins = 8;
    c.giant.had.extend(crate::logic::giant::Gift::ALL);
    for k in crate::logic::trials::TrialKind::ALL {
        let best = c.trials.bests.entry(k.key().into()).or_default();
        best.rank = Some(crate::logic::trials::Rank::Gold);
    }
    c.named.dark = crate::logic::dusk::DARKEST;
    for e in &cos::catalog().companions {
        a.cosmetics
            .insert(cos::key_extra(cos::Extra::Companion, &e.id));
    }
    let bond = a.companions.entry("wickling".into()).or_default();
    bond.add(5000);
    for d in DYE_CATALOG {
        if !matches!(d.source, DyeSource::Free | DyeSource::Deed) {
            a.dyes.insert(d.id.into());
        }
    }
    for i in crate::logic::music::Instrument::ALL {
        c.music.instruments.insert(i.key().into());
    }
    c.music.made = 1;
    for s in [Slot::Headgear, Slot::Top, Slot::Bottom, Slot::Cape] {
        c.dyes.insert(s, DYE_CATALOG[3].rgb);
    }
    (a, c, w, world)
}

use coop_protocol::Slot;

fn secret_groups(z: &crate::logic::zone::ZoneDef) -> usize {
    let mut left: BTreeSet<(i32, i32)> = (0..z.height)
        .flat_map(|y| (0..z.width).map(move |x| (x, y)))
        .filter(|(x, y)| z.hidden(*x, *y))
        .collect();
    let mut n = 0;
    while let Some(first) = left.pop_first() {
        n += 1;
        let mut todo = vec![first];
        while let Some((x, y)) = todo.pop() {
            for q in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if left.remove(&q) {
                    todo.push(q);
                }
            }
        }
    }
    n
}

/// What the live ones come to when everything they count has been done.
fn all_live() -> Vec<Note> {
    let mut out = Vec::new();
    for d in DEEDS {
        match d.count {
            Count::Live => out.push(Note::Add(d.id, d.most())),
            Count::Set => {
                out.extend((0..d.most()).map(|i| Note::Thing(d.id, format!("thing{i}"))));
            }
            Count::Save(_) => {}
        }
    }
    out
}

#[test]
fn a_finished_character_has_everything_the_save_can_show() {
    let (mut a, c, w, world) = finished();
    assert!(look(&mut a, &c, &w, &world));
    for d in DEEDS.iter().filter(|d| !measure::META.contains(&d.id)) {
        if let Count::Save(_) = d.count {
            assert_eq!(d.progress(&a), d.most(), "{} can't be finished", d.id);
        }
    }
    let mut c = c;
    count(&mut a, all_live());
    claim(&mut a, &mut c);
    let (done, all) = total(&a);
    assert_eq!(done, all, "all of them, those that count deeds too");
    assert!(!due(&a));
}

/// Counts that come from the world: whoever adds a zone, a waypoint or a hidden passage adds it here.
#[test]
fn needs_match_what_there_is() {
    let world = world();
    let last = |id: &str| deed(id).unwrap().most() as usize;
    for (id, b) in [
        ("all_ruins", Biome::Ruins),
        ("all_crystal", Biome::Crystal),
        ("all_foundry", Biome::Foundry),
        ("all_gale", Biome::Gale),
        ("all_tide", Biome::Tide),
        ("all_dusk", Biome::Dusk),
        ("all_eaves", Biome::Eaves),
    ] {
        let n = world.zones.values().filter(|z| z.biome == b).count();
        assert_eq!(last(id), n, "{id}");
    }
    let lit = world.zones.values().filter(|z| z.waypoint().is_some());
    assert_eq!(last("every_beacon"), lit.count());
    assert_eq!(
        last("wallpaper"),
        world.zones.values().map(secret_groups).sum::<usize>()
    );
    let kinds = crate::logic::minis::mini_kinds().count();
    assert_eq!(last("sleeping_things"), kinds);
    assert_eq!(
        last("first_names"),
        crate::logic::quests::quests().npcs.len()
    );
    assert_eq!(last("jack"), crate::logic::stats::WeaponClass::ALL.len());
    assert_eq!(
        last("one_person_band"),
        crate::logic::music::Instrument::ALL.len()
    );
    assert_eq!(last("one_of_each"), measure::FISH.len());
    assert_eq!(last("its_pockets"), crate::logic::giant::Gift::ALL.len());
    let skills = crate::logic::skills::skills();
    assert_eq!(last("fine_company"), skills.relic_slots(skills.max_total()));
    let signs = world.zones.values().filter(|z| {
        let sign = |o: &crate::logic::zone::ZoneObject| {
            matches!(o.kind, crate::logic::zone::ObjKind::Sign(_))
        };
        z.objects.iter().any(sign)
    });
    assert!(signs.count() >= last("small_print"));
    // Meals: what can be cooked at home and over a fire, without friends or feasts.
    let meals = crate::logic::crafting::recipes()
        .iter()
        .filter(|r| r.id.starts_with("cook_"));
    assert!(meals.count() >= last("larder"));
    // Whoever counts deeds must be able to stop.
    let others = DEEDS.len() - measure::META.len();
    assert!(others >= last("windows"));
    // Alone: the biggest of them never needs one of the group Together.
    let alone = DEEDS.iter().filter(|d| d.group != Group::Together);
    assert!(alone.count() - measure::META.len() >= last("windows"));
    // The shaft of the chimney is as high as it was.
    let shaft = world.zone(body::CHIMNEY).unwrap();
    assert_eq!(shaft.height, 86);
    // Side quests that a lone player can finish, by far.
    let sides = crate::logic::quests::quests().quests.values();
    let sides = sides.filter(|q| q.kind == crate::logic::quests::data::QuestKind::Side);
    assert!(sides.count() >= last("odd_jobs") + 10);
}

/// Every live deed is noted somewhere in the game.
#[test]
fn every_live_deed_has_a_sender() {
    fn read(dir: &Path, out: &mut String) {
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let p = f.path();
            if p.is_dir() {
                read(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push_str(&std::fs::read_to_string(p).unwrap());
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut code = include_str!("body.rs").to_owned() + include_str!("../giant.rs");
    read(&src.join("nodes"), &mut code);
    let code: String = code.split_whitespace().collect();
    for d in DEEDS {
        let ways = ["notes::add(", "notes::thing(", "Note::Add(", "Note::Best("];
        let sent = ways
            .iter()
            .any(|w| code.contains(&format!("{w}\"{}\"", d.id)));
        assert_eq!(sent, !matches!(d.count, Count::Save(_)), "{}", d.id);
    }
}

#[test]
fn coins_stay_small() {
    let (mut a, mut c, w, world) = finished();
    look(&mut a, &c, &w, &world);
    count(&mut a, all_live());
    let before = c.coins;
    let done = claim(&mut a, &mut c);
    let coins = c.coins - before;
    assert_eq!(coins, done.iter().map(Done::coins).sum::<u32>());
    // An hour among the foes of level 10 brings about 6900 (docs/GAMEPLAY.md, "Coins in and out"),
    // and these take the whole game (seven acts: it was 8200 for six).
    assert!((4000..=9000).contains(&coins), "{coins}");
    // What a new character may finish in an evening buys no piece of gear.
    for d in DEEDS.iter().filter(|d| d.steps.len() > 1) {
        let first: u32 = Done {
            num: d.num,
            step: 0,
        }
        .coins();
        assert!(first <= 80, "{}", d.id);
    }
}

fn paid(c: &Character) -> u32 {
    c.coins
}

#[test]
fn a_step_pays_once_whatever_happens() {
    let world = world();
    let w = WorldProgress::default();
    let mut a = Account::default();
    let mut c = Character::new("Ada");
    let run = |a: &mut Account, c: &mut Character| {
        look(a, c, &w, &world);
        ledger::both(a, c, |c, a| claim(a, c))
    };
    count(&mut a, [Note::Add("return_to_sender", 30)]);
    let (a0, c0) = (a.clone(), c.clone());
    let done = run(&mut a, &mut c);
    assert_eq!(done.len(), 2, "{done:?}");
    assert_eq!(paid(&c), 100);
    assert!(run(&mut a, &mut c).is_empty(), "again");
    // A reload.
    let mut a = Account::from_json(&a.to_json()).unwrap();
    let mut c = Character::from_json(&c.to_json()).unwrap();
    assert!(run(&mut a, &mut c).is_empty());
    // Another character of the account.
    let mut b = Character::new("Bo");
    assert!(run(&mut a, &mut b).is_empty());
    assert_eq!(b.coins, 0);
    // Crashed between the two saves, either way round.
    let mut late = a0.clone();
    (late.ledger.id, late.milestones) = (a.ledger.id, a0.milestones.clone());
    let mut mine = c.clone();
    ledger::settle(&mut late, true, &mut [&mut mine]);
    assert_eq!(late.milestones, a.milestones, "the account caught up");
    assert!(run(&mut late, &mut mine).is_empty());
    assert_eq!(paid(&mine), 100);
    let mut old = c0;
    old.ledger = crate::logic::ledger::CharLog {
        last: 0,
        moves: Vec::new(),
        ..c.ledger.clone()
    };
    let mut acct = a.clone();
    ledger::settle(&mut acct, true, &mut [&mut old]);
    assert_eq!(paid(&old), 100, "the character caught up");
    assert!(run(&mut acct, &mut old).is_empty());
    assert_eq!(paid(&old), 100);
}

/// What 0.2.0 leaves of an account it has saved: no counters, no dyes, titles or looks it doesn't
/// know. The milestones stay.
fn through_an_old_game(a: &Account) -> Account {
    let mut v: serde_json::Value = serde_json::from_str(&a.to_json()).unwrap();
    v["account"].as_object_mut().unwrap().remove("deeds");
    let mut a = Account::from_json(&v.to_string()).unwrap();
    a.dyes
        .retain(|d| crate::logic::cosmetics::dye(d).unwrap().source != DyeSource::Deed);
    a.titles.retain(|t| source_of_title(t).is_none());
    a.cosmetics.retain(|k| look_source(k).is_none());
    a
}

fn source_of_title(t: &str) -> Option<u16> {
    let title = |g: &Gift| matches!(g, Gift::Title(id) if *id == t);
    let d = DEEDS
        .iter()
        .find(|d| d.steps.iter().any(|s| s.gifts.iter().any(title)));
    d.map(|d| d.num)
}

#[test]
fn a_visit_to_an_older_game_costs_counters_and_nothing_else() {
    let (mut a, mut c, w, world) = finished();
    look(&mut a, &c, &w, &world);
    count(&mut a, all_live());
    claim(&mut a, &mut c);
    cos::claim_earned(&mut a, &c);
    let coins = c.coins;
    assert!(a.dyes.contains("paprika") && a.titles.contains("elsewhere"));
    assert!(a.cosmetics.contains("item/headgear_56"));
    let mut b = through_an_old_game(&a);
    assert!(b.deeds.is_empty() && !b.dyes.contains("paprika"));
    assert!(due(&b), "the dyes and titles are missing");
    look(&mut b, &c, &w, &world);
    assert!(claim(&mut b, &mut c).is_empty(), "nothing is done twice");
    cos::claim_earned(&mut b, &c);
    assert_eq!(c.coins, coins);
    assert_eq!(
        (&b.dyes, &b.titles, &b.cosmetics),
        (&a.dyes, &a.titles, &a.cosmetics)
    );
    assert!(!due(&b));
    // Half-way ones: a live counter starts at the step that is known to be done.
    let mut a = Account::default();
    count(&mut a, [Note::Add("not_there", 60)]);
    claim(&mut a, &mut Character::new("Ada"));
    let mut b = through_an_old_game(&a);
    let d = deed("not_there").unwrap();
    assert_eq!((d.done(&b), d.progress(&b), d.next(&b)), (1, 10, 1));
    count(&mut b, [Note::Add("not_there", 5)]);
    assert_eq!(d.progress(&b), 15, "and goes on from there");
}

#[test]
fn counting_keeps_the_best_and_stops_at_the_top() {
    let mut a = Account::default();
    assert!(count(
        &mut a,
        [Note::Best("bounce", 7), Note::Best("bounce", 3)]
    ));
    assert_eq!(a.deeds["bounce"], 7);
    assert!(!count(
        &mut a,
        [Note::Best("bounce", 7), Note::Add("nobody", 1)]
    ));
    assert!(count(&mut a, [Note::Add("worn_soles", u32::MAX)]));
    assert_eq!(a.deeds["worn_soles"], 50_000);
    assert!(
        !count(&mut a, [Note::Add("worn_soles", 50)]),
        "nothing to save"
    );
    let kinds = |n| (0..n).map(|i| Note::Thing("jack", format!("k{i}")));
    assert!(count(&mut a, kinds(3)) && !count(&mut a, kinds(3)));
    let d = deed("jack").unwrap();
    assert_eq!(d.progress(&a), 3);
    count(&mut a, kinds(40));
    assert_eq!(d.progress(&a), 14, "no more keys than it needs");
}

#[test]
fn what_an_alt_has_not_done_takes_nothing_back() {
    let (mut a, vet, w, world) = finished();
    look(&mut a, &vet, &w, &world);
    let was = a.deeds.clone();
    let new = Character::new("New");
    assert!(!look(&mut a, &new, &WorldProgress::default(), &world));
    assert_eq!(a.deeds, was);
}

#[test]
fn markers_are_read_as_they_are_written() {
    assert_eq!(marker("jack", 2), "deed/jack/3");
    let (d, i) = read_marker("deed/jack/3").unwrap();
    assert_eq!((d.id, i), ("jack", 2));
    for bad in [
        "deed/jack/4",
        "deed/jack/0",
        "deed/jack/03",
        "deed/x/1",
        "jack/1",
        "zones_3",
    ] {
        assert!(read_marker(bad).is_none(), "{bad}");
    }
    let ids = crate::logic::compendium::MILESTONES.iter();
    assert!(ids.clone().all(|m| !m.id.starts_with("deed/")));
}

#[test]
fn the_tracked_line_goes_when_it_is_done() {
    let mut a = Account::default();
    let mut c = Character::new("Ada");
    assert_eq!(tracked_line(&a, &c), None);
    c.deed = Some("not_there".into());
    count(&mut a, [Note::Add("not_there", 4)]);
    assert_eq!(
        tracked_line(&a, &c).as_deref(),
        Some("Deed: Not There 4/10")
    );
    c.deed = Some("own_goal".into());
    assert_eq!(tracked_line(&a, &c), None, "shuttered");
    c.deed = Some("fair_swap".into());
    assert_eq!(tracked_line(&a, &c).as_deref(), Some("Deed: A Fair Swap"));
    count(&mut a, [Note::Add("fair_swap", 1)]);
    claim(&mut a, &mut c);
    assert_eq!(tracked_line(&a, &c), None, "done");
    c.deed = Some("from_a_newer_game".into());
    assert_eq!(tracked_line(&a, &c), None);
}

// -- what is said -----------------------------------------------------------------------------------

fn one(id: &str, step: usize) -> Done {
    Done {
        num: deed(id).unwrap().num,
        step,
    }
}

#[test]
fn two_lines_and_then_one_for_the_rest() {
    let mut h = Herald::default();
    let said = h.done(
        5.0,
        vec![
            one("fair_swap", 0),
            one("not_there", 1),
            one("jack", 0),
            one("larder", 0),
        ],
    );
    assert_eq!(
        said,
        [
            "Deed: A Fair Swap. 40 coins",
            "Deed: Not There (2 of 3). 80 coins"
        ]
    );
    assert!(h.done(6.0, vec![one("master", 0)]).is_empty());
    assert_eq!(h.tick(7.0), None);
    assert_eq!(
        h.tick(16.0).as_deref(),
        Some("3 more steps done (+330 coins). See Deeds.")
    );
    assert_eq!(h.tick(40.0), None);
    assert_eq!(
        h.done(41.0, vec![one("colossus", 0)]).len(),
        1,
        "a new spell"
    );
}

#[test]
fn an_old_save_is_one_line() {
    let (mut a, mut c, w, world) = finished();
    look(&mut a, &c, &w, &world);
    let done = claim(&mut a, &mut c);
    let line = herald::already(&done).unwrap();
    assert!(line.ends_with("See Deeds.") && line.len() < 70, "{line}");
    let n: usize = line.split(' ').next().unwrap().parse().unwrap();
    assert_eq!(n, total(&a).0, "what the page's header says");
    let begun = DEEDS.iter().filter(|d| d.done(&a) > 0).count();
    let part = begun - n;
    assert!(
        part == 0 || line.contains(&format!(", {part} more in part")),
        "{line}"
    );
    assert_eq!(
        herald::already(&[one("not_there", 0), one("not_there", 1)]).unwrap(),
        "Yours already in part: Not There (+100 coins). See Deeds."
    );
    assert_eq!(herald::already(&[]), None);
    assert_eq!(
        herald::already(&[one("master", 0)]).as_deref(),
        Some("Yours already: Master of Something (+300 coins). See Deeds.")
    );
}

#[test]
fn a_friend_is_heard_of_for_the_big_ones_and_not_too_often() {
    let of = |id: &str, step| herald::friend_line("Ada", deed(id).unwrap().num, step);
    assert_eq!(
        of("long_way_down", 2).as_deref(),
        Some("Ada: The Long Way Down (3 of 7)")
    );
    assert_eq!(
        of("long_way_down", 6).as_deref(),
        Some("Ada: The Long Way Down")
    );
    assert_eq!(of("fair_swap", 0), None, "a small one");
    assert_eq!(of("long_way_down", 7), None, "no such step");
    assert_eq!(herald::friend_line("Ada", 60_000, 0), None);
    let mut h = Heard::default();
    let shown = (0..200).filter(|i| h.may(f64::from(*i) * 0.1)).count();
    assert_eq!(shown, herald::FRIEND_LINES);
    assert!(h.may(120.0));
}

// -- the body ---------------------------------------------------------------------------------------

fn at(x: f32, y: f32) -> Now<'static> {
    Now {
        dt: 1.0 / 60.0,
        zone: "somewhere",
        biome: Biome::Ruins,
        feet: V2::new(x * TILE, y * TILE),
        vel: V2::ZERO,
        steer: 0.0,
        on_floor: false,
        wall: false,
        swimming: false,
        depth: 0.0,
        push: 0.0,
        lift: 0.0,
        facing: 1,
        jumped: false,
        kicked: false,
        air_jumped: false,
        wall_jumped: false,
        dashed: false,
        bounced: None,
        sitting: false,
        alive: true,
    }
}

/// Feeds the body until something is noted, at most `n` ticks.
fn play(b: &mut Body, n: usize, f: impl Fn(usize) -> Now<'static>) -> Vec<Note> {
    (0..n).flat_map(|i| b.tick(&f(i))).collect()
}

#[test]
fn walls_and_tricks_count_until_one_lands() {
    let mut b = Body::default();
    let hop = |b: &mut Body| {
        b.tick(&Now {
            wall_jumped: true,
            ..at(0.0, 0.0)
        })
    };
    for _ in 0..4 {
        hop(&mut b);
    }
    b.tick(&Now {
        on_floor: true,
        ..at(0.0, 0.0)
    });
    assert_eq!(hop(&mut b), [Note::Best("no_floor", 1)], "from the start");
    b.tick(&Now {
        air_jumped: true,
        ..at(0.0, 0.0)
    });
    let got = b.tick(&Now {
        dashed: true,
        ..at(0.0, 0.0)
    });
    assert_eq!(got, [Note::Add("repertoire", 1)]);
    assert!(
        b.tick(&Now {
            dashed: true,
            ..at(0.0, 0.0)
        })
        .is_empty(),
        "once a flight"
    );
}

#[test]
fn bounces_need_a_second_one() {
    let mut b = Body::default();
    let hop = |b: &mut Body, swing: u32| {
        b.tick(&Now {
            bounced: Some(swing),
            ..at(0.0, 0.0)
        })
    };
    assert!(hop(&mut b, 1).is_empty());
    assert!(hop(&mut b, 1).is_empty(), "the same slash on a second foe");
    assert_eq!(hop(&mut b, 2), [Note::Best("bounce", 2)]);
    b.tick(&Now {
        on_floor: true,
        ..at(0.0, 0.0)
    });
    assert!(hop(&mut b, 3).is_empty());
}

#[test]
fn seconds_in_the_air_count_in_the_plumbless() {
    let mut b = Body::default();
    let up = |_| Now {
        biome: Biome::Dusk,
        ..at(0.0, 0.0)
    };
    let got = play(&mut b, 305, up);
    assert_eq!(got.last(), Some(&Note::Best("hang_time", 5)));
    let mut b = Body::default();
    let touches = |i| Now {
        wall: i % 200 == 0,
        ..up(i)
    };
    let most = play(&mut b, 600, touches);
    assert!(!most.contains(&Note::Best("hang_time", 4)));
    let elsewhere = play(&mut Body::default(), 600, |_| at(0.0, 0.0));
    assert!(elsewhere.is_empty());
}

#[test]
fn falls_are_measured_from_where_they_began() {
    // A third of a tile a tick.
    let fall = |i: usize| Now {
        vel: V2::new(0.0, 300.0),
        ..at(0.0, i as f32 * 0.3)
    };
    let mut b = Body::default();
    assert_eq!(play(&mut b, 100, fall), [Note::Add("quicker_down", 1)]);
    let mut b = Body::default();
    let into_water = |i: usize| Now {
        swimming: i > 45,
        ..fall(i)
    };
    assert_eq!(play(&mut b, 60, into_water), [Note::Add("soft_landing", 1)]);
    let short = |i: usize| Now {
        swimming: i > 30,
        ..fall(i)
    };
    assert!(
        play(&mut Body::default(), 40, short).is_empty(),
        "nine tiles"
    );
    let ledges = |i: usize| Now {
        on_floor: i.is_multiple_of(40),
        ..fall(i)
    };
    assert!(
        !play(&mut Body::default(), 100, ledges)
            .iter()
            .any(|n| n.id() == "quicker_down")
    );
    // (Going through a door is no fall.)
    let far = |i: usize| Now {
        vel: V2::new(0.0, 300.0),
        ..at(0.0, i as f32 * 20.0)
    };
    assert!(play(&mut Body::default(), 10, far).is_empty());
}

#[test]
fn the_wind_has_to_be_against_one() {
    let dash = |push: f32| Now {
        dashed: true,
        biome: Biome::Gale,
        push,
        ..at(0.0, 0.0)
    };
    assert!(Body::default().tick(&dash(150.0)).is_empty(), "with it");
    assert_eq!(
        Body::default().tick(&dash(-150.0)),
        [Note::Add("against_wind", 1)]
    );
    assert!(Body::default().tick(&dash(0.0)).is_empty());
}

#[test]
fn the_chimney_is_climbed_from_the_bottom_and_unhurt() {
    let climb = |hurt: bool| {
        let mut b = Body::default();
        let mut got = Vec::new();
        for i in 0..160 {
            let y = 80.0 - i as f32 * 0.5;
            got.extend(b.tick(&Now {
                zone: body::CHIMNEY,
                on_floor: i == 0,
                ..at(10.0, y)
            }));
            if hurt && i == 80 {
                b.hurt();
            }
        }
        got
    };
    assert_eq!(climb(false), [Note::Add("chimney", 1)]);
    assert!(climb(true).is_empty());
    let from_the_middle = |i: usize| Now {
        zone: body::CHIMNEY,
        on_floor: i == 0,
        ..at(10.0, 40.0 - i as f32 * 0.5)
    };
    assert!(play(&mut Body::default(), 80, from_the_middle).is_empty());
}

#[test]
fn a_ledge_is_left_at_the_last_moment() {
    let leap = |after: usize| {
        let mut b = Body::default();
        let stand = Now {
            on_floor: true,
            ..at(3.0, 3.0)
        };
        b.tick(&stand);
        b.shook(stand.feet);
        play(&mut b, 60, |i| Now {
            on_floor: i < after,
            jumped: i == after,
            ..stand
        })
    };
    assert!(leap(5).is_empty(), "too soon");
    assert_eq!(leap(26), [Note::Add("last_one_off", 1)]);
    assert!(leap(50).is_empty(), "it was gone");
}

#[test]
fn dust_is_left_with_the_last_of_its_light() {
    // A ledge of dust whose light goes after a second; a jump `after` so many ticks.
    let leap = |after: usize| {
        let mut b = Body::default();
        let mut got = Vec::new();
        for i in 0..90 {
            let left = 1.0 - i as f32 / 60.0;
            let now = Now {
                on_floor: i < after && left > 0.0,
                jumped: i == after,
                biome: Biome::Eaves,
                ..at(3.0, 3.0)
            };
            got.extend(b.tick(&now));
            got.extend(b.on_dust(&now, (left > 0.0).then_some(left), false));
        }
        got
    };
    assert!(leap(15).is_empty(), "too soon");
    assert_eq!(leap(45), [Note::Add("last_of_light", 1)]);
    assert_eq!(leap(63), [Note::Add("last_of_light", 1)], "just gone");
    assert!(leap(80).is_empty(), "falling already");
}

#[test]
fn a_crossing_counts_when_a_friend_held_the_lamp() {
    let cross = |ticks: usize, minded: bool| {
        let mut b = Body::default();
        let mut got = Vec::new();
        for i in 0..ticks + 30 {
            let on = i < ticks;
            let now = Now {
                on_floor: true,
                ..at(i as f32 * 0.1, 0.0)
            };
            got.extend(b.tick(&now));
            got.extend(b.on_dust(&now, on.then_some(9.0), on && minded));
        }
        got
    };
    assert_eq!(cross(120, true), [Note::Add("minding_it", 1)]);
    assert!(cross(120, false).is_empty(), "alone");
    assert!(cross(40, true).is_empty(), "a step on it");
}

#[test]
fn soles_wear_and_sitting_takes_its_time() {
    let mut b = Body::default();
    let run = |i: usize| Now {
        on_floor: true,
        steer: 1.0,
        vel: V2::new(0.15 * TILE * 60.0, 0.0),
        ..at(i as f32 * 0.15, 0.0)
    };
    let got = play(&mut b, 700, run);
    assert_eq!(got, vec![Note::Add("worn_soles", body::LOT); 2]);
    // Standing on a platform or a belt, or pushed along by the wind.
    let carried = |i: usize| Now {
        steer: 0.0,
        vel: V2::ZERO,
        ..run(i)
    };
    assert!(play(&mut Body::default(), 1400, carried).is_empty());
    let blown = |i: usize| Now {
        steer: 0.0,
        ..run(i)
    };
    assert!(play(&mut Body::default(), 1400, blown).is_empty());
    // Running along a belt that is as fast again: the half that is ours.
    let helped = |i: usize| Now {
        vel: V2::new(0.075 * TILE * 60.0, 0.0),
        ..run(i)
    };
    assert_eq!(play(&mut Body::default(), 700, helped).len(), 1);
    let sit = |_| Now {
        sitting: true,
        on_floor: true,
        dt: 1.0,
        ..at(0.0, 0.0)
    };
    assert_eq!(
        play(&mut Body::default(), 400, sit),
        [Note::Add("nowhere_to_be", 1)]
    );
    let restless = |i: usize| Now {
        sitting: !i.is_multiple_of(100),
        ..sit(i)
    };
    assert!(play(&mut Body::default(), 400, restless).is_empty());
}

/// docs/DEEDS.md has the list: `DEEDS_WRITE=1 cargo test -p coop-client --lib deeds::tests::the_docs`
/// writes it anew.
#[test]
fn the_docs_have_every_deed() {
    use std::fmt::Write;
    const OPEN: &str = "<!-- deeds: written by a test, see \"Adding a deed\" -->\n";
    const SHUT: &str = "<!-- /deeds -->";
    let mut list = String::new();
    for g in Group::ALL {
        let of = DEEDS.iter().filter(|d| d.group == g);
        write!(
            list,
            "\n### {} ({})\n\n| No. | Deed | What to do | Steps and what they bring | Counted |\n| --- | --- | --- | --- | --- |\n",
            g.name(),
            of.clone().count()
        )
        .unwrap();
        for d in of {
            let steps: Vec<String> = d
                .steps
                .iter()
                .map(|s| {
                    let gifts: Vec<String> = s.gifts.iter().map(|g| g.describe()).collect();
                    let friends = if s.big { ", friends hear" } else { "" };
                    format!("{}: {}{friends}", s.need, gifts.join(", "))
                })
                .collect();
            let how = match d.count {
                Count::Save(_) => "from the save, also what was before",
                Count::Live => "in play, from version 0.3",
                Count::Set => "in play, from version 0.3 (different ones)",
            };
            let riddle = d
                .riddle
                .map_or(String::new(), |r| format!(" *Riddle: {r}*"));
            writeln!(
                list,
                "| {} | **{}** `{}` | {}{riddle} | {} | {how} |",
                d.num,
                d.name,
                d.id,
                d.goal,
                steps.join("; ")
            )
            .unwrap();
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/DEEDS.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let from = text.find(OPEN).expect("the marker") + OPEN.len();
    let to = text.find(SHUT).expect("the end marker");
    let want = format!("{}{list}\n{}", &text[..from], &text[to..]);
    if std::env::var_os("DEEDS_WRITE").is_some() {
        std::fs::write(&path, &want).unwrap();
    } else {
        assert!(text == want, "docs/DEEDS.md is out of date: DEEDS_WRITE=1");
    }
}
