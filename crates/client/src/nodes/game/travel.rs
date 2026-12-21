//! Zones in a play session: building the current zone (tiles, backdrop, props, enemies), walking
//! through exits (fade, new relay world), checkpoints, the world map, the shrine menu with
//! "travel to ally", party presence, and the scripted route bot / screenshot tour used by tests.
//!
//! Co-op: every zone is its own relay world keyed `<world code>__<zone id>` (see
//! `logic::world::relay_world`). The protocol has no leave/join on one socket (the server ends
//! the connection on `Leave` and ignores a second `Hello`), so changing zone reconnects. The
//! server creates the relay world on first join and picks its enemy authority, so per-zone
//! authority needs nothing extra.
//!
//! Party presence ("who is in which zone") uses one extra connection per player to the relay
//! world `<code>__party`, where clients announce their zone with a `GameEvent::Chat` carrying a
//! control-character prefix (`logic::world::presence_text`). A dedicated protocol message
//! (e.g. `ClientMsg::SetZone(String)` + zone in `PlayerInfo`) would be cleaner; this avoids a
//! protocol change for now.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use coop_protocol::{ClientMsg, EntityId, GameEvent, PROTOCOL_VERSION, PlayerId, ServerMsg};
use godot::classes::control::LayoutPreset;
use godot::classes::{
    CanvasLayer, CharacterBody2D, ColorRect, Control, DirAccess, DisplayServer, FileAccess, Input,
    Label, Node, Node2D, Os, PanelContainer, ProjectSettings, Time, VBoxContainer,
};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::level::Level;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::world::{
    PARTY_ZONE, WorldDef, WorldProgress, ZONE_EXT, parse_presence, presence_text, relay_world,
};
use crate::logic::zone::{ObjKind, Side, ZoneDef};
use crate::net::{NetClient, NetEvent};
use crate::nodes::enemy::EnemyNode;
use crate::nodes::props::{PropCtx, PropEvent, ZoneProps};
use crate::nodes::sheet_sprite::enemy_kind_id;
use crate::nodes::zone_events::ZoneEvents;
use crate::nodes::zone_view::{Backdrop, build_zone_tiles, find_camera, set_camera_limits};
use crate::nodes::{gv, theme, world_map};

const LEVELS_DIR: &str = "res://levels";
const FADE_OUT: f32 = 0.18;
const FADE_IN: f32 = 0.25;

thread_local! {
    static WORLD: RefCell<Option<Rc<WorldDef>>> = const { RefCell::new(None) };
}

/// Fallback so a broken level folder never leaves the game without a room.
const FALLBACK_ZONE: &str = "zone fallback\nname Nowhere\nbiome ruins\nmap 0 0\nstart\ngrid\n\
########################################\n#......................................#\n\
#......................................#\n#..P...................................#\n\
########################################\nend\n";

/// All zones, loaded once from `res://levels/*.zone`.
pub(super) fn world_def() -> Rc<WorldDef> {
    if let Some(w) = WORLD.with(|w| w.borrow().clone()) {
        return w;
    }
    let mut files = Vec::new();
    for f in DirAccess::get_files_at(LEVELS_DIR).as_slice() {
        let name = f.to_string();
        // Exported builds may list remapped names; only plain zone files matter.
        if name.ends_with(&format!(".{ZONE_EXT}")) {
            let text = FileAccess::get_file_as_string(&format!("{LEVELS_DIR}/{name}")).to_string();
            files.push((name, text));
        }
    }
    files.sort();
    let w = match WorldDef::from_sources(files.iter().map(|(n, s)| (n.as_str(), s.as_str()))) {
        Ok(w) => w,
        Err(errs) => {
            for e in &errs {
                godot_error!("[zone] level error: {e}");
            }
            WorldDef::from_sources([("fallback.zone", FALLBACK_ZONE)]).unwrap_or_default()
        }
    };
    godot_print!("[zone] loaded {} zones (start: {})", w.zones.len(), w.start);
    let w = Rc::new(w);
    WORLD.with(|c| *c.borrow_mut() = Some(w.clone()));
    w
}

/// Where to put the player when entering a zone.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Arrival {
    Exit(char),
    Spawn,
    /// The zone's first shrine (travel to ally lands there).
    Shrine,
    Pos(V2),
}

struct Fade {
    t: f32,
    to: String,
    arrival: Arrival,
    swapped: bool,
}

/// Party presence over the `<code>__party` relay world.
struct Party {
    net: NetClient,
    my_id: Option<PlayerId>,
    members: BTreeMap<PlayerId, (String, Option<String>)>,
}

enum Overlay {
    Map(Gd<Control>),
    Sign(Gd<Control>, V2),
    Shrine {
        root: Gd<Control>,
        options: Vec<(String, Option<String>)>,
        sel: usize,
    },
}

#[derive(Default)]
struct RouteBot {
    exits: Vec<char>,
    next: usize,
    stuck_t: f32,
    last_x: f32,
    jump_t: f32,
    t: f32,
}

