use std::collections::BTreeSet;
use std::path::Path;

use super::places::{self, *};
use super::sketch::{Art, Images, Look, Pixels};
use super::*;
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::movement::MoveParams;
use crate::logic::reach::{self, par_map};
use crate::logic::world::WorldDef;
use crate::logic::zone::ZoneDef;

pub(super) fn world() -> WorldDef {
    WorldDef::load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels")).unwrap()
}

fn doors(z: &ZoneDef) -> Vec<V2> {
    std::iter::once(z.spawn)
        .chain(z.exits.iter().map(|e| e.arrival))
        .collect()
}

/// `cargo test -p coop-client --lib charts::tests::dbg_places -- --ignored --nocapture`
#[test]
#[ignore = "prints a table"]
fn dbg_places() {
    let w = world();
    let t = std::time::Instant::now();
    let atlas = Atlas::new(&w);
    println!("atlas {:?}", t.elapsed());
    let zones: Vec<&ZoneDef> = w.zones.values().collect();
    let rows = par_map(&zones, |z| {
        let t = std::time::Instant::now();
        let g = ground(z);
        let took = t.elapsed();
        let r = reach::explore(z, &doors(z), MoveParams::default());
        let bad: Vec<Spot> = g.iter().copied().filter(|s| !r.spots.contains(s)).collect();
        let t = std::time::Instant::now();
        let mut d: Vec<(f32, Spot, Option<(String, Spot)>)> = Vec::new();
        let blocks: BTreeSet<Spot> = g.iter().map(|a| (a.0 / 8, a.1 / 6)).collect();
        let mut good = BTreeSet::new();
        for at in g.iter().step_by(2) {
            let tries = (0..6).map(|i| frame(z, *at, at.0 as u32 * 7 + 3 + i * 99, Grade::Plain));
            let all = tries.map(|f| atlas.distinct(z, f, (0, VIEW_W)));
            let (v, like) = all.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            if v >= DISTINCT {
                good.insert((at.0 / 8, at.1 / 6));
            }
            d.push((v, *at, like));
        }
        let each = t.elapsed() / d.len().max(1) as u32;
        d.sort_by(|a, b| a.0.total_cmp(&b.0));
        format!(
            "{:18} part {:5} ground {:4} in {:3} blocks, {:3} of them tell, {took:?}, unreachable {bad:?}; distinct each {each:?} min {:?} p10 {:?} median {:?}",
            z.id,
            places::takes_part(z),
            g.len(),
            blocks.len(),
            good.len(),
            d.first(),
            d.get(d.len() / 10).map(|x| x.0),
            d.get(d.len() / 2).map(|x| x.0),
        )
    });
    rows.iter().for_each(|r| println!("{r}"));
}

fn png(path: &Path) -> Option<Pixels> {
    let mut d = png::Decoder::new(std::fs::File::open(path).ok()?);
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut buf).ok()?;
    let rgba = match i.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .chunks(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        _ => return None,
    };
    Some(Pixels {
        w: i.width as i32,
        h: i.height as i32,
        rgba,
    })
}

fn game(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../godot")
        .join(path.trim_start_matches("res://"))
}

fn sketch_of(z: &ZoneDef, frame: Spot, look: &Look) -> Pixels {
    let read = |p: &str| std::fs::read_to_string(game(p)).unwrap();
    let props = crate::logic::sheet::parse_manifest(&read("assets/props/props.json"))
        .unwrap()
        .0;
    let tiles = format!("assets/tiles/{}_tiles.json", z.biome.id());
    let tiles = crate::logic::autotile::TileCatalog::from_json(&read(&tiles)).unwrap();
    let images = std::cell::RefCell::new(Images::default());
    let image = |p: &str| images.borrow_mut().get(p, |p| png(&game(p)));
    let art = Art {
        props: &props,
        tiles: Some(&tiles),
        image: &image,
    };
    sketch::draw(z, frame, look, &art)
}

fn write(path: &Path, p: &Pixels) {
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
}

/// `CHARTS_OUT=<dir> cargo test -p coop-client --lib charts::tests::dbg_sketches -- --ignored --nocapture`
#[test]
#[ignore = "writes pictures"]
fn dbg_sketches() {
    let out = std::env::var("CHARTS_OUT").expect("CHARTS_OUT=<dir>");
    let w = world();
    let atlas = Atlas::new(&w);
    let mut rng = Rng::new(5);
    for grade in Grade::ALL {
        for i in 0..8 {
            let c = make(&w, &atlas, |_| true, 50, grade, "", &mut rng).unwrap();
            let z = &w.zones[&c.zone];
            let p = sketch_of(z, c.frame(z), &c.look(z));
            write(
                &Path::new(&out).join(format!("{}{i}.png", grade.index())),
                &p,
            );
            println!("{}{i} {} {:?}", grade.index(), c.zone, c.spot());
            for l in clue::lines(z, &c, "the ruins") {
                println!("     {l}");
            }
        }
    }
}

