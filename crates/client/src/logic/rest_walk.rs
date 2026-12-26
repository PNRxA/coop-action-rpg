//! How far it is from one place to rest to the next, along the way the main quests lead.
//!
//! Fallen foes return only when someone rests, and a rest is the only free heal, so the walk
//! between two shrines (or waypoints) is one breath of the game. This walks the real levels with
//! the player bot's planner (`pilot/nav.rs`: the real movement controller, no double or wall
//! jump, shut gates solid) and adds up the tiles of every hop, taken as a straight line.
//!
//! `cargo test -p coop-client --lib rest_walk -- --nocapture` prints the table of docs/LEVELS.md.
//!
//! A rest point counts as on the way when passing by it costs at most [`DETOUR`] tiles. A foe
//! counts when the way comes into its aggro range with no rock between, or when a room gate on
//! the way waits for it; each once per stretch, as it stays down until the next rest. Bosses and
//! their minions don't count. Waiting for a tide, a turning hollow or a platform isn't in the tiles.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

use super::enemy_ai::{Archetype, enemy_def, kind_id};
use super::math::V2;
use super::movement::MoveParams;
use super::pilot::nav::{Nav, spot_feet, spot_of};
use super::reach::{Collider, Pattern, Spot, hop, par_map, patterns};
use super::world::WorldDef;
use super::zone::{Cell, GateTrigger, ObjKind, TILE, ZoneDef, ZoneObject, room_cleared};

/// Extra tiles a player walks to rest at a shrine that isn't right on the way (it stands within
/// a dozen tiles of it: in sight).
const DETOUR: f32 = 24.0;

/// The longest walk between two rests, and the most foes on one, that the main way may have:
/// half as long again as the longest one of the acts that never needed help (207 tiles), and as
/// many foes as the busiest of them.
const MAX_TILES: f32 = 310.0;
const MAX_FOES: usize = 14;

/// One trip: it starts at the first zone's rest point and ends at the last one's. In each zone
/// come the things to walk to there, in order: an NPC, an object's id (without the zone; a lever
/// opens its gate for the trips after it too), or a cell `x,y`.
type Trip = &'static [(&'static str, &'static [&'static str])];

