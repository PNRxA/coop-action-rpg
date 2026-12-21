//! In-session HUD (pixel art, 640x360 base viewport, absolute positions):
//!
//! - **top left**: player frame — live paper-doll portrait, level badge, name + title, HP bar,
//!   the optional resource bar, XP bar; under it the status row (coins, unspent points with
//!   its key glyph, buffs);
//! - **top right**: connection / party state and the zone name (the party panel of
//!   `combat_hud.rs` sits under it);
//! - **bottom right**: quick bar — three ability slots (optional, see below) and the tonic
//!   with count, key glyph and cooldown sweep;
//! - **bottom centre**: interaction prompt with the key glyph;
//! - **bottom left**: message feed (pickups, toasts, chat).
//!
//! ## Extension slots (resource meter + ability icons)
//!
//! The frame has a second meter under the HP bar and the quick bar has three ability slots.
//! Both stay hidden until something drives them:
//!
//! ```ignore
//! hud.set_resource(cur, max);               // shows the meter (hide: clear_resource)
//! hud.set_ability(0, Some(icon), cd_frac);  // slot 0..=2; cd_frac 1 = just used, 0 = ready
//! hud.clear_ability(0);
//! ```
//!
//! Each ability slot shows the glyph of the input action `ability_<slot + 1>` when that action
//! exists in the `InputMap` (add it to `logic::bindings::ACTIONS` to make it rebindable).

use std::collections::VecDeque;

use coop_protocol::Appearance;
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::texture_progress_bar::FillMode;
use godot::classes::{
    CanvasLayer, CenterContainer, Control, HBoxContainer, Label, PanelContainer, ProgressBar,
    Texture2D, TextureProgressBar, TextureRect, VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::appearance_rig::AppearanceRig;
use super::{glyphs, prefs, theme};
use crate::logic::social::compact;

const FEED_MAX: usize = 7;
const FEED_TIME: f32 = 5.0;
const CHAT_TIME: f32 = 9.0;
const BAR_W: f32 = 124.0;
const FEED_W: f32 = 160.0;
pub const ABILITY_SLOTS: usize = 3;

/// Connection line in the top-right corner.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum NetLine {
    #[default]
    Solo,
    /// Lost the connection mid-session (continuing solo).
    Offline,
    Connecting(String),
    Online {
        world: String,
        /// Players in the world (all zones), including us.
        players: usize,
        /// We simulate this zone's enemies.
        host: bool,
    },
}

/// Values the HUD shows; filled by the game each tick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HudData {
    pub name: String,
    pub title: Option<String>,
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
    pub zone: String,
    pub net: NetLine,
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

/// HUD text over the game world: the outlined bitmap font.
fn outlined(text: &str, color: Color) -> Gd<Label> {
    let mut l = label(text, "DimLabel");
    l.add_theme_color_override("font_color", color);
    theme::use_outline_font(&mut l);
    l
}

/// Feed line: regular font on a translucent dark strip (long lines stay compact).
fn feed_label(text: &str, color: Color) -> Gd<Label> {
    let mut l = label(text, "DimLabel");
    l.add_theme_color_override("font_color", color);
    let mut sb = godot::classes::StyleBoxFlat::new_gd();
    sb.set_bg_color(Color::from_rgba(0.03, 0.02, 0.06, 0.55));
    sb.set_content_margin_all(1.0);
    sb.set_content_margin(godot::builtin::Side::LEFT, 2.0);
    l.add_theme_stylebox_override("normal", &sb);
    l
}

fn bar(variation: &str, w: f32, h: f32) -> Gd<ProgressBar> {
    let mut b = ProgressBar::new_alloc();
    b.set_theme_type_variation(variation);
    b.set_show_percentage(false);
    b.set_custom_minimum_size(Vector2::new(w, h));
    b.set_size(Vector2::new(w, h));
    b.set_max(1.0);
    b.set_step(0.0);
    b.set_mouse_filter(MouseFilter::IGNORE);
    b
}

fn tex_rect(tex: Option<Gd<Texture2D>>, pos: Vector2) -> Gd<TextureRect> {
    let mut r = TextureRect::new_alloc();
    if let Some(t) = tex {
        r.set_texture(&t);
    }
    r.set_position(pos);
    r.set_mouse_filter(MouseFilter::IGNORE);
    r
}

