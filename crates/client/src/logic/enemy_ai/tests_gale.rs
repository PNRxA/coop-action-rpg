//! State machine tests for the Galewell kinds (skimmer, grappler, warden, summoner) and the
//! Soughmother (gale-style boss): telegraphs, per-player scaling, the wire hand-over.

use super::defs::projectile_def;
use super::summoner::summon_count;
use super::*;
use crate::logic::math::V2;

const DT: f32 = 1.0 / 60.0;

fn brain(key: &str) -> EnemyBrain {
    EnemyBrain::new(catalog().by_name(key).unwrap(), V2::ZERO, 1)
}

/// Flat floor at y = 0; integrates the brain's `Drive` like the node does.
struct World {
    pos: V2,
    vel: V2,
    on_floor: bool,
    wall: i8,
    walls: (f32, f32),
}

impl World {
    fn at(pos: V2) -> Self {
        Self {
            pos,
            vel: V2::ZERO,
            on_floor: pos.y >= 0.0,
            wall: 0,
            walls: (-2000.0, 2000.0),
        }
    }

    fn step(
        &mut self,
        b: &mut EnemyBrain,
        targets: &[V2],
        airborne: &[bool],
        partner: Option<V2>,
        players: u32,
    ) -> Vec<BrainEvent> {
        let mut s = Sense::new(DT, self.pos, targets);
        s.vel = self.vel;
        s.on_floor = self.on_floor;
        s.wall = self.wall;
        s.players = players;
        s.airborne = airborne;
        s.partner = partner;
        let d = b.tick(&s);
        if let Some(p) = d.snap {
            self.pos = p;
        }
        self.vel.x = d.vx;
        if let Some(vy) = d.vy {
            self.vel.y = vy;
        }
        if d.gravity {
            self.vel.y = (self.vel.y + 900.0 * DT).min(400.0);
        }
        self.pos += self.vel * DT;
        self.on_floor = false;
        if self.pos.y >= 0.0 {
            self.pos.y = 0.0;
            self.vel.y = self.vel.y.min(0.0);
            self.on_floor = true;
        }
        self.wall = 0;
        let half = b.size().x / 2.0;
        if self.pos.x - half <= self.walls.0 {
            self.pos.x = self.walls.0 + half;
            self.wall = -1;
        }
        if self.pos.x + half >= self.walls.1 {
            self.pos.x = self.walls.1 - half;
            self.wall = 1;
        }
        std::mem::take(&mut b.events)
    }
}

fn telegraphs(evs: &[BrainEvent]) -> Vec<(AttackId, f32, V2)> {
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Telegraph { attack, secs, aim } => Some((*attack, *secs, *aim)),
            _ => None,
        })
        .collect()
}

#[test]
fn skimmer_rakes_flat_across_the_altitude_of_airborne_players() {
    let mut b = brain("galeshrike");
    let mut w = World::at(V2::new(0.0, -80.0));
    w.on_floor = false;
    let target = [V2::new(90.0, -50.0)];
    let mut rake = None;
    let mut rake_ys = Vec::new();
    for _ in 0..(60 * 6) {
        let ev = w.step(&mut b, &target, &[true], None, 1);
        if let Some((a, secs, aim)) = telegraphs(&ev).first().copied() {
            assert_eq!(a, AttackId::Rake);
            assert!(secs >= 0.35);
            rake.get_or_insert(aim);
        }
        if b.mode == Mode::Attack && b.n == AttackId::Rake {
            rake_ys.push(w.pos.y);
        }
    }
    let aim = rake.expect("raked the airborne player");
    assert!(
        (aim.y - (-62.0)).abs() < 1.0,
        "locks their chest height: {aim:?}"
    );
    assert!(!rake_ys.is_empty());
    // Flat: the whole rake stays at the locked altitude.
    for y in rake_ys {
        assert!((y - aim.y).abs() < 6.0, "{y} vs {}", aim.y);
    }
    // A grounded player draws far fewer rakes over the same time.
    let count = |air: bool| {
        let mut b = brain("galeshrike");
        let mut w = World::at(V2::new(0.0, -80.0));
        w.on_floor = false;
        let mut n = 0;
        for _ in 0..(60 * 30) {
            let ev = w.step(&mut b, &[V2::new(90.0, 0.0)], &[air], None, 1);
            n += telegraphs(&ev).len();
        }
        n
    };
    let (air, ground) = (count(true), count(false));
    assert!(
        air >= ground * 2 && ground > 0,
        "air {air} vs ground {ground}"
    );
}

