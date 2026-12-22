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
    AtlasTexture, Font, ResourceLoader, StyleBox, StyleBoxFlat, StyleBoxTexture, Texture2D, Theme,
};
use godot::prelude::*;

use crate::logic::items::{ItemKind, PotionEffect, Tone, item_def, rarity_rgb};

/// A complete Godot theme resource; if present it replaces the generated one.
const UI_THEME: &str = "res://assets/ui/theme.tres";
/// Bitmap/pixel font (first one found wins). The generated 6x8 pixel font is imported as an
/// image font (`fonts/pixel_font_regular.png.import`, importer `font_data_image`).
const UI_FONTS: [&str; 4] = [
    "res://assets/ui/font.fnt",
    "res://assets/ui/font.ttf",
    "res://assets/ui/font.otf",
    "res://assets/fonts/pixel_font_regular.png",
];
/// 9-slice textures (6 px margins) for panels, buttons and item slots.
const UI_PANEL: &str = "res://assets/ui/panel.png";
const UI_BUTTON: &str = "res://assets/ui/button_normal.png";
const UI_BUTTON_HOVER: &str = "res://assets/ui/button_hover.png";
const UI_BUTTON_PRESSED: &str = "res://assets/ui/button_pressed.png";
const UI_BUTTON_FOCUS: &str = "res://assets/ui/button_focus.png";
/// Item icon atlas + its manifest (`icons.items[].id` -> atlas cell).
const UI_ICONS: &str = "res://assets/ui/icons.png";
const UI_MANIFEST: &str = "res://assets/ui/ui.json";
const BUTTON_MARGIN: f32 = 5.0;
const UI_SLOT: &str = "res://assets/ui/slot.png";
/// Front-end / HUD pieces (`tools/artgen/frontend_art.py`, described in `ui/frontend.json`).
const UI_HUD_ICONS: &str = "res://assets/ui/hud_icons.png";
const UI_EMOTES: &str = "res://assets/ui/emotes.png";
const UI_CARD: &str = "res://assets/ui/card.png";
const UI_CARD_SELECTED: &str = "res://assets/ui/card_selected.png";
pub const UI_CHAT_BUBBLE: &str = "res://assets/ui/chat_bubble.png";
const UI_LEVEL_BADGE: &str = "res://assets/ui/level_badge.png";
const UI_HUD_PLATE: &str = "res://assets/ui/hud_plate.png";
const UI_BAR_FRAME: &str = "res://assets/ui/bar_frame.png";
pub const UI_PORTRAIT: &str = "res://assets/ui/hud_portrait.png";
pub const UI_PORTRAIT_BACK: &str = "res://assets/ui/hud_portrait_back.png";
pub const UI_ABILITY_SLOT: &str = "res://assets/ui/ability_slot.png";
pub const UI_COOLDOWN: &str = "res://assets/ui/cooldown_mask.png";
pub const UI_STATUS_FRAME: &str = "res://assets/ui/status_frame.png";
pub const UI_CHAT_TAIL: &str = "res://assets/ui/chat_tail.png";
pub const UI_WHEEL_SLOT: &str = "res://assets/ui/wheel_slot.png";
pub const UI_WHEEL_SLOT_ACTIVE: &str = "res://assets/ui/wheel_slot_active.png";
pub const UI_TITLE_EMBLEM: &str = "res://assets/ui/title_emblem.png";
pub const UI_TITLE_DIVIDER: &str = "res://assets/ui/title_divider.png";
pub const UI_MENU_BACKGROUND: &str = "res://assets/ui/menu_background.png";
/// Bold and outlined variants of the bitmap font (titles, HUD numbers over art).
pub const FONT_BOLD: &str = "res://assets/fonts/pixel_font_bold.png";
pub const FONT_OUTLINE: &str = "res://assets/fonts/pixel_font_outline.png";
/// Settings -> Access -> Text size: Large (`tools/artgen/font.py`: 7x10 glyphs).
pub const FONT_LARGE: &str = "res://assets/fonts/pixel_font_large.png";
pub const FONT_LARGE_OUTLINE: &str = "res://assets/fonts/pixel_font_large_outline.png";
const FONT_REGULAR: &str = "res://assets/fonts/pixel_font_regular.png";

/// High-contrast text colours (Settings -> Access -> High contrast).
pub const HC_TEXT: Color = rgb(0xffffff);
pub const HC_DIM: Color = rgb(0xdcdce8);
const NINE_SLICE_MARGIN: f32 = 6.0;

/// The UI kit (`tools/artgen/ui_kit.py`, `assets/ui/kit/kit.json`): 9-slice pieces with their
/// `[left, top, right, bottom]` margins. Rules for using them: `docs/UI.md`.
const KIT: [(&str, [f32; 4]); 12] = [
    ("row_normal", [4.0; 4]),
    ("row_hover", [4.0; 4]),
    ("row_selected", [4.0; 4]),
    ("inset", [4.0; 4]),
    ("hud_strip", [3.0; 4]),
    ("prompt", [3.0; 4]),
    ("toast", [5.0; 4]),
    ("hint", [6.0; 4]),
    ("scroll_track", [2.0, 3.0, 2.0, 3.0]),
    ("scroll_grabber", [2.0, 3.0, 2.0, 3.0]),
    ("scroll_grabber_hover", [2.0, 3.0, 2.0, 3.0]),
    ("focus", [4.0; 4]),
];
const UI_TAB_ACTIVE: &str = "res://assets/ui/tab_active.png";
const UI_TAB_INACTIVE: &str = "res://assets/ui/tab_inactive.png";
const UI_TOOLTIP: &str = "res://assets/ui/tooltip.png";

