//! Every wakelamp of every level leads somewhere, alone and in time (docs/LEVELS.md, "Designing with daylight"):
//! from beside it an ordinary run lands on each ledge its light makes and is on firm ground beyond within
//! [`BURN_SHARE`] of its burn; and the player bot, with keys, before it is out.
//!
//! `LAMP_ZONE=<id>` checks one zone (levels are read at run time), `-- --nocapture` prints the table.

use std::collections::BTreeSet;

use super::nav::{Nav, spot_feet};
use super::tests::walk;
use crate::logic::barriers::{godot_dir, level_files};
use crate::logic::daylight::{BURN_SHARE, Daylight};
use crate::logic::movement::MoveParams;
use crate::logic::reach::{ZoneGraph, par_map, unreachable};
use crate::logic::zone::{GateTrigger, ObjKind, TILE, ZoneDef, cell_feet};

const ROOM: &str = include_str!("../../../../sim/tests/data/dust_room.zone");

fn room() -> ZoneDef {
    ZoneDef::parse(ROOM).unwrap()
}

/// What is wrong with the lamps of `z`; a line of the table for each.
fn check(z: &ZoneDef) -> (Vec<String>, Vec<String>) {
    let (mut bad, mut table) = (Vec::new(), Vec::new());
    let day = Daylight::new(z);
    if day.lamps().is_empty() || day.dust().is_empty() {
        return (bad, table);
    }
    let mut nav = Nav::new(z, MoveParams::default(), &[]);
    for (n, l) in day.lamps().iter().enumerate() {
        let most = f64::from(l.burn * BURN_SHARE);
        let run = nav.lamp_run(n);
        let late: Vec<_> = run
            .dust
            .iter()
            .filter(|(_, t)| t.is_none_or(|t| t > most))
            .collect();
        if run.dust.is_empty() {
            // (A light to stand in, no way anywhere.)
            continue;
        }
        if let Some((cell, _)) = late.first() {
            bad.push(format!(
                "{}: {} of the ledges it lights can't be reached in {most:.1} s, the first at {cell:?}",
                l.id,
                late.len()
            ));
            continue;
        }
        // (In a boss's arena its ledges are only out of the way of a blow; they lead nowhere.)
        let arena = |o: &crate::logic::zone::ZoneObject| o.kind == ObjKind::Gate(GateTrigger::Boss);
        if z.objects.iter().any(arena) {
            continue;
        }
        let Some((to, secs)) = run.beyond.iter().min_by(|a, b| a.1.total_cmp(&b.1)) else {
            // (Over the floor the lamp stands on itself they are only something to stand on.)
            let floor = (l.at.y / TILE).round() as i32;
            let perch = |x: i32, y: i32| (y..=floor).find(|y| z.standable(x, *y)) == Some(floor);
            if !run.dust.iter().all(|((x, y), _)| perch(*x, *y)) {
                bad.push(format!(
                    "{}: no firm ground beyond its light in {most:.1} s",
                    l.id
                ));
            }
            continue;
        };
        let at = spot_feet(*to);
        let tiles = ((at.x - l.at.x).abs() / TILE, (at.y - l.at.y) / TILE);
        let (ok, end, st) = walk(z, l.at, at, l.burn);
        table.push(format!(
            "| {} | {:.0} | {:.0}, {:.0} | {secs:.1} | {:.0} % |",
            l.id,
            l.burn,
            tiles.0,
            tiles.1,
            secs / f64::from(l.burn) * 100.0
        ));
        if !ok {
            bad.push(format!(
                "{}: the player bot isn't over at {at:?} in {} s, but at {end:?} ({st:?})",
                l.id, l.burn
            ));
        }
    }
    (bad, table)
}

