//! No closed gate can be bypassed, and the world opens act by act.
//!
//! Nothing here models jumps. An unlocked character climbs a bare wall without limit
//! (`height_is_never_a_barrier`) and has updrafts, pogo, dashes and knockback on top, so the only
//! safe bound is: the player can get to every position the body fits in that connects to where it
//! is through positions it fits in. Whatever that flood can't pass stays shut however movement is
//! tuned. It rests on these facts:
//! - the body is one 10x26 box (`nodes/player.rs`), and every way to move (run, dash, lunge,
//!   blink, knockback, reel, plunge) collides with rock and closed gates;
//! - a closed gate is only as tall as its collision box in `props.json`, less than its three cells;
//! - secret walls are air. One-way platforms, conveyors, crumbles, moving platforms and
//!   breakables are taken as air too, which can only find more ways, never fewer;
//! - rock and gates sit on even pixels and are far thicker than the 2 px lattice step.
//!
//! Joining an ally in a zone (`Arrival::Ally`) puts you next to them on purpose: not covered.
//!
//! A gate that is meant to have a way round says so in its level file, with a reason:
//! `// barrier-ok: <gate id> <reason>`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::enemy_ai::{enemy_def, kind_id};
use super::interact::{Candidate, Source};
use super::math::{Rect, V2};
use super::movement::{Contacts, Controller, MoveInput, MoveParams};
use super::reach::{BODY_H, BODY_W, Collider, par_map};
use super::world::{WorldDef, WorldProgress, ZONE_EXT};
use super::zone::{
    ExitDef, GateTrigger, ObjKind, TILE, ZoneDef, ZoneObject, latch_opens, room_cleared,
};
use crate::nodes::props::REACH;

/// Lattice step (px) of the flood.
const STEP: f32 = 2.0;

pub(super) fn godot_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot")
}

pub(super) fn world() -> &'static WorldDef {
    static W: OnceLock<WorldDef> = OnceLock::new();
    W.get_or_init(|| {
        WorldDef::load_dir(&godot_dir().join("levels")).unwrap_or_else(|e| panic!("{e:#?}"))
    })
}

/// Size of a closed gate's collision box, standing on its feet: the smallest of the gate sheets.
fn gate_size() -> V2 {
    static B: OnceLock<V2> = OnceLock::new();
    *B.get_or_init(|| {
        let src = std::fs::read_to_string(godot_dir().join("assets/props/props.json")).unwrap();
        let sheets: BTreeMap<String, serde_json::Value> = serde_json::from_str(&src).unwrap();
        let mut size = V2::new(f32::MAX, f32::MAX);
        for (k, s) in sheets {
            if k == "gate" || k.starts_with("gate_") {
                let [x, y, w, h]: [f32; 4] =
                    serde_json::from_value(s["collision"].clone()).unwrap();
                let feet: [f32; 2] = serde_json::from_value(s["anchor"].clone()).unwrap();
                assert_eq!(feet, [x + w / 2.0, y + h], "{k} stands on its feet");
                size = V2::new(size.x.min(w), size.y.min(h));
            }
        }
        assert!(size.x < f32::MAX, "no gate sheets in props.json");
        size
    })
}

pub(super) fn gates(z: &ZoneDef) -> Vec<&ZoneObject> {
    z.objects_of(|k| matches!(k, ObjKind::Gate(_))).collect()
}

/// Where the body fits: one flag per feet position on the lattice.
#[derive(Clone)]
pub(super) struct Space {
    w: usize,
    fits: Vec<bool>,
}

impl Space {
    pub(super) fn new(z: &ZoneDef) -> Self {
        let size = z.pixel_size();
        let w = (size.x / STEP) as usize + 1;
        // One row more than the map is tall, always blocked, so a flood never leaves the lattice.
        let h = (size.y / STEP) as usize + 2;
        let mut s = Self {
            w,
            fits: vec![true; w * h],
        };
        for y in -1..=z.height {
            let mut x = -1;
            while x <= z.width {
                let x0 = x;
                while x <= z.width && z.solid(x, y) {
                    x += 1;
                }
                if x > x0 {
                    let run = (x - x0) as f32 * TILE;
                    s.block(Rect::new(x0 as f32 * TILE, y as f32 * TILE, run, TILE));
                }
                x += 1;
            }
        }
        s
    }