/// Spacing scale (pixels at 640x360): every margin and separation is one of these.
pub const SP_XS: i32 = 1;
pub const SP_S: i32 = 2;
pub const SP_M: i32 = 4;
pub const SP_L: i32 = 6;
pub const SP_XL: i32 = 10;
/// Gap between a screen's panel and the view edge.
pub const SCREEN_MARGIN: f32 = 8.0;

pub const FONT_SMALL: i32 = 8;
pub const FONT: i32 = 10;
pub const FONT_TITLE: i32 = 16;

/// Size of one inventory/equipment slot.
pub const SLOT_SIZE: f32 = 24.0;

/// `0xRRGGBB` as a colour (the palette below is `BOARD` / `IRON` / `BRASS` / `UI_TEXT` of
/// `tools/artgen/artkit.py`; `scripts/ui_contrast.py` reads the text colours from here).
const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}

/// `c` at opacity `a`.
pub const fn alpha(c: Color, a: f32) -> Color {
    Color::from_rgba(c.r, c.g, c.b, a)
}

pub const COL_TEXT: Color = rgb(0xf4e9d2);
pub const COL_DIM: Color = rgb(0xb8aaa4);
pub const COL_GOOD: Color = rgb(0x9ade6e);
pub const COL_BAD: Color = rgb(0xff806a);
pub const COL_ACCENT: Color = rgb(0xffcf6b);
pub const COL_HP: Color = rgb(0xcf4e30);
pub const COL_XP: Color = rgb(0x86bcff);
pub const COL_COIN: Color = rgb(0xf9d96c);
/// Onboarding hints and "learn this" accents (the lantern teal of the hint card).
pub const COL_HINT: Color = rgb(0x8fe6d2);
/// Key / button names inside running text.
pub const COL_KEY: Color = rgb(0xffeeb4);
/// Chat lines and other players on the map.
pub const COL_CHAT: Color = rgb(0xc3dcf5);
/// Bars and marks that count towards something good (trackers, skill checks, skill XP).
pub const COL_PROGRESS: Color = rgb(0xe3a83c);
/// The sweet spot of a skill check, the freshest part of a bar.
pub const COL_HOT: Color = rgb(0xfff6bc);
/// Teal of things to aim for or connect (never danger).
pub const COL_LINK: Color = rgb(0x7fdcb8);
/// Surfaces: the pit behind bars and text boxes, an unlit well, a window's face, its lit edge.
pub const COL_PIT: Color = rgb(0x120c1a);
pub const COL_WELL: Color = rgb(0x1b1324);
pub const COL_FACE: Color = rgb(0x261b2e);
pub const COL_RAISED: Color = rgb(0x4a3340);
/// Unlit fittings: rims, lines between things, empty pips.
pub const COL_IRON: Color = rgb(0x787086);
pub const COL_IRON_DARK: Color = rgb(0x514a62);
/// Lit fittings: the rim of what is chosen.
pub const COL_BRASS: Color = rgb(0xb3712c);
/// Darkens the game behind a modal screen (use with [`alpha`]).
pub const COL_SHADE: Color = rgb(0x0b0713);
/// Health of another player or a foe: fine, low, nearly gone.
pub const COL_HP_OK: Color = rgb(0x659a3c);
pub const COL_HP_LOW: Color = rgb(0xe3a83c);
pub const COL_HP_CRIT: Color = rgb(0xcf4e30);
/// Modulates for art, not text: an option that is not the chosen one, and something locked.
pub const FADED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.55);
pub const TINT_LOCKED: Color = Color::from_rgb(0.7, 0.7, 0.75);

const COL_PANEL: Color = rgb(0x261b2e);
const COL_PANEL_BORDER: Color = rgb(0x787086);
const COL_BUTTON: Color = rgb(0x4a3340);
const COL_BUTTON_HOVER: Color = rgb(0x6b4a4a);
const COL_SLOT: Color = rgb(0x1b1324);
pub const COL_INK: Color = rgb(0x150f22);
pub const COL_RES: Color = rgb(0x4470ac);
pub const COL_KINDLE: Color = rgb(0xf28a34);

thread_local! {
    static THEME: RefCell<Option<Gd<Theme>>> = const { RefCell::new(None) };
    static ICONS: RefCell<Option<std::collections::HashMap<String, [i32; 2]>>> =
        const { RefCell::new(None) };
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
            .get_or_insert_with(|| {
                let mut t = try_load::<Theme>(UI_THEME).unwrap_or_else(build_theme);
                apply_access(&mut t);
                t
            })
            .clone()
    })
}

/// Re-applies the accessibility options (high contrast, larger text) to the shared theme
/// (live: every screen uses this one theme object).
pub fn refresh() {
    THEME.with(|t| {
        if let Some(t) = t.borrow_mut().as_mut() {
            apply_access(t);
        }
    });
    if let Some(tree) = godot::classes::Engine::singleton()
        .get_main_loop()
        .and_then(|l| l.try_cast::<godot::classes::SceneTree>().ok())
    {
        adapt_tree(tree.get_root().upcast());
    }
}

