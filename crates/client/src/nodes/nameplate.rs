//! Nameplate cosmetics: title styles (colours) and the small badge icon left of a player's
//! name (`Appearance::style::{plate, badge}`, catalogue `plates` / `badges`).

use godot::classes::{AtlasTexture, Node2D, Texture2D, TextureRect};
use godot::prelude::*;

use crate::logic::cosmetic_catalog::{BADGE_PX, BADGES_PATH, Extra, catalog};

/// Title colour of plate style `num` (the default accent for 0 / unknown).
pub fn plate_color(num: u8) -> Color {
    catalog()
        .extra(Extra::Plate, num)
        .filter(|_| num != 0)
        .and_then(|p| p.rgb)
        .map_or(super::theme::COL_ACCENT, |[r, g, b]| {
            Color::from_rgba8(r, g, b, 255)
        })
}

/// Icon of badge `num`, cut from the badge atlas.
pub fn badge_icon(num: u8) -> Option<Gd<AtlasTexture>> {
    let b = catalog().extra(Extra::Badge, num)?;
    let tex = super::theme::texture(BADGES_PATH)
        .or_else(|| godot::tools::try_load::<Texture2D>(BADGES_PATH).ok())?;
    let mut a = AtlasTexture::new_gd();
    a.set_atlas(&tex);
    let i = b.atlas.unwrap_or(0) as f32;
    a.set_region(Rect2::new(
        Vector2::new(i * BADGE_PX as f32, 0.0),
        Vector2::new(BADGE_PX as f32, BADGE_PX as f32),
    ));
    Some(a)
}

/// Keeps a badge icon on `owner` in sync with `num` (0 removes it), at height `y`.
pub fn sync_badge(owner: &mut Gd<Node2D>, slot: &mut Option<Gd<TextureRect>>, num: u8, y: f32) {
    let icon = (num != 0).then(|| badge_icon(num)).flatten();
    match (icon, slot.as_mut()) {
        (None, _) => {
            if let Some(mut r) = slot.take() {
                r.queue_free();
            }
        }
        (Some(icon), Some(r)) => r.set_texture(&icon),
        (Some(icon), None) => {
            let mut r = TextureRect::new_alloc();
            r.set_name("Badge");
            r.set_texture(&icon);
            r.set_position(Vector2::new(-40.0, y));
            r.set_material(&super::lighting::unshaded_material());
            r.set_visibility_layer(super::display::part::NAMES);
            owner.add_child(&r);
            *slot = Some(r);
        }
    }
}

/// x of a badge left of a centred name `w` pixels wide.
pub fn badge_x_w(w: f32) -> f32 {
    (-w / 2.0).round() - f32::from(BADGE_PX as u8) - 2.0
}
