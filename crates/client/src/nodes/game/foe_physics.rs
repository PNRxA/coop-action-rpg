//! `--foe-physics[=zone,zone]`: our own bodies (`crates/sim/src/body.rs`, `crates/sim/src/terrain.rs`) beside the engine's, in
//! the real zones with their tiles and props. It logs `[physics]` lines, ends with `[physics] ok` or
//! `[physics] FAILED n`, and quits.
//!
//! - Single steps: the same box in the same state is given the same speed on both sides, at many places
//!   near rock, ledges, gates, belts and platforms. Where they part, ours goes on from the engine's.
//! - Walks: every foe of the zone twice, with the same brain and the rules of the zone's simulation
//!   ([`foe::go`]): one is a `CharacterBody2D` that the engine slides, one a box in our terrain. Each goes by
//!   what it touches itself, and both chase the same scripted player for 40 s.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;

use godot::classes::{CharacterBody2D, CollisionShape2D, Node2D, RectangleShape2D};
use godot::prelude::*;

use super::Game;
use crate::logic::body::Body;
use crate::logic::enemy_ai::footing::Footing;
use crate::logic::enemy_ai::keep::{Bounds, Keep};
use crate::logic::enemy_ai::{
    Archetype, Around, BrainEvent, Elite, EnemyBrain, Sense, catalog, enemy_def, kind_id, rare,
};
use crate::logic::foe::{self, Contacts, InTerrain, Slide};
use crate::logic::level::Level;
use crate::logic::loot::Rng;
use crate::logic::math::{Rect, V2, between};
use crate::logic::terrain::Terrain;
use crate::logic::trials::{RunId, TrialKind};
use crate::logic::zone::{Cell, EnemySpawn, GateTrigger, ObjKind, TILE, ZoneDef};
use crate::nodes::enemy::{EngineBody, SpawnInfo};
use crate::nodes::props::{PropCtx, ZoneProps};
use crate::nodes::zone_view::{SecretWalls, build_zone_tiles};
use crate::nodes::{gv, layers, prefs};

const DT: f32 = 1.0 / 60.0;
/// The tiles have their bodies, the platforms their way.
const SETTLE: u32 = 4;
/// Ticks of single steps, and places tried for each kind in a tick.
const STEPS: u32 = 90;
const PLACES: u32 = 60;
/// Slides one after the other from a place.
const CHAIN: u32 = 4;
/// Ticks of a walk (40 s).
const WALK: u32 = 2400;
/// As far as they may be apart: after a step (px, px/s), and on a walk.
const STEP_OFF: f32 = 0.1;
const SPEED_OFF: f32 = 1.0;
const WALK_OFF: f32 = 0.5;
/// So many single steps in a thousand may be off.
const STEPS_OFF: f32 = 1.0;
/// A hair: so far beside the other one it may stand and nobody would know.
const HAIRS: [[f32; 2]; 13] = [
    [0.0, 0.0],
    [0.002, 0.0],
    [-0.002, 0.0],
    [0.0, 0.002],
    [0.0, -0.002],
    [0.02, 0.0],
    [-0.02, 0.0],
    [0.0, 0.02],
    [0.0, -0.02],
    [0.1, 0.0],
    [-0.1, 0.0],
    [0.0, 0.1],
    [0.0, -0.1],
];
/// Partings looked into and left: zone, kind, how many.
///
/// - The one on the lift of the Cinder Lift asks for the floor ahead from inside the shaft's wall. The
///   engine has two pieces of rock there and pushes the probe out further, by the 0.05 px that decide
///   whether it still meets the lift: ours turns round a tick or two sooner.
const KNOWN: [(&str, &str, u32); 1] = [("cinder_lift", "shellgrub", 8)];
/// Differences logged one by one.
const TOLD: u32 = 12;

#[derive(Default)]
pub(super) struct FoePhysics {
    zones: Vec<ZoneDef>,
    /// Kinds no zone has by itself: they walk where there is room.
    strays: Vec<u16>,
    lab: Option<Lab>,
    kinds: BTreeMap<u16, Tally>,
    steps: Tally,
    failed: u32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    ticks: u32,
    worst: f32,
    /// Ticks further apart than allowed, and ticks that touched something else. (Single steps: `over` is
    /// both, `hairs` how many of them go the same way from a hair beside it, or are wedged in.)
    over: u32,
    flags: u32,
    hairs: u32,
    /// How far it went (px).
    way: f32,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.ticks += o.ticks;
        self.worst = self.worst.max(o.worst);
        self.over += o.over;
        self.flags += o.flags;
        self.hairs += o.hairs;
        self.way += o.way;
    }
}

