//! World map screen: discovered zones laid out by their `map` coordinates, the local player's
//! position and where party members are.

use std::collections::BTreeSet;

use godot::classes::control::LayoutPreset;
use godot::classes::{ColorRect, Control, Label};
use godot::prelude::*;

use super::theme;
use crate::logic::math::V2;
use crate::logic::world::{WorldDef, map_rect};
use crate::logic::zone::{Biome, TILE};

/// A party member as the map shows them.
pub struct MapMember {
    pub name: String,
    pub zone: String,
    /// Position inside the zone (pixels), when known (same zone as us).
    pub pos: Option<V2>,
}

const AREA: Rect2 = Rect2 {
    position: Vector2::new(20.0, 34.0),
    size: Vector2::new(600.0, 280.0),
};

fn rect(pos: Vector2, size: Vector2, c: Color) -> Gd<ColorRect> {
    let mut r = ColorRect::new_alloc();
    r.set_position(pos);
    r.set_size(size);
    r.set_color(c);
    r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    r
}

fn label(text: &str, pos: Vector2, size: i32, c: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_position(pos);
    l.add_theme_font_size_override("font_size", size);
    l.add_theme_color_override("font_color", c);
    // A dark strip behind the name: bitmap fonts draw no `outline_size` outline, and names
    // over the light zone boxes measured 2.9:1 (scripts/ui_contrast.py).
    l.set_theme_type_variation("MapLabel");
    l.add_theme_font_size_override("font_size", size);
    l
}

fn biome_color(b: Biome) -> Color {
    match b {
        Biome::Ruins => Color::from_rgb(0.30, 0.42, 0.28),
        Biome::Crystal => Color::from_rgb(0.22, 0.32, 0.58),
        Biome::Foundry => Color::from_rgb(0.55, 0.30, 0.18),
        Biome::Gale => Color::from_rgb(0.42, 0.58, 0.60),
        Biome::Tide => Color::from_rgb(0.56, 0.24, 0.28),
    }
}

/// Builds the full-screen map control. `waypoints`: lit waypoints to mark (zone id, selected
/// as the fast-travel destination).
pub fn build(
    world: &WorldDef,
    discovered: &BTreeSet<String>,
    current: &str,
    me: V2,
    party: &[MapMember],
    waypoints: &[(String, bool)],
) -> Gd<Control> {
    build_in(world, discovered, current, me, party, waypoints, AREA, true)
}

