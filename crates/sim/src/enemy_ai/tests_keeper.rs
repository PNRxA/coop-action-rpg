//! The Caretaker (keeper-style boss) in an arena like its own: three lamps, their caps, and the great sheet.
//! (That its other moves can be avoided: the game's `logic/foes_dodged.rs`.)

use super::boss::pattern_attack;
use super::keeper::{self, Sheet, covers, falls, sheet, tangled};
use super::tests_dusk::stage::*;
use super::*;
use crate::daylight::Daylight;
use crate::zone::ZoneDef;

/// As in `last_shutter.zone`: its middle, the floor, and the lamps from its middle.
const MID: f32 = 808.0;
const FLOOR: f32 = 160.0;
const HALF: f32 = 344.0;
const LAMPS: [f32; 3] = [-240.0, 16.0, 272.0];

fn at(x: f32) -> V2 {
    V2::new(MID + x, FLOOR)
}

/// Its arena, everything dark, and the boss awake in `phase` at `x`.
fn arena(phase: u8, x: f32) -> (EnemyBrain, World) {
    let air = format!("#{}#\n", ".".repeat(76)).repeat(8);
    let rock = "#".repeat(78);
    let mut floor: Vec<char> = format!("#P{}#", ".".repeat(75)).chars().collect();
    for (col, c) in [(35, 'K'), (51, 'N'), (67, 'K')] {
        floor[col] = c;
    }
    let floor: String = floor.into_iter().collect();
    let z = format!(
        "zone t\nbiome eaves\nmap 0 0\nlegend K wakelamp -4 0 9 9\nlegend N wakelamp -5 0 9 9\n\
         grid\n{rock}\n{air}{floor}\n{rock}\nend\n"
    );
    let day = Daylight::new(&ZoneDef::parse(&z).unwrap());
    let lamps: Vec<f32> = day.lamps().iter().map(|l| l.at.x - MID).collect();
    assert_eq!(lamps, LAMPS);
    let mut b = brain("caretaker");
    b.home = at(0.0);
    b.phase = phase;
    b.mode = Mode::Idle;
    b.max_hp = 1_000_000;
    b.hp = b.max_hp;
    let mut w = World::at(at(x));
    w.day = Some(day);
    w.solids = vec![Rect::new(-3000.0, FLOOR, 6000.0, 64.0)];
    w.span = (MID - HALF, MID + HALF);
    (b, w)
}

/// `a` is the next move of its pattern.
fn next(b: &mut EnemyBrain, a: AttackId) {
    b.r = (0..)
        .find(|r| pattern_attack(&b.def.ai.boss, b.phase, *r) == a)
        .unwrap();
    b.cd = 0.0;
}

fn cap(w: &mut World, i: usize) {
    w.day.as_mut().unwrap().lamps_mut()[i].put_cap(14.0, 3);
}

fn free(w: &World) -> Vec<usize> {
    let lamps = w.day.as_ref().unwrap().lamps();
    (0..3).filter(|i| !lamps[*i].capped()).collect()
}