struct Lab {
    zone: ZoneDef,
    level: Level,
    root: Gd<Node2D>,
    props: ZoneProps,
    _secrets: SecretWalls,
    terrain: Terrain,
    used: HashSet<String>,
    frame: u32,
    rng: Rng,
    boxes: Vec<Boxed>,
    places: Vec<Rect>,
    hazards: Vec<Rect>,
    pairs: Vec<Pair>,
    /// Those of them that start on a platform.
    riders: Range<usize>,
    told: u32,
}

/// A box of single steps.
struct Boxed {
    kind: u16,
    engine: EngineBody,
    size: V2,
    /// As fast as this kind gets, and blows throw it.
    fast: f32,
    tally: Tally,
    /// From inside the rock: the engine cuts it into pieces of its own and pushes out of those. From
    /// inside a gate or a belt: it and the floor push against each other, in no order one could tell.
    buried: Tally,
}

/// A foe of the engine's and its double in our terrain.
struct Pair {
    kind: u16,
    engine: Walker,
    node: EngineBody,
    ours: Walker,
    body: Body,
    /// The place its player walks around.
    home: V2,
    tally: Tally,
    /// Times ours had to be put beside the engine's again: it goes another way from the very same
    /// place, or only because it stood a hair beside it.
    parted: u32,
    hairs: u32,
    /// Or the engine's ran into a wall that isn't there.
    seams: u32,
}

/// What a foe is besides its body.
#[derive(Clone)]
struct Walker {
    brain: EnemyBrain,
    keep: Keep,
    knockback: V2,
    on: Contacts,
    limits: (f32, f32),
    /// How long it has been dead (s).
    dead_t: f32,
}

/// A body falls for so long at most, as in the zone's simulation.
const FALLS: f32 = 3.0;

impl Walker {
    /// As the zone's simulation moves a foe, with `s` for a body.
    fn tick(&mut self, s: &mut impl Slide, targets: &[V2], airborne: &[bool], around: &Around) {
        let was = self.brain.alive();
        let (pos, mut vel) = (s.feet(), s.vel());
        let sense = Sense {
            dt: DT,
            pos,
            vel,
            on_floor: self.on.floor,
            wall: self.on.wall,
            on_ceiling: self.on.ceiling,
            ledge: self.on.floor && was && foe::ledge_ahead(s, &self.brain),
            targets,
            players: 1,
            airborne,
            partner: around.partner,
            wounded: around.wounded,
            allies: around.allies,
            footing: around.footing,
            hazards: around.hazards,
            water: around.water,
            light: None,
            clock: 0.0,
            time: 0.0,
        };
        if let Some(z) = &around.bounds
            && self.keep.tick(&self.brain, z, &sense).is_some()
        {
            let home = z.settle(self.brain.home, self.brain.size(), self.brain.def.flies());
            self.brain.home = home;
            let to = z.way_back(&self.brain, targets).unwrap_or(home);
            self.brain.brought_home();
            self.knockback = V2::ZERO;
            self.on.wall = 0;
            s.place(to);
            s.set_vel(V2::ZERO);
            return;
        }
        let drive = self.brain.tick(&sense);
        let events = std::mem::take(&mut self.brain.events);
        let back = events.contains(&BrainEvent::Respawned);
        if back {
            vel = V2::ZERO;
        }
        if let Some(p) = drive.snap {
            s.place(p);
            vel = if back { vel } else { V2::ZERO };
        }
        if self.brain.alive() {
            self.dead_t = 0.0;
            let order = foe::Order {
                drive,
                pos,
                vel,
                dt: DT,
                step: DT,
                on_floor: self.on.floor,
                bounds: around.bounds.as_ref(),
                limits: Some(self.limits),
            };
            let (keep, knockback) = (&mut self.keep, &mut self.knockback);
            self.on = foe::go(s, &self.brain, &order, keep, knockback);
        } else {
            self.dead_t += DT;
            if self.shows() && !self.on.floor {
                self.on.floor = foe::drop_body(s, vel.y, DT);
            }
        }
    }

    /// Alive, or its body may still fall.
    fn shows(&self) -> bool {
        self.brain.alive() || self.dead_t < FALLS
    }

    fn struck(&mut self, feet: V2, blow: &foe::Blow) {
        self.brain.expose();
        if let Some(push) = foe::struck(&mut self.brain, feet, blow).push {
            self.knockback = push;
            self.keep.touched();
        }
    }
}

