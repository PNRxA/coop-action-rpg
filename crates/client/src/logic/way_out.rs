//! Nobody gets stuck: from every place a body can be in, a new character gets out again.
//!
//! The two halves are lopsided on purpose:
//! - **Into** a place counts however it happened: every floor in the space the body fits in
//!   (`barriers.rs`, gates open), whether by a jump, a friend's help, a gust, a blow, a double
//!   jump, or travel to an ally.
//! - **Out** of it counts only with what every character has from the start: run, jump and one air
//!   dash, played through the real movement controller (`reach.rs`), and the zone's own help:
//!   moving platforms, tides, updrafts. A gate is shut wherever one can be with it shut (they shut
//!   again in a new session), and opens only if its lever is reached, or its foes are met, from in
//!   there. A boss is no key.
//!
//! No unlock takes a move away, so whoever has wall or double jumps gets out as well. Out means an
//! exit, a shrine or a waypoint; a second test follows the exits until they come to a waypoint,
//! where everyone can travel home. Not covered: foes in the way, and dying (spikes send nobody home
//! but the dead).
//!
//! A pocket that is meant to hold somebody says so in its level file, by one of its cells and with a
//! reason: `// stuck-ok: <zone> <x>,<y> <reason>`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;

use super::barriers::{Flood, Space, gates, godot_dir, level_files, world};
use super::math::V2;
use super::movement::{Contacts, Controller, MoveInput, MoveParams};
use super::reach::{Collider, Spot, Target, ZoneGraph, par_map};
use super::sounding::{self, RoomId};
use super::wind::{AirCurrent, Current, CurrentKind, UPDRAFT_LIFT, UPDRAFT_RISE, currents};
use super::zone::{
    Cell, GateTrigger, LodgeObj, ObjKind, TILE, ZoneDef, ZoneObject, latch_opens, room_cleared,
};

/// The moves of a new character, 8 % slower for a margin (a Rampart Stone; relics that weigh more
/// can be taken off, so they trap nobody).
pub(super) fn moves() -> MoveParams {
    let d = MoveParams::default();
    MoveParams {
        run_speed: d.run_speed * 0.92,
        ..d
    }
}

/// Floors landed on and cells crossed.
type Ride = (BTreeSet<Spot>, BTreeSet<(i32, i32)>);

/// Where a player ends up who is caught by an updraft with the body's middle in cell `at`, rides up
/// from there and steers out of it anywhere on the way. A breathing one carries nobody longer than
/// it blows.
fn ride(c: &Collider, u: &Current, at: (i32, i32)) -> Ride {
    const DT: f32 = 1.0 / 60.0;
    let CurrentKind::Updraft { period, on, .. } = u.kind else {
        return Ride::default();
    };
    let mut longest = u.area.size.y / UPDRAFT_RISE + 1.0;
    if period > 0.0 {
        longest = longest.min(on as f32);
    }
    struct Body(Controller, f32, f32, V2);
    let (mut spots, mut cells) = (BTreeSet::new(), BTreeSet::new());
    // One tick; `false` once it stands somewhere (`out`: steering that way, dashing or not).
    let mut step = |b: &mut Body, out: Option<(f32, bool)>| {
        let Body(ctl, x, feet, vel) = b;
        let on = Contacts {
            on_floor: c.on_floor(*x, *feet),
            wall: c.wall(*x, *feet),
        };
        if out.is_some() && on.on_floor {
            spots.insert(c.spot(*x, *feet));
            return false;
        }
        let lifts = u.area.contains(V2::new(*x, *feet - 8.0));
        ctl.air = AirCurrent {
            push: 0.0,
            lift: if lifts { UPDRAFT_LIFT } else { 0.0 },
        };
        let input = MoveInput {
            x: out.map_or(0.0, |o| o.0),
            dash_pressed: out.is_some_and(|o| o.1),
            ..MoveInput::default()
        };
        (*vel, _) = ctl.step(DT, &input, on, *vel);
        (*x, *feet, *vel) = c.slide(*x, *feet, *vel * DT, *vel);
        cells.insert(((*x / TILE) as i32, ((*feet - 12.0) / TILE) as i32));
        true
    };
    // (The lowest the body can be with its middle there.)
    let x = (at.0 as f32 + 0.5) * TILE;
    let feet = (0..14)
        .map(|k| at.1 as f32 * TILE + 26.0 - k as f32)
        .find(|f| !c.hits_solid(Collider::body(x, *f)));
    let Some(feet) = feet else {
        return Ride::default();
    };
    let mut body = Body(Controller::new(moves()), x, feet, V2::ZERO);
    for tick in 1..=(longest / DT) as i32 {
        step(&mut body, None);
        if tick % 6 != 0 {
            continue;
        }
        for (dir, dash) in [(-1.0, false), (1.0, false), (-1.0, true), (1.0, true)] {
            let mut b = Body(body.0.clone(), body.1, body.2, body.3);
            (0..180).all(|i| step(&mut b, Some((dir, dash && i == 0))));
        }
    }
    (spots, cells)
}