#[test]
fn grappler_throws_a_pulling_hook_then_bites_whoever_is_close() {
    let mut b = brain("reelhook");
    let mut w = World::at(V2::ZERO);
    let far = [V2::new(120.0, 0.0)];
    let mut hook = None;
    for _ in 0..(60 * 4) {
        for e in w.step(&mut b, &far, &[], None, 1) {
            if let BrainEvent::Fire { kind, vel, .. } = e {
                hook = Some((kind, vel));
            }
        }
        if hook.is_some() {
            break;
        }
    }
    let (kind, vel) = hook.expect("hook thrown");
    let p = projectile_def(kind).unwrap();
    assert!(
        p.pull && p.strikable,
        "the hook reels and can be slashed down"
    );
    assert!(vel.x > 0.0, "toward the player");
    // The pulled player lands next to it: it bites (telegraphed).
    let near = [V2::new(w.pos.x + 22.0, 0.0)];
    let mut bite = false;
    for _ in 0..(60 * 2) {
        for (a, secs, _) in telegraphs(&w.step(&mut b, &near, &[], None, 1)) {
            if a == AttackId::Bite {
                assert!(secs >= 0.35);
                bite = true;
            }
        }
    }
    assert!(bite);
    // A hit cancels the hook windup (not poised).
    let mut b = brain("reelhook");
    let mut w = World::at(V2::ZERO);
    while b.mode != Mode::Windup {
        w.step(&mut b, &far, &[], None, 1);
    }
    b.take_hit(1);
    assert_ne!(b.mode, Mode::Windup);
}

#[test]
fn wardens_linked_with_a_partner_block_both_sides() {
    let mut b = brain("cairnwarden");
    b.facing = 1;
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(300.0, 0.0)];
    // Partner close: linked.
    w.step(&mut b, &t, &[], Some(V2::new(-60.0, 0.0)), 1);
    assert!(b.linked());
    let from_behind = V2::new(200.0, -40.0); // a hit coming from its back pushes it forward
    assert!(b.blocks(V2::new(-200.0, -40.0)), "front blocked");
    assert!(b.blocks(from_behind), "back blocked while linked");
    assert!(
        !b.blocks(V2::new(10.0, -300.0)),
        "pogo / up-slash gets through"
    );
    // Partner far away (or dead): only the front is warded.
    w.step(&mut b, &t, &[], Some(V2::new(-600.0, 0.0)), 1);
    assert!(!b.linked());
    let from_behind = V2::new(f32::from(b.facing) * 200.0, -40.0);
    assert!(!b.blocks(from_behind));
    assert_eq!(b.take_hit_from(10, from_behind), HitResult::Damaged);
    // Its shove is telegraphed and rolls a gust wall forward; its guard is down after.
    let mut b = brain("cairnwarden");
    let mut w = World::at(V2::ZERO);
    let near = [V2::new(40.0, 0.0)];
    let mut shoved = false;
    for _ in 0..(60 * 4) {
        for e in w.step(&mut b, &near, &[], None, 1) {
            if let BrainEvent::Fire { kind, .. } = e {
                assert_eq!(kind, projectile_id("gust_shove"));
                shoved = true;
            }
        }
        if shoved {
            break;
        }
    }
    assert!(shoved);
    while b.mode != Mode::Recover {
        w.step(&mut b, &near, &[], None, 1);
    }
    assert!(
        !b.blocks(V2::new(-200.0, -40.0)),
        "guard down while it recovers"
    );
}