/// Every kind but the parts of Old Fathom: the fight puts those where its hands and head are, they never go anywhere by
/// themselves.
fn all_kinds() -> Vec<u16> {
    let bodies = catalog().kinds.iter().filter(|d| !d.is_part());
    let mut all: Vec<u16> = bodies.map(|d| d.id).collect();
    all.sort_unstable();
    all
}

fn touched(b: &Body) -> Contacts {
    Contacts {
        wall: b.wall,
        floor: b.on_floor,
        ceiling: b.on_ceiling,
    }
}

fn off(a: V2, b: V2) -> f32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

impl Game {
    /// Starts it if asked to. True if this run is for nothing else.
    pub(super) fn foe_physics_start(&mut self) -> bool {
        let Some(only) = self.opts.foe_physics.clone() else {
            return false;
        };
        // (A shaking ledge is drawn to and fro, and its body with it: not of the terrain's concern.)
        prefs::update_unsaved(|p| p.access.calm = true);
        let world = super::travel::world_def();
        let trials = TrialKind::ALL.map(|k| RunId::new(k, 1, 20, 0).zone_id());
        let all = world.zones.values().cloned();
        let all = all.chain(trials.iter().filter_map(|t| super::trials::build_zone(t)));
        let zones: Vec<ZoneDef> = all
            .filter(|z| only.is_empty() || only.iter().any(|o| z.id.contains(o.as_str())))
            .collect();
        let placed: BTreeSet<u16> = world
            .zones
            .values()
            .flat_map(|z| {
                z.enemy_spawners()
                    .into_iter()
                    .map(|(s, _)| s.kind)
                    .chain(z.miniboss.clone().map(|m| m.0))
            })
            .filter_map(|k| kind_id(&k))
            .collect();
        // (An afterlit boss is at home where the one it remembers is: `Lab::people`.)
        let home = |k: u16| match &enemy_def(k).remembers {
            Some(of) => kind_id(of).unwrap_or(k),
            None => k,
        };
        let strays = all_kinds()
            .into_iter()
            .filter(|k| !placed.contains(&home(*k)));
        self.foe_physics = Some(FoePhysics {
            strays: strays.collect(),
            zones,
            ..FoePhysics::default()
        });
        true
    }

    pub(super) fn foe_physics_tick(&mut self) {
        let Some(mut t) = self.foe_physics.take() else {
            return;
        };
        if let Some(lab) = &mut t.lab {
            if lab.tick() {
                self.foe_physics = Some(t);
                return;
            }
            if let Some(mut lab) = t.lab.take() {
                t.failed += lab.report(&mut t.kinds, &mut t.steps);
                lab.root.queue_free();
            }
        }
        if let Some(zone) = t.zones.pop() {
            // (The strays are shared out over the zones.)
            let here = t.strays.len().div_ceil(t.zones.len() + 1);
            let strays = t.strays.split_off(t.strays.len() - here);
            t.lab = Some(Lab::new(
                zone,
                &strays,
                &mut self.base_mut().clone().upcast(),
            ));
            self.foe_physics = Some(t);
            return;
        }
        for (k, w) in &t.kinds {
            godot_print!(
                "[physics] kind={} ticks={} way={:.0} worst={:.4} over={} flags={}",
                enemy_def(*k).key,
                w.ticks,
                w.way,
                w.worst,
                w.over,
                w.flags
            );
        }
        let s = &t.steps;
        godot_print!(
            "[physics] steps={} worst={:.4} over={} flags={} hairs={}",
            s.ticks,
            s.worst,
            s.over,
            s.flags,
            s.hairs
        );
        if s.ticks == 0 || t.kinds.is_empty() {
            t.failed += 1;
        }
        if t.failed == 0 {
            godot_print!("[physics] ok");
        } else {
            godot_print!("[physics] FAILED {}", t.failed);
        }
        self.base().get_tree().quit();
    }
}

impl Lab {
    fn new(zone: ZoneDef, strays: &[u16], parent: &mut Gd<Node>) -> Self {
        let mut root = Node2D::new_alloc();
        parent.add_child(&root);
        let secrets = build_zone_tiles(&zone, &mut root);
        let props = ZoneProps::new(&zone, &mut root, &HashSet::new());
        let level = Level::from_zone(&zone);
        let mut lab = Self {
            places: places(&zone, &level),
            hazards: rare::spikes(&zone),
            terrain: Terrain::new(&zone),
            rng: Rng::new(zone.seed | 1),
            zone,
            level,
            root,
            props,
            _secrets: secrets,
            used: HashSet::new(),
            frame: 0,
            boxes: Vec::new(),
            pairs: Vec::new(),
            riders: 0..0,
            told: 0,
        };
        lab.people(strays);
        lab
    }