/// The one promise of this fight: wherever somebody stands, whatever is capped, in every phase, alone or with seven
/// others, an ordinary run from what they see gets them into a light before the sheet is down.
#[test]
fn a_cover_leaves_everybody_a_lamp_within_a_plain_run() {
    const RUN: f32 = 120.0;
    const LATE: f32 = 0.3;
    let capped: [&[usize]; 7] = [&[], &[0], &[1], &[2], &[0, 1], &[0, 2], &[1, 2]];
    let mut freed = 0;
    for phase in 1..=3 {
        for caps in capped {
            for players in [1usize, 8] {
                for i in 0..43 {
                    let x = -336.0 + 16.0 * i as f32;
                    let (mut b, mut w) = arena(phase, 0.0);
                    caps.iter().for_each(|c| cap(&mut w, *c));
                    next(&mut b, AttackId::Cover);
                    // (The others anywhere else.)
                    let mut feet: Vec<V2> = (0..players)
                        .map(|p| at((x + 336.0 + 96.0 * p as f32) % 672.0 - 336.0))
                        .collect();
                    w.players = players as u32;
                    let ev = w.until(&mut b, &feet, 3.0, |b| b.winding_up());
                    let (a, warned) = telegraphs(&ev)[0];
                    assert_eq!(a, AttackId::Cover);
                    freed += free(&w).len() - (3 - caps.len());
                    let mut secs = 0.0;
                    let mut fell = false;
                    while b.mode != Mode::Recover {
                        w.step(&mut b, &feet);
                        secs += DT;
                        let lamps: Vec<f32> = free(&w).iter().map(|i| at(LAMPS[*i]).x).collect();
                        assert!(!lamps.is_empty(), "one is always left");
                        for f in feet.iter_mut().filter(|_| secs > LATE) {
                            let to = lamps
                                .iter()
                                .min_by(|a, b| (*a - f.x).abs().total_cmp(&(*b - f.x).abs()))
                                .unwrap();
                            f.x += (to - f.x).clamp(-RUN * DT, RUN * DT);
                        }
                        assert!(b.contact_damage().is_none(), "the way past it is free");
                        if falls(&b) {
                            fell = true;
                            assert!(secs >= warned, "{secs}");
                            for f in &feet {
                                assert!(
                                    !covers(&b, w.day.as_ref(), *f),
                                    "phase {phase}, caps {caps:?}, {players} players: from {x} to {} in {secs}",
                                    f.x - MID
                                );
                            }
                        }
                    }
                    assert!(fell);
                }
            }
        }
    }
    assert!(freed > 50, "it lets go of caps where it has to: {freed}");
}

#[test]
fn the_sheet_strikes_everybody_but_whoever_is_in_a_burning_light() {
    let (mut b, mut w) = arena(1, 0.0);
    cap(&mut w, 2);
    next(&mut b, AttackId::Cover);
    // Somebody at the left lamp, nobody at the middle one, the right one is capped.
    let keeper = [at(LAMPS[0])];
    w.until(&mut b, &keeper, 6.0, falls);
    let day = w.day.as_ref();
    for i in 0..85 {
        let x = -336.0 + 8.0 * i as f32;
        for up in [0.0, 48.0, 96.0, 190.0] {
            let p = at(x) - V2::new(0.0, up);
            let lit = (x - LAMPS[0]).abs() < 71.0 && up < 120.0;
            if (x - LAMPS[0]).abs() > 73.0 || lit {
                assert_eq!(covers(&b, day, p), !lit, "{x} {up}");
            }
        }
    }
    // Neither outside the arena, nor with the sheet still up or already down.
    assert!(!covers(&b, day, at(430.0)));
    let mut secs = 0.0;
    while falls(&b) {
        w.step(&mut b, &keeper);
        secs += DT;
    }
    assert!((0.15..0.25).contains(&secs), "{secs}");
    assert!(!covers(&b, w.day.as_ref(), at(150.0)));
    // Nobody at full health falls to it, however strong it is.
    assert_eq!(keeper::cover_harm(&b, 9000, 1000), 600);
    assert_eq!(keeper::cover_harm(&b, 90, 1000), 90);
}

#[test]
fn the_sheet_goes_up_falls_and_lies_the_same_on_every_screen() {
    let (mut b, mut w) = arena(3, 0.0);
    next(&mut b, AttackId::Cover);
    let t = [at(LAMPS[1])];
    let mut last = -1.0;
    let mut seen = [false; 3];
    w.until(&mut b, &t, 3.0, |b| b.winding_up());
    while let Some(s) = sheet(&b) {
        let k = match s {
            Sheet::Up(k) => {
                seen[0] = true;
                k
            }
            Sheet::Falls(k) => {
                seen[1] = true;
                1.0 + k
            }
            Sheet::Lies(k) => {
                seen[2] = true;
                2.0 + k
            }
        };
        assert!(k >= last, "{last} {k}");
        last = k;
        let mut p = brain("caretaker");
        p.restore(&b.wire());
        assert_eq!(sheet(&p), Some(s));
        w.step(&mut b, &t);
    }
    assert_eq!(seen, [true; 3]);
}

