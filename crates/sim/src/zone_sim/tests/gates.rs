use super::stage::*;
use crate::enemy_ai::Mode;
use crate::math::V2;
use crate::zone::{GateTrigger, ObjKind, TILE};
use crate::zone_sim::{From, Hooks, Out, Setup};
use coop_protocol::{EntityId, GameEvent, PlayerId};

/// The arena of a boss whose zone is `zone`: (boss, gate's id, its feet, a place inside).
fn arena(s: &Stage) -> (u32, String, V2, V2) {
    let boss = s.first(|f| f.is_boss());
    let (id, at) = gate(s, |t| *t == GateTrigger::Boss).unwrap();
    let home = s.foe(boss).feet();
    let side = if home.x < at.x { 1.0 } else { -1.0 };
    (boss, id, at, home + V2::new(60.0 * side, 0.0))
}

fn said(s: &Stage, id: &str) -> Vec<u8> {
    s.events()
        .filter_map(|e| match e {
            GameEvent::PropChanged { id: i, state } if i == id => Some(*state),
            _ => None,
        })
        .collect()
}

#[test]
fn every_boss_seals_its_arena_and_a_kill_opens_it() {
    let mut n = 0;
    for z in coop_protocol::LEVELS {
        let mut s = Stage::fresh(z);
        if !s.z.foes.values().any(|f| f.is_boss()) {
            continue;
        }
        n += 1;
        let (boss, id, at, inside) = arena(&s);
        assert!(!shut(&s, at) && s.z.owns_prop(&id), "{z}");
        s.enters(1, inside);
        s.enters(2, inside);
        s.plays(0.2);
        s.hit(1, boss, 1);
        assert!(s.until(3.0, |s| s.foe(boss).brain.fight_active()), "{z}");
        s.plays(0.1);
        assert!(shut(&s, at), "{z}");
        assert_eq!(said(&s, &id), [2]);
        assert_eq!(s.logged("[boss] arena gate sealed"), 1);
        assert_eq!(s.kept().props[&id], 2);
        // What a player says of it is nothing.
        s.hears(
            1,
            GameEvent::PropChanged {
                id: id.clone(),
                state: 1,
            },
        );
        s.plays(0.1);
        assert!(shut(&s, at));
        for _ in 0..200 {
            if !s.foe(boss).alive() {
                break;
            }
            s.foe_mut(boss).brain.expose();
            s.hit(1, boss, 1_000_000);
            s.plays(0.2);
        }
        s.plays(0.1);
        assert!(!s.foe(boss).alive() && !shut(&s, at), "{z}");
        assert_eq!(said(&s, &id), [2, 1]);
        let helpers = s.z.foes.values().filter(|f| f.brain.summon_only);
        assert!(helpers.clone().all(|f| !f.alive()), "{z}: helpers left");
    }
    assert_eq!(n, 5);
}

#[test]
fn a_wipe_ends_the_fight_whoever_stands_outside() {
    let mut s = Stage::fresh("sough_arena");
    let (boss, id, at, inside) = arena(&s);
    let out = V2::new(at.x + (at.x - inside.x).signum() * 48.0, at.y);
    s.enters(1, inside);
    s.enters(2, inside);
    s.plays(0.1);
    s.hit(1, boss, 50);
    s.plays(3.0);
    assert!(
        s.z.arena()
            .is_some_and(|a| a.inside(inside) && !a.inside(out))
    );
    s.foe_mut(boss).brain.hp /= 2;
    // One rests at the shrine outside, right behind the gate; the other fights on.
    s.stands(1, out);
    s.plays(20.0);
    assert!(s.foe(boss).brain.fight_active());
    s.down(2);
    let over = |s: &Stage| !s.foe(boss).brain.fight_active();
    assert!(s.until(30.0, over), "the fight goes on with nobody in it");
    let b = &s.foe(boss).brain;
    assert_eq!((b.hp, b.phase, b.mode), (b.max_hp, 0, Mode::Idle));
    s.plays(0.1);
    assert!(!shut(&s, at));
    assert_eq!(said(&s, &id), [2, 1]);
    assert_eq!(s.logged("[boss] reset"), 1);
}

