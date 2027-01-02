//! Golden saves: the character, account, world-progress and settings files written by
//! older builds (`tests/fixtures/saves/<commit>/`, produced by running each commit's own save
//! code: `fixtures/saves/README.md`) must load in this build without losing anything. A field
//! the old file had must come back with the same value after loading and saving again, except
//! the documented migrations listed in `MIGRATED`.

use std::path::{Path, PathBuf};

use coop_client::logic::account::Account;
use coop_client::logic::character::Character;
use coop_client::logic::items::Item;
use coop_client::logic::prefs::Settings;
use coop_client::logic::world::WorldProgress;
use serde_json::Value;

/// The builds the fixtures come from, oldest first (074fdc8: the first build that writes
/// character save v5 and runs; 0907971: release 0.1.0).
const COMMITS: [&str; 7] = [
    "074fdc8", "b1f64e6", "2ceb930", "0190feb", "a836e30", "4d460b1", "0907971",
];

/// Release 0.1.0: it has all that came after the others, so far unused.
const RELEASE: &str = "0907971";

/// Those that keep companions' bonds, names and looks.
const BONDS: [&str; 2] = ["4d460b1", "0907971"];

/// Paths (prefixes) that newer builds rewrite on purpose: the look (old single "Face" part
/// became eyes + mouth + brows, `logic/cosmetics.rs`), and the key bindings' table (new
/// actions get their defaults; existing bindings are compared through `Settings`).
const MIGRATED: [&str; 2] = ["character.appearance", "controls"];

fn dir(c: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/saves")
        .join(c)
}

fn read(c: &str, f: &str) -> String {
    std::fs::read_to_string(dir(c).join(f)).unwrap_or_else(|e| panic!("{c}/{f}: {e}"))
}

/// Every leaf of `old` (path -> value) must be in `new` with the same value.
fn lost(old: &Value, new: &Value, path: &str, out: &mut Vec<String>) {
    if MIGRATED
        .iter()
        .any(|m| path == *m || path.starts_with(&format!("{m}.")))
    {
        return;
    }
    match old {
        Value::Object(m) => {
            for (k, v) in m {
                let p = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match new.get(k) {
                    Some(n) => lost(v, n, &p, out),
                    None if v.is_null() => {}
                    None => out.push(format!("{p}: missing (was {v})")),
                }
            }
        }
        Value::Array(a) => match new.as_array() {
            Some(b) if a.len() == b.len() => {
                for (i, (x, y)) in a.iter().zip(b).enumerate() {
                    lost(x, y, &format!("{path}[{i}]"), out);
                }
            }
            // A set that gained entries (looks unlocked from owned gear are recomputed on
            // load): nothing of the old one may be missing.
            Some(b) if a.len() < b.len() => {
                for x in a {
                    if !b.contains(x) {
                        out.push(format!("{path}: lost {x}"));
                    }
                }
            }
            _ => out.push(format!("{path}: {old} -> {new}")),
        },
        Value::Number(x) => {
            let same = match (x.as_f64(), new.as_f64()) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-6,
                _ => false,
            };
            if !same {
                out.push(format!("{path}: {old} -> {new}"));
            }
        }
        _ => {
            if old != new {
                out.push(format!("{path}: {old} -> {new}"));
            }
        }
    }
}

fn json(s: &str) -> Value {
    serde_json::from_str(s).expect("valid json")
}

#[test]
fn every_golden_character_loads_without_loss() {
    for c in COMMITS {
        let old = read(c, "character.json");
        let ch = Character::from_json(&old).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(ch.name, "Golden Hand", "{c}");
        assert_eq!(ch.coins, 4321, "{c}");
        assert!(ch.skill_level("thornblade") > 1, "{c}: weapon skill lost");
        assert!(ch.healing_potions() >= 5, "{c}: potions lost");
        assert!(ch.bosses_defeated.contains("lantern_colossus"), "{c}");
        // Fields newer than the file come back at their defaults.
        assert!(
            ch.econ.bought.is_empty(),
            "{c}: Haggling ledger not defaulted"
        );
        assert_eq!(
            ch.trials,
            Default::default(),
            "{c}: trial records not defaulted"
        );
        let new = ch.to_json();
        let mut out = Vec::new();
        lost(&json(&old), &json(&new), "", &mut out);
        assert!(
            out.is_empty(),
            "{c}: character lost data:\n{}",
            out.join("\n")
        );
        // And it loads the same again.
        assert_eq!(Character::from_json(&new).unwrap(), ch, "{c}: not stable");
    }
}