    /// The lattice columns and rows strictly inside `x0..x1`, `y0..y1`.
    fn span(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> [std::ops::Range<usize>; 2] {
        let range = |a: f32, b: f32, n: usize| {
            let lo = ((a / STEP).floor() + 1.0).clamp(0.0, n as f32) as usize;
            lo..((b / STEP).ceil().clamp(0.0, n as f32) as usize).max(lo)
        };
        [
            range(x0, x1, self.w),
            range(y0, y1, self.fits.len() / self.w),
        ]
    }

    fn block(&mut self, r: Rect) {
        let half = BODY_W / 2.0;
        let (x1, y1) = (r.pos.x + r.size.x, r.pos.y + r.size.y);
        let [xs, ys] = self.span(r.pos.x - half, x1 + half, r.pos.y, y1 + BODY_H);
        for y in ys {
            self.fits[y * self.w + xs.start..y * self.w + xs.end].fill(false);
        }
    }

    pub(super) fn with_shut<'a>(&self, gates: impl IntoIterator<Item = &'a ZoneObject>) -> Self {
        let mut s = self.clone();
        for g in gates {
            s.block(Rect::from_feet(g.feet(), gate_size().x, gate_size().y));
        }
        s
    }

    pub(super) fn len(&self) -> usize {
        self.fits.len()
    }

    pub(super) fn at(&self, i: usize) -> V2 {
        V2::new((i % self.w) as f32 * STEP, (i / self.w) as f32 * STEP)
    }

    pub(super) fn index(&self, p: V2) -> usize {
        (p.y / STEP) as usize * self.w + (p.x / STEP) as usize
    }

    /// Every lattice position strictly inside `x0..x1`, `y0..y1`.
    fn inside(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> impl Iterator<Item = usize> {
        let ([xs, ys], w) = (self.span(x0, x1, y0, y1), self.w);
        ys.flat_map(move |y| xs.clone().map(move |x| y * w + x))
    }

    /// Positions right against gate `g` on its left (-1) or right (1), from the top down.
    fn beside(&self, g: &ZoneObject, side: f32) -> Vec<usize> {
        let (size, f) = (gate_size(), g.feet());
        let x = f.x + side * (size.x + BODY_W) / 2.0;
        self.inside(x - STEP, x + STEP, f.y - size.y, f.y + BODY_H)
            .filter(|i| self.fits[*i])
            .collect()
    }

    pub(super) fn flood(&self, seeds: impl IntoIterator<Item = usize>) -> Flood {
        let mut prev = vec![u32::MAX; self.fits.len()];
        let mut queue = Vec::new();
        for s in seeds {
            assert!(self.fits[s], "the body doesn't fit at {:?}", self.at(s));
            prev[s] = s as u32;
            queue.push(s);
        }
        let mut head = 0;
        while let Some(&i) = queue.get(head) {
            head += 1;
            // (The map's edge is blocked on every side.)
            for n in [i - 1, i + 1, i - self.w, i + self.w] {
                if self.fits[n] && prev[n] == u32::MAX {
                    prev[n] = i as u32;
                    queue.push(n);
                }
            }
        }
        Flood { prev }
    }
}

/// Every position reached, with the one it was reached from (itself for a seed).
#[derive(Default)]
pub(super) struct Flood {
    prev: Vec<u32>,
}

impl Flood {
    pub(super) fn has(&self, i: usize) -> bool {
        self.prev.get(i).is_some_and(|p| *p != u32::MAX)
    }

