use std::collections::BTreeSet;

use super::fight::{self, Blow, Body, Fighter};
use super::source::{self, Known, NamedSave, SOURCES, Source};
use super::*;
use crate::logic::balance::balance;
use crate::logic::character::Character;
use crate::logic::compendium::Compendium;
use crate::logic::enemy_ai::catalog;
use crate::logic::items::{icon_hint, item_def, tooltip};
use crate::logic::math::V2;

const DT: f32 = 1.0 / 60.0;

fn worn(powers: &[Power]) -> Worn {
    Worn::of(
        pieces()
            .iter()
            .filter(|p| powers.contains(&p.power))
            .map(|p| p.def.id),
    )
}

fn set(s: SetId, n: usize) -> Worn {
    // (One weapon at most, as one can wear them.)
    let armour = s.pieces().filter(|p| p.def.weapon_class().is_none());
    let weapon = s
        .pieces()
        .filter(|p| p.def.weapon_class().is_some())
        .take(1);
    Worn::of(armour.chain(weapon).take(n).map(|p| p.def.id))
}

fn body(y: f32, on_floor: bool) -> Body {
    Body {
        feet: V2::new(0.0, y),
        on_floor,
        held: false,
        speed: 0.0,
        busy: false,
        fighting: true,
    }
}

fn blow() -> Blow {
    Blow {
        foe: 1,
        reach: Some(0.5),
        left_pct: 100,
        worth: 1.0,
        ..Blow::default()
    }
}

#[test]
fn a_piece_for_every_class_and_five_sets_one_can_wear() {
    for c in WeaponClass::ALL {
        let n = pieces()
            .iter()
            .filter(|p| p.def.weapon_class() == Some(c))
            .count();
        assert!(n >= 1, "{c:?}");
    }
    let mut looks = BTreeSet::new();
    let mut powers = BTreeSet::new();
    for (i, p) in pieces().iter().enumerate() {
        assert_eq!(p.def.id, FIRST + i as u16);
        assert_eq!(p.icon, format!("gear_named_{}", p.def.id));
        assert!(
            looks.insert(p.def.visual),
            "{}: a look of its own",
            p.def.name
        );
        assert!(
            powers.insert(p.power),
            "{}: an effect of its own",
            p.def.name
        );
        assert!(!p.def.blurb.is_empty() && !p.power.describe().is_empty());
        assert_eq!(item_def(p.def.id).map(|d| d.id), Some(p.def.id));
        assert_eq!(icon_hint(p.def.id), Some(p.icon));
    }
    // The dressing room has every look, from that piece alone.
    let cat = crate::logic::cosmetic_catalog::catalog();
    for p in pieces() {
        let (slot, v) = p.def.visual.unwrap();
        let it = cat
            .item(slot, v)
            .unwrap_or_else(|| panic!("{}: no look", p.def.name));
        assert_eq!(it.name, p.def.name);
        assert_eq!(it.source.item, Some(p.def.id));
        assert!(
            !crate::logic::items::is_gear_look(slot, v),
            "never at Pell's"
        );
    }
    for s in SetId::ALL {
        let slots: BTreeSet<_> = s.pieces().filter_map(|p| p.def.equip_slot()).collect();
        assert_eq!(slots.len(), 4, "{}: four slots", s.name());
        let armour = s.pieces().filter(|p| p.def.weapon_class().is_none());
        assert_eq!(armour.count(), 3, "{}", s.name());
        assert!(set(s, 4).four(s) && set(s, 2).two(s) && !set(s, 3).four(s));
    }
}