/// The moves of a new character through one zone with these gates shut.
struct Ways<'a> {
    g: ZoneGraph<'a>,
    /// Per moving platform: every spot along its way. Whoever is on one rides to all of them.
    lifts: Vec<BTreeSet<Spot>>,
    drafts: Vec<Current>,
    /// Per updraft and the cell one was caught in.
    rides: BTreeMap<(usize, (i32, i32)), Ride>,
    cells: BTreeMap<Spot, Vec<(i32, i32)>>,
    next: BTreeMap<Spot, Vec<Spot>>,
}

impl<'a> Ways<'a> {
    fn new(z: &'a ZoneDef, mut g: ZoneGraph<'a>) -> Self {
        let mut drafts = currents(z);
        drafts.retain(|c| matches!(c.kind, CurrentKind::Updraft { .. }));
        let mut lifts = Vec::new();
        for o in &z.objects {
            if let ObjKind::Platform { dx, dy, .. } = o.kind {
                let n = (V2::new(dx, dy).length() * 2.0).ceil() as i32;
                let at = |i: i32| o.feet() + V2::new(dx, dy) * (TILE * i as f32 / n as f32);
                lifts.push(
                    (0..=n)
                        .flat_map(|i| [-TILE, 0.0, TILE].map(|x| at(i) + V2::new(x, 0.0)))
                        .filter_map(|p| g.stand(p.x, p.y))
                        .collect(),
                );
            }
        }
        Self {
            g,
            lifts,
            rides: BTreeMap::new(),
            drafts,
            cells: BTreeMap::new(),
            next: BTreeMap::new(),
        }
    }

    fn look(&mut self, s: Spot) {
        if self.next.contains_key(&s) {
            return;
        }
        let (next, cells) = self.g.hops(s);
        let mut next: BTreeSet<Spot> = next.into_iter().collect();
        let mut cells: BTreeSet<(i32, i32)> = cells.into_iter().collect();
        for (k, u) in self.drafts.iter().enumerate() {
            let mid = |c: &(i32, i32)| V2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5) * TILE;
            // (From the lowest place it is caught at: the way up passes the others.)
            let caught = cells.iter().filter(|c| u.area.contains(mid(c)));
            if let Some(at) = caught.max_by_key(|c| c.1).copied() {
                let r = self.rides.entry((k, at));
                let (s, c) = r.or_insert_with(|| ride(self.g.ground(), u, at));
                next.extend(s.iter());
                cells.extend(c.iter());
            }
        }
        for l in self.lifts.iter().filter(|l| l.contains(&s)) {
            next.extend(l);
        }
        self.cells.insert(s, cells.into_iter().collect());
        self.next.insert(s, next.into_iter().collect());
    }

    /// Everything a new character gets to from `from`.
    fn all_from(&mut self, from: impl IntoIterator<Item = Spot>) -> BTreeSet<Spot> {
        let mut seen: BTreeSet<Spot> = from.into_iter().collect();
        let mut todo: Vec<Spot> = seen.iter().copied().collect();
        while let Some(s) = todo.pop() {
            self.look(s);
            todo.extend(self.next[&s].iter().filter(|n| seen.insert(**n)));
        }
        seen
    }

    fn hits(&self, s: Spot, t: &Target) -> bool {
        match t {
            Target::Cells(cells, _) => self.cells[&s].iter().any(|c| cells.contains(c)),
            Target::Stand((x, y)) => s.1 == *y && (s.0 - x).abs() <= 1,
        }
    }
}