/// The main quests in order. Fast travel (to a lit waypoint) lies between the trips.
const MAIN: [Trip; 23] = [
    // The Dimming: find Mott, tell Wick.
    &[
        ("hub", &[]),
        ("mossgate_walk", &[]),
        ("sunken_belfry", &["mott"]),
        ("mossgate_walk", &[]),
        ("hub", &[]),
    ],
    // Lost Lines: Tamsin, then the survey of the cistern.
    &[
        ("hub", &[]),
        ("mossgate_walk", &[]),
        ("sunken_belfry", &[]),
        ("whisper_nook", &["tamsin"]),
        ("sunken_belfry", &[]),
        ("ivy_cistern", &[]),
    ],
    // Down the Hollow: Sister Fen. (Without a double jump there is no way back up into the Hall:
    // on to the Hollow's waypoint.)
    &[
        ("hub", &[]),
        ("hollow_drop", &[]),
        ("glimmer_hall", &[]),
        ("echo_pools", &["fen"]),
        ("geode_hollow", &[]),
    ],
    &[("glimmer_hall", &[]), ("shardcrown_arena", &[])],
    &[("shardcrown_arena", &[]), ("cinder_gate", &[])],
    // The Smoke Child: Nell, the Ember Vault, and back to where one can travel home.
    &[
        ("cinder_gate", &["jory"]),
        ("slag_galleries", &["lever0"]),
        ("bellows_shaft", &["nell"]),
        ("ember_vault", &["chest0"]),
        ("bellows_shaft", &[]),
        ("slag_galleries", &[]),
        ("cinder_gate", &[]),
    ],
    // Kiln Heart.
    &[
        ("cinder_gate", &[]),
        ("slag_galleries", &[]),
        ("bellows_shaft", &[]),
        ("crucible_hall", &["mott"]),
        ("wraith_arena", &[]),
    ],
    &[
        ("wraith_arena", &[]),
        ("cinder_lift", &[]),
        ("gale_stair", &[]),
        ("windbreak_gallery", &[]),
    ],
    // Ropes and Ribbons: over the bridge at the top, back to Corra.
    &[
        ("windbreak_gallery", &[]),
        ("chime_spires", &["11,7"]),
        ("windbreak_gallery", &[]),
    ],
    // What the Wind Carries: the reliquary.
    &[
        ("windbreak_gallery", &[]),
        ("chime_spires", &[]),
        ("hollow_reliquary", &["chest0"]),
        ("chime_spires", &[]),
        ("windbreak_gallery", &[]),
    ],
    &[
        ("windbreak_gallery", &[]),
        ("banner_bridges", &[]),
        ("breathing_hall", &[]),
        ("sough_arena", &[]),
    ],
    &[
        ("sough_arena", &[]),
        ("weeping_steps", &[]),
        ("lantern_quay", &[]),
    ],
    // Slack and Flood, The Ferryman's Toll: Dregs, then back to Marl.
    &[
        ("lantern_quay", &[]),
        ("tidelocks", &["lever0"]),
        ("wreckers_row", &["dregs"]),
        ("tidelocks", &[]),
        ("lantern_quay", &[]),
    ],
    &[
        ("lantern_quay", &[]),
        ("tidelocks", &[]),
        ("wreckers_row", &[]),
        ("bell_deeps", &[]),
        ("false_harbour", &[]),
    ],
    // Loose Ends, Riggers' Rest: down after the spark.
    &[
        ("false_harbour", &[]),
        ("loose_stair", &[]),
        ("riggers_rest", &[]),
    ],
    // Half a Farthing: up to the sill they are stuck on, and back to Edda.
    &[
        ("riggers_rest", &[]),
        ("upside_row", &[FARTHING]),
        ("riggers_rest", &[]),
    ],
    // Dead Weight: the lodehulks of the Long Plumb, and back with the lead.
    &[
        ("riggers_rest", &[]),
        ("upside_row", &[]),
        ("slack_lines", &[]),
        ("long_plumb", &[]),
        ("slack_lines", &[]),
        ("upside_row", &[]),
        ("riggers_rest", &[]),
    ],
    // The Long Plumb, The Counterpoise.
    &[
        ("riggers_rest", &[]),
        ("upside_row", &[]),
        ("slack_lines", &[]),
        ("long_plumb", &[]),
        ("great_balance", &[]),
    ],
    // Dust on the Lamps: up the Long Rope to the Landing.
    &[
        ("great_balance", &[]),
        ("long_rope", &[]),
        ("the_landing", &[]),
    ],
    // Swept Under: Whisk, and back to Nan.
    &[
        ("the_landing", &[]),
        ("covered_rooms", &[WHISK]),
        ("the_landing", &[]),
    ],
    // Lights Out: the lamps of the Rafter Walk, and back (past its shrine once more).
    &[
        ("the_landing", &[]),
        ("covered_rooms", &[]),
        ("rafter_walk", &["wakelamp3"]),
    ],
    &[
        ("rafter_walk", &[]),
        ("covered_rooms", &[]),
        ("the_landing", &[]),
    ],
    // The Caretaker.
    &[
        ("the_landing", &[]),
        ("covered_rooms", &[]),
        ("rafter_walk", &[]),
        ("clock_case", &[]),
        ("last_shutter", &[]),
    ],
];

/// Where Whisk hides in the Covered Rooms.
const WHISK: &str = "56,49";

/// Where Farthing sits in Upside Row.
const FARTHING: &str = "79,13";

/// The ways round, and the zones no main quest needs.
const SIDE: [Trip; 4] = [
    &[
        ("hub", &[]),
        ("rootwound", &[]),
        ("prism_chimney", &[]),
        ("echo_pools", &[]),
        ("geode_hollow", &[]),
    ],
    &[
        ("lantern_quay", &[]),
        ("tidelocks", &[]),
        ("wreckers_row", &[]),
        ("pearl_cellar", &["chest0"]),
        ("wreckers_row", &[]),
        ("bell_deeps", &[]),
    ],
    // The Assay.
    &[
        ("slack_lines", &[]),
        ("assay_room", &["chest0"]),
        ("slack_lines", &[]),
    ],
    // The Lumber Room.
    &[
        ("rafter_walk", &[]),
        ("lumber_room", &["chest0"]),
        ("rafter_walk", &[]),
    ],
];