/// Some charts of every grade for every level, each with its zone.
fn many(f: impl Fn(&ZoneDef, &Chart) + Sync) {
    let w = world();
    let atlas = Atlas::new(&w);
    let seeds: Vec<u32> = (1..=8).collect();
    par_map(&seeds, |n| {
        let mut rng = Rng::new(n * 7919);
        for grade in Grade::ALL {
            for level in (4..=66).step_by(4) {
                let c = make(&w, &atlas, |_| true, level, grade, "", &mut rng)
                    .unwrap_or_else(|| panic!("no {grade:?} for level {level}"));
                f(&w.zones[&c.zone], &c);
            }
        }
    });
}

#[test]
fn a_chart_leads_to_a_place_its_words_and_picture_agree_on() {
    many(|z, c| {
        let what = format!("{c:?}");
        assert!(c.sane() && c.leads_somewhere(z), "{what}");
        assert_eq!(c.digs(&c.zone, c.feet()), Ground::Here);
        let (frame, look, at) = (c.frame(z), c.look(z), c.spot());
        let seen = |s: Spot| (look.left.0..look.left.1).contains(&(s.0 - frame.0));
        assert_eq!(seen(at), c.grade != Grade::Torn, "{what}");
        assert!((1..VIEW_H).contains(&(at.1 - frame.1)), "{what}");
        match c.grade {
            Grade::Plain => assert_eq!(look.cross, Some(at)),
            Grade::Crooked => {
                let x = look.cross.unwrap();
                assert!(seen(x) && (x.0 - at.0).abs() >= 4, "{what}");
                // (Whoever believes it digs beside it.)
                assert_ne!(
                    c.digs(&c.zone, crate::logic::zone::cell_feet(x.0, x.1)),
                    Ground::Here
                );
            }
            _ => assert_eq!(look.cross, None),
        }
        if c.grade == Grade::Riddled {
            let all = clue::leads_to(z, c);
            let near = |s: &Spot| s.1 == at.1 && (s.0 - at.0).abs() <= 1;
            assert!(!all.is_empty() && all.iter().all(near), "{what}: {all:?}");
        }
        let lines = clue::lines(z, c, "the Mossy Ruins");
        assert!(lines.iter().all(|l| l.len() <= 110), "{lines:?}");
        assert!((2..=8).contains(&lines.len()), "{lines:?}");
        // What can't be found without help isn't a clue: no number of a tile, no id.
        assert!(lines.iter().all(|l| !l.contains('_')), "{lines:?}");
    });
}

/// Held against the real movement controller, every place of every zone.
#[test]
fn every_place_can_be_reached_with_starting_movement() {
    let w = world();
    let zones: Vec<&ZoneDef> = w.zones.values().filter(|z| takes_part(z)).collect();
    let bad = par_map(&zones, |z| {
        let g = ground(z);
        let r = reach::explore(z, &doors(z), MoveParams::default());
        let missed: Vec<Spot> = g.iter().copied().filter(|s| !r.spots.contains(s)).collect();
        (z.id.clone(), g.len(), missed)
    });
    for (id, _, missed) in &bad {
        assert!(missed.is_empty(), "{id}: nobody gets to {missed:?}");
    }
    // Almost every zone has some. (The Ivy Cistern is a rest stop under water.)
    let none: Vec<&str> = bad
        .iter()
        .filter(|b| b.1 == 0)
        .map(|b| b.0.as_str())
        .collect();
    assert!(none.len() <= 2, "no place in {none:?}");
    assert!(bad.iter().map(|b| b.1).sum::<usize>() > 600);
}

/// No picture is like another: measured over every view of every zone (docs/CHARTS.md#telling-places-apart).
#[test]
fn every_picture_can_be_told_from_every_other_view_of_the_world() {
    let w = world();
    let atlas = Atlas::new(&w);
    many(|z, c| {
        let (d, like) = atlas.distinct(z, c.frame(z), c.look(z).left);
        assert!(d >= DISTINCT, "{c:?} is like {like:?}: {d}");
    });
    // And the measure measures: on the long bare floors of the galleries there are views that don't tell.
    let z = &w.zones["slag_galleries"];
    let like = |at: &Spot| {
        let f = frame(z, *at, 1, Grade::Plain);
        atlas.distinct(z, f, (0, VIEW_W)).0 < DISTINCT
    };
    assert!(ground(z).iter().any(like));
}