    /// From the seed to `i`.
    fn path(&self, mut i: usize) -> Vec<usize> {
        let mut out = vec![i];
        while self.prev[i] as usize != i {
            i = self.prev[i] as usize;
            out.push(i);
        }
        out.reverse();
        out
    }
}

/// The path as a few tiles: its ends, its highest point, where it crosses the gate's column and
/// some of what lies between.
fn show_path(s: &Space, path: &[usize], gate: &ZoneObject) -> String {
    let at = |k: usize| s.at(path[k]);
    let last = path.len() - 1;
    let top = (0..=last).min_by(|a, b| at(*a).y.total_cmp(&at(*b).y));
    let cross = (0..=last).find(|k| (at(*k).x - gate.feet().x).abs() < STEP);
    let mut keep: BTreeSet<usize> = (0..=6).map(|k| last * k / 6).collect();
    keep.extend(top.iter().chain(&cross));
    let mut out: Vec<String> = Vec::new();
    for k in keep {
        let p = at(k);
        let tile = format!("({},{})", (p.x / TILE) as i32, ((p.y - 1.0) / TILE) as i32);
        if out.last().is_none_or(|l| !l.starts_with(&tile)) {
            out.push(tile);
        }
        for (_, mark) in [(top, " highest"), (cross, " over the gate's column")]
            .iter()
            .filter(|(m, _)| *m == Some(k))
        {
            *out.last_mut().unwrap() += mark;
        }
    }
    out.join(" > ")
}

/// Everything wrong with the gates of one level file: ways round them that no `barrier-ok` line
/// allows, and `barrier-ok` lines that are stale or give no reason.
fn problems(src: &str) -> Vec<String> {
    let z = ZoneDef::parse(src).unwrap_or_else(|e| panic!("{e}"));
    let gates = gates(&z);
    let rock = Space::new(&z);
    let mut holes: BTreeMap<&str, String> = BTreeMap::new();
    for g in &gates {
        // A trial's lock opens all of its gates at once: together they are one barrier. Any other
        // gate has to hold on its own, with the rest open.
        let same = |o: &ZoneObject| match (&o.kind, &g.kind) {
            (ObjKind::Gate(GateTrigger::Trial(a)), ObjKind::Gate(GateTrigger::Trial(b))) => a == b,
            _ => o.id == g.id,
        };
        let s = rock.with_shut(gates.iter().copied().filter(|o| same(o)));
        let what = format!("{}: {} at {:?} {:?}", z.id, g.id, g.cell, g.kind);
        let (from, to) = (s.beside(g, -1.0), s.beside(g, 1.0));
        if from.is_empty() || to.is_empty() {
            holes.insert(
                &g.id,
                format!("{what}: no room to stand at one side, so it bars nothing"),
            );
            continue;
        }
        // (The path is shown from the floor when there is one from there.)
        let floor = s.flood(from.last().copied());
        let f = if floor.has(to[to.len() - 1]) {
            floor
        } else {
            s.flood(from)
        };
        if let Some(i) = to.into_iter().rev().find(|i| f.has(*i)) {
            let path = show_path(&s, &f.path(i), g);
            holes.insert(&g.id, format!("{what} has a way round while shut: {path}"));
        }
    }
    let mut out = Vec::new();
    for note in src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("// barrier-ok:"))
    {
        let (id, why) = note
            .trim()
            .split_once(char::is_whitespace)
            .unwrap_or((note.trim(), ""));
        if why.trim().is_empty() {
            out.push(format!("{}: `barrier-ok: {id}` gives no reason", z.id));
        }
        if holes.remove(id).is_none() {
            out.push(format!(
                "{}: `barrier-ok: {id}` names no gate with a way round",
                z.id
            ));
        }
    }
    out.extend(holes.into_values());
    out
}

