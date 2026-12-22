//! Skill XP toasts in play: small, non-intrusive lines under the top edge ("+12 Stonebreak",
//! merged while the same skill keeps gaining) and a brighter level-up line that pulses for a
//! moment ("Stonebreak 12!"); plus the name of the most recently trained skill under the HUD's
//! progress bar. Its own widget (canvas layer of the HUD), fed by `game/skills.rs`.

use godot::classes::control::MouseFilter;
use godot::classes::{CanvasLayer, Control, HBoxContainer, Label, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::hud::{outlined, tex_rect};
use super::theme;

const GAIN_SECS: f32 = 2.2;
const LEVEL_SECS: f32 = 4.0;
const MAX_ROWS: usize = 4;
/// Width of the toast column, centred on the 640 px screen.
const COL_W: f32 = 180.0;

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

struct Row {
    skill: String,
    root: Gd<PanelContainer>,
    label: Gd<Label>,
    amount: u32,
    t: f32,
    total: f32,
    level_up: bool,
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

fn strip(level_up: bool) -> Gd<PanelContainer> {
    let mut p = PanelContainer::new_alloc();
    // The UI kit: a level-up is a toast (gold frame), a gain a quiet HUD strip.
    p.set_theme_type_variation(if level_up { "ToastPanel" } else { "HudStrip" });
    p.set_mouse_filter(MouseFilter::IGNORE);
    p.set_h_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
    p
}

impl SkillToasts {
    /// Moves the toast column down (a world-event tracker sits above it).
    pub fn set_top(&mut self, y: f32) {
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
        root.add_child(&col);
        // Under the HUD's progress bar (player frame at 2,2; bar at 36,24 inside it).
        let mut current = outlined("", theme::COL_DIM);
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

    fn make_row(&mut self, skill: &str, icon: &str, text: &str, level_up: bool) -> Row {
        let mut p = strip(level_up);
        let mut h = HBoxContainer::new_alloc();
        h.add_theme_constant_override("separation", 3);
        h.set_mouse_filter(MouseFilter::IGNORE);
        let mut i = tex_rect(theme::icon_by_key(icon), Vector2::ZERO);
        i.set_custom_minimum_size(Vector2::new(16.0, 16.0));
        i.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        h.add_child(&i);
        let mut l = outlined(
            text,
            if level_up {
                theme::COL_ACCENT
            } else {
                theme::COL_TEXT
            },
        );
        l.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
        theme::body_text(&mut l);
        h.add_child(&l);
        p.add_child(&h);
        self.col.add_child(&p);
        let total = if level_up { LEVEL_SECS } else { GAIN_SECS };
        Row {
            skill: skill.to_owned(),
            root: p,
            label: l,
            amount: 0,
            t: total,
            total,
            level_up,
        }
    }

    fn trim(&mut self) {
        while self.rows.len() > MAX_ROWS {
            // Drop the oldest plain gain first, else the oldest row.
            let i = self.rows.iter().position(|r| !r.level_up).unwrap_or(0);
            let mut r = self.rows.remove(i);
            r.root.queue_free();
        }
    }

    /// `xp` gained in `skill` (merged into its line while that is still up).
    pub fn gain(&mut self, skill: &str, name: &str, icon: &str, xp: u32) {
        if let Some(r) = self
            .rows
            .iter_mut()
            .find(|r| r.skill == skill && !r.level_up && r.t > 0.4)
        {
            r.amount += xp;
            r.t = r.total;
            r.label.set_text(&format!("+{} {name}", r.amount));
            return;
        }
        let mut r = self.make_row(skill, icon, &format!("+{xp} {name}"), false);
        r.amount = xp;
        self.rows.push(r);
        self.trim();
    }

    /// `skill` reached `level` (`extra`: e.g. "+1 point").
    pub fn level_up(&mut self, skill: &str, name: &str, icon: &str, level: u16, extra: &str) {
        let text = if extra.is_empty() {
            format!("{name} {level}!")
        } else {
            format!("{name} {level}!  {extra}")
        };
        let r = self.make_row(skill, icon, &text, true);
        self.rows.push(r);
        self.highlight = 1.6;
        self.trim();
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
            0.5 + 0.5 * (self.highlight * 12.0).sin().abs()
        } else {
            0.0
        };
        self.current
            .add_theme_color_override("font_color", mix(theme::COL_DIM, theme::COL_ACCENT, pulse));
        for r in &mut self.rows {
            r.t -= dt;
            let a = (r.t / 0.5).clamp(0.0, 1.0);
            let mut m = Color::from_rgba(1.0, 1.0, 1.0, a);
            if r.level_up && r.total - r.t < 1.2 {
                // Brief flash when it appears.
                let k = ((r.total - r.t) * 10.0).sin().abs() * 0.35;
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
