//! The Slackwater's water, drawn: one [`WaterBody`] per basin of the zone (`logic/tide.rs` has
//! the rules). Each basin is two custom-drawn nodes: a translucent fill **behind** the rock and
//! the characters, and a **front** view over them with a faint tint (what is under water reads
//! as submerged), the animated surface strip (`water_surface` in `props.json`; a drawn foam
//! line if the sheet is missing) and rising bubbles, many more while the tide turns.
//!
//! Only cells that look open are painted, so water never washes over rock. Nothing is
//! allocated per frame, and a view only redraws when what it shows changed: the fill when the
//! level moved half a pixel, the front a few times a second (every frame while the tide turns)
//! and only near the player. Bubbles and the ripple follow the graphics settings (particles,
//! ambient motion); the fill and the surface line are always drawn: they are information.

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::sheet_sprite::{PROPS_MANIFEST, manifest, texture};
use super::zone_view::z;
use crate::logic::math::{Rect, V2};
use crate::logic::tide::{self, Stage, Tide, Water};
use crate::logic::zone::{TILE, ZoneDef};

/// Water colours, shallow to deep, and the foam (the Slackwater palette, docs/ASSETS.md).
const SHALLOW: (f32, f32, f32) = (0.122, 0.322, 0.275);
const DEEP: (f32, f32, f32) = (0.055, 0.184, 0.165);
const FOAM: (f32, f32, f32) = (0.875, 0.961, 0.847);
/// With high contrast: a body of water told from the dark air by its brightness.
const CLEAR: (f32, f32, f32) = (0.20, 0.52, 0.56);
const BACK_ALPHA: f32 = 0.66;
const FRONT_ALPHA: f32 = 0.24;
/// A basin further than this from the player is neither redrawn nor heard.
const VIEW_X: f32 = 460.0;
const VIEW_Y: f32 = 320.0;
/// Sounds of a turning tide carry this far (px from the basin's edge).
const HEAR: f32 = 300.0;

/// An open stretch of one grid row inside a basin (px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub x0: f32,
    pub x1: f32,
}

/// The open stretches of every row a basin can fill, from its floor row up.
pub fn open_rows(zone: &ZoneDef, t: &Tide) -> Vec<Vec<Span>> {
    let floor_row = (t.floor_y / TILE).round() as i32 - 1;
    let rows = (t.high / TILE).ceil().max(1.0) as i32;
    let (c0, c1) = (
        (t.x / TILE).floor() as i32,
        ((t.x + t.w) / TILE).ceil() as i32,
    );
    (0..rows)
        .map(|r| {
            let y = floor_row - r;
            let mut out: Vec<Span> = Vec::new();
            for x in c0..c1 {
                if zone.looks_solid(x, y) {
                    continue;
                }
                let (a, b) = (
                    (x as f32 * TILE).max(t.x),
                    ((x + 1) as f32 * TILE).min(t.x + t.w),
                );
                match out.last_mut() {
                    Some(s) if (s.x1 - a).abs() < 0.01 => s.x1 = b,
                    _ => out.push(Span { x0: a, x1: b }),
                }
            }
            out
        })
        .collect()
}

fn mix(a: (f32, f32, f32), b: (f32, f32, f32), k: f32, alpha: f32) -> Color {
    let l = |p: f32, q: f32| p + (q - p) * k.clamp(0.0, 1.0);
    Color::from_rgba(l(a.0, b.0), l(a.1, b.1), l(a.2, b.2), alpha)
}

/// A sheet drawn frame by frame: texture, cell size, frames, fps, anchor y.
#[derive(Clone)]
struct Strip {
    tex: Gd<Texture2D>,
    cell: Vector2,
    frames: u32,
    fps: f32,
    row: u32,
    anchor_y: f32,
}

impl Strip {
    fn load(key: &str) -> Option<Self> {
        let m = manifest(PROPS_MANIFEST);
        let def = m.get(key)?;
        let anim = def.animations.values().next()?;
        Some(Self {
            tex: texture(&def.sheet)?,
            cell: Vector2::new(def.cell[0] as f32, def.cell[1] as f32),
            frames: anim.frames.max(1),
            fps: anim.fps.max(1.0),
            row: anim.row,
            anchor_y: def.anchor[1],
        })
    }

