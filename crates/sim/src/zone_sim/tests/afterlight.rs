use super::stage::*;
use crate::coop::kind_max_hp;
use crate::enemy_ai::{Mode, catalog};
use crate::math::V2;
use crate::zone_sim::afterlight::PROP;
use coop_protocol::GameEvent;

/// Zones whose boss has an afterlit form: (zone, the boss's id, what it is, its afterlit key).
fn halls() -> Vec<(String, u32, String, String)> {
    let mut v = Vec::new();
    for z in every_zone() {
        let s = Stage::fresh(&z);
        let boss = s.z.foes.iter().find(|(_, f)| f.is_boss());
        let Some((id, f)) = boss else { continue };
        let key = f.brain.def.key.clone();
        if let Some(lit) = catalog().afterlit(&key) {
            v.push((z, id.0, key, lit.key.clone()));
        }
    }
    v
}

fn ask(s: &mut Stage, state: u8) {
    let id = PROP.to_owned();
    s.hears(1, GameEvent::PropChanged { id, state });
    s.plays(0.1);
}

fn key(s: &Stage, id: u32) -> &str {
    &s.foe(id).brain.def.key
}

fn told(s: &Stage) -> Vec<u8> {
    let state = |e: &GameEvent| match e {
        GameEvent::PropChanged { id, state } if id == PROP => Some(*state),
        _ => None,
    };
    s.events().filter_map(state).collect()
}

/// The hall's boss sleeps, somebody stands far from it.
fn hall(z: &str, boss: u32) -> (Stage, V2) {
    let mut s = Stage::fresh(z);
    let home = s.foe(boss).feet();
    let door = gate(&s, |t| *t == crate::zone::GateTrigger::Boss)
        .unwrap()
        .1;
    let out = if door.x > home.x { 60.0 } else { -60.0 };
    s.enters(1, V2::new(door.x + out, door.y));
    s.plays(0.2);
    (s, home)
}

#[test]
fn every_remembered_boss_has_a_hall() {
    let all = catalog().kinds.iter().filter(|k| k.remembers.is_some());
    let mut want: Vec<&str> = all.map(|k| k.key.as_str()).collect();
    let halls = halls();
    let mut have: Vec<&str> = halls.iter().map(|h| h.3.as_str()).collect();
    want.sort_unstable();
    have.sort_unstable();
    assert_eq!(want, have);
}

#[test]
fn the_sleeping_boss_is_the_one_asked_for() {
    for (z, boss, usual, lit) in halls() {
        let (mut s, home) = hall(&z, boss);
        assert_eq!(key(&s, boss), usual);
        ask(&mut s, 1);
        assert_eq!((key(&s, boss), told(&s)), (lit.as_str(), vec![1]), "{z}");
        assert_eq!(s.foe(boss).brain.phase, 0);
        s.hush();
        ask(&mut s, 0);
        assert_eq!((key(&s, boss), told(&s)), (usual.as_str(), vec![0]), "{z}");
        ask(&mut s, 9);
        assert_eq!(key(&s, boss), lit, "{z}: anything else is lit");
        // Once it fights nobody changes it, and everybody hears how it stands.
        s.stands(1, home + V2::new(70.0, 0.0));
        s.hit(1, boss, 1);
        assert!(s.until(3.0, |s| s.foe(boss).brain.fight_active()), "{z}");
        s.hush();
        ask(&mut s, 0);
        assert_eq!((key(&s, boss), told(&s)), (lit.as_str(), vec![1]), "{z}");
        // It goes on where the zone had to be made again in the middle.
        let on = s.goes_on();
        assert_eq!(key(&on, boss), lit, "{z}");
        assert!(on.foe(boss).brain.fight_active());
    }
}

/// Whoever opens it with friends gets a boss for all of them, and one for fewer once some have left.
#[test]
fn it_is_as_tough_as_the_party_is_big() {
    for (z, boss, _, lit) in halls() {
        let (mut s, _) = hall(&z, boss);
        let door = s.z.people.values().next().unwrap().feet;
        let coop = s.z.content.tuning.coop.clone();
        s.enters(2, door);
        s.enters(3, door);
        s.plays(0.1);
        for state in [1, 0, 1] {
            ask(&mut s, state);
            let b = &s.foe(boss).brain;
            let want = kind_max_hp(b.def, b.base_max_hp(), 3, &coop);
            assert_eq!((b.hp, b.max_hp), (want, want), "{z}: {}", b.def.key);
        }
        assert_eq!(key(&s, boss), lit);
        s.z.leaves(coop_protocol::PlayerId(3));
        s.plays(0.1);
        let b = &s.foe(boss).brain;
        assert_eq!(b.max_hp, kind_max_hp(b.def, b.base_max_hp(), 2, &coop));
    }
}

#[test]
fn a_lost_fight_leaves_it_lit_and_a_won_one_puts_it_out() {
    for (z, boss, usual, lit) in halls() {
        let (mut s, home) = hall(&z, boss);
        ask(&mut s, 1);
        s.stands(1, home + V2::new(70.0, 0.0));
        s.hit(1, boss, 1);
        assert!(s.until(3.0, |s| s.foe(boss).brain.fight_active()), "{z}");
        s.down(1);
        assert!(s.until(9.0, |s| !s.foe(boss).brain.fight_active()), "{z}");
        s.plays(0.5);
        assert_eq!(key(&s, boss), lit, "{z}: still lit");
        let (mut s, home) = hall(&z, boss);
        ask(&mut s, 1);
        s.stands(1, home + V2::new(70.0, 0.0));
        s.hush();
        for _ in 0..4000 {
            if !s.foe(boss).alive() {
                break;
            }
            s.hit(1, boss, 50_000);
            s.step();
        }
        assert!(!s.foe(boss).alive(), "{z}");
        s.plays(0.2);
        let num = kind_num(&lit);
        let fell = s.count(|e| matches!(e, GameEvent::EntityDied { kind, .. } if *kind == num));
        assert_eq!((fell, told(&s)), (1, vec![0]), "{z}");
        // The next one is as it is.
        assert!(s.until(40.0, |s| s.foe(boss).alive()), "{z}");
        s.plays(0.1);
        assert_eq!(key(&s, boss), usual, "{z}");
    }
}

#[test]
fn it_goes_out_when_everybody_has_left() {
    for (z, boss, usual, _) in halls() {
        let (mut s, _) = hall(&z, boss);
        ask(&mut s, 1);
        let mut back = s.later(30.0);
        back.enters(1, V2::new(-4000.0, 0.0));
        back.plays(0.2);
        assert_eq!(key(&back, boss), usual, "{z}");
        assert_eq!(back.foe(boss).brain.mode, Mode::Idle);
        assert_ne!(back.kept().props.get(PROP), Some(&1));
    }
}

#[test]
fn nowhere_else_is_anything_to_light() {
    let mut s = Stage::fresh("mossgate_walk");
    s.enters(1, V2::ZERO);
    ask(&mut s, 1);
    assert!(told(&s).is_empty() && !s.kept().props.contains_key(PROP));
}
