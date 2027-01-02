//! Routes over dust that is only there while a light falls on it (the Eaves, `logic/daylight.rs`).
//!
//! The hops are those of a world in which all the dust is there; which of them can be made, and when, is
//! looked up on the way. So the search is one over places *and* the time they last: a ledge that is lit now
//! and again in ten seconds counts twice. On firm ground one can wait for a light, on dust only while its own
//! lasts. A wakelamp is lit by passing it, and from then on it is good for [`BURN_SHARE`] of its burn.
//! Whoever plans plans alone: a friend at a lamp is a gift ([`Nav::see_lamps`]), never counted on.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use super::super::super::daylight::{BURN_SHARE, Daylight, Lamp, LampState, Way};
use super::super::super::math::V2;
use super::super::super::reach::{Collider, Spot, hop};
use super::super::super::zone::{TILE, ZoneDef};
use super::{Edge, Nav, spot_feet};

/// How far ahead lights are looked up (s): two rounds of a slow one.
const AHEAD: f64 = 90.0;
/// A light has been there this long before a hop lands in it, and stays this long after one does.
const SETTLED: f64 = 0.12;
const STAYS: f64 = 0.3;
/// How many of the next times a light comes are tried.
const TIMES: usize = 3;

#[derive(Clone)]
pub(super) struct Lit {
    day: Daylight,
    /// The zone without the dust that comes and goes.
    bare: Collider,
    /// Per cell of dust: it comes and goes.
    fleeting: Vec<bool>,
    /// The longest round of a light by the clock (s; 0: none).
    round: f64,
    /// Seconds from now until each lamp goes out, as far as is known, and whether it has a cap on.
    /// (Planned with as if it were off: whoever comes there strikes it off.)
    burns: Vec<(f64, bool)>,
    /// When the clock lights each cell, from now on (looked up as needed).
    times: BTreeMap<usize, Vec<(f64, f64)>>,
    /// Hops that go through where dust would be, and which cell that is, how far into the hop.
    through: BTreeMap<Spot, Vec<(Edge, usize, f32)>>,
    /// No route goes below this row (a check of a span leaves out the floor under it).
    deepest: i32,
}

/// What a spot stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ground {
    Firm,
    Dust(usize),
}

/// A place at a time: when one gets there (s from now), how long it lasts, which lamp one woke last and
/// when one left it.
#[derive(Clone, Copy)]
struct Label {
    spot: Spot,
    at: f64,
    until: f64,
    lamp: Option<(usize, f64)>,
    prev: usize,
    edge: Option<Edge>,
}

#[derive(PartialEq)]
struct Item(f64, usize);
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then_with(|| o.1.cmp(&self.1))
    }
}

/// What [`Nav::lamp_run`] found: cells of dust and firm spots, with the seconds from the lamp.
#[cfg(test)]
#[derive(Default)]
pub struct LampRun {
    pub dust: Vec<((i32, i32), Option<f64>)>,
    pub beyond: Vec<(Spot, f64)>,
}

/// Where a search ends.
enum End<'a> {
    /// At the first spot that will do.
    At(&'a dyn Fn(Spot) -> bool, V2),
    /// Everywhere one is within so many seconds, going on over firm ground or not.
    Within(f64, bool),
}

impl Lit {
    /// `None`: no dust in the zone comes and goes.
    pub(super) fn new(z: &ZoneDef, bare: Collider) -> Option<Self> {
        let day = Daylight::new(z);
        let fleeting: Vec<bool> = day.dust().iter().map(|c| !day.always(c)).collect();
        if !fleeting.contains(&true) {
            return None;
        }
        let round = day.lights().iter().map(|l| match l.way {
            Way::Clocked { period, .. } | Way::Sweeping { period, .. } => period,
            _ => 0.0,
        });
        Some(Self {
            round: round.fold(0.0, f64::max),
            burns: vec![(0.0, false); day.lamps().len()],
            day,
            bare,
            fleeting,
            times: BTreeMap::new(),
            through: BTreeMap::new(),
            deepest: i32::MAX,
        })
    }

