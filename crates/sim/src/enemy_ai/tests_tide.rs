//! State machine tests for the Slackwater kinds (ambusher, roller, pulser, jetter, duelist,
//! mender) and the Falselight (beacon-style boss): telegraphs, reactions, the healing rules,
//! the beam's geometry, the flood, going on from the wire.

use super::beacon::{self, beam, flood};
use super::defs::projectile_def;
use super::*;
use crate::math::V2;

const DT: f32 = 1.0 / 60.0;
/// Knockbacks as the player's swings give them (`tuning.json`).
const DOWN: V2 = V2::new(0.0, 130.0);
const UP: V2 = V2::new(0.0, -190.0);

fn side(dir: f32) -> V2 {
    V2::new(dir * 150.0, -90.0)
}

fn brain(key: &str) -> EnemyBrain {
    EnemyBrain::new(catalog().by_name(key).unwrap(), V2::ZERO, 1)
}

/// Flat floor at y = 0 between two walls; integrates the brain's `Drive` like the node does.
struct World {
    pos: V2,
    vel: V2,
    wall: i8,
    walls: (f32, f32),
    players: u32,
    partner: Option<V2>,
    wounded: bool,
}

impl World {
    fn at(pos: V2) -> Self {
        Self {
            pos,
            vel: V2::ZERO,
            wall: 0,
            walls: (-2000.0, 2000.0),
            players: 1,
            partner: None,
            wounded: false,
        }
    }

    fn arena() -> Self {
        let half = catalog().by_name("falselight").unwrap().ai.boss.arena_half;
        let mut w = Self::at(V2::ZERO);
        w.walls = (-half, half);
        w
    }

    fn step(&mut self, b: &mut EnemyBrain, targets: &[V2]) -> Vec<BrainEvent> {
        let mut s = Sense::new(DT, self.pos, targets);
        s.vel = self.vel;
        s.on_floor = self.pos.y >= 0.0;
        s.wall = self.wall;
        s.players = self.players;
        s.partner = self.partner;
        s.wounded = self.wounded;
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
        if self.pos.y >= 0.0 {
            self.pos.y = 0.0;
            self.vel.y = self.vel.y.min(0.0);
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

    /// Steps until `done`, at most `secs`; every event on the way.
    fn until(
        &mut self,
        b: &mut EnemyBrain,
        targets: &[V2],
        secs: f32,
        done: impl Fn(&EnemyBrain) -> bool,
    ) -> Vec<BrainEvent> {
        let mut all = Vec::new();
        for _ in 0..(secs / DT) as u32 {
            all.extend(self.step(b, targets));
            if done(b) {
                return all;
            }
        }
        panic!(
            "{}: not reached in {secs} s ({:?} {:?})",
            b.def.key, b.mode, b.n
        );
    }
}

fn telegraphs(evs: &[BrainEvent]) -> Vec<(AttackId, f32)> {
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Telegraph { attack, secs, .. } => Some((*attack, *secs)),
            _ => None,
        })
        .collect()
}

fn fired(evs: &[BrainEvent], key: &str) -> usize {
    let id = projectile_id(key);
    assert_ne!(id, 0, "{key} exists");
    evs.iter()
        .filter(|e| matches!(e, BrainEvent::Fire { kind, .. } if *kind == id))
        .count()
}

fn player(feet: V2) -> Rect {
    Rect::from_feet(feet, 10.0, 26.0)
}

const LIVE: fn(&EnemyBrain) -> bool = |b| b.mode == Mode::Attack;

#[test]
fn every_tide_kind_keeps_its_telegraphs_readable_and_fixed() {
    for key in [
        "wicklure",
        "ballastback",
        "knelljelly",
        "inkcuttle",
        "oarsman",
        "brinechoir",
        "ferrymaster",
    ] {
        let mut b = brain(key);
        let mut w = World::at(V2::ZERO);
        w.walls = (-160.0, 160.0);
        w.wounded = true;
        let mut seen: Vec<(AttackId, f32)> = Vec::new();
        for i in 0..(60 * 40) {
            let t = [V2::new((i as f32 * 0.02).sin() * 90.0, 0.0)];
            for (a, secs) in telegraphs(&w.step(&mut b, &t)) {
                assert!(secs >= 0.35, "{key} {a:?}: {secs}");
                if let Some((_, first)) = seen.iter().find(|(x, _)| *x == a) {
                    assert_eq!(*first, secs, "{key} {a:?}: always the same length");
                } else {
                    seen.push((a, secs));
                }
            }
        }
        assert!(!seen.is_empty(), "{key} attacked");
    }
}

