//! Foes stay in their zone: the Stonehorn that fell out of Rootwound Terrace, the same for every foe
//! of every zone with a shaft in its floor, and where all of them stand.

use super::super::catalog;
use super::*;
use crate::logic::level::Level;
use crate::logic::math::Rect;
use crate::logic::world::WorldDef;
use crate::logic::zone::ZoneDef;

const DT: f32 = 1.0 / 60.0;

fn world() -> WorldDef {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    WorldDef::load_dir(&dir).unwrap()
}

/// Every zone: the world's, the Lantern Trials' and the lodging.
fn zones() -> Vec<ZoneDef> {
    let levels = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let mut all: Vec<ZoneDef> = world().zones.into_values().collect();
    for dir in ["trials", "lodgings"] {
        for f in std::fs::read_dir(levels.join(dir)).unwrap() {
            let src = std::fs::read_to_string(f.unwrap().path()).unwrap();
            all.push(ZoneDef::parse(&src).unwrap());
        }
    }
    all
}

fn bounds(l: &Level) -> Bounds<'_> {
    Bounds {
        ground: Footing {
            solids: &l.solids,
            platforms: &l.platforms,
            gates: &[],
            span: (TILE, l.pixel_size().x - TILE),
        },
        deepest: &l.deepest,
        height: l.pixel_size().y,
    }
}

fn brain(kind: &str, home: V2) -> EnemyBrain {
    let d = catalog().by_name(kind).unwrap();
    EnemyBrain::new(d, home, 5)
}

/// Rootwound Terrace: its floor, the Stonehorn's place on it, the rim of the shaft down to the Prism
/// Chimney and the middle of the thorn pit.
const FLOOR: f32 = 23.0 * TILE;
const HOME: f32 = 50.5 * TILE;
const RIM: f32 = 72.0 * TILE;
const PIT: f32 = 38.0 * TILE;

/// A foe's body among rectangles, moved the way its node moves it.
struct Body<'a> {
    z: Bounds<'a>,
    pos: V2,
    vel: V2,
    knock: V2,
    on_floor: bool,
    wall: i8,
    keep: Keep,
    /// Kept from the brink (off: how it was).
    held: bool,
    brought: Vec<Lost>,
}

impl<'a> Body<'a> {
    fn at(z: Bounds<'a>, pos: V2) -> Self {
        Self {
            z,
            pos,
            vel: V2::ZERO,
            knock: V2::ZERO,
            on_floor: true,
            wall: 0,
            keep: Keep::default(),
            held: true,
            brought: Vec::new(),
        }
    }

    fn walls(&self, body: &Rect) -> Option<Rect> {
        let f = &self.z.ground;
        f.solids
            .iter()
            .chain(f.gates)
            .find(|r| r.intersects(body))
            .copied()
    }

    /// No floor in front of its feet, as the node feels for it.
    fn ledge(&self, b: &EnemyBrain) -> bool {
        let w = b.size().x;
        let x = self.pos.x + f32::from(b.facing) * (w / 2.0 + 3.0);
        let probe = Rect::new(x - w / 2.0, self.pos.y - 2.0, w, 10.0);
        let f = &self.z.ground;
        !f.solids
            .iter()
            .chain(f.platforms)
            .any(|r| r.intersects(&probe))
    }

    fn step(&mut self, b: &mut EnemyBrain, targets: &[V2]) {
        let size = b.size();
        let mut s = Sense::new(DT, self.pos, targets);
        s.vel = self.vel;
        s.on_floor = self.on_floor;
        s.wall = self.wall;
        s.ledge = self.on_floor && self.ledge(b);
        s.footing = Some(self.z.ground);
        if let Some(why) = self.keep.tick(b, &self.z, &s) {
            self.brought.push(why);
            b.brought_home();
            (self.pos, self.vel, self.knock) = (b.home, V2::ZERO, V2::ZERO);
            return;
        }
        let d = b.tick(&s);
        b.events.clear();
        if let Some(p) = d.snap {
            self.pos = p;
            self.vel = V2::ZERO;
        }
        self.vel.x = d.vx;
        if let Some(vy) = d.vy {
            self.vel.y = vy;
        }
        let struck = self.knock != V2::ZERO;
        let legs = self.keep.legs(d.vy, self.on_floor, struck);
        if struck {
            self.vel = std::mem::replace(&mut self.knock, V2::ZERO);
        }
        if d.gravity {
            self.vel.y = (self.vel.y + GRAVITY * DT).min(FALL);
            if self.held
                && let Some(vx) = brink(&self.z, self.pos, self.vel, size, legs, DT)
            {
                self.vel.x = vx;
            }
        }
        self.slide(size);
    }