/// Settings -> Access on the theme. Larger text: the body-text types (text that wraps or sits
/// in a box that grows: HUD lines, dialogue, hints, captions, chat, toasts, tooltips,
/// description boxes) take the 7x10 font; dense window rows keep the small one. High
/// contrast: opaque dark panels and strips, white text, brighter dim text, a thick focus ring.
fn apply_access(t: &mut Gd<Theme>) {
    // Start from the plain theme every time, so options switch off cleanly.
    let fresh = try_load::<Theme>(UI_THEME).unwrap_or_else(build_theme);
    t.clear();
    t.merge_with(&fresh);
    let large = super::prefs::large_text();
    let hc = super::prefs::high_contrast();
    // Titles keep the regular font (drawn at 2x it is the biggest text already).
    if let Some(regular) = try_load::<Font>(FONT_REGULAR) {
        t.set_font("font", "TitleLabel", &regular);
    }
    if large && let Some(big) = try_load::<Font>(FONT_LARGE) {
        for ty in ["BodyLabel", "HintLabel", "FeedLabel", "TooltipLabel"] {
            t.set_font("font", ty, &big);
        }
        t.set_font("normal_font", "RichTextLabel", &big);
    }
    if hc {
        for ty in ["Label", "BodyLabel", "FeedLabel", "TooltipLabel"] {
            t.set_color("font_color", ty, HC_TEXT);
        }
        t.set_color("font_color", "DimLabel", HC_DIM);
        t.set_color("font_color", "Button", HC_TEXT);
        t.set_color("font_disabled_color", "Button", HC_DIM);
        t.set_color("font_color", "TabButton", HC_DIM);
        t.set_color("default_color", "RichTextLabel", HC_TEXT);
        let solid = |bg: Color, border: Color, w: i32, m: f32| -> Gd<StyleBox> {
            let mut f = flat(bg, border, w, m);
            f.set_corner_radius_all(0);
            f.upcast()
        };
        let panel = solid(
            Color::from_rgb(0.03, 0.03, 0.05),
            Color::from_rgb(0.85, 0.86, 0.92),
            1,
            6.0,
        );
        t.set_stylebox("panel", "PanelContainer", &panel);
        t.set_stylebox("panel", "Panel", &panel);
        let inset = solid(
            Color::from_rgb(0.0, 0.0, 0.0),
            Color::from_rgb(0.55, 0.56, 0.62),
            1,
            4.0,
        );
        t.set_stylebox("panel", "InsetPanel", &inset);
        let strip = solid(
            Color::from_rgba(0.0, 0.0, 0.02, 0.92),
            Color::TRANSPARENT_BLACK,
            0,
            3.0,
        );
        t.set_stylebox("panel", "HudPanel", &strip);
        t.set_stylebox("panel", "HudStrip", &strip);
        let mut prompt = solid(
            Color::from_rgba(0.0, 0.0, 0.02, 0.92),
            Color::TRANSPARENT_BLACK,
            0,
            1.0,
        );
        prompt_margins(&mut prompt);
        t.set_stylebox("panel", "PromptPanel", &prompt);
        let feed = solid(
            Color::from_rgba(0.0, 0.0, 0.02, 0.92),
            Color::TRANSPARENT_BLACK,
            0,
            1.0,
        );
        t.set_stylebox("normal", "FeedLabel", &feed);
        t.set_stylebox("normal", "MapLabel", &feed);
        let toast = solid(Color::from_rgb(0.04, 0.03, 0.06), COL_ACCENT, 1, 4.0);
        t.set_stylebox("panel", "ToastPanel", &toast);
        let hint = solid(Color::from_rgb(0.02, 0.04, 0.05), COL_HINT, 1, 5.0);
        t.set_stylebox("panel", "HintPanel", &hint);
        let tip = solid(
            Color::from_rgb(0.03, 0.03, 0.05),
            Color::from_rgb(0.85, 0.86, 0.92),
            1,
            4.0,
        );
        t.set_stylebox("panel", "TooltipPanel", &tip);
        let mut plate = StyleBoxFlat::new_gd();
        plate.set_bg_color(Color::from_rgba(0.0, 0.0, 0.02, 0.9));
        plate.set_content_margin(godot::builtin::Side::LEFT, 1.0);
        plate.set_content_margin(godot::builtin::Side::RIGHT, 1.0);
        plate.set_content_margin(godot::builtin::Side::TOP, 0.0);
        plate.set_content_margin(godot::builtin::Side::BOTTOM, 0.0);
        t.set_stylebox("normal", "NameplateLabel", &plate);
        // A thick, bright focus ring.
        let mut focus = flat(Color::TRANSPARENT_BLACK, COL_ACCENT, 2, 3.0);
        focus.set_draw_center(false);
        focus.set_expand_margin_all(1.0);
        for ty in [
            "Button",
            "TabButton",
            "TabButtonActive",
            "RowButton",
            "RowButtonSelected",
        ] {
            t.set_stylebox("focus", ty, &focus);
        }
    }
}

/// Swaps text colour and font overrides set on controls under `root` (and on the control
/// itself) to the current accessibility options: dim / body text colours to the
/// high-contrast ones and back, the outlined HUD font to its large variant and back. Run on
/// every control that joins the tree (`nodes/display.rs`) and on the whole tree when an
/// option changes.
pub fn adapt_tree(root: Gd<godot::classes::Node>) {
    let hc = super::prefs::high_contrast();
    let large = super::prefs::large_text();
    let fonts = (
        try_load::<Font>(FONT_OUTLINE),
        try_load::<Font>(FONT_LARGE_OUTLINE),
    );
    fn walk(
        n: Gd<godot::classes::Node>,
        hc: bool,
        large: bool,
        fonts: &(Option<Gd<Font>>, Option<Gd<Font>>),
    ) {
        if let Ok(c) = n.clone().try_cast::<godot::classes::Control>() {
            adapt_control(c, hc, large, fonts);
        }
        for ch in n.get_children().iter_shared() {
            walk(ch, hc, large, fonts);
        }
    }
    walk(root, hc, large, &fonts);
}