    fn src(&self, frame: u32) -> Rect2 {
        Rect2::new(
            Vector2::new(
                (frame % self.frames) as f32 * self.cell.x,
                self.row as f32 * self.cell.y,
            ),
            self.cell,
        )
    }
}

/// One of a basin's two views (behind / in front of the characters).
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct WaterView {
    base: Base<Node2D>,
    front: bool,
    floor_y: f32,
    high: f32,
    area: Rect,
    rows: std::rc::Rc<Vec<Vec<Span>>>,
    level: f32,
    clock: f64,
    /// Bubbles to draw now.
    bubbles: usize,
    /// The surface line ripples (Settings: ambient motion; it is drawn either way).
    ripple: bool,
    surface: Option<Strip>,
    bubble: Option<Strip>,
}

#[godot_api]
impl INode2D for WaterView {
    fn draw(&mut self) {
        if self.level < 1.0 {
            return;
        }
        let top = (self.floor_y - self.level).round();
        let rows = std::rc::Rc::clone(&self.rows);
        let (floor_y, high, front, clock) = (self.floor_y, self.high, self.front, self.clock);
        let alpha = if front { FRONT_ALPHA } else { BACK_ALPHA };
        let surface = self.surface.clone();
        let bubble = self.bubble.clone();
        let (area, n) = (self.area, self.bubbles);
        let swell = if self.ripple { clock } else { 0.0 };
        let clear = super::prefs::high_contrast();
        let mut b = self.base_mut();
        for (r, spans) in rows.iter().enumerate() {
            let bottom = floor_y - r as f32 * TILE;
            let y0 = (bottom - TILE).max(top);
            if y0 >= bottom {
                break;
            }
            // Deeper is darker (by the grid row, so the bands stand still as the level moves).
            let k = 1.0 - (r as f32 + 0.5) * TILE / high.max(TILE);
            let c = if clear {
                mix(CLEAR, SHALLOW, k * 0.5, alpha)
            } else {
                mix(SHALLOW, DEEP, k, alpha)
            };
            for s in spans {
                b.draw_rect(
                    Rect2::new(
                        Vector2::new(s.x0, y0),
                        Vector2::new(s.x1 - s.x0, bottom - y0),
                    ),
                    c,
                );
            }
        }
        if !front {
            return;
        }
        // Bubbles: each climbs its own column from the bed to the surface, over and over.
        for i in 0..n {
            let h = |k: u32| {
                f32::from(
                    (crate::logic::enemy_ai::defs::mix(i as u32 * 7 + k + area.pos.x as u32)
                        & 0xffff) as u16,
                ) / 65_536.0
            };
            let x = area.pos.x + 6.0 + h(1) * (area.size.x - 12.0).max(1.0);
            let speed = 22.0 + 26.0 * h(2);
            // (Over the basin's full height, so a moving surface only hides or frees bubbles.)
            let up = (clock * f64::from(speed) + f64::from(h(3) * high)).rem_euclid(f64::from(high))
                as f32;
            if floor_y - up < top + 5.0 {
                continue;
            }
            let (x, y) = (x + (up * 0.09 + h(4) * 6.0).sin() * 2.5, floor_y - up);
            let row = ((floor_y - y) / TILE) as usize;
            if !rows
                .get(row)
                .is_some_and(|v| v.iter().any(|s| x > s.x0 + 3.0 && x < s.x1 - 3.0))
            {
                continue;
            }
            match &bubble {
                Some(t) => {
                    // It grows as it climbs and pops (last frame) at the surface.
                    let left = floor_y - up - top;
                    let f = if left < 11.0 {
                        t.frames - 1
                    } else {
                        (up / high * t.frames as f32) as u32 % (t.frames - 1).max(1)
                    };
                    let at =
                        Vector2::new((x - t.cell.x / 2.0).round(), (y - t.cell.y / 2.0).round());
                    b.draw_texture_rect_region(&t.tex, Rect2::new(at, t.cell), t.src(f));
                }
                None => {
                    let d = if h(5) > 0.6 { 2.0 } else { 1.0 };
                    b.draw_rect(
                        Rect2::new(Vector2::new(x.round(), y.round()), Vector2::new(d, d)),
                        mix(FOAM, SHALLOW, 0.2, 0.7),
                    );
                }
            }
        }
        // The surface, tile by tile over the open cells of its row.
        let row = ((floor_y - top - 0.5) / TILE).max(0.0) as usize;
        let Some(spans) = rows.get(row) else {
            return;
        };
        for s in spans {
            match &surface {
                Some(t) => {
                    // (Unix time: far past u32 in frames.)
                    let f = ((swell * f64::from(t.fps)) as i64)
                        .rem_euclid(i64::from(t.frames.max(1))) as u32;
                    let mut x = s.x0;
                    while x < s.x1 {
                        let w = (s.x1 - x).min(t.cell.x);
                        let mut src = t.src(f);
                        src.size.x = w;
                        b.draw_texture_rect_region(
                            &t.tex,
                            Rect2::new(
                                Vector2::new(x, top - t.anchor_y),
                                Vector2::new(w, t.cell.y),
                            ),
                            src,
                        );
                        x += t.cell.x;
                    }
                }
                None => {
                    let foam = mix(FOAM, SHALLOW, 0.0, 0.85);
                    let under = mix(FOAM, SHALLOW, 0.55, 0.5);
                    let mut x = s.x0;
                    let f = (swell * 3.0) as i64;
                    while x < s.x1 {
                        let w = (s.x1 - x).min(8.0);
                        let up = ((x / 8.0) as i64 + f).rem_euclid(4) == 0;
                        let y = top - if up { 1.0 } else { 0.0 };
                        b.draw_rect(Rect2::new(Vector2::new(x, y), Vector2::new(w, 1.0)), foam);
                        b.draw_rect(
                            Rect2::new(Vector2::new(x, y + 1.0), Vector2::new(w, 1.0)),
                            under,
                        );
                        x += 8.0;
                    }
                }
            }
        }
    }
}