/// The cell a body stands in with its feet there.
fn cell_of(feet: V2) -> Spot {
    (
        (feet.x / TILE).floor() as i32,
        ((feet.y - 0.5) / TILE).floor() as i32,
    )
}

struct Zone<'a> {
    z: &'a ZoneDef,
    gates: Vec<&'a ZoneObject>,
    /// Per gate: the cells one can be in while it is shut (a trial's lock shuts all of its gates).
    past: Vec<BTreeSet<Spot>>,
    /// What counts as out, by name.
    out: Vec<(String, Target)>,
    /// By which gates are shut (indices into `gates`).
    ways: BTreeMap<Vec<usize>, Ways<'a>>,
}

impl<'a> Zone<'a> {
    fn new(z: &'a ZoneDef) -> Self {
        let mut out: Vec<(String, Target)> = z
            .exits
            .iter()
            .map(|e| (e.digit.to_string(), Target::Cells(e.cells.clone(), e.side)))
            .collect();
        // The last lock of a run has no gate: holding its plates ends the trial.
        let locks = |o: &ZoneObject| match o.kind {
            ObjKind::Gate(GateTrigger::Trial(n)) => Some(n),
            _ => None,
        };
        let last = z.objects.iter().filter_map(locks).max().unwrap_or(0) + 1;
        for o in &z.objects {
            let name = match o.kind {
                ObjKind::Shrine => "shrine",
                ObjKind::Waypoint => "waypoint",
                // A Sounding room's line, a lodging's door, a trial's bell and its goals.
                ObjKind::Sounding if sounding::is_room(&z.id) => "line",
                ObjKind::Lodge(LodgeObj::Exit) => "door",
                ObjKind::TrialBell => "bell",
                ObjKind::TrialAltar => "altar",
                ObjKind::Plate(n) if n == last => "last plates",
                _ => continue,
            };
            out.push((name.to_owned(), Target::Stand(o.cell)));
        }
        let gates = gates(z);
        let rock = Space::new(z);
        let past = gates
            .iter()
            .map(|g| {
                let same =
                    |o: &&ZoneObject| o.id == g.id || locks(o).is_some() && locks(o) == locks(g);
                let s = rock.with_shut(gates.iter().copied().filter(same));
                let f = Self::flood(z, &s);
                (0..s.len())
                    .filter(|i| f.has(*i))
                    .map(|i| cell_of(s.at(i)))
                    .collect()
            })
            .collect();
        Self {
            z,
            gates,
            past,
            out,
            ways: BTreeMap::new(),
        }
    }

