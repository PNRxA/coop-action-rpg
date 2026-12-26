//! The Plumbless' hollows, drawn: one [`HollowBody`] per hollow of the zone (`logic/weight.rs`
//! has the rules), made of two custom-drawn nodes behind the characters.
//!
//! - The **bounds**: a faint veil over the open cells and a dotted edge. Light: round dots, far
//!   apart. Heavy: short dashes, close together. Before a turn they tremble. Always drawn: they are
//!   information.
//! - The **motes**: single grains that drift slowly *up* while it is light and stream *down* as
//!   strokes while it is heavy; before a turn they stand still. Their number follows the graphics
//!   settings (particles, ambient motion).
//!
//! So what it is can be told by movement and by shape, never by colour alone, and nothing flashes.
//! Nothing is allocated per frame, a hollow far from the player isn't touched, and the bounds are
//! only redrawn when what they show changes.

use godot::classes::{INode2D, Node2D};
use godot::prelude::*;

use super::zone_view::z;
use crate::logic::enemy_ai::defs::mix;
use crate::logic::math::{Rect, V2};
use crate::logic::weight::{HEAVY, Hollow, LIGHT, Pull, Stage, Tilt};
use crate::logic::zone::{TILE, ZoneDef};

/// Pale starlight, the lilac of the lit edges and the deep plum of the dusk (docs/PLUMBLESS.md).
const STAR: (f32, f32, f32) = (0.96, 0.93, 0.82);
const LILAC: (f32, f32, f32) = (0.76, 0.70, 0.90);
const PLUM: (f32, f32, f32) = (0.08, 0.04, 0.12);
/// A hollow further than this from the player is neither redrawn nor heard.
const VIEW_X: f32 = 460.0;
const VIEW_Y: f32 = 320.0;
const HEAR: f32 = 260.0;
/// Speeds of the motes (px/s, down is positive), and tiles of hollow per mote.
const DRIFT: f64 = -15.0;
const STREAM: f64 = 150.0;
const TILES_PER_MOTE: f32 = 9.0;
const MOST_MOTES: f32 = 72.0;
/// From one dot of the edge to the next.
const DOT_GAP: f32 = 8.0;

fn tint(c: (f32, f32, f32), a: f32) -> Color {
    Color::from_rgba(c.0, c.1, c.2, a)
}

/// -1 = light, 0 = ordinary, 1 = heavy.
fn pull_of(weight: f32) -> f32 {
    if weight < 1.0 {
        (weight - 1.0) / (1.0 - LIGHT)
    } else {
        (weight - 1.0) / (HEAVY - 1.0)
    }
}

/// The open cells of a hollow.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    open: Vec<bool>,
}

impl Ground {
    pub fn new(zone: &ZoneDef, area: Rect) -> Self {
        let (x0, y0) = (
            (area.pos.x / TILE).round() as i32,
            (area.pos.y / TILE).round() as i32,
        );
        let (w, h) = (
            (area.size.x / TILE).round().max(1.0) as usize,
            (area.size.y / TILE).round().max(1.0) as usize,
        );
        let cells = (0..h).flat_map(|y| (0..w).map(move |x| (x as i32, y as i32)));
        Self {
            x0,
            y0,
            w,
            h,
            open: cells
                .map(|(x, y)| !zone.looks_solid(x0 + x, y0 + y))
                .collect(),
        }
    }

    fn open(&self, x: f32, y: f32) -> bool {
        let (cx, cy) = (
            (x / TILE).floor() as i32 - self.x0,
            (y / TILE).floor() as i32 - self.y0,
        );
        cx >= 0
            && cy >= 0
            && (cx as usize) < self.w
            && (cy as usize) < self.h
            && self.open[cy as usize * self.w + cx as usize]
    }

