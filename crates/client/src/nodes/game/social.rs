//! Social layer of a play session: the emote wheel, emote and chat bubbles over heads, the
//! chat input, profile exchange (level / title / gear for nameplates and inspect) and the
//! inspect panel. Rules live in `logic/social.rs`; network: `GameEvent::{Emote, Chat,
//! Profile}` (protocol v5; chat is world-wide, the rest zone-scoped).
//!
//! Test hook `--social-test`: once another player is in the zone, send an emote and a chat
//! line (repeated a few times), then inspect them once their profile arrived; with `--shots`
//! a screenshot is taken while bubbles are up. The test character wears the default "Newcomer"
//! title (use a throwaway `--profile`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use coop_protocol::{ClientMsg, EquipSlot, GameEvent, GearInfo, PlayerId, PlayerProfile};
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{
    CanvasLayer, Control, DisplayServer, HBoxContainer, Input, Label, LineEdit, NinePatchRect,
    Node2D, PanelContainer, Sprite2D, TextureRect, VBoxContainer,
};
use godot::global::Key;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::items::equip_slot_name;
use crate::logic::social::{
    BUBBLE_COLS, BUBBLE_LINES, EMOTE_SECS, EMOTES, chat_secs, clean_chat, emote, wheel_offset,
    wheel_slot, wrap,
};
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::display::part;
use crate::nodes::hands;
use crate::nodes::{glyphs, theme};

const WHEEL_R: f32 = 48.0;
const WHEEL_CENTER: Vector2 = Vector2::new(320.0, 170.0);
const INSPECT_RANGE: f32 = 120.0;
const PROFILE_EVERY: f32 = 1.0;

/// Who a bubble belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Me,
    Remote(PlayerId),
}

struct Bubble {
    owner: Owner,
    node: Gd<Node2D>,
    /// Emote sprite (pop animation) or chat panel.
    sprite: Option<Gd<Sprite2D>>,
    t: f32,
    life: f32,
}

struct Wheel {
    root: Gd<Control>,
    slots: Vec<(Gd<TextureRect>, Gd<TextureRect>)>,
    caption: Gd<Label>,
    hover: Option<usize>,
    /// Opened by holding the emote input; releasing it with a slot highlighted sends.
    held: bool,
    keys_down: [bool; 10],
    /// Where the wheel's centre is on screen (around the player).
    center: Vector2,
}

pub(super) struct Inspect {
    root: Gd<Control>,
    rig: Gd<AppearanceRig>,
    target: PlayerId,
}

#[derive(Default)]
struct SocialTest {
    shots: Option<PathBuf>,
    t: f32,
    sent: u32,
    next_send: f32,
    inspected: bool,
    shot_taken: bool,
    emotes_seen: u32,
    chats_seen: u32,
    moved: bool,
    /// Time the screenshot is due (bubbles had time to pop in).
    shot_at: Option<f32>,
}

/// Per-session social state (a field of `Session`).
pub(in crate::nodes::game) struct SocialSession {
    layer: Gd<CanvasLayer>,
    bubbles: Vec<Bubble>,
    wheel: Option<Wheel>,
    chat: Option<Gd<LineEdit>>,
    /// Ignore the chat key until it is released (the Enter that sent a line).
    chat_cooldown: bool,
    /// A menu, dialogue, station, overlay or skill check had the keys last tick: an Enter that
    /// closed it must not also open the chat line.
    ui_had_keys: bool,
    /// Enter was down when the chat line opened: only a fresh press sends.
    chat_enter_held: bool,
    profiles: BTreeMap<PlayerId, PlayerProfile>,
    sent_profile: Option<PlayerProfile>,
    profile_t: f32,
    inspect: Option<Inspect>,
    test: Option<SocialTest>,
    /// The developer tools' free camera has the keys: the character stands still.
    pub dev_hold: bool,
    /// An instrument (or its book) has the keys (`game/music.rs`).
    pub music_hold: bool,
    /// Photo mode has the keys (`game/photo.rs`).
    pub photo_hold: bool,
    /// Last emote this player sent (tests).
    pub last_emote: Option<u8>,
}