#[test]
fn summoner_conjures_more_minions_with_more_players_and_hushes_when_cornered() {
    assert_eq!(summon_count(2, 1), 2);
    assert_eq!(summon_count(2, 3), 3);
    assert_eq!(summon_count(2, 30), 4, "capped");
    let mut b = brain("hushpiper");
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(150.0, 0.0)];
    let mut summoned = 0;
    for _ in 0..(60 * 12) {
        for e in w.step(&mut b, &t, &[], None, 3) {
            if let BrainEvent::Summon { count } = e {
                summoned += 1;
                assert_eq!(count, 3);
            }
        }
    }
    assert!(summoned >= 2, "conjures on its cooldown: {summoned}");
    // Cornered: a telegraphed hush burst.
    let mut b = brain("hushpiper");
    let mut w = World::at(V2::ZERO);
    w.walls = (-10.0, 2000.0);
    let close = [V2::new(w.pos.x + 20.0, 0.0)];
    let mut hush = false;
    for _ in 0..(60 * 3) {
        for (a, secs, _) in telegraphs(&w.step(&mut b, &close, &[], None, 1)) {
            if a == AttackId::Hush {
                assert!(secs >= 0.35);
                hush = true;
            }
        }
    }
    assert!(hush);
}

fn sough() -> EnemyBrain {
    EnemyBrain::new(catalog().by_name("soughmother").unwrap(), V2::ZERO, 1)
}

#[test]
fn soughmother_goes_through_three_phases_with_her_own_moves() {
    let d = catalog().by_name("soughmother").unwrap();
    assert!(d.is_boss() && d.ai.boss.style == "sough");
    assert_eq!(d.ai.boss.patterns.len(), 3);
    let mut b = sough();
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(120.0, 0.0), V2::new(-160.0, 0.0)];
    let mut cues = Vec::new();
    let mut fired = Vec::new();
    let mut summons = 0;
    let mut tele = Vec::new();
    let mut vulnerable = false;
    for i in 0..(60 * 600) {
        let mut ev = w.step(&mut b, &t, &[false, false], None, 2);
        // (About 1/25 of her HP every 100 frames: long enough a fight to see every move.)
        if i % 100 == 0 && b.alive() {
            b.take_hit((b.max_hp / 25).max(1));
            ev.append(&mut b.events);
        }
        vulnerable |= b.vulnerable() && b.mode == Mode::Attack;
        for e in ev {
            match e {
                BrainEvent::Cue { cue, arg } => cues.push((cue, arg)),
                BrainEvent::Fire { kind, .. } => fired.push(kind),
                BrainEvent::Summon { count } => summons += count,
                BrainEvent::Telegraph { attack, secs, .. } => tele.push((attack, secs)),
                _ => {}
            }
        }
        if !b.alive() {
            break;
        }
    }
    assert!(!b.alive(), "beaten");
    assert_eq!(cues.first(), Some(&(Cue::Intro, 1)));
    let phases: Vec<u8> = cues
        .iter()
        .filter(|(c, _)| *c == Cue::Phase)
        .map(|(_, a)| *a)
        .collect();
    assert_eq!(phases, vec![2, 3]);
    for key in ["gale_lance", "squall_wave"] {
        assert!(fired.contains(&projectile_id(key)), "fires {key}");
    }
    for a in [
        AttackId::Swoop,
        AttackId::Lances,
        AttackId::Inhale,
        AttackId::Squall,
    ] {
        assert!(tele.iter().any(|(x, _)| *x == a), "{a:?}");
    }
    assert!(summons > 0, "calls her minions from phase 2");
    assert!(vulnerable, "her gills open while she inhales");
    for (a, secs) in tele {
        assert!(secs >= 0.45, "{a:?}: {secs}");
    }
}

#[test]
fn soughmother_lances_target_every_player() {
    let mut b = sough();
    b.phase = 2;
    let targets = [V2::new(-200.0, 0.0), V2::new(0.0, 0.0), V2::new(250.0, 0.0)];
    let s = Sense::new(DT, V2::new(0.0, -60.0), &targets);
    sough::test_lances(&mut b, &s);
    let shots: Vec<V2> = b
        .events
        .iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { pos, delay, .. } => {
                assert!(*delay >= 0.9, "marked before they fall");
                Some(*pos)
            }
            _ => None,
        })
        .collect();
    // Phase 2: two per player, one right over each.
    assert_eq!(shots.len(), 6);
    for t in targets {
        assert!(shots.iter().any(|p| (p.x - t.x).abs() < 1.0), "{t:?}");
    }
}