/// [`adapt_tree`] for one control (no children).
pub fn adapt_one(c: Gd<godot::classes::Control>) {
    let fonts = (
        try_load::<Font>(FONT_OUTLINE),
        try_load::<Font>(FONT_LARGE_OUTLINE),
    );
    adapt_control(
        c,
        super::prefs::high_contrast(),
        super::prefs::large_text(),
        &fonts,
    );
}

fn close(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.01 && (a.g - b.g).abs() < 0.01 && (a.b - b.b).abs() < 0.01
}

fn adapt_control(
    mut c: Gd<godot::classes::Control>,
    hc: bool,
    large: bool,
    fonts: &(Option<Gd<Font>>, Option<Gd<Font>>),
) {
    for item in ["font_color", "default_color"] {
        if !c.has_theme_color_override(item) {
            continue;
        }
        let col = c.get_theme_color(item);
        let want = if hc && close(col, COL_DIM) {
            Some(HC_DIM)
        } else if hc && close(col, COL_TEXT) {
            Some(HC_TEXT)
        } else if !hc && close(col, HC_DIM) {
            Some(COL_DIM)
        } else if !hc && close(col, HC_TEXT) && col.a > 0.99 {
            Some(COL_TEXT)
        } else {
            None
        };
        if let Some(w) = want {
            c.add_theme_color_override(item, Color::from_rgba(w.r, w.g, w.b, col.a));
        }
    }
    // Larger text: only labels marked as body text (`body_text`, the theme's body types) and
    // the feed take the large font; the outlined HUD numbers and names packed into the player
    // frame and the quick bar keep theirs.
    let _ = (large, fonts);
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

/// The bitmap font with a dark outline baked in (`pixel_font_outline.png`, 9x10 cells; use
/// at size 10). Image fonts can't draw `outline_size` outlines, so text over the game world
/// uses this one.
pub fn outline_font() -> Option<Gd<Font>> {
    try_load::<Font>(FONT_OUTLINE)
}

/// Makes `l` use the outlined bitmap font (falls back to the regular one).
pub fn use_outline_font(l: &mut Gd<godot::classes::Label>) {
    if let Some(f) = outline_font() {
        l.add_theme_font_override("font", &f);
        l.add_theme_font_size_override("font_size", 10);
    }
}

/// Marks a label as body text (dialogue, toasts, captions, chat, HUD lines): it takes the
/// larger font with Settings -> Access -> Text size (theme type `BodyLabel`).
pub fn body_text(l: &mut Gd<godot::classes::Label>) {
    l.set_theme_type_variation("BodyLabel");
}

/// A real backing for text drawn over the game world: image fonts ignore `outline_size`, so
/// labels that asked for an outline got none. This adds a 1 px drop shadow (drawn with the
/// same glyphs, so it works with the bitmap font); `outline_size` stays for a TTF fallback.
pub fn text_shadow(l: &mut Gd<godot::classes::Label>) {
    l.add_theme_color_override("font_shadow_color", Color::from_rgba(0.0, 0.0, 0.03, 0.9));
    l.add_theme_constant_override("shadow_offset_x", 1);
    l.add_theme_constant_override("shadow_offset_y", 1);
}

/// Nameplate backing: a translucent dark strip exactly as wide as the text (theme type
/// `NameplateLabel`; size the label to its minimum size), plus a drop shadow, so names stay
/// readable over bright tiles and over each other.
pub fn world_text_backing(l: &mut Gd<godot::classes::Label>) {
    l.set_theme_type_variation("NameplateLabel");
    text_shadow(l);
}

/// A texture from `res://assets/...` if it exists (Godot caches loaded resources).
pub fn texture(path: &str) -> Option<Gd<Texture2D>> {
    try_load::<Texture2D>(path)
}

/// Cell `index` of a one-row atlas with `cell`-sized cells.
pub fn atlas_cell(path: &str, cell: Vector2, index: i32) -> Option<Gd<Texture2D>> {
    let tex = texture(path)?;
    let mut t = AtlasTexture::new_gd();
    t.set_atlas(&tex);
    t.set_region(Rect2::new(Vector2::new(index as f32 * cell.x, 0.0), cell));
    Some(t.upcast())
}

/// HUD status/connection icon from `assets/ui/hud_icons.png` (10x10 cells; order in
/// `ui/frontend.json`).
pub fn hud_icon(name: &str) -> Option<Gd<Texture2D>> {
    const ORDER: [&str; 11] = [
        "coin",
        "points",
        "fury",
        "solo",
        "online",
        "connecting",
        "host",
        "zone",
        "offline",
        "chat",
        "potion",
    ];
    let i = ORDER.iter().position(|n| *n == name)? as i32;
    atlas_cell(UI_HUD_ICONS, Vector2::new(10.0, 10.0), i)
}

/// Emote bubble `id` from `assets/ui/emotes.png` (18x18 cells, index = emote id).
pub fn emote_icon(id: u8) -> Option<Gd<Texture2D>> {
    atlas_cell(UI_EMOTES, Vector2::new(18.0, 18.0), i32::from(id))
}

/// 9-slice style box from a texture with per-side margins `[left, top, right, bottom]`.
pub fn nine_slice_margins(path: &str, m: [f32; 4]) -> Option<Gd<StyleBox>> {
    let tex = try_load::<Texture2D>(path)?;
    let mut s = StyleBoxTexture::new_gd();
    s.set_texture(&tex);
    for (side, v) in [
        godot::builtin::Side::LEFT,
        godot::builtin::Side::TOP,
        godot::builtin::Side::RIGHT,
        godot::builtin::Side::BOTTOM,
    ]
    .into_iter()
    .zip(m)
    {
        s.set_texture_margin(side, v);
        s.set_content_margin(side, (v - 2.0).max(2.0));
    }
    Some(s.upcast())
}

/// Style box for a named piece of the front-end art (flat fallback when missing).
pub fn piece_style(name: &str) -> Gd<StyleBox> {
    let (path, m, fallback): (&str, f32, (Color, Color)) = match name {
        "card" => (UI_CARD, 6.0, (COL_PANEL, COL_PANEL_BORDER)),
        "card_selected" => (UI_CARD_SELECTED, 6.0, (COL_BUTTON_HOVER, COL_ACCENT)),
        "bubble" => (
            UI_CHAT_BUBBLE,
            4.0,
            (Color::from_rgb(0.94, 0.90, 0.86), COL_INK),
        ),
        "level_badge" => (
            UI_LEVEL_BADGE,
            4.0,
            (Color::from_rgb(0.35, 0.15, 0.2), COL_INK),
        ),
        _ => (UI_HUD_PLATE, 6.0, (COL_PANEL, COL_PANEL_BORDER)),
    };
    nine_slice_m(path, Color::WHITE, m)
        .unwrap_or_else(|| flat(fallback.0, fallback.1, 1, 3.0).upcast())
}

/// A UI-kit piece as a 9-slice style box (see [`KIT`]); `None` when the art is missing.
pub fn kit(name: &str) -> Option<Gd<StyleBox>> {
    let (_, m) = KIT.iter().find(|(n, _)| *n == name)?;
    let mut s = nine_slice_margins(&format!("res://assets/ui/kit/{name}.png"), *m)?;
    if name == "focus" {
        // Drawn over the control: no content margin of its own.
        s.set_content_margin_all(0.0);
    }
    Some(s)
}

/// Kit piece with a flat fallback.
fn kit_or(name: &str, bg: Color, border: Color, margin: f32) -> Gd<StyleBox> {
    kit(name).unwrap_or_else(|| flat(bg, border, 1, margin).upcast())
}

fn nine_slice(path: &str, modulate: Color) -> Option<Gd<StyleBox>> {
    nine_slice_m(path, modulate, NINE_SLICE_MARGIN)
}

fn nine_slice_m(path: &str, modulate: Color, margin: f32) -> Option<Gd<StyleBox>> {
    let tex = try_load::<Texture2D>(path)?;
    let mut s = StyleBoxTexture::new_gd();
    s.set_texture(&tex);
    s.set_texture_margin_all(margin);
    s.set_content_margin_all((margin - 2.0).max(2.0));
    s.set_modulate(modulate);
    Some(s.upcast())
}

/// Content margins of `PromptPanel` (a prompt is one key cap high, so the strip hugs it).
fn prompt_margins(s: &mut Gd<StyleBox>) {
    s.set_content_margin(godot::builtin::Side::LEFT, 4.0);
    s.set_content_margin(godot::builtin::Side::RIGHT, 4.0);
    s.set_content_margin(godot::builtin::Side::TOP, 1.0);
    s.set_content_margin(godot::builtin::Side::BOTTOM, 1.0);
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
    let inset = kit_or(
        "inset",
        Color::from_rgba(0.05, 0.06, 0.09, 0.9),
        COL_PANEL_BORDER,
        4.0,
    );
    t.set_stylebox("panel", "InsetPanel", &inset);
    // HUD backing: translucent, borderless.
    t.set_type_variation("HudPanel", "PanelContainer");
    let hud = kit_or(
        "hud_strip",
        Color::from_rgba(0.04, 0.05, 0.08, 0.6),
        Color::TRANSPARENT_BLACK,
        3.0,
    );
    t.set_stylebox("panel", "HudPanel", &hud);

    // Nameplates over the world (`world_text_backing`): a dark strip as wide as the text.
    t.set_type_variation("NameplateLabel", "Label");
    let mut plate = StyleBoxFlat::new_gd();
    plate.set_bg_color(Color::from_rgba(0.02, 0.02, 0.06, 0.55));
    plate.set_corner_radius_all(0);
    plate.set_content_margin(godot::builtin::Side::LEFT, 1.0);
    plate.set_content_margin(godot::builtin::Side::RIGHT, 1.0);
    plate.set_content_margin(godot::builtin::Side::TOP, 0.0);
    plate.set_content_margin(godot::builtin::Side::BOTTOM, 0.0);
    plate.set_anti_aliased(false);
    t.set_stylebox("normal", "NameplateLabel", &plate);

    // Buttons.
    let normal = nine_slice_m(UI_BUTTON, Color::WHITE, BUTTON_MARGIN)
        .unwrap_or_else(|| flat(COL_BUTTON, COL_PANEL_BORDER, 1, 3.0).upcast());
    let hover = nine_slice_m(UI_BUTTON_HOVER, Color::WHITE, BUTTON_MARGIN)
        .unwrap_or_else(|| flat(COL_BUTTON_HOVER, COL_PANEL_BORDER, 1, 3.0).upcast());
    let pressed = nine_slice_m(UI_BUTTON_PRESSED, Color::WHITE, BUTTON_MARGIN)
        .unwrap_or_else(|| flat(COL_SLOT, COL_ACCENT, 1, 3.0).upcast());
    let focus = kit("focus")
        .or_else(|| nine_slice(UI_BUTTON_FOCUS, Color::WHITE))
        .unwrap_or_else(|| {
            let mut f = flat(Color::TRANSPARENT_BLACK, COL_ACCENT, 1, 3.0);
            f.set_draw_center(false);
            f.upcast()
        });
    // Disabled: the same button art, dimmed and flattened (was a near-invisible flat box, so
    // a disabled button such as the skill tree's Respec read as loose text).
    let disabled = nine_slice_m(
        UI_BUTTON,
        Color::from_rgba(0.5, 0.5, 0.58, 0.85),
        BUTTON_MARGIN,
    )
    .unwrap_or_else(|| flat(Color::from_rgba(0.12, 0.12, 0.15, 0.8), COL_BUTTON, 1, 3.0).upcast());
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

    // Tab buttons: the tab art (`tab_inactive` / `tab_active`); `TabButtonActive` is the open
    // tab (gold text). Shape tells them apart too: the open tab is taller and joins the panel.
    t.set_type_variation("TabButton", "Button");
    t.set_type_variation("TabButtonActive", "Button");
    let tab_m = [4.0, 4.0, 4.0, 2.0];
    if let (Some(off), Some(on)) = (
        nine_slice_margins(UI_TAB_INACTIVE, tab_m),
        nine_slice_margins(UI_TAB_ACTIVE, tab_m),
    ) {
        for (name, sb) in [
            ("normal", &off),
            ("hover", &on),
            ("pressed", &on),
            ("disabled", &off),
        ] {
            t.set_stylebox(name, "TabButton", sb);
        }
        for name in ["normal", "hover", "pressed", "disabled"] {
            t.set_stylebox(name, "TabButtonActive", &on);
        }
        t.set_stylebox("focus", "TabButtonActive", &focus);
        t.set_stylebox("focus", "TabButton", &focus);
    }
    t.set_color("font_color", "TabButton", COL_DIM);
    t.set_color("font_hover_color", "TabButton", COL_TEXT);
    t.set_color("font_focus_color", "TabButton", COL_ACCENT);
    t.set_color("font_color", "TabButtonActive", COL_ACCENT);
    t.set_color("font_hover_color", "TabButtonActive", COL_ACCENT);
    t.set_color("font_focus_color", "TabButtonActive", COL_ACCENT);
    t.set_color("font_pressed_color", "TabButtonActive", COL_ACCENT);
    // List rows (stations, lists): a quiet plate; `RowButtonSelected` is the chosen one.
    t.set_type_variation("RowButton", "Button");
    t.set_type_variation("RowButtonSelected", "Button");
    let row = kit_or("row_normal", COL_SLOT, COL_BUTTON, 3.0);
    let row_hover = kit_or("row_hover", COL_BUTTON, COL_PANEL_BORDER, 3.0);
    let row_sel = kit_or("row_selected", COL_BUTTON_HOVER, COL_ACCENT, 3.0);
    for (name, sb) in [
        ("normal", &row),
        ("hover", &row_hover),
        ("pressed", &row_sel),
        ("focus", &focus),
        ("disabled", &row),
    ] {
        t.set_stylebox(name, "RowButton", sb);
    }
    for (name, sb) in [
        ("normal", &row_sel),
        ("hover", &row_sel),
        ("pressed", &row_sel),
        ("focus", &focus),
        ("disabled", &row_sel),
    ] {
        t.set_stylebox(name, "RowButtonSelected", sb);
    }
    t.set_color("font_color", "RowButtonSelected", COL_ACCENT);
    // Scrollbars.
    let track = kit_or(
        "scroll_track",
        Color::from_rgba(0.0, 0.0, 0.0, 0.5),
        COL_BUTTON,
        0.0,
    );
    let grab = kit_or("scroll_grabber", COL_BUTTON_HOVER, COL_PANEL_BORDER, 0.0);
    let grab_hi = kit_or("scroll_grabber_hover", COL_PANEL_BORDER, COL_TEXT, 0.0);
    for ty in ["VScrollBar", "HScrollBar"] {
        t.set_stylebox("scroll", ty, &track);
        t.set_stylebox("scroll_focus", ty, &track);
        t.set_stylebox("grabber", ty, &grab);
        t.set_stylebox("grabber_highlight", ty, &grab_hi);
        t.set_stylebox("grabber_pressed", ty, &grab_hi);
    }
    // Tooltips (mouse hover).
    let tip = nine_slice_margins(UI_TOOLTIP, [4.0; 4])
        .unwrap_or_else(|| flat(COL_PANEL, COL_PANEL_BORDER, 1, 4.0).upcast());
    t.set_stylebox("panel", "TooltipPanel", &tip);
    t.set_color("font_color", "TooltipLabel", COL_TEXT);
    t.set_font_size("font_size", "TooltipLabel", FONT_SMALL);
    // Framed panels of the kit: a toast / tracker (gold), the onboarding hint (teal), a
    // translucent HUD strip.
    for (name, piece, bg, border, m) in [
        (
            "ToastPanel",
            "toast",
            Color::from_rgba(0.1, 0.07, 0.14, 0.92),
            COL_ACCENT,
            4.0,
        ),
        (
            "HintPanel",
            "hint",
            Color::from_rgba(0.08, 0.08, 0.14, 0.94),
            COL_HINT,
            5.0,
        ),
        (
            "HudStrip",
            "hud_strip",
            Color::from_rgba(0.03, 0.02, 0.06, 0.55),
            Color::TRANSPARENT_BLACK,
            2.0,
        ),
    ] {
        t.set_type_variation(name, "PanelContainer");
        t.set_stylebox("panel", name, &kit_or(piece, bg, border, m));
    }
    // The interaction prompt over the world (`glyphs::prompt_panel`): the HUD strip, tighter.
    t.set_type_variation("PromptPanel", "PanelContainer");
    let mut prompt = kit("prompt").unwrap_or_else(|| {
        kit_or(
            "hud_strip",
            Color::from_rgba(0.03, 0.02, 0.06, 0.55),
            Color::TRANSPARENT_BLACK,
            2.0,
        )
    });
    prompt_margins(&mut prompt);
    t.set_stylebox("panel", "PromptPanel", &prompt);
    // A label on the HUD strip (feed lines).
    t.set_type_variation("FeedLabel", "Label");
    t.set_stylebox(
        "normal",
        "FeedLabel",
        &kit_or(
            "hud_strip",
            Color::from_rgba(0.03, 0.02, 0.06, 0.55),
            Color::TRANSPARENT_BLACK,
            1.0,
        ),
    );
    t.set_font_size("font_size", "FeedLabel", FONT_SMALL);
    // The same strip for the world map's names (dense: keeps the small font with Larger text).
    t.set_type_variation("MapLabel", "Label");
    t.set_stylebox(
        "normal",
        "MapLabel",
        &kit_or(
            "hud_strip",
            Color::from_rgba(0.03, 0.02, 0.06, 0.55),
            Color::TRANSPARENT_BLACK,
            1.0,
        ),
    );
    t.set_font_size("font_size", "MapLabel", FONT_SMALL);
    t.set_type_variation("HintLabel", "Label");
    t.set_color("font_color", "HintLabel", COL_HINT);
    t.set_font_size("font_size", "HintLabel", FONT);
    // Item slots.
    t.set_type_variation("SlotButton", "Button");
    t.set_stylebox("normal", "SlotButton", &slot_style(None));
    t.set_stylebox("hover", "SlotButton", &slot_style(None));
    t.set_font_size("font_size", "SlotButton", FONT_SMALL);

    // Labels.
    t.set_color("font_color", "Label", COL_TEXT);
    t.set_font_size("font_size", "Label", FONT);
    t.set_type_variation("BodyLabel", "Label");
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
    // HUD bars: the generated frame + tiled fills (`bar_frame.png`, `bar_fill_*.png`).
    let frame = nine_slice_m(UI_BAR_FRAME, Color::WHITE, 3.0);
    for (name, fill_path, fill_col) in [
        ("HudHpBar", "res://assets/ui/bar_fill_hp.png", COL_HP),
        ("HudXpBar", "res://assets/ui/bar_fill_xp.png", COL_XP),
        ("HudResBar", "res://assets/ui/bar_fill_mana.png", COL_RES),
        // Kindle (ability resource): flat ember fill unless a texture is added.
        (
            "HudKindleBar",
            "res://assets/ui/bar_fill_kindle.png",
            COL_KINDLE,
        ),
    ] {
        t.set_type_variation(name, "ProgressBar");
        let bg = frame.clone().map_or_else(
            || bar_bg.clone().upcast(),
            |mut f| {
                f.set_content_margin_all(0.0);
                f
            },
        );
        t.set_stylebox("background", name, &bg);
        let fill = try_load::<Texture2D>(fill_path).map_or_else(
            || {
                let mut f = flat(fill_col, Color::TRANSPARENT_BLACK, 0, 0.0);
                f.set_expand_margin_all(-2.0);
                f.upcast::<StyleBox>()
            },
            |tex| {
                let mut s = StyleBoxTexture::new_gd();
                s.set_texture(&tex);
                s.set_h_axis_stretch_mode(godot::classes::style_box_texture::AxisStretchMode::TILE);
                s.set_v_axis_stretch_mode(
                    godot::classes::style_box_texture::AxisStretchMode::STRETCH,
                );
                s.set_expand_margin(godot::builtin::Side::TOP, -2.0);
                s.set_expand_margin(godot::builtin::Side::BOTTOM, -2.0);
                s.set_expand_margin(godot::builtin::Side::LEFT, -2.0);
                s.set_expand_margin(godot::builtin::Side::RIGHT, -2.0);
                s.upcast()
            },
        );
        t.set_stylebox("fill", name, &fill);
    }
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
    // Per-rarity frames from the UI art (`slot_<rarity>.png`), else a tinted plain slot.
    if let Some(r) = rarity {
        let name = format!("{r:?}").to_lowercase();
        if let Some(s) = nine_slice(&format!("res://assets/ui/slot_{name}.png"), Color::WHITE) {
            return s;
        }
    }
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
        Tone::Good => good(),
        Tone::Bad => bad(),
    }
}

