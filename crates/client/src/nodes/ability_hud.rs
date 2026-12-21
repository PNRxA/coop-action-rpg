//! Minimal, self-contained HUD for the kit: the Kindle meter, the three ability slots plus
//! Hearthmend with cooldown sweeps, and the local player's status icons (bottom right).
//!
//! Kept deliberately small and separate from `hud.rs`: the API (`set_resource`,
//! `set_ability`, `set_statuses`) is what a HUD rebuild needs to host these elsewhere.

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{
    CanvasLayer, ColorRect, Control, Label, PanelContainer, ProgressBar, TextureRect,
};
use godot::prelude::*;

use super::theme;

/// What one ability slot shows.
#[derive(Debug, Clone, PartialEq)]
pub struct AbilityView {
    /// Icon atlas key.
    pub icon: String,
    /// Remaining cooldown fraction (0 = ready) and seconds.
    pub cd_frac: f32,
    pub cd_left: f32,
    /// Enough kindle to cast.
    pub affordable: bool,
    /// Input hint ("1", "2", "3", "R").
    pub key: String,
}

const SLOT: f32 = 20.0;
const SLOTS: usize = 4;

struct SlotWidgets {
    frame: Gd<PanelContainer>,
    icon: Gd<TextureRect>,
    shade: Gd<ColorRect>,
    key: Gd<Label>,
    secs: Gd<Label>,
    shown: Option<AbilityView>,
}

pub struct AbilityHud {
    root: Gd<Control>,
    bar: Gd<ProgressBar>,
    text: Gd<Label>,
    channel: Gd<ProgressBar>,
    slots: Vec<SlotWidgets>,
    status: Gd<godot::classes::HBoxContainer>,
    shown_status: Vec<u8>,
}

