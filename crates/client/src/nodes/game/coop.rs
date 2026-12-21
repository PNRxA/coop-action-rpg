//! Co-op layer of a play session (docs/COOP.md): off-screen markers for party members and
//! pings, the ping wheel, the party window with "travel to player" (a short channel) and
//! "trade", co-op synergies that feed Kinship (Kindred Strike, Shared Hearth, shared feasts),
//! and the glue to trading (`game/coop_trade.rs`) and world events (`game/coop_event.rs`).
//! Rules live in `logic/party.rs`, `logic/trade.rs` and `logic/world_events.rs`.
//!
//! Test hooks: `--travel-to-player=N` (bot: after N s, travel to the first party member in
//! another zone through the party window's channel), `--ping-test` (send every ping kind
//! once someone is in the zone), `--party-shots=DIR` (screenshots of the party HUD, a ping
//! and the party window).

use std::collections::{BTreeMap, HashMap};

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId};
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{CanvasLayer, Control, Input, Label, Os};
use godot::prelude::*;

use super::travel::Arrival;
use super::{Game, Session};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::party::{
    self, PING_COOLDOWN, PING_SECS, PINGS, TRAVEL_CHANNEL, TRAVEL_COOLDOWN, TravelCheck,
};
use crate::nodes::audio;
use crate::nodes::theme;

/// Held this long, the ping input opens the wheel instead of a quick "here" ping.
const PING_HOLD: f32 = 0.25;
/// Statuses we put on an enemy count as ours for this long (Kindred Strike).
const MY_STATUS_SECS: f32 = 6.0;

fn arg_value(prefix: &str) -> Option<String> {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .map(|a| a.to_string())
        .find_map(|a| a.strip_prefix(prefix).map(str::to_owned))
}

fn has_arg(flag: &str) -> bool {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .any(|a| *a == flag)
}

struct PingMark {
    pos: V2,
    kind: u8,
    who: String,
    t: f32,
}

struct Wheel {
    root: Gd<Control>,
    labels: Vec<Gd<Label>>,
    sel: Option<usize>,
}

struct Channel {
    who: PlayerId,
    name: String,
    zone: String,
    t: f32,
    from: V2,
    hp: i32,
}

pub(super) struct PartyWindow {
    root: Gd<Control>,
    /// (member, label, zone id, same zone)
    rows: Vec<(PlayerId, String, String, bool)>,
    sel: usize,
}

#[derive(Default)]
struct CoopTest {
    travel_after: Option<f32>,
    ping_test: bool,
    pings_sent: bool,
    shots: Option<String>,
    shot_t: f32,
    shots_taken: u32,
    trade_shot: bool,
    travel_shot: bool,
}

pub(super) struct CoopSession {
    layer: Gd<CanvasLayer>,
    markers: Gd<Control>,
    marker_pool: Vec<Gd<Label>>,
    /// Colour each pooled marker was last styled with.
    marker_cols: Vec<Option<Color>>,
    pings: Vec<PingMark>,
    ping_down: Option<f32>,
    ping_cd: f32,
    wheel: Option<Wheel>,
    pub(super) window: Option<PartyWindow>,
    channel: Option<Channel>,
    travel_cd: f32,
    /// Harmful statuses we put on enemies recently: entity -> (mask, time).
    my_status: HashMap<EntityId, (u16, f32)>,
    kindred_last: HashMap<EntityId, f32>,
    pub(super) kindred_count: u32,
    /// Allies channelling Hearthmend, until when (session time).
    ally_mend: BTreeMap<PlayerId, (f32, V2)>,
    hearth_heal: f32,
    hearth_xp: f32,
    hearth_on: bool,
    pub(super) trade: super::coop_trade::TradeUi,
    pub(super) wev: super::coop_event::EventSession,
    test: CoopTest,
}

