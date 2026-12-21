//! `KitFx`: draws everything the ability layer puts in the world — projectiles, areas, telegraph
//! and pulse rings, lure decoys, Hearthmend channels, shells and status icons over players and
//! enemies — from a plain [`KitFrame`] the game fills every tick (immediate-mode `_draw`).

use std::collections::HashMap;
use std::f32::consts::TAU;

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::gv;
use crate::logic::kit::status::mask_statuses;
use crate::logic::math::V2;

#[derive(Debug, Clone, Copy)]
pub struct FxShot {
    pub pos: V2,
    /// Flight direction (velocity): the effect sheet is turned along it.
    pub dir: V2,
    pub radius: f32,
    pub color: Color,
    /// Spinning blade (boomerang) instead of a glowing ball.
    pub blade: bool,
    pub age: f32,
    /// The ability's own effect sheet (`assets/vfx/<art>.png`), drawn instead of the shapes.
    pub art: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct FxArea {
    pub center: V2,
    pub radius: f32,
    /// Box-shaped (flurries, lunges): half extents.
    pub half: Option<V2>,
    /// 0..1 through its life.
    pub frac: f32,
    pub color: Color,
    /// Lingering cloud (soft puffs) rather than a burst.
    pub cloud: bool,
    /// Seconds since it started (effect sheet frames).
    pub age: f32,
    pub art: Option<&'static str>,
}

/// An ability's own effect sheet: (sheet key in `assets/vfx/vfx.json`, cell, frames, fps).
/// The Galewell abilities have one; the rest draw the generic shapes of their kind.
pub const ABILITY_ART: [(&str, &str, [f32; 2], u32, f32); 3] = [
    ("gale_lance", "ability_gale_lance", [32.0, 16.0], 4, 14.0),
    (
        "sough_vortex",
        "ability_sough_vortex",
        [48.0, 48.0],
        6,
        10.0,
    ),
    (
        "updraft_whirl",
        "ability_updraft_whirl",
        [48.0, 48.0],
        6,
        14.0,
    ),
];

/// The effect sheet of ability `id`, if it has its own.
pub fn ability_art(id: &str) -> Option<&'static str> {
    ABILITY_ART.iter().find(|a| a.0 == id).map(|a| a.1)
}

fn art_info(key: &str) -> Option<([f32; 2], u32, f32)> {
    ABILITY_ART
        .iter()
        .find(|a| a.1 == key)
        .map(|a| (a.2, a.3, a.4))
}

#[derive(Debug, Clone, Copy)]
pub struct FxRing {
    pub pos: V2,
    pub radius: f32,
    /// 0..1: telegraphs shrink in, pulses grow out.
    pub frac: f32,
    pub color: Color,
    pub inward: bool,
}

/// Everything to draw this frame.
#[derive(Debug, Clone, Default)]
pub struct KitFrame {
    pub shots: Vec<FxShot>,
    pub areas: Vec<FxArea>,
    pub rings: Vec<FxRing>,
    /// Decoy position, seconds left, pull radius.
    pub decoys: Vec<(V2, f32, f32)>,
    /// Above-head anchor and status mask (players and enemies).
    pub statuses: Vec<(V2, u16)>,
    /// Hearthmend channels: feet and progress.
    pub channels: Vec<(V2, f32)>,
    /// Players wrapped in a shell (Shielded): chest position.
    pub shells: Vec<V2>,
    pub time: f32,
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct KitFx {
    base: Base<Node2D>,
    frame: KitFrame,
    icons: HashMap<u8, Option<Gd<Texture2D>>>,
    sheets: HashMap<&'static str, Option<Gd<Texture2D>>>,
}

fn c(c: Color, a: f32) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a * a)
}

impl KitFx {
    pub fn set_frame(&mut self, f: KitFrame) {
        self.frame = f;
        self.base_mut().queue_redraw();
    }

    fn sheet(&mut self, key: &'static str) -> Option<Gd<Texture2D>> {
        self.sheets
            .entry(key)
            .or_insert_with(|| super::theme::texture(&format!("res://assets/vfx/{key}.png")))
            .clone()
    }

    fn icon(&mut self, num: u8, key: &str) -> Option<Gd<Texture2D>> {
        self.icons
            .entry(num)
            .or_insert_with(|| super::theme::icon_by_key(key))
            .clone()
    }
}

#[godot_api]
impl INode2D for KitFx {
    fn ready(&mut self) {
        self.base_mut().set_z_index(40);
        // Ability effects and status marks are emissive under the lighting model.
        self.base_mut()
            .set_material(&super::lighting::unshaded_material());
    }

