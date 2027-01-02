//! Route planning for the player bot: an A* search over the same movement graph the
//! reachability check builds (`logic/reach.rs`: the real movement controller against the
//! zone's tiles, a fan of input patterns from every standing spot), so every step of a route
//! is a jump, a drop or a walk the real controller can do. Closed gates are solid.
//!
//! Water is planned as floors a swimmer can rest on at every height the tide passes (the
//! reachability check's wet world); how to get from one to the next is up to the pilot, which
//! waits on the surface and lets the tide carry it (`Pilot::swim`).
//!
//! Moving platforms are no floor here: the reachability check has one at every place on its path
//! at once, and the pilot, which can't wait for one, walked out onto the air over the pit.
//!
//! In and near a hollow (`logic/weight.rs`) hops are planned as the body weighs there. A hop through
//! a turning one belongs to its light or its heavy half ([`Edge::turning`]): the search adds the
//! wait for it, and the pilot stands still until it has come ([`Nav::wait`]).
//!
//! Over dust that needs a light the search knows when each cell has one ([`lit`]); an edge that has to wait
//! for it says until when ([`Edge::after`]).
//!
//! The graph is built lazily (a spot's hops are simulated the first time the search reaches
//! it) and kept for the zone, so planning again after a knock-back is cheap.

mod lit;

use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

use super::super::math::V2;
use super::super::movement::MoveParams;
use super::super::reach::{BODY_W, Collider, Pattern, Spot, hop, patterns};
use super::super::tide::{self, Tide};
use super::super::zone::{ObjKind, TILE, ZoneDef};

/// One step of a route: from `from` (standing at `x`, `feet`), run `pat` until standing on `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub from: Spot,
    pub to: Spot,
    pub x: f32,
    pub feet: f32,
    pub(crate) pat: Pattern,
    /// What it costs: the seconds the hop takes in the simulation, and a little for the trouble.
    pub secs: f32,
    /// Seconds in the air and on the way.
    pub air: f32,
    /// The turning hollows it goes through (bits), in the state they are in at `pat.clock`.
    pub turning: u32,
    /// Not to be started before this moment of the shared clock: a light has to come first.
    pub after: f64,
}

impl Edge {
    /// A plain walk to the next spot along the same floor (no need to stop first).
    pub fn is_walk(&self) -> bool {
        !self.pat.jump && self.pat.dash_t.is_none() && self.to.1 == self.from.1
    }
}

/// Extra cost (s) of a jump or a drop over walking, and of an air dash (a human prefers to
/// walk, and a jump can fail).
const JUMP_COST: f32 = 0.25;
const DASH_COST: f32 = 0.35;
/// Extra cost (s) of standing on spikes: a player only walks through a thorn pit when there is
/// no other way.
const SPIKE_COST: f32 = 4.0;

/// A two-jump hop is only planned if it also lands with the take-off this far (px) to either
/// side and the second press this much (s) early or late: many work by the last pixel or frame
/// in the simulation and slip when played with keys.
const JUMP2_SLOP: f32 = 4.0;
const JUMP2_LATE: f32 = 2.0 / 60.0;
/// The same for a hop onto dust that comes and goes, or off it, as far off as a competent player starts: there is no
/// time for a second try.
const DUST_SLOP: f32 = 5.5;

/// Highest climb (px) planned out of still water.
const SWIM_CLIMB: f32 = 48.0;

