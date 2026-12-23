//! Settings -> Access -> Show where I am: where the arrow over the player's own character goes and
//! what it looks like, engine-free (drawn by `nodes/outline.rs`).

use super::math::{V2, between};

/// Half the size of the world's picture.
const HALF: V2 = V2::new(320.0, 180.0);
/// The tip hangs this far over the feet (a character is about 32 px tall).
const OVER: f32 = 40.0;
/// Turned round (no room above): the tip points up from this far under the feet.
const UNDER: f32 = 6.0;
/// Room kept to the edge of the view.
const EDGE: f32 = 4.0;

/// The arrow, from the tip on (`#` edge, `o` colour, `s` its shaded side).
pub const ART: [&str; 15] = [
    ".........#.........",
    "........#o#........",
    ".......#ooo#.......",
    "......#ooooo#......",
    ".....#ooooooo#.....",
    "....#ooooooooo#....",
    "...#ooooooooooo#...",
    "..#ooooooooooooo#..",
    ".#ooooooooooooooo#.",
    "######ooooooo######",
    ".....#ooooooo#.....",
    ".....#ooooooo#.....",
    ".....#ooooooo#.....",
    ".....#sssssss#.....",
    ".....#########.....",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Point {
    None,
    Ink,
    Fill,
    Shade,
}

impl Point {
    pub fn of(c: char) -> Self {
        match c {
            '#' => Point::Ink,
            'o' => Point::Fill,
            's' => Point::Shade,
            _ => Point::None,
        }
    }
}

/// Where the tip goes for a character at `feet` with the view centred on `view`, and whether the
/// arrow stands under the feet pointing up (at the top of the picture, where it has no room above).
pub fn place(feet: V2, view: V2) -> (V2, bool) {
    let (w, h) = (ART[0].len() as f32 / 2.0 + EDGE, ART.len() as f32 + EDGE);
    let x = between(feet.x, view.x - HALF.x + w, view.x + HALF.x - w);
    let (top, bottom) = (view.y - HALF.y + h, view.y + HALF.y);
    if feet.y - OVER < top && feet.y + UNDER + h <= bottom {
        return (V2::new(x, (feet.y + UNDER).max(top - h + EDGE)), true);
    }
    (
        V2::new(x, between(feet.y - OVER, top, bottom - EDGE)),
        false,
    )
}

/// The nod: one pixel up and down, slowly.
pub fn nod(t: f32) -> f32 {
    if (t * 0.8).fract() < 0.5 { 0.0 } else { -1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_is_wholly_in_view_wherever_the_character_is() {
        let view = V2::new(1000.0, 600.0);
        let (w, h) = (ART[0].len() as f32 / 2.0, ART.len() as f32);
        for dx in -40..=40 {
            for dy in -30..=30 {
                let feet = V2::new(view.x + dx as f32 * 10.0, view.y + dy as f32 * 10.0);
                let (p, up) = place(feet, view);
                assert!(p.x - w >= view.x - 320.0 && p.x + w <= view.x + 320.0);
                let (y0, y1) = if up { (p.y, p.y + h) } else { (p.y - h, p.y) };
                assert!(
                    y0 >= view.y - 180.0 && y1 <= view.y + 180.0,
                    "{feet:?} {p:?}"
                );
            }
        }
    }

    #[test]
    fn it_hangs_over_the_head_and_turns_round_at_the_top() {
        let view = V2::new(320.0, 180.0);
        let (p, up) = place(V2::new(320.0, 200.0), view);
        assert_eq!((p, up), (V2::new(320.0, 160.0), false));
        // Head at the top edge: from below, so it does not cover the face.
        let (p, up) = place(V2::new(320.0, 40.0), view);
        assert!(up && p.y > 40.0);
    }

    #[test]
    fn the_art_is_even() {
        for r in ART {
            assert_eq!(r.len(), ART[0].len());
            assert_eq!(r.chars().rev().collect::<String>(), r);
        }
    }

    #[test]
    fn it_stands_anywhere_without_a_panic() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            place(V2::new(bad, bad), V2::ZERO);
            place(V2::ZERO, V2::new(bad, bad));
        }
    }
}
