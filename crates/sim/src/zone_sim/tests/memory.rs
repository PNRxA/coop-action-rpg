use super::stage::*;
use crate::enemy_ai::{Archetype, Mode};
use crate::math::V2;
use crate::minis::MINI_ID;
use crate::rest::out_of_sight;
use crate::status::StatusKind;
use crate::zone_sim::{From, Kept};
use coop_protocol::{EntityId, GameEvent, Hit, HitStatus, PlayerId};

const CORNER: V2 = V2::new(24.0, 24.0);

fn fallen(s: &Stage) -> usize {
    let foes = s.z.foes.values();
    foes.filter(|f| !f.alive() && !f.brain.summon_only).count()
}

#[test]
fn the_fallen_return_only_with_a_rest() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, CORNER);
    s.step();
    s.kills(1, 0);
    s.kills(1, 1);
    s.plays(120.0);
    assert_eq!(fallen(&s), 2);
    // Alone: all at once, wherever one looks.
    s.stands(1, s.foe(0).feet());
    s.hears(1, GameEvent::WorldRested);
    s.plays(0.1);
    assert_eq!(fallen(&s), 0);
    assert_eq!(
        s.logged("[zone] 2 fallen enemies return in rootwound: 2 now, 0 once out of sight"),
        1
    );
}

#[test]
fn with_others_here_they_return_out_of_sight() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, CORNER);
    s.enters(2, CORNER);
    s.step();
    let size = s.z.ground.size;
    let cam = s.z.content.tuning.camera.clone();
    let mut ids: Vec<u32> = s.z.foes.keys().map(|k| k.0).filter(|k| *k < 900).collect();
    ids.retain(|id| s.foe(*id).alive());
    let watched = s.foe(ids[0]).brain.home;
    let hidden = |id: &&u32| out_of_sight(s.foe(**id).brain.home, [Some(watched)], size, &cam);
    let far = *ids.iter().find(hidden).expect("one far from the first");
    for id in [ids[0], far] {
        s.kills(1, id);
    }
    // One watches, and lies there; somebody else rests, somewhere.
    s.stands(1, watched);
    s.stands(2, watched);
    s.down(2);
    s.step();
    s.z.rests(None);
    s.plays(3.0);
    assert!(s.foe(far).alive() && !s.foe(ids[0]).alive());
    // The zone is left meanwhile, or made again: it is still called back.
    assert!(s.later(9.0).until(0.1, |s| s.foe(ids[0]).alive()));
    let mut on = s.goes_on();
    on.enters(1, watched);
    on.plays(1.0);
    assert!(!on.foe(ids[0]).alive());
    let away = V2::new(
        if watched.x > size.x / 2.0 {
            20.0
        } else {
            size.x - 20.0
        },
        20.0,
    );
    assert!(out_of_sight(watched, [Some(away)], size, &cam));
    on.stands(1, away);
    on.plays(0.1);
    assert!(on.foe(ids[0]).alive());
    // Whoever hasn't said yet where they are might see anything.
    s.z.leaves(PlayerId(2));
    s.stands(1, away);
    s.z.enters(PlayerId(3), Default::default());
    s.plays(0.5);
    assert!(!s.foe(ids[0]).alive());
    s.stands(3, away);
    s.plays(0.1);
    assert!(s.foe(ids[0]).alive());
    assert_eq!(s.logged("returns out of sight"), 2);
}

/// Bosses and the foes of a run don't answer a rest.
#[test]
fn a_rest_brings_back_nobody_else() {
    let mut s = Stage::fresh("sough_arena");
    let boss = s.first(|f| f.is_boss());
    s.enters(1, CORNER);
    s.kills(1, boss);
    s.z.rests(Some(PlayerId(1)));
    s.plays(1.0);
    assert!(!s.foe(boss).alive());
    let id = crate::sounding::RoomId::first(3, 1).zone_id();
    let mut s = Stage::fresh(&id);
    s.enters(1, CORNER);
    s.step();
    let one = s.first(|f| f.alive());
    s.kills(1, one);
    s.z.rests(Some(PlayerId(1)));
    s.plays(1.0);
    assert!(!s.foe(one).alive());
}

