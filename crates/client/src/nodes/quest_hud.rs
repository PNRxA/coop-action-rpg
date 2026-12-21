//! The tracked-quest widget: a compact list under the HUD's status row (top left) — the quest
//! name, the current step, and its objectives with progress (done ones dimmed and ticked).
//! Also a short centred banner for quest moments ("New quest", "Quest complete").

use godot::classes::control::MouseFilter;
use godot::classes::{CanvasLayer, Control, Label, VBoxContainer};
use godot::prelude::*;

use super::theme;

/// Top-left corner of the tracker (under the player frame and the status row).
const POS: Vector2 = Vector2::new(6.0, 76.0);
const WIDTH: f32 = 168.0;

/// What the tracker shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tracked {
    pub quest: String,
    pub main: bool,
    pub step: String,
    /// (text, done, optional)
    pub lines: Vec<(String, bool, bool)>,
}

pub struct QuestHud {
    root: Gd<Control>,
    panel: Gd<godot::classes::PanelContainer>,
    list: Gd<VBoxContainer>,
    banner: Gd<Label>,
    sub: Gd<Label>,
    banner_t: f32,
    shown: Option<Tracked>,
    visible: bool,
}

fn label(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_theme_type_variation("DimLabel");
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override(
        "font_outline_color",
        Color::from_rgba(0.02, 0.02, 0.05, 1.0),
    );
    l.add_theme_constant_override("outline_size", 2);
    l.add_theme_constant_override("line_spacing", 0);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

/// The tracker's backing: a translucent dark strip so the text reads over any zone.
fn backing() -> Gd<godot::classes::StyleBoxFlat> {
    let mut sb = godot::classes::StyleBoxFlat::new_gd();
    sb.set_bg_color(Color::from_rgba(0.03, 0.02, 0.06, 0.55));
    sb.set_content_margin_all(3.0);
    sb.set_corner_radius_all(2);
    sb
}

impl QuestHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("QuestTracker");
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut panel = godot::classes::PanelContainer::new_alloc();
        panel.add_theme_stylebox_override("panel", &backing());
        panel.set_position(POS);
        panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut list = VBoxContainer::new_alloc();
        list.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
        list.add_theme_constant_override("separation", 0);
        list.set_mouse_filter(MouseFilter::IGNORE);
        panel.add_child(&list);
        root.add_child(&panel);
        let mut banner = label("", theme::COL_ACCENT);
        banner.add_theme_font_size_override("font_size", theme::FONT);
        banner.set_position(Vector2::new(120.0, 96.0));
        banner.set_size(Vector2::new(400.0, 14.0));
        banner.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        banner.set_visible(false);
        root.add_child(&banner);
        let mut sub = label("", theme::COL_TEXT);
        sub.set_position(Vector2::new(120.0, 110.0));
        sub.set_size(Vector2::new(400.0, 12.0));
        sub.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        sub.set_visible(false);
        root.add_child(&sub);
        layer.add_child(&root);
        Self {
            root,
            panel,
            list,
            banner,
            sub,
            banner_t: 0.0,
            shown: None,
            visible: true,
        }
    }

    /// Redraws the list when the tracked quest changes.
    pub fn set(&mut self, t: Option<Tracked>) {
        if self.shown == t {
            return;
        }
        for mut c in self.list.get_children().iter_shared() {
            c.queue_free();
        }
        self.panel.set_visible(t.is_some());
        // Shrink back to the content.
        self.panel.set_size(Vector2::ZERO);
        if let Some(t) = &t {
            let tag = if t.main { "" } else { "(side) " };
            let mut title = label(&format!("{tag}{}", t.quest), theme::COL_ACCENT);
            title.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            title.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
            self.list.add_child(&title);
            let mut step = label(&t.step, theme::COL_TEXT);
            step.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            step.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
            self.list.add_child(&step);
            for (text, done, optional) in &t.lines {
                let mark = if *done { "+" } else { "-" };
                let color = if *done {
                    theme::COL_GOOD.darkened(0.2)
                } else if *optional {
                    theme::COL_DIM
                } else {
                    theme::COL_TEXT
                };
                let mut l = label(&format!("{mark} {text}"), color);
                l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
                l.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
                self.list.add_child(&l);
            }
        }
        self.shown = t;
    }

    /// A centred two-line banner for a few seconds.
    pub fn banner(&mut self, title: &str, sub: &str, secs: f32) {
        self.banner.set_text(title);
        self.sub.set_text(sub);
        self.banner.set_visible(true);
        self.sub.set_visible(!sub.is_empty());
        self.banner_t = secs;
    }

    pub fn tick(&mut self, dt: f32) {
        if self.banner_t > 0.0 {
            self.banner_t -= dt;
            let a = self.banner_t.clamp(0.0, 1.0);
            let c = Color::from_rgba(1.0, 1.0, 1.0, a);
            self.banner.set_modulate(c);
            self.sub.set_modulate(c);
            if self.banner_t <= 0.0 {
                self.banner.set_visible(false);
                self.sub.set_visible(false);
            }
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        if v != self.visible {
            self.visible = v;
            self.root.set_visible(v);
        }
    }

    pub fn shown(&self) -> Option<&Tracked> {
        self.shown.as_ref()
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
