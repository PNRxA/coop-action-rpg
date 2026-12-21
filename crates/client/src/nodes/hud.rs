//! In-session HUD: health, XP bar + level, coins, potions (with quick-use cooldown), unspent
//! points hint and a pickup toast feed. Plain Control nodes, styled by [`super::theme`].

use std::collections::VecDeque;

use godot::classes::control::{GrowDirection, LayoutPreset};
use godot::classes::{
    CanvasLayer, Control, HBoxContainer, Label, PanelContainer, ProgressBar, VBoxContainer,
};
use godot::prelude::*;

use super::theme;

const FEED_MAX: usize = 6;
const FEED_TIME: f32 = 4.0;

/// Values the HUD shows; filled by the game each tick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HudData {
    pub hp: i32,
    pub max_hp: i32,
    pub level: u16,
    pub xp: u32,
    pub xp_next: u32,
    pub coins: u32,
    pub potions: u32,
    /// Remaining quick-use cooldown as a fraction (0 = ready).
    pub potion_cd: f32,
    pub points: u16,
    /// Seconds left on the attack buff.
    pub fury: f32,
    /// Interaction hint (e.g. "Up: open chest").
    pub prompt: Option<String>,
}

pub struct Hud {
    root: Gd<Control>,
    hp_bar: Gd<ProgressBar>,
    hp_text: Gd<Label>,
    xp_bar: Gd<ProgressBar>,
    level: Gd<Label>,
    coins: Gd<Label>,
    potions: Gd<Label>,
    potion_cd: Gd<ProgressBar>,
    extra: Gd<Label>,
    prompt: Gd<Label>,
    feed: Gd<VBoxContainer>,
    feed_items: VecDeque<(Gd<Label>, f32)>,
    last: Option<HudData>,
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

fn bar(variation: &str, w: f32, h: f32) -> Gd<ProgressBar> {
    let mut b = ProgressBar::new_alloc();
    b.set_theme_type_variation(variation);
    b.set_show_percentage(false);
    b.set_custom_minimum_size(Vector2::new(w, h));
    b.set_max(1.0);
    b.set_step(0.0);
    b
}

impl Hud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("Hud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        theme::apply(&mut root);

        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("HudPanel");
        panel.set_position(Vector2::new(4.0, 4.0));
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);

        let mut row1 = HBoxContainer::new_alloc();
        row1.add_theme_constant_override("separation", 4);
        let mut level = label("Lv 1", "HeaderLabel");
        level.set_custom_minimum_size(Vector2::new(30.0, 0.0));
        row1.add_child(&level);
        let mut hp_holder = Control::new_alloc();
        hp_holder.set_custom_minimum_size(Vector2::new(110.0, 10.0));
        let hp_bar = bar("HpBar", 110.0, 10.0);
        hp_holder.add_child(&hp_bar);
        let mut hp_text = label("", "DimLabel");
        hp_text.add_theme_color_override("font_color", theme::COL_TEXT);
        hp_text.set_position(Vector2::new(0.0, -2.0));
        hp_text.set_size(Vector2::new(110.0, 10.0));
        hp_text.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        hp_holder.add_child(&hp_text);
        row1.add_child(&hp_holder);
        col.add_child(&row1);

        let xp_bar = bar("XpBar", 144.0, 3.0);
        col.add_child(&xp_bar);

        let mut row2 = HBoxContainer::new_alloc();
        row2.add_theme_constant_override("separation", 6);
        let mut coins = label("0", "DimLabel");
        coins.add_theme_color_override("font_color", theme::COL_COIN);
        row2.add_child(&coins);
        let mut potions = label("", "DimLabel");
        potions.add_theme_color_override("font_color", theme::COL_TEXT);
        row2.add_child(&potions);
        let potion_cd = bar("CdBar", 24.0, 3.0);
        let mut cd_box = VBoxContainer::new_alloc();
        cd_box.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        cd_box.add_child(&potion_cd);
        row2.add_child(&cd_box);
        col.add_child(&row2);