    fn ways(&mut self, shut: &[usize]) -> &mut Ways<'a> {
        if !self.ways.contains_key(shut) {
            // (From the zone with its gates open: most of it is the same.)
            let mut g = self.ways.get(&[][..]).map_or_else(
                || {
                    let mut g = ZoneGraph::new(self.z, moves());
                    g.step_off_too();
                    g
                },
                |w| w.g.clone(),
            );
            for i in shut {
                g.shut(self.gates[*i].cell);
            }
            self.ways.insert(shut.to_vec(), Ways::new(self.z, g));
        }
        self.ways.get_mut(shut).unwrap()
    }

    /// Everywhere the body gets to from the zone's entrances.
    fn flood(z: &ZoneDef, s: &Space) -> Flood {
        // (One comes back to life at a shrine, and starts the next session there, gates shut.)
        let rest = z.shrine().into_iter().chain(z.waypoint()).map(|o| o.feet());
        let entries = z.exits.iter().map(|e| e.arrival).chain(rest);
        s.flood(entries.chain([z.spawn]).map(|p| s.index(p)))
    }

    /// Every spot of the zone somebody could stand on, however they came there.
    fn spots(&mut self) -> BTreeSet<Spot> {
        let s = Space::new(self.z);
        let f = Self::flood(self.z, &s);
        let ways = self.ways(&[]);
        (0..s.len())
            .filter(|i| f.has(*i))
            .filter_map(|i| {
                let p = s.at(i);
                ways.g.stand(p.x, p.y)
            })
            .collect()
    }

    /// Does whoever roams `seen` get gate `g` open (all gates shut start so)?
    fn opens(&self, g: &ZoneObject, seen: &BTreeSet<Spot>) -> bool {
        let beside = |c: (i32, i32)| (-1..=1).any(|dx| seen.contains(&(c.0 + dx, c.1)));
        let all = |k: ObjKind, ch: Option<char>| {
            let mut of = self.z.objects.iter().filter(|o| o.kind == k);
            of.clone().next().is_some()
                && of.all(|o| ch.is_some_and(|ch| ch != o.ch) || beside(o.cell))
        };
        let foe = |o: &ZoneObject| match &o.kind {
            ObjKind::Enemy(e) if !e.summon => {
                let air = sounding::AIR.contains(&e.kind.as_str()) || e.kind == "driplurk";
                Some((o.feet(), o.cell, air))
            }
            _ => None,
        };
        let foes: Vec<(V2, (i32, i32), bool)> = self.z.objects.iter().filter_map(foe).collect();
        let room = |n: u8| {
            let mut counted = foes.iter().filter(|(h, ..)| {
                !room_cleared(g.feet(), n, &[(*h, true)])
                    && room_cleared(g.feet(), n, &[(*h, false)])
            });
            // Met on its own side of the gate (fliers and ceiling hangers come down to whoever is
            // below). A gate with nobody to wait for never opens.
            let met = |c: (i32, i32), air: bool| {
                let down = if air { 10 } else { 3 };
                seen.iter().any(|(x, y)| {
                    (x - c.0).abs() <= 5
                        && (-4..=down).contains(&(y - c.1))
                        && (x - g.cell.0) * (c.0 - g.cell.0) > 0
                })
            };
            counted.clone().next().is_some() && counted.all(|(_, c, air)| met(*c, *air))
        };
        match g.kind {
            ObjKind::Gate(GateTrigger::Lever(ch)) => self
                .z
                .objects
                .iter()
                .any(|o| o.kind == ObjKind::Lever && o.ch == ch && beside(o.cell)),
            ObjKind::Gate(GateTrigger::Room(n)) => room(n),
            ObjKind::Gate(GateTrigger::RoomLatch(n)) => {
                let homes: Vec<(V2, bool)> = foes.iter().map(|(h, ..)| (*h, true)).collect();
                room(n)
                    || seen.iter().any(|(x, y)| {
                        let at = V2::new((*x as f32 + 0.5) * TILE, (*y + 1) as f32 * TILE);
                        latch_opens(g.feet(), at, n, &homes)
                    })
            }
            // Open but for the fight, which ends one way or the other.
            ObjKind::Gate(GateTrigger::Boss) => true,
            ObjKind::Gate(GateTrigger::Trial(0)) => all(ObjKind::TrialBell, None),
            ObjKind::Gate(GateTrigger::Trial(n)) => all(ObjKind::Plate(n), None),
            _ => false,
        }
    }

    /// Everything reached from `s`, opening gates on the way: (spots, gates still shut). A gate
    /// there is no way round is open to begin with if `s` lies behind it.
    fn roam(&mut self, s: Spot) -> (BTreeSet<Spot>, Vec<usize>) {
        let mut shut: Vec<usize> = (0..self.gates.len())
            .filter(|i| self.past[*i].contains(&s))
            .collect();
        loop {
            let seen = self.ways(&shut).all_from([s]);
            let left: Vec<usize> = shut
                .iter()
                .copied()
                .filter(|i| !self.opens(self.gates[*i], &seen))
                .collect();
            if left.len() == shut.len() {
                return (seen, shut);
            }
            shut = left;
        }
    }

    /// Names of the ways out among the spots `seen` with the gates `shut`.
    fn outs(&mut self, seen: &BTreeSet<Spot>, shut: &[usize]) -> BTreeSet<String> {
        self.ways(shut);
        let ways = &self.ways[shut];
        self.out
            .iter()
            .filter(|(_, t)| seen.iter().any(|s| ways.hits(*s, t)))
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// Pockets without a way out: their spots, and what is wrong with them.
    fn pockets(&mut self) -> Vec<(BTreeSet<Spot>, String)> {
        let spots = self.spots();
        self.ways(&[]).all_from(spots.iter().copied());
        let shut: Vec<usize> = (0..self.gates.len()).collect();
        let spots = self.ways(&shut).all_from(spots);
        // Back from the ways out, with every gate shut.
        let ways = &self.ways[&shut];
        let mut back: BTreeMap<Spot, Vec<Spot>> = BTreeMap::new();
        for s in &spots {
            for n in &ways.next[s] {
                back.entry(*n).or_default().push(*s);
            }
        }
        let mut todo: VecDeque<Spot> = spots
            .iter()
            .copied()
            .filter(|s| self.out.iter().any(|(_, t)| ways.hits(*s, t)))
            .collect();
        let mut safe: BTreeSet<Spot> = todo.iter().copied().collect();
        while let Some(s) = todo.pop_front() {
            for b in back.get(&s).into_iter().flatten() {
                if safe.insert(*b) {
                    todo.push_back(*b);
                }
            }
        }
        // The rest needs a gate opened from inside, or is a trap.
        let mut bad: Vec<(BTreeSet<Spot>, String)> = Vec::new();
        for s in spots.difference(&safe) {
            if bad.iter().any(|(p, _)| p.contains(s)) {
                continue;
            }
            let (seen, shut) = self.roam(*s);
            if !self.outs(&seen, &shut).is_empty() {
                continue;
            }
            let ids: Vec<&str> = shut.iter().map(|i| self.gates[*i].id.as_str()).collect();
            let (x0, x1) = (
                seen.iter().map(|s| s.0).min(),
                seen.iter().map(|s| s.0).max(),
            );
            let top = seen.iter().min_by_key(|s| s.1).unwrap();
            let low = seen.iter().max_by_key(|s| s.1).unwrap();
            let mut why = format!(
                "{}: stuck at ({},{}): a new character gets no farther than columns {}-{}, from \
                 ({},{}) up to ({},{}), and to none of its ways out",
                self.z.id,
                s.0,
                s.1,
                x0.unwrap(),
                x1.unwrap(),
                low.0,
                low.1,
                top.0,
                top.1
            );
            if !ids.is_empty() {
                why += &format!("; not to be opened from in there: {}", ids.join(", "));
            }
            // Pockets that lead into each other are one.
            let (mine, rest): (Vec<_>, Vec<_>) =
                bad.into_iter().partition(|(p, _)| !p.is_disjoint(&seen));
            bad = rest;
            let mut all = seen;
            let first = mine.first().map(|(_, w)| w.clone());
            all.extend(mine.into_iter().flat_map(|(p, _)| p));
            bad.push((all, first.unwrap_or(why)));
        }
        bad
    }
}

