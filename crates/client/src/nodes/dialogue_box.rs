//! The dialogue box: a pixel panel across the upper middle of the screen with the speaker's portrait,
//! name and role, typewriter text, the choices (keyboard / gamepad), and an input-glyph prompt.
//! Pure presentation: `game/quests.rs` owns the dialogue state and feeds this.

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{
    AtlasTexture, CanvasLayer, Control, HBoxContainer, Label, PanelContainer, Texture2D,
    TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::sheet_sprite::{manifest, texture};
use super::{glyphs, theme};

pub const NPCS_MANIFEST: &str = "res://assets/npcs/npcs.json";
const PORTRAIT: f32 = 48.0;
const BOX_W: f32 = 500.0;
const BOX_H: f32 = 96.0;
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
    choices: Gd<VBoxContainer>,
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
        // Upper middle: the camera keeps characters in the lower half, and the speakers stay in view.
        panel.set_position(Vector2::new((640.0 - BOX_W) / 2.0, 62.0));
        panel.set_size(Vector2::new(BOX_W, BOX_H));
        panel.set_custom_minimum_size(Vector2::new(BOX_W, BOX_H));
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
        text.set_custom_minimum_size(Vector2::new(BOX_W - PORTRAIT - 28.0, 0.0));
        text.add_theme_constant_override("line_spacing", 1);
        col.add_child(&text);
        let mut choices = VBoxContainer::new_alloc();
        choices.add_theme_constant_override("separation", 0);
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
        Self {
            root,
            panel,
            portrait,
            name,
            role,
            text,
            choices,
            hint,
            portrait_key: String::new(),
            talk_frame: 0,
            shown: 0.0,
            total: 0,
            epoch: u32::MAX,
            hint_state: None,
        }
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
            c.queue_free();
        }
        for (i, c) in choices.iter().enumerate() {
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
            l.set_custom_minimum_size(Vector2::new(BOX_W - PORTRAIT - 28.0, 0.0));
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