/// Ranged weapons added items, three skills and their trees, no field: a character that wields
/// one, trained and specced, survives saving and loading, on top of every old save.
#[test]
fn ranged_weapons_and_skills_round_trip() {
    use coop_client::logic::skills::skills;
    use coop_client::logic::stats::WeaponClass;
    use coop_protocol::{EquipSlot, Slot};
    for commit in COMMITS {
        for (def, skill, class) in [
            (1451, "quickstring", WeaponClass::Bow),
            (1455, "windlass", WeaponClass::Arbalest),
            (1462, "skipstone", WeaponClass::Sling),
        ] {
            let mut ch = Character::from_json(&read(commit, "character.json")).unwrap();
            ch.skills
                .xp
                .insert(skill.into(), skills().xp_for_level(skills().max_level));
            ch.skills.auto_spend(skill);
            let mut it = Item::new(def, 1);
            (it.ilvl, it.upgrades) = (30, 3);
            ch.equipment.insert(EquipSlot::Weapon, it);
            // (The look of what you wear is yours; loading writes that down.)
            let look = Item::new(def, 1).def().unwrap().visual.unwrap();
            ch.owned_looks.insert(look);
            let text = ch.to_json();
            assert_eq!(
                json(&text)["version"],
                json(&read(commit, "character.json"))["version"]
            );
            let back = Character::from_json(&text).unwrap();
            assert_eq!(back, ch, "{commit}: {skill}");
            assert_eq!(back.wielded(), Some(class));
            assert!(back.bonuses().combo_extra > 0, "{skill}: its tree applies");
            assert!(back.owns_look(Slot::Weapon, look.1));
        }
    }
    // Bought ranged looks stay in the account; nonsense doesn't.
    let mut a = Account::from_json(&read(COMMITS[4], "account.json")).unwrap();
    a.looks.insert((Slot::Weapon, 34));
    a.looks.insert((Slot::Weapon, 200));
    let b = Account::from_json(&a.to_json()).unwrap();
    assert!(b.looks.contains(&(Slot::Weapon, 34)));
    assert!(!b.looks.contains(&(Slot::Weapon, 200)));
}

/// The same for the focuses (three items a tier, three skills, no field of their own).
#[test]
fn focuses_and_magic_skills_round_trip() {
    use coop_client::logic::items::Item;
    use coop_client::logic::skills::skills;
    use coop_client::logic::stats::WeaponClass;
    use coop_protocol::{EquipSlot, Slot};
    for commit in COMMITS {
        for (def, skill, class) in [
            (1466, "mothlight", WeaponClass::Wisplamp),
            (1470, "threadwork", WeaponClass::Spindle),
            (1480, "smoulder", WeaponClass::Censer),
        ] {
            let mut ch = Character::from_json(&read(commit, "character.json")).unwrap();
            ch.skills
                .xp
                .insert(skill.into(), skills().xp_for_level(skills().max_level));
            ch.skills.auto_spend(skill);
            let mut it = Item::new(def, 1);
            (it.ilvl, it.upgrades) = (30, 3);
            ch.equipment.insert(EquipSlot::Weapon, it);
            let look = Item::new(def, 1).def().unwrap().visual.unwrap();
            ch.owned_looks.insert(look);
            let text = ch.to_json();
            assert_eq!(
                json(&text)["version"],
                json(&read(commit, "character.json"))["version"]
            );
            let back = Character::from_json(&text).unwrap();
            assert_eq!(back, ch, "{commit}: {skill}");
            assert_eq!(back.wielded(), Some(class));
            assert!(
                back.bonuses().glow_cool_pct > 0,
                "{skill}: its tree applies"
            );
            assert!(back.owns_look(Slot::Weapon, look.1));
        }
    }
    // Bought looks of focuses stay in the account.
    let mut a = Account::from_json(&read(COMMITS[4], "account.json")).unwrap();
    a.looks.insert((Slot::Weapon, 58));
    a.looks.insert((Slot::Weapon, 74));
    let b = Account::from_json(&a.to_json()).unwrap();
    assert!(b.looks.contains(&(Slot::Weapon, 58)) && b.looks.contains(&(Slot::Weapon, 74)));
}