    /// Runs of open cells, row by row (px).
    fn runs(&self) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        for y in 0..self.h {
            let mut x = 0;
            while x < self.w {
                let from = x;
                while x < self.w && self.open[y * self.w + x] {
                    x += 1;
                }
                if x > from {
                    out.push(Rect::new(
                        (self.x0 + from as i32) as f32 * TILE,
                        (self.y0 + y as i32) as f32 * TILE,
                        (x - from) as f32 * TILE,
                        TILE,
                    ));
                }
                x += 1;
            }
        }
        out
    }

    /// The dots of the edge, where it runs through the open: (place, along a side).
    fn dots(&self, area: Rect) -> Vec<(Vector2, bool)> {
        let (x0, y0) = (area.pos.x, area.pos.y);
        let (x1, y1) = (x0 + area.size.x, y0 + area.size.y);
        let mut out = Vec::new();
        let mut x = x0 + DOT_GAP / 2.0;
        while x < x1 {
            for (y, inside) in [(y0, y0 + 2.0), (y1 - 1.0, y1 - 2.0)] {
                if self.open(x, inside) {
                    out.push((Vector2::new(x, y), false));
                }
            }
            x += DOT_GAP;
        }
        let mut y = y0 + DOT_GAP / 2.0;
        while y < y1 {
            for (x, inside) in [(x0, x0 + 2.0), (x1 - 1.0, x1 - 2.0)] {
                if self.open(inside, y) {
                    out.push((Vector2::new(x, y), true));
                }
            }
            y += DOT_GAP;
        }
        out
    }
}

/// The veil and the dotted edge.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct HollowBounds {
    base: Base<Node2D>,
    runs: Vec<Rect>,
    dots: Vec<(Vector2, bool)>,
    /// -1 light .. 1 heavy.
    pull: f32,
    /// A boss's: which way each side pulls.
    tilt: Option<Tilt>,
    /// The two sides run into each other over so many px, if they do (the landing: its middle is a face).
    soft: Option<f32>,
    /// Trembling: the step of it (0: still, [`TURNING`]: about to turn, without trembling).
    shake: i64,
    /// High contrast: a brighter, thicker edge.
    clear: bool,
}

/// `r`, beside the line at `x`, in upright pieces: how much each has of what lies `over` px away from the line.
fn fading(r: Rect, x: f32, over: f32, mut each: impl FnMut(Rect, f32)) {
    const STEP: f32 = 8.0;
    let (from, to) = (r.pos.x, r.pos.x + r.size.x);
    let mut at = from;
    while at < to {
        // (All that is far enough away is one piece.)
        let end = if at >= x + over {
            to
        } else if at < x - over {
            (x - over).min(to)
        } else {
            (((at / STEP).floor() + 1.0) * STEP).min(to)
        };
        let k = (((at + end) / 2.0 - x).abs() / over).min(1.0);
        let part = Rect::new(at, r.pos.y, end - at, r.size.y);
        each(part, k * k * (3.0 - 2.0 * k));
        at = end;
    }
}

/// About to turn, for whoever wants nothing to shiver: the edge stands thick and bright.
const TURNING: i64 = -1;

