//! A mini-boss's blow as it lands: many boxes reach past what a sheet's cell can show, so the engine
//! draws them. A swipe is a handful of angular shards that fill the live `strike()` box, pointing away
//! from the body, bright at the edge that hits, dark round the outline; a burst all round is a flat
//! ring with teeth, as wide as it hurts. Both are gone in a blink ([`SHOWN`]) and come again while the
//! blow stays live, so what is drawn is what hurts.

use godot::classes::{Node2D, Polygon2D};
use godot::prelude::*;

use super::{Frame, rel};
use crate::logic::enemy_ai::champion;
use crate::logic::math::{Rect, V2};

/// One swipe is seen this long.
const SHOWN: f32 = 0.16;
/// A blow that stays live is drawn again this often.
const AGAIN: f32 = 0.34;
/// Teeth of a burst's ring.
const TEETH: usize = 20;

#[derive(Clone, Copy, PartialEq)]
enum Blow {
    /// Relative to the feet, and the way it goes (0: down).
    Box(Rect, i8),
    /// Middle relative to the feet, radius.
    Ring(V2, f32),
}

pub struct Swipe {
    /// Dark edge, body, bright tips.
    layers: [Gd<Polygon2D>; 3],
    shown: Option<Blow>,
    t: f32,
}

/// A convex piece.
type Piece = Vec<V2>;

impl Swipe {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mat = crate::nodes::lighting::unshaded_material();
        let layers = std::array::from_fn(|i| {
            let mut p = Polygon2D::new_alloc();
            p.set_material(&mat);
            p.set_z_index(4 + i as i32);
            p.set_visible(false);
            parent.add_child(&p);
            p
        });
        Self {
            layers,
            shown: None,
            t: 0.0,
        }
    }

    pub fn update(&mut self, f: &Frame, [r, g, b]: [f32; 3]) {
        let live = live(f);
        self.t += f.dt;
        match live {
            Some(l) if self.shown.is_none() || self.t >= AGAIN => {
                self.shown = Some(l);
                self.t = 0.0;
            }
            // (It moves with the body, as the box does.)
            Some(l) if self.t < SHOWN => self.shown = Some(l),
            None if self.t >= SHOWN => self.shown = None,
            _ => {}
        }
        let k = self.t / SHOWN;
        let shown = self.shown.filter(|_| k < 1.0);
        for l in &mut self.layers {
            l.set_visible(shown.is_some());
        }
        let Some(blow) = shown else {
            return;
        };
        let pieces = match blow {
            Blow::Box(b, dir) => shards(b, dir, k),
            Blow::Ring(c, radius) => ring(c, radius, k),
        };
        let light = |x: f32| x + (1.0 - x) * 0.72;
        let colors = [
            Color::from_rgb(0.11, 0.05, 0.1),
            Color::from_rgb(r, g, b),
            Color::from_rgb(light(r), light(g), light(b)),
        ];
        for ((l, p), c) in self.layers.iter_mut().zip(&pieces).zip(colors) {
            draw(l, p);
            l.set_color(c);
        }
    }
}

fn live(f: &Frame) -> Option<Blow> {
    if let Some((r, ..)) = f.b.strike(f.feet) {
        let r = Rect {
            pos: r.pos - f.feet,
            ..r
        };
        // (One as high as it is wide comes down from overhead.)
        let over = r.size.x > 44.0 && r.size.y > r.size.x * 0.9;
        return Some(Blow::Box(r, if over { 0 } else { f.b.facing }));
    }
    let (c, r) = champion::burst(f.b, f.feet)?;
    Some(Blow::Ring(c - f.feet, r))
}

fn draw(node: &mut Gd<Polygon2D>, pieces: &[Piece]) {
    let mut points = PackedVector2Array::new();
    let mut polygons = VarArray::new();
    for p in pieces {
        let from = points.len() as i32;
        for v in p {
            points.push(rel(*v, V2::ZERO));
        }
        let ids: PackedInt32Array = (from..from + p.len() as i32).collect();
        polygons.push(&ids.to_variant());
    }
    node.set_polygon(&points);
    node.set_polygons(&polygons);
}

