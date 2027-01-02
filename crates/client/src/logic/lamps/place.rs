//! Where the dead posts stand: found by the charts' finder of places, written down once (`crates/sim/data/lamp_posts.txt`), and
//! held against every level by the tests here. After a level has been rebuilt:
//! `LAMP_POSTS_OUT=crates/sim/data/lamp_posts.txt cargo test -p coop-client --lib lamps::place::find_posts -- --ignored --nocapture`
//! keeps every post that still fits, with its number, and finds a new place for the others.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use coop_sim::lamps::{MOST_POSTS, Post, Reason, posts, posts_in};

use crate::logic::charts::places::{Spot, ground, still_there, takes_part, way_through};
use crate::logic::movement::MoveParams;
use crate::logic::reach::{self, par_map};
use crate::logic::world::WorldDef;
use crate::logic::zone::{Cell, ObjKind, ZoneDef};

fn world() -> WorldDef {
    WorldDef::load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels")).unwrap()
}

fn apart(a: Spot, b: Spot) -> i32 {
    (a.0 - b.0).abs() + 2 * (a.1 - b.1).abs()
}

fn doors(z: &ZoneDef) -> Vec<Spot> {
    use crate::logic::zone::TILE;
    let cell = |p: crate::logic::math::V2| {
        (
            (p.x / TILE).floor() as i32,
            ((p.y - 1.0) / TILE).floor() as i32,
        )
    };
    let arrivals = z.exits.iter().map(|e| cell(e.arrival));
    std::iter::once(cell(z.spawn)).chain(arrivals).collect()
}

/// Where everybody passes who goes from one way out to another.
fn ways(z: &ZoneDef) -> BTreeSet<Spot> {
    let doors = doors(z);
    let mut on = BTreeSet::new();
    for d in &doors {
        let reach = way_through(z, &[*d]);
        for to in doors.iter().filter(|o| *o != d) {
            // (Arrivals hang in the air at times: the next standing place will do.)
            let mut at = reach.keys().copied().min_by_key(|s| apart(*s, *to));
            while let Some(a) = at {
                on.insert(a);
                at = reach.get(&a).map(|r| r.1).filter(|from| *from != a);
            }
        }
    }
    on
}

/// Room for a lamp: two cells to both sides and four up.
fn roomy(z: &ZoneDef, (x, y): Spot) -> bool {
    (x - 1..=x + 1).all(|x| (0..4).all(|d| !z.looks_solid(x, y - d)))
}

fn foes_near(z: &ZoneDef, at: Spot, tiles: i32) -> bool {
    let foe =
        |o: &&crate::logic::zone::ZoneObject| matches!(&o.kind, ObjKind::Enemy(e) if !e.summon);
    (z.objects.iter().filter(foe)).any(|o| apart(o.cell, at) < tiles)
}

/// `z`'s foes are of a kind that comes out of a nest (`zone_sim/dig.rs` lets others stay).
fn has_foes(z: &ZoneDef) -> bool {
    (z.objects.iter()).any(|o| matches!(&o.kind, ObjKind::Enemy(e) if !e.summon))
}

/// What belongs to a post at `at` that went out for `why`. `None`: there is no room for it here.
fn places_for(z: &ZoneDef, ground: &[Spot], at: Spot, why: Reason) -> Option<Vec<Spot>> {
    let way = way_through(z, &[at]);
    let far = |s: &Spot| way.get(s).map(|w| w.0);
    match why {
        Reason::Nested => has_foes(z).then(Vec::new),
        Reason::Crooked => Some(Vec::new()),
        Reason::Shy => (!foes_near(z, at, 9)).then(Vec::new),
        Reason::Dry => {
            // (There, and back with full hands.)
            let back = |s: &Spot| way_through(z, &[*s]).contains_key(&at);
            let fits = ground
                .iter()
                .filter(|s| far(s).is_some_and(|d| (28..=75).contains(&d)));
            let mut all: Vec<Spot> = fits.copied().collect();
            all.sort_by_key(|s| (far(s).unwrap() - 48).abs());
            all.into_iter().take(12).find(back).map(|s| vec![s])
        }
        Reason::Choked => {
            let mut out: Vec<Spot> = Vec::new();
            for want in [9, 18, 28] {
                let free = |s: &&Spot| {
                    far(s).is_some_and(|d| (d - want).abs() <= 4)
                        && apart(**s, at) >= 5
                        && out.iter().all(|o| apart(*o, **s) >= 5)
                };
                // (Rather up or down somewhere than along the same floor.)
                let best = ground.iter().filter(free).max_by_key(|s| {
                    let other = out.iter().chain([&at]).all(|o| o.1 != s.1);
                    (
                        other,
                        std::cmp::Reverse((far(s).unwrap() - want).abs()),
                        **s,
                    )
                })?;
                out.push(*best);
            }
            Some(out)
        }
        Reason::Named => {
            // (Small things: any floor will do that nothing else stands on.)
            let mut out: Vec<Spot> = Vec::new();
            let bare = |s: &Spot| {
                let level = (-1..=1).all(|d| way.contains_key(&(s.0 + d, s.1)));
                let used = |o: &crate::logic::zone::ZoneObject| {
                    !matches!(o.kind, ObjKind::Deco(_)) && apart(o.cell, *s) < 3
                };
                level && !z.objects.iter().any(used)
            };
            while out.len() < 3 {
                let free = |s: &&Spot| {
                    far(s).is_some_and(|d| (3..=18).contains(&d))
                        && apart(**s, at) >= 3
                        && out.iter().all(|o| apart(*o, **s) >= 4)
                        && bare(s)
                };
                out.push(*way.keys().filter(free).min_by_key(|s| (far(s), **s))?);
            }
            Some(out)
        }
    }
}

