//! The Caretaker's great sheet as it goes up, falls over the whole room and lies there (docs/EAVES.md, "Cover"; the
//! rules: `enemy_ai/keeper.rs`). Everything is drawn from the boss's replicated state and the lamps:
//!
//! - While it is held up its hem hangs into the top of the picture. The whole floor is marked in the colour of a
//!   wind-up but for the lights of burning lamps, which stay clear and get a bright line of their own; an arrow
//!   bobs over every lamp that can still be lit.
//! - It falls as a curtain, and arches over the lights that burn: whoever is in one stays in sight.
//! - Then it lies on the floor behind everybody, and is drawn away.

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::sheet_sprite::{ENEMIES_MANIFEST, manifest, texture};
use crate::logic::daylight::LampState;
use crate::logic::enemy_ai::keeper::Sheet;
use crate::logic::math::V2;

/// It is cut into strips this wide, so that it can hang over a light.
const STRIP: f32 = 8.0;
/// The hem is held this far over the floor, and hangs in from further up.
const HELD: f32 = 208.0;
const IN: f32 = 90.0;
/// Rows of plain cloth over the hem.
const BODY: i32 = 5;
/// Shares of its time on the floor: it lies, then it is drawn away.
const LIFTS: f32 = 0.34;
const GONE: f32 = 0.44;
/// A cloth without its sheet.
const LINEN: (f32, f32, f32) = (0.60, 0.55, 0.57);

/// A light or a lamp as the sheet meets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pool {
    /// Its middle, half its width, its height.
    pub x: f32,
    pub half: f32,
    pub high: f32,
    pub lamp: V2,
    pub state: LampState,
}

/// What there is to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub sheet: Sheet,
    /// The room: from, to, and its floor.
    pub span: (f32, f32),
    pub floor: f32,
    pub pools: Vec<Pool>,
    /// The colour of a wind-up now.
    pub warn: [f32; 3],
    pub clock: f32,
    /// Less of what moves and glares (the player's options).
    pub calm: bool,
    pub clear: bool,
}

impl Frame {
    /// How high over the floor the cloth is kept at `x` by a light that burns.
    fn dome(&self, x: f32) -> f32 {
        let lit = |p: &&Pool| matches!(p.state, LampState::Burning { .. });
        self.pools
            .iter()
            .filter(lit)
            .map(|p| {
                let d = ((x - p.x) / p.half).abs();
                if d >= 1.0 {
                    0.0
                } else {
                    p.high * (1.0 - d.powi(4)).sqrt()
                }
            })
            .fold(0.0, f32::max)
    }

    /// Where the hem hangs, over the floor (before a light holds it up).
    fn hem(&self) -> f32 {
        match self.sheet {
            Sheet::Up(k) => {
                let k = (k * 1.25).min(1.0);
                HELD + IN * (1.0 - k * k * (3.0 - 2.0 * k))
            }
            Sheet::Falls(k) => HELD * (1.0 - k * k),
            Sheet::Lies(_) => 0.0,
        }
    }
}

/// One of its two layers: what hangs before everybody, or what lies behind them.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct GreatSheet {
    base: Base<Node2D>,
    frame: Option<Frame>,
    before: bool,
    cloth: Option<Gd<Texture2D>>,
    /// Row of its sheet and frames for each piece: edge, body, top, lie, lift.
    rows: [(i32, i32); 5],
}

const PIECES: [&str; 5] = ["edge", "body", "top", "lie", "lift"];
const EDGE: usize = 0;
const PLAIN: usize = 1;
const TOP: usize = 2;
const LIE: usize = 3;
const LIFT: usize = 4;
const CELL: Vector2 = Vector2::new(64.0, 48.0);
/// The hem's lowest point in its cell.
const HEM: f32 = 40.0;

#[godot_api]
impl INode2D for GreatSheet {
    fn draw(&mut self) {
        let Some(f) = self.frame.take() else {
            return;
        };
        let (cloth, rows, before) = (self.cloth.clone(), self.rows, self.before);
        let mut b = self.base_mut();
        if before {
            if !matches!(f.sheet, Sheet::Lies(_)) {
                curtain(&mut b, &f, cloth.as_ref(), &rows);
            }
        } else {
            match f.sheet {
                Sheet::Lies(k) => lies(&mut b, &f, k, cloth.as_ref(), &rows),
                Sheet::Up(k) => marks(&mut b, &f, k),
                Sheet::Falls(_) => marks(&mut b, &f, 1.0),
            }
        }
        drop(b);
        self.frame = Some(f);
    }
}