struct Tour {
    dir: PathBuf,
    /// Also capture 1:1 tiles of every zone (`--world-shots-detail`).
    detail: bool,
    zones: Vec<String>,
    i: usize,
    step: u32,
    wait: f32,
}

/// Zone state of one play session (a field of `Session`).
pub(super) struct ZoneFlow {
    pub world: Rc<WorldDef>,
    /// The world code the player picked (online); relay worlds are derived from it.
    pub code: String,
    pub zone_id: String,
    root: Option<Gd<Node2D>>,
    props: Option<ZoneProps>,
    backdrop: Option<Backdrop>,
    /// Interaction hint for the HUD.
    pub prompt: Option<&'static str>,
    /// Props this player used this session (local, not replicated; see `nodes/props.rs`).
    used: HashSet<String>,
    progress: WorldProgress,
    progress_path: PathBuf,
    pub events: Gd<ZoneEvents>,
    layer: Gd<CanvasLayer>,
    fade_rect: Gd<ColorRect>,
    banner: Gd<Label>,
    banner_t: f32,
    fade: Option<Fade>,
    overlay: Option<Overlay>,
    party: Option<Party>,
    route: Option<RouteBot>,
    tour: Option<Tour>,
    was_alive: bool,
    log_t: f32,
    travel_to_ally: bool,
}

/// Extra launch flags this module reads (kept out of `LaunchOptions` to stay self-contained).
#[derive(Default)]
struct ZoneArgs {
    zone: Option<String>,
    route: Option<Vec<char>>,
    shots: Option<PathBuf>,
    detail: bool,
    travel_to_ally: bool,
}

fn zone_args() -> ZoneArgs {
    let mut a = ZoneArgs::default();
    for arg in Os::singleton().get_cmdline_user_args().as_slice() {
        let arg = arg.to_string();
        if let Some(v) = arg.strip_prefix("--zone=") {
            a.zone = Some(v.to_owned());
        } else if let Some(v) = arg.strip_prefix("--route=") {
            a.route = Some(
                v.split(',')
                    .filter_map(|d| d.trim().chars().next())
                    .collect(),
            );
        } else if arg == "--travel-to-ally" {
            a.travel_to_ally = true;
        } else if arg == "--world-shots-detail" {
            a.detail = true;
        } else if let Some(v) = arg.strip_prefix("--world-shots=") {
            a.shots = Some(PathBuf::from(v));
        }
    }
    a
}

fn progress_path(character_save: &std::path::Path) -> PathBuf {
    let user = ProjectSettings::singleton()
        .globalize_path("user://")
        .to_string();
    let parent = character_save
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = character_save
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "default".into());
    PathBuf::from(user)
        .join("world_progress")
        .join(format!("{parent}_{stem}.json"))
}

impl ZoneFlow {
    /// Loads the world and picks the entry zone (command line, then the save, then the start).
    pub fn new(world_root: &mut Gd<Node2D>, code: &str, character_save: &std::path::Path) -> Self {
        let world = world_def();
        let args = zone_args();
        let path = progress_path(character_save);
        let progress = std::fs::read_to_string(&path)
            .map(|s| WorldProgress::from_json(&s))
            .unwrap_or_default();
        let zone_id = args
            .zone
            .clone()
            .filter(|z| world.zones.contains_key(z))
            .unwrap_or_else(|| progress.entry_zone(&world).to_owned());

        let mut events = ZoneEvents::new_alloc();
        events.set_name("ZoneEvents");
        world_root.add_child(&events);

        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("ZoneUi");
        layer.set_layer(5);
        world_root.add_child(&layer);
        let mut fade_rect = ColorRect::new_alloc();
        fade_rect.set_anchors_preset(LayoutPreset::FULL_RECT);
        fade_rect.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.0));
        fade_rect.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        let mut banner = Label::new_alloc();
        banner.set_anchors_preset(LayoutPreset::CENTER_TOP);
        banner.set_position(Vector2::new(170.0, 40.0));
        banner.set_size(Vector2::new(300.0, 20.0));
        banner.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        banner.add_theme_font_size_override("font_size", 16);
        banner.add_theme_color_override("font_color", theme::COL_ACCENT);
        banner.add_theme_color_override("font_outline_color", Color::from_rgba8(8, 8, 14, 255));
        banner.add_theme_constant_override("outline_size", 4);
        banner.set_visible(false);
        theme::apply(&mut banner);
        layer.add_child(&banner);
        layer.add_child(&fade_rect);

        let tour = args.shots.map(|dir| Tour {
            dir,
            detail: args.detail,
            zones: world.zones.keys().cloned().collect(),
            i: 0,
            step: 0,
            wait: 0.5,
        });
        Self {
            world,
            code: code.to_owned(),
            zone_id,
            root: None,
            props: None,
            backdrop: None,
            prompt: None,
            used: HashSet::new(),
            progress,
            progress_path: path,
            events,
            layer,
            fade_rect,
            banner,
            banner_t: 0.0,
            fade: None,
            overlay: None,
            party: None,
            route: args.route.map(|exits| RouteBot {
                exits,
                ..Default::default()
            }),
            tour,
            was_alive: true,
            log_t: 0.0,
            travel_to_ally: args.travel_to_ally,
        }
    }

    pub fn zone(&self) -> &ZoneDef {
        self.world
            .zone(&self.zone_id)
            .expect("current zone exists in the world")
    }

    /// Collision summary of the entry zone (before it is built).
    pub fn level(&self) -> Level {
        Level::from_zone(self.zone())
    }

    /// Relay world for the current zone.
    pub fn relay_key(&self) -> String {
        relay_world(&self.code, &self.zone_id)
    }

    pub fn overlay_open(&self) -> bool {
        self.overlay.is_some()
    }

    /// The scripted route (if any) has been walked to its end.
    pub fn route_finished(&self) -> bool {
        self.route
            .as_ref()
            .is_none_or(|r| r.next >= r.exits.len() && self.fade.is_none())
    }

    fn save_progress(&self) {
        if let Some(dir) = self.progress_path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&self.progress_path, self.progress.to_json()) {
            godot_warn!("failed to save world progress: {e}");
        }
    }

    fn close_overlay(&mut self) {
        match self.overlay.take() {
            Some(
                Overlay::Map(mut c) | Overlay::Sign(mut c, _) | Overlay::Shrine { root: mut c, .. },
            ) => c.queue_free(),
            None => {}
        }
    }

    fn show_overlay(&mut self, mut c: Gd<Control>) -> Gd<Control> {
        self.layer.add_child(&c);
        self.layer.move_child(&self.fade_rect, -1);
        c.set_z_index(1);
        c
    }

    pub fn free(&mut self) {
        self.close_overlay();
        self.save_progress();
    }
}

