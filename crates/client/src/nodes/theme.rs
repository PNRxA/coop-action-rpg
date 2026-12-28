//! The UI skin: the ONE place that decides how menus and the HUD look.
//!
//! Every screen calls [`apply`] on its root control, and the few per-widget looks (item slot
//! frames by rarity, text colours) come from the helpers here. The frames are the nine-slices of
//! `tools/artgen/redraw/ui_frames.py` (style: `docs/art/UI_STYLE.md`), listed in [`PIECES`] with
//! their margins; each has a flat fallback. A complete `theme.tres` under `godot/assets/ui/`
//! overrides everything.

use std::cell::RefCell;

use coop_protocol::Rarity;
use godot::classes::{
    AtlasTexture, Font, ResourceLoader, StyleBox, StyleBoxFlat, StyleBoxTexture, Texture2D, Theme,
};
use godot::prelude::*;

use crate::logic::items::{ItemKind, PotionEffect, Tone, item_def, rarity_rgb};
use crate::logic::typeface::{self, Cut};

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
/// Item icon atlas + its manifest (`icons.items[].id` -> atlas cell).
const UI_ICONS: &str = "res://assets/ui/icons.png";
const UI_MANIFEST: &str = "res://assets/ui/ui.json";
/// Front-end / HUD pieces (`tools/artgen/frontend_art.py`, described in `ui/frontend.json`).
const UI_HUD_ICONS: &str = "res://assets/ui/hud_icons.png";
const UI_EMOTES: &str = "res://assets/ui/emotes.png";
pub const UI_CHAT_BUBBLE: &str = "res://assets/ui/chat_bubble.png";
pub const UI_PORTRAIT: &str = "res://assets/ui/hud_portrait.png";
pub const UI_PORTRAIT_BACK: &str = "res://assets/ui/hud_portrait_back.png";
pub const UI_ABILITY_SLOT: &str = "res://assets/ui/ability_slot.png";
pub const UI_COOLDOWN: &str = "res://assets/ui/cooldown_mask.png";
pub const UI_STATUS_FRAME: &str = "res://assets/ui/status_frame.png";
pub const UI_CHAT_TAIL: &str = "res://assets/ui/chat_tail.png";
pub const UI_WHEEL_SLOT: &str = "res://assets/ui/wheel_slot.png";
pub const UI_WHEEL_SLOT_ACTIVE: &str = "res://assets/ui/wheel_slot_active.png";
pub const UI_TITLE_LOGO: &str = "res://assets/ui/title_logo.png";
pub const UI_MENU_BACKGROUND: &str = "res://assets/ui/menu_background.png";
/// Bold and outlined variants of the bitmap font (titles, HUD numbers over art).
pub const FONT_BOLD: &str = "res://assets/fonts/pixel_font_bold.png";
pub const FONT_OUTLINE: &str = "res://assets/fonts/pixel_font_outline.png";
/// Settings -> Access -> Text size: Large (`tools/artgen/redraw/ui_font.py`: 7x10 glyphs).
pub const FONT_LARGE: &str = "res://assets/fonts/pixel_font_large.png";
/// Text size: Largest (the same letters grown to 9x13).
pub const FONT_LARGEST: &str = "res://assets/fonts/pixel_font_largest.png";
const FONT_REGULAR: &str = "res://assets/fonts/pixel_font_regular.png";

/// High-contrast text colours (Settings -> Access -> High contrast).
pub const HC_TEXT: Color = rgb(0xffffff);
pub const HC_DIM: Color = rgb(0xdcdce8);
/// High-contrast surfaces: flat, near black, with a pale rim.
const HC_FACE: Color = rgb(0x08080d);
const HC_PIT: Color = rgb(0x000000);
const HC_RIM: Color = rgb(0xdcdce8);
const HC_RIM_DIM: Color = rgb(0x8c8f9e);

/// Patch margin of the window frame (`panel.png`), for `nodes/display.rs`' letterbox border.
pub const PANEL_MARGIN: i32 = 8;

/// One nine-slice of the interface art: the margins the engine keeps unstretched, the room it
/// leaves around the content, and how far it is drawn outside the control.
struct Piece {
    /// Under `assets/ui/`, without `.png`.
    name: &'static str,
    /// Left, top, right, bottom (the same as in `ui.json` / `kit/kit.json`; a test compares them).
    margins: [f32; 4],
    content: [f32; 4],
    expand: f32,
}

const fn piece(name: &'static str, margins: [f32; 4], content: [f32; 4]) -> Piece {
    Piece {
        name,
        margins,
        content,
        expand: 0.0,
    }
}