    pub(super) fn block(&mut self, x: i32, y: i32) {
        self.bare.block(x, y);
        self.through.clear();
    }

    fn ground(&self, s: Spot) -> Ground {
        let f = spot_feet(s);
        if self.bare.on_floor(f.x, f.y) {
            return Ground::Firm;
        }
        // (Half off the end of a ledge one stands on the cell beside.)
        for dx in [0, 1, -1] {
            let at = f + V2::new(dx as f32 * TILE, 0.0);
            if let Some(i) = self.day.dust_index(at).filter(|i| self.fleeting[*i]) {
                return Ground::Dust(i);
            }
        }
        Ground::Firm
    }

    /// When the clock has light on cell `i`, in seconds from `now`.
    fn times(&mut self, i: usize, now: f64) -> &[(f64, f64)] {
        let day = &self.day;
        self.times.entry(i).or_insert_with(|| {
            let mut all: Vec<(f64, f64)> = day
                .lights_on(i)
                .flat_map(|l| l.times(day.dust()[i].mid(), now, now + AHEAD))
                .map(|(a, b)| {
                    let a = if a <= now { 0.0 } else { a - now + SETTLED };
                    (a, b - now)
                })
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut out: Vec<(f64, f64)> = Vec::new();
            for (a, b) in all {
                match out.last_mut() {
                    Some(l) if a <= l.1 => l.1 = l.1.max(b),
                    _ => out.push((a, b)),
                }
            }
            out
        })
    }

    /// How long cell `i` bears whoever stands on it at `t`: until when (`t`: it doesn't).
    fn until(&mut self, i: usize, t: f64, now: f64, lamp: Option<(usize, f64)>) -> f64 {
        let mut end = t;
        for _ in 0..4 {
            let was = end;
            for l in self.day.lights_on(i) {
                if let Way::Lamp(n) = l.way {
                    let mine = lamp.filter(|(m, _)| *m == n);
                    let burn = f64::from(self.day.lamps()[n].burn * BURN_SHARE);
                    let mine = mine.map_or(0.0, |(_, left)| left + burn);
                    end = end.max(self.burns[n].0).max(mine);
                }
            }
            let times = self.times(i, now);
            if let Some((_, b)) = times.iter().find(|(a, b)| *a <= end && end < *b) {
                end = *b;
            }
            if end <= was {
                break;
            }
        }
        end
    }

    /// The lamp whoever stands on `s` is beside.
    fn beside(&self, s: Spot) -> Option<usize> {
        let f = spot_feet(s);
        // (Wherever in the cell they are.)
        let half = V2::new(TILE / 2.0, 0.0);
        let both = |l: &Lamp| l.wakes(f - half) && l.wakes(f + half);
        self.day.lamps().iter().position(both)
    }
}

impl Nav {
    /// Whether routes here depend on light.
    pub fn is_lit(&self) -> bool {
        self.lit.is_some()
    }

    /// How the zone's lamps stand just now, before a route is asked for.
    pub fn see_lamps(&mut self, day: &Daylight) {
        let Some(lit) = &mut self.lit else {
            return;
        };
        for (l, b) in day.lamps().iter().zip(&mut lit.burns) {
            *b = match l.state() {
                LampState::Cold => (0.0, false),
                // (Whoever holds it may go: from then on it burns as long as ever.)
                LampState::Burning { left, .. } => (f64::from(left) - STAYS, false),
                LampState::Capped { .. } => (f64::from(l.left()) - STAYS, true),
            };
        }
    }

    /// Where a lamp with a cap on stands, right beside `feet`.
    pub fn cap_beside(&self, feet: V2) -> Option<V2> {
        let lit = self.lit.as_ref()?;
        let mut lamps = lit.day.lamps().iter().zip(&lit.burns);
        let (l, _) = lamps.find(|(l, (_, capped))| *capped && l.wakes(feet))?;
        Some(l.at)
    }