    fn slide(&mut self, size: V2) {
        let half = size.x / 2.0;
        let body = |p: V2| Rect::from_feet(p - V2::new(0.0, 0.05), size.x, size.y - 0.1);
        self.wall = 0;
        let to = V2::new(self.pos.x + self.vel.x * DT, self.pos.y);
        if let Some(r) = self.walls(&body(to)) {
            self.wall = if self.vel.x > 0.0 { 1 } else { -1 };
            let x = if self.wall > 0 {
                (r.pos.x - half - 0.01).max(self.pos.x)
            } else {
                (r.pos.x + r.size.x + half + 0.01).min(self.pos.x)
            };
            self.pos.x = x;
            self.vel.x = 0.0;
        } else {
            self.pos.x = to.x;
        }
        let to = self.pos.y + self.vel.y * DT;
        self.on_floor = false;
        let over =
            |r: &&Rect| self.pos.x + half > r.pos.x && self.pos.x - half < r.pos.x + r.size.x;
        let f = &self.z.ground;
        let floor = f
            .solids
            .iter()
            .chain(f.platforms)
            .filter(over)
            .map(|r| r.pos.y)
            .filter(|y| *y >= self.pos.y - 0.5 && *y <= to)
            .min_by(f32::total_cmp);
        if let Some(y) = floor.filter(|_| self.vel.y >= 0.0) {
            (self.pos.y, self.vel.y, self.on_floor) = (y, 0.0, true);
        } else if self.vel.y < 0.0 && self.walls(&body(V2::new(self.pos.x, to))).is_some() {
            self.vel.y = 0.0;
        } else {
            self.pos.y = to;
        }
        let (lo, hi) = f.span;
        if self.pos.x - half < lo || self.pos.x + half > hi {
            self.wall = if self.pos.x - half < lo { -1 } else { 1 };
            self.pos.x = self.pos.x.clamp(lo + half, hi - half);
        }
    }
}

/// What a heavy critical blow from the side does to a poised foe: a quarter of its push, and off the
/// ground.
const HEAVY: V2 = V2 {
    x: 150.0 * 1.7 * 1.4 * 0.25,
    y: -90.0 * 1.7 * 1.4 * 0.25,
};

/// The Stonehorn of Rootwound Terrace, its gate open, charges from `off` px before the rim of the
/// shaft down to the Prism Chimney, and is struck `struck` px before it. Its ways, and how low it got.
fn charge(l: &Level, held: bool, off: f32, struck: Option<f32>) -> (Vec<(V2, Mode)>, f32) {
    let mut b = brain("stonehorn", V2::new(HOME, FLOOR));
    let mut at = Body::at(bounds(l), V2::new(RIM - off, FLOOR));
    at.held = held;
    let (mut way, mut lowest) = (Vec::new(), FLOOR);
    let mut struck = struck;
    for _ in 0..60 * 5 {
        let player = [at.pos + V2::new(60.0, 0.0)];
        // (The player leaves when it has begun: one charge.)
        let begun = b.mode != Mode::Idle && b.mode != Mode::Chase || !way.is_empty();
        at.step(&mut b, if begun { &[] } else { &player });
        if b.mode == Mode::Attack && struck.is_some_and(|s| at.pos.x >= RIM - s) {
            struck = None;
            at.knock = HEAVY;
            b.take_hit(1);
        }
        way.push((at.pos, b.mode));
        if !at.brought.is_empty() {
            assert!(!held, "{:?}", at.brought);
            break;
        }
        lowest = at.pos.y.max(lowest);
    }
    assert_eq!(struck, None, "it charged that far");
    (way, lowest)
}

/// The case it was found by. A charge that runs out of steam ends in a skid of up to 57 px, and only
/// the charge looked for the edge: one that ended just before the rim slid over it, out of the zone.
#[test]
fn a_stonehorns_skid_stops_at_the_edge() {
    let w = world();
    let z = w.zone("rootwound").unwrap();
    let l = Level::from_zone(z);
    let at_home = |(s, p): &(crate::logic::zone::EnemySpawn, V2)| {
        s.kind == "stonehorn" && *p == V2::new(HOME, FLOOR)
    };
    assert!(z.enemy_spawners().iter().any(at_home), "the level changed");
    let mut rims = 0;
    for off in 310..406 {
        // (By its own feet alone: the brink's guard is off.)
        let (way, lowest) = charge(&l, false, off as f32, None);
        assert_eq!(lowest, FLOOR, "from {off} px");
        let far = way.iter().map(|(p, _)| p.x).fold(0.0, f32::max);
        assert!(!way.iter().any(|(_, m)| *m == Mode::Stunned), "no wall");
        assert!(way.iter().any(|(_, m)| *m == Mode::Recover), "it skids");
        rims += u32::from(far >= RIM - 8.0);
        // The guard changes nothing about it but where at the rim it stops.
        let (guarded, _) = charge(&l, true, off as f32, None);
        let same = |(a, b): (&(V2, Mode), &(V2, Mode))| (a.0 - b.0).length() < 5.0 && a.1 == b.1;
        assert!(way.iter().zip(&guarded).all(same), "from {off} px");
    }
    assert!(rims > 60, "{rims}");
}

