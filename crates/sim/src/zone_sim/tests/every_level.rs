use super::stage::*;
use crate::math::V2;
use crate::zone_sim::{Clock, From, Out};
use coop_protocol::{EntityState, PlayerId, Visitor};

/// `secs` in zone `id` with `n` players who run about in it (and fight).
fn run(id: &str, n: u32, secs: f32, mut each: impl FnMut(&mut Stage, &[EntityState])) -> Stage {
    let mut s = Stage::of(setup(id, From::Fresh, &Default::default()));
    let mut all = Vec::new();
    for i in 1..=n {
        s.z.enters(PlayerId(i), Visitor::default());
        // Here and there, near some foe each.
        let homes = &s.z.ground.spawners;
        let at = homes.get(i as usize * homes.len() / (n as usize + 1));
        all.push(Walker::new(i, at.map_or(s.z.zone.spawn, |(_, p)| *p)));
    }
    for i in 0..(secs / DT) as u32 {
        for w in &mut all {
            w.step(&mut s.z, true);
        }
        s.step();
        if i % 4 == 0 {
            let states = s.z.states(true);
            each(&mut s, &states);
        }
    }
    s
}

/// Everywhere, a minute long: nobody panics, no foe leaves the zone, nothing grows without end.
fn everywhere(n: u32) {
    let zones = every_zone();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|t| {
        for _ in 0..3 {
            t.spawn(|| {
                while let Some(z) =
                    zones.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let mut lost: std::collections::BTreeMap<u32, u32> = Default::default();
                    let s = run(z, n, 60.0, |s, states| {
                        let size = s.z.ground.size;
                        for e in states.iter().filter(|e| e.hp > 0) {
                            let p = V2::from_arr(e.pos);
                            assert!(p.x.is_finite() && p.y.is_finite(), "{z} e={}", e.id.0);
                            let out =
                                p.x < 0.0 || p.x > size.x || p.y < -16.0 || p.y > size.y + 64.0;
                            let t = lost.entry(e.id.0).or_default();
                            *t = if out { *t + 1 } else { 0 };
                            // (Bosses have moves up there: 2 s.)
                            assert!(*t < 40, "{z}: e={} kind {} is out at {p:?}", e.id.0, e.kind);
                        }
                        assert!(s.z.shots().len() < 400, "{z}");
                    });
                    assert!(s.said.len() < 60_000, "{z}: {}", s.said.len());
                }
            });
        }
    });
}

#[test]
fn a_minute_everywhere_alone() {
    everywhere(1);
}

#[test]
fn a_minute_everywhere_with_two() {
    everywhere(2);
}

#[test]
fn a_minute_everywhere_with_eight() {
    everywhere(8);
}

#[test]
fn a_minute_everywhere_in_the_dark() {
    for z in ["rootwound", "sough_arena", "false_harbour", "great_balance"] {
        let mut hooks = plain();
        hooks.no_rares = false;
        let mut s = Stage::of(crate::zone_sim::Setup {
            dusk: 3,
            ..setup(z, From::Fresh, &hooks)
        });
        s.enters(1, s.z.zone.spawn);
        let mut w = Walker::new(1, s.z.zone.spawn);
        for _ in 0..3600 {
            w.step(&mut s.z, true);
            s.step();
        }
    }
}

/// The same calls give the same zone, to the last bit.
#[test]
fn a_zone_runs_the_same_twice() {
    for (z, n) in [("rootwound", 3), ("great_balance", 2), ("false_harbour", 8)] {
        let play = || {
            let mut seen = Vec::new();
            let s = run(z, n, 40.0, |_, states| seen.push(states.to_vec()));
            (seen, s.said)
        };
        let ((a, said), (b, again)) = (play(), play());
        assert!(a == b, "{z}: other states");
        assert!(said == again, "{z}: other words");
        assert!(said.iter().any(|o| matches!(o, Out::Answer(..))));
    }
}

#[test]
fn a_step_of_nothing_or_no_number_is_none() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, V2::new(24.0, 24.0));
    s.step();
    let was = s.z.states(true);
    let clock = Clock::default();
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        s.z.tick(dt, clock);
    }
    let cycle = f64::NAN;
    s.z.tick(DT, Clock { cycle, ..clock });
    assert!(s.z.states(true) == was);
    // (A game that hung for an hour.)
    s.z.tick(3600.0, clock);
    assert!(s.z.states(true).iter().all(|e| e.pos[0].is_finite()));
}