    /// Whether whoever makes hop `e` now lands on something.
    pub fn holds(&mut self, e: &Edge, now: f64) -> bool {
        let Some(lit) = &mut self.lit else {
            return true;
        };
        let Ground::Dust(i) = lit.ground(e.to) else {
            return true;
        };
        // (Looked up anew: it may be a while since the route was made.)
        lit.times.remove(&i);
        let t = f64::from(e.air);
        let lamp = lit.beside(e.from).map(|n| (n, 0.0));
        let ok = lit.until(i, t, now, lamp) >= t + STAYS * 0.5;
        lit.times.remove(&i);
        ok
    }

    /// Does this spot come and go?
    pub fn fleeting(&self, s: Spot) -> bool {
        let lit = self.lit.as_ref();
        lit.is_some_and(|l| l.ground(s) != Ground::Firm)
    }

    /// Hops from `s` past dust that isn't there.
    fn through(&mut self, s: Spot) -> Vec<(Edge, usize, f32)> {
        let Some(lit) = &self.lit else {
            return Vec::new();
        };
        if let Some(t) = lit.through.get(&s) {
            return t.clone();
        }
        let mut out = Vec::new();
        if lit.ground(s) == Ground::Firm {
            for e in self.expand_in(&lit.bare, s, &self.pats, &[], false) {
                // The same with all the dust there: what it would land on first.
                let h = hop(&self.c, self.params, e.x, e.feet, e.pat);
                if h.spots.iter().any(|p| p.0 == e.to) {
                    continue;
                }
                let first = h.spots.iter().find_map(|p| match lit.ground(p.0) {
                    Ground::Dust(i) => Some((i, p.3)),
                    Ground::Firm => None,
                });
                out.extend(first.map(|(i, t)| (e, i, t)));
            }
        }
        if let Some(lit) = &mut self.lit {
            lit.through.insert(s, out.clone());
        }
        out
    }

    pub(super) fn search_lit(
        &mut self,
        from: Spot,
        goal: &dyn Fn(Spot) -> bool,
        toward: V2,
        budget: usize,
        double: bool,
    ) -> Option<Vec<Edge>> {
        let (labels, found) = self.spread(from, &End::At(goal, toward), budget * 3, double);
        let mut path = Vec::new();
        let mut l = found?;
        while let Some(e) = labels[l].edge {
            path.push(e);
            l = labels[l].prev;
        }
        path.reverse();
        Some(path)
    }

    /// Firm ground one gets to from `s` over dust that comes and goes, alone, waiting allowed: from beside a
    /// lamp, in its light, and from anywhere else in the clock's.
    pub fn crossings(&mut self, s: Spot) -> BTreeSet<Spot> {
        let mut out = BTreeSet::new();
        let edges = self.succ(s, !self.pats2.is_empty());
        let Some(lit) = &mut self.lit else {
            return out;
        };
        lit.burns.fill((0.0, false));
        let round = lit.round;
        let (starts, end) = if let Some(n) = lit.beside(s) {
            let burn = f64::from(lit.day.lamps()[n].burn);
            // (Where the clock has a say too, one can choose the moment.)
            let starts = if round > 0.0 { (round / 2.0) as u32 } else { 1 };
            (starts, End::Within(burn + 2.0, true))
        } else {
            let mut there = false;
            for e in &edges {
                if let Ground::Dust(i) = lit.ground(e.to) {
                    let clocked =
                        |l: &super::super::super::daylight::Light| !matches!(l.way, Way::Lamp(_));
                    there |= lit.day.lights_on(i).any(clocked);
                }
            }
            if !there {
                return out;
            }
            (1, End::Within(AHEAD.min(round * 2.0 + 15.0), false))
        };
        let was = self.clock;
        for k in 0..starts {
            self.clock = f64::from(k) * 2.0;
            let (labels, _) = self.spread(s, &end, 20_000, true);
            let firm = labels.iter().map(|l| l.spot);
            out.extend(firm.filter(|s| !self.fleeting(*s)));
        }
        self.clock = was;
        out
    }