#[test]
fn it_stands_tangled_and_open_for_four_seconds() {
    let (mut b, mut w) = arena(1, 0.0);
    next(&mut b, AttackId::Cover);
    let t = [at(LAMPS[1])];
    w.until(&mut b, &t, 6.0, tangled);
    let hp = b.hp;
    b.take_hit(100);
    assert_eq!(hp - b.hp, 150);
    let (spot, pct) = b.weak_spot(w.pos).unwrap();
    assert!(pct[0] > 100 && pct[1] > 100 && b.opening());
    assert!(b.hurt_rect(w.pos).contains(spot.center()));
    // Every blow is for that: none counts towards a stagger, and nothing cuts it short.
    let mut secs = 0.0;
    while tangled(&b) {
        b.take_hit_from(1, side(1.0));
        assert!(b.contact_damage().is_none());
        w.step(&mut b, &t);
        secs += DT;
    }
    assert!((3.9..4.1).contains(&secs), "{secs}");
    assert_eq!(b.meter, 0);
    assert!(b.weak_spot(w.pos).is_none() && b.contact_damage().is_some());
}

#[test]
fn it_caps_the_lamp_of_whoever_is_near_and_never_the_last() {
    for phase in 1..=3 {
        for i in 0..22 {
            let x = -336.0 + 32.0 * i as f32;
            let (mut b, mut w) = arena(phase, 100.0);
            next(&mut b, AttackId::Reach);
            let t = [at(x)];
            let (mut caps, mut secs) = (Vec::new(), 0.0);
            while secs < 12.0 && (caps.is_empty() || b.k > 0 || b.attacking()) {
                for e in w.step(&mut b, &t) {
                    match e {
                        BrainEvent::Telegraph {
                            attack: AttackId::Reach,
                            secs,
                            aim,
                        } => {
                            assert!((secs - 1.0).abs() < 0.01);
                            let (ring, k) = keeper::capping(&b).unwrap();
                            assert!(ring == aim && k < 0.05);
                            // The cone on its pole comes down on that lamp.
                            let cone = w.pos.x + f32::from(b.facing) * b.def.ai.boss.reach_at;
                            assert!((cone - aim.x).abs() <= 10.0, "{cone} {aim:?}");
                        }
                        BrainEvent::CapLamp { lamp, secs, blows } => {
                            assert_eq!((secs, blows), (14.0, 3));
                            caps.push(lamp);
                        }
                        _ => {}
                    }
                }
                assert!(!free(&w).is_empty());
                secs += DT;
            }
            assert_eq!(caps.len(), if phase == 1 { 1 } else { 2 });
            if phase == 1 && x.abs() < 100.0 {
                assert_eq!(caps, [1], "theirs: {x}");
            }
        }
    }
}

/// Minutes of it, alone and with eight, who do what players do: every move of every phase comes, no wind-up is
/// short, one lamp is always free, and it never sticks anywhere.
#[test]
fn the_whole_fight_goes_round() {
    for players in [1usize, 3, 8] {
        for phase in 1..=3u8 {
            let (mut b, mut w) = arena(phase, 0.0);
            w.players = players as u32;
            let mut seen: Vec<AttackId> = Vec::new();
            let mut idle = 0.0f32;
            for i in 0..(60 * 120) {
                let ts: Vec<V2> = (0..players)
                    .map(|p| at((i as f32 * 0.004 + p as f32 * 1.7).sin() * 330.0))
                    .collect();
                for (a, secs) in telegraphs(&w.step(&mut b, &ts)) {
                    assert!(secs >= 0.45, "{a:?} {secs}");
                    if !seen.contains(&a) {
                        seen.push(a);
                    }
                    idle = 0.0;
                }
                idle += DT;
                assert!(
                    idle < 11.0,
                    "phase {phase}: stuck in {:?} {:?}",
                    b.mode,
                    b.n
                );
                assert!(!free(&w).is_empty());
                assert!((w.pos.x - MID).abs() < HALF);
            }
            for n in &b.def.ai.boss.patterns[usize::from(phase) - 1] {
                let a = AttackId::from_name(n);
                assert!(
                    seen.contains(&a),
                    "{players} in phase {phase}: no {a:?} in {seen:?}"
                );
            }
        }
    }
}