#[test]
fn every_lamp_leads_somewhere_in_time() {
    let mut files = level_files(&godot_dir().join("levels"));
    if let Ok(only) = std::env::var("LAMP_ZONE") {
        files.retain(|f| f.file_stem().unwrap() == only.as_str());
    }
    let mut zones: Vec<ZoneDef> = files
        .iter()
        .map(|f| ZoneDef::parse(&std::fs::read_to_string(f).unwrap()).unwrap())
        .collect();
    zones.push(room());
    let all = par_map(&zones, check);
    println!("| Lamp | Burn (s) | Tiles across, down | Over in (s) | Of the burn |");
    for line in all.iter().flat_map(|a| &a.1) {
        println!("{line}");
    }
    let bad: Vec<_> = all.into_iter().flat_map(|a| a.0).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A lamp, then `n` ledges of three tiles with gaps of `gap` before, between and behind them, over a pit.
fn span(n: usize, gap: usize, burn: f32) -> ZoneDef {
    let gap = ".".repeat(gap);
    let row = format!("{gap}ddd").repeat(n) + &gap;
    let tiles = row.len();
    let wide = tiles + 16;
    let (rock, air) = ("#".repeat(wide), ".".repeat(wide - 2));
    let pit = format!("########{}########\n", ".".repeat(tiles));
    ZoneDef::parse(&format!(
        "zone t\nbiome eaves\nmap 0 0\nlegend d dust\nlegend w wakelamp 2 1 {tiles} 6 {burn}\ngrid\n\
         {rock}\n#{air}#\n#{air}#\n#{air}#\n#{air}#\n#P....w.{}......#\n########{row}########\n{pit}{pit}{pit}{pit}{pit}{pit}{rock}\nend\n",
        ".".repeat(tiles + 1)
    ))
    .unwrap()
}

/// How wide a span may be: what the level docs say.
#[test]
fn a_lamp_reaches_as_far_as_the_docs_say() {
    for gap in [0, 2, 4] {
        for burn in [6.0, 8.0, 10.0] {
            let fits = |n: &usize| {
                let (bad, table) = check(&span(*n, gap, burn));
                if !bad.is_empty() {
                    println!("{n}: {bad:?}");
                }
                println!("{}", table.concat());
                bad.is_empty()
            };
            // (One or two are jumped over in the dark.)
            let most = (3..24).take_while(fits).last().unwrap_or(0);
            let far = most * (3 + gap) + gap;
            println!("gaps of {gap}, burn {burn}: {most} ledges, {far} tiles");
            if burn == 8.0 {
                assert!(far >= 24, "gaps of {gap}: {far}");
            }
        }
    }
    // One that is too wide is found.
    assert!(!check(&span(12, 2, 8.0)).0.is_empty());
}

/// Alone one gets everywhere in the test room, and into nothing one doesn't get out of.
#[test]
fn a_room_on_dust_is_crossed_alone() {
    let z = room();
    assert_eq!(unreachable(&z), Vec::<String>::new());
    let mut g = ZoneGraph::new(&z, crate::logic::way_out::moves());
    let stops = [
        z.spawn,
        cell_feet(40, 14),
        cell_feet(79, 14),
        cell_feet(125, 14),
    ];
    for a in stops {
        let r = g.explore(&[a]);
        for b in stops {
            let cell = ((b.x / TILE) as i32, 14);
            assert!(r.spots.contains(&cell), "{a:?} to {b:?}");
        }
        // Nobody rests on dust that goes.
        let day = Daylight::new(&z);
        let gone = |s: &&(i32, i32)| {
            let c = day.dust_at(spot_feet(**s));
            // (Half off the end of a floor one is over its cell, too.)
            let lip = [-1, 1].iter().any(|d| z.standable(s.0 + d, s.1 + 1));
            !lip && c.is_some_and(|c| !day.always(c))
        };
        assert_eq!(r.spots.iter().find(gone), None);
    }
}

/// Over a bottomless pit the light is the only way: it counts if it burns long enough, and only then.
#[test]
fn light_counts_only_as_long_as_it_lasts() {
    let reaches = |burn: f32| {
        let z = span(4, 3, burn);
        let wide = z.width - 16;
        let r = ZoneGraph::new(&z, MoveParams::default()).explore(&[z.spawn]);
        r.spots.contains(&(wide + 8, 5))
    };
    assert!(reaches(9.0) && !reaches(4.0));
    // By the clock: open long enough to get over, or not.
    let shaft = |on: u32| {
        let src = format!(
            "zone t\nbiome eaves\nmap 0 0\nlegend d dust\nlegend s shaft 30 5 30 0 {on}\ngrid\n{0}\n#{1}#\n#{1}#\n#{1}#\n#P{2}#\n####{3}####\n####{4}####\n####{4}####\n####{4}####\n####{4}####\n####{4}####\n####{4}####\n{0}\nend\n",
            "#".repeat(38),
            ".".repeat(36),
            ".".repeat(35),
            "s.ddd..ddd...ddd...ddd...ddd..",
            ".".repeat(30),
        );
        let z = ZoneDef::parse(&src).unwrap();
        let r = ZoneGraph::new(&z, MoveParams::default()).explore(&[z.spawn]);
        let over: BTreeSet<_> = r.spots.iter().filter(|s| s.0 >= 34 && s.1 == 4).collect();
        !over.is_empty()
    };
    assert!(shaft(12) && !shaft(5));
}
