//! Where something is fastened to a mini-boss (a thread, a chain, a string), for every picture of its sheet.
//!
//! Measured are the key poses only, by row. What the sheet draws between them
//! (`tools/artgen/redraw/foe_kit.py`, `enliven`) lies between them here too, by the same steps.

type Point = [f32; 2];

/// Row -> the points of its key poses. A row with fewer than are asked for keeps its last one.
pub type Pins = &'static [(&'static str, &'static [Point])];

fn mix(a: Point, b: Point, t: f32) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// The point in picture `i` of the `n` of `row`. `None`: nothing is fastened any more (it has come apart).
pub fn pin(pins: Pins, row: &str, i: usize, n: usize) -> Option<Point> {
    let keys = |r: &str| pins.iter().find(|(k, _)| *k == r).map(|x| x.1);
    let stand = *keys("idle")?.first()?;
    let of = |r: &str, k: usize| {
        keys(r).map_or(stand, |v| v.get(k).or(v.last()).copied().unwrap_or(stand))
    };
    let step = |t: &[f32]| t.get(i).or(t.last()).copied().unwrap_or(1.0);
    Some(match row {
        "wake" => mix(of("rest", 0), stand, step(&[0.14, 0.04, 0.5, 1.12, 0.96])),
        "rise" => mix(of("tired", 0), stand, step(&[0.35, 0.8, 1.1])),
        "tired_hit" => mix(of("tired", 0), of("hurt", 0), step(&[0.5, 0.2])),
        "flinch" if i < 2 => of("hurt", i),
        "flinch" => mix(of("hurt", 1), stand, 0.65),
        "death" => match i {
            0 => of("death", 0),
            1 => mix(of("death", 0), of("death", 1), 0.55),
            2 => of("death", 1),
            _ => return None,
        },
        // (Four pictures once, now eight.)
        "idle" | "rest" | "tired" if n == 8 => {
            let (a, b) = (of(row, i / 2), of(row, (i / 2 + 1) % 4));
            mix(a, b, (i % 2) as f32 * 0.5)
        }
        _ if row.ends_with("_windup") && n == 7 => {
            let (a, b, c) = (of(row, 0), of(row, 1), of(row, 2));
            match i {
                0 => mix(stand, a, 0.55),
                1 => a,
                2 => mix(a, b, 0.55),
                3 => b,
                4 => mix(b, c, 0.5),
                5 => c,
                _ => mix(b, c, 1.14),
            }
        }
        // (A blow: the hit stays, and then it runs out.)
        "a" | "b" | "c" if n == keys(row).map_or(0, <[Point]>::len) + 2 => match i {
            0 => of(row, 0),
            1 => mix(of(row, 0), of(row, 1), 0.2),
            _ if i + 2 == n => mix(of(row, n - 4), of(row, n - 3), 0.5),
            _ if i + 1 == n => of(row, n - 3),
            _ => of(row, i - 1),
        },
        _ => of(row, i),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINS: Pins = &[
        ("idle", &[[10.0, 0.0]]),
        ("rest", &[[0.0, 0.0]]),
        ("a_windup", &[[12.0, 0.0], [16.0, 0.0], [20.0, 0.0]]),
        ("a", &[[0.0, 0.0], [4.0, 0.0], [8.0, 0.0]]),
        ("c", &[[1.0, 0.0], [2.0, 0.0], [3.0, 0.0], [4.0, 0.0]]),
        ("hurt", &[[6.0, 0.0], [8.0, 0.0]]),
        ("death", &[[5.0, 0.0], [7.0, 0.0]]),
    ];

    fn x(row: &str, i: usize, n: usize) -> Option<f32> {
        pin(PINS, row, i, n).map(|p| p[0])
    }

    #[test]
    fn it_stays_on_through_what_lies_between_the_key_poses() {
        let windup: Vec<f32> = (0..7).filter_map(|i| x("a_windup", i, 7)).collect();
        assert_eq!(windup.len(), 7);
        assert_eq!((windup[1], windup[3], windup[5]), (12.0, 16.0, 20.0));
        assert!(windup.is_sorted(), "{windup:?}");
        let blow: Vec<f32> = (0..5).filter_map(|i| x("a", i, 5)).collect();
        assert_eq!(blow, [0.0, 0.8, 4.0, 6.0, 8.0]);
        // A row that kept its pictures keeps its points.
        let own: Vec<f32> = (0..4).filter_map(|i| x("c", i, 4)).collect();
        assert_eq!(own, [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn rows_without_points_of_their_own_take_them_from_what_they_lead_to() {
        assert_eq!(x("idle_look", 4, 9), Some(10.0));
        assert_eq!(x("wake", 2, 5), Some(5.0));
        assert_eq!(x("flinch", 1, 3), Some(8.0));
        assert_eq!(x("death", 2, 7), Some(7.0));
        assert_eq!(x("death", 3, 7), None);
    }
}
