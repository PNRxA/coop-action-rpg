//! Skill level-up toasts in play: a line under the top edge that pulses for a moment
//! ("Stonebreak 12!"); plus the name and level of the most recently trained skill under the
//! HUD's progress bar. That strip is all a plain XP gain shows: it never pops up a line. Its own
//! widget (canvas layer of the HUD), fed by `game/skills.rs`.

use godot::classes::control::MouseFilter;
use godot::classes::{CanvasLayer, Control, HBoxContainer, Label, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::hud::{outlined, tex_rect};
use super::theme;

const LEVEL_SECS: f32 = 4.0;
const MAX_ROWS: usize = 4;
/// Width of the toast column, centred on the 640 px screen.
const COL_W: f32 = 180.0;
/// Below the player frame.
const UNDER_FRAME: f32 = 50.0;

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

struct Row {
    root: Gd<PanelContainer>,
    label: Gd<Label>,
    /// Seconds left, and since it came.
    t: f32,
    age: f32,
}

pub struct SkillToasts {
    root: Gd<Control>,
    col: Gd<VBoxContainer>,
    rows: Vec<Row>,
    current: Gd<Label>,
    current_text: String,
    /// Seconds of the HUD highlight after a level-up.
    pub highlight: f32,
}

impl SkillToasts {
    /// Moves the toast column down (a world-event tracker sits above it).
    pub fn set_top(&mut self, y: f32) {
        // Above 100 % the column is wide enough to run into the player frame: under it.
        let y = if super::display::ui_scale() > 1.0 {
            y.max(UNDER_FRAME)
        } else {
            y
        };
        let p = self.col.get_position();
        if (p.y - y).abs() > 0.5 {
            self.col.set_position(Vector2::new(p.x, y));
        }
    }

    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("SkillToasts");
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_position(Vector2::ZERO);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut col = VBoxContainer::new_alloc();
        col.set_position(Vector2::new((640.0 - COL_W) / 2.0, 30.0));
        col.set_size(Vector2::new(COL_W, 80.0));
        col.add_theme_constant_override("separation", 1);
        col.set_mouse_filter(MouseFilter::IGNORE);
        // It can start halfway down the view, under a dialogue box.
        super::display::hang(&mut col.clone().upcast(), false);
        root.add_child(&col);
        // Under the HUD's progress bar (player frame at 2,2; bar at 36,24 inside it).
        let mut current = outlined("", theme::dim());
        current.set_position(Vector2::new(40.0, 30.0));
        current.set_size(Vector2::new(128.0, 10.0));
        current.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        current.set_clip_text(true);
        root.add_child(&current);
        layer.add_child(&root);
        Self {
            root,
            col,
            rows: Vec::new(),
            current,
            current_text: String::new(),
            highlight: 0.0,
        }
    }

    /// The skill called `name` reached `level` (`extra`: e.g. "+1 point").
    pub fn level_up(&mut self, name: &str, icon: &str, level: u16, extra: &str) {
        let text = if extra.is_empty() {
            format!("{name} {level}!")
        } else {
            format!("{name} {level}!  {extra}")
        };
        super::notices::log("toast", &text);
        let mut p = PanelContainer::new_alloc();
        p.set_theme_type_variation("ToastPanel");
        p.set_mouse_filter(MouseFilter::IGNORE);
        p.set_h_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
        let mut h = HBoxContainer::new_alloc();
        h.add_theme_constant_override("separation", 3);
        h.set_mouse_filter(MouseFilter::IGNORE);
        let mut i = tex_rect(theme::icon_by_key(icon), Vector2::ZERO);
        i.set_custom_minimum_size(Vector2::new(16.0, 16.0));
        i.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        h.add_child(&i);
        let mut l = outlined(&text, theme::COL_ACCENT);
        l.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
        theme::body_text(&mut l);
        h.add_child(&l);
        p.add_child(&h);
        self.col.add_child(&p);
        self.rows.push(Row {
            root: p,
            label: l,
            t: super::notices::secs(LEVEL_SECS),
            age: 0.0,
        });
        self.highlight = 1.6;
        while self.rows.len() > MAX_ROWS {
            let mut r = self.rows.remove(0);
            r.root.queue_free();
        }
    }

    /// Moves the skill name under the HUD's progress bar (it moves down when the kindle meter
    /// is mounted; the name used to sit on the bar).
    pub fn set_current_y(&mut self, y: f32) {
        let p = self.current.get_position();
        if (p.y - y).abs() > 0.5 {
            self.current.set_position(Vector2::new(p.x, y));
        }
    }

    /// The skill shown on the HUD's progress bar.
    pub fn set_current(&mut self, text: &str) {
        if text != self.current_text {
            self.current_text = text.to_owned();
            self.current.set_text(text);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.highlight = (self.highlight - dt).max(0.0);
        let pulse = if self.highlight > 0.0 {
            super::prefs::steady_fast(0.5 + 0.5 * (self.highlight * 12.0).sin().abs(), 1.0)
        } else {
            0.0
        };
        self.current
            .add_theme_color_override("font_color", mix(theme::dim(), theme::COL_ACCENT, pulse));
        for r in &mut self.rows {
            r.t -= dt;
            r.age += dt;
            let a = (r.t / 0.5).clamp(0.0, 1.0);
            let mut m = Color::from_rgba(1.0, 1.0, 1.0, a);
            if r.age < 1.2 {
                // Brief flash when it appears.
                let k = super::prefs::steady_fast((r.age * 10.0).sin().abs() * 0.35, 0.0);
                m = Color::from_rgba(1.0 + k, 1.0 + k, 1.0, a);
            }
            r.root.set_modulate(m);
        }
        let mut i = 0;
        while i < self.rows.len() {
            if self.rows[i].t <= 0.0 {
                let mut r = self.rows.remove(i);
                r.root.queue_free();
            } else {
                i += 1;
            }
        }
    }

    /// Lines up now (tests / screenshots).
    /// Only the newest toast shows (`one`): under a grown dialogue box there is no room for more.
    pub fn set_single(&mut self, one: bool) {
        let n = self.rows.len();
        for (i, r) in self.rows.iter_mut().enumerate() {
            let on = !one || i + 1 == n;
            if r.root.is_visible() != on {
                r.root.set_visible(on);
            }
        }
    }

    /// Bottom edge of the toasts on screen (at 100 %).
    pub fn bottom(&self) -> Option<f32> {
        (!self.rows.is_empty())
            .then(|| self.col.get_position().y + self.col.get_combined_minimum_size().y)
    }

    pub fn texts(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|r| r.label.get_text().to_string())
            .collect()
    }

    pub fn set_visible(&mut self, v: bool) {
        self.root.set_visible(v);
    }

    pub fn is_visible(&self) -> bool {
        self.root.is_visible()
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
