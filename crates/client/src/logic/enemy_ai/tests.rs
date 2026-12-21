//! State machine tests for every archetype, plus hand-over (wire round trip) and boss phases.

use super::boss::{pattern_attack, phase_for, stagger_hits};
use super::*;
use crate::logic::math::V2;
use crate::logic::projectile::{Projectile, ballistic_at};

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
        self.pos = self.pos + self.vel * DT;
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
    let mut respawned_at = None;
    for _ in 0..(60 * 11) {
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
    let floor = [crate::logic::math::Rect::new(-1000.0, 0.0, 2000.0, 16.0)];
    let mut steps = 0;
    while p.step(DT, &floor) == crate::logic::projectile::Step::Flying {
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
fn wire_round_trip_continues_the_fight_on_a_new_authority() {
    // Mid-windup hand-over: the new authority's lunge comes on the same schedule.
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
    let (cues, fired, summons) = run_boss(&mut b, &mut sim, &targets, 1, 60 * 400, 40, 6);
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
        let w = match k.archetype {
            Archetype::Dropper => k.ai.drop_windup.min(k.ai.windup),
            Archetype::Boss => k.ai.boss.slam_windup.min(k.ai.boss.volley_windup),
            _ => k.ai.windup,
        };
        assert!(w >= 0.35, "{}: {w}", k.key);
    }
    // Shockwaves are short enough to jump: a full jump clears ~3 tiles (48 px).
    let wave = projectile_def(projectile_id("shockwave")).unwrap();
    assert!(wave.size[1] <= 20.0);
}
