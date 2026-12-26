//! State machine tests for every archetype, plus going on from the wire and boss phases.

use super::boss::{pattern_attack, phase_for, stagger_hits};
use super::*;
use crate::math::V2;
use crate::projectile::{Projectile, ballistic_at};

const DT: f32 = 1.0 / 60.0;

fn def(key: &str) -> &'static EnemyDef {
    catalog().by_name(key).unwrap()
}

fn brain(key: &str) -> EnemyBrain {
    EnemyBrain::new(def(key), V2::ZERO, 1)
}

/// A tiny world: a flat floor at y = 0, optional walls; integrates `Drive` like the node does.
struct Sim {
    pos: V2,
    vel: V2,
    on_floor: bool,
    wall: i8,
    walls: (f32, f32),
    ceiling: Option<f32>,
}

impl Sim {
    fn at(pos: V2) -> Self {
        Self {
            pos,
            vel: V2::ZERO,
            on_floor: pos.y >= 0.0,
            wall: 0,
            walls: (-1000.0, 1000.0),
            ceiling: None,
        }
    }

    fn step(&mut self, b: &mut EnemyBrain, targets: &[V2], players: u32) -> Vec<BrainEvent> {
        let mut s = Sense::new(DT, self.pos, targets);
        s.vel = self.vel;
        s.on_floor = self.on_floor;
        s.wall = self.wall;
        s.on_ceiling = self.ceiling.is_some_and(|c| self.pos.y - 14.0 <= c + 0.5);
        s.players = players;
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

fn telegraphs(evs: &[BrainEvent]) -> Vec<AttackId> {
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Telegraph { attack, .. } => Some(*attack),
            _ => None,
        })
        .collect()
}

#[test]
fn crawler_dies_and_respawns_at_scaled_max() {
    let mut b = brain("shellgrub");
    assert_eq!(b.take_hit(5), HitResult::Damaged);
    b.rescale(b.max_hp * 2);
    assert_eq!(b.take_hit(1000), HitResult::Killed);
    assert_eq!(b.take_hit(1), HitResult::Ignored);
    let mut sim = Sim::at(V2::new(30.0, 0.0));
    assert!(b.rest(), "a rest calls it back");
    b.return_now();
    let mut respawned_at = None;
    for _ in 0..60 {
        let ev = sim.step(&mut b, &[], 1);
        if ev.contains(&BrainEvent::Respawned) {
            respawned_at = Some(sim.pos);
            break;
        }
    }
    assert!(b.alive());
    assert_eq!(b.hp, b.max_hp);
    let at = respawned_at.expect("respawned");
    assert!(at.x.abs() < 2.0, "respawns at home: {at:?}");
}

#[test]
fn crawler_telegraphs_then_lunges_then_cools_down() {
    let mut b = brain("shellgrub");
    let mut sim = Sim::at(V2::ZERO);
    let target = [V2::new(30.0, 0.0)];
    let ev = sim.step(&mut b, &target, 1);
    assert_eq!(telegraphs(&ev), vec![AttackId::Lunge]);
    assert!(b.winding_up());
    assert_eq!(b.contact_damage().map(|c| c.0), Some(4));
    let mut lunged = false;
    let mut more = 0;
    for _ in 0..60 {
        let ev = sim.step(&mut b, &target, 1);
        more += telegraphs(&ev).len();
        lunged |= sim.vel.x > 100.0;
    }
    assert!(lunged, "lunges toward the target after the windup");
    assert_eq!(more, 0, "cooldown prevents an immediate second attack");
}

#[test]
fn light_hits_interrupt_heavy_ones_dont() {
    let mut b = brain("shellgrub");
    let mut sim = Sim::at(V2::ZERO);
    sim.step(&mut b, &[V2::new(30.0, 0.0)], 1);
    assert!(b.attacking());
    b.take_hit(1);
    assert!(!b.attacking());

    let mut h = brain("stonehorn");
    let mut sim = Sim::at(V2::ZERO);
    sim.step(&mut h, &[V2::new(100.0, 0.0)], 1);
    assert!(h.winding_up());
    h.take_hit(1);
    assert!(h.winding_up(), "poise: the charge still comes");
}

#[test]
fn moth_hovers_dives_at_the_locked_spot_and_recovers() {
    let mut b = EnemyBrain::new(def("gloam_moth"), V2::new(0.0, 0.0), 1);
    let mut sim = Sim::at(V2::new(0.0, -50.0));
    sim.on_floor = false;
    // Idle: stays airborne around its hover height.
    for _ in 0..120 {
        sim.step(&mut b, &[], 1);
        assert!(sim.pos.y < -20.0, "{:?}", sim.pos);
    }
    let target = V2::new(40.0, 0.0);
    let mut tele = None;
    let mut dove = false;
    let mut recovered = false;
    for i in 0..400 {
        let ev = sim.step(&mut b, &[target], 1);
        if tele.is_none() && !telegraphs(&ev).is_empty() {
            tele = Some(i);
            assert_eq!(b.mode, Mode::Windup);
        }
        if b.mode == Mode::Attack {
            dove = true;
            assert!(b.contact_damage().unwrap().0 >= def("gloam_moth").attack);
        }
        if dove && b.mode == Mode::Recover {
            recovered = true;
            break;
        }
    }
    assert!(tele.is_some() && dove && recovered);
    // The dive ended near the target (it reached the floor around it).
    assert!((sim.pos.x - target.x).abs() < 40.0, "{:?}", sim.pos);
}

#[test]
fn moth_dive_windup_is_at_least_the_data_value() {
    let mut b = brain("gloam_moth");
    let mut sim = Sim::at(V2::new(0.0, -40.0));
    sim.on_floor = false;
    let target = [V2::new(20.0, 0.0)];
    let mut frames = 0;
    sim.step(&mut b, &target, 1);
    while b.mode == Mode::Windup {
        sim.step(&mut b, &target, 1);
        frames += 1;
    }
    assert!(frames as f32 * DT >= def("gloam_moth").ai.windup - 2.0 * DT);
}

