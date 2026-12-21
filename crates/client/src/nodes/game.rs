//! `Game`: root node of the main scene. Owns the screens (menu, character creator, play session),
//! the saved character, and the network session, and drives everything once per physics tick.
//!
//! The play loop is deliberately single-threaded: network events are drained from a channel at
//! the start of each tick, so no Godot object is touched off the main thread.

mod characters;
mod menus;
mod rpg;
mod selftest;

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;

use coop_protocol::{
    Appearance, ClientMsg, EntityId, EquipSlot, GameEvent, PROTOCOL_VERSION, PartRef, PlayerId,
    PlayerInfo, ServerMsg, Slot, normalize_player_name, normalize_world_code,
};
use godot::classes::{
    CanvasLayer, CollisionShape2D, Control, INode, Input, Label, LineEdit, Node2D, Os, Polygon2D,
    ProjectSettings, RectangleShape2D, StaticBody2D,
};
use godot::prelude::*;

use super::appearance_rig::{AppearanceRig, variant_count};
use super::enemy::EnemyNode;
use super::player::PlayerAvatar;
use super::remote_player::RemotePlayer;
use super::{layers, now_secs, rect_arr, rect_points, ui};
use crate::logic::character::Character;
use crate::logic::enemy_ai::HitResult;
use crate::logic::items::{Item, equip_slot_name};
use crate::logic::level::{Level, TEST_LEVEL};
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::movement::{AttackDir, MoveInput};
use crate::logic::options::LaunchOptions;
use crate::logic::paperdoll::{DYES, SKIN_TONES};
use crate::net::{NetClient, NetEvent};

const STATE_RATE: f32 = 1.0 / 20.0;
const ENTITY_RATE: f32 = 1.0 / 15.0;
const DEFAULT_SERVER: &str = "ws://127.0.0.1:7777";

/// One play session (solo or online). Lives only while playing.
struct Session {
    world_root: Gd<Node2D>,
    level: Level,
    player: Gd<PlayerAvatar>,
    enemies: BTreeMap<EntityId, Gd<EnemyNode>>,
    remotes: BTreeMap<PlayerId, Gd<RemotePlayer>>,
    net: Option<NetClient>,
    server_url: Option<String>,
    world_code: String,
    my_id: Option<PlayerId>,
    authority: Option<PlayerId>,
    hud: Gd<Label>,
    toasts: VecDeque<(String, f32)>,
    sent_appearance: Appearance,
    state_timer: f32,
    entity_timer: f32,
    log_timer: f32,
    time: f32,
    rng: Rng,
    rpg: rpg::RpgSession,
}

impl Session {
    /// Offline sessions (or ones that lost the connection) simulate their own world.
    fn is_authority(&self) -> bool {
        match &self.net {
            None => true,
            Some(_) => self.my_id.is_some() && self.my_id == self.authority,
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        godot_print!("[game] {msg}");
        self.toasts.push_back((msg, 4.0));
        while self.toasts.len() > 5 {
            self.toasts.pop_front();
        }
    }

    fn send(&self, msg: ClientMsg) {
        if let Some(n) = &self.net {
            n.send(msg);
        }
    }

    fn remote_name(&self, id: PlayerId) -> String {
        self.remotes
            .get(&id)
            .map_or_else(|| format!("#{}", id.0), |r| r.bind().player_name.clone())
    }
}

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct Game {
    base: Base<Node>,
    opts: LaunchOptions,
    #[init(val = Character::new("Wanderer"))]
    character: Character,
    save_path: PathBuf,
    ui_layer: Option<Gd<CanvasLayer>>,
    ui_root: Option<Gd<Control>>,
    address_edit: Option<Gd<LineEdit>>,
    world_edit: Option<Gd<LineEdit>>,
    name_edit: Option<Gd<LineEdit>>,
    status_label: Option<Gd<Label>>,
    preview: Option<Gd<AppearanceRig>>,
    creator_info: Option<Gd<Label>>,
    session: Option<Session>,
    /// Remembered menu values between screens.
    last_address: String,
    last_world: String,
    /// Profiles, character menu, self-test (see `game/menus.rs`).
    rpg: menus::RpgState,
}

#[godot_api]
impl INode for Game {
    fn ready(&mut self) {
        let args: Vec<String> = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .map(|s| s.to_string())
            .collect();
        self.opts = LaunchOptions::parse(&args);
        let user_dir = ProjectSettings::singleton()
            .globalize_path("user://")
            .to_string();
        self.init_profiles(PathBuf::from(user_dir));
        if self.opts.rpg_selftest {
            if self.opts.connect.is_none() {
                self.create_profile("Selftest");
            }
            self.rpg.selftest = Some(selftest::SelfTest::new(self.opts.shots.clone()));
            self.rpg.peaceful = self.opts.connect.is_none();
        }
        if let Some(name) = &self.opts.name {
            self.character.name = normalize_player_name(name);
        }
        self.last_address = self
            .opts
            .connect
            .clone()
            .unwrap_or_else(|| DEFAULT_SERVER.to_owned());
        self.last_world = self
            .opts
            .world
            .clone()
            .unwrap_or_else(|| coop_protocol::DEFAULT_WORLD.to_owned());

        let layer = CanvasLayer::new_alloc();
        self.base_mut().add_child(&layer);
        self.ui_layer = Some(layer);

        godot_print!(
            "[game] coop-action-rpg extension ready (protocol v{PROTOCOL_VERSION}); save: {}",
            self.save_path.display()
        );
        check_input_map();

        if let Some(url) = self.opts.connect.clone() {
            let world = self.last_world.clone();
            self.start_session(Some(url), world);
        } else if self.opts.solo {
            self.start_session(None, String::new());
        } else if self.opts.customise {
            self.show_creator();
            if self.opts.bot {
                // Headless smoke test of the appearance pipeline: cycle every slot and colour.
                for slot in Slot::DRAW_ORDER {
                    self.cycle_part(slot, 1);
                    self.cycle_dye(slot);
                }
                self.cycle_skin(1);
                let layers = self.preview.as_ref().map_or(0, |p| p.bind().layer_count());
                godot_print!("[game] creator self-test ok: {layers} layers drawn");
            }
        } else {
            self.show_menu();
        }
    }

