//! What is drawn around a mini-boss (docs/MINIBOSSES.md): the marks of the danger to come, the same for
//! all, and what only one of them has (a thread, a planted banner, floating hands...), one file per
//! pair of biomes. Everything follows from the replicated state, on every client alike.
//!
//! Marks: warm, brightest at the edges, as wide as the danger, stronger as the blow comes near; the
//! colours are the telegraph's own (`logic/telegraph_look.rs`), so the colour-blind and high-contrast
//! settings hold here too.

mod deep;
mod early;
mod eaves;
mod middle;
pub mod pips;
mod swipe;

use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use super::sheet_sprite::SheetSprite;
use crate::logic::enemy_ai::EnemyBrain;
use crate::logic::enemy_ai::champion::{Danger, danger};
use crate::logic::enemy_ai::defs::Own;
use crate::logic::math::V2;

/// What a mini-boss's own drawing may use each frame.
pub struct Frame<'a> {
    pub b: &'a EnemyBrain,
    /// Where it stands (px in the world). The parent node stands there too.
    pub feet: V2,
    pub clock: f32,
    pub dt: f32,
    /// How far its wind-up is, 0..1 (1 while its blow is live).
    pub urgency: f32,
}

/// One mini-boss's own drawing. Nodes are children of the enemy's node: positions relative to its feet.
pub trait Extra {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>);
}

/// Most marks one move shows at once.
const MARKS: usize = 4;

pub struct MiniFx {
    fill: Vec<Gd<Polygon2D>>,
    edge: Vec<Gd<Line2D>>,
    /// The part of a mark that lies on the floor, bold: that is where one stands.
    floor: Vec<Gd<Line2D>>,
    swipe: swipe::Swipe,
    extra: Option<Box<dyn Extra>>,
}

pub fn rel(p: V2, feet: V2) -> Vector2 {
    Vector2::new(p.x - feet.x, p.y - feet.y)
}

fn circle(c: Vector2, r: f32) -> Vec<Vector2> {
    (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            c + Vector2::new(a.cos() * r, a.sin() * r)
        })
        .collect()
}

impl MiniFx {
    pub fn new(parent: &mut Gd<Node2D>, own: Own) -> Self {
        let mat = super::lighting::unshaded_material();
        let mut fill = Vec::new();
        let (mut edge, mut floor) = (Vec::new(), Vec::new());
        for _ in 0..MARKS {
            let mut p = Polygon2D::new_alloc();
            p.set_material(&mat);
            p.set_z_index(2);
            p.set_visible(false);
            parent.add_child(&p);
            fill.push(p);
            for lines in [&mut edge, &mut floor] {
                let mut l = Line2D::new_alloc();
                l.set_width(1.0);
                l.set_material(&mat);
                l.set_z_index(3);
                l.set_visible(false);
                parent.add_child(&l);
                lines.push(l);
            }
        }
        let swipe = swipe::Swipe::new(parent);
        let extra = early::extra(own, parent)
            .or_else(|| middle::extra(own, parent))
            .or_else(|| deep::extra(own, parent))
            .or_else(|| eaves::extra(own, parent));
        Self {
            fill,
            edge,
            floor,
            swipe,
            extra,
        }
    }

    /// Every frame. `color`: the telegraph's now.
    pub fn update(&mut self, f: &Frame, color: [f32; 3], body: Option<&mut SheetSprite>) {
        let marks = danger(f.b, f.feet);
        let [r, g, b] = color;
        for i in 0..MARKS {
            let shape = marks.get(i).map(|m| match *m {
                Danger::Box(r) => {
                    let (a, z) = (r.pos, r.pos + r.size);
                    let at = |x, y| rel(V2::new(x, y), f.feet);
                    vec![at(a.x, a.y), at(z.x, a.y), at(z.x, z.y), at(a.x, z.y)]
                }
                Danger::Circle(c, r) => circle(rel(c, f.feet), r),
                Danger::Spot(p) => {
                    let p = rel(p, f.feet);
                    [(-16.0, -6.0), (16.0, -6.0), (12.0, 0.0), (-12.0, 0.0)]
                        .map(|(x, y)| p + Vector2::new(x, y))
                        .to_vec()
                }
                Danger::Line(a, z) => vec![rel(a, f.feet), rel(z, f.feet)],
            });
            let line = matches!(marks.get(i), Some(Danger::Line(..)));
            let (p, l) = (&mut self.fill[i], &mut self.edge[i]);
            let ground = match (marks.get(i), &shape) {
                (Some(Danger::Box(_) | Danger::Spot(_)), Some(q)) => Some([q[3], q[2]]),
                _ => None,
            };
            let bold = &mut self.floor[i];
            bold.set_visible(ground.is_some());
            if let Some(ends) = ground {
                // (Its lower edge lies on the feet line, whichever way the box stands.)
                let up = Vector2::new(0.0, -1.0);
                bold.set_points(&PackedVector2Array::from(ends.map(|e| e + up)));
                bold.set_width(2.0 + f.urgency.floor());
                bold.set_default_color(Color::from_rgba(r, g, b, 0.6 + 0.4 * f.urgency));
            }
            l.set_visible(shape.is_some());
            p.set_visible(shape.is_some() && !line);
            let Some(pts) = shape else {
                continue;
            };
            let pts = PackedVector2Array::from(pts.as_slice());
            if !line {
                p.set_polygon(&pts);
                p.set_color(Color::from_rgba(r, g, b, 0.08 + 0.16 * f.urgency));
            }
            l.set_closed(!line);
            l.set_points(&pts);
            l.set_width(1.0 + f.urgency.floor() + f32::from(u8::from(line)));
            l.set_default_color(Color::from_rgba(r, g, b, 0.4 + 0.5 * f.urgency));
        }
        self.swipe.update(f, color);
        if let Some(x) = &mut self.extra {
            x.update(f, body);
        }
    }
}
