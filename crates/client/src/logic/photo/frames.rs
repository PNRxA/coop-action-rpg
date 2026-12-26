//! What can be laid round a photo: painted here pixel by pixel, in the colours of the interface
//! (docs/art/UI_STYLE.md). The place's name on some of them is written by the game.

use super::{H, W};
use crate::logic::autotile::cell_hash;

type Rgb = u32;

const INK: Rgb = 0x150f22;
const PIT: Rgb = 0x120c1a;
const BOARD: Rgb = 0x261b2e;
const BRASS_DARK: Rgb = 0x74402c;
const BRASS: Rgb = 0xb3712c;
const BRASS_LIT: Rgb = 0xe3a83c;
const LIT: Rgb = 0xf9d96c;
const HOT: Rgb = 0xfff6bc;
const PAPER: Rgb = 0xf0e2c4;
const PAPER_LIT: Rgb = 0xfaf0d8;
const PAPER_SHADE: Rgb = 0xd6c19c;
const PAPER_DARK: Rgb = 0xa98f72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Frame {
    #[default]
    None,
    Line,
    Bars,
    Card,
    Lanterns,
    Ticket,
}

/// Where the place's name goes: a box, its colour, large letters, in the middle of the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caption {
    pub at: [i32; 4],
    pub colour: Rgb,
    pub large: bool,
    pub middle: bool,
}

impl Frame {
    pub const ALL: [Frame; 6] = [
        Frame::None,
        Frame::Line,
        Frame::Bars,
        Frame::Card,
        Frame::Lanterns,
        Frame::Ticket,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Frame::None => "none",
            Frame::Line => "line",
            Frame::Bars => "bars",
            Frame::Card => "card",
            Frame::Lanterns => "lanterns",
            Frame::Ticket => "ticket",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Frame::None => "None",
            Frame::Line => "Thin line",
            Frame::Bars => "Wide bars",
            Frame::Card => "Paper card",
            Frame::Lanterns => "Lantern corners",
            Frame::Ticket => "Punched ticket",
        }
    }

    pub fn named(id: &str) -> Option<Frame> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    pub fn caption(self) -> Option<Caption> {
        match self {
            Frame::Card => Some(Caption {
                at: [24, H - 38, W - 48, 24],
                colour: 0x3a2a36,
                large: true,
                middle: true,
            }),
            Frame::Ticket => Some(Caption {
                at: [40, H - 21, W - 180, 12],
                colour: 0x4a3340,
                large: false,
                middle: false,
            }),
            _ => None,
        }
    }

    /// The frame, `W` x `H`, four bytes a pixel; see-through where the picture shows.
    pub fn paint(self) -> Vec<u8> {
        let mut c = Canvas::new();
        match self {
            Frame::None => {}
            Frame::Line => {
                c.ring(9, 1, INK);
                c.ring(10, 1, PAPER);
                c.ring(11, 1, INK);
            }
            Frame::Bars => {
                // (What is left is 2.35 times as wide as it is high.)
                for y in [0, H - 44] {
                    c.fill(0, y, W, 44, PIT);
                }
                c.fill(0, 43, W, 1, BRASS_DARK);
                c.fill(0, H - 44, W, 1, BRASS_DARK);
            }
            Frame::Card => card(&mut c),
            Frame::Lanterns => lanterns(&mut c),
            Frame::Ticket => ticket(&mut c),
        }
        c.0
    }
}

struct Canvas(Vec<u8>);

impl Canvas {
    fn new() -> Self {
        Self(vec![0; (W * H * 4) as usize])
    }

    fn put(&mut self, x: i32, y: i32, c: Option<Rgb>) {
        if !(0..W).contains(&x) || !(0..H).contains(&y) {
            return;
        }
        let i = ((y * W + x) * 4) as usize;
        let px = c.map_or([0; 4], |c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
        self.0[i..i + 4].copy_from_slice(&px);
    }

    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for py in y..y + h {
            for px in x..x + w {
                self.put(px, py, Some(c));
            }
        }
    }

    /// A ring `thick` pixels wide, `inset` from the edge.
    fn ring(&mut self, inset: i32, thick: i32, c: Rgb) {
        let (w, h) = (W - 2 * inset, H - 2 * inset);
        self.fill(inset, inset, w, thick, c);
        self.fill(inset, inset + h - thick, w, thick, c);
        self.fill(inset, inset, thick, h, c);
        self.fill(inset + w - thick, inset, thick, h, c);
    }

    /// Everything but the window at `x`, `y`.
    fn round(&mut self, [x, y, w, h]: [i32; 4], c: impl Fn(i32, i32) -> Rgb) {
        for py in 0..H {
            for px in 0..W {
                if px < x || py < y || px >= x + w || py >= y + h {
                    self.put(px, py, Some(c(px, py)));
                }
            }
        }
    }