fn panel_box(lines: &[(String, bool)], width: f32, at_bottom: bool) -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    theme::apply(&mut root);
    let mut panel = PanelContainer::new_alloc();
    let mut col = VBoxContainer::new_alloc();
    for (text, hl) in lines {
        let mut l = Label::new_alloc();
        l.set_text(text);
        l.add_theme_font_size_override("font_size", theme::FONT);
        l.add_theme_color_override(
            "font_color",
            if *hl {
                theme::COL_ACCENT
            } else {
                theme::COL_TEXT
            },
        );
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        l.set_custom_minimum_size(Vector2::new(width - 16.0, 0.0));
        col.add_child(&l);
    }
    panel.add_child(&col);
    panel.set_custom_minimum_size(Vector2::new(width, 0.0));
    let y = if at_bottom { 270.0 } else { 110.0 };
    panel.set_position(Vector2::new((640.0 - width) / 2.0, y));
    root.add_child(&panel);
    root
}

fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

impl Game {
    /// Called once the session exists: builds the entry zone and joins the party channel.
    pub(super) fn zone_session_started(&mut self, s: &mut Session) {
        let id = s.zone.zone_id.clone();
        let arrival = match &s.zone.progress.checkpoint {
            Some((z, p)) if *z == id => Arrival::Pos(V2::from_arr(*p)),
            _ => Arrival::Spawn,
        };
        self.enter_zone(s, &id, arrival, false);
        if let Some(url) = &s.server_url {
            let world = relay_world(&s.zone.code, PARTY_ZONE);
            s.zone.party = Some(Party {
                net: NetClient::connect(
                    url.clone(),
                    ClientMsg::Hello {
                        version: PROTOCOL_VERSION,
                        name: self.character.name.clone(),
                        world,
                        appearance: self.character.effective_appearance(),
                    },
                ),
                my_id: None,
                members: BTreeMap::new(),
            });
        }
        if s.zone.tour.is_some() {
            // Show everything for the screenshot tour.
            let all: Vec<String> = s.zone.world.zones.keys().cloned().collect();
            s.zone.progress.discovered.extend(all);
        }
    }

