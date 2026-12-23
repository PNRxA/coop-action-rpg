//! Where the named mini-bosses live (docs/MINIBOSSES.md, the table in docs/LEVELS.md): one in every
//! zone of the story where one fights, off everybody's way, in a place with the room its fight
//! needs, that one gets to and out of again with what every character starts with.
//!
//! The ways are planned as in `rest_walk.rs`, with the player bot's planner over the real movement
//! controller: from every entrance to every exit, quest objective, NPC, station, resource node,
//! lever, shrine and waypoint of the zone, and from each of those to every exit.
//!
//! `cargo test -p coop-client --lib mini_places -- --nocapture` prints the table; `MINI_ZONE=<id>[,<id>]
//! cargo test -p coop-client --lib dbg_ways -- --ignored --nocapture` draws a zone with the ways
//! (`+`) and how far each cell of floor is from them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::enemy_ai::defs::Pattern;
use super::enemy_ai::{EnemyDef, enemy_def, kind_id};
use super::math::{Rect, V2};
use super::movement::MoveParams;
use super::pilot::nav::{Nav, spot_feet, spot_of};
use super::quests::data::ObjKind as Q;
use super::reach::{BODY_H, BODY_W, Collider, Spot, par_map};
use super::world::WorldDef;
use super::zone::{Cell, ObjKind, TILE, ZoneDef};

/// Nobody's way comes closer to a sleeping mini-boss than this (px, body to body): it is no
/// obstacle, and a blow meant for something else doesn't wake it.
const OFF_THE_WAY: f32 = 80.0;
/// Tiles of level floor its fight needs, and of open height over them.
const FLOOR: i32 = 14;
const HEADROOM: i32 = 5;
/// One that rushes needs more floor, one that hangs or flies more air.
const RUSH_FLOOR: i32 = 18;
const AIR: i32 = 7;
/// One that hangs is struck from the floor with a jump: its feet are this far over it at most (px).
const HANGS: f32 = 72.0;
/// An ordinary foe's place is at least this far off (px).
const ELBOW_ROOM: f32 = 96.0;

/// The two who were here before the others, as the foes of secret rooms made for them: they go for
/// whoever comes in, so nothing there is out of their way.
const HOSTS: [&str; 2] = ["ferrymaster", "assayer"];