/// One pass through a zone.
#[derive(Clone)]
struct Visit {
    zone: &'static str,
    /// In by this exit (`None`: from the zone's rest point).
    entry: Option<char>,
    goals: &'static [&'static str],
    /// Out by this one (`None`: to the rest point).
    exit: Option<char>,
    /// Lever gates that are shut, by id, on the way in.
    shut: Vec<String>,
}

/// A piece of the way that ends at a rest point (or at the zone's exit).
#[derive(Debug, Clone, Default)]
struct Piece {
    tiles: f32,
    foes: BTreeSet<String>,
    rest: Option<String>,
}

/// One walk from a rest to the next.
#[derive(Debug, Clone)]
struct Stretch {
    from: String,
    to: String,
    via: Vec<&'static str>,
    tiles: f32,
    foes: BTreeSet<String>,
}

struct Walker<'a> {
    z: &'a ZoneDef,
    nav: RefCell<Nav>,
    c: Collider,
    pats: Vec<Pattern>,
}

/// Where a walk goes: a point, or an exit.
#[derive(Clone, Copy)]
enum Goal {
    At(V2),
    Exit(char),
}

fn gate_cells(z: &ZoneDef, id: &str) -> Vec<(i32, i32)> {
    let g = z.objects.iter().find(|o| o.id == id).unwrap();
    (0..3).map(|dy| (g.cell.0, g.cell.1 - dy)).collect()
}

impl<'a> Walker<'a> {
    fn new(z: &'a ZoneDef, shut: &[String]) -> Self {
        let cells: Vec<_> = shut.iter().flat_map(|g| gate_cells(z, g)).collect();
        let mut c = Collider::wet(z).unwrap_or_else(|| Collider::new(z));
        for (x, y) in &cells {
            c.block(*x, *y);
        }
        Self {
            z,
            nav: RefCell::new(Nav::thorough(z, MoveParams::default(), &cells)),
            c,
            pats: patterns(MoveParams::default()),
        }
    }

    /// The first spot stood on from `p` (an arrival may be in the air).
    fn settle(&self, p: V2) -> Spot {
        let idle = self.pats.iter().find(|p| p.dir1 == 0.0).unwrap();
        let still = Pattern {
            jump: false,
            ..*idle
        };
        hop(&self.c, MoveParams::default(), p.x, p.y - 0.5, still)
            .spots
            .first()
            .unwrap_or_else(|| panic!("{}: nothing to stand on at {p:?}", self.z.id))
            .0
    }

    /// Can one leave by exit `d` with one hop from `s`?
    fn leaves(&self, s: Spot, d: char) -> bool {
        let e = self.z.exit(d).unwrap();
        let near = |(x, y): &(i32, i32)| (x - s.0).abs() <= 6 && (-6..=14).contains(&(y - s.1));
        if !e.cells.iter().any(near) {
            return false;
        }
        let f = spot_feet(s);
        self.c.hops_at(&self.pats, f.x, f.y).iter().any(|p| {
            let h = hop(&self.c, MoveParams::default(), f.x, f.y, *p);
            h.cells.iter().any(|c| e.cells.contains(c))
        })
    }

    /// The way from `from` to `goal`: every spot stood on, both ends included.
    fn way(&self, from: Spot, goal: Goal) -> Vec<Spot> {
        let toward = match goal {
            Goal::At(p) => p,
            Goal::Exit(d) => {
                let cells = &self.z.exit(d).unwrap().cells;
                spot_feet(cells[cells.len() / 2])
            }
        };
        let to = spot_of(toward);
        let there = |s: Spot| match goal {
            Goal::At(_) => (s.0 - to.0).abs() <= 1 && s.1 == to.1,
            Goal::Exit(d) => self.leaves(s, d),
        };
        let path = self.nav.borrow_mut().plan(from, &there, toward, 40_000);
        let path = path.unwrap_or_else(|| panic!("{}: no way from {from:?} to {to:?}", self.z.id));
        let mut out = vec![from];
        out.extend(path.iter().map(|e| e.to));
        if let Goal::Exit(d) = goal {
            // The last hop, out of the zone.
            let last = *out.last().unwrap();
            let far = |c: &&Spot| (c.0 - last.0).pow(2) + (c.1 - last.1).pow(2);
            out.extend(self.z.exit(d).unwrap().cells.iter().min_by_key(far));
        }
        out
    }