#[test]
fn spitter_lobs_a_glob_onto_the_locked_target() {
    let mut b = brain("bloomspitter");
    let mut sim = Sim::at(V2::ZERO);
    let target = V2::new(-120.0, 0.0);
    let mut fired = None;
    let mut tele_at = None;
    for i in 0..200 {
        let ev = sim.step(&mut b, &[target], 1);
        if tele_at.is_none() && !telegraphs(&ev).is_empty() {
            tele_at = Some(i);
        }
        for e in ev {
            if let BrainEvent::Fire { kind, pos, vel, .. } = e {
                fired = Some((i, kind, pos, vel));
            }
        }
        if fired.is_some() {
            break;
        }
    }
    let (at, kind, pos, vel) = fired.expect("fires");
    assert_eq!(b.facing, -1, "turns to face the target");
    let lead = (at - tele_at.unwrap()) as f32 * DT;
    assert!(lead >= def("bloomspitter").ai.windup, "telegraph {lead}");
    let pd = projectile_def(kind).unwrap();
    assert!(pd.strikable, "globs can be struck down");
    // Where it lands: close to the target's body.
    let ap = &def("bloomspitter").ai;
    let t = ((target.x - pos.x).abs() / ap.pace).clamp(ap.flight_min, ap.flight_max);
    let land = ballistic_at(pos, vel, pd.gravity, t);
    assert!((land - target).length() < 10.0, "{land:?}");
    // The spitter's body is harmless.
    assert!(b.contact_damage().is_none());
    // Simulated glob reaches the floor around the target.
    let mut p = Projectile::new(pd, pos, vel, 0.0);
    let floor = [crate::math::Rect::new(-1000.0, 0.0, 2000.0, 16.0)];
    let mut steps = 0;
    while p.step(DT, &floor) == crate::projectile::Step::Flying {
        steps += 1;
        assert!(steps < 200);
    }
    assert!((p.pos.x - target.x).abs() < 16.0, "{:?}", p.pos);
}

#[test]
fn stonehorn_charges_into_a_wall_and_is_stunned() {
    let mut b = brain("stonehorn");
    let mut sim = Sim::at(V2::ZERO);
    sim.walls = (-1000.0, 160.0);
    let target = V2::new(100.0, 0.0);
    let mut charged = false;
    let mut stunned = false;
    let mut cue = false;
    for _ in 0..240 {
        let ev = sim.step(&mut b, &[target], 1);
        cue |= ev.iter().any(|e| {
            matches!(
                e,
                BrainEvent::Cue {
                    cue: Cue::WallStun,
                    ..
                }
            )
        });
        if b.mode == Mode::Attack {
            charged = true;
            let (dmg, knock) = b.contact_damage().unwrap();
            assert!(dmg >= def("stonehorn").attack && knock > 1.5, "heavy hit");
        }
        if b.mode == Mode::Stunned {
            stunned = true;
            break;
        }
    }
    assert!(charged && stunned && cue);
    // Punish window: harmless and takes extra damage.
    assert!(b.contact_damage().is_none());
    let hp = b.hp;
    b.take_hit(10);
    assert_eq!(hp - b.hp, 15);
    // Recovers eventually.
    for _ in 0..(60 * 3) {
        sim.step(&mut b, &[], 1);
    }
    assert_ne!(b.mode, Mode::Stunned);
}

#[test]
fn stonehorn_without_a_wall_skids_to_a_stop() {
    let mut b = brain("stonehorn");
    let mut sim = Sim::at(V2::ZERO);
    let mut skid = false;
    for _ in 0..300 {
        sim.step(&mut b, &[V2::new(-120.0, 0.0)], 1);
        skid |= b.mode == Mode::Recover;
    }
    assert!(skid);
    assert_ne!(b.mode, Mode::Stunned);
}

#[test]
fn driplurk_hangs_drops_on_a_passer_pounces_and_climbs_back() {
    let home = V2::new(0.0, -64.0);
    let mut b = EnemyBrain::new(def("driplurk"), home, 1);
    b.set_ceiling(Some(home));
    let mut sim = Sim::at(home);
    sim.on_floor = false;
    sim.ceiling = Some(home.y - 14.0);
    // Nobody below: stays put, hidden and harmless.
    for _ in 0..60 {
        sim.step(&mut b, &[V2::new(200.0, 0.0)], 1);
    }
    assert!(b.hanging() && b.contact_damage().is_none());
    assert_eq!(sim.pos, home);
    // A player walks underneath.
    let mut saw = Vec::new();
    for _ in 0..120 {
        let ev = sim.step(&mut b, &[V2::new(10.0, 0.0)], 1);
        saw.extend(telegraphs(&ev));
        if b.mode == Mode::Prowl {
            break;
        }
    }
    assert_eq!(saw.first(), Some(&AttackId::Drop));
    assert_eq!(b.mode, Mode::Prowl, "landed");
    assert!(sim.on_floor);
    // Pounces at the player a few times.
    let mut pounces = 0;
    let mut airborne = false;
    for _ in 0..(60 * 8) {
        let ev = sim.step(&mut b, &[V2::new(60.0, 0.0)], 1);
        pounces += telegraphs(&ev)
            .iter()
            .filter(|a| **a == AttackId::Pounce)
            .count();
        airborne |= b.mode == Mode::Attack && !sim.on_floor;
        if b.mode == Mode::Climb {
            break;
        }
    }
    assert!(airborne);
    assert_eq!(pounces, def("driplurk").ai.pounces as usize);
    // Climbs back to its spot (target gone).
    for _ in 0..(60 * 10) {
        sim.step(&mut b, &[], 1);
        if b.mode == Mode::Idle {
            break;
        }
    }
    assert!(b.hanging(), "{:?}", b.mode);
    assert!((sim.pos - home).length() < 1.0, "{:?}", sim.pos);
}

#[test]
fn driplurk_knocked_off_its_ceiling_falls() {
    let home = V2::new(0.0, -64.0);
    let mut b = EnemyBrain::new(def("driplurk"), home, 1);
    b.set_ceiling(Some(home));
    b.take_hit(1);
    assert_eq!(b.mode, Mode::Fall);
    let mut b = EnemyBrain::new(def("driplurk"), V2::ZERO, 1);
    b.set_ceiling(None);
    assert_eq!(b.mode, Mode::Prowl, "no ceiling: a ground hunter");
}

