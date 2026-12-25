use super::stage::*;
use crate::coop::scaled_max_hp;
use crate::enemy_ai::Archetype;
use crate::math::V2;
use crate::zone_sim::{From, Hooks, ScheduleCfg};
use coop_protocol::{EntityId, GameEvent, PlayerId, Visitor, state_flags};

const CORNER: V2 = V2::new(24.0, 24.0);

#[test]
fn foes_keep_their_share_of_life_as_players_come_and_go() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, CORNER);
    s.step();
    assert_eq!(s.count(|e| matches!(e, GameEvent::EnemyScale { .. })), 0);
    let coop = s.z.content.tuning.coop.clone();
    let id = s.kind(Archetype::Crawler);
    let base = s.foe(id).brain.base_max_hp();
    s.foe_mut(id).brain.hp = base / 2;
    let dead = s.first(|f| f.alive() && f.brain.def.archetype != Archetype::Crawler);
    s.kills(1, dead);
    for n in [2, 3, 8, 9, 3, 1] {
        while s.z.people.len() < n {
            s.enters(s.z.people.len() as u32 + 1, CORNER);
        }
        while s.z.people.len() > n {
            let last = *s.z.people.keys().last().unwrap();
            s.z.leaves(last);
        }
        s.hush();
        s.step();
        let b = &s.foe(id).brain;
        assert_eq!(b.max_hp, scaled_max_hp(base, n as u32, &coop));
        let share = b.hp as f32 / b.max_hp as f32;
        assert!((share - 0.5).abs() < 0.1, "{n} players: {share}");
        assert!(!s.foe(dead).alive());
        let told =
            |e: &GameEvent| matches!(e, GameEvent::EnemyScale { players } if *players == n as u8);
        assert_eq!((s.count(told), usize::from(s.z.scale())), (1, n));
    }
    // Nobody here: nothing changes until somebody is.
    s.z.leaves(PlayerId(1));
    s.hush();
    s.step();
    assert_eq!((s.z.scale(), s.count(|_| true)), (1, 0));
}

#[test]
fn foes_go_for_a_decoy() {
    let mut s = level_with(has(Archetype::Crawler));
    let id = s.kind(Archetype::Crawler);
    let at = s.foe(id).feet();
    s.enters(1, at + V2::new(60.0, 0.0));
    s.plays(0.1);
    assert_eq!(s.foe(id).brain.facing, 1);
    let lure = |radius, secs| GameEvent::Lure {
        pos: (at - V2::new(60.0, 0.0)).arr(),
        radius,
        secs,
        small: true,
    };
    s.hears(1, lure(20.0, 1.0));
    s.plays(0.1);
    assert_eq!(s.foe(id).brain.facing, 1, "too far to hear it");
    s.hears(1, lure(100.0, 0.5));
    s.plays(0.2);
    assert_eq!(s.foe(id).brain.facing, -1);
    assert!(s.until(1.5, |s| s.foe(id).brain.facing == 1), "it is gone");
    // A wisp that draws them, wherever its master is.
    let near = s.foe(id).feet() - V2::new(40.0, 0.0);
    let me = s.foe(id).feet() + V2::new(70.0, 0.0);
    let mut st = standing(me);
    st.wisp = Some([(near.x - me.x) as i16, 0]);
    s.z.state(PlayerId(1), &st);
    let mut z = s.goes_on();
    z.enters(1, me);
    z.z.state(PlayerId(1), &st);
    z.plays(0.05);
    assert_eq!(z.foe(id).brain.facing, 1);
    st.flags = state_flags::LURES;
    z.z.state(PlayerId(1), &st);
    z.plays(0.3);
    assert_eq!(z.foe(id).brain.facing, -1);
}

#[test]
fn wind_ups_are_longer_only_for_who_is_alone() {
    let mut s = Stage::fresh("rootwound");
    let v = |windups| Visitor {
        windups,
        ..Default::default()
    };
    s.z.enters(PlayerId(1), v(1.5));
    assert_eq!(s.z.windups(), 1.5);
    s.z.enters(PlayerId(2), v(1.5));
    assert_eq!(s.z.windups(), 1.0);
    s.z.leaves(PlayerId(1));
    for (said, heeded) in [(f32::NAN, 1.0), (50.0, 2.0), (-1.0, 1.0), (1.25, 1.25)] {
        s.hears(2, GameEvent::Visits(v(said)));
        assert_eq!(s.z.windups(), heeded);
    }
}