#[derive(Clone)]
pub struct Nav {
    c: Collider,
    /// The zone without its water floors (`None`: a zone without water).
    dry: Option<Collider>,
    /// The basins, by their x range and highest surface (px).
    basins: Vec<Tide>,
    params: MoveParams,
    pats: Vec<Pattern>,
    /// The hops with a second jump in the air (none without the double jump).
    pats2: Vec<Pattern>,
    edges: BTreeMap<Spot, Vec<Edge>>,
    /// Two-jump hops to where no hop of `edges` leads from there.
    edges2: BTreeMap<Spot, Vec<Edge>>,
    /// Extra cost per edge that failed in play (from, to) -> failures.
    failed: BTreeMap<(Spot, Spot), u32>,
    /// The shared clock now, for how long a turning hollow keeps one waiting.
    pub clock: f64,
    /// Standing spots on floor spikes.
    spikes: BTreeSet<Spot>,
    /// Also stand on floors that lie inside a row (water, belts, moving platforms).
    part_rows: bool,
    /// Swimmers may sink a row (Down held). The pilot doesn't: it waits for the ebb.
    sinks: bool,
    pub width: f32,
    /// The dry collider, shared with [`Eyes`].
    walls: Arc<Collider>,
    /// The zone's lights, if dust in it comes and goes.
    lit: Option<Box<lit::Lit>>,
}

/// Sees along straight lines past the zone's walls.
#[derive(Clone)]
pub struct Eyes(Arc<Collider>);

impl Eyes {
    /// Nothing solid between two points (as wide as a shot).
    pub fn clear(&self, a: V2, b: V2) -> bool {
        let n = ((b - a).length() / 6.0).ceil().max(1.0);
        (0..=n as i32).all(|i| {
            let p = a + (b - a) * (i as f32 / n);
            !self
                .0
                .hits_solid([p.x - 3.0, p.y - 3.0, p.x + 3.0, p.y + 3.0])
        })
    }
}

impl Nav {
    /// The planner for `z` with `blocked` cells solid (closed gates).
    pub fn new(z: &ZoneDef, params: MoveParams, blocked: &[(i32, i32)]) -> Self {
        let mut z = z.clone();
        z.objects
            .retain(|o| !matches!(o.kind, ObjKind::Platform { .. }));
        Self::build(&z, params, blocked)
    }

    fn build(z: &ZoneDef, params: MoveParams, blocked: &[(i32, i32)]) -> Self {
        let (mut c, mut dry) = match Collider::wet(z) {
            Some(wet) => (wet, Some(Collider::new(z))),
            None => (Collider::new(z), None),
        };
        // (No zone has both water and such dust.)
        let mut lit = lit::Lit::new(z, c.clone()).map(Box::new);
        if lit.is_some() {
            c = Collider::dusty(z);
        }
        for &(x, y) in blocked {
            c.block(x, y);
            if let Some(l) = &mut lit {
                l.block(x, y);
            }
            if let Some(d) = &mut dry {
                d.block(x, y);
            }
        }
        let (pats2, pats) = patterns(params)
            .into_iter()
            .partition(|p| p.jump2_t.is_some());
        let spikes = z
            .objects
            .iter()
            .filter(|o| matches!(o.kind, ObjKind::Spikes { ceiling: false }))
            .map(|o| {
                let f = o.feet();
                c.spot(f.x, f.y)
            })
            .collect();
        // (Water planned as floors must not stop an arrow.)
        let mut walls = Collider::new(z);
        for &(x, y) in blocked {
            walls.block(x, y);
        }
        Self {
            part_rows: dry.is_some(),
            sinks: false,
            walls: Arc::new(walls),
            c,
            dry,
            basins: tide::tides(z),
            params,
            pats,
            pats2,
            edges: BTreeMap::new(),
            edges2: BTreeMap::new(),
            failed: BTreeMap::new(),
            clock: 0.0,
            spikes,
            width: z.width as f32 * TILE,
            lit,
        }
    }

    /// Makes a cell rock (a gate that shuts).
    #[cfg(test)]
    pub(crate) fn block(&mut self, x: i32, y: i32) {
        self.c.block(x, y);
        if let Some(l) = &mut self.lit {
            l.block(x, y);
        }
        self.edges.clear();
        self.edges2.clear();
    }

    /// Plans down through water too (for what lies on a basin's bed: the pilot holds Down for it).
    pub fn sinking(mut self) -> Self {
        self.sinks = self.dry.is_some();
        self
    }

