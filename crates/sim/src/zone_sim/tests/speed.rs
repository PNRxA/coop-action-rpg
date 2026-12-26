use super::stage::*;
use crate::zone_sim::{Clock, From};
use coop_protocol::{PlayerId, Visitor};
use std::time::Instant;

/// `cargo test --release -p coop-sim zone_sim -- --ignored --nocapture a_tick_costs`
#[test]
#[ignore = "a measurement"]
fn a_tick_costs() {
    let mut rows = Vec::new();
    for id in every_zone() {
        let mut s = Stage::of(setup(&id, From::Fresh, &Default::default()));
        let mut all = Vec::new();
        for i in 1..=8u32 {
            s.z.enters(PlayerId(i), Visitor::default());
            let homes = &s.z.ground.spawners;
            let at = homes.get(i as usize * homes.len() / 9);
            all.push(Walker::new(i, at.map_or(s.z.zone.spawn, |(_, p)| *p)));
        }
        let mut times = Vec::new();
        for n in 0..3600u32 {
            // (At 20 Hz, as they come in.)
            for w in &mut all {
                w.step(&mut s.z, false);
            }
            let cycle = f64::from(n) * f64::from(DT);
            let t = Instant::now();
            s.z.tick(DT, Clock { cycle, unix: 0 });
            times.push(t.elapsed().as_nanos() as u64);
            s.z.take_out();
        }
        let t = Instant::now();
        for _ in 0..100 {
            std::hint::black_box(s.z.states(true));
        }
        let states = t.elapsed().as_nanos() as u64 / 100;
        times.sort_unstable();
        let mean = times.iter().sum::<u64>() / times.len() as u64;
        let at = |p: usize| times[times.len() * p / 1000];
        rows.push((mean, at(500), at(990), at(999), states, s.up(), id));
    }
    rows.sort_unstable_by(|a, b| b.cmp(a));
    println!("ns/tick: mean, median, 99 %, 99.9 %, a snapshot; foes up; zone");
    for (mean, med, p99, p999, st, up, id) in rows {
        println!("{mean:>8} {med:>8} {p99:>8} {p999:>8} {st:>7} {up:>4}  {id}");
    }
}