#[test]
fn wire_round_trip_continues_the_fight_in_a_zone_made_again() {
    // Made again mid-windup: the lunge comes on the same schedule.
    let mut a = brain("shellgrub");
    let mut sim = Sim::at(V2::ZERO);
    let target = [V2::new(30.0, 0.0)];
    sim.step(&mut a, &target, 1);
    for _ in 0..10 {
        sim.step(&mut a, &target, 1);
    }
    let wire = a.wire();
    let mut b = brain("shellgrub");
    b.facing = a.facing;
    b.restore(&wire);
    assert_eq!(b.mode, Mode::Windup);
    assert!((b.t - a.t).abs() < 1e-6);
    let mut sa = Sim::at(sim.pos);
    let mut sb = Sim::at(sim.pos);
    for _ in 0..30 {
        sa.step(&mut a, &target, 1);
        sb.step(&mut b, &target, 1);
        assert_eq!(a.mode, b.mode);
    }
    // Boss: phase, pattern position and stagger meter survive.
    let mut boss = brain("colossus");
    boss.phase = 2;
    boss.r = 3;
    boss.meter = 5;
    boss.mode = Mode::Attack;
    boss.n = AttackId::Volley;
    boss.k = 2;
    let mut other = brain("colossus");
    other.restore(&boss.wire());
    assert_eq!(
        (
            other.phase,
            other.r,
            other.meter,
            other.mode,
            other.n,
            other.k
        ),
        (2, 3, 5, Mode::Attack, AttackId::Volley, 2)
    );
}

#[test]
fn elites_are_tougher_and_shields_absorb_hits() {
    let mut b = brain("shellgrub");
    let base = b.base_max_hp();
    let xp = b.xp();
    assert!(b.set_elite(Elite::Shielded));
    b.rescale(b.base_max_hp());
    assert!(b.max_hp > base * 2);
    assert!(b.xp() > xp && b.loot_rolls() > 1);
    assert!(b.size().x > def("shellgrub").size[0]);
    let shield = b.shield;
    assert!(shield > 0);
    for _ in 0..shield {
        assert_eq!(b.take_hit(5), HitResult::Shielded);
        assert_eq!(b.hp, b.max_hp);
    }
    assert_eq!(b.take_hit(5), HitResult::Damaged);
    assert!(b.contact_damage().unwrap().0 > def("shellgrub").contact);
    // Fast elites move faster.
    let mut f = brain("shellgrub");
    f.set_elite(Elite::Fast);
    assert!(f.speed_mul() > 1.0);
    // Bosses are never elite.
    assert!(!brain("colossus").set_elite(Elite::Fast));
}

/// The elites of a zone of forty spawners, all at their first life.
fn elites_of(session: u32, zone: u32) -> Vec<Elite> {
    let t = &catalog().elite;
    (0..40)
        .map(|e| t.roll(defs::elite_roll(session, zone, e, 0), 1, false, 0))
        .collect()
}

#[test]
fn elites_vary_by_session_and_hold_within_one() {
    let zones = [7u32, 1234, 0xdead_beef];
    let day = |seed, rests| {
        let s = defs::draw_elite_seed(seed, rests);
        zones.map(|z| elites_of(s, z))
    };
    // The same within a session, another set in another one, and after a rest.
    let sets: std::collections::HashSet<_> = (1..=50).map(|n| format!("{:?}", day(n, 0))).collect();
    assert!(sets.len() >= 49, "{} different of 50", sets.len());
    assert_eq!(day(5, 0), day(5, 0));
    assert_ne!(day(5, 0), day(5, 1));
    // Session 0: the fixed roll (zone, spawner, life), whatever happens in the session.
    assert_eq!(day(0, 0), day(0, 3));
    for (zone, spawner, lives) in [(7u32, 3u32, 0u32), (1234, 11, 2), (0xdead_beef, 0, 9)] {
        assert_eq!(
            defs::elite_roll(0, zone, spawner, lives),
            defs::mix(zone ^ spawner.wrapping_mul(0x9e37_79b9) ^ lives.wrapping_mul(0x85eb_ca6b))
        );
    }
    // Two sessions with neighbouring numbers and rests don't meet each other's rolls.
    assert_ne!(defs::draw_elite_seed(1, 1), defs::draw_elite_seed(2, 0));
}

/// Online the zone's own seed decides, and it is never the one of the fixed roll.
#[test]
fn a_servers_seed_is_one_elite_seed_for_all() {
    assert_eq!(defs::online_elite_seed(0), 1);
    assert_eq!(defs::online_elite_seed(u64::MAX), 1);
    assert_ne!(
        defs::online_elite_seed(1 << 32),
        defs::online_elite_seed(5 << 32)
    );
    assert_ne!(defs::online_elite_seed(7), defs::online_elite_seed(8));
}

#[test]
fn the_session_leaves_the_elite_chance_alone() {
    let t = &catalog().elite;
    for players in [1, 3] {
        for session in [0, 1, 77, u32::MAX] {
            let n = 20_000u32;
            let hits = (0..n)
                .filter(|i| {
                    let seed = defs::elite_roll(session, 99 + i / 40, i % 40, 0);
                    t.roll(seed, players, false, 0).is_elite()
                })
                .count();
            let got = hits as f32 / n as f32;
            let want = t.chance_for(players);
            assert!(
                (got - want).abs() < 0.01,
                "{session}/{players}: {got} vs {want}"
            );
        }
        // Placed elites stay elites.
        assert!((0..200).all(|i| {
            t.roll(defs::elite_roll(9, i, i, 0), players, true, 0)
                .is_elite()
        }));
    }
}

#[test]
fn the_first_combat_zone_rolls_no_elites() {
    let t = &catalog().elite;
    let world = crate::world::WorldDef::load_dir(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../godot/levels"
    )))
    .unwrap();
    let mut levels: Vec<(u16, &str)> = world
        .zones
        .values()
        .filter(|z| !z.enemy_spawns().is_empty())
        .map(|z| (crate::balance::zone_level(&z.id), z.id.as_str()))
        .collect();
    levels.sort_unstable();
    assert!(!t.rolls_at(levels[0].0), "{:?}", levels[0]);
    assert!(t.rolls_at(levels[1].0), "{:?}", levels[1]);
}

#[test]
fn level_scales_hp_and_damage() {
    let l1 = EnemyBrain::new(def("shellgrub"), V2::ZERO, 1);
    let l9 = EnemyBrain::new(def("shellgrub"), V2::ZERO, 9);
    assert!(l9.max_hp > l1.max_hp * 2);
    assert!(l9.contact_damage().unwrap().0 > l1.contact_damage().unwrap().0);
}