    fn people(&mut self, strays: &[u16]) {
        let mut foes = self.zone.enemy_spawners();
        let spots: Vec<V2> = match foes.len() {
            0 => vec![self.zone.spawn],
            _ => foes.iter().map(|(_, at)| *at).collect(),
        };
        if let Some((kind, at)) = &self.zone.miniboss {
            foes.push((EnemySpawn::new(kind), *at));
        }
        // What the hall remembers of its boss stands there, too.
        for k in all_kinds() {
            let Some(of) = &enemy_def(k).remembers else {
                continue;
            };
            if let Some((_, at)) = foes.iter().find(|(s, _)| s.kind == *of) {
                let at = *at;
                foes.push((EnemySpawn::new(&enemy_def(k).key), at));
            }
        }
        let spots = spots.iter().cycle();
        foes.extend(
            strays
                .iter()
                .zip(spots)
                .map(|(k, at)| (EnemySpawn::new(&enemy_def(*k).key), *at)),
        );
        // On every platform and every crumbling ledge somebody walks to and fro.
        let shaky = self.zone.objects_of(|k| *k == ObjKind::Crumble);
        let shaky: Vec<V2> = shaky.map(|o| o.feet() - V2::new(0.0, TILE)).collect();
        let first = foes.len();
        let on = self.terrain.platforms().map(|(_, r, _)| r.pos);
        foes.extend(on.chain(shaky).map(|at| (EnemySpawn::new("shellgrub"), at)));
        self.riders = first..first + self.terrain.platforms().count();
        let mut seen = HashSet::new();
        for (n, (spawn, home)) in foes.iter().enumerate() {
            let Some(kind) = kind_id(&spawn.kind) else {
                continue;
            };
            let spawn = EnemySpawn {
                summon: false,
                ..spawn.clone()
            };
            let info = SpawnInfo::of(&self.zone, &spawn, kind, *home, 20);
            let rules = crate::logic::rules::current();
            let mut brain = EnemyBrain::with_rules(enemy_def(kind), *home, info.level, rules);
            brain.set_ceiling(info.ceiling);
            if info.harm_pct > 0 {
                brain.harm_pct = info.harm_pct;
            }
            let usual = brain.size();
            // (Some are elites, which are bigger; the fast ones faster too.)
            if n % 4 == 3 {
                brain.set_elite(Elite::Fast);
            }
            let feet = info.ceiling.unwrap_or(*home);
            let size = brain.size();
            let walker = Walker {
                brain,
                keep: Keep::default(),
                knockback: V2::ZERO,
                on: Contacts {
                    floor: true,
                    ..Contacts::default()
                },
                limits: (TILE, self.zone.pixel_size().x - TILE),
                dead_t: 0.0,
            };
            // (In the order `EnemyNode` does it, an elite growing last: where the engine pushes out of two things
            // at once, its tree has the last word, and the numbers of this test hang on that.)
            let mut body = CharacterBody2D::new_alloc();
            self.root.add_child(&body);
            let (mut shape, mut col) = give_box(&mut body, usual);
            let mut node = EngineBody(body);
            node.place(feet);
            shape.set_size(gv(size));
            col.set_position(Vector2::new(0.0, -size.y / 2.0));
            if seen.insert(kind) {
                self.boxes.push(Boxed::new(kind, size, &mut self.root));
            }
            self.pairs.push(Pair {
                kind,
                engine: walker.clone(),
                node,
                ours: walker,
                body: Body::new(feet, size),
                home: *home,
                tally: Tally::default(),
                parted: 0,
                hairs: 0,
                seams: 0,
            });
        }
    }

    fn clock(&self) -> f64 {
        1000.0 + f64::from(self.frame) / 60.0
    }

    /// False once it is through.
    fn tick(&mut self) -> bool {
        let f = self.frame;
        if (SETTLE..SETTLE + STEPS).contains(&f) {
            for i in 0..self.boxes.len() {
                for _ in 0..PLACES {
                    self.steps(i);
                }
            }
        } else if f >= SETTLE + STEPS {
            self.walk(f - SETTLE - STEPS);
        }
        self.world(f);
        self.frame += 1;
        self.frame < SETTLE + STEPS + WALK
    }