/// Nothing a focus casts gets through a closed gate, in any level file: needles and coals flown and
/// a wisp steered straight at it, from both sides and at every height, never enter its three cells.
/// A small light may find the gap over a gate that is too low for a body (`one_tile` below), as an
/// arrow may; that opens nothing, because nothing that flies pulls a lever (`Blows::pulls`).
#[test]
fn casts_never_pass_a_closed_gate() {
    use super::magic::{Bolt, BoltStep, Tune, Wisp, magic};
    use super::stats::{CombatProfile, WeaponClass, base_stats};
    let try_gate = |z: &ZoneDef, g: &ZoneObject, side: f32| -> Option<usize> {
        let (cx, cy) = (
            (g.feet().x / TILE).floor() as i32,
            ((g.feet().y - 0.5) / TILE).floor() as i32,
        );
        let tile = |x: i32, y: i32| Rect::new(x as f32 * TILE, y as f32 * TILE, TILE, TILE);
        let mut solids: Vec<Rect> = (cy - 20..=cy + 20)
            .flat_map(|y| (cx - 20..=cx + 20).map(move |x| (x, y)))
            .filter(|(x, y)| z.solid(*x, *y))
            .map(|(x, y)| tile(x, y))
            .collect();
        // (As `ZoneProps::closed_gate_rects`.)
        solids.extend((0..3).map(|d| tile(cx, cy - d)));
        let gate = Rect::new(cx as f32 * TILE, (cy - 2) as f32 * TILE, TILE, 3.0 * TILE);
        let past = |p: V2| (p.x - gate.center().x) * side < 0.0;
        let to = V2::new(-side, 0.0);
        let mut flown = 0;
        for up in (6..46).step_by(4) {
            let from = V2::new(g.feet().x + side * 24.0, g.feet().y - up as f32);
            let start = Rect::new(from.x - 7.0, from.y - 7.0, 14.0, 14.0);
            if solids.iter().any(|s| s.intersects(&start)) {
                continue;
            }
            flown += 1;
            for class in WeaponClass::MAGIC {
                let d = &magic(class).unwrap().focus;
                let p = CombatProfile::new(&base_stats(), Some(class));
                let tune = Tune::new(class, &p, 1.0, 0.0);
                if let Some(mut b) = Bolt::new(class, from, to * d.speed, 1.7) {
                    while b.step(&solids, &[]) == BoltStep::Fly {
                        assert!(!past(b.f.pos), "{}: {class:?} through {}", z.id, g.id);
                    }
                    assert!(!past(b.f.pos), "{}: {class:?} through {}", z.id, g.id);
                    continue;
                }
                let mut w = Wisp::new(from, to, d, &tune);
                for _ in 0..120 {
                    w.step(Some(to), from, &[], &solids, d, &tune, 1.0 / 60.0);
                    assert!(!gate.contains(w.pos), "{}: a wisp in {}", z.id, g.id);
                    if past(w.pos) {
                        assert!(w.pos.y < gate.pos.y, "{}: a wisp past {}", z.id, g.id);
                        break;
                    }
                }
            }
        }
        (flown > 0).then_some(flown)
    };
    let files = level_files(&godot_dir().join("levels"));
    let tried: usize = par_map(&files, |f| {
        let z = ZoneDef::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
        let sides = |g: &ZoneObject| {
            [-1.0, 1.0]
                .into_iter()
                .filter(|s| try_gate(&z, g, *s).is_some())
                .count()
        };
        gates(&z).into_iter().map(sides).sum::<usize>()
    })
    .into_iter()
    .sum();
    assert!(tried > 40, "only {tried} sides of gates tried");
}

/// Levers answer to a hand and a swing; what flies only breaks pots.
#[test]
fn casts_and_shots_pull_no_lever() {
    let lever = Rect::from_feet(V2::new(100.0, 100.0), 12.0, 14.0);
    let over = [Rect::new(80.0, 70.0, 40.0, 40.0)];
    let flew = super::zone::Blows {
        swing: None,
        shots: &over,
    };
    assert!(flew.breaks(&lever) && !flew.pulls(&lever));
    let swung = super::zone::Blows {
        swing: Some(over[0]),
        shots: &[],
    };
    assert!(swung.breaks(&lever) && swung.pulls(&lever));
}

/// Every level file under `dir`, folders included.
pub(super) fn level_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(level_files(&p));
        } else if p.extension().is_some_and(|e| e == ZONE_EXT) {
            out.push(p);
        }
    }
    out
}