/// "Better / ready" colour: green, or blue with Settings -> Status colours (colour-blind safe).
/// Text using it always carries a sign or a word too (`+3`, `READY`, `DOWN`).
pub fn good() -> Color {
    match (super::prefs::colorblind(), super::prefs::high_contrast()) {
        (true, false) => Color::from_rgb(0.40, 0.70, 1.0),
        (true, true) => Color::from_rgb(0.55, 0.80, 1.0),
        (false, false) => COL_GOOD,
        (false, true) => Color::from_rgb(0.55, 1.0, 0.55),
    }
}

/// Body text colour (white with Settings -> Access -> High contrast).
pub fn text() -> Color {
    if super::prefs::high_contrast() {
        HC_TEXT
    } else {
        COL_TEXT
    }
}

/// Secondary text colour (brighter with Settings -> Access -> High contrast).
pub fn dim() -> Color {
    if super::prefs::high_contrast() {
        HC_DIM
    } else {
        COL_DIM
    }
}

/// "Worse / danger" colour: red, or orange with the colour-blind setting.
pub fn bad() -> Color {
    match (super::prefs::colorblind(), super::prefs::high_contrast()) {
        (true, false) => Color::from_rgb(1.0, 0.62, 0.15),
        (true, true) => Color::from_rgb(1.0, 0.72, 0.35),
        (false, false) => COL_BAD,
        (false, true) => Color::from_rgb(1.0, 0.58, 0.55),
    }
}