#[test]
fn a_zone_everybody_left_is_as_they_left_it() {
    let mut s =
        level_with(|s| s.z.foes.contains_key(&EntityId(MINI_ID)) && has(Archetype::Crawler)(s));
    s.enters(1, CORNER);
    s.enters(2, CORNER);
    s.step();
    let (hurt, dead) = (s.kind(Archetype::Crawler), {
        let c = s.kind(Archetype::Crawler);
        s.z.foes
            .iter()
            .find(|(id, f)| id.0 != c && id.0 != MINI_ID && f.alive())
            .unwrap()
            .0
            .0
    });
    s.kills(1, dead);
    s.hit(1, MINI_ID, 10);
    let home = s.foe(hurt).brain.home;
    let hp = s.foe(hurt).brain.max_hp / 2;
    s.foe_mut(hurt).brain.hp = hp;
    let burn = Hit {
        status: Some(HitStatus {
            status: 0,
            secs: 8.0,
            power: 1,
            stacks: 1,
        }),
        damage: 0,
        ..blow(500, hurt)
    };
    s.hears(1, GameEvent::Hit(burn));
    s.plays(0.5);
    let left = s.foe(hurt).brain.hp;
    s.foe_mut(hurt).stand_at(home + V2::new(5.0, 0.0));
    let mut l = s.later(100.0);
    assert!(!l.foe(dead).alive());
    assert_eq!(l.foe(hurt).feet(), home);
    assert_eq!(l.foe(hurt).brain.hp, left, "its wounds stay");
    assert!(l.foe(hurt).statuses.is_empty());
    let kinds = |s: &Stage| -> Vec<(u16, u8)> {
        let foes = s.z.foes.values();
        foes.map(|f| (f.brain.def.id, f.brain.elite as u8))
            .collect()
    };
    assert_eq!(kinds(&l), kinds(&s), "the same foes, the same elites");
    assert_eq!(l.logged("1 still down, 0 back from a rest (empty 100s)"), 1);
    let mini = &l.foe(MINI_ID).brain;
    assert!(mini.phase == 0 && mini.hp == mini.max_hp, "asleep again");
    // For one player now.
    l.enters(3, CORNER);
    l.step();
    let b = &l.foe(hurt).brain;
    assert_eq!(b.max_hp, b.base_max_hp());
    assert!((b.hp as f32 / b.max_hp as f32 - 0.5).abs() < 0.15);
    // Only a moment: what ails it runs on.
    assert!(s.later(1.0).foe(hurt).statuses.has(StatusKind::Burn));
}

#[test]
fn a_boss_nobody_stayed_with_gives_up() {
    let mut s = Stage::fresh("sough_arena");
    let boss = s.first(|f| f.is_boss());
    let home = s.foe(boss).brain.home;
    s.enters(1, home + V2::new(60.0, 0.0));
    s.plays(0.1);
    s.hit(1, boss, 500);
    s.plays(8.0);
    assert!(s.foe(boss).brain.fight_active());
    let l = s.later(600.0);
    let b = &l.foe(boss).brain;
    assert!(!b.fight_active() && b.hp == b.max_hp && l.foe(boss).feet() == home);
    assert_eq!(l.logged("the fight nobody was left in is over"), 1);
    assert!(l.z.arena().is_none() && s.z.arena().is_some());
}

/// A server that went down for a moment, or lost its place: not a hair is different.
#[test]
fn a_zone_made_again_goes_on_in_the_middle() {
    let mut s = Stage::fresh("sough_arena");
    let boss = s.first(|f| f.is_boss());
    let near = s.foe(boss).feet() + V2::new(70.0, 0.0);
    for id in 1..=3 {
        s.enters(id, near);
    }
    s.plays(0.1);
    s.hit(1, boss, 900);
    let attacks = |s: &Stage| s.foe(boss).brain.mode == Mode::Attack;
    assert!(s.until(20.0, attacks));
    let mut on = s.goes_on();
    assert!(on.z.terrain.closed_gate_rects() == s.z.terrain.closed_gate_rects());
    assert!(on.z.arena() == s.z.arena() && s.z.arena().is_some());
    for (a, b) in s.z.states(true).iter().zip(&on.z.states(true)) {
        assert_eq!((a.id, a.pos, a.hp, a.max_hp), (b.id, b.pos, b.hp, b.max_hp));
        assert_eq!(
            (a.ai, a.elite, a.shield, a.facing),
            (b.ai, b.elite, b.shield, b.facing)
        );
    }
    assert_eq!(on.z.scale(), 3);
    for id in 1..=3 {
        on.enters(id, near);
    }
    let before = on.state(boss);
    on.step();
    s.step();
    let (a, b) = (s.state(boss), on.state(boss));
    assert_eq!(
        (a.ai.mode, a.ai.n, a.hp, a.max_hp),
        (b.ai.mode, b.ai.n, b.hp, b.max_hp)
    );
    assert!((a.ai.t - b.ai.t).abs() < 1e-4);
    assert!((V2::from_arr(before.pos) - V2::from_arr(b.pos)).length() < 8.0);
    assert_eq!(on.count(|e| matches!(e, GameEvent::EnemyScale { .. })), 0);
    assert_eq!(on.count(|e| matches!(e, GameEvent::PropChanged { .. })), 0);
    on.plays(5.0);
    assert!(on.foe(boss).brain.fight_active());
}

