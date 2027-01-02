//! Zone reachability: can a fresh character (no double jump, no wall jump — those are skill-tree
//! unlocks now) get to every exit, chest, shrine, waypoint, lever and station of a zone?
//!
//! It runs the real movement controller (`logic/movement.rs`, default parameters: one air
//! dash, no air jumps, no wall jump) against a pure tile collider of the zone: from every
//! standing spot it tries a fan of input patterns (walk, run off, jump with late steering,
//! running jump, air dash at a few moments) and records where the character can stand. A
//! breadth-first search over standing spots from the zone's entry points (spawn and every
//! exit's arrival) then tells what is reachable.
//!
//! Model choices (deliberately generous where the game is generous, strict where it is not):
//! gates count as open (they open by clearing / levers), breakables as gone, crumbling ledges
//! and conveyors as floors, secret walls as air, moving platforms as one-way floors anywhere
//! along their path. Hazards (spikes, vents) are ignored: they hurt but don't block.
//!
//! Tides (`logic/tide.rs`) are a union of two worlds: a **dry** one (low water, or a dive with
//! Down held: basins are plain pits you can fall into and walk through) and a **wet** one,
//! where a swimmer floats at every height the water can carry them to, bed to high water, as if
//! on one-way floors a tile apart (from the surface a jump is a full jump, so that is what a
//! tide is worth). Hops near a basin are tried in both. Boss floods don't count.
//!
//! Hollows (`logic/weight.rs`) are played as they are: the simulated body weighs what they make of
//! it, by the clock. Near a **turning** one every hop is tried from the start of its light half and
//! from the start of its heavy half (a player can always wait for either), with the clock running
//! on during the hop, so two hollows that are never light together never count as such. Boss
//! hollows (`scale`) don't count.
//!
//! Dust (`logic/daylight.rs`) that always has light on it is a plank. The rest counts as far as a player alone
//! gets over it in time, played through by the planner that knows the lights (`pilot/nav/lit.rs`): from a
//! wakelamp to firm ground within [`super::daylight::BURN_SHARE`] of its burn, in the clock's light as long as it
//! lasts, waiting for it on firm ground. Nobody ever *stands* there for good, so it is no spot of its own.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::daylight::Daylight;
use super::math::V2;
use super::movement::{Contacts, Controller, MoveInput, MoveParams};
use super::pilot::nav::Nav;
use super::tide::{self, Tide};
use super::weight::{self, Hollow, Pull};
use super::zone::{Cell, ObjKind, Side, TILE, ZoneDef};

/// Player body (matches `nodes/player.rs::HURTBOX`).
pub(crate) const BODY_W: f32 = 10.0;
pub(crate) const BODY_H: f32 = 26.0;
const DT: f32 = 1.0 / 60.0;

/// Jump stays pressed this long: past the top of a jump in a light hollow (0.82 s).
pub(crate) const HOLD: f32 = 1.0;
/// A hop is followed this long; near a hollow, where one floats, longer.
const HOP_SECS: f32 = 2.6;
const FLOAT_SECS: f32 = 6.0;
/// A hollow this close to a take-off (px sideways, above and below) may matter to a hop.
const HOLLOW_X: f32 = 14.0 * TILE;
const HOLLOW_UP: f32 = 10.0 * TILE;
const HOLLOW_DOWN: f32 = 30.0 * TILE;

/// A standing spot: feet in column `x`, on the floor at the bottom of row `y`.
pub type Spot = (i32, i32);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Floor {
    /// Solid box [x0, x1] x [y0, y1].
    Solid([f32; 4]),
    /// One-way surface at height y over [x0, x1].
    OneWay(f32, f32, f32),
}

/// Basins the clock (or nothing) moves; a boss's flood is no way up.
fn basins(z: &ZoneDef) -> Vec<Tide> {
    tide::tides(z)
        .into_iter()
        .filter(|t| !t.flood && t.high >= tide::LIFT_OFF)
        .collect()
}

/// Heights (feet y) a swimmer can hold in a basin: afloat at high water, and every tile below
/// down to the bed (the tide passes them all; in still water one swims there).
fn float_heights(t: &Tide) -> impl Iterator<Item = f32> {
    let top = t.floor_y - t.high + tide::FLOAT_DEPTH;
    let bed = t.floor_y - 6.0;
    (0..)
        .map(move |k| top + k as f32 * TILE)
        .take_while(move |y| *y < bed)
}

/// The zone as collision geometry.
#[derive(Clone)]
pub struct Collider {
    w: i32,
    h: i32,
    solid: Vec<bool>,
    /// Extra floors (one-way platforms, conveyors, crumbles, moving platforms) bucketed by
    /// the grid row(s) they occupy, so collision checks stay local.
    rows: Vec<Vec<Floor>>,
    /// Where one weighs more or less (a boss's hollow is level until its fight).
    hollows: Vec<Hollow>,
}

impl Collider {
    /// The zone at low water (basins are pits), with only the dust that always has light on it.
    pub fn new(z: &ZoneDef) -> Self {
        Self::build(z, &[], false)
    }

    /// The same with all its dust there, whatever light it needs (`pilot/nav/lit.rs` knows when that is so).
    pub(crate) fn dusty(z: &ZoneDef) -> Self {
        Self::build(z, &[], true)
    }

    /// The zone with a one-way floor wherever a swimmer can float (`None` without water).
    pub(crate) fn wet(z: &ZoneDef) -> Option<Self> {
        let basins = basins(z);
        (!basins.is_empty()).then(|| Self::build(z, &basins, false))
    }

    fn build(z: &ZoneDef, basins: &[Tide], dusty: bool) -> Self {
        let mut solid = vec![false; (z.width * z.height) as usize];
        let mut extra = Vec::new();
        for y in 0..z.height {
            for x in 0..z.width {
                match z.cell(x, y) {
                    Cell::Solid if !z.hidden(x, y) => solid[(y * z.width + x) as usize] = true,
                    Cell::OneWay => {
                        let (x0, y0) = (x as f32 * TILE, y as f32 * TILE);
                        // One floor per run of planks (fewer to check on every step).
                        match extra.last_mut() {
                            Some(Floor::OneWay(top, _, end)) if *top == y0 && *end == x0 => {
                                *end = x0 + TILE;
                            }
                            _ => extra.push(Floor::OneWay(y0, x0, x0 + TILE)),
                        }
                    }
                    _ => {}
                }
            }
        }
        let day = Daylight::new(z);
        let there = day.dust().iter().filter(|c| dusty || day.always(c));
        for c in there {
            let (x0, y0) = (c.cell.0 as f32 * TILE, c.cell.1 as f32 * TILE);
            extra.push(Floor::OneWay(y0, x0, x0 + TILE));
        }
        for o in &z.objects {
            let (x, y) = o.cell;
            let (x0, y0) = (x as f32 * TILE, y as f32 * TILE);
            match &o.kind {
                ObjKind::Conveyor { .. } => {
                    extra.push(Floor::Solid([x0, y0 + TILE / 2.0, x0 + TILE, y0 + TILE]));
                }
                ObjKind::Crumble => extra.push(Floor::OneWay(y0, x0, x0 + TILE)),
                ObjKind::Platform { dx, dy, .. } => {
                    // Top surface at the bottom of its cell, 46 px wide; every spot along the
                    // path (it carries you there).
                    let start = V2::new(x0 + TILE / 2.0, y0 + TILE);
                    let delta = V2::new(dx * TILE, dy * TILE);
                    let n = (delta.length() / 8.0).ceil().max(1.0) as i32;
                    for i in 0..=n {
                        let p = start + delta * (i as f32 / n as f32);
                        extra.push(Floor::OneWay(p.y, p.x - 23.0, p.x + 23.0));
                    }
                }
                _ => {}
            }
        }
        for t in basins {
            for y in float_heights(t) {
                extra.push(Floor::OneWay(y, t.x, t.x + t.w));
            }
        }
        let mut rows = vec![Vec::new(); (z.height + 2) as usize];
        let row = |y: f32| ((y / TILE).floor() as i32).clamp(0, z.height + 1) as usize;
        for f in extra {
            let (r0, r1) = match f {
                Floor::Solid(b) => (row(b[1]), row(b[3] - 0.01)),
                Floor::OneWay(top, ..) => (row(top - 0.5), row(top + 0.5)),
            };
            for row in &mut rows[r0..=r1] {
                row.push(f);
            }
        }
        Self {
            w: z.width,
            h: z.height,
            solid,
            rows,
            hollows: weight::hollows(z)
                .into_iter()
                .filter(|h| h.pull != Pull::Scale)
                .collect(),
        }
    }