/// Kept worlds added the character's id and the journal of goods between it and a server
/// (`coop.id`, `coop.custody`): old saves have neither, a trade pending in one stays pending, and
/// what is on its way survives saving and loading.
#[test]
fn goods_on_their_way_round_trip_on_every_old_save() {
    use coop_client::logic::custody::{Here, Keys, Open, Saved, ask};
    use coop_client::logic::items::Item;
    use coop_protocol::{HostPublic, Place, StoreInfo, StoreOp, StoreState};
    for c in COMMITS {
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        assert_eq!((ch.coop.id, &ch.coop.custody), (0, &Default::default()));
        let trades = ch.coop.trades.clone();
        ch.coop.id = u64::MAX;
        let here = Here {
            info: StoreInfo {
                state: StoreState::Kept,
                world_id: u64::MAX - 1,
                server_id: 9,
                since: 1,
            },
            proven: Some(Keys {
                server: HostPublic([1; 32]),
                world: HostPublic([255; 32]),
            }),
        };
        let slot = (0..ch.bag.len())
            .find(|i| ch.bag.get(*i).is_some())
            .unwrap();
        let give = [(slot, ch.bag.get(slot).cloned().unwrap())];
        let op = StoreOp::Put {
            to: Place::Shared("chest".into()),
            tag: "gift".into(),
            note: String::new(),
        };
        let req = ask(&mut ch, &here, "w", 7, &give, 21, op, 5).unwrap();
        ch.coop.custody.saved.push(Saved {
            world: u64::MAX - 1,
            id: 12,
            world_key: Some(HostPublic([255; 32])),
        });
        ch.coop.custody.owed.push(Item::new(901, 2));
        let back = Character::from_json(&ch.to_json()).unwrap();
        assert_eq!(back, ch, "{c}");
        assert_eq!(back.coins, 4300, "{c}");
        assert_eq!(back.coop.trades, trades, "{c}");
        let Open { req: again, .. } = &back.coop.custody.open[0];
        assert_eq!(*again, req, "{c}: must be sent again exactly as it was");
    }
}

/// The logs of moves between a character and the account (`ledger` in both): old saves have
/// none and look the same when saved again, and a pair that has them round trips and is settled.
#[test]
fn stash_logs_start_empty_and_round_trip_on_every_old_save() {
    use coop_client::logic::ledger::{Report, begin, both, settle};
    for commit in COMMITS {
        let mut a = Account::from_json(&read(commit, "account.json")).unwrap();
        let mut c = Character::from_json(&read(commit, "character.json")).unwrap();
        assert!(a.ledger.is_empty() && c.ledger.is_empty(), "{commit}");
        assert!(!a.to_json().contains("\"ledger\""), "{commit}");
        assert!(!c.to_json().contains("\"ledger\""), "{commit}");
        let r = settle(&mut a, true, &mut [&mut c]);
        assert!(r.new_id && r.loud.is_empty() && r.chars.is_empty());
        assert!(begin(&mut a, &mut c));
        let mut behind = a.clone();
        let slot = c.bag.iter().next().unwrap().0;
        both(&mut a, &mut c, |c, a| {
            a.deposit(c, slot).unwrap();
            a.deposit_coins(c, 21);
            a.dyes.insert("crimson".into());
        });
        let a2 = Account::from_json(&a.to_json()).unwrap();
        let mut c2 = Character::from_json(&c.to_json()).unwrap();
        assert_eq!((&a2, &c2), (&a, &c), "{commit}");
        assert_eq!((c2.coins, a2.stash_coins), (4300, 798), "{commit}");
        let r = settle(&mut behind, true, &mut [&mut c2]);
        assert!(r.loud.is_empty() && behind.dyes.contains("crimson"));
        assert_eq!((&behind.stash, &c2), (&a.stash, &c), "{commit}");
        assert_eq!(settle(&mut behind, true, &mut [&mut c2]), Report::default());
    }
}

