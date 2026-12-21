//! Godot classes. These stay thin: input, physics calls, scene-tree plumbing and rendering.
//! Game rules live in [`crate::logic`].

pub mod appearance_rig;
pub mod audio;
pub mod camera;
pub mod combat_hud;
pub mod enemy;
pub mod fx;
pub mod game;
pub mod hud;
pub mod loot_visuals;
pub mod player;
pub mod remote_player;
pub mod theme;
mod ui;

use coop_protocol::Rgba8;
use godot::prelude::*;

use crate::logic::math::{Rect, V2};

pub(crate) fn gv(v: V2) -> Vector2 {
    Vector2::new(v.x, v.y)
}

pub(crate) fn lv(v: Vector2) -> V2 {
    V2::new(v.x, v.y)
}

pub(crate) fn color(c: Rgba8) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

/// Polygon points for an `[x, y, w, h]` rectangle.
pub(crate) fn rect_points(r: [f32; 4]) -> PackedVector2Array {
    let [x, y, w, h] = r;
    [
        Vector2::new(x, y),
        Vector2::new(x + w, y),
        Vector2::new(x + w, y + h),
        Vector2::new(x, y + h),
    ]
    .into_iter()
    .collect()
}

pub(crate) fn rect_arr(r: Rect) -> [f32; 4] {
    [r.pos.x, r.pos.y, r.size.x, r.size.y]
}

/// Seconds since engine start (monotonic), for interpolation timestamps.
pub(crate) fn now_secs() -> f64 {
    godot::classes::Time::singleton().get_ticks_usec() as f64 / 1_000_000.0
}

/// Physics layers (bit values).
pub(crate) mod layers {
    pub const WORLD: u32 = 1;
    pub const PLAYERS: u32 = 1 << 1;
    pub const ENEMIES: u32 = 1 << 2;
}
