use super::stage::*;
use crate::enemy_ai::{Archetype, BrainEvent, Elite, Mode, mender, splicer};
use crate::limn::limn_def;
use crate::math::V2;
use crate::status::{StatusKind, statuses};
use crate::zone_sim::Out;
use coop_protocol::{EntityId, GameEvent, Hit, HitStatus, Limn, PlayerId, Shooter};

/// A level with a crawler in it, and a player a few steps from it.
fn duel() -> (Stage, u32) {
    let mut s = level_with(has(Archetype::Crawler));
    let id = s.kind(Archetype::Crawler);
    let at = s.foe(id).feet() + V2::new(50.0, 0.0);
    s.enters(1, at);
    s.step();
    (s, id)
}

fn status(kind: StatusKind) -> u8 {
    statuses().status_by_kind(kind).unwrap().num
}

#[test]
fn a_foe_notices_winds_up_and_strikes() {
    let (mut s, id) = duel();
    let warned = |s: &Stage| {
        s.count(|e| matches!(e, GameEvent::EnemyTelegraph { entity, .. } if entity.0 == id)) > 0
    };
    assert!(s.until(5.0, warned), "it never winds up");
    assert!(s.foe(id).brain.aggro && s.state(id).aggro);
    assert_eq!(s.foe(id).brain.mode, Mode::Windup);
    assert!(s.until(2.0, |s| s.foe(id).brain.mode == Mode::Attack));
    assert!(s.foe(id).brain.contact_damage().is_some());
    // Whoever is spared, down or gone is nobody's business.
    let (mut s, id) = duel();
    s.plays(0.2);
    assert!(s.foe(id).brain.aggro);
    s.down(1);
    s.plays(3.0);
    assert!(!s.foe(id).brain.aggro, "after somebody who lies there");
    let mut st = standing(s.foe(id).feet());
    s.z.state(PlayerId(1), &st);
    s.plays(0.1);
    assert!(s.foe(id).brain.aggro, "up again by their own word");
    st.flags = coop_protocol::state_flags::SPARED;
    s.z.state(PlayerId(1), &st);
    s.plays(3.0);
    assert!(!s.foe(id).brain.aggro);
}

#[test]
fn a_blow_counts_once_and_is_answered() {
    let (mut s, id) = duel();
    s.enters(2, V2::new(60.0, 60.0));
    s.plays(0.1);
    s.hush();
    let hp = s.foe(id).brain.hp;
    let h = Hit {
        damage: 3,
        crit: true,
        ..blow(1, id)
    };
    for by in [1, 2, 1, 2, 1] {
        s.hears(by, GameEvent::Hit(h));
    }
    s.step();
    assert_eq!(s.foe(id).brain.hp, hp - 6, "one blow of each");
    let answers: Vec<(u32, u32, i32, i32)> = s
        .said
        .iter()
        .filter_map(|o| match o {
            Out::Answer(
                to,
                GameEvent::HitResolved {
                    attacker,
                    seq,
                    applied: true,
                    damage,
                    hp,
                    crit: true,
                    kill_no: 0,
                    killed: false,
                    ..
                },
            ) if to == attacker => Some((attacker.0, *seq, *damage, *hp)),
            _ => None,
        })
        .collect();
    assert_eq!(answers, [(1, 1, 3, hp - 3), (2, 1, 3, hp - 6)]);
    // Harm of a status has no number: nobody sends it.
    s.hears(1, GameEvent::Hit(Hit { seq: 0, ..h }));
    assert_eq!(s.foe(id).brain.hp, hp - 6);
}