/// Wick's training weapon (`quests.training_weapon`, a defaulted field): every older character
/// that has the first quest behind it can still take one, and only one.
#[test]
fn old_characters_can_still_take_the_training_weapon() {
    use coop_client::logic::gift;
    use coop_client::logic::quests::{quests, state::FIRST_QUEST};
    for commit in COMMITS {
        let old = read(commit, "character.json");
        assert!(
            commit == RELEASE || !old.contains("training_weapon"),
            "{commit}"
        );
        let mut ch = Character::from_json(&old).unwrap();
        assert_eq!(ch.quests.training_weapon, None, "{commit}");
        ch.quests.mark_done(quests(), FIRST_QUEST);
        let mut ch = Character::from_json(&ch.to_json()).unwrap();
        assert!(gift::waiting(&ch.quests), "{commit}");
        let had = ch.bag.count_of(134);
        gift::take(&mut ch, 134).unwrap();
        let back = Character::from_json(&ch.to_json()).unwrap();
        assert_eq!(back, ch, "{commit}");
        assert_eq!(back.quests.training_weapon, Some(134), "{commit}");
        assert!(!gift::waiting(&back.quests), "{commit}");
        let held = back.equipment.values().filter(|it| it.def == 134).count() as u32;
        assert_eq!(back.bag.count_of(134) + held, had + 1, "{commit}");
    }
}

/// The three ranged and the three magic skills start at level 1 and add 6 to everyone's Total;
/// the thresholds moved by as much, so an old save keeps the relic slots it had.
#[test]
fn old_saves_keep_their_relic_slots() {
    use coop_client::logic::skills::skills;
    let cat = skills();
    let new = [
        "quickstring",
        "windlass",
        "skipstone",
        "mothlight",
        "threadwork",
        "smoulder",
    ];
    for commit in COMMITS {
        let ch = Character::from_json(&read(commit, "character.json")).unwrap();
        assert!(new.iter().all(|s| ch.skill_level(s) == 1), "{commit}");
        // What the build before them made of it: 24 skills, thresholds shifted by 6.
        let before = ch.total_level() - 6;
        let slots = cat
            .relic_slots_by_total
            .iter()
            .filter(|(t, _)| *t == 0 || t + 6 <= before)
            .map(|(_, n)| usize::from(*n))
            .max()
            .unwrap();
        assert_eq!(ch.relic_slots(), slots, "{commit}");
    }
}

#[test]
fn every_golden_account_loads_without_loss() {
    for c in COMMITS {
        let old = read(c, "account.json");
        let a = Account::from_json(&old).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(a.stash_coins, 777, "{c}");
        assert!(a.titles.contains("curio_seeker"), "{c}: title lost");
        let new = a.to_json();
        // (The stash had forty slots; empty ones behind the last thing are none of its contents.)
        let [mut old, new] = [json(&old), json(&new)];
        if let Some(stash) = old["account"]["stash"].as_array_mut() {
            while stash.last().is_some_and(Value::is_null) {
                stash.pop();
            }
            let now = new["account"]["stash"].as_array().unwrap();
            stash.resize(now.len(), Value::Null);
        }
        let mut out = Vec::new();
        lost(&old, &new, "", &mut out);
        assert!(
            out.is_empty(),
            "{c}: account lost data:\n{}",
            out.join("\n")
        );
    }
}

/// Companions: bond, name, colour and accessory are the account's, who is out is the character's.
/// Files from before have nobody, and nothing is made up for them.
#[test]
fn companions_keep_their_bond_name_and_look() {
    use coop_client::logic::companion::bond;
    use coop_client::logic::cosmetic_catalog::{Extra, catalog};
    for c in COMMITS {
        let mut a = Account::from_json(&read(c, "account.json")).unwrap();
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        if !BONDS.contains(&c) {
            assert!(a.companions.is_empty(), "{c}: {:?}", a.companions);
            assert_eq!(ch.appearance.style.companion, 0, "{c}");
            bond::reconcile(&mut a, &mut ch.appearance);
            assert!(a.companions.is_empty(), "{c}: playing it made one up");
            continue;
        }
        let num = |id: &str| {
            let e = catalog().companions.iter().find(|e| e.id == id);
            e.unwrap_or_else(|| panic!("{id} is gone")).num
        };
        let bow = catalog().accessory_by_id("bow").unwrap().num;
        assert_eq!(a.companions.len(), 2);
        let w = bond::record(&a, num("wickling"));
        assert_eq!((w.xp, w.level(), w.name.as_str()), (500, 7, "Pip"));
        assert_eq!((w.colour, w.wears), (2, bow));
        let crab = bond::record(&a, num("potlid_crab"));
        assert_eq!((crab.xp, crab.level(), crab.name.as_str()), (7, 1, ""));
        assert!(bond::owned(&a, num("wickling")).is_some());
        assert!(bond::owned(&a, num("potlid_crab")).is_some());
        assert_eq!(bond::met(&a), 2);
        // The character shows it as the file says, and playing it (which brings the two together)
        // or saving both again changes nothing.
        let st = ch.appearance.style.clone();
        assert_eq!((st.companion, st.companion_name.as_str()), (13, "Pip"));
        assert_eq!(
            (st.companion_colour, st.companion_wears, st.companion_bond),
            (2, bow, 7)
        );
        assert_eq!(
            catalog().extra(Extra::Companion, 13).unwrap().id,
            "wickling"
        );
        let before = a.clone();
        bond::reconcile(&mut a, &mut ch.appearance);
        assert_eq!(
            (&a.companions, &ch.appearance.style),
            (&before.companions, &st)
        );
        let again = Account::from_json(&a.to_json()).unwrap();
        assert_eq!(again.companions, before.companions);
        let again = Character::from_json(&ch.to_json()).unwrap();
        assert_eq!(again.appearance.style, st);
    }
}