fn world() -> WorldDef {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

/// The mini-bosses of a zone: the placed one, and any that is an ordinary spawner.
fn minis(z: &ZoneDef) -> Vec<(&'static EnemyDef, V2)> {
    let def = |k: &str| enemy_def(kind_id(k).unwrap_or_else(|| panic!("{}: no foe {k}", z.id)));
    let placed = z.miniboss.iter().map(|(k, at)| (def(k), *at));
    let spawned = z.enemy_spawners().into_iter();
    placed
        .chain(spawned.map(|(e, at)| (def(&e.kind), at)))
        .filter(|(d, _)| d.is_mini() || HOSTS.contains(&d.key.as_str()))
        .collect()
}

/// Zones of the story where ordinary foes fight: no rest stop, no main boss's arena.
fn is_combat(z: &ZoneDef) -> bool {
    let foes = z.enemy_spawners();
    let def = |k: &str| enemy_def(kind_id(k).unwrap());
    !foes.is_empty() && !foes.iter().any(|(e, _)| def(&e.kind).is_boss())
}

/// The body of someone (or something) `size` big with its feet at `feet`.
fn body(feet: V2, size: [f32; 2]) -> Rect {
    Rect::new(feet.x - size[0] * 0.5, feet.y - size[1], size[0], size[1])
}

fn gap(a: &Rect, b: &Rect) -> f32 {
    let far = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
    let x = far(a.pos.x, a.pos.x + a.size.x, b.pos.x, b.pos.x + b.size.x);
    let y = far(a.pos.y, a.pos.y + a.size.y, b.pos.y, b.pos.y + b.size.y);
    x.hypot(y)
}

/// Every way through a zone, as the places where feet are on it (every few px), with where it leads.
struct Ways {
    feet: Vec<(V2, String)>,
    /// What one gets to from each entrance, by name.
    reach: Vec<(String, BTreeSet<Spot>)>,
    /// What a slower one gets to, from one entrance or another.
    easy: BTreeSet<Spot>,
    /// The planner of a slower walker (`way_out.rs`).
    slow: Nav,
}

impl Ways {
    fn new(z: &ZoneDef) -> Self {
        let mut nav = Nav::thorough(z, MoveParams::default(), &[]);
        let ground = Collider::wet(z).unwrap_or_else(|| Collider::new(z));
        // (An arrival may be in the air.)
        let settle = |p: V2| {
            let y = (0..600).map(|d| p.y + d as f32);
            let mut y = y.filter(|y| ground.on_floor(p.x, *y));
            y.next().map(|y| ground.spot(p.x, y))
        };
        let goals = goals(z);
        let mut starts: Vec<(String, Spot)> = z
            .exits
            .iter()
            .filter_map(|e| Some((format!("exit {}", e.digit), settle(e.arrival)?)))
            .chain([("spawn".to_owned(), spot_of(z.spawn))])
            .collect();
        starts.extend(goals.iter().map(|(n, c)| (n.clone(), *c)));
        let mut slow = Nav::thorough(z, super::way_out::moves(), &[]);
        let mut feet = Vec::new();
        let mut reach = Vec::new();
        let mut easy = BTreeSet::new();
        for (i, (from, start)) in starts.iter().enumerate() {
            let came = nav.ways_from(*start);
            if i <= z.exits.len() {
                let there = came.keys().copied().chain([*start]);
                reach.push((from.clone(), there.collect()));
                easy.extend(slow.ways_from(*start).into_keys());
            }
            let mut walk = |to: Spot, name: &str| {
                let label = format!("{from} to {name}");
                let mut s = to;
                while s != *start {
                    let e = came[&s];
                    let (a, b) = (V2::new(e.x, e.feet), spot_feet(s));
                    let n = ((b - a).length() / 8.0).ceil().max(1.0);
                    feet.extend(
                        (0..=n as i32).map(|i| (a + (b - a) * (i as f32 / n), label.clone())),
                    );
                    s = e.from;
                }
            };
            for e in &z.exits {
                // The spot nearest to its cells.
                let off = |s: &Spot| {
                    let d = e
                        .cells
                        .iter()
                        .map(|c| (c.0 - s.0).pow(2) + (c.1 - s.1).pow(2));
                    d.min().unwrap()
                };
                if let Some(s) = came.keys().copied().min_by_key(off)
                    && off(&s) <= 60
                {
                    walk(s, &format!("exit {}", e.digit));
                }
            }
            if i <= z.exits.len() {
                for (name, c) in &goals {
                    let near = [0, 1, -1].map(|dx| (c.0 + dx, c.1));
                    if let Some(s) = near.into_iter().find(|s| came.contains_key(s)) {
                        walk(s, name);
                    }
                }
            }
        }
        Self {
            feet,
            reach,
            easy,
            slow,
        }
    }

    /// How far a body is from the nearest way, and which that is.
    fn off(&self, b: &Rect) -> (f32, &str) {
        let me = [BODY_W, BODY_H];
        self.feet
            .iter()
            .map(|(p, n)| (gap(b, &body(*p, me)), n.as_str()))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("a zone has ways")
    }
}

/// What people come to a zone for, besides its exits: the cells to stand in.
fn goals(z: &ZoneDef) -> Vec<(String, Spot)> {
    let mut out: Vec<(String, Spot)> = Vec::new();
    for o in &z.objects {
        let wanted = matches!(
            o.kind,
            ObjKind::Shrine
                | ObjKind::Waypoint
                | ObjKind::Lever
                | ObjKind::Merchant
                | ObjKind::Station(_)
                | ObjKind::Node { .. }
                | ObjKind::Craft(_)
                | ObjKind::Npc(_)
                | ObjKind::Sounding
        );
        if wanted {
            let id = o.id.split('/').next_back().unwrap_or(&o.id);
            out.push((id.to_owned(), o.cell));
        }
    }
    for q in super::quests::quests().quests.values() {
        for o in q.steps.iter().flat_map(|s| &s.objectives) {
            if let Q::Reach { zone, x, y, .. } = &o.kind
                && *zone == z.id
            {
                out.push((o.text.clone(), (*x, *y)));
            }
        }
    }
    out
}

/// The level floor round `feet`: its columns, and the least open height over them (both in tiles). For
/// one that hangs, the floor under it.
struct Room {
    x0: i32,
    x1: i32,
    floor: i32,
    height: i32,
}

fn room(z: &ZoneDef, at: Spot, height: i32) -> Option<Room> {
    let open = |x: i32, y: i32| z.cell(x, y) != Cell::Solid;
    let mut y = at.1;
    while y < z.height && z.cell(at.0, y + 1) == Cell::Air {
        y += 1;
    }
    let tall = |x: i32| (0..height).take_while(|d| open(x, y - d)).count() as i32;
    let good = |x: &i32| {
        z.cell(*x, y) == Cell::Air && z.cell(*x, y + 1) != Cell::Air && tall(*x) >= height
    };
    good(&at.0).then(|| Room {
        x0: (0..=at.0).rev().take_while(good).last().unwrap(),
        x1: (at.0..z.width).take_while(good).last().unwrap(),
        floor: y,
        height: (0..).take_while(|d| open(at.0, y - d)).count() as i32,
    })
}

/// How much floor, and how much height over all of it, the fight with `d` needs.
fn needs(d: &EnemyDef) -> (i32, i32) {
    let mut floor = FLOOR;
    let mut height = HEADROOM.max((d.size[1] / TILE).ceil() as i32 + 1);
    let mini = d.ai.mini.iter();
    for m in mini.clone().flat_map(|m| &m.moves) {
        match m.pattern {
            Pattern::Rush => floor = floor.max(RUSH_FLOOR),
            Pattern::Vault => height = height.max(((d.size[1] + m.arc) / TILE).ceil() as i32),
            _ => {}
        }
    }
    if mini.into_iter().any(|m| m.flies) {
        height = height.max(AIR);
    }
    (floor, height)
}

/// What is wrong with a mini-boss's place, the row of docs/LEVELS.md's table.
fn check(z: &ZoneDef) -> (Vec<String>, String) {
    let mut bad = Vec::new();
    let all = minis(z);
    let [(d, home)] = all[..] else {
        return (
            vec![format!("{}: {} mini-bosses", z.id, all.len())],
            String::new(),
        );
    };
    let me = body(home, d.size);
    let mut say = |s: String| bad.push(format!("{}/{}: {s}", z.id, d.key));
    let at = spot_of(home);
    let flies = d.ai.mini.as_ref().is_some_and(|m| m.flies);
    let solid = Collider::new(z);
    if solid.hits_solid([
        me.pos.x,
        me.pos.y,
        me.pos.x + me.size.x,
        me.pos.y + me.size.y - 0.5,
    ]) {
        say("its body is in the rock".into());
    }
    if !flies && !solid.on_floor(home.x, home.y) {
        say("stands on nothing".into());
    }
    let (floor, height) = needs(d);
    let mut wide = 0;
    match room(z, at, height) {
        Some(r) => {
            wide = r.x1 - r.x0 + 1;
            if wide < floor {
                say(format!(
                    "{wide} tiles of floor (columns {}-{}), needs {floor}",
                    r.x0, r.x1
                ));
            }
        }
        None => say(format!("less than {height} tiles of height over a floor")),
    }
    let foes = z.enemy_spawners();
    let others = foes.iter().filter(|(e, _)| e.kind != d.key);
    for (e, p) in others {
        let far = (*p - home).length();
        if far < ELBOW_ROOM {
            say(format!("a {} only {far:.0} px off", e.kind));
        }
    }
    // Whoever falls gets up at the last rest point: far enough for it to give up and be whole again.
    let leash = d.ai.mini.as_ref().map_or(0.0, |m| m.leash);
    for o in z.objects_of(|k| matches!(k, ObjKind::Shrine | ObjKind::Waypoint)) {
        let far = o.feet() - home;
        if far.x.abs() < leash && far.y.abs() < leash {
            say(format!("{} lies within its leash", o.id));
        }
    }
    let mut off = "its own room".to_owned();
    if !HOSTS.contains(&d.key.as_str()) {
        let mut ways = Ways::new(z);
        let under = (at.0, room(z, at, 1).map_or(at.1, |r| r.floor));
        let hangs = (under.1 - at.1) as f32 * TILE;
        if hangs > HANGS {
            say(format!("hangs {hangs:.0} px over the floor, out of reach"));
        }
        for (from, reach) in &ways.reach {
            if !reach.contains(&under) {
                say(format!("no way there from {from}"));
            }
        }
        if !ways.easy.contains(&under) {
            say("only the last pixel of a jump leads there".into());
        }
        let back = ways.slow.ways_from(under);
        let near = |c: &(i32, i32)| {
            back.keys()
                .any(|s| (s.0 - c.0).abs() <= 3 && (s.1 - c.1).abs() <= 6)
        };
        if !z.exits.iter().any(|e| e.cells.iter().any(near)) {
            say("no way back out".into());
        }
        let (px, which) = ways.off(&me);
        if px < OFF_THE_WAY {
            say(format!("{px:.0} px from the way from {which}"));
        }
        off = format!("{px:.0}");
    }
    let row = format!(
        "| {} | {} | ({},{}) | {wide} | {off} |",
        z.name, d.name, at.0, at.1
    );
    (bad, row)
}

/// `MINI_ZONE=<id>[,<id>]`: a zone's grid with the ways through it (`+`), and per level floor how far it
/// is from them.
#[test]
#[ignore]
fn dbg_ways() {
    let w = world();
    let only = std::env::var("MINI_ZONE").ok();
    let zones: Vec<&ZoneDef> = w
        .zones
        .values()
        .filter(|z| {
            only.as_ref()
                .is_none_or(|o| o.split(',').any(|i| i == z.id))
        })
        .filter(|z| is_combat(z))
        .collect();
    for text in par_map(&zones, |z| draw(z)) {
        println!("{text}");
    }
}

fn draw(z: &ZoneDef) -> String {
    let ways = Ways::new(z);
    let mut on: BTreeSet<Spot> = BTreeSet::new();
    for (p, _) in &ways.feet {
        on.insert(spot_of(*p));
    }
    let foes: BTreeMap<Spot, char> = z
        .objects
        .iter()
        .map(|o| (o.cell, if o.ch == '\0' { 'n' } else { o.ch }))
        .collect();
    let mut out = format!("== {} {}x{}\n   ", z.id, z.width, z.height);
    let tens = |x: i32| char::from(b'0' + (x / 10 % 10) as u8);
    out.extend((0..z.width).map(|x| if x % 10 == 0 { tens(x) } else { ' ' }));
    out.push('\n');
    for y in 0..z.height {
        out += &format!("{y:3}");
        for x in 0..z.width {
            out.push(match z.cell(x, y) {
                Cell::Solid if z.hidden(x, y) => '?',
                Cell::Solid => '#',
                Cell::OneWay => '=',
                Cell::Air => match foes.get(&(x, y)) {
                    Some(c) => *c,
                    None if on.contains(&(x, y)) => '+',
                    None => '.',
                },
            });
        }
        out.push('\n');
    }
    let mut seen = BTreeSet::new();
    for y in 0..z.height {
        for x in 0..z.width {
            let Some(r) = room(z, (x, y), HEADROOM) else {
                continue;
            };
            if r.floor != y || !seen.insert((r.x0, y)) || r.x1 - r.x0 < 9 {
                continue;
            }
            let best = (r.x0..=r.x1)
                .map(|x| (ways.off(&body(spot_feet((x, y)), [30.0, 44.0])).0, x))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            out += &format!(
                "   floor row {y} columns {}-{} ({} tiles, {} high at the left): best x={} {:.0} px\n",
                r.x0,
                r.x1,
                r.x1 - r.x0 + 1,
                r.height,
                best.1,
                best.0
            );
        }
    }
    out
}

#[test]
fn every_combat_zone_has_one_mini_boss_in_a_fit_place() {
    let w = world();
    let zones: Vec<&ZoneDef> = w.zones.values().filter(|z| is_combat(z)).collect();
    let mut found = par_map(&zones, |z| (z.id.clone(), check(z)));
    found.sort_by(|a, b| a.0.cmp(&b.0));
    println!("| Zone | Mini-boss | Cell | Level floor (tiles) | From the ways (px) |");
    println!("| --- | --- | --- | --- | --- |");
    for (_, (_, row)) in &found {
        println!("{row}");
    }
    let bad: Vec<_> = found.into_iter().flat_map(|(_, (bad, _))| bad).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    for z in w.zones.values().filter(|z| !is_combat(z)) {
        assert!(minis(z).is_empty(), "{}: a mini-boss, but no foes", z.id);
    }
}