/// Everybody leaves while an event runs: who comes back in time finds it where it was.
#[test]
fn a_world_event_waits_for_who_comes_back() {
    let hooks = crate::zone_sim::Hooks {
        event: crate::zone_sim::ScheduleCfg::from_flag("vigil@rootwound:600"),
        ..plain()
    };
    let mut s = Stage::of(setup("rootwound", From::Fresh, &hooks));
    s.enters(1, CORNER);
    s.plays(10.0);
    let up = |s: &Stage| -> Vec<u32> {
        let pool = s.z.foes.range(EntityId(900)..EntityId(912));
        pool.filter(|(_, f)| f.alive())
            .map(|(id, _)| id.0)
            .collect()
    };
    let one = up(&s)[0];
    s.kills(1, one);
    s.plays(0.1);
    let (was, there) = (s.z.event().unwrap(), up(&s));
    assert!(was.progress == 1 && !there.is_empty());
    assert_eq!(s.kept().event, Some(was));
    let mut l = s.later(5.0);
    assert_eq!((l.z.event(), up(&l)), (Some(was), there));
    l.enters(1, CORNER);
    l.plays(1.0);
    assert_eq!(l.z.event(), Some(was));
    // Its time is up by then.
    s.z.clock.unix = 599;
    let l = s.later(300.0);
    assert!(l.z.event().is_none());
}

#[test]
fn whoever_takes_it_up_again_rolls_other_dice_after_a_rest() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, CORNER);
    assert_eq!(s.kept().seed, s.z.seed);
    s.z.rests(Some(PlayerId(1)));
    let one = s.kept().seed;
    s.z.rests(Some(PlayerId(1)));
    let two = s.kept().seed;
    assert!(one != two && one != s.z.seed && one != 0);
    assert_eq!(s.later(1.0).kept().seed, two, "and stays then");
}

#[test]
fn only_props_are_left_of_a_zone_that_was_made_anew() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, CORNER);
    s.kills(1, 0);
    let kept = Kept {
        entities: Vec::new(),
        ..s.kept()
    };
    let hooks = plain();
    let from = From::Memory {
        kept: &kept,
        empty_secs: 50.0,
    };
    let f = Stage::of(setup("rootwound", from, &hooks));
    assert_eq!(fallen(&f), 0);
}

#[test]
fn the_world_gets_darker_and_every_foe_with_it() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, CORNER);
    s.step();
    let (max, level) = (s.foe(0).brain.max_hp, s.foe(0).brain.level);
    s.kills(1, 1);
    s.z.fire(EntityId(0), 2, CORNER, V2::ZERO, 5.0);
    s.hush();
    s.z.urgent();
    s.z.set_dusk(0);
    s.step();
    assert!(!s.z.urgent() && !s.foe(1).alive(), "nothing new");
    s.z.set_dusk(200);
    assert!(s.z.urgent() && s.z.shots().is_empty());
    s.step();
    assert_eq!((s.z.dusk, fallen(&s)), (crate::dusk::DARKEST, 0));
    let b = &s.foe(0).brain;
    assert!(b.level > level && b.max_hp > max && b.hp == b.max_hp);
    // Dives, trials don't know it.
    let id = crate::sounding::RoomId::first(3, 1).zone_id();
    let mut r = Stage::fresh(&id);
    r.enters(1, CORNER);
    r.step();
    let was = r.z.states(true);
    r.z.set_dusk(3);
    assert!(r.z.states(true) == was);
}