impl CoopSession {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(7);
        layer.set_name("CoopLayer");
        let mut markers = Control::new_alloc();
        markers.set_anchors_preset(LayoutPreset::FULL_RECT);
        markers.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut markers);
        layer.add_child(&markers);
        parent.add_child(&layer);
        let test = CoopTest {
            travel_after: arg_value("--travel-to-player=").and_then(|v| v.parse().ok()),
            ping_test: has_arg("--ping-test"),
            shots: arg_value("--party-shots="),
            ..Default::default()
        };
        let wev = super::coop_event::EventSession::new(&mut layer);
        let trade = super::coop_trade::TradeUi::new(&mut layer);
        Self {
            layer,
            markers,
            marker_pool: Vec::new(),
            marker_cols: Vec::new(),
            pings: Vec::new(),
            ping_down: None,
            ping_cd: 0.0,
            wheel: None,
            window: None,
            channel: None,
            travel_cd: 0.0,
            my_status: HashMap::new(),
            kindred_last: HashMap::new(),
            kindred_count: 0,
            ally_mend: BTreeMap::new(),
            hearth_heal: 0.0,
            hearth_xp: 0.0,
            hearth_on: false,
            trade,
            wev,
            test,
        }
    }

    /// Wheel, party window or trade window open: no gameplay input.
    pub fn captures_input(&self) -> bool {
        self.wheel.is_some() || self.window.is_some() || self.trade.captures_input()
    }

    pub fn free(&mut self) {
        self.layer.queue_free();
    }
}