#[test]
fn closed_gates_have_no_way_round() {
    let files = level_files(&godot_dir().join("levels"));
    assert!(
        files.len() > world().zones.len(),
        "the trials and lodgings count too"
    );
    let mut bad: Vec<String> =
        par_map(&files, |f| problems(&std::fs::read_to_string(f).unwrap())).concat();
    bad.sort();
    assert!(
        bad.is_empty(),
        "{} problem(s) with gates:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_way_round_check_finds_holes() {
    // A room with a gate in the middle, under `rows` (the rest of the column is open).
    let zone = |head: &str, rows: &[&str]| {
        let grid = rows.join("\n");
        format!(
            "{head}\nzone t\nbiome ruins\nmap 0 0\nlegend G gate lever=L\ngrid\n\
             ###########\n{grid}\n#P.L.G....#\n###########\nend\n"
        )
    };
    const AIR: &str = "#.........#";
    const ROCK: &str = "#....#....#";
    let open = zone("", &[AIR, AIR, AIR, AIR, AIR, AIR]);
    let found = problems(&open);
    assert_eq!(found.len(), 1);
    for part in [
        "t/gate0",
        "(5, 7)",
        "Lever('L')",
        "highest",
        "over the gate's column",
    ] {
        assert!(found[0].contains(part), "{part}: {}", found[0]);
    }
    let sealed = zone("", &[ROCK, ROCK, ROCK, ROCK, AIR, AIR]);
    assert_eq!(problems(&sealed), [""; 0]);
    let one_tile = zone("", &[ROCK, ROCK, ROCK, AIR, AIR, AIR]);
    assert_eq!(problems(&one_tile), [""; 0], "22 px over the gate");
    let two_tiles = zone("", &[ROCK, ROCK, AIR, AIR, AIR, AIR]);
    assert_eq!(problems(&two_tiles).len(), 1, "38 px over the gate");
    let secret = zone("", &["#....?....#", "#....?....#", ROCK, ROCK, AIR, AIR]);
    assert_eq!(problems(&secret).len(), 1, "through the secret wall");

    // The annotation: only for a gate with a way round, and only with a reason.
    let ok = |level: &str, note: &str| problems(&format!("// barrier-ok: {note}\n{level}"));
    assert_eq!(ok(&open, "t/gate0 a shortcut, not a lock"), [""; 0]);
    assert!(ok(&open, "t/gate0")[0].contains("no reason"));
    assert!(ok(&sealed, "t/gate0 was open once")[0].contains("names no gate"));
    assert_eq!(ok(&open, "t/gate7 no such gate").len(), 2);
}

/// Why the flood ignores jump heights: with wall jumps a bare wall is no limit at all.
#[test]
fn height_is_never_a_barrier() {
    assert_eq!(crate::nodes::player::HURTBOX, V2::new(BODY_W, BODY_H));
    assert!(
        gate_size().y < 3.0 * TILE,
        "gates are lower than their cells"
    );
    let hall = format!("#{}#\n", ".".repeat(20)).repeat(40);
    let z = ZoneDef::parse(&format!(
        "zone t\nbiome ruins\nmap 0 0\ngrid\n{0}\n{hall}#{1}P#\n{0}\nend\n",
        "#".repeat(22),
        ".".repeat(19)
    ))
    .unwrap();
    let c = Collider::new(&z);
    let mut body = Controller::new(MoveParams {
        wall_jump: true,
        air_jumps: 1,
        air_dashes: 3,
        ..MoveParams::default()
    });
    let (mut x, mut feet, mut vel) = (z.spawn.x, z.spawn.y, V2::ZERO);
    let mut top = feet;
    for _ in 0..1800 {
        let on = Contacts {
            on_floor: c.on_floor(x, feet),
            wall: c.wall(x, feet),
        };
        let input = MoveInput {
            x: 1.0,
            jump_pressed: on.on_floor || (on.wall != 0 && vel.y >= 0.0),
            jump_held: true,
            // (Each wall jump gives the air dashes back.)
            dash_pressed: !on.on_floor && on.wall == 0 && vel.y > -200.0,
            ..MoveInput::default()
        };
        (vel, _) = body.step(1.0 / 60.0, &input, on, vel);
        (x, feet, vel) = c.slide(x, feet, vel * (1.0 / 60.0), vel);
        top = top.min(feet);
    }
    assert!(top < 4.0 * TILE, "climbed {} px of 640", z.spawn.y - top);
}

/// Reach boxes (relative to the feet) of the longest swings the game allows: charged, with the
/// weapon reach past its cap, in every direction. Lighter swings lie inside them.
fn longest_swings() -> &'static [Rect] {
    static S: OnceLock<Vec<Rect>> = OnceLock::new();
    S.get_or_init(|| {
        let mut out = Vec::new();
        for (x, up, down) in [
            (-1.0, false, false),
            (1.0, false, false),
            (1.0, true, false),
            (1.0, false, true),
        ] {
            let params = MoveParams {
                attack_reach: 99.0,
                ..MoveParams::default()
            };
            let mut c = Controller::new(params);
            let mut input = MoveInput {
                x,
                up,
                down,
                attack_held: true,
                ..MoveInput::default()
            };
            while !c.charged() {
                c.step(1.0 / 60.0, &input, Contacts::default(), V2::ZERO);
            }
            input.attack_held = false;
            c.step(1.0 / 60.0, &input, Contacts::default(), V2::ZERO);
            assert!(c.swing_heavy());
            out.push(c.attack_hitbox(V2::ZERO).expect("a live swing").0);
        }
        out
    })
}

