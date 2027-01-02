//! Afterlit bosses: what holds for every one of them and every move of their own.

use super::afterlit::{marked, own, striking};
use super::*;
use crate::sheet::{SheetManifest, parse_manifest};

const DT: f32 = 1.0 / 60.0;

fn sheets() -> SheetManifest {
    let json = include_str!("../../../../godot/assets/enemies/enemies.json");
    parse_manifest(json).unwrap().0
}

fn all() -> impl Iterator<Item = &'static EnemyDef> {
    catalog().kinds.iter().filter(|k| k.remembers.is_some())
}

/// `def` awake in phase `p`, someone at `at`, its next move the own one `name`.
fn at_it(def: &'static EnemyDef, p: u8, name: &str, at: V2) -> EnemyBrain {
    let mut b = EnemyBrain::new(def, V2::ZERO, 1);
    b.phase = p;
    b.facing = if at.x < 0.0 { -1 } else { 1 };
    let turn = def.ai.boss.patterns[usize::from(p - 1)]
        .iter()
        .position(|a| a.trim_end_matches('+') == name);
    b.r = turn.unwrap() as u8;
    b
}

struct Run {
    /// (seconds since the move was chosen, box) while a blow is live.
    blows: Vec<(f32, Rect)>,
    /// (when it begins to hurt, until when, its box).
    spots: Vec<(f32, f32, Rect)>,
    windup: f32,
    frames: Vec<u32>,
    secs: f32,
    strip: Option<(f32, f32)>,
}

fn run(mut b: EnemyBrain, name: &str, at: V2) -> Run {
    let sheets = sheets();
    let sheet = &sheets[&b.def.sprite];
    let mut out = Run {
        blows: Vec::new(),
        spots: Vec::new(),
        windup: 0.0,
        frames: Vec::new(),
        secs: 0.0,
        strip: None,
    };
    let up = if b.def.ai.boss.style == "sough" {
        b.def.ai.boss.hover
    } else {
        0.0
    };
    let (mut pos, mut vel) = (V2::new(0.0, -up), V2::ZERO);
    for _ in 0..900 {
        let targets = [at];
        let mut s = Sense::new(DT, pos, &targets);
        s.vel = vel;
        s.on_floor = true;
        let d = b.tick(&s);
        vel = V2::new(d.vx, d.vy.unwrap_or(0.0));
        pos += vel * DT;
        out.secs += DT;
        for e in std::mem::take(&mut b.events) {
            match e {
                BrainEvent::Telegraph { attack, secs, .. } => {
                    assert_eq!((attack.name(), out.windup), (name, 0.0));
                    out.windup = secs;
                }
                BrainEvent::Fire {
                    kind, pos, delay, ..
                } => {
                    let p = projectile_def(kind).unwrap();
                    let [w, h] = p.size;
                    let r = Rect::new(pos.x - w / 2.0, pos.y - h, w, h);
                    let from = out.secs + delay;
                    out.spots.push((from, from + p.life, r));
                }
                _ => {}
            }
        }
        out.strip = out.strip.or(marked(&b));
        if let Some((r, _, _)) = b.strike(pos) {
            out.blows.push((out.secs, r));
        }
        if striking(&b).is_some() {
            let f = pose::clip(&b).frame(&sheet.animations[name], 0.0);
            if out.frames.last() != Some(&f) {
                out.frames.push(f);
            }
        }
        if b.mode == Mode::Recover {
            return out;
        }
    }
    panic!("{}: {name} never ends", b.def.key);
}

fn moves() -> Vec<(&'static EnemyDef, u8, &'static str)> {
    let mut v = Vec::new();
    for def in all() {
        for (i, p) in def.ai.boss.patterns.iter().enumerate() {
            for m in &def.ai.boss.own {
                if p.iter().any(|a| a.trim_end_matches('+') == m.name) {
                    v.push((def, i as u8 + 1, m.name.as_str()));
                }
            }
        }
    }
    v
}