    /// Plans the way of a player who knows the place: over belts and moving platforms too (as if
    /// they stood still wherever they pass), and down through water.
    #[cfg(test)]
    pub fn thorough(z: &ZoneDef, params: MoveParams, blocked: &[(i32, i32)]) -> Self {
        Self {
            part_rows: true,
            sinks: true,
            ..Self::build(z, params, blocked)
        }
    }

    /// The spot a body standing at `feet` is on (None in the air).
    pub fn spot_at(&self, feet: V2) -> Option<Spot> {
        for dy in [0.0, 1.0, -1.0, 2.0] {
            if self.c.on_floor(feet.x, feet.y + dy) {
                return Some(self.c.spot(feet.x, feet.y + dy));
            }
        }
        None
    }

    /// Does this spot only exist while swimming (no real floor there)?
    pub fn afloat(&self, s: Spot) -> bool {
        let f = spot_feet(s);
        self.dry.as_ref().is_some_and(|d| !d.on_floor(f.x, f.y))
    }

    /// Are both spots in the same basin's water (so that swimming and waiting is all it takes)?
    pub fn same_water(&self, a: Spot, b: Spot) -> bool {
        let (a, b) = (spot_feet(a), spot_feet(b));
        let inside = |t: &Tide, p: V2| {
            p.x >= t.x && p.x <= t.x + t.w && p.y >= t.floor_y - t.high && p.y <= t.floor_y + 1.0
        };
        self.basins.iter().any(|t| inside(t, a) && inside(t, b))
    }

    /// Is the water at `feet` a pool whose surface never moves?
    pub fn still_water(&self, feet: V2) -> bool {
        let here = |t: &&Tide| feet.x >= t.x && feet.x <= t.x + t.w && feet.y <= t.floor_y + 1.0;
        let mut at = self
            .basins
            .iter()
            .filter(here)
            .filter(|t| feet.y >= t.floor_y - t.high)
            .peekable();
        at.peek().is_some() && at.all(Tide::is_still)
    }

    /// The spot of a swimmer at `feet`: the nearest height the planner lets one float at.
    pub fn swim_spot(&self, feet: V2) -> Option<Spot> {
        self.dry.as_ref()?;
        (0..=16)
            .flat_map(|d| [feet.y + d as f32, feet.y - d as f32])
            .find(|y| self.c.on_floor(feet.x, *y))
            .map(|y| self.c.spot(feet.x, y))
    }

    /// Is `feet` standing on something (in the planner's world)?
    pub fn standing(&self, feet: V2) -> bool {
        self.spot_at(feet).is_some()
    }

    /// The zone's walls, to look along (a copy the archer's search can keep).
    pub fn eyes(&self) -> Eyes {
        Eyes(self.walls.clone())
    }

    /// Nothing solid between two points.
    pub fn clear(&self, a: V2, b: V2) -> bool {
        Eyes(self.walls.clone()).clear(a, b)
    }

    /// Is there a route from standing at `from` to about `to`?
    pub fn reaches(&mut self, from: V2, to: V2) -> bool {
        let Some(s) = self.spot_at(from) else {
            return false;
        };
        let near = |s: Spot| {
            let f = spot_feet(s);
            (f.x - to.x).abs() <= TILE && (f.y - to.y).abs() <= TILE
        };
        self.plan(s, &near, to, 20_000).is_some()
    }

    /// The edge `from -> to` failed in play: plan around it.
    pub fn fail(&mut self, from: Spot, to: Spot) {
        *self.failed.entry((from, to)).or_default() += 1;
    }

    /// Forget failures (a slip is often bad luck: try those jumps again later).
    pub fn forgive(&mut self) {
        self.failed.clear();
    }

    /// Whether the zone has any hollows (routes through them take waiting).
    pub fn has_hollows(&self) -> bool {
        self.c.has_hollows()
    }