#[test]
fn rare_foes_keep_away_from_beginners_and_come_when_asked() {
    // (Below level 5; and one where several of a kind walk.)
    let novice = Visitor {
        novice: true,
        ..Default::default()
    };
    let rares = |s: &Stage| {
        let foes = s.z.foes.values();
        foes.filter(|f| f.brain.def.is_rare()).count()
    };
    let mut seen = [0, 0];
    for seed in 0..120u64 {
        for (i, first) in [Visitor::default(), novice].into_iter().enumerate() {
            let hooks = Hooks::default();
            let s = Stage::of(crate::zone_sim::Setup {
                seed: seed * 0x1_0001 + 1,
                first,
                ..setup("mossgate_walk", From::Fresh, &hooks)
            });
            assert!(rares(&s) <= 1);
            seen[i] += rares(&s);
        }
    }
    assert!(seen[0] > 0 && seen[1] == 0, "{seen:?}");
    let rare = crate::enemy_ai::catalog()
        .kinds
        .iter()
        .find(|k| k.is_rare());
    let hooks = Hooks {
        rare: rare.map(|k| k.key.clone()),
        ..plain()
    };
    let s = Stage::of(setup("rootwound", From::Fresh, &hooks));
    assert_eq!(rares(&s), 1);
}

#[test]
fn the_flags_of_the_game_are_understood() {
    let h = Hooks::parse(
        "--bot --enemies=stonehorn --all-elite --respawn=2.5 --mini=tollbar --rare=off \
         --elite-seed=0 --world-event=vigil@rootwound:120:60 --zone=hub --fight x"
            .split_whitespace(),
    );
    assert_eq!(
        (h.enemies.as_deref(), h.mini.as_deref(), h.rare.as_deref()),
        (Some("stonehorn"), Some("tollbar"), Some("off"))
    );
    assert!(h.all_elite && h.no_rares);
    assert_eq!((h.respawn, h.elite_seed), (Some(2.5), Some(0)));
    assert_eq!(h.event, ScheduleCfg::from_flag("vigil@rootwound:120:60"));
    assert!(h.event.is_some());
    let none = Hooks::parse(["--enemies=", "--respawn=nan", "--elite-seed=clock"].into_iter());
    assert!(none.enemies.is_none() && none.respawn.is_none() && none.elite_seed.is_none());

    let hooks = Hooks {
        respawn: Some(0.5),
        enemies: Some("shellgrub".into()),
        all_elite: true,
        ..plain()
    };
    let mut s = Stage::of(setup("rootwound", From::Fresh, &hooks));
    s.enters(1, CORNER);
    s.step();
    let own =
        s.z.foes
            .values()
            .filter(|f| f.alive() && !f.brain.def.is_mini());
    let grub = kind_num("shellgrub");
    let is = |f: &crate::zone_sim::Foe| f.brain.def.id == grub && f.brain.elite.is_elite();
    assert!(own.clone().count() > 3 && own.clone().all(is));
    s.kills(1, 0);
    s.plays(0.6);
    assert!(
        s.foe(0).alive() && s.foe(0).brain.elite.is_elite(),
        "back by itself"
    );
}

/// The promise: whether players come, stand still or are gone, foes go on as they are. A foe nobody is
/// near doesn't notice who is there at all.
#[test]
fn who_leaves_or_stands_still_changes_nothing_for_foes() {
    let play = |others: bool| {
        let mut s = Stage::fresh("rootwound");
        let (id, far) = (s.kind(Archetype::Crawler), CORNER);
        let near = s.foe(id).feet() + V2::new(50.0, 0.0);
        s.enters(5, near);
        s.enters(1, far);
        s.enters(2, far);
        let mut seen = Vec::new();
        for i in 0..900 {
            // The first of them hangs (says nothing any more), is gone, comes back; or none of that.
            if others && i == 200 {
                s.z.leaves(PlayerId(1));
                s.z.enters(PlayerId(3), Visitor::default());
            }
            if !others && i % 3 == 0 {
                s.stands(1, far);
                s.stands(2, far);
            }
            s.step();
            seen.push(s.z.states(true));
        }
        seen
    };
    assert!(play(false) == play(true));
}

/// Somebody leaves in the middle of a fight: the foe goes on with who is left.
#[test]
fn a_fight_goes_on_without_whoever_leaves() {
    let mut s = Stage::fresh("rootwound");
    let id = s.kind(Archetype::Crawler);
    let at = s.foe(id).feet();
    s.enters(1, at + V2::new(50.0, 0.0));
    s.enters(2, at + V2::new(55.0, 0.0));
    s.plays(1.0);
    let before = s.state(id);
    s.z.leaves(PlayerId(1));
    s.step();
    let after = s.state(id);
    assert_eq!(before.ai.mode, after.ai.mode);
    assert!((before.ai.t - after.ai.t).abs() < 0.05 || before.ai.n != after.ai.n);
    assert!((V2::from_arr(before.pos) - V2::from_arr(after.pos)).length() < 6.0);
    assert!(after.aggro);
}