fn outlined(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_outline_color", Color::from_rgba8(0, 0, 0, 255));
    l.add_theme_constant_override("outline_size", 3);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

/// A device-aware hint line for co-op windows: `[(action, text)]`; the virtual actions
/// `confirm` / `back` / `updown` read Enter / Esc / Up-Down on a keyboard and (A) / (B) /
/// D-pad on a gamepad; any other action shows its current binding (`[G] ping`).
pub(super) fn hint_line(parts: &[(&str, &str)]) -> String {
    use crate::logic::bindings::Device;
    let pad = crate::nodes::prefs::prompt_device() == Device::Gamepad;
    parts
        .iter()
        .map(|(action, text)| {
            let key = match (*action, pad) {
                ("confirm", false) => "[Enter]".to_owned(),
                ("confirm", true) => "(A)".to_owned(),
                ("back", false) => "[Esc]".to_owned(),
                ("back", true) => "(B)".to_owned(),
                ("updown", false) => "[Up/Down]".to_owned(),
                ("updown", true) => "(D-pad)".to_owned(),
                ("leftright", false) => "[Left/Right]".to_owned(),
                ("leftright", true) => "(D-pad L/R)".to_owned(),
                (a, true) => crate::nodes::prefs::prompt_bind(a)
                    .map_or_else(|| format!("[{a}]"), |b| b.label()),
                (a, false) => crate::nodes::prefs::key_label(a),
            };
            format!("{key} {text}")
        })
        .collect::<Vec<_>>()
        .join("  ")
}

fn ping_color(kind: u8) -> Color {
    let k = party::ping_kind(kind);
    Color::from_rgba8(k.rgb[0], k.rgb[1], k.rgb[2], 255)
}

/// Screen position (640x360 canvas) of a world point.
fn to_screen(s: &Session, p: V2) -> Vector2 {
    let xf = s
        .world_root
        .get_viewport()
        .map(|v| v.get_canvas_transform())
        .unwrap_or(Transform2D::IDENTITY);
    xf * Vector2::new(p.x, p.y)
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Per tick
    // -----------------------------------------------------------------------------------------

    /// Input while the co-op layer captures it (ping wheel, party / trade window).
    pub(super) fn coop_input(&mut self, s: &mut Session) -> Option<MoveInput> {
        if self.opts.bot {
            return None;
        }
        if s.coop.trade.captures_input() {
            self.trade_keys(s);
            return Some(MoveInput::default());
        }
        if s.coop.window.is_some() {
            self.party_window_keys(s);
            return Some(MoveInput::default());
        }
        let blocked = self.menu_is_open() || s.social.captures_input() || s.quests.captures_input();
        if !blocked && just("party") && !s.zone.overlay_open() {
            self.party_window_open(s);
            return Some(MoveInput::default());
        }
        None
    }

    /// The ping input (from `combat_input`): tap = "here" ("help" while down), hold = wheel.
    pub(super) fn coop_ping_input(&mut self, s: &mut Session, dt: f32) {
        let i = Input::singleton();
        s.coop.ping_cd = (s.coop.ping_cd - dt).max(0.0);
        let down = i.is_action_pressed("ping");
        if let Some(w) = &mut s.coop.wheel {
            let v = i.get_vector("move_left", "move_right", "move_up", "move_down");
            let mut sel = party::ping_slot(v.x, v.y, 0.5).or(w.sel);
            for (n, key) in [
                godot::global::Key::KEY_1,
                godot::global::Key::KEY_2,
                godot::global::Key::KEY_3,
                godot::global::Key::KEY_4,
            ]
            .into_iter()
            .enumerate()
            {
                if i.is_physical_key_pressed(key) {
                    sel = Some(n);
                }
            }
            if sel != w.sel {
                w.sel = sel;
                for (n, l) in w.labels.iter_mut().enumerate() {
                    let on = Some(n) == sel;
                    l.set_modulate(if on {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.55)
                    });
                }
                audio::play(crate::logic::audio::ev::UI_MOVE);
            }
            if !down {
                let pick = w.sel;
                if let Some(mut w) = s.coop.wheel.take() {
                    w.root.queue_free();
                }
                if let Some(n) = pick {
                    self.coop_send_ping(s, PINGS[n].kind);
                }
            }
            return;
        }
        if i.is_action_just_pressed("ping") {
            s.coop.ping_down = Some(0.0);
        }
        if let Some(t) = &mut s.coop.ping_down {
            *t += dt;
            if !down {
                s.coop.ping_down = None;
                let kind = if s.combat.vitals.is_downed() { 1 } else { 0 };
                self.coop_send_ping(s, kind);
            } else if *t >= PING_HOLD {
                s.coop.ping_down = None;
                Self::open_ping_wheel(s);
            }
        }
    }

    fn open_ping_wheel(s: &mut Session) {
        let feet = s.player.bind().feet();
        let c = to_screen(s, feet - V2::new(0.0, 20.0));
        let c = Vector2::new(c.x.clamp(60.0, 580.0), c.y.clamp(40.0, 320.0));
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut labels = Vec::new();
        let offs = [(0.0, -26.0), (30.0, 0.0), (0.0, 26.0), (-30.0, 0.0)];
        for (n, (p, (dx, dy))) in PINGS.iter().zip(offs).enumerate() {
            let mut l = outlined(&format!("{} {}", n + 1, p.name), ping_color(p.kind));
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_size(Vector2::new(56.0, 10.0));
            l.set_position(c + Vector2::new(dx - 28.0, dy - 5.0));
            l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.55));
            root.add_child(&l);
            labels.push(l);
        }
        let mut hint = outlined("Ping", theme::COL_DIM);
        hint.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        hint.set_size(Vector2::new(40.0, 10.0));
        hint.set_position(c - Vector2::new(20.0, 5.0));
        root.add_child(&hint);
        s.coop.layer.add_child(&root);
        s.coop.wheel = Some(Wheel {
            root,
            labels,
            sel: None,
        });
    }

    /// Sends a ping of `kind` where we look (a little ahead of the character).
    pub(super) fn coop_send_ping(&mut self, s: &mut Session, kind: u8) {
        let feet = s.player.bind().feet();
        let facing = f32::from(s.player.bind().facing());
        self.coop_send_ping_at(s, kind, feet + V2::new(facing * 36.0, -30.0));
    }

    fn coop_send_ping_at(&mut self, s: &mut Session, kind: u8, pos: V2) {
        if s.coop.ping_cd > 0.0 {
            return;
        }
        s.coop.ping_cd = PING_COOLDOWN;
        s.send(ClientMsg::Event(GameEvent::Ping {
            pos: pos.arr(),
            kind,
        }));
        let name = self.character.name.clone();
        Self::coop_show_ping(s, pos, &name, kind);
        godot_print!("[party] ping sent kind={}", party::ping_kind(kind).name);
    }

    /// A ping (ours or someone's): marker in the world, edge marker, sound.
    pub(super) fn coop_show_ping(s: &mut Session, pos: V2, who: &str, kind: u8) {
        s.combat.fx.bind_mut().ping(pos, who, kind);
        let sound = match kind {
            1 => "dialogue_blip_high",
            3 => "coin_picked_up",
            4 => "hazard_vent_warning",
            _ => "dialogue_blip_chirp",
        };
        audio::play(sound);
        s.coop.pings.push(PingMark {
            pos,
            kind,
            who: who.to_owned(),
            t: 0.0,
        });
    }

    pub(super) fn coop_tick(&mut self, s: &mut Session, dt: f32) {
        for p in &mut s.coop.pings {
            p.t += dt;
        }
        s.coop.pings.retain(|p| p.t < PING_SECS);
        s.coop.travel_cd = (s.coop.travel_cd - dt).max(0.0);
        let now = s.time;
        s.coop
            .my_status
            .retain(|_, (_, t)| now - *t < MY_STATUS_SECS);
        s.coop.ally_mend.retain(|_, (until, _)| *until > now);
        self.coop_markers(s);
        self.coop_channel_tick(s, dt);
        self.coop_hearth(s, dt);
        self.coop_test_hooks(s, dt);
        self.wev_tick(s, dt);
        self.trade_tick(s, dt);
    }

    /// Off-screen markers: party members in the zone (downed ones in red), live pings, and the
    /// world event's objective (beacon, quarry, glowing node) with its distance.
    fn coop_markers(&mut self, s: &mut Session) {
        // (text, colour, anchor on the screen edge, direction)
        let mut want: Vec<(String, Color, V2, V2)> = Vec::new();
        let (vmin, vmax) = (V2::new(0.0, 0.0), V2::new(640.0, 360.0));
        let feet = s.player.bind().feet();
        if let Some((pos, what)) = self.wev_objective(s) {
            let sp = to_screen(s, pos - V2::new(0.0, 16.0));
            if let Some((at, dir)) = party::edge_marker(vmin, vmax, V2::new(sp.x, sp.y), 10.0) {
                want.push((
                    format!(
                        "{} {what} {}m",
                        party::arrow(V2::ZERO, dir * 100.0),
                        party::distance_m(feet, pos)
                    ),
                    Color::from_rgba8(245, 196, 90, 255),
                    at,
                    dir,
                ));
            }
        }
        for r in s.remotes.values() {
            let r = r.bind();
            let sp = to_screen(s, r.feet() - V2::new(0.0, 12.0));
            if let Some((at, dir)) = party::edge_marker(vmin, vmax, V2::new(sp.x, sp.y), 10.0) {
                let arrow = party::arrow(V2::ZERO, dir * 100.0);
                let (text, col) = if r.is_downed() {
                    (format!("{arrow} {} DOWN", r.player_name), theme::COL_BAD)
                } else {
                    (format!("{arrow} {}", r.player_name), theme::COL_TEXT)
                };
                want.push((text, col, at, dir));
            }
        }
        for p in &s.coop.pings {
            let sp = to_screen(s, p.pos);
            if let Some((at, dir)) = party::edge_marker(vmin, vmax, V2::new(sp.x, sp.y), 10.0) {
                let arrow = party::arrow(V2::ZERO, dir * 100.0);
                want.push((
                    format!("{arrow} {} ({})", party::ping_kind(p.kind).name, p.who),
                    ping_color(p.kind),
                    at,
                    dir,
                ));
            }
        }
        while s.coop.marker_pool.len() < want.len() {
            let mut l = outlined("", theme::COL_TEXT);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            s.coop.markers.add_child(&l);
            s.coop.marker_pool.push(l);
            s.coop.marker_cols.push(None);
        }
        let mut placed: Vec<Rect2> = Vec::new();
        let cols = &mut s.coop.marker_cols;
        for (i, l) in s.coop.marker_pool.iter_mut().enumerate() {
            let Some((text, col, at, dir)) = want.get(i) else {
                l.set_visible(false);
                continue;
            };
            if l.get_text() != text.as_str() {
                l.set_text(text);
            }
            // A dark plate edged in the marker's colour, so it reads as UI and not as part of
            // the scene (NPCs, signs) it may cover at the screen edge.
            if cols[i] != Some(*col) {
                cols[i] = Some(*col);
                let mut sb = godot::classes::StyleBoxFlat::new_gd();
                sb.set_bg_color(Color::from_rgba(0.05, 0.03, 0.08, 0.82));
                sb.set_border_color(Color::from_rgba(col.r, col.g, col.b, 0.8));
                sb.set_border_width_all(1);
                sb.set_content_margin_all(1.0);
                sb.set_content_margin(godot::builtin::Side::LEFT, 2.0);
                sb.set_content_margin(godot::builtin::Side::RIGHT, 2.0);
                l.add_theme_stylebox_override("normal", &sb);
                l.add_theme_color_override("font_color", *col);
            }
            // The real text width (font metrics), so the whole label stays on screen.
            l.reset_size();
            let size = l.get_minimum_size();
            let w = size.x.max(8.0);
            let h = size.y.max(9.0);
            // Hug the edge it points through.
            let mut x = if dir.x < -0.5 && at.x < 20.0 {
                2.0
            } else if dir.x > 0.5 && at.x > 620.0 {
                638.0 - w
            } else {
                at.x - w / 2.0
            };
            x = x.clamp(2.0, 638.0 - w);
            let mut y = (at.y - h / 2.0).clamp(30.0, 300.0);
            // Never on top of another marker: stack them.
            for _ in 0..8 {
                let r = Rect2::new(Vector2::new(x, y), Vector2::new(w, h));
                if !placed.iter().any(|p| p.intersects(r)) {
                    break;
                }
                y = if y + h + 1.0 > 300.0 {
                    y - h - 1.0
                } else {
                    y + h + 1.0
                };
            }
            x = x.round();
            y = y.round();
            placed.push(Rect2::new(Vector2::new(x, y), Vector2::new(w, h)));
            l.set_position(Vector2::new(x, y));
            l.set_size(Vector2::new(w, h));
            l.set_visible(true);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Party window and travel to player
    // -----------------------------------------------------------------------------------------

    fn travel_check(&self, s: &Session, who: PlayerId) -> TravelCheck {
        let target = s.zone.party.get(&who).map(|m| m.zone.clone());
        TravelCheck {
            online: s.net.is_some() && s.my_id.is_some(),
            target_zone_known: target.as_ref().is_some_and(|z| !z.is_empty()),
            same_zone: target.as_deref() == Some(s.zone.zone_id.as_str())
                || s.remotes.contains_key(&who),
            downed_or_dead: !s.combat.vitals.is_alive(),
            since_combat: s.time - s.combat.last_fight_t,
            cooldown_left: s.coop.travel_cd,
            boss_fight: s.enc.boss_active,
            target_boss_arena: target.is_some_and(|z| z.ends_with("_arena")),
        }
    }

    /// Opens the party window (key `party`, or the pause menu's "Party").
    pub(super) fn party_window_open(&mut self, s: &mut Session) {
        if let Some(mut w) = s.coop.window.take() {
            w.root.queue_free();
        }
        let mut rows = Vec::new();
        for (id, m) in &s.zone.party {
            if Some(*id) == s.my_id {
                continue;
            }
            let same = s.remotes.contains_key(id);
            let zone_name = s
                .zone
                .world
                .zone(&m.zone)
                .map_or_else(|| m.zone.clone(), |z| z.name.clone());
            rows.push((
                *id,
                format!("{} ({zone_name})", m.name),
                m.zone.clone(),
                same,
            ));
        }
        self.party_window_show(s, rows, 0);
        audio::play(crate::logic::audio::ev::INVENTORY_OPEN);
        godot_print!("[party] window opened ({} members)", s.zone.party.len());
    }

    fn party_window_show(
        &mut self,
        s: &mut Session,
        rows: Vec<(PlayerId, String, String, bool)>,
        sel: usize,
    ) {
        if let Some(mut w) = s.coop.window.take() {
            w.root.queue_free();
        }
        let mut lines = vec![("Party".to_owned(), true)];
        if rows.is_empty() {
            lines.push((
                if s.net.is_some() {
                    "Nobody else is in this world yet".to_owned()
                } else {
                    "Play online to see your party".to_owned()
                },
                false,
            ));
        }
        let feet = s.player.bind().feet();
        for (i, (id, label, _, same)) in rows.iter().enumerate() {
            let what = if *same {
                let near = s.remotes.get(id).map(|r| r.bind().feet());
                match near {
                    Some(p) if (p - feet).length() <= crate::logic::trade::RANGE => {
                        "here - Trade".to_owned()
                    }
                    Some(p) => format!(
                        "here {}{}m (walk up to trade)",
                        party::arrow(feet, p),
                        party::distance_m(feet, p)
                    ),
                    None => "here".to_owned(),
                }
            } else {
                match party::can_travel(&self.travel_check(s, *id)) {
                    Ok(()) => "Travel to".to_owned(),
                    Err(why) => format!("can't travel: {why}"),
                }
            };
            lines.push((
                format!("{} {label}: {what}", if i == sel { ">" } else { " " }),
                i == sel,
            ));
        }
        lines.push(("Up/Down choose, Jump confirm, Dash close".to_owned(), false));
        let panel = super::travel::panel_box_at(&lines, 300.0, Vector2::new(170.0, 96.0));
        // The world map behind the list, the selected member's zone highlighted.
        let focus = rows.get(sel).map(|r| r.2.clone());
        let lit: Vec<(String, bool)> = s
            .zone
            .world
            .zones
            .values()
            .filter(|z| z.start || s.zone.progress.waypoints.contains(&z.id))
            .map(|z| (z.id.clone(), false))
            .chain(focus.map(|z| (z, true)))
            .collect();
        let party: Vec<crate::nodes::world_map::MapMember> = s
            .zone
            .party
            .iter()
            .filter(|(id, m)| Some(**id) != s.my_id && !m.zone.is_empty())
            .map(|(_, m)| crate::nodes::world_map::MapMember {
                name: m.name.clone(),
                zone: m.zone.clone(),
                pos: None,
            })
            .collect();
        let mut map = crate::nodes::world_map::build(
            &s.zone.world,
            &s.zone.progress.discovered,
            &s.zone.zone_id,
            feet,
            &party,
            &lit,
        );
        map.add_child(&panel);
        s.coop.layer.add_child(&map);
        s.coop.window = Some(PartyWindow {
            root: map,
            rows,
            sel,
        });
    }

    fn party_window_keys(&mut self, s: &mut Session) {
        let Some(w) = &s.coop.window else { return };
        let (n, sel) = (w.rows.len(), w.sel);
        let back = just("menu") || just("ui_cancel") || just("dash") || just("party");
        if back {
            if let Some(mut w) = s.coop.window.take() {
                w.root.queue_free();
            }
            audio::play(crate::logic::audio::ev::INVENTORY_CLOSE);
            return;
        }
        if n == 0 {
            return;
        }
        let moved = if just("move_down") {
            Some((sel + 1) % n)
        } else if just("move_up") {
            Some((sel + n - 1) % n)
        } else {
            None
        };
        if let Some(to) = moved {
            let rows = w.rows.clone();
            audio::play(crate::logic::audio::ev::UI_MOVE);
            self.party_window_show(s, rows, to);
            return;
        }
        if just("jump") || just("attack") || just("ui_accept") {
            let (who, _, _, same) = w.rows[sel].clone();
            if let Some(mut w) = s.coop.window.take() {
                w.root.queue_free();
            }
            if same {
                self.trade_request(s, who);
            } else {
                self.coop_travel_start(s, who);
            }
        }
    }

    /// Starts the travel channel to party member `who` (in another zone).
    pub(super) fn coop_travel_start(&mut self, s: &mut Session, who: PlayerId) {
        if let Err(why) = party::can_travel(&self.travel_check(s, who)) {
            s.toast(format!("Can't travel: {why}"));
            audio::play(crate::logic::audio::ev::UI_CANCEL);
            return;
        }
        let Some(m) = s.zone.party.get(&who) else {
            return;
        };
        let (name, zone) = (m.name.clone(), m.zone.clone());
        godot_print!("[party] travel channel to {name} in {zone}");
        s.toast(format!(
            "Travelling to {name}... (hold still {TRAVEL_CHANNEL:.0} s)"
        ));
        let p = s.player.bind();
        s.coop.channel = Some(Channel {
            who,
            name,
            zone,
            t: 0.0,
            from: p.feet(),
            hp: p.hp,
        });
    }

    fn coop_channel_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(c) = &mut s.coop.channel else {
            return;
        };
        c.t += dt;
        let (feet, hp) = {
            let p = s.player.bind();
            (p.feet(), p.hp)
        };
        let moved = (feet - c.from).length() > 6.0;
        let hurt = hp < c.hp;
        let gone = !s.zone.party.contains_key(&c.who);
        if moved || hurt || gone || !s.combat.vitals.is_alive() {
            let why = if gone {
                "they left"
            } else if moved {
                "you moved"
            } else {
                "you were hurt"
            };
            godot_print!("[party] travel channel broken: {why}");
            s.toast(format!("Travel interrupted: {why}"));
            s.coop.channel = None;
            s.combat.hud.set_status("", None);
            return;
        }
        s.combat.hud.set_status(
            &format!("Travelling to {}", c.name),
            Some(c.t / TRAVEL_CHANNEL),
        );
        if c.t >= TRAVEL_CHANNEL {
            let Some(c) = s.coop.channel.take() else {
                return;
            };
            s.combat.hud.set_status("", None);
            // Where they are now (they may have moved on during the channel).
            let zone = s
                .zone
                .party
                .get(&c.who)
                .map_or(c.zone.clone(), |m| m.zone.clone());
            godot_print!("[party] travelling to {} in {zone}", c.name);
            audio::play(crate::logic::audio::ev::WAYPOINT_TRAVEL);
            s.coop.travel_cd = TRAVEL_COOLDOWN;
            self.start_travel(s, &zone, Arrival::Ally(c.who));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Synergies (Kinship)
    // -----------------------------------------------------------------------------------------

    /// Every hit of ours goes through here before it is applied / sent: Kindred Strike (an
    /// enemy carrying a status someone else put on it takes more), and remembers the statuses
    /// we apply.
    pub(super) fn coop_our_hit(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        damage: i32,
        status: Option<u8>,
    ) -> i32 {
        let now = s.time;
        let harmful = crate::logic::kit::kit()
            .statuses
            .iter()
            .filter(|st| {
                use crate::logic::kit::data::StatusKind as K;
                matches!(st.kind, K::Burn | K::Chill | K::Poison | K::Stagger)
            })
            .fold(0u16, |m, st| m | (1 << st.num));
        let enemy = s.enemies.get(&eid).map(|e| e.bind().status_mask());
        let mine = s.coop.my_status.get(&eid).map_or(0, |(m, _)| *m);
        let mut out = damage;
        if !s.remotes.is_empty()
            && let Some(mask) = enemy
            && let Some(mul) = party::kindred_strike(mask, mine, harmful)
        {
            out = ((damage as f32) * mul).round() as i32;
            let last = s.coop.kindred_last.get(&eid).copied().unwrap_or(-99.0);
            if now - last >= party::KINDRED_EVERY {
                s.coop.kindred_last.insert(eid, now);
                s.coop.kindred_count += 1;
                godot_print!(
                    "[coop] kindred strike e={} {damage}->{out} (#{})",
                    eid.0,
                    s.coop.kindred_count
                );
                self.skills_flat(
                    s,
                    crate::logic::skills::xp::ids::KINSHIP,
                    party::KINDRED_XP as f32,
                );
                s.quests.push(crate::logic::quests::QuestEvent::Combo);
                if let Some(e) = s.enemies.get(&eid) {
                    let c = e.bind().center();
                    s.combat.fx.bind_mut().sparkle(c);
                }
                audio::play_db("ability_chime", -12.0);
            }
        }
        if let Some(st) = status
            && st < 16
            && harmful & (1 << st) != 0
        {
            let e = s.coop.my_status.entry(eid).or_insert((0, now));
            e.0 |= 1 << st;
            e.1 = now;
        }
        out
    }

    /// Watches events for synergies before they are handled: allies' Hearthmend channels,
    /// feasts someone else cooked.
    pub(super) fn coop_observe(&mut self, s: &mut Session, from: PlayerId, ev: &GameEvent) {
        match ev {
            GameEvent::AbilityCast {
                ability: 0,
                pos,
                windup,
                ..
            } => {
                s.coop
                    .ally_mend
                    .insert(from, (s.time + windup.max(0.3), V2::from_arr(*pos)));
            }
            GameEvent::AbilityCancelled { ability: 0 } => {
                s.coop.ally_mend.remove(&from);
            }
            GameEvent::CampFeast { pos, radius, .. } => {
                let feet = s.player.bind().feet();
                if (feet - V2::from_arr(*pos)).length() <= *radius {
                    godot_print!("[coop] shared feast from #{}", from.0);
                    self.skills_flat(
                        s,
                        crate::logic::skills::xp::ids::KINSHIP,
                        party::FEAST_SHARED_XP as f32,
                    );
                }
            }
            _ => {}
        }
    }

    /// Shared Hearth: standing in an ally's Hearthmend heals us a little and trains Kinship.
    fn coop_hearth(&mut self, s: &mut Session, dt: f32) {
        let feet = s.player.bind().feet();
        let near = s.coop.ally_mend.iter().any(|(id, (_, at))| {
            let p = s.remotes.get(id).map_or(*at, |r| r.bind().feet());
            (p - feet).length() <= party::HEARTH_RANGE
        });
        if !near || !s.combat.vitals.is_alive() {
            s.coop.hearth_on = false;
            return;
        }
        if !s.coop.hearth_on {
            s.coop.hearth_on = true;
            godot_print!("[coop] shared hearth");
            s.toast("Shared Hearth: warmed by a friend's Hearthmend");
        }
        let max = s.player.bind().max_hp;
        s.coop.hearth_heal += party::hearth_heal(max, dt);
        if s.coop.hearth_heal >= 1.0 {
            let n = s.coop.hearth_heal.floor() as i32;
            s.coop.hearth_heal -= n as f32;
            s.player.bind_mut().heal(n);
        }
        s.coop.hearth_xp += party::HEARTH_XP_PER_SEC * dt;
        if s.coop.hearth_xp >= 4.0 {
            let x = s.coop.hearth_xp;
            s.coop.hearth_xp = 0.0;
            self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, x);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Joins, leaves, events
    // -----------------------------------------------------------------------------------------

    /// Someone entered our zone: things they need from us that are only sent on change (our
    /// dialogue bubble, the world event state).
    pub(super) fn coop_on_player_joined(&mut self, s: &mut Session, _id: PlayerId) {
        if s.quests.dialogue_open() {
            s.send(ClientMsg::Event(GameEvent::Talking { active: true }));
        }
        self.wev_on_player_joined(s);
    }

    pub(super) fn coop_on_player_left(&mut self, s: &mut Session, id: PlayerId) {
        s.coop.ally_mend.remove(&id);
        self.trade_on_player_left(s, id);
    }

    /// Co-op events (protocol v13) and pings.
    pub(super) fn coop_handle_event(&mut self, s: &mut Session, from: PlayerId, ev: GameEvent) {
        match ev {
            GameEvent::Ping { pos, kind } => {
                let name = s.remote_name(from);
                godot_print!(
                    "[party] ping from {name} kind={}",
                    party::ping_kind(kind).name
                );
                Self::coop_show_ping(s, V2::from_arr(pos), &name, kind);
            }
            GameEvent::Trade { to, step } => self.trade_on_event(s, from, to, step),
            GameEvent::WorldEventState {
                slot,
                kind,
                progress,
                goal,
                participants,
                done,
            } => self.wev_on_state(s, from, slot, kind, progress, goal, participants, done),
            GameEvent::WorldEventPoints { slot, amount } => {
                self.wev_on_points(s, from, slot, amount)
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // Test hooks
    // -----------------------------------------------------------------------------------------

    fn coop_test_hooks(&mut self, s: &mut Session, dt: f32) {
        if let Some(at) = s.coop.test.travel_after
            && s.time >= at
            && s.coop.channel.is_none()
            && !s.zone.fade_active()
        {
            let target = s
                .zone
                .party
                .iter()
                .find(|(id, m)| {
                    Some(**id) != s.my_id && !m.zone.is_empty() && !s.remotes.contains_key(id)
                })
                .map(|(id, _)| *id);
            if let Some(who) = target {
                s.coop.test.travel_after = None;
                // Through the party window, as a player would.
                self.party_window_open(s);
                if let Some(mut w) = s.coop.window.take() {
                    w.root.queue_free();
                }
                s.combat.last_fight_t = -100.0;
                self.coop_travel_start(s, who);
            }
        }
        // (With screenshots, late enough to be on the "pings" shot.)
        let ping_at = if s.coop.test.shots.is_some() {
            7.5
        } else {
            0.0
        };
        if s.coop.test.ping_test
            && !s.coop.test.pings_sent
            && !s.remotes.is_empty()
            && s.coop.test.shot_t >= ping_at
        {
            s.coop.test.pings_sent = true;
            // Spread out, the last one off screen (an edge marker).
            let feet = s.player.bind().feet();
            let offs = [
                (-90.0, -50.0),
                (-20.0, -70.0),
                (60.0, -40.0),
                (520.0, -30.0),
            ];
            for (p, (dx, dy)) in PINGS.iter().zip(offs) {
                s.coop.ping_cd = 0.0;
                self.coop_send_ping_at(s, p.kind, feet + V2::new(dx, dy));
            }
            s.coop.ping_cd = 0.0;
            Self::open_ping_wheel(s);
        }
        // The test's wheel stays up for the "pings" shot (taken at 9 s), then closes.
        if s.coop.test.ping_test
            && s.coop.test.pings_sent
            && s.coop.test.shot_t > ping_at + 2.5
            && let Some(mut w) = s.coop.wheel.take()
        {
            w.root.queue_free();
        }
        if let Some(dir) = s.coop.test.shots.clone() {
            if !s.coop.test.trade_shot
                && s.coop.trade.window_open()
                && s.coop
                    .trade
                    .trade
                    .as_ref()
                    .is_some_and(|t| !t.theirs.is_empty() && !t.mine.is_empty())
            {
                s.coop.test.trade_shot = true;
                self.combat_screenshot(&dir, "trade");
            }
            if !s.coop.test.travel_shot && s.coop.channel.as_ref().is_some_and(|c| c.t > 1.2) {
                s.coop.test.travel_shot = true;
                self.combat_screenshot(&dir, "travel_channel");
            }
            s.coop.test.shot_t += dt;
            let n = s.coop.test.shots_taken;
            let due = [6.0, 9.0, 12.0];
            if (n as usize) < due.len() && s.coop.test.shot_t >= due[n as usize] {
                s.coop.test.shots_taken += 1;
                match n {
                    0 => self.combat_screenshot(&dir, "party_hud"),
                    1 => {
                        self.combat_screenshot(&dir, "pings");
                        self.party_window_open(s);
                    }
                    _ => {
                        self.combat_screenshot(&dir, "party_window");
                        if let Some(mut w) = s.coop.window.take() {
                            w.root.queue_free();
                        }
                    }
                }
            }
        } else {
            s.coop.test.shot_t += dt;
        }
    }
}