/// Struck in its charge it is in the air at the rim, where nobody looks for a ledge.
#[test]
fn a_stonehorn_struck_in_its_charge_stops_at_the_shaft() {
    let w = world();
    let l = Level::from_zone(w.zone("rootwound").unwrap());
    let mut fell = 0;
    for before in 8..68 {
        let (_, lowest) = charge(&l, false, 200.0, Some(before as f32));
        fell += u32::from(lowest > l.pixel_size().y);
        let (way, lowest) = charge(&l, true, 200.0, Some(before as f32));
        assert_eq!(lowest, FLOOR, "struck {before} px before the rim");
        assert!(way.iter().any(|(_, m)| *m == Mode::Recover));
        assert!(!way.iter().any(|(_, m)| *m == Mode::Stunned));
    }
    assert!(fell > 5, "without the guard it falls: {fell} of 60");
}

/// Over a gap with a floor beyond, a leap goes on; short of it, it doesn't start.
#[test]
fn a_leap_that_lands_is_let_go() {
    let z = ZoneDef::parse(concat!(
        "zone t\nbiome ruins\nmap 0 0\nexit 1 u 1\ngrid\n",
        "##############\n#............#\n#............#\n#.P..........#\n",
        "######..######\n######..######\n######11######\nend\n"
    ))
    .unwrap();
    let l = Level::from_zone(&z);
    let b = bounds(&l);
    let (floor, size) = (4.0 * TILE, V2::new(14.0, 14.0));
    let at = V2::new(6.0 * TILE - 1.0, floor);
    assert!(b.bottomless(V2::new(7.0 * TILE, floor)));
    let (walk, leap) = (
        Legs {
            on_floor: true,
            leaping: false,
        },
        Legs {
            on_floor: false,
            leaping: true,
        },
    );
    let go = |v: V2| brink(&b, at, v, size, if v.y < 0.0 { leap } else { walk }, DT);
    assert_eq!(go(V2::new(200.0, -200.0)), None, "it clears the gap");
    // A blow's push doesn't last, however far it seems to go.
    let thrown = Legs::default();
    assert!(brink(&b, at, V2::new(200.0, -200.0), size, thrown, DT).is_some());
    let held = go(V2::new(200.0, 0.0)).expect("it walks off");
    assert!(
        (at.x + held * DT - (6.0 * TILE - 0.5)).abs() < 0.01,
        "{held}"
    );
    assert!(go(V2::new(60.0, -100.0)).is_some(), "too short");
    assert_eq!(go(V2::new(-200.0, 0.0)), None, "away from it");
    // From the other side as well, and with only a heel left on the rim.
    let right = V2::new(8.0 * TILE + 1.0, floor);
    let held = brink(&b, right, V2::new(-200.0, 0.0), size, walk, DT).unwrap();
    assert!(
        (right.x + held * DT - (8.0 * TILE + 0.5)).abs() < 0.01,
        "{held}"
    );
    let heel = V2::new(6.0 * TILE + 3.0, floor);
    assert_eq!(
        brink(&b, heel, V2::new(90.0, 0.0), size, walk, DT),
        Some(0.0)
    );
    assert_eq!(brink(&b, heel, V2::new(-90.0, 0.0), size, walk, DT), None);
}