/// Instruments: files from before have none, and what is collected comes back after a save.
#[test]
fn old_saves_have_no_instruments_and_new_ones_keep_them() {
    use coop_client::logic::music::wire::Stroke;
    use coop_client::logic::music::{Instrument, MusicSave};
    for c in COMMITS {
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        assert_eq!(ch.music, MusicSave::default(), "{c}");
        ch.music.give(Instrument::Bars);
        assert!(ch.music.give_sheet("mossgate_step"));
        ch.music.learned.insert("mossgate_step".into());
        ch.music.full = true;
        ch.music.last = "bars".into();
        let press = |at, on| Stroke { at, note: 7, on };
        let notes = [press(1.0, true), press(1.5, false)];
        ch.music.keep("Ann", Instrument::Bars, &notes).unwrap();
        let given = ch.music.own[0].clone();
        assert!(ch.music.receive(coop_client::logic::music::OwnTune {
            by: "Bob".into(),
            ..given
        }));
        let again = Character::from_json(&ch.to_json()).unwrap();
        assert_eq!(again.music, ch.music, "{c}");
        assert_eq!((again.music.own.len(), again.music.waiting.len()), (1, 1));
    }
}

#[test]
fn every_golden_world_progress_loads_without_loss() {
    for c in COMMITS {
        let old = read(c, "world.json");
        let p: WorldProgress = serde_json::from_str(&old).unwrap_or_else(|e| panic!("{c}: {e}"));
        assert_eq!(p.last_zone.as_deref(), Some("mossgate_walk"), "{c}");
        assert!(p.discovered.contains("glimmer_hall"), "{c}");
        let new = serde_json::to_string(&p).unwrap();
        let mut out = Vec::new();
        lost(&json(&old), &json(&new), "", &mut out);
        assert!(
            out.is_empty(),
            "{c}: progress lost data:\n{}",
            out.join("\n")
        );
    }
}

/// Hiding one's address was one setting for hosting and joining; each has its own now, and both begin
/// with what it was. (That the page about it had been shown is nothing to keep: there is none.)
fn in_two_choices(settings: &mut serde_json::Value) {
    let Some(online) = settings.get_mut("online").and_then(|o| o.as_object_mut()) else {
        return;
    };
    online.remove("address_explained");
    if let Some(hide) = online.remove("hide_address") {
        online.insert("hide_hosting".into(), hide.clone());
        online.insert("hide_joining".into(), hide);
    }
}

/// Whoever hid their address in release 0.1.0 is not shown by the update, either way.
#[test]
fn an_address_hidden_in_the_release_stays_hidden() {
    let mut old = json(&read(RELEASE, "settings.json"));
    let was = old["online"].as_object_mut().unwrap();
    assert_eq!(
        was.insert("hide_address".into(), true.into()),
        Some(false.into())
    );
    let s = Settings::from_json(&old.to_string());
    assert!(s.online.hide_hosting && s.online.hide_joining);
    let again = Settings::from_json(&s.merge_into_json(&old.to_string()));
    assert_eq!(again.online, s.online);
}