#[test]
fn every_piece_has_one_source_that_exists() {
    let ids: BTreeSet<_> = SOURCES.iter().map(|s| s.0).collect();
    assert_eq!(ids.len(), SOURCES.len());
    assert_eq!(ids, pieces().iter().map(|p| p.def.id).collect());
    for (id, src, hint) in SOURCES {
        assert!(hint.len() > 20, "{id}");
        match src {
            Source::Boss(k) => assert!(catalog().by_name(k).is_some_and(|d| d.is_boss()), "{k}"),
            Source::Mini(k) => assert!(catalog().by_name(k).is_some_and(|d| d.is_mini()), "{k}"),
            Source::Rare(k) => assert!(catalog().by_name(k).is_some_and(|d| d.is_rare()), "{k}"),
            Source::Zone(z) => assert!(balance().zone_levels.contains_key(z), "{z}"),
            Source::Trials | Source::Sounding | Source::Giant => {}
            Source::Dusk(n) => assert!((1..=crate::logic::dusk::DARKEST).contains(&n)),
        }
        // (The rumour gives neither the piece nor its name away.)
        assert!(!hint.contains(of(id).unwrap().def.name), "{hint}");
    }
}

#[test]
fn bad_luck_ends_and_brings_what_one_has_not() {
    // (Old Fathom throws no dice.)
    let luck = SOURCES.iter().map(|s| s.1).filter(|s| *s != Source::Giant);
    for src in luck {
        let o = src.odds();
        // The worst dice there are: never lucky.
        let mut save = NamedSave::default();
        let mut rng = Rng::new(1);
        let mut n = 0;
        let mut got = Vec::new();
        let all: Vec<_> = src.pieces().collect();
        while got.len() < all.len() {
            n += 1;
            if let Some(id) = save.roll(src, 1, 0, &mut rng) {
                assert_eq!(n, o.sure + 1, "{src:?}");
                assert!(!got.contains(&id), "{src:?}: a new one first");
                got.push(id);
                n = 0;
            }
            assert!(n <= o.sure, "{src:?}");
        }
        // Then any of them again.
        assert!((0..=o.sure).any(|_| save.roll(src, 1, 0, &mut rng).is_some()));
        // What it takes on average is about what the odds say, and never far from it.
        let mut rng = Rng::new(77);
        let (mut tries, mut drops) = (0u32, 0u32);
        let mut save = NamedSave::default();
        while drops < 400 {
            tries += 1;
            drops += u32::from(save.roll(src, 1, 100, &mut rng).is_some());
        }
        let mean = f64::from(tries) / f64::from(drops);
        let fair = 1000.0 / f64::from(o.per_mille);
        assert!(
            mean <= fair * 1.05 && mean >= fair * 0.5,
            "{src:?}: {mean:.1} of {fair:.1}"
        );
        eprintln!(
            "{:<14} one in {fair:>5.1}, with the count {mean:>5.1}",
            src.key()
        );
    }
    // An elite is worth five of its zone's foes.
    let src = Source::Zone("echo_pools");
    let mut a = NamedSave::default();
    a.roll(src, source::ELITE_TRIES, 0, &mut Rng::new(3));
    assert_eq!(a.tries_at(src), source::ELITE_TRIES);
}

#[test]
fn what_one_knows_grows() {
    let (mut c, mut book) = (Character::new("T"), Compendium::default());
    assert_eq!(source::known(1703, &c, &book), Known::Rumour);
    c.record_boss_defeat("colossus");
    assert_eq!(source::known(1703, &c, &book), Known::Heard);
    assert_eq!(source::known(1706, &c, &book), Known::Rumour);
    // A friend wears one.
    book.named_seen.insert(1706);
    assert_eq!(source::known(1706, &c, &book), Known::Heard);
    let it = made(1706, 40, &mut Rng::new(2)).unwrap();
    c.add_item(it).unwrap();
    assert_eq!(source::known(1706, &c, &book), Known::Found);
    // (One that was given counts as had: its source brings the others first.)
    assert!(c.named.had.contains(&1706));
    assert_eq!(source::found(&c, &book), 1);
}