#[test]
fn boss_phase_math() {
    let bp = &def("colossus").ai.boss;
    assert_eq!(phase_for(bp, 1.0), 1);
    assert_eq!(phase_for(bp, 0.6), 2);
    assert_eq!(phase_for(bp, 0.2), 3);
    assert!(stagger_hits(bp, 3) > stagger_hits(bp, 1));
    assert_eq!(pattern_attack(bp, 1, 0), AttackId::Slam);
    assert_eq!(pattern_attack(bp, 1, 1), AttackId::Volley);
    assert_eq!(pattern_attack(bp, 1, 2), AttackId::Slam, "wraps");
    assert!(
        (0..6).any(|r| pattern_attack(bp, 3, r) == AttackId::Shards),
        "phase 3 adds the shard hazard"
    );
    assert!(
        !(0..6).any(|r| pattern_attack(bp, 1, r) == AttackId::Summon),
        "no summons in phase 1"
    );
}

/// Runs a boss fight against standing targets, hitting it every `hit_every` ticks for
/// `dmg`; returns the cues seen (in order) and the projectiles fired by kind.
fn run_boss(
    b: &mut EnemyBrain,
    sim: &mut Sim,
    targets: &[V2],
    players: u32,
    ticks: usize,
    hit_every: usize,
    dmg: i32,
) -> (Vec<(Cue, u8)>, Vec<u8>, usize) {
    let mut cues = Vec::new();
    let mut fired = Vec::new();
    let mut summons = 0;
    for i in 0..ticks {
        let mut ev = sim.step(b, targets, players);
        if hit_every > 0 && i % hit_every == 0 && b.alive() {
            b.take_hit(dmg);
            ev.append(&mut b.events);
        }
        for e in ev {
            match e {
                BrainEvent::Cue { cue, arg } => cues.push((cue, arg)),
                BrainEvent::Fire { kind, .. } => fired.push(kind),
                BrainEvent::Summon { count } => summons += usize::from(count),
                _ => {}
            }
        }
        if !b.alive() {
            break;
        }
    }
    (cues, fired, summons)
}

#[test]
fn boss_wakes_up_and_goes_through_every_phase() {
    let mut b = EnemyBrain::new(def("colossus"), V2::ZERO, 1);
    let mut sim = Sim::at(V2::ZERO);
    // Far away: dormant, harmless.
    run_boss(&mut b, &mut sim, &[V2::new(600.0, 0.0)], 1, 60, 0, 0);
    assert_eq!(b.phase, 0);
    assert!(b.contact_damage().is_none() && !b.fight_active());
    let targets = [V2::new(120.0, 0.0)];
    let (cues, fired, summons) = run_boss(&mut b, &mut sim, &targets, 1, 60 * 400, 40, 78);
    assert_eq!(cues.first(), Some(&(Cue::Intro, 1)));
    let phases: Vec<u8> = cues
        .iter()
        .filter(|(c, _)| *c == Cue::Phase)
        .map(|(_, a)| *a)
        .collect();
    assert_eq!(phases, vec![2, 3], "phase changes in order, once each");
    assert!(cues.iter().any(|(c, _)| *c == Cue::Stagger), "staggers");
    let wave = projectile_id("shockwave");
    let orb = projectile_id("orb");
    let shard = projectile_id("shard");
    assert!(fired.contains(&wave) && fired.contains(&orb));
    assert!(fired.contains(&shard), "phase 3 shards");
    assert!(summons > 0, "summons minions");
    assert!(!b.alive(), "killed");
    assert_eq!(b.phase, 0);
}

#[test]
fn boss_slam_is_telegraphed_and_waves_go_both_ways() {
    let mut b = EnemyBrain::new(def("colossus"), V2::ZERO, 1);
    b.phase = 1;
    b.mode = Mode::Idle;
    let mut sim = Sim::at(V2::ZERO);
    let mut tele_tick = None;
    let mut waves = Vec::new();
    for i in 0..(60 * 4) {
        for e in sim.step(&mut b, &[V2::new(50.0, 0.0)], 1) {
            match e {
                BrainEvent::Telegraph {
                    attack: AttackId::Slam,
                    ..
                } if tele_tick.is_none() => tele_tick = Some(i),
                BrainEvent::Fire { kind, vel, .. } if kind == projectile_id("shockwave") => {
                    waves.push((i, vel.x));
                }
                _ => {}
            }
        }
        if waves.len() >= 2 {
            break;
        }
    }
    let t0 = tele_tick.expect("slam telegraph");
    assert_eq!(waves.len(), 2);
    assert!(waves[0].1 * waves[1].1 < 0.0, "one each way");
    let lead = (waves[0].0 - t0) as f32 * DT;
    assert!(lead >= 0.9, "slam warning {lead}s");
}

#[test]
fn boss_scales_its_volley_with_players_and_resets_on_wipe() {
    let count_orbs = |players: u32| {
        let mut b = EnemyBrain::new(def("colossus"), V2::ZERO, 1);
        b.phase = 1;
        b.r = 1; // next: volley
        let mut sim = Sim::at(V2::ZERO);
        let targets: Vec<V2> = (0..players)
            .map(|i| V2::new(80.0 + 10.0 * i as f32, 0.0))
            .collect();
        let (_, fired, _) = run_boss(&mut b, &mut sim, &targets, players, 60 * 3, 0, 0);
        fired.iter().filter(|k| **k == projectile_id("orb")).count()
    };
    assert!(count_orbs(3) > count_orbs(1));

    let mut b = EnemyBrain::new(def("colossus"), V2::ZERO, 1);
    let mut sim = Sim::at(V2::ZERO);
    run_boss(&mut b, &mut sim, &[V2::new(100.0, 0.0)], 1, 60 * 5, 30, 5);
    assert!(b.fight_active() && b.hp < b.max_hp);
    sim.pos = V2::new(70.0, 0.0);
    let (cues, _, _) = run_boss(&mut b, &mut sim, &[], 1, 60 * 5, 0, 0);
    assert!(cues.contains(&(Cue::Reset, 0)));
    assert_eq!((b.phase, b.hp), (0, b.max_hp));
    assert_eq!(sim.pos, V2::ZERO, "back home");
}

#[test]
fn a_boss_left_mid_fight_is_not_half_fought_for_the_next_visitor() {
    let mut b = EnemyBrain::new(def("colossus"), V2::ZERO, 1);
    let mut sim = Sim::at(V2::ZERO);
    run_boss(&mut b, &mut sim, &[V2::new(100.0, 0.0)], 1, 60 * 5, 30, 5);
    assert!(b.fight_active() && b.hp < b.max_hp);
    // A short break of the connection: the fight goes on.
    assert!(!b.left_alone(1.0) && b.fight_active());
    assert!(b.left_alone(60.0));
    assert_eq!((b.fight_active(), b.hp), (false, b.max_hp));
    // Not again, not for a dead one, and not for others.
    assert!(!b.left_alone(60.0));
    b.despawn();
    assert!(!b.left_alone(60.0) && !b.alive());
    let mut foe = brain("shellgrub");
    foe.take_hit(1);
    assert!(!foe.left_alone(60.0));
}