#[test]
fn every_golden_settings_file_loads_without_loss() {
    for c in COMMITS {
        let old = read(c, "settings.json");
        let s = Settings::from_json(&old);
        assert_eq!(s.video.scale, 3, "{c}: window scale lost");
        assert!(
            !s.gameplay.damage_numbers,
            "{c}: damage numbers setting lost"
        );
        assert!(!s.gameplay.chat_bubbles, "{c}: chat bubbles setting lost");
        assert_eq!(s.play.world, "goldworld", "{c}");
        // Every binding of the old file is still bound the same way.
        let mut old_s = json(&old);
        in_two_choices(&mut old_s);
        let new = s.merge_into_json("{}");
        let mut out = Vec::new();
        lost(&old_s, &json(&new), "", &mut out);
        if let (Some(oc), Some(nc)) = (old_s.get("controls"), json(&new).get("controls")) {
            for (action, b) in oc.as_object().into_iter().flatten() {
                match nc.get(action) {
                    Some(n) => lost(b, n, &format!("controls.{action}"), &mut Vec::new()),
                    None => out.push(format!("controls.{action}: missing")),
                }
                if nc.get(action) != Some(b) {
                    out.push(format!("controls.{action}: {b} -> {:?}", nc.get(action)));
                }
            }
        }
        assert!(
            out.is_empty(),
            "{c}: settings lost data:\n{}",
            out.join("\n")
        );
    }
}

/// Challenges added a field to the character and one to the account: files from before load with
/// none, and what is played afterwards survives saving and loading, both files.
#[test]
fn challenges_default_and_round_trip() {
    use coop_client::logic::challenges::{Deed, Known, on_deed, pay, see, shop, unpaid};
    use coop_client::logic::world::WorldDef;
    let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let world = WorldDef::load_dir(&levels).unwrap();
    let day = 20_602;
    for c in COMMITS {
        let old = &json(&read(c, "character.json"))["character"]["challenges"];
        assert!(c == RELEASE || old.is_null(), "{c}");
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        let mut a = Account::from_json(&read(c, "account.json")).unwrap();
        assert_eq!(ch.challenges, Default::default(), "{c}");
        assert_eq!(a.challenges, Default::default(), "{c}");
        let everywhere = WorldProgress {
            discovered: world.zones.keys().cloned().collect(),
            ..Default::default()
        };
        // Two days of sets (and what was begun of them), some of it finished and paid.
        let mut paid = 0;
        for d in [day, day + 1] {
            let known = Known::of(&ch, &everywhere, &world);
            assert!(see(&mut ch.challenges, &known, d, d), "{c}");
            let mut deeds = vec![Deed::AirHit; 40];
            for z in ["rootwound", "mossgate_walk", "echo_pools", "ivy_cistern"] {
                deeds.push(Deed::Zone {
                    id: z.into(),
                    below: true,
                });
            }
            for skill in ["delving", "foraging", "angling", "scrounging"] {
                deeds.push(Deed::Gather {
                    skill: skill.into(),
                    count: 60,
                });
            }
            for skill in ["hearthcraft", "stillwork", "anvilwork"] {
                deeds.push(Deed::Craft {
                    skill: skill.into(),
                    count: 20,
                });
            }
            for (i, deed) in deeds.iter().enumerate() {
                for done in on_deed(&mut ch.challenges, deed, i % 2 == 0, d) {
                    pay(&mut a, &mut ch, &done).unwrap();
                    paid += 1;
                }
            }
        }
        assert!(paid > 0, "{c}: nothing was finished");
        a.challenges.glints += 200;
        shop::buy(&mut a, &mut ch, "title/the_everlit", 3).unwrap();
        shop::buy(&mut a, &mut ch, "dye/wickblue", 3).unwrap();
        let ch2 = Character::from_json(&ch.to_json()).unwrap();
        let a2 = Account::from_json(&a.to_json()).unwrap();
        assert_eq!(ch2, ch, "{c}");
        assert_eq!(a2, a, "{c}");
        assert!(unpaid(&ch2.challenges).is_empty(), "{c}");
        // A save from before `settled`: the ledger still refuses what was paid, and then it is
        // noted.
        let mut v = json(&ch.to_json());
        for sets in ["daily", "weekly"] {
            let sets = v["character"]["challenges"][sets].as_array_mut().unwrap();
            for one in sets
                .iter_mut()
                .flat_map(|s| s["list"].as_array_mut().unwrap())
            {
                assert!(one.as_object_mut().unwrap().remove("settled").is_some());
            }
        }
        let (mut old, mut a3) = (Character::from_json(&v.to_string()).unwrap(), a2.clone());
        let again = unpaid(&old.challenges);
        assert_eq!(again.len(), paid, "{c}");
        for done in &again {
            pay(&mut a3, &mut old, done).unwrap_err();
        }
        assert_eq!(a3, a2, "{c}: paid twice");
        assert_eq!(old, ch, "{c}");
        // The version stays: an older game still opens both files.
        for (new, old) in [
            (ch.to_json(), "character.json"),
            (a.to_json(), "account.json"),
        ] {
            assert_eq!(json(&new)["version"], json(&read(c, old))["version"], "{c}");
        }
    }
}