    /// Props after the foes, as in play.
    fn world(&mut self, f: u32) {
        let gates: Vec<String> = (self.zone.objects.iter())
            .filter(|o| matches!(o.kind, ObjKind::Gate(_)))
            .map(|o| o.id.clone())
            .collect();
        let bosses: Vec<String> = self.props.boss_gates().into_iter().map(|g| g.0).collect();
        let seal = |lab: &mut Self, sealed: bool| {
            lab.props.set_boss_gates(sealed);
            for g in &bosses {
                lab.terrain.set_gate(g, sealed);
            }
        };
        match f {
            30 => seal(self, true),
            50 => seal(self, false),
            // (On the walks a boss is shut in with whom it fights.)
            70 => seal(self, true),
            60 => {
                for g in gates.iter().filter(|g| !bosses.contains(g)) {
                    self.props.set_shared(g, &mut self.used);
                    self.terrain.set_gate(g, false);
                }
            }
            _ => {}
        }
        if f == 20 || f % 300 == 299 {
            for o in &self.zone.objects {
                if o.kind == ObjKind::Crumble {
                    let engine = self.props.trigger_shared_hazard(&o.id);
                    assert_eq!(engine, self.terrain.trigger_hazard(&o.id));
                }
            }
        }
        let far = V2::new(-9000.0, -9000.0);
        let clock = self.clock();
        self.props.tick(&mut PropCtx {
            dt: DT,
            clock,
            player_box: Rect::from_feet(far, 10.0, 20.0),
            player_feet: far,
            player_alive: false,
            attack: None,
            shots: &[],
            interact: false,
            target: None,
            auto_open: false,
            wide_view: false,
            flood: 0.0,
            tilt: None,
            used: &mut self.used,
        });
        self.terrain.tick(DT, clock);
        let shut = self.props.closed_gate_rects();
        if shut != self.terrain.closed_gate_rects() {
            godot_print!("[physics] zone={} the gates differ", self.zone.id);
            self.told += 1;
        }
    }