/// Whoever is outside comes home, with the health it has, bosses after a moment; whoever leads it.
#[test]
fn whoever_is_outside_is_brought_home() {
    let w = world();
    let l = Level::from_zone(w.zone("rootwound").unwrap());
    let home = V2::new(HOME, FLOOR);
    for d in &catalog().kinds {
        {
            let mut b = EnemyBrain::new(d, home, 5);
            b.hp = (b.max_hp / 3).max(1);
            let (hp, lives) = (b.hp, b.lives);
            let mut k = Keep::default();
            let out = V2::new(1171.0, l.pixel_size().y + 200.0);
            let mut s = Sense::new(DT, out, &[]);
            s.on_floor = false;
            let z = bounds(&l);
            let n = (1..=200).find(|_| k.tick(&b, &z, &s).is_some());
            let n = n.unwrap_or_else(|| panic!("{} stays outside", d.key));
            let big = d.is_boss() || d.archetype == Archetype::Champion;
            assert_eq!(big, n > 1, "{}: after {n} steps", d.key);
            b.brought_home();
            assert_eq!((b.hp, b.lives, b.alive()), (hp, lives, true), "{}", d.key);
            assert!(b.events.is_empty());
            let at_home = Sense::new(DT, b.home, &[]);
            assert_eq!(k.tick(&b, &z, &at_home), None, "{}", d.key);
        }
    }
    // Should its home be over the shaft itself, it is put beside it.
    let z = bounds(&l);
    let size = V2::new(34.0, 26.0);
    for down in [0.0, 32.0, 300.0] {
        let at = z.settle(V2::new(RIM + 24.0, FLOOR + down), size, false);
        assert!(z.ground.holds(at, size) && !z.bottomless(at), "{at:?}");
        assert!(at.y == FLOOR && (at.x - RIM).abs() < 90.0, "{at:?}");
    }
    assert_eq!(z.settle(home, size, false), home);
    for bad in [f32::NAN, f32::INFINITY] {
        assert!(bounds(&l).outside(V2::new(bad, 10.0), V2::new(10.0, 10.0)));
    }
}

/// Down in the thorn pit, with no way up: home after a while, but not from under a fight.
#[test]
fn whoever_cannot_walk_home_is_brought_there() {
    let w = world();
    let l = Level::from_zone(w.zone("rootwound").unwrap());
    let home = V2::new(HOME, FLOOR);
    let pit = V2::new(
        PIT,
        bounds(&l)
            .ground
            .floor_below(V2::new(PIT, FLOOR), 200.0)
            .unwrap(),
    );
    let secs = |b: &mut EnemyBrain, from: V2, targets: &[V2]| {
        let mut at = Body::at(bounds(&l), from);
        (0..60 * 60).find_map(|n| {
            at.step(b, targets);
            (!at.brought.is_empty()).then_some((n + 1) as f32 / 60.0)
        })
    };
    let mut b = brain("stonehorn", home);
    let t = secs(&mut b, pit, &[]).expect("out of the pit");
    assert!((ASTRAY..ASTRAY + 1.0).contains(&t), "{t}");
    let near = V2::new(pit.x, 15.0 * TILE);
    let t = secs(&mut brain("stonehorn", home), pit, &[near]).expect("seen, but nobody it fights");
    assert!((ASTRAY_SEEN..ASTRAY_SEEN + 1.0).contains(&t), "{t}");
    assert_eq!(
        secs(&mut brain("stonehorn", home), pit, &[pit]),
        None,
        "a fight"
    );
    // Somebody stands at its home: it comes back beside them, not onto them.
    let b = brain("stonehorn", home);
    let back = bounds(&l).way_back(&b, &[home]).unwrap();
    assert!(
        back.y == home.y && (90.0..170.0).contains(&(back.x - home.x).abs()),
        "{back:?}"
    );
    let crowd: Vec<V2> = (-10..=10)
        .map(|n| V2::new(home.x + n as f32 * 40.0, home.y))
        .collect();
    assert_eq!(bounds(&l).way_back(&b, &crowd), None);
    assert_eq!(bounds(&l).way_back(&b, &[]), Some(home));
    // On its own floor it walks home.
    let far = V2::new(home.x + 200.0, home.y);
    assert_eq!(secs(&mut brain("stonehorn", home), far, &[]), None);
    assert_eq!(secs(&mut brain("shellgrub", home), home, &[]), None);
}