/// Deeds live in the account's milestones and one defaulted field: every old account and character
/// loads with none counted, is credited once with what its save shows, and nothing of it is paid
/// again after a reload or after an older game has written the file.
#[test]
fn deeds_default_and_are_credited_once() {
    use coop_client::logic::account::ACCOUNT_VERSION;
    use coop_client::logic::character::SAVE_VERSION;
    use coop_client::logic::deeds::{self, DEEDS, herald};
    use coop_client::logic::world::WorldDef;
    assert_eq!((SAVE_VERSION, ACCOUNT_VERSION), (5, 1), "no version bump");
    let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let world = WorldDef::load_dir(&levels).unwrap();
    for c in COMMITS {
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        let mut a = Account::from_json(&read(c, "account.json")).unwrap();
        let w = WorldProgress::from_json(&read(c, "world.json"));
        assert!(a.deeds.is_empty() && ch.deed.is_none(), "{c}");
        // Nothing new is written while there is nothing to write.
        assert!(!ch.to_json().contains("\"deed\""), "{c}");
        assert!(!a.to_json().contains("\"deeds\""), "{c}");
        let coins = ch.coins;
        deeds::look(&mut a, &ch, &w, &world);
        // (The boss of the golden files is noted under a name that the game never writes, so some
        // of them show no whole step: one win is added as the game notes it.)
        let mut done = deeds::claim(&mut a, &mut ch);
        println!("{c}: {done:?}");
        assert!(ch.record_boss_defeat("colossus"), "{c}");
        deeds::look(&mut a, &ch, &w, &world);
        let won = deeds::claim(&mut a, &mut ch);
        assert_eq!(won.len(), 1, "{c}: the old win is credited");
        assert_eq!(won[0].deed().id, "colossus", "{c}");
        done.extend(won);
        let paid: u32 = done.iter().map(|d| d.coins()).sum();
        assert_eq!(ch.coins, coins + paid, "{c}");
        assert!(herald::already(&done).is_some(), "{c}");
        ch.deed = Some("not_there".into());
        // Saved and loaded.
        let (mut a2, mut ch2) = (
            Account::from_json(&a.to_json()).unwrap(),
            Character::from_json(&ch.to_json()).unwrap(),
        );
        assert_eq!((&a2, &ch2), (&a, &ch), "{c}");
        deeds::look(&mut a2, &ch2, &w, &world);
        assert!(!deeds::due(&a2), "{c}");
        assert!(deeds::claim(&mut a2, &mut ch2).is_empty(), "{c}");
        // Release 0.2.0 drops the field it doesn't know and keeps the milestones.
        let mut v = json(&a.to_json());
        v["account"].as_object_mut().unwrap().remove("deeds");
        let mut a3 = Account::from_json(&v.to_string()).unwrap();
        deeds::look(&mut a3, &ch2, &w, &world);
        assert!(deeds::claim(&mut a3, &mut ch2).is_empty(), "{c}");
        assert_eq!(ch2.coins, coins + paid, "{c}");
        let done = |a: &Account| DEEDS.iter().map(|d| d.done(a)).sum::<usize>();
        assert_eq!(done(&a3), done(&a), "{c}");
    }
}