/// Up on a ledge nobody is out of its reach: the broom comes down from above.
#[test]
fn a_ledge_is_no_shelter_from_its_beat() {
    for up in [48.0, 96.0] {
        for x in [-300.0f32, -120.0, 60.0, 300.0] {
            let (mut b, mut w) = arena(1, -40.0);
            next(&mut b, AttackId::Beat);
            let t = at(x) - V2::new(0.0, up);
            w.until(&mut b, &[t], 6.0, |b| b.winding_up());
            assert_eq!(b.n, AttackId::Beat);
            assert!(
                (keeper::marked(&b).unwrap().x - t.x).abs() < 14.0,
                "{x} {up}"
            );
            w.until(&mut b, &[t], 2.0, |b| b.strike(V2::ZERO).is_some());
            let (r, ..) = b.strike(w.pos).unwrap();
            assert!(r.intersects(&player(t)), "{x} {up}: {r:?}");
        }
    }
}

#[test]
fn a_beat_and_a_sweep_strike_where_they_are_drawn() {
    let (mut b, mut w) = arena(1, 0.0);
    next(&mut b, AttackId::Beat);
    let t = [at(70.0)];
    w.until(&mut b, &t, 3.0, |b| b.winding_up());
    let mark = keeper::marked(&b).unwrap();
    let mut waves = Vec::new();
    while b.mode != Mode::Recover {
        waves.extend(fired(&w.step(&mut b, &t), "beat_wave"));
        if let Some((r, ..)) = b.strike(w.pos) {
            assert!((r.center().x - mark.x).abs() < 1.0);
        }
    }
    assert!(waves.len() == 2 && waves[0].1.x * waves[1].1.x < 0.0);
    // The broom: in front, low; a roll of dust runs on.
    let (mut b, mut w) = arena(1, 0.0);
    next(&mut b, AttackId::Broom);
    let mut dust = Vec::new();
    let (mut front, mut behind, mut over) = (false, false, false);
    w.until(&mut b, &t, 3.0, |b| b.winding_up());
    while b.mode != Mode::Recover {
        dust.extend(fired(&w.step(&mut b, &t), "dust_roll"));
        if let Some((r, ..)) = b.strike(w.pos) {
            front |= r.intersects(&player(at(85.0)));
            behind |= r.intersects(&player(at(-20.0)));
            over |= r.intersects(&player(at(60.0) - V2::new(0.0, 30.0)));
        }
    }
    assert!(front && !behind && !over);
    assert!(dust.len() == 1 && dust[0].1.x > 0.0);
}

#[test]
fn spring_clean_runs_the_whole_room_and_back() {
    for x in [-200.0f32, 0.0, 250.0] {
        let (mut b, mut w) = arena(3, x);
        next(&mut b, AttackId::SpringClean);
        let t = [at(x + 80.0)];
        w.until(&mut b, &t, 2.0, LIVE);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        while keeper::cleaning(&b) {
            w.step(&mut b, &t);
            (lo, hi) = (lo.min(w.pos.x - MID), hi.max(w.pos.x - MID));
            if !keeper::cleaning(&b) {
                break;
            }
            let r = b.contact_rect(w.pos);
            assert!(r.size.y <= 40.0, "low enough to jump");
            assert!(
                !r.intersects(&player(w.pos - V2::new(0.0, 48.0))),
                "a ledge is over it"
            );
        }
        assert!(hi > 290.0 && lo < -290.0, "from {x}: {lo} to {hi}");
    }
}