    /// Any hollow at all? (Nothing to look up otherwise.)
    pub(crate) fn has_hollows(&self) -> bool {
        !self.hollows.is_empty()
    }

    pub(crate) fn hollows(&self) -> &[Hollow] {
        &self.hollows
    }

    /// The hops to try from (x, feet): `base`, and near a hollow the floats too, near a turning
    /// one all of them from the start of either half of its cycle.
    pub(crate) fn hops_at<'p>(
        &self,
        base: &'p [Pattern],
        x: f32,
        feet: f32,
    ) -> std::borrow::Cow<'p, [Pattern]> {
        let near = |h: &&Hollow| {
            let a = &h.area;
            x > a.pos.x - HOLLOW_X
                && x < a.pos.x + a.size.x + HOLLOW_X
                && a.pos.y + a.size.y > feet - HOLLOW_UP
                && a.pos.y < feet + HOLLOW_DOWN
        };
        let mut clocks: Vec<f64> = Vec::new();
        let mut floats = false;
        for h in self.hollows.iter().filter(near) {
            floats |= h.pull != Pull::Heavy;
            if h.turns() {
                clocks.extend(h.starts());
            }
        }
        if !floats {
            return std::borrow::Cow::Borrowed(base);
        }
        let mut pats = base.to_vec();
        pats.extend(floating());
        if clocks.is_empty() {
            return std::borrow::Cow::Owned(pats);
        }
        clocks.sort_by(f64::total_cmp);
        clocks.dedup();
        let all = clocks
            .iter()
            .flat_map(|c| pats.iter().map(|p| Pattern { clock: *c, ..*p }));
        std::borrow::Cow::Owned(all.collect())
    }

    fn floors_in(&self, y0: f32, y1: f32) -> impl Iterator<Item = &Floor> {
        let last = self.rows.len() as i32 - 1;
        let r0 = ((y0 / TILE).floor() as i32).clamp(0, last) as usize;
        let r1 = ((y1 / TILE).floor() as i32).clamp(0, last) as usize;
        self.rows[r0..=r1].iter().flatten()
    }

    /// `bare` with the dust there that bears just now.
    #[cfg(test)]
    pub(crate) fn relight(&mut self, bare: &Self, day: &Daylight) {
        self.rows.clone_from(&bare.rows);
        for c in day.dust().iter().filter(|c| day.left(c) > 0.0) {
            let (x, y) = (c.cell.0 as f32 * TILE, c.cell.1 as f32 * TILE);
            for row in &mut self.rows[(c.cell.1 - 1).max(0) as usize..=c.cell.1 as usize] {
                row.push(Floor::OneWay(y, x, x + TILE));
            }
        }
    }

    /// Makes a cell solid (a closed gate, for the player bot's planner: `logic/pilot`).
    pub(crate) fn block(&mut self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.solid[(y * self.w + x) as usize] = true;
        }
    }

    fn cell_solid(&self, x: i32, y: i32) -> bool {
        if y < 0 {
            // Open sky above a top exit is still rock elsewhere; exits are inside the grid.
            return true;
        }
        if x < 0 || x >= self.w || y >= self.h {
            return true;
        }
        self.solid[(y * self.w + x) as usize]
    }

    /// Does the box [x0,x1]x[y0,y1] overlap anything solid?
    pub(crate) fn hits_solid(&self, b: [f32; 4]) -> bool {
        let eps = 0.01;
        let (cx0, cx1) = (
            ((b[0] + eps) / TILE).floor() as i32,
            ((b[2] - eps) / TILE).floor() as i32,
        );
        let (cy0, cy1) = (
            ((b[1] + eps) / TILE).floor() as i32,
            ((b[3] - eps) / TILE).floor() as i32,
        );
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                if self.cell_solid(cx, cy) {
                    return true;
                }
            }
        }
        self.floors_in(b[1], b[3]).any(|f| match f {
            Floor::Solid(s) => b[0] < s[2] && b[2] > s[0] && b[1] < s[3] && b[3] > s[1],
            Floor::OneWay(..) => false,
        })
    }

    /// One-way surface the feet cross when moving down from `y0` to `y1` at `x`.
    fn one_way_landing(&self, x: f32, y0: f32, y1: f32) -> Option<f32> {
        let half = BODY_W / 2.0;
        self.floors_in(y0 - 1.0, y1 + 1.0)
            .filter_map(|f| match *f {
                Floor::OneWay(top, a, b)
                    if x + half > a && x - half < b && y0 <= top + 0.01 && y1 >= top =>
                {
                    Some(top)
                }
                _ => None,
            })
            .min_by(|a, b| a.total_cmp(b))
    }

    pub(crate) fn body(x: f32, feet: f32) -> [f32; 4] {
        [x - BODY_W / 2.0, feet - BODY_H, x + BODY_W / 2.0, feet]
    }

    pub(crate) fn on_floor(&self, x: f32, feet: f32) -> bool {
        self.hits_solid(Self::body(x, feet + 1.0))
            || self.one_way_landing(x, feet, feet + 1.0).is_some()
    }

    pub(crate) fn wall(&self, x: f32, feet: f32) -> i8 {
        if self.hits_solid(Self::body(x - 1.0, feet - 1.0)) {
            -1
        } else if self.hits_solid(Self::body(x + 1.0, feet - 1.0)) {
            1
        } else {
            0
        }
    }

    /// Moves the body by `d`, x then y, stopping at solids / one-way tops. Returns the new
    /// position and the velocity with blocked components zeroed.
    pub(crate) fn slide(&self, mut x: f32, mut feet: f32, d: V2, mut vel: V2) -> (f32, f32, V2) {
        let steps = (d.x.abs().max(d.y.abs()) / 2.0).ceil().max(1.0) as i32;
        let (sx, sy) = (d.x / steps as f32, d.y / steps as f32);
        for _ in 0..steps {
            if sx != 0.0 {
                if self.hits_solid(Self::body(x + sx, feet)) {
                    vel.x = 0.0;
                } else {
                    x += sx;
                }
            }
            if sy != 0.0 {
                let ny = feet + sy;
                if self.hits_solid(Self::body(x, ny)) {
                    vel.y = 0.0;
                } else if sy > 0.0
                    && let Some(top) = self.one_way_landing(x, feet, ny)
                {
                    feet = top;
                    vel.y = 0.0;
                } else {
                    feet = ny;
                }
            }
        }
        (x, feet, vel)
    }

    /// The standing spot at feet position (x, feet), if standing.
    pub(crate) fn spot(&self, x: f32, feet: f32) -> Spot {
        (
            (x / TILE).floor() as i32,
            ((feet - 0.5) / TILE).floor() as i32,
        )
    }
}

/// One input pattern for a hop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pattern {
    /// Horizontal input before / after `turn_t`.
    pub dir0: f32,
    pub dir1: f32,
    pub turn_t: f32,
    pub jump: bool,
    /// Air dash at this time (seconds after take-off), in `dir1`.
    pub dash_t: Option<f32>,
    /// Second jump press at this time (only with air jumps / wall jump).
    pub jump2_t: Option<f32>,
    /// Start with full run speed in `dir0` (a running start).
    pub running: bool,
    /// The shared clock when it starts (turning hollows).
    pub clock: f64,
}