/// Item icon: `res://assets/ui/items/item_<id>.png` if present, else the matching cell of the
/// generated icon atlas (`ui.json`): gear by its look (`<slot>_<NN>`), potions and materials by
/// name.
pub fn item_icon(def: u16) -> Option<Gd<Texture2D>> {
    if let Some(t) = try_load::<Texture2D>(&format!("res://assets/ui/items/item_{def}.png")) {
        return Some(t);
    }
    icon_by_key(&icon_key(def)?)
}

/// A cell of the generated icon atlas by its key in `assets/ui/ui.json` (ability, status,
/// relic icons, ...).
pub fn icon_by_key(key: &str) -> Option<Gd<Texture2D>> {
    let cell = ICONS.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(load_icon_cells)
            .get(key)
            .copied()
    })?;
    let atlas = try_load::<Texture2D>(UI_ICONS)?;
    let mut t = AtlasTexture::new_gd();
    t.set_atlas(&atlas);
    t.set_region(Rect2::new(
        Vector2::new(cell[0] as f32 * 16.0, cell[1] as f32 * 16.0),
        Vector2::new(16.0, 16.0),
    ));
    Some(t.upcast())
}

fn icon_key(def: u16) -> Option<String> {
    if let Some(k) = crate::logic::items::icon_hint(def) {
        return Some(k.to_owned());
    }
    if let Some(k) = crate::logic::kit::kit_icon_key(def) {
        return Some(k);
    }
    let d = item_def(def)?;
    if let Some((slot, v)) = d.visual {
        return Some(format!("{}_{v:02}", slot.as_str()));
    }
    let name = d.name.to_lowercase();
    Some(
        match d.kind {
            ItemKind::Potion(PotionEffect::Heal(_)) => "potion_health",
            ItemKind::Potion(_) => "potion_swift",
            _ if name.contains("shell") => "mat_shell",
            _ if name.contains("dust") => "drop_moth_dust",
            _ if name.contains("moss") => "mat_moss",
            _ if name.contains("crystal") => "mat_crystal",
            _ if name.contains("amber") => "mat_amber",
            _ => return None,
        }
        .to_owned(),
    )
}