#[test]
fn a_cleared_zone_opens() {
    let mut s = level_with(|s| gate(s, |t| *t == GateTrigger::Clear).is_some());
    let (id, at) = gate(&s, |t| *t == GateTrigger::Clear).unwrap();
    s.enters(1, V2::new(20.0, 20.0));
    s.plays(0.1);
    let own = s.z.foes.iter();
    let own = own.filter(|(id, f)| f.alive() && id.0 != crate::minis::MINI_ID);
    let ids: Vec<u32> = own.map(|(id, _)| id.0).collect();
    let (last, others) = ids.split_last().unwrap();
    for id in others {
        s.kills(1, *id);
    }
    s.plays(0.1);
    assert!(shut(&s, at));
    s.kills(1, *last);
    s.plays(0.1);
    assert!(!shut(&s, at));
    assert_eq!(said(&s, &id), [1]);
    assert_eq!(s.logged(&format!("[zone] gate opened: {id}")), 1);
    // It stays open, also for who comes later.
    s.z.rests(Some(PlayerId(1)));
    s.plays(0.5);
    assert!(!shut(&s, at));
    assert!(!shut(&s.later(60.0), at) && !shut(&s.goes_on(), at));
}

#[test]
fn a_rooms_gate_waits_for_the_room() {
    let room = |t: &GateTrigger| matches!(t, GateTrigger::Room(_) | GateTrigger::RoomLatch(_));
    let mut s = level_with(|s| gate(s, room).is_some());
    let (id, at) = gate(&s, room).unwrap();
    s.enters(1, V2::new(20.0, 20.0));
    let tiles = s.z.zone.objects.iter().find_map(|o| match o.kind {
        ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) if o.id == id => Some(n),
        _ => None,
    });
    let near = |f: &crate::zone_sim::Foe| {
        crate::zone::room_cleared(at, tiles.unwrap(), &[(f.brain.home, false)])
    };
    let foes = s.z.foes.iter().filter(|(_, f)| f.alive() && near(f));
    let ids: Vec<u32> = foes.map(|(id, _)| id.0).collect();
    assert!(!ids.is_empty());
    for id in ids {
        assert!(shut(&s, at));
        s.kills(1, id);
        s.step();
    }
    assert!(!shut(&s, at));
    assert_eq!(said(&s, &id), [1]);
}

#[test]
fn a_latch_lets_out_who_stands_behind_it() {
    let latch = |t: &GateTrigger| matches!(t, GateTrigger::RoomLatch(_));
    let mut s = level_with(|s| gate(s, latch).is_some());
    let (_, at) = gate(&s, latch).unwrap();
    s.enters(1, at + V2::new(200.0, 0.0));
    s.plays(0.2);
    assert!(shut(&s, at));
    // Of its two sides one is the foes'.
    s.stands(1, at + V2::new(20.0, 0.0));
    s.plays(0.1);
    let east = !shut(&s, at);
    s.stands(1, at + V2::new(-20.0, 0.0));
    s.plays(0.1);
    assert!(!shut(&s, at), "from neither side (east: {east})");
}

#[test]
fn a_lever_opens_its_gates_for_everybody() {
    let lever = |t: &GateTrigger| matches!(t, GateTrigger::Lever(_));
    let mut s = level_with(|s| gate(s, lever).is_some());
    let (id, at) = gate(&s, lever).unwrap();
    let ch = s.z.zone.objects.iter().find_map(|o| match o.kind {
        ObjKind::Gate(GateTrigger::Lever(c)) if o.id == id => Some(c),
        _ => None,
    });
    let mut levers = s.z.zone.objects.iter();
    let pull = levers.find(|o| o.kind == ObjKind::Lever && Some(o.ch) == ch);
    let pull = pull.unwrap().id.clone();
    s.enters(1, V2::new(20.0, 20.0));
    let pulled = |state| GameEvent::PropChanged {
        id: pull.clone(),
        state,
    };
    s.hears(1, pulled(0));
    assert!(shut(&s, at));
    s.hears(1, pulled(1));
    s.hears(1, pulled(1));
    s.step();
    assert!(!shut(&s, at));
    assert_eq!((said(&s, &id), said(&s, &pull)), (vec![1], vec![]));
    let kept = s.kept();
    assert_eq!((kept.props[&id], kept.props[&pull]), (1, 1));
    // From the lever alone, as an older server kept it.
    let mut only = kept.clone();
    only.props.remove(&id);
    let hooks = plain();
    let from = crate::zone_sim::From::Memory {
        kept: &only,
        empty_secs: 5.0,
    };
    let later = Stage::of(setup(&s.z.zone.id, from, &hooks));
    assert!(!shut(&later, at));
}