/// From where, of the positions reached, a lever of `gate` can be pulled or struck. The game asks
/// for no line of sight: a swing reaches a lever through rock and closed gates. (Up doesn't: its
/// reach is shorter than a gate and two half bodies. Numbers as in `ZoneProps`.)
fn lever_worked(z: &ZoneDef, s: &Space, f: &Flood, ch: char) -> Option<usize> {
    z.objects
        .iter()
        .filter(|o| o.ch == ch && o.kind == ObjKind::Lever)
        .find_map(|l| {
            let (p, hit) = (l.feet(), Rect::from_feet(l.feet(), 12.0, 14.0));
            let pull = Candidate::new(Source::Prop, 0, p, REACH).vertical(24.0, 8.0);
            s.inside(p.x - 160.0, p.x + 160.0, p.y - 160.0, p.y + 160.0)
                .filter(|i| f.has(*i))
                .find(|i| {
                    let at = s.at(*i);
                    let strikes = |r: &Rect| {
                        Rect {
                            pos: r.pos + at,
                            ..*r
                        }
                        .intersects(&hit)
                    };
                    pull.in_reach(at) || longest_swings().iter().any(strikes)
                })
        })
}

/// The bosses in the order of the acts they close.
const BOSSES: [&str; 5] = [
    "colossus",
    "kilnwraith",
    "soughmother",
    "falselight",
    "counterpoise",
];

/// What each boss opens up: the zones before the first one falls, then those after each.
const ACTS: [&str; 5] = [
    "hub mossgate_walk sunken_belfry whisper_nook ivy_cistern rootwound hollow_drop \
     prism_chimney echo_pools geode_hollow glimmer_hall shardcrown_arena",
    "cinder_gate slag_galleries bellows_shaft ember_vault crucible_hall wraith_arena",
    "cinder_lift gale_stair windbreak_gallery chime_spires hollow_reliquary banner_bridges \
     breathing_hall sough_arena",
    "weeping_steps lantern_quay tidelocks wreckers_row pearl_cellar bell_deeps false_harbour",
    "loose_stair riggers_rest upside_row slack_lines assay_room long_plumb great_balance",
];

/// Zones entered before their act on purpose, never as far as their waypoint: (zone, reason).
const EARLY: [(&str, &str); 1] = [(
    "cinder_lift",
    "the landing behind the hub shows the way the lift will open; its gate only works from below",
)];

struct Entry {
    at: V2,
    /// The zone it was reached from, and through which of that zone's entries.
    from: Option<(String, usize)>,
    how: String,
}

/// What has been reached of one zone.
struct Visit<'a> {
    z: &'a ZoneDef,
    rock: Space,
    shut: Vec<&'a ZoneObject>,
    opened: Vec<&'a str>,
    entries: Vec<Entry>,
    reached: Flood,
}

impl<'a> Visit<'a> {
    /// Floods from every entry, opening what gates can be opened. `beaten`: `None` opens nothing.
    fn explore(&mut self, beaten: Option<&[&str]>) {
        loop {
            let s = self.rock.with_shut(self.shut.iter().copied());
            self.reached = s.flood(self.entries.iter().map(|e| s.index(e.at)));
            let boss = self.z.enemy_spawners().into_iter().map(|(e, _)| e.kind);
            let boss = boss
                .into_iter()
                .find(|k| kind_id(k).is_some_and(|k| enemy_def(k).is_boss()));
            let opens = |g: &ZoneObject| {
                let Some(beaten) = beaten else { return false };
                match (&g.kind, &boss) {
                    (ObjKind::Gate(GateTrigger::Lever(c)), _) => {
                        lever_worked(self.z, &s, &self.reached, *c).is_some()
                    }
                    (ObjKind::Gate(GateTrigger::Boss), _) => true,
                    (ObjKind::Gate(GateTrigger::Clear), Some(b)) => beaten.contains(&b.as_str()),
                    // Generous: whoever gets to either side of a room's gate gets it open.
                    _ => [-1.0, 1.0]
                        .iter()
                        .any(|d| s.beside(g, *d).iter().any(|i| self.reached.has(*i))),
                }
            };
            let (open, shut): (Vec<_>, Vec<_>) = self.shut.iter().copied().partition(|g| opens(g));
            if open.is_empty() {
                return;
            }
            self.opened.extend(open.iter().map(|g| g.id.as_str()));
            self.shut = shut;
        }
    }