    /// Seconds from clock `now` until the hop `e` goes as planned: until the turning hollows on
    /// its way are as light or heavy as they were then. (Plain walking works either way.)
    pub fn wait(&self, e: &Edge, now: f64) -> f32 {
        if e.turning == 0 || e.is_walk() {
            return 0.0;
        }
        let on_way = self.c.hollows().iter().enumerate();
        on_way
            .filter(|(i, _)| e.turning & (1 << (i % 32)) != 0)
            .map(|(_, h)| h.wait(e.pat.clock, now, f64::from(e.air)) as f32)
            .fold(0.0, f32::max)
    }

    /// The hops from `s`, those with two jumps too if `double`.
    fn succ(&mut self, s: Spot, double: bool) -> Vec<Edge> {
        if !self.edges.contains_key(&s) {
            let e = self.expand(s, &self.pats, &[], false);
            self.edges.insert(s, e);
        }
        let mut out = self.edges[&s].clone();
        if double {
            if !self.edges2.contains_key(&s) {
                // (Out of water a jump is `Pilot::swim`'s business.)
                let e = if self.afloat(s) {
                    Vec::new()
                } else {
                    self.expand(s, &self.pats2, &out, false)
                };
                self.edges2.insert(s, e);
            }
            out.extend(&self.edges2[&s]);
        }
        out
    }

    #[cfg(test)]
    pub fn all_edges(&self) -> Vec<Edge> {
        let all = self.edges.values().chain(self.edges2.values());
        all.flatten().copied().collect()
    }

    /// The quickest way from `from` to everywhere: the last hop to each spot (without water sinks'
    /// or turning hollows' waits, which change no way's place).
    #[cfg(test)]
    pub fn ways_from(&mut self, from: Spot) -> BTreeMap<Spot, Edge> {
        let mut secs: BTreeMap<Spot, f32> = BTreeMap::from([(from, 0.0)]);
        let mut came: BTreeMap<Spot, Edge> = BTreeMap::new();
        let mut open = BTreeSet::from([(0u32, from)]);
        // (Whole hundredths of a second: an ordered queue.)
        let key = |s: f32| (s * 100.0) as u32;
        while let Some((_, s)) = open.pop_first() {
            let g = secs[&s];
            for e in self.succ(s, false) {
                let to = g + e.secs;
                if secs.get(&e.to).is_none_or(|o| to < o - 0.005) {
                    secs.insert(e.to, to);
                    came.insert(e.to, e);
                    open.insert((key(to), e.to));
                }
            }
        }
        came
    }

    /// Does the two-jump hop `p` from (x, f) end at `to` with a little to spare every way?
    fn sturdy(&self, x: f32, f: f32, p: Pattern, to: Spot) -> bool {
        let slop = if p.jump2_t.is_some() {
            JUMP2_SLOP
        } else {
            DUST_SLOP
        };
        [
            (-slop, 0.0),
            (slop, 0.0),
            (0.0, -JUMP2_LATE),
            (0.0, JUMP2_LATE),
        ]
        .into_iter()
        .all(|(dx, late): (f32, f32)| {
            let x = x + dx;
            if self.c.hits_solid(Collider::body(x, f)) || !self.c.on_floor(x, f) {
                return true; // no take-off from there
            }
            let q = Pattern {
                jump2_t: p.jump2_t.map(|j| j + late),
                ..p
            };
            let h = hop(&self.c, self.params, x, f, q);
            h.spots
                .last()
                .is_some_and(|&(l, _, _, t)| t > 0.0 && lands_at(l, to))
        })
    }

    /// The best hop of `pats` to each spot in reach of `s`, but those `known` leads to.
    /// `half_off`: also from the outermost bit of a ledge, the middle of the body past its edge.
    fn expand(&self, s: Spot, pats: &[Pattern], known: &[Edge], half_off: bool) -> Vec<Edge> {
        self.expand_in(&self.c, s, pats, known, half_off)
    }