/// The Dead Mile (`Character::haul`): an old character loads without it and is written as before. An older game drops the field and throws the
/// title and the dye out of the account; the gifts come back all the same, none is given twice, and one more first journey is all it is good for.
#[test]
fn what_the_dead_mile_gave_outlives_an_older_game() {
    use coop_client::logic::haul::{DYE, Gift, TITLE};
    use coop_sim::haul::run::Outcome;
    let end = Outcome {
        won: true,
        way: 1.0,
        lamps: 1,
        secs: 700.0,
        falls: 0,
        level: 20,
    };
    for c in COMMITS {
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        let mut a = Account::from_json(&read(c, "account.json")).unwrap();
        a.sync_character(&mut ch);
        let out = ch.to_json();
        assert!(ch.haul.is_empty() && !out.contains("\"haul\""), "{c}");
        for day in 1..=2 {
            let pay = ch.haul.settle(&format!("haul-{day}-14"), &end, 700.0, day);
            // (As the game hands it out.)
            if let Some(key) = pay.unwrap().gift.and_then(Gift::furnishing) {
                ch.lodging.claimed.insert(key.to_owned());
            }
            a.sync_character(&mut ch);
        }
        assert!(a.titles.contains(TITLE) && a.dyes.contains(DYE), "{c}");
        // Through the older game.
        let mut v = json(&ch.to_json());
        assert_eq!(v["version"], json(&out)["version"], "{c}");
        v["character"].as_object_mut().unwrap().remove("haul");
        let mut old = Character::from_json(&v.to_string()).unwrap();
        let mut v = json(&a.to_json());
        for (list, gone) in [("titles", TITLE), ("dyes", DYE)] {
            let list = v["account"][list].as_array_mut().unwrap();
            list.retain(|x| x != gone);
        }
        let mut a = Account::from_json(&v.to_string()).unwrap();
        a.sync_character(&mut old);
        assert!(a.titles.contains(TITLE) && a.dyes.contains(DYE), "{c}");
        let pay = old.haul.settle("haul-9-14", &end, 700.0, 2).unwrap();
        assert!(pay.first_today && pay.gift == Some(Gift::Bell), "{c}");
        let pay = old.haul.settle("haul-a-14", &end, 700.0, 2).unwrap();
        assert!(!pay.first_today && pay.gift.is_none(), "{c}");
    }
}

/// The bestiary added two defaulted fields to the account (`compendium.foes_met`, `compendium.others`):
/// old files look the same when saved again, every foe they have a count of has its page, and what an
/// older game does to a newer file costs nothing that game knows.
#[test]
fn old_accounts_open_a_filled_bestiary() {
    use coop_client::logic::bestiary::{Step, entries};
    for c in COMMITS {
        let old = read(c, "account.json");
        let mut a = Account::from_json(&old).unwrap();
        let out = json(&a.to_json());
        let book = &out["account"]["compendium"];
        assert!(book.get("foes_met").is_none() && book.get("others").is_none());
        for e in entries() {
            let n = e.count(&a.compendium);
            assert_eq!(
                n > 0,
                e.step(&a.compendium) >= Step::Beaten,
                "{c}: {}",
                e.key
            );
        }
        let known = a.compendium.kills.clone();
        a.compendium.meet("glintwing");
        a.compendium.add_kill("ravel");
        // As a game without the book reads and writes it: it has no such fields.
        let mut v = json(&a.to_json());
        let book = v["account"]["compendium"].as_object_mut().unwrap();
        assert!(book.remove("foes_met").is_some() && book.remove("others").is_some());
        let back = Account::from_json(&v.to_string()).unwrap();
        assert_eq!(back.compendium.kills, known, "{c}");
        assert!(back.compendium.foes_met.is_empty());
    }
}

/// Lamps of one's own (`Character::lamps`): an old character loads without them and is written as before; the version stays. An older game reads
/// past them and drops them: posts have to be mended again then, nothing else is lost.
#[test]
fn lamps_of_ones_own_leave_a_save_as_it_was() {
    use coop_client::logic::lamps::{Mine, key};
    for c in COMMITS {
        let mut ch = Character::from_json(&read(c, "character.json")).unwrap();
        let out = ch.to_json();
        assert!(ch.lamps.is_empty() && !out.contains("\"lamps\""), "{c}");
        let k = key("mossgate_walk", 1);
        ch.lamps.mended.insert(k.clone());
        ch.lamps.mine.insert(k, Mine::default());
        let back = Character::from_json(&ch.to_json()).unwrap();
        assert_eq!(back.lamps, ch.lamps, "{c}");
        let mut v = json(&ch.to_json());
        assert_eq!(v["version"], json(&out)["version"], "{c}");
        v["character"].as_object_mut().unwrap().remove("lamps");
        let old = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(json(&old.to_json()), json(&out), "{c}");
    }
}
