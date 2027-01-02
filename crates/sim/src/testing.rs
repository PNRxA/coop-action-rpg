//! What tests of the clock share, and the tests that hold for everything that runs on it.
//!
//! The clock is Unix time on a server and in the game, and small only in bots and tests. An `f32` of today's steps by
//! 128 s: what keeps one is right in every test on a small clock and wrong for every player. So tests begin at
//! [`TODAY`].

use crate::daylight::{Daylight, Way};
use crate::math::V2;
use crate::terrain::platform_at;
use crate::zone::ObjKind;
use crate::{tide, weight, wind};

/// A round second of our days (2027), and the same place as 0 in every cycle whose length divides it.
pub const TODAY: f64 = 1_800_000_000.0;

/// Everything of every level that turns with the clock is today where it was in the first turns since 1970.
#[test]
fn what_runs_on_the_clock_runs_today() {
    let c = crate::content::Content::built_in();
    let mut seen = [0u32; 5];
    let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() < 0.05, "{what}: {a} {b}");
    // The same moment of a turn, then and now.
    let then_now = |period: f64| {
        let turns = (TODAY / period).round() * period;
        (0..40).map(move |i| {
            let t = period * (f64::from(i) + 0.37) / 40.0;
            (t, turns + t)
        })
    };
    for z in c.world.zones.values() {
        for t in tide::tides(z).iter().filter(|t| !t.is_still()) {
            for (a, b) in then_now(t.period) {
                seen[0] += 1;
                near(t.surface_y(a, 0.0), t.surface_y(b, 0.0), &z.id);
            }
        }
        for h in weight::hollows(z).iter().filter(|h| h.turns()) {
            let x = h.area.center().x;
            for (a, b) in then_now(h.period) {
                seen[1] += 1;
                near(h.weight(x, a, None), h.weight(x, b, None), &z.id);
            }
        }
        for o in &z.objects {
            if let (Some(w), ObjKind::Gust { period, .. } | ObjKind::Updraft { period, .. }) =
                (wind::current_of(o), &o.kind)
                && *period > 0.0
            {
                let p = w.area.center();
                for (a, b) in then_now(f64::from(*period)) {
                    seen[2] += 1;
                    assert_eq!(w.stage(a), w.stage(b), "{}", o.id);
                    assert_eq!(w.air_at(p, a), w.air_at(p, b), "{}", o.id);
                }
            }
            if let ObjKind::Platform { dx, dy, speed } = &o.kind {
                let to = V2::new(*dx, *dy) * crate::zone::TILE;
                let period = f64::from(2.0 * to.length() / speed.max(1.0)).max(1.0);
                for (a, b) in then_now(period) {
                    seen[3] += 1;
                    let at = |t| platform_at(V2::ZERO, to, period, t);
                    near((at(a) - at(b)).length(), 0.0, &o.id);
                }
            }
        }
        let mut d = Daylight::new(z);
        let periods: Vec<f64> = (d.lights().iter())
            .filter_map(|l| match l.way {
                Way::Clocked { period, .. } | Way::Sweeping { period, .. } => Some(period),
                _ => None,
            })
            .collect();
        for (i, l) in d.lights().to_vec().into_iter().enumerate() {
            let (Way::Clocked { period, .. } | Way::Sweeping { period, .. }) = l.way else {
                continue;
            };
            for (a, b) in then_now(period) {
                seen[4] += 1;
                near(l.shift(a), l.shift(b), &z.id);
                d.set_clock(a);
                let left = d.light_left(i);
                d.set_clock(b);
                assert!(
                    left == d.light_left(i) || (left - d.light_left(i)).abs() < 1e-3,
                    "{}",
                    z.id
                );
            }
        }
        assert!(periods.iter().all(|p| *p > 0.0));
    }
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}

/// What a cast at the end of `s` casts: a name or a bracket with all that hangs on it.
fn before(s: &str) -> &str {
    let (mut depth, mut from) = (0, s.len());
    for (i, c) in s.char_indices().rev() {
        match c {
            ')' | ']' => depth += 1,
            '(' | '[' if depth == 0 => break,
            '(' | '[' => depth -= 1,
            _ if depth > 0 || c.is_alphanumeric() || "_.:".contains(c) => {}
            _ => break,
        }
        from = i;
    }
    &s[from..]
}

/// Nobody puts the clock into an `f32` but what is left of it after a turn (or a wave of it).
#[test]
fn no_clock_is_kept_in_an_f32() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut dirs: Vec<_> = ["sim", "client", "server", "protocol"]
        .map(|c| root.join(c).join("src"))
        .into();
    let mut files = 0;
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            if p.extension().is_none_or(|e| e != "rs") || p.ends_with("sim/src/testing.rs") {
                continue;
            }
            files += 1;
            let text = std::fs::read_to_string(&p).unwrap();
            // (By statement: a long one is broken over lines.)
            for s in text.split([';', '{', '}']) {
                let s: String = s
                    .lines()
                    .map(|l| l.split("//").next().unwrap_or(""))
                    .collect();
                for (at, _) in s.match_indices(" as f32") {
                    let cast = before(&s[..at]);
                    let clock = ["clock", "cycle", "unix", "server_now()", "now_secs()"]
                        .iter()
                        .any(|w| cast.contains(w));
                    let turned = [
                        "rem_euclid",
                        "%",
                        ".sin()",
                        ".cos()",
                        " - ",
                        "stays(",
                        ".wait(",
                    ]
                    .iter()
                    .any(|w| cast.contains(w));
                    assert!(!clock || turned, "{}: {cast} as f32", p.display());
                }
            }
        }
    }
    assert!(files > 200, "{files}");
}