/// Everything wrong in one level file: pockets no `stuck-ok` line allows, and stale lines.
fn problems(src: &str, zone: &mut Zone) -> Vec<String> {
    let z = zone.z;
    let mut bad = zone.pockets();
    let mut out = Vec::new();
    for note in src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("// stuck-ok:"))
    {
        let mut words = note.trim().splitn(3, char::is_whitespace);
        let (zone, at, why) = (words.next(), words.next(), words.next());
        let cell = at.and_then(|a| {
            let (x, y) = a.split_once(',')?;
            Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?))
        });
        let (Some(zone), Some(cell)) = (zone, cell) else {
            out.push(format!("{}: `stuck-ok:{note}`: needs <zone> <x>,<y>", z.id));
            continue;
        };
        if why.is_none_or(|w| w.trim().is_empty()) {
            out.push(format!("{}: `stuck-ok:{note}` gives no reason", z.id));
        }
        let before = bad.len();
        bad.retain(|(p, _)| !(zone == z.id && p.contains(&cell)));
        if bad.len() == before {
            out.push(format!(
                "{}: `stuck-ok:{note}`: nobody is stuck there",
                z.id
            ));
        }
    }
    out.extend(bad.into_iter().map(|(_, w)| w));
    out
}

type Place = (String, String);

/// What is wrong in every level file and Sounding room, and the ways out each entrance of the world
/// leads to (by exit digit, `P` and shrine).
#[derive(Default)]
struct Found {
    levels: Vec<String>,
    sounding: Vec<String>,
    leads: BTreeMap<Place, BTreeSet<String>>,
}