const PIECES: [Piece; 42] = [
    piece("panel", [8.0; 4], [6.0; 4]),
    piece("button_normal", [5.0, 5.0, 5.0, 6.0], [5.0, 3.0, 5.0, 3.0]),
    piece("button_hover", [5.0, 5.0, 5.0, 6.0], [5.0, 3.0, 5.0, 3.0]),
    // The label sinks with the button.
    piece("button_pressed", [5.0, 5.0, 5.0, 6.0], [5.0, 4.0, 5.0, 2.0]),
    piece(
        "button_disabled",
        [5.0, 5.0, 5.0, 6.0],
        [5.0, 3.0, 5.0, 3.0],
    ),
    piece("tab_active", [5.0, 5.0, 5.0, 2.0], [5.0, 3.0, 5.0, 2.0]),
    // Closed tabs start 2 px lower, and so do their labels.
    piece("tab_inactive", [5.0, 5.0, 5.0, 2.0], [5.0, 4.0, 5.0, 1.0]),
    piece("tab_hover", [5.0, 5.0, 5.0, 2.0], [5.0, 4.0, 5.0, 1.0]),
    piece("tooltip", [4.0; 4], [4.0; 4]),
    piece("nameplate", [4.0; 4], [3.0, 2.0, 3.0, 2.0]),
    piece("card", [6.0; 4], [6.0, 4.0, 6.0, 4.0]),
    piece("card_selected", [6.0; 4], [6.0, 4.0, 6.0, 4.0]),
    piece("hud_plate", [6.0; 4], [4.0; 4]),
    piece("level_badge", [4.0; 4], [2.0; 4]),
    piece("slot", [6.0; 4], [4.0; 4]),
    piece("slot_hover", [6.0; 4], [4.0; 4]),
    piece("slot_selected", [6.0; 4], [4.0; 4]),
    piece("cell", [6.0; 4], [2.0; 4]),
    piece("cell_hover", [6.0; 4], [2.0; 4]),
    piece("slot_common", [6.0; 4], [4.0; 4]),
    piece("slot_uncommon", [6.0; 4], [4.0; 4]),
    piece("slot_rare", [6.0; 4], [4.0; 4]),
    piece("slot_epic", [6.0; 4], [4.0; 4]),
    piece("slot_legendary", [6.0; 4], [4.0; 4]),
    piece("bar_frame", [3.0; 4], [0.0; 4]),
    piece("keycap", [4.0, 4.0, 4.0, 5.0], [3.0, 2.0, 3.0, 3.0]),
    piece("kit/row_normal", [6.0, 4.0, 4.0, 4.0], [6.0, 2.0, 4.0, 2.0]),
    piece("kit/row_hover", [6.0, 4.0, 4.0, 4.0], [6.0, 2.0, 4.0, 2.0]),
    piece(
        "kit/row_selected",
        [6.0, 4.0, 4.0, 4.0],
        [6.0, 2.0, 4.0, 2.0],
    ),
    piece("kit/inset", [4.0; 4], [4.0; 4]),
    piece("kit/hud_strip", [3.0; 4], [3.0, 2.0, 3.0, 2.0]),
    piece("kit/prompt", [5.0; 4], [5.0, 2.0, 5.0, 2.0]),
    piece("kit/toast", [5.0; 4], [5.0, 3.0, 5.0, 3.0]),
    piece("kit/hint", [6.0; 4], [7.0, 5.0, 6.0, 5.0]),
    piece("kit/scroll_track", [2.0, 3.0, 2.0, 3.0], [2.0; 4]),
    piece("kit/scroll_grabber", [2.0, 3.0, 2.0, 3.0], [2.0; 4]),
    piece("kit/scroll_grabber_hover", [2.0, 3.0, 2.0, 3.0], [2.0; 4]),
    piece("kit/edit", [4.0; 4], [4.0, 3.0, 4.0, 3.0]),
    piece("kit/edit_focus", [4.0; 4], [4.0, 3.0, 4.0, 3.0]),
    piece("kit/boss_frame", [6.0; 4], [0.0; 4]),
    piece("kit/slider", [3.0, 2.0, 3.0, 2.0], [3.0; 4]),
    piece("kit/slider_fill", [3.0, 2.0, 3.0, 2.0], [3.0; 4]),
];
/// The focus ring: drawn over the control and 3 px outside it.
const FOCUS: Piece = Piece {
    name: "kit/focus",
    margins: [7.0; 4],
    content: [0.0; 4],
    expand: 3.0,
};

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
pub const COL_KEY: Color = rgb(0xffe8a0);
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

pub const COL_INK: Color = rgb(0x150f22);
pub const COL_RES: Color = rgb(0x4470ac);
pub const COL_KINDLE: Color = rgb(0xf28a34);