    fn pick(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.rng.next_u32() % 100_000) as f32 / 100_000.0
    }

    /// Somewhere at the edge of something.
    fn somewhere(&mut self, size: V2) -> V2 {
        let moving: Vec<Rect> = self.terrain.platforms().map(|p| p.1).collect();
        let n = self.rng.next_u32() as usize;
        let r = match n % 8 {
            0 if !moving.is_empty() => moving[n / 8 % moving.len()],
            _ => self.places[n / 8 % self.places.len()],
        };
        let half = size.x / 2.0;
        let gap = match self.rng.next_u32() % 8 {
            0 => 0.0,
            1 | 2 => 0.076,
            3 => self.pick(0.0, 0.1),
            4 | 5 => self.pick(0.0, 8.0),
            6 => self.pick(-0.5, 0.0),
            _ => self.pick(-5.0, 0.0),
        };
        let near = self.rng.next_u32().is_multiple_of(3);
        let (x0, x1) = (r.pos.x - half, r.pos.x + r.size.x + half);
        let (y0, y1) = (r.pos.y, r.pos.y + r.size.y + size.y);
        let mut spot = |lo: f32, hi: f32| {
            let at = self.pick(lo - 2.0, hi + 2.0);
            if near {
                let end = if at - lo < hi - at { lo } else { hi };
                end + self.pick(-0.1, 0.1)
            } else {
                at
            }
        };
        match n / 1024 % 8 {
            0 => V2::new(x0 - gap, spot(y0, y1)),
            1 => V2::new(x1 + gap, spot(y0, y1)),
            2 => V2::new(spot(x0, x1), y1 + gap),
            _ => V2::new(spot(x0, x1), y0 - gap),
        }
    }

    /// Half a pixel or more inside rock, a gate or a belt.
    fn buried(&self, feet: V2, size: V2) -> bool {
        const DEEP: f32 = 0.5;
        let cell = |at: f32| (at / TILE).floor() as i32;
        let half = size.x / 2.0 - DEEP;
        let (x0, x1) = (cell(feet.x - half), cell(feet.x + half));
        let (y0, y1) = (cell(feet.y - size.y + DEEP), cell(feet.y - DEEP));
        let rock = |x, y| self.zone.view_cell(x, y) == Cell::Solid && !self.zone.hidden(x, y);
        let middle = Rect::from_feet(feet, size.x, size.y).inset(DEEP);
        (y0..=y1).any(|y| (x0..=x1).any(|x| rock(x, y)))
            || self.terrain.walls().any(|g| g.intersects(&middle))
    }

    fn some_speed(&mut self, fast: f32) -> V2 {
        let side = if self.rng.next_u32().is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        match self.rng.next_u32() % 8 {
            0 => V2::new(0.0, 15.0),
            1 => V2::ZERO,
            2..=4 => V2::new(side * self.pick(5.0, 120.0), 15.0),
            5 => V2::new(side * self.pick(0.0, 120.0), self.pick(0.0, 400.0)),
            _ => V2::new(self.pick(-fast, fast), self.pick(-fast, fast)),
        }
    }

    fn steps(&mut self, i: usize) {
        let (size, fast) = (self.boxes[i].size, self.boxes[i].fast);
        let mut ours = Body::new(self.somewhere(size), size);
        let buried = self.buried(ours.feet, size);
        self.boxes[i].fresh(ours.feet);
        for _ in 0..CHAIN {
            ours.vel = self.some_speed(fast);
            let b = &mut self.boxes[i];
            b.engine.set_vel(ours.vel);
            let was = ours;
            let on = b.engine.slide();
            ours.slide(&self.terrain, DT);
            let own = touched(&ours);
            let (to, vel) = (b.engine.feet(), b.engine.vel());
            let apart = off(ours.feet, to);
            let same = |o: &Body| {
                off(o.feet, to) <= STEP_OFF && off(o.vel, vel) <= SPEED_OFF && touched(o) == on
            };
            let t = if buried { &mut b.buried } else { &mut b.tally };
            t.ticks += 1;
            if same(&ours) {
                t.worst = t.worst.max(apart);
            } else {
                t.over += 1;
                t.flags += u32::from(own != on);
                let hair = HAIRS[1..].iter().any(|by| {
                    let mut o = was;
                    o.feet += V2::new(by[0], by[1]);
                    o.slide(&self.terrain, DT);
                    same(&o)
                });
                // (As high or as wide as the way it is in: pushed by both sides, which of them has the
                // last word hangs on the engine's tree.)
                let wedged = |way: V2| {
                    let at = |by| ours.test_move(&self.terrain, to, way * by);
                    at(0.2) && at(-0.2) && apart <= 2.0 * STEP_OFF
                };
                let hair = hair || wedged(V2::new(1.0, 0.0)) || wedged(V2::new(0.0, 1.0));
                t.hairs += u32::from(hair);
                let told = &mut self.told;
                let buried = buried || hair;
                if !buried && *told < 2 * TOLD {
                    *told += 1;
                    godot_print!(
                        "[physics] zone={} step size={:?} from={:?} vel={:?} stood={} to={:?} ours={:?} vel={:?} ours={:?} on={on:?} ours={own:?}",
                        self.zone.id,
                        size.arr(),
                        was.feet.arr(),
                        was.vel.arr(),
                        was.on_floor,
                        to.arr(),
                        ours.feet.arr(),
                        vel.arr(),
                        ours.vel.arr(),
                    );
                }
                return;
            }
            // (From the same place again.)
            ours.feet = to;
        }
    }

    fn walk(&mut self, f: u32) {
        if f == 0 {
            let on = self.terrain.platforms().map(|(_, r, _)| r);
            for (n, r) in self.riders.clone().zip(on) {
                let p = &mut self.pairs[n];
                p.home = r.pos + V2::new(r.size.x / 2.0, -1.0);
                p.node.place(p.home);
                p.node.set_vel(V2::ZERO);
                p.engine.brain.home = p.home;
                (p.ours, p.body) = p.mirror();
                p.body.on_floor = false;
            }
        }
        let t = f as f32 * DT;
        let size = self.level.pixel_size();
        let (engine_gates, own_gates) = (
            self.props.closed_gate_rects(),
            self.terrain.closed_gate_rects().to_vec(),
        );
        for (n, p) in self.pairs.iter_mut().enumerate() {
            // Its player comes and goes, over it and past it, hops, and is away for a while.
            let around = (t * 0.9 + n as f32).sin() * 120.0 + (t * 0.23).sin() * 60.0;
            let hop = ((t * 2.1 + n as f32).sin() * 70.0 - 20.0).max(0.0);
            let at = V2::new(
                between(p.home.x + around, 24.0, size.x - 24.0),
                p.home.y - hop,
            );
            let away = (26.0..31.0).contains(&t);
            let (targets, airborne): (&[V2], &[bool]) = if away {
                (&[], &[])
            } else {
                (&[at], &[hop > 0.0])
            };
            let allies = [(9999, p.home + V2::new(70.0, 0.0))];
            let (def, home) = (p.ours.brain.def, p.home);
            let before = p.mirror();
            let from = before.1.feet;
            let of = |gates| {
                let ground = Footing {
                    solids: &self.level.solids,
                    platforms: &self.level.platforms,
                    gates,
                    span: (TILE, size.x - TILE),
                };
                Around {
                    partner: Some(home + V2::new(60.0, 0.0)),
                    wounded: f % 400 < 60,
                    allies: if def.archetype == Archetype::Splicer {
                        &allies
                    } else {
                        &[]
                    },
                    footing: def.needs_footing().then_some(ground),
                    hazards: &self.hazards,
                    water: Some(0.5 + 0.5 * (t * 0.4).sin()),
                    bounds: Some(Bounds {
                        ground,
                        deepest: &self.level.deepest,
                        height: size.y,
                    }),
                }
            };
            // A blow now and then; the last one kills.
            if f % 290 == 200 {
                let last = f + 290 >= WALK;
                let side = if (f / 290 + n as u32).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                p.struck(V2::new(side * 260.0, -140.0), last);
            }
            p.engine
                .tick(&mut p.node, targets, airborne, &of(&engine_gates));
            let mut ours = in_terrain(&mut p.body, &self.terrain);
            p.ours.tick(&mut ours, targets, airborne, &of(&own_gates));
            // (Nothing falls any further once it isn't seen.)
            if !p.engine.shows() {
                (p.ours, p.body) = p.mirror();
                continue;
            }
            let e = &p.engine;
            let (to, on) = (p.node.feet(), e.on);
            let apart = off(p.body.feet, to);
            let k = &mut p.tally;
            k.ticks += 1;
            k.flags += u32::from(on != p.ours.on);
            k.way += (to - from).length();
            if on != p.ours.on && k.flags == 1 {
                godot_print!(
                    "[physics] zone={} walk kind={} touches at tick {f}: {:?} {on:?}, ours {:?} {:?}",
                    self.zone.id,
                    e.brain.def.key,
                    to.arr(),
                    p.body.feet.arr(),
                    p.ours.on,
                );
            }
            if apart <= WALK_OFF {
                k.worst = k.worst.max(apart);
                continue;
            }
            k.over += 1;
            // Where the engine's stood, or a hair beside it, does ours go the engine's way?
            let same = HAIRS.iter().any(|by| {
                let (mut o, mut body) = before.clone();
                body.feet += V2::new(by[0], by[1]);
                let mut s = in_terrain(&mut body, &self.terrain);
                o.tick(&mut s, targets, airborne, &of(&own_gates));
                off(body.feet, to) < STEP_OFF && o.on == on
            });
            // A wall where there is none: the engine stubs its toe where two of its pieces of floor meet.
            let side = V2::new(f32::from(on.wall), 0.0);
            let seam = on.wall != 0
                && on.wall != p.ours.on.wall
                && !p
                    .body
                    .test_move(&self.terrain, to - V2::new(0.0, 1.0), side);
            if same {
                p.hairs += 1;
            } else if seam {
                p.seams += 1;
            } else {
                p.parted += 1;
            }
            if self.told < 3 * TOLD {
                self.told += 1;
                godot_print!(
                    "[physics] zone={} walk kind={} parts at tick {f} (hair: {same}, seam: {seam}): {:?} {:?} {on:?} {:?}, ours {:?} {:?} {:?} {:?}",
                    self.zone.id,
                    e.brain.def.key,
                    to.arr(),
                    e.brain.mode,
                    e.brain.t,
                    p.body.feet.arr(),
                    p.ours.brain.mode,
                    p.ours.on,
                    p.ours.brain.t,
                );
            }
            // Together again from here.
            (p.ours, p.body) = p.mirror();
        }
    }

    /// Adds what it found to the rest. How much of it is a fault.
    fn report(&mut self, kinds: &mut BTreeMap<u16, Tally>, steps: &mut Tally) -> u32 {
        let mut all = Tally::default();
        let mut failed = 0;
        for b in &self.boxes {
            all.add(&b.tally);
            let u = &b.buried;
            godot_print!(
                "[physics] zone={} step kind={} states={} worst={:.4} over={} flags={} hairs={} buried={}/{}",
                self.zone.id,
                enemy_def(b.kind).key,
                b.tally.ticks,
                b.tally.worst,
                b.tally.over,
                b.tally.flags,
                b.tally.hairs,
                u.over,
                u.ticks
            );
        }
        let most = all.ticks as f32 * STEPS_OFF / 1000.0;
        failed += u32::from((all.over - all.hairs) as f32 > most);
        steps.add(&all);
        for p in &self.pairs {
            kinds.entry(p.kind).or_default().add(&p.tally);
            let known = KNOWN
                .iter()
                .find(|k| k.0 == self.zone.id && k.1 == enemy_def(p.kind).key);
            failed += p.parted.saturating_sub(known.map_or(0, |k| k.2));
            godot_print!(
                "[physics] zone={} walk kind={} ticks={} way={:.0} worst={:.4} parted={} hairs={} seams={} flags={}",
                self.zone.id,
                enemy_def(p.kind).key,
                p.tally.ticks,
                p.tally.way,
                p.tally.worst,
                p.parted,
                p.hairs,
                p.seams,
                p.tally.flags
            );
        }
        failed
    }
}