#[test]
fn summoned_minions_stay_dormant_until_woken() {
    let mut m = brain("gloam_moth");
    m.make_summon_only();
    assert!(!m.alive());
    let mut sim = Sim::at(V2::ZERO);
    for _ in 0..(60 * 30) {
        sim.step(&mut m, &[], 1);
    }
    assert!(!m.alive(), "never respawns on its own");
    m.activate(V2::new(5.0, -40.0));
    assert!(m.alive());
    m.take_hit(1000);
    for _ in 0..(60 * 30) {
        sim.step(&mut m, &[], 1);
    }
    assert!(!m.alive());
}

#[test]
fn every_attack_kind_is_dodgeable_by_a_jump_or_dash() {
    // Telegraphs: every non-boss kind winds up for at least 0.35 s; boss slams/volleys longer.
    for k in &catalog().kinds {
        let bp = &k.ai.boss;
        let w = match k.archetype {
            Archetype::Dropper => k.ai.drop_windup.min(k.ai.windup),
            Archetype::Boss if bp.style == "wraith" => bp
                .dash_windup
                .min(bp.leap_windup)
                .min(bp.fan_windup)
                .min(bp.perch_windup),
            Archetype::Boss => bp.slam_windup.min(bp.volley_windup),
            _ => k.ai.windup,
        };
        assert!(w >= 0.35, "{}: {w}", k.key);
    }
    // Shockwaves are short enough to jump: a full jump clears ~3 tiles (48 px).
    let wave = projectile_def(projectile_id("shockwave")).unwrap();
    assert!(wave.size[1] <= 20.0);
}

// ---------------------------------------------------------------------------------------------
// Round 2: guard, burrower, lobber, swarm, the wraith boss, zone memory
// ---------------------------------------------------------------------------------------------

/// Runs `ticks` with fixed targets, collecting every event.
fn run(b: &mut EnemyBrain, sim: &mut Sim, targets: &[V2], ticks: usize) -> Vec<BrainEvent> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        all.extend(sim.step(b, targets, 1));
    }
    all
}

fn telegraph_secs(evs: &[BrainEvent]) -> Vec<(AttackId, f32)> {
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Telegraph { attack, secs, .. } => Some((*attack, *secs)),
            _ => None,
        })
        .collect()
}

#[test]
fn guard_blocks_front_hits_but_not_back_or_pogo() {
    let mut b = brain("anvilback");
    b.facing = 1; // faces right: a player on the right is in front.
    let hp = b.hp;
    // A side slash from the right pushes it left (-x): blocked.
    assert!(b.blocks(V2::new(-180.0, -40.0)));
    assert_eq!(
        b.take_hit_from(10, V2::new(-180.0, -40.0)),
        HitResult::Blocked
    );
    assert_eq!(b.hp, hp, "no damage through the shield");
    // From behind (pushed right) it hurts; so do pogo / up-slash hits.
    assert_eq!(
        b.take_hit_from(5, V2::new(180.0, -40.0)),
        HitResult::Damaged
    );
    assert_eq!(b.take_hit_from(5, V2::new(0.0, 220.0)), HitResult::Damaged);
    assert_eq!(b.take_hit_from(5, V2::new(0.0, -220.0)), HitResult::Damaged);
    assert_eq!(b.hp, hp - 15);
    // Guard down while it recovers from a bash.
    b.mode = Mode::Recover;
    b.t = 0.5;
    assert_eq!(
        b.take_hit_from(5, V2::new(-180.0, -40.0)),
        HitResult::Damaged
    );
}

#[test]
fn guard_turns_slowly_then_bashes_with_a_telegraph() {
    let mut b = brain("anvilback");
    b.facing = 1;
    let mut sim = Sim::at(V2::ZERO);
    // Player right behind it: it braces, only turning after `turn_time`.
    let behind = [V2::new(-30.0, 0.0)];
    let turn = b.def.ai.turn_time;
    run(&mut b, &mut sim, &behind, ((turn * 0.8) * 60.0) as usize);
    assert_eq!(
        b.facing, 1,
        "still facing away: the window to strike its back"
    );
    // Then it turns, telegraphs the bash, bashes hard and drops its guard.
    let mut ev = Vec::new();
    let mut saw_attack = false;
    let mut saw_recover = false;
    let mut facing_at_windup = None;
    for _ in 0..180 {
        let step = sim.step(&mut b, &behind, 1);
        if !telegraphs(&step).is_empty() {
            facing_at_windup.get_or_insert(b.facing);
        }
        ev.extend(step);
        if b.mode == Mode::Attack {
            saw_attack = true;
            assert_eq!(b.contact_damage().map(|c| c.0), Some(b.def.attack));
        }
        if b.mode == Mode::Recover {
            saw_recover = true;
            assert!(!b.blocks(V2::new(180.0, 0.0)) && !b.blocks(V2::new(-180.0, 0.0)));
        }
    }
    assert_eq!(facing_at_windup, Some(-1), "turned to face the player");
    let tele = telegraph_secs(&ev);
    assert_eq!(tele.first().map(|t| t.0), Some(AttackId::Bash));
    assert!(tele.iter().all(|t| t.1 >= 0.35));
    assert!(saw_attack && saw_recover);
}

#[test]
fn burrower_is_untouchable_until_it_surfaces_under_you() {
    let mut b = brain("slagworm");
    let mut sim = Sim::at(V2::ZERO);
    assert!(b.untouchable());
    assert_eq!(b.take_hit(50), HitResult::Ignored);
    assert!(
        b.contact_damage().is_none(),
        "harmless while under the floor"
    );
    let target = [V2::new(26.0, 0.0)];
    let ev = run(&mut b, &mut sim, &target, 2);
    let tele = telegraph_secs(&ev);
    assert_eq!(tele.first().map(|t| t.0), Some(AttackId::Erupt));
    assert!(tele[0].1 >= 0.35);
    // It tunnels to the locked spot during the rumble, then erupts upward.
    let mut erupted = false;
    let mut exposed = false;
    for _ in 0..(60 * 3) {
        sim.step(&mut b, &target, 1);
        if b.mode == Mode::Attack {
            erupted = true;
            assert!(
                (sim.pos.x - 26.0).abs() < 6.0,
                "surfaces at the marked spot: {:?}",
                sim.pos
            );
            assert!(b.contact_damage().is_some());
        }
        if b.mode == Mode::Recover {
            exposed = true;
            break;
        }
    }
    assert!(erupted && exposed);
    assert!(!b.untouchable());
    assert_eq!(b.take_hit(5), HitResult::Damaged, "exposed: hit it now");
}