    /// Builds zone `id` and moves the player there. `reconnect` switches relay worlds.
    pub(super) fn enter_zone(
        &mut self,
        s: &mut Session,
        id: &str,
        arrival: Arrival,
        reconnect: bool,
    ) {
        let world = s.zone.world.clone();
        let Some(zone) = world.zone(id) else {
            godot_error!("[zone] unknown zone `{id}`");
            return;
        };
        let prev = std::mem::replace(&mut s.zone.zone_id, id.to_owned());
        let from = if s.zone.root.is_some() {
            prev
        } else {
            "(start)".to_owned()
        };
        s.zone.close_overlay();

        // Tear down the previous zone (its enemies are children of the zone root).
        if let Some(mut r) = s.zone.root.take() {
            r.queue_free();
        }
        s.zone.props = None;
        s.zone.backdrop = None;
        s.enemies.clear();
        for (_, mut r) in std::mem::take(&mut s.remotes) {
            r.queue_free();
        }
        s.rpg.clear_pickups();

        let mut root = Node2D::new_alloc();
        root.set_name(&format!("Zone_{id}"));
        s.world_root.add_child(&root);
        s.world_root.move_child(&root, 0);
        build_zone_tiles(zone, &mut root);
        s.zone.backdrop = Some(Backdrop::new(zone.biome, &mut root));
        s.zone.props = Some(ZoneProps::new(zone, &mut root, &s.zone.used));
        for (i, (kind, home)) in zone.enemy_spawns().into_iter().enumerate() {
            let Some(kind_id) = enemy_kind_id(&kind) else {
                godot_warn!("[zone] {id}: enemy kind `{kind}` not implemented yet; skipped");
                continue;
            };
            let mut e = EnemyNode::new_alloc();
            root.add_child(&e);
            let eid = EntityId(i as u32);
            e.bind_mut().setup(eid, kind_id, home);
            s.enemies.insert(eid, e);
        }
        s.zone.root = Some(root);
        s.level = Level::from_zone(zone);

        let feet = match &arrival {
            Arrival::Exit(d) => zone.exit(*d).map_or(zone.spawn, |e| e.arrival),
            Arrival::Spawn => zone.spawn,
            Arrival::Shrine => zone.shrine().map_or(zone.spawn, |o| o.feet()),
            Arrival::Pos(p) => *p,
        };
        let respawn = match &s.zone.progress.checkpoint {
            Some((z, p)) if z == id => V2::from_arr(*p),
            _ => feet,
        };
        {
            let mut p = s.player.bind_mut();
            p.teleport(feet);
            p.spawn = respawn;
        }
        let size = zone.pixel_size();
        if let Some(mut cam) = find_camera(&s.player.clone().upcast::<Node>()) {
            set_camera_limits(&mut cam, size.x, size.y);
            cam.reset_smoothing();
        }

        if reconnect && let Some(url) = s.server_url.clone() {
            let key = relay_world(&s.zone.code, id);
            godot_print!("[net] switching relay world -> '{key}'");
            s.net = Some(NetClient::connect(
                url,
                ClientMsg::Hello {
                    version: PROTOCOL_VERSION,
                    name: self.character.name.clone(),
                    world: key,
                    appearance: self.character.effective_appearance(),
                },
            ));
            s.my_id = None;
            s.authority = None;
            s.state_timer = 0.0;
            s.entity_timer = 0.0;
        }

        s.zone.progress.last_zone = Some(id.to_owned());
        s.zone.progress.discovered.insert(id.to_owned());
        s.zone.save_progress();
        s.zone.announce();
        s.zone.banner.set_text(&zone.name);
        s.zone.banner.set_visible(true);
        s.zone.banner_t = 2.5;
        godot_print!(
            "[zone] entered {id} from {from} (relay world '{}')",
            s.zone.relay_key()
        );
        s.zone
            .events
            .signals()
            .zone_entered()
            .emit(&GString::from(id));
    }

    /// Input override while fading / an overlay is open / a script drives the player.
    pub(super) fn zone_input(&mut self, s: &mut Session, dt: f32) -> Option<MoveInput> {
        if s.zone.fade.is_some() || s.zone.tour.is_some() {
            return Some(MoveInput::default());
        }
        if s.zone.overlay.is_some() {
            self.overlay_keys(s);
            return Some(MoveInput::default());
        }
        if !self.opts.bot && just("world_map") {
            self.open_map(s);
            return Some(MoveInput::default());
        }
        if s.zone.route.is_some() {
            return Some(route_input(s, dt));
        }
        None
    }

    fn open_map(&mut self, s: &mut Session) {
        let mut party = Vec::new();
        for r in s.remotes.values() {
            let r = r.bind();
            party.push(world_map::MapMember {
                name: r.player_name.clone(),
                zone: s.zone.zone_id.clone(),
                pos: Some(r.feet()),
            });
        }
        if let Some(p) = &s.zone.party {
            for (id, (name, zone)) in &p.members {
                if Some(*id) == p.my_id {
                    continue;
                }
                match zone {
                    Some(z) if *z != s.zone.zone_id => party.push(world_map::MapMember {
                        name: name.clone(),
                        zone: z.clone(),
                        pos: None,
                    }),
                    _ => {}
                }
            }
        }
        let feet = s.player.bind().feet();
        let c = world_map::build(
            &s.zone.world,
            &s.zone.progress.discovered,
            &s.zone.zone_id,
            feet,
            &party,
        );
        let c = s.zone.show_overlay(c);
        s.zone.overlay = Some(Overlay::Map(c));
        godot_print!("[zone] world map opened");
    }