impl Pair {
    /// Ours as the engine's stands now. (Which platform it stands on the engine doesn't say.)
    fn mirror(&self) -> (Walker, Body) {
        let on = self.engine.on;
        let mut body = self.body;
        (body.feet, body.vel) = (self.node.feet(), self.node.vel());
        (body.on_floor, body.on_ceiling, body.wall) = (on.floor, on.ceiling, on.wall);
        let ours = Walker {
            brain: self.engine.brain.clone(),
            on,
            dead_t: self.engine.dead_t,
            ..self.ours.clone()
        };
        (ours, body)
    }

    fn struck(&mut self, push: V2, last: bool) {
        let b = &self.ours.brain;
        // (Bosses and mini-bosses go through all their phases.)
        let damage = match last {
            true => 1_000_000,
            false if b.def.is_boss() || b.def.is_mini() => b.max_hp / 9,
            false => 1,
        };
        let blow = foe::Blow {
            damage,
            knock: push,
            shooter: None,
        };
        self.engine.struck(self.node.feet(), &blow);
        self.ours.struck(self.body.feet, &blow);
    }
}

fn in_terrain<'a>(body: &'a mut Body, terrain: &'a Terrain) -> InTerrain<'a> {
    InTerrain {
        body,
        terrain,
        dt: DT,
    }
}