    /// The same in the world `c`.
    fn expand_in(
        &self,
        c: &Collider,
        s: Spot,
        pats: &[Pattern],
        known: &[Edge],
        half_off: bool,
    ) -> Vec<Edge> {
        let cx = s.0 as f32 * TILE;
        let mut f = (s.1 + 1) as f32 * TILE;
        // (A swimmer's resting height lies somewhere inside its row.)
        let stands = |y: f32| {
            let x = cx + TILE / 2.0;
            c.on_floor(x, y) && !c.hits_solid(Collider::body(x, y))
        };
        if self.part_rows
            && !stands(f)
            && let Some(y) = (1..16).map(|d| f - d as f32).find(|y| stands(*y))
        {
            f = y;
        }
        let mut xs = vec![cx + TILE / 2.0];
        for (edge, probe) in [
            (cx + BODY_W / 2.0 + 0.5, cx - BODY_W / 2.0 - 1.0),
            (
                cx + TILE - BODY_W / 2.0 - 0.5,
                cx + TILE + BODY_W / 2.0 + 1.0,
            ),
        ] {
            if !c.on_floor(probe, f) {
                xs.push(edge);
            }
        }
        if half_off {
            xs.extend([cx + 0.6, cx + TILE - 0.6]);
        }
        // Out of a pool that never rises, only climbs with room to spare (the very last pixels
        // of a jump are no route; on a tide the swimmer waits for the water to help).
        let swim = self.afloat(s) && self.still_water(V2::new(cx + TILE / 2.0, f));
        // Best edge to each reachable spot (and state of the turning hollows on the way).
        let mut best: BTreeMap<(Spot, u64), Edge> = BTreeMap::new();
        for x in xs {
            if c.hits_solid(Collider::body(x, f)) || !c.on_floor(x, f) {
                continue;
            }
            // Room for a run-up behind the take-off (the model gives a running start for free).
            let runup = |dir: f32| {
                (1..=4).all(|i| {
                    let bx = x - dir * 6.0 * i as f32;
                    !c.hits_solid(Collider::body(bx, f)) && c.on_floor(bx, f)
                })
            };
            for p in c.hops_at(pats, x, f).iter() {
                if p.running && p.dir0 != 0.0 && !runup(p.dir0) {
                    continue;
                }
                let h = hop(c, self.params, x, f, *p);
                for &(to, _, _, t) in &h.spots {
                    if to == s || swim && f - spot_feet(to).y > SWIM_CLIMB {
                        continue;
                    }
                    if known.iter().any(|e| e.to == to) {
                        continue;
                    }
                    // (Spots before leaving the ground are on this floor's row; a landing
                    // after a drop or a jump is on another, or past a gap.)
                    let walk = !p.jump && p.dash_t.is_none() && to.1 == s.1;
                    let mut cost = t.max(0.05);
                    if p.jump {
                        cost += JUMP_COST;
                    } else if !walk {
                        cost += JUMP_COST * 0.4;
                    }
                    if p.dash_t.is_some() {
                        cost += DASH_COST;
                    }
                    if self.spikes.contains(&to) {
                        cost += SPIKE_COST;
                    }
                    let e = Edge {
                        from: s,
                        to,
                        x,
                        feet: f,
                        pat: *p,
                        secs: cost,
                        air: t,
                        turning: h.turning,
                        after: f64::NEG_INFINITY,
                    };
                    let key = if e.turning == 0 || e.is_walk() {
                        0
                    } else {
                        p.clock.to_bits()
                    };
                    let key = (to, key);
                    match best.get(&key) {
                        Some(o) if o.secs <= e.secs => {}
                        // (Nor by the last pixel onto something that won't wait, or off it.)
                        _ if (p.jump2_t.is_some()
                            || !walk && (self.fleeting(to) || self.fleeting(s)))
                            && !self.sturdy(x, f, *p, to) => {}
                        _ => {
                            best.insert(key, e);
                        }
                    }
                }
            }
        }
        let under = (s.0, s.1 + 1);
        if self.sinks
            && self.afloat(s)
            && self.dry.as_ref().is_some_and(|d| {
                let x = cx + TILE / 2.0;
                !d.on_floor(x, f) && !d.hits_solid(Collider::body(x, f + TILE / 2.0))
            })
        {
            best.entry((under, 0)).or_insert(Edge {
                from: s,
                to: under,
                x: cx + TILE / 2.0,
                feet: f,
                pat: self.pats[0],
                secs: 0.25,
                air: 0.25,
                turning: 0,
                after: f64::NEG_INFINITY,
            });
        }
        best.into_values().collect()
    }