#[test]
fn a_kill_has_a_number_a_place_and_what_it_was() {
    let (mut s, id) = duel();
    let mut seeds = Vec::new();
    for n in 1..=3 {
        s.hush();
        s.kills(1, id);
        s.step();
        let at = s.foe(id).feet();
        let def = s.foe(id).brain.def;
        let fell: Vec<&GameEvent> = s
            .events()
            .filter(|e| matches!(e, GameEvent::EntityDied { .. }))
            .collect();
        let [
            GameEvent::EntityDied {
                entity,
                pos,
                xp,
                seed,
                kind,
            },
        ] = fell[..]
        else {
            panic!("{fell:?}");
        };
        assert_eq!((entity.0, *xp, *kind), (id, def.xp, def.id));
        assert!((V2::from_arr(*pos) - at).length() < 20.0);
        seeds.push(*seed);
        assert_eq!(
            s.count(|e| matches!(e, GameEvent::HitResolved { killed: true, kill_no, .. } if *kill_no == n)),
            1
        );
        assert!(s.z.urgent() && !s.z.urgent());
        // One that lies there takes no more, and says so.
        s.hush();
        s.hit(1, id, 5);
        s.step();
        assert_eq!(
            s.count(|e| matches!(
                e,
                GameEvent::HitResolved {
                    applied: false,
                    killed: false,
                    ..
                }
            )),
            1
        );
        s.z.rests(Some(PlayerId(1)));
        s.plays(0.1);
        assert!(s.foe(id).alive(), "back after a rest");
    }
    seeds.dedup();
    assert_eq!(seeds.len(), 3);
}

#[test]
fn blows_push_and_hold() {
    let (mut s, id) = duel();
    s.plays(0.3);
    let at = s.foe(id).feet();
    let h = Hit {
        knockback: [200.0, 0.0],
        hold_ms: 100,
        ..blow(1, id)
    };
    s.hears(1, GameEvent::Hit(h));
    s.plays(0.09);
    assert_eq!(s.foe(id).feet(), at, "held");
    s.plays(0.1);
    assert!(s.foe(id).feet().x > at.x + 2.0, "and thrown then");
}

#[test]
fn harm_over_time_is_whose_the_status_is() {
    let (mut s, id) = duel();
    s.enters(2, V2::new(60.0, 60.0));
    s.plays(0.1);
    let burn = |seq, power| {
        GameEvent::Hit(Hit {
            status: Some(HitStatus {
                status: status(StatusKind::Burn),
                secs: 1.0,
                power,
                stacks: 1,
            }),
            ..blow(seq, id)
        })
    };
    let max = s.foe(id).brain.max_hp * 100;
    (s.foe_mut(id).brain.max_hp, s.foe_mut(id).brain.hp) = (max, max);
    let dots = |s: &Stage| -> Vec<(u32, i32)> {
        s.events()
            .filter_map(|e| match e {
                GameEvent::HitResolved {
                    attacker,
                    seq: 0,
                    damage,
                    applied: true,
                    ..
                } => Some((attacker.0, *damage)),
                _ => None,
            })
            .collect()
    };
    s.hears(2, burn(1, 7));
    s.hush();
    s.plays(1.5);
    assert_eq!(dots(&s), [(2, 7), (2, 7)]);
    assert_eq!(s.logged("[effect] e="), 1, "it ends");
    // Whoever makes it stronger has it; a weaker one only keeps it going.
    s.hears(1, burn(1, 9));
    s.hears(2, burn(2, 4));
    s.hush();
    s.plays(0.55);
    assert_eq!(dots(&s), [(1, 9)]);
    // Two players' harm at the same moment stays apart; it kills for them.
    s.plays(1.0);
    let poison = Hit {
        status: Some(HitStatus {
            status: status(StatusKind::Poison),
            secs: 5.0,
            power: 6,
            stacks: 2,
        }),
        ..blow(3, id)
    };
    s.hears(1, burn(2, 5));
    s.hears(2, GameEvent::Hit(poison));
    s.hush();
    s.plays(1.02);
    let mut got = dots(&s);
    got.sort_unstable();
    assert_eq!(got, [(1, 5), (1, 5), (2, 12)]);
    s.foe_mut(id).brain.hp = 3;
    s.hush();
    s.plays(1.1);
    assert!(s.events().any(|e| matches!(
        e,
        GameEvent::HitResolved {
            attacker: PlayerId(2),
            seq: 0,
            killed: true,
            kill_no: 1,
            ..
        }
    )));
}

