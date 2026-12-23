//! Boss health bar (bottom centre; a mini-boss's at the top where the fight itself is down there): name, phase pips, HP bar with a trailing "recent damage"
//! segment, and a big centred banner for the intro / phase changes / victory. Its own
//! `CanvasLayer`, styled by `theme.rs`.

use godot::classes::control::LayoutPreset;
use godot::classes::{
    CanvasLayer, ColorRect, Control, Label, Node2D, Panel, PanelContainer, Texture2D, TextureRect,
};
use godot::prelude::*;

use super::hud::tex_rect;
use super::{display, theme};

const W: f32 = 300.0;
/// A mini-boss's bar.
const MINI_W: f32 = 210.0;
const BAR_H: f32 = 6.0;

pub struct BossHud {
    layer: Gd<CanvasLayer>,
    panel: Gd<PanelContainer>,
    name: Gd<Label>,
    fill: Gd<ColorRect>,
    trail: Gd<ColorRect>,
    pips: Vec<Gd<TextureRect>>,
    /// Phase marks: still to come, reached.
    pip_art: [Option<Gd<Texture2D>>; 2],
    banner: Gd<Label>,
    banner_t: f32,
    shown_frac: f32,
    trail_frac: f32,
    visible: bool,
    /// How wide the bar is now (a mini-boss's is smaller), and what is as wide as it.
    width: f32,
    /// It hangs at the top, not at the foot.
    top: bool,
    trough: Gd<Panel>,
    inner: Gd<Control>,
}

fn label(text: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_color_override("font_outline_color", theme::COL_PIT);
    l.add_theme_constant_override("outline_size", 3);
    theme::text_shadow(&mut l);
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
        // The trough reaches 4 px past the bar at the sides, 3 px above and below it.
        let y = 14.0;
        let mut trough = Panel::new_alloc();
        trough.add_theme_stylebox_override("panel", &theme::piece_style("kit/boss_frame"));
        trough.set_position(Vector2::new(-4.0, y - 3.0));
        trough.set_size(Vector2::new(W + 8.0, BAR_H + 6.0));
        trough.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        inner.add_child(&trough);
        let trail = rect(theme::COL_HOT, 0.0, y, W, BAR_H);
        let mut fill = rect(theme::COL_HP, 0.0, y, W, BAR_H);
        // Lit along the top, dark along the foot, like the player's bar.
        for (color, top, h) in [
            (theme::COL_HP.lightened(0.35), 0.0, 1.0),
            (theme::COL_HP.darkened(0.35), BAR_H - 2.0, 2.0),
        ] {
            let mut band = rect(color, 0.0, top, 0.0, h);
            band.set_anchor(godot::builtin::Side::RIGHT, 1.0);
            fill.add_child(&band);
        }
        inner.add_child(&trail);
        inner.add_child(&fill);
        // Phase pips (right of the name).
        let mut pips = Vec::new();
        for i in 0..3 {
            let p = tex_rect(None, Vector2::new(W - 28.0 + i as f32 * 10.0, 1.0));
            inner.add_child(&p);
            pips.push(p);
        }
        panel.add_child(&inner);
        root.add_child(&panel);

        let mut banner = label("");
        banner.set_theme_type_variation("BannerTitle");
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
            pip_art: ["pip_off", "pip_on"]
                .map(|n| theme::texture(&format!("res://assets/ui/kit/{n}.png"))),
            banner,
            banner_t: 0.0,
            shown_frac: 1.0,
            trail_frac: 1.0,
            visible: false,
            width: W,
            top: false,
            trough,
            inner,
        }
    }

    /// Puts the frame at the foot of the screen, `w` wide.
    fn at_foot(&mut self, w: f32) {
        if self.width == w && !self.top {
            return;
        }
        if std::mem::take(&mut self.top) {
            display::unhang(&mut self.panel.clone().upcast());
        }
        self.resize(w);
        self.panel
            .set_position(Vector2::new(320.0 - w / 2.0 - 6.0, 360.0 - 40.0));
    }

    /// Puts it at the top, between the player frame and the party list, `y` px down.
    fn at_top(&mut self, y: f32) {
        self.top = true;
        let w = display::place_in_lane(&mut self.panel, y) - 12.0;
        if self.width != w {
            self.resize(w);
        }
    }

    /// Makes the frame `w` wide.
    fn resize(&mut self, w: f32) {
        self.width = w;
        self.panel
            .set_custom_minimum_size(Vector2::new(w + 12.0, 30.0));
        self.inner.set_custom_minimum_size(Vector2::new(w, 24.0));
        self.panel.set_size(Vector2::new(w + 12.0, 30.0));
        self.trough.set_size(Vector2::new(w + 8.0, BAR_H + 6.0));
    }

    /// The bar of a mini-boss: as [`Self::set`], smaller and without phases. `top`: at the top, this
    /// far down.
    pub fn set_mini(&mut self, fight: Option<(&str, i32, i32)>, top: Option<f32>, dt: f32) {
        if fight.is_some() {
            match top {
                Some(y) => self.at_top(y),
                None => self.at_foot(MINI_W),
            }
        }
        self.show(fight.map(|(n, hp, max)| (n, hp, max, 0, 0)), dt);
    }

    /// Shows the bar for a running fight (`None` hides it).
    pub fn set(&mut self, fight: Option<(&str, i32, i32, u8, u8)>, dt: f32) {
        self.at_foot(W);
        self.show(fight, dt);
    }

    fn show(&mut self, fight: Option<(&str, i32, i32, u8, u8)>, dt: f32) {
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
                self.fill
                    .set_size(Vector2::new(self.width * self.shown_frac, BAR_H));
                self.trail
                    .set_size(Vector2::new(self.width * self.trail_frac, BAR_H));
                for (i, p) in self.pips.iter_mut().enumerate() {
                    let i = i as u8;
                    p.set_visible(i < phases);
                    if let Some(t) = &self.pip_art[usize::from(i < phase)] {
                        p.set_texture(t);
                    }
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
        super::notices::log("boss", text);
        self.banner.set_text(text);
        theme::fit_banner(&mut self.banner, 640.0);
        self.banner.set_visible(true);
        self.banner_t = super::notices::secs(secs);
    }

    /// Bottom edge of a bar at the top, as drawn, while it shows.
    pub fn top_bottom(&self) -> Option<f32> {
        (self.visible && self.top).then(|| self.panel.get_global_rect().end().y)
    }

    pub fn shown(&self) -> bool {
        self.visible
    }

    pub fn free(&mut self) {
        self.layer.queue_free();
    }
}