fn leads(zone: &mut Zone) -> Vec<(Place, BTreeSet<String>)> {
    let z = zone.z;
    let mut starts: Vec<(String, V2)> = z
        .exits
        .iter()
        .map(|e| (e.digit.to_string(), e.arrival))
        .collect();
    starts.push(("P".into(), z.spawn));
    starts.extend(z.shrine().map(|s| ("shrine".to_owned(), s.feet())));
    let c = Collider::new(z);
    starts
        .into_iter()
        .map(|(name, at)| {
            // (Whoever arrives in the air falls first.)
            let feet = (0..).map(|k| at.y + k as f32);
            let feet = feet.into_iter().find(|y| c.on_floor(at.x, *y)).unwrap();
            let (seen, shut) = zone.roam(c.spot(at.x, feet));
            ((z.id.clone(), name), zone.outs(&seen, &shut))
        })
        .collect()
}

/// A Sounding room is its zone without gates, exits and shrines (`build_room`): only the line
/// leads out.
fn sounding_pockets(zone: &mut Zone) -> Vec<String> {
    let room = sounding::build_room(zone.z, &RoomId::first(0, 1));
    let mut r = Zone::new(&room);
    r.ways
        .insert(Vec::new(), Ways::new(&room, zone.ways(&[]).g.walled(&room)));
    let bad = r.pockets().into_iter();
    bad.map(|(_, w)| format!("(from {}) {w}", zone.z.id))
        .collect()
}

fn found() -> &'static Found {
    static F: OnceLock<Found> = OnceLock::new();
    F.get_or_init(|| {
        let mut files = level_files(&godot_dir().join("levels"));
        assert!(files.len() > world().zones.len(), "trials and lodgings too");
        // `STUCK_ZONE=<id>[,<id>]`: only these, to try an edit out.
        if let Ok(only) = std::env::var("STUCK_ZONE") {
            files.retain(|f| only.split(',').any(|z| f.file_stem().unwrap() == z));
        }
        // (The biggest first: they are shared out over a few threads.)
        files.sort_by_key(|f| std::cmp::Reverse(std::fs::metadata(f).unwrap().len()));
        let mut all = Found::default();
        for f in par_map(&files, |f| {
            let src = std::fs::read_to_string(f).unwrap();
            let z = ZoneDef::parse(&src).unwrap_or_else(|e| panic!("{e}"));
            let mut zone = Zone::new(&z);
            let mut out = Found {
                levels: problems(&src, &mut zone),
                ..Found::default()
            };
            if world().zones.contains_key(&z.id) {
                out.leads = leads(&mut zone).into_iter().collect();
            }
            if sounding::ROOM_POOL.contains(&z.id.as_str()) || z.id == sounding::LANDING_BASE {
                out.sounding = sounding_pockets(&mut zone);
            }
            out
        }) {
            all.levels.extend(f.levels);
            all.sounding.extend(f.sounding);
            all.leads.extend(f.leads);
        }
        all.levels.sort();
        all.sounding.sort();
        all
    })
}

