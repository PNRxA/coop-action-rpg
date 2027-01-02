//! Wakelamps in a running zone: who wakes them, who hears of it, what is left of it for whoever comes.

use std::sync::Arc;

use super::super::scene::*;
use super::super::{Clock, From, Hooks, Out, Setup, ZoneSim};
use crate::content::Content;
use crate::daylight::{BURN, LampState, WARN};
use crate::math::V2;
use crate::zone::ZoneDef;
use coop_protocol::{GameEvent, PlayerId, Visitor};

const LAMP: &str = "dust_room/wakelamp0";

fn content() -> Arc<Content> {
    let mut c = (*Content::built_in()).clone();
    let z = ZoneDef::parse(include_str!("../../../tests/data/dust_room.zone")).unwrap();
    c.world.zones.insert(z.id.clone(), z);
    Arc::new(c)
}

fn make(from: From, cycle: f64) -> ZoneSim {
    let c = content();
    let hooks = Hooks::default();
    let setup = Setup {
        zone: "dust_room",
        dusk: 0,
        seed: 1,
        from,
        clock: Clock { cycle, unix: 0 },
        hooks: &hooks,
        first: Visitor::default(),
    };
    ZoneSim::new(&c, setup).unwrap()
}

/// What was said of the lamp.
fn words(out: &[Out]) -> Vec<u8> {
    heard(out)
        .filter_map(|e| match e {
            GameEvent::PropChanged { id, state } if id == LAMP => Some(*state),
            _ => None,
        })
        .collect()
}

fn lamp(z: &ZoneSim) -> LampState {
    z.daylight().lamps()[0].state()
}

fn beside(z: &ZoneSim) -> V2 {
    z.daylight().lamps()[0].at
}

#[test]
fn it_says_only_what_changes() {
    let mut z = make(From::Fresh, 0.0);
    party(&mut z, 1);
    assert!(words(&plays(&mut z, 1.0)).is_empty());
    assert_eq!(z.kept().props[LAMP], 0);
    let at = beside(&z);
    stands(&mut z, 1, at);
    assert_eq!(words(&plays(&mut z, 3.0)), [201], "held, once");
    // Down is as good as standing.
    falls(&mut z, 1);
    assert!(words(&plays(&mut z, 3.0)).is_empty());
    stands(&mut z, 1, at + V2::new(200.0, 0.0));
    assert_eq!(words(&plays(&mut z, 3.0)), [80], "it burns on");
    // Whoever comes now is told how much is left, not how much there was.
    let left = z.kept().props[LAMP];
    assert!((49..=51).contains(&left), "{left}");
    assert_eq!(words(&plays(&mut z, 6.0)), [0]);
    assert_eq!(lamp(&z), LampState::Cold);
    // A player's word on it is nothing.
    z.hears(
        PlayerId(1),
        &GameEvent::PropChanged {
            id: LAMP.into(),
            state: 201,
        },
    );
    assert!(z.owns_prop(LAMP) && z.own_props().iter().any(|p| p == LAMP));
    assert!(words(&plays(&mut z, 0.5)).is_empty());
}

/// Whoever held the lamp for a friend goes, or their connection does: it burns on for its whole time.
#[test]
fn a_friend_who_leaves_strands_nobody() {
    let mut z = make(From::Fresh, 0.0);
    party(&mut z, 2);
    let at = beside(&z);
    stands(&mut z, 1, at);
    stands(&mut z, 2, at + V2::new(300.0, 0.0));
    plays(&mut z, 20.0);
    leaves(&mut z, 1);
    assert_eq!(words(&plays(&mut z, 0.1)), [80]);
    let dust = V2::new(63.0 * 16.0, 15.0 * 16.0);
    plays(&mut z, BURN - WARN - 0.3);
    assert!(z.daylight().bears(dust).unwrap() > WARN);
    plays(&mut z, WARN);
    assert!(z.daylight().bears(dust).is_some());
    plays(&mut z, 0.3);
    assert_eq!(z.daylight().bears(dust), None);
}

#[test]
fn a_zone_that_goes_on_keeps_its_lamps_and_one_that_was_left_does_not() {
    let mut z = make(From::Fresh, 0.0);
    party(&mut z, 1);
    let at = beside(&z);
    stands(&mut z, 1, at);
    plays(&mut z, 1.0);
    let going = |z: &ZoneSim| {
        let kept = z.kept();
        let from = From::Going {
            kept: &kept,
            trial: None,
            event: None,
            scale: 1,
        };
        make(from, 1.0)
    };
    // Held by somebody who isn't back yet: it burns on, and that is news.
    let mut on = going(&z);
    assert_eq!(words(&plays(&mut on, 0.1)), [80]);
    // By somebody who is: nothing has changed.
    let mut on = going(&z);
    enters(&mut on, 1, Visitor::default());
    stands(&mut on, 1, at);
    assert!(words(&plays(&mut on, 1.0)).is_empty());
    z.lamp_cap(0, 14.0, 3);
    plays(&mut z, 0.1);
    let on = going(&z);
    assert_eq!(lamp(&on), LampState::Capped { blows: 3 });
    // Everybody had left: it is cold, whatever the store still says.
    let kept = z.kept();
    let from = From::Memory {
        kept: &kept,
        empty_secs: 1.0,
    };
    let cold = make(from, 1.0);
    assert_eq!((lamp(&cold), cold.kept().props[LAMP]), (LampState::Cold, 0));
}