#[test]
fn attack_ids_and_names_round_trip() {
    let names = [
        "snap",
        "roll",
        "toll",
        "ink_spit",
        "jet",
        "sweep",
        "overhead",
        "throw",
        "chant",
        "puff",
        "pincer",
        "beam",
        "barnacles",
        "surge",
        "scuttle",
        "flares",
    ];
    for (i, n) in names.iter().enumerate() {
        let id = 29 + i as u8;
        assert_eq!(AttackId::from_u8(id) as u8, id);
        assert_eq!(AttackId::from_u8(id).name(), *n);
    }
    for (i, key) in [
        "knell_ring",
        "ink_bolt",
        "ink_cloud",
        "oar_wave",
        "ferry_lamp",
        "salt_puff",
        "barnacle",
        "beacon_flare",
        "harbour_wave",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(projectile_id(key), 16 + i as u8, "{key}");
    }
}

#[test]
fn the_wicklure_is_a_lantern_until_someone_is_near() {
    let mut b = brain("wicklure");
    let mut w = World::at(V2::ZERO);
    for _ in 0..120 {
        assert!(w.step(&mut b, &[V2::new(120.0, 0.0)]).is_empty());
    }
    assert!(ambusher::disguised(&b) && !b.aggro);
    assert_eq!(b.sprite_anim(V2::ZERO), "disguise");
    assert!(b.contact_damage().is_none(), "a lantern doesn't hurt");
    // Near: a windup, then the neck reaches low and long the way it faces.
    let near = [V2::new(45.0, 0.0)];
    let ev = w.until(&mut b, &near, 1.0, LIVE);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Snap);
    let (r, dmg, _) = b.strike(w.pos).unwrap();
    assert!(dmg > 0 && r.intersects(&player(near[0])), "{r:?}");
    assert!(!r.intersects(&player(V2::new(45.0, -30.0))), "hop over it");
    assert!(!r.intersects(&player(V2::new(-30.0, 0.0))), "only in front");
    // Stretched out: its neck can be hit, and it takes more damage.
    w.until(&mut b, &near, 1.0, |b| b.mode == Mode::Recover);
    assert!(b.vulnerable() && b.strike(w.pos).is_none());
    assert!(b.hurt_rect(w.pos).size.x > b.size().x + 20.0);
    w.until(&mut b, &near, 3.0, ambusher::disguised);
    // Hitting it first cancels the snap.
    w.until(&mut b, &near, 3.0, |b| b.winding_up());
    b.take_hit_from(1, side(1.0));
    assert!(!b.attacking());
}

#[test]
fn a_rolling_ballastback_ricochets_twice_and_ends_on_its_back() {
    let mut b = brain("ballastback");
    let mut w = World::at(V2::ZERO);
    w.walls = (-110.0, 110.0);
    let t = [V2::new(60.0, 0.0)];
    let ev = w.until(&mut b, &t, 4.0, LIVE);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Roll);
    let (mut turns, mut facing) = (0, b.facing);
    while b.mode == Mode::Attack {
        w.step(&mut b, &t);
        if b.facing != facing {
            facing = b.facing;
            turns += 1;
        }
    }
    assert_eq!(turns, 2);
    assert_eq!(b.mode, Mode::Stunned);
    assert_eq!(b.sprite_anim(V2::ZERO), "dizzy");
    assert!(b.vulnerable() && b.contact_damage().is_none());
}

#[test]
fn only_a_down_slash_gets_through_a_rolling_shell_and_stops_it() {
    let mut b = brain("ballastback");
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(60.0, 0.0)];
    w.until(&mut b, &t, 4.0, |b| b.winding_up());
    assert_eq!(b.take_hit_from(1, side(1.0)), HitResult::Damaged);
    assert!(b.winding_up(), "poised while it tucks in");
    w.until(&mut b, &t, 2.0, roller::rolling);
    let hp = b.hp;
    for k in [side(1.0), side(-1.0), UP] {
        assert_eq!(b.take_hit_from(10, k), HitResult::Blocked);
    }
    assert_eq!(b.hp, hp);
    assert!(roller::rolling(&b));
    assert_eq!(b.take_hit_from(1, DOWN), HitResult::Damaged);
    assert_eq!(b.mode, Mode::Stunned);
}