/// How many steps a post is off the way at least (less where a zone is all way).
const OFF: [i32; 4] = [12, 9, 6, 4];
/// Between two posts of a zone; where that leaves it with one, a little less.
const BETWEEN: [i32; 2] = [26, 16];
/// So many parts of a zone with ground to dig in are left to the charts.
const LEFT: usize = 2;

fn find(z: &ZoneDef, first: usize) -> Vec<Post> {
    let old = posts_in(&z.id);
    let reach = reach::explore(z, &reach_doors(z), MoveParams::default());
    let open = way_through(z, &doors(z));
    let sound = |s: &Spot| roomy(z, *s) && reach.spots.contains(s) && open.contains_key(s);
    let ground: Vec<Spot> = (ground(z).into_iter())
        .filter(|s| reach.spots.contains(s) && open.contains_key(s))
        .collect();
    let ways = ways(z);
    let off = |s: &Spot| ways.iter().map(|w| apart(*w, *s)).min().unwrap_or(99);
    let blocks: BTreeSet<Spot> = ground.iter().map(|s| (s.0 / 8, s.1 / 6)).collect();
    let most = match blocks.len() {
        0..=LEFT => 0,
        3 => 1,
        4..=9 => 2,
        10..=15 => 3,
        _ => MOST_POSTS,
    };
    let mut out: Vec<Post> = Vec::new();
    for p in old.iter().filter(|p| sound(&p.cell)) {
        out.push(p.clone());
    }
    let tries = BETWEEN
        .iter()
        .flat_map(|b| OFF.iter().map(move |o| (*b, *o)));
    for (between, least) in tries {
        let most = if between == BETWEEN[0] {
            most
        } else {
            most.min(2)
        };
        while out.len() < most {
            let free = |s: &&Spot| {
                sound(s) && off(s) >= least && out.iter().all(|p| apart(p.cell, **s) >= between)
            };
            // (As far from the others as it gets; else as far off the way.)
            let gap = |s: &Spot| {
                out.iter()
                    .map(|p| apart(p.cell, *s))
                    .min()
                    .unwrap_or(40)
                    .min(60)
            };
            let Some(at) =
                (ground.iter().filter(free)).max_by_key(|s| (gap(s) + 2 * off(s).min(20), **s))
            else {
                break;
            };
            let id = (1..).find(|i| out.iter().all(|p| p.id != *i)).unwrap();
            // Another reason each, and not the one the zone before ended with.
            let turn = (0..6).map(|i| Reason::ALL[(first + out.len() * 5 + i) % 6]);
            let mut why = turn.filter(|w| out.iter().all(|p| p.why != *w));
            let found = why.find_map(|w| Some((w, places_for(z, &ground, *at, w)?)));
            let Some((why, places)) = found else {
                break;
            };
            out.push(Post {
                id,
                cell: *at,
                why,
                places,
            });
        }
    }
    out.sort_by_key(|p| p.id);
    out
}

fn reach_doors(z: &ZoneDef) -> Vec<crate::logic::math::V2> {
    let arrivals = z.exits.iter().map(|e| e.arrival);
    std::iter::once(z.spawn).chain(arrivals).collect()
}

