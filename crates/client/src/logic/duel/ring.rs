//! Where a duel can be fought: open floor around the two, cut off at walls, drops and ways out of
//! the zone. The one who accepts works it out and tells the other.

use coop_protocol::DuelRing;

use crate::logic::math::V2;
use crate::logic::zone::{Cell, ObjKind, TILE, ZoneDef};

/// Tiles to each side of the middle.
pub const HALF: i32 = 9;
/// The narrowest ring there is.
pub const NARROWEST: i32 = 11;
/// Tiles between the ring and a drop or a way out: a blow at the edge throws nobody into the next zone.
const BRINK: i32 = 3;
/// Rows a fighter needs above the floor.
const HEADROOM: i32 = 3;
/// How far above the floor one is still in the ring, and how far below.
const HIGH: f32 = 10.0 * TILE;
const DEEP: f32 = 2.5 * TILE;

/// Whether `feet` are inside.
pub fn inside(r: &DuelRing, feet: V2) -> bool {
    feet.x >= r.x0 && feet.x <= r.x1 && feet.y > r.y - HIGH && feet.y < r.y + DEEP
}

/// Around the ring foes still leave the two alone.
pub const FOES_KEEP: f32 = 3.0 * TILE;
/// Whoever is this far from it has left the duel for good.
pub const FAR: f32 = 20.0 * TILE;

/// Whether `feet` are no farther than `by` from being inside.
pub fn near(r: &DuelRing, feet: V2, by: f32) -> bool {
    feet.x >= r.x0 - by
        && feet.x <= r.x1 + by
        && feet.y > r.y - HIGH - by
        && feet.y < r.y + DEEP + by
}

/// The ring for two who stand at `a` and `b`, or why there is none.
pub fn find(z: &ZoneDef, a: V2, b: V2) -> Result<DuelRing, &'static str> {
    let bad: Vec<(i32, i32)> = z
        .objects
        .iter()
        .filter_map(|o| {
            let (w, h) = match o.kind {
                ObjKind::Gate(_) => (1, 4),
                ObjKind::Spikes { .. } | ObjKind::Vent { .. } => (1, 1),
                ObjKind::Updraft { .. } => (2, 1),
                _ => return None,
            };
            Some((0..w).flat_map(move |dx| (0..h).map(move |dy| (o.cell.0 + dx, o.cell.1 - dy))))
        })
        .flatten()
        .collect();
    let wet: Vec<(f32, f32, f32)> = crate::logic::tide::tides(z)
        .into_iter()
        .map(|t| (t.x, t.x + t.w, t.floor_y - t.high))
        .collect();
    let floor = |x: i32, y: i32| z.cell(x, y) != Cell::Air && !z.hidden(x, y);
    let open = |x: i32, y: i32| {
        (z.cell(x, y) == Cell::Air || z.hidden(x, y))
            && !bad.contains(&(x, y))
            && z.exit_at(x, y).is_none()
    };
    // A column one can fight in, with its floor at row `y`: no wall, no roof, no water.
    let stand = |x: i32, y: i32| {
        let (left, top) = (x as f32 * TILE, y as f32 * TILE);
        x > 0
            && x < z.width - 1
            && floor(x, y)
            && (1..=HEADROOM).all(|k| open(x, y - k))
            && !wet
                .iter()
                .any(|w| left + TILE > w.0 && left < w.1 && top > w.2)
    };
    let settle = |p: V2| -> Option<i32> {
        let x = (p.x / TILE).floor() as i32;
        let y = ((p.y - 1.0) / TILE).floor() as i32;
        (y..y + 5).find(|y| stand(x, *y))
    };
    let (Some(ya), Some(yb)) = (settle(a), settle(b)) else {
        return Err("Both of you need firm ground under your feet");
    };
    if (ya - yb).abs() > 1 {
        return Err("Stand on the same floor first");
    }
    let mid = (((a.x + b.x) / 2.0) / TILE).floor() as i32;
    let xa = (a.x / TILE).floor() as i32;
    // From one's feet to a side, one step up or down at a time: where the ring ends, and how far one
    // can walk.
    let walk = |dir: i32, end: i32| {
        let (mut x, mut y) = (xa, ya);
        let next = |x: i32, y: i32| [y, y - 1, y + 1].into_iter().find(|y| stand(x + dir, *y));
        while x != end {
            let Some(to) = next(x, y) else { break };
            (x, y) = (x + dir, to);
        }
        // Not up to the brink of what lies beyond, unless that is a wall.
        let (mut far, mut fy) = (x, y);
        for room in 0..BRINK {
            if let Some(to) = next(far, fy) {
                (far, fy) = (far + dir, to);
            } else if (1..=2).any(|k| z.cell(far + dir, fy - k) == Cell::Solid) {
                break;
            } else {
                return (x - dir * (BRINK - room), x);
            }
        }
        (x, x)
    };
    let ((lo, from), (hi, to)) = (
        walk(-1, (mid - HALF).min(xa)),
        walk(1, (mid + HALF).max(xa)),
    );
    let xb = (b.x / TILE).floor() as i32;
    if !(lo..=hi).contains(&xb) {
        return Err(if (from..=to).contains(&xb) {
            "Too close to a drop or a way out: step away from it, both of you"
        } else {
            "Something stands between you"
        });
    }
    if hi - lo + 1 < NARROWEST {
        return Err("Not enough open floor for a ring here");
    }
    Ok(DuelRing {
        x0: lo as f32 * TILE,
        x1: (hi + 1) as f32 * TILE,
        y: ya as f32 * TILE,
    })
}