    /// A* from `from` to the nearest spot where `goal(spot)` holds, guided by `toward` (a
    /// point near the goal). At most `budget` spots are expanded. Returns the edges in order.
    /// Double jumps are for where there is no way without.
    pub fn plan(
        &mut self,
        from: Spot,
        goal: &dyn Fn(Spot) -> bool,
        toward: V2,
        budget: usize,
    ) -> Option<Vec<Edge>> {
        let path = self.search(from, goal, toward, budget, false);
        if path.is_some() || self.pats2.is_empty() {
            return path;
        }
        self.search(from, goal, toward, budget, true)
    }

    fn search(
        &mut self,
        from: Spot,
        goal: &dyn Fn(Spot) -> bool,
        toward: V2,
        budget: usize,
        double: bool,
    ) -> Option<Vec<Edge>> {
        if goal(from) {
            return Some(Vec::new());
        }
        if self.lit.is_some() {
            return self.search_lit(from, goal, toward, budget, double);
        }
        let speed = self.params.run_speed.max(60.0);
        let h = |s: Spot| {
            let p = V2::new((s.0 as f32 + 0.5) * TILE, (s.1 + 1) as f32 * TILE);
            // Falling is fast, climbing slow: weigh vertical distance a little.
            ((p.x - toward.x).abs() + (p.y - toward.y).abs() * 0.5) / (speed * 1.6)
        };
        #[derive(PartialEq)]
        struct Item(f32, Spot);
        impl Eq for Item {}
        impl PartialOrd for Item {
            fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(o))
            }
        }
        impl Ord for Item {
            fn cmp(&self, o: &Self) -> std::cmp::Ordering {
                o.0.total_cmp(&self.0).then_with(|| o.1.cmp(&self.1))
            }
        }
        let mut open = BinaryHeap::new();
        let mut g: BTreeMap<Spot, f32> = BTreeMap::new();
        let mut came: BTreeMap<Spot, Edge> = BTreeMap::new();
        let mut closed: BTreeSet<Spot> = BTreeSet::new();
        g.insert(from, 0.0);
        open.push(Item(h(from), from));
        let mut found = None;
        while let Some(Item(_, s)) = open.pop() {
            if !closed.insert(s) {
                continue;
            }
            if goal(s) {
                found = Some(s);
                break;
            }
            if closed.len() > budget {
                break;
            }
            let gs = g[&s];
            let mut next = self.succ(s, double);
            if s == from && next.is_empty() {
                // (Stopped half off a ledge: no place to plan over, but it must get on from there.)
                next = self.expand(s, &self.pats, &[], true);
            }
            for e in next {
                let pen = self.failed.get(&(e.from, e.to)).copied().unwrap_or(0);
                if pen >= 3 {
                    continue;
                }
                let wait = self.wait(&e, self.clock + f64::from(gs));
                let ng = gs + wait + e.secs * (1.0 + 2.0 * pen as f32);
                if g.get(&e.to).is_none_or(|o| ng < *o) {
                    g.insert(e.to, ng);
                    came.insert(e.to, e);
                    open.push(Item(ng + h(e.to), e.to));
                }
            }
        }
        let mut s = found?;
        let mut path = Vec::new();
        while s != from {
            let e = came[&s];
            path.push(e);
            s = e.from;
        }
        path.reverse();
        Some(path)
    }
}

/// Is a hop that ended on `now` as good as one to `to`? (A cell or two off along the same floor
/// is fine: walk the rest.)
pub fn lands_at(now: Spot, to: Spot) -> bool {
    now.1 == to.1 && (now.0 - to.0).abs() <= 3
}