    /// The foes met on `way`, by spawner.
    fn foes(&self, way: &[Spot]) -> BTreeSet<String> {
        let clear = |a: V2, b: V2| {
            let n = ((b - a).length() / 8.0).ceil().max(1.0) as i32;
            (0..=n).all(|i| {
                let p = a + (b - a) * (i as f32 / n as f32);
                let (x, y) = ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32);
                self.z.cell(x, y) != Cell::Solid || self.z.hidden(x, y)
            })
        };
        let up = V2::new(0.0, -12.0);
        let gates: Vec<_> = self
            .z
            .objects
            .iter()
            .filter_map(|o| match o.kind {
                ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) => Some((o, n)),
                _ => None,
            })
            .filter(|(o, _)| {
                way.iter()
                    .any(|s| s.0 == o.cell.0 && (s.1 - o.cell.1).abs() <= 1)
            })
            .collect();
        let mut out = BTreeSet::new();
        for (i, (e, home)) in self.z.enemy_spawners().iter().enumerate() {
            let def = enemy_def(kind_id(&e.kind).unwrap());
            if e.summon || def.is_boss() {
                continue;
            }
            let met = way.iter().any(|s| {
                let p = spot_feet(*s) + up;
                (p - (*home + up)).length() <= def.aggro && clear(p, *home + up)
            });
            let held = gates.iter().any(|(g, n)| {
                !room_cleared(g.feet(), *n, &[(*home, true)])
                    && room_cleared(g.feet(), *n, &[(*home, false)])
            });
            if met || held {
                let elite = if e.elite { "*" } else { "" };
                out.insert(format!("{}/{i} {}{elite}", self.z.id, e.kind));
            }
        }
        out
    }
}

fn tiles(way: &[Spot]) -> f32 {
    way.windows(2)
        .map(|w| (spot_feet(w[1]) - spot_feet(w[0])).length() / TILE)
        .sum()
}

fn rest_points(z: &ZoneDef) -> Vec<(String, V2)> {
    z.objects_of(|k| matches!(k, ObjKind::Shrine | ObjKind::Waypoint))
        .map(|o| (o.id.clone(), o.feet()))
        .collect()
}

