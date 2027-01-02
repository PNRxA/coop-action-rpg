//! Godot classes. These stay thin: input, physics calls, scene-tree plumbing and rendering.
//! Game rules live in [`crate::logic`].

pub mod ability_hud;
pub mod appearance_rig;
pub mod atmosphere;
pub mod audio;
pub mod banners;
pub mod bead_line;
pub mod bestiary_stage;
pub mod boss_hud;
pub mod camera;
pub mod captions;
pub mod chart_hud;
pub mod combat_hud;
pub mod companion;
pub mod daylight;
pub mod dev_input;
pub mod dialogue_box;
pub mod display;
pub mod duel_hud;
pub mod enemy;
pub mod fx;
pub mod game;
pub mod giant_view;
pub mod glow_hud;
pub mod glyphs;
pub mod great_sheet;
pub mod hands;
pub mod haul_view;
pub mod hollow;
pub mod hud;
pub mod input_script;
pub mod kit_fx;
pub mod lamp_view;
pub mod lighting;
pub mod long_list;
pub mod loot_visuals;
pub mod magic_fx;
pub mod mini_fx;
pub mod monkey;
pub mod morning;
pub mod music_fx;
pub mod music_hud;
pub mod music_input;
pub mod music_voices;
pub mod nameplate;
pub mod notices;
pub mod osk;
pub mod outline;
pub mod perf;
pub mod photo;
pub mod player;
pub mod prefs;
pub mod projectiles;
pub mod props;
pub mod quest_hud;
pub mod quiver_hud;
pub mod ranged_fx;
pub mod rare_fx;
pub mod remote_player;
pub mod sheet_sprite;
pub mod skill_toast;
pub mod sound_signs;
pub mod speech;
pub mod theme;
pub mod title_fx;
mod ui;
pub mod ui_check;
pub mod water;
pub mod weather;
pub mod world_map;
pub mod zone_events;
pub mod zone_view;

use coop_protocol::Rgba8;
use godot::prelude::*;

use crate::logic::math::V2;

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

/// The user arguments this game was started with.
pub(crate) fn args() -> Vec<String> {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    args.as_slice().iter().map(|a| a.to_string()).collect()
}

/// Was this user argument given on the command line?
pub(crate) fn arg_given(name: &str) -> bool {
    arg_value(name).is_some()
}

/// The value of `--name=value` (empty for a bare `--name`).
pub(crate) fn arg_value(name: &str) -> Option<String> {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    args.as_slice().iter().find_map(|a| {
        let a = a.to_string();
        let rest = a.strip_prefix(name)?;
        (rest.is_empty() || rest.starts_with('=')).then(|| rest.trim_start_matches('=').to_owned())
    })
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
    /// Dust in a light (`daylight.rs`): only players stand on it.
    pub const DUST: u32 = 1 << 3;
}