    /// Art by letters ([`colour`]), its corner at `x`, `y`; `flip`: mirrored.
    fn art(&mut self, x: i32, y: i32, rows: &[&str], flip: bool) {
        for (dy, row) in rows.iter().enumerate() {
            let n = row.len() as i32;
            for (dx, ch) in row.chars().enumerate() {
                let dx = if flip { n - 1 - dx as i32 } else { dx as i32 };
                if let Some(c) = colour(ch) {
                    self.put(x + dx, y + dy as i32, Some(c));
                }
            }
        }
    }
}

fn colour(ch: char) -> Option<Rgb> {
    Some(match ch {
        '#' => INK,
        'd' => BRASS_DARK,
        'b' => BRASS,
        'l' => BRASS_LIT,
        'y' => LIT,
        'w' => HOT,
        'o' => 0xf28a34,
        _ => return None,
    })
}

/// Paper with a few fibres in it.
fn paper(seed: u32, x: i32, y: i32) -> Rgb {
    match cell_hash(seed, x, y) % 97 {
        0 | 1 => PAPER_SHADE,
        2..=4 => PAPER_LIT,
        // (Fibres lie along.)
        _ if cell_hash(seed ^ 9, x / 3, y).is_multiple_of(151) => PAPER_SHADE,
        _ => PAPER,
    }
}

/// A print in a card: white paper, wider at the bottom, where the place's name stands.
fn card(c: &mut Canvas) {
    let hole = [16, 16, W - 32, H - 32 - 28];
    c.round(hole, |x, y| paper(3, x, y));
    let [x, y, w, h] = hole;
    // The edge the print lies in: a shadow above and left, light below and right.
    c.fill(x - 1, y - 1, w + 2, 1, PAPER_DARK);
    c.fill(x - 1, y - 1, 1, h + 2, PAPER_DARK);
    c.fill(x, y + h, w + 1, 1, PAPER_LIT);
    c.fill(x + w, y, 1, h + 1, PAPER_LIT);
    c.fill(0, 0, W, 1, PAPER_LIT);
    c.fill(0, H - 1, W, 1, PAPER_SHADE);
    // Two short strokes beside the name.
    for x in [W / 2 - 150, W / 2 + 110] {
        c.fill(x, H - 26, 40, 1, PAPER_DARK);
        c.fill(x + 18, H - 28, 4, 4, PAPER_DARK);
        c.fill(x + 19, H - 27, 2, 2, PAPER);
    }
}

/// A lantern on its bracket, for the corners at the top.
const LANTERN: [&str; 34] = [
    "########################",
    "#llllllllllllllllllllll#",
    "#bbbbbbbbbbbbbbbbbbbbbb#",
    "#bb#################bd##",
    "#bb#..#d#.........#bd#..",
    "#bb#..#d#........#bd#...",
    "#bb#..#d#.......#bd#....",
    "#bb#.##b##.....#bd#.....",
    "#bb##bblbb#...#bd#......",
    "#bb#bllllbd#.#bd#.......",
    "#bb#########.bd#........",
    "#bb#.#oyo#..##..........",
    "#bb##dowod##............",
    "#bb##oywyo##............",
    "#bb#doywyod#............",
    "#bb#oywwwyo#............",
    "#bb#oywwwyo#............",
    "#bb#doywyod#............",
    "#bb##oyyyo##............",
    "#bb##dooood#............",
    "#bb#########............",
    "#bb#bbllbbd#............",
    "#bb##bbbbd##............",
    "#bb#.#####..............",
    "#bb#...#................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bd#....................",
    "#bd#....................",
    "#bd#....................",
    "#dd#....................",
    "####....................",
];

/// The strap of the corners at the bottom, with its rivet.
const STRAP: [&str; 24] = [
    "####....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb#....................",
    "#bb##...................",
    "#bbb##..................",
    "#bbbb##.................",
    "#bbbbb##................",
    "#bb##bb##...............",
    "#b#oo#bb##..............",
    "#b#oy#bbb##.............",
    "#bb##bbbbb##............",
    "#bbbbbbbbbb#############",
    "#bbbbbbbbbbbbbbbbbbbbbb#",
    "#dddddddddddddddddddddd#",
    "########################",
    "........................",
    "........................",
];