#[test]
fn a_piece_is_as_far_on_as_its_finder() {
    let mut c = Character::new("T");
    assert_eq!(source::made_at(&c, 11), 11);
    c.record_boss_defeat("counterpoise");
    assert_eq!(
        source::made_at(&c, 11),
        balance().zone_level("great_balance")
    );
    let it = source::drop_from(&mut c, Source::Trials, 100, 100, 11, &mut Rng::new(5)).unwrap();
    assert_eq!(it.rarity, Rarity::Legendary);
    assert!(it.is_valid() && crate::logic::plausible::item(&it));
    assert_eq!(it.ilvl, balance().zone_level("great_balance"));
}

#[test]
fn an_upgrade_is_a_level_and_nothing_more() {
    let plain = Item {
        affixes: Vec::new(),
        ..made(1703, 30, &mut Rng::new(1)).unwrap()
    };
    let up = Item {
        ilvl: 40,
        upgrades: 10,
        ..plain.clone()
    };
    assert_eq!(forge_pct(&plain), forge_pct(&up));
    let gain = f64::from(up.stats().get(Stat::Attack)) / f64::from(plain.stats().get(Stat::Attack));
    let level = f64::from(crate::logic::items::level_pct(40))
        / f64::from(crate::logic::items::level_pct(30));
    assert!((gain - level).abs() < 0.05, "{gain:.2} {level:.2}");
    let mut last = 0;
    for l in 1..=70 {
        let v = made(1703, l, &mut Rng::new(1)).map(|mut it| {
            it.affixes.clear();
            it.stats().get(Stat::Attack)
        });
        assert!(v.unwrap() >= last, "level {l}");
        last = v.unwrap();
    }
}

#[test]
fn the_tooltip_says_what_it_does_and_how_far_the_set_is() {
    let it = made(1701, 40, &mut Rng::new(3)).unwrap();
    let t = tooltip(&it, None, 50);
    let has = |w: &str| t.iter().any(|(l, _)| l.contains(w));
    assert!(has("shade") && has("Set: Close Shave") && has("(2)") && has("(4)"));
    let l = lines(1701, Some(&set(SetId::CloseShave, 3)));
    assert!(l.iter().any(|(t, on)| t.contains("3 of 4") && *on), "{l:?}");
    assert!(l[2].1 && !l[3].1, "two are on, four are not");
}

#[test]
fn a_shade_stays_and_slashes_along() {
    let w = worn(&[Power::Shade]);
    let mut f = Fighter::new();
    assert!(!f.swung(&w));
    f.dashed(&w, V2::new(10.0, 0.0), 1.0);
    assert!(f.swung(&w) && f.swung(&w));
    for _ in 0..((fight::SHADE_SECS / DT) as u32 + 2) {
        f.tick(&w, body(0.0, true), DT);
    }
    assert!(!f.swung(&w), "gone");
    assert!(!f.swung(&Worn::default()));
}

#[test]
fn the_long_pause_pays_for_waiting_only() {
    let w = worn(&[Power::Pause]);
    let mut f = Fighter::new();
    f.swung(&w);
    assert_eq!(f.blow(&w, blow()).pct, fight::HASTY_PCT);
    let mut said = 0;
    for _ in 0..80 {
        said += u32::from(f.tick(&w, body(0.0, true), DT).ready);
    }
    assert_eq!(said, 1);
    f.swung(&w);
    assert_eq!(f.blow(&w, blow()).pct, fight::PAUSE_PCT);
    f.swung(&w);
    assert_eq!(f.blow(&w, blow()).pct, fight::HASTY_PCT);
    // Always waiting is no better than never: what it gives is one hard blow at the right moment.
    let p = WeaponClass::LongBlade.params();
    let wait = f32::from(fight::PAUSE_PCT as i16) / (p.cooldown + fight::PAUSE_SECS);
    let rush = f32::from(fight::HASTY_PCT as i16) / p.cooldown;
    assert!(wait < rush, "{wait} {rush}");
}