fn icon_label(icon: &str, text: &str, color: Color) -> (Gd<HBoxContainer>, Gd<Label>) {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", 2);
    let mut i = tex_rect(theme::hud_icon(icon), Vector2::ZERO);
    i.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
    h.add_child(&i);
    let l = outlined(text, color);
    h.add_child(&l);
    (h, l)
}

/// One quick-bar slot: frame, icon, cooldown sweep, count, key glyph.
struct QuickSlot {
    root: Gd<Control>,
    icon: Gd<TextureRect>,
    sweep: Gd<TextureProgressBar>,
    count: Gd<Label>,
    glyph_box: Gd<CenterContainer>,
    action: String,
}

impl QuickSlot {
    fn new(action: &str) -> Self {
        let mut root = Control::new_alloc();
        root.set_custom_minimum_size(Vector2::new(22.0, 30.0));
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&tex_rect(
            theme::texture(theme::UI_ABILITY_SLOT),
            Vector2::ZERO,
        ));
        let mut icon = tex_rect(None, Vector2::new(3.0, 3.0));
        icon.set_custom_minimum_size(Vector2::new(16.0, 16.0));
        icon.set_size(Vector2::new(16.0, 16.0));
        icon.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
        root.add_child(&icon);
        let mut sweep = TextureProgressBar::new_alloc();
        if let Some(t) = theme::texture(theme::UI_COOLDOWN) {
            sweep.set_progress_texture(&t);
        }
        sweep.set_fill_mode(FillMode::COUNTER_CLOCKWISE);
        sweep.set_tint_progress(Color::from_rgba(0.02, 0.01, 0.06, 0.72));
        sweep.set_position(Vector2::new(3.0, 3.0));
        sweep.set_size(Vector2::new(16.0, 16.0));
        sweep.set_max(1.0);
        sweep.set_step(0.0);
        sweep.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&sweep);
        let mut count = outlined("", theme::COL_TEXT);
        // Small dark badge so the number reads over any icon (placed by `set_count`).
        let mut badge = godot::classes::StyleBoxFlat::new_gd();
        badge.set_bg_color(Color::from_rgba(0.06, 0.04, 0.1, 0.85));
        badge.set_content_margin_all(0.0);
        count.add_theme_stylebox_override("normal", &badge);
        count.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        count.set_z_index(1);
        root.add_child(&count);
        let mut glyph_box = CenterContainer::new_alloc();
        glyph_box.set_position(Vector2::new(-4.0, 17.0));
        glyph_box.set_size(Vector2::new(30.0, 14.0));
        glyph_box.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&glyph_box);
        let mut s = Self {
            root,
            icon,
            sweep,
            count,
            glyph_box,
            action: action.to_owned(),
        };
        s.refresh_glyph();
        s
    }

    fn refresh_glyph(&mut self) {
        for mut c in self.glyph_box.get_children().iter_shared() {
            c.queue_free();
        }
        let exists = godot::classes::InputMap::singleton().has_action(self.action.as_str());
        if exists {
            self.glyph_box
                .add_child(&glyphs::action_glyph(&self.action));
        }
    }

    /// Count in the slot's bottom-right corner (empty text hides it).
    fn set_count(&mut self, text: &str) {
        self.count.set_text(text);
        self.count.set_visible(!text.is_empty());
        let w = text.len() as f32 * 9.0;
        self.count.set_position(Vector2::new(20.0 - w, 11.0));
        self.count.set_size(Vector2::new(w, 10.0));
    }

    fn set_cd(&mut self, frac: f32) {
        self.sweep.set_value(f64::from(frac.clamp(0.0, 1.0)));
    }
}

