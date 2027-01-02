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
#[allow(clippy::type_complexity)]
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

/// Read aloud: nothing that is torn off or rubbed out, and no more than one can listen to.
#[test]
fn the_picture_in_words_says_what_is_to_be_seen() {
    let crosses = std::sync::atomic::AtomicUsize::new(0);
    many(|z, c| {
        let said = clue::picture(z, c);
        assert!(said.len() <= 900 && !said.contains('_'), "{said}");
        let cross = said.contains("The cross is");
        assert_eq!(cross, matches!(c.grade, Grade::Plain | Grade::Crooked));
        assert!(c.grade == Grade::Torn || !said.contains("The tear is"));
        if cross {
            crosses.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    });
    assert!(crosses.into_inner() > 50);
}

#[test]
#[ignore = "prints"]
fn dbg_words() {
    many(|z, c| {
        println!(
            "{:?} {} {:?}: {}",
            c.grade,
            c.zone,
            c.spot(),
            clue::picture(z, c)
        )
    });
}

/// What stands on a faded chart fits one place of its picture, not two.
#[test]
fn the_words_of_a_faded_chart_lead_to_one_place() {
    let twice = std::sync::Mutex::new(Vec::new());
    many(|z, c| {
        if c.grade == Grade::Faded && !clue::one_place(z, c) {
            twice.lock().unwrap().push((c.zone.clone(), c.spot()));
        }
    });
    let twice = twice.into_inner().unwrap();
    assert!(twice.is_empty(), "{} of them: {twice:?}", twice.len());
}

/// A chart that leads nowhere (another version's, or nobody's at all) can be looked at all the same.
#[test]
fn whatever_passes_for_a_chart_can_be_drawn() {
    let w = world();
    let zones: Vec<&ZoneDef> = w.zones.values().collect();
    par_map(&zones, |z| {
        let image = |_: &str| None;
        let props = Default::default();
        let art = Art {
            props: &props,
            tiles: None,
            image: &image,
        };
        for (i, grade) in Grade::ALL.iter().cycle().take(20).enumerate() {
            for (x, y) in [
                (0, 0),
                (z.width - 1, z.height - 1),
                (4095, 4095),
                (4095, 0),
                (0, 4095),
                (z.width / 2, 3),
            ] {
                let c = Chart {
                    x,
                    y,
                    zone: z.id.clone(),
                    grade: *grade,
                    seed: i as u32 * 77,
                    ..chart(*grade, &z.id, 1, 1)
                };
                sketch::draw(z, c.frame(z), &c.look(z), &art);
                clue::lines(z, &c, "");
                c.guards(z);
            }
        }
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
    // Every zone that takes part has some. (The Ivy Cistern has one, over the ride on the stone.)
    for (id, n, _) in &bad {
        assert!(*n > 0, "no place in {id}");
    }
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

// ---- Rewards, the bag and friends ----------------------------------------------------------------

fn chart(grade: Grade, zone: &str, leg: u8, of: u8) -> Chart {
    Chart {
        id: 77,
        grade,
        zone: zone.into(),
        x: 42,
        y: 20,
        seed: 9,
        leg,
        of,
    }
}

/// A place takes about as long as a bounty, a hard one longer. So it pays about as much in coins, and never
/// more by going somewhere too easy or too hard.
#[test]
fn a_place_pays_no_more_than_a_bounty_and_a_little() {
    let b = crate::logic::balance::balance();
    for level in 1..=50u16 {
        let bounty = b.bounty_reward(level + 4).0;
        for grade in Grade::ALL {
            for zone in ["mossgate_walk", "bell_deeps", "long_plumb"] {
                let last = loot::coins(&chart(grade, zone, 1, 1), level);
                let way = loot::coins(&chart(grade, zone, 1, 3), level);
                assert!(
                    last <= bounty * 11 / 10 && way * 2 <= last,
                    "{grade:?} {level}"
                );
            }
        }
        assert!(
            loot::coins(&chart(Grade::Plain, "mossgate_walk", 1, 1), level) < b.bounty_reward(8).0
        );
    }
}

/// With what the materials sell for it is more than the coins alone, and still no more than a little: for each place of a
/// hunt on average no more than two bounties and a bit have in coins.
#[test]
fn what_a_place_gives_is_worth_two_bounties_at_most() {
    let w = world();
    let atlas = Atlas::new(&w);
    let b = crate::logic::balance::balance();
    let levels: Vec<u16> = vec![4, 10, 24, 40, 50];
    par_map(&levels, |level| {
        let level = *level;
        let mut rng = Rng::new(u32::from(level) * 31);
        let bounty = f64::from(b.bounty_reward(level).0);
        for grade in Grade::ALL {
            let (mut worth, mut places) = (0u32, 0u32);
            for _ in 0..120 {
                let mut next = make(&w, &atlas, |_| true, level, grade, "", &mut rng);
                while let Some(c) = next {
                    places += 1;
                    let materials = loot::materials_of(&w.zones[&c.zone]);
                    for d in loot::share(&c, level, &materials, &mut rng) {
                        worth += match d {
                            crate::logic::loot::Drop::Coins(n) => n,
                            crate::logic::loot::Drop::Item(i) => {
                                b.sell_price(&i) * u32::from(i.count)
                            }
                        };
                    }
                    next = next_leg(&w, &atlas, |_| true, level, &c, &mut rng);
                }
            }
            let each = f64::from(worth) / f64::from(places) / bounty;
            assert!(
                (0.5..2.3).contains(&each),
                "{grade:?} at {level}: {each:.2}"
            );
        }
    });
}

/// Kills don't farm them: a chart's worth of scraps takes hundreds, and what it is worth is less than what
/// those foes carry.
#[test]
fn scraps_are_no_farm() {
    let kills = f64::from(SCRAPS) * 1000.0 / f64::from(loot::scrap_per_mille(loot::Source::Kill));
    assert!(kills >= 300.0);
    // Neither piecing one together nor selling makes coins.
    let b = crate::logic::balance::balance();
    let whole = b.sell_price(&chart(Grade::Riddled, "mossgate_walk", 1, 1).item());
    assert!(whole <= u32::from(SCRAPS) * b.sell_price(&Item::new(SCRAP, 1)).max(2) * 2);
    assert!(value(CHART) <= u32::from(SCRAPS) * value(SCRAP));
}

/// Everybody's share is a whole one, whoever's chart it is and however many come: nothing in it asks.
#[test]
fn every_gift_comes_once_and_the_notes_in_order() {
    let (mut book, mut rng) = (ChartBook::default(), Rng::new(4));
    let mut got = Vec::new();
    let mut read = Vec::new();
    for _ in 0..60 {
        let f = gifts::find(
            &mut book,
            &chart(Grade::Torn, "mossgate_walk", 1, 1),
            &mut rng,
        );
        got.extend(f.gift);
        read.extend(f.letter);
    }
    got.sort_unstable();
    assert_eq!(got, (0..gifts::GIFTS.len()).collect::<Vec<_>>());
    assert_eq!(read, (0..gifts::LETTERS.len()).collect::<Vec<_>>());
    let mut fresh = ChartBook::default();
    let f = gifts::find(
        &mut fresh,
        &chart(Grade::Riddled, "mossgate_walk", 1, 3),
        &mut rng,
    );
    assert_eq!(f, gifts::Found::default(), "nothing on the way");
}

/// Each gift is in exactly one catalogue, and comes to whoever had it in a cache.
#[test]
fn every_gift_is_something() {
    use crate::logic::{cosmetic_catalog as cos, lodging::catalog as rooms, music};
    let mut c = crate::logic::character::Character::new("Ada");
    let a = crate::logic::account::Account::default();
    for (id, _) in gifts::GIFTS {
        let look = (cos::catalog().items.iter()).filter(|i| i.source.gift.as_deref() == Some(id));
        let look = look.filter(|i| i.source.kind == cos::SourceKind::Chart);
        let looks: Vec<_> = look.map(|i| i.source.clone()).collect();
        let room = rooms::catalog().get(id).is_some();
        let tune = music::tunes::by_id(id).is_some();
        let n = looks.len() + usize::from(room) + usize::from(tune);
        assert_eq!(n, 1, "{id}");
        assert!(looks.iter().all(|s| !cos::source_met(&a, &c, s)), "{id}");
        c.charts.had.insert(id.to_owned());
        assert!(looks.iter().all(|s| cos::source_met(&a, &c, s)), "{id}");
    }
    let got = crate::logic::lodging::claim_earned(&a, &mut c, &Default::default());
    assert_eq!(
        got.iter()
            .filter(|k| gifts::GIFTS.iter().any(|g| g.0 == *k))
            .count(),
        3
    );
    assert!(
        music::catalog::claim_earned(&mut c)
            .iter()
            .any(|t| t.contains("Half a Pace"))
    );
}

#[test]
fn nobody_is_paid_twice_for_a_chart() {
    let mut b = ChartBook::default();
    assert!(b.pay(5) && !b.pay(5) && b.was_paid(5));
    for n in 100..1000 {
        assert!(b.pay(n));
    }
    assert!(b.paid.len() <= 200 && b.was_paid(999) && b.shares == 901);
}

/// Whoever has put the first one in the stash can ask Tamsin for another, and another.
#[test]
fn tamsins_first_chart_pays_once_however_often_she_gives_it() {
    let mut book = ChartBook::default();
    let given: Vec<Chart> = (1..=5)
        .map(|id| Chart {
            id,
            ..chart(Grade::Plain, "mossgate_walk", 1, 1)
        })
        .map(|c| book.from_tamsin(c))
        .collect();
    assert_eq!(given.iter().filter(|c| book.pay(c.id)).count(), 1);
}

#[test]
fn a_chart_travels_as_an_item_and_nothing_else_passes_for_one() {
    use crate::logic::{custody::pack, plausible};
    let it = chart(Grade::Crooked, "mossgate_walk", 2, 3).item();
    assert_eq!(it.display_name(), "Crooked Halfpace Chart (2/3)");
    let json = pack(&it).unwrap();
    assert_eq!(plausible::read(&json), Some(it.clone()));
    assert_eq!(shown(&[json]).as_ref(), it.chart.as_deref());
    // A chart without a picture, a sword with one, a picture of nowhere.
    assert!(!plausible::item(&Item::new(CHART, 1)));
    let sword = Item {
        chart: it.chart.clone(),
        ..Item::new(101, 1)
    };
    assert!(!plausible::item(&sword));
    let mut wrong = it.clone();
    wrong.chart.as_mut().unwrap().zone = "../../etc".into();
    assert!(!plausible::item(&wrong));
    assert!(plausible::item(&Item::new(SCRAP, 4)));
    assert!(shown(&[]).is_none() && shown(&["{}".into()]).is_none());
    // Two charts never lie on one pile; scraps do.
    let other = Item {
        chart: Some(Box::new(Chart {
            id: 78,
            ..*it.chart.clone().unwrap()
        })),
        ..it.clone()
    };
    assert!(!it.stacks_with(&other) && !it.stacks_with(&it));
    assert!(Item::new(SCRAP, 1).stacks_with(&Item::new(SCRAP, 2)));
}

/// Saves from before charts load, and those with them come back as they were.
#[test]
fn saves_keep_charts() {
    let mut c = crate::logic::character::Character::new("Ada");
    let old = serde_json::to_string(&c).unwrap();
    assert!(
        !old.contains("charts"),
        "nothing of it in a save without any"
    );
    let item = chart(Grade::Torn, "mossgate_walk", 1, 2).item();
    c.bag.add(item.clone()).unwrap();
    c.charts.pay(3);
    c.charts.had.insert("half_a_pace".into());
    let back: crate::logic::character::Character =
        serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(back.charts, c.charts);
    assert_eq!(
        in_bag(&back.bag)
            .map(|(_, c)| c.clone())
            .collect::<Vec<_>>(),
        [*item.chart.unwrap()]
    );
}

#[test]
fn a_picture_is_the_same_every_time_and_torn_where_it_says() {
    let w = world();
    let atlas = Atlas::new(&w);
    let mut rng = Rng::new(21);
    for grade in Grade::ALL {
        let c = make(&w, &atlas, |_| true, 20, grade, "", &mut rng).unwrap();
        let z = &w.zones[&c.zone];
        let look = c.look(z);
        let p = sketch_of(z, c.frame(z), &look);
        assert_eq!(p, sketch_of(z, c.frame(z), &look));
        let clear = |x: i32| p.rgba[((p.h / 2 * p.w + x) * 4 + 3) as usize] == 0;
        for col in 0..VIEW_W {
            let x = col * sketch::S + sketch::S / 2;
            if !(look.left.0..look.left.1).contains(&col) {
                assert!(clear(x), "{grade:?} column {col}");
            } else if (look.left.0 + 2..look.left.1 - 2).contains(&col) {
                assert!(!clear(x), "{grade:?} column {col}");
            }
        }
        // Ink and paper: neither a blot nor an empty sheet.
        let dark = p.rgba.chunks(4).filter(|c| c[3] > 0 && c[0] < 110).count();
        let all = p.rgba.chunks(4).filter(|c| c[3] > 0).count();
        assert!(
            (0.01..0.45).contains(&(dark as f32 / all as f32)),
            "{grade:?}"
        );
    }
}

/// A region that came later takes part just by being there. Its dust is a way, never a place.
#[test]
fn charts_lead_into_the_eaves_but_never_onto_dust_or_to_its_boss() {
    use crate::logic::zone::{Biome, ObjKind};
    let w = world();
    let mut with_places = 0;
    for z in w.zones.values().filter(|z| z.biome == Biome::Eaves) {
        let g = ground(z);
        with_places += usize::from(!g.is_empty());
        assert!(z.id != "last_shutter" || g.is_empty(), "behind the boss");
        let dust = |s: &Spot| {
            let under = (s.0, s.1 + 1);
            (z.objects.iter()).any(|o| o.kind == ObjKind::Dust && o.cell == under)
        };
        assert!(!g.iter().any(dust), "{}: a place on dust", z.id);
    }
    assert!(with_places >= 5, "only {with_places} zones of the Eaves");
    let there = |level| {
        let all = zones_for(&w, |_| true, level);
        all.iter().any(|(z, _)| z.biome == Biome::Eaves)
    };
    assert!(there(coop_sim::balance::zone_level("long_rope")));
    assert!(!there(50));
}

/// Saves and outfit codes carry these numbers: what came before the charts keeps its own, and so do they.
#[test]
fn what_caches_give_stands_behind_everything_older() {
    use crate::logic::cosmetic_catalog::{SourceKind, catalog};
    let mine: Vec<&str> = (catalog().items.iter())
        .filter(|i| matches!(i.source.kind, SourceKind::Chart))
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(mine, ["cape_43", "top_59", "headgear_60"]);
    let furn = crate::logic::lodging::catalog::catalog();
    for (id, key) in [
        (104, "landing_light"),
        (105, "pinned_scraps"),
        (106, "short_stool"),
        (107, "somebodys_box"),
        // (And the Dead Mile's behind them.)
        (108, "patience_lamp"),
        (109, "patience_bell"),
    ] {
        assert_eq!(furn.by_id(id).map(|f| f.key.as_str()), Some(key));
    }
}
