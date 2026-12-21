//! The UI skin: the ONE place that decides how menus and the HUD look.
//!
//! Every screen calls [`apply`] on its root control, and the few per-widget looks (item slot
//! frames by rarity, text colours) come from the helpers here. Today the skin is built from flat
//! colours; when pixel-art UI assets land under `godot/assets/ui/`, they are picked up
//! automatically (see the `UI_*` paths) — or drop a complete `theme.tres` there to override
//! everything.

use std::cell::RefCell;

use coop_protocol::Rarity;
use godot::classes::{
    Font, ResourceLoader, StyleBox, StyleBoxFlat, StyleBoxTexture, Texture2D, Theme,
};
use godot::prelude::*;

use crate::logic::items::{Tone, rarity_rgb};

/// A complete Godot theme resource; if present it replaces the generated one.
const UI_THEME: &str = "res://assets/ui/theme.tres";
/// Bitmap/pixel font (first one found wins).
const UI_FONTS: [&str; 3] = [
    "res://assets/ui/font.fnt",
    "res://assets/ui/font.ttf",
    "res://assets/ui/font.otf",
];
/// 9-slice textures (6 px margins) for panels, buttons and item slots.
const UI_PANEL: &str = "res://assets/ui/panel.png";
const UI_BUTTON: &str = "res://assets/ui/button.png";
const UI_BUTTON_FOCUS: &str = "res://assets/ui/button_focus.png";
const UI_SLOT: &str = "res://assets/ui/slot.png";
const NINE_SLICE_MARGIN: f32 = 6.0;

pub const FONT_SMALL: i32 = 8;
pub const FONT: i32 = 10;
pub const FONT_TITLE: i32 = 16;

/// Size of one inventory/equipment slot.
pub const SLOT_SIZE: f32 = 24.0;

pub const COL_TEXT: Color = Color::from_rgb(0.92, 0.92, 0.88);
pub const COL_DIM: Color = Color::from_rgb(0.62, 0.64, 0.70);
pub const COL_GOOD: Color = Color::from_rgb(0.45, 0.90, 0.45);
pub const COL_BAD: Color = Color::from_rgb(0.95, 0.40, 0.38);
pub const COL_ACCENT: Color = Color::from_rgb(1.0, 0.84, 0.40);
pub const COL_HP: Color = Color::from_rgb(0.85, 0.22, 0.25);
pub const COL_XP: Color = Color::from_rgb(0.35, 0.65, 1.0);
pub const COL_COIN: Color = Color::from_rgb(1.0, 0.82, 0.25);

const COL_PANEL: Color = Color::from_rgba(0.09, 0.10, 0.14, 0.94);
const COL_PANEL_BORDER: Color = Color::from_rgb(0.36, 0.38, 0.48);
const COL_BUTTON: Color = Color::from_rgb(0.18, 0.20, 0.27);
const COL_BUTTON_HOVER: Color = Color::from_rgb(0.25, 0.28, 0.37);
const COL_SLOT: Color = Color::from_rgb(0.13, 0.14, 0.19);

thread_local! {
    static THEME: RefCell<Option<Gd<Theme>>> = const { RefCell::new(None) };
}

fn try_load<T: Inherits<godot::classes::Resource> + GodotClass>(path: &str) -> Option<Gd<T>> {
    if !ResourceLoader::singleton().exists(path) {
        return None;
    }
    godot::tools::try_load::<T>(path).ok()
}

/// The shared UI theme (built once).
pub fn ui_theme() -> Gd<Theme> {
    THEME.with(|t| {
        t.borrow_mut()
            .get_or_insert_with(|| try_load::<Theme>(UI_THEME).unwrap_or_else(build_theme))
            .clone()
    })
}

/// Drops the cached theme (call on shutdown so it isn't reported as leaked).
pub fn release() {
    THEME.with(|t| t.borrow_mut().take());
}

/// Applies the skin to a screen root.
pub fn apply<T: Inherits<godot::classes::Control>>(root: &mut Gd<T>) {
    root.upcast_mut::<godot::classes::Control>()
        .set_theme(&ui_theme());
}

fn flat(bg: Color, border: Color, border_w: i32, margin: f32) -> Gd<StyleBoxFlat> {
    let mut s = StyleBoxFlat::new_gd();
    s.set_bg_color(bg);
    s.set_border_color(border);
    s.set_border_width_all(border_w);
    s.set_corner_radius_all(1);
    s.set_content_margin_all(margin);
    s.set_anti_aliased(false);
    s
}

fn nine_slice(path: &str, modulate: Color) -> Option<Gd<StyleBox>> {
    let tex = try_load::<Texture2D>(path)?;
    let mut s = StyleBoxTexture::new_gd();
    s.set_texture(&tex);
    s.set_texture_margin_all(NINE_SLICE_MARGIN);
    s.set_content_margin_all(NINE_SLICE_MARGIN - 2.0);
    s.set_modulate(modulate);
    Some(s.upcast())
}