impl SocialSession {
    /// What another player told of themselves, if they did.
    pub fn profile(&self, id: PlayerId) -> Option<&PlayerProfile> {
        self.profiles.get(&id)
    }

    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let args: Vec<String> = godot::classes::Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .map(|s| s.to_string())
            .collect();
        let test = args
            .iter()
            .any(|a| a == "--social-test")
            .then(|| SocialTest {
                shots: args
                    .iter()
                    .find_map(|a| a.strip_prefix("--shots=").map(PathBuf::from)),
                next_send: 1.5,
                ..Default::default()
            });
        Self {
            layer: layer.clone(),
            bubbles: Vec::new(),
            wheel: None,
            chat: None,
            chat_cooldown: false,
            ui_had_keys: false,
            chat_enter_held: false,
            profiles: BTreeMap::new(),
            sent_profile: None,
            profile_t: 0.0,
            inspect: None,
            test,
            dev_hold: false,
            music_hold: false,
            photo_hold: false,
            last_emote: None,
        }
    }

    /// Wheel or chat input open: gameplay input is suppressed (the world keeps running).
    /// A paused menu had the keys this frame (the session didn't tick).
    pub fn note_ui_had_keys(&mut self) {
        self.ui_had_keys = true;
    }

    /// Height the chat line takes at the bottom of the screen (0 when closed).
    pub fn chat_height(&self) -> f32 {
        self.chat.as_ref().map_or(0.0, |c| c.get_size().y + 4.0)
    }

    pub fn captures_input(&self) -> bool {
        self.wheel.is_some()
            || self.chat.is_some()
            || self.dev_hold
            || self.music_hold
            || self.photo_hold
    }

    /// The inspect panel is open (the quest tracker and hint cards step aside for it).
    pub fn inspect_open(&self) -> bool {
        self.inspect.is_some()
    }

    /// Chat line or inspect panel open: other hotkeys (menus) stay off.
    pub fn blocks_hotkeys(&self) -> bool {
        self.wheel.is_some()
            || self.chat.is_some()
            || self.inspect.is_some()
            || self.music_hold
            || self.photo_hold
    }

    /// Next profile tick re-sends (someone joined the zone / we entered one).
    pub fn resend_profile(&mut self) {
        self.sent_profile = None;
        self.profile_t = PROFILE_EVERY;
    }

    pub fn chat_is_open(&self) -> bool {
        self.chat.is_some()
    }

    pub fn wheel_is_open(&self) -> bool {
        self.wheel.is_some()
    }

    /// Test hook: types into the open chat line.
    pub fn set_chat_text(&mut self, text: &str) {
        if let Some(e) = &mut self.chat {
            e.set_text(text);
        }
    }

    /// Test hook.
    pub fn close_wheel_now(&mut self) {
        self.close_wheel();
    }

    fn close_wheel(&mut self) {
        if let Some(mut w) = self.wheel.take() {
            w.root.queue_free();
        }
    }

    /// Test hook (UI tour).
    pub fn close_chat_now(&mut self) {
        self.close_chat();
    }

    fn close_chat(&mut self) {
        if let Some(mut c) = self.chat.take() {
            c.queue_free();
        }
    }

    fn close_inspect(&mut self) {
        if let Some(mut i) = self.inspect.take() {
            i.root.queue_free();
        }
    }

    pub fn free(&mut self) {
        self.close_wheel();
        self.close_chat();
        self.close_inspect();
        for mut b in self.bubbles.drain(..) {
            if b.node.is_instance_valid() {
                b.node.queue_free();
            }
        }
    }
}

fn outlined(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_theme_type_variation("DimLabel");
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_outline_color", theme::COL_INK);
    l.add_theme_constant_override("outline_size", 2);
    crate::nodes::theme::text_shadow(&mut l);
    l
}

fn emote_bubble(id: u8) -> (Gd<Node2D>, Option<Gd<Sprite2D>>) {
    let mut node = Node2D::new_alloc();
    node.set_name("EmoteBubble");
    let mut sp = Sprite2D::new_alloc();
    if let Some(t) = theme::emote_icon(id) {
        sp.set_texture(&t);
    }
    sp.set_offset(Vector2::new(0.0, -9.0));
    sp.set_scale(Vector2::new(0.3, 0.3));
    node.add_child(&sp);
    (node, Some(sp))
}

fn chat_bubble(text: &str) -> Gd<Node2D> {
    let lines = wrap(text, BUBBLE_COLS, BUBBLE_LINES);
    let mut l = Label::new_alloc();
    theme::apply(&mut l);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    // As wide as its longest line; 4 px padding, 1 px between lines.
    // (Outside the tree the label itself doesn't know the UI's font yet.)
    let text_w = lines
        .iter()
        .map(|t| theme::small_text_width(t))
        .fold(0.0, f32::max);
    let w = (text_w + 8.0).max(18.0).round();
    let h = lines.len() as f32 * 9.0 + 7.0;
    let mut node = Node2D::new_alloc();
    node.set_name("ChatBubble");
    let mut bg = NinePatchRect::new_alloc();
    if let Some(t) = theme::texture(theme::UI_CHAT_BUBBLE) {
        bg.set_texture(&t);
    }
    for m in [
        godot::builtin::Side::LEFT,
        godot::builtin::Side::TOP,
        godot::builtin::Side::RIGHT,
        godot::builtin::Side::BOTTOM,
    ] {
        bg.set_patch_margin(m, 4);
    }
    let x0 = -(w / 2.0).floor();
    bg.set_position(Vector2::new(x0, -h - 4.0));
    bg.set_size(Vector2::new(w, h));
    bg.set_mouse_filter(MouseFilter::IGNORE);
    node.add_child(&bg);
    l.set_text(&lines.join("\n"));
    l.add_theme_color_override("font_color", theme::COL_INK);
    l.add_theme_constant_override("line_spacing", 1);
    l.set_position(Vector2::new(x0 + 4.0, -h - 4.0 + 3.0));
    l.set_size(Vector2::new(w - 6.0, h - 4.0));
    l.set_mouse_filter(MouseFilter::IGNORE);
    node.add_child(&l);
    let mut tail = TextureRect::new_alloc();
    if let Some(t) = theme::texture(theme::UI_CHAT_TAIL) {
        tail.set_texture(&t);
    }
    tail.set_position(Vector2::new(-3.0, -5.0));
    node.add_child(&tail);
    node
}

impl Game {
    // -- network ------------------------------------------------------------------------------

    pub(super) fn social_on_emote(&mut self, s: &mut Session, from: PlayerId, id: u8) {
        let Some(e) = emote(id) else { return };
        let who = s.remote_name(from);
        godot_print!("[social] emote from {who}: {}", e.key);
        if let Some(t) = &mut s.social.test {
            t.emotes_seen += 1;
        }
        if e.key == "wave" {
            self.deeds_waved_at(s);
        }
        Self::show_emote(s, Owner::Remote(from), id);
    }

