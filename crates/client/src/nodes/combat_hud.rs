//! Screen-space combat HUD owned by the play session: compact party list (top right),
//! low-health vignette, downed/revive status line with a progress bar. Built in code; it sits on
//! its own `CanvasLayer` so it never conflicts with the main HUD.

use godot::classes::control::LayoutPreset;
use godot::classes::{
    CanvasLayer, ColorRect, Control, HBoxContainer, Label, Node2D, ProgressBar, Shader,
    ShaderMaterial, VBoxContainer,
};
use godot::prelude::*;

const VIGNETTE_SHADER: &str = "res://shaders/low_health_vignette.gdshader";

/// One party-list row.
pub struct PartyEntry {
    pub key: u32,
    pub name: String,
    pub level: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub downed: bool,
    pub dead: bool,
    pub is_me: bool,
    pub authority: bool,
}

struct Row {
    key: u32,
    label: Gd<Label>,
    bar: Gd<ProgressBar>,
}

pub struct CombatHud {
    layer: Gd<CanvasLayer>,
    vignette_mat: Gd<ShaderMaterial>,
    party_box: Gd<VBoxContainer>,
    rows: Vec<Row>,
    status: Gd<Label>,
    progress: Gd<ProgressBar>,
}

fn small_label(text: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", 8);
    l.add_theme_color_override("font_outline_color", Color::from_rgba8(0, 0, 0, 255));
    l.add_theme_constant_override("outline_size", 3);
    l
}

fn bar(w: f32, h: f32) -> Gd<ProgressBar> {
    let mut b = ProgressBar::new_alloc();
    b.set_show_percentage(false);
    b.set_custom_minimum_size(Vector2::new(w, h));
    b.set_max(1.0);
    b.set_step(0.0);
    b
}

impl CombatHud {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(5);
        layer.set_name("CombatHud");

        let mut mat = ShaderMaterial::new_gd();
        match godot::tools::try_load::<Shader>(VIGNETTE_SHADER) {
            Ok(shader) => mat.set_shader(&shader),
            Err(e) => godot_warn!("{VIGNETTE_SHADER}: {e}"),
        }
        let mut vignette = ColorRect::new_alloc();
        vignette.set_anchors_preset(LayoutPreset::FULL_RECT);
        vignette.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        vignette.set_material(&mat);
        layer.add_child(&vignette);

        let mut party_box = VBoxContainer::new_alloc();
        // Absolute position in the 640x360 base viewport, right below the top-right corner (the
        // main HUD panel sits top-left).
        party_box.set_position(Vector2::new(640.0 - 112.0, 4.0));
        party_box.set_custom_minimum_size(Vector2::new(108.0, 0.0));
        party_box.add_theme_constant_override("separation", 0);
        layer.add_child(&party_box);

        let mut center = VBoxContainer::new_alloc();
        center.set_position(Vector2::new(320.0 - 80.0, 30.0));
        center.set_custom_minimum_size(Vector2::new(160.0, 0.0));
        let mut status = small_label("");
        status.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        status.set_custom_minimum_size(Vector2::new(160.0, 0.0));
        let mut progress = bar(160.0, 5.0);
        progress.set_visible(false);
        center.add_child(&status);
        center.add_child(&progress);
        layer.add_child(&center);

        parent.add_child(&layer);
        Self {
            layer,
            vignette_mat: mat,
            party_box,
            rows: Vec::new(),
            status,
            progress,
        }
    }

    /// 0 = no vignette, 1 = full.
    pub fn set_vignette(&mut self, intensity: f32) {
        self.vignette_mat
            .set_shader_parameter("intensity", &intensity.clamp(0.0, 1.0).to_variant());
    }

    /// Centre status line and optional progress (0..1).
    pub fn set_status(&mut self, text: &str, progress: Option<f32>) {
        if self.status.get_text() != text {
            self.status.set_text(text);
        }
        match progress {
            Some(p) => {
                self.progress.set_visible(true);
                self.progress.set_value(f64::from(p.clamp(0.0, 1.0)));
            }
            None => self.progress.set_visible(false),
        }
    }

    /// Updates the party list (rows are rebuilt only when membership changes).
    pub fn set_party(&mut self, entries: &[PartyEntry]) {
        let same = self.rows.len() == entries.len()
            && self.rows.iter().zip(entries).all(|(r, e)| r.key == e.key);
        if !same {
            for child in self.party_box.get_children().iter_shared() {
                let mut child = child;
                child.queue_free();
            }
            self.rows.clear();
            // Solo: no party list.
            if entries.len() <= 1 {
                return;
            }
            for e in entries {
                let mut row = HBoxContainer::new_alloc();
                row.add_theme_constant_override("separation", 2);
                let mut label = small_label("");
                label.set_custom_minimum_size(Vector2::new(70.0, 0.0));
                label.set_clip_text(true);
                let mut b = bar(36.0, 4.0);
                b.set_position(Vector2::new(0.0, 4.0));
                let mut bar_center = Control::new_alloc();
                bar_center.set_custom_minimum_size(Vector2::new(36.0, 10.0));
                bar_center.add_child(&b);
                row.add_child(&label);
                row.add_child(&bar_center);
                self.party_box.add_child(&row);
                self.rows.push(Row {
                    key: e.key,
                    label,
                    bar: b,
                });
            }
        }
        for (r, e) in self.rows.iter_mut().zip(entries) {
            let mark = if e.authority { "*" } else { "" };
            let state = if e.dead {
                " x"
            } else if e.downed {
                " DOWN"
            } else {
                ""
            };
            let text = format!("{mark}{} {}{state}", e.name, e.level);
            if r.label.get_text() != text.as_str() {
                r.label.set_text(&text);
            }
            r.label.set_modulate(if e.downed || e.dead {
                Color::from_rgba8(255, 110, 110, 255)
            } else if e.is_me {
                Color::from_rgba8(255, 240, 170, 255)
            } else {
                Color::WHITE
            });
            let frac = if e.max_hp > 0 {
                e.hp as f32 / e.max_hp as f32
            } else {
                0.0
            };
            r.bar.set_value(f64::from(frac.clamp(0.0, 1.0)));
        }
    }

    pub fn free(&mut self) {
        self.layer.queue_free();
    }
}