fn load_icon_cells() -> std::collections::HashMap<String, [i32; 2]> {
    let mut out = std::collections::HashMap::new();
    if !godot::classes::FileAccess::file_exists(UI_MANIFEST) {
        return out;
    }
    let text = godot::classes::FileAccess::get_file_as_string(UI_MANIFEST).to_string();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return out;
    };
    for it in v["icons"]["items"].as_array().into_iter().flatten() {
        if let (Some(id), Some([x, y])) = (
            it["id"].as_str(),
            it["atlas"]
                .as_array()
                .and_then(|a| <[serde_json::Value; 2]>::try_from(a.clone()).ok()),
        ) && let (Some(x), Some(y)) = (x.as_i64(), y.as_i64())
        {
            out.insert(id.to_owned(), [x as i32, y as i32]);
        }
    }
    out
}

/// Styles a tab button: the open tab (`active`) uses the raised tab art and gold text, the
/// others the sunken art and dim text (shape and colour both tell them apart).
pub fn set_tab<T: Inherits<godot::classes::Control>>(b: &mut Gd<T>, active: bool) {
    b.upcast_mut::<godot::classes::Control>()
        .set_theme_type_variation(if active {
            "TabButtonActive"
        } else {
            "TabButton"
        });
}

/// Styles a list row button: `selected` adds the gold rule and tick.
pub fn set_row<T: Inherits<godot::classes::Control>>(b: &mut Gd<T>, selected: bool) {
    b.upcast_mut::<godot::classes::Control>()
        .set_theme_type_variation(if selected {
            "RowButtonSelected"
        } else {
            "RowButton"
        });
}

/// The details text of a list + details screen (character menu, skills, kit, stations): fills
/// the space its panel gives it, wraps, and scrolls (mouse wheel) instead of drawing past the
/// bottom of its box when the text is long.
pub fn details_text(min_width: f32, line_separation: i32) -> Gd<godot::classes::RichTextLabel> {
    let mut rt = godot::classes::RichTextLabel::new_alloc();
    rt.set_fit_content(false);
    rt.set_custom_minimum_size(Vector2::new(min_width, 24.0));
    rt.set_v_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
    rt.set_scroll_active(true);
    rt.set_clip_contents(true);
    rt.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
    rt.add_theme_constant_override("line_separation", line_separation);
    rt
}