#[test]
fn lobber_backs_off_then_lobs_a_spread() {
    let mut b = brain("cinderpot");
    let mut sim = Sim::at(V2::ZERO);
    // Too close: scuttles away from the player.
    let close = [V2::new(30.0, 0.0)];
    run(&mut b, &mut sim, &close, 30);
    assert!(sim.pos.x < -5.0, "ran away: {:?}", sim.pos);
    // At a comfortable range: telegraph, then a spread of bombs around the locked spot.
    let mut b = brain("cinderpot");
    let mut sim = Sim::at(V2::ZERO);
    let far = [V2::new(130.0, 0.0)];
    let ev = run(&mut b, &mut sim, &far, 60 * 2);
    let tele = telegraph_secs(&ev);
    assert_eq!(tele.first().map(|t| t.0), Some(AttackId::Lob));
    assert!(tele[0].1 >= 0.35);
    let shots: Vec<(V2, V2)> = ev
        .iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { kind, pos, vel, .. } if *kind == projectile_id("cinder") => {
                Some((*pos, *vel))
            }
            _ => None,
        })
        .collect();
    assert_eq!(shots.len(), usize::from(b.def.ai.shots), "a full volley");
    // Every bomb lands near the locked spot, and not all on it.
    let mut landing = Vec::new();
    for (pos, vel) in shots {
        let mut p = Projectile::new(
            projectile_def(projectile_id("cinder")).unwrap(),
            pos,
            vel,
            0.0,
        );
        for _ in 0..240 {
            p.step(DT, &[]);
            if p.vel.y > 0.0 && p.pos.y >= -4.0 {
                break;
            }
        }
        landing.push(p.pos.x);
    }
    assert!(
        landing.iter().all(|x| (x - 130.0).abs() < 70.0),
        "{landing:?}"
    );
    let spread = landing.iter().copied().fold(f32::MIN, f32::max)
        - landing.iter().copied().fold(f32::MAX, f32::min);
    assert!(spread > 30.0, "spread out: {landing:?}");
}

#[test]
fn swarm_circles_and_darts_one_by_one() {
    let target = [V2::new(0.0, 0.0)];
    let mut first_dart = Vec::new();
    for hx in [-60.0f32, -20.0, 30.0, 70.0] {
        let mut b = EnemyBrain::new(def("sparkmite"), V2::new(hx, -40.0), 1);
        let mut sim = Sim::at(V2::new(hx, -40.0));
        sim.on_floor = false;
        let mut when = None;
        for i in 0..(60 * 6) {
            for e in sim.step(&mut b, &target, 1) {
                if let BrainEvent::Telegraph { attack, secs, .. } = e {
                    assert_eq!(attack, AttackId::Dart);
                    assert!(secs >= 0.35);
                    when.get_or_insert(i);
                }
            }
        }
        first_dart.push(when.expect("darts"));
    }
    first_dart.sort_unstable();
    first_dart.dedup();
    assert!(
        first_dart.len() >= 3,
        "staggered, not all at once: {first_dart:?}"
    );
    // Fragile: one decent hit.
    let mut b = brain("sparkmite");
    assert_eq!(b.take_hit(24), HitResult::Killed);
}

fn wraith() -> EnemyBrain {
    EnemyBrain::new(def("kilnwraith"), V2::ZERO, 1)
}

#[test]
fn wraith_is_an_agile_boss_with_its_own_moves() {
    let d = def("kilnwraith");
    assert!(d.is_boss());
    assert_eq!(d.ai.boss.style, "wraith");
    let mut b = wraith();
    let mut sim = Sim::at(V2::ZERO);
    let targets = [V2::new(120.0, 0.0)];
    let (cues, fired, _) = run_boss(&mut b, &mut sim, &targets, 1, 60 * 400, 40, 40);
    assert_eq!(cues.first(), Some(&(Cue::Intro, 1)));
    let phases: Vec<u8> = cues
        .iter()
        .filter(|(c, _)| *c == Cue::Phase)
        .map(|(_, a)| *a)
        .collect();
    assert_eq!(phases, vec![2, 3]);
    for key in ["ember_trail", "ember_bolt", "slam"] {
        assert!(fired.contains(&projectile_id(key)), "fires {key}");
    }
    assert!(!b.alive(), "beaten");
}

#[test]
fn wraith_telegraphs_every_move_and_dives_on_the_marked_spot() {
    let mut b = wraith();
    b.phase = 3;
    b.mode = Mode::Idle;
    let mut sim = Sim::at(V2::ZERO);
    let targets = [V2::new(100.0, 0.0)];
    let mut seen = std::collections::BTreeSet::new();
    let mut leap_aim = None;
    let mut slam_at = Vec::new();
    for _ in 0..(60 * 40) {
        for e in sim.step(&mut b, &targets, 1) {
            match e {
                BrainEvent::Telegraph { attack, secs, aim } => {
                    assert!(secs >= 0.35, "{attack:?} telegraph {secs}");
                    seen.insert(attack as u8);
                    if attack == AttackId::Leap {
                        leap_aim = Some(aim.x);
                    }
                }
                BrainEvent::Fire { kind, pos, .. } if kind == projectile_id("slam") => {
                    slam_at.push((pos.x, leap_aim));
                }
                _ => {}
            }
        }
        // It never leaves its arena.
        assert!(
            sim.pos.x.abs() <= b.def.ai.boss.arena_half + 1.0,
            "{:?}",
            sim.pos
        );
    }
    for a in [
        AttackId::Dash,
        AttackId::Leap,
        AttackId::Fan,
        AttackId::Perch,
    ] {
        assert!(seen.contains(&(a as u8)), "uses {a:?}");
    }
    assert!(!slam_at.is_empty());
    for (x, aim) in slam_at {
        let aim = aim.unwrap();
        assert!(
            (x - aim).abs() < 8.0,
            "dives onto the marked spot: {x} vs {aim}"
        );
    }
}