#[test]
fn soughmother_inhale_pulls_and_a_new_authority_continues_mid_move() {
    let mut b = sough();
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(150.0, 0.0)];
    // Wake her and run until she inhales.
    let mut inhaling = false;
    for _ in 0..(60 * 120) {
        w.step(&mut b, &t, &[false], None, 1);
        if sough::inhaling(&b) {
            inhaling = true;
            break;
        }
    }
    assert!(inhaling);
    let mouth = sough::mouth(&b, w.pos);
    let pull = crate::logic::wind::inhale_pull(
        mouth,
        t[0],
        b.def.ai.boss.inhale_pull,
        b.def.ai.boss.inhale_range,
    );
    assert!(
        pull.push * (mouth.x - t[0].x).signum() > 0.0,
        "toward her mouth"
    );
    // Hand-over: a puppet restored from the wire is inhaling too (every client pulls its own
    // player), and continues the move as the new authority.
    let mut p = sough();
    p.hp = b.hp;
    p.restore(&b.wire());
    assert!(sough::inhaling(&p));
    let mut w2 = World::at(w.pos);
    w2.on_floor = false;
    let mut fired = false;
    for _ in 0..(60 * 4) {
        fired |= w2
            .step(&mut p, &t, &[false], None, 1)
            .iter()
            .any(|e| matches!(e, BrainEvent::Fire { .. }));
    }
    assert!(fired, "the exhale's waves come from the new authority");
}

#[test]
fn every_gale_kind_keeps_its_telegraphs_readable() {
    for key in [
        "galeshrike",
        "reelhook",
        "cairnwarden",
        "hushpiper",
        "hushmote",
    ] {
        let mut b = brain(key);
        let mut w = World::at(V2::ZERO);
        if matches!(b.def.archetype, Archetype::Swarm | Archetype::Skimmer) {
            w.pos.y = -60.0;
            w.on_floor = false;
        }
        let mut n = 0;
        for i in 0..(60 * 20) {
            let t = [V2::new(
                ((i as f32) * 0.02).sin() * 90.0,
                -(i % 90) as f32 * 0.5,
            )];
            for (a, secs, _) in telegraphs(&w.step(&mut b, &t, &[i % 120 < 60], None, 1)) {
                assert!(secs >= 0.35, "{key} {a:?}: {secs}");
                n += 1;
            }
        }
        assert!(n > 0, "{key} attacked");
    }
}

#[test]
fn soughmother_keeps_fighting_players_lifted_to_the_ceiling() {
    let mut b = sough();
    let mut w = World::at(V2::ZERO);
    // Wake her with someone on the floor.
    let floor = [V2::new(60.0, 0.0)];
    for _ in 0..(60 * 6) {
        w.step(&mut b, &floor, &[false], None, 1);
    }
    assert!(b.phase >= 1, "fight on");
    b.take_hit(500);
    b.events.clear();
    let hp = b.hp;
    // The party rides an updraft to the top of the arena (330 px up) for 10 s.
    let top = [V2::new(60.0, -330.0)];
    for _ in 0..(60 * 10) {
        let ev = w.step(&mut b, &top, &[true], None, 1);
        assert!(
            !ev.iter().any(|e| matches!(
                e,
                BrainEvent::Cue {
                    cue: Cue::Reset,
                    ..
                }
            )),
            "she reset with the party at the ceiling"
        );
    }
    assert!(b.hp <= hp);
    // Gone for real (out of the arena): she resets.
    let gone = [V2::new(5000.0, 0.0)];
    let mut reset = false;
    for _ in 0..(60 * 8) {
        let ev = w.step(&mut b, &gone, &[false], None, 1);
        reset |= ev.iter().any(|e| {
            matches!(
                e,
                BrainEvent::Cue {
                    cue: Cue::Reset,
                    ..
                }
            )
        });
    }
    assert!(reset);
}