#[test]
fn the_knelljelly_swells_tolls_a_ring_and_hangs_limp() {
    let mut b = brain("knelljelly");
    let mut w = World::at(V2::new(0.0, -30.0));
    let far = [V2::new(120.0, 0.0)];
    let x0 = w.pos.x;
    for _ in 0..90 {
        w.step(&mut b, &far);
    }
    assert!(w.pos.x > x0 + 20.0, "drifts closer: {:?}", w.pos);
    let ev = w.until(&mut b, &far, 12.0, LIVE);
    let (a, secs) = telegraphs(&ev)[0];
    assert!(a == AttackId::Toll && secs >= 0.8, "a long swell: {secs}");
    assert_eq!(fired(&ev, "knell_ring"), 1);
    // The ring reaches everyone it started for, but can be walked out of in the swell.
    let reach = projectile_def(projectile_id("knell_ring")).unwrap().size[0] / 2.0 + 5.0;
    assert!(reach < 120.0 * (secs - 0.3), "{reach}");
    w.until(&mut b, &far, 2.0, |b| b.mode == Mode::Recover);
    assert!(b.contact_damage().is_none());
    // Hits don't silence it.
    w.until(&mut b, &far, 8.0, |b| b.winding_up());
    b.take_hit_from(1, side(1.0));
    assert!(b.winding_up());
}

#[test]
fn the_inkcuttle_spits_a_burst_and_jets_away_from_whoever_is_close() {
    let mut b = brain("inkcuttle");
    let mut w = World::at(V2::new(0.0, -40.0));
    let far = [V2::new(110.0, 0.0)];
    let mut ev = w.until(&mut b, &far, 5.0, LIVE);
    ev.extend(w.until(&mut b, &far, 2.0, |b| b.mode == Mode::Recover));
    assert_eq!(fired(&ev, "ink_bolt"), 3);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::InkSpit);
    assert!(projectile_def(projectile_id("ink_bolt")).unwrap().strikable);
    // Close: it cringes, then leaves backward and a cloud stays where it was.
    let mut b = brain("inkcuttle");
    let mut w = World::at(V2::new(0.0, -20.0));
    let near = [V2::new(24.0, 0.0)];
    let ev = w.until(&mut b, &near, 2.0, LIVE);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Jet);
    let cloud = ev.iter().find_map(|e| match e {
        BrainEvent::Fire {
            kind, pos, delay, ..
        } if *kind == projectile_id("ink_cloud") => Some((*pos, *delay)),
        _ => None,
    });
    let (at, delay) = cloud.expect("a cloud");
    assert!((at.x - w.pos.x).abs() < 10.0 && delay > 0.2);
    let x = w.pos.x;
    w.until(&mut b, &near, 2.0, |b| b.mode != Mode::Attack);
    assert!(w.pos.x < x - 50.0, "away from the player: {}", w.pos.x);
}

#[test]
fn hitting_an_inkcuttle_makes_it_jet_once_until_it_spits_again() {
    let mut b = brain("inkcuttle");
    let mut w = World::at(V2::new(0.0, -40.0));
    let far = [V2::new(100.0, 0.0)];
    w.step(&mut b, &far);
    b.take_hit_from(1, side(-1.0));
    assert!(b.winding_up() && b.n == AttackId::Jet);
    assert_eq!(telegraphs(&b.events)[0].0, AttackId::Jet);
    w.until(&mut b, &far, 2.0, |b| b.mode == Mode::Chase);
    b.take_hit_from(1, side(-1.0));
    assert!(!b.attacking(), "spent: the hit just stuns it");
    w.until(&mut b, &far, 8.0, |b| b.mode == Mode::Recover);
    assert_eq!(b.r, 0, "a spit gives it its breath back");
}

#[test]
fn the_oarsman_picks_by_distance_and_never_the_same_three_times() {
    let ap = &catalog().by_name("oarsman").unwrap().ai;
    assert_eq!(duelist::choose(ap, 30.0, 0), Some(AttackId::Sweep));
    assert_eq!(duelist::choose(ap, 60.0, 0), Some(AttackId::Overhead));
    assert_eq!(duelist::choose(ap, 150.0, 0), None, "he has no lamp");
    let fm = &catalog().by_name("ferrymaster").unwrap().ai;
    assert_eq!(duelist::choose(fm, 150.0, 0), Some(AttackId::Throw));
    assert_eq!(duelist::choose(fm, 150.0, 3), None, "never two in a row");
    // Someone who stays close still sees both, and an opening after every second.
    let mut b = brain("oarsman");
    let mut w = World::at(V2::ZERO);
    let (mut run, mut last, mut since) = (0, AttackId::None, 0);
    let mut kinds = Vec::new();
    for _ in 0..(60 * 60) {
        let t = [w.pos + V2::new(28.0, 0.0)];
        let was = b.mode;
        for (a, _) in telegraphs(&w.step(&mut b, &t)) {
            run = if a == last { run + 1 } else { 1 };
            last = a;
            since += 1;
            assert!(run <= 2, "{a:?} three times running");
            assert!(since <= 2, "leans on the oar after two");
            kinds.push(a);
        }
        if b.mode == Mode::Recover && was != Mode::Recover {
            assert!(b.t >= 1.0, "a real opening");
            since = 0;
        }
    }
    assert!(kinds.contains(&AttackId::Sweep) && kinds.contains(&AttackId::Overhead));
}