#[test]
fn a_light_is_lit_once_and_struck_out() {
    let (mut s, id) = duel();
    let max = s.foe(id).brain.max_hp * 100;
    (s.foe_mut(id).brain.max_hp, s.foe_mut(id).brain.hp) = (max, max);
    let lit = |s: &Stage| s.foe(id).statuses.get(StatusKind::Limned).map(|l| l.power);
    let mark = |seq| {
        GameEvent::Hit(Hit {
            limn: Some(Limn {
                secs: limn_def().secs,
                more: 20,
            }),
            ..blow(seq, id)
        })
    };
    let strike = |seq| {
        GameEvent::Hit(Hit {
            damage: 100,
            strikes: true,
            ..blow(seq, id)
        })
    };
    s.hears(1, mark(1));
    let base = statuses().status_by_kind(StatusKind::Limned).unwrap();
    assert_eq!(lit(&s), Some(base.magnitude + 20));
    s.hush();
    s.hears(1, strike(2));
    s.hears(1, strike(3));
    s.hears(1, mark(4));
    assert_eq!(lit(&s), None, "it rests from the last one");
    s.step();
    let worth: Vec<i32> = s
        .events()
        .filter_map(|e| match e {
            GameEvent::HitResolved { damage, .. } => Some(*damage),
            _ => None,
        })
        .collect();
    assert_eq!(worth, [100 + base.magnitude + 20, 100, 1]);
    let out = |e: &GameEvent| matches!(e, GameEvent::FocusLit { entity: Some(e), how: 5, .. } if e.0 == id);
    assert_eq!(s.count(out), 1);
    s.plays(limn_def().again_secs + 0.05);
    s.hears(1, mark(5));
    assert!(lit(&s).is_some());
}

#[test]
fn far_shots_rouse_and_near_ones_dont() {
    let (mut s, id) = duel();
    let feet = s.foe(id).feet();
    let shot = |seq, dx: f32| {
        GameEvent::Hit(Hit {
            shooter: Some(Shooter {
                from: [feet.x + dx, feet.y],
                stagger_pct: 40,
            }),
            ..blow(seq, id)
        })
    };
    s.hears(1, shot(1, 30.0));
    assert!(!s.foe(id).brain.roused());
    s.hears(1, shot(2, 400.0));
    assert!(s.foe(id).brain.roused());
}

#[test]
fn a_dropper_hangs_and_drops() {
    let mut s = level_with(|s| {
        let mut foes = s.z.foes.values();
        foes.any(|f| f.brain.def.archetype == Archetype::Dropper && f.brain.has_ceiling)
    });
    let id = s.first(|f| f.brain.def.archetype == Archetype::Dropper && f.brain.has_ceiling);
    let up = s.foe(id).feet();
    s.enters(1, V2::new(20.0, 20.0));
    s.plays(1.0);
    assert!(s.foe(id).brain.hanging() && s.foe(id).feet() == up);
    let floor = s.z.ground.level.ground_below(up).unwrap();
    s.stands(1, V2::new(up.x, floor));
    assert!(
        s.until(4.0, |s| s.foe(id).feet().y > up.y + 10.0),
        "it drops"
    );
}

#[test]
fn a_piper_calls_the_motes_near_it() {
    let mut s = level_with(has(Archetype::Summoner));
    let id = s.kind(Archetype::Summoner);
    let asleep = s.z.foes.values().filter(|f| f.brain.summon_only).count();
    assert!(asleep > 0);
    let events = vec![BrainEvent::Summon { count: 2 }];
    s.enters(1, V2::new(20.0, 20.0));
    s.step();
    s.z.foe_events(EntityId(id), events);
    let up = |s: &Stage| {
        let foes = s.z.foes.values();
        let up = foes.filter(|f| f.brain.summon_only && f.alive());
        up.map(|f| f.feet()).collect::<Vec<V2>>()
    };
    let at = s.foe(id).feet();
    assert!(!up(&s).is_empty() && up(&s).iter().all(|p| (*p - at).length() < 40.0));
    s.step();
    assert_eq!(s.logged("[boss] summoned"), 1);
    // Asleep again when it is over; a rest wakes none of them.
    s.z.minions_away();
    s.z.rests(Some(PlayerId(1)));
    s.plays(0.2);
    assert!(up(&s).is_empty());
}