/// Every row the Soughmother's states ask for is in her (packed) sheet, for all three phases,
/// and packed frames index row-major past the end of a row.
#[test]
fn soughmother_sheet_has_every_phase_and_telegraph_row() {
    let json = include_str!("../../../../../godot/assets/enemies/enemies.json");
    let (m, bad) = crate::logic::sheet::parse_manifest(json).unwrap();
    assert!(bad.is_empty(), "{bad:?}");
    let def = &m["soughmother"];
    for row in super::sough::PHASE_ROWS.iter().flatten() {
        assert!(def.animations.contains_key(*row), "missing row {row}");
    }
    for extra in ["rest", "roar", "death"] {
        assert!(def.animations.contains_key(extra), "missing row {extra}");
    }
    // Telegraph rows differ from their attack rows and hold their last frame.
    for (tele, attack) in [
        ("bank", "swoop"),
        ("draw", "inhale"),
        ("rear", "beat"),
        ("gather", "cast"),
    ] {
        assert!(!def.animations[tele].looping, "{tele} should hold");
        assert_ne!(def.frame_index(tele, 0.0), def.frame_index(attack, 0.0));
    }
    // Packed: frame f of an animation is cell row * columns + col + f; all inside the sheet.
    let cells = def.rows() * def.columns;
    for (name, a) in &def.animations {
        let last = def.frame_index(name, 1000.0);
        assert!(last < cells, "{name} frame {last} past {cells}");
        assert_eq!(def.frame_index(name, 0.0), a.row * def.columns + a.col);
    }
    // Each phase of a fight shows its own rows.
    let mut b = brain("soughmother");
    b.mode = Mode::Idle;
    for (phase, want) in [(1, "glide"), (2, "glide_2"), (3, "glide_3")] {
        b.phase = phase;
        assert_eq!(b.sprite_anim(V2::ZERO), want);
    }
    b.mode = Mode::Windup;
    b.n = AttackId::Inhale;
    assert_eq!(b.sprite_anim(V2::ZERO), "draw_3");
    b.mode = Mode::Attack;
    assert_eq!(b.sprite_anim(V2::ZERO), "inhale_3");
}

/// Starts one move of hers in `phase` as her tick would, floating at her glide height, and runs
/// it to its end with a player standing at `t`: every event with the second it came at, her
/// height, and whether she was dropping onto the marked spot.
fn sough_move(attack: AttackId, phase: u8, t: V2) -> Vec<(f32, Vec<BrainEvent>, V2, bool)> {
    let mut b = sough();
    let mut w = World::at(V2::new(0.0, -b.def.ai.boss.hover));
    w.on_floor = false;
    b.phase = phase;
    b.mode = Mode::Idle;
    b.cd = 0.0;
    // Her pattern's place where this move comes next.
    let pattern = &b.def.ai.boss.patterns[usize::from(phase - 1)];
    b.r = pattern
        .iter()
        .position(|p| AttackId::from_name(p) == attack)
        .expect("in this phase's pattern") as u8;
    let mut out = Vec::new();
    for i in 0..(60 * 20) {
        let ev = w.step(&mut b, &[t], &[true], None, 1);
        out.push((i as f32 * DT, ev, w.pos, sough::dropping(&b)));
        if b.mode == Mode::Recover {
            return out;
        }
    }
    panic!("{attack:?} never ended");
}

fn fires(run: &[(f32, Vec<BrainEvent>, V2, bool)], key: &str) -> Vec<(f32, V2, V2, f32)> {
    let id = projectile_id(key);
    run.iter()
        .flat_map(|(at, ev, ..)| ev.iter().map(move |e| (*at, e)))
        .filter_map(|(at, e)| match e {
            BrainEvent::Fire {
                kind,
                pos,
                vel,
                delay,
            } if *kind == id => Some((at, *pos, *vel, *delay)),
            _ => None,
        })
        .collect()
}