/// Walks one visit: a piece per rest on the way, and one to the exit.
/// `walkers`: the zone's planners so far, by the gates shut (what they have worked out is kept).
fn walk<'a>(
    z: &'a ZoneDef,
    v: &Visit,
    walkers: &mut BTreeMap<Vec<String>, Rc<Walker<'a>>>,
) -> Vec<Piece> {
    let rests = rest_points(z);
    let mut walker = |shut: &Vec<String>| {
        let w = walkers.entry(shut.clone());
        w.or_insert_with(|| Rc::new(Walker::new(z, shut))).clone()
    };
    let mut w = walker(&v.shut);
    let mut goals: Vec<(Goal, Option<&str>)> = v
        .goals
        .iter()
        .map(|g| {
            if let Some((x, y)) = g.split_once(',') {
                let cell = (x.parse().unwrap(), y.parse().unwrap());
                return (Goal::At(spot_feet(cell)), None);
            }
            let id = format!("{}/{g}", z.id);
            let o = z
                .objects
                .iter()
                .find(|o| o.id == id || matches!(&o.kind, ObjKind::Npc(n) if n == g))
                .unwrap_or_else(|| panic!("no {g} in {}", z.id));
            (Goal::At(o.feet()), (o.kind == ObjKind::Lever).then_some(*g))
        })
        .collect();
    if let Some(d) = v.exit {
        goals.push((Goal::Exit(d), None));
    }
    let mut out = vec![Piece::default()];
    let mut at = match v.entry {
        Some(d) => w.settle(z.exit(d).unwrap().arrival),
        // (The one nearer to where the way leads.)
        None => rests
            .iter()
            .map(|r| spot_of(r.1))
            .min_by(|a, b| {
                let far = |s: Spot| goals.first().map_or(0.0, |g| tiles(&w.way(s, g.0)));
                far(*a).total_cmp(&far(*b))
            })
            .unwrap(),
    };
    // A rest is taken once per visit.
    let mut rested: BTreeSet<&str> = BTreeSet::new();
    if v.entry.is_none() {
        rested.extend(rests.iter().map(|r| r.0.as_str()));
    }
    let add = |out: &mut Vec<Piece>, w: &Walker, way: &[Spot]| {
        let p = out.last_mut().unwrap();
        p.tiles += tiles(way);
        p.foes.extend(w.foes(way));
    };
    for (goal, lever) in goals {
        loop {
            let direct = w.way(at, goal);
            // The first rest point that is hardly a detour.
            let mut stop: Option<(f32, usize, Vec<Spot>)> = None;
            for (i, (id, feet)) in rests.iter().enumerate() {
                if rested.contains(id.as_str()) {
                    continue;
                }
                let there = w.way(at, Goal::At(*feet));
                let on = w.way(*there.last().unwrap(), goal);
                let extra = tiles(&there) + tiles(&on) - tiles(&direct);
                let first = stop.as_ref().is_none_or(|s| tiles(&there) < s.0);
                if extra <= DETOUR && first {
                    stop = Some((tiles(&there), i, there));
                }
            }
            let Some((_, i, there)) = stop else {
                add(&mut out, &w, &direct);
                at = *direct.last().unwrap();
                break;
            };
            add(&mut out, &w, &there);
            at = *there.last().unwrap();
            out.last_mut().unwrap().rest = Some(rests[i].0.clone());
            out.push(Piece::default());
            rested.insert(&rests[i].0);
        }
        if let Some(l) = lever {
            let shut: Vec<String> = v.shut.iter().filter(|g| !opens(z, l, g)).cloned().collect();
            w = walker(&shut);
        }
    }
    if v.exit.is_none() {
        // To the nearest rest point, unless one was just passed.
        let near = rests
            .iter()
            .filter(|r| !rested.contains(r.0.as_str()) || !v.goals.is_empty())
            .map(|r| (w.way(at, Goal::At(r.1)), &r.0))
            .min_by(|a, b| tiles(&a.0).total_cmp(&tiles(&b.0)));
        if let Some((way, id)) = near {
            add(&mut out, &w, &way);
            out.last_mut().unwrap().rest = Some(id.clone());
        }
    }
    out
}

/// Does `lever` of `z` open the gate `id`?
fn opens(z: &ZoneDef, lever: &str, id: &str) -> bool {
    let obj = |i: &str| z.objects.iter().find(|o| o.id == i).unwrap();
    let l = obj(&format!("{}/{lever}", z.id));
    matches!(obj(id).kind, ObjKind::Gate(GateTrigger::Lever(c)) if c == l.ch)
}