/// The shards of a blow that fills `b`, `k` of the way through being seen: they shoot out to the edge
/// at once, then thin out from behind. A box that lies round the body has them on both sides.
fn shards(b: Rect, dir: i8, k: f32) -> [Vec<Piece>; 3] {
    if dir == 0 {
        // Down: the same lying on its side.
        let mut out = shards(Rect::new(b.pos.y, b.pos.x, b.size.y, b.size.x), 1, k);
        for p in out.iter_mut().flatten().flatten() {
            *p = V2::new(p.y, p.x);
        }
        return out;
    }
    let (left, right) = (b.pos.x, b.pos.x + b.size.x);
    let both = left < -8.0 && right > 8.0 && left.abs().min(right) > b.size.x * 0.3;
    let sides: &[(f32, f32)] = &if both {
        vec![(0.0, left), (0.0, right)]
    } else if dir < 0 {
        vec![(right, left)]
    } else {
        vec![(left, right)]
    };
    let rows = ((b.size.y / 9.0).round() as usize).clamp(2, 6);
    let h = b.size.y / rows as f32;
    let mut out: [Vec<Piece>; 3] = Default::default();
    for &(from, to) in sides {
        let len = to - from;
        for i in 0..rows {
            let y = b.pos.y + h * (i as f32 + 0.5);
            // Unlike each other: long, short, middling.
            let back = [0.05, 0.3, 0.16][i % 3] + 0.6 * k;
            let tip = to - len * [0.0, 0.03, 0.015][(i + 1) % 3];
            let tail = from + len * back.min(0.94);
            let half = h * 0.5 * (1.0 - 0.6 * k);
            let shoulder = tail + (tip - tail) * 0.68;
            // (A little askew, like a stroke.)
            let lean = h * 0.18;
            let shard = |g: f32| {
                let s = len.signum() * g;
                vec![
                    V2::new(tail - s, y + lean),
                    V2::new(shoulder, y - half - g),
                    V2::new(tip + s, y),
                    V2::new(shoulder - s * 2.0, y + half + g),
                ]
            };
            out[0].push(shard(1.0));
            out[1].push(shard(0.0));
            let edge = shoulder + (tip - shoulder) * 0.25;
            out[2].push(vec![
                V2::new(edge, y - half * 0.55),
                V2::new(tip, y),
                V2::new(edge, y + half * 0.55),
                V2::new(edge + (tip - edge) * 0.45, y),
            ]);
        }
    }
    out
}

/// A flat band at the rim of the burst, thinning outwards, with teeth that point away.
fn ring(c: V2, radius: f32, k: f32) -> [Vec<Piece>; 3] {
    let at = |a: f32, r: f32| c + V2::new(a.cos(), a.sin()) * r;
    let step = std::f32::consts::TAU / TEETH as f32;
    let thick = radius * 0.34 * (1.0 - k) + 1.5;
    let mut out: [Vec<Piece>; 3] = Default::default();
    for i in 0..TEETH {
        let a = i as f32 * step;
        let (mid, z) = (a + step * 0.5, a + step);
        let inner = radius - thick;
        // The band, a tooth inwards behind each piece.
        let deep = inner - thick * 0.5 * (1.0 - k);
        let band = |g: f32| {
            vec![
                at(a, inner - g),
                at(a, radius + g),
                at(mid, radius + g),
                at(z, radius + g),
                at(z, inner - g),
                at(mid, deep - g),
            ]
        };
        out[0].push(band(1.0));
        out[1].push(band(0.0));
        let bright = (thick * 0.4).max(1.0);
        out[2].push(vec![
            at(a, radius - 1.0),
            at(a, radius),
            at(mid, radius),
            at(z, radius),
            at(z, radius - 1.0),
            at(mid, radius - bright),
        ]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is drawn is what hurts: the shards reach every edge of the box and hardly past it.
    #[test]
    fn the_shards_fill_the_box_that_hits() {
        for (b, dir) in [
            (Rect::new(2.0, -16.0, 64.0, 16.0), 1),
            (Rect::new(-62.0, -56.0, 58.0, 56.0), -1),
            (Rect::new(4.0, -56.0, 58.0, 56.0), 0),
            (Rect::new(-52.0, -30.0, 104.0, 30.0), 1),
        ] {
            let points: Vec<V2> = shards(b, dir, 0.0)[1].concat();
            let min = |f: fn(&V2) -> f32| points.iter().map(f).fold(f32::MAX, f32::min);
            let max = |f: fn(&V2) -> f32| points.iter().map(f).fold(f32::MIN, f32::max);
            let ends = b.pos + b.size;
            assert!((min(|p| p.x) - b.pos.x).abs() < b.size.x * 0.06, "{b:?}");
            assert!((max(|p| p.x) - ends.x).abs() < b.size.x * 0.06, "{b:?}");
            assert!((min(|p| p.y) - b.pos.y).abs() < b.size.y * 0.08, "{b:?}");
            assert!((max(|p| p.y) - ends.y).abs() < 2.0, "{b:?}");
        }
    }
}