    /// The entry that gets to exit `e` (the way the game tests it), if one does.
    fn leaves_by(&self, e: &ExitDef) -> Option<usize> {
        let i = e.cells.iter().find_map(|(x, y)| {
            let (x, y) = (*x as f32 * TILE, *y as f32 * TILE);
            // Feet well below the cell's bottom: the test is on the body's middle.
            self.rock
                .inside(x - 1.0, x + TILE, y, y + 2.0 * TILE)
                .filter(|i| self.reached.has(*i))
                .find(|i| {
                    let hit = self.z.exit_for_feet(self.rock.at(*i));
                    hit.is_some_and(|h| h.digit == e.digit)
                })
        })?;
        let seed = self.rock.at(self.reached.path(i)[0]);
        self.entries.iter().position(|n| n.at == seed)
    }
}

/// Walks the world as a new character who has beaten `beaten` (`None`: with every gate shut for
/// good, boss gates too). Quitting and coming back is a way to move as well.
fn walk<'a>(w: &'a WorldDef, beaten: Option<&[&str]>) -> BTreeMap<String, Visit<'a>> {
    let mut seen: BTreeMap<String, Visit> = BTreeMap::new();
    let start = Entry {
        at: w.zones[&w.start].spawn,
        from: None,
        how: "a new character".into(),
    };
    let mut todo = VecDeque::from([(w.start.clone(), start)]);
    loop {
        while let Some((id, entry)) = todo.pop_front() {
            let z = &w.zones[&id];
            let v = seen.entry(id.clone()).or_insert_with(|| Visit {
                z,
                rock: Space::new(z),
                shut: gates(z),
                opened: Vec::new(),
                entries: Vec::new(),
                reached: Flood::default(),
            });
            if v.reached.has(v.rock.index(entry.at)) {
                continue;
            }
            v.entries.push(entry);
            v.explore(beaten);
            for e in &z.exits {
                if let Some(n) = v.leaves_by(e) {
                    let at = w.zones[&e.target_zone].exit(e.target_exit).unwrap().arrival;
                    let how = format!("by exit {} of {id}", e.digit);
                    todo.push_back((
                        e.target_zone.clone(),
                        Entry {
                            at,
                            from: Some((id.clone(), n)),
                            how,
                        },
                    ));
                }
            }
        }
        let progress = WorldProgress {
            discovered: seen.keys().cloned().collect(),
            ..WorldProgress::default()
        };
        for (id, v) in &seen {
            let exit = progress.resume_exit(v.z).and_then(|d| v.z.exit(d));
            let at = exit.map_or(v.z.spawn, |e| e.arrival);
            if !v.reached.has(v.rock.index(at)) {
                let how = "by quitting there and coming back".to_owned();
                todo.push_back((
                    id.clone(),
                    Entry {
                        at,
                        from: Some((id.clone(), 0)),
                        how,
                    },
                ));
            }
        }
        if todo.is_empty() {
            return seen;
        }
    }
}

/// How entry `n` of zone `id` was come by, from the start of the world on.
fn chain(seen: &BTreeMap<String, Visit>, id: &str, n: usize) -> String {
    let mut out = Vec::new();
    let mut at = Some((id.to_owned(), n));
    while let Some((id, n)) = at {
        let v = &seen[&id];
        let mut line = format!("{id} {}", v.entries[n].how);
        if !v.opened.is_empty() {
            line += &format!(" [opened {}]", v.opened.join(", "));
        }
        out.push(line);
        at = v.entries[n].from.clone();
    }
    out.reverse();
    out.join(" > ")
}