#[test]
fn a_sweep_is_jumped_and_an_overhead_is_not() {
    let mut b = brain("oarsman");
    b.mode = Mode::Attack;
    b.facing = 1;
    let at = |x: f32, y: f32| player(V2::new(x, y));
    b.n = AttackId::Sweep;
    let (r, ..) = b.strike(V2::ZERO).unwrap();
    assert!(r.intersects(&at(34.0, 0.0)) && !r.intersects(&at(34.0, -20.0)));
    b.n = AttackId::Overhead;
    let (r, ..) = b.strike(V2::ZERO).unwrap();
    assert!(r.intersects(&at(34.0, 0.0)) && r.intersects(&at(34.0, -20.0)));
    assert!(!r.intersects(&at(70.0, 0.0)), "step back");
    assert!(!r.intersects(&at(-14.0, 0.0)), "or get behind him");
    b.facing = -1;
    let (r, ..) = b.strike(V2::ZERO).unwrap();
    assert!(r.intersects(&at(-34.0, 0.0)), "mirrored");
}

#[test]
fn the_ferrymaster_throws_a_lamp_that_can_be_struck_down() {
    let mut b = brain("ferrymaster");
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(150.0, 0.0)];
    let ev = w.until(&mut b, &t, 4.0, LIVE);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Throw);
    assert_eq!(fired(&ev, "ferry_lamp"), 1);
    assert!(
        projectile_def(projectile_id("ferry_lamp"))
            .unwrap()
            .strikable
    );
    assert!(projectile_def(projectile_id("barnacle")).unwrap().strikable);
}