#[test]
fn wraith_fan_scales_with_players() {
    let count = |players: u32| {
        let mut b = wraith();
        b.phase = 1;
        b.players = players;
        b.aim = V2::new(80.0, 0.0);
        super::wraith::test_fan(&mut b, V2::ZERO);
        b.events
            .iter()
            .filter(|e| matches!(e, BrainEvent::Fire { kind, .. } if *kind == projectile_id("ember_bolt")))
            .count()
    };
    assert!(count(3) > count(1));
}

#[test]
fn every_new_kind_keeps_its_telegraphs_readable() {
    // Live check: whatever the new kinds do for a while, no telegraph is shorter than 0.35 s.
    for key in ["anvilback", "slagworm", "cinderpot", "sparkmite"] {
        let mut b = brain(key);
        let mut sim = Sim::at(V2::ZERO);
        if b.def.archetype == Archetype::Swarm {
            sim.pos.y = -30.0;
            sim.on_floor = false;
        }
        let mut n = 0;
        for i in 0..(60 * 20) {
            // A player strafing around it.
            let t = [V2::new(((i as f32) * 0.02).sin() * 90.0, 0.0)];
            for (a, secs) in telegraph_secs(&sim.step(&mut b, &t, 1)) {
                assert!(secs >= 0.35, "{key} {a:?}: {secs}");
                n += 1;
            }
        }
        assert!(n > 0, "{key} attacked");
    }
}

/// Seconds of game time a cleared room is watched for: far beyond the old 150 s timer.
const LONG: usize = 3600;

#[test]
fn the_dead_stay_dead_until_a_rest() {
    for k in catalog().kinds.iter().filter(|k| !k.is_boss()) {
        assert_eq!(k.respawn, None, "{}: only bosses have a timer", k.key);
        let mut b = brain(&k.key);
        b.mark_dead();
        let mut sim = Sim::at(V2::ZERO);
        for _ in 0..LONG {
            // (1 s steps: an hour.)
            let d = b.tick(&Sense::new(1.0, V2::ZERO, &[]));
            assert!(d.snap.is_none() && !b.alive(), "{} came back", k.key);
        }
        assert!(b.respawn_in().is_infinite());
        // Called back, it still waits for its moment (someone may be looking).
        assert!(b.rest() && b.rest_pending());
        for _ in 0..600 {
            sim.step(&mut b, &[], 1);
        }
        assert!(!b.alive() && b.rest_pending());
        assert!(b.return_now());
        let ev = sim.step(&mut b, &[], 1);
        assert!(
            ev.contains(&BrainEvent::Respawned) && b.alive(),
            "{}",
            k.key
        );
        assert!(!b.rest_pending());
        // The next death needs a new rest.
        b.mark_dead();
        assert!(!b.rest_pending() && b.respawn_in().is_infinite());
    }
}

/// A client taking over from a snapshot (`apply_state` in nodes/enemy.rs does this).
fn adopt(key: &str, w: &EnemyAi) -> EnemyBrain {
    let mut b = brain(key);
    b.mark_dead();
    if w.t >= 0.0 {
        b.set_respawn_in(w.t);
    }
    b.set_rested(w);
    b
}

#[test]
fn dead_and_called_back_survive_the_wire_and_zone_memory() {
    let mut a = brain("anvilback");
    a.take_hit(10_000);
    assert!(!a.alive());
    let w = a.wire();
    assert!(w.t < 0.0 && w.k == 0, "no countdown on the wire: {w:?}");
    // Made again after the zone sat empty for far longer than the old timer.
    let mut b = adopt("anvilback", &w);
    let empty = 50.0 * 60.0;
    b.set_respawn_in((b.respawn_in() - empty).max(0.0));
    let mut sim = Sim::at(V2::ZERO);
    let ev = run(&mut b, &mut sim, &[], 60 * 200);
    assert!(!ev.contains(&BrainEvent::Respawned) && !b.alive());
    // A puppet counts nothing down either.
    b.tick_puppet(1000.0);
    assert!(b.respawn_in().is_infinite());
    // Called back but not returned yet: the zone made again knows, twice over.
    b.rest();
    let w = b.wire();
    assert_eq!(w.k, EnemyAi::RESTED);
    let mut c = adopt("anvilback", &adopt("anvilback", &w).wire());
    assert!(c.rest_pending());
    c.return_now();
    let ev = run(&mut c, &mut sim, &[], 2);
    assert!(ev.contains(&BrainEvent::Respawned) && c.alive());
    // A living enemy's `k` never reads as a mark, and resting does nothing to it.
    assert!(!c.rest() && !c.rest_pending());
    // Dormant boss minions and beaten bosses don't answer a rest or a snapshot.
    let mut m = brain("gloam_moth");
    m.make_summon_only();
    m.set_respawn_in(1.0);
    assert!(!m.rest() && !m.return_now());
    m.set_rested(&w);
    assert!(!m.rest_pending() && m.respawn_in().is_infinite());
    let mut boss = brain("lantern_colossus");
    boss.mark_dead();
    assert!(!boss.rest() && !boss.return_now());
}

#[test]
fn bosses_keep_their_rematch_delay() {
    for k in catalog().kinds.iter().filter(|k| k.is_boss()) {
        let secs = k.respawn.expect("a rematch delay");
        let mut b = brain(&k.key);
        b.mark_dead();
        assert_eq!(b.respawn_in(), secs, "{}", k.key);
        assert_eq!(b.wire().t, secs);
    }
}

#[test]
fn a_finite_countdown_keeps_running_on_the_wire() {
    // `--respawn=<s>`, Pack Hunters: the snapshot carries the time left.
    let mut a = brain("anvilback");
    a.mark_dead();
    a.set_respawn_in(12.0);
    let mut b = adopt("anvilback", &a.wire());
    assert_eq!(b.respawn_in(), 12.0);
    let mut sim = Sim::at(V2::ZERO);
    assert!(!run(&mut b, &mut sim, &[], 60 * 11).contains(&BrainEvent::Respawned));
    assert!(run(&mut b, &mut sim, &[], 60 * 2).contains(&BrainEvent::Respawned));
}