    pub(super) fn social_on_chat(&mut self, s: &mut Session, from: PlayerId, text: &str) {
        let Some(text) = clean_chat(text) else { return };
        let who = s
            .zone
            .party
            .get(&from)
            .map_or_else(|| s.remote_name(from), |m| m.name.clone());
        s.rpg.hud.chat(&who, &text);
        let here = s.remotes.contains_key(&from);
        godot_print!(
            "[social] chat {} {who}: {text}",
            if here { "bubble" } else { "line" }
        );
        if let Some(t) = &mut s.social.test {
            t.chats_seen += 1;
        }
        if here && crate::nodes::prefs::chat_bubbles() {
            Self::show_chat(s, Owner::Remote(from), &text);
        }
    }

    pub(super) fn social_on_profile(&mut self, s: &mut Session, from: PlayerId, p: PlayerProfile) {
        godot_print!(
            "[social] profile {}: Lv{} title='{}' gear={}",
            s.remote_name(from),
            p.level,
            p.title,
            p.gear.len()
        );
        if let Some(r) = s.remotes.get_mut(&from) {
            r.bind_mut().set_title(&p.title);
        }
        s.social.profiles.insert(from, p);
        self.named_seen(s);
        if s.social.inspect.as_ref().is_some_and(|i| i.target == from) {
            self.open_inspect(s, from);
        }
    }

    fn my_profile(&self) -> PlayerProfile {
        let c = &self.character;
        PlayerProfile {
            level: crate::logic::social::shown_level(c),
            title: c.title_text().unwrap_or_default().to_owned(),
            gear: EquipSlot::ALL
                .iter()
                .filter_map(|slot| {
                    let it = c.equipment.get(slot)?;
                    Some(GearInfo {
                        slot: *slot,
                        def: it.def,
                        rarity: it.rarity,
                        level: it.ilvl,
                        name: it.display_name(),
                    })
                })
                .collect(),
            total_level: c.total_level().min(u32::from(u16::MAX)) as u16,
            top_skills: c.skills.top(4),
            duels: c.duels.fought,
            duels_won: c.duels.won,
        }
    }

    // -- bubbles -----------------------------------------------------------------------------

    fn attach_bubble(
        s: &mut Session,
        owner: Owner,
        node: Gd<Node2D>,
        sprite: Option<Gd<Sprite2D>>,
        life: f32,
    ) {
        // One bubble per player: the newest replaces the previous one.
        s.social.bubbles.retain_mut(|b| {
            if b.owner == owner {
                if b.node.is_instance_valid() {
                    b.node.queue_free();
                }
                false
            } else {
                true
            }
        });
        let mut node = node;
        node.set_z_index(30);
        node.set_visibility_layer(part::NEVER);
        match owner {
            Owner::Me => {
                node.set_position(Vector2::new(0.0, -40.0));
                s.player.add_child(&node);
            }
            Owner::Remote(id) => {
                let Some(r) = s.remotes.get_mut(&id) else {
                    node.queue_free();
                    return;
                };
                let y = r.bind().bubble_y();
                node.set_position(Vector2::new(0.0, y));
                r.add_child(&node);
            }
        }
        s.social.bubbles.push(Bubble {
            owner,
            node,
            sprite,
            t: 0.0,
            life,
        });
    }

    fn show_emote(s: &mut Session, owner: Owner, id: u8) {
        let (node, sprite) = emote_bubble(id);
        Self::attach_bubble(s, owner, node, sprite, EMOTE_SECS);
        crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
    }

    fn show_chat(s: &mut Session, owner: Owner, text: &str) {
        let node = chat_bubble(text);
        Self::attach_bubble(
            s,
            owner,
            node,
            None,
            crate::nodes::notices::secs(chat_secs(text)),
        );
    }

    /// Plays emote `id` locally and sends it.
    pub(super) fn send_emote(&mut self, s: &mut Session, id: u8) {
        let Some(e) = emote(id) else { return };
        godot_print!("[social] sent emote {}", e.key);
        s.quests.push(crate::logic::quests::QuestEvent::Emote {
            name: e.key.to_owned(),
            near: Vec::new(),
        });
        if e.key == "wave" {
            self.deeds_waves(s);
            self.giant_waves(s);
        }
        s.social.last_emote = Some(id);
        Self::show_emote(s, Owner::Me, id);
        s.send(ClientMsg::Event(GameEvent::Emote { id }));
        // The body acts it out (others see the pose through our replicated animation).
        if let Some((pose, secs)) = crate::logic::social::emote_pose(id) {
            s.player.bind_mut().set_pose(Some(pose), secs);
        }
        if id == crate::logic::social::EMOTE_PHOTO {
            self.photo_call(s);
        }
        if id == crate::logic::social::EMOTE_CALL {
            self.companion_call(s);
        }
        self.cosmetic_emote_hook(s, id);
    }

    /// Sends a chat line (world-wide) and shows it over our head.
    pub(super) fn send_chat(&mut self, s: &mut Session, text: &str) {
        let Some(text) = clean_chat(text) else { return };
        godot_print!("[social] sent chat: {text}");
        let me = self.character.name.clone();
        s.rpg.hud.chat(&me, &text);
        if crate::nodes::prefs::chat_bubbles() {
            Self::show_chat(s, Owner::Me, &text);
        }
        s.send(ClientMsg::Event(GameEvent::Chat { text }));
    }