/// Letting go of every key.
const IDLE: Pattern = Pattern {
    dir0: 0.0,
    dir1: 0.0,
    turn_t: 0.0,
    jump: false,
    dash_t: None,
    jump2_t: None,
    running: false,
    clock: 0.0,
};

impl Pattern {
    /// The input of this pattern `t` seconds after it started (`dt`: the frame).
    pub(crate) fn input(&self, t: f32, dt: f32) -> MoveInput {
        let dir = if t < self.turn_t {
            self.dir0
        } else {
            self.dir1
        };
        MoveInput {
            x: dir,
            jump_pressed: self.jump
                && (t < dt * 0.5 || self.jump2_t.is_some_and(|j| t < j + dt * 0.5 && t + dt > j)),
            jump_held: self.jump && t < self.jump2_t.map_or(HOLD, |j| j + 0.5),
            dash_pressed: self.dash_t.is_some_and(|d| t < d + dt * 0.5 && t + dt > d),
            ..Default::default()
        }
    }
}

pub(crate) fn patterns(params: MoveParams) -> Vec<Pattern> {
    let mut out = Vec::new();
    if params.air_jumps > 0 || params.wall_jump {
        for d in [-1.0f32, 0.0, 1.0] {
            for j2 in [0.25, 0.4, 0.55] {
                for d1 in [-1.0f32, 1.0] {
                    out.push(Pattern {
                        dir0: d,
                        dir1: d1,
                        turn_t: j2,
                        jump: true,
                        dash_t: None,
                        jump2_t: Some(j2),
                        running: d != 0.0,
                        clock: 0.0,
                    });
                }
            }
        }
    }
    for d in [-1.0f32, 1.0] {
        // Walk / run off a ledge, with or without an air dash.
        for dash in [None, Some(0.08), Some(0.25)] {
            out.push(Pattern {
                dir0: d,
                dir1: d,
                turn_t: 0.0,
                jump: false,
                dash_t: dash,
                jump2_t: None,
                running: true,
                clock: 0.0,
            });
        }
        for running in [false, true] {
            for dash in [None, Some(0.2), Some(0.35), Some(0.5)] {
                out.push(Pattern {
                    dir0: d,
                    dir1: d,
                    turn_t: 0.0,
                    jump: true,
                    dash_t: dash,
                    jump2_t: None,
                    running,
                    clock: 0.0,
                });
            }
        }
        // Straight up, then steer (onto a ledge right above-beside).
        for turn in [0.12, 0.22, 0.32] {
            for dash in [None, Some(turn + 0.05)] {
                out.push(Pattern {
                    dir0: 0.0,
                    dir1: d,
                    turn_t: turn,
                    jump: true,
                    dash_t: dash,
                    jump2_t: None,
                    running: false,
                    clock: 0.0,
                });
            }
        }
        // Jump one way, drift back (over a ledge lip).
        out.push(Pattern {
            dir0: d,
            dir1: -d,
            turn_t: 0.3,
            jump: true,
            dash_t: None,
            jump2_t: None,
            running: true,
            clock: 0.0,
        });
    }
    out.push(Pattern {
        dir0: 0.0,
        dir1: 0.0,
        turn_t: 0.0,
        jump: true,
        dash_t: None,
        jump2_t: None,
        running: false,
        clock: 0.0,
    });
    out
}

/// What only pays where one floats: steering late, turning back late, a late dash, and dropping
/// off an edge and back under it.
fn floating() -> impl Iterator<Item = Pattern> {
    [-1.0f32, 1.0].into_iter().flat_map(|d| {
        let jump = Pattern { jump: true, ..IDLE };
        let up = [0.55, 0.85, 1.2].into_iter().flat_map(move |turn_t| {
            [None, Some(turn_t + 0.05)].map(|dash_t| Pattern {
                dir1: d,
                turn_t,
                dash_t,
                ..jump
            })
        });
        let back = [0.55, 0.85, 1.2].map(|turn_t| Pattern {
            dir0: d,
            dir1: -d,
            turn_t,
            running: true,
            ..jump
        });
        let far = [0.8, 1.2, 1.6].map(|t| Pattern {
            dir0: d,
            dir1: d,
            dash_t: Some(t),
            running: true,
            ..jump
        });
        // Letting go half-way: a float that would carry too far.
        let short = [0.4, 0.8].map(|turn_t| Pattern {
            dir0: d,
            turn_t,
            running: true,
            ..jump
        });
        let off = [0.2, 0.4].into_iter().flat_map(move |turn_t| {
            [0.0, -d].map(|dir1| Pattern {
                dir0: d,
                dir1,
                turn_t,
                running: true,
                ..IDLE
            })
        });
        up.chain(back).chain(far).chain(short).chain(off)
    })
}

/// Everything one hop from a spot touches: spots stood on (with the exact feet position of
/// the first time) and cells the body overlapped.
pub(crate) struct Hop {
    /// (spot, x, feet, seconds after the start).
    pub spots: Vec<(Spot, f32, f32, f32)>,
    pub cells: Vec<(i32, i32)>,
    /// The turning hollows it went through (bits: indices into [`Collider::hollows`]).
    pub turning: u32,
}

/// Plays `p` from standing at (x, feet).
pub(crate) fn hop(c: &Collider, params: MoveParams, x: f32, feet: f32, p: Pattern) -> Hop {
    let mut ctl = Controller::new(params);
    let mut vel = V2::new(
        if p.running {
            p.dir0 * params.run_speed
        } else {
            0.0
        },
        0.0,
    );
    let (mut x, mut feet) = (x, feet);
    let mut out = Hop {
        spots: Vec::new(),
        cells: Vec::new(),
        turning: 0,
    };
    let longest = if c.has_hollows() {
        FLOAT_SECS
    } else {
        HOP_SECS
    };
    let mut left_ground = false;
    let mut t = 0.0;
    let mut last_cell = (i32::MIN, i32::MIN);
    while t < longest {
        let on_floor = c.on_floor(x, feet);
        if on_floor {
            let s = c.spot(x, feet);
            if out.spots.last().map(|l| l.0) != Some(s) {
                out.spots.push((s, x, feet, t));
            }
            if left_ground && t > 0.05 {
                break;
            }
        } else {
            left_ground = true;
        }
        // Walking along a floor: neighbouring spots chain on from each other, so a hop that
        // is still on the ground after a few steps has shown all it can.
        if !left_ground && t > 0.25 {
            break;
        }
        let input = p.input(t, DT);
        let contacts = Contacts {
            on_floor,
            wall: c.wall(x, feet),
        };
        if c.has_hollows() {
            let (at, clock) = (V2::new(x, feet), p.clock + f64::from(t));
            ctl.weight = weight::weight_at(&c.hollows, at, clock, None);
            for (i, h) in c.hollows.iter().enumerate() {
                if h.turns() && h.holds(at) {
                    out.turning |= 1 << (i % 32);
                }
            }
        }
        let (v, _) = ctl.step(DT, &input, contacts, vel);
        let (nx, nf, nv) = c.slide(x, feet, v * DT, v);
        x = nx;
        feet = nf;
        vel = nv;
        // The cell the game tests for exits (`ZoneDef::exit_for_feet`: 12 px above the feet).
        let cell = (
            (x / TILE).floor() as i32,
            ((feet - 12.0) / TILE).floor() as i32,
        );
        if cell != last_cell {
            last_cell = cell;
            out.cells.push(cell);
        }
        t += DT;
        if feet > (c.h as f32 + 2.0) * TILE {
            break;
        }
    }
    out
}

/// Reachable spots and touched cells of a zone.
#[derive(Debug, Default)]
pub struct Reach {
    pub spots: BTreeSet<Spot>,
    pub cells: BTreeSet<(i32, i32)>,
}

/// Spots one hop from a spot, and the cells the body crossed on the way.
type Edges = (Vec<Spot>, Vec<(i32, i32)>);