    fn overlay_keys(&mut self, s: &mut Session) {
        let back = just("menu") || just("ui_cancel") || just("dash");
        match &mut s.zone.overlay {
            Some(Overlay::Map(_)) => {
                if back || just("world_map") {
                    s.zone.close_overlay();
                }
            }
            Some(Overlay::Sign(_, pos)) => {
                let feet = s.player.bind().feet();
                if back || just("jump") || just("move_up") || (feet.x - pos.x).abs() > 24.0 {
                    s.zone.close_overlay();
                }
            }
            Some(Overlay::Shrine { options, sel, .. }) => {
                let n = options.len();
                let mut moved = false;
                if just("move_down") {
                    *sel = (*sel + 1) % n;
                    moved = true;
                } else if just("move_up") {
                    *sel = (*sel + n - 1) % n;
                    moved = true;
                }
                if back {
                    s.zone.close_overlay();
                } else if just("jump") || just("attack") || just("ui_accept") {
                    let target = options[*sel].1.clone();
                    s.zone.close_overlay();
                    if let Some(zone) = target {
                        godot_print!("[zone] travelling to ally in {zone}");
                        self.start_travel(s, &zone, Arrival::Shrine);
                    }
                } else if moved {
                    let (opts, sel) = (options.clone(), *sel);
                    s.zone.close_overlay();
                    self.show_shrine_menu(s, opts, sel);
                }
            }
            None => {}
        }
    }

    /// Shrine menu: rest is automatic; lists zones where party members currently are.
    fn open_shrine_menu(&mut self, s: &mut Session) {
        let mut options = vec![("Rest (healed, respawn point set)".to_owned(), None)];
        for (label, zone) in ally_targets(s) {
            options.push((label, Some(zone)));
        }
        if options.len() == 1 {
            options.push((
                if s.zone.party.is_some() {
                    "No allies in other zones right now".to_owned()
                } else {
                    "Play online to travel to allies".to_owned()
                },
                None,
            ));
        }
        self.show_shrine_menu(s, options, 0);
    }

    fn show_shrine_menu(
        &mut self,
        s: &mut Session,
        options: Vec<(String, Option<String>)>,
        sel: usize,
    ) {
        let mut lines = vec![("Checkpoint shrine".to_owned(), true)];
        for (i, (t, _)) in options.iter().enumerate() {
            lines.push((
                format!("{} {t}", if i == sel { ">" } else { " " }),
                i == sel,
            ));
        }
        lines.push(("Up/Down choose, Jump confirm, Dash close".to_owned(), false));
        let root = s.zone.show_overlay(panel_box(&lines, 300.0, false));
        s.zone.overlay = Some(Overlay::Shrine { root, options, sel });
    }

    /// Test hook (`--travel-to-ally`): once the route is done and an ally is in another zone,
    /// take the shrine menu's first "travel to" option.
    fn bot_travel_to_ally(&mut self, s: &mut Session) {
        if !s.zone.travel_to_ally || !s.zone.route_finished() || s.zone.overlay.is_some() {
            return;
        }
        if let Some((label, zone)) = ally_targets(s).into_iter().next() {
            s.zone.travel_to_ally = false;
            godot_print!("[zone] bot picks shrine option '{label}'");
            self.start_travel(s, &zone, Arrival::Shrine);
        }
    }

    /// Starts the fade to another zone.
    pub(super) fn start_travel(&mut self, s: &mut Session, zone: &str, arrival: Arrival) {
        if s.zone.fade.is_some() || s.zone.world.zone(zone).is_none() {
            return;
        }
        s.zone.close_overlay();
        s.zone.fade = Some(Fade {
            t: 0.0,
            to: zone.to_owned(),
            arrival,
            swapped: false,
        });
    }