#[test]
fn a_door_needs_a_fall() {
    let w = worn(&[Power::CellarDoor]);
    let mut f = Fighter::new();
    f.tick(&w, body(0.0, false), DT);
    assert_eq!(f.door(&w, V2::new(0.0, 20.0), true), None);
    let low = f.door(&w, V2::new(0.0, 40.0), true).unwrap();
    // (The bounce: a new flight, from there.)
    assert_eq!(f.door(&w, V2::new(0.0, 44.0), true), None);
    let mut f = Fighter::new();
    f.tick(&w, body(-400.0, false), DT);
    let high = f.door(&w, V2::new(0.0, 0.0), true).unwrap();
    assert!(high > low && high <= 160, "{low} {high}");
}

#[test]
fn tips_slips_and_straws() {
    let mut f = Fighter::new();
    let w = worn(&[Power::ArmsLength]);
    let at = |r| Blow {
        reach: Some(r),
        ..blow()
    };
    assert_eq!(f.blow(&w, at(0.9)).pct, fight::TIP_PCT);
    assert!(f.blow(&w, at(0.9)).tip && !f.blow(&w, at(0.2)).tip);
    assert_eq!(f.blow(&w, at(0.2)).pct, fight::CLOSE_PCT);

    let w = worn(&[Power::SmallPrint]);
    let heavy = Blow {
        heavy: true,
        ..blow()
    };
    for _ in 0..9 {
        assert_eq!(f.blow(&w, blow()).pct, 100);
    }
    let o = f.blow(&w, heavy);
    assert_eq!(o.slips, fight::MAX_SLIPS);
    assert_eq!(o.pct, 100 + fight::SLIP_PCT * i32::from(fight::MAX_SLIPS));
    assert_eq!(f.blow(&w, heavy).slips, 0, "collected once");

    let w = worn(&[Power::LastStraw]);
    let low = |big| Blow {
        left_pct: 20,
        big,
        ..blow()
    };
    assert!(f.blow(&w, low(false)).fells);
    let boss = f.blow(&w, low(true));
    assert!(!boss.fells && boss.pct == fight::STRAW_BIG_PCT);
    assert!(!f.blow(&w, blow()).fells);
}

#[test]
fn bells_echoes_and_cues() {
    let mut f = Fighter::new();
    let w = worn(&[Power::KindRegards]);
    let rang = (0..12).filter(|_| f.blow(&w, blow()).regards).count();
    assert_eq!(rang, 2);
    let part = Blow {
        worth: 0.3,
        ..blow()
    };
    assert!(
        (0..60).all(|_| !f.blow(&w, part).regards),
        "burning ground rings no bell"
    );

    let w = worn(&[Power::EchoCoat]);
    assert!(!f.blow(&w, blow()).echo);
    f.cast(&w);
    assert!(f.blow(&w, blow()).echo && !f.blow(&w, blow()).echo);

    let w = worn(&[Power::CueCloak]);
    let ill = Blow {
        ailing: true,
        ..blow()
    };
    assert_eq!(f.blow(&w, ill).kindle, fight::CUE_KINDLE);
    assert_eq!(f.blow(&w, blow()).kindle, 0);
}

#[test]
fn featherweight_lasts_until_the_feet_are_down() {
    let w = set(SetId::Featherweight, 4);
    let mut f = Fighter::new();
    let air = Blow {
        airborne: true,
        reach: None,
        ..blow()
    };
    f.tick(&w, body(-40.0, false), DT);
    let pcts: Vec<i32> = (0..12).map(|_| f.blow(&w, air).pct).collect();
    assert_eq!(pcts[0], 100);
    assert_eq!(pcts[11], 100 + fight::LIFT_PCT * i32::from(fight::MAX_LIFT));
    // One tick on a ledge ends nothing; standing does, and lets it go.
    assert_eq!(f.tick(&w, body(0.0, true), DT).burst, None);
    f.tick(&w, body(0.0, false), DT);
    assert!(f.lift > 0);
    let burst = (0..10).find_map(|_| f.tick(&w, body(0.0, true), DT).burst);
    assert!(burst.is_some_and(|b| b > 180), "{burst:?}");
    assert_eq!(f.lift, 0);
    // Two pieces only lift.
    let two = set(SetId::Featherweight, 2);
    f.tick(&two, body(-40.0, false), DT);
    for _ in 0..6 {
        f.blow(&two, air);
    }
    assert!((0..10).all(|_| f.tick(&two, body(0.0, true), DT).burst.is_none()));
}