thread_local! {
    static THEME: RefCell<Option<Gd<Theme>>> = const { RefCell::new(None) };
    static ICONS: RefCell<Option<std::collections::HashMap<String, [i32; 2]>>> =
        const { RefCell::new(None) };
    /// What a page of the bag asks for a hundred times.
    static ITEM_ICONS: RefCell<std::collections::HashMap<u16, Option<Gd<Texture2D>>>> =
        RefCell::default();
    static SLOT_STYLES: RefCell<std::collections::HashMap<Option<Rarity>, Gd<StyleBox>>> =
        RefCell::default();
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
    let hc = super::prefs::high_contrast();
    // Lines that appear over the game (a boss's name, a new quest, the zone) stand on the bare
    // picture; high contrast puts a dark band behind them.
    for (ty, base) in [("BannerTitle", "TitleLabel"), ("BannerLabel", "Label")] {
        t.set_type_variation(ty, base);
        if hc {
            let band = name_strip(alpha(HC_PIT, 0.85));
            t.set_stylebox("normal", ty, &band);
        }
    }
    // Titles keep the regular font (drawn at 2x it is the biggest text already).
    if let Some(regular) = try_load::<Font>(FONT_REGULAR) {
        t.set_font("font", "TitleLabel", &regular);
    }
    t.set_type_variation("TipLabel", "Label");
    let large = |n: u8| match n {
        0 => None,
        1 => try_load::<Font>(FONT_LARGE),
        _ => try_load::<Font>(FONT_LARGEST),
    };
    for ty in BODY_TYPES {
        if let Some(big) = large(size_of(ty)) {
            t.set_font("font", ty, &big);
        }
    }
    if let Some(big) = large(super::prefs::text_size()) {
        t.set_font("normal_font", "RichTextLabel", &big);
    }
    if plain() {
        apply_plain(t);
    }
    for n in 1..=2 {
        let ty = map_type(n);
        t.set_type_variation(ty, "MapLabel");
        let (font, px) = map_font(n);
        if let Some(f) = font {
            t.set_font("font", ty, &f);
        }
        t.set_font_size("font_size", ty, px);
    }
    // High contrast: opaque dark panels and strips with the same margins, white text, a thicker ring.
    if hc {
        for ty in ["Label", "BodyLabel", "FeedLabel", "TooltipLabel"] {
            t.set_color("font_color", ty, HC_TEXT);
        }
        t.set_color("font_color", "DimLabel", HC_DIM);
        t.set_color("font_color", "Button", HC_TEXT);
        t.set_color("font_disabled_color", "Button", HC_DIM);
        t.set_color("font_color", "TabButton", HC_DIM);
        t.set_color("font_color", "LineEdit", HC_TEXT);
        t.set_color("font_placeholder_color", "LineEdit", HC_DIM);
        t.set_color("default_color", "RichTextLabel", HC_TEXT);
        let solid = |bg: Color, border: Color, w: i32, m: [f32; 4]| -> Gd<StyleBox> {
            let mut f = flat(bg, border, w, 0.0);
            f.set_corner_radius_all(0);
            for (side, v) in SIDES.into_iter().zip(m) {
                f.set_content_margin(side, v);
            }
            f.upcast()
        };
        // The same room inside as the art leaves, so nothing moves when the option is switched.
        let room = |name: &str| {
            PIECES
                .iter()
                .find(|p| p.name == name)
                .map_or([4.0; 4], |p| p.content)
        };
        let strip = alpha(HC_PIT, 0.92);
        for (ty, name, bg, rim) in [
            ("PanelContainer", "panel", HC_FACE, HC_RIM),
            ("Panel", "panel", HC_FACE, HC_RIM),
            ("InsetPanel", "kit/inset", HC_PIT, HC_RIM_DIM),
            ("ToastPanel", "kit/toast", HC_FACE, COL_ACCENT),
            ("HintPanel", "kit/hint", HC_FACE, COL_HINT),
            ("PromptPanel", "kit/prompt", HC_FACE, HC_RIM_DIM),
            ("TooltipPanel", "tooltip", HC_FACE, HC_RIM),
        ] {
            t.set_stylebox("panel", ty, &solid(bg, rim, 1, room(name)));
        }
        for ty in ["HudPanel", "HudStrip"] {
            t.set_stylebox("panel", ty, &solid(strip, strip, 0, room("kit/hud_strip")));
        }
        for ty in ["FeedLabel", "MapLabel"] {
            t.set_stylebox("normal", ty, &solid(strip, strip, 0, [3.0, 1.0, 3.0, 1.0]));
        }
        t.set_stylebox("normal", "NameplateLabel", &name_strip(strip));
        // The ring, thicker.
        let mut focus = flat(Color::TRANSPARENT_BLACK, COL_ACCENT, 2, 0.0);
        focus.set_draw_center(false);
        focus.set_corner_radius_all(0);
        focus.set_expand_margin_all(3.0);
        for ty in [
            "Button",
            "TabButton",
            "TabButtonActive",
            "SlotButton",
            "OptionButton",
            "CheckBox",
            "CheckButton",
        ] {
            t.set_stylebox("focus", ty, &focus);
        }
        let mut inner = focus.duplicate_resource();
        inner.set_expand_margin_all(0.0);
        for ty in ["RowButton", "RowButtonSelected", "GridButton", "GridSlot"] {
            t.set_stylebox("focus", ty, &inner);
        }
        let field = solid(HC_PIT, COL_ACCENT, 2, room("kit/edit_focus"));
        t.set_stylebox("focus", "LineEdit", &field);
        t.set_stylebox("panel", "FocusRing", &focus);
    }
}

/// Theme types of body text: the ones that grow with Settings -> Access -> Text size.
const BODY_TYPES: [&str; 5] = [
    "BodyLabel",
    "HintLabel",
    "TipLabel",
    "FeedLabel",
    "TooltipLabel",
];

/// Text size of a hint card (`HintLabel`, `TipLabel`). With the UI scale over 100 % the largest
/// letters stop at large: scaled, those are larger still, and the card has to fit under a full
/// party list.
fn tip_size() -> u8 {
    let n = super::prefs::text_size();
    if SCALED.with(std::cell::Cell::get) {
        n.min(1)
    } else {
        n
    }
}

/// Text size of a theme type of body text.
fn size_of(ty: &str) -> u8 {
    match ty {
        "HintLabel" | "TipLabel" => tip_size(),
        _ => super::prefs::text_size(),
    }
}

thread_local! {
    /// The window is large enough for the smooth font (`nodes/display.rs`).
    static ROOMY: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    /// The UI is drawn larger than 100 %.
    static SCALED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PLAIN_FONTS: RefCell<std::collections::HashMap<Cut, Gd<Font>>> = RefCell::default();
}

/// Settings -> Access -> Plain typeface, in effect: asked for, and the window is large enough.
pub fn plain() -> bool {
    super::prefs::plain_font() && ROOMY.with(std::cell::Cell::get)
}

/// The window's size or the UI scale changed: below 1280x720 the pixel fonts stay, and see
/// [`tip_size`].
pub fn set_window(w: f32, h: f32, ui_scale: f32) {
    let ok = w >= typeface::MIN_WINDOW.0 && h >= typeface::MIN_WINDOW.1;
    let scaled = ui_scale > 1.0;
    let font = ROOMY.with(|r| r.replace(ok)) != ok && super::prefs::plain_font();
    let tips = SCALED.with(|r| r.replace(scaled)) != scaled && super::prefs::text_size() > 1;
    if font || tips {
        refresh();
        super::prefs::redraw_prompts();
    }
}

/// The engine's own smooth font, cut to the room of a pixel font. Its glyphs are made at the
/// window's resolution, so they are sharp at every size.
fn plain_cut(cut: Cut) -> Gd<Font> {
    PLAIN_FONTS.with(|m| {
        m.borrow_mut()
            .entry(cut)
            .or_insert_with(|| {
                use godot::classes::text_server::SpacingType;
                let mut f = godot::classes::FontVariation::new_gd();
                if let Some(base) = godot::classes::ThemeDb::singleton().get_fallback_font() {
                    f.set_base_font(&base);
                }
                let s = typeface::setting(cut);
                f.set_spacing(SpacingType::TOP, s.top);
                f.set_spacing(SpacingType::BOTTOM, s.bottom);
                f.upcast()
            })
            .clone()
    })
}