/// Names somebody made up take no lever's place, nor in a world that was left full of them.
#[test]
fn invented_props_leave_room_for_the_levers() {
    let lever = |t: &GateTrigger| matches!(t, GateTrigger::Lever(_));
    let mut s = level_with(|s| gate(s, lever).is_some());
    let (_, at) = gate(&s, lever).unwrap();
    s.enters(1, V2::new(20.0, 20.0));
    for n in 0..2000 {
        let id = format!("x{n}");
        s.hears(1, GameEvent::PropChanged { id, state: 1 });
    }
    assert_eq!(s.kept().props.len(), 1024);
    let mut later = s.later(60.0);
    later.enters(1, V2::new(20.0, 20.0));
    for mut s in [s, later] {
        assert!(shut(&s, at));
        let levers = s.z.zone.clone();
        for o in levers.objects.iter().filter(|o| o.kind == ObjKind::Lever) {
            let id = o.id.clone();
            s.hears(1, GameEvent::PropChanged { id, state: 1 });
            assert_eq!(s.kept().props[&o.id], 1);
        }
        assert!(!shut(&s, at) && !shut(&s.later(60.0), at));
    }
}

#[test]
fn a_shut_gate_stops_foes_and_shots() {
    let mut s = level_with(|s| gate(s, |t| matches!(t, GateTrigger::Lever(_))).is_some());
    let (_, at) = gate(&s, |t| matches!(t, GateTrigger::Lever(_))).unwrap();
    s.enters(1, V2::new(20.0, 20.0));
    let from = at + V2::new(-24.0, -20.0);
    s.z.fire(
        EntityId(0),
        crate::enemy_ai::projectile_id("orb"),
        from,
        V2::new(120.0, 0.0),
        0.0,
    );
    assert_eq!(s.z.shots().len(), 1);
    s.plays(0.5);
    assert!(s.z.shots().is_empty(), "through the gate");
    let info = crate::zone_sim::SpawnInfo {
        level: 1,
        ..Default::default()
    };
    let (id, bounds) = (5000, s.z.foe_bounds());
    let grub = kind_num("shellgrub");
    s.z.foe_add(EntityId(id), grub, at, info, bounds);
    s.foe_mut(id).stand_at(at - V2::new(40.0, 0.0));
    for _ in 0..60 {
        s.foe_mut(id).pushed(V2::new(300.0, 0.0));
        s.step();
    }
    assert!(s.foe(id).feet().x < at.x, "a foe pushed through");
}

/// Gates of a trial say nothing: every client opens them by the state of the run.
#[test]
fn trial_gates_follow_the_run() {
    use crate::trials::{RunId, TrialKind};
    let id = RunId::new(TrialKind::Plates, 7, 30, 0).zone_id();
    let mut s = Stage::fresh(&id);
    let all = s.z.terrain.closed_gate_rects().len();
    assert!(s.z.set_trial_gates(1) && !s.z.set_trial_gates(1));
    assert!(s.z.terrain.closed_gate_rects().len() < all);
    s.z.set_trial_gates(u32::MAX);
    s.enters(1, V2::new(20.0, 20.0));
    s.plays(0.1);
    assert_eq!(s.count(|e| matches!(e, GameEvent::PropChanged { .. })), 0);
}

#[test]
fn the_world_hears_of_it_in_somebodys_name() {
    let mut s = Stage::fresh("rootwound");
    s.z.world_say(GameEvent::WorldRested);
    s.enters(9, V2::new(TILE, TILE));
    s.enters(4, V2::new(TILE, TILE));
    s.z.world_say(GameEvent::WorldRested);
    s.step();
    let world = |o: &&Out| matches!(o, Out::World(PlayerId(4), GameEvent::WorldRested));
    assert_eq!(s.said.iter().filter(world).count(), 1);
    assert_eq!(
        s.said
            .iter()
            .filter(|o| matches!(o, Out::World(..)))
            .count(),
        1
    );
}

/// Somebody alone has to beat everybody a room's gate waits for: an elite is among them only where the zone's
/// file names one. (Elsewhere the dice go on.)
#[test]
fn no_gate_waits_for_an_elite_of_the_dice() {
    let (mut waited_for, mut elsewhere) = (0, 0);
    for zone in coop_protocol::LEVELS {
        let hooks = Hooks {
            elite_seed: None,
            ..plain()
        };
        for seed in 1..25 {
            let how = setup(zone, From::Fresh, &hooks);
            let mut s = Stage::of(Setup { seed, ..how });
            s.enters(1, V2::new(20.0, 20.0));
            s.step();
            for f in s.z.foes.values().filter(|f| f.brain.elite.is_elite()) {
                let waits = s.z.zone.objects.iter().any(|o| match o.kind {
                    ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) => {
                        crate::zone::room_cleared(o.feet(), n, &[(f.brain.home, false)])
                    }
                    _ => false,
                });
                if waits {
                    waited_for += 1;
                    assert!(f.brain.forced_elite, "{zone}: {}", f.brain.def.key);
                } else {
                    elsewhere += u32::from(!f.brain.forced_elite);
                }
            }
        }
    }
    println!("{waited_for} named, {elsewhere} rolled elsewhere");
    assert!(elsewhere > 20, "{elsewhere}");
}