/// A piece of the cloth `STRIP` wide with its cell's top at `y`, cut off below `end`.
#[allow(clippy::too_many_arguments)]
fn piece(
    b: &mut Gd<Node2D>,
    cloth: Option<&Gd<Texture2D>>,
    (row, frame): (i32, i32),
    along: f32,
    at: Vector2,
    end: f32,
    tint: Color,
) {
    let high = (end - at.y).min(CELL.y);
    if high <= 0.0 {
        return;
    }
    let size = Vector2::new(STRIP, high);
    match cloth {
        Some(t) => {
            let from = Vector2::new(
                frame as f32 * CELL.x + along.rem_euclid(CELL.x),
                row as f32 * CELL.y,
            );
            b.draw_texture_rect_region_ex(t, Rect2::new(at, size), Rect2::new(from, size))
                .modulate(tint)
                .done();
        }
        None => {
            let c = Color::from_rgba(LINEN.0, LINEN.1, LINEN.2, tint.a);
            b.draw_rect(Rect2::new(at, size), c);
        }
    }
}

fn strips(f: &Frame) -> impl Iterator<Item = f32> {
    let (from, to) = f.span;
    let n = ((to - from) / STRIP).ceil() as i32;
    (0..n).map(move |i| from + i as f32 * STRIP)
}

/// It hangs, or falls: the hem lowest, cloth above it, kept up by the lights that burn.
fn curtain(b: &mut Gd<Node2D>, f: &Frame, cloth: Option<&Gd<Texture2D>>, rows: &[(i32, i32); 5]) {
    let step = if f.calm { 0 } else { (f.clock * 8.0) as i32 };
    let falls = matches!(f.sheet, Sheet::Falls(_));
    // (Held up, the room behind it shows a little; so it does for whoever chose less glare.)
    let tint = Color::from_rgba(1.0, 1.0, 1.0, if f.calm && falls { 0.72 } else { 1.0 });
    for x in strips(f) {
        let up = f.hem().max(f.dome(x + STRIP / 2.0));
        let hem = (f.floor - up).round();
        let along = x - f.span.0;
        let at = |piece: usize| (rows[piece].0, step % rows[piece].1.max(1));
        let top = hem - HEM;
        piece(
            b,
            cloth,
            at(EDGE),
            along,
            Vector2::new(x, top),
            f.floor,
            tint,
        );
        for n in 1..=BODY {
            let y = top - CELL.y * n as f32;
            let which = if n == BODY { TOP } else { PLAIN };
            piece(
                b,
                cloth,
                at(which),
                along,
                Vector2::new(x, y),
                f.floor,
                tint,
            );
        }
    }
}

/// It lies on the floor, over the lights still burning, and is drawn away.
fn lies(
    b: &mut Gd<Node2D>,
    f: &Frame,
    k: f32,
    cloth: Option<&Gd<Texture2D>>,
    rows: &[(i32, i32); 5],
) {
    if k >= GONE {
        return;
    }
    let drawn = ((k - LIFTS) / (GONE - LIFTS)).clamp(0.0, 1.0);
    let which = if drawn > 0.0 { LIFT } else { LIE };
    let n = rows[which].1.max(1);
    let frame = if drawn > 0.0 {
        ((drawn * n as f32) as i32).min(n - 1)
    } else if f.calm {
        0
    } else {
        (f.clock * 4.0) as i32 % n
    };
    let tint = Color::from_rgba(1.0, 1.0, 1.0, 1.0 - 0.6 * drawn);
    for x in strips(f) {
        let y = f.floor - f.dome(x + STRIP / 2.0) - CELL.y;
        let at = Vector2::new(x, y.round());
        piece(
            b,
            cloth,
            (rows[which].0, frame),
            x - f.span.0,
            at,
            f.floor,
            tint,
        );
    }
}

