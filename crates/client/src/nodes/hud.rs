//! In-session HUD (pixel art, 640x360 base viewport, absolute positions):
//!
//! - **top left**: player frame — live paper-doll portrait, level badge, name + title, HP bar,
//!   the optional resource bar, XP bar; under it the status row (coins, unspent points with
//!   its key glyph, buffs);
//! - **top right**: connection / party state and the zone name (the party panel of
//!   `combat_hud.rs` sits under it);
//! - **bottom right**: quick bar — the ability slots + Hearthmend (hosted, see below) and the
//!   tonic with count, key glyph and cooldown sweep;
//! - **bottom centre**: interaction prompt with the key glyph;
//! - **bottom left**: message feed (pickups, toasts, chat).
//!
//! ## Host slots for the ability system
//!
//! The HUD reserves three named, initially empty containers that `nodes/ability_hud.rs` (the
//! kit's Kindle meter, ability slots and status marks) mounts its widgets into, so the kit code
//! stays separate while everything reads as one HUD:
//!
//! - [`RESOURCE_HOST`]: a 124x7 strip under the HP bar in the player frame (the XP bar and the
//!   frame make room once something is in it);
//! - [`ABILITY_HOST`]: the left part of the quick bar (the bar keeps its right edge at the
//!   screen corner and grows left); [`QuickSlot`] is the slot widget to put there;
//! - [`STATUS_HOST`]: the end of the status row under the frame.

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
const WARNING_TIME: f32 = 14.0;
const CHAT_TIME: f32 = 9.0;
const BAR_W: f32 = 124.0;
const FEED_W: f32 = crate::logic::display::FEED.1;
/// The feed's box.
const FEED_H: f32 = 120.0;
/// Height the feed's lines may take (the oldest go first; at any text size).
const FEED_H_TEXT: f32 = crate::logic::display::FEED.2;
/// Node names of the host containers (see the module docs).
pub const RESOURCE_HOST: &str = "HudResourceHost";
pub const ABILITY_HOST: &str = "HudAbilityHost";
pub const STATUS_HOST: &str = "HudStatusHost";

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
        /// It is ours: our game is its server.
        host: bool,
        /// A world hosted from inside a game: its name says whose it is, so it is written out.
        hosted: bool,
        /// Through the online server, not directly.
        relayed: bool,
        /// "No answer from ...": instead of all this.
        silent: Option<String>,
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
    /// The thin bar under the HP bar: (label, current, max). Today XP to the next level.
    pub progress: (&'static str, u32, u32),
    pub coins: u32,
    pub potions: u32,
    /// Remaining quick-use cooldown as a fraction (0 = ready).
    pub potion_cd: f32,
    pub points: u16,
    /// Seconds left on the attack buff.
    pub fury: f32,
    /// In a friendly duel: what is left of our light, and whether it is counted in hits. It stands
    /// in the place of health meanwhile.
    pub duel: Option<(u16, bool)>,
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
pub(crate) fn outlined(text: &str, color: Color) -> Gd<Label> {
    let mut l = label(text, "DimLabel");
    l.add_theme_color_override("font_color", color);
    theme::use_outline_font(&mut l);
    l
}

/// Feed line: regular font on a translucent dark strip (long lines stay compact).
fn feed_label(text: &str, color: Color) -> Gd<Label> {
    let mut l = label(text, "FeedLabel");
    l.add_theme_color_override("font_color", color);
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

pub(crate) fn tex_rect(tex: Option<Gd<Texture2D>>, pos: Vector2) -> Gd<TextureRect> {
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

/// One quick-bar slot: frame, icon, cooldown sweep, count, key glyph (of input `action`).
pub(crate) struct QuickSlot {
    pub root: Gd<Control>,
    pub icon: Gd<TextureRect>,
    sweep: Gd<TextureProgressBar>,
    count: Gd<Label>,
    glyph_box: Gd<CenterContainer>,
    action: String,
}

impl QuickSlot {
    pub fn new(action: &str) -> Self {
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
        sweep.set_tint_progress(theme::alpha(theme::COL_PIT, 0.76));
        sweep.set_position(Vector2::new(3.0, 3.0));
        sweep.set_size(Vector2::new(16.0, 16.0));
        sweep.set_max(1.0);
        sweep.set_step(0.0);
        sweep.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&sweep);
        let mut count = outlined("", theme::text());
        // (Its outline reads over any icon; placed by `set_count`.)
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

    pub fn refresh_glyph(&mut self) {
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
    pub fn set_count(&mut self, text: &str) {
        self.count.set_text(text);
        self.count.set_visible(!text.is_empty());
        let w = theme::text_width(&self.count, text);
        self.count.set_position(Vector2::new(21.0 - w, 10.0));
        self.count.set_size(Vector2::new(w, 10.0));
    }

    pub fn set_cd(&mut self, frac: f32) {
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
    res_host: Gd<Control>,
    res_shown: bool,
    status_row: Gd<HBoxContainer>,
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
    prompt_box: Gd<CenterContainer>,
    prompt_text: String,
    /// Frames until a new prompt keeps its place (it knows its width once the old one is gone).
    prompt_new: u8,
    feed: Gd<VBoxContainer>,
    /// Line, time left, and whether it stays that long whatever comes after it (a warning).
    feed_items: VecDeque<(Gd<Label>, f32, bool)>,
    /// Width and height of the feed now.
    feed_room: (f32, f32),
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
        badge_style.set_content_margin(godot::builtin::Side::TOP, 1.0);
        badge_style.set_content_margin(godot::builtin::Side::BOTTOM, 1.0);
        badge.add_theme_stylebox_override("panel", &badge_style);
        badge.set_position(Vector2::new(5.0, 27.0));
        badge.set_custom_minimum_size(Vector2::new(24.0, 11.0));
        badge.set_mouse_filter(MouseFilter::IGNORE);
        let mut level = outlined("1", theme::COL_ACCENT);
        level.set_horizontal_alignment(HorizontalAlignment::CENTER);
        badge.add_child(&level);
        frame.add_child(&badge);

        let mut name = outlined("", theme::text());
        name.set_position(Vector2::new(36.0, 2.0));
        name.set_size(Vector2::new(BAR_W, 10.0));
        name.set_clip_text(true);
        frame.add_child(&name);
        let mut hp_bar = bar("HudHpBar", BAR_W, 10.0);
        hp_bar.set_position(Vector2::new(36.0, 12.0));
        frame.add_child(&hp_bar);
        let mut hp_text = outlined("", theme::COL_HOT);
        hp_text.set_position(Vector2::new(36.0, 12.0));
        hp_text.set_size(Vector2::new(BAR_W, 10.0));
        hp_text.set_horizontal_alignment(HorizontalAlignment::CENTER);
        frame.add_child(&hp_text);
        // Second resource meter (host; empty until the ability HUD mounts into it).
        let mut res_host = Control::new_alloc();
        res_host.set_name(RESOURCE_HOST);
        res_host.set_position(Vector2::new(36.0, 23.0));
        res_host.set_size(Vector2::new(BAR_W, 7.0));
        res_host.set_mouse_filter(MouseFilter::IGNORE);
        frame.add_child(&res_host);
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
        let (mut fury_box, fury) = icon_label("fury", "", theme::bad());
        fury_box.set_visible(false);
        status.add_child(&fury_box);
        let mut status_host = HBoxContainer::new_alloc();
        status_host.set_name(STATUS_HOST);
        status_host.add_theme_constant_override("separation", 2);
        status_host.set_mouse_filter(MouseFilter::IGNORE);
        status.add_child(&status_host);
        root.add_child(&status);

        // -- top right: connection + zone ------------------------------------------------
        let mut tr = VBoxContainer::new_alloc();
        tr.set_position(Vector2::new(640.0 - 4.0 - 200.0, 4.0));
        tr.set_size(Vector2::new(200.0, 22.0));
        // A long world or zone name grows to the left, never off the right edge.
        tr.set_h_grow_direction(godot::classes::control::GrowDirection::BEGIN);
        tr.add_theme_constant_override("separation", 1);
        tr.set_mouse_filter(MouseFilter::IGNORE);
        let mut net_row = HBoxContainer::new_alloc();
        net_row.set_alignment(godot::classes::box_container::AlignmentMode::END);
        net_row.add_theme_constant_override("separation", 3);
        let mut net_icon = tex_rect(theme::hud_icon("solo"), Vector2::ZERO);
        net_icon.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
        let net = outlined("", theme::text());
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
        let mut ability_host = HBoxContainer::new_alloc();
        ability_host.set_name(ABILITY_HOST);
        ability_host.add_theme_constant_override("separation", 3);
        ability_host.set_mouse_filter(MouseFilter::IGNORE);
        qb.add_child(&ability_host);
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
        prompt_box.set_position(Vector2::new(170.0, 300.0));
        prompt_box.set_size(Vector2::new(300.0, 16.0));
        prompt_box.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&prompt_box);

        // -- bottom left: feed ---------------------------------------------------------------
        let mut feed = VBoxContainer::new_alloc();
        feed.set_name("MessageFeed");
        feed.set_position(Vector2::new(4.0, 360.0 - 4.0 - FEED_H));
        feed.set_size(Vector2::new(FEED_W, FEED_H));
        feed.set_alignment(godot::classes::box_container::AlignmentMode::END);
        feed.add_theme_constant_override("separation", 1);
        feed.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&feed);

        // The player frame, its resource bars and the row under it stay together at the asked
        // UI scale: the rest of the HUD makes room.
        for mut c in [
            plate.clone().upcast::<Control>(),
            frame.clone(),
            status.clone().upcast(),
        ] {
            super::display::hang(&mut c, true);
        }
        layer.add_child(&root);
        Self {
            root,
            portrait_rig,
            name,
            level,
            hp_bar,
            hp_text,
            res_host,
            res_shown: false,
            status_row: status.clone(),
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
            prompt_box,
            prompt_text: String::new(),
            prompt_new: 0,
            feed,
            feed_items: VecDeque::new(),
            feed_room: (FEED_W, FEED_H_TEXT),
            last: None,
            epoch: u32::MAX,
        }
        .with_quickbar_placed()
    }

    /// Keeps the quick bar's right edge at the screen corner (it grows left with abilities).
    fn place_quickbar(&mut self) {
        let w = self.quickbar.get_combined_minimum_size().x.max(22.0);
        self.quickbar
            .set_position(Vector2::new(640.0 - 6.0 - w, 360.0 - 4.0 - 30.0));
        self.quickbar.set_size(Vector2::new(w, 30.0));
    }

    fn with_quickbar_placed(mut self) -> Self {
        self.place_quickbar();
        self
    }

    /// Top edge of the quick bar (what sits above it starts there).
    pub fn quickbar_top(&self) -> f32 {
        self.quickbar.get_position().y
    }

    /// Paper-doll look shown in the portrait.
    pub fn set_portrait(&mut self, look: &Appearance) {
        self.portrait_rig.bind_mut().set_appearance(look);
    }

    pub fn update(&mut self, d: &HudData, dt: f32) {
        self.tick_feed(dt);
        // Hosted widgets (ability HUD) may appear at any time.
        let res = self.res_host.get_child_count() > 0;
        if res != self.res_shown {
            self.res_shown = res;
            self.layout_meters(res);
        }
        self.place_quickbar();
        self.portrait_rig.bind_mut().advance(dt);
        let epoch = prefs::epoch();
        if epoch != self.epoch {
            self.epoch = epoch;
            self.potion.refresh_glyph();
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
        if let Some((light, hits)) = d.duel {
            use crate::logic::duel::{FULL, hits_left, shown};
            self.hp_bar.set_value(f64::from(light) / f64::from(FULL));
            self.hp_text.set_text(&match (hits, hits_left(light)) {
                (true, 1) => "1 hit left".to_owned(),
                (true, n) => format!("{n} hits left"),
                (false, _) => format!("light {}", shown(light)),
            });
        }
        // (Pale lilac for a duel's light: the red of the bar turned round.)
        self.hp_bar.set_self_modulate(if d.duel.is_some() {
            Color::from_rgb(0.95, 1.8, 3.4)
        } else {
            Color::WHITE
        });
        self.xp_bar
            .set_value(f64::from(d.progress.1) / f64::from(d.progress.2.max(1)));
        self.xp_bar.set_tooltip_text(&format!(
            "{} {}/{}",
            d.progress.0, d.progress.1, d.progress.2
        ));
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
                theme::bad()
            } else {
                theme::text()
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
            NetLine::Solo => ("solo", "Solo".to_owned(), theme::dim()),
            NetLine::Offline => ("offline", "Offline - solo".to_owned(), theme::bad()),
            NetLine::Connecting(url) => {
                ("connecting", format!("Connecting {url}"), theme::COL_ACCENT)
            }
            NetLine::Online {
                silent: Some(text), ..
            } => ("offline", text.clone(), theme::bad()),
            NetLine::Online {
                world,
                players,
                host,
                hosted,
                relayed,
                silent: None,
            } => (
                if *host { "host" } else { "online" },
                format!(
                    "{}  {players} player{}{}",
                    if *hosted {
                        world.clone()
                    } else {
                        short_world(world)
                    },
                    if *players == 1 { "" } else { "s" },
                    if *relayed { ", relayed" } else { "" }
                ),
                theme::good(),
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
        self.prompt_new = 3;
        for mut c in self.prompt_box.get_children().iter_shared() {
            c.queue_free();
        }
        if text.is_empty() {
            return;
        }
        if super::speech::on() {
            let said = match text.split_once(": ") {
                Some(("Up", rest)) => format!("{rest}: {}", super::prefs::key_label("move_up")),
                Some(("E", rest)) => format!("{rest}: {}", super::prefs::key_label("interact")),
                _ => text.to_owned(),
            };
            super::speech::notice("prompt", &said);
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
        self.prompt_box.add_child(&glyphs::prompt_panel(&row));
    }

    /// Where the prompt goes above 100 % UI scale (`logic::display::prompt_spot`). `bodies`: who
    /// stands near the player, in the UI's coordinates; `low`: the bottom edge is free.
    pub fn place_prompt(&mut self, bodies: &[(f32, f32, f32, f32)], low: bool) {
        let want = super::display::ui_scale();
        let at = self.prompt_box.get_position();
        let now = if self.prompt_new > 0 {
            self.prompt_new -= 1;
            0.0
        } else {
            at.y
        };
        let w = self.prompt_box.get_combined_minimum_size().x;
        let (x, y) = crate::logic::display::prompt_spot(want, w, bodies, low, now);
        let to = Vector2::new(x - self.prompt_box.get_size().x / 2.0, y);
        if at != to {
            self.prompt_box.set_position(to);
        }
    }

    /// Whether a prompt is shown.
    pub fn has_prompt(&self) -> bool {
        !self.prompt_text.is_empty()
    }

    /// Raises the feed by `px` (the chat line takes its bottom while open).
    pub fn set_feed_lift(&mut self, px: f32) {
        let y = 360.0 - 4.0 - FEED_H - px;
        if (self.feed.get_position().y - y).abs() > 0.5 {
            self.feed.set_position(Vector2::new(4.0, y));
        }
    }

    /// Less room for the feed than usual (`None`: as usual).
    pub fn set_feed_room(&mut self, room: Option<(f32, f32)>) {
        let room = room.unwrap_or((FEED_W, FEED_H_TEXT));
        if room == self.feed_room {
            return;
        }
        self.feed_room = room;
        for (l, ..) in &mut self.feed_items {
            l.set_custom_minimum_size(Vector2::new(room.0, 0.0));
        }
        self.feed.set_size(Vector2::new(room.0, FEED_H));
    }

    /// The feed's lines as laid out (at 100 %, from the feed's corner), if there are any.
    pub fn feed_box(&self) -> Option<Rect2> {
        let first = self.feed_items.front()?.0.get_rect();
        let all = (self.feed_items.iter()).fold(first, |a, (l, ..)| a.merge(l.get_rect()));
        Some(self.feed.get_global_transform() * all)
    }

    /// Whether the second meter (kindle) is mounted in the player frame.
    pub fn res_shown(&self) -> bool {
        self.res_shown
    }

    fn layout_meters(&mut self, res: bool) {
        self.xp_bar
            .set_position(Vector2::new(36.0, if res { 30.0 } else { 24.0 }));
        self.plate
            .set_size(Vector2::new(170.0, if res { 46.0 } else { 40.0 }));
        self.status_row
            .set_position(Vector2::new(6.0, if res { 50.0 } else { 44.0 }));
    }

    // -- feed ---------------------------------------------------------------------------------

    fn feed_line(&mut self, text: &str, color: Color, secs: f32, keep: bool) {
        let mut l = feed_label(text, color);
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        l.set_custom_minimum_size(Vector2::new(self.feed_room.0, 0.0));
        self.feed.add_child(&l);
        self.feed_items
            .push_back((l, super::notices::secs(secs), keep));
        while self.feed_items.len() > FEED_MAX && self.feed_drop() {}
    }

    /// Makes room: the oldest line goes, a warning only if there is nothing but warnings. The
    /// newest stays (false: there is no other).
    fn feed_drop(&mut self) -> bool {
        let older = self.feed_items.len().saturating_sub(1);
        if older == 0 {
            return false;
        }
        let plain = (self.feed_items.iter().take(older)).position(|(.., keep)| !keep);
        if let Some((mut l, ..)) = self.feed_items.remove(plain.unwrap_or(0)) {
            l.queue_free();
        }
        true
    }

    /// Adds a line to the pickup feed.
    pub fn push(&mut self, text: &str, color: Color) {
        super::notices::log("feed", text);
        self.feed_line(text, color, FEED_TIME, false);
    }

    /// A game message (zone, party, system).
    pub fn message(&mut self, text: &str) {
        super::notices::log("msg", text);
        self.feed_line(text, theme::dim().lightened(0.25), FEED_TIME, false);
    }

    /// [`Self::message`] with something in it that is for the eyes only: `logged` goes to the logs
    /// and to the voice, which has a log too.
    pub fn private_message(&mut self, text: &str, logged: &str) {
        super::notices::log("msg", logged);
        self.feed_line(text, theme::dim().lightened(0.25), FEED_TIME, false);
    }

    /// Something may be wrong with the player's things: stays longer than a message.
    pub fn warning(&mut self, text: &str) {
        let line = format!("! {text}");
        super::notices::log("msg", text);
        self.feed_line(&line, theme::bad(), WARNING_TIME, true);
    }

    /// A chat line.
    pub fn chat(&mut self, who: &str, text: &str) {
        let line = format!("{who}: {text}");
        super::speech::notice("chat", &line);
        self.feed_line(&line, theme::COL_CHAT, CHAT_TIME, false);
    }

    fn tick_feed(&mut self, dt: f32) {
        for (l, t, _) in &mut self.feed_items {
            *t -= dt;
            let a = (*t / 0.6).clamp(0.0, 1.0);
            l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
        self.feed_items.retain_mut(|(l, t, _)| {
            if *t <= 0.0 {
                l.queue_free();
            }
            *t > 0.0
        });
        // The feed keeps to its box (larger text wraps into more rows): the oldest lines go
        // first. The box stays clear of the inspect panel above it; a warning may use all of it.
        let warned = self.feed_items.iter().any(|(.., keep)| *keep);
        let cap = if warned && self.feed_room == (FEED_W, FEED_H_TEXT) {
            FEED_H
        } else {
            self.feed_room.1
        };
        let height = |items: &VecDeque<(Gd<Label>, f32, bool)>| -> f32 {
            items
                .iter()
                .map(|(l, ..)| l.get_combined_minimum_size().y + 1.0)
                .sum()
        };
        while height(&self.feed_items) > cap && self.feed_drop() {}
        // (Lines that were wrapped for less room push the box open; it doesn't close by itself.)
        if self.feed.get_size().y > FEED_H + 0.5 {
            self.feed.set_size(Vector2::new(self.feed_room.0, FEED_H));
        }
    }

    /// Recent feed lines (tests / logs).
    pub fn feed_texts(&self) -> Vec<String> {
        self.feed_items
            .iter()
            .map(|(l, ..)| l.get_text().to_string())
            .collect()
    }

    pub fn set_visible(&mut self, v: bool) {
        self.root.set_visible(v);
    }

    /// Whether the HUD (and its message feed) is on screen.
    pub fn is_visible(&self) -> bool {
        self.root.is_visible()
    }

    pub fn free(&mut self) {
        // Out of the layer at once: a session started in this same tick looks its hosts up by
        // name, and would mount its kit HUD in this one and lose it when the tick ends.
        if let Some(mut parent) = self.root.get_parent() {
            parent.remove_child(&self.root);
        }
        self.root.queue_free();
    }
}

/// A world code short enough for the top-right line (codes may be 32 characters long).
pub(crate) fn short_world(world: &str) -> String {
    const MAX: usize = 12;
    if world.chars().count() <= MAX {
        world.to_owned()
    } else {
        let head: String = world.chars().take(MAX - 1).collect();
        format!("{head}~")
    }
}