    /// Per-tick zone update, right after the local player moved.
    pub(super) fn tick_zone(&mut self, s: &mut Session, dt: f32) {
        self.tick_party(s);
        self.bot_travel_to_ally(s);
        if s.zone.tour.is_some() {
            self.tick_tour(s, dt);
        }

        // Fade / zone swap.
        if let Some(mut f) = s.zone.fade.take() {
            f.t += dt;
            if !f.swapped && f.t >= FADE_OUT {
                f.swapped = true;
                f.t = 0.0;
                let arrival = f.arrival.clone();
                let to = f.to.clone();
                self.enter_zone(s, &to, arrival, true);
            }
            let a = if f.swapped {
                1.0 - (f.t / FADE_IN).min(1.0)
            } else {
                (f.t / FADE_OUT).min(1.0)
            };
            s.zone
                .fade_rect
                .set_color(Color::from_rgba(0.0, 0.0, 0.0, a));
            if !(f.swapped && f.t >= FADE_IN) {
                s.zone.fade = Some(f);
            }
        }

        // Banner.
        if s.zone.banner_t > 0.0 {
            s.zone.banner_t -= dt;
            let a = s.zone.banner_t.clamp(0.0, 1.0);
            s.zone
                .banner
                .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            if s.zone.banner_t <= 0.0 {
                s.zone.banner.set_visible(false);
            }
        }

        // Camera-following backdrop.
        if let Some(cam) = find_camera(&s.player.clone().upcast::<Node>())
            && let Some(b) = &mut s.zone.backdrop
        {
            b.follow(cam.get_screen_center_position());
        }

        let (feet, alive, hurtbox, attack) = {
            let p = s.player.bind();
            (p.feet(), p.alive(), p.hurtbox(), p.attack_box())
        };

        // Death -> respawn at the checkpoint, which may be in another zone.
        if alive
            && !s.zone.was_alive
            && let Some((z, p)) = s.zone.progress.checkpoint.clone()
            && z != s.zone.zone_id
        {
            self.start_travel(s, &z, Arrival::Pos(V2::from_arr(p)));
        }
        s.zone.was_alive = alive;

        // Exits.
        if s.zone.fade.is_none() && alive && s.zone.tour.is_none() {
            let hit = s
                .zone
                .zone()
                .exit_for_feet(feet)
                .map(|e| (e.target_zone.clone(), e.target_exit));
            if let Some((to, d)) = hit {
                if let Some(r) = &mut s.zone.route {
                    r.next += 1;
                    r.stuck_t = 0.0;
                }
                self.start_travel(s, &to, Arrival::Exit(d));
            }
        }

        // Props.
        let enemies_cleared =
            !s.enemies.is_empty() && s.enemies.values().all(|e| !e.bind().alive());
        let interact = !self.opts.bot
            && s.zone.overlay.is_none()
            && s.zone.fade.is_none()
            && !self.menu_is_open()
            && just("move_up");
        let mut used = std::mem::take(&mut s.zone.used);
        let (events, prompt) = match &mut s.zone.props {
            Some(props) => props.tick(&mut PropCtx {
                dt,
                clock: Time::singleton().get_unix_time_from_system(),
                player_box: hurtbox,
                player_feet: feet,
                player_alive: alive,
                attack,
                interact,
                auto_open: self.opts.bot,
                enemies_cleared,
                used: &mut used,
            }),
            None => (Vec::new(), None),
        };
        s.zone.used = used;
        s.zone.prompt = prompt;
        for ev in events {
            self.on_prop_event(s, ev);
        }

        // Signs close when walking away.
        if let Some(Overlay::Sign(_, pos)) = &s.zone.overlay
            && (feet.x - pos.x).abs() > 24.0
        {
            s.zone.close_overlay();
        }

        s.zone.log_t += dt;
        if s.zone.log_t >= 2.0 {
            s.zone.log_t = 0.0;
            let names: Vec<String> = s
                .remotes
                .values()
                .map(|r| r.bind().player_name.clone())
                .collect();
            godot_print!(
                "[zone] in={} relay='{}' remotes=[{}]",
                s.zone.zone_id,
                s.zone.relay_key(),
                names.join(", ")
            );
        }
    }

    fn on_prop_event(&mut self, s: &mut Session, ev: PropEvent) {
        match ev {
            PropEvent::ShrineActivated { pos, .. } => {
                let zone = s.zone.zone_id.clone();
                s.zone.progress.checkpoint = Some((zone.clone(), pos.arr()));
                s.zone.save_progress();
                {
                    let mut p = s.player.bind_mut();
                    p.spawn = pos;
                    p.hp = p.max_hp;
                }
                s.toast("Checkpoint reached");
                s.zone
                    .events
                    .signals()
                    .checkpoint_activated()
                    .emit(&GString::from(&zone), gv(pos));
            }
            PropEvent::ShrineUsed { pos, .. } => {
                let mut p = s.player.bind_mut();
                p.hp = p.max_hp;
                p.spawn = pos;
                drop(p);
                self.open_shrine_menu(s);
            }
            PropEvent::ChestOpened { id, pos } => {
                godot_print!("[zone] chest opened: {id}");
                self.chest_loot(s, pos);
                s.zone
                    .events
                    .signals()
                    .chest_opened()
                    .emit(&GString::from(&id), gv(pos));
            }
            PropEvent::MerchantTalk { pos } => {
                self.open_station(s, super::station::Screen::Shop);
                s.zone.events.signals().merchant_interact().emit(gv(pos));
            }
            PropEvent::StationUse { station, .. } => {
                self.open_station(s, super::station::Screen::from(station));
            }
            PropEvent::ReadSign(text) => {
                let feet = s.player.bind().feet();
                let lines: Vec<(String, bool)> =
                    text.lines().map(|l| (l.to_owned(), false)).collect();
                let root = s.zone.show_overlay(panel_box(&lines, 320.0, true));
                s.zone.overlay = Some(Overlay::Sign(root, feet));
            }
            PropEvent::GateOpened { id } => godot_print!("[zone] gate opened: {id}"),
            PropEvent::LeverPulled { id } => godot_print!("[zone] lever pulled: {id}"),
            PropEvent::Broken { .. } => {}
            PropEvent::Hazard { damage, from_x } => {
                if self.rpg.peaceful {
                    return;
                }
                let dmg = self.character.combat().damage_taken(damage);
                let mut p = s.player.bind_mut();
                if p.take_damage(dmg, 0, from_x) && !p.alive() {
                    drop(p);
                    s.toast("You fell!");
                    self.on_player_died(s);
                }
            }
        }
    }

    /// Opens the first unopened chest of the zone as if the player used it (self-test helper).
    pub(super) fn open_first_chest(&mut self, s: &mut Session) -> bool {
        let Some(props) = &mut s.zone.props else {
            return false;
        };
        let Some((id, pos)) = props
            .chests()
            .find(|c| !c.2)
            .map(|(id, pos, _)| (id.to_owned(), pos))
        else {
            return false;
        };
        s.player.bind_mut().teleport(pos);
        let mut used = std::mem::take(&mut s.zone.used);
        let opened = props.force_open_chest(&id, &mut used);
        s.zone.used = used;
        if opened {
            self.on_prop_event(s, PropEvent::ChestOpened { id, pos });
        }
        opened
    }

