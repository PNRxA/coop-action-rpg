use super::super::*;
use super::*;

fn champions() -> impl Iterator<Item = &'static EnemyDef> {
    catalog()
        .kinds
        .iter()
        .filter(|k| k.archetype == Archetype::Champion)
}

std::thread_local! {
    /// The shared clock of [`play`]: it runs on from one call to the next.
    static CLOCK: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// Plays `secs` on a flat endless floor, the opponent at `t`. Returns every event.
pub(super) fn play(b: &mut EnemyBrain, pos: &mut V2, t: V2, secs: f32) -> Vec<BrainEvent> {
    let dt = 1.0 / 60.0;
    let targets = [t];
    let mut vel = V2::ZERO;
    let mut out = Vec::new();
    for _ in 0..(secs / dt) as u32 {
        let mut s = Sense::new(dt, *pos, &targets);
        s.vel = vel;
        s.on_floor = pos.y >= 0.0;
        s.clock = CLOCK.with(|c| c.replace(c.get() + f64::from(dt)));
        s.time = s.clock;
        let d = b.tick(&s);
        vel = V2::new(d.vx, d.vy.unwrap_or(vel.y));
        if d.gravity {
            vel.y = (vel.y + 900.0 * dt).min(400.0);
        }
        if let Some(p) = d.snap {
            *pos = p;
        }
        *pos += vel * dt;
        if pos.y >= 0.0 {
            pos.y = 0.0;
            vel.y = vel.y.min(0.0);
        }
        out.append(&mut b.events);
    }
    out
}

#[test]
fn a_mini_boss_sleeps_until_it_is_struck() {
    for d in champions() {
        let mut b = EnemyBrain::new(d, V2::ZERO, 10);
        let mut pos = V2::ZERO;
        let ev = play(&mut b, &mut pos, V2::new(20.0, 0.0), 6.0);
        assert!(ev.is_empty(), "{}: {ev:?}", d.key);
        assert!(asleep(&b) && !b.aggro && b.contact_damage().is_none());
        assert_eq!(b.take_hit_from(5, V2::new(40.0, 0.0)), HitResult::Damaged);
        assert!(engaged(&b), "{}", d.key);
        let ev = play(&mut b, &mut pos, V2::new(20.0, 0.0), 1.0);
        assert!(
            ev.iter().any(|e| matches!(
                e,
                BrainEvent::Cue {
                    cue: Cue::Intro,
                    ..
                }
            )),
            "{}",
            d.key
        );
    }
}

#[test]
fn it_uses_every_move_and_says_so_first() {
    for d in champions() {
        let mut b = EnemyBrain::new(d, V2::ZERO, 10);
        let mut pos = V2::ZERO;
        b.take_hit_from(1, V2::new(40.0, 0.0));
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..40 {
            let x = [30.0, 60.0, 100.0, 160.0][i % 4];
            if d.own() == Own::Nest {
                // (Its own is for its nest, and that it leaves when it is struck out of the air.)
                b.take_hit_from(1, V2::new(40.0, 0.0));
            }
            for e in play(&mut b, &mut pos, V2::new(x, 0.0), 2.0) {
                if let BrainEvent::Telegraph { attack, secs, .. } = e {
                    assert!(secs >= 0.4, "{} {attack:?} {secs}", d.key);
                    seen.insert(attack as u8);
                }
            }
        }
        assert_eq!(
            seen.len(),
            d.ai.mini.as_ref().unwrap().moves.len(),
            "{}: {seen:?}",
            d.key
        );
    }
}

#[test]
fn left_alone_it_goes_home_whole_and_sleeps() {
    for d in champions() {
        let mut b = EnemyBrain::new(d, V2::ZERO, 10);
        let mut pos = V2::ZERO;
        b.take_hit_from(50, V2::new(40.0, 0.0));
        play(&mut b, &mut pos, V2::new(80.0, 0.0), 8.0);
        play(&mut b, &mut pos, V2::new(2000.0, 0.0), 20.0);
        assert!(asleep(&b), "{}: {:?}", d.key, b.mode);
        assert_eq!(b.hp, b.max_hp, "{}", d.key);
        assert!((pos.x - b.home.x).abs() < 12.0, "{}: at {}", d.key, pos.x);
    }
}

#[test]
fn a_zone_made_again_goes_on_from_the_wire() {
    for d in champions() {
        let mut b = EnemyBrain::new(d, V2::ZERO, 10);
        let mut pos = V2::ZERO;
        b.take_hit_from(1, V2::new(40.0, 0.0));
        for _ in 0..24 {
            play(&mut b, &mut pos, V2::new(70.0, 0.0), 0.37);
            let mut c = EnemyBrain::new(d, V2::ZERO, 10);
            c.hp = b.hp;
            c.facing = b.facing;
            c.restore(&b.wire());
            assert_eq!((c.mode, c.n, c.k, c.phase), (b.mode, b.n, b.k, b.phase));
            assert_eq!((c.w, c.spot, c.meter), (b.w, b.spot, b.meter));
            assert_eq!(danger(&c, pos), danger(&b, pos), "{}", d.key);
            assert_eq!(c.strike(pos), b.strike(pos), "{}", d.key);
            assert_eq!(
                c.sprite_anim(V2::ZERO),
                b.sprite_anim(V2::ZERO),
                "{}",
                d.key
            );
            assert_eq!(c.vulnerable(), b.vulnerable(), "{}", d.key);
            // (And it doesn't hang: it makes another move.)
            let mut p = pos;
            let ev = play(&mut c, &mut p, V2::new(70.0, 0.0), 14.0);
            assert!(
                ev.iter().any(|e| matches!(e, BrainEvent::Telegraph { .. })),
                "{} stuck in {:?} {:?}",
                d.key,
                b.mode,
                b.n
            );
        }
    }
}