#[test]
fn they_are_the_ones_they_remember_and_no_longer_bars() {
    for d in all() {
        let of = catalog().by_name(d.remembers.as_deref().unwrap()).unwrap();
        assert!(
            of.is_boss() && d.is_boss() && d.aliases.is_empty(),
            "{}",
            d.key
        );
        assert_eq!(d.counts_as(), of.key);
        assert_eq!(
            (d.size, d.xp, d.loot_rolls),
            (of.size, of.xp, of.loot_rolls)
        );
        assert!(d.hp <= of.hp, "{}: a new fight, not a longer bar", d.key);
        assert_ne!(d.sprite, of.sprite);
        assert!(d.ai.boss.own.len() >= 2, "{}", d.key);
        // Each of its moves is known from early on and comes in every later phase.
        for m in &d.ai.boss.own {
            let knows = |p: &Vec<String>| p.iter().any(|a| a.trim_end_matches('+') == m.name);
            assert!(knows(&d.ai.boss.patterns[2]), "{}: {}", d.key, m.name);
        }
    }
}

/// Every frame that was drawn is shown, in order, and the blow lands when it is drawn.
#[test]
fn every_strike_shows_all_its_frames() {
    let sheets = sheets();
    for (def, p, name) in moves() {
        let at = V2::new(80.0, 0.0);
        let r = run(at_it(def, p, name, at), name, at);
        let a = &sheets[&def.sprite].animations[name];
        let want: Vec<u32> = (0..a.frames).collect();
        assert_eq!(r.frames, want, "{} {name}", def.key);
        let m = own(def, AttackId::from_name(name)).unwrap();
        assert_eq!(m.beats.len() as u32, a.frames);
        assert!(m.beats.windows(2).all(|w| w[0] < w[1]) && *m.beats.last().unwrap() < m.time);
        for h in &m.hits {
            assert!(
                m.beats.contains(&h.from),
                "{} {name}: a blow between frames",
                def.key
            );
        }
    }
}

/// Nothing hurts before its warning was long enough, and every blow marks the floor.
#[test]
fn every_blow_is_told_in_time() {
    for (def, p, name) in moves() {
        for x in [80.0, -80.0] {
            let at = V2::new(x, 0.0);
            let r = run(at_it(def, p, name, at), name, at);
            let who = format!("{} {name} p{p}", def.key);
            assert!((0.6..=1.2).contains(&r.windup), "{who}: {}", r.windup);
            assert!(
                !r.blows.is_empty() || !r.spots.is_empty(),
                "{who}: does nothing"
            );
            assert!(r.blows.iter().all(|b| b.0 >= r.windup), "{who}");
            if let Some(b) = r.blows.first() {
                let (mid, w) = r.strip.unwrap_or_else(|| panic!("{who}: no mark"));
                let (lo, hi) = (b.1.pos.x, b.1.pos.x + b.1.size.x);
                // (It may take a step into it.)
                assert!(
                    mid - w / 2.0 <= lo + 30.0 && mid + w / 2.0 >= hi - 30.0,
                    "{who}"
                );
            }
        }
    }
}

/// A spot or three for each of a few, one for each in a crowd: there is always floor left to stand on.
#[test]
fn a_crowd_is_not_covered_with_spots() {
    for (def, p, name) in moves() {
        let m = own(def, AttackId::from_name(name)).unwrap();
        for f in m
            .fires
            .iter()
            .filter(|f| f.on == super::afterlit::From::Players)
        {
            for n in [1, 3, 4, 8] {
                let at: Vec<V2> = (0..n).map(|i| V2::new(i as f32 * 12.0, 0.0)).collect();
                let mut b = at_it(def, p, name, at[0]);
                let mut spots = 0;
                for _ in 0..600 {
                    b.tick(&Sense::new(DT, V2::ZERO, &at));
                    let it = projectile_id(&f.proj);
                    let mine =
                        |e: &BrainEvent| matches!(e, BrainEvent::Fire { kind, .. } if *kind == it);
                    spots += b.events.iter().filter(|e| mine(e)).count();
                    b.events.clear();
                    if b.mode == Mode::Recover {
                        break;
                    }
                }
                let each = if n > 3 || f.phase > p { 1 } else { f.xs.len() };
                let want = if f.phase > p { 0 } else { n * each };
                assert_eq!(spots, want, "{} {name} p{p}, {n} players", def.key);
            }
        }
    }
}