#[test]
fn the_world_opens_act_by_act() {
    let w = world();
    let mut bad: Vec<String> = par_map(&[0, 1, 2, 3, 4], |k: &usize| {
        let mut bad = Vec::new();
        let seen = walk(w, Some(&BOSSES[..*k]));
        let due: BTreeSet<&str> = ACTS[..=*k]
            .iter()
            .flat_map(|a| a.split_whitespace())
            .collect();
        for (id, v) in seen.iter().filter(|(id, _)| !due.contains(id.as_str())) {
            let past =
                v.z.waypoint()
                    .is_none_or(|p| v.reached.has(v.rock.index(p.feet())));
            if EARLY.iter().any(|(e, _)| e == id) && !past {
                continue;
            }
            let ways: Vec<String> = (0..v.entries.len()).map(|n| chain(&seen, id, n)).collect();
            bad.push(format!(
                "{k} bosses down: {id} too early:\n  {}",
                ways.join("\n  ")
            ));
        }
        for id in due.iter().filter(|id| !seen.contains_key(**id)) {
            bad.push(format!("{k} bosses down: {id} can't be reached"));
        }
        for (id, _) in EARLY.iter().filter(|_| *k == 0) {
            if !seen.contains_key(*id) {
                bad.push(format!(
                    "{id} is no longer entered early: drop it from `EARLY`"
                ));
            }
        }
        bad
    })
    .concat();
    bad.sort();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(
        ACTS.join(" ").split_whitespace().count(),
        w.zones.len(),
        "every zone belongs to an act"
    );
}

#[test]
fn with_every_barrier_shut() {
    let seen = walk(world(), None);
    let got: Vec<&str> = seen.keys().map(String::as_str).collect();
    assert_eq!(
        got.join(" "),
        "cinder_lift glimmer_hall hollow_drop hub ivy_cistern mossgate_walk rootwound \
         shardcrown_arena sunken_belfry whisper_nook"
    );
}

/// From which exits the lever of each lever gate can be worked while the gate is shut.
#[test]
fn levers_are_only_worked_from_the_side_they_are_meant_for() {
    let mut got = Vec::new();
    for z in world().zones.values() {
        for g in gates(z) {
            let ObjKind::Gate(GateTrigger::Lever(ch)) = g.kind else {
                continue;
            };
            let s = Space::new(z).with_shut([g]);
            let (mut can, mut cannot) = (String::new(), String::new());
            for e in &z.exits {
                let f = s.flood([s.index(e.arrival)]);
                let worked = lever_worked(z, &s, &f, ch).is_some();
                if worked { &mut can } else { &mut cannot }.push(e.digit);
            }
            got.push((g.id.as_str(), can, cannot));
        }
    }
    let got: Vec<_> = got
        .iter()
        .map(|(g, a, b)| (*g, a.as_str(), b.as_str()))
        .collect();
    // (gate, exits it can be opened from, exits it can't)
    let meant = [
        ("cinder_lift/gate0", "13", "2"),
        // These two bar a dead end, not a way through.
        ("ivy_cistern/gate0", "1", ""),
        ("mossgate_walk/gate0", "12", ""),
        // A lever on each side.
        ("slag_galleries/gate0", "12", ""),
        ("tidelocks/gate0", "12", ""),
    ];
    assert_eq!(got, meant);
}

/// Gates shut again in a new session, which may start on either side: whoever stands at a room
/// gate, past the foes it waits for, must get out (`latch`).
#[test]
fn room_gates_shut_nobody_in() {
    let mut stuck = Vec::new();
    for z in world().zones.values() {
        for g in gates(z) {
            let ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) = g.kind else {
                continue;
            };
            let foes: Vec<(V2, bool)> = z
                .enemy_spawners()
                .iter()
                .filter(|(e, _)| !e.summon)
                .map(|(_, home)| (*home, true))
                .collect();
            let s = Space::new(z).with_shut([g]);
            for side in [-1.0, 1.0] {
                let f = s.flood(s.beside(g, side));
                let counts = |h: V2| {
                    !room_cleared(g.feet(), n, &[(h, true)]) && {
                        room_cleared(g.feet(), n, &[(h, false)])
                    }
                };
                let foe_here = |h: V2| {
                    s.inside(h.x - TILE, h.x + TILE, h.y - TILE, h.y + TILE)
                        .any(|i| f.has(i))
                };
                let fight = foes.iter().any(|(h, _)| counts(*h) && foe_here(*h));
                let at = g.feet() + V2::new(side * 17.0, 0.0);
                let latch = matches!(g.kind, ObjKind::Gate(GateTrigger::RoomLatch(_)))
                    && latch_opens(g.feet(), at, n, &foes);
                if !fight && !latch {
                    stuck.push(format!("{} {} from side {side}", z.id, g.id));
                }
            }
        }
    }
    assert!(stuck.is_empty(), "no way to open: {stuck:#?}");
}