fn world() -> WorldDef {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

/// Every stretch of these trips. Lever gates are shut until a trip pulls their lever, unless
/// `levers_pulled`.
fn stretches(w: &WorldDef, trips: &[Trip], levers_pulled: bool) -> Vec<Stretch> {
    // Which visits there are, with the levers pulled before each.
    let lever_gate = |o: &&ZoneObject| matches!(o.kind, ObjKind::Gate(GateTrigger::Lever(_)));
    let mut pulled: BTreeSet<String> = BTreeSet::new();
    if levers_pulled {
        let gates = w.zones.values().flat_map(|z| z.objects.iter());
        pulled.extend(gates.filter(lever_gate).map(|g| g.id.clone()));
    }
    let mut visits: Vec<Vec<Visit>> = Vec::new();
    for t in trips {
        let mut row = Vec::new();
        for (i, (id, goals)) in t.iter().enumerate() {
            let z = &w.zones[*id];
            let gate_to = |n: &str| {
                let e = z.exits.iter().find(|e| e.target_zone == n);
                e.unwrap_or_else(|| panic!("{id} has no exit to {n}")).digit
            };
            let lever_gates = z.objects.iter().filter(lever_gate).map(|g| g.id.clone());
            let shut: Vec<String> = lever_gates.filter(|g| !pulled.contains(g)).collect();
            for l in goals.iter().filter(|g| g.starts_with("lever")) {
                pulled.extend(shut.iter().filter(|g| opens(z, l, g)).cloned());
            }
            row.push(Visit {
                zone: id,
                entry: i.checked_sub(1).map(|p| gate_to(t[p].0)),
                goals,
                exit: t.get(i + 1).map(|n| gate_to(n.0)),
                shut,
            });
        }
        visits.push(row);
    }
    // Zone by zone, the biggest first, so that a zone's planner is shared by its visits.
    let mut zones: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for (a, row) in visits.iter().enumerate() {
        for (b, v) in row.iter().enumerate() {
            zones.entry(v.zone).or_default().push((a, b));
        }
    }
    let mut zones: Vec<_> = zones.into_iter().collect();
    zones.sort_by_key(|(id, _)| std::cmp::Reverse(w.zones[*id].width * w.zones[*id].height));
    let mut pieces: BTreeMap<(usize, usize), Vec<Piece>> = par_map(&zones, |(id, all)| {
        let mut walkers = BTreeMap::new();
        all.iter()
            .map(|&(a, b)| ((a, b), walk(&w.zones[*id], &visits[a][b], &mut walkers)))
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    let mut out: Vec<Stretch> = Vec::new();
    for (a, row) in visits.iter().enumerate() {
        let mut cur = Stretch {
            from: row[0].zone.to_owned(),
            to: String::new(),
            via: Vec::new(),
            tiles: 0.0,
            foes: BTreeSet::new(),
        };
        for (b, v) in row.iter().enumerate() {
            for p in pieces.remove(&(a, b)).unwrap() {
                cur.tiles += p.tiles;
                cur.foes.extend(p.foes);
                if cur.via.last() != Some(&v.zone) {
                    cur.via.push(v.zone);
                }
                if let Some(r) = p.rest {
                    cur.to = r.clone();
                    let next = Stretch {
                        from: r,
                        to: String::new(),
                        via: vec![v.zone],
                        tiles: 0.0,
                        foes: BTreeSet::new(),
                    };
                    out.push(std::mem::replace(&mut cur, next));
                }
            }
        }
    }
    // (The shrine beside a waypoint is no stretch of its own.)
    out.retain(|s| s.via.len() > 1 || s.tiles > 30.0);
    out
}

fn table(title: &str, all: &[Stretch]) -> String {
    let mut out = format!(
        "{title}\n| From | To | Through | Tiles | Foes |\n| --- | --- | --- | --- | --- |\n"
    );
    for s in all {
        let elites = s.foes.iter().filter(|f| f.ends_with('*')).count();
        let elites = match elites {
            0 => String::new(),
            n => format!(" ({n} elite)"),
        };
        out += &format!(
            "| {} | {} | {} | {:.0} | {}{elites} |\n",
            s.from,
            s.to,
            s.via.join(", "),
            s.tiles,
            s.foes.len()
        );
    }
    out
}

#[test]
fn no_stretch_without_a_rest_is_too_long() {
    let w = world();
    let main = stretches(&w, &MAIN, false);
    println!("{}", table("Main quests", &main));
    let bad: Vec<_> = main
        .iter()
        .filter(|s| s.tiles > MAX_TILES || s.foes.len() > MAX_FOES)
        .collect();
    assert!(bad.is_empty(), "too far without a rest: {bad:#?}");
}

#[test]
#[ignore = "prints the side zones' table"]
fn side_stretches() {
    println!("{}", table("Side zones", &stretches(&world(), &SIDE, true)));
}

/// A rest is safe where one sits: no regular foe sees that far from anywhere on its rounds.
#[test]
fn rest_points_are_out_of_the_foes_reach() {
    // Older ones that aren't: a shellgrub shares the ledge, a moth hovers near the beacon.
    const CLOSE: [&str; 2] = ["geode_hollow/waypoint0", "hollow_drop/shrine0"];
    let mut bad = Vec::new();
    for z in world().zones.values() {
        for (id, at) in rest_points(z) {
            for (e, home) in z.enemy_spawners() {
                let def = enemy_def(kind_id(&e.kind).unwrap());
                // (A dropper hangs where it is.)
                let rounds = match def.archetype {
                    Archetype::Dropper => 0.0,
                    _ => def.ai.patrol_radius,
                };
                let far = def.aggro + rounds;
                if !e.summon && !def.is_boss() && (home - at).length() <= far {
                    bad.push(format!(
                        "{id}: {} {:.0} px off",
                        e.kind,
                        (home - at).length()
                    ));
                }
            }
        }
    }
    bad.retain(|b| !CLOSE.iter().any(|c| b.starts_with(c)));
    assert!(bad.is_empty(), "{bad:#?}");
}