    /// (opened, total) chests in the current zone.
    pub(super) fn chest_count(s: &Session) -> (usize, usize) {
        s.zone.props.as_ref().map_or((0, 0), |p| {
            let all: Vec<_> = p.chests().collect();
            (all.iter().filter(|c| c.2).count(), all.len())
        })
    }

    fn tick_party(&mut self, s: &mut Session) {
        let Some(party) = &mut s.zone.party else {
            return;
        };
        let zone = s.zone.zone_id.clone();
        let mut gone = false;
        for ev in party.net.poll() {
            match ev {
                NetEvent::Disconnected(r) => {
                    godot_print!("[party] disconnected: {r}");
                    gone = true;
                }
                NetEvent::Message(m) => match m {
                    ServerMsg::Welcome(w) => {
                        party.my_id = Some(w.your_id);
                        for p in w.players {
                            party.members.insert(p.id, (p.name, None));
                        }
                        party.net.send(ClientMsg::Event(GameEvent::Chat {
                            text: presence_text(&zone),
                        }));
                        godot_print!("[party] joined ({} others)", party.members.len());
                    }
                    ServerMsg::PlayerJoined(p) => {
                        party.members.insert(p.id, (p.name, None));
                        // Tell the newcomer where we are.
                        party.net.send(ClientMsg::Event(GameEvent::Chat {
                            text: presence_text(&zone),
                        }));
                    }
                    ServerMsg::PlayerLeft { id } => {
                        party.members.remove(&id);
                    }
                    ServerMsg::Event {
                        from,
                        event: GameEvent::Chat { text },
                    } => {
                        if let Some(z) = parse_presence(&text)
                            && let Some(m) = party.members.get_mut(&from)
                        {
                            if m.1.as_deref() != Some(z) {
                                godot_print!("[party] {} is in {z}", m.0);
                            }
                            m.1 = Some(z.to_owned());
                        }
                    }
                    _ => {}
                },
            }
        }
        if gone {
            s.zone.party = None;
        }
    }

    fn tick_tour(&mut self, s: &mut Session, dt: f32) {
        let Some(mut t) = s.zone.tour.take() else {
            return;
        };
        t.wait -= dt;
        if t.wait > 0.0 {
            s.zone.tour = Some(t);
            return;
        }
        let headless = DisplayServer::singleton().get_name() == "headless";
        let shot = |g: &Self, name: &str| {
            if headless {
                return;
            }
            let Some(img) = g
                .base()
                .get_viewport()
                .and_then(|v| v.get_texture())
                .and_then(|tex| tex.get_image())
            else {
                return;
            };
            std::fs::create_dir_all(&t.dir).ok();
            let path = t.dir.join(format!("{name}.png"));
            img.save_png(path.to_string_lossy().as_ref());
            godot_print!("[zone] screenshot {}", path.display());
        };
        let mut cam = find_camera(&s.player.clone().upcast::<Node>());
        if t.i < t.zones.len() {
            let id = t.zones[t.i].clone();
            match t.step {
                0 => {
                    if let Some(c) = &mut cam {
                        c.set_zoom(Vector2::ONE);
                        c.set_position(Vector2::new(0.0, -24.0));
                        c.set_limit_enabled(true);
                    }
                    self.enter_zone(s, &id, Arrival::Spawn, false);
                    s.zone.banner.set_visible(false);
                    t.wait = 0.8;
                }
                1 => {
                    shot(self, &id);
                    // Whole-zone overview: zoom out to fit, centred.
                    let size = s.zone.zone().pixel_size();
                    if let Some(c) = &mut cam {
                        let z = (640.0 / size.x).min(360.0 / size.y);
                        c.set_limit_enabled(false);
                        c.set_zoom(Vector2::new(z, z));
                        c.set_global_position(Vector2::new(size.x / 2.0, size.y / 2.0));
                        c.reset_smoothing();
                    }
                    t.wait = 0.4;
                }
                2 => {
                    shot(self, &format!("{id}_full"));
                    t.wait = 0.05;
                }
                n if t.detail => {
                    // 1:1 tiles covering the whole zone (stitched by tools for review).
                    let size = s.zone.zone().pixel_size();
                    let cols = (size.x / 640.0).ceil() as u32;
                    let rows = (size.y / 360.0).ceil() as u32;
                    let k = n - 3;
                    if k > 0 {
                        let p = k - 1;
                        shot(self, &format!("{id}_tile_{}_{}", p % cols, p / cols));
                    }
                    if k < cols * rows {
                        if let Some(c) = &mut cam {
                            c.set_zoom(Vector2::ONE);
                            c.set_global_position(Vector2::new(
                                (k % cols) as f32 * 640.0 + 320.0,
                                (k / cols) as f32 * 360.0 + 180.0,
                            ));
                            c.reset_smoothing();
                        }
                        t.wait = 0.15;
                    } else {
                        t.i += 1;
                        t.step = 0;
                        t.wait = 0.05;
                        s.zone.tour = Some(t);
                        return;
                    }
                }
                _ => {
                    t.i += 1;
                    t.step = 0;
                    t.wait = 0.05;
                    s.zone.tour = Some(t);
                    return;
                }
            }
            t.step += 1;
            s.zone.tour = Some(t);
        } else if t.step == 0 {
            if let Some(c) = &mut cam {
                c.set_zoom(Vector2::ONE);
                c.set_position(Vector2::new(0.0, -24.0));
                c.set_limit_enabled(true);
            }
            let start = s.zone.world.start.clone();
            self.enter_zone(s, &start, Arrival::Spawn, false);
            s.zone.banner.set_visible(false);
            self.open_map(s);
            t.step = 1;
            t.wait = 0.5;
            s.zone.tour = Some(t);
        } else if t.step == 1 {
            shot(self, "map");
            s.zone.close_overlay();
            // A signpost being read, next to the hub's merchant.
            let sign = s.zone.zone().objects.iter().find_map(|o| match &o.kind {
                ObjKind::Sign(text) if o.ch == 'c' => Some((text.clone(), o.feet())),
                _ => None,
            });
            if let Some((text, pos)) = sign {
                s.player.bind_mut().teleport(pos);
                if let Some(c) = &mut cam {
                    c.reset_smoothing();
                }
                self.on_prop_event(s, PropEvent::ReadSign(text));
            }
            t.step = 2;
            t.wait = 0.5;
            s.zone.tour = Some(t);
        } else if t.step == 2 {
            shot(self, "sign");
            s.zone.close_overlay();
            self.open_shrine_menu(s);
            t.step = 3;
            t.wait = 0.3;
            s.zone.tour = Some(t);
        } else {
            shot(self, "shrine_menu");
            s.zone.close_overlay();
            godot_print!("[zone] screenshot tour done");
            self.base().get_tree().quit();
        }
    }
}