#[test]
fn a_close_shave_counts_once_a_dash() {
    let w = set(SetId::CloseShave, 2);
    let mut f = Fighter::new();
    assert!(f.shaved(&w) && !f.shaved(&w));
    let o = f.blow(&w, blow());
    assert!(o.sure_crit && !f.blow(&w, blow()).sure_crit);
    assert!(!Fighter::new().shaved(&Worn::default()));
}

#[test]
fn dashes_give_back_once_a_foe() {
    let w = worn(&[Power::Goodbyes]);
    let mut f = Fighter::new();
    assert!(f.through(&w, 1) && !f.through(&w, 1) && f.through(&w, 2));
    for _ in 0..100 {
        f.tick(&w, body(0.0, true), DT);
    }
    assert!(f.through(&w, 1));
}

#[test]
fn armour_that_waits_for_its_moment() {
    // Keyhole: only standing still.
    let w = worn(&[Power::Keyhole]);
    let mut f = Fighter::new();
    for _ in 0..30 {
        f.tick(&w, body(0.0, true), DT);
    }
    assert!(f.braced(&w));
    let walk = Body {
        speed: 80.0,
        ..body(0.0, true)
    };
    f.tick(&w, walk, DT);
    assert!(!f.braced(&w));
    // Heavy Welcome: only from high enough, and not twice at once.
    let w = worn(&[Power::HeavyWelcome]);
    let fall = |f: &mut Fighter, h: f32| {
        f.tick(&w, body(-h, false), DT);
        f.tick(&w, body(0.0, true), DT).thump
    };
    assert!(!fall(&mut f, 54.0));
    assert!(fall(&mut f, 80.0) && !fall(&mut f, 80.0));
    // Water breaks a fall.
    let wet = Body {
        held: true,
        ..body(0.0, false)
    };
    let mut f = Fighter::new();
    f.tick(&w, body(-90.0, false), DT);
    f.tick(&w, wet, DT);
    assert!(!f.tick(&w, body(0.0, true), DT).thump);
    // Stand-In: once in a while; Doorkeeper: from the first blow on.
    let w = worn(&[Power::StandIn]);
    assert!(f.hurt(&w) && !f.hurt(&w));
    let w = worn(&[Power::Doorkeeper]);
    f.hurt(&w);
    assert!(f.stout_t > 0.0);
    // Juggler: never the big ones, and not over and over.
    let w = worn(&[Power::Juggler]);
    assert!(!f.juggles(&w, 5, true) && f.juggles(&w, 5, false) && !f.juggles(&w, 5, false));
}

#[test]
fn the_night_doors_shell_comes_only_in_a_fight() {
    let w = set(SetId::NightDoor, 2);
    let count = |fighting: bool| {
        let mut f = Fighter::new();
        let b = Body {
            fighting,
            ..body(0.0, true)
        };
        (0..60 * fight::BELL_EVERY as u32 * 2 + 10)
            .filter(|_| f.tick(&w, b, DT).bell)
            .count()
    };
    assert_eq!((count(true), count(false)), (2, 0));
}