fn build_theme() -> Gd<Theme> {
    let mut t = Theme::new_gd();
    t.set_default_font_size(FONT);
    if let Some(font) = UI_FONTS.iter().find_map(|p| try_load::<Font>(p)) {
        t.set_default_font(&font);
    }

    let panel = nine_slice(UI_PANEL, Color::WHITE)
        .unwrap_or_else(|| flat(COL_PANEL, COL_PANEL_BORDER, 1, 6.0).upcast());
    t.set_stylebox("panel", "PanelContainer", &panel);
    t.set_stylebox("panel", "Panel", &panel);
    // Tooltip/detail box: slightly lighter.
    t.set_type_variation("InsetPanel", "PanelContainer");
    let inset = flat(
        Color::from_rgba(0.05, 0.06, 0.09, 0.9),
        COL_PANEL_BORDER,
        1,
        4.0,
    );
    t.set_stylebox("panel", "InsetPanel", &inset);
    // HUD backing: translucent, borderless.
    t.set_type_variation("HudPanel", "PanelContainer");
    let hud = flat(
        Color::from_rgba(0.04, 0.05, 0.08, 0.6),
        Color::TRANSPARENT_BLACK,
        0,
        3.0,
    );
    t.set_stylebox("panel", "HudPanel", &hud);

    // Buttons.
    let normal = nine_slice(UI_BUTTON, Color::WHITE)
        .unwrap_or_else(|| flat(COL_BUTTON, COL_PANEL_BORDER, 1, 3.0).upcast());
    let hover = nine_slice(UI_BUTTON, Color::from_rgb(1.2, 1.2, 1.2))
        .unwrap_or_else(|| flat(COL_BUTTON_HOVER, COL_PANEL_BORDER, 1, 3.0).upcast());
    let pressed = flat(COL_SLOT, COL_ACCENT, 1, 3.0).upcast::<StyleBox>();
    let focus = nine_slice(UI_BUTTON_FOCUS, Color::WHITE).unwrap_or_else(|| {
        let mut f = flat(Color::TRANSPARENT_BLACK, COL_ACCENT, 1, 3.0);
        f.set_draw_center(false);
        f.upcast()
    });
    let disabled =
        flat(Color::from_rgba(0.12, 0.12, 0.15, 0.8), COL_BUTTON, 1, 3.0).upcast::<StyleBox>();
    for (name, sb) in [
        ("normal", &normal),
        ("hover", &hover),
        ("pressed", &pressed),
        ("focus", &focus),
        ("disabled", &disabled),
    ] {
        t.set_stylebox(name, "Button", sb);
    }
    t.set_color("font_color", "Button", COL_TEXT);
    t.set_color("font_hover_color", "Button", Color::WHITE);
    t.set_color("font_focus_color", "Button", COL_ACCENT);
    t.set_color("font_disabled_color", "Button", COL_DIM);
    t.set_font_size("font_size", "Button", FONT);

    // Tab buttons: same as buttons, highlighted text when it's the open tab (set per button).
    t.set_type_variation("TabButton", "Button");
    // Item slots.
    t.set_type_variation("SlotButton", "Button");
    t.set_stylebox("normal", "SlotButton", &slot_style(None));
    t.set_stylebox("hover", "SlotButton", &slot_style(None));
    t.set_font_size("font_size", "SlotButton", FONT_SMALL);

    // Labels.
    t.set_color("font_color", "Label", COL_TEXT);
    t.set_font_size("font_size", "Label", FONT);
    t.set_type_variation("DimLabel", "Label");
    t.set_color("font_color", "DimLabel", COL_DIM);
    t.set_font_size("font_size", "DimLabel", FONT_SMALL);
    t.set_type_variation("TitleLabel", "Label");
    t.set_color("font_color", "TitleLabel", COL_ACCENT);
    t.set_font_size("font_size", "TitleLabel", FONT_TITLE);
    t.set_type_variation("HeaderLabel", "Label");
    t.set_color("font_color", "HeaderLabel", COL_ACCENT);
    t.set_font_size("font_size", "HeaderLabel", FONT);

    t.set_color("default_color", "RichTextLabel", COL_TEXT);
    t.set_font_size("normal_font_size", "RichTextLabel", FONT_SMALL);

    let edit = flat(COL_SLOT, COL_PANEL_BORDER, 1, 3.0);
    t.set_stylebox("normal", "LineEdit", &edit);
    t.set_stylebox("focus", "LineEdit", &flat(COL_SLOT, COL_ACCENT, 1, 3.0));
    t.set_font_size("font_size", "LineEdit", FONT);

    // Bars.
    let bar_bg = flat(
        Color::from_rgba(0.0, 0.0, 0.0, 0.6),
        COL_PANEL_BORDER,
        1,
        0.0,
    );
    for (name, fill) in [("HpBar", COL_HP), ("XpBar", COL_XP), ("CdBar", COL_ACCENT)] {
        t.set_type_variation(name, "ProgressBar");
        t.set_stylebox("background", name, &bar_bg);
        t.set_stylebox("fill", name, &flat(fill, Color::TRANSPARENT_BLACK, 0, 0.0));
        t.set_font_size("font_size", name, FONT_SMALL);
    }
    t
}

/// Frame for an item slot; border coloured by the rarity of the item in it.
pub fn slot_style(rarity: Option<Rarity>) -> Gd<StyleBox> {
    let border = rarity.map_or(COL_PANEL_BORDER, rarity_color);
    if let Some(s) = nine_slice(UI_SLOT, border) {
        return s;
    }
    let mut s = flat(COL_SLOT, border, 1, 1.0);
    if rarity.is_some_and(|r| r >= Rarity::Rare) {
        s.set_border_width_all(2);
    }
    s.upcast()
}

pub fn rarity_color(r: Rarity) -> Color {
    let [red, g, b] = rarity_rgb(r);
    Color::from_rgba8(red, g, b, 255)
}

pub fn tone_color(t: Tone) -> Color {
    match t {
        Tone::Title(r) => rarity_color(r),
        Tone::Normal => COL_TEXT,
        Tone::Dim => COL_DIM,
        Tone::Good => COL_GOOD,
        Tone::Bad => COL_BAD,
    }
}

/// Item icon (`res://assets/ui/items/item_<id>.png`, 16x16) if the art exists.
pub fn item_icon(def: u16) -> Option<Gd<Texture2D>> {
    try_load::<Texture2D>(&format!("res://assets/ui/items/item_{def}.png"))
}