    fn physics_process(&mut self, delta: f64) {
        self.selftest_tick(delta as f32);
        self.menu_hotkeys();
        let paused = self.sim_paused();
        let Some(mut s) = self.session.take() else {
            return;
        };
        let quit = std::mem::take(&mut self.rpg.quit_requested);
        let keep = !quit && (paused || self.tick_session(&mut s, delta as f32));
        if keep {
            self.session = Some(s);
        } else {
            self.end_session(s);
            self.show_menu();
        }
    }

    fn exit_tree(&mut self) {
        self.save_character();
        super::theme::release();
    }
}

#[godot_api]
impl Game {
    /// Number of remote players currently known (for tests / debug overlays).
    #[func]
    pub fn remote_count(&self) -> i32 {
        self.session.as_ref().map_or(0, |s| s.remotes.len() as i32)
    }
}

fn check_input_map() {
    let map = godot::classes::InputMap::singleton();
    for action in [
        "move_left",
        "move_right",
        "move_up",
        "move_down",
        "jump",
        "attack",
        "dash",
        "menu",
        "inventory",
        "use_potion",
    ] {
        if !map.has_action(action) {
            godot_warn!("input action '{action}' missing from project.godot");
        }
    }
}

fn read_input() -> MoveInput {
    let i = Input::singleton();
    MoveInput {
        x: i.get_axis("move_left", "move_right"),
        up: i.is_action_pressed("move_up"),
        down: i.is_action_pressed("move_down"),
        jump_pressed: i.is_action_just_pressed("jump"),
        jump_held: i.is_action_pressed("jump"),
        dash_pressed: i.is_action_just_pressed("dash"),
        attack_pressed: i.is_action_just_pressed("attack"),
    }
}

/// Scripted input for headless smoke tests: wander, jump, slash, dash.
fn bot_input(t: f32, prev_t: f32) -> MoveInput {
    let every = |period: f32, offset: f32| {
        ((t + offset) / period).floor() != ((prev_t + offset) / period).floor()
    };
    let x = if (t / 2.5) as i32 % 2 == 0 { 1.0 } else { -1.0 };
    MoveInput {
        x,
        up: (t / 5.0) as i32 % 3 == 1,
        down: (t / 7.0) as i32 % 2 == 1,
        jump_pressed: every(1.3, 0.0),
        jump_held: (t % 1.3) < 0.25,
        dash_pressed: every(3.1, 0.5),
        attack_pressed: every(0.45, 0.2),
    }
}

fn attack_dir_vec(dir: AttackDir, facing: i8) -> [i8; 2] {
    match dir {
        AttackDir::Side => [facing, 0],
        AttackDir::Up => [0, -1],
        AttackDir::Down => [0, 1],
    }
}

// ---------------------------------------------------------------------------------------------
// Screens
// ---------------------------------------------------------------------------------------------

impl Game {
    fn set_ui(&mut self, mut root: Gd<Control>) {
        self.clear_ui();
        super::theme::apply(&mut root);
        if let Some(layer) = &mut self.ui_layer {
            layer.add_child(&root);
        }
        self.ui_root = Some(root);
    }