#[test]
fn developers_have_their_way_with_the_zone() {
    let mut s = Stage::fresh("rootwound");
    let at = s.z.zone.spawn;
    s.enters(1, at);
    s.step();
    let dev = |s: &mut Stage, line: &str| {
        s.hush();
        s.hears(1, GameEvent::Dev { line: line.into() });
        s.step();
        let told = s.said.iter().find_map(|o| match o {
            crate::zone_sim::Out::Tell(PlayerId(1), t) => Some(t.clone()),
            _ => None,
        });
        told.expect("an answer")
    };
    let line = format!("spawn stonehorn 3 elite here {:.0} {:.0}", at.x, at.y);
    assert!(dev(&mut s, &line).starts_with("3 elite"));
    let mine = |s: &Stage| {
        let own = s.z.foes.range(EntityId(5000)..);
        own.filter(|(_, f)| f.alive()).count()
    };
    assert_eq!(mine(&s), 3);
    assert!(s.foe(5000).brain.elite.is_elite());
    assert_eq!(dev(&mut s, "put 5001 300 120"), "e5001 is at 300 120");
    assert!((s.foe(5001).feet() - V2::new(300.0, 120.0)).length() < 8.0);
    dev(&mut s, "freeze on");
    let was = s.z.states(false);
    s.plays(1.0);
    let now = s.z.states(false);
    assert!(was.iter().zip(&now).all(|(a, b)| a.pos == b.pos));
    dev(&mut s, "freeze");
    // It ends with whoever asked for it, and with nobody else.
    let moves = |s: &mut Stage| {
        let was = s.z.states(false);
        s.plays(1.0);
        let now = s.z.states(false);
        was.iter().zip(&now).any(|(a, b)| a.pos != b.pos)
    };
    s.enters(2, at);
    s.hears(
        2,
        GameEvent::Dev {
            line: "freeze on".into(),
        },
    );
    s.z.dev_ends(PlayerId(1));
    assert!(!moves(&mut s));
    s.z.leaves(PlayerId(2));
    assert!(moves(&mut s));
    dev(&mut s, "freeze on");
    assert!(!moves(&mut s));
    s.z.dev_ends(PlayerId(1));
    assert!(moves(&mut s));
    // Whoever comes later finds them; the fallen go after a while.
    assert_eq!(mine(&s.later(30.0)), 3);
    assert!(dev(&mut s, "kill all").ends_with("hit"));
    s.plays(0.2);
    assert_eq!(s.up(), 0);
    assert!(s.count(|e| matches!(e, GameEvent::EntityDied { .. })) > 5);
    s.plays(11.0);
    assert_eq!(s.z.foes.range(EntityId(5000)..).count(), 0);
    dev(&mut s, "respawn");
    s.plays(0.1);
    assert!(s.up() > 3);
    assert!(dev(&mut s, "rare").ends_with("is here"));
    assert!(s.z.foes.values().any(|f| f.brain.def.is_rare()));
    dev(&mut s, "open");
    for no in [
        "spawn nosuchfoe 5",
        "spawn shellgrub 99999999999999999999",
        "spawn shellgrub 1 normal here nan inf",
        "put 5000 1 2",
        "put x y z",
        "phase 9",
        "phase",
        "frobnicate",
        "event",
        "event vigil start nowhere",
        "rare shellgrub",
    ] {
        let n = s.z.foes.len();
        dev(&mut s, no);
        assert_eq!(s.z.foes.len(), n, "{no}");
    }
    let mut b = Stage::fresh("sough_arena");
    b.enters(1, CORNER);
    b.step();
    assert!(dev(&mut b, "phase 2").contains("phase 2 of"));
    let boss = b.first(|f| f.is_boss());
    assert_eq!(b.foe(boss).brain.phase, 2);
}

#[test]
fn a_boss_has_one_helper_of_each_kind_called() {
    let mut s = Stage::fresh("sough_arena");
    let spawn = s.z.zone.spawn;
    s.enters(1, spawn);
    let asleep = |s: &Stage| {
        let own = s.z.foes.values().filter(|f| f.brain.summon_only);
        let kinds = own.map(|f| (f.brain.def.id, f.alive()));
        kinds.collect::<std::collections::BTreeSet<_>>()
    };
    let kinds: Vec<u16> = asleep(&s).iter().map(|(k, _)| *k).collect();
    assert!(!kinds.is_empty());
    s.hears(
        1,
        GameEvent::Dev {
            line: "helpers".into(),
        },
    );
    let up =
        s.z.foes
            .values()
            .filter(|f| f.brain.summon_only && f.alive());
    assert_eq!(up.count(), kinds.len());
}