/// A ring as it came: one that can be true, or none.
pub fn sane(r: &DuelRing) -> bool {
    let w = r.x1 - r.x0;
    w >= NARROWEST as f32 * TILE && w <= (4 * HALF) as f32 * TILE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(rows: &[&str]) -> ZoneDef {
        let text = format!(
            "zone t\nbiome ruins\nmap 0 0\ngrid\n{}\nend\n",
            rows.join("\n")
        );
        ZoneDef::parse(&text).unwrap()
    }

    fn at(x: i32, row: i32) -> V2 {
        V2::new(x as f32 * TILE + 8.0, row as f32 * TILE)
    }

    #[test]
    fn a_ring_ends_at_walls_and_drops() {
        let z = zone(&[
            "##############################",
            "#............................#",
            "#............................#",
            "#............................#",
            "#.P..........................#",
            "######################....####",
            "##############################",
        ]);
        let r = find(&z, at(10, 5), at(13, 5)).unwrap();
        assert_eq!((r.x0, r.x1), (3.0 * TILE, 22.0 * TILE));
        assert_eq!(r.y, 80.0);
        // The hole one tile deep is a step; the wall is the end.
        let r = find(&z, at(3, 5), at(5, 5)).unwrap();
        assert_eq!(r.x0, TILE);
        assert!(inside(&r, V2::new(20.0, 80.0)));
        assert!(inside(&r, V2::new(20.0, 10.0)), "a jump stays in the ring");
        assert!(!inside(&r, V2::new(10.0, 80.0)));
        assert!(!inside(&r, V2::new(40.0, 140.0)));
        assert!(sane(&r));
        assert!(near(&r, V2::new(1.0, 80.0), FOES_KEEP));
        assert!(!near(&r, V2::new(r.x1 + 60.0, 80.0), FOES_KEEP));
        assert!(near(&r, V2::new(r.x1 + 60.0, 80.0), FAR));
        assert!(!near(&r, V2::new(f32::NAN, 80.0), FAR));
    }

    #[test]
    fn it_keeps_away_from_the_brink() {
        let z = zone(&[
            "##############################",
            "#............................#",
            "#............................#",
            "#............................#",
            "#.P..........................#",
            "#####...######################",
            "#####...######################",
            "#####...######################",
            "##############################",
        ]);
        let r = find(&z, at(14, 5), at(16, 5)).unwrap();
        assert_eq!(r.x0, 11.0 * TILE, "the pit ends at column 8");
        let r = find(&z, at(19, 5), at(21, 5)).unwrap();
        assert_eq!((r.x0, r.x1), (11.0 * TILE, 29.0 * TILE), "up to the wall");
        assert!(find(&z, at(2, 5), at(3, 5)).is_err());
        // Side by side with nothing between them, one of them at the edge: that is what it says.
        let why = find(&z, at(12, 5), at(9, 5)).unwrap_err();
        assert!(why.contains("drop"), "{why}");
    }

    #[test]
    fn it_says_what_is_missing() {
        let z = zone(&[
            "##############################",
            "#............................#",
            "#............................#",
            "#............................#",
            "#.P.....#....................#",
            "#.......#.......#####........#",
            "#.......#....................#",
            "#############.....############",
            "#############.....############",
            "#############.....############",
            "#############.....############",
            "##############################",
        ]);
        let not = |a, b| find(&z, a, b).unwrap_err();
        assert!(not(at(2, 7), at(4, 7)).contains("Not enough"));
        assert!(
            not(at(15, 7), at(10, 7)).contains("firm")
                || not(at(15, 7), at(10, 7)).contains("same")
        );
        assert!(not(at(17, 5), at(10, 7)).contains("same floor"));
    }

    /// Where people will do it: most of the hub's open floor takes a ring.
    #[test]
    fn the_hub_has_room() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../godot/levels/hub.zone"
        ))
        .unwrap();
        let z = ZoneDef::parse(&text).unwrap();
        let (mut yes, mut all) = (0, 0);
        for y in 3..z.height {
            for x in 1..z.width - 3 {
                if !z.standable(x, y) || !z.standable(x + 2, y) {
                    continue;
                }
                all += 1;
                yes += usize::from(find(&z, at(x, y), at(x + 2, y)).is_ok());
            }
        }
        for y in 0..z.height {
            let row: String = (0..z.width)
                .map(|x| {
                    let ok = z.standable(x, y) && find(&z, at(x, y), at(x + 2, y)).is_ok();
                    match z.cell(x, y) {
                        _ if ok => 'o',
                        Cell::Air => ' ',
                        Cell::Solid => '#',
                        _ => '=',
                    }
                })
                .collect();
            println!("{row}");
        }
        println!("{yes} of {all} places");
        // (The rest is roofs and ledges.)
        assert!(yes > 80, "{yes} of {all}");
        let w = z.waypoint().unwrap().feet();
        assert!(
            find(&z, w, w + V2::new(24.0, 0.0)).is_ok(),
            "at the waypoint"
        );
    }
}