/// Every foe on foot of every zone with a shaft in its floor, lured to the shaft and struck all the way:
/// none falls out.
#[test]
fn no_foe_can_be_driven_out_of_any_zone() {
    let mut shafted = 0;
    for z in &zones() {
        let l = Level::from_zone(z);
        let b = bounds(&l);
        let shafts: Vec<f32> = (0..z.width)
            .filter(|x| z.cell(*x, z.height - 1) == crate::logic::zone::Cell::Air)
            .map(|x| (x as f32 + 0.5) * TILE)
            .collect();
        let Some(mid) = shafts.get(shafts.len() / 2).copied() else {
            continue;
        };
        shafted += 1;
        // The floors that end at the shaft.
        let mut rims = std::collections::BTreeSet::new();
        for y in 0..z.height {
            for x in 0..z.width {
                let f = V2::new((x as f32 + 0.5) * TILE, y as f32 * TILE);
                let by = |d: i32| {
                    b.bottomless(f + V2::new(d as f32 * TILE, 0.0)) && !z.solid(x + d, y - 1)
                };
                if y > 2 && z.standable(x, y) && !z.solid(x, y - 1) && (by(1) || by(-1)) {
                    rims.insert((x, y));
                }
            }
        }
        let kinds: std::collections::BTreeSet<String> = z
            .enemy_spawners()
            .into_iter()
            .map(|(k, _)| k.kind)
            .chain(["stonehorn".into(), "shellgrub".into()])
            .collect();
        for k in &kinds {
            let d = catalog().by_name(k).unwrap();
            if d.is_boss() || d.flies() || d.archetype == Archetype::Dropper {
                continue;
            }
            for (x, y) in &rims {
                let from = V2::new((*x as f32 + 0.5) * TILE, *y as f32 * TILE);
                if !b.ground.fits(from, V2::new(d.size[0], d.size[1])) {
                    continue;
                }
                let mut f = EnemyBrain::new(d, from, 5);
                let mut at = Body::at(b, from);
                let way = (mid - from.x).signum();
                for n in 0..60 * 8u32 {
                    let bait = [V2::new(mid + way * 60.0, from.y)];
                    at.step(&mut f, &bait);
                    if n % 23 == 0 {
                        let up = [-126.0, -20.0, -200.0][(n / 23 % 3) as usize];
                        at.knock = V2::new(way * 210.0, up) * if d.poise { 0.25 } else { 1.0 };
                    }
                    f.hp = f.max_hp;
                    assert!(
                        !at.brought.contains(&Lost::Outside),
                        "{}: {k} fell out from ({x},{y}) after {n} steps",
                        z.id
                    );
                }
            }
        }
    }
    assert!(shafted >= 13, "{shafted}");
}

/// Where every foe stands: inside, on a floor (or hanging over one), and up and down its patrol
/// there is nothing it could walk out by.
#[test]
fn every_foe_stands_inside_its_zone() {
    let mut n = 0;
    for z in &zones() {
        let l = Level::from_zone(z);
        let b = bounds(&l);
        let own = z.enemy_spawners().into_iter().map(|(s, p)| (s.kind, p));
        for (kind, home) in own.chain(z.miniboss.clone()) {
            let d = catalog().by_name(&kind).unwrap();
            n += 1;
            let what = format!("{}: {kind} at ({:.0},{:.0})", z.id, home.x, home.y);
            let size = V2::new(d.size[0], d.size[1]);
            assert!(!b.outside(home, size), "{what} is outside");
            assert!(!b.bottomless(home), "{what} hangs over a shaft");
            assert!(z.exit_for_feet(home).is_none(), "{what} stands in an exit");
            if d.is_boss() || d.flies() || d.archetype == Archetype::Champion {
                continue;
            }
            // (Some come in from the air.)
            let hangs = d.archetype == Archetype::Dropper;
            let within = if hangs { f32::INFINITY } else { 6.0 * TILE };
            let floor = b.ground.floor_below(home, within);
            let floor = floor.unwrap_or_else(|| panic!("{what} has no floor"));
            // Left alone for a minute and a half: it is still about.
            let mut foe = EnemyBrain::new(d, home, 5);
            if hangs {
                foe.set_ceiling(z.ceiling_above(home, d.ai.ceiling_search, d.size[1]));
            }
            let mut at = Body::at(b, foe.home);
            at.on_floor = foe.home == home;
            at.held = false;
            for _ in 0..60 * 90 {
                at.step(&mut foe, &[]);
            }
            assert!(at.brought.is_empty(), "{what}: {:?}", at.brought);
            assert!(!b.bottomless(at.pos), "{what} went to {:?}", at.pos);
            assert!(
                (at.pos.y - floor).abs() < 1.0 || hangs,
                "{what} went to {:?}",
                at.pos
            );
        }
        // Where events lead their creatures.
        if let Some(s) = crate::logic::world_events::site(z) {
            for p in s.roam.iter().chain([&s.beacon]) {
                assert!(!b.bottomless(*p), "{}: event at {p:?}", z.id);
            }
        }
    }
    assert!(n > 200, "{n}");
}

/// The table of the deepest floors says the same as looking for a floor.
#[test]
fn the_deepest_floors_are_the_deepest() {
    for z in &zones() {
        let l = Level::from_zone(z);
        let b = bounds(&l);
        for x in 0..z.width {
            for y in 0..=z.height {
                let p = V2::new((x as f32 + 0.5) * TILE, y as f32 * TILE);
                let looked = b.ground.floor_below(p, f32::INFINITY).is_none();
                assert_eq!(b.bottomless(p), looked, "{}: {p:?}", z.id);
            }
        }
    }
}