#[test]
fn a_splicers_friend_takes_less_until_the_line_snaps() {
    let mut s = level_with(has(Archetype::Splicer));
    let id = s.kind(Archetype::Splicer);
    let friend = s.first(|f| splicer::can_tie(f.brain.def) && f.alive());
    let at = s.foe(id).feet();
    s.foe_mut(friend).stand_at(at + V2::new(20.0, 0.0));
    s.enters(1, at + V2::new(-150.0, 0.0));
    let tied = |s: &Stage| {
        let to = splicer::link(&s.foe(id).brain);
        to.is_some_and(|to| s.foe(to).brain.tied)
    };
    assert!(s.until(15.0, tied), "it never ties anybody");
    let to = splicer::link(&s.foe(id).brain).unwrap();
    let f = s.foe_mut(to);
    f.brain.max_hp = 100_000;
    f.brain.hp = 100_000;
    f.brain.shield = 0;
    s.hush();
    s.hit(1, to, 100);
    s.step();
    let damage = s.events().find_map(|e| match e {
        GameEvent::HitResolved { damage, .. } => Some(*damage),
        _ => None,
    });
    assert_eq!(damage, Some(splicer::TIED_PCT));
    s.foe_mut(id).brain.shield = 0;
    s.hit(1, id, 1);
    s.step();
    assert!(!s.foe(to).brain.tied);
}

#[test]
fn a_mender_mends_the_others() {
    let mut s = level_with(has(Archetype::Mender));
    let id = s.kind(Archetype::Mender);
    let hurt = s.first(|f| mender::can_heal(f.brain.def) && f.alive());
    let at = s.foe(id).feet();
    s.foe_mut(hurt).stand_at(at + V2::new(24.0, 0.0));
    // (It stays there.)
    s.foe_mut(hurt).hold.add(60.0);
    s.enters(1, at + V2::new(120.0, 0.0));
    s.step();
    s.foe_mut(hurt).brain.hp = 1;
    assert!(
        s.until(15.0, |s| s.foe(hurt).brain.hp > 1),
        "nobody sings for it"
    );
    assert_eq!(s.logged("[enemies] chord"), 1);
}

#[test]
fn a_volatile_elite_leaves_a_blast() {
    let (mut s, id) = duel();
    s.foe_mut(id).set_elite(Elite::Volatile);
    s.hush();
    s.kills(1, id);
    s.step();
    let shots = s.z.shots();
    assert_eq!(shots.len(), 1);
    assert!(shots[0].owner.0 == id && shots[0].delay > 0.0);
    let same =
        |e: &GameEvent| matches!(e, GameEvent::ProjectileFired { seq, .. } if *seq == shots[0].seq);
    assert_eq!(s.count(same), 1);
    s.plays(5.0);
    assert!(s.z.shots().is_empty());
}

#[test]
fn a_shot_somebody_met_is_gone() {
    let (mut s, id) = duel();
    let kind = crate::enemy_ai::projectile_id("orb");
    let at = s.foe(id).center() - V2::new(0.0, 20.0);
    for _ in 0..2 {
        s.z.fire(EntityId(id), kind, at, V2::new(5.0, 0.0), 0.0);
    }
    s.step();
    let seq = s.z.shots()[0].seq;
    let gone = |by, struck| GameEvent::ProjectileGone { by, seq, struck };
    s.hears(1, gone(PlayerId(1), true));
    assert_eq!(s.z.shots().len(), 2, "one a player threw back");
    s.hears(1, gone(PlayerId::ZONE, true));
    s.hears(1, gone(PlayerId::ZONE, false));
    assert_eq!(s.z.shots().len(), 1);
}

#[test]
fn a_mini_boss_sleeps_until_it_is_struck() {
    let mut s = level_with(|s| s.z.foes.contains_key(&EntityId(crate::minis::MINI_ID)));
    let id = crate::minis::MINI_ID;
    let home = s.foe(id).feet();
    s.enters(1, home + V2::new(60.0, 0.0));
    s.plays(2.0);
    assert_eq!(s.foe(id).brain.phase, 0);
    assert!((s.foe(id).feet() - home).length() < 40.0);
    s.hit(1, id, 1);
    s.plays(1.0);
    assert!(s.foe(id).brain.phase > 0);
    assert_eq!(s.logged("[boss] intro"), 1);
    // Nobody it could fight is left: it goes back to sleep, whole.
    s.stands(1, V2::new(20.0, 20.0));
    s.down(1);
    assert!(s.until(60.0, |s| s.foe(id).brain.phase == 0));
    assert_eq!(s.foe(id).brain.hp, s.foe(id).brain.max_hp);
    // It comes no more after it fell, whoever rests.
    let mut hooks = plain();
    hooks.mini = Some(s.foe(id).brain.def.key.clone());
    let m = Stage::of(setup("rootwound", crate::zone_sim::From::Fresh, &hooks));
    assert_eq!(m.foe(id).brain.def.key, hooks.mini.unwrap());
}