#[test]
fn old_saves_and_the_market() {
    // A save from before: no field, nothing had.
    let c = Character::new("Old");
    let json = c.to_json();
    assert!(!json.contains("\"named\""), "an unused field isn't written");
    assert_eq!(
        Character::from_json(&json).unwrap().named,
        NamedSave::default()
    );
    // Named gear is given, not sold.
    let mut c = Character::new("T");
    c.add_item(made(1710, 50, &mut Rng::new(4)).unwrap())
        .unwrap();
    let slot = c.bag.iter().find(|(_, i)| i.def == 1710).unwrap().0;
    use crate::logic::market::{MarketError, can_list, can_part};
    assert_eq!(can_part(&c, slot, 1), Ok(()));
    assert_eq!(can_list(&c, slot, 1, 0), Err(MarketError::Named));
    let back = Character::from_json(&c.to_json()).unwrap();
    assert_eq!(back.bag, c.bag);
    assert_eq!(back.named, c.named);
}

/// docs/NAMED_GEAR.md lists every piece with its source and every set (a failure prints the table to put
/// there).
#[test]
fn the_docs_list_them_all() {
    let doc = include_str!("../../../../../docs/NAMED_GEAR.md");
    let mut table = String::new();
    for s in SetId::ALL.into_iter().map(Some).chain([None]) {
        match s {
            Some(s) => {
                let [two, four] = s.describe();
                table += &format!(
                    "\n### {}\n\n*{}* Two pieces: {two} Four: {four}\n\n",
                    s.name(),
                    s.about()
                );
            }
            None => {
                table +=
                    "\n### In no set\n\nOnly in darker worlds, and out of Old Fathom's beard.\n\n";
            }
        }
        table += "| Id | Piece | | Effect | Source |\n| --- | --- | --- | --- | --- |\n";
        for p in pieces().iter().filter(|p| p.set == s) {
            let d = &p.def;
            let what = d.weapon_class().map_or(
                crate::logic::items::equip_slot_name(d.equip_slot().unwrap()),
                |c| c.name(),
            );
            let src = match Source::of(d.id).unwrap() {
                Source::Boss(k) | Source::Mini(k) | Source::Rare(k) => {
                    catalog().by_name(k).unwrap().name.clone()
                }
                Source::Zone(z) => format!("foes of `{z}`"),
                Source::Trials => "Lantern Trials".into(),
                Source::Sounding => "the Sounding".into(),
                Source::Giant => "Old Fathom (one after the other, no dice)".into(),
                Source::Dusk(n) => {
                    format!(
                        "any act's boss, {} or darker",
                        crate::logic::dusk::step(n).name
                    )
                }
            };
            table += &format!(
                "| {} | {} | {} | {} | {} |\n",
                d.id,
                d.name,
                what.to_lowercase(),
                p.power.describe(),
                src
            );
        }
    }
    let missing: Vec<&str> = table.lines().filter(|l| !doc.contains(l)).collect();
    assert!(missing.is_empty(), "{table}");
}

/// A crowd lit by one spin pays once, and a door that falls shut on the floor leaves the fall to the boots.
#[test]
fn one_light_pays_at_a_time_and_door_and_boots_go_together() {
    let mut f = Fighter::new();
    let w = Worn::of([1703, 1717].into_iter());
    assert!(f.cued() && !f.cued());
    let body = |y: f32, on_floor: bool| fight::Body {
        feet: V2::new(0.0, y),
        on_floor,
        ..Default::default()
    };
    f.tick(&w, body(0.0, false), 1.0);
    f.tick(&w, body(90.0, false), 1.0);
    assert!(f.cued(), "after a while again");
    assert!(f.door(&w, V2::new(0.0, 100.0), false).is_some());
    assert!(f.tick(&w, body(100.0, true), 0.02).thump);
}