/// The spot of a standing position (feet) by the grid alone.
pub fn spot_of(feet: V2) -> Spot {
    (
        (feet.x / TILE).floor() as i32,
        ((feet.y - 0.5) / TILE).floor() as i32,
    )
}

/// Feet of the middle of a spot.
pub fn spot_feet(s: Spot) -> V2 {
    V2::new((s.0 as f32 + 0.5) * TILE, (s.1 + 1) as f32 * TILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::trials::TrialKind;

    fn room(kind: TrialKind) -> ZoneDef {
        let path = format!(
            "{}/../../godot/levels/trials/{}.zone",
            env!("CARGO_MANIFEST_DIR"),
            kind.base_zone()
        );
        ZoneDef::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn plans_across_every_trial_room() {
        for k in TrialKind::ALL {
            let z = room(k);
            let mut nav = Nav::new(&z, MoveParams::default(), &[]);
            let from = nav.spot_at(z.spawn).expect("spawn stands");
            let far = V2::new(z.width as f32 * TILE - 40.0, z.spawn.y);
            let goal_x = (far.x / TILE) as i32;
            let path = nav
                .plan(from, &|s: Spot| (s.0 - goal_x).abs() <= 2, far, 20_000)
                .unwrap_or_else(|| panic!("{k:?}: no route to the far end"));
            assert!(!path.is_empty());
            // Consecutive edges chain.
            for w in path.windows(2) {
                assert_eq!(w[0].to, w[1].from);
            }
        }
    }

    #[test]
    fn a_double_jump_is_only_for_where_there_is_no_way_without() {
        let params = MoveParams {
            air_jumps: 1,
            ..MoveParams::default()
        };
        for k in TrialKind::ALL {
            let z = room(k);
            let mut nav = Nav::new(&z, params, &[]);
            let from = nav.spot_at(z.spawn).unwrap();
            let goal_x = z.width - 4;
            let far = V2::new(goal_x as f32 * TILE, z.spawn.y);
            let path = nav.plan(from, &|s: Spot| s.0 >= goal_x, far, 20_000);
            assert!(path.unwrap().iter().all(|e| e.pat.jump2_t.is_none()));
        }
        // A ledge five tiles up: out of a single jump's reach.
        let z = ZoneDef::parse(
            "zone t\nname T\nbiome ruins\nmap 0 0\ngrid\n\
             ################\n\
             #..............#\n\
             #..............#\n\
             #..............#\n\
             #........#######\n\
             #........#######\n\
             #........#######\n\
             #........#######\n\
             #..P.....#######\n\
             ################\nend\n",
        )
        .unwrap();
        let ledge = V2::new(12.5 * TILE, 4.0 * TILE);
        assert!(!Nav::new(&z, MoveParams::default(), &[]).reaches(z.spawn, ledge));
        assert!(Nav::new(&z, params, &[]).reaches(z.spawn, ledge));
    }

    #[test]
    fn a_closed_gate_blocks_the_route() {
        let z = room(TrialKind::Linked);
        let gate = z
            .objects
            .iter()
            .find(|o| {
                matches!(
                    o.kind,
                    crate::logic::zone::ObjKind::Gate(crate::logic::zone::GateTrigger::Trial(0))
                )
            })
            .unwrap();
        let (gx, gy) = gate.cell;
        let cells: Vec<(i32, i32)> = (gy - 3..=gy).map(|y| (gx, y)).collect();
        let mut nav = Nav::new(&z, MoveParams::default(), &cells);
        let from = nav.spot_at(z.spawn).unwrap();
        let goal_x = gx + 6;
        let far = V2::new((goal_x as f32 + 0.5) * TILE, z.spawn.y);
        assert!(
            nav.plan(from, &|s: Spot| s.0 >= goal_x, far, 5_000)
                .is_none(),
            "walked through a closed gate"
        );
    }
}