    fn draw(&mut self) {
        let f = std::mem::take(&mut self.frame);
        let t = f.time;
        // Status icons need `&mut self` for the cache: collect first.
        let mut icons = Vec::new();
        for (pos, mask) in &f.statuses {
            let defs: Vec<_> = mask_statuses(*mask).collect();
            let n = defs.len() as f32;
            for (i, d) in defs.into_iter().enumerate() {
                let x = pos.x + (i as f32 - (n - 1.0) / 2.0) * 11.0;
                let col = Color::from_rgba8(d.color[0], d.color[1], d.color[2], 255);
                let tex = self.icon(d.num, &d.icon);
                icons.push((V2::new(x, pos.y), col, tex));
            }
        }
        let mut arts: HashMap<&'static str, Gd<Texture2D>> = HashMap::new();
        for key in f
            .shots
            .iter()
            .filter_map(|s| s.art)
            .chain(f.areas.iter().filter_map(|a| a.art))
        {
            if !arts.contains_key(key)
                && let Some(t) = self.sheet(key)
            {
                arts.insert(key, t);
            }
        }
        let mut b = self.base_mut();
        for r in &f.rings {
            let rad = if r.inward {
                r.radius * (1.0 - r.frac).max(0.08)
            } else {
                r.radius * (0.2 + 0.8 * r.frac)
            };
            let a = if r.inward {
                0.35 + 0.5 * r.frac
            } else {
                1.0 - r.frac
            };
            b.draw_arc_ex(gv(r.pos), rad, 0.0, TAU, 40, c(r.color, a))
                .width(2.0)
                .done();
            if r.inward {
                b.draw_circle(gv(r.pos), r.radius, c(r.color, 0.08));
            }
        }
        for a in &f.areas {
            let fade = (1.0 - a.frac).clamp(0.0, 1.0);
            if let Some((tex, (cell, frames, fps))) =
                a.art.and_then(|k| Some((arts.get(k)?, art_info(k)?)))
            {
                // Its own sheet, scaled to the area (a cloud keeps a soft tint under it).
                let i = (a.age * fps) as u32 % frames.max(1);
                let size = a.radius * 2.0;
                let dst = Rect2::new(
                    Vector2::new(a.center.x - size / 2.0, a.center.y - size / 2.0),
                    Vector2::new(size, size),
                );
                let src = Rect2::new(
                    Vector2::new(i as f32 * cell[0], 0.0),
                    Vector2::new(cell[0], cell[1]),
                );
                if a.cloud {
                    b.draw_circle(
                        gv(a.center),
                        a.radius * 0.8,
                        c(a.color, 0.10 * fade.max(0.3)),
                    );
                }
                b.draw_texture_rect_region_ex(tex, dst, src)
                    .modulate(Color::from_rgba(
                        1.0,
                        1.0,
                        1.0,
                        fade.max(if a.cloud { 0.4 } else { 0.0 }),
                    ))
                    .done();
            } else if let Some(h) = a.half {
                let rect = Rect2::new(
                    Vector2::new(a.center.x - h.x, a.center.y - h.y),
                    Vector2::new(h.x * 2.0, h.y * 2.0),
                );
                b.draw_rect(rect, c(a.color, 0.30 * fade));
                // Slash streaks.
                for k in 0..3 {
                    let y = a.center.y - h.y + (k as f32 + 0.5) * h.y * 2.0 / 3.0;
                    let jitter = ((t * 40.0 + k as f32 * 2.1).sin()) * h.x * 0.3;
                    b.draw_line_ex(
                        Vector2::new(a.center.x - h.x + jitter.abs(), y),
                        Vector2::new(a.center.x + h.x - jitter.abs(), y - 3.0),
                        c(Color::WHITE, 0.8 * fade),
                    )
                    .width(1.0)
                    .done();
                }
            } else if a.cloud {
                for k in 0..7 {
                    let ang = k as f32 / 7.0 * TAU + t * 0.7;
                    let rr = a.radius * (0.35 + 0.25 * ((t * 1.3 + k as f32).sin() * 0.5 + 0.5));
                    let p = a.center + V2::new(ang.cos() * rr, ang.sin() * rr * 0.6);
                    b.draw_circle(gv(p), a.radius * 0.42, c(a.color, 0.22 * fade.max(0.3)));
                }
            } else {
                let rad = a.radius * (0.55 + 0.45 * a.frac.min(1.0));
                b.draw_circle(gv(a.center), rad, c(a.color, 0.22 * fade));
                b.draw_arc_ex(gv(a.center), rad, 0.0, TAU, 36, c(a.color, 0.9 * fade))
                    .width(2.0)
                    .done();
                // Radial shards.
                for k in 0..8 {
                    let ang = k as f32 / 8.0 * TAU + t * 3.0;
                    let p0 = a.center + V2::new(ang.cos(), ang.sin()) * (rad * 0.4);
                    let p1 = a.center + V2::new(ang.cos(), ang.sin()) * rad;
                    b.draw_line(gv(p0), gv(p1), c(Color::WHITE, 0.5 * fade));
                }
            }
        }
        for s in &f.shots {
            if let Some((tex, (cell, frames, fps))) =
                s.art.and_then(|k| Some((arts.get(k)?, art_info(k)?)))
            {
                // Its own sheet, turned along its flight.
                let i = (s.age * fps) as u32 % frames.max(1);
                let ang = if s.dir.length() > 0.01 {
                    s.dir.y.atan2(s.dir.x)
                } else {
                    0.0
                };
                b.draw_set_transform_ex(gv(s.pos)).rotation(ang).done();
                let src = Rect2::new(
                    Vector2::new(i as f32 * cell[0], 0.0),
                    Vector2::new(cell[0], cell[1]),
                );
                let dst = Rect2::new(
                    Vector2::new(-cell[0] / 2.0, -cell[1] / 2.0),
                    Vector2::new(cell[0], cell[1]),
                );
                b.draw_texture_rect_region(tex, dst, src);
                b.draw_set_transform(Vector2::ZERO);
            } else if s.blade {
                let ang = s.age * 22.0;
                for k in 0..3 {
                    let a0 = ang + k as f32 * TAU / 3.0;
                    let p1 = s.pos + V2::new(a0.cos(), a0.sin()) * (s.radius + 2.0);
                    b.draw_line_ex(gv(s.pos), gv(p1), s.color).width(2.0).done();
                }
                b.draw_circle(gv(s.pos), 2.0, Color::WHITE);
            } else {
                b.draw_circle(gv(s.pos), s.radius + 2.0, c(s.color, 0.35));
                b.draw_circle(gv(s.pos), s.radius, s.color);
                b.draw_circle(gv(s.pos), s.radius * 0.45, c(Color::WHITE, 0.9));
            }
        }
        for (pos, secs, radius) in &f.decoys {
            let pulse = (t * 6.0).sin() * 0.5 + 0.5;
            let gold = Color::from_rgba8(255, 214, 110, 255);
            b.draw_arc_ex(gv(*pos), *radius, 0.0, TAU, 48, c(gold, 0.12 + 0.1 * pulse))
                .width(1.0)
                .done();
            // A post with a bright lantern on top.
            b.draw_line_ex(
                gv(*pos),
                gv(*pos + V2::new(0.0, -16.0)),
                Color::from_rgba8(90, 70, 50, 255),
            )
            .width(2.0)
            .done();
            let top = *pos + V2::new(0.0, -20.0);
            b.draw_circle(gv(top), 7.0 + 2.0 * pulse, c(gold, 0.35));
            b.draw_circle(gv(top), 4.0, gold);
            b.draw_circle(gv(top), 2.0, Color::WHITE);
            if *secs < 1.0 {
                b.draw_arc_ex(gv(top), 10.0, 0.0, TAU * secs, 20, c(Color::WHITE, 0.8))
                    .width(1.0)
                    .done();
            }
        }
        for (feet, frac) in &f.channels {
            let warm = Color::from_rgba8(255, 170, 80, 255);
            let p = *feet + V2::new(0.0, -14.0);
            b.draw_circle(gv(p), 14.0, c(warm, 0.12 + 0.08 * (t * 10.0).sin().abs()));
            b.draw_arc_ex(gv(p), 16.0, -TAU / 4.0, -TAU / 4.0 + TAU * frac, 32, warm)
                .width(2.0)
                .done();
            for k in 0..4 {
                let ph = (t * 1.6 + k as f32 * 0.25) % 1.0;
                let x = (k as f32 - 1.5) * 6.0;
                b.draw_circle(
                    gv(*feet + V2::new(x, -4.0 - ph * 26.0)),
                    1.5,
                    c(warm, 1.0 - ph),
                );
            }
        }
        for p in &f.shells {
            let bark = Color::from_rgba8(196, 160, 104, 255);
            for k in 0..6 {
                let a0 = k as f32 / 6.0 * TAU + t * 0.8;
                b.draw_arc_ex(gv(*p), 15.0, a0, a0 + 0.7, 6, c(bark, 0.85))
                    .width(2.0)
                    .done();
            }
        }
        for (pos, col, tex) in icons {
            match tex {
                Some(tex) => b.draw_texture_rect(
                    &tex,
                    Rect2::new(
                        Vector2::new(pos.x - 5.0, pos.y - 5.0),
                        Vector2::new(10.0, 10.0),
                    ),
                    false,
                ),
                None => {
                    b.draw_circle(gv(pos), 3.0, Color::BLACK);
                    b.draw_circle(gv(pos), 2.0, col);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ABILITY_ART;

    /// Each ability effect sheet the kit draws exists in `vfx.json` with the same cell, frame
    /// count and speed, and belongs to a real ability.
    #[test]
    fn ability_art_matches_the_vfx_manifest() {
        let m: serde_json::Value =
            serde_json::from_str(include_str!("../../../../godot/assets/vfx/vfx.json")).unwrap();
        for (id, key, cell, frames, fps) in ABILITY_ART {
            let v = &m[key];
            assert_eq!(v["cell"][0].as_f64(), Some(f64::from(cell[0])), "{key}");
            assert_eq!(v["cell"][1].as_f64(), Some(f64::from(cell[1])), "{key}");
            assert_eq!(v["frames"].as_u64(), Some(u64::from(frames)), "{key}");
            assert_eq!(v["fps"].as_f64(), Some(f64::from(fps)), "{key}");
            assert!(
                crate::logic::kit::kit()
                    .abilities
                    .iter()
                    .any(|a| a.id == id),
                "{id}"
            );
        }
    }
}