    fn clear_ui(&mut self) {
        if let Some(mut root) = self.ui_root.take() {
            root.queue_free();
        }
        self.address_edit = None;
        self.world_edit = None;
        self.name_edit = None;
        self.status_label = None;
        self.preview = None;
        self.creator_info = None;
    }

    fn show_menu(&mut self) {
        let gd = self.to_gd();
        let (root, mut col) = ui::centered_panel();
        col.add_child(&ui::label("coop-action-rpg", ui::FONT_TITLE));
        col.add_child(&ui::label(
            &format!(
                "Character: {} (Lv {})",
                self.character.name, self.character.level
            ),
            ui::FONT,
        ));
        let address = ui::line_edit(&self.last_address, DEFAULT_SERVER);
        let world = ui::line_edit(&self.last_world, "world code");
        let name = ui::line_edit(&self.character.name, "your name");
        col.add_child(&ui::row("Server", &address));
        col.add_child(&ui::row("World", &world));
        col.add_child(&ui::row("Name", &name));

        let mut buttons = ui::hbox();
        let join = ui::button("Join world");
        let solo = ui::button("Play solo");
        let custom = ui::button("Customise");
        join.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.on_join_pressed());
        solo.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.on_solo_pressed());
        custom
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.on_customise_pressed());
        let chars = ui::button("Characters");
        chars
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.show_profiles());
        buttons.add_child(&join);
        buttons.add_child(&solo);
        buttons.add_child(&custom);
        buttons.add_child(&chars);
        col.add_child(&buttons);

        let status = ui::label(
            "Arrows/WASD move, Space jump, J/X slash (up/down aims), K/C dash, Q tonic, Tab bag, Esc menu",
            ui::FONT_SMALL,
        );
        col.add_child(&status);

        self.set_ui(root);
        self.address_edit = Some(address);
        self.world_edit = Some(world);
        self.name_edit = Some(name);
        self.status_label = Some(status);
    }

    fn read_menu_fields(&mut self) {
        if let Some(e) = &self.address_edit {
            self.last_address = e.get_text().to_string().trim().to_owned();
        }
        if let Some(e) = &self.world_edit {
            self.last_world = e.get_text().to_string();
        }
        if let Some(e) = &self.name_edit {
            self.character.name = normalize_player_name(&e.get_text().to_string());
        }
    }

    fn on_join_pressed(&mut self) {
        self.read_menu_fields();
        self.save_character();
        let url = if self.last_address.is_empty() {
            DEFAULT_SERVER.to_owned()
        } else if self.last_address.contains("://") {
            self.last_address.clone()
        } else {
            format!("ws://{}", self.last_address)
        };
        let world = self.last_world.clone();
        self.start_session(Some(url), world);
    }

    fn on_solo_pressed(&mut self) {
        self.read_menu_fields();
        self.save_character();
        self.start_session(None, String::new());
    }

    fn on_customise_pressed(&mut self) {
        self.read_menu_fields();
        self.show_creator();
    }

    fn show_creator(&mut self) {
        let gd = self.to_gd();
        let (root, mut col) = ui::centered_panel();
        col.add_child(&ui::label("Character", ui::FONT_TITLE));

        let mut top = ui::hbox();
        let mut preview_box = Control::new_alloc();
        preview_box.set_custom_minimum_size(Vector2::new(110.0, 120.0));
        let mut rig = AppearanceRig::new_alloc();
        rig.set_position(Vector2::new(55.0, 112.0));
        rig.set_scale(Vector2::new(2.0, 2.0));
        preview_box.add_child(&rig);
        top.add_child(&preview_box);

        let mut controls = godot::classes::VBoxContainer::new_alloc();
        controls.add_theme_constant_override("separation", 1);
        let mut skin = ui::hbox();
        skin.add_child(&ui::label("skin", ui::FONT_SMALL));
        let prev = ui::button("<");
        let next = ui::button(">");
        prev.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.cycle_skin(-1));
        next.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.cycle_skin(1));
        skin.add_child(&prev);
        skin.add_child(&next);
        controls.add_child(&skin);

        for slot in Slot::DRAW_ORDER {
            let mut row = ui::hbox();
            let mut l = ui::label(slot.as_str(), ui::FONT_SMALL);
            l.set_custom_minimum_size(Vector2::new(50.0, 0.0));
            row.add_child(&l);
            let prev = ui::button("<");
            let next = ui::button(">");
            prev.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.cycle_part(slot, -1));
            next.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.cycle_part(slot, 1));
            row.add_child(&prev);
            row.add_child(&next);
            if !slot.uses_skin_tone() {
                let dye = ui::button("dye");
                dye.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.cycle_dye(slot));
                row.add_child(&dye);
            }
            controls.add_child(&row);
        }
        top.add_child(&controls);

        let info = ui::label("", ui::FONT_SMALL);
        top.add_child(&info);
        col.add_child(&top);

        let mut buttons = ui::hbox();
        let done = ui::button("Save & back");
        done.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.on_creator_done());
        let strip = ui::button("Unequip all");
        strip
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.unequip_all());
        buttons.add_child(&done);
        buttons.add_child(&strip);
        col.add_child(&buttons);

        self.set_ui(root);
        self.preview = Some(rig);
        self.creator_info = Some(info);
        self.refresh_creator();
    }

    fn refresh_creator(&mut self) {
        let look = self.character.effective_appearance();
        if let Some(p) = &mut self.preview {
            p.bind_mut().set_appearance(&look);
        }
        let c = &self.character;
        let p = c.combat();
        let mut text = format!(
            "{}  Lv{}\nHP {}  ATK {}  DEF {}\nCRIT {}%  SPD x{:.2}\n\nEquipped:\n",
            c.name, c.level, p.max_hp, p.attack, p.defence, p.crit_pct, p.speed_mul
        );
        for slot in EquipSlot::ALL {
            if let Some(it) = c.equipment.get(&slot) {
                text.push_str(&format!(
                    " {}: {}\n",
                    equip_slot_name(slot),
                    it.display_name()
                ));
            }
        }
        text.push_str(&format!("\nBag {}/{}", c.bag.used(), c.bag.len()));
        if let Some(l) = &mut self.creator_info {
            l.set_text(&text);
        }
    }

    fn cycle_part(&mut self, slot: Slot, delta: i32) {
        let count = i32::from(variant_count(slot));
        let min = if slot.optional() { 0 } else { 1 };
        let cur = self.character.appearance.get(slot);
        let id = cur.map_or(0, |p| i32::from(p.id));
        let span = count - min + 1;
        let mut next = (id - min + delta).rem_euclid(span) + min;
        // Gear slots only offer parts the character owns (wardrobe rule).
        for _ in 0..span {
            if next == 0 || self.character.owns_look(slot, next as u16) {
                break;
            }
            next = (next - min + delta.signum()).rem_euclid(span) + min;
        }
        let tint = cur.map_or(DYES[8], |p| p.tint);
        let part = (next > 0).then(|| PartRef::new(next as u16, tint));
        self.character.appearance.set(slot, part);
        self.refresh_creator();
    }

    fn cycle_dye(&mut self, slot: Slot) {
        let Some(mut part) = self.character.appearance.get(slot) else {
            return;
        };
        let i = DYES
            .iter()
            .position(|d| *d == part.tint)
            .map_or(0, |i| i + 1);
        part.tint = DYES[i % DYES.len()];
        self.character.appearance.set(slot, Some(part));
        self.refresh_creator();
    }

    fn cycle_skin(&mut self, delta: i32) {
        let n = SKIN_TONES.len() as i32;
        let i = SKIN_TONES
            .iter()
            .position(|s| *s == self.character.appearance.skin)
            .map_or(0, |i| i as i32);
        self.character.appearance.skin = SKIN_TONES[(i + delta).rem_euclid(n) as usize];
        self.refresh_creator();
    }

    fn unequip_all(&mut self) {
        for slot in EquipSlot::ALL {
            let _ = self.character.unequip(slot);
        }
        self.refresh_creator();
    }

    fn on_creator_done(&mut self) {
        self.save_character();
        self.show_menu();
    }

    fn save_character(&self) {
        if self.save_path.as_os_str().is_empty() {
            return;
        }
        if let Err(e) = self.character.save_to(&self.save_path) {
            godot_warn!("failed to save character: {e}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Play session
// ---------------------------------------------------------------------------------------------

impl Game {
    fn start_session(&mut self, url: Option<String>, world: String) {
        self.clear_ui();
        let level = Level::parse(TEST_LEVEL);

        let mut world_root = Node2D::new_alloc();
        world_root.set_name("World");
        self.base_mut().add_child(&world_root);
        build_level(&mut world_root, &level);

        let look = self.character.effective_appearance();
        let mut player = PlayerAvatar::new_alloc();
        player.set_name("LocalPlayer");
        world_root.add_child(&player);
        {
            let mut p = player.bind_mut();
            p.setup(level.spawn, &look, level.pixel_size());
            p.apply_combat(&self.character.combat(), self.character.level);
            p.hp = p.max_hp;
        }

        let mut enemies = BTreeMap::new();
        for (i, home) in level.enemy_spawns.iter().enumerate() {
            let mut e = EnemyNode::new_alloc();
            world_root.add_child(&e);
            let id = EntityId(i as u32);
            e.bind_mut().setup(id, 1, *home);
            enemies.insert(id, e);
        }

        let mut hud = ui::label("", ui::FONT_SMALL);
        hud.set_position(Vector2::new(6.0, 52.0));
        let rpg = match &mut self.ui_layer {
            Some(layer) => {
                layer.add_child(&hud);
                rpg::RpgSession::new(&mut world_root, &level, layer)
            }
            None => {
                let mut layer = CanvasLayer::new_alloc();
                self.base_mut().add_child(&layer);
                layer.add_child(&hud);
                let r = rpg::RpgSession::new(&mut world_root, &level, &mut layer);
                self.ui_layer = Some(layer);
                r
            }
        };

        let world_code = normalize_world_code(&world);
        let net = url.as_ref().map(|u| {
            godot_print!("[net] connecting to {u} world '{world_code}'");
            NetClient::connect(
                u.clone(),
                ClientMsg::Hello {
                    version: PROTOCOL_VERSION,
                    name: self.character.name.clone(),
                    world: world_code.clone(),
                    appearance: look.clone(),
                },
            )
        });

        let seed = (now_secs() * 1000.0) as u32 ^ std::process::id();
        let mut s = Session {
            world_root,
            level,
            player,
            enemies,
            remotes: BTreeMap::new(),
            net,
            server_url: url,
            world_code,
            my_id: None,
            authority: None,
            hud,
            toasts: VecDeque::new(),
            sent_appearance: look,
            state_timer: 0.0,
            entity_timer: 0.0,
            log_timer: 0.0,
            time: 0.0,
            rng: Rng::new(seed),
            rpg,
        };
        let mode = if s.net.is_some() { "online" } else { "solo" };
        s.toast(format!(
            "Session started ({mode}) as {}",
            self.character.name
        ));
        self.session = Some(s);
    }

    fn end_session(&mut self, s: Session) {
        self.close_menu();
        let Session {
            mut world_root,
            mut hud,
            net,
            mut rpg,
            ..
        } = s;
        rpg.free();
        drop(net); // sends Leave
        world_root.queue_free();
        hud.queue_free();
        self.save_character();
        godot_print!("[game] session ended");
    }

    /// Returns false to end the session.
    fn tick_session(&mut self, s: &mut Session, dt: f32) -> bool {
        let prev_t = s.time;
        s.time += dt;
        let now = now_secs();

        // 1. Network events.
        let events = s.net.as_ref().map(NetClient::poll).unwrap_or_default();
        for ev in events {
            self.handle_net(s, ev, now);
        }

        // 2. Input.
        let input = if self.menu_is_open() {
            MoveInput::default()
        } else if self.opts.bot {
            bot_input(s.time, prev_t)
        } else {
            read_input()
        };

        // 3. Local player.
        let boxes: Vec<_> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().alive())
            .map(|(id, e)| (*id, e.bind().hurtbox()))
            .collect();
        let out = s.player.bind_mut().tick(dt, &input, &boxes);
        let facing = s.player.bind().state().facing;
        if let Some(dir) = out.events.attack {
            s.send(ClientMsg::Event(GameEvent::Attack {
                dir: attack_dir_vec(dir, facing),
            }));
        }
        let combat = self.character.combat();
        for (eid, dir) in out.hits {
            let (damage, kmul) = self.roll_hit(s);
            let knock = match dir {
                AttackDir::Side => V2::new(f32::from(facing) * 140.0 * kmul, -80.0),
                AttackDir::Up => V2::new(0.0, -180.0 * kmul.sqrt()),
                AttackDir::Down => V2::new(0.0, 120.0),
            };
            if s.is_authority() {
                self.damage_enemy(s, eid, damage, knock);
            } else {
                if let Some(e) = s.enemies.get_mut(&eid) {
                    e.bind_mut().flash();
                }
                s.send(ClientMsg::Event(GameEvent::HitEntity {
                    entity: eid,
                    damage,
                    knockback: knock.arr(),
                }));
            }
        }
        if out.respawned {
            s.toast("Respawned");
        }
        if s.player.bind().feet().y > s.level.pixel_size().y + 64.0 {
            let spawn = s.level.spawn;
            s.player.bind_mut().teleport(spawn);
        }

        // 4. Contact damage (each client handles its own character).
        if s.player.bind().alive() && !self.rpg.peaceful {
            let hb = s.player.bind().hurtbox();
            let hit = s.enemies.values().find_map(|e| {
                let e = e.bind();
                (e.alive() && e.hurtbox().intersects(&hb)).then(|| (e.contact_damage(), e.feet().x))
            });
            if let Some((dmg, from_x)) = hit {
                let mut p = s.player.bind_mut();
                if p.take_damage(combat.damage_taken(dmg), 0, from_x) && !p.alive() {
                    drop(p);
                    s.toast("You fell!");
                    self.on_player_died(s);
                }
            }
        }

        // 5. Enemies.
        if s.is_authority() {
            let mut targets = vec![s.player.bind().feet()];
            targets.extend(s.remotes.values().filter_map(|r| {
                let r = r.bind();
                r.last_state().filter(|st| st.hp > 0).map(|_| r.feet())
            }));
            for e in s.enemies.values_mut() {
                e.bind_mut().simulate(dt, &targets);
            }
        } else {
            for e in s.enemies.values_mut() {
                e.bind_mut().puppet(now, dt);
            }
        }

        // 6. Remote puppets.
        for r in s.remotes.values_mut() {
            r.bind_mut().update(now, dt);
        }

        // 6b. Loot, chests, checkpoints, potions, HUD.
        let accept = !self.menu_is_open();
        self.rpg_tick(s, dt, accept);

        // 7. Outgoing snapshots.
        if s.net.is_some() && s.my_id.is_some() {
            s.state_timer += dt;
            if s.state_timer >= STATE_RATE {
                s.state_timer = 0.0;
                let st = s.player.bind().state();
                if let Some(n) = &s.net {
                    n.send_state(st);
                }
            }
            if s.is_authority() {
                s.entity_timer += dt;
                if s.entity_timer >= ENTITY_RATE {
                    s.entity_timer = 0.0;
                    let states = s.enemies.values().map(|e| e.bind().state()).collect();
                    if let Some(n) = &s.net {
                        n.send_entities(states);
                    }
                }
            }
        }

        // 8. HUD + periodic log.
        self.update_hud(s, dt);
        s.log_timer += dt;
        if s.log_timer >= 2.0 {
            s.log_timer = 0.0;
            let p = s.player.bind().feet();
            let others: Vec<String> = s
                .remotes
                .values()
                .map(|r| {
                    let r = r.bind();
                    let f = r.feet();
                    format!("{}@({:.0},{:.0})", r.player_name, f.x, f.y)
                })
                .collect();
            godot_print!(
                "[status] t={:.1} me={:?} pos=({:.0},{:.0}) authority={} online={} remotes=[{}]",
                s.time,
                s.my_id.map(|i| i.0),
                p.x,
                p.y,
                s.is_authority(),
                s.net.is_some(),
                others.join(", ")
            );
        }
        true
    }

    fn damage_enemy(&mut self, s: &mut Session, eid: EntityId, damage: i32, knock: V2) {
        let Some(e) = s.enemies.get_mut(&eid) else {
            return;
        };
        let result = e.bind_mut().take_hit(damage, knock);
        if result == HitResult::Killed {
            let (pos, xp, level) = {
                let e = e.bind();
                (e.feet(), e.xp(), e.kind_level())
            };
            let seed = s.rng.next_u32();
            s.send(ClientMsg::Event(GameEvent::EntityDied {
                entity: eid,
                pos: pos.arr(),
                xp,
                seed,
            }));
            self.grant_kill_rewards(s, xp, level, pos);
        }
    }

    /// Everyone in the world gets XP and their own loot roll for each kill.
    /// Everyone in the world gets XP; each player rolls their own loot, popping out at `pos`.
    fn grant_kill_rewards(&mut self, s: &mut Session, xp: u32, enemy_level: u16, pos: V2) {
        if xp > 0 {
            godot_print!("[game] +{xp} XP from a kill");
        }
        let gained = self.character.add_xp(xp);
        if gained > 0 {
            s.toast(format!(
                "Level up! Now Lv{} (+{} stat points)",
                self.character.level,
                gained * crate::logic::stats::POINTS_PER_LEVEL
            ));
            let mut p = s.player.bind_mut();
            p.hp = p.max_hp;
        }
        if pos != V2::ZERO {
            self.on_kill_loot(s, pos, enemy_level);
        }
        self.sync_character(s);
        self.save_character();
    }

    /// Pushes character stats/appearance to the avatar and (if changed) to other players.
    fn sync_character(&self, s: &mut Session) {
        self.apply_character(s);
    }

    fn spawn_remote(&mut self, s: &mut Session, info: PlayerInfo, now: f64) {
        if Some(info.id) == s.my_id || s.remotes.contains_key(&info.id) {
            return;
        }
        let mut r = RemotePlayer::new_alloc();
        r.set_name(&format!("Remote_{}", info.id.0));
        s.world_root.add_child(&r);
        r.bind_mut().setup(&info.name, &info.appearance);
        if let Some(st) = info.state {
            r.bind_mut().push_state(now, st);
        }
        s.remotes.insert(info.id, r);
    }

    fn handle_net(&mut self, s: &mut Session, ev: NetEvent, now: f64) {
        let msg = match ev {
            NetEvent::Message(m) => m,
            NetEvent::Disconnected(reason) => {
                godot_print!("[net] disconnected: {reason}");
                s.net = None;
                s.my_id = None;
                s.authority = None;
                for (_, mut r) in std::mem::take(&mut s.remotes) {
                    r.queue_free();
                }
                for e in s.enemies.values_mut() {
                    e.bind_mut().take_over();
                }
                s.toast(format!("Offline ({reason}); continuing solo"));
                return;
            }
        };
        match msg {
            ServerMsg::Welcome(w) => {
                let names: Vec<String> = w
                    .players
                    .iter()
                    .map(|p| format!("{}#{}", p.name, p.id.0))
                    .collect();
                godot_print!(
                    "[net] welcome: id={} world='{}' authority={} present=[{}] entities={}",
                    w.your_id.0,
                    w.world,
                    w.authority.0,
                    names.join(", "),
                    w.entities.len()
                );
                s.my_id = Some(w.your_id);
                s.authority = Some(w.authority);
                s.world_code = w.world.clone();
                let others = w.players.len();
                for p in w.players {
                    self.spawn_remote(s, p, now);
                }
                for st in &w.entities {
                    if let Some(e) = s.enemies.get_mut(&st.id) {
                        e.bind_mut().apply_state(now, st);
                    }
                }
                s.toast(format!(
                    "Joined world '{}' ({others} other{} here)",
                    w.world,
                    if others == 1 { "" } else { "s" }
                ));
            }
            ServerMsg::Rejected(reason) => {
                s.toast(format!("Server rejected us: {reason:?}"));
            }
            ServerMsg::PlayerJoined(info) => {
                godot_print!("[net] player joined: {}#{}", info.name, info.id.0);
                let name = info.name.clone();
                self.spawn_remote(s, info, now);
                s.toast(format!("{name} dropped in"));
            }
            ServerMsg::PlayerLeft { id } => {
                let name = s.remote_name(id);
                godot_print!("[net] player left: {name}#{}", id.0);
                if let Some(mut r) = s.remotes.remove(&id) {
                    r.queue_free();
                }
                s.toast(format!("{name} left"));
            }
            ServerMsg::PlayerState { id, state } => {
                if let Some(r) = s.remotes.get_mut(&id) {
                    let first = !r.bind().has_state();
                    r.bind_mut().push_state(now, state);
                    if first {
                        godot_print!(
                            "[net] first state from #{}: pos=({:.0},{:.0}) anim={:?}",
                            id.0,
                            state.pos[0],
                            state.pos[1],
                            state.anim
                        );
                    }
                }
            }
            ServerMsg::AppearanceChanged { id, appearance } => {
                godot_print!("[net] appearance changed: {}", s.remote_name(id));
                if let Some(r) = s.remotes.get_mut(&id) {
                    r.bind_mut().set_appearance(&appearance);
                }
            }
            ServerMsg::EntityStates { states, .. } => {
                if !s.is_authority() {
                    for st in &states {
                        if let Some(e) = s.enemies.get_mut(&st.id) {
                            e.bind_mut().apply_state(now, st);
                        }
                    }
                }
            }
            ServerMsg::Event { from, event } => self.handle_event(s, from, event),
            ServerMsg::AuthorityChanged { authority } => {
                s.authority = Some(authority);
                godot_print!("[net] authority -> #{}", authority.0);
                if Some(authority) == s.my_id {
                    for e in s.enemies.values_mut() {
                        e.bind_mut().take_over();
                    }
                    s.toast("You are now hosting the world simulation");
                }
            }
        }
    }

    fn handle_event(&mut self, s: &mut Session, from: PlayerId, event: GameEvent) {
        match event {
            GameEvent::Attack { .. } => {
                // Remote slash VFX hook; the puppet's anim state already shows the swing.
            }
            GameEvent::HitEntity {
                entity,
                damage,
                knockback,
            } => {
                if s.is_authority() {
                    self.damage_enemy(s, entity, damage, V2::from_arr(knockback));
                }
            }
            GameEvent::EntityDied {
                entity, xp, pos, ..
            } => {
                let level = s.enemies.get(&entity).map_or(1, |e| e.bind().kind_level());
                self.grant_kill_rewards(s, xp, level, V2::from_arr(pos));
            }
            GameEvent::LootFound { name, .. } => {
                let who = s.remote_name(from);
                s.toast(format!("{who} found {name}"));
            }
            GameEvent::Chat { text } => {
                let who = s.remote_name(from);
                s.toast(format!("{who}: {text}"));
            }
        }
    }

    fn update_hud(&self, s: &mut Session, dt: f32) {
        for t in &mut s.toasts {
            t.1 -= dt;
        }
        while s.toasts.front().is_some_and(|t| t.1 <= 0.0) {
            s.toasts.pop_front();
        }
        let net = match (&s.net, s.my_id) {
            (None, _) => "Solo (offline)".to_owned(),
            (Some(_), None) => format!(
                "Connecting to {}...",
                s.server_url.as_deref().unwrap_or("?")
            ),
            (Some(_), Some(_)) => format!(
                "World '{}'  players {}{}",
                s.world_code,
                s.remotes.len() + 1,
                if s.is_authority() { "  [sim host]" } else { "" }
            ),
        };
        let weapon = self
            .character
            .equipment
            .get(&EquipSlot::Weapon)
            .map_or_else(|| "fists".to_owned(), Item::display_name);
        let mut text = format!("{}  ({weapon})\n{net}", self.character.name);
        for (msg, _) in &s.toasts {
            text.push('\n');
            text.push_str(msg);
        }
        s.hud.set_text(&text);
    }
}

/// Builds collision + placeholder visuals for a level.
fn build_level(root: &mut Gd<Node2D>, level: &Level) {
    let mut body = StaticBody2D::new_alloc();
    body.set_name("LevelCollision");
    body.set_collision_layer(layers::WORLD);
    body.set_collision_mask(0);
    let solid = Color::from_rgba8(52, 58, 74, 255);
    let solid_top = Color::from_rgba8(92, 110, 96, 255);
    let platform = Color::from_rgba8(140, 112, 80, 255);
    for (rects, one_way) in [(&level.solids, false), (&level.platforms, true)] {
        for r in rects.iter() {
            let mut shape = RectangleShape2D::new_gd();
            let h = if one_way { 4.0 } else { r.size.y };
            shape.set_size(Vector2::new(r.size.x, h));
            let mut col = CollisionShape2D::new_alloc();
            col.set_shape(&shape);
            col.set_position(Vector2::new(r.pos.x + r.size.x / 2.0, r.pos.y + h / 2.0));
            col.set_one_way_collision(one_way);
            body.add_child(&col);

            let mut vis = Polygon2D::new_alloc();
            let draw = if one_way {
                [r.pos.x, r.pos.y, r.size.x, 4.0]
            } else {
                rect_arr(*r)
            };
            vis.set_polygon(&rect_points(draw));
            vis.set_color(if one_way { platform } else { solid });
            root.add_child(&vis);
            if !one_way {
                let mut top = Polygon2D::new_alloc();
                top.set_polygon(&rect_points([r.pos.x, r.pos.y, r.size.x, 2.0]));
                top.set_color(solid_top);
                root.add_child(&top);
            }
        }
    }
    root.add_child(&body);
}