        let mut extra = label("", "DimLabel");
        extra.add_theme_color_override("font_color", theme::COL_ACCENT);
        col.add_child(&extra);

        panel.add_child(&col);
        root.add_child(&panel);

        let mut prompt = label("", "");
        prompt.add_theme_color_override("font_color", theme::COL_ACCENT);
        prompt.set_anchors_preset(LayoutPreset::CENTER_BOTTOM);
        prompt.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        prompt.set_position(Vector2::new(220.0, 300.0));
        prompt.set_size(Vector2::new(200.0, 12.0));
        root.add_child(&prompt);

        let mut feed = VBoxContainer::new_alloc();
        feed.set_name("PickupFeed");
        feed.set_anchors_preset(LayoutPreset::BOTTOM_LEFT);
        feed.set_v_grow_direction(GrowDirection::BEGIN);
        feed.set_position(Vector2::new(6.0, 300.0));
        feed.set_size(Vector2::new(220.0, 54.0));
        feed.set_alignment(godot::classes::box_container::AlignmentMode::END);
        feed.add_theme_constant_override("separation", 0);
        root.add_child(&feed);

        layer.add_child(&root);
        Self {
            root,
            hp_bar,
            hp_text,
            xp_bar,
            level,
            coins,
            potions,
            potion_cd,
            extra,
            prompt,
            feed,
            feed_items: VecDeque::new(),
            last: None,
        }
    }

    pub fn update(&mut self, d: &HudData, dt: f32) {
        self.tick_feed(dt);
        if self.last.as_ref() == Some(d) {
            return;
        }
        self.hp_bar
            .set_value(f64::from(d.hp.max(0)) / f64::from(d.max_hp.max(1)));
        self.hp_text
            .set_text(&format!("{}/{}", d.hp.max(0), d.max_hp));
        self.xp_bar
            .set_value(f64::from(d.xp) / f64::from(d.xp_next.max(1)));
        self.level.set_text(&format!("Lv {}", d.level));
        self.coins.set_text(&format!("{} coins", d.coins));
        self.potions.set_text(&format!("Tonics x{} [Q]", d.potions));
        self.potion_cd.set_value(f64::from(d.potion_cd));
        self.potion_cd.set_visible(d.potion_cd > 0.0);
        let mut extra = Vec::new();
        if d.points > 0 {
            extra.push(format!("+{} stat points [Tab]", d.points));
        }
        if d.fury > 0.0 {
            extra.push(format!("Fury {:.0}s", d.fury.ceil()));
        }
        self.extra.set_text(&extra.join("  "));
        self.extra.set_visible(!extra.is_empty());
        self.prompt.set_text(d.prompt.as_deref().unwrap_or(""));
        self.last = Some(d.clone());
    }

    /// Adds a line to the pickup feed.
    pub fn push(&mut self, text: &str, color: Color) {
        let mut l = label(text, "DimLabel");
        l.add_theme_color_override("font_color", color);
        l.add_theme_color_override("font_outline_color", Color::BLACK);
        l.add_theme_constant_override("outline_size", 2);
        self.feed.add_child(&l);
        self.feed_items.push_back((l, FEED_TIME));
        while self.feed_items.len() > FEED_MAX {
            if let Some((mut old, _)) = self.feed_items.pop_front() {
                old.queue_free();
            }
        }
    }

    fn tick_feed(&mut self, dt: f32) {
        for (l, t) in &mut self.feed_items {
            *t -= dt;
            let a = (*t / 0.6).clamp(0.0, 1.0);
            l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
        while self.feed_items.front().is_some_and(|(_, t)| *t <= 0.0) {
            if let Some((mut l, _)) = self.feed_items.pop_front() {
                l.queue_free();
            }
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        self.root.set_visible(v);
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
