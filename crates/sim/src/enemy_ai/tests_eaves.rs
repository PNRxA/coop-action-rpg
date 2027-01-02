//! State machine tests for the kinds of the Eaves: telegraphs, reactions, light and lamps, the beat, and
//! going on from the wire. (That every move can be avoided: the game's `logic/foes_dodged.rs`.)

use super::tests_dusk::stage::*;
use super::*;
use crate::daylight::Daylight;
use crate::math::V2;
use crate::zone::ZoneDef;

const DOWN: V2 = V2::new(0.0, 130.0);
const REGULAR: [&str; 6] = [
    "dustkin",
    "douser",
    "swathe",
    "castor",
    "pincushion",
    "quarterjack",
];

/// A long floor with a lamp at 200 and one at 500 px, its floor at [`FLOOR`]; both cold.
const FLOOR: f32 = 128.0;
fn lamps(w: &mut World) {
    let air = ".".repeat(38);
    let rock = "#".repeat(40);
    let lamp = format!("#P{}w{}w{}#", ".".repeat(10), ".".repeat(17), ".".repeat(8));
    let z = format!(
        "zone t\nbiome eaves\nmap 0 0\nlegend w wakelamp -4 0 9 5\ngrid\n{rock}\n{}{lamp}\n{rock}\nend\n",
        format!("#{air}#\n").repeat(6)
    );
    let day = Daylight::new(&ZoneDef::parse(&z).unwrap());
    assert_eq!(day.lamps()[0].at, V2::new(200.0, FLOOR));
    assert_eq!(day.lamps()[1].at.x, 488.0);
    w.day = Some(day);
    w.solids = vec![Rect::new(-3000.0, FLOOR, 6000.0, 64.0)];
    w.pos.y = FLOOR;
}

/// Somebody was at the first lamp and went on.
fn light(w: &mut World) {
    let l = &mut w.day.as_mut().unwrap().lamps_mut()[0];
    l.tick(DT, true);
    l.tick(DT, false);
}

fn on_floor(x: f32) -> V2 {
    V2::new(x, FLOOR)
}

#[test]
fn ids_names_and_shots_are_the_contracts() {
    let names = [
        "tumble", "cap", "snuff", "billow", "run", "pins", "jab", "strike", "shoulder", "broom",
        "beat",
    ];
    let more = ["shake", "turnout", "clean", "reach", "cover"];
    // (80 and 81 are the afterlit Colossus's.)
    for (id, n) in (69..).zip(names).chain((82..).zip(more)) {
        assert_eq!(AttackId::from_u8(id) as u8, id);
        assert_eq!(AttackId::from_u8(id).name(), n);
    }
    for (i, key) in REGULAR.iter().enumerate() {
        let d = catalog().by_name(key).unwrap();
        assert_eq!(d.id, 34 + i as u16);
        assert!(d.respawn.is_none(), "{key} stays down until a rest");
    }
    for (key, id, strikable) in [("chime_ring", 72, false), ("pin", 73, true)] {
        let p = projectile_def(id).unwrap();
        assert_eq!((p.key.as_str(), p.strikable), (key, strikable));
    }
}