/// Every font and size of the theme in the smooth font.
fn apply_plain(t: &mut Gd<Theme>) {
    let px = |cut| typeface::setting(cut).px;
    t.set_default_font(&plain_cut(Cut::Regular));
    t.set_default_font_size(px(Cut::Regular));
    for ty in t.get_font_size_type_list().as_slice() {
        let ty = ty.to_string();
        let body = BODY_TYPES.contains(&ty.as_str()) || ty == "RichTextLabel";
        for item in t.get_font_size_list(&ty).as_slice() {
            let item = item.to_string();
            let cut = typeface::cut_of(t.get_font_size(&item, &ty), body, size_of(&ty));
            t.set_font_size(&item, &ty, px(cut));
            t.set_font(&item.replace("_size", ""), &ty, &plain_cut(cut));
        }
    }
    // (These have no size of their own in the theme.)
    for ty in ["BodyLabel", "HintLabel", "TipLabel", "FeedLabel"] {
        let cut = Cut::Body(size_of(ty));
        t.set_font("font", ty, &plain_cut(cut));
        t.set_font_size("font_size", ty, px(cut));
    }
}

/// How large the names on the world map may be (0..2): as the text size says, and with the UI scale,
/// which the full-screen map itself cannot follow.
pub fn map_size() -> u8 {
    let scale = super::display::ui_scale();
    let by_scale = if scale > 1.3 {
        2
    } else {
        u8::from(scale > 1.0)
    };
    super::prefs::text_size().max(by_scale)
}

/// Theme type of a map name of size `n`.
pub fn map_type(n: u8) -> &'static str {
    match n {
        0 => "MapLabel",
        1 => "MapLabelLarge",
        _ => "MapLabelLargest",
    }
}

/// Font and size of a map name of size `n`, to measure it.
pub fn map_font(n: u8) -> (Option<Gd<Font>>, i32) {
    if plain() {
        let cut = Cut::Body(n);
        return (Some(plain_cut(cut)), typeface::setting(cut).px);
    }
    let path = [FONT_REGULAR, FONT_LARGE, FONT_LARGEST][usize::from(n.min(2))];
    (try_load::<Font>(path), FONT_SMALL)
}

/// The size to measure or draw text of the pixel font's `size` with, in the font in effect
/// (labels are changed by themselves, [`adapt_tree`]).
pub fn font_px(size: i32) -> i32 {
    if plain() {
        typeface::setting(typeface::cut_of(size, false, 0)).px
    } else {
        size
    }
}

/// Swaps the text colours, fonts and sizes set on controls under `root` (and on the control
/// itself) to the current accessibility options and back. Run on every control that joins the
/// tree (`nodes/display.rs`) and on the whole tree when an option changes.
pub fn adapt_tree(root: Gd<godot::classes::Node>) {
    let (hc, plain) = (super::prefs::high_contrast(), plain());
    fn walk(n: Gd<godot::classes::Node>, hc: bool, plain: bool) {
        if let Ok(c) = n.clone().try_cast::<godot::classes::Control>() {
            adapt_control(c, hc, plain);
        }
        for ch in n.get_children().iter_shared() {
            walk(ch, hc, plain);
        }
    }
    walk(root, hc, plain);
}

/// [`adapt_tree`] for one control (no children).
pub fn adapt_one(c: Gd<godot::classes::Control>) {
    adapt_control(c, super::prefs::high_contrast(), plain());
}

/// What a control asked for before the plain typeface changed it: its font size, and whether it had
/// the outlined font.
const ASKED_PX: &str = "asked_px";
const ASKED_FONT: &str = "asked_font";

/// Puts one control's own font and size into the smooth font, or back.
fn adapt_font(c: &mut Gd<godot::classes::Control>, plain: bool) {
    use godot::classes::canvas_item::TextureFilter;
    let marked = c.has_meta(ASKED_PX);
    if !plain && !marked {
        return;
    }
    let rich = c.is_class("RichTextLabel");
    let label = rich || c.is_class("Label");
    let (font, size) = if rich {
        ("normal_font", "normal_font_size")
    } else {
        ("font", "font_size")
    };
    // What it asked for: remembered, or (first time, or set anew since) what it says now.
    let now = c
        .has_theme_font_size_override(size)
        .then(|| c.get_theme_font_size(size));
    let (mut px, mut path) = if marked {
        (
            c.get_meta(ASKED_PX).to::<i32>(),
            c.get_meta(ASKED_FONT).to::<GString>().to_string(),
        )
    } else {
        (0, String::new())
    };
    if let Some(n) = now
        && !(marked && n == c.get_meta("given_px").to::<i32>())
    {
        px = n;
    }
    if c.has_theme_font_override(font)
        && let Some(f) = c.get_theme_font(font)
    {
        let p = f.get_path().to_string();
        if !p.is_empty() {
            path = p;
        } else if !marked {
            // Made with the smooth font by a screen that measures its text itself.
            return;
        }
    }
    if !plain {
        for m in [ASKED_PX, ASKED_FONT, "given_px"] {
            c.remove_meta(m);
        }
        c.remove_theme_font_size_override(size);
        if px > 0 {
            c.add_theme_font_size_override(size, px);
        }
        c.remove_theme_font_override(font);
        if !path.is_empty()
            && let Some(f) = try_load::<Font>(&path)
        {
            c.add_theme_font_override(font, &f);
        }
        if path == FONT_OUTLINE {
            c.remove_theme_constant_override("outline_size");
            c.remove_theme_color_override("font_outline_color");
        }
        if label {
            c.set_texture_filter(TextureFilter::PARENT_NODE);
        }
        return;
    }
    c.set_meta(ASKED_PX, &px.to_variant());
    c.set_meta(ASKED_FONT, &path.to_variant());
    c.set_meta("given_px", &0i32.to_variant());
    // Text in the world is drawn at the world's 640x360: the smooth font would be a blur there.
    if c.is_inside_tree() && c.get_canvas_layer_node().is_none() {
        if label
            && path.is_empty()
            && let Some(f) = try_load::<Font>(FONT_REGULAR)
        {
            c.add_theme_font_override(font, &f);
        }
        return;
    }
    if label {
        c.set_texture_filter(TextureFilter::LINEAR);
    }
    let ty = c.get_theme_type_variation().to_string();
    let outlined = path == FONT_OUTLINE;
    let cut = if outlined {
        Cut::Outlined
    } else if path == FONT_LARGE {
        Cut::Body(1)
    } else if path == FONT_LARGEST {
        Cut::Body(2)
    } else if px == 0 {
        // Nothing of its own: the theme says it all.
        return;
    } else {
        let body = rich || BODY_TYPES.contains(&ty.as_str());
        typeface::cut_of(px, body, size_of(&ty))
    };
    let s = typeface::setting(cut);
    c.set_meta("given_px", &s.px.to_variant());
    c.add_theme_font_size_override(size, s.px);
    c.add_theme_font_override(font, &plain_cut(cut));
    if outlined {
        c.add_theme_constant_override("outline_size", 3);
        c.add_theme_color_override("font_outline_color", COL_INK);
    }
}

