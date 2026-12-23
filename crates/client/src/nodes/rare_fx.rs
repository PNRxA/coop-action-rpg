//! The glint of a rare foe (docs/MINIBOSSES.md): a tiny four-pointed star that runs over it every few
//! seconds, bright in any light, so that who looks closely finds it. (Its sound is played by
//! `game/minis/deep.rs`, which knows how far away we are.)

use godot::classes::{Node2D, Polygon2D};
use godot::prelude::*;

use crate::logic::enemy_ai::{EnemyBrain, rare};
use crate::logic::math::V2;

/// Seconds between two glints, and how long one lasts.
const EVERY: f32 = 3.0;
const LASTS: f32 = 0.55;
const POINT: f32 = 5.0;

pub struct RareFx {
    star: Gd<Polygon2D>,
    t: f32,
    n: u32,
}

impl RareFx {
    pub fn new(parent: &mut Gd<Node2D>, seed: u32) -> Self {
        let mut star = Polygon2D::new_alloc();
        let pts: PackedVector2Array = (0..8)
            .map(|i| {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let r = if i % 2 == 0 { POINT } else { 1.2 };
                Vector2::new(a.cos() * r, a.sin() * r)
            })
            .collect();
        star.set_polygon(&pts);
        star.set_color(Color::from_rgba8(255, 246, 214, 255));
        star.set_material(&super::lighting::unshaded_material());
        star.set_z_index(4);
        star.set_visible(false);
        parent.add_child(&star);
        Self {
            star,
            t: (seed % 7) as f32 * 0.4,
            n: seed,
        }
    }

    pub fn update(&mut self, b: &EnemyBrain, dt: f32) {
        self.t += dt;
        if self.t >= EVERY {
            self.t -= EVERY;
            self.n = self.n.wrapping_add(1);
        }
        let on = self.t < LASTS && b.alive() && !rare::gone(b);
        self.star.set_visible(on);
        if !on {
            return;
        }
        // Grows and shrinks once, somewhere else on it each time.
        let k = (self.t / LASTS * std::f32::consts::PI).sin();
        let size: V2 = b.size();
        let side = [0.3, -0.25, 0.05][self.n as usize % 3];
        let up = [0.85, 0.6, 0.35][self.n as usize % 3];
        self.star
            .set_position(Vector2::new(size.x * side, -size.y * up).round());
        self.star.set_scale(Vector2::new(k, k));
    }
}