    /// From beside lamp `n`, cold until then, at an ordinary run: how long to each cell of dust it lights and
    /// the clock doesn't (`None`: not in its burn's share), and to firm ground one gets to over those.
    #[cfg(test)]
    pub fn lamp_run(&mut self, n: usize) -> LampRun {
        let mut run = LampRun::default();
        let Some(lit) = &mut self.lit else {
            return run;
        };
        lit.burns.fill((0.0, false));
        let l = &lit.day.lamps()[n];
        let share = f64::from(l.burn * BURN_SHARE);
        let from = super::spot_of(l.at);
        let only: Vec<usize> = (0..lit.day.dust().len())
            .filter(|i| lit.fleeting[*i])
            .filter(|i| {
                let lamps =
                    |l: &super::super::super::daylight::Light| matches!(l.way, Way::Lamp(_));
                let mut on = lit.day.lights_on(*i);
                lit.day.lights_on(*i).all(lamps) && on.any(|l| l.way == Way::Lamp(n))
            })
            .collect();
        let cells: Vec<Spot> = only.iter().map(|i| lit.day.dust()[*i].cell).collect();
        run.dust = cells.iter().map(|c| (*c, None)).collect();
        // (Not through the pit under it. And where one gets to as fast without the light isn't beyond it.)
        // (A lamp may stand lower than that: in the hollow under what it lights.)
        lit.deepest = (cells.iter().map(|c| c.1).max().unwrap_or(0) + 3).max(from.1);
        let burn = std::mem::replace(&mut lit.day.lamps_mut()[n].burn, 0.0);
        let (plain, _) = self.spread(from, &End::Within(share, true), 40_000, false);
        if let Some(lit) = &mut self.lit {
            lit.day.lamps_mut()[n].burn = burn;
        }
        let (labels, _) = self.spread(from, &End::Within(share, true), 40_000, false);
        for l in &labels {
            let cell = (l.spot.0, l.spot.1 + 1);
            if let Some((_, t)) = run.dust.iter_mut().find(|(c, _)| *c == cell) {
                *t = Some(t.map_or(l.at, |t: f64| t.min(l.at)));
                continue;
            }
            // Over dust, and not back on the side of the lamp.
            let (mut n, mut over) = (l, false);
            while n.edge.is_some() {
                n = &labels[n.prev];
                over |= cells.contains(&(n.spot.0, n.spot.1 + 1));
            }
            let same = |p: &&Label| p.spot == l.spot && p.at <= l.at;
            // (Half off its edge isn't on it yet.)
            let f = spot_feet(l.spot);
            let on = |lit: &Lit| lit.bare.on_floor(f.x, f.y);
            if over && self.lit.as_deref().is_some_and(on) && !plain.iter().any(|p| same(&p)) {
                run.beyond.push((l.spot, l.at));
            }
        }
        if let Some(lit) = &mut self.lit {
            lit.deepest = i32::MAX;
        }
        run
    }

    /// Every place at every time it can be reached in, the soonest first. The label the search ended at.
    fn spread(
        &mut self,
        from: Spot,
        end: &End,
        budget: usize,
        double: bool,
    ) -> (Vec<Label>, Option<usize>) {
        let now = self.clock;
        let mut labels: Vec<Label> = Vec::new();
        let Some(lit) = &mut self.lit else {
            return (labels, None);
        };
        lit.times.clear();
        let until = match lit.ground(from) {
            Ground::Firm => f64::INFINITY,
            Ground::Dust(i) => lit.until(i, 0.0, now, None),
        };
        labels.push(Label {
            spot: from,
            at: 0.0,
            until,
            lamp: None,
            prev: 0,
            edge: None,
        });
        let speed = f64::from(self.params.run_speed.max(60.0)) * 1.6;
        let far = |s: Spot| match end {
            End::At(_, to) => {
                let p = spot_feet(s);
                f64::from((p.x - to.x).abs() + (p.y - to.y).abs() * 0.5) / speed
            }
            End::Within(..) => 0.0,
        };
        let mut open = BinaryHeap::from([Item(far(from), 0)]);
        let mut closed: BTreeSet<(Spot, u32, usize)> = BTreeSet::new();
        let key = |l: &Label| {
            let until = (l.until.min(1e6) * 5.0) as u32;
            (l.spot, until, l.lamp.map_or(0, |l| l.0 + 1))
        };
        while let Some(Item(_, n)) = open.pop() {
            let l = labels[n];
            if !closed.insert(key(&l)) {
                continue;
            }
            match end {
                End::At(goal, _) if goal(l.spot) => return (labels, Some(n)),
                End::Within(secs, on) => {
                    let firm = l.until == f64::INFINITY;
                    if l.at > *secs || !on && firm && n != 0 {
                        continue;
                    }
                }
                _ => {}
            }
            if closed.len() > budget {
                break;
            }
            for next in self.onward(&l, n, now, double) {
                if !closed.contains(&key(&next)) {
                    open.push(Item(next.at + far(next.spot), labels.len()));
                    labels.push(next);
                }
            }
        }
        (labels, None)
    }

