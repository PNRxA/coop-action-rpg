//! Button prompts: a key cap (keyboard) or a gamepad button glyph for an input, from the
//! generated art (`assets/ui/keycap.png`, `assets/ui/pad_glyphs.png`). The device follows
//! [`super::prefs::prompt_device`]; callers redraw when [`super::prefs::epoch`] changes.

use godot::classes::{
    AtlasTexture, Control, HBoxContainer, Label, PanelContainer, StyleBoxFlat, Texture2D,
    TextureRect,
};
use godot::prelude::*;

use super::prefs;
use super::theme;
use crate::logic::bindings::{Bind, pad};

const KEYCAP: &str = "res://assets/ui/keycap.png";
const PAD_GLYPHS: &str = "res://assets/ui/pad_glyphs.png";
const PAD_CELL: f32 = 14.0;

/// Cell of a pad input in `pad_glyphs.png` (order from `frontend_art.PAD_GLYPHS`).
fn pad_cell(b: Bind) -> Option<i32> {
    Some(match b {
        Bind::Button { index } if index <= pad::DRIGHT => i32::from(index),
        Bind::Axis { axis: pad::LT, .. } => 15,
        Bind::Axis { axis: pad::RT, .. } => 16,
        Bind::Axis { axis: 0 | 1, .. } => 17,
        Bind::Axis { axis: 2 | 3, .. } => 18,
        _ => return None,
    })
}

fn keycap_style() -> Gd<godot::classes::StyleBox> {
    if let Some(s) = theme::nine_slice_margins(KEYCAP, [4.0, 4.0, 4.0, 5.0]) {
        return s;
    }
    let mut f = StyleBoxFlat::new_gd();
    f.set_bg_color(Color::from_rgb(0.52, 0.48, 0.57));
    f.set_border_color(Color::from_rgb(0.1, 0.08, 0.15));
    f.set_border_width_all(1);
    f.set_content_margin_all(2.0);
    f.upcast()
}

/// A glyph control for one input.
pub fn glyph(b: Bind) -> Gd<Control> {
    if let Bind::Key { .. } = b {
        return keycap(&b.label());
    }
    if let (Some(cell), Some(tex)) = (pad_cell(b), theme::texture(PAD_GLYPHS)) {
        let mut at = AtlasTexture::new_gd();
        at.set_atlas(&tex);
        at.set_region(Rect2::new(
            Vector2::new(cell as f32 * PAD_CELL, 0.0),
            Vector2::new(PAD_CELL, PAD_CELL),
        ));
        let mut r = TextureRect::new_alloc();
        r.set_texture(&at.upcast::<Texture2D>());
        r.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        r.set_custom_minimum_size(Vector2::new(PAD_CELL, PAD_CELL));
        return r.upcast();
    }
    keycap(&b.label())
}

/// A key cap with `text` on it.
pub fn keycap(text: &str) -> Gd<Control> {
    let mut p = PanelContainer::new_alloc();
    let mut sb = keycap_style();
    sb.set_content_margin(godot::builtin::Side::LEFT, 3.0);
    sb.set_content_margin(godot::builtin::Side::RIGHT, 3.0);
    sb.set_content_margin(godot::builtin::Side::TOP, 2.0);
    sb.set_content_margin(godot::builtin::Side::BOTTOM, 3.0);
    p.add_theme_stylebox_override("panel", &sb);
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", Color::from_rgb(0.10, 0.08, 0.15));
    l.add_theme_constant_override("line_spacing", 0);
    l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
    p.add_child(&l);
    p.set_custom_minimum_size(Vector2::new(12.0, 14.0));
    p.upcast()
}

/// Glyph for the current prompt binding of `action` (an empty key cap if unbound).
pub fn action_glyph(action: &str) -> Gd<Control> {
    match prefs::prompt_bind(action) {
        Some(b) => glyph(b),
        None => keycap("-"),
    }
}

/// `[glyph] text` row for a prompt.
pub fn prompt_row(action: &str, text: &str, color: Color) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", 3);
    let mut g = action_glyph(action);
    g.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
    h.add_child(&g);
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_outline_color", Color::BLACK);
    l.add_theme_constant_override("outline_size", 2);
    crate::nodes::theme::text_shadow(&mut l);
    h.add_child(&l);
    h
}

/// The backing of a prompt shown over the game world (theme type `PromptPanel`) around
/// `content`, so the ground line never runs through its text. Prompts inside a window don't
/// need it.
pub fn prompt_panel<T: Inherits<Control> + Inherits<Node>>(content: &Gd<T>) -> Gd<PanelContainer> {
    let mut p = PanelContainer::new_alloc();
    p.set_theme_type_variation("PromptPanel");
    p.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    p.add_child(content);
    p
}

/// Menu prompt: confirm (Enter / A) or back (Esc / B) for the current device.
pub fn ui_prompt(confirm: bool, text: &str) -> Gd<HBoxContainer> {
    use crate::logic::bindings::{Device, keys};
    let b = match (prefs::prompt_device(), confirm) {
        (Device::Keyboard, true) => Bind::key(keys::ENTER),
        (Device::Keyboard, false) => Bind::key(keys::ESCAPE),
        (Device::Gamepad, true) => Bind::button(pad::A),
        (Device::Gamepad, false) => Bind::button(pad::B),
    };
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", 3);
    let mut g = glyph(b);
    g.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
    h.add_child(&g);
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", theme::COL_DIM);
    l.add_theme_color_override("font_outline_color", Color::BLACK);
    l.add_theme_constant_override("outline_size", 2);
    crate::nodes::theme::text_shadow(&mut l);
    h.add_child(&l);
    h
}
