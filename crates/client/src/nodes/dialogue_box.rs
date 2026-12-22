//! The dialogue box: a pixel panel across the upper middle of the screen with the speaker's portrait,
//! name and role, typewriter text, the choices (keyboard / gamepad), and an input-glyph prompt.
//! Pure presentation: `game/quests.rs` owns the dialogue state and feeds this.

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{
    AtlasTexture, CanvasLayer, Control, GridContainer, HBoxContainer, Label, PanelContainer,
    Texture2D, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::sheet_sprite::{manifest, texture};
use super::{display, glyphs, theme};
use crate::logic::display::{EDGE, VIEW_W};

pub const NPCS_MANIFEST: &str = "res://assets/npcs/npcs.json";
const PORTRAIT: f32 = 48.0;
const BOX_W: f32 = 500.0;
/// Lowest box: the same height on screen at every UI scale, but room for two lines.
const BOX_H: f32 = 96.0;
const BOX_H_MIN: f32 = 76.0;
/// Under the player frame and the event tracker.
const BOX_Y: f32 = 62.0;
/// Above 100 % it is as wide as the view: clear of the row under the player frame too.
const BOX_Y_WIDE: f32 = 66.0;
/// Room beside the text: the portrait, the gap and the frame.
const SIDE: f32 = PORTRAIT + 28.0;
/// Longer choice lists stand in two columns above 100 % UI scale.
const ONE_COLUMN: usize = 6;
const COLUMN_GAP: f32 = 6.0;
/// Characters per second of the typewriter.
pub const TYPE_SPEED: f32 = 52.0;

/// Portrait frame of NPC sheet key `key` (frame 0 neutral, 1 talking).
pub fn portrait(key: &str, frame: u32) -> Option<Gd<Texture2D>> {
    let m = manifest(NPCS_MANIFEST);
    let def = m.get("portraits")?;
    let anim = def.animations.get(key)?;
    let tex = texture(&def.sheet)?;
    let mut at = AtlasTexture::new_gd();
    at.set_atlas(&tex);
    let [cw, ch] = def.cell;
    at.set_region(Rect2::new(
        Vector2::new(
            (frame.min(anim.frames - 1) * cw) as f32,
            (anim.row * ch) as f32,
        ),
        Vector2::new(cw as f32, ch as f32),
    ));
    Some(at.upcast())
}

pub struct DialogueBox {
    root: Gd<Control>,
    panel: Gd<PanelContainer>,
    portrait: Gd<TextureRect>,
    name: Gd<Label>,
    role: Gd<Label>,
    text: Gd<Label>,
    choices: Gd<GridContainer>,
    /// Width of the box at 100 %: narrower at a larger UI scale, so it can grow and still fit.
    width: f32,
    hint: Gd<HBoxContainer>,
    portrait_key: String,
    talk_frame: u32,
    /// Shown characters (typewriter), and the total.
    shown: f32,
    total: usize,
    epoch: u32,
    hint_state: Option<bool>,
}

fn label(text: &str, size: i32, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", size);
    l.add_theme_color_override("font_color", color);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

impl DialogueBox {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("DialogueBox");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);

        let mut panel = PanelContainer::new_alloc();
        // Upper middle: the camera keeps characters in the lower half, and the speakers stay in
        // view. It grows downwards, and the HUD gives way to it.
        display::hang(&mut panel.clone().upcast(), true);
        panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 6);

        let mut left = VBoxContainer::new_alloc();
        left.add_theme_constant_override("separation", 2);
        let mut portrait = TextureRect::new_alloc();
        portrait.set_custom_minimum_size(Vector2::new(PORTRAIT, PORTRAIT));
        portrait.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        left.add_child(&portrait);
        row.add_child(&left);

        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        col.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        let mut head = HBoxContainer::new_alloc();
        head.add_theme_constant_override("separation", 6);
        let mut name = label("", theme::FONT, theme::COL_ACCENT);
        theme::use_outline_font(&mut name);
        head.add_child(&name);
        let role = label("", theme::FONT_SMALL, theme::COL_DIM);
        head.add_child(&role);
        col.add_child(&head);
        let mut text = label("", theme::FONT_SMALL, theme::COL_TEXT);
        // Settings -> Access -> Text size.
        theme::body_text(&mut text);
        text.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        text.add_theme_constant_override("line_spacing", 1);
        // Wrapped as a whole: a word being typed does not jump to the next line.
        text.set_visible_characters_behavior(
            godot::classes::text_server::VisibleCharactersBehavior::CHARS_AFTER_SHAPING,
        );
        col.add_child(&text);
        let mut choices = GridContainer::new_alloc();
        choices.add_theme_constant_override("v_separation", 0);
        choices.add_theme_constant_override("h_separation", COLUMN_GAP as i32);
        col.add_child(&choices);
        let spacer = Control::new_alloc();
        let mut spacer = spacer;
        spacer.set_v_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        col.add_child(&spacer);
        let mut hint = HBoxContainer::new_alloc();
        hint.set_alignment(godot::classes::box_container::AlignmentMode::END);
        col.add_child(&hint);
        row.add_child(&col);
        panel.add_child(&row);
        root.add_child(&panel);
        layer.add_child(&root);
        let mut b = Self {
            root,
            panel,
            portrait,
            name,
            role,
            text,
            choices,
            width: 0.0,
            hint,
            portrait_key: String::new(),
            talk_frame: 0,
            shown: 0.0,
            total: 0,
            epoch: u32::MAX,
            hint_state: None,
        };
        b.fit();
        b
    }

    /// As wide as the UI scale leaves room for, and as tall as its lines (a container does not
    /// shrink by itself).
    fn fit(&mut self) {
        let scale = display::ui_scale();
        let room = (VIEW_W - 2.0 * EDGE) / scale;
        // Even, so that it is centred on whole pixels.
        let w = (room / 2.0).floor() * 2.0;
        let w = w.min(BOX_W);
        let h = (BOX_H / scale).round().max(BOX_H_MIN);
        if (w - self.width).abs() > 0.5 {
            self.width = w;
            let y = if scale > 1.0 { BOX_Y_WIDE } else { BOX_Y };
            self.panel.set_position(Vector2::new((VIEW_W - w) / 2.0, y));
            self.panel.set_custom_minimum_size(Vector2::new(w, h));
            self.text
                .set_custom_minimum_size(Vector2::new(w - SIDE, 0.0));
        }
        self.panel.set_size(Vector2::new(w, h));
    }

    /// Shows a new line: speaker (name, role, name colour, portrait key) and text.
    pub fn show_line(
        &mut self,
        name: &str,
        role: &str,
        color: Color,
        portrait_key: &str,
        text: &str,
    ) {
        self.name.set_text(name);
        self.name.add_theme_color_override("font_color", color);
        self.role.set_text(role);
        self.text.set_text(text);
        self.total = text.chars().count();
        self.shown = 0.0;
        self.text.set_visible_characters(0);
        self.portrait_key = portrait_key.to_owned();
        self.talk_frame = 0;
        let tex = portrait(portrait_key, 0);
        match tex {
            Some(t) => self.portrait.set_texture(&t),
            None => self.portrait.set_texture(Gd::<Texture2D>::null_arg()),
        }
        self.set_choices(&[], 0);
    }

    /// Advances the typewriter; returns how many new characters appeared.
    pub fn type_on(&mut self, dt: f32) -> usize {
        self.fit();
        if self.typing_done() {
            return 0;
        }
        let before = self.shown as usize;
        self.shown = (self.shown + dt * TYPE_SPEED).min(self.total as f32);
        let now = self.shown as usize;
        self.text.set_visible_characters(now as i32);
        // The portrait mouths along while text appears.
        let frame = u32::from((now / 3) % 2 == 1 && !self.typing_done());
        if frame != self.talk_frame {
            self.talk_frame = frame;
            if let Some(t) = portrait(&self.portrait_key, frame) {
                self.portrait.set_texture(&t);
            }
        }
        now - before
    }

    pub fn typing_done(&self) -> bool {
        self.shown as usize >= self.total
    }

    /// Shows the whole line at once (skip).
    pub fn finish_typing(&mut self) {
        self.shown = self.total as f32;
        self.text.set_visible_characters(-1);
        if let Some(t) = portrait(&self.portrait_key, 0) {
            self.portrait.set_texture(&t);
        }
        self.talk_frame = 0;
    }

    /// Choice rows (`>` marks the selected one).
    pub fn set_choices(&mut self, choices: &[String], sel: usize) {
        for mut c in self.choices.get_children().iter_shared() {
            self.choices.remove_child(&c);
            c.queue_free();
        }
        let two = choices.len() > ONE_COLUMN && display::ui_scale() > 1.0;
        let (cols, w) = if two {
            (2, ((self.width - SIDE - COLUMN_GAP) / 2.0).floor())
        } else {
            (1, self.width - SIDE)
        };
        self.choices.set_columns(cols as i32);
        let rows = choices.len().div_ceil(cols);
        // The grid fills row by row; the list reads (and Up / Down goes) down each column.
        for cell in 0..rows * cols {
            let i = cell / cols + (cell % cols) * rows;
            let Some(c) = choices.get(i) else {
                self.choices.add_child(&Control::new_alloc());
                continue;
            };
            let on = i == sel;
            let text = format!("{} {c}", if on { ">" } else { " " });
            let mut l = label(
                &text,
                theme::FONT_SMALL,
                if on {
                    theme::COL_ACCENT
                } else {
                    theme::COL_DIM
                },
            );
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(w, 0.0));
            l.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_BEGIN);
            self.choices.add_child(&l);
        }
    }

    /// Bottom-right prompt: "Next" (or "Choose") with the confirm glyph, plus "Skip" while text
    /// is still typing. Redrawn when the input device changes.
    pub fn set_hint(&mut self, choosing: bool) {
        let epoch = super::prefs::epoch();
        if self.hint_state == Some(choosing) && self.epoch == epoch {
            return;
        }
        self.hint_state = Some(choosing);
        self.epoch = epoch;
        for mut c in self.hint.get_children().iter_shared() {
            c.queue_free();
        }
        let text = if choosing { "Choose" } else { "Next" };
        let row = glyphs::prompt_row("jump", text, theme::COL_DIM);
        self.hint.add_child(&row);
        let row = glyphs::prompt_row("dash", "Leave", theme::COL_DIM);
        self.hint.add_child(&row);
    }

    /// The y below the box (it grows with its choices).
    pub fn bottom(&self) -> f32 {
        self.panel.get_position().y + self.panel.get_size().y
    }

    pub fn text(&self) -> String {
        self.text.get_text().to_string()
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