pub struct Hud {
    root: Gd<Control>,
    portrait_rig: Gd<AppearanceRig>,
    name: Gd<Label>,
    level: Gd<Label>,
    hp_bar: Gd<ProgressBar>,
    hp_text: Gd<Label>,
    res_bar: Gd<ProgressBar>,
    res_text: Gd<Label>,
    xp_bar: Gd<ProgressBar>,
    plate: Gd<PanelContainer>,
    coins: Gd<Label>,
    points_box: Gd<HBoxContainer>,
    points: Gd<Label>,
    points_glyph: Gd<HBoxContainer>,
    fury_box: Gd<HBoxContainer>,
    fury: Gd<Label>,
    net_icon: Gd<TextureRect>,
    net: Gd<Label>,
    zone: Gd<Label>,
    potion: QuickSlot,
    quickbar: Gd<HBoxContainer>,
    abilities: Vec<QuickSlot>,
    ability_used: [bool; ABILITY_SLOTS],
    prompt_box: Gd<CenterContainer>,
    prompt_text: String,
    feed: Gd<VBoxContainer>,
    feed_items: VecDeque<(Gd<Label>, f32)>,
    resource: Option<(i32, i32)>,
    last: Option<HudData>,
    epoch: u32,
}

impl Hud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("Hud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);

        // -- player frame ---------------------------------------------------------------
        let mut plate = PanelContainer::new_alloc();
        plate.add_theme_stylebox_override("panel", &theme::piece_style("hud_plate"));
        plate.set_position(Vector2::new(2.0, 2.0));
        plate.set_size(Vector2::new(170.0, 40.0));
        plate.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&plate);

        let mut frame = Control::new_alloc();
        frame.set_position(Vector2::new(2.0, 2.0));
        frame.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&frame);
        frame.add_child(&tex_rect(
            theme::texture(theme::UI_PORTRAIT_BACK),
            Vector2::new(6.0, 6.0),
        ));
        let mut clip = Control::new_alloc();
        clip.set_position(Vector2::new(6.0, 6.0));
        clip.set_size(Vector2::new(22.0, 22.0));
        clip.set_clip_contents(true);
        clip.set_mouse_filter(MouseFilter::IGNORE);
        let mut portrait_rig = AppearanceRig::new_alloc();
        portrait_rig.set_position(Vector2::new(11.0, 38.0));
        clip.add_child(&portrait_rig);
        frame.add_child(&clip);
        frame.add_child(&tex_rect(
            theme::texture(theme::UI_PORTRAIT),
            Vector2::new(2.0, 2.0),
        ));
        let mut badge = PanelContainer::new_alloc();
        let mut badge_style = theme::piece_style("level_badge");
        badge_style.set_content_margin(godot::builtin::Side::TOP, 0.0);
        badge_style.set_content_margin(godot::builtin::Side::BOTTOM, 2.0);
        badge.add_theme_stylebox_override("panel", &badge_style);
        badge.set_position(Vector2::new(5.0, 27.0));
        badge.set_custom_minimum_size(Vector2::new(24.0, 11.0));
        badge.set_mouse_filter(MouseFilter::IGNORE);
        let mut level = outlined("1", theme::COL_ACCENT);
        level.set_horizontal_alignment(HorizontalAlignment::CENTER);
        badge.add_child(&level);
        frame.add_child(&badge);

        let mut name = outlined("", theme::COL_TEXT);
        name.set_position(Vector2::new(36.0, 2.0));
        name.set_size(Vector2::new(BAR_W, 10.0));
        name.set_clip_text(true);
        frame.add_child(&name);
        let hp_bar = bar("HudHpBar", BAR_W, 9.0);
        let mut hp_bar = hp_bar;
        hp_bar.set_position(Vector2::new(36.0, 13.0));
        frame.add_child(&hp_bar);
        let mut hp_text = outlined("", Color::WHITE);
        hp_text.set_position(Vector2::new(36.0, 12.0));
        hp_text.set_size(Vector2::new(BAR_W, 10.0));
        hp_text.set_horizontal_alignment(HorizontalAlignment::CENTER);
        frame.add_child(&hp_text);
        // Second resource meter (hidden until `set_resource`).
        let mut res_bar = bar("HudResBar", BAR_W, 7.0);
        res_bar.set_position(Vector2::new(36.0, 23.0));
        res_bar.set_visible(false);
        frame.add_child(&res_bar);
        let mut res_text = outlined("", Color::WHITE);
        res_text.set_position(Vector2::new(36.0, 21.0));
        res_text.set_size(Vector2::new(BAR_W, 10.0));
        res_text.set_horizontal_alignment(HorizontalAlignment::CENTER);
        res_text.set_visible(false);
        frame.add_child(&res_text);
        let mut xp_bar = bar("HudXpBar", BAR_W, 5.0);
        xp_bar.set_position(Vector2::new(36.0, 24.0));
        frame.add_child(&xp_bar);

        // Status row under the frame: coins, unspent points, buffs.
        let mut status = HBoxContainer::new_alloc();
        status.set_position(Vector2::new(6.0, 44.0));
        status.add_theme_constant_override("separation", 8);
        status.set_mouse_filter(MouseFilter::IGNORE);
        let (coin_box, coins) = icon_label("coin", "0", theme::COL_COIN);
        status.add_child(&coin_box);
        let (mut points_box, points) = icon_label("points", "", theme::COL_ACCENT);
        let points_glyph = HBoxContainer::new_alloc();
        points_box.add_child(&points_glyph);
        points_box.set_visible(false);
        status.add_child(&points_box);
        let (mut fury_box, fury) = icon_label("fury", "", theme::COL_BAD);
        fury_box.set_visible(false);
        status.add_child(&fury_box);
        root.add_child(&status);

        // -- top right: connection + zone ------------------------------------------------
        let mut tr = VBoxContainer::new_alloc();
        tr.set_position(Vector2::new(640.0 - 4.0 - 200.0, 4.0));
        tr.set_size(Vector2::new(200.0, 22.0));
        tr.add_theme_constant_override("separation", 1);
        tr.set_mouse_filter(MouseFilter::IGNORE);
        let mut net_row = HBoxContainer::new_alloc();
        net_row.set_alignment(godot::classes::box_container::AlignmentMode::END);
        net_row.add_theme_constant_override("separation", 3);
        let mut net_icon = tex_rect(theme::hud_icon("solo"), Vector2::ZERO);
        net_icon.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        let net = outlined("", theme::COL_TEXT);
        net_row.add_child(&net);
        net_row.add_child(&net_icon);
        tr.add_child(&net_row);
        let mut zone_row = HBoxContainer::new_alloc();
        zone_row.set_alignment(godot::classes::box_container::AlignmentMode::END);
        zone_row.add_theme_constant_override("separation", 3);
        let zone = outlined("", theme::COL_ACCENT);
        zone_row.add_child(&zone);
        let mut zi = tex_rect(theme::hud_icon("zone"), Vector2::ZERO);
        zi.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        zone_row.add_child(&zi);
        tr.add_child(&zone_row);
        root.add_child(&tr);

        // -- bottom right: quick bar -------------------------------------------------------
        let mut qb = HBoxContainer::new_alloc();
        qb.add_theme_constant_override("separation", 4);
        qb.set_mouse_filter(MouseFilter::IGNORE);
        let mut abilities = Vec::new();
        for i in 0..ABILITY_SLOTS {
            let mut s = QuickSlot::new(&format!("ability_{}", i + 1));
            s.root.set_visible(false);
            qb.add_child(&s.root);
            abilities.push(s);
        }
        let mut potion = QuickSlot::new("use_potion");
        potion.icon.set_texture(
            &theme::item_icon(901) // Red Tonic
                .or_else(|| theme::hud_icon("potion"))
                .unwrap_or_default(),
        );
        qb.add_child(&potion.root);
        root.add_child(&qb);

        // -- bottom centre: prompt -----------------------------------------------------------
        let mut prompt_box = CenterContainer::new_alloc();
        prompt_box.set_position(Vector2::new(170.0, 296.0));
        prompt_box.set_size(Vector2::new(300.0, 16.0));
        prompt_box.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&prompt_box);

        // -- bottom left: feed ---------------------------------------------------------------
        let mut feed = VBoxContainer::new_alloc();
        feed.set_name("MessageFeed");
        feed.set_position(Vector2::new(4.0, 360.0 - 4.0 - 120.0));
        feed.set_size(Vector2::new(FEED_W, 120.0));
        feed.set_alignment(godot::classes::box_container::AlignmentMode::END);
        feed.add_theme_constant_override("separation", 1);
        feed.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&feed);

        layer.add_child(&root);
        Self {
            root,
            portrait_rig,
            name,
            level,
            hp_bar,
            hp_text,
            res_bar,
            res_text,
            xp_bar,
            plate,
            coins,
            points_box,
            points,
            points_glyph,
            fury_box,
            fury,
            net_icon,
            net,
            zone,
            potion,
            quickbar: qb,
            abilities,
            ability_used: [false; ABILITY_SLOTS],
            prompt_box,
            prompt_text: String::new(),
            feed,
            feed_items: VecDeque::new(),
            resource: None,
            last: None,
            epoch: u32::MAX,
        }
        .with_quickbar_placed()
    }

    /// Keeps the quick bar's right edge at the screen corner (it grows left with abilities).
    fn place_quickbar(&mut self) {
        let n = 1 + self.ability_used.iter().filter(|u| **u).count();
        let w = n as f32 * 22.0 + (n as f32 - 1.0) * 4.0;
        self.quickbar
            .set_position(Vector2::new(640.0 - 6.0 - w, 360.0 - 4.0 - 30.0));
        self.quickbar.set_size(Vector2::new(w, 30.0));
    }

    fn with_quickbar_placed(mut self) -> Self {
        self.place_quickbar();
        self
    }

    /// Paper-doll look shown in the portrait.
    pub fn set_portrait(&mut self, look: &Appearance) {
        self.portrait_rig.bind_mut().set_appearance(look);
    }

    pub fn update(&mut self, d: &HudData, dt: f32) {
        self.tick_feed(dt);
        self.portrait_rig.bind_mut().advance(dt);
        let epoch = prefs::epoch();
        if epoch != self.epoch {
            self.epoch = epoch;
            self.potion.refresh_glyph();
            for a in &mut self.abilities {
                a.refresh_glyph();
            }
            self.refresh_points_glyph();
            self.prompt_text.clear();
            self.last = None;
        }
        if self.last.as_ref() == Some(d) {
            return;
        }
        let hp = d.hp.max(0);
        self.hp_bar
            .set_value(f64::from(hp) / f64::from(d.max_hp.max(1)));
        self.hp_text.set_text(&format!("{hp}/{}", d.max_hp));
        self.xp_bar
            .set_value(f64::from(d.xp) / f64::from(d.xp_next.max(1)));
        self.level.set_text(&d.level.to_string());
        let name = match &d.title {
            Some(t) => format!("{}  {t}", d.name),
            None => d.name.clone(),
        };
        self.name.set_text(&name);
        self.coins.set_text(&compact(d.coins));
        self.potion.set_count(&d.potions.to_string());
        self.potion.count.add_theme_color_override(
            "font_color",
            if d.potions == 0 {
                theme::COL_BAD
            } else {
                theme::COL_TEXT
            },
        );
        self.potion.icon.set_modulate(if d.potions == 0 {
            Color::from_rgba(1.0, 1.0, 1.0, 0.35)
        } else {
            Color::WHITE
        });
        self.potion.set_cd(d.potion_cd);
        self.points_box.set_visible(d.points > 0);
        self.points.set_text(&format!("+{}", d.points));
        self.fury_box.set_visible(d.fury > 0.0);
        self.fury.set_text(&format!("{:.0}s", d.fury.ceil()));
        self.set_net(&d.net);
        self.zone.set_text(&d.zone);
        let prompt = d.prompt.clone().unwrap_or_default();
        if prompt != self.prompt_text {
            self.set_prompt(&prompt);
        }
        self.last = Some(d.clone());
    }

    fn set_net(&mut self, n: &NetLine) {
        let (icon, text, col) = match n {
            NetLine::Solo => ("solo", "Solo".to_owned(), theme::COL_DIM),
            NetLine::Offline => ("offline", "Offline - solo".to_owned(), theme::COL_BAD),
            NetLine::Connecting(url) => {
                ("connecting", format!("Connecting {url}"), theme::COL_ACCENT)
            }
            NetLine::Online {
                world,
                players,
                host,
            } => (
                if *host { "host" } else { "online" },
                format!(
                    "{world}  {players} player{}",
                    if *players == 1 { "" } else { "s" }
                ),
                theme::COL_GOOD,
            ),
        };
        if let Some(t) = theme::hud_icon(icon) {
            self.net_icon.set_texture(&t);
        }
        self.net.set_text(&text);
        self.net.add_theme_color_override("font_color", col);
    }

    fn refresh_points_glyph(&mut self) {
        for mut c in self.points_glyph.get_children().iter_shared() {
            c.queue_free();
        }
        let mut g = glyphs::action_glyph("inventory");
        g.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
        self.points_glyph.add_child(&g);
    }

    /// "Up: open chest" -> [glyph of move_up] "open chest" (other prompts are shown as is).
    fn set_prompt(&mut self, text: &str) {
        self.prompt_text = text.to_owned();
        for mut c in self.prompt_box.get_children().iter_shared() {
            c.queue_free();
        }
        if text.is_empty() {
            return;
        }
        let row = match text.split_once(": ") {
            Some(("Up", rest)) => glyphs::prompt_row("move_up", rest, theme::COL_ACCENT),
            Some(("E", rest)) => glyphs::prompt_row("interact", rest, theme::COL_ACCENT),
            _ => {
                let mut h = HBoxContainer::new_alloc();
                h.add_child(&outlined(text, theme::COL_ACCENT));
                h
            }
        };
        self.prompt_box.add_child(&row);
    }

    // -- extension slots (resource meter, abilities) ------------------------------------------

    /// Shows the second resource meter under the HP bar (e.g. stamina/focus).
    pub fn set_resource(&mut self, cur: i32, max: i32) {
        if self.resource == Some((cur, max)) {
            return;
        }
        let first = self.resource.is_none();
        self.resource = Some((cur, max));
        self.res_bar
            .set_value(f64::from(cur.max(0)) / f64::from(max.max(1)));
        self.res_text.set_text(&format!("{}/{max}", cur.max(0)));
        if first {
            self.layout_meters(true);
        }
    }

    pub fn clear_resource(&mut self) {
        if self.resource.take().is_some() {
            self.layout_meters(false);
        }
    }

    fn layout_meters(&mut self, res: bool) {
        self.res_bar.set_visible(res);
        self.res_text.set_visible(res);
        self.xp_bar
            .set_position(Vector2::new(36.0, if res { 31.0 } else { 24.0 }));
        self.plate
            .set_size(Vector2::new(170.0, if res { 46.0 } else { 40.0 }));
    }

    /// Ability slot `slot` (0..3): icon and cooldown (1 = just used, 0 = ready).
    pub fn set_ability(&mut self, slot: usize, icon: Option<Gd<Texture2D>>, cooldown_frac: f32) {
        if slot >= ABILITY_SLOTS {
            return;
        }
        if !self.ability_used[slot] {
            self.ability_used[slot] = true;
            let s = &mut self.abilities[slot];
            s.root.set_visible(true);
            s.refresh_glyph();
            self.place_quickbar();
        }
        let s = &mut self.abilities[slot];
        match icon {
            Some(t) => s.icon.set_texture(&t),
            None => s.icon.set_texture(&Texture2D::new_gd()),
        }
        s.set_cd(cooldown_frac);
    }

    pub fn clear_ability(&mut self, slot: usize) {
        if let Some(s) = self.abilities.get_mut(slot) {
            s.root.set_visible(false);
            self.ability_used[slot] = false;
            self.place_quickbar();
        }
    }

    // -- feed ---------------------------------------------------------------------------------

    fn feed_line(&mut self, text: &str, color: Color, secs: f32) {
        let mut l = feed_label(text, color);
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        l.set_custom_minimum_size(Vector2::new(FEED_W, 0.0));
        self.feed.add_child(&l);
        self.feed_items.push_back((l, secs));
        while self.feed_items.len() > FEED_MAX {
            if let Some((mut old, _)) = self.feed_items.pop_front() {
                old.queue_free();
            }
        }
    }

    /// Adds a line to the pickup feed.
    pub fn push(&mut self, text: &str, color: Color) {
        self.feed_line(text, color, FEED_TIME);
    }

    /// A game message (zone, party, system).
    pub fn message(&mut self, text: &str) {
        self.feed_line(text, theme::COL_DIM.lightened(0.25), FEED_TIME);
    }

    /// A chat line.
    pub fn chat(&mut self, who: &str, text: &str) {
        self.feed_line(
            &format!("{who}: {text}"),
            Color::from_rgb(0.75, 0.88, 1.0),
            CHAT_TIME,
        );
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

    /// Recent feed lines (tests / logs).
    pub fn feed_texts(&self) -> Vec<String> {
        self.feed_items
            .iter()
            .map(|(l, _)| l.get_text().to_string())
            .collect()
    }

    pub fn set_visible(&mut self, v: bool) {
        self.root.set_visible(v);
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