fn heals(ev: &[BrainEvent]) -> Vec<(f32, u8)> {
    ev.iter()
        .filter_map(|e| match e {
            BrainEvent::Heal { range, pct } => Some((*range, *pct)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_brinechoir_mends_hurt_allies_only_and_any_hit_breaks_the_song() {
    let t = [V2::new(100.0, 0.0)];
    let mut b = brain("brinechoir");
    let mut w = World::at(V2::ZERO);
    w.partner = Some(V2::new(40.0, 0.0));
    for _ in 0..(60 * 6) {
        let ev = w.step(&mut b, &t);
        assert!(telegraphs(&ev).is_empty(), "nobody is hurt");
    }
    assert!(w.pos.x < 20.0, "it stays behind its ally: {:?}", w.pos);
    w.wounded = true;
    let ev = w.until(&mut b, &t, 4.0, LIVE);
    let (a, secs) = telegraphs(&ev)[0];
    assert!(a == AttackId::Chant && secs >= 1.5, "a long song: {secs}");
    assert_eq!(heals(&ev), vec![(110.0, 20)]);
    // Broken by a hit, also one an elite's shield absorbs; the cooldown starts over.
    for shielded in [false, true] {
        let mut b = brain("brinechoir");
        if shielded {
            b.set_elite(Elite::Shielded);
        }
        let mut w = World::at(V2::ZERO);
        w.wounded = true;
        w.until(&mut b, &t, 2.0, |b| b.winding_up());
        b.take_hit_from(1, side(-1.0));
        assert!(!b.winding_up(), "shielded {shielded}");
        for _ in 0..(60 * 4) {
            assert!(heals(&w.step(&mut b, &t)).is_empty());
        }
    }
}

#[test]
fn choirs_and_bosses_are_never_mended() {
    let can = |k: &str| mender::can_heal(catalog().by_name(k).unwrap());
    assert!(!can("brinechoir") && !can("falselight") && !can("soughmother"));
    assert!(can("oarsman") && can("ferrymaster") && can("shellgrub"));
    let mut b = brain("oarsman");
    let max = b.max_hp;
    assert_eq!(b.heal(20), 0, "nothing to mend");
    b.take_hit(max / 2);
    let hp = b.hp;
    let gain = b.heal(20);
    assert!(b.hp == hp + gain && (gain - max / 5).abs() <= 1);
    b.take_hit(1);
    for _ in 0..9 {
        b.heal(20);
    }
    assert_eq!(b.hp, max, "never over Max HP");
    b.mark_dead();
    assert_eq!(b.heal(20), 0, "the dead stay dead");
}

#[test]
fn a_cornered_brinechoir_puffs() {
    let mut b = brain("brinechoir");
    let mut w = World::at(V2::ZERO);
    w.walls = (-14.0, 2000.0);
    let t = [V2::new(20.0, 0.0)];
    let ev = w.until(&mut b, &t, 2.0, LIVE);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Puff);
    assert_eq!(fired(&ev, "salt_puff"), 1);
}

// ---------------------------------------------------------------------------------------------
// The Falselight
// ---------------------------------------------------------------------------------------------

fn boss() -> EnemyBrain {
    brain("falselight")
}

/// A fight on in `phase`, about to start `attack` on `target`.
fn boss_at(phase: u8, attack: AttackId, target: V2) -> (EnemyBrain, World) {
    let mut b = boss();
    b.phase = phase;
    b.facing = if target.x >= 0.0 { 1 } else { -1 };
    b.k = 1;
    b.begin_windup(attack, 1.0, target);
    b.events.clear();
    (b, World::arena())
}

#[test]
fn the_falselight_goes_through_three_phases_with_every_move() {
    let mut b = boss();
    let mut w = World::arena();
    w.players = 2;
    let mut cues = Vec::new();
    let mut tele: Vec<(u8, AttackId, f32)> = Vec::new();
    let (mut shots, mut summons, mut open) = (Vec::new(), 0, false);
    for i in 0..(60 * 900) {
        // Two players: one close, one far, both moving about.
        let s = (i as f32 * 0.004).sin();
        let t = [V2::new(w.pos.x + 60.0 * s, 0.0), V2::new(-200.0 * s, 0.0)];
        let mut ev = w.step(&mut b, &t);
        // (About 36 hits a phase: more than the two-player stagger meter needs.)
        if i % 100 == 0 {
            b.take_hit(28);
            ev.append(&mut b.events);
        }
        if !b.alive() {
            break;
        }
        open |= beacon::lamp_open(&b);
        for e in ev {
            match e {
                BrainEvent::Cue { cue, arg } => cues.push((cue, arg)),
                BrainEvent::Fire { kind, .. } => shots.push(kind),
                BrainEvent::Summon { count } => summons += count,
                BrainEvent::Telegraph { attack, secs, .. } => tele.push((b.phase, attack, secs)),
                _ => {}
            }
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
    assert!(cues.iter().any(|(c, _)| *c == Cue::Stagger), "staggers");
    for key in ["barnacle", "beacon_flare", "harbour_wave"] {
        assert!(shots.contains(&projectile_id(key)), "fires {key}");
    }
    assert!(summons > 0 && open);
    let seen = |p: u8, a: AttackId| tele.iter().any(|(q, x, _)| *q == p && *x == a);
    for a in [
        AttackId::Beam,
        AttackId::Barnacles,
        AttackId::Pincer,
        AttackId::Surge,
    ] {
        assert!(seen(1, a) && seen(3, a), "{a:?}");
    }
    assert!(!seen(1, AttackId::Summon) && seen(2, AttackId::Summon));
    for a in [AttackId::Scuttle, AttackId::Flares] {
        assert!(!seen(1, a) && !seen(2, a) && seen(3, a), "{a:?}");
    }
    for (p, a, secs) in tele {
        let min = if a == AttackId::Beam { 0.9 } else { 0.45 };
        assert!(secs >= min, "phase {p} {a:?}: {secs}");
    }
}

/// A player `dx` px in front of the boss who does `act(seconds since the line appeared)` (a run
/// direction: 1 = away from the boss): does the beam touch them?
fn beam_catches(phase: u8, dx: f32, act: impl Fn(f32) -> f32) -> bool {
    let mut x = dx;
    let (mut b, mut w) = boss_at(phase, AttackId::Beam, V2::new(dx, 0.0));
    b.t = 0.9;
    let mut t = 0.0;
    while b.n == AttackId::Beam && b.attacking() {
        w.step(&mut b, &[V2::new(dx, 0.0)]);
        t += DT;
        x = (x + act(t) * 120.0 * DT).clamp(-295.0, 295.0);
        if beam(&b, w.pos).is_some_and(|m| m.hits(&player(V2::new(x, 0.0)))) {
            return true;
        }
        if b.k == 0 {
            break;
        }
    }
    false
}

#[test]
fn the_beam_is_dodged_by_running_in_under_the_lamp() {
    for phase in 1..=3u8 {
        for dx in [130.0, 170.0, 210.0, 250.0] {
            let ctx = format!("phase {phase} at {dx}");
            assert!(beam_catches(phase, dx, |_| 0.0), "{ctx}: standing still");
            // Seen a quarter second late, then toward the boss.
            assert!(
                !beam_catches(phase, dx, |t| if t > 0.25 { -1.0 } else { 0.0 }),
                "{ctx}: running in"
            );
        }
        // Running away: the sweep follows.
        assert!(beam_catches(phase, 150.0, |t| if t > 0.25 {
            1.0
        } else {
            0.0
        }));
        // At its feet nothing can happen.
        assert!(!beam_catches(phase, 30.0, |_| 0.0), "phase {phase}: feet");
    }
}

#[test]
fn the_beam_starts_as_a_still_line_and_sweeps_away_from_the_boss() {
    for (phase, dir) in [(1u8, 1.0f32), (2, -1.0), (3, 1.0)] {
        let target = V2::new(150.0 * dir, 0.0);
        let (mut b, mut w) = boss_at(phase, AttackId::Beam, target);
        b.t = 0.95;
        let line = beam(&b, w.pos).unwrap();
        assert!(!line.live && !line.hits(&player(target)), "only a line");
        assert_eq!(line.origin, beacon::lamp(&b, w.pos));
        while b.mode == Mode::Windup {
            let l = beam(&b, w.pos).unwrap();
            assert_eq!(l.end, line.end, "locked");
            w.step(&mut b, &[target]);
        }
        // Live: it starts on the line, the end never comes back toward the boss.
        let first = beam(&b, w.pos).unwrap();
        assert!(first.live && (first.end - line.end).length() < 4.0);
        let mut last = first;
        while b.mode == Mode::Attack {
            let now = beam(&b, w.pos).unwrap();
            assert!((now.end.x - last.end.x) * dir >= -0.01, "phase {phase}");
            assert!(now.end.y <= 0.01, "never under the floor");
            last = now;
            w.step(&mut b, &[target]);
        }
        assert!((last.end - line.sweep_to).length() < 12.0);
        assert!(
            (last.end.x - first.end.x) * dir > 40.0,
            "phase {phase}: a sweep"
        );
        assert!(last.end.x.abs() <= b.def.ai.boss.arena_half + 0.1);
    }
}

#[test]
fn the_flood_is_smooth_over_staggers_phase_changes_and_death() {
    // What the interrupting hit does to the brain, if anything.
    type Hit = fn(&mut EnemyBrain);
    let cases: [(&str, Hit); 4] = [
        ("whole surge", |_| {}),
        ("stagger", |b| {
            b.meter = 250;
            b.take_hit(1);
            assert_eq!(b.mode, Mode::Stunned);
        }),
        ("phase", |b| {
            b.hp = b.max_hp * 67 / 100;
            b.take_hit(b.max_hp / 50);
            assert_eq!(b.mode, Mode::PhaseShift);
        }),
        ("death", |b| {
            b.take_hit(b.max_hp * 2);
            assert!(!b.alive());
        }),
    ];
    for (name, hit) in cases {
        for at in [0.7f32, 3.0, 7.0] {
            let t = V2::new(100.0, 0.0);
            let (mut b, mut w) = boss_at(1, AttackId::Surge, t);
            assert_eq!(flood(&b), 0.0);
            w.until(&mut b, &[t], 2.0, LIVE);
            let (mut last, mut top, mut clock) = (flood(&b), 0.0f32, 0.0);
            let mut check = |now: f32| {
                assert!((0.0..=1.0).contains(&now));
                assert!((now - last).abs() < 0.03, "{name} at {at}: {last} -> {now}");
                last = now;
                now
            };
            while clock < 12.0 {
                w.step(&mut b, &[t]);
                clock += DT;
                top = top.max(check(flood(&b)));
                if (clock - at).abs() < DT * 0.5 {
                    hit(&mut b);
                    b.events.clear();
                    check(flood(&b));
                }
                if b.alive() && b.mode == Mode::Idle && clock > at {
                    break;
                }
            }
            assert_eq!(flood(&b), 0.0, "{name} at {at}: dry again");
            if name == "whole surge" {
                assert_eq!(top, 1.0);
            }
        }
    }
}

#[test]
fn an_open_lamp_takes_more_damage_and_can_be_reached_from_the_water() {
    let t = V2::new(100.0, 0.0);
    let (mut b, mut w) = boss_at(1, AttackId::Surge, t);
    let up = beacon::lamp(&b, w.pos);
    assert!(!b.hurt_rect(w.pos).contains(up) && !b.vulnerable());
    w.until(&mut b, &[t], 5.0, beacon::lamp_open);
    assert!(b.vulnerable() && b.hurt_rect(w.pos).contains(up));
    let hp = b.hp;
    b.take_hit(100);
    assert_eq!(hp - b.hp, 150);
    // When the water is gone a wave leaves both ways.
    let ev = w.until(&mut b, &[t], 9.0, |b| b.mode == Mode::Recover);
    assert_eq!(fired(&ev, "harbour_wave"), 2);
    let dirs: Vec<f32> = ev
        .iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { vel, .. } => Some(vel.x.signum()),
            _ => None,
        })
        .collect();
    assert!(dirs.contains(&1.0) && dirs.contains(&-1.0));
}

#[test]
fn a_zone_made_again_continues_mid_beam_and_mid_surge() {
    for attack in [AttackId::Beam, AttackId::Surge] {
        let t = V2::new(150.0, 0.0);
        let (mut b, mut w) = boss_at(2, attack, t);
        w.until(&mut b, &[t], 2.0, LIVE);
        for _ in 0..30 {
            w.step(&mut b, &[t]);
        }
        // What the wire carries is all a puppet (and the zone made again) needs.
        let mut p = boss();
        p.restore(&b.wire());
        p.facing = b.facing;
        assert_eq!(beam(&p, w.pos), beam(&b, w.pos));
        assert_eq!(flood(&p), flood(&b));
        assert_eq!(p.vulnerable(), b.vulnerable());
        // Between snapshots a puppet's clock runs on.
        let mut q = p.clone();
        q.tick_puppet(DT);
        let mut wb = World::arena();
        wb.pos = w.pos;
        wb.step(&mut b, &[t]);
        assert!((q.t - b.t).abs() < 1e-4);
        // The new simulation ends the move like the old one would have.
        let mut wp = World::arena();
        wp.pos = w.pos;
        let ev = wp.until(&mut p, &[t], 9.0, |b| b.mode == Mode::Recover);
        if attack == AttackId::Surge {
            assert_eq!(fired(&ev, "harbour_wave"), 2);
            assert!(fired(&ev, "barnacle") > 0, "phase 2 lobs meanwhile");
        }
    }
}

#[test]
fn more_players_mean_more_barnacles_flares_minions_and_a_longer_stagger_meter() {
    let count = |players: u32, phase: u8, a: AttackId, key: &str| {
        let ts: Vec<V2> = (0..players)
            .map(|i| V2::new(100.0 - 60.0 * i as f32, 0.0))
            .collect();
        let (mut b, mut w) = boss_at(phase, a, ts[0]);
        w.players = players;
        let ev = w.until(&mut b, &ts, 8.0, |b| b.mode == Mode::Recover);
        let minions: u32 = ev
            .iter()
            .map(|e| match e {
                BrainEvent::Summon { count } => u32::from(*count),
                _ => 0,
            })
            .sum();
        (fired(&ev, key), minions)
    };
    let barnacles = |n| count(n, 1, AttackId::Barnacles, "barnacle").0;
    assert_eq!((barnacles(1), barnacles(4)), (3, 6));
    let flares = |n| count(n, 3, AttackId::Flares, "beacon_flare").0;
    assert_eq!((flares(1), flares(3)), (3, 9));
    let minions = |n| count(n, 2, AttackId::Summon, "barnacle").1;
    assert!(minions(4) > minions(1) && minions(1) == 1);
    // Stagger meter.
    let hits = |n: u32| {
        let (mut b, mut w) = boss_at(1, AttackId::Beam, V2::new(100.0, 0.0));
        w.players = n;
        w.step(&mut b, &[V2::new(100.0, 0.0)]);
        (1..100).find(|_| {
            b.take_hit(1);
            b.mode == Mode::Stunned
        })
    };
    assert!(hits(4) > hits(1), "{:?} vs {:?}", hits(4), hits(1));
}

#[test]
fn flares_fall_on_marked_spots_one_right_over_every_player() {
    let ts = [
        V2::new(-200.0, 0.0),
        V2::new(40.0, 0.0),
        V2::new(290.0, 0.0),
    ];
    let (mut b, mut w) = boss_at(3, AttackId::Flares, ts[0]);
    let ev = w.until(&mut b, &ts, 3.0, |b| b.mode == Mode::Recover);
    let spots: Vec<(V2, f32)> = ev
        .iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { pos, delay, .. } => Some((*pos, *delay)),
            _ => None,
        })
        .collect();
    for t in ts {
        assert!(spots.iter().any(|(p, _)| (p.x - t.x).abs() < 4.0), "{t:?}");
    }
    for (p, delay) in spots {
        assert!(delay >= 0.9 && p.x.abs() < b.def.ai.boss.arena_half);
    }
}

#[test]
fn a_scuttle_crosses_the_arena_low_enough_to_jump() {
    let t = V2::new(-150.0, 0.0);
    let (mut b, mut w) = boss_at(3, AttackId::Scuttle, t);
    w.pos.x = 180.0;
    w.until(&mut b, &[t], 2.0, LIVE);
    let body = b.contact_rect(w.pos);
    // A plain jump rises 53 px (`movement.rs`).
    assert!(body.size.y <= 42.0, "{body:?}");
    assert_eq!(b.contact_damage().unwrap().0, b.scale_damage(b.def.attack));
    w.until(&mut b, &[t], 4.0, |b| b.mode == Mode::Recover);
    assert!(w.pos.x < -200.0, "to the far side: {}", w.pos.x);
}

#[test]
fn the_fight_resets_when_nobody_is_left_but_only_once_the_water_is_gone() {
    let t = V2::new(100.0, 0.0);
    let (mut b, mut w) = boss_at(2, AttackId::Surge, t);
    b.hp = b.max_hp / 2;
    w.until(&mut b, &[t], 2.0, LIVE);
    let (mut last, mut reset) = (0.0f32, false);
    for _ in 0..(60 * 16) {
        let ev = w.step(&mut b, &[]);
        let now = flood(&b);
        assert!((now - last).abs() < 0.03, "{last} -> {now}");
        last = now;
        reset |= ev.contains(&BrainEvent::Cue {
            cue: Cue::Reset,
            arg: 0,
        });
    }
    assert!(reset);
    assert_eq!((b.phase, b.hp, b.mode), (0, b.max_hp, Mode::Idle));
    assert_eq!(b.sprite_anim(V2::ZERO), "rest");
    assert!(b.contact_damage().is_none(), "dormant: harmless");
}

/// Every sheet row the Slackwater kinds' states ask for (`meta` of the art contract). A row
/// missing from the sheet falls back at runtime (`nodes/enemy.rs`); this fails on it.
#[test]
fn slackwater_sheets_have_every_row() {
    let json = include_str!("../../../../godot/assets/enemies/enemies.json");
    let (m, _) = crate::sheet::parse_manifest(json).unwrap();
    let rows: [(&str, &[&str]); 7] = [
        (
            "wicklure",
            &["disguise", "windup", "snap", "recover", "hurt", "death"],
        ),
        (
            "ballastback",
            &["idle", "walk", "tuck", "roll", "dizzy", "flinch", "death"],
        ),
        (
            "knelljelly",
            &[
                "drift", "stroke", "charge", "toll", "recover", "flinch", "death",
            ],
        ),
        (
            "inkcuttle",
            &["swim", "aim", "spit", "jet", "hurt", "death"],
        ),
        (
            "oarsman",
            &[
                "idle",
                "walk",
                "sweep_windup",
                "sweep",
                "over_windup",
                "overhead",
                "recover",
                "flinch",
                "death",
            ],
        ),
        (
            "brinechoir",
            &[
                "idle",
                "walk",
                "chant",
                "sing",
                "puff_windup",
                "puff",
                "recover",
                "hurt",
                "death",
            ],
        ),
        (
            "ferrymaster",
            &[
                "sweep_windup",
                "overhead",
                "throw_windup",
                "throw",
                "recover",
                "death",
            ],
        ),
    ];
    for (key, rows) in rows {
        let def = m.get(key).unwrap_or_else(|| panic!("no sheet for {key}"));
        for r in rows {
            assert!(def.animations.contains_key(*r), "{key}: missing row {r}");
        }
    }
    let boss = &m["falselight"];
    for row in beacon::PHASE_ROWS
        .iter()
        .flatten()
        .chain(["rest", "roar", "death"].iter())
    {
        assert!(boss.animations.contains_key(*row), "falselight: {row}");
    }
    assert!(!boss.animations["death"].looping);
    // The beam starts at the drawn lamp: the roster's offsets are the sheet's anchor points.
    let points = &boss.extra["meta"]["points"];
    let at = |k: &str| {
        let p = |i: usize| {
            points[k][i]
                .as_f64()
                .unwrap_or_else(|| panic!("no point {k}")) as f32
        };
        [p(0) - boss.anchor[0], p(1) - boss.anchor[1]]
    };
    let bp = &catalog().by_name("falselight").unwrap().ai.boss;
    for (i, sfx) in ["", "_2", "_3"].iter().enumerate() {
        for (name, data) in [
            ("lamp", &bp.lamp),
            ("lamp_beam", &bp.lamp_beam),
            ("lamp_surge", &bp.lamp_surge),
        ] {
            let (want, got) = (at(&format!("{name}{sfx}")), data[i]);
            let off = (want[0] - got[0]).abs().max((want[1] - got[1]).abs());
            assert!(off <= 3.0, "{name}{sfx}: sheet {want:?}, roster {got:?}");
        }
    }
}