/// A basin in play.
pub struct WaterBody {
    pub tide: Tide,
    back: Gd<WaterView>,
    front: Gd<WaterView>,
    stage: Stage,
    /// What the views last drew: level (half px), animation step, high contrast.
    shown: (i32, i64, bool),
}

/// What a basin did this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Turn {
    /// The bell: it rises in a moment.
    Bell,
    /// The water starts to rise.
    Rise,
    /// It starts to ebb.
    Ebb,
}

impl WaterBody {
    /// Every basin of the zone, its views under `parent`.
    pub fn all(zone: &ZoneDef, parent: &mut Gd<Node2D>) -> Vec<Self> {
        let basins = tide::tides(zone);
        if basins.is_empty() {
            return Vec::new();
        }
        let surface = Strip::load("water_surface");
        let bubble = Strip::load("water_bubble");
        basins
            .into_iter()
            .map(|t| {
                let rows = std::rc::Rc::new(open_rows(zone, &t));
                let mut make = |front: bool| {
                    let mut v = WaterView::new_alloc();
                    v.set_name(if front { "WaterFront" } else { "WaterBack" });
                    // Behind the rock and everything that stands in it / over the characters.
                    v.set_z_index(if front {
                        z::FOREGROUND - 1
                    } else {
                        z::DECOR + 1
                    });
                    {
                        let mut b = v.bind_mut();
                        b.front = front;
                        b.floor_y = t.floor_y;
                        b.high = t.high;
                        b.area = t.area();
                        b.rows = std::rc::Rc::clone(&rows);
                        if front {
                            b.surface = surface.clone();
                            b.bubble = bubble.clone();
                        }
                    }
                    parent.add_child(&v);
                    v
                };
                let (back, front) = (make(false), make(true));
                Self {
                    tide: t,
                    back,
                    front,
                    stage: Stage::Still,
                    shown: (i32::MIN, i64::MIN, false),
                }
            })
            .collect()
    }