impl ZoneFlow {
    /// Tells the party channel which zone we're in.
    fn announce(&self) {
        if let Some(p) = &self.party {
            p.net.send(ClientMsg::Event(GameEvent::Chat {
                text: presence_text(&self.zone_id),
            }));
        }
    }
}

/// "Travel to <ally> (<zone name>)" entries: party members currently in other zones.
fn ally_targets(s: &Session) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(p) = &s.zone.party else {
        return out;
    };
    let mut seen = HashSet::new();
    for (id, (name, zone)) in &p.members {
        if Some(*id) == p.my_id {
            continue;
        }
        if let Some(z) = zone
            && *z != s.zone.zone_id
            && let Some(def) = s.zone.world.zone(z)
            && seen.insert((name.clone(), z.clone()))
        {
            out.push((format!("Travel to {name} ({})", def.name), z.clone()));
        }
    }
    out
}

/// Route bot: walks to the listed exits in order (`--route=2,1`), jumping over steps and
/// slashing anything in the way. Used by the smoke test to cross zones.
fn route_input(s: &mut Session, dt: f32) -> MoveInput {
    let (feet, on_wall, on_floor) = {
        let body = s.player.clone().upcast::<CharacterBody2D>();
        (
            s.player.bind().feet(),
            body.is_on_wall(),
            body.is_on_floor(),
        )
    };
    let zone = s.zone.world.zone(&s.zone.zone_id).cloned();
    let Some(r) = &mut s.zone.route else {
        return MoveInput::default();
    };
    r.t += dt;
    let attack = (r.t % 0.5) < dt;
    let Some(zone) = zone else {
        return MoveInput::default();
    };
    let Some(exit) = r.exits.get(r.next).and_then(|d| zone.exit(*d)) else {
        return MoveInput {
            attack_pressed: attack,
            ..Default::default()
        };
    };
    let (cx, cy) = exit.cells[exit.cells.len() / 2];
    let mut tx = (cx as f32 + 0.5) * 16.0;
    // Overshoot side exits so the bot walks all the way in.
    match exit.side {
        Side::Left => tx -= 32.0,
        Side::Right => tx += 32.0,
        _ => {}
    }
    let _ = cy;
    let dx = tx - feet.x;
    if (feet.x - r.last_x).abs() < 0.5 {
        r.stuck_t += dt;
    } else {
        r.stuck_t = 0.0;
    }
    r.last_x = feet.x;
    if on_floor && (on_wall || r.stuck_t > 0.2) {
        r.jump_t = 0.4;
        r.stuck_t = 0.0;
    }
    let jump_pressed = r.jump_t >= 0.4 - 1e-4;
    r.jump_t = (r.jump_t - dt).max(0.0);
    MoveInput {
        x: if dx.abs() < 2.0 { 0.0 } else { dx.signum() },
        up: false,
        down: false,
        jump_pressed,
        jump_held: r.jump_t > 0.0,
        dash_pressed: false,
        attack_pressed: attack,
    }
}