#[test]
fn no_chart_leads_to_town_to_a_boss_or_beside_a_spawner() {
    let w = world();
    for id in [
        "hub",
        "shardcrown_arena",
        "wraith_arena",
        "sough_arena",
        "false_harbour",
        "great_balance",
    ] {
        assert!(
            !takes_part(&w.zones[id]) && ground(&w.zones[id]).is_empty(),
            "{id}"
        );
    }
    many(|z, c| {
        for (_, p) in z.enemy_spawners() {
            let d = p - c.feet();
            assert!(d.x.abs() >= 40.0 || d.y.abs() >= 40.0, "{c:?}");
        }
    });
}

#[test]
fn a_hunt_goes_on_elsewhere_and_ends() {
    let w = world();
    let atlas = Atlas::new(&w);
    let mut rng = Rng::new(3);
    let mut longest = 0;
    for _ in 0..40 {
        let mut c = make(&w, &atlas, |_| true, 30, Grade::Riddled, "", &mut rng).unwrap();
        while let Some(n) = next_leg(&w, &atlas, |_| true, 30, &c, &mut rng) {
            assert!(n.zone != c.zone && n.id != c.id && n.leg == c.leg + 1 && n.of == c.of);
            c = n;
        }
        assert!(c.last());
        longest = longest.max(c.of);
    }
    assert_eq!(longest, 3);
}

#[test]
fn charts_lead_only_where_their_owner_has_been_and_can_stand() {
    let w = world();
    let atlas = Atlas::new(&w);
    let mut rng = Rng::new(11);
    let known = |z: &str| ["hub", "mossgate_walk", "sunken_belfry", "great_balance"].contains(&z);
    for _ in 0..30 {
        let c = make(&w, &atlas, known, 9, Grade::Plain, "", &mut rng).unwrap();
        assert!(["mossgate_walk", "sunken_belfry"].contains(&c.zone.as_str()));
        let other = make(&w, &atlas, known, 9, Grade::Plain, &c.zone, &mut rng).unwrap();
        assert_ne!(other.zone, c.zone);
    }
    // Too deep for them yet: nothing rather than that.
    let deep = |z: &str| z == "bell_deeps";
    assert!(make(&w, &atlas, deep, 9, Grade::Plain, "", &mut rng).is_none());
    assert!(make(&w, &atlas, |_| false, 50, Grade::Plain, "", &mut rng).is_none());
}

#[test]
fn what_others_send_is_looked_at() {
    let c = Chart {
        id: 1,
        grade: Grade::Torn,
        zone: "mossgate_walk".into(),
        x: 42,
        y: 20,
        seed: 9,
        leg: 1,
        of: 1,
    };
    assert!(c.sane());
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.len() < 120, "{json}");
    assert_eq!(serde_json::from_str::<Chart>(&json).unwrap(), c);
    for bad in [
        Chart { x: -1, ..c.clone() },
        Chart {
            y: i32::MAX,
            ..c.clone()
        },
        Chart {
            zone: "../hub".into(),
            ..c.clone()
        },
        Chart {
            zone: String::new(),
            ..c.clone()
        },
        Chart {
            leg: 3,
            ..c.clone()
        },
        Chart {
            of: 200,
            leg: 200,
            ..c
        },
    ] {
        assert!(!bad.sane(), "{bad:?}");
    }
}

#[test]
#[ignore = "prints a table"]
fn dbg_walks() {
    let w = world();
    let zones: Vec<&ZoneDef> = w.zones.values().filter(|z| takes_part(z)).collect();
    let rows = par_map(&zones, |z| {
        let walk = places::Walk::new(z).everywhere();
        let r = reach::explore(z, &doors(z), MoveParams::default());
        let fits: BTreeSet<Spot> = r
            .spots
            .iter()
            .copied()
            .filter(|s| places::fit(z, *s))
            .collect();
        let missed: Vec<&Spot> = fits
            .iter()
            .filter(|s| !walk.contains(s))
            .step_by(9)
            .collect();
        format!(
            "{:18} walked {:4} real {:4}; fit {:4} of them walked {:4}; missed e.g. {missed:?}",
            z.id,
            walk.len(),
            r.spots.len(),
            fits.len(),
            fits.iter().filter(|s| walk.contains(s)).count(),
        )
    });
    rows.iter().for_each(|r| println!("{r}"));
}