/// Every wind-up of theirs is long enough, always as long, and half as long again with the assist option.
#[test]
fn every_eaves_kind_keeps_its_telegraphs_readable_and_fixed() {
    for mul in [1.0f32, 1.5] {
        for key in REGULAR {
            let mut b = brain(key);
            b.windup_mul = mul;
            let mut w = World::at(V2::ZERO);
            w.span = (-260.0, 260.0);
            if key == "douser" {
                lamps(&mut w);
                w.pos.x = 260.0;
                w.span = (0.0, 640.0);
            }
            let (home, floor) = (w.pos.x, w.pos.y);
            let mut seen: Vec<(AttackId, f32)> = Vec::new();
            for i in 0..(60 * 90) {
                let x = home + (i as f32 * 0.005).sin() * 180.0;
                if key == "pincushion" && i % 300 < 40 && i % 20 == 0 {
                    b.take_hit_from(0, side(1.0));
                    b.hp = b.max_hp;
                }
                for (a, secs) in telegraphs(&w.step(&mut b, &[V2::new(x, floor)])) {
                    assert!(secs >= 0.45 * mul, "{key} {a:?}: {secs}");
                    if let Some((_, first)) = seen.iter().find(|(x, _)| *x == a) {
                        // (A stroke waits for the beat, to the tick.)
                        assert!((*first - secs).abs() < 0.02, "{key} {a:?}: {secs}");
                    } else {
                        seen.push((a, secs));
                    }
                }
            }
            let want: &[AttackId] = match key {
                "dustkin" => &[AttackId::Tumble],
                "douser" => &[AttackId::Cap, AttackId::Snuff],
                "swathe" => &[AttackId::Billow],
                "castor" => &[AttackId::Run],
                "pincushion" => &[AttackId::Jab, AttackId::Pins],
                _ => &[AttackId::Strike, AttackId::Shoulder],
            };
            for a in want {
                assert!(seen.iter().any(|(x, _)| x == a), "{key}: {a:?} in {seen:?}");
            }
            assert_eq!(seen.len(), want.len(), "{key}: {seen:?}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Dustkin
// ---------------------------------------------------------------------------------------------

#[test]
fn a_blow_goes_half_through_a_dustkin_until_it_is_thick() {
    let hurt = |b: &EnemyBrain| {
        let mut b = b.clone();
        let hp = b.hp;
        b.take_hit_from(20, side(-1.0));
        hp - b.hp
    };
    let t = [V2::new(70.0, 0.0)];
    let mut b = brain("dustkin");
    let mut w = World::at(V2::ZERO);
    assert_eq!(hurt(&b), 8);
    assert!(
        drifter::loose(&b) && !b.may_foil(side(1.0)),
        "it can only be worth more"
    );
    b.in_light = true;
    assert_eq!(hurt(&b), 20, "in a light it is always thick");
    assert_eq!(b.sprite_anim(V2::ZERO), "idle_thick");
    assert!(b.may_foil(side(1.0)), "the light may be gone by then");
    b.in_light = false;
    w.until(&mut b, &t, 3.0, |b| b.winding_up());
    // From the gathering until it has shaken loose again: everything.
    while b.mode != Mode::Idle {
        assert!(hurt(&b) == 20 && !drifter::loose(&b), "{:?}", b.mode);
        w.step(&mut b, &t);
    }
    assert_eq!(hurt(&b), 8);
}

#[test]
fn a_dustkin_knocked_out_of_its_tumble_is_thick_for_a_while_yet() {
    let t = [V2::new(70.0, 0.0)];
    for stage in [Mode::Windup, Mode::Attack] {
        let mut b = brain("dustkin");
        let mut w = World::at(V2::ZERO);
        w.until(&mut b, &t, 3.0, |b| b.mode == stage);
        assert!(!b.may_foil(side(-1.0)));
        b.take_hit_from(1, side(-1.0));
        assert!(b.mode == Mode::Recover && drifter::thick(&b) && b.t > 0.9);
    }
    // It stops at an edge and at a wall.
    let mut b = brain("dustkin");
    let mut w = World::at(V2::ZERO);
    w.solids = vec![Rect::new(-3000.0, 0.0, 3040.0, 64.0)];
    w.until(&mut b, &t, 3.0, OVER);
    assert!(w.on_floor && w.pos.x < 45.0, "{:?}", w.pos);
}

// ---------------------------------------------------------------------------------------------
// Douser
// ---------------------------------------------------------------------------------------------

#[test]
fn a_douser_caps_a_lamp_nobody_minds() {
    use crate::daylight::LampState;
    let mut b = brain("douser");
    let mut w = World::at(V2::new(330.0, 0.0));
    lamps(&mut w);
    // Somebody lit the lamp and went on: it is that much nearer than they are.
    light(&mut w);
    let away = [on_floor(420.0)];
    let ev = w.until(&mut b, &away, 5.0, |b| b.winding_up());
    let (a, secs) = telegraphs(&ev)[0];
    assert!(a == AttackId::Cap && (secs - 1.2).abs() < 0.01);
    let (at, k) = douser::capping(&b).unwrap();
    assert!(at == on_floor(200.0) && k < 0.05, "a ring round the lamp");
    assert!((w.pos.x - 200.0).abs() < 20.0);
    // One blow meanwhile, and the lamp burns on.
    let mut saved = b.clone();
    saved.take_hit_from(1, side(1.0));
    assert!(!saved.attacking());
    let ev = w.until(&mut b, &away, 2.0, LIVE);
    let cap = BrainEvent::CapLamp {
        lamp: 0,
        secs: 6.0,
        blows: 1,
    };
    assert!(ev.contains(&cap));
    let lamp = |w: &World| w.day.as_ref().unwrap().lamps()[0].state();
    assert_eq!(lamp(&w), LampState::Capped { blows: 1 });
    // Then it is tired, and hurts nobody.
    w.until(&mut b, &away, 2.0, OVER);
    assert!(b.contact_damage().is_none() && !b.vulnerable());
    // The next comes for the players: nothing burns.
    let ev = w.until(&mut b, &[on_floor(260.0)], 6.0, |b| b.winding_up());
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Snuff);
}

#[test]
fn a_douser_leaves_lamps_that_are_minded_out_of_reach_or_cold() {
    let caps = |setup: fn(&mut World), t: V2| {
        let mut b = brain("douser");
        let mut w = World::at(V2::new(330.0, 0.0));
        lamps(&mut w);
        setup(&mut w);
        (0..60 * 6).any(|_| {
            let ev = w.step(&mut b, &[t]);
            telegraphs(&ev).iter().any(|(a, _)| *a == AttackId::Cap)
        })
    };
    assert!(caps(light, on_floor(420.0)));
    assert!(!caps(light, on_floor(205.0)), "somebody is beside it");
    assert!(!caps(|_| (), on_floor(420.0)), "cold");
    let pit = |w: &mut World| {
        light(w);
        w.solids = vec![
            Rect::new(-3000.0, FLOOR, 3240.0, 64.0),
            Rect::new(290.0, FLOOR, 3000.0, 64.0),
        ];
    };
    assert!(!caps(pit, on_floor(420.0)), "no way there");
}

#[test]
fn a_douser_drops_on_its_mark_and_is_stuck() {
    for (dx, up) in [(90.0, 0.0), (-80.0, 0.0), (70.0, 48.0), (26.0, 0.0)] {
        let mut b = brain("douser");
        let mut w = World::at(V2::ZERO);
        if up > 0.0 {
            w.platforms.push(Rect::new(dx - 40.0, -up, 80.0, 16.0));
        }
        let t = V2::new(dx, -up);
        w.until(&mut b, &[t], 3.0, |b| b.winding_up());
        let mark = douser::marked(&b).expect("marked");
        assert_eq!(mark, t);
        // They leave; it comes down there all the same, and only there does the rim strike.
        let gone = [V2::new(dx + 90.0, 0.0)];
        let mut rim = 0;
        while b.mode != Mode::Recover {
            w.step(&mut b, &gone);
            if let Some((r, ..)) = b.strike(w.pos) {
                assert!((w.pos - mark).length() < 6.0, "{:?} vs {mark:?}", w.pos);
                assert!((r.center().x - mark.x).abs() < 6.0 && r.size.x <= 40.0);
                rim += 1;
            }
        }
        assert!((5..=9).contains(&rim), "{rim}");
        assert!(b.vulnerable() && b.contact_damage().is_none());
        assert!(douser::marked(&b).is_none());
        assert_eq!(b.sprite_anim(V2::ZERO), "stuck");
    }
}

// ---------------------------------------------------------------------------------------------
// Swathe
// ---------------------------------------------------------------------------------------------

#[test]
fn a_swathe_is_furniture_until_somebody_is_near_or_strikes_it() {
    let mut b = brain("swathe");
    let mut w = World::at(V2::ZERO);
    let far = [V2::new(85.0, 0.0)];
    for _ in 0..600 {
        assert!(w.step(&mut b, &far).is_empty());
        assert!(shroud::hidden(&b) && !b.aggro && b.contact_damage().is_none());
        assert!(!b.shows_itself() && !b.draws_aim(), "nothing gives it away");
        assert_eq!((b.sprite_anim(V2::ZERO), w.pos.x), ("hidden", 0.0));
    }
    // Struck from wherever: found out, and not pushed about as furniture.
    let mut c = b.clone();
    assert_eq!(c.take_hit_from(5, side(1.0)), HitResult::Damaged);
    assert_eq!((c.mode, c.sprite_anim(V2::ZERO)), (Mode::Intro, "rise"));
    let mut c = b.clone();
    let shooter = V2::new(300.0, 0.0);
    assert_eq!(
        c.take_shot(5, side(-1.0), V2::ZERO, shooter),
        HitResult::Damaged
    );
    assert_eq!(c.mode, Mode::Intro);
    // Somebody near: it gets up first, harmless, and then the sheet goes up.
    let near = [V2::new(30.0, 0.0)];
    let mut rising = 0;
    while !b.winding_up() {
        w.step(&mut b, &near);
        assert!(b.mode != Mode::Intro || b.contact_damage().is_none());
        rising += u32::from(b.mode == Mode::Intro);
    }
    assert!(rising > 18 && b.shows_itself());
    w.until(&mut b, &near, 2.0, OVER);
    assert!(b.vulnerable() && b.contact_damage().is_none());
    assert_eq!(b.sprite_anim(V2::ZERO), "flat");
    // Everybody leaves: it goes home and is furniture again.
    w.until(&mut b, &[], 16.0, shroud::hidden);
    assert!(w.pos.x.abs() < 12.0, "{:?}", w.pos);
}

#[test]
fn a_billow_comes_down_to_both_sides_when_the_cloth_does() {
    let near = [V2::new(30.0, 0.0)];
    let mut b = brain("swathe");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &near, 4.0, LIVE);
    let (mut before, mut live) = (0.0, 0.0);
    while b.mode == Mode::Attack {
        match b.strike(w.pos) {
            None => before += DT,
            Some((r, ..)) => {
                live += DT;
                for x in [-40.0f32, -10.0, 10.0, 40.0] {
                    assert!(r.intersects(&player(V2::new(x, 0.0))), "{x}");
                }
                for (x, y) in [(-50.0, 0.0), (50.0, 0.0), (30.0, -26.0)] {
                    assert!(!r.intersects(&player(V2::new(x, y))), "{x} {y}");
                }
            }
        }
        assert_eq!(
            pose::pre_impact(&b),
            b.mode == Mode::Attack && b.strike(w.pos).is_none()
        );
        w.step(&mut b, &near);
    }
    assert!(
        (0.08..0.12).contains(&before) && live > 0.15,
        "{before} {live}"
    );
}

// ---------------------------------------------------------------------------------------------
// Castor
// ---------------------------------------------------------------------------------------------

#[test]
fn a_castor_comes_back_twice_a_little_slower_and_tips_over() {
    // Between two walls, and on a beam with nothing at its ends.
    for beam in [false, true] {
        let mut b = brain("castor");
        let mut w = World::at(V2::ZERO);
        if beam {
            w.solids = vec![Rect::new(-90.0, 0.0, 180.0, 16.0)];
        } else {
            w.span = (-90.0, 90.0);
        }
        let t = [V2::new(60.0, 0.0)];
        w.until(&mut b, &t, 3.0, LIVE);
        let (mut turns, mut speeds, mut dir) = (0, vec![w.vel.x.abs()], b.facing);
        while b.mode == Mode::Attack {
            w.step(&mut b, &t);
            assert!(w.on_floor && w.pos.x.abs() < 95.0, "{:?}", w.pos);
            if b.facing != dir {
                (turns, dir) = (turns + 1, b.facing);
                assert!(rebounder::bouncing(&b));
                assert_eq!(b.sprite_anim(w.vel), "bounce");
            }
            if !rebounder::bouncing(&b) && b.mode == Mode::Attack {
                speeds.push(w.vel.x.abs());
            }
        }
        assert_eq!(turns, 2, "beam {beam}");
        speeds.retain(|v| *v > 1.0);
        speeds.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        assert!(
            speeds.len() == 3 && speeds.is_sorted_by(|a, b| a > b),
            "{speeds:?}"
        );
        assert!(b.mode == Mode::Stunned && b.vulnerable() && b.contact_damage().is_none());
        assert_eq!(b.sprite_anim(V2::ZERO), "tipped");
    }
}

#[test]
fn only_a_down_slash_tips_a_castor_early() {
    let t = [V2::new(100.0, 0.0)];
    let mut b = brain("castor");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &t, 3.0, LIVE);
    assert_eq!(b.take_hit_from(1, side(-1.0)), HitResult::Damaged);
    assert_eq!(b.mode, Mode::Attack, "blows go home and don't stop it");
    assert_eq!(b.take_hit_from(1, DOWN), HitResult::Damaged);
    assert_eq!(b.mode, Mode::Stunned);
}

// ---------------------------------------------------------------------------------------------
// Pincushion
// ---------------------------------------------------------------------------------------------

#[test]
fn two_blows_in_a_second_and_the_pins_fly() {
    let t = [V2::new(24.0, 0.0)];
    let blows = |gaps: &[f32]| {
        let mut b = brain("pincushion");
        let mut w = World::at(V2::ZERO);
        b.take_hit_from(1, side(1.0));
        for g in gaps {
            for _ in 0..(g / DT).round() as u32 {
                w.step(&mut b, &[]);
            }
            b.take_hit_from(1, side(1.0));
        }
        b.winding_up() && b.n == AttackId::Pins
    };
    assert!(!blows(&[]) && !blows(&[1.2]) && !blows(&[1.2, 1.2, 1.2]));
    assert!(blows(&[0.5]) && blows(&[0.95]) && blows(&[1.2, 0.3]));
    // Two at the same moment (a friend's, or two arrows of a volley) are one.
    assert!(!blows(&[0.0]) && !blows(&[0.05]));
    // Harm over time is none, nor is what comes while it is bare.
    let mut b = brain("pincushion");
    let mut w = World::at(V2::ZERO);
    for _ in 0..120 {
        w.step(&mut b, &[]);
        b.take_hit(0);
        b.hp = b.max_hp;
    }
    assert!(!b.attacking());
    b.take_hit_from(1, side(1.0));
    w.step(&mut b, &t);
    for _ in 0..10 {
        w.step(&mut b, &t);
    }
    b.take_hit_from(1, side(1.0));
    assert_eq!(b.sprite_anim(V2::ZERO), "swell");
    let ev = w.until(&mut b, &t, 1.0, LIVE);
    let pins = fired(&ev, "pin");
    assert_eq!(pins.len(), 8);
    assert!(pins.iter().all(|(_, v)| v.y < 0.0), "upwards, all of them");
    assert_eq!(pins.iter().filter(|(_, v)| v.x > 0.0).count(), 4);
    w.until(&mut b, &t, 1.0, OVER);
    assert!(b.vulnerable() && b.contact_damage().is_none() && b.t > 2.4);
    let mut secs = 0.0;
    while b.mode == Mode::Recover {
        b.take_hit_from(1, side(1.0));
        b.hp = b.max_hp;
        secs += DT;
        w.step(&mut b, &t);
    }
    assert!((2.4..2.6).contains(&secs), "{secs}");
}

/// Whoever hammers away from afar gets as many of them as whoever stands next to it.
#[test]
fn arrows_are_blows_and_the_pins_come_down_on_archers_too() {
    let mut b = brain("pincushion");
    let mut w = World::at(V2::ZERO);
    let from = V2::new(190.0, 0.0);
    b.blow_pct = 50;
    b.take_shot(1, side(-1.0), w.pos, from);
    for _ in 0..24 {
        w.step(&mut b, &[from]);
    }
    b.blow_pct = 50;
    b.take_shot(1, side(-1.0), w.pos, from);
    assert!(b.winding_up() && b.n == AttackId::Pins);
    w.until(&mut b, &[from], 1.0, LIVE);
    // Where along the floor a standing body is struck.
    // (On their way out, and until the last has come down.)
    let (mut out, mut struck) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    for n in 0..150 {
        w.step(&mut b, &[from]);
        for p in w.shots.iter().filter(|p| p.live()) {
            for i in 0..70 {
                if p.touches(&player(V2::new(i as f32 * 5.0, 0.0))) {
                    struck.insert(i * 5);
                    if n < 45 {
                        out.insert(i * 5);
                    }
                }
            }
        }
    }
    println!("pins strike at {out:?}, {struck:?}");
    assert!(
        struck.contains(&15) && struck.contains(&20),
        "standing at it"
    );
    assert!(
        (70..150).step_by(5).all(|x| !out.contains(&x)),
        "over one's head after a step back"
    );
    assert!(
        struck.iter().any(|x| *x > 150),
        "and further out they rain down"
    );
    assert!(
        (60..340).step_by(5).filter(|x| !struck.contains(x)).count() > 24,
        "with room between"
    );
}

// ---------------------------------------------------------------------------------------------
// Quarterjack
// ---------------------------------------------------------------------------------------------

/// However they came to be there, whatever they were at, however many players: one beat for all.
#[test]
fn every_quarterjack_strikes_on_the_same_beat() {
    for players in [1usize, 8] {
        let mut all: Vec<(EnemyBrain, World, f64)> = (0..7)
            .map(|i| {
                let mut w = World::at(V2::new(i as f32 * 40.0 - 120.0, 0.0));
                // (It is there from this moment on.)
                w.clock = f64::from(i) * 1.37 + 1000.0;
                (brain("quarterjack"), w, 0.0)
            })
            .collect();
        let mut n = 0;
        for i in 0..(60 * 40) {
            let ts: Vec<V2> = (0..players)
                .map(|p| V2::new(((i as f32) * 0.01 + p as f32).sin() * 150.0, 0.0))
                .collect();
            for (b, w, up) in &mut all {
                let was = b.mode;
                let ev = w.step(b, &ts);
                for (a, secs) in telegraphs(&ev) {
                    if a == AttackId::Strike {
                        assert!(secs >= chimer::RAISE);
                        *up = w.clock;
                    }
                }
                if was != Mode::Attack && b.mode == Mode::Attack && b.n == AttackId::Strike {
                    n += 1;
                    let off = w.clock.rem_euclid(chimer::BEAT);
                    assert!(off < 0.03, "{off}");
                    assert!(w.clock - *up >= f64::from(chimer::RAISE) - 1e-3);
                    let rings = fired(&ev, "chime_ring");
                    assert!(rings.len() == 2 && rings[0].1.x * rings[1].1.x < 0.0);
                }
            }
        }
        assert!(n > 60, "{n}");
    }
}

/// Held up, chilled, hastened, a clock set forward or back, taken up in the middle: the stroke comes on the
/// beat after its whole warning, or not at all.
#[test]
fn no_stroke_comes_early_or_off_the_beat() {
    let t = [V2::new(60.0, 0.0)];
    let (mut struck, mut skipped) = (0, 0);
    for case in 0..9 {
        for at in 0..54 {
            let mut b = brain("quarterjack");
            b.facing = 1;
            let (mut clock, mut time) = (1.0f64, 50.0f64);
            let (mut pos, mut up) = (V2::ZERO, None);
            let (mut hold, mut since) = (0, 0);
            for _ in 0..(60 * 7) {
                clock += f64::from(DT);
                time += f64::from(DT);
                since += u32::from(up.is_some());
                if up.is_some() && since == at + 1 {
                    match case {
                        1 => hold = 6,
                        2 => hold = 40,
                        5 => clock += 0.4,
                        6 => clock += 2.5,
                        7 => clock -= 0.5,
                        8 => {
                            let mut next = brain("quarterjack");
                            next.facing = b.facing;
                            next.restore(&b.wire());
                            b = next;
                        }
                        _ => {}
                    }
                }
                if hold > 0 {
                    hold -= 1;
                    continue;
                }
                let dt = match case {
                    3 => DT * 0.6,
                    4 => DT * 1.4,
                    _ => DT,
                };
                let mut s = Sense::new(dt, pos, &t);
                (s.clock, s.time) = (clock, time);
                let was = b.mode;
                pos.x += b.tick(&s).vx * DT;
                for (a, secs) in telegraphs(&std::mem::take(&mut b.events)) {
                    if a == AttackId::Strike {
                        assert!(secs >= chimer::RAISE, "{secs}");
                        (up, since) = (Some(time), 0);
                    }
                }
                let Some(from) = up else { continue };
                if was == Mode::Windup && b.mode == Mode::Attack && b.n == AttackId::Strike {
                    let off = clock.rem_euclid(chimer::BEAT);
                    let off = off.min(chimer::BEAT - off);
                    assert!(
                        time - from >= 0.89,
                        "case {case} at {at}: after {}",
                        time - from
                    );
                    assert!(off <= 0.13, "case {case} at {at}: {off} off the beat");
                    (struck, up) = (struck + 1, None);
                } else if b.mode == Mode::Recover {
                    (skipped, up) = (skipped + 1, None);
                }
            }
        }
    }
    assert!(struck > 300 && skipped > 40, "{struck} {skipped}");
}

#[test]
fn a_quarterjack_shoves_between_strokes_and_never_over_one() {
    let mut b = brain("quarterjack");
    let mut w = World::at(V2::ZERO);
    let (mut shoves, mut strokes, mut beats) = (0, 0, 0);
    for _ in 0..(60 * 40) {
        let t = [w.pos + V2::new(24.0, 0.0)];
        for (a, _) in telegraphs(&w.step(&mut b, &t)) {
            match a {
                AttackId::Strike => strokes += 1,
                _ => shoves += 1,
            }
        }
        beats += u32::from(w.clock.rem_euclid(chimer::BEAT) < f64::from(DT));
    }
    assert_eq!(strokes, beats, "none was missed for a shove");
    assert!(shoves >= 8, "{shoves}");
    // Nobody about: it stands still and rings for nobody.
    let mut b = brain("quarterjack");
    let mut w = World::at(V2::ZERO);
    for _ in 0..600 {
        assert!(w.step(&mut b, &[V2::new(900.0, 0.0)]).is_empty());
    }
}

// ---------------------------------------------------------------------------------------------
// All of them
// ---------------------------------------------------------------------------------------------

/// A zone made again every other tick, all the way through every attack: nothing gets stuck, the same shots
/// leave.
#[test]
fn every_attack_goes_on_from_the_wire() {
    for (key, attack, dx) in [
        ("dustkin", AttackId::Tumble, 70.0),
        ("douser", AttackId::Snuff, 80.0),
        ("swathe", AttackId::Billow, 20.0),
        ("castor", AttackId::Run, 100.0),
        ("pincushion", AttackId::Jab, 22.0),
        ("pincushion", AttackId::Pins, 22.0),
        ("quarterjack", AttackId::Strike, 60.0),
    ] {
        let play = |swap: bool| {
            let t = [V2::new(dx, 0.0)];
            let (mut b, mut w) = (brain(key), World::at(V2::ZERO));
            w.span = (-120.0, 120.0);
            if attack == AttackId::Pins {
                b.take_hit_from(1, side(1.0));
                for _ in 0..12 {
                    w.step(&mut b, &[]);
                }
                b.take_hit_from(1, side(1.0));
            }
            let mut ev = w.until(&mut b, &t, 5.0, |b| b.winding_up() && b.n == attack);
            let mut ended = false;
            for i in 0..(60 * 9) {
                ev.extend(w.step(&mut b, &t));
                if swap && i % 2 == 0 {
                    let mut next = brain(key);
                    next.facing = b.facing;
                    next.restore(&b.wire());
                    assert_eq!(next.sprite_anim(V2::ZERO), b.sprite_anim(V2::ZERO));
                    assert_eq!(next.strike(w.pos), b.strike(w.pos));
                    assert_eq!(next.vulnerable(), b.vulnerable());
                    b = next;
                }
                if !b.attacking() {
                    ended = true;
                    break;
                }
            }
            assert!(ended, "{key} {attack:?}: stuck in {:?}", b.mode);
            let shots = ev
                .iter()
                .filter(|e| matches!(e, BrainEvent::Fire { .. }))
                .count();
            (shots, w.pos, b.mode)
        };
        let (a, b) = (play(false), play(true));
        assert_eq!((a.0, a.2), (b.0, b.2), "{key} {attack:?}");
        assert!((a.1 - b.1).length() < 8.0, "{key} {attack:?} {a:?} {b:?}");
    }
}

#[test]
fn what_happens_is_heard_on_puppets_too() {
    use super::cues::{Look, sound};
    let cases: [(&str, V2, &[&str]); 6] = [
        ("dustkin", V2::new(70.0, 0.0), &["dustkin_roll"]),
        ("douser", V2::new(80.0, 0.0), &["douser_drop"]),
        ("swathe", V2::new(30.0, 0.0), &["swathe_fall"]),
        (
            "castor",
            V2::new(60.0, 0.0),
            &["castor_bounce", "castor_tip"],
        ),
        ("pincushion", V2::new(24.0, 0.0), &["pincushion_pins"]),
        ("quarterjack", V2::new(60.0, 0.0), &["quarterjack_strike"]),
    ];
    for (key, t, want) in cases {
        let mut b = brain(key);
        let mut w = World::at(V2::ZERO);
        w.span = (-90.0, 90.0);
        let mut p = brain(key);
        let (mut was, mut heard) = (Look::of(&p), Vec::new());
        for i in 0..(60 * 9) {
            w.step(&mut b, &[t]);
            if key == "pincushion" && (i == 100 || i == 130) {
                b.take_hit_from(1, side(1.0));
            }
            if i % 4 == 0 {
                p.restore(&b.wire());
            }
            heard.extend(sound(was, &p));
            was = Look::of(&p);
        }
        for s in want {
            assert!(heard.contains(s), "{key}: {s} in {heard:?}");
        }
    }
}

/// The hurtbox and the feet are the sheet's.
#[test]
fn eaves_sheets_fit_their_boxes() {
    let json = include_str!("../../../../godot/assets/enemies/enemies.json");
    let (m, _) = crate::sheet::parse_manifest(json).unwrap();
    let rows: [(&str, &[&str]); 6] = [
        (
            "dustkin",
            &[
                "idle",
                "walk",
                "idle_thick",
                "walk_thick",
                "roll",
                "recover",
            ],
        ),
        (
            "douser",
            &["idle", "walk", "capping", "drop", "recover", "stuck"],
        ),
        ("swathe", &["hidden", "rise", "walk", "billow", "flat"]),
        ("castor", &["idle", "walk", "run", "bounce", "tipped"]),
        (
            "pincushion",
            &["idle", "walk", "jab", "pins", "bare", "recover"],
        ),
        (
            "quarterjack",
            &["idle", "walk", "strike", "shove", "recover"],
        ),
    ];
    for (key, rows) in rows {
        let def = &m[key];
        for r in rows.iter().chain(&["hurt", "death"]) {
            assert!(def.animations.contains_key(*r), "{key}: missing row {r}");
        }
        let k = catalog().by_name(key).unwrap();
        let hb = &def.extra["hitbox"];
        let at = |i: usize| hb[i].as_f64().unwrap() as f32;
        assert_eq!([at(2), at(3)], k.size, "{key}");
        let feet = [at(0) + at(2) / 2.0, at(1) + at(3)];
        assert_eq!(feet, k.sprite_feet, "{key}: feet");
    }
}