#[test]
fn mothballs_go_to_one_player_after_another() {
    let count = |players: usize, phase: u8| {
        let (mut b, mut w) = arena(phase, 0.0);
        next(&mut b, AttackId::Shake);
        w.players = players as u32;
        let ts: Vec<V2> = (0..players).map(|p| at(60.0 + 30.0 * p as f32)).collect();
        let ev = w.until(&mut b, &ts, 9.0, |b| b.mode == Mode::Recover);
        let balls = fired(&ev, "mothball");
        let mut ways: Vec<_> = balls
            .iter()
            .map(|(_, v)| (v.x as i32, v.y as i32))
            .collect();
        ways.sort_unstable();
        ways.dedup();
        (balls.len(), ways.len())
    };
    assert_eq!(count(1, 2), (4, 1));
    assert_eq!(count(4, 2), (8, 4), "everybody gets some");
    assert!(count(8, 3) == (15, 8));
}

/// Its cones come off when it falls and when the fight begins anew.
#[test]
fn its_caps_end_with_the_fight() {
    let off = |ev: &[BrainEvent]| {
        let n = |e: &&BrainEvent| matches!(e, BrainEvent::UncapLamp { .. });
        ev.iter().filter(n).count()
    };
    let (mut b, mut w) = arena(1, 0.0);
    b.take_hit(b.max_hp * 2);
    assert!(off(&b.events) >= 3);
    let (mut b, _) = arena(2, 0.0);
    let ev = w.until(&mut b, &[], 6.0, |b| b.phase == 0);
    assert!(off(&ev) >= 3);
    assert_eq!((b.hp, b.sprite_anim(V2::ZERO)), (b.max_hp, "rest"));
    assert!(b.contact_damage().is_none());
}

/// The blows fall where their sounds have them (docs/EAVES.md; the manifest's `when`).
#[test]
fn the_blows_fall_on_their_sounds() {
    for phase in 1..=3 {
        for (attack, crash) in [
            (AttackId::Broom, 0.70),
            (AttackId::Beat, 0.85),
            (AttackId::Reach, 1.0),
            (AttackId::Cover, if phase == 3 { 2.0 } else { 2.6 }),
        ] {
            let (mut b, mut w) = arena(phase, 0.0);
            next(&mut b, attack);
            let t = [at(70.0)];
            w.until(&mut b, &t, 6.0, |b| b.winding_up());
            assert_eq!(b.n, attack);
            let mut secs = 0.0;
            while b.mode == Mode::Windup
                || matches!(attack, AttackId::Broom | AttackId::Beat) && b.strike(w.pos).is_none()
            {
                w.step(&mut b, &t);
                secs += DT;
            }
            assert!((secs - crash).abs() <= 0.1, "{attack:?} p{phase}: {secs}");
        }
    }
}

#[test]
fn between_phases_blows_ring_off_it_and_a_cover_is_dropped() {
    let (mut b, mut w) = arena(2, 0.0);
    next(&mut b, AttackId::Cover);
    let t = [at(LAMPS[1])];
    w.until(&mut b, &t, 3.0, |b| b.winding_up());
    b.hp = b.max_hp * 34 / 100;
    b.take_hit_from(b.max_hp / 50, side(1.0));
    assert_eq!((b.mode, b.phase), (Mode::PhaseShift, 3));
    assert!(sheet(&b).is_none());
    assert_eq!(b.sprite_anim(V2::ZERO), "unveil");
    assert_eq!(b.take_hit_from(500, side(1.0)), HitResult::Blocked);
    w.until(&mut b, &t, 6.0, |b| b.mode == Mode::Idle);
    assert_eq!(b.take_hit_from(500, side(1.0)), HitResult::Damaged);
}