/// The floor that will be under it, the lights that spare, and the lamps that still can.
fn marks(b: &mut Gd<Node2D>, f: &Frame, k: f32) {
    let [r, g, bl] = f.warn;
    let a = if f.clear { 0.95 } else { 0.4 + 0.5 * k };
    let warn = Color::from_rgba(r, g, bl, a);
    let thick = if f.clear { 4.0 } else { 3.0 };
    for (i, x) in strips(f).enumerate() {
        if f.dome(x + STRIP / 2.0) > 0.0 {
            continue;
        }
        b.draw_rect(
            Rect2::new(Vector2::new(x, f.floor - 1.0), Vector2::new(STRIP, thick)),
            warn,
        );
        // A tooth now and then: a shape, not only a colour. They grow as the time runs out.
        if i % 3 == 0 {
            let up = 4.0 + 6.0 * k;
            let foot = Vector2::new(x, f.floor - 1.0);
            let pts = PackedVector2Array::from([
                foot,
                foot + Vector2::new(STRIP, 0.0),
                foot + Vector2::new(STRIP / 2.0, -up),
            ]);
            b.draw_colored_polygon(&pts, warn);
        }
    }
    let safe = Color::from_rgba(1.0, 0.98, 0.87, 0.95);
    for p in &f.pools {
        match p.state {
            LampState::Burning { .. } => {
                let from = Vector2::new(p.x - p.half, f.floor - 1.0);
                b.draw_rect(
                    Rect2::new(from, Vector2::new(2.0 * p.half, thick - 1.0)),
                    safe,
                );
            }
            LampState::Cold => {
                let bob = if f.calm {
                    0.0
                } else {
                    (f.clock * 7.0).sin() * 3.0
                };
                let tip = Vector2::new(p.lamp.x, (p.lamp.y - 46.0 + bob).round());
                let ink = Color::from_rgba(0.16, 0.13, 0.2, 1.0);
                for (grow, c) in [(2.0, ink), (0.0, safe)] {
                    let pts = PackedVector2Array::from([
                        tip + Vector2::new(-9.0 - grow, -10.0 - grow),
                        tip + Vector2::new(9.0 + grow, -10.0 - grow),
                        tip + Vector2::new(0.0, grow * 1.5),
                    ]);
                    b.draw_colored_polygon(&pts, c);
                }
            }
            LampState::Capped { .. } => {}
        }
    }
}

/// Both layers, in the world.
pub struct SheetFx {
    before: Gd<GreatSheet>,
    behind: Gd<GreatSheet>,
    shows: bool,
}

impl SheetFx {
    pub fn new(root: &mut Gd<Node2D>) -> Self {
        let def = manifest(ENEMIES_MANIFEST).get("caretaker_sheet").cloned();
        let cloth = def.as_ref().and_then(|d| texture(&d.sheet));
        let rows = PIECES.map(|p| {
            let row = def.as_ref().and_then(|d| d.animations.get(p));
            row.map_or((0, 1), |a| (a.row as i32, a.frames as i32))
        });
        let mut layer = |before: bool| {
            let mut n = GreatSheet::new_alloc();
            // (Before everybody; behind them, but over what stands about.)
            n.set_z_index(if before {
                super::zone_view::z::FOREGROUND + 2
            } else {
                super::zone_view::z::PROPS
            });
            n.set_material(&super::lighting::soft_material());
            {
                let mut b = n.bind_mut();
                b.before = before;
                b.cloth = cloth.clone();
                b.rows = rows;
            }
            n.set_visible(false);
            root.add_child(&n);
            n
        };
        Self {
            before: layer(true),
            behind: layer(false),
            shows: false,
        }
    }

    /// `None`: nothing of it is to be seen.
    pub fn show(&mut self, f: Option<Frame>) {
        if f.is_none() && !self.shows {
            return;
        }
        self.shows = f.is_some();
        for n in [&mut self.before, &mut self.behind] {
            n.set_visible(f.is_some());
            n.bind_mut().frame = f.clone();
            n.queue_redraw();
        }
    }

    pub fn free(&mut self) {
        self.before.queue_free();
        self.behind.queue_free();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(sheet: Sheet) -> Frame {
        let pool = |x: f32, state| Pool {
            x,
            half: 72.0,
            high: 144.0,
            lamp: V2::new(x, 0.0),
            state,
        };
        let burns = LampState::Burning {
            left: 5.0,
            held: true,
        };
        Frame {
            sheet,
            span: (-344.0, 344.0),
            floor: 0.0,
            pools: vec![pool(-240.0, burns), pool(0.0, LampState::Cold)],
            warn: [1.0, 0.3, 0.2],
            clock: 0.0,
            calm: false,
            clear: false,
        }
    }

    #[test]
    fn it_comes_down_to_the_floor_and_never_onto_whoever_is_in_a_light() {
        let mut last = f32::MAX;
        for s in [Sheet::Up, Sheet::Falls] {
            for i in 0..=20 {
                let h = frame(s(i as f32 / 20.0)).hem();
                assert!(h <= last + 0.01, "{h}");
                last = h;
            }
        }
        assert_eq!(last, 0.0);
        let f = frame(Sheet::Falls(1.0));
        // Over a player in it, up on its ledges too; nowhere else.
        assert!(f.dome(-240.0) > 125.0 && f.dome(-240.0 + 50.0) > 100.0);
        assert_eq!(f.dome(-240.0 + 73.0), 0.0);
        assert_eq!(f.dome(0.0), 0.0, "that one is cold");
        assert_eq!(strips(&f).count(), 86);
    }
}