#[test]
fn a_cap_is_told_and_blows_take_it_off() {
    let mut z = make(From::Fresh, 0.0);
    party(&mut z, 1);
    let at = beside(&z);
    stands(&mut z, 1, at);
    plays(&mut z, 1.0);
    z.lamp_cap(0, 14.0, 3);
    assert_eq!(words(&plays(&mut z, 1.0)), [213]);
    let blow = GameEvent::HazardTriggered { id: LAMP.into() };
    z.hears(PlayerId(1), &blow);
    assert_eq!(words(&plays(&mut z, 0.5)), [212]);
    z.hears(PlayerId(1), &blow);
    assert_eq!(words(&plays(&mut z, 0.5)), [211]);
    z.hears(PlayerId(1), &blow);
    assert_eq!(words(&plays(&mut z, 0.5)), [201], "off, and awake at once");
    // By itself, and by whoever put it there.
    stands(&mut z, 1, at + V2::new(200.0, 0.0));
    z.lamp_cap(0, 2.0, 1);
    assert_eq!(words(&plays(&mut z, 2.5)), [211, 0]);
    z.lamp_cap(0, 2.0, 1);
    plays(&mut z, 0.1);
    z.lamp_uncap(0);
    assert_eq!(words(&plays(&mut z, 0.1)), [0]);
}

/// Eight lamps, six shafts, two hundred cells of dust, thirty players: next to nothing.
#[test]
fn lights_cost_next_to_nothing() {
    let (rock, air) = ("#".repeat(220), ".".repeat(218));
    let row = |c: &str, n: usize| {
        let mut r = "#P".to_owned();
        for i in 2..219 {
            r += if i % (216 / n) == 3 { c } else { "." };
        }
        r + "#"
    };
    let src = format!(
        "zone dust_room\nbiome eaves\nmap 0 0\nlegend d dust\nlegend w wakelamp 1 -1 26 4\n\
         legend s shaft 16 6 sweep 20 26\ngrid\n{rock}\n#{air}#\n#..{}#\n{}\n{}\n{rock}\nend\n",
        "d".repeat(200) + &".".repeat(16),
        row("s", 6).replace('P', "."),
        row("w", 8)
    );
    let mut c = (*content()).clone();
    let z = ZoneDef::parse(&src).unwrap();
    c.world.zones.insert(z.id.clone(), z);
    let hooks = Hooks::default();
    let setup = Setup {
        zone: "dust_room",
        dusk: 0,
        seed: 1,
        from: From::Fresh,
        clock: Clock::default(),
        hooks: &hooks,
        first: Visitor::default(),
    };
    let mut z = ZoneSim::new(&Arc::new(c), setup).unwrap();
    let d = z.daylight();
    assert!(d.lamps().len() >= 8 && d.lights().len() >= 14 && d.dust().len() == 200);
    party(&mut z, 30);
    let start = std::time::Instant::now();
    let mut firm = 0;
    for i in 0..6000 {
        z.lights.day.set_clock(f64::from(i) / 60.0);
        z.lamps_tick(DT);
        // (What a game asks each frame.)
        firm += z
            .daylight()
            .dust()
            .iter()
            .filter(|c| z.daylight().left(c) > 0.0)
            .count();
    }
    let each = start.elapsed().as_secs_f64() * 1e6 / 6000.0;
    println!("{each:.1} us a tick, {firm}");
    assert!(each < 200.0, "{each:.1} us a tick");
}

/// A bad connection hands over in one moment what was struck one after another.
#[test]
fn blows_that_come_late_and_together_all_count() {
    let mut z = make(From::Fresh, 0.0);
    party(&mut z, 2);
    plays(&mut z, 0.5);
    z.lamp_cap(0, 14.0, 3);
    plays(&mut z, 0.1);
    let blow = GameEvent::HazardTriggered { id: LAMP.into() };
    for _ in 0..3 {
        z.hears(PlayerId(1), &blow);
    }
    plays(&mut z, 0.1);
    assert_eq!(lamp(&z), LampState::Cold);
    // And two who strike at once strike twice.
    z.lamp_cap(0, 14.0, 2);
    plays(&mut z, 0.1);
    z.hears(PlayerId(1), &blow);
    z.hears(PlayerId(2), &blow);
    plays(&mut z, 0.1);
    assert_eq!(lamp(&z), LampState::Cold);
}

/// One lamp is always left: a helper's cone may come down while the boss reaches for another.
#[test]
fn the_caretaker_never_caps_the_last_lamp() {
    let mut z = fresh("last_shutter", 0, 0, None);
    party(&mut z, 1);
    let at = z.daylight().lamps()[1].at;
    stands(&mut z, 1, at);
    for _ in 0..40 {
        plays(&mut z, 0.25);
        if let Some((_, f)) = (z.foes.iter()).find(|(_, f)| crate::enemy_ai::keeper::is(&f.brain))
            && f.brain.fight_active()
        {
            break;
        }
    }
    let mut foes = z.foes.iter();
    let boss = foes.find(|(_, f)| crate::enemy_ai::keeper::is(&f.brain));
    let (id, f) = boss.unwrap();
    assert!(f.brain.fight_active());
    let id = *id;
    z.lamp_cap(0, 14.0, 3);
    z.lamp_cap(1, 14.0, 1);
    assert!(!z.may_be_capped(id, 2));
    z.lamp_uncap(1);
    assert!(z.may_be_capped(id, 2));
}