/// A zone's movement graph, built lazily (each spot's hops are simulated once and reused
/// for every entry point).
#[derive(Clone)]
pub struct ZoneGraph<'a> {
    zone: &'a ZoneDef,
    c: Collider,
    /// The same world with the water to float on, and its basins.
    wet: Option<Collider>,
    basins: Vec<Tide>,
    params: MoveParams,
    pats: Vec<Pattern>,
    /// Exact feet positions a spot was first stood at.
    pos: BTreeMap<Spot, Vec<(f32, f32)>>,
    edges: BTreeMap<Spot, Edges>,
    /// For the ways over dust that comes and goes (`None`: there is none).
    lit: Option<Box<Nav>>,
    /// How far from a ledge's end the middle of the body is at a take-off, at least.
    lip: f32,
}

impl<'a> ZoneGraph<'a> {
    pub fn new(zone: &'a ZoneDef, params: MoveParams) -> Self {
        Self {
            zone,
            c: Collider::new(zone),
            wet: Collider::wet(zone),
            basins: basins(zone),
            params,
            pats: patterns(params),
            pos: BTreeMap::new(),
            edges: BTreeMap::new(),
            lit: Self::over_dust(zone, params),
            lip: BODY_W / 2.0 + 0.5,
        }
    }

    fn over_dust(zone: &ZoneDef, params: MoveParams) -> Option<Box<Nav>> {
        if !zone.objects.iter().any(|o| o.kind == ObjKind::Dust) {
            return None;
        }
        Some(Box::new(Nav::new(zone, params, &[]))).filter(|n| n.is_lit())
    }

    /// Did a hop pass through (or right by) a basin's water?
    fn touches_water(&self, h: &Hop) -> bool {
        h.cells.iter().any(|&(x, y)| {
            let (x, y) = (x as f32 * TILE, y as f32 * TILE);
            self.basins.iter().any(|t| {
                x + 2.0 * TILE > t.x
                    && x - TILE < t.x + t.w
                    && y + 3.0 * TILE > t.floor_y - t.high
                    && y - TILE < t.floor_y
            })
        })
    }

    /// Is there a real floor to jump or paddle onto from floating in `at`, on side `dir`?
    fn shore(&self, at: Spot, dir: i32) -> bool {
        (1..=7).any(|dx| {
            (-5..=2).any(|dy| {
                let (x, y) = (at.0 + dir * dx, at.1 + dy);
                let mid = (x as f32 + 0.5) * TILE;
                let f = (y + 1) as f32 * TILE;
                self.c.on_floor(mid, f) && !self.c.hits_solid(Collider::body(mid, f))
            })
        })
    }

    fn note(&mut self, h: &Hop) {
        for &(s, x, f, _) in &h.spots {
            let v = self.pos.entry(s).or_default();
            if v.len() < 2 && !v.iter().any(|&(_, pf)| (pf - f).abs() < 0.5) {
                v.push((x, f));
            }
        }
    }

    /// Where a hop from spot `s` starts: the places in its cell where the body stands.
    fn starts(&self, s: Spot) -> Vec<(f32, f32)> {
        let mut starts: Vec<(f32, f32)> = Vec::new();
        let cx = s.0 as f32 * TILE;
        let feet_grid = (s.1 + 1) as f32 * TILE;
        let mut feets = vec![feet_grid];
        feets.extend(self.pos.get(&s).into_iter().flatten().map(|&(_, f)| f));
        for f in feets {
            // The middle of the cell, plus the edge when it is a ledge (a running jump goes
            // farther from the lip); along a floor the neighbours cover the rest.
            let mut xs = vec![cx + TILE / 2.0];
            for (edge, probe) in [
                (cx + self.lip, cx - BODY_W / 2.0 - 1.0),
                (cx + TILE - self.lip, cx + TILE + BODY_W / 2.0 + 1.0),
            ] {
                if !self.c.on_floor(probe, f) {
                    xs.push(edge);
                }
            }
            for x in xs {
                // Only from positions where the body actually fits standing there.
                if !self.c.hits_solid(Collider::body(x, f))
                    && self.c.on_floor(x, f)
                    && self.firm(x, f)
                    && !starts.iter().any(|&(sx, sf)| sx == x && sf == f)
                {
                    starts.push((x, f));
                }
            }
        }
        starts
    }

    /// The ledge goes on for `lip` to both sides (one too short for that counts as it is).
    fn firm(&self, x: f32, f: f32) -> bool {
        let far = self.lip + BODY_W / 2.0 - 0.5;
        self.lip < BODY_W || self.c.on_floor(x - far, f) == self.c.on_floor(x + far, f)
    }

    fn succ(&mut self, s: Spot) -> Edges {
        if let Some(e) = self.edges.get(&s) {
            return e.clone();
        }
        let starts = self.starts(s);
        let cx = s.0 as f32 * TILE;
        let mut next = BTreeSet::new();
        let mut cells = BTreeSet::new();
        let mut hops = Vec::new();
        for (x, f) in starts {
            for p in self.c.hops_at(&self.pats, x, f).iter() {
                let dry = hop(&self.c, self.params, x, f, *p);
                let wet = self.wet.as_ref().filter(|_| self.touches_water(&dry));
                hops.extend(wet.map(|w| hop(w, self.params, x, f, *p)));
                hops.push(dry);
            }
        }
        // Afloat in this cell. Open water needs no simulation: one swims a cell to either side
        // or a level up or down. Jumps (and strokes over an edge) are tried where there is
        // something to land on; letting go sinks to whatever is below.
        let x = cx + TILE / 2.0;
        let mut swum = Vec::new();
        if let Some(wet) = &self.wet {
            let afloat = |x: f32, f: f32| {
                !self.c.on_floor(x, f)
                    && wet.on_floor(x, f)
                    && !wet.hits_solid(Collider::body(x, f))
            };
            for &(_, f) in self.pos.get(&s).into_iter().flatten() {
                if !afloat(x, f) {
                    continue;
                }
                let below = self.c.one_way_landing(x, f, f + TILE).is_none();
                for (nx, nf, open) in [
                    (x - TILE, f, true),
                    (x + TILE, f, true),
                    (x, f - TILE, true),
                    (x, f + TILE, below),
                ] {
                    if open && afloat(nx, nf) {
                        swum.push((self.c.spot(nx, nf), nx, nf));
                    }
                }
                hops.push(hop(&self.c, self.params, x, f, IDLE));
                for dir in [-1, 1] {
                    if !self.shore((s.0, s.1), dir) {
                        continue;
                    }
                    for p in &self.pats {
                        // (No run-up in the water.)
                        if p.dir1 == dir as f32 && !(p.jump && p.running) {
                            hops.push(hop(wet, self.params, x, f, *p));
                        }
                    }
                }
            }
        }
        for (spot, nx, nf) in swum {
            let v = self.pos.entry(spot).or_default();
            if v.len() < 2 && !v.iter().any(|&(_, pf)| (pf - nf).abs() < 0.5) {
                v.push((nx, nf));
            }
            next.insert(spot);
            cells.insert((spot.0, ((nf - 12.0) / TILE).floor() as i32));
        }
        if let Some(nav) = &mut self.lit {
            for s in nav.crossings(s) {
                next.insert(s);
                cells.extend([s, (s.0, s.1 - 1)]);
            }
        }
        for h in hops {
            self.note(&h);
            next.extend(h.spots.iter().map(|t| t.0));
            cells.extend(h.cells);
        }
        let e = (next.into_iter().collect(), cells.into_iter().collect());
        self.edges.insert(s, e.clone());
        e
    }

    /// Everything reachable from feet positions `entries`.
    pub fn explore(&mut self, entries: &[V2]) -> Reach {
        self.explore_while(entries, || true).unwrap_or_default()
    }