/// A foe's box for the engine.
fn give_box(
    body: &mut Gd<CharacterBody2D>,
    size: V2,
) -> (Gd<RectangleShape2D>, Gd<CollisionShape2D>) {
    let mut shape = RectangleShape2D::new_gd();
    shape.set_size(gv(size));
    let mut col = CollisionShape2D::new_alloc();
    col.set_shape(&shape);
    col.set_position(Vector2::new(0.0, -size.y / 2.0));
    body.set_collision_layer(layers::ENEMIES);
    body.set_collision_mask(layers::WORLD);
    body.add_child(&col);
    (shape, col)
}

impl Boxed {
    fn new(kind: u16, size: V2, root: &mut Gd<Node2D>) -> Self {
        let mut body = CharacterBody2D::new_alloc();
        give_box(&mut body, size);
        root.add_child(&body);
        Self {
            kind,
            engine: EngineBody(body),
            size,
            fast: 600.0,
            tally: Tally::default(),
            buried: Tally::default(),
        }
    }

    /// At `feet`, touching nothing so far: it forgets that in the empty air.
    fn fresh(&mut self, feet: V2) {
        self.engine.set_vel(V2::ZERO);
        for _ in 0..2 {
            self.engine.place(V2::new(-4000.0, -4000.0));
            self.engine.slide();
        }
        self.engine.place(feet);
    }
}

/// Everything with a side to touch: rock and ledges beside air, and the bodies of props.
fn places(z: &ZoneDef, level: &Level) -> Vec<Rect> {
    let mut all = Vec::new();
    for y in 0..z.height {
        for x in 0..z.width {
            let air = |dx: i32, dy: i32| z.cell(x + dx, y + dy) == Cell::Air;
            let open = air(0, -1) || air(0, 1) || air(1, 0) || air(-1, 0);
            if z.cell(x, y) == Cell::Solid && open {
                all.push(Rect::new(x as f32 * TILE, y as f32 * TILE, TILE, TILE));
            }
        }
    }
    let mut twice = |r: Rect| all.extend([r; 8]);
    for r in &level.platforms {
        twice(*r);
    }
    for o in &z.objects {
        let feet = o.feet();
        match &o.kind {
            ObjKind::Gate(t) => {
                let r = Rect::from_feet(feet, 22.0, 42.0);
                twice(r);
                if *t == GateTrigger::Boss {
                    twice(r);
                }
            }
            ObjKind::Crumble | ObjKind::Conveyor { .. } => {
                twice(Rect::from_feet(feet, TILE, TILE));
            }
            _ => {}
        }
    }
    all
}