fn small_label(text: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_theme_type_variation("DimLabel");
    l.add_theme_color_override("font_outline_color", Color::BLACK);
    l.add_theme_constant_override("outline_size", 2);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

impl AbilityHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("AbilityHud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        // Bottom right of the 640x360 base viewport.
        let (x0, y0) = (536.0, 318.0);
        let mut back = PanelContainer::new_alloc();
        back.set_theme_type_variation("HudPanel");
        back.set_position(Vector2::new(x0 - 5.0, y0 - 23.0));
        back.set_size(Vector2::new(4.0 * (SLOT + 3.0) + 7.0, SLOT + 34.0));
        back.set_custom_minimum_size(Vector2::new(4.0 * (SLOT + 3.0) + 7.0, SLOT + 34.0));
        back.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&back);

        let mut bar = ProgressBar::new_alloc();
        bar.set_theme_type_variation("KindleBar");
        bar.set_show_percentage(false);
        bar.set_max(1.0);
        bar.set_step(0.0);
        bar.set_position(Vector2::new(x0, y0 - 8.0));
        bar.set_size(Vector2::new(4.0 * (SLOT + 3.0) - 3.0, 5.0));
        bar.set_custom_minimum_size(Vector2::new(4.0 * (SLOT + 3.0) - 3.0, 5.0));
        let mut fill = godot::classes::StyleBoxFlat::new_gd();
        fill.set_bg_color(Color::from_rgba8(255, 150, 60, 255));
        bar.add_theme_stylebox_override("fill", &fill);
        let mut bg = godot::classes::StyleBoxFlat::new_gd();
        bg.set_bg_color(Color::from_rgba8(30, 22, 28, 220));
        bg.set_border_width_all(1);
        bg.set_border_color(Color::from_rgba8(90, 60, 50, 255));
        bar.add_theme_stylebox_override("background", &bg);
        root.add_child(&bar);

        let mut text = small_label("Kindle 0");
        text.set_position(Vector2::new(x0, y0 - 21.0));
        root.add_child(&text);

        let mut channel = ProgressBar::new_alloc();
        channel.set_theme_type_variation("CdBar");
        channel.set_show_percentage(false);
        channel.set_max(1.0);
        channel.set_step(0.0);
        channel.set_position(Vector2::new(270.0, 250.0));
        channel.set_size(Vector2::new(100.0, 4.0));
        channel.set_custom_minimum_size(Vector2::new(100.0, 4.0));
        channel.set_visible(false);
        root.add_child(&channel);

        let mut slots = Vec::new();
        for i in 0..SLOTS {
            let mut frame = PanelContainer::new_alloc();
            frame.set_theme_type_variation("InsetPanel");
            frame.set_position(Vector2::new(x0 + i as f32 * (SLOT + 3.0), y0));
            frame.set_size(Vector2::new(SLOT, SLOT));
            frame.set_custom_minimum_size(Vector2::new(SLOT, SLOT));
            frame.set_mouse_filter(MouseFilter::IGNORE);
            let mut holder = Control::new_alloc();
            holder.set_mouse_filter(MouseFilter::IGNORE);
            let mut icon = TextureRect::new_alloc();
            icon.set_position(Vector2::new(0.0, 0.0));
            icon.set_size(Vector2::new(16.0, 16.0));
            icon.set_mouse_filter(MouseFilter::IGNORE);
            holder.add_child(&icon);
            let mut shade = ColorRect::new_alloc();
            shade.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.62));
            shade.set_size(Vector2::new(16.0, 0.0));
            shade.set_mouse_filter(MouseFilter::IGNORE);
            holder.add_child(&shade);
            frame.add_child(&holder);
            root.add_child(&frame);
            let mut key = small_label("");
            key.set_position(Vector2::new(
                x0 + i as f32 * (SLOT + 3.0) + 1.0,
                y0 + SLOT - 1.0,
            ));
            root.add_child(&key);
            let mut secs = small_label("");
            secs.add_theme_color_override("font_color", Color::WHITE);
            secs.set_position(Vector2::new(x0 + i as f32 * (SLOT + 3.0) + 4.0, y0 + 4.0));
            root.add_child(&secs);
            slots.push(SlotWidgets {
                frame,
                icon,
                shade,
                key,
                secs,
                shown: None,
            });
        }

        let mut status = godot::classes::HBoxContainer::new_alloc();
        status.add_theme_constant_override("separation", 2);
        status.set_position(Vector2::new(x0 - 4.0, y0 - 38.0));
        status.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&status);

        layer.add_child(&root);
        Self {
            root,
            bar,
            text,
            channel,
            slots,
            status,
            shown_status: Vec::new(),
        }
    }

    /// Kindle meter; `channel` = Hearthmend progress while channelling.
    pub fn set_resource(&mut self, cur: f32, max: f32, channel: Option<f32>) {
        self.bar
            .set_value(f64::from((cur / max.max(1.0)).clamp(0.0, 1.0)));
        self.text
            .set_text(&format!("Kindle {:.0}/{:.0}", cur.floor(), max));
        match channel {
            Some(f) => {
                self.channel.set_visible(true);
                self.channel.set_value(f64::from(f));
            }
            None => self.channel.set_visible(false),
        }
    }

    /// Slot 0..2: abilities; slot 3: Hearthmend. `None` = empty slot.
    pub fn set_ability(&mut self, slot: usize, v: Option<&AbilityView>) {
        let Some(w) = self.slots.get_mut(slot) else {
            return;
        };
        if w.shown.as_ref() == v {
            return;
        }
        w.shown = v.cloned();
        match v {
            None => {
                w.icon
                    .set_texture(Option::<&Gd<godot::classes::Texture2D>>::None);
                w.shade.set_size(Vector2::new(16.0, 0.0));
                w.key.set_text("");
                w.secs.set_text("");
                w.frame.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.45));
            }
            Some(v) => {
                if let Some(t) = theme::icon_by_key(&v.icon) {
                    w.icon.set_texture(&t);
                }
                let h = 16.0 * v.cd_frac.clamp(0.0, 1.0);
                w.shade.set_position(Vector2::new(0.0, 16.0 - h));
                w.shade.set_size(Vector2::new(16.0, h));
                w.key.set_text(&v.key);
                w.secs.set_text(&if v.cd_left > 0.05 {
                    format!("{:.0}", v.cd_left.ceil())
                } else {
                    String::new()
                });
                let a = if v.affordable { 1.0 } else { 0.5 };
                w.frame.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            }
        }
    }

    /// Local player's statuses: (wire id, icon key).
    pub fn set_statuses(&mut self, list: &[(u8, String)]) {
        let nums: Vec<u8> = list.iter().map(|(n, _)| *n).collect();
        if nums == self.shown_status {
            return;
        }
        self.shown_status = nums;
        for mut c in self.status.get_children().iter_shared() {
            c.queue_free();
        }
        for (_, key) in list {
            let mut t = TextureRect::new_alloc();
            if let Some(tex) = theme::icon_by_key(key) {
                t.set_texture(&tex);
            }
            t.set_custom_minimum_size(Vector2::new(12.0, 12.0));
            t.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
            t.set_mouse_filter(MouseFilter::IGNORE);
            self.status.add_child(&t);
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        self.root.set_visible(v);
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