    /// Where one gets to from `l` (label `n`) with one hop, and when.
    fn onward(&mut self, l: &Label, n: usize, now: f64, double: bool) -> Vec<Label> {
        let mut out = Vec::new();
        let mut edges = self.succ(l.spot, double);
        if n == 0 && edges.is_empty() {
            edges = self.expand(l.spot, &self.pats, &[], true);
        }
        let through = self.through(l.spot);
        let all = edges.into_iter().map(|e| (e, None));
        let all = all.chain(through.into_iter().map(|(e, i, t)| (e, Some((i, t)))));
        for (e, past) in all {
            let pen = self.failed.get(&(e.from, e.to)).copied().unwrap_or(0);
            let lowest = self.lit.as_ref().map_or(0, |l| l.deepest);
            if pen >= 3 || e.to.1 > lowest {
                continue;
            }
            // (A hop shows a cell reached as soon as its edge is crossed: on foot it is a whole cell.)
            let paced = (e.to.0 - e.from.0).abs() as f32 * TILE / self.params.run_speed.max(60.0);
            let secs = if e.is_walk() {
                paced.max(e.secs)
            } else {
                e.secs
            };
            let start = l.at + f64::from(self.wait(&e, now + l.at));
            let takes = f64::from(secs * (1.0 + 2.0 * pen as f32));
            // (What it takes has some time in it for lining up: one may land sooner.)
            let lands = f64::from(e.air).min(takes);
            let Some(lit) = &mut self.lit else {
                break;
            };
            let beside = lit.beside(l.spot);
            let mut go = |lit: &mut Lit, leave: f64| {
                // (Whoever waits beside a lamp keeps it awake.)
                let lamp = beside.map(|n| (n, leave)).or(l.lamp);
                let at = leave + takes;
                let until = match lit.ground(e.to) {
                    // (Over before the light one comes from is out, too.)
                    Ground::Firm if at > l.until => return false,
                    Ground::Firm => f64::INFINITY,
                    Ground::Dust(i) => lit.until(i, leave + lands, now, lamp),
                };
                if leave > l.until || until < at + STAYS {
                    return false;
                }
                let after = if leave > start + 0.02 {
                    now + leave
                } else {
                    f64::NEG_INFINITY
                };
                out.push(Label {
                    spot: e.to,
                    at,
                    until,
                    lamp,
                    prev: n,
                    edge: Some(Edge { after, ..e }),
                });
                true
            };
            if let Some((i, t)) = past {
                // Down past a ledge, once it is gone.
                let over = start + f64::from(t);
                let gone = lit.until(i, over, now, beside.map(|n| (n, start)).or(l.lamp));
                if gone.is_finite() {
                    go(lit, start + (gone - over).max(0.0));
                }
                continue;
            }
            if go(lit, start) {
                continue;
            }
            if let Ground::Dust(i) = lit.ground(e.to) {
                let next = lit.times(i, now).iter().map(|t| t.0 - lands);
                let next: Vec<f64> = next.filter(|t| *t > start).take(TIMES).collect();
                for t in next {
                    go(lit, t);
                }
            }
        }
        out
    }
}