#[test]
#[ignore = "writes the list of posts"]
fn find_posts() {
    let w = world();
    let mut zones: Vec<&ZoneDef> = w.zones.values().filter(|z| takes_part(z)).collect();
    zones.sort_by_key(|z| (coop_sim::balance::zone_level(&z.id), z.id.clone()));
    let all: Vec<(usize, &ZoneDef)> = zones.into_iter().enumerate().collect();
    let found = par_map(&all, |(i, z)| (z.id.clone(), find(z, i + 2)));
    let mut text = String::from(
        "# Where the dead lamp posts stand (docs/OWN_LAMPS.md): zone, number, cell, why it went out, and the cells that belong to that\n\
         # (the can of oil; the knots of the vine, outwards; what lies about). Written by `lamps::place::find_posts`.\n",
    );
    let mut why: BTreeMap<Reason, usize> = BTreeMap::new();
    for (zone, posts) in &found {
        for p in posts {
            *why.entry(p.why).or_default() += 1;
            let (x, y) = p.cell;
            write!(text, "{zone} {} {x} {y} {}", p.id, p.why.id()).unwrap();
            for (x, y) in &p.places {
                write!(text, " {x},{y}").unwrap();
            }
            text.push('\n');
        }
    }
    println!("{text}");
    let n: usize = found.iter().map(|f| f.1.len()).sum();
    println!("{n} posts in {} zones, {why:?}", found.len());
    if let Ok(to) = std::env::var("LAMP_POSTS_OUT") {
        let to = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(to);
        std::fs::write(to, text).unwrap();
    }
}

/// The list holds what docs/OWN_LAMPS.md says, in the levels as they are now and by the movement one starts with.
#[test]
fn every_post_stands_where_anybody_gets_to_off_the_way_and_clear_of_everything() {
    let w = world();
    let zones: Vec<(&String, &Vec<Post>)> = posts().iter().collect();
    let bad = par_map(&zones, |(id, posts)| {
        let z = &w.zones[*id];
        let mut bad = Vec::new();
        let mut say = |p: &Post, what: &str| bad.push(format!("{id} {}: {what}", p.id));
        let reach = reach::explore(z, &reach_doors(z), MoveParams::default());
        // (With every gate shut.)
        let open = way_through(z, &doors(z));
        let ways = ways(z);
        let charts = ground(z);
        for p in *posts {
            let gate = |o: &crate::logic::zone::ZoneObject| matches!(o.kind, ObjKind::Gate(_));
            if !takes_part(z) {
                say(p, "in a zone that takes no part");
            }
            if !still_there(z, p.cell) || !roomy(z, p.cell) {
                say(p, "something stands there");
            }
            if z.objects
                .iter()
                .filter(|o| gate(o))
                .any(|o| apart(o.cell, p.cell) < 4)
            {
                say(p, "before a gate");
            }
            if ways.iter().any(|w| apart(*w, p.cell) < OFF[OFF.len() - 1]) {
                say(p, "on the way");
            }
            if charts.iter().any(|c| apart(*c, p.cell) < 3) {
                say(p, "a chart may lead there");
            }
            for at in [&p.cell].into_iter().chain(&p.places) {
                if !open.contains_key(at) || !reach.spots.contains(at) {
                    say(p, &format!("nobody gets to {at:?}"));
                }
            }
            // (One Up is for one thing.)
            let others = posts.iter().filter(|o| o.id != p.id);
            if (others.map(|o| o.cell)).any(|o| p.places.iter().any(|at| apart(*at, o) < 4)) {
                say(p, "what belongs to it lies at another post");
            }
            // (Nor does anything lie in the air where a lift comes by.)
            if p.places
                .iter()
                .any(|(x, y)| !z.looks_solid(*x, y + 1) && z.cell(*x, y + 1) == Cell::Air)
            {
                say(p, "what belongs to it lies in the air");
            }
            let near = way_through(z, &[p.cell]);
            if let (Reason::Dry, Some(can)) = (p.why, p.places.first())
                && !way_through(z, &[*can]).contains_key(&p.cell)
            {
                say(p, "no way back with the can");
            }
            if p.places.iter().any(|at| !near.contains_key(at)) {
                say(p, "no way to what belongs to it");
            }
            if (posts.iter())
                .any(|o| o.id != p.id && (o.why == p.why || apart(o.cell, p.cell) < 12))
            {
                say(p, "too like another, or too near");
            }
        }
        bad
    });
    let bad: Vec<String> = bad.into_iter().flatten().collect();
    assert!(bad.is_empty(), "{bad:#?}");
    let all = || posts().values().flatten();
    assert!(
        (80..=130).contains(&all().count()),
        "{} posts",
        all().count()
    );
    for why in Reason::ALL {
        assert!(all().filter(|p| p.why == why).count() >= 8, "{why:?}");
    }
    // The first one is next to town, and the shortest there is.
    assert!(
        posts()["mossgate_walk"]
            .iter()
            .any(|p| p.why == Reason::Crooked)
    );
}