/// A zone made again every other tick, all the way through every attack: the same shots, caps and boxes.
#[test]
fn every_attack_goes_on_from_the_wire() {
    for (phase, attack) in [
        (1, AttackId::Broom),
        (1, AttackId::Beat),
        (2, AttackId::Reach),
        (1, AttackId::Cover),
        (3, AttackId::Cover),
        (2, AttackId::Shake),
        (2, AttackId::TurnOut),
        (3, AttackId::SpringClean),
    ] {
        let play = |swap: bool| {
            let (mut b, mut w) = arena(phase, 0.0);
            next(&mut b, attack);
            let t = [at(70.0)];
            let mut ev = w.until(&mut b, &t, 6.0, |b| b.winding_up());
            assert_eq!(b.n, attack);
            let mut i = 0;
            while b.attacking() {
                ev.extend(w.step(&mut b, &t));
                i += 1;
                if swap && i % 2 == 0 {
                    let mut next = brain("caretaker");
                    next.home = b.home;
                    next.facing = b.facing;
                    (next.hp, next.max_hp) = (b.hp, b.max_hp);
                    next.restore(&b.wire());
                    assert_eq!(next.sprite_anim(V2::ZERO), b.sprite_anim(V2::ZERO));
                    assert_eq!(next.strike(w.pos), b.strike(w.pos));
                    assert_eq!(next.contact_rect(w.pos), b.contact_rect(w.pos));
                    assert_eq!(next.contact_damage(), b.contact_damage());
                    assert_eq!((falls(&next), sheet(&next)), (falls(&b), sheet(&b)));
                    b = next;
                }
                assert!(i < 60 * 9, "{attack:?}: stuck");
            }
            let does = |e: &&BrainEvent| !matches!(e, BrainEvent::Telegraph { .. });
            (ev.iter().filter(does).count(), w.pos)
        };
        let (a, b) = (play(false), play(true));
        assert_eq!(a.0, b.0, "{attack:?}");
        assert!((a.1 - b.1).length() < 6.0, "{attack:?}");
    }
}

#[test]
fn what_happens_is_heard_on_puppets_too() {
    use super::cues::{Look, sound};
    for (attack, want, n) in [
        (AttackId::Cover, "keeper_sheet_fall", 1),
        (AttackId::Shake, "keeper_shake", 3),
    ] {
        let (mut b, mut w) = arena(2, 0.0);
        next(&mut b, attack);
        let t = [at(LAMPS[1])];
        let mut p = brain("caretaker");
        p.restore(&b.wire());
        let (mut was, mut heard) = (Look::of(&p), 0);
        for i in 0..(60 * 7) {
            w.step(&mut b, &t);
            if i % 4 == 0 {
                p.restore(&b.wire());
            } else {
                p.tick_puppet(DT);
            }
            heard += u32::from(sound(was, &p) == Some(want));
            was = Look::of(&p);
            if b.mode == Mode::Recover && b.t < 0.2 {
                break;
            }
        }
        assert!((n..=n + 1).contains(&heard), "{want}: {heard}");
    }
}

/// Every sheet row its states ask for, and the drawn points the roster copies.
#[test]
fn its_sheet_has_every_row() {
    let json = include_str!("../../../../godot/assets/enemies/enemies.json");
    let (m, _) = crate::sheet::parse_manifest(json).unwrap();
    let boss = &m["caretaker"];
    for row in keeper::PHASE_ROWS.iter().flatten() {
        assert!(boss.animations.contains_key(*row), "{row}");
    }
    for row in ["rest", "roar", "unveil", "death"] {
        assert!(boss.animations.contains_key(row), "{row}");
    }
    let points = &boss.extra["meta"]["points"];
    let near = |name: &str, got: [f32; 2]| {
        let p = |i: usize| points[name][i].as_f64().unwrap() as f32 - boss.anchor[i];
        let off = (p(0) - got[0]).abs().max((p(1) - got[1]).abs());
        assert!(off <= 3.0, "{name}: {} {} is not {got:?}", p(0), p(1));
    };
    let bp = &catalog().by_name("caretaker").unwrap().ai.boss;
    near("light_idle_3", bp.eye[2]);
    near("light_clean_3", bp.eye_whirl);
    for (i, k) in ["light_tangled", "light_tangled_2", "light_tangled_3"]
        .iter()
        .enumerate()
    {
        near(k, bp.eye_tip[i]);
    }
    let cone = points["cone_cap"][0].as_f64().unwrap() as f32 - boss.anchor[0];
    assert!((cone - bp.reach_at).abs() < 2.0);
    let hb = &boss.extra["hitbox"];
    assert_eq!(hb[2].as_f64().unwrap() as f32, 48.0);
}