#[test]
fn deep_pockets_hold_three_and_give_them_back_at_once() {
    let w = worn(&[Power::DeepPockets]);
    let shot = |kind| fight::Caught {
        kind,
        owner: 7,
        timed: true,
    };
    let mut f = Fighter::new();
    assert!(!f.pocket(&Worn::default(), shot(4)));
    for kind in 1..=fight::POCKETS as u8 {
        assert!(f.pocket(&w, shot(kind)));
    }
    assert!(!f.pocket(&w, shot(9)), "full");
    assert_eq!(f.pocketed(), fight::POCKETS);
    // Through a door they stay where they are.
    f.new_zone();
    assert_eq!(f.turn_out(&w), [shot(1), shot(2), shot(3)]);
    assert!(f.turn_out(&w).is_empty() && f.pocketed() == 0);
    // Taken off, they are gone.
    f.pocket(&w, shot(1));
    assert!(f.turn_out(&Worn::default()).is_empty() && f.pocketed() == 0);
}

/// What comes off, tick by tick, of blows of `hurt` every `every` seconds with ours at `rate` a second.
fn off(hurt: i32, every: f32, rate: f32, secs: f32) -> (i32, i32) {
    let w = worn(&[Power::OwedAndPaid]);
    let mut f = Fighter::new();
    let (mut blow_t, mut hit_t, mut full, mut felt) = (0.0, 0.0, 0, 0);
    for _ in 0..(secs / DT) as u32 {
        blow_t += DT;
        hit_t += DT;
        if blow_t >= every {
            blow_t = 0.0;
            let owed = Fighter::only_owed(&w, hurt);
            f.owe(owed);
            full += hurt;
            felt += hurt - owed;
        }
        if rate > 0.0 && hit_t >= 1.0 / rate {
            hit_t = 0.0;
            f.blow(&w, blow());
        }
        f.tick(&w, body(0.0, true), DT);
        felt += f.collect(10_000, DT);
    }
    for _ in 0..600 {
        felt += f.collect(10_000, DT);
    }
    (full, felt)
}

#[test]
fn what_is_owed_comes_off_in_six_seconds_unless_it_is_paid() {
    let w = worn(&[Power::OwedAndPaid]);
    assert_eq!(Fighter::only_owed(&w, 90), 30);
    assert_eq!(Fighter::only_owed(&Worn::default(), 90), 0);
    // Whoever strikes nobody pays all of it.
    let mut f = Fighter::new();
    f.owe(30);
    let (mut sum, mut last) = (0, 0.0);
    for n in 0..600 {
        let due = f.collect(500, DT);
        sum += due;
        if due > 0 {
            last = n as f32 * DT;
        }
    }
    assert_eq!(sum, 30);
    assert!(
        (fight::OWED_SECS - 0.6..=fight::OWED_SECS + 0.2).contains(&last),
        "{last}"
    );
    assert_eq!(f.owes(), 0);
    let (full, felt) = off(90, 3.0, 0.0, 60.0);
    assert_eq!(full, felt);
    // Whoever does saves a tenth or a little more: sideways of a piece that wards, with any weapon.
    for rate in [1.0, 2.0, 3.0, 12.0] {
        let (full, felt) = off(90, 3.0, rate, 60.0);
        let saved = 1.0 - felt as f32 / full as f32;
        eprintln!("{rate} blows a second: {:.0}% less", saved * 100.0);
        assert!((0.08..=0.22).contains(&saved), "{rate}: {saved:.2}");
    }
}

#[test]
fn nobody_falls_to_a_debt() {
    let mut f = Fighter::new();
    f.owe(300);
    let mut hp = 40;
    for _ in 0..600 {
        hp -= f.collect(hp, DT);
    }
    assert_eq!(hp, 1);
    // Whoever is down owes nothing any more.
    f.owe(300);
    f.collect(0, DT);
    assert_eq!(f.owes(), 0);
    // It goes on without the cape, and through a door.
    f.owe(60);
    f.new_zone();
    let bare: i32 = (0..600).map(|_| f.collect(900, DT)).sum();
    assert_eq!(bare, 60);
}