    /// [`Self::explore`], given up (`None`) once `go` says no (the debug view's background
    /// check when the game quits).
    pub fn explore_while(&mut self, entries: &[V2], go: impl Fn() -> bool) -> Option<Reach> {
        let mut r = Reach::default();
        let mut queue = VecDeque::new();
        for e in entries {
            // Settle the entry onto the floor (side arrivals stand; top-exit arrivals fall).
            let mut hops = vec![hop(&self.c, self.params, e.x, e.y - 0.5, IDLE)];
            if let Some(wet) = &self.wet
                && self.touches_water(&hops[0])
            {
                hops.push(hop(wet, self.params, e.x, e.y - 0.5, IDLE));
            }
            for h in hops {
                self.note(&h);
                for (s, ..) in h.spots {
                    if r.spots.insert(s) {
                        queue.push_back(s);
                    }
                }
                r.cells.extend(h.cells);
            }
        }
        while let Some(s) = queue.pop_front() {
            if !go() {
                return None;
            }
            let (next, cells) = self.succ(s);
            r.cells.extend(cells);
            for s2 in next {
                if r.spots.insert(s2) {
                    queue.push_back(s2);
                }
            }
        }
        Some(r)
    }

    pub fn zone(&self) -> &ZoneDef {
        self.zone
    }
}

/// For the way-out check (`logic/way_out.rs`), which starts anywhere instead of at an entrance.
#[cfg(test)]
impl ZoneGraph<'_> {
    /// Shuts a gate: its three cells are rock.
    pub(crate) fn shut(&mut self, (x, y): (i32, i32)) {
        self.wall_up(&[(x, y - 2), (x, y - 1), (x, y)]);
    }

    /// Makes cells rock. What has been worked out and stays clear of them is kept.
    fn wall_up(&mut self, cells: &[(i32, i32)]) {
        for &(x, y) in cells {
            self.c.block(x, y);
            if let Some(wet) = &mut self.wet {
                wet.block(x, y);
            }
            if let Some(nav) = &mut self.lit {
                nav.block(x, y);
            }
        }
        // (Cells are crossed with the body's middle: its feet and head are within two of it.)
        let by = |c: &(i32, i32)| {
            cells
                .iter()
                .any(|(x, y)| (c.0 - x).abs() <= 1 && (c.1 - y).abs() <= 2)
        };
        self.edges
            .retain(|s, (_, cells)| !by(s) && !cells.iter().any(by));
    }

    /// The same graph for a copy of the zone with its exits walled up (a Sounding room).
    pub(crate) fn walled<'b>(&self, zone: &'b ZoneDef) -> ZoneGraph<'b> {
        let mut g = ZoneGraph {
            zone,
            c: self.c.clone(),
            wet: self.wet.clone(),
            basins: self.basins.clone(),
            params: self.params,
            pats: self.pats.clone(),
            pos: self.pos.clone(),
            edges: self.edges.clone(),
            lit: None,
            lip: self.lip,
        };
        let new = Collider::new(zone);
        let filled: Vec<(i32, i32)> = (0..new.solid.len())
            .filter(|i| new.solid[*i] && !g.c.solid[*i])
            .map(|i| (i as i32 % new.w, i as i32 / new.w))
            .collect();
        g.wall_up(&filled);
        assert!(g.c.solid == new.solid, "{}: rock taken away", zone.id);
        // (Planks in a filled shaft are gone.)
        g.c = new;
        g.wet = Collider::wet(zone);
        g.lit = Self::over_dust(zone, self.params);
        g
    }

    /// One more thing to try: stepping off an edge and letting go. (Whoever keeps pushing into
    /// the far wall of a shaft slides down it slowly, longer than a hop is followed.)
    pub(crate) fn step_off_too(&mut self) {
        for d in [-1.0, 1.0] {
            for turn_t in [0.1, 0.2] {
                self.pats.push(Pattern {
                    dir0: d,
                    turn_t,
                    running: true,
                    ..IDLE
                });
            }
        }
    }

    pub(crate) fn ground(&self) -> &Collider {
        &self.c
    }

    /// The body stands at (x, feet): takes note of it and gives its spot, if hops start there.
    pub(crate) fn stand(&mut self, x: f32, feet: f32) -> Option<Spot> {
        if self.c.hits_solid(Collider::body(x, feet)) || !self.c.on_floor(x, feet) {
            return None;
        }
        let s = self.c.spot(x, feet);
        let v = self.pos.entry(s).or_default();
        if v.len() < 2 && !v.iter().any(|&(_, pf)| (pf - feet).abs() < 0.5) {
            v.push((x, feet));
        }
        (!self.starts(s).is_empty()).then_some(s)
    }

    /// Spots one hop from `s` and the cells crossed on the way. On the outermost lip of a floor or
    /// a basin (the body's middle is past it) no hop starts: one moves a cell in first.
    pub(crate) fn hops(&mut self, s: Spot) -> (Vec<Spot>, Vec<(i32, i32)>) {
        if !self.starts(s).is_empty() {
            return self.succ(s);
        }
        let mut out = self.succ(s);
        let feet: Vec<f32> = self
            .pos
            .get(&s)
            .into_iter()
            .flatten()
            .map(|p| p.1)
            .collect();
        for n in [(s.0 - 1, s.1), (s.0 + 1, s.1)] {
            let x = (n.0 as f32 + 0.5) * TILE;
            let mut there = !self.starts(n).is_empty();
            for f in &feet {
                let holds =
                    |c: &Collider| c.on_floor(x, *f) && !c.hits_solid(Collider::body(x, *f));
                if holds(&self.c) || self.wet.as_ref().is_some_and(holds) {
                    self.pos.entry(n).or_default().push((x, *f));
                    there = true;
                }
            }
            if there && !out.0.contains(&n) {
                out.0.push(n);
            }
        }
        out
    }
}

/// Everything reachable in `z` from feet positions `entries`.
pub fn explore(z: &ZoneDef, entries: &[V2], params: MoveParams) -> Reach {
    ZoneGraph::new(z, params).explore(entries)
}

/// Things a player must be able to get to, with a name for the report.
pub fn targets(z: &ZoneDef) -> Vec<(String, Target)> {
    let mut out = Vec::new();
    for e in &z.exits {
        out.push((
            format!("exit {} -> {}", e.digit, e.target_zone),
            Target::Cells(e.cells.clone(), e.side),
        ));
    }
    for o in &z.objects {
        let what = match &o.kind {
            ObjKind::Chest { .. } => "chest",
            ObjKind::Shrine => "shrine",
            ObjKind::Waypoint => "waypoint",
            ObjKind::Lever => "lever",
            ObjKind::Merchant => "merchant",
            ObjKind::Station(_) => "station",
            ObjKind::Node { .. } => "resource node",
            ObjKind::Craft(_) => "craft station",
            ObjKind::Npc(_) => "npc",
            ObjKind::TrialGate => "trial gate",
            ObjKind::TrialBell => "trial bell",
            ObjKind::Plate(_) => "plate",
            ObjKind::TrialLantern => "lantern",
            ObjKind::TrialAltar => "altar",
            ObjKind::Lodge(o) => o.tag(),
            _ => continue,
        };
        out.push((
            format!("{what} {} at {:?}", o.id, o.cell),
            Target::Stand(o.cell),
        ));
    }
    out
}

pub enum Target {
    /// Exit cells (the body must overlap one), on this side of the map.
    Cells(Vec<(i32, i32)>, Side),
    /// An object in this cell: stand in it or next to it.
    Stand((i32, i32)),
}

impl Reach {
    pub fn reaches(&self, t: &Target) -> bool {
        t.hit(self)
    }
}

impl Target {
    pub fn hit(&self, r: &Reach) -> bool {
        match self {
            Target::Cells(cells, _) => cells.iter().any(|c| r.cells.contains(c)),
            Target::Stand((x, y)) => (-1..=1).any(|dx| r.spots.contains(&(x + dx, *y))),
        }
    }
}