#[test]
fn a_solo_wipe_resets_the_boss_though_the_player_respawns_by_the_gate() {
    // Shardcrown Arena: the Colossus lives west of its gate, the shrine is east of it. A solo
    // player who falls respawns at the shrine within the boss's `reset_after`: outside the
    // sealed gate it is no target, so the fight resets (and the gate opens) instead of the
    // boss keeping its HP and shooting through the gate at someone who can't get back in.
    use crate::coop::Arena;
    let gate = 704.0;
    let mut b = EnemyBrain::new(def("colossus"), V2::new(360.0, 0.0), 1);
    let arena = Arena::new(gate, b.home.x);
    let mut sim = Sim::at(V2::new(360.0, 0.0));
    run_boss(&mut b, &mut sim, &[V2::new(460.0, 0.0)], 1, 60 * 5, 30, 5);
    assert!(b.fight_active() && b.hp < b.max_hp);
    let respawned = V2::new(816.0, 0.0);
    assert!(!arena.inside(respawned) && arena.inside(V2::new(460.0, 0.0)));
    let seen: Vec<V2> = [respawned]
        .into_iter()
        .filter(|p| arena.inside(*p))
        .collect();
    let (cues, _, _) = run_boss(&mut b, &mut sim, &seen, 1, 60 * 5, 0, 0);
    assert!(cues.contains(&(Cue::Reset, 0)));
    assert_eq!((b.phase, b.hp), (0, b.max_hp));
    // Unfiltered (the old behaviour) it would have kept fighting the player by the shrine.
    let mut b = EnemyBrain::new(def("colossus"), V2::new(360.0, 0.0), 1);
    let mut sim = Sim::at(V2::new(360.0, 0.0));
    run_boss(&mut b, &mut sim, &[V2::new(460.0, 0.0)], 1, 60 * 5, 30, 5);
    let (cues, _, _) = run_boss(&mut b, &mut sim, &[respawned], 1, 60 * 5, 0, 0);
    assert!(!cues.contains(&(Cue::Reset, 0)) && b.fight_active());
}

#[test]
fn any_boss_can_be_skipped_to_any_phase() {
    for def in catalog().kinds.iter().filter(|d| d.is_boss()) {
        let phases = EnemyBrain::new(def, V2::ZERO, 20).phases();
        assert_eq!(usize::from(phases), def.ai.boss.phase_thresholds.len() + 1);
        for from in 0..=phases {
            for n in 1..=phases {
                let mut b = EnemyBrain::new(def, V2::ZERO, 20);
                b.phase = from;
                b.hp = 5;
                b.before_phase(n);
                b.events.clear();
                assert_eq!(b.take_hit(1), HitResult::Damaged, "{} to {n}", def.key);
                assert_eq!(b.phase, n, "{} from {from} to {n}", def.key);
                let cue = if n == 1 { Cue::Intro } else { Cue::Phase };
                assert!(
                    b.events.contains(&BrainEvent::Cue { cue, arg: n }),
                    "{}: no cue for phase {n}",
                    def.key
                );
            }
        }
    }
}

#[test]
fn an_exposed_enemy_takes_the_next_hit() {
    for def in catalog().kinds.iter() {
        let mut b = EnemyBrain::new(def, V2::ZERO, 5);
        b.set_elite(Elite::Shielded);
        b.expose();
        let hit = b.take_hit_from(b.max_hp * 2, V2::new(0.0, -10.0));
        assert_eq!(hit, HitResult::Killed, "{}", def.key);
    }
}

/// Whoever shows a warning may be told so: nothing of the attack comes before the time it was said to take.
#[test]
fn no_strike_comes_before_its_warning_is_over() {
    let mut early = std::collections::BTreeSet::new();
    let mut warnings = 0;
    for k in &catalog().kinds {
        for hp in [100, 60, 30] {
            for x in [30.0, 70.0, 140.0, 230.0] {
                let mut b = EnemyBrain::new(enemy_def(k.id), V2::ZERO, 1);
                b.expose();
                b.hp = (b.max_hp * hp / 100).max(1);
                let mut s = Sim::at(V2::ZERO);
                let mut until: Option<(f32, AttackId)> = None;
                for f in 0..3600 {
                    let t = f as f32 * DT;
                    let at = V2::new(s.pos.x + if f / 600 % 2 == 0 { x } else { -x }, 0.0);
                    for ev in s.step(&mut b, &[at], 2) {
                        let warned = until.filter(|(u, _)| t < u - 1.5 * DT);
                        match (ev, warned) {
                            (BrainEvent::Telegraph { attack, secs, .. }, _) => {
                                warnings += 1;
                                until = Some((t + secs, attack));
                            }
                            (BrainEvent::Fire { .. }, Some((u, a))) => {
                                early.insert(format!(
                                    "{} {} fires {:.2} early",
                                    k.key,
                                    a.name(),
                                    u - t
                                ));
                            }
                            _ => {}
                        }
                    }
                    if matches!(b.mode, Mode::Attack | Mode::Fall)
                        && let Some((u, a)) = until.filter(|(u, a)| t < u - 1.5 * DT && *a == b.n)
                    {
                        early.insert(format!("{} {} strikes {:.2} early", k.key, a.name(), u - t));
                    }
                }
            }
        }
    }
    assert!(warnings > 3000, "{warnings}");
    assert!(early.is_empty(), "{early:#?}");
}

/// Whoever strikes a foe that can foil no blow is right to count on it, whatever the foe is doing.
#[test]
fn a_foe_that_may_not_foil_a_blow_never_does() {
    let blows = [
        V2::new(200.0, -40.0),
        V2::new(-200.0, -40.0),
        V2::new(0.0, 220.0),
        V2::new(0.0, -220.0),
    ];
    let mut foiled = std::collections::BTreeSet::new();
    for k in &catalog().kinds {
        for hp in [100, 60, 30] {
            let mut b = EnemyBrain::new(enemy_def(k.id), V2::ZERO, 1);
            b.expose();
            b.hp = (b.max_hp * hp / 100).max(1);
            let mut s = Sim::at(V2::ZERO);
            for f in 0..3600 {
                let x = if f / 600 % 2 == 0 { 60.0 } else { -60.0 };
                s.step(&mut b, &[V2::new(s.pos.x + x, 0.0)], 2);
                for knock in blows.into_iter().filter(|k| !b.may_foil(*k)) {
                    if b.untouchable() || b.blocks(knock) {
                        foiled.insert(format!("{} {:?} {knock:?}", k.key, b.mode));
                    }
                }
            }
        }
    }
    assert!(foiled.is_empty(), "{foiled:#?}");
}