/// From phase 2 she comes back for a second pass, and a second volley of lances follows the
/// first: each marked anew, long enough ahead to read.
#[test]
fn soughmother_presses_harder_from_phase_two() {
    let t = V2::new(60.0, 0.0);
    for (phase, passes, volleys) in [(1, 1, 1), (2, 2, 2), (3, 2, 2)] {
        let run = sough_move(AttackId::Swoop, phase, t);
        let lines: Vec<f32> = run
            .iter()
            .flat_map(|(_, ev, ..)| ev)
            .filter_map(|e| match e {
                BrainEvent::Telegraph { attack, secs, .. } => {
                    assert_eq!(*attack, AttackId::Swoop);
                    Some(*secs)
                }
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), passes, "phase {phase}");
        assert!(lines.iter().all(|s| *s >= 0.55), "{lines:?}");

        let run = sough_move(AttackId::Lances, phase, t);
        let shots = fires(&run, "gale_lance");
        assert!(shots.iter().all(|s| s.3 >= 0.9), "marked before they fall");
        let on_player: Vec<f32> = shots
            .iter()
            .filter(|s| (s.1.x - t.x).abs() < 1.0)
            .map(|s| s.0)
            .collect();
        assert_eq!(on_player.len(), volleys, "phase {phase}");
        for w in on_player.windows(2) {
            assert!(w[1] - w[0] >= 0.8, "time to step out again: {on_player:?}");
        }
    }
}

/// The squall opens with a drop onto the spot she marked: a hard hit under her for that moment
/// only, on the floor by the time the first waves leave.
#[test]
fn soughmother_drops_on_the_marked_spot() {
    for phase in 1..=3 {
        let t = V2::new(90.0, 0.0);
        let run = sough_move(AttackId::Squall, phase, t);
        let falling: Vec<&(f32, Vec<BrainEvent>, V2, bool)> = run.iter().filter(|r| r.3).collect();
        let (first, last) = (falling[0], falling[falling.len() - 1]);
        assert!(first.0 >= 0.75, "a wind-up first: {}", first.0);
        assert!(last.0 - first.0 <= 0.5, "a moment, not the whole move");
        assert!(
            (first.2.x - t.x).abs() < 12.0,
            "over the mark: {:?}",
            first.2
        );
        assert!(first.2.y < -60.0, "from up high: {:?}", first.2);
        let waves = fires(&run, "squall_wave");
        assert!(waves[0].0 >= last.0, "landed first");
        let landed = run.iter().find(|r| r.0 >= waves[0].0).unwrap();
        assert!(landed.2.y > -6.0, "on the floor: {:?}", landed.2);
        let gaps: Vec<f32> = waves.windows(2).map(|w| w[1].0 - w[0].0).collect();
        assert!(
            gaps.iter().all(|g| *g < 0.01 || *g >= 0.7),
            "a jump's time between waves: {gaps:?}"
        );
    }
    // Hard while she falls, a touch once she sits there.
    let mut b = sough();
    b.phase = 2;
    b.mode = Mode::Attack;
    b.n = AttackId::Squall;
    b.k = b.def.ai.boss.squall_waves[1];
    let drop = b.contact_damage().unwrap().0;
    b.k -= 1;
    assert!(drop > 2 * b.contact_damage().unwrap().0);
}

/// Her breath drags a gust in from each side from phase 2: marked where it rises, far from her,
/// before it moves toward her.
#[test]
fn soughmother_draught_is_marked_and_blows_inward() {
    let t = V2::new(60.0, 0.0);
    assert!(
        fires(&sough_move(AttackId::Inhale, 1, t), "squall_wave")
            .iter()
            .all(|w| w.3 == 0.0),
        "only the exhale in phase 1"
    );
    for phase in [2, 3] {
        let run = sough_move(AttackId::Inhale, phase, t);
        let drawn: Vec<_> = fires(&run, "squall_wave")
            .into_iter()
            .filter(|w| w.3 > 0.0)
            .collect();
        assert_eq!(drawn.len(), 2);
        for (_, pos, vel, delay) in drawn {
            assert!(delay >= 0.6, "{delay}");
            assert!(
                pos.x.abs() >= 200.0 && pos.x * vel.x < 0.0,
                "{pos:?} {vel:?}"
            );
        }
    }
}