/// Every target of `z` that a character without air jumps or wall jumps can't reach from
/// any of the zone's entry points (spawn + exit arrivals).
pub fn unreachable(z: &ZoneDef) -> Vec<String> {
    let mut entries = vec![z.spawn];
    entries.extend(z.exits.iter().map(|e| e.arrival));
    let r = explore(z, &entries, MoveParams::default());
    targets(z)
        .into_iter()
        .filter(|(_, t)| !r.reaches(t))
        .map(|(n, _)| n)
        .collect()
}

/// Walks the whole world the way a new character must: starting at the start zone's spawn,
/// a zone is entered through an exit only if that exit can be reached from where the player
/// came in (so one-way drops count one way). Returns every zone or target that can't be
/// reached that way, with `params` (default: no double jump, no wall jump).
pub fn world_unreachable(w: &super::world::WorldDef, params: MoveParams) -> Vec<String> {
    unreached(w, &world_reach(w, params))
}

/// [`world_unreachable`] from a finished [`world_reach`].
fn unreached(w: &super::world::WorldDef, reached: &BTreeMap<String, Reach>) -> Vec<String> {
    let mut bad = Vec::new();
    for z in w.zones.values() {
        let Some(r) = reached.get(&z.id) else {
            bad.push(format!("{}: zone never entered", z.id));
            continue;
        };
        for (name, t) in targets(z) {
            if !t.hit(r) {
                bad.push(format!("{}: {name}", z.id));
            }
        }
    }
    bad
}