#[godot_api]
impl INode2D for HollowBounds {
    fn draw(&mut self) {
        let runs = std::mem::take(&mut self.runs);
        let dots = std::mem::take(&mut self.dots);
        let (shake, pull, tilt, clear) = (self.shake, self.pull, self.tilt, self.clear);
        let soft = self.soft;
        let thick = f32::from(clear || shake == TURNING);
        let pull_at = |x: f32| tilt.map_or(pull, |t| pull_of(t.weight_at(x)));
        let mut b = self.base_mut();
        let mut veil = |r: &Rect, k: f32| {
            let c = if k > 0.0 {
                tint(PLUM, 0.30 * k)
            } else {
                tint(LILAC, 0.07 * -k)
            };
            let at = Vector2::new(r.pos.x, r.pos.y);
            b.draw_rect(Rect2::new(at, Vector2::new(r.size.x, r.size.y)), c);
        };
        for r in &runs {
            // (A tipped arena is dark on its heavy side only, from the boss's feet on.)
            match tilt {
                Some(t) => t.cut(*r).for_each(|(part, w)| match soft {
                    Some(over) => {
                        fading(part, t.x, over, |part, k| veil(&part, pull_of(w) * k));
                    }
                    None => veil(&part, pull_of(w)),
                }),
                None => veil(r, pull),
            }
        }
        for (i, (at, side)) in dots.iter().enumerate() {
            let k = pull_at(at.x);
            if k < 0.0 && i % 2 == 1 {
                continue;
            }
            // Light: a dot. Heavy: a dash along the edge.
            let long = 2.0 + 4.0 * k.max(0.0).round();
            let size = if *side {
                Vector2::new(1.0 + f32::from(k < 0.0) + thick, long)
            } else {
                Vector2::new(long, 1.0 + f32::from(k < 0.0) + thick)
            };
            let off = if shake <= 0 {
                Vector2::ZERO
            } else {
                let r = mix(i as u32 * 5 + shake as u32) % 3;
                Vector2::new(r as f32 - 1.0, 0.0)
            };
            // (A boss's fades in with the tilt.)
            let least = if tilt.is_some() { 0.0 } else { 0.8 };
            let strength = if thick > 0.0 { 1.0 } else { 0.62 };
            let c = tint(STAR, strength * k.abs().max(least));
            b.draw_rect(Rect2::new((*at - size / 2.0 + off).round(), size), c);
        }
        drop(b);
        self.runs = runs;
        self.dots = dots;
    }
}

/// The motes.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct HollowMotes {
    base: Base<Node2D>,
    area: Rect,
    ground: Option<Ground>,
    count: usize,
    /// How far everything has drifted (px, down positive), on the light and on the heavy side of
    /// a boss's hollow; one and the same otherwise.
    flow: [f64; 2],
    pull: f32,
    tilt: Option<Tilt>,
    /// The part of the world worth drawing in.
    view: Rect,
}

#[godot_api]
impl INode2D for HollowMotes {
    fn draw(&mut self) {
        let Some(ground) = self.ground.take() else {
            return;
        };
        let (a, view, flow, count) = (self.area, self.view, self.flow, self.count);
        let (pull, tilt) = (self.pull, self.tilt);
        let mut b = self.base_mut();
        for i in 0..count {
            let h = |k: u32| (mix(i as u32 * 11 + k + a.pos.x as u32) & 0xffff) as f32 / 65_536.0;
            let x = (a.pos.x + 3.0 + h(1) * (a.size.x - 6.0).max(1.0)).round();
            if x < view.pos.x || x > view.pos.x + view.size.x {
                continue;
            }
            let k = tilt.map_or(pull, |t| pull_of(t.weight_at(x)));
            if k.abs() < 0.05 {
                continue;
            }
            let f = flow[usize::from(k > 0.0)] * f64::from(0.6 + 0.8 * h(2));
            let tall = f64::from(a.size.y);
            let y = a.pos.y + (f64::from(h(3)) * tall + f).rem_euclid(tall) as f32;
            if y < view.pos.y || y > view.pos.y + view.size.y || !ground.open(x, y) {
                continue;
            }
            // Faint near the ends of its way, so none pops up or vanishes at the edge.
            let ends = ((y - a.pos.y).min(a.pos.y + a.size.y - y) / 14.0).clamp(0.15, 1.0);
            let alpha = (0.35 + 0.5 * h(4)) * ends;
            let (size, c) = if k > 0.0 {
                let long = 2.0 + (4.0 + 5.0 * h(5)) * k;
                (Vector2::new(1.0, long.round()), tint(LILAC, alpha))
            } else {
                let d = if h(5) > 0.7 { 2.0 } else { 1.0 };
                (Vector2::new(d, d), tint(STAR, alpha))
            };
            b.draw_rect(Rect2::new(Vector2::new(x, y.round()), size), c);
        }
        drop(b);
        self.ground = Some(ground);
    }
}

/// What a turning hollow did this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// The chime: it turns in a moment.
    Warn,
    Light,
    Heavy,
}