    fn gap(&self, p: V2) -> (f32, f32) {
        let a = self.tide.area();
        (
            (a.pos.x - p.x).max(p.x - a.pos.x - a.size.x).max(0.0),
            (a.pos.y - p.y).max(p.y - a.pos.y - a.size.y).max(0.0),
        )
    }

    /// Where the basin's sounds come from: the nearest point of its surface to `feet`.
    pub fn voice(&self, feet: V2, clock: f64, flood: f32) -> V2 {
        V2::new(
            feet.x.clamp(self.tide.x, self.tide.x + self.tide.w),
            self.tide.surface_y(clock, flood),
        )
    }

    /// Moves the water to the clock; reports a turn of the tide near the player.
    pub fn tick(&mut self, clock: f64, flood: f32, feet: V2, wide: bool) -> Option<Turn> {
        let level = self.tide.level(clock, flood);
        let stage = self.tide.stage(clock);
        let (dx, dy) = self.gap(feet);
        // --- Turns ---
        let before = std::mem::replace(&mut self.stage, stage);
        let turn = match (before, stage) {
            // (Not when the zone was just entered mid-stage.)
            (Stage::Still, _) => None,
            (a, b) if a == b => None,
            (_, Stage::Turning) => Some(Turn::Bell),
            (_, Stage::Rising) => Some(Turn::Rise),
            (_, Stage::Ebbing) => Some(Turn::Ebb),
            _ => None,
        }
        .filter(|_| dx < HEAR && dy < HEAR);
        // --- Views ---
        if !wide && (dx > VIEW_X || dy > VIEW_Y) {
            return turn;
        }
        let half = (level * 2.0).round() as i32;
        let lively = matches!(stage, Stage::Turning | Stage::Rising);
        let ambient = super::prefs::ambient();
        let step = if lively {
            (clock * 60.0) as i64
        } else if ambient {
            (clock * 10.0) as i64
        } else {
            0
        };
        let clear = super::prefs::high_contrast();
        if (half, clear) != (self.shown.0, self.shown.2) {
            let mut b = self.back.bind_mut();
            b.level = level;
            b.base_mut().queue_redraw();
        }
        if (half, step, clear) != self.shown {
            let few = ((self.tide.w / TILE) as usize / 5).clamp(1, 10);
            let mut f = self.front.bind_mut();
            f.level = level;
            f.clock = clock;
            // Bubbles follow the graphics settings; a pair always rises before a turn (the
            // warning for whoever plays without sound).
            let k = super::prefs::particles();
            let some = |n: usize| (n as f32 * k).round() as usize;
            f.bubbles = match (lively, ambient) {
                (true, true) => some(few * 5).max(2),
                (true, false) => 2,
                (false, true) => some(few),
                (false, false) => 0,
            };
            f.ripple = ambient;
            f.base_mut().queue_redraw();
            self.shown = (half, step, clear);
        }
        turn
    }

    pub fn water_at(&self, feet: V2, clock: f64, flood: f32) -> Water {
        self.tide.water_at(feet, clock, flood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_is_painted_over_open_cells_only() {
        let zone = ZoneDef::parse(
            "zone t\nname T\nbiome tide\nmap 0 0\nlegend t tide 8 1 3 12\ngrid\n\
             ##########\n\
             #........#\n\
             #........#\n\
             #..##....#\n\
             #.P##....#\n\
             #t.##....#\n\
             ##########\nend\n",
        )
        .unwrap();
        let t = tide::tides(&zone)[0];
        let rows = open_rows(&zone, &t);
        assert_eq!(rows.len(), 3);
        for r in &rows {
            assert_eq!(
                r,
                &vec![
                    Span { x0: 16.0, x1: 48.0 },
                    Span {
                        x0: 80.0,
                        x1: 144.0
                    }
                ],
                "around the pillar"
            );
        }
    }
}