/// [`build`] drawing the map into `area` (the Party window keeps the right side for its list);
/// `footer`: the "M / Esc: close" line.
#[allow(clippy::too_many_arguments)]
pub fn build_in(
    world: &WorldDef,
    discovered: &BTreeSet<String>,
    current: &str,
    me: V2,
    party: &[MapMember],
    waypoints: &[(String, bool)],
    area: Rect2,
    footer: bool,
) -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    theme::apply(&mut root);
    root.add_child(&rect(
        Vector2::ZERO,
        Vector2::new(640.0, 360.0),
        Color::from_rgba(0.03, 0.03, 0.06, 0.97),
    ));
    let title = world.zone(current).map_or_else(
        || "World map".to_owned(),
        |z| format!("World map  -  {}", z.name),
    );
    root.add_child(&label(
        &title,
        Vector2::new(20.0, 10.0),
        16,
        theme::COL_ACCENT,
    ));

    let (x0, y0, x1, y1) = world.bounds();
    let (w, h) = ((x1 - x0).max(1) as f32, (y1 - y0).max(1) as f32);
    let scale = (area.size.x / w).min(area.size.y / h);
    let origin = area.position
        + Vector2::new(
            (area.size.x - w * scale) / 2.0,
            (area.size.y - h * scale) / 2.0,
        );
    let to_screen = |tx: f32, ty: f32| {
        origin + Vector2::new((tx - x0 as f32) * scale, (ty - y0 as f32) * scale)
    };

    let mut names = Vec::new();
    for z in world.zones.values() {
        if crate::logic::sounding::is_room(&z.id) || crate::logic::lodging::is_lodge(&z.id) {
            continue;
        }
        if !discovered.contains(&z.id) && z.id != current {
            continue;
        }
        let r = map_rect(z);
        let p = to_screen(r.x0 as f32, r.y0 as f32);
        let size = Vector2::new((r.x1 - r.x0) as f32 * scale, (r.y1 - r.y0) as f32 * scale);
        let here = z.id == current;
        let border = if here {
            theme::COL_ACCENT
        } else {
            Color::from_rgb(0.55, 0.58, 0.66)
        };
        root.add_child(&rect(p - Vector2::ONE, size + Vector2::ONE * 2.0, border));
        let mut fill = biome_color(z.biome);
        if here {
            fill = fill.lightened(0.25);
        }
        root.add_child(&rect(p, size, fill));
        // Exits as small gaps-of-light on the rectangle edge.
        for e in &z.exits {
            let (cx, cy) = e.cells[e.cells.len() / 2];
            let s = to_screen(r.x0 as f32 + cx as f32 + 0.5, r.y0 as f32 + cy as f32 + 0.5);
            root.add_child(&rect(
                s - Vector2::ONE * 1.5,
                Vector2::ONE * 3.0,
                Color::from_rgb(0.95, 0.92, 0.75),
            ));
        }
        names.push((z.name.clone(), p, size));
    }
    // Names on top of all rectangles.
    for (name, p, size) in names {
        let mut l = label(&name, p, 8, theme::COL_TEXT);
        l.set_size(Vector2::new(size.x.max(60.0), 10.0));
        l.set_position(p + Vector2::new(0.0, (size.y / 2.0 - 5.0).max(0.0)));
        if size.x < 60.0 {
            l.set_position(p + Vector2::new(size.x / 2.0 - 30.0, (size.y / 2.0 - 5.0).max(0.0)));
        }
        l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        root.add_child(&l);
    }

    let zone_px = |zone: &str, pos: V2| -> Option<Vector2> {
        let z = world.zone(zone)?;
        Some(to_screen(
            z.map_pos.0 as f32 + pos.x / TILE,
            z.map_pos.1 as f32 + pos.y / TILE,
        ))
    };
    // Party members: exact dot in our zone, a marker at the zone centre elsewhere.
    let mut legend_y = area.position.y + area.size.y + 4.0;
    let mut stack: std::collections::BTreeMap<&str, f32> = std::collections::BTreeMap::new();
    for m in party {
        let Some(z) = world.zone(&m.zone) else {
            continue;
        };
        let at = match m.pos {
            Some(p) => zone_px(&m.zone, p),
            None => {
                let k = stack.entry(m.zone.as_str()).or_default();
                *k += 5.0;
                zone_px(
                    &m.zone,
                    V2::new(z.width as f32 * TILE / 2.0, z.height as f32 * TILE / 2.0),
                )
                .map(|v| v + Vector2::new(*k - 5.0, 8.0))
            }
        };
        if let Some(at) = at {
            root.add_child(&rect(
                at - Vector2::ONE * 2.0,
                Vector2::ONE * 4.0,
                Color::from_rgb(0.4, 0.9, 1.0),
            ));
        }
        root.add_child(&label(
            &format!("{}  -  {}", m.name, z.name),
            Vector2::new(24.0, legend_y),
            8,
            Color::from_rgb(0.4, 0.9, 1.0),
        ));
        legend_y += 9.0;
    }
    // Lit waypoints (amber), the selected destination larger with a white rim.
    for (zone, selected) in waypoints {
        let Some(wp) = world.zone(zone).and_then(|z| z.waypoint()) else {
            continue;
        };
        if let Some(at) = zone_px(zone, wp.feet()) {
            let r = if *selected { 4.0 } else { 2.5 };
            if *selected {
                root.add_child(&rect(
                    at - Vector2::ONE * (r + 1.0),
                    Vector2::ONE * (2.0 * r + 2.0),
                    Color::WHITE,
                ));
            }
            root.add_child(&rect(
                at - Vector2::ONE * r,
                Vector2::ONE * 2.0 * r,
                Color::from_rgb(0.96, 0.77, 0.35),
            ));
        }
    }
    if let Some(at) = zone_px(current, me) {
        root.add_child(&rect(
            at - Vector2::ONE * 3.0,
            Vector2::ONE * 6.0,
            Color::WHITE,
        ));
        root.add_child(&rect(
            at - Vector2::ONE * 2.0,
            Vector2::ONE * 4.0,
            theme::COL_BAD,
        ));
    }
    if footer {
        // The current bindings (the map key is rebindable).
        let back = match super::prefs::prompt_device() {
            crate::logic::bindings::Device::Keyboard => "[Esc]",
            crate::logic::bindings::Device::Gamepad => "(B)",
        };
        let text = format!("{} / {back}: close", super::prefs::key_label("world_map"));
        let mut l = label(&text, Vector2::ZERO, 8, theme::COL_DIM);
        let w = l.get_combined_minimum_size().x;
        l.set_position(Vector2::new(636.0 - w.max(60.0), 344.0));
        root.add_child(&l);
    }
    root
}

/// Quest markers on a map built by [`build`]: a gold diamond on each zone an active quest
/// points at, and a legend line per zone (bottom right).
pub fn add_quest_marks(
    root: &mut Gd<Control>,
    world: &WorldDef,
    marks: &std::collections::BTreeMap<String, Vec<String>>,
) {
    let (x0, y0, x1, y1) = world.bounds();
    let (w, h) = ((x1 - x0).max(1) as f32, (y1 - y0).max(1) as f32);
    let scale = (AREA.size.x / w).min(AREA.size.y / h);
    let origin = AREA.position
        + Vector2::new(
            (AREA.size.x - w * scale) / 2.0,
            (AREA.size.y - h * scale) / 2.0,
        );
    let mut legend_y = AREA.position.y + AREA.size.y + 4.0;
    for (zone, names) in marks {
        let Some(z) = world.zone(zone) else { continue };
        let r = map_rect(z);
        let c = origin
            + Vector2::new(
                ((r.x0 + r.x1) as f32 / 2.0 - x0 as f32) * scale,
                ((r.y0 + r.y1) as f32 / 2.0 - y0 as f32) * scale,
            );
        // A diamond: three stacked bars.
        for (dy, half) in [
            (-3.0, 1.0),
            (-2.0, 2.0),
            (-1.0, 3.0),
            (0.0, 3.0),
            (1.0, 2.0),
            (2.0, 1.0),
        ] {
            let mut bar = rect(
                c + Vector2::new(-half, dy - 6.0),
                Vector2::new(half * 2.0, 1.0),
                theme::COL_ACCENT,
            );
            bar.set_z_index(2);
            root.add_child(&bar);
        }
        let mut l = label(
            &format!("! {}: {}", z.name, names.join(", ")),
            Vector2::new(330.0, legend_y),
            8,
            theme::COL_ACCENT,
        );
        l.set_size(Vector2::new(300.0, 9.0));
        l.set_clip_text(true);
        root.add_child(&l);
        legend_y += 9.0;
    }
}