/// A hollow in play.
pub struct HollowBody {
    pub hollow: Hollow,
    bounds: Gd<HollowBounds>,
    motes: Gd<HollowMotes>,
    stage: Option<Stage>,
    clock: f64,
    /// What the bounds and the motes last drew.
    shown: (i32, i32, i64, bool),
    step: i64,
}

impl HollowBody {
    /// Every hollow of the zone, its nodes under `parent`.
    pub fn all(zone: &ZoneDef, parent: &mut Gd<Node2D>) -> Vec<Self> {
        crate::logic::weight::hollows(zone)
            .into_iter()
            .map(|hollow| {
                let ground = Ground::new(zone, hollow.area);
                let mut bounds = HollowBounds::new_alloc();
                bounds.set_name("HollowBounds");
                bounds.set_z_index(z::DECOR + 1);
                {
                    let mut b = bounds.bind_mut();
                    b.soft = coop_sim::giant::is_landing(&zone.id).then_some(220.0);
                    b.runs = ground.runs();
                    b.dots = ground.dots(hollow.area);
                }
                parent.add_child(&bounds);
                let mut motes = HollowMotes::new_alloc();
                motes.set_name("HollowMotes");
                motes.set_z_index(z::DECOR + 2);
                motes.set_material(&super::lighting::unshaded_material());
                {
                    let mut m = motes.bind_mut();
                    m.area = hollow.area;
                    m.ground = Some(ground);
                }
                parent.add_child(&motes);
                Self {
                    hollow,
                    bounds,
                    motes,
                    stage: None,
                    clock: 0.0,
                    shown: (i32::MIN, 0, 0, false),
                    step: i64::MIN,
                }
            })
            .collect()
    }

    fn gap(&self, p: V2) -> (f32, f32) {
        let a = &self.hollow.area;
        (
            (a.pos.x - p.x).max(p.x - a.pos.x - a.size.x).max(0.0),
            (a.pos.y - p.y).max(p.y - a.pos.y - a.size.y).max(0.0),
        )
    }

    /// The point of the hollow nearest to `p` (where its chime comes from without a prop).
    pub fn voice(&self, p: V2) -> V2 {
        self.hollow.closest(p)
    }

