//! Boss health bar (bottom centre): name, phase pips, HP bar with a trailing "recent damage"
//! segment, and a big centred banner for the intro / phase changes / victory. Its own
//! `CanvasLayer`, styled by `theme.rs`.

use godot::classes::control::LayoutPreset;
use godot::classes::{CanvasLayer, ColorRect, Control, Label, Node2D, PanelContainer};
use godot::prelude::*;

use super::theme;

const W: f32 = 300.0;
const BAR_H: f32 = 6.0;

pub struct BossHud {
    layer: Gd<CanvasLayer>,
    panel: Gd<PanelContainer>,
    name: Gd<Label>,
    fill: Gd<ColorRect>,
    trail: Gd<ColorRect>,
    pips: Vec<Gd<ColorRect>>,
    banner: Gd<Label>,
    banner_t: f32,
    shown_frac: f32,
    trail_frac: f32,
    visible: bool,
}

fn label(text: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_color_override("font_outline_color", Color::from_rgba8(0, 0, 0, 255));
    l.add_theme_constant_override("outline_size", 3);
    crate::nodes::theme::text_shadow(&mut l);
    l
}

fn rect(color: Color, x: f32, y: f32, w: f32, h: f32) -> Gd<ColorRect> {
    let mut r = ColorRect::new_alloc();
    r.set_color(color);
    r.set_position(Vector2::new(x, y));
    r.set_size(Vector2::new(w, h));
    r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    r
}

impl BossHud {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(6);
        layer.set_name("BossHud");
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        theme::apply(&mut root);

        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("HudPanel");
        panel.set_position(Vector2::new(320.0 - W / 2.0 - 6.0, 360.0 - 40.0));
        panel.set_custom_minimum_size(Vector2::new(W + 12.0, 30.0));
        panel.set_visible(false);
        let mut inner = Control::new_alloc();
        inner.set_custom_minimum_size(Vector2::new(W, 24.0));
        let mut name = label("");
        name.set_position(Vector2::new(0.0, -2.0));
        name.add_theme_color_override("font_color", theme::COL_ACCENT);
        inner.add_child(&name);
        let y = 14.0;
        inner.add_child(&rect(
            Color::from_rgba8(15, 10, 20, 255),
            -1.0,
            y - 1.0,
            W + 2.0,
            BAR_H + 2.0,
        ));
        let trail = rect(Color::from_rgba8(255, 230, 170, 255), 0.0, y, W, BAR_H);
        let fill = rect(Color::from_rgba8(220, 70, 60, 255), 0.0, y, W, BAR_H);
        inner.add_child(&trail);
        inner.add_child(&fill);
        // Phase pips (right of the name).
        let mut pips = Vec::new();
        for i in 0..3 {
            let p = rect(theme::COL_DIM, W - 30.0 + i as f32 * 10.0, 3.0, 7.0, 7.0);
            inner.add_child(&p);
            pips.push(p);
        }
        panel.add_child(&inner);
        root.add_child(&panel);

        let mut banner = label("");
        banner.set_theme_type_variation("TitleLabel");
        banner.add_theme_font_size_override("font_size", theme::FONT_TITLE);
        banner.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        banner.set_position(Vector2::new(0.0, 112.0));
        banner.set_custom_minimum_size(Vector2::new(640.0, 0.0));
        banner.add_theme_color_override("font_color", theme::COL_ACCENT);
        banner.set_visible(false);
        root.add_child(&banner);

        layer.add_child(&root);
        parent.add_child(&layer);
        Self {
            layer,
            panel,
            name,
            fill,
            trail,
            pips,
            banner,
            banner_t: 0.0,
            shown_frac: 1.0,
            trail_frac: 1.0,
            visible: false,
        }
    }

    /// Shows the bar for a running fight (`None` hides it).
    pub fn set(&mut self, fight: Option<(&str, i32, i32, u8, u8)>, dt: f32) {
        match fight {
            Some((name, hp, max_hp, phase, phases)) => {
                if !self.visible {
                    self.visible = true;
                    self.panel.set_visible(true);
                    self.shown_frac = 1.0;
                    self.trail_frac = 1.0;
                }
                if self.name.get_text() != name {
                    self.name.set_text(name);
                }
                let frac = (hp as f32 / max_hp.max(1) as f32).clamp(0.0, 1.0);
                self.shown_frac = frac;
                // The trail catches up after a short delay.
                if self.trail_frac < frac {
                    self.trail_frac = frac;
                } else {
                    self.trail_frac = (self.trail_frac - dt * 0.35).max(frac);
                }
                self.fill.set_size(Vector2::new(W * self.shown_frac, BAR_H));
                self.trail
                    .set_size(Vector2::new(W * self.trail_frac, BAR_H));
                for (i, p) in self.pips.iter_mut().enumerate() {
                    let i = i as u8;
                    p.set_visible(i < phases);
                    p.set_color(if i < phase {
                        theme::COL_BAD
                    } else {
                        theme::COL_DIM
                    });
                }
            }
            None => {
                if self.visible {
                    self.visible = false;
                    self.panel.set_visible(false);
                }
            }
        }
        if self.banner_t > 0.0 {
            self.banner_t -= dt;
            let a = self.banner_t.clamp(0.0, 1.0);
            self.banner.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            if self.banner_t <= 0.0 {
                self.banner.set_visible(false);
            }
        }
    }

    /// A big centred line for a few seconds.
    pub fn banner(&mut self, text: &str, secs: f32) {
        self.banner.set_text(text);
        self.banner.set_visible(true);
        self.banner_t = secs;
    }

    pub fn shown(&self) -> bool {
        self.visible
    }

    pub fn free(&mut self) {
        self.layer.queue_free();
    }
}