/// The Slagwife counts the pools that still burn.
#[test]
fn pools_are_told_to_who_poured_them() {
    use crate::enemy_ai::defs::Own;
    let key = |k: &&crate::enemy_ai::EnemyDef| k.own() == Own::Pools;
    let wife = crate::enemy_ai::catalog().kinds.iter().find(key).unwrap();
    let mut hooks = plain();
    hooks.mini = Some(wife.key.clone());
    let mut s = Stage::of(setup("rootwound", crate::zone_sim::From::Fresh, &hooks));
    let id = EntityId(crate::minis::MINI_ID);
    s.enters(1, V2::new(20.0, 20.0));
    let pool = crate::enemy_ai::projectile_id("slagwife_pool");
    let at = s.foe(id.0).feet();
    s.z.fire(id, pool, at, V2::ZERO, 0.5);
    s.step();
    let spots = s.foe(id.0).brain.mini.spots.clone();
    assert_eq!(spots.len(), 1);
    assert!(spots[0].x == at.x && spots[0].y > 0.5);
    assert!(s.until(60.0, |s| s.foe(id.0).brain.mini.spots.is_empty()));
}

/// Whoever runs the zone next is told what was in the air: it flies on, and ends when it would have.
#[test]
fn shots_go_on_in_a_zone_made_again() {
    let (mut s, id) = duel();
    let at = s.foe(id).center() - V2::new(0.0, 20.0);
    let orb = crate::enemy_ai::projectile_id("orb");
    s.z.fire(EntityId(id), orb, at, V2::new(5.0, 0.0), 0.2);
    s.plays(0.5);
    let mut told = s.z.shots();
    assert_eq!(told.len(), 1);
    // (Twice the same, one that is over, and what is none at all.)
    told.push(told[0]);
    let odd = |seq, age, x| coop_protocol::ShotSnap {
        seq,
        age,
        pos: [x, 0.0],
        ..told[0]
    };
    told.extend([
        odd(1, 1e9, 0.0),
        odd(2, f32::NAN, 0.0),
        odd(3, 0.1, f32::NAN),
    ]);
    let mut on = s.goes_on();
    on.z.resume_shots(&told);
    assert_eq!(on.z.shots().len(), 1);
    let ends = |s: &mut Stage| {
        let mut n = 0i32;
        while !s.z.shots().is_empty() && n < 6000 {
            s.step();
            n += 1;
        }
        n
    };
    let (a, b) = (ends(&mut s), ends(&mut on));
    assert!(a.abs_diff(b) <= 1 && a > 0, "{a} and {b} steps");
}

/// Somebody far off by wire strikes a shot out of the air that has just ended here: it counts.
#[test]
fn a_blow_on_a_shot_may_come_a_little_late() {
    for (secs, counts) in [(0.2, true), (1.0, false)] {
        let (mut s, id) = duel();
        let key = crate::enemy_ai::champion::own_deep::ANCHOR;
        let kind = crate::enemy_ai::projectile_id(key);
        let at = s.foe(id).center() - V2::new(0.0, 20.0);
        s.z.fire(EntityId(id), kind, at, V2::new(5.0, 0.0), 0.0);
        let seq = s.z.shots()[0].seq;
        assert!(s.until(20.0, |s| s.z.shots().is_empty()));
        s.plays(secs);
        let by = PlayerId::ZONE;
        assert_eq!(s.z.shot_waits(seq), counts, "{secs}");
        s.hears(
            1,
            GameEvent::ProjectileGone {
                by,
                seq,
                struck: true,
            },
        );
        assert!(!s.z.shot_waits(seq));
    }
}

#[test]
fn rounds_begin_to_the_right() {
    let mut s = level_with(has(Archetype::Crawler));
    let id = s.kind(Archetype::Crawler);
    s.enters(1, V2::new(-4000.0, -4000.0));
    let from = s.foe(id).feet();
    s.plays(0.5);
    assert!(s.foe(id).feet().x > from.x, "{:?}", s.foe(id).feet());
}