fn close(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.01 && (a.g - b.g).abs() < 0.01 && (a.b - b.b).abs() < 0.01
}

fn adapt_control(mut c: Gd<godot::classes::Control>, hc: bool, plain: bool) {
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
    // (Larger text needs nothing here: labels marked as body text take the theme's larger font.)
    adapt_font(&mut c, plain);
}

/// Drops the cached theme (call on shutdown so it isn't reported as leaked).
pub fn release() {
    THEME.with(|t| t.borrow_mut().take());
    PLAIN_FONTS.with(|m| m.borrow_mut().clear());
    ITEM_ICONS.with(|m| m.borrow_mut().clear());
    SLOT_STYLES.with(|m| m.borrow_mut().clear());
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

/// A font from `res://assets/fonts/...` if it exists.
pub fn font_file(path: &str) -> Option<Gd<Font>> {
    try_load::<Font>(path)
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

/// The text of a hint card: body text whose largest size waits for room ([`tip_size`]).
pub fn tip_text(l: &mut Gd<godot::classes::Label>) {
    l.set_theme_type_variation("TipLabel");
}

/// Height of a row of small text that cuts what is too long: a clipping label needs two pixels
/// more than its font.
pub fn clipping_row_h() -> f32 {
    font_px(FONT_SMALL) as f32 + 2.0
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

const SIDES: [godot::builtin::Side; 4] = [
    godot::builtin::Side::LEFT,
    godot::builtin::Side::TOP,
    godot::builtin::Side::RIGHT,
    godot::builtin::Side::BOTTOM,
];

/// 9-slice style box from a texture with per-side margins `[left, top, right, bottom]`.
pub fn nine_slice_margins(path: &str, m: [f32; 4]) -> Option<Gd<StyleBox>> {
    let tex = try_load::<Texture2D>(path)?;
    let mut s = StyleBoxTexture::new_gd();
    s.set_texture(&tex);
    for (side, v) in SIDES.into_iter().zip(m) {
        s.set_texture_margin(side, v);
        s.set_content_margin(side, (v - 2.0).max(2.0));
    }
    Some(s.upcast())
}

fn piece_box(p: &Piece) -> Option<Gd<StyleBox>> {
    let mut s = nine_slice_margins(&format!("res://assets/ui/{}.png", p.name), p.margins)?;
    for (side, v) in SIDES.into_iter().zip(p.content) {
        s.set_content_margin(side, v);
    }
    if p.expand > 0.0 {
        s.clone()
            .cast::<StyleBoxTexture>()
            .set_expand_margin_all(p.expand);
    }
    Some(s)
}

/// Style box for a named piece of the interface art (see [`PIECES`]; flat fallback when the art
/// is missing). `"bubble"` is the chat bubble.
pub fn piece_style(name: &str) -> Gd<StyleBox> {
    if name == "bubble" {
        return nine_slice_margins(UI_CHAT_BUBBLE, [4.0; 4])
            .unwrap_or_else(|| flat(COL_TEXT, COL_INK, 1, 2.0).upcast());
    }
    let p = PIECES.iter().find(|p| p.name == name);
    p.and_then(piece_box).unwrap_or_else(|| {
        let lit = ["hover", "selected", "active", "focus"]
            .iter()
            .any(|w| name.contains(w));
        let (bg, rim) = if lit {
            (COL_RAISED, COL_ACCENT)
        } else {
            (COL_FACE, COL_IRON)
        };
        flat(bg, rim, 1, p.map_or(3.0, |p| p.content[1])).upcast()
    })
}

/// The focus ring as a style box.
fn focus_style() -> Gd<StyleBox> {
    piece_box(&FOCUS).unwrap_or_else(|| {
        let mut f = flat(Color::TRANSPARENT_BLACK, COL_ACCENT, 1, 0.0);
        f.set_draw_center(false);
        f.upcast()
    })
}

/// Draws the focus ring around a control whose type has no focus look of its own (sliders).
pub fn show_focus<T: Inherits<godot::classes::Control>>(c: &Gd<T>) {
    let mut c = c.clone().upcast::<godot::classes::Control>();
    let mut ring = godot::classes::Panel::new_alloc();
    ring.set_theme_type_variation("FocusRing");
    ring.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    ring.set_anchors_preset(godot::classes::control::LayoutPreset::FULL_RECT);
    ring.set_visible(false);
    c.add_child(&ring);
    let mut on = ring.clone();
    c.signals()
        .focus_entered()
        .connect(move || on.set_visible(true));
    c.signals()
        .focus_exited()
        .connect(move || ring.set_visible(false));
}

fn build_theme() -> Gd<Theme> {
    let mut t = Theme::new_gd();
    t.set_default_font_size(FONT);
    if let Some(font) = UI_FONTS.iter().find_map(|p| try_load::<Font>(p)) {
        t.set_default_font(&font);
    }

    let panel = piece_style("panel");
    t.set_stylebox("panel", "PanelContainer", &panel);
    t.set_stylebox("panel", "Panel", &panel);
    // Boxes: details inside a window, HUD backings, "this happened", "learn this", the
    // interaction prompt.
    for (ty, name) in [
        ("InsetPanel", "kit/inset"),
        ("HudPanel", "kit/hud_strip"),
        ("HudStrip", "kit/hud_strip"),
        ("ToastPanel", "kit/toast"),
        ("HintPanel", "kit/hint"),
        ("PromptPanel", "kit/prompt"),
    ] {
        t.set_type_variation(ty, "PanelContainer");
        t.set_stylebox("panel", ty, &piece_style(name));
    }

    // Nameplates over the world (`world_text_backing`): a dark strip as wide as the text.
    t.set_type_variation("NameplateLabel", "Label");
    t.set_stylebox(
        "normal",
        "NameplateLabel",
        &name_strip(alpha(COL_PIT, 0.68)),
    );

    // Buttons. The focus ring is drawn over any of the other states.
    let focus = focus_style();
    t.set_type_variation("FocusRing", "Panel");
    t.set_stylebox("panel", "FocusRing", &focus);
    let button = |t: &mut Gd<Theme>, ty: &str, states: [&str; 4]| {
        for (state, name) in ["normal", "hover", "pressed", "disabled"]
            .into_iter()
            .zip(states)
        {
            t.set_stylebox(state, ty, &piece_style(name));
        }
        t.set_stylebox("focus", ty, &focus);
    };
    for ty in ["Button", "OptionButton"] {
        button(
            &mut t,
            ty,
            [
                "button_normal",
                "button_hover",
                "button_pressed",
                "button_disabled",
            ],
        );
        t.set_color("font_color", ty, COL_TEXT);
        t.set_color("font_hover_color", ty, COL_HOT);
        t.set_color("font_pressed_color", ty, COL_ACCENT);
        t.set_color("font_hover_pressed_color", ty, COL_ACCENT);
        t.set_color("font_focus_color", ty, COL_ACCENT);
        t.set_color("font_disabled_color", ty, COL_DIM);
        t.set_font_size("font_size", ty, FONT);
    }

    // Tab buttons: `TabButtonActive` is the open tab (gold text). Shape tells them apart too: the
    // open tab is taller, joins the panel and has lit rivets.
    t.set_type_variation("TabButton", "Button");
    t.set_type_variation("TabButtonActive", "Button");
    button(
        &mut t,
        "TabButton",
        ["tab_inactive", "tab_hover", "tab_active", "tab_inactive"],
    );
    button(&mut t, "TabButtonActive", ["tab_active"; 4]);
    t.set_color("font_color", "TabButton", COL_DIM);
    t.set_color("font_hover_color", "TabButton", COL_TEXT);
    t.set_color("font_focus_color", "TabButton", COL_ACCENT);
    for c in [
        "font_color",
        "font_hover_color",
        "font_focus_color",
        "font_pressed_color",
    ] {
        t.set_color(c, "TabButtonActive", COL_ACCENT);
    }
    // List rows (stations, lists): a quiet plate; `RowButtonSelected` is the chosen one.
    t.set_type_variation("RowButton", "Button");
    t.set_type_variation("RowButtonSelected", "Button");
    button(
        &mut t,
        "RowButton",
        [
            "kit/row_normal",
            "kit/row_hover",
            "kit/row_selected",
            "kit/row_normal",
        ],
    );
    button(&mut t, "RowButtonSelected", ["kit/row_selected"; 4]);
    // Rows fill a scroll list to its clipped edge: their ring stays inside them.
    let mut inner = focus.duplicate_resource();
    if let Ok(mut s) = inner.clone().try_cast::<StyleBoxTexture>() {
        s.set_expand_margin_all(0.0);
    }
    inner.set_content_margin_all(0.0);
    // The same for buttons and slots packed into a scrolling grid.
    t.set_type_variation("GridButton", "Button");
    t.set_type_variation("GridSlot", "SlotButton");
    for ty in ["RowButton", "RowButtonSelected", "GridButton", "GridSlot"] {
        t.set_stylebox("focus", ty, &inner);
    }
    t.set_color("font_color", "RowButtonSelected", COL_ACCENT);
    // Item slots.
    t.set_type_variation("SlotButton", "Button");
    button(
        &mut t,
        "SlotButton",
        ["slot", "slot_hover", "slot_selected", "slot"],
    );
    t.set_font_size("font_size", "SlotButton", FONT_SMALL);

    // Scrollbars.
    for ty in ["VScrollBar", "HScrollBar"] {
        for (state, name) in [
            ("scroll", "kit/scroll_track"),
            ("scroll_focus", "kit/scroll_track"),
            ("grabber", "kit/scroll_grabber"),
            ("grabber_highlight", "kit/scroll_grabber_hover"),
            ("grabber_pressed", "kit/scroll_grabber_hover"),
        ] {
            let mut s = piece_style(name);
            s.set_content_margin_all(2.0);
            t.set_stylebox(state, ty, &s);
        }
    }
    // Sliders: a little lantern on a groove that burns up to the value.
    for ty in ["HSlider", "VSlider"] {
        t.set_stylebox("slider", ty, &piece_style("kit/slider"));
        t.set_stylebox("grabber_area", ty, &piece_style("kit/slider_fill"));
        t.set_stylebox(
            "grabber_area_highlight",
            ty,
            &piece_style("kit/slider_fill"),
        );
    }
    // Symbols of the engine's own widgets.
    for (ty, icon, art) in [
        ("HSlider", "grabber", "slider_grabber"),
        ("HSlider", "grabber_highlight", "slider_grabber_hover"),
        ("HSlider", "grabber_disabled", "slider_grabber"),
        ("VSlider", "grabber", "slider_grabber"),
        ("VSlider", "grabber_highlight", "slider_grabber_hover"),
        ("VSlider", "grabber_disabled", "slider_grabber"),
        ("CheckBox", "checked", "check_on"),
        ("CheckBox", "checked_disabled", "check_on"),
        ("CheckBox", "radio_checked", "check_on"),
        ("CheckBox", "unchecked", "check_off"),
        ("CheckBox", "unchecked_disabled", "check_off"),
        ("CheckBox", "radio_unchecked", "check_off"),
        ("CheckButton", "checked", "check_on"),
        ("CheckButton", "checked_disabled", "check_on"),
        ("CheckButton", "unchecked", "check_off"),
        ("CheckButton", "unchecked_disabled", "check_off"),
        ("PopupMenu", "checked", "check_on"),
        ("PopupMenu", "unchecked", "check_off"),
        ("OptionButton", "arrow", "arrow"),
    ] {
        if let Some(tex) = texture(&format!("res://assets/ui/kit/{art}.png")) {
            t.set_icon(icon, ty, &tex);
        }
    }
    for ty in ["CheckBox", "CheckButton"] {
        for state in ["normal", "hover", "pressed", "hover_pressed", "disabled"] {
            t.set_stylebox(
                state,
                ty,
                &flat(Color::TRANSPARENT_BLACK, Color::TRANSPARENT_BLACK, 0, 2.0),
            );
        }
        t.set_stylebox("focus", ty, &focus);
        t.set_color("font_color", ty, COL_TEXT);
        t.set_color("font_hover_color", ty, COL_HOT);
        t.set_color("font_focus_color", ty, COL_ACCENT);
        t.set_color("font_pressed_color", ty, COL_TEXT);
        t.set_color("font_disabled_color", ty, COL_DIM);
        t.set_font_size("font_size", ty, FONT);
    }
    // Lists the engine opens or draws by itself.
    for ty in ["PopupMenu", "PopupPanel", "ItemList", "Tree", "TextEdit"] {
        let name = match ty {
            "PopupMenu" | "PopupPanel" => "tooltip",
            _ => "kit/inset",
        };
        let state = if ty == "TextEdit" { "normal" } else { "panel" };
        t.set_stylebox(state, ty, &piece_style(name));
        t.set_color("font_color", ty, COL_TEXT);
        t.set_font_size("font_size", ty, FONT_SMALL);
    }
    for (state, name) in [
        ("hovered", "kit/row_hover"),
        ("selected", "kit/row_selected"),
        ("selected_focus", "kit/row_selected"),
    ] {
        t.set_stylebox(state, "ItemList", &piece_style(name));
        t.set_stylebox(state, "Tree", &piece_style(name));
    }
    t.set_stylebox("hover", "PopupMenu", &piece_style("kit/row_hover"));
    for (ty, vertical) in [("HSeparator", false), ("VSeparator", true)] {
        let mut line = godot::classes::StyleBoxLine::new_gd();
        line.set_color(COL_IRON_DARK);
        line.set_thickness(1);
        line.set_vertical(vertical);
        t.set_stylebox("separator", ty, &line);
        t.set_constant("separation", ty, 4);
    }
    // Tooltips (mouse hover).
    t.set_stylebox("panel", "TooltipPanel", &piece_style("tooltip"));
    t.set_color("font_color", "TooltipLabel", COL_TEXT);
    t.set_font_size("font_size", "TooltipLabel", FONT_SMALL);
    // A label on the HUD strip (feed lines), and the same strip for the world map's names
    // (dense: keeps the small font with Larger text).
    for ty in ["FeedLabel", "MapLabel"] {
        t.set_type_variation(ty, "Label");
        let mut strip = piece_style("kit/hud_strip");
        strip.set_content_margin(godot::builtin::Side::TOP, 1.0);
        strip.set_content_margin(godot::builtin::Side::BOTTOM, 1.0);
        t.set_stylebox("normal", ty, &strip);
        t.set_font_size("font_size", ty, FONT_SMALL);
    }
    t.set_type_variation("HintLabel", "Label");
    t.set_color("font_color", "HintLabel", COL_HINT);
    t.set_font_size("font_size", "HintLabel", FONT);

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

    t.set_stylebox("normal", "LineEdit", &piece_style("kit/edit"));
    t.set_stylebox("read_only", "LineEdit", &piece_style("kit/edit"));
    t.set_stylebox("focus", "LineEdit", &piece_style("kit/edit_focus"));
    t.set_color("font_color", "LineEdit", COL_TEXT);
    t.set_color("font_placeholder_color", "LineEdit", COL_DIM);
    t.set_color("caret_color", "LineEdit", COL_ACCENT);
    t.set_color("selection_color", "LineEdit", COL_BRASS);
    t.set_font_size("font_size", "LineEdit", FONT);

    // Bars: a groove with a tiled fill (`bar_frame.png`, `bar_fill_*.png`). The `Hud*` ones
    // carry the art; the thin ones (party list, casts) are flat.
    let thin = flat(alpha(COL_PIT, 0.8), COL_PIT, 0, 0.0);
    for (name, fill, col) in [
        ("HudHpBar", "hp", COL_HP),
        ("HudXpBar", "xp", COL_PROGRESS),
        ("HudResBar", "mana", COL_RES),
        ("HudKindleBar", "kindle", COL_KINDLE),
    ] {
        t.set_type_variation(name, "ProgressBar");
        t.set_stylebox("background", name, &piece_style("bar_frame"));
        let fill = texture(&format!("res://assets/ui/bar_fill_{fill}.png")).map_or_else(
            || {
                let mut f = flat(col, Color::TRANSPARENT_BLACK, 0, 0.0);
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
                s.set_expand_margin_all(-2.0);
                s.upcast()
            },
        );
        t.set_stylebox("fill", name, &fill);
    }
    t.set_stylebox("background", "ProgressBar", &piece_style("bar_frame"));
    for (name, fill) in [
        ("HpBar", COL_HP),
        ("XpBar", COL_XP),
        ("CdBar", COL_ACCENT),
        ("KindleBar", COL_KINDLE),
    ] {
        t.set_type_variation(name, "ProgressBar");
        t.set_stylebox("background", name, &thin);
        t.set_stylebox("fill", name, &flat(fill, Color::TRANSPARENT_BLACK, 0, 0.0));
        t.set_font_size("font_size", name, FONT_SMALL);
    }
    t
}

/// A flat strip as wide as its text.
pub fn name_strip(bg: Color) -> Gd<StyleBoxFlat> {
    let mut plate = flat(bg, Color::TRANSPARENT_BLACK, 0, 0.0);
    plate.set_corner_radius_all(0);
    plate.set_content_margin(godot::builtin::Side::LEFT, 1.0);
    plate.set_content_margin(godot::builtin::Side::RIGHT, 1.0);
    plate
}

/// Frame for an item slot by the rarity of the item in it: rim, tint and one more corner stud
/// per grade.
pub fn slot_style(rarity: Option<Rarity>) -> Gd<StyleBox> {
    SLOT_STYLES.with(|m| {
        m.borrow_mut()
            .entry(rarity)
            .or_insert_with(|| match rarity {
                Some(r) => piece_style(&format!("slot_{r:?}").to_lowercase()),
                None => piece_style("slot"),
            })
            .clone()
    })
}

pub fn rarity_color(r: Rarity) -> Color {
    let [red, g, b] = rarity_rgb(r);
    Color::from_rgba8(red, g, b, 255)
}

pub fn tone_color(t: Tone) -> Color {
    match t {
        Tone::Title(r) => rarity_color(r),
        Tone::Normal => text(),
        Tone::Dim => dim(),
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

/// A small arrow, down or up: the way a list is ordered.
pub fn arrow(down: bool) -> Option<Gd<Texture2D>> {
    use godot::classes::image::Format;
    let mut img = godot::classes::Image::create_empty(7, 4, false, Format::RGBA8)?;
    for y in 0..4 {
        let wide = if down { 3 - y } else { y };
        for x in 3 - wide..=3 + wide {
            img.set_pixel(x, y, Color::WHITE);
        }
    }
    godot::classes::ImageTexture::create_from_image(&img).map(Gd::upcast)
}

/// Item icon: `res://assets/ui/items/item_<id>.png` if present, else the matching cell of the
/// generated icon atlas (`ui.json`): gear by its look (`<slot>_<NN>`), potions and materials by
/// name.
pub fn item_icon(def: u16) -> Option<Gd<Texture2D>> {
    ITEM_ICONS.with(|m| {
        m.borrow_mut()
            .entry(def)
            .or_insert_with(|| {
                try_load::<Texture2D>(&format!("res://assets/ui/items/item_{def}.png"))
                    .or_else(|| icon_by_key(&icon_key(def)?))
            })
            .clone()
    })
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

/// Width of `text` in the font of `l`.
pub fn text_width(l: &Gd<godot::classes::Label>, text: &str) -> f32 {
    l.get_theme_font("font").map_or(0.0, |f| {
        f.get_string_size_ex(text)
            .font_size(l.get_theme_font_size("font_size"))
            .done()
            .x
    })
}

/// A centred line over the game (`BannerLabel`, `BannerTitle`), after its text changed: its dark band
/// with high contrast is no wider than the words, or it would lie over the party list. Without a band
/// the label is `full` wide.
pub fn fit_banner(l: &mut Gd<godot::classes::Label>, full: f32) {
    let w = if super::prefs::high_contrast() {
        let text = l.get_text().to_string();
        (text_width(l, &text) + 10.0).ceil().min(full)
    } else {
        full
    };
    if l.get_size().x == w {
        return;
    }
    let (h, y) = (l.get_size().y, l.get_position().y);
    l.set_custom_minimum_size(Vector2::new(0.0, 0.0));
    l.set_size(Vector2::new(w, h));
    l.set_position(Vector2::new(((640.0 - w) / 2.0).round(), y));
}

/// A single line of `size` in a box `room` wide: with the plain typeface, whose capitals are wider than
/// the pixel font's the box was made for, it is drawn as much smaller as it takes to fit.
pub fn fit_width(l: &mut Gd<godot::classes::Label>, size: i32, room: f32) {
    let k = if plain() {
        let cut = typeface::cut_of(size, false, 0);
        let w = plain_cut(cut)
            .get_string_size_ex(&l.get_text())
            .font_size(typeface::setting(cut).px)
            .done()
            .x;
        (room / (w + 1.0)).min(1.0)
    } else {
        1.0
    };
    if l.get_scale().x != k {
        l.set_scale(Vector2::new(k, k));
        let h = l.get_size().y;
        l.set_size(Vector2::new(room / k, h));
    }
}

/// Width of `text` in the UI's own font at the small size, for a label that is not in the tree
/// yet (it doesn't know its font before).
pub fn small_text_width(text: &str) -> f32 {
    ui_theme().get_default_font().map_or(0.0, |f| {
        f.get_string_size_ex(text)
            .font_size(font_px(FONT_SMALL))
            .done()
            .x
    })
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
    super::speech::details_box(&mut rt);
    rt.set_fit_content(false);
    rt.set_custom_minimum_size(Vector2::new(min_width, 24.0));
    rt.set_v_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
    rt.set_scroll_active(true);
    rt.set_clip_contents(true);
    rt.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
    rt.add_theme_constant_override("line_separation", line_separation);
    rt
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The margins here are the ones the art was drawn for.
    #[test]
    fn nine_slice_margins_match_the_art() {
        let ui: serde_json::Value =
            serde_json::from_str(include_str!("../../../../godot/assets/ui/ui.json")).unwrap();
        let kit: serde_json::Value =
            serde_json::from_str(include_str!("../../../../godot/assets/ui/kit/kit.json")).unwrap();
        for p in PIECES.iter().chain([&FOCUS]) {
            let entry = match p.name.strip_prefix("kit/") {
                Some(n) => &kit["nine_slice"][n],
                None => &ui["nine_slice"][p.name],
            };
            let m: Vec<f64> = entry["margins"]
                .as_array()
                .unwrap_or_else(|| panic!("{}: not in the manifest", p.name))
                .iter()
                .filter_map(serde_json::Value::as_f64)
                .collect();
            assert_eq!(m, p.margins.map(f64::from), "{}", p.name);
        }
    }
}