    fn tick_bubbles(s: &mut Session, dt: f32) {
        s.social.bubbles.retain_mut(|b| {
            if !b.node.is_instance_valid() {
                return false;
            }
            b.t += dt;
            if b.t >= b.life {
                b.node.queue_free();
                return false;
            }
            // Pop in, gentle bob, fade out.
            let pop = (b.t / 0.18).min(1.0);
            let k = if pop < 1.0 {
                0.3 + pop * 0.9
            } else {
                1.0 + (1.0 - ((b.t - 0.18) / 0.12).min(1.0)) * 0.2
            };
            if let Some(sp) = &mut b.sprite {
                sp.set_scale(Vector2::new(k.min(1.2), k.min(1.2)));
                sp.set_position(Vector2::new(0.0, ((b.t * 3.0).sin() * 1.2).round()));
            }
            let fade = ((b.life - b.t) / 0.3).clamp(0.0, 1.0);
            b.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, fade));
            true
        });
    }

    // -- wheel --------------------------------------------------------------------------------

    /// Test hook: opens the emote wheel (as if the emote input was pressed).
    pub(super) fn social_open_wheel(s: &mut Session) {
        Self::open_wheel(s, false);
    }

    pub(super) fn open_wheel(s: &mut Session, held: bool) {
        let mut root = Control::new_alloc();
        root.set_name("EmoteWheel");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        // Around the player (it used to open at screen centre, away from the character when
        // the camera is clamped at a zone edge), kept fully on screen.
        let r = WHEEL_R + 17.0;
        let center = wheel_center(s);
        root.set_position(center - WHEEL_CENTER);
        // Backing disc so the wheel reads over any background.
        let mut disc = godot::classes::Panel::new_alloc();
        let mut sb = godot::classes::StyleBoxFlat::new_gd();
        sb.set_bg_color(theme::alpha(theme::COL_PIT, 0.72));
        sb.set_border_color(theme::alpha(theme::COL_IRON, 0.9));
        sb.set_border_width_all(1);
        sb.set_corner_radius_all(r as i32);
        sb.set_corner_detail(12);
        sb.set_anti_aliased(false);
        disc.add_theme_stylebox_override("panel", &sb);
        disc.set_position(WHEEL_CENTER - Vector2::new(r, r));
        disc.set_size(Vector2::new(2.0 * r, 2.0 * r));
        disc.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&disc);
        let mut slots = Vec::new();
        for (i, e) in EMOTES.iter().enumerate() {
            let (dx, dy) = wheel_offset(i, WHEEL_R);
            let c = WHEEL_CENTER + Vector2::new(dx, dy);
            let mut socket = TextureRect::new_alloc();
            if let Some(t) = theme::texture(theme::UI_WHEEL_SLOT) {
                socket.set_texture(&t);
            }
            socket.set_position(c - Vector2::new(12.0, 12.0));
            root.add_child(&socket);
            let mut icon = TextureRect::new_alloc();
            if let Some(t) = theme::emote_icon(e.id) {
                icon.set_texture(&t);
            }
            icon.set_position(c - Vector2::new(9.0, 10.0));
            root.add_child(&icon);
            let mut n = outlined(&((i + 1) % 10).to_string(), theme::dim());
            n.set_position(c + Vector2::new(6.0, 3.0));
            root.add_child(&n);
            slots.push((socket, icon));
        }
        let mut caption = outlined("Emote", theme::COL_ACCENT);
        caption.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        // Above the ring (in the middle, the slot numbers ran into it).
        caption.set_position(WHEEL_CENTER - Vector2::new(40.0, r + 12.0));
        caption.set_size(Vector2::new(80.0, 10.0));
        root.add_child(&caption);
        let pad = crate::nodes::prefs::prompt_device() == crate::logic::bindings::Device::Gamepad;
        let key = crate::nodes::prefs::key_label("use_potion");
        let hint_text = crate::logic::social::wheel_hint(pad, &key);
        let mut hint = outlined(&hint_text, theme::dim());
        hint.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        hint.set_position(WHEEL_CENTER + Vector2::new(-70.0, WHEEL_R + 21.0));
        hint.set_size(Vector2::new(140.0, 10.0));
        root.add_child(&hint);
        s.social.layer.add_child(&root);
        let mut keys_down = [false; 10];
        let input = Input::singleton();
        for (i, k) in keys_down.iter_mut().enumerate() {
            *k = input.is_physical_key_pressed(number_key(i));
        }
        s.social.wheel = Some(Wheel {
            root,
            slots,
            caption,
            hover: None,
            held,
            keys_down,
            center,
        });
    }

    fn wheel_highlight(w: &mut Wheel, hover: Option<usize>) {
        if w.hover == hover {
            return;
        }
        w.hover = hover;
        for (i, (socket, icon)) in w.slots.iter_mut().enumerate() {
            let on = Some(i) == hover;
            if let Some(t) = theme::texture(if on {
                theme::UI_WHEEL_SLOT_ACTIVE
            } else {
                theme::UI_WHEEL_SLOT
            }) {
                socket.set_texture(&t);
            }
            icon.set_modulate(if on || hover.is_none() {
                Color::WHITE
            } else {
                theme::FADED
            });
        }
        w.caption
            .set_text(hover.map_or("Emote", |i| EMOTES[i].name));
        if let Some(i) = hover {
            crate::nodes::speech::choice(EMOTES[i].name);
            crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
        }
    }

    /// Wheel input; returns the emote to send, if one was picked.
    fn tick_wheel(&mut self, s: &mut Session) -> Option<u8> {
        if crate::nodes::prefs::input_blanked() {
            return None;
        }
        let input = Input::singleton();
        let w = s.social.wheel.as_mut()?;
        // Number row: direct pick.
        let mut picked = None;
        for (i, was_down) in w.keys_down.iter_mut().enumerate() {
            let down = input.is_physical_key_pressed(number_key(i));
            if down && !*was_down {
                picked = Some(i);
            }
            *was_down = down;
        }
        // Direction: stick / arrows, or the mouse when it is away from the centre.
        let v = input.get_vector("move_left", "move_right", "move_up", "move_down");
        let mut hover = wheel_slot(v.x, v.y, 0.5);
        if hover.is_none()
            && let Some(vp) = s.social.layer.get_viewport()
        {
            let m = vp.get_mouse_position() - w.center;
            if m.length() > 18.0 && m.length() < WHEEL_R + 30.0 {
                hover = wheel_slot(m.x, m.y, 18.0);
            }
        }
        let hover = hover.or(if v.length() < 0.2 { w.hover } else { None });
        Self::wheel_highlight(w, hover);
        let confirm = input.is_action_just_pressed("jump")
            || input.is_action_just_pressed("attack")
            || input.is_action_just_pressed("ui_accept")
            || input.is_mouse_button_pressed(godot::global::MouseButton::LEFT);
        let released = w.held && !input.is_action_pressed("emote");
        if released {
            w.held = false;
        }
        let toggled = !w.held && input.is_action_just_pressed("emote");
        if input.is_action_just_pressed("ui_cancel") || input.is_action_just_pressed("menu") {
            s.social.close_wheel();
            return None;
        }
        // (Every button of a gamepad is taken in play: the wheel is the way to an instrument.)
        if input.is_action_just_pressed("use_potion") || input.is_action_just_pressed("instrument")
        {
            s.social.close_wheel();
            s.music.ask = true;
            return None;
        }
        let pick = picked
            .or_else(|| {
                (confirm || released || toggled)
                    .then_some(w.hover)
                    .flatten()
            })
            .map(|i| EMOTES[i].id);
        if pick.is_some() || toggled {
            s.social.close_wheel();
        }
        pick
    }

    // -- chat ---------------------------------------------------------------------------------

    pub(super) fn open_chat(s: &mut Session) {
        let mut e = LineEdit::new_alloc();
        e.set_name("ChatInput");
        theme::apply(&mut e);
        // Short enough for the 240 px box at the small font (the long hint was cut off).
        e.set_placeholder("Say something (Enter: send, Esc: cancel)");
        e.set_max_length(crate::logic::social::CHAT_MAX as i32);
        e.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        // At the bottom edge; the feed moves up above it while it is open (it used to sit
        // over the last feed lines).
        e.set_size(Vector2::new(260.0, 14.0));
        let h = e.get_combined_minimum_size().y.max(14.0);
        e.set_position(Vector2::new(4.0, 360.0 - 4.0 - h));
        s.social.layer.add_child(&e);
        e.call_deferred("grab_focus", &[]);
        crate::nodes::osk::request(&e);
        s.social.chat = Some(e);
        s.social.chat_enter_held = true;
    }

    fn tick_chat(&mut self, s: &mut Session) {
        let input = Input::singleton();
        let Some(e) = &s.social.chat else { return };
        if let Some(end) = crate::nodes::osk::outcome(e) {
            let text = e.get_text().to_string();
            s.social.close_chat();
            if end == crate::logic::osk::End::Done {
                self.send_chat(s, &text);
            }
            return;
        }
        if crate::nodes::prefs::input_blanked() {
            // The console's Enter must not send the line (nor the one that closes the tools).
            s.social.chat_enter_held = true;
            return;
        }
        if input.is_action_just_pressed("ui_cancel") {
            s.social.close_chat();
            return;
        }
        let enter = input.is_key_pressed(Key::ENTER) || input.is_key_pressed(Key::KP_ENTER);
        if s.social.chat_enter_held {
            s.social.chat_enter_held = enter;
            return;
        }
        if enter {
            let text = e.get_text().to_string();
            s.social.close_chat();
            s.social.chat_cooldown = true;
            self.send_chat(s, &text);
        }
    }

    // -- inspect ------------------------------------------------------------------------------

    fn nearest_remote(s: &Session) -> Option<PlayerId> {
        let me = s.player.bind().feet();
        s.remotes
            .iter()
            .filter(|(_, r)| r.bind().has_state())
            .map(|(id, r)| (*id, (r.bind().feet() - me).length()))
            .filter(|(_, d)| *d <= INSPECT_RANGE)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    /// UI tour: a made-up player next to us (a dressed look, a title, gear and skills like a
    /// real profile) and the inspect panel open on them. `remove` takes them away again.
    pub(super) fn ui_tour_inspect(&mut self, s: &mut Session, remove: bool) {
        let id = PlayerId(9_001);
        if remove {
            s.social.close_inspect();
            s.social.profiles.remove(&id);
            if let Some(mut r) = s.remotes.remove(&id) {
                r.queue_free();
            }
            return;
        }
        let mut look = super::cosmetics_test::random_look(7);
        // (The longest line a companion can make.)
        look.style.companion = 11;
        look.style.companion_name = "Marzipan Tuppe".into();
        (look.style.companion_colour, look.style.companion_bond) = (1, 10);
        let mut r = crate::nodes::remote_player::RemotePlayer::new_alloc();
        r.set_name("TourInspect");
        s.world_root.add_child(&r);
        r.bind_mut().setup("Tamsin-the-Bold", &look);
        let feet = s.player.bind().feet();
        r.bind_mut().push_state(
            crate::nodes::now_secs(),
            coop_protocol::PlayerState {
                pos: (feet + crate::logic::math::V2::new(24.0, 0.0)).arr(),
                facing: -1,
                hp: 74,
                max_hp: 90,
                level: 31,
                ..Default::default()
            },
        );
        r.bind_mut().update(crate::nodes::now_secs() + 0.2, 0.0);
        let mut p = self.my_profile();
        p.level = 31;
        p.total_level = 412;
        p.title = "Warden of the Lower Wells".into();
        (p.duels, p.duels_won) = (17, 9);
        if p.gear.is_empty() {
            p.gear = [(EquipSlot::Weapon, 103u16), (EquipSlot::Body, 205u16)]
                .into_iter()
                .map(|(slot, def)| GearInfo {
                    slot,
                    def,
                    rarity: coop_protocol::Rarity::Rare,
                    level: 30,
                    name: crate::logic::items::item_def(def)
                        .map_or("Gear".to_owned(), |d| format!("Gleaming {}", d.name)),
                })
                .collect();
        }
        let cat = crate::logic::skills::skills();
        p.top_skills = cat
            .skills
            .iter()
            .take(4)
            .enumerate()
            .map(|(i, d)| (d.num, 48 - i as u16 * 5))
            .collect();
        s.social.profiles.insert(id, p.clone());
        r.bind_mut().set_title(&p.title);
        s.remotes.insert(id, r);
        self.open_inspect(s, id);
    }

    /// Opens (or refreshes) the inspect panel for `id`.
    pub(super) fn open_inspect(&mut self, s: &mut Session, id: PlayerId) {
        s.social.close_inspect();
        let Some(r) = s.remotes.get(&id) else { return };
        let r = r.bind();
        let name = r.player_name.clone();
        let look = r.appearance.clone();
        let state = r.last_state();
        drop(r);
        let profile = s.social.profiles.get(&id).cloned();

        let mut root = Control::new_alloc();
        root.set_name("InspectPanel");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(8.0, 64.0));
        panel.set_custom_minimum_size(Vector2::new(220.0, 0.0));
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 3);
        let mut head = HBoxContainer::new_alloc();
        let mut n = Label::new_alloc();
        n.set_text(&name);
        n.set_theme_type_variation("HeaderLabel");
        head.add_child(&n);
        let level = profile
            .as_ref()
            .map(|p| p.level)
            .or(state.map(|s| s.level))
            .unwrap_or(1);
        let total = profile
            .as_ref()
            .map(|p| p.total_level)
            .filter(|t| *t > 0)
            .or(state.map(|s| s.total_level).filter(|t| *t > 0));
        let mut lv = Label::new_alloc();
        lv.set_text(&match total {
            Some(t) => format!("Combat {level}  Total {t}"),
            None => format!("Combat {level}"),
        });
        lv.set_theme_type_variation("DimLabel");
        lv.add_theme_color_override("font_color", theme::text());
        head.add_child(&lv);
        col.add_child(&head);
        if let Some(t) = profile
            .as_ref()
            .map(|p| p.title.clone())
            .filter(|t| !t.is_empty())
        {
            let mut l = Label::new_alloc();
            l.set_text(&format!("\"{t}\""));
            l.set_theme_type_variation("DimLabel");
            l.add_theme_color_override("font_color", theme::COL_ACCENT);
            col.add_child(&l);
        }
        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 6);
        let mut holder = Control::new_alloc();
        holder.set_custom_minimum_size(Vector2::new(64.0, 96.0));
        let mut back = PanelContainer::new_alloc();
        back.set_theme_type_variation("InsetPanel");
        back.set_size(Vector2::new(64.0, 96.0));
        holder.add_child(&back);
        let mut rig = AppearanceRig::new_alloc();
        rig.set_position(Vector2::new(32.0, 92.0));
        rig.set_scale(Vector2::new(2.0, 2.0));
        rig.bind_mut().set_appearance(&look);
        holder.add_child(&rig);
        body.add_child(&holder);
        let mut gear = VBoxContainer::new_alloc();
        gear.add_theme_constant_override("separation", 1);
        // (One row for both: a taller panel would lie over the feed.)
        let mut vitals = HBoxContainer::new_alloc();
        vitals.add_theme_constant_override("separation", 8);
        if let Some(st) = state {
            let mut hp = Label::new_alloc();
            hp.set_text(&format!("HP {}/{}", st.hp.max(0), st.max_hp));
            hp.set_theme_type_variation("DimLabel");
            vitals.add_child(&hp);
        }
        let duels = profile.as_ref().and_then(|p| {
            let (fought, won) = (p.duels, p.duels_won);
            crate::logic::duel::Tally { fought, won }.text()
        });
        if let Some(text) = duels {
            let mut l = Label::new_alloc();
            l.set_text(&text);
            l.set_theme_type_variation("DimLabel");
            vitals.add_child(&l);
        }
        gear.add_child(&vitals);
        let zone = s.zone.zone().name.clone();
        let mut z = Label::new_alloc();
        z.set_text(&zone);
        z.set_theme_type_variation("DimLabel");
        gear.add_child(&z);
        let mut gh = Label::new_alloc();
        gh.set_text("Equipped");
        gh.set_theme_type_variation("HeaderLabel");
        gear.add_child(&gh);
        match &profile {
            Some(p) if !p.gear.is_empty() => {
                for g in &p.gear {
                    let mut row = HBoxContainer::new_alloc();
                    row.add_theme_constant_override("separation", 3);
                    if let Some(icon) = theme::item_icon(g.def) {
                        let mut t = TextureRect::new_alloc();
                        t.set_texture(&icon);
                        row.add_child(&t);
                    }
                    let mut l = Label::new_alloc();
                    l.set_text(&crate::logic::items::in_words(g.name.clone(), g.rarity));
                    l.set_theme_type_variation("DimLabel");
                    l.add_theme_color_override("font_color", theme::rarity_color(g.rarity));
                    l.set_tooltip_text(&format!(
                        "{} - item level {}",
                        equip_slot_name(g.slot),
                        g.level
                    ));
                    if let Some(p) = crate::logic::named::of(g.def) {
                        let set = p.set.map_or("", |x| x.name());
                        l.set_tooltip_text(&format!("{} ({set})", p.power.describe()));
                    }
                    row.add_child(&l);
                    gear.add_child(&row);
                    // What only that piece does.
                    if let Some(twist) = crate::logic::mini_gear::twist_line(g.def) {
                        let mut t = Label::new_alloc();
                        t.set_text(&format!("  {twist}"));
                        t.set_theme_type_variation("DimLabel");
                        t.add_theme_color_override("font_color", theme::good());
                        gear.add_child(&t);
                    }
                }
            }
            Some(_) => {
                let mut l = Label::new_alloc();
                l.set_text("(nothing)");
                l.set_theme_type_variation("DimLabel");
                gear.add_child(&l);
            }
            None => {
                let mut l = Label::new_alloc();
                l.set_text("(waiting for their profile)");
                l.set_theme_type_variation("DimLabel");
                gear.add_child(&l);
            }
        }
        // Their best skills (protocol v7 profiles).
        if let Some(p) = profile.as_ref().filter(|p| !p.top_skills.is_empty()) {
            let mut sh = Label::new_alloc();
            sh.set_text("Best skills");
            sh.set_theme_type_variation("HeaderLabel");
            gear.add_child(&sh);
            let cat = crate::logic::skills::skills();
            for (num, lvl) in &p.top_skills {
                let Some(def) = cat.skill_by_num(*num) else {
                    continue;
                };
                let mut row = HBoxContainer::new_alloc();
                row.add_theme_constant_override("separation", 3);
                if let Some(icon) = theme::icon_by_key(&def.icon_key()) {
                    let mut t = TextureRect::new_alloc();
                    t.set_texture(&icon);
                    row.add_child(&t);
                }
                let mut l = Label::new_alloc();
                l.set_text(&format!("{} {lvl}", def.name));
                l.set_theme_type_variation("DimLabel");
                row.add_child(&l);
                gear.add_child(&row);
            }
        }
        body.add_child(&gear);
        // The outfit, piece by piece (`game/cosmetics_play.rs`).
        body.add_child(&super::cosmetics_play::outfit_column(&look));
        col.add_child(&body);
        // Both prompts on one row: the panel then ends above the feed (bottom left).
        let mut prompts = HBoxContainer::new_alloc();
        prompts.add_theme_constant_override("separation", 10);
        prompts.add_child(&glyphs::prompt_row(
            "interact",
            "save this look to your wishlist",
            theme::dim(),
        ));
        prompts.add_child(&glyphs::prompt_row("inspect", "close", theme::dim()));
        col.add_child(&prompts);
        panel.add_child(&col);
        root.add_child(&panel);
        s.social.layer.add_child(&root);
        godot_print!(
            "[social] inspect {name} combat={level} gear={} outfit={}",
            profile.as_ref().map_or(0, |p| p.gear.len()),
            crate::logic::outfit::encode(&look)
        );
        s.social.inspect = Some(Inspect {
            root,
            rig,
            target: id,
        });
    }

    // -- per tick -----------------------------------------------------------------------------

    pub(super) fn social_tick(&mut self, s: &mut Session, dt: f32) {
        Self::tick_bubbles(s, dt);
        // Profile: re-sent on change, when someone joins and when we enter a zone.
        s.social.profile_t += dt;
        if s.social.profile_t >= PROFILE_EVERY && s.my_id.is_some() {
            s.social.profile_t = 0.0;
            // Titles for puppets that (re)appeared after their profile arrived.
            for (id, prof) in &s.social.profiles {
                if let Some(r) = s.remotes.get_mut(id) {
                    r.bind_mut().set_title(&prof.title);
                }
            }
            let p = self.my_profile();
            if s.social.sent_profile.as_ref() != Some(&p) {
                s.send(ClientMsg::Event(GameEvent::Profile(p.clone())));
                s.social.sent_profile = Some(p);
            }
        }
        if let Some(i) = &mut s.social.inspect {
            i.rig.bind_mut().advance(dt);
            if !s.remotes.contains_key(&i.target) {
                s.social.close_inspect();
            }
        }
        self.social_test_tick(s, dt);
        let ui_now = self.menu_is_open()
            || s.quests.dialogue_open()
            || s.lodging.captures_input()
            || s.music.captures_input() && s.social.chat.is_none()
            || s.zone.overlay_open()
            || s.coop.captures_input()
            // (An event's results panel only keeps its closing Enter from opening the chat.)
            || s.coop.wev.results_open() && s.social.chat.is_none() && !s.social.wheel_is_open()
            // (Whatever its keys are, they are its own: also in the tick that opens it.)
            || s.social.photo_hold
            || self.prof_busy(s);
        let ui_had_keys = std::mem::replace(&mut s.social.ui_had_keys, ui_now);
        if self.menu_is_open() || self.opts.bot {
            s.social.close_wheel();
            return;
        }
        if s.social.ui_had_keys || ui_had_keys {
            // Enter / T / V belong to the dialogue, overlay or check (or just closed one).
            return;
        }
        let input = Input::singleton();
        if s.social.chat.is_some() {
            self.tick_chat(s);
            return;
        }
        let cooldown = s.social.chat_cooldown;
        if cooldown {
            s.social.chat_cooldown = hands::pressed("chat");
        }
        if s.social.wheel.is_some() {
            if let Some(id) = self.tick_wheel(s) {
                self.send_emote(s, id);
            }
            return;
        }
        if let Some(target) = s.social.inspect.as_ref().map(|i| i.target)
            // (Also when it goes back in menus, as B does: the prompt offers this.)
            && input.is_action_just_pressed("interact")
        {
            self.wishlist_save(s, target);
            return;
        }
        if s.social.inspect.is_some()
            && (input.is_action_just_pressed("inspect")
                || input.is_action_just_pressed("ui_cancel")
                || input.is_action_just_pressed("menu"))
        {
            s.social.close_inspect();
            return;
        }
        if hands::just_pressed("emote") {
            Self::open_wheel(s, true);
        } else if !cooldown && hands::just_pressed("chat") {
            Self::open_chat(s);
        } else if hands::just_pressed("inspect") {
            match Self::nearest_remote(s) {
                Some(id) => self.open_inspect(s, id),
                None => s.rpg.hud.message("Nobody close enough to inspect"),
            }
        }
    }

    fn social_test_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut t) = s.social.test.take() else {
            return;
        };
        if t.t == 0.0 {
            // Throwaway test characters wear a title so nameplates and profiles carry one.
            self.character.econ.title = Some(crate::logic::compendium::DEFAULT_TITLE.to_owned());
        }
        t.t += dt;
        let other = s
            .remotes
            .iter()
            .find(|(_, r)| r.bind().has_state())
            .map(|(id, _)| *id);
        if let Some(other) = other {
            // Step aside so the two characters (and bubbles) don't overlap.
            if !t.moved && s.my_id.is_some_and(|me| me > other) {
                t.moved = true;
                let f = s.player.bind().feet();
                s.player
                    .bind_mut()
                    .teleport(crate::logic::math::V2::new(f.x + 72.0, f.y - 2.0));
            }
            // Alternate emotes and chat lines (the two players out of phase, so one shows an
            // emote while the other shows a chat bubble).
            if t.sent < 6 && t.t >= t.next_send {
                t.sent += 1;
                t.next_send = t.t + 2.8;
                let higher = s.my_id.is_some_and(|me| me > other);
                if (t.sent + u32::from(higher)) % 2 == 0 {
                    let id = EMOTES[(t.sent as usize * 3 + usize::from(higher)) % EMOTES.len()].id;
                    self.send_emote(s, id);
                } else {
                    let me = self.character.name.clone();
                    self.send_chat(s, &format!("hi! {me} here"));
                }
            }
            if !t.inspected && s.social.profiles.contains_key(&other) {
                t.inspected = true;
                self.open_inspect(s, other);
            }
            if !t.shot_taken && t.inspected && t.emotes_seen > 0 && t.chats_seen > 0 {
                // Both kinds on screen: an emote over one head, a chat bubble over the other.
                let kind = |remote: bool| {
                    s.social
                        .bubbles
                        .iter()
                        .find(|b| matches!(b.owner, Owner::Remote(_)) == remote)
                        .map(|b| b.sprite.is_some())
                };
                let remote_bubble =
                    matches!((kind(true), kind(false)), (Some(a), Some(b)) if a != b) || t.t > 30.0;
                if remote_bubble && t.shot_at.is_none() {
                    s.social.close_inspect();
                    t.shot_at = Some(t.t + 0.5);
                }
                if remote_bubble && t.shot_at.is_some_and(|at| t.t >= at) {
                    t.shot_taken = true;
                    if let Some(dir) = &t.shots {
                        self.social_shot(dir, "social_bubbles");
                    }
                    godot_print!(
                        "[social] self-test ok: emotes={} chats={} profiles={}",
                        t.emotes_seen,
                        t.chats_seen,
                        s.social.profiles.len()
                    );
                }
            }
        }
        s.social.test = Some(t);
    }

    fn social_shot(&self, dir: &std::path::Path, name: &str) {
        if DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|tex| tex.get_image())
        else {
            return;
        };
        std::fs::create_dir_all(dir).ok();
        let path = dir.join(format!("{name}.png"));
        img.save_png(path.to_string_lossy().as_ref());
        godot_print!("[social] screenshot {}", path.display());
    }
}

/// Screen position for the emote wheel's centre: on the player's body, clamped so the whole
/// wheel (disc, caption and hint) stays inside the 640x360 view.
fn wheel_center(s: &Session) -> Vector2 {
    use godot::classes::CanvasItem;
    let body = s.player.clone().upcast::<CanvasItem>();
    let feet = body.get_global_transform_with_canvas().origin;
    let at = feet - Vector2::new(0.0, 20.0);
    let r = WHEEL_R + 17.0;
    Vector2::new(
        at.x.clamp(r + 2.0, 640.0 - r - 2.0).max(r),
        at.y.clamp(r + 2.0, 360.0 - (WHEEL_R + 33.0)),
    )
}

fn number_key(i: usize) -> Key {
    // 1..9 then 0.
    let c = if i == 9 { b'0' } else { b'1' + i as u8 };
    Key::from_ord(i32::from(c))
}