fn lanterns(c: &mut Canvas) {
    const IN: i32 = 7;
    // A fine line between the corners.
    c.ring(IN, 1, INK);
    c.ring(IN + 1, 1, BRASS);
    c.ring(IN + 2, 1, INK);
    let w = LANTERN[0].len() as i32;
    let bottom = H - IN - 22;
    for (x, flip) in [(IN, false), (W - IN - w, true)] {
        c.art(x, IN, &LANTERN, flip);
        c.art(x, bottom, &STRAP, flip);
    }
}

/// A ticket of old card: punched at the sides, a stub with holes to tear along, a number.
fn ticket(c: &mut Canvas) {
    const EDGE: i32 = 6;
    let hole = [28, 24, W - 56, H - 24 - 28];
    c.round(hole, |x, y| {
        if x < EDGE || y < EDGE || x >= W - EDGE || y >= H - EDGE {
            return PIT;
        }
        match paper(11, x, y) {
            PAPER => 0xe2c48e,
            PAPER_LIT => 0xecd3a2,
            _ => 0xc9a570,
        }
    });
    // Bites out of both sides, a large one in the middle.
    for x in [EDGE, W - 1 - EDGE] {
        for i in -7..=7i32 {
            let (y, r) = (H / 2 + i * 22, if i == 0 { 9 } else { 4 });
            bite(c, x, y, r);
        }
    }
    let [x, y, w, h] = hole;
    for (i, col) in [(3, 0x9a6a3a), (1, INK)] {
        c.fill(x - i, y - i, w + 2 * i, 1, col);
        c.fill(x - i, y + h + i - 1, w + 2 * i, 1, col);
        c.fill(x - i, y - i, 1, h + 2 * i, col);
        c.fill(x + w + i - 1, y - i, 1, h + 2 * i, col);
    }
    // "Admit one", as dots and bars nobody can read: the clerk's punch marks.
    let at = W - 128;
    for i in 0..22 {
        let tall = cell_hash(5, i, 0) % 3;
        let thick = 1 + (cell_hash(6, i, 0) % 2) as i32;
        c.fill(
            at + i * 4,
            H - 20 + tall as i32,
            thick,
            9 - tall as i32,
            0x4a3340,
        );
    }
    for i in 0..(w / 8) {
        c.fill(x + 2 + i * 8, 12, 4, 1, 0x9a6a3a);
    }
    c.ring(EDGE, 1, BOARD);
    for x in [EDGE, W - 1 - EDGE] {
        for i in -7..=7i32 {
            let (y, r) = (H / 2 + i * 22, if i == 0 { 9 } else { 4 });
            for d in -r + 1..r {
                c.put(x, y + d, Some(PIT));
            }
        }
    }
}

fn bite(c: &mut Canvas, x: i32, y: i32, r: i32) {
    for dy in -r..=r {
        for dx in -r..=r {
            let d = dx * dx + dy * dy;
            let px = x + dx;
            if d <= r * r && (0..W).contains(&px) {
                let rim = d > (r - 1) * (r - 1);
                c.put(px, y + dy, Some(if rim { BOARD } else { PIT }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(px: &[u8], x: i32, y: i32) -> u8 {
        px[((y * W + x) * 4 + 3) as usize]
    }

    #[test]
    fn frames_leave_the_picture_free() {
        for f in Frame::ALL {
            let px = f.paint();
            assert_eq!(px.len(), (W * H * 4) as usize);
            let solid = px.chunks(4).filter(|p| p[3] != 0).count() as f32;
            let share = solid / (W * H) as f32;
            assert!(share < 0.3, "{}: {share}", f.id());
            assert_eq!(share > 0.0, f != Frame::None, "{}", f.id());
            // Whole pixels: there or not.
            assert!(px.chunks(4).all(|p| p[3] == 0 || p[3] == 255));
            for y in 48..H - 48 {
                for x in 48..W - 48 {
                    assert_eq!(alpha(&px, x, y), 0, "{} covers {x},{y}", f.id());
                }
            }
            assert_eq!(Frame::named(f.id()), Some(f));
        }
        assert_eq!(Frame::named("gilt"), None);
    }

    #[test]
    fn a_name_stands_on_the_frame_alone() {
        for f in Frame::ALL {
            let Some(c) = f.caption() else { continue };
            let px = f.paint();
            let [x, y, w, h] = c.at;
            for py in y..y + h {
                for p in x..x + w {
                    assert_eq!(alpha(&px, p, py), 255, "{}: {p},{py}", f.id());
                }
            }
        }
    }

    #[test]
    fn the_art_has_even_rows() {
        for art in [&LANTERN[..], &STRAP[..]] {
            assert!(art.iter().all(|r| r.len() == art[0].len()));
            assert!(
                art.iter()
                    .flat_map(|r| r.chars())
                    .all(|c| c == '.' || colour(c).is_some())
            );
        }
    }
}