fn report(bad: &[String]) {
    assert!(
        bad.is_empty(),
        "{} place(s) with no way out:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn every_spot_has_a_way_out() {
    report(&found().levels);
}

#[test]
fn every_spot_of_a_sounding_room_leads_to_its_line() {
    report(&found().sounding);
}

/// Following the exits, everyone comes to a waypoint: from every exit's arrival, every shrine and
/// every `P`. (From a waypoint everyone travels home: Lanternrest's is always lit.)
#[test]
fn every_entrance_leads_home() {
    let leads = &found().leads;
    let mut home: BTreeSet<&Place> = BTreeSet::new();
    loop {
        let more: Vec<&Place> = leads
            .iter()
            .filter(|(p, _)| !home.contains(p))
            .filter(|((id, _), outs)| {
                outs.iter().any(|o| {
                    let exit = o.chars().next().and_then(|d| world().zones[id].exit(d));
                    o == "waypoint"
                        || exit.is_some_and(|e| {
                            home.contains(&(e.target_zone.clone(), e.target_exit.to_string()))
                        })
                })
            })
            .map(|(p, _)| p)
            .collect();
        if more.is_empty() {
            break;
        }
        home.extend(more);
    }
    let lost: Vec<_> = leads.iter().filter(|(p, _)| !home.contains(p)).collect();
    assert!(lost.is_empty(), "no way home from {lost:#?}");
}

/// Exits a new character can't walk to from another entrance of their zone: (zone, from, to). All of
/// them are gates on purpose; everywhere else one can turn round and walk back.
const ONE_WAY: [(&str, char, char); 12] = [
    // The gate at the top only opens from below.
    ("cinder_lift", '2', '1'),
    ("cinder_lift", '2', '3'),
    // The way on opens when the boss falls (and stays open for whoever has beaten it).
    ("false_harbour", '1', '2'),
    ("false_harbour", '2', '1'),
    ("great_balance", '1', '2'),
    ("great_balance", '2', '1'),
    ("shardcrown_arena", '1', '2'),
    ("shardcrown_arena", '2', '1'),
    ("sough_arena", '1', '2'),
    ("sough_arena", '2', '1'),
    ("wraith_arena", '1', '2'),
    ("wraith_arena", '2', '1'),
];

#[test]
fn every_way_can_be_walked_back() {
    let mut got = Vec::new();
    for ((zone, from), outs) in &found().leads {
        let Some(from) = from.chars().next().filter(char::is_ascii_digit) else {
            continue;
        };
        for e in &world().zones[zone].exits {
            if !outs.contains(&e.digit.to_string()) {
                got.push((zone.as_str(), from, e.digit));
            }
        }
    }
    assert_eq!(got, ONE_WAY, "exits out of reach from another entrance");
}

#[test]
fn the_way_out_check_finds_traps() {
    let zone = |legend: &str, rows: &[&str]| {
        format!(
            "zone t\nbiome ruins\nmap 0 0\n{legend}\ngrid\n##############\n{}\n##############\nend\n",
            rows.join("\n")
        )
    };
    let found = |src: &str| {
        let z = ZoneDef::parse(src).unwrap();
        problems(src, &mut Zone::new(&z))
    };
    // A shrine on a ledge `rows` tall over a pit.
    let pit = |plank: &str| {
        zone(
            "",
            &[
                "#............#",
                "#............#",
                "#PS..........#",
                "####.........#",
                plank,
                "####.........#",
                "####.........#",
            ],
        )
    };
    let deep = pit("####.........#");
    let bad = found(&deep);
    assert_eq!(bad.len(), 1, "a 4-tile drop: {bad:?}");
    for part in ["t: stuck at (", "columns 4-12", "none of its ways out"] {
        assert!(bad[0].contains(part), "{part}: {}", bad[0]);
    }
    assert_eq!(found(&pit("####==.......#")), [""; 0], "a plank half-way");

    // A plank can't be dropped through: the loft over it is a trap, a gap lets one out.
    let loft = |floor: &str| {
        zone(
            "",
            &[
                "#............#",
                "#............#",
                floor,
                "#............#",
                "#............#",
                "#PS..........#",
            ],
        )
    };
    assert_eq!(found(&loft("#============#")).len(), 1);
    assert_eq!(found(&loft("#===========.#")), [""; 0]);

    // What carries one out counts: a lift, a tide, an updraft.
    let shaft = |legend: &str| {
        zone(
            legend,
            &[
                "#............#",
                "#............#",
                "#PS..........#",
                "####.........#",
                "####.........#",
                "####.........#",
                "####.........#",
                "####.........#",
                "####.u.......#",
            ],
        )
    };
    assert_eq!(found(&shaft("legend u deco lantern")).len(), 1);
    for help in ["platform 0 -6 40", "updraft 8", "updraft 8 7 0 3"] {
        assert_eq!(
            found(&shaft(&format!("legend u {help}"))),
            [""; 0],
            "{help}"
        );
    }
    let pool = shaft("legend u deco lantern\nlegend v tide 9 1 6 14").replace("####.u", "####vu");
    assert_eq!(found(&pool), [""; 0], "the tide lifts one out");
    // Hollows: a light one is a way out, a turning one too (one can wait), a heavy one is none.
    for (pull, traps) in [("light", 0), ("turn 16", 0), ("heavy", 1)] {
        assert_eq!(
            found(&shaft(&format!("legend u hollow 8 9 {pull}"))).len(),
            traps,
            "{pull}"
        );
    }

    // A closet with a shrine behind a gate: one comes back to life in there with the gate shut.
    let closet = |gate: &str, inside: &str, outside: &str| {
        zone(
            &format!("legend G gate {gate}\nlegend B enemy bloomspitter"),
            &[
                "#............#",
                "#............#",
                "#######......#",
                "#######......#",
                "#............#",
                "#............#",
                &format!("#.S.{inside}.G.{outside}.P..#"),
            ],
        )
    };
    let traps = |gate, inside, outside| found(&closet(gate, inside, outside));
    assert_eq!(
        traps("lever=L", ".", "L"),
        [""; 0],
        "whoever is outside opens it"
    );
    let shut = traps("lever=L", "L", ".");
    assert_eq!(shut.len(), 1, "nobody outside opens it: {shut:?}");
    assert!(shut[0].contains("not to be opened from in there: t/gate0"));
    assert_eq!(
        traps("room=9", ".", "B"),
        [""; 0],
        "the foe is on this side"
    );
    assert_eq!(traps("room=9", "B", ".").len(), 1, "it is on the other");
    assert_eq!(traps("room=9 latch", "B", "."), [""; 0], "latched");
    assert_eq!(traps("room=9", ".", ".").len(), 1, "it waits for nobody");
    // The annotation: a cell of the pocket, and a reason.
    let ok = |note: &str| found(&format!("// stuck-ok: {note}\n{deep}"));
    assert_eq!(ok("t 6,7 the pit is the arena"), [""; 0]);
    assert!(ok("t 6,7")[0].contains("gives no reason"));
    assert_eq!(ok("t 2,3 not down there").len(), 2);
    assert!(ok("t the pit")[0].contains("needs <zone> <x>,<y>"));
}

/// Prints, per entrance, the exits and rest points a new character gets to from it.
#[test]
#[ignore]
fn dbg_leads() {
    for ((zone, from), outs) in &found().leads {
        let missing: Vec<char> = world().zones[zone]
            .exits
            .iter()
            .map(|e| e.digit)
            .filter(|d| !outs.contains(&d.to_string()))
            .collect();
        eprintln!("{zone} from {from}: {outs:?} not {missing:?}");
    }
}

/// `STUCK_ZONE=<zone> STUCK_FROM=<x>,<y>`: prints everywhere a new character gets to from a spot.
#[test]
#[ignore]
fn dbg_from() {
    let var = |v| std::env::var(v).ok();
    let (Some(id), Some(from)) = (var("STUCK_ZONE"), var("STUCK_FROM")) else {
        return;
    };
    let (x, y) = from.split_once(',').unwrap();
    let z = &world().zones[&id];
    let mut zone = Zone::new(z);
    let (seen, shut) = zone.roam((x.parse().unwrap(), y.parse().unwrap()));
    eprintln!(
        "ways out: {:?}, gates shut: {shut:?}",
        zone.outs(&seen, &shut)
    );
    for y in 0..z.height {
        let cell = |x| match z.cell(x, y) {
            _ if seen.contains(&(x, y)) => '@',
            Cell::Solid if z.hidden(x, y) => '?',
            Cell::Solid => '#',
            Cell::OneWay => '=',
            Cell::Air => '.',
        };
        eprintln!("{y:2} {}", (0..z.width).map(cell).collect::<String>());
    }
}