    /// Follows the clock (a boss's hollow: the tilt); reports a turn near the player.
    pub fn tick(&mut self, clock: f64, tilt: Option<Tilt>, feet: V2, wide: bool) -> Option<Turn> {
        let dt = (clock - std::mem::replace(&mut self.clock, clock)).clamp(0.0, 0.1);
        let stage = self.hollow.stage(clock, tilt);
        let (dx, dy) = self.gap(feet);
        let turn = match (self.stage.replace(stage), stage) {
            // (Not when the zone was just entered; a boss roars for itself.)
            (None, _) => None,
            (Some(a), b) if a == b || !self.hollow.turns() => None,
            (_, Stage::LightWarn | Stage::HeavyWarn) => Some(Turn::Warn),
            (_, Stage::Light) => Some(Turn::Light),
            (_, Stage::Heavy) => Some(Turn::Heavy),
        }
        .filter(|_| dx < HEAR && dy < HEAR);
        if !wide && (dx > VIEW_X || dy > VIEW_Y) {
            return turn;
        }
        let scale = self.hollow.pull == Pull::Scale;
        let tilt = tilt.filter(|t| scale && t.amount.abs() > 0.01);
        let pull = if scale {
            0.0
        } else {
            pull_of(self.hollow.weight(feet.x, clock, None))
        };
        let warn = matches!(stage, Stage::LightWarn | Stage::HeavyWarn);
        // --- The edge: when what it shows changes, trembling a dozen times a second ---
        let ambient = super::prefs::ambient();
        let shake = match warn {
            false => 0,
            true if super::prefs::shake_scale() <= 0.0 => TURNING,
            true => 1 + (clock * 12.0) as i64,
        };
        let clear = super::prefs::high_contrast();
        let (lean, at) = tilt.map_or((0.0, 0.0), |t| (t.amount, t.x));
        let shown = (
            ((pull + lean * 2.0) * 24.0).round() as i32,
            (at / 8.0) as i32,
            shake,
            clear,
        );
        if shown != self.shown {
            self.shown = shown;
            let mut b = self.bounds.bind_mut();
            b.pull = pull;
            b.tilt = tilt;
            b.shake = shake;
            b.clear = clear;
            b.base_mut().set_visible(!scale || tilt.is_some());
            b.base_mut().queue_redraw();
        }
        // --- The motes: at every frame while they stream, less often while they drift ---
        let speed = |k: f32| {
            if warn {
                0.0
            } else if k > 0.0 {
                STREAM * f64::from(k)
            } else {
                DRIFT * f64::from(-k)
            }
        };
        let k = if scale { 1.0 } else { pull };
        let mut m = self.motes.bind_mut();
        if ambient {
            // (A turning one has one flow: it slows, stops and falls, nothing jumps.)
            m.flow = if scale {
                [m.flow[0] + DRIFT * dt, m.flow[1] + STREAM * dt]
            } else {
                [m.flow[0] + speed(k) * dt; 2]
            };
        }
        let step = (clock * if k > 0.0 { 60.0 } else { 20.0 }) as i64;
        if step != self.step {
            self.step = step;
            let a = self.hollow.area;
            let many =
                (a.size.x * a.size.y / (TILE * TILE) / TILES_PER_MOTE).clamp(4.0, MOST_MOTES);
            m.count = (many * super::prefs::particles()).round() as usize;
            if scale && tilt.is_none() {
                m.count = 0;
            }
            m.pull = pull;
            m.tilt = tilt;
            m.view = if wide {
                a
            } else {
                Rect::new(feet.x - VIEW_X, feet.y - VIEW_Y, VIEW_X * 2.0, VIEW_Y * 2.0)
            };
            m.base_mut().queue_redraw();
        }
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sides_of_the_landing_run_into_each_other() {
        let mut parts = Vec::new();
        fading(Rect::new(500.0, 0.0, 900.0, 16.0), 500.0, 220.0, |r, k| {
            parts.push((r, k));
        });
        assert_eq!(parts[0].0.pos.x, 500.0);
        assert!(parts[0].1 < 0.01 && parts.last().unwrap().1 == 1.0);
        for w in parts.windows(2) {
            assert_eq!(w[0].0.pos.x + w[0].0.size.x, w[1].0.pos.x);
            assert!((0.0..0.08).contains(&(w[1].1 - w[0].1)));
        }
        let wide: f32 = parts.iter().map(|p| p.0.size.x).sum();
        assert_eq!(wide, 900.0);
    }

    #[test]
    fn the_edge_runs_through_the_open_only() {
        let zone = ZoneDef::parse(
            "zone t\nname T\nbiome dusk\nmap 0 0\nlegend h hollow 6 3 light\ngrid\n\
             ##########\n\
             #........#\n\
             #..##....#\n\
             #..##....#\n\
             #hP##....#\n\
             ##########\nend\n",
        )
        .unwrap();
        let h = crate::logic::weight::hollows(&zone)[0];
        let g = Ground::new(&zone, h.area);
        // Two cells left of the pillar, two right of it, three rows.
        assert_eq!(g.runs().len(), 6);
        let dots = g.dots(h.area);
        assert!(!dots.is_empty());
        for (at, _) in &dots {
            let inside = at.x > 48.0 && at.x < 80.0;
            assert!(!inside, "a dot on the pillar at {at:?}");
        }
        // The sides are dotted too, where there is no wall right behind them.
        assert!(dots.iter().any(|(_, side)| *side));
    }

    #[test]
    fn pull_goes_from_light_to_heavy() {
        assert!((pull_of(LIGHT) + 1.0).abs() < 1e-5);
        assert_eq!(pull_of(1.0), 0.0);
        assert!((pull_of(HEAVY) - 1.0).abs() < 1e-5);
    }
}