/// Where a new character can get to, per zone, walking the world from the start zone's spawn
/// (entering a zone only through an exit reachable from where they came in).
pub fn world_reach(w: &super::world::WorldDef, params: MoveParams) -> BTreeMap<String, Reach> {
    let from = zone_reaches(w, params);
    // State: (zone, entry exit digit or None for the spawn).
    let mut seen: BTreeSet<(String, Option<char>)> = BTreeSet::new();
    let mut queue: VecDeque<(String, Option<char>)> = VecDeque::new();
    let start = (w.start.clone(), None);
    seen.insert(start.clone());
    queue.push_back(start);
    let mut reached: BTreeMap<String, Reach> = BTreeMap::new();
    while let Some((zid, entry)) = queue.pop_front() {
        // Respawning at a shrine / resting at a waypoint puts you there too (a fallback
        // the player always has once they reached it), so their spots are entries as well.
        let Some(z) = w.zones.get(&zid) else {
            continue;
        };
        let Some(r) = from.get(&(z.id.as_str(), entry)) else {
            continue;
        };
        for e in &z.exits {
            if Target::Cells(e.cells.clone(), e.side).hit(r) {
                let next = (e.target_zone.clone(), Some(e.target_exit));
                if seen.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
        let acc = reached.entry(zid).or_default();
        acc.spots.extend(&r.spots);
        acc.cells.extend(&r.cells);
    }
    reached
}

/// What each entry (an exit's arrival; the start zone's spawn) of every zone reaches. Zones are
/// independent, so they are shared out over a few threads, the biggest first.
fn zone_reaches(
    w: &super::world::WorldDef,
    params: MoveParams,
) -> BTreeMap<(&str, Option<char>), Reach> {
    let mut zones: Vec<&ZoneDef> = w.zones.values().collect();
    zones.sort_by_key(|z| std::cmp::Reverse(z.width * z.height));
    par_map(&zones, |z| {
        let mut g = ZoneGraph::new(z, params);
        let mut out = Vec::new();
        if z.id == w.start {
            out.push(((z.id.as_str(), None), g.explore(&[z.spawn])));
        }
        for e in &z.exits {
            out.push(((z.id.as_str(), Some(e.digit)), g.explore(&[e.arrival])));
        }
        out
    })
    .into_iter()
    .flatten()
    .collect()
}

/// `f` of every item, shared out over up to four threads (exploring a zone takes seconds in a
/// debug build). Results come in no particular order.
pub(crate) fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|sc| {
        let work: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut out = Vec::new();
                    while let Some(x) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                        out.push(f(x));
                    }
                    out
                })
            })
            .collect();
        work.into_iter()
            .flat_map(|h| h.join().expect("reach worker"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::world::WorldDef;
    use std::path::Path;

    fn parse(src: &str) -> ZoneDef {
        ZoneDef::parse(src).unwrap_or_else(|e| panic!("{e:?}"))
    }

    /// The real world and what a new character reaches in it (shared: the slowest thing here).
    fn world() -> &'static (WorldDef, BTreeMap<String, Reach>) {
        static W: std::sync::OnceLock<(WorldDef, BTreeMap<String, Reach>)> =
            std::sync::OnceLock::new();
        W.get_or_init(|| {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
            let w = WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")));
            let r = world_reach(&w, MoveParams::default());
            (w, r)
        })
    }

    /// A ledge 7 tiles over the floor, with this hollow over both.
    fn loft(hollow: &str) -> ZoneDef {
        parse(&format!(
            "zone t\nname T\nbiome dusk\nmap 0 0\nlegend h {hollow}\ngrid\n\
             ##############\n\
             #............#\n\
             #............#\n\
             #............#\n\
             #..........C.#\n\
             #.......######\n\
             #.......######\n\
             #.......######\n\
             #.......######\n\
             #.......######\n\
             #.......######\n\
             #h..P...######\n\
             ##############\nend\n"
        ))
    }

    #[test]
    fn a_light_hollow_makes_seven_tiles_a_jump() {
        assert_eq!(unreachable(&loft("deco lantern")).len(), 1);
        let z = loft("hollow 12 11 light");
        assert!(unreachable(&z).is_empty(), "{:?}", unreachable(&z));
        // A turning one is light half of the time: whoever waits gets up.
        let z = loft("hollow 12 11 turn 12 5");
        assert!(unreachable(&z).is_empty(), "{:?}", unreachable(&z));
        assert_eq!(unreachable(&loft("hollow 12 11 heavy")).len(), 1);
        assert_eq!(
            unreachable(&loft("hollow 12 11 scale")).len(),
            1,
            "a boss's"
        );
        assert_eq!(unreachable(&loft("hollow 12 2 light")).len(), 1, "too low");
    }

    /// The way up to Farthing was a light well that ended where its ledges began: one rose far enough only from
    /// the last ten pixels of each, 70 ms of a run. No way leads over such a leap (to a chest it may).
    #[test]
    fn nobody_has_to_leap_from_the_tip_of_a_ledge_into_a_hollow() {
        let zones: Vec<&ZoneDef> = world()
            .0
            .zones
            .values()
            .filter(|z| !weight::hollows(z).is_empty())
            .collect();
        let bad = par_map(&zones, |z| {
            let params = MoveParams::default();
            let (mut all, mut firm) = (ZoneGraph::new(z, params), ZoneGraph::new(z, params));
            firm.lip = 12.0;
            let mut bad = Vec::new();
            for e in &z.exits {
                let (a, f) = (all.explore(&[e.arrival]), firm.explore(&[e.arrival]));
                for (name, t) in targets(z) {
                    if !name.starts_with("chest") && t.hit(&a) && !t.hit(&f) {
                        bad.push(format!("{}: {name} from exit {}", z.id, e.digit));
                    }
                }
            }
            bad
        });
        assert!(zones.len() > 4 && bad.concat().is_empty(), "{bad:#?}");
    }

    #[test]
    fn a_heavy_hollow_leaves_steps_of_one_tile() {
        let z = |hollow: &str, step: &str| {
            parse(&format!(
                "zone t\nname T\nbiome dusk\nmap 0 0\nlegend h {hollow}\ngrid\n\
                 ##############\n\
                 #............#\n\
                 #............#\n\
                 #............#\n\
                 #............#\n\
                 #..........C.#\n\
                 #.......######\n\
                 #h..P.{step}######\n\
                 ##############\nend\n"
            ))
        };
        assert!(unreachable(&z("deco lantern", "..")).is_empty());
        assert_eq!(unreachable(&z("hollow 12 7 heavy", "..")).len(), 1);
        assert!(unreachable(&z("hollow 12 7 heavy", "##")).is_empty());
    }

    #[test]
    fn hollows_that_are_never_light_together_are_not_one_big_one() {
        // A flat gap of 14 tiles over a pit with no way out: a float across both halves.
        let z = |phase: f32| {
            parse(&format!(
                "zone t\nname T\nbiome dusk\nmap 0 0\nlegend a hollow 10 21 turn 10 0\n\
                 legend b hollow 10 21 turn 10 {phase}\ngrid\n\
                 ######################\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #....................#\n\
                 #.P................C.#\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 ####..............####\n\
                 #a#########b##########\n\
                 ######################\nend\n"
            ))
        };
        assert!(unreachable(&z(0.0)).is_empty(), "both light");
        assert_eq!(unreachable(&z(5.0)).len(), 1, "one light, one heavy");
    }

    /// A pit with a chest ledge 7 tiles over its bed, under the given water.
    fn pool(tide: &str) -> ZoneDef {
        parse(&format!(
            "zone t\nname T\nbiome tide\nmap 0 0\nlegend t {tide}\ngrid\n\
             ############\n\
             #..........#\n\
             #........C.#\n\
             #......#####\n\
             #......#####\n\
             #......#####\n\
             #......#####\n\
             #......#####\n\
             #......#####\n\
             #t.P...#####\n\
             ############\nend\n"
        ))
    }

    #[test]
    fn high_water_lifts_you_to_a_ledge_a_jump_cannot_reach() {
        assert_eq!(unreachable(&pool("deco lantern")).len(), 1, "dry: too high");
        let z = pool("tide 6 1 6 14");
        assert!(unreachable(&z).is_empty(), "{:?}", unreachable(&z));
        // Still water does it too, and falling back in is no trap.
        assert!(unreachable(&pool("tide 6 1 6 0")).is_empty());
    }

    #[test]
    fn a_ledge_far_over_high_water_stays_out_of_reach() {
        assert_eq!(unreachable(&pool("tide 6 1 3 14")).len(), 1);
        assert_eq!(unreachable(&pool("flood 6 6")).len(), 1, "a boss's flood");
        // Water only lifts inside its basin.
        assert_eq!(
            unreachable(&pool("tide 1 1 1 14")).len(),
            1,
            "a puddle is no lift"
        );
    }

    #[test]
    fn a_flooded_pit_can_be_entered_and_left() {
        // The chest lies on the bed; the exit side is a tall wall only the water climbs.
        let z = parse(
            "zone t\nname T\nbiome tide\nmap 0 0\nlegend t tide 6 2 7 16\ngrid\n\
             ##############\n\
             #............#\n\
             #.P........S.#\n\
             ####......####\n\
             ####......####\n\
             ####......####\n\
             ####......####\n\
             ####......####\n\
             ####......####\n\
             ####t...C.####\n\
             ##############\nend\n",
        );
        assert!(unreachable(&z).is_empty(), "{:?}", unreachable(&z));
        let from_bed = explore(
            &z,
            &[V2::new(6.5 * TILE, 10.0 * TILE)],
            MoveParams::default(),
        );
        for s in [(2, 2), (11, 2)] {
            assert!(from_bed.spots.contains(&s), "out of the pit to {s:?}");
        }
    }

    #[test]
    fn a_three_tile_ledge_is_reachable_but_five_is_not() {
        let low = parse(
            "zone t\nname T\nbiome ruins\nmap 0 0\ngrid\n\
             ##########\n\
             #........#\n\
             #........#\n\
             #.....C..#\n\
             #....#####\n\
             #........#\n\
             #.P......#\n\
             ##########\nend\n",
        );
        // Floor top at row 7, ledge top at row 4: a 3-tile rise.
        assert!(unreachable(&low).is_empty(), "{:?}", unreachable(&low));
        let high = parse(
            "zone t\nname T\nbiome ruins\nmap 0 0\ngrid\n\
             ##########\n\
             #.....C..#\n\
             #....#####\n\
             #........#\n\
             #........#\n\
             #........#\n\
             #.P......#\n\
             ##########\nend\n",
        );
        assert_eq!(
            unreachable(&high).len(),
            1,
            "a 5-tile rise needs more than a jump"
        );
    }

    /// Soft-lock hunt over the content: every quest objective's place (zones to enter / race
    /// to, ledges to reach, kill / chest / emote zones) and every NPC placement can be reached
    /// by a new character with no movement unlocks (quests never grant them, and no quest locks
    /// a zone, so where an objective sits in the chain doesn't change what's reachable); every
    /// gathering skill has a reachable node of every tier its nodes span, with no gap.
    #[test]
    fn quest_objectives_npcs_and_node_tiers_are_reachable() {
        use crate::logic::prof::data::prof;
        use crate::logic::quests::data::ObjKind as Q;
        let (w, reached) = world();
        let mut bad = Vec::new();
        let zone_ok = |z: &str| reached.contains_key(z);
        for (qid, q) in &crate::logic::quests::quests().quests {
            for (si, st) in q.steps.iter().enumerate() {
                for o in &st.objectives {
                    let at = format!("{qid} step {si} '{}'", o.text);
                    match &o.kind {
                        Q::Enter { zone } | Q::Race { zone, .. } if !zone_ok(zone) => {
                            bad.push(format!("{at}: zone {zone} never entered"));
                        }
                        Q::Reach { zone, x, y, r } => {
                            let r2 = r.ceil() as i32;
                            let ok = reached.get(zone).is_some_and(|rz| {
                                rz.spots
                                    .iter()
                                    .any(|(sx, sy)| (sx - x).abs() <= r2 && (sy - y).abs() <= r2)
                            });
                            if !ok {
                                bad.push(format!("{at}: ({x},{y}) in {zone} unreachable"));
                            }
                        }
                        Q::Kill { zone: Some(z), .. }
                        | Q::Emote { zone: Some(z), .. }
                        | Q::Chest { zone: Some(z) }
                            if !zone_ok(z) =>
                        {
                            bad.push(format!("{at}: zone {z} never entered"));
                        }
                        Q::Talk { npc, .. } | Q::Deliver { npc, .. } => {
                            let placed = w.zones.values().any(|z| {
                                z.objects.iter().any(|ob| {
                                    matches!(&ob.kind, ObjKind::Npc(n) if n == npc)
                                        && reached
                                            .get(&z.id)
                                            .is_some_and(|r| Target::Stand(ob.cell).hit(r))
                                })
                            });
                            // Station keepers are talked to at their station (reachable too).
                            let keeper = crate::logic::quests::quests()
                                .npc(npc)
                                .is_some_and(|d| d.station.is_some());
                            if !placed && !keeper {
                                bad.push(format!("{at}: {npc} isn't placed anywhere reachable"));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // Every NPC placement and node of every zone (targets() includes them).
        for z in w.zones.values() {
            let Some(r) = reached.get(&z.id) else {
                continue;
            };
            for (name, t) in targets(z) {
                if (name.starts_with("npc") || name.starts_with("resource node")) && !t.hit(r) {
                    bad.push(format!("{}: {name}", z.id));
                }
            }
        }
        // Tiers: for each gathering skill, the tiers of reachable placed nodes cover every
        // tier from 1 to the highest defined for it.
        let p = prof();
        let mut tiers: BTreeMap<String, BTreeSet<u8>> = BTreeMap::new();
        for z in w.zones.values() {
            let Some(r) = reached.get(&z.id) else {
                continue;
            };
            for ob in &z.objects {
                if let ObjKind::Node { kind, .. } = &ob.kind
                    && let Some(d) = p.node(kind)
                    && Target::Stand(ob.cell).hit(r)
                {
                    tiers.entry(d.skill.clone()).or_default().insert(d.tier);
                }
            }
        }
        for d in &p.nodes {
            let have = tiers.get(&d.skill).cloned().unwrap_or_default();
            for t in 1..=d.tier {
                let defined = p.nodes.iter().any(|n| n.skill == d.skill && n.tier == t);
                if defined && !have.contains(&t) {
                    bad.push(format!("{}: no reachable tier-{t} node", d.skill));
                }
            }
        }
        bad.sort();
        bad.dedup();
        assert!(bad.is_empty(), "soft locks:\n{}", bad.join("\n"));
    }

    /// Every sheet of music that lies about can be walked up to by a new character: its tile is one
    /// to stand in, with nothing else in it or next to it (one Up, one thing).
    #[test]
    fn found_sheets_are_reachable() {
        use crate::logic::music::catalog::{Source, sources};
        let (w, reached) = world();
        let mut found = 0;
        for (id, src) in &sources().sheets {
            let Source::Found { zone, x, y } = src else {
                continue;
            };
            found += 1;
            let z = w.zone(zone).unwrap_or_else(|| panic!("{id}: no {zone}"));
            assert!(
                reached
                    .get(zone)
                    .is_some_and(|r| r.spots.contains(&(*x, *y))),
                "{id}: ({x},{y}) in {zone} can't be stood in"
            );
            for o in &z.objects {
                assert!(
                    o.cell.1 != *y || (o.cell.0 - x).abs() > 1,
                    "{id}: on top of {}",
                    o.id
                );
            }
            let at = V2::new((*x as f32 + 0.5) * TILE, (*y + 1) as f32 * TILE);
            let ins = z.exits.iter().map(|e| e.arrival).chain([z.spawn]);
            for p in ins {
                assert!((p - at).length() > 2.0 * TILE, "{id}: where players arrive");
            }
        }
        assert!(found >= 4, "{found} sheets to find");
    }

    /// No room gate waits for a foe on its far side: from one of the zone's entries, with the
    /// gate still shut, a player gets to the gate and to everything it counts (or the gate is
    /// latched, with its foes beyond it).
    #[test]
    fn room_gates_can_be_opened_from_the_side_you_come_from() {
        use crate::logic::zone::{EnemySpawn, GateTrigger, ZoneObject, latch_opens, room_cleared};
        let (w, _) = world();
        let mut bad = Vec::new();
        for z in w.zones.values() {
            let gates: Vec<(&ZoneObject, u8)> = z
                .objects
                .iter()
                .filter_map(|o| match o.kind {
                    ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) => Some((o, n)),
                    _ => None,
                })
                .collect();
            // In from either end, opening one gate after the other; one end must do.
            let opens = |entry: &super::super::zone::ExitDef| {
                let mut left = gates.clone();
                loop {
                    let mut g = ZoneGraph::new(z, MoveParams::default());
                    for (o, _) in &left {
                        g.shut(o.cell);
                    }
                    let r = g.explore(&[entry.arrival]);
                    let foes: Vec<&ZoneObject> = z
                        .objects
                        .iter()
                        .filter(|o| {
                            matches!(&o.kind, ObjKind::Enemy(EnemySpawn { summon: false, .. }))
                        })
                        .collect();
                    let before = left.len();
                    left.retain(|(gate, n)| {
                        let counted = foes.iter().filter(|f| {
                            // (`room_cleared` alone says which foes a gate counts.)
                            !room_cleared(gate.feet(), *n, &[(f.feet(), true)])
                                && room_cleared(gate.feet(), *n, &[(f.feet(), false)])
                        });
                        let near = |c: (i32, i32), dx: i32, up: i32, down: i32| {
                            r.spots.iter().any(|(x, y)| {
                                (x - c.0).abs() <= dx && y - c.1 >= -up && y - c.1 <= down
                            })
                        };
                        let mut all = near(gate.cell, 2, 1, 1);
                        for f in counted {
                            all &= near(f.cell, 5, 4, 10);
                        }
                        // A latch opens for whoever walks up with the foes still beyond it.
                        let homes: Vec<(V2, bool)> =
                            foes.iter().map(|f| (f.feet(), true)).collect();
                        let latched = matches!(gate.kind, ObjKind::Gate(GateTrigger::RoomLatch(_)))
                            && r.spots.iter().any(|(x, y)| {
                                let at = V2::new((*x as f32 + 0.5) * TILE, (*y + 1) as f32 * TILE);
                                latch_opens(gate.feet(), at, *n, &homes)
                            });
                        !all && !latched
                    });
                    if left.is_empty() {
                        return true;
                    }
                    if left.len() == before {
                        return false;
                    }
                }
            };
            if !gates.is_empty() && !z.exits.iter().any(opens) {
                bad.push(z.id.clone());
            }
        }
        assert!(bad.is_empty(), "room gates that can't open: {bad:?}");
    }

    /// Every exit, chest, shrine, waypoint, lever and station of every real zone is reachable
    /// without double jump or wall jump (both are skill-tree unlocks).
    #[test]
    fn every_zone_is_traversable_without_movement_unlocks() {
        let (w, reached) = world();
        // Shafts you drop down: going back up is the Vaulting tree's double jump (or the
        // waypoints); the world stays connected without it.
        const ONE_WAY_UP: [&str; 3] = [
            "glimmer_hall: exit 1 -> hollow_drop",
            "hollow_drop: exit 1 -> hub",
            "prism_chimney: exit 1 -> rootwound",
        ];
        let bad: Vec<String> = unreached(w, reached)
            .into_iter()
            .filter(|b| !ONE_WAY_UP.contains(&b.as_str()))
            .collect();
        assert!(
            bad.is_empty(),
            "unreachable without double/wall jump:\n{}",
            bad.join("\n")
        );
    }
}
#[cfg(test)]
mod dbg {
    use super::*;
    /// `REACH_ZONE=<id> cargo test -p coop-client --lib dbg_map -- --ignored --nocapture`:
    /// the zone's grid with reachable standing spots ('@') from every entry.
    #[test]
    #[ignore]
    fn dbg_map() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        let w = crate::logic::world::WorldDef::load_dir(&dir).unwrap();
        let ids: Vec<String> = match std::env::var("REACH_ZONE") {
            Ok(z) => z.split(',').map(str::to_owned).collect(),
            Err(_) => w.zones.keys().cloned().collect(),
        };
        let src_dir = dir.clone();
        for id in ids {
            let z = &w.zones[&id];
            let mut g = ZoneGraph::new(z, MoveParams::default());
            let mut entries = vec![("spawn".to_owned(), z.spawn)];
            for e in &z.exits {
                entries.push((format!("exit {}", e.digit), e.arrival));
            }
            let text = std::fs::read_to_string(src_dir.join(format!("{id}.zone"))).unwrap();
            let grid: Vec<&str> = text
                .lines()
                .skip_while(|l| l.trim() != "grid")
                .skip(1)
                .take_while(|l| l.trim() != "end")
                .collect();
            for (name, at) in entries {
                let r = g.explore(&[at]);
                eprintln!("== {id} from {name}");
                for t in targets(z) {
                    eprintln!("   {} {}", if t.1.hit(&r) { "ok " } else { "NO " }, t.0);
                }
                for (y, row) in grid.iter().enumerate() {
                    let line: String = row
                        .chars()
                        .enumerate()
                        .map(|(x, c)| {
                            if r.spots.contains(&(x as i32, y as i32)) && c == '.' {
                                '@'
                            } else {
                                c
                            }
                        })
                        .collect();
                    eprintln!("{y:2} {line}");
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn dbg_world() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        let w = crate::logic::world::WorldDef::load_dir(&dir).unwrap();
        for (name, p) in [
            ("base", MoveParams::default()),
            (
                "double",
                MoveParams {
                    air_jumps: 1,
                    ..MoveParams::default()
                },
            ),
        ] {
            let bad = world_unreachable(&w, p);
            eprintln!("== {name}: {}\n{}", bad.len(), bad.join("\n"));
        }
    }
}
