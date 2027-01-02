//! Zones in a play session: building the current zone (tiles, backdrop, props, enemies), walking
//! through exits (fade, `SetZone`), checkpoints, the world map, the shrine menu with
//! "travel to ally", party presence, and the scripted route bot / screenshot tour used by tests.
//!
//! Co-op (protocol v3): one connection per player. Walking into another zone sends
//! `ClientMsg::SetZone`; the server moves us inside the world (zone-scoped traffic, a simulation of
//! each zone) and answers with `ServerMsg::ZoneWelcome` (who is there, and how the zone stands:
//! foes, props, shots, a trial, an event). Until that welcome arrives, zone-scoped messages
//! still in flight from the old zone are dropped. The world-wide `ServerMsg::Party` roster
//! (everyone's zone) feeds the party list, the world map and the shrine's "travel to ally".
//! Gates and levers are shared per zone (`GameEvent::PropChanged`); chests stay per player.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use coop_protocol::{ClientMsg, EntityId, GameEvent, PartyMember, PlayerId, ZoneWelcome};
use godot::classes::control::LayoutPreset;
use godot::classes::{
    CanvasLayer, CharacterBody2D, ColorRect, Control, DirAccess, DisplayServer, FileAccess, Input,
    Label, Node2D, Os, PanelContainer, ProjectSettings, VBoxContainer,
};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::banners::Place;
use crate::logic::inbound;
use crate::logic::level::Level;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::party::{Join, JoinAlly, JoinCheck};
use crate::logic::way;
use crate::logic::world::{WorldDef, WorldProgress, ZONE_EXT, wire_zone};
use crate::logic::zone::{ObjKind, Side, ZoneDef};
use crate::nodes::banners;
use crate::nodes::enemy::{EnemyNode, SpawnInfo};
use crate::nodes::lighting::{self, Lighting, Mood};
use crate::nodes::props::{PropCtx, PropEvent, ZoneProps};
use crate::nodes::sheet_sprite::enemy_kind_id;
use crate::nodes::zone_events::ZoneEvents;
use crate::nodes::zone_view::{Backdrop, SecretWalls, build_zone_tiles};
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
    /// The zone's waypoint (fast travel); falls back to the shrine, then the spawn.
    Waypoint,
    /// Next to a party member (lands at the waypoint/shrine, then joins them once their
    /// position arrives in the `ZoneWelcome`).
    Ally(PlayerId),
    Pos(V2),
}

/// Exploration moments (one call site each, see [`Game::on_discovery`]): the hook for
/// exploration rewards (e.g. a Wayfinding skill's XP).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Discovery {
    /// A zone entered for the first time by this character.
    Zone,
    /// A secret wall walked through for the first time by this character.
    Secret,
    /// A waypoint lit for the first time by this character.
    Waypoint,
    /// A lever pulled by this player.
    Lever,
}

/// A choice in the shrine / waypoint menu.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum MenuOpt {
    /// Heal, set the respawn point, and wake the world's enemies (`WorldRested`).
    Rest,
    /// Fast travel to a lit waypoint.
    Waypoint(String),
    /// Travel to a party member in another zone.
    Ally(String, PlayerId),
    /// Information only.
    Info,
    /// The Sounding (`game/sounding.rs`): start a run, go deeper, vote at a landing, climb out.
    SoundStart,
    SoundDescend,
    SoundVote(u8),
    SoundLeave,
    /// Lantern Trials (`game/trials.rs`): open a trial (kind, modifiers), ring the bell, leave,
    /// the shop, buy a piece, the last results again.
    TrialOpen(u8, u16),
    TrialBegin,
    TrialLeave,
    TrialShop,
    TrialBuy(String),
    TrialResults,
    /// Old Fathom (`game/giant.rs`): down the Low Line, call it, the bell, up again.
    Giant(super::giant::Pick),
    /// The Dead Mile (`game/haul.rs`): Hob's yard, the way back.
    Haul(super::haul::Pick),
    /// A lamp of one's own (`game/lamps.rs`).
    Lamp(super::lamps::Pick),
    /// The afterlight before a boss's hall (`game/afterlight.rs`).
    Afterlight(super::afterlight::Pick),
    /// Lodgings (`game/lodging.rs`): the door, the ledger and their pickers.
    Lodge(super::lodging::LodgeAct),
}

struct Fade {
    t: f32,
    to: String,
    arrival: Arrival,
    swapped: bool,
    /// "I'm stuck" (`Game::start_return`).
    back: bool,
}

/// Reads the chosen line of a list aloud (these lists have no focus of their own): with the
/// list's title when it opens, on its first line.
fn say_line(title: &str, options: &[(String, MenuOpt)], sel: usize) {
    let Some((line, _)) = options.get(sel) else {
        return;
    };
    let line = &way::aloud(line);
    if sel == 0 {
        crate::nodes::speech::choice(&format!("{title}. {line}"));
    } else {
        crate::nodes::speech::choice(line);
    }
}

enum Overlay {
    Map(Gd<Control>),
    Sign(Gd<Control>, V2),
    Shrine {
        root: Gd<Control>,
        options: Vec<(String, MenuOpt)>,
        sel: usize,
        /// Opened at a waypoint (fast travel list + map) rather than a shrine.
        waypoint: bool,
        /// Another list's title (the Sounding's menus).
        title: Option<String>,
    },
}

/// Vertical speed (px/s) at the surface that throws up a splash, and the change of depth in one
/// tick that counts as one for a remote player.
const SPLASH_SPEED: f32 = 70.0;
const SPLASH_STEP: f32 = 1.2;

/// Water bookkeeping of a zone visit.
#[derive(Default)]
pub(super) struct Wet {
    /// Our feet's depth last tick (px).
    depth: f32,
    pub swimming: bool,
    /// Session time a tide bell last rang near us (hint card).
    pub bell_at: Option<f32>,
    /// Depth of every other player's feet last tick.
    others: BTreeMap<PlayerId, f32>,
    logged_swim: bool,
    logged_turns: u8,
}

/// What the hollows of a zone visit did to our player.
#[derive(Default)]
pub(super) struct Felt {
    /// -1 light, 0 as ever, 1 heavy.
    pub pull: i8,
    /// Seconds until the quiet sound of a change may play again (stepping over an edge and back).
    quiet: f32,
    /// Logged this visit (bits: light, heavy, chime, turned light, turned heavy).
    logged: u8,
}

/// The route bot's plan for a zone with water, hollows or daylight.
struct PlannedRoute {
    zone: String,
    closed: Vec<(i32, i32)>,
    nav: crate::logic::pilot::nav::Nav,
    pilot: crate::logic::pilot::Pilot,
    /// A lever to slash first (its gate bars the way).
    lever: Option<V2>,
    looked: bool,
    held: crate::logic::pilot::Keys,
}

#[derive(Default)]
struct RouteBot {
    /// Zones with water or hollows: planned with the player bot's navigation (`logic/pilot`), because
    /// walking straight at an exit ends in a lock's bed.
    planned: Option<Box<PlannedRoute>>,
    /// `--route-planned`: plan like that in every zone.
    plan_all: bool,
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
    /// The world code the player picked (online).
    pub code: String,
    pub zone_id: String,
    /// The mini-boss the open map names (an index of `Game::mini_marks`).
    map_named: Option<usize>,
    pub(super) root: Option<Gd<Node2D>>,
    pub(super) props: Option<ZoneProps>,
    backdrop: Option<Backdrop>,
    /// "Show where I am".
    marker: Gd<crate::nodes::outline::PlayerMarker>,
    /// Ambient, light pool and ambient particles (see `nodes/lighting.rs`).
    pub lighting: Lighting,
    pub(super) secrets: SecretWalls,
    /// Interaction hint for the HUD.
    pub prompt: Option<&'static str>,
    /// Props this player used this session (local, not replicated; see `nodes/props.rs`).
    used: HashSet<String>,
    /// The seed of the zone's population (`ZoneWelcome::seed`; 0 alone).
    pub(super) seed: u64,
    /// How its props stand, as everybody was told: opened gates, pulled levers, votes on a landing.
    pub(super) told: BTreeMap<String, u8>,
    pub(super) progress: WorldProgress,
    progress_path: PathBuf,
    pub events: Gd<ZoneEvents>,
    layer: Gd<CanvasLayer>,
    fade_rect: Gd<ColorRect>,
    /// Our rest under way (sit, dim, refill).
    pub(super) resting: Option<crate::logic::rest::Moment>,
    /// When a rest last filled the kindle (session time).
    kindled_t: f32,
    pub(super) banner: Gd<Label>,
    fade: Option<Fade>,
    /// "I'm stuck" brought us here, to this place: arriving earns and heals nothing.
    returned_to: Option<V2>,
    /// Zones whose far stronger foes were pointed out this session.
    warned: HashSet<String>,
    overlay: Option<Overlay>,
    /// Everyone in the world and their zone (`ServerMsg::Party`), including us.
    pub party: BTreeMap<PlayerId, PartyMember>,
    /// Sent `SetZone`, waiting for its `ZoneWelcome` (zone-scoped messages are dropped).
    pub awaiting_welcome: bool,
    /// Shared prop ids already announced/applied in this zone (no echo loops).
    shared: HashSet<String>,
    /// Wind already logged in this zone visit (bit 0 gust, bit 1 updraft).
    wind_logged: u8,
    /// Water around our player last tick, and who among the others was wet (splashes).
    pub(super) wet: Wet,
    pub(super) felt: Felt,
    /// Sounds of the daylight already logged in this zone visit.
    lit: HashSet<&'static str>,
    /// Wakelamps that came alight near us in this zone visit (where their flames are).
    woken: HashSet<(i32, i32)>,
    /// The Up of this frame put a sign away: it uses nothing more.
    pub(super) up_spent: bool,
    /// Lanternrest's stripe of morning.
    morning: Option<crate::nodes::morning::Morning>,
    pub(super) weather: super::weather::Watch,
    /// The shared clock of the last tick (tides, hollows, platforms).
    pub(super) clock: f64,
    route: Option<RouteBot>,
    tour: Option<Tour>,
    log_t: f32,
    travel_to_ally: bool,
    hop_after: Option<f32>,
    levers_after: Option<f32>,
    /// Waiting to join a party member after arriving in their zone.
    join_ally: Option<JoinAlly<PlayerId>>,
    /// `--waypoint-tour=a,b`: zones to fast-travel to in order (test hook).
    waypoint_tour: Option<(Vec<String>, f32)>,
    rest_after: Option<f32>,
    enter_after: Option<(f32, String)>,
    /// `--conveyor-test`: (phase, start x) - stand the player on the zone's belts, measure
    /// how far they carry it with no input.
    conveyor_test: Option<(u8, f32)>,
    /// `--exit-tour`: (zone, exit) pairs still to walk through, the one in progress, links ok.
    exit_tour: Option<ExitTour>,
    /// Until sheets nobody needs any more are let go of (s), once in every zone.
    sheets_in: Option<f32>,
}

/// Every exit of every zone, walked through for real (test hook `--exit-tour`).
struct ExitTour {
    todo: Vec<(String, char)>,
    current: Option<(String, char, String, f32)>,
    ok: usize,
    zones: BTreeMap<String, bool>,
}

/// Extra launch flags this module reads (kept out of `LaunchOptions` to stay self-contained).
#[derive(Default)]
struct ZoneArgs {
    zone: Option<String>,
    route: Option<Vec<char>>,
    route_planned: bool,
    shots: Option<PathBuf>,
    detail: bool,
    /// `--world-shots-zones=a,b`: only these zones.
    shot_zones: Option<Vec<String>>,
    travel_to_ally: bool,
    /// Test hook: after this many seconds, walk out through the zone's first exit (once).
    hop_after: Option<f32>,
    /// Test hook: after this many seconds, pull every lever in the zone (once).
    levers_after: Option<f32>,
    /// Test hook: respawn delay of regular enemies (seconds), for fights that need many kills.
    respawn: Option<f32>,
    /// Test hook: light this zone's waypoint, then fast-travel to these zones in order.
    waypoint_tour: Option<Vec<String>>,
    /// Test hook: rest (as at a shrine) after this many seconds.
    rest_after: Option<f32>,
    /// Test hook: walk through every exit of every zone and check where it leads.
    exit_tour: bool,
    /// Test hook: travel to this zone (its spawn) after this many seconds.
    enter_after: Option<(f32, String)>,
    /// Test hook: put the player on the zone's conveyor belts and log how far they carry it.
    conveyor_test: bool,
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
        } else if arg == "--route-planned" {
            a.route_planned = true;
        } else if let Some(v) = arg.strip_prefix("--zone-hop-after=") {
            a.hop_after = v.parse().ok();
        } else if let Some(v) = arg.strip_prefix("--pull-levers-after=") {
            a.levers_after = v.parse().ok();
        } else if let Some(v) = arg.strip_prefix("--respawn=") {
            a.respawn = v.parse().ok();
        } else if let Some(v) = arg.strip_prefix("--rest-after=") {
            a.rest_after = v.parse().ok();
        } else if arg == "--conveyor-test" {
            a.conveyor_test = true;
        } else if arg == "--exit-tour" {
            a.exit_tour = true;
        } else if let Some(v) = arg.strip_prefix("--enter-zone-after=") {
            a.enter_after = v
                .split_once(':')
                .and_then(|(t, z)| Some((t.parse().ok()?, z.to_owned())));
        } else if let Some(v) = arg.strip_prefix("--waypoint-tour=") {
            a.waypoint_tour = Some(
                v.split(',')
                    .filter(|z| !z.is_empty())
                    .map(str::to_owned)
                    .collect(),
            );
        } else if arg == "--travel-to-ally" {
            a.travel_to_ally = true;
        } else if arg == "--world-shots-detail" {
            a.detail = true;
        } else if let Some(v) = arg.strip_prefix("--world-shots-zones=") {
            a.shot_zones = Some(v.split(',').map(str::to_owned).collect());
        } else if let Some(v) = arg.strip_prefix("--world-shots=") {
            a.shots = Some(PathBuf::from(v));
        }
    }
    a
}

pub(super) fn progress_path(character_save: &std::path::Path) -> PathBuf {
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
        let mut world = world_def();
        let args = zone_args();
        crate::logic::rules::set_respawn_hook(args.respawn);
        let path = progress_path(character_save);
        let progress = std::fs::read_to_string(&path)
            .map(|s| WorldProgress::from_json(&s))
            .unwrap_or_default();
        let zone_id = args
            .zone
            .clone()
            // (Test hook: a Sounding room / trial run id starts inside a dive / a trial.)
            .filter(|z| {
                world.zones.contains_key(z)
                    || crate::logic::sounding::is_room(z)
                    || super::trials::build_zone(z).is_some()
                    || crate::logic::lodging::is_lodge(z)
                    || coop_sim::giant::is_landing(z)
                    || coop_sim::haul::HaulId::parse(z).is_some()
            })
            .unwrap_or_else(|| progress.entry_zone(&world).to_owned());
        if let Some(r) = crate::logic::sounding::RoomId::parse(&zone_id)
            && let Some(base) = world.zone(r.base_zone()).cloned()
        {
            let room = crate::logic::sounding::build_room(&base, &r);
            std::rc::Rc::make_mut(&mut world)
                .zones
                .insert(room.id.clone(), room);
        }
        if let Some(room) = super::trials::build_zone(&zone_id) {
            std::rc::Rc::make_mut(&mut world)
                .zones
                .insert(room.id.clone(), room);
        }
        if coop_sim::giant::is_landing(&zone_id)
            && let Some(room) = super::giant::room()
        {
            std::rc::Rc::make_mut(&mut world)
                .zones
                .insert(room.id.clone(), room);
        }
        if let Some(road) = coop_sim::haul::Road::of_zone(&zone_id) {
            std::rc::Rc::make_mut(&mut world)
                .zones
                .insert(zone_id.clone(), road.zone);
        }
        if let Some(room) = super::lodging::build_zone(&zone_id) {
            std::rc::Rc::make_mut(&mut world)
                .zones
                .insert(room.id.clone(), room);
        }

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
        fade_rect.set_visible(false);
        fade_rect.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        let mut banner = Label::new_alloc();
        // Absolute position in the 640x360 base viewport (a CENTER_TOP anchor shifted it right).
        // Below the skill XP toasts (y 30..110), which used to cover the zone name.
        banner.set_position(Vector2::new(170.0, 116.0));
        banner.set_size(Vector2::new(300.0, 20.0));
        banner.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        banner.set_theme_type_variation("BannerLabel");
        banner.add_theme_font_size_override("font_size", 16);
        banner.add_theme_color_override("font_color", theme::COL_ACCENT);
        banner.add_theme_color_override("font_outline_color", theme::COL_INK);
        banner.add_theme_constant_override("outline_size", 4);
        crate::nodes::theme::text_shadow(&mut banner);
        banner.set_visible(false);
        theme::apply(&mut banner);
        layer.add_child(&banner);
        layer.add_child(&fade_rect);

        let tour = args.shots.map(|dir| Tour {
            dir,
            detail: args.detail,
            zones: match &args.shot_zones {
                Some(z) => z.clone(),
                None => world.zones.keys().cloned().collect(),
            },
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
            marker: crate::nodes::outline::PlayerMarker::add_to(world_root),
            lighting: Lighting::new(world_root),
            secrets: SecretWalls::default(),
            prompt: None,
            used: HashSet::new(),
            seed: 0,
            told: BTreeMap::new(),
            progress,
            progress_path: path,
            events,
            layer,
            fade_rect,
            resting: None,
            kindled_t: f32::NEG_INFINITY,
            banner,
            fade: None,
            returned_to: None,
            warned: HashSet::new(),
            overlay: None,
            map_named: None,
            party: BTreeMap::new(),
            awaiting_welcome: false,
            shared: HashSet::new(),
            wind_logged: 0,
            wet: Wet::default(),
            felt: Felt::default(),
            lit: HashSet::new(),
            woken: HashSet::new(),
            up_spent: false,
            morning: None,
            weather: Default::default(),
            clock: 0.0,
            route: args.route.map(|exits| RouteBot {
                exits,
                plan_all: args.route_planned,
                ..Default::default()
            }),
            tour,
            log_t: 0.0,
            travel_to_ally: args.travel_to_ally,
            hop_after: args.hop_after,
            levers_after: args.levers_after,
            join_ally: None,
            waypoint_tour: args.waypoint_tour.map(|z| (z, 2.0)),
            rest_after: args.rest_after,
            enter_after: args.enter_after,
            conveyor_test: args.conveyor_test.then_some((0, 0.0)),
            exit_tour: args.exit_tour.then(|| ExitTour {
                todo: world_def()
                    .zones
                    .values()
                    .flat_map(|z| z.exits.iter().map(|e| (z.id.clone(), e.digit)))
                    .collect(),
                current: None,
                ok: 0,
                zones: BTreeMap::new(),
            }),
            sheets_in: None,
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
    /// `<world>/<zone>` for logs.
    pub fn presence_key(&self) -> String {
        format!("{}/{}", self.code, self.zone_id)
    }

    pub fn tour_active(&self) -> bool {
        self.tour.is_some()
    }

    /// A zone change is fading in or out.
    pub fn fade_active(&self) -> bool {
        self.fade.is_some()
    }

    pub fn overlay_open(&self) -> bool {
        self.overlay.is_some()
    }

    /// The list of a waypoint (rest, travel) is open.
    pub fn waypoint_menu_open(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Shrine { waypoint: true, .. }))
    }

    /// A list with a title of its own is open (the Trial Gate's, the Sounding's).
    pub fn titled_menu_open(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Shrine { title: Some(_), .. }))
    }

    /// The scripted route (if any) has been walked to its end.
    pub fn route_finished(&self) -> bool {
        self.route
            .as_ref()
            .is_none_or(|r| r.next >= r.exits.len() && self.fade.is_none())
    }

    pub(super) fn save_progress(&self) {
        if let Some(dir) = self.progress_path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) =
            crate::logic::savefile::write_atomic(&self.progress_path, &self.progress.to_json())
        {
            godot_warn!("failed to save world progress: {e}");
        }
    }

    pub(super) fn close_overlay(&mut self) {
        match self.overlay.take() {
            Some(
                Overlay::Map(mut c) | Overlay::Sign(mut c, _) | Overlay::Shrine { root: mut c, .. },
            ) => {
                c.queue_free();
                crate::nodes::speech::end_talk();
            }
            None => {}
        }
    }

    /// Puts a built world map on screen.
    pub(super) fn show_map(&mut self, c: Gd<Control>) {
        let c = self.show_overlay(c);
        self.overlay = Some(Overlay::Map(c));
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
        self.lighting.free();
    }
}

fn panel_box(lines: &[(String, bool)], width: f32, at_bottom: bool) -> Gd<Control> {
    let y = if at_bottom { 270.0 } else { 110.0 };
    panel_box_at(lines, width, Vector2::new((640.0 - width) / 2.0, y))
}

pub(super) fn panel_box_at(lines: &[(String, bool)], width: f32, pos: Vector2) -> Gd<Control> {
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
                theme::text()
            },
        );
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        l.set_custom_minimum_size(Vector2::new(width - 16.0, 0.0));
        col.add_child(&l);
    }
    panel.add_child(&col);
    panel.set_custom_minimum_size(Vector2::new(width, 0.0));
    panel.set_position(pos);
    root.add_child(&panel);
    root
}

/// The options of a `n` long waypoint menu that are shown while `sel` is chosen: all of them if
/// they fit the strip under the map, else [`MENU_ROWS`] around it.
fn menu_window(n: usize, sel: usize) -> std::ops::Range<usize> {
    if n <= MENU_ROWS + 1 {
        return 0..n;
    }
    let from = sel.saturating_sub(1).min(n - MENU_ROWS);
    from..from + MENU_ROWS
}

/// (The first option, "Rest", takes two lines.)
const MENU_ROWS: usize = 3;

/// Styles the last line of a `panel_box` as the dim, small key hint of a menu.
fn dim_last_line(root: &Gd<Control>) {
    let last = root
        .get_child(0)
        .and_then(|p| p.get_child(0))
        .and_then(|col| col.get_child(col.get_child_count() - 1))
        .and_then(|l| l.try_cast::<Label>().ok());
    if let Some(mut l) = last {
        l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        l.add_theme_color_override("font_color", theme::dim());
    }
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
            // (`--zone=` always means the zone's spawn.)
            _ if zone_args().zone.is_some() => Arrival::Spawn,
            _ => (s.zone.progress.resume_exit(s.zone.zone())).map_or(Arrival::Spawn, Arrival::Exit),
        };
        // Online, this also sends the first `SetZone` (queued right behind the `Hello`).
        self.enter_zone(s, &id, arrival, true);
        if s.zone.tour.is_some() {
            // Show everything for the screenshot tour.
            let all: Vec<String> = s.zone.world.zones.keys().cloned().collect();
            s.zone.progress.discovered.extend(all);
        }
    }

    /// Builds zone `id` and moves the player there. `announce` tells the server (`SetZone`).
    pub(super) fn enter_zone(
        &mut self,
        s: &mut Session,
        id: &str,
        arrival: Arrival,
        announce: bool,
    ) {
        self.photo_close(s, crate::logic::photo::Why::Zone);
        let load_t0 = std::time::Instant::now();
        // Zone load breakdown for the perf harness (cumulative ms at each step).
        let mut load_marks: Vec<(&str, std::time::Duration)> = Vec::new();
        let _load_span = crate::logic::perf::span(crate::logic::perf::Sys::ZoneLoad);
        self.sounding_ensure(s, id);
        self.trials_ensure(s, id);
        self.giant_ensure(s, id);
        self.haul_ensure(s, id);
        self.lodging_ensure(s, id);
        let world = s.zone.world.clone();
        let Some(zone) = world.zone(id) else {
            godot_error!("[zone] unknown zone `{id}`");
            return;
        };
        // The Sounding: this room's rules (or none) before its foes spawn; a Lantern Trial's
        // after it (its run state, its modifiers).
        self.sounding_entered(s, id);
        self.trials_entered(s, id);
        self.giant_entered(s, id);
        self.haul_entered(s, id);
        self.lodging_entered(s, id);
        let from = if s.zone.root.is_some() {
            s.zone.zone_id.clone()
        } else {
            "(start)".to_owned()
        };
        self.duel_leaves_zone(s);
        // Every way from one area to another comes by here.
        if let Some(text) = self.bring_along(s) {
            s.rpg.hud.push(&text, theme::COL_ACCENT);
            self.save_character_soon();
        }
        s.zone.close_overlay();
        // (Moved within the zone, the places of its last sounds still hold.)
        if from != id {
            crate::nodes::sound_signs::clear();
        }
        self.zone_leaves(s);
        id.clone_into(&mut s.zone.zone_id);

        // Tear down the previous zone (its enemies are children of the zone root).
        // Out of the tree at once: freed at the end of the tick only, its rock still pushed the
        // new zone's foes about in their first one (the Falselight, met by way of the Bell
        // Deeps, fought its whole fight 48 px inside the floor).
        if let Some(mut r) = s.zone.root.take() {
            s.world_root.remove_child(&r);
            r.queue_free();
        }
        s.zone.props = None;
        s.zone.backdrop = None;
        s.enemies.clear();
        self.challenges_settle_arrival(s);
        for (_, mut r) in std::mem::take(&mut s.remotes) {
            r.queue_free();
        }
        s.zone.shared.clear();
        s.zone.told.clear();
        s.zone.wind_logged = 0;
        s.zone.wet = Wet::default();
        s.zone.felt = Felt::default();
        s.zone.lit.clear();
        s.zone.woken.clear();
        s.zone.morning = None;
        // Hits, kill numbers, scaling, revive state belong to the zone we left.
        self.combat_zone_reset(s);

        let mut root = Node2D::new_alloc();
        root.set_name(&format!("Zone_{id}"));
        s.world_root.add_child(&root);
        s.world_root.move_child(&root, 0);
        s.zone.secrets = build_zone_tiles(zone, &mut root);
        if zone.start {
            s.zone.morning = Some(crate::nodes::morning::Morning::new(zone, &mut root));
        }
        load_marks.push(("tiles", load_t0.elapsed()));
        // Secrets this character found before start translucent (and give no XP again).
        let prefix = format!("{}#", zone.id);
        for key in &s.zone.progress.secrets {
            if let Some(i) = key.strip_prefix(&prefix).and_then(|g| g.parse().ok()) {
                s.zone.secrets.mark_found(i);
            }
        }
        let mut backdrop = Backdrop::new(zone.biome, &zone.id, &mut root);
        if s.lodging.here.is_some() {
            backdrop.drop_near();
        }
        s.zone.backdrop = Some(backdrop);
        load_marks.push(("backdrop", load_t0.elapsed()));
        crate::nodes::audio::biome(if zone.start { "hub" } else { zone.biome.id() });
        // Waypoints this character lit before start lit.
        let mut used = s.zone.used.clone();
        if (s.zone.progress.waypoints.contains(id) || zone.start)
            && let Some(w) = zone.waypoint()
        {
            used.insert(w.id.clone());
        }
        // The way on past a boss this character has already beaten stays open.
        let beaten = zone.enemy_spawns().iter().any(|(k, _)| {
            crate::nodes::sheet_sprite::enemy_kind_id(k).is_some_and(|k| {
                let d = crate::logic::enemy_ai::enemy_def(k);
                d.is_boss() && self.character.bosses_defeated.contains(&d.key)
            })
        });
        if beaten {
            for o in &zone.objects {
                if o.kind == ObjKind::Gate(crate::logic::zone::GateTrigger::Clear) {
                    used.insert(o.id.clone());
                }
            }
        }
        s.zone.props = Some(ZoneProps::new(zone, &mut root, &used));
        load_marks.push(("props", load_t0.elapsed()));
        let prop_lights = s
            .zone
            .props
            .as_ref()
            .map(ZoneProps::lights)
            .unwrap_or_default();
        s.zone.lighting.set_zone(zone, &prop_lights, &mut root);
        s.zone.lighting.set_walls(s.zone.secrets.cells());
        load_marks.push(("lighting", load_t0.elapsed()));
        let belts = s.zone.props.as_ref().and_then(ZoneProps::conveyor_centre);
        crate::nodes::audio::set_loop("conveyor", "hazard_conveyor", belts, false);
        let level = crate::logic::dusk::foe_level(id);
        for (i, (spawn, home)) in zone.enemy_spawners().into_iter().enumerate() {
            // Test hook `--enemies=<kind>`: every (non-minion) spawner spawns that kind.
            let kind = match &self.opts.enemies {
                Some(k) if !spawn.summon => k.clone(),
                _ => spawn.kind.clone(),
            };
            let Some(kind_id) = enemy_kind_id(&kind) else {
                godot_warn!("[zone] {id}: unknown enemy kind `{kind}`; skipped");
                continue;
            };
            let eid = EntityId(i as u32);
            let e = spawner_enemy(zone, &mut root, level, eid, kind_id, &spawn, home);
            s.enemies.insert(eid, e);
        }
        self.mini_place(s, zone, &mut root);
        // World events: the zone's dormant event creatures (`game/coop_event.rs`).
        self.wev_build_pool(s, &mut root);
        // Lantern Trials: the lantern, the altar, plates, tethers (`game/trials.rs`).
        self.trials_build_visuals(s, &mut root);
        // Old Fathom: its parts, its picture, what of it one can stand on (`game/giant.rs`).
        self.giant_build(s, &mut root);
        // The Dead Mile: the cart, what stands along the road, the dark (`game/haul.rs`).
        self.haul_build(s, &mut root);
        // Lamps of one's own, and the dead posts (`game/lamps.rs`).
        self.lamps_build(s, &mut root);
        // What a boss's hall remembers (`game/afterlight.rs`).
        self.afterlight_build(s, &mut root);
        // Lodgings: the room's furnishings, styles and trophy board (`game/lodging.rs`).
        self.lodging_build_visuals(s, &mut root);
        load_marks.push(("enemies", load_t0.elapsed()));
        // NPCs (who is there depends on this character's story).
        self.quests_zone_built(s, &mut root);
        load_marks.push(("npcs", load_t0.elapsed()));
        s.zone.root = Some(root);
        // (What the old zone showed is freed at the end of this tick; the screen is still dark after it.)
        s.zone.sheets_in = Some(0.05);
        s.level = Level::from_zone(zone);
        self.companions_zone_entered(s);
        // This player's copies of the zone's resource nodes, and its stations.
        self.prof_enter_zone(s);
        self.charts_enter_zone(s);
        load_marks.push(("prof", load_t0.elapsed()));
        // Entity ids restart per zone: forget recent kills, and who hit whom.
        s.combat.rewarded.clear();
        self.forget_hits(s, None);
        let shrine_or_spawn = zone.shrine().map_or(zone.spawn, |o| o.feet());
        let feet = match &arrival {
            Arrival::Exit(d) => zone.exit(*d).map_or(zone.spawn, |e| e.arrival),
            Arrival::Spawn => zone.spawn,
            Arrival::Waypoint | Arrival::Ally(_) => zone
                .waypoint()
                .map_or(shrine_or_spawn, |o| o.feet() + V2::new(18.0, 0.0)),
            Arrival::Pos(p) => *p,
        };
        s.zone.join_ally = match &arrival {
            Arrival::Ally(who) => Some(JoinAlly::new(*who, feet, s.player.bind().hp)),
            _ => None,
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
        let mut size = zone.pixel_size();
        if let Some(g) = &s.giant.ground {
            // (What counts there is over the floor, and high.)
            size.y = size.y.min(g.floor + 112.0);
        }
        {
            let mut cam = s.combat.camera.bind_mut();
            cam.set_zone_limits(size.x, size.y);
            cam.snap(feet);
        }

        self.music_new_zone(s);
        if announce && s.net.is_some() {
            godot_print!("[net] SetZone -> '{id}'");
            let visitor = self.visits_anew(s);
            s.send(ClientMsg::SetZone {
                zone: wire_zone(id),
                visitor,
            });
            s.zone.awaiting_welcome = true;
            s.zone.seed = 0;
            s.state_timer = 0.0;
            // Test hook `--slow-zone=MS`: a slow machine, whose first state here comes late.
            if let Some(ms) = crate::nodes::arg_value("--slow-zone").and_then(|v| v.parse().ok()) {
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
        }
        if s.net.is_none() {
            self.zone_enters(s, id);
        }

        let room = Self::is_room(id);
        if !room {
            self.lay_fallen(s, id);
            s.zone.progress.last_zone = Some(id.to_owned());
        }
        let new = !room && s.zone.progress.discovered.insert(id.to_owned());
        if room {
            // Sounding rooms are not places on the map (and not saved as where you are).
        } else if new {
            self.on_discovery(s, Discovery::Zone, id);
        } else if s.zone.returned_to.is_none() {
            // Wayfaring: a known zone is worth a little (a new one a lot, `on_discovery`).
            let x = crate::logic::skills::skills().xp.zone_enter;
            self.skills_flat(s, crate::logic::skills::xp::ids::WAYFARING, x);
        }
        if !room && from != "(start)" {
            self.challenges_entered(s, id, zone.start);
        }
        // Stride trees: haste for a few seconds after entering a zone.
        s.skills.on_zone_entered();
        s.zone.save_progress();
        banners::say(Place::Area, &zone.name, "", 2.5);
        // Nothing else tells how strong the foes of a place are; the story leads into places far
        // above a new character. (Said once a session for each.)
        let (foes, mine) = (
            crate::logic::dusk::foe_level(id),
            self.character.combat_level(),
        );
        if !room
            && crate::logic::party::far_above(foes, mine)
            && s.zone.warned.insert(id.to_owned())
        {
            let text = format!(
                "Dangerous: foes here are level {foes}, you are Combat {mine}. Train first, or bring friends."
            );
            godot_print!("[game] {text}");
            s.rpg.hud.push(&text, theme::bad());
        }
        let load_ms = load_t0.elapsed().as_secs_f64() * 1000.0;
        crate::logic::perf::event(crate::logic::perf::Sys::ZoneLoad, load_ms);
        if crate::logic::perf::enabled() {
            let mut prev = 0.0;
            let steps: Vec<String> = load_marks
                .iter()
                .map(|(n, d)| {
                    let ms = d.as_secs_f64() * 1000.0;
                    let step = format!("{n}={:.1}", ms - prev);
                    prev = ms;
                    step
                })
                .collect();
            godot_print!(
                "[perf] zone load {id}: {} rest={:.1}",
                steps.join(" "),
                load_ms - prev
            );
        }
        godot_print!(
            "[zone] entered {id} from {from} ({}) in {load_ms:.1} ms",
            s.zone.presence_key()
        );
        s.zone
            .events
            .signals()
            .zone_entered()
            .emit(&GString::from(id));
    }

    /// A moment after we came into a zone: sheets of foes that neither it nor one next to it needs may go.
    fn sheets_go(s: &mut Session, dt: f32) {
        let Some(t) = &mut s.zone.sheets_in else {
            return;
        };
        *t -= dt;
        if *t > 0.0 {
            return;
        }
        s.zone.sheets_in = None;
        let budget = crate::nodes::arg_value("--sheet-budget")
            .and_then(|v| v.parse::<u64>().ok())
            .map_or(crate::logic::sheet_budget::BUDGET, |mb| mb * 1024 * 1024);
        let world = &s.zone.world;
        let Some(here) = world.zone(&s.zone.zone_id) else {
            return;
        };
        let next = here.exits.iter().filter_map(|e| world.zone(&e.target_zone));
        let near = std::iter::once(here)
            .chain(next)
            .flat_map(|z| {
                let spawned = z.enemy_spawners().into_iter().map(|(e, _)| e.kind);
                spawned.chain(z.miniboss.iter().map(|m| m.0.clone()))
            })
            .filter_map(|kind| enemy_kind_id(&kind))
            .map(|k| crate::logic::enemy_ai::enemy_def(k).sprite.as_str())
            .collect();
        let t0 = std::time::Instant::now();
        let (n, bytes) = crate::nodes::sheet_sprite::let_go(&near, budget);
        if n > 0 {
            crate::logic::perf::trim_heap();
            godot_print!(
                "[zone] let go of {n} sheets ({:.0} MB) in {:.1} ms, {:.0} MB kept",
                bytes as f64 / 1048576.0,
                t0.elapsed().as_secs_f64() * 1000.0,
                crate::nodes::sheet_sprite::foes_held().0 as f64 / 1048576.0
            );
        }
    }

    /// Rooms made for the occasion, and lodgings: no places on the map.
    pub(super) fn is_room(id: &str) -> bool {
        crate::logic::sounding::is_room(id)
            || Self::trials_is_room(id)
            || coop_sim::giant::is_landing(id)
            || coop_sim::haul::is_road(id)
            || crate::logic::lodging::is_lodge(id)
    }

    /// Our `ZoneWelcome`: who is in the zone, and how it stands.
    pub(super) fn on_zone_welcome(&mut self, s: &mut Session, zw: ZoneWelcome, now: f64) {
        if zw.zone != wire_zone(&s.zone.zone_id) {
            // An answer to an earlier SetZone (we moved on again); the right one follows.
            return;
        }
        s.zone.awaiting_welcome = false;
        let names: Vec<String> = zw
            .players
            .iter()
            .map(|p| format!("{}#{}", p.name, p.id.0))
            .collect();
        godot_print!(
            "[net] zone welcome: zone={} present=[{}] entities={} props={} shots={} scale={}",
            zw.zone,
            names.join(", "),
            zw.entities.len(),
            zw.props.len(),
            zw.shots.len(),
            zw.scale
        );
        s.zone.seed = zw.seed;
        for p in zw.players {
            self.spawn_remote(s, p, now);
        }
        // Travel to a party member: stand next to them. (Before the shared props: a boss fight
        // under way can be joined.)
        self.join_ally_look(s, 0.0);
        s.combat.scale_players = u32::from(zw.scale).max(1);
        self.zone_states(s, &zw.entities, now, true);
        Self::enc_log_elites(s, "told");
        Self::enc_shots_told(s, &zw.shots);
        for (id, state) in zw.props {
            self.apply_shared_prop(s, &id, state);
        }
        if let Some(t) = zw.trial {
            self.handle_event(s, PlayerId::ZONE, GameEvent::TrialState(t));
        }
        if let Some(g) = zw.giant {
            self.giant_on_state(s, *g);
        }
        if let Some(h) = zw.haul {
            self.haul_on_state(s, *h);
        }
        self.lamps_on_welcome(s, zw.lamps);
        if let Some(e) = zw.event {
            self.handle_event(s, PlayerId::ZONE, super::coop_event::state_of(&e));
        }
        self.zone_arrived(s);
        // A trial run everyone left mid-way is over: not a lobby with its old gates and foes.
        self.trials_on_welcome(s, zw.stale);
        self.haul_on_welcome(s, zw.stale);
    }

    /// Who travelled to an ally stands next to them as soon as it is known where that is. An ally
    /// who came a moment before us has not said it yet when our welcome is written.
    pub(super) fn join_ally_look(&mut self, s: &mut Session, dt: f32) {
        if s.zone.awaiting_welcome {
            return;
        }
        let Some(mut j) = s.zone.join_ally.take() else {
            return;
        };
        let ally = s.remotes.get(&j.who).map(|r| r.bind().last_state());
        let (feet, hp) = {
            let p = s.player.bind();
            (p.feet(), p.hp)
        };
        let check = JoinCheck {
            here: ally.is_some(),
            ally: ally.flatten().map(|st| V2::from_arr(st.pos)),
            feet,
            hp,
            busy: !s.combat.vitals.is_alive()
                || s.zone.overlay.is_some()
                || s.zone.resting.is_some()
                || s.quests.dialogue_open(),
            sealed: s
                .zone
                .props
                .as_ref()
                .is_some_and(|p| p.sealed_boss_gate().is_some()),
        };
        match j.look(&check, dt) {
            Join::Wait => s.zone.join_ally = Some(j),
            Join::Go(to) => {
                s.player.bind_mut().teleport(to);
                s.combat.camera.bind_mut().snap(to);
                godot_print!("[zone] joined ally #{} in {}", j.who.0, s.zone.zone_id);
            }
            Join::Drop(why) => godot_print!("[zone] not joining ally #{}: {why}", j.who.0),
        }
    }

    /// The world roster changed (`ServerMsg::Party`).
    pub(super) fn on_party(&mut self, s: &mut Session, members: Vec<PartyMember>) {
        let mut next = BTreeMap::new();
        // (The first list is of those who were here before us.)
        let first = s.zone.party.is_empty();
        for m in members {
            if Some(m.id) != s.my_id {
                let old = s.zone.party.get(&m.id).map(|o| o.zone.clone());
                if old.as_deref() != Some(m.zone.as_str()) && !m.zone.is_empty() {
                    godot_print!("[party] {} is in {}", m.name, m.zone);
                }
                if old.is_none() && !first {
                    self.friend_joined(s, m.id, &m.name);
                }
            }
            next.insert(m.id, m);
        }
        s.zone.party = next;
    }

    /// Zone name of a party member, if they are in another zone of the world.
    pub(super) fn party_elsewhere(s: &Session, id: PlayerId) -> Option<String> {
        let m = s.zone.party.get(&id)?;
        (!m.zone.is_empty() && m.zone != s.zone.zone_id).then(|| zone_label(s, &m.zone))
    }

    /// We pulled a lever: tell the zone once. (What its gates do is the zone's business.)
    fn share_prop(&mut self, s: &mut Session, id: String) {
        if s.zone.shared.insert(id.clone()) {
            s.zone.told.insert(id.clone(), 1);
            s.send(ClientMsg::Event(GameEvent::PropChanged { id, state: 1 }));
        }
    }

    /// Someone in our zone opened a gate / pulled a lever (or it was already so on arrival).
    pub(super) fn apply_shared_prop(&mut self, s: &mut Session, id: &str, state: u8) {
        if s.zone.told.len() < inbound::MAX_ENTRIES || s.zone.told.contains_key(id) {
            s.zone.told.insert(id.to_owned(), state);
        }
        if crate::logic::daylight::is_lamp(id) {
            if let Some(p) = &mut s.zone.props {
                p.lamp_hears(id, state);
            }
            return;
        }
        if let Some(post) = coop_sim::lamps::post_of_prop(id) {
            self.lamps_on_prop(s, post, state);
            return;
        }
        if self.sounding_prop(s, id, state) || self.afterlight_told(s, id, state) {
            return;
        }
        if s.zone.props.as_ref().is_some_and(|p| p.is_boss_gate(id)) {
            // Boss arena gates open and close (state 2 = sealed, 1 = open).
            self.enc_set_gate(s, state == 2);
            return;
        }
        let full = s.zone.shared.len() >= inbound::MAX_ENTRIES;
        if state == 0 || full || !s.zone.shared.insert(id.to_owned()) {
            return;
        }
        let mut used = std::mem::take(&mut s.zone.used);
        let changed = s
            .zone
            .props
            .as_mut()
            .is_some_and(|p| p.set_shared(id, &mut used));
        s.zone.used = used;
        if changed {
            if s.online() {
                godot_print!("[zone] shared prop {id} opened by the party");
            }
            // A lever an ally pulled counts for everyone in the zone.
            if id.contains("/lever") {
                s.quests.push(crate::logic::quests::QuestEvent::Discover {
                    what: crate::logic::quests::data::DiscoverWhat::Lever,
                    zone: s.zone.zone_id.clone(),
                });
            }
        }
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
        // (Not while typing a chat line / using the emote wheel.)
        if !self.opts.bot
            && !s.social.captures_input()
            && !s.lodging.captures_input()
            && !s.coop.captures_input()
            && crate::nodes::hands::just_pressed("world_map")
        {
            self.open_map(s);
            return Some(MoveInput::default());
        }
        if s.zone.route.is_some() {
            return Some(match planned_route_input(s, dt) {
                Some(i) => i,
                None => route_input(s, dt),
            });
        }
        None
    }

    pub(super) fn open_map(&mut self, s: &mut Session) {
        // The mini-boss of the zone we are in is the one named first.
        let named = self.mini_mark_in(s, &s.zone.zone_id);
        self.draw_map(s, named, false);
        s.quests.push(crate::logic::quests::QuestEvent::Action(
            crate::logic::quests::data::Action::Map,
        ));
        godot_print!("[zone] world map opened");
    }

    /// Left / Right on the map: the next mini-boss one has met is named (and ringed on the chart).
    fn map_step(&mut self, s: &mut Session, by: i32) {
        let n = self.mini_marks(s).len() as i32;
        if n == 0 {
            return;
        }
        let next = match s.zone.map_named {
            Some(i) => (i as i32 + by).rem_euclid(n),
            None if by > 0 => 0,
            None => n - 1,
        };
        s.zone.close_overlay();
        self.draw_map(s, Some(next as usize), true);
    }

    /// The world map on screen, with mini-boss `named` in its legend.
    /// `step`: it was open already, only another one is named.
    fn draw_map(&mut self, s: &mut Session, named: Option<usize>, step: bool) {
        let mut party = Vec::new();
        for r in s.remotes.values() {
            let r = r.bind();
            party.push(world_map::MapMember {
                name: r.player_name.clone(),
                zone: s.zone.zone_id.clone(),
                pos: Some(r.feet()),
            });
        }
        for (id, m) in &s.zone.party {
            if Some(*id) != s.my_id && !m.zone.is_empty() && m.zone != s.zone.zone_id {
                party.push(world_map::MapMember {
                    name: m.name.clone(),
                    zone: m.zone.clone(),
                    pos: None,
                });
            }
        }
        let feet = s.player.bind().feet();
        // Wayfaring's map node shows every zone.
        let shown = if self.character.bonuses().map_reveal > 0 {
            s.zone.world.zones.keys().cloned().collect()
        } else {
            s.zone.progress.discovered.clone()
        };
        let lit: Vec<(String, bool)> = s
            .zone
            .world
            .zones
            .values()
            .filter(|z| z.start || s.zone.progress.waypoints.contains(&z.id))
            .map(|z| (z.id.clone(), false))
            .collect();
        let mine = self.character.combat_level();
        let mut c = world_map::build(
            &s.zone.world,
            &shown,
            &s.zone.zone_id,
            feet,
            mine,
            &party,
            &lit,
        );
        world_map::add_close_hint(&mut c);
        self.mini_map_marks(s, &mut c, named, true);
        self.quests_map_marks(s, &mut c);
        if s.net.is_some() {
            // The Party window is one press away (the gamepad has no free button of its own).
            world_map::add_hint(&mut c, "use_potion", "party: travel, trade");
        }
        s.zone.map_named = named;
        s.zone.show_map(c);
        if crate::nodes::speech::on() {
            // The chart itself is a picture: where the player is, and who else is where.
            let name = |z: &str| {
                s.zone
                    .world
                    .zone(z)
                    .map_or(z.to_owned(), |d| d.name.clone())
            };
            let strong = |z: &str| {
                let d = s.zone.world.zone(z);
                d.map_or(name(z), |d| way::in_words(d, mine))
            };
            let mut said = format!("World map. You are in {}.", strong(&s.zone.zone_id));
            if let Some(z) = self.quest_way(s).first() {
                said.push_str(&format!(" Your quest leads to {}.", strong(z)));
            }
            for m in s.zone.party.values() {
                said.push_str(&format!(" {} is in {}.", m.name, name(&m.zone)));
            }
            // (Left / Right goes from one mini-boss to the next: then only that one is said.)
            let marks = self.mini_marks(s);
            if let Some(m) = named.and_then(|i| marks.get(i)) {
                let beaten = if m.beaten { ", beaten" } else { "" };
                let one = format!("Mini-boss: {} in {}{beaten}.", m.name, name(&m.zone));
                said = if step {
                    one
                } else {
                    format!("{said} {one} Left and Right: the next.")
                };
            }
            crate::nodes::speech::choice(&said);
        }
    }

    fn overlay_keys(&mut self, s: &mut Session) {
        let back = crate::nodes::hands::back();
        match &mut s.zone.overlay {
            Some(Overlay::Map(_)) => {
                if back || just("world_map") {
                    s.zone.close_overlay();
                } else if just("use_potion") && s.net.is_some() {
                    s.zone.close_overlay();
                    self.party_window_open(s);
                } else if just("move_left") {
                    self.map_step(s, -1);
                } else if just("move_right") {
                    self.map_step(s, 1);
                }
            }
            Some(Overlay::Sign(_, pos)) => {
                let feet = s.player.bind().feet();
                if back || just("jump") || just("move_up") || (feet.x - pos.x).abs() > 24.0 {
                    s.zone.close_overlay();
                    // (That press isn't another look at it.)
                    s.zone.up_spent = true;
                }
            }
            Some(Overlay::Shrine {
                options,
                sel,
                waypoint,
                title,
                ..
            }) => {
                let n = options.len();
                let step = crate::nodes::hands::list_step();
                let moved = step != 0;
                *sel = (*sel as i32 + step).rem_euclid(n as i32) as usize;
                if back {
                    s.zone.close_overlay();
                } else if just("jump") || just("attack") || just("ui_accept") {
                    let pick = options[*sel].1.clone();
                    s.zone.close_overlay();
                    self.menu_pick(s, pick);
                } else if moved {
                    let (opts, sel, wp, title) = (options.clone(), *sel, *waypoint, title.clone());
                    s.zone.close_overlay();
                    match title {
                        Some(t) => self.show_list_menu(s, &t, opts, sel),
                        None => self.show_shrine_menu(s, opts, sel, wp),
                    }
                }
            }
            None => {}
        }
    }

    /// Shrine / waypoint menu: rest, fast travel to lit waypoints (waypoints only), travel to
    /// party members in other zones.
    pub(super) fn open_shrine_menu(&mut self, s: &mut Session, waypoint: bool) {
        let mut options = vec![(
            "Rest (heal, set respawn point; fallen foes return)".to_owned(),
            MenuOpt::Rest,
        )];
        let mine = self.character.combat_level();
        if waypoint {
            for z in s
                .zone
                .progress
                .travel_targets(&s.zone.world, &s.zone.zone_id)
            {
                let name = (s.zone.world.zone(z)).map_or(z.to_owned(), |d| way::in_list(d, mine));
                options.push((format!("Travel: {name}"), MenuOpt::Waypoint(z.to_owned())));
            }
        }
        options.extend(self.giant_way_down(s));
        for (label, zone, who) in ally_targets(s, mine) {
            options.push((label, MenuOpt::Ally(zone, who)));
        }
        if options.len() == 1 {
            options.push((
                if s.net.is_some() {
                    "No allies in other zones right now".to_owned()
                } else if waypoint {
                    "Light more waypoints to travel".to_owned()
                } else {
                    "Play online to travel to allies".to_owned()
                },
                MenuOpt::Info,
            ));
        }
        self.show_shrine_menu(s, options, 0, waypoint);
    }

    fn show_shrine_menu(
        &mut self,
        s: &mut Session,
        options: Vec<(String, MenuOpt)>,
        sel: usize,
        waypoint: bool,
    ) {
        let title = if waypoint {
            "Waypoint"
        } else {
            "Checkpoint shrine"
        };
        say_line(title, &options, sel);
        let mut lines = vec![(title.to_owned(), true)];
        // The waypoint list has the strip under the map: a long one shows the part around the
        // chosen line.
        let part = if waypoint {
            menu_window(options.len(), sel)
        } else {
            0..options.len()
        };
        for (i, (t, _)) in options.iter().enumerate() {
            if part.contains(&i) {
                lines.push((
                    format!("{} {t}", if i == sel { ">" } else { " " }),
                    i == sel,
                ));
            }
        }
        if part.len() < options.len() {
            lines.push((
                format!(
                    "  ({} above, {} below)",
                    part.start,
                    options.len() - part.end
                ),
                false,
            ));
        }
        // The real keys for the device in use (it used to name the actions).
        lines.push((
            super::coop::hint_line(&[("updown", "choose"), ("jump", "confirm"), ("dash", "close")]),
            false,
        ));
        // At a waypoint the list sits bottom-left, over an empty corner of the world map.
        let panel = if waypoint {
            panel_box_at(&lines, 280.0, Vector2::new(12.0, 262.0))
        } else {
            panel_box(&lines, 300.0, false)
        };
        dim_last_line(&panel);
        let root = if waypoint {
            // The world map behind the list: lit waypoints marked, the selection highlighted.
            let focus = match &options[sel].1 {
                MenuOpt::Waypoint(z) | MenuOpt::Ally(z, _) => Some(z.clone()),
                _ => None,
            };
            let lit: Vec<(String, bool)> = s
                .zone
                .world
                .zones
                .values()
                .filter(|z| z.start || s.zone.progress.waypoints.contains(&z.id))
                .map(|z| (z.id.clone(), focus.as_deref() == Some(z.id.as_str())))
                .collect();
            let feet = s.player.bind().feet();
            let mut map = world_map::build(
                &s.zone.world,
                &s.zone.progress.discovered,
                &s.zone.zone_id,
                feet,
                self.character.combat_level(),
                &[],
                &lit,
            );
            // (The chosen place's mini-boss, once met, is named in the legend.)
            let at = focus.as_deref().unwrap_or(&s.zone.zone_id);
            self.mini_map_marks(s, &mut map, self.mini_mark_in(s, at), false);
            map.add_child(&panel);
            map
        } else {
            panel
        };
        let root = s.zone.show_overlay(root);
        s.zone.overlay = Some(Overlay::Shrine {
            root,
            options,
            sel,
            waypoint,
            title: None,
        });
    }

    /// A titled choice list (the Sounding's menus), drawn like the shrine menu.
    /// The list menu on screen (shrine, waypoint, trial board / bell / shop): its option
    /// labels and the highlighted one (the player bot reads it like a player reads the screen).
    pub(super) fn list_menu_state(s: &Session) -> Option<(Vec<String>, usize)> {
        match &s.zone.overlay {
            Some(Overlay::Shrine { options, sel, .. }) => {
                Some((options.iter().map(|o| o.0.clone()).collect(), *sel))
            }
            _ => None,
        }
    }

    pub(super) fn show_list_menu(
        &mut self,
        s: &mut Session,
        title: &str,
        options: Vec<(String, MenuOpt)>,
        sel: usize,
    ) {
        say_line(title, &options, sel);
        let mut lines = vec![(title.to_owned(), true)];
        for (i, (t, _)) in options.iter().enumerate() {
            lines.push((
                format!("{} {t}", if i == sel { ">" } else { " " }),
                i == sel,
            ));
        }
        // The real keys for the device in use (it used to name the actions).
        lines.push((
            super::coop::hint_line(&[("updown", "choose"), ("jump", "confirm"), ("dash", "close")]),
            false,
        ));
        let panel = panel_box(&lines, 380.0, false);
        dim_last_line(&panel);
        let root = s.zone.show_overlay(panel);
        s.zone.overlay = Some(Overlay::Shrine {
            root,
            options,
            sel,
            waypoint: false,
            title: Some(title.to_owned()),
        });
        godot_print!("[sounding] menu '{title}' ({} options)", lines.len() - 2);
    }

    /// A shrine / waypoint menu choice.
    fn menu_pick(&mut self, s: &mut Session, pick: MenuOpt) {
        match pick {
            MenuOpt::Rest => self.sit_down_to_rest(s),
            MenuOpt::Waypoint(zone) => {
                godot_print!("[zone] waypoint travel -> {zone}");
                crate::nodes::audio::play(crate::logic::audio::ev::WAYPOINT_TRAVEL);
                self.start_travel(s, &zone, Arrival::Waypoint);
            }
            MenuOpt::Ally(zone, who) => {
                godot_print!("[zone] travelling to ally in {zone}");
                crate::nodes::audio::play(crate::logic::audio::ev::WAYPOINT_TRAVEL);
                self.start_travel(s, &zone, Arrival::Ally(who));
            }
            MenuOpt::Info => {}
            MenuOpt::SoundStart => self.sounding_start_run(s),
            MenuOpt::SoundDescend => self.sounding_descend(s),
            MenuOpt::SoundVote(i) => self.sounding_vote(s, i),
            MenuOpt::SoundLeave => self.sounding_leave(s),
            MenuOpt::TrialOpen(kind, mods) => self.trials_open(s, kind, mods),
            MenuOpt::TrialBegin => self.trials_begin(s),
            MenuOpt::TrialLeave => self.trials_leave(s),
            MenuOpt::TrialShop => self.trials_shop(s, 0),
            MenuOpt::TrialBuy(key) => self.trials_buy(s, &key),
            MenuOpt::TrialResults => self.trials_results_again(s),
            MenuOpt::Giant(pick) => self.giant_menu_pick(s, pick),
            MenuOpt::Haul(pick) => self.haul_menu_pick(s, pick),
            MenuOpt::Lamp(pick) => self.lamps_menu_pick(s, pick),
            MenuOpt::Afterlight(pick) => self.afterlight_menu_pick(s, pick),
            MenuOpt::Lodge(act) => self.lodging_menu_pick(s, act),
        }
    }

    /// Single entry point for exploration moments (first visit, secret, waypoint, lever).
    /// Rewards for exploring hook in here.
    pub(super) fn on_discovery(&mut self, s: &mut Session, what: Discovery, id: &str) {
        godot_print!("[zone] discovery {what:?}: {id}");
        // Wayfaring (flat XP, scaled with its level; see skills.json `xp`).
        let x = &crate::logic::skills::skills().xp;
        let base = match what {
            Discovery::Zone => x.zone_new,
            Discovery::Secret => x.secret,
            Discovery::Waypoint => x.waypoint,
            Discovery::Lever => x.lever,
        };
        self.skills_flat(s, crate::logic::skills::xp::ids::WAYFARING, base);
        if what == Discovery::Zone {
            self.companion_deed(s, crate::logic::companion::Deed::Zone);
        }
        // Quests: zones / waypoints are counted from the saved progress; secrets and levers
        // from here (by zone).
        use crate::logic::quests::data::DiscoverWhat as W;
        let (what, zone) = match what {
            Discovery::Zone => (W::Zone, id.to_owned()),
            Discovery::Waypoint => (W::Waypoint, id.to_owned()),
            Discovery::Secret => (W::Secret, s.zone.zone_id.clone()),
            Discovery::Lever => (W::Lever, s.zone.zone_id.clone()),
        };
        s.quests
            .push(crate::logic::quests::QuestEvent::Discover { what, zone });
    }

    /// Rest chosen in the menu: not in the middle of a fight (it would be a free heal).
    fn sit_down_to_rest(&mut self, s: &mut Session) {
        if s.time - s.combat.last_fight_t < crate::logic::rest::CALM_SECS {
            crate::nodes::audio::play(crate::logic::audio::ev::UI_LOCKED);
            s.toast("Too soon after a fight to rest");
            godot_print!("[rest] refused: fighting");
            return;
        }
        self.world_rest(s);
    }

    /// Our rest begins: sit, light, sound, dim, and health and kindle fill up over a second
    /// (`logic::rest::Moment`). Nothing holds the player: moving gets them up at once.
    fn rest_moment(&mut self, s: &mut Session) {
        let (feet, hp, max) = {
            let mut p = s.player.bind_mut();
            p.set_pose(
                Some(coop_protocol::AnimState::Sit),
                Some(crate::logic::rest::MOMENT_SECS),
            );
            (p.feet(), p.hp, p.max_hp)
        };
        let at = {
            let zone = s.zone.zone();
            [zone.shrine(), zone.waypoint()]
                .into_iter()
                .flatten()
                .map(|o| o.feet())
                .find(|p| (*p - feet).length() < 64.0)
        };
        let kindle = s.time - s.zone.kindled_t >= crate::logic::rest::KINDLE_EVERY_SECS;
        if kindle {
            s.zone.kindled_t = s.time;
        }
        s.zone.resting = Some(crate::logic::rest::Moment::new(hp, kindle));
        if let Some(p) = at {
            Self::rest_light(s, p);
        }
        Self::rest_glow(s, feet);
        crate::nodes::audio::play(crate::logic::audio::ev::REST);
        s.toast(if at.is_some() {
            "Rested: healed, checkpoint set, the fallen return"
        } else {
            "Rested: healed, the fallen return"
        });
        godot_print!(
            "[rest] sits down at ({:.0},{:.0}) shrine={} hp={hp}/{max} kindle={:.0}",
            feet.x,
            feet.y,
            at.is_some(),
            s.kit.kindle.cur
        );
    }

    /// The light of a rest around whoever sits there.
    fn rest_glow(s: &mut Session, feet: V2) {
        s.combat.fx.bind_mut().play("rest", "", feet, 1.0);
        Self::rest_light(s, feet);
    }

    /// The shrine's (or sitter's) glow swells and fades.
    fn rest_light(s: &mut Session, feet: V2) {
        let color = crate::nodes::lighting::rest_glow(s.zone.zone().biome);
        s.combat.fx.bind_mut().light_pop(
            feet - V2::new(0.0, 18.0),
            color,
            1.1,
            crate::logic::rest::MOMENT_SECS,
        );
    }

    /// Per tick: our rest under way.
    fn rest_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut m) = s.zone.resting.take() else {
            return;
        };
        let (hp, max) = {
            let p = s.player.bind();
            (p.hp, p.max_hp)
        };
        // Walking out ends the show; the health is ours all the same.
        let leaving = s.zone.fade.is_some();
        let t = m.tick(if leaving { 9.0 } else { dt }, hp, max);
        s.player.bind_mut().hp = t.hp;
        let k = s.kit.kindle.max * t.kindle;
        s.kit.kindle.gain(k);
        // (Given, not earned: resting is no training.)
        s.skills.last_kindle = s.skills.last_kindle.max(s.kit.kindle.cur);
        if t.broken {
            s.player.bind_mut().set_pose(None, None);
        }
        if !leaving {
            s.zone
                .fade_rect
                .set_color(Color::from_rgba(0.05, 0.02, 0.0, t.dim));
            s.zone.fade_rect.set_visible(!t.done);
        }
        if t.done {
            godot_print!(
                "[rest] {} hp={}/{max} kindle={:.0}",
                if t.broken { "broken off" } else { "done" },
                t.hp,
                s.kit.kindle.cur
            );
        } else {
            s.zone.resting = Some(m);
        }
    }

    /// Someone else rested: seen and heard if they sit near us, else a bell far away. Either
    /// way a notice, for it is also a warning.
    pub(super) fn rest_of_other(&mut self, s: &mut Session, from: PlayerId) {
        use crate::logic::audio::ev;
        // (They may be in another zone.)
        let who = s
            .zone
            .party
            .get(&from)
            .map_or_else(|| s.remote_name(from), |m| m.name.clone());
        s.toast(format!("{who} rested: the world's fallen return"));
        let me = s.player.bind().feet();
        let at = s
            .remotes
            .get(&from)
            .map(|r| r.bind().feet())
            .filter(|p| (*p - me).length() < 400.0);
        if let Some(p) = at {
            Self::rest_glow(s, p);
            crate::nodes::audio::play_at(ev::REST, p);
        } else {
            crate::nodes::audio::play(ev::REST_FAR);
        }
        godot_print!(
            "[rest] {who} rested {}",
            if at.is_some() { "near us" } else { "far away" }
        );
        // (Zones we go into alone are drawn anew.)
        s.enc.rests = s.enc.rests.wrapping_add(1);
    }

    /// Rest: heal, and every fallen regular enemy in the world comes back, where other players
    /// are only out of their sight (`WorldRested`, to the whole world; the foes of empty zones
    /// are forgotten). The only thing that brings them back in ordinary play.
    pub(super) fn world_rest(&mut self, s: &mut Session) {
        self.rest_moment(s);
        s.local.forget_foes();
        s.enc.rests = s.enc.rests.wrapping_add(1);
        s.send(ClientMsg::Event(GameEvent::WorldRested));
        s.quests.push(crate::logic::quests::QuestEvent::Action(
            crate::logic::quests::data::Action::Rest,
        ));
        self.companion_deed(s, crate::logic::companion::Deed::Rest);
        godot_print!("[zone] rested: the world's enemies return");
    }

    /// Another player in our zone set off a hazard (`HazardTriggered`).
    pub(super) fn zone_remote_hazard(&mut self, s: &mut Session, id: &str) {
        if let Some(p) = &mut s.zone.props
            && p.trigger_shared_hazard(id)
        {
            godot_print!("[zone] shared hazard {id} set off by the party");
        }
    }

    /// Test hook (`--travel-to-ally`): once the route is done and an ally is in another zone,
    /// take the shrine menu's first "travel to" option.
    fn bot_travel_to_ally(&mut self, s: &mut Session) {
        if !s.zone.travel_to_ally || !s.zone.route_finished() || s.zone.overlay.is_some() {
            return;
        }
        if let Some((label, zone, who)) = ally_targets(s, self.character.combat_level())
            .into_iter()
            .next()
        {
            s.zone.travel_to_ally = false;
            godot_print!("[zone] bot picks shrine option '{label}'");
            self.start_travel(s, &zone, Arrival::Ally(who));
        }
    }

    /// Test hook `--beside=<name>`: two bots that must meet do. Further from that player than this, we are
    /// set down next to them.
    fn stand_beside(&mut self, s: &mut Session) {
        const FAR: f32 = 72.0;
        let Some(name) = &self.opts.beside else {
            return;
        };
        let friend = s.remotes.values().find_map(|r| {
            let r = r.bind();
            let up = r.last_state().is_some_and(|st| st.hp > 0);
            (up && r.player_name == *name).then(|| r.feet())
        });
        let (me, alive) = {
            let p = s.player.bind();
            (p.feet(), p.alive())
        };
        if let Some(at) = friend.filter(|at| alive && (*at - me).length() > FAR) {
            s.player.bind_mut().teleport(at);
        }
    }

    /// `--exit-tour` (smoke tests): for every exit of every zone, enter the zone, step into the
    /// exit, and check that we arrive in the zone the exit names (and that it loaded).
    fn exit_tour_hook(&mut self, s: &mut Session, dt: f32) {
        let Some(mut t) = s.zone.exit_tour.take() else {
            return;
        };
        if s.zone.fade.is_some() {
            s.zone.exit_tour = Some(t);
            return;
        }
        if let Some((from, d, to, mut wait)) = t.current.take() {
            wait -= dt;
            if s.zone.zone_id == to {
                // Arrived: the zone built and we stand on its floor (not inside rock).
                t.zones.insert(to.clone(), true);
                let feet = s.player.bind().feet();
                let (cx, cy) = (
                    (feet.x / 16.0).floor() as i32,
                    ((feet.y - 1.0) / 16.0).floor() as i32,
                );
                if s.zone.zone().solid(cx, cy) {
                    godot_error!("[tour] {from} exit {d} -> {to}: arrived inside rock at {feet:?}");
                } else {
                    t.ok += 1;
                    godot_print!("[tour] {from} exit {d} -> {to} ok");
                }
            } else if wait <= 0.0 {
                godot_error!(
                    "[tour] {from} exit {d} -> {to}: never arrived (in {})",
                    s.zone.zone_id
                );
            } else {
                t.current = Some((from, d, to, wait));
            }
            s.zone.exit_tour = Some(t);
            return;
        }
        let Some((zone, d)) = t.todo.pop() else {
            godot_print!(
                "[tour] exits ok: {} links walked, {} zones reached, {} zones in the world",
                t.ok,
                t.zones.len(),
                s.zone.world.zones.len()
            );
            self.base().get_tree().quit();
            return;
        };
        if s.zone.zone_id != zone {
            self.enter_zone(s, &zone, Arrival::Spawn, true);
        }
        t.zones.insert(zone.clone(), true);
        let Some(exit) = s.zone.zone().exit(d).cloned() else {
            godot_error!("[tour] {zone}: exit {d} missing");
            s.zone.exit_tour = Some(t);
            return;
        };
        if s.zone.world.zone(&exit.target_zone).is_none() {
            godot_error!("[tour] {zone} exit {d}: no zone `{}`", exit.target_zone);
            s.zone.exit_tour = Some(t);
            return;
        }
        // Step into the middle of the exit (body centre inside an exit cell).
        let (cx, cy) = exit.cells[exit.cells.len() / 2];
        let at = V2::new((cx as f32 + 0.5) * 16.0, (cy as f32 + 1.0) * 16.0 - 2.0);
        s.player.bind_mut().teleport(at);
        t.current = Some((zone, d, exit.target_zone.clone(), 4.0));
        s.zone.exit_tour = Some(t);
    }

    /// `--waypoint-tour=a,b` (smoke tests): walk onto this zone's waypoint (lighting it), then
    /// fast-travel to each listed zone's waypoint in turn, through the real menu choice.
    fn waypoint_tour_hook(&mut self, s: &mut Session, dt: f32) {
        let Some((mut zones, mut wait)) = s.zone.waypoint_tour.take() else {
            return;
        };
        if s.zone.fade.is_some() || s.zone.awaiting_welcome {
            s.zone.waypoint_tour = Some((zones, wait));
            return;
        }
        wait -= dt;
        if wait > 0.0 {
            s.zone.waypoint_tour = Some((zones, wait));
            return;
        }
        let here = s.zone.zone_id.clone();
        let wp = s
            .zone
            .props
            .as_ref()
            .and_then(|p| p.waypoint().map(|(_, pos, _)| pos));
        if let Some(pos) = wp
            && !s.zone.progress.waypoints.contains(&here)
            && !s.zone.zone().start
        {
            // Step onto it: the prop lights it on the next tick.
            s.player.bind_mut().teleport(pos);
            s.zone.waypoint_tour = Some((zones, 0.5));
            return;
        }
        if zones.is_empty() {
            godot_print!("[zone] waypoint tour done");
            return;
        }
        let to = zones.remove(0);
        let lit = s
            .zone
            .progress
            .travel_targets(&s.zone.world, &here)
            .contains(&to.as_str());
        godot_print!("[zone] test hook: waypoint menu in {here}, travel to {to} (lit={lit})");
        if lit {
            self.menu_pick(s, MenuOpt::Waypoint(to));
        }
        s.zone.waypoint_tour = Some((zones, 2.0));
    }

    /// `--zone-hop-after` / `--pull-levers-after` (smoke tests): change zone mid-fight through
    /// the first exit, and pull every lever (shared with the zone like a real pull).
    fn zone_test_hooks(&mut self, s: &mut Session, dt: f32) {
        if self.party_missing(s) {
            let clocks = [&mut s.zone.hop_after, &mut s.zone.levers_after];
            clocks.into_iter().flatten().for_each(|t| *t += dt);
        }
        if s.zone.hop_after.is_some_and(|t| s.time >= t)
            && s.player.bind().alive()
            && s.zone.fade.is_none()
        {
            s.zone.hop_after = None;
            let exit = s
                .zone
                .zone()
                .exits
                .first()
                .map(|e| (e.target_zone.clone(), e.target_exit));
            if let Some((to, d)) = exit {
                godot_print!(
                    "[zone] test hook: leaving {} for {to} mid-fight",
                    s.zone.zone_id
                );
                self.start_travel(s, &to, Arrival::Exit(d));
            }
        }
        if s.zone.levers_after.is_some_and(|t| s.time >= t) {
            s.zone.levers_after = None;
            let ids: Vec<String> = s
                .zone
                .props
                .as_ref()
                .map(|p| p.lever_ids().map(str::to_owned).collect())
                .unwrap_or_default();
            self.zone_open_props(s, ids);
        }
    }

    /// Pulls these levers / opens these gates for everyone in the zone (test hook, `open`).
    /// Returns how many changed.
    pub(super) fn zone_open_props(&mut self, s: &mut Session, ids: Vec<String>) -> usize {
        let mut n = 0;
        for id in ids {
            let mut used = std::mem::take(&mut s.zone.used);
            let pulled = s
                .zone
                .props
                .as_mut()
                .is_some_and(|p| p.set_shared(&id, &mut used));
            s.zone.used = used;
            if pulled {
                godot_print!("[zone] test hook: pulled {id}");
                self.share_prop(s, id);
                n += 1;
            }
        }
        n
    }

    /// Starts the fade to another zone.
    pub(super) fn start_travel(&mut self, s: &mut Session, zone: &str, arrival: Arrival) {
        self.sounding_ensure(s, zone);
        self.trials_ensure(s, zone);
        self.giant_ensure(s, zone);
        self.haul_ensure(s, zone);
        self.lodging_ensure(s, zone);
        if s.zone.fade.is_some() || s.zone.world.zone(zone).is_none() {
            return;
        }
        s.zone.close_overlay();
        s.zone.fade = Some(Fade {
            t: 0.0,
            to: zone.to_owned(),
            arrival,
            swapped: false,
            back: false,
        });
    }

    /// Nobody can stay in this zone: a way back to a place in it is called off.
    pub(super) fn zone_is_over(s: &mut Session) {
        if (s.zone.fade.as_ref()).is_some_and(|f| f.to == s.zone.zone_id) {
            s.zone.fade = None;
        }
    }

    /// The same for "I'm stuck": it earns nothing, and within a zone only the player moves.
    pub(super) fn start_return(&mut self, s: &mut Session, zone: &str, arrival: Arrival) {
        self.start_travel(s, zone, arrival);
        if let Some(f) = &mut s.zone.fade {
            f.back = true;
        }
    }

    /// The fade is dark: to the other zone, or across this one.
    fn fade_swap(&mut self, s: &mut Session, f: &Fade) {
        s.zone.returned_to = f
            .back
            .then(|| match (&f.arrival, s.zone.world.zone(&f.to)) {
                (Arrival::Pos(p), _) => *p,
                (_, z) => z.map_or(V2::ZERO, |z| z.spawn),
            });
        match s.zone.returned_to {
            Some(at) if f.to == s.zone.zone_id => {
                s.player.bind_mut().teleport(at);
                s.combat.camera.bind_mut().snap(at);
                godot_print!("[zone] back at ({:.0},{:.0}) in {}", at.x, at.y, f.to);
            }
            _ => self.enter_zone(s, &f.to, f.arrival.clone(), true),
        }
    }

    /// Per-tick zone update, right after the local player moved.
    pub(super) fn tick_zone(&mut self, s: &mut Session, dt: f32) {
        self.bot_travel_to_ally(s);
        self.stand_beside(s);
        self.zone_test_hooks(s, dt);
        self.waypoint_tour_hook(s, dt);
        self.exit_tour_hook(s, dt);
        Self::sheets_go(s, dt);
        if s.zone
            .enter_after
            .as_ref()
            .is_some_and(|(t, _)| s.time >= *t)
            && let Some((_, zone)) = s.zone.enter_after.take()
        {
            godot_print!("[zone] test hook: travelling to {zone}");
            self.start_travel(s, &zone, Arrival::Spawn);
        }
        // Conveyor belts were never seen to move anyone (static bodies with a constant
        // velocity): stand on them for 2 s with no input and measure the drift.
        if let Some((phase, x0)) = s.zone.conveyor_test {
            let belt = s.zone.props.as_ref().and_then(ZoneProps::conveyor_centre);
            let x = s.player.bind().feet().x;
            match (phase, belt) {
                (0, Some(b)) if s.time >= 1.0 => {
                    s.player.bind_mut().teleport(b + V2::new(0.0, -2.0));
                    s.zone.conveyor_test = Some((1, s.time));
                }
                (1, _) if s.time >= x0 + 0.5 => s.zone.conveyor_test = Some((2, x)),
                (2, _) if s.time >= 3.5 => {
                    godot_print!(
                        "[zone] conveyor test: carried {:.0} px in 2 s ({x0:.0} -> {x:.0})",
                        x - x0
                    );
                    s.zone.conveyor_test = None;
                }
                (0, None) => {
                    godot_print!("[zone] conveyor test: no belts in {}", s.zone.zone_id);
                    s.zone.conveyor_test = None;
                }
                _ => {}
            }
        }
        if s.zone.rest_after.is_some_and(|t| s.time >= t) {
            s.zone.rest_after = None;
            godot_print!("[zone] test hook: resting in {}", s.zone.zone_id);
            self.world_rest(s);
        }
        if s.zone.tour.is_some() {
            self.tick_tour(s, dt);
        }

        self.rest_tick(s, dt);

        // Fade / zone swap.
        if let Some(mut f) = s.zone.fade.take() {
            f.t += dt;
            if !f.swapped && f.t >= FADE_OUT {
                f.swapped = true;
                f.t = 0.0;
                self.fade_swap(s, &f);
            }
            let a = if f.swapped {
                1.0 - (f.t / FADE_IN).min(1.0)
            } else {
                (f.t / FADE_OUT).min(1.0)
            };
            s.zone
                .fade_rect
                .set_color(Color::from_rgba(0.0, 0.0, 0.0, a));
            // (Not drawn at all while clear: a full-view rect costs fill at screen resolution.)
            s.zone.fade_rect.set_visible(a > 0.001);
            if !(f.swapped && f.t >= FADE_IN) {
                s.zone.fade = Some(f);
            }
        }

        // Banner.
        if s.quests.dialogue_open() {
            // (The box covers it.)
            banners::forget(Place::Area);
        }
        if let Some(b) = banners::tick(Place::Area, &mut [&mut s.zone.banner], dt, true) {
            s.zone.banner.set_text(&b.title);
            theme::fit_banner(&mut s.zone.banner, 300.0);
            crate::nodes::notices::log("zone", &b.title);
            s.zone.banner.set_visible(true);
        }

        // Camera-following backdrop, lights and ambient particles.
        let view = s.combat.camera.get_screen_center_position();
        let me = s.player.bind().feet() - V2::new(0.0, 16.0);
        crate::nodes::captions::set_view(crate::nodes::lv(view), me);
        self.look_from(s, view, dt, true);
        let own_feet = s.player.bind().feet();
        s.zone
            .marker
            .bind_mut()
            .update(own_feet, crate::nodes::lv(view), dt);

        let (feet, alive, hurtbox, attack) = {
            let p = s.player.bind();
            (p.feet(), p.alive(), p.hurtbox(), p.attack_box())
        };

        if let Some(group) = s.zone.secrets.update(feet, dt) {
            // Once per character (saved in the world progress), not once per zone visit.
            let key = format!("{}#{group}", s.zone.zone_id);
            if s.zone.progress.secrets.insert(key.clone()) {
                godot_print!("[zone] secret passage found: {key}");
                s.zone.save_progress();
                self.on_discovery(s, Discovery::Secret, &key);
                s.toast("A hidden passage!");
            }
        }

        // Exits (a downed player can't leave: `alive` is false while down).
        if s.zone.fade.is_none() && alive && s.zone.tour.is_none() && !self.opts.stay {
            let hit = s
                .zone
                .zone()
                .exit_for_feet(feet)
                .map(|e| (e.target_zone.clone(), e.target_exit, e.side));
            // (Knocked down a shaft beside the ring, a duellist is out of the round, not of the zone.)
            let hit = hit.filter(|(.., side)| {
                *side != crate::logic::zone::Side::Bottom || !self.duel_fell(s)
            });
            if let Some((to, d, _)) = hit {
                if let Some(r) = &mut s.zone.route {
                    r.next += 1;
                    r.stuck_t = 0.0;
                }
                self.start_travel(s, &to, Arrival::Exit(d));
            }
        }

        // Props.
        // The interaction arbiter (`game/interact.rs`) picked at most one prop for Up.
        let target = s.interact.of(crate::logic::interact::Source::Prop);
        let interact = target.is_some_and(|i| {
            s.interact
                .pressed_on(crate::logic::interact::Source::Prop, i)
        });
        let mut used = std::mem::take(&mut s.zone.used);
        let shots = std::mem::take(&mut s.ranged.swept);
        let flood = self.enc_boss_flood(s);
        // The shared clock everything that cycles runs on.
        let clock = self.cycle_of(s);
        s.zone.clock = clock;
        if let Some(m) = &mut s.zone.morning {
            let seen = crate::nodes::morning::seen_by(&self.character.quests);
            if m.tick(dt, clock, seen) {
                godot_print!("[light] morning in {}", s.zone.zone_id);
            }
        }
        let tilt = self.enc_boss_tilt(s);
        let (events, prompt) = match &mut s.zone.props {
            Some(props) => props.tick(&mut PropCtx {
                dt,
                clock,
                player_box: hurtbox,
                player_feet: feet,
                player_alive: alive,
                attack,
                shots: &shots,
                interact,
                target,
                auto_open: self.opts.bot,
                wide_view: s.zone.tour.is_some(),
                flood,
                tilt,
                used: &mut used,
            }),
            None => (Vec::new(), None),
        };
        s.ranged.swept = shots;
        s.ranged.swept.clear();
        // Which foes stand in a light: a blow on some of them is worth more there.
        if let Some(d) = s.zone.props.as_ref().and_then(ZoneProps::daylight) {
            for e in s.enemies.values_mut() {
                let (at, was) = (e.bind().feet(), e.bind().brain().in_light);
                let on = d.day.lights_up(at);
                if on != was {
                    e.bind_mut().set_in_light(on);
                }
            }
        }
        s.zone.used = used;
        s.zone.prompt = prompt;
        // Galewell air currents (and a boss's inhale) move the player next tick.
        let mut air = s
            .zone
            .props
            .as_ref()
            .map(|p| p.air_at(feet, clock))
            .unwrap_or_default();
        air.add(self.enc_boss_air(s, feet));
        air.add(self.minis_air(s, feet));
        air.add(s.giant.air(feet));
        // Galeglass Lens and the like: the wind moves you less.
        air.push *= (100 - s.kit.relics.wind_ward_pct.clamp(0, 80)) as f32 / 100.0;
        // Logged once per zone visit and kind (smoke tests watch for it).
        if air.push != 0.0 && s.zone.wind_logged & 1 == 0 {
            s.zone.wind_logged |= 1;
            godot_print!("[wind] gust push {:.0} in {}", air.push, s.zone.zone_id);
        }
        if air.lift > 0.0 && s.zone.wind_logged & 2 == 0 {
            s.zone.wind_logged |= 2;
            godot_print!("[wind] updraft lift in {}", s.zone.zone_id);
        }
        s.player.bind_mut().set_air(air);
        self.tick_water(s, feet, clock, flood);
        let hollow = s
            .zone
            .props
            .as_ref()
            .map_or(1.0, |p| p.weight_at(feet, clock, tilt));
        let weight = hollow.max(self.enc_foe_weight(s, feet));
        // (A mini-boss's mortar or bubble.)
        let weight = match self.minis_weight(s) {
            w if w > 1.0 => weight.max(w),
            w if w > 0.0 => w,
            _ => weight,
        };
        // Loose Thread: heavy places let go of you a little.
        let ward = s.kit.relics.weight_ward_pct;
        s.player.bind_mut().set_weight(weight, ward);
        Self::feel_weight(s, hollow, feet, dt);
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
                "[zone] in={} world='{}' remotes=[{}]",
                s.zone.zone_id,
                s.zone.code,
                names.join(", ")
            );
        }
    }

    /// Tides: the water around our player for the next tick, splashes (ours and the others') and
    /// the `[tide]` log lines.
    fn tick_water(&mut self, s: &mut Session, feet: V2, clock: f64, flood: f32) {
        use crate::logic::audio::ev;
        let Some(props) = s.zone.props.as_ref().filter(|p| p.has_water()) else {
            s.player.bind_mut().set_water(Default::default());
            return;
        };
        let water = props.water_at(feet, clock, flood);
        // (A remote player's wetness from where it is shown; its animation is replicated.)
        for (id, r) in &s.remotes {
            let at = r.bind().feet();
            let deep = props.water_at(at, clock, flood).depth;
            let before = s.zone.wet.others.insert(*id, deep).unwrap_or(deep);
            if (before <= 0.0) != (deep <= 0.0) && (deep - before).abs() > SPLASH_STEP {
                let top = V2::new(at.x, at.y - deep.max(0.0));
                s.combat.fx.bind_mut().splash(top, 0.6);
                crate::nodes::audio::play_at(ev::WATER_SPLASH, top);
            }
        }
        let (vy, swimming) = {
            let mut p = s.player.bind_mut();
            p.set_water(water);
            (p.velocity().y, p.swimming())
        };
        let was = std::mem::replace(&mut s.zone.wet.depth, water.depth);
        if (was <= 0.0) != water.is_dry() && vy.abs() > SPLASH_SPEED {
            let top = V2::new(feet.x, feet.y - water.depth);
            let k = (vy.abs() / 360.0).min(1.0);
            s.combat.fx.bind_mut().splash(top, k);
            crate::nodes::audio::play_at(ev::WATER_SPLASH, top);
        }
        s.zone.wet.swimming = swimming;
        // Logged once per zone visit (smoke tests watch for it).
        if swimming && !s.zone.wet.logged_swim {
            s.zone.wet.logged_swim = true;
            godot_print!("[tide] swimming in {}", s.zone.zone_id);
        }
    }

    /// Hollows: the quiet sound as our player becomes light or heavy, and the `[hollow]` log lines
    /// (once per zone visit and kind: smoke tests watch for them).
    fn feel_weight(s: &mut Session, weight: f32, feet: V2, dt: f32) {
        use crate::logic::audio::ev;
        let pull = if weight < 0.95 {
            -1
        } else if weight > 1.05 {
            1
        } else {
            0
        };
        let f = &mut s.zone.felt;
        f.quiet = (f.quiet - dt).max(0.0);
        if std::mem::replace(&mut f.pull, pull) == pull || pull == 0 {
            return;
        }
        let (sound, word, bit) = if pull < 0 {
            (ev::HOLLOW_LIGHT, "light", 1)
        } else {
            (ev::HOLLOW_HEAVY, "heavy", 2)
        };
        let first = f.logged & bit == 0;
        f.logged |= bit;
        if std::mem::replace(&mut f.quiet, 1.0) <= 0.0 {
            crate::nodes::audio::play_at(sound, feet);
        }
        if first {
            godot_print!("[hollow] {word} in {}", s.zone.zone_id);
        }
    }

    fn on_prop_event(&mut self, s: &mut Session, ev: PropEvent) {
        match ev {
            // (The landing's shrine is for whoever falls there. It is no place of the world to come back to.)
            PropEvent::ShrineActivated { pos, .. } if s.giant.here() || s.haul.here() => {
                s.player.bind_mut().spawn = pos;
            }
            PropEvent::ShrineUsed { .. } if s.giant.here() || s.haul.here() => {
                self.open_shrine_menu(s, false);
            }
            PropEvent::ShrineActivated { pos, .. } => {
                let zone = s.zone.zone_id.clone();
                s.zone.progress.checkpoint = Some((zone.clone(), pos.arr()));
                s.zone.save_progress();
                if s.zone.returned_to == Some(pos) {
                    // ("I'm stuck" is no rest, and we have been here before.)
                    s.player.bind_mut().spawn = pos;
                    return;
                }
                {
                    let mut p = s.player.bind_mut();
                    p.spawn = pos;
                    p.hp = p.max_hp;
                }
                s.toast("Checkpoint reached");
                let x = crate::logic::skills::skills().xp.shrine;
                self.skills_flat(s, crate::logic::skills::xp::ids::WAYFARING, x);
                s.zone
                    .events
                    .signals()
                    .checkpoint_activated()
                    .emit(&GString::from(&zone), gv(pos));
            }
            PropEvent::ShrineUsed { pos, .. } => {
                // (Resting heals, not just asking.) It is the last rest point again, also if it was
                // lit before another one.
                let here = Some((s.zone.zone_id.clone(), pos.arr()));
                if s.zone.progress.checkpoint != here {
                    s.zone.progress.checkpoint = here;
                    s.zone.save_progress();
                }
                s.player.bind_mut().spawn = pos;
                self.open_shrine_menu(s, false);
            }
            PropEvent::WaypointTouched { pos, .. } => {
                let zone = s.zone.zone_id.clone();
                if s.zone.progress.unlock_waypoint(&zone) {
                    godot_print!("[zone] waypoint unlocked: {zone}");
                    self.on_discovery(s, Discovery::Waypoint, &zone);
                    crate::nodes::audio::play_at(crate::logic::audio::ev::WAYPOINT, pos);
                    s.combat.fx.bind_mut().play("discovery", "", pos, 1.0);
                    s.toast("Waypoint lit - travel here from any waypoint");
                }
                // Also a checkpoint.
                let here = Some((zone.clone(), pos.arr()));
                if s.zone.progress.checkpoint != here {
                    s.zone.progress.checkpoint = here;
                    s.zone.save_progress();
                    s.player.bind_mut().spawn = pos;
                }
            }
            PropEvent::WaypointUsed { pos, .. } => {
                // (Resting heals, not just asking.)
                s.player.bind_mut().spawn = pos;
                self.open_shrine_menu(s, true);
            }
            PropEvent::HazardTriggered { id } => {
                self.deeds_ledge(s);
                s.send(ClientMsg::Event(GameEvent::HazardTriggered { id }));
            }
            PropEvent::HazardSound { event, pos } => {
                crate::nodes::audio::play_at(event, pos);
            }
            PropEvent::Tide { turn, pos } => {
                use crate::logic::audio::ev;
                use crate::nodes::water::Turn;
                let (bit, word) = match turn {
                    Turn::Bell => {
                        crate::nodes::audio::play_at(ev::TIDE_BELL, pos);
                        s.zone.wet.bell_at = Some(s.time);
                        (1, "bell")
                    }
                    Turn::Rise => {
                        crate::nodes::audio::play_at(ev::TIDE_RISE, pos);
                        (2, "rising")
                    }
                    Turn::Ebb => (4, "ebbing"),
                };
                if s.zone.wet.logged_turns & bit == 0 {
                    s.zone.wet.logged_turns |= bit;
                    godot_print!("[tide] turned ({word}) in {}", s.zone.zone_id);
                }
            }
            PropEvent::Hollow { turn, pos } => {
                use crate::nodes::hollow::Turn;
                let (bit, word) = match turn {
                    Turn::Warn => {
                        crate::nodes::audio::play_at(crate::logic::audio::ev::HOLLOW_TURN, pos);
                        (4, "chime")
                    }
                    Turn::Light => (8, "light"),
                    Turn::Heavy => (16, "heavy"),
                };
                if s.zone.felt.logged & bit == 0 {
                    s.zone.felt.logged |= bit;
                    godot_print!("[hollow] turned ({word}) in {}", s.zone.zone_id);
                }
            }
            PropEvent::Daylight { turn, pos } => {
                use crate::logic::audio::ev;
                use crate::nodes::daylight::Turn;
                let sound = match turn {
                    Turn::On => ev::LIGHT_ON,
                    Turn::Going => ev::LIGHT_GOING,
                    Turn::Woke => ev::LAMP_WAKE,
                    Turn::Out => ev::LAMP_OUT,
                    Turn::Capped => ev::LAMP_CAP,
                    Turn::Struck(_) => return,
                };
                crate::nodes::audio::play_at(sound, pos);
                if turn == Turn::Woke && s.zone.woken.insert((pos.x as i32, pos.y as i32)) {
                    s.quests.push(crate::logic::quests::QuestEvent::Discover {
                        what: crate::logic::quests::data::DiscoverWhat::Lamp,
                        zone: s.zone.zone_id.clone(),
                    });
                }
                // (Once per zone visit and kind: smoke tests watch for them.)
                if s.zone.lit.insert(sound) {
                    godot_print!("[light] {sound} in {}", s.zone.zone_id);
                }
            }
            PropEvent::LampStruck { id, pos } => {
                crate::nodes::audio::play_at(crate::logic::audio::ev::LAMP_CAP, pos);
                self.deeds_cone(&id);
                s.send(ClientMsg::Event(GameEvent::HazardTriggered { id }));
            }
            PropEvent::SoundingUsed { pos } => {
                self.sounding_open(s, pos);
            }
            PropEvent::TrialGateUsed { .. } => self.trials_gate_menu(s),
            PropEvent::TrialBellUsed { .. } => self.trials_bell_menu(s),
            PropEvent::LodgeUsed { obj, .. } => self.lodging_prop(s, obj),
            PropEvent::Scald { damage, pos } => {
                // Scalded: knocked up and away from the column's centre.
                let feet = s.player.bind().feet();
                let from_x = if (feet.x - pos.x).abs() < 1.0 {
                    pos.x - 1.0
                } else {
                    pos.x
                };
                // A meal's heat ward (`game/professions.rs`).
                let damage = s.prof.buffs.warded(damage).max(1);
                // Scalding steam burns (`statuses.json` `enemy_sources.steam_vent`).
                if self.combat_damage_player_knock(s, damage, from_x, None, 1.4) {
                    self.kit_hurt_by(s, "steam_vent", damage);
                }
            }
            PropEvent::ChestOpened { id, pos } => {
                godot_print!("[zone] chest opened: {id}");
                self.chest_loot(s, pos);
                s.quests.push(crate::logic::quests::QuestEvent::Chest);
                s.zone
                    .events
                    .signals()
                    .chest_opened()
                    .emit(&GString::from(&id), gv(pos));
            }
            PropEvent::MerchantTalk { pos } => {
                // Pell has a face now: the stall opens from the dialogue.
                self.quests_station(s, crate::logic::quests::data::OpenScreen::Shop);
                s.zone.events.signals().merchant_interact().emit(gv(pos));
            }
            PropEvent::StationUse { station, .. } => {
                use crate::logic::quests::data::OpenScreen;
                let screen = match station {
                    crate::logic::zone::Station::Forge => OpenScreen::Forge,
                    crate::logic::zone::Station::Stash => OpenScreen::Stash,
                    crate::logic::zone::Station::Board => OpenScreen::Board,
                    crate::logic::zone::Station::Mirror => {
                        godot_print!("[wardrobe] mirror used");
                        crate::nodes::audio::play(crate::logic::audio::ev::MIRROR_SHIMMER);
                        self.open_dressing(false);
                        return;
                    }
                    st @ (crate::logic::zone::Station::Market
                    | crate::logic::zone::Station::Chest) => {
                        self.open_station(s, st.into());
                        return;
                    }
                };
                if screen == OpenScreen::Forge {
                    Self::cosmetic_craft_pose(s);
                }
                self.quests_station(s, screen);
            }
            PropEvent::ReadSign(text) => {
                crate::logic::deeds::notes::thing("small_print", &s.zone.zone_id);
                crate::nodes::speech::say_as("sign", &text, crate::nodes::speech::Priority::Talk);
                let feet = s.player.bind().feet();
                let lines: Vec<(String, bool)> =
                    text.lines().map(|l| (l.to_owned(), false)).collect();
                let root = s.zone.show_overlay(panel_box(&lines, 320.0, true));
                s.zone.overlay = Some(Overlay::Sign(root, feet));
            }
            PropEvent::GateOpened { id } => {
                // (Our own simulation has said so, but of a boss's gate and a trial's.)
                let waits = |p: &ZoneProps| p.is_boss_gate(&id) || p.is_trial_gate(&id);
                if s.online() || s.zone.props.as_ref().is_some_and(waits) {
                    godot_print!("[zone] gate opened: {id}");
                }
                let at = s.zone.props.as_ref().and_then(|p| p.pos_of(&id));
                crate::nodes::captions::tell("a gate opens", at, crate::logic::sounds::Rank::Small);
                if s.zone.props.as_ref().is_some_and(|p| p.is_boss_gate(&id)) {
                    // Driven by the boss fight (`game/encounter.rs`), not a one-off.
                    return;
                }
                let x = crate::logic::skills::skills().xp.gate;
                self.skills_flat(s, crate::logic::skills::xp::ids::WAYFARING, x);
            }
            PropEvent::LeverPulled { id } => {
                godot_print!("[zone] lever pulled: {id}");
                let at = s.zone.props.as_ref().and_then(|p| p.pos_of(&id));
                let small = crate::logic::sounds::Rank::Small;
                crate::nodes::captions::tell("a lever clunks", at, small);
                self.on_discovery(s, Discovery::Lever, &id);
                self.share_prop(s, id);
            }
            PropEvent::Broken { .. } => {
                let x = crate::logic::skills::skills().xp.breakable;
                s.own_trainer().gleaned(x);
                s.quests.push(crate::logic::quests::QuestEvent::Break);
            }
            PropEvent::Hazard { damage, from_x } => {
                let damage = s.prof.buffs.warded(damage).max(1);
                // Same victim-authoritative path as enemy hits (defence, downed/death, events).
                self.combat_damage_player(s, damage, from_x, None);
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

    /// The light, the air and the scenery of a view with this middle. (`scenery`: it moves along too; its
    /// drift goes by the wall clock.)
    pub(super) fn look_from(&mut self, s: &mut Session, view: Vector2, dt: f32, scenery: bool) {
        self.tick_weather(s, dt);
        self.tick_lighting(s, view, dt);
        let tint = s.zone.lighting.backdrop_tint();
        if let Some(b) = &mut s.zone.backdrop {
            if scenery {
                b.follow(view);
            }
            b.set_tint(tint);
            let (haze, time) = s.zone.lighting.haze();
            b.set_haze(haze, time);
        }
    }

    /// Lights for this frame: every player's lantern (local and remote), the boss, and the
    /// boss-phase mood; then the rig assigns its light pool (see `nodes/lighting.rs`).
    fn tick_lighting(&mut self, s: &mut Session, view: Vector2, dt: f32) {
        use crate::logic::atmosphere::Clear;
        use crate::nodes::display::part;
        /// Half of a person.
        const BODY: V2 = V2::new(9.0, 17.0);
        // Lantern Trials: the lantern and the altar; the gloom darkens the crossing.
        let (trial_lights, gloam) = Self::trials_lights(s);
        let (haul_lights, dead) = Self::haul_lights(s);
        let gloam = gloam || dead;
        let lamp_lights = Self::lamps_lights(s);
        let lodge_lights = Self::lodging_lights(s);
        let giant_lights = Self::giant_lights(s);
        let afterlight = self.afterlight_lights(s);
        let lodge_mood = s.lodging.mood();
        let beacon = Self::wev_light(s);
        let zoom = s.combat.camera.get_zoom().x;
        // (The water stands as it was drawn last, also while the world stands still.)
        let (clock, flood) = (s.zone.clock, self.enc_boss_flood(s));
        let props = s.zone.props.as_ref();
        let l = &mut s.zone.lighting;
        l.whole = zoom < 0.99;
        l.begin(|id| props.is_some_and(|p| p.is_done(id)));
        l.walls.extend(s.zone.secrets.solid());
        // (What a photo hides is as solid as any rock.)
        l.walls.extend(l.veil.is_some().then_some(1.0));
        l.waters
            .extend(props.into_iter().flat_map(|p| p.surfaces(clock, flood)));
        l.seen.extend(s.rpg.pickups.iter().map(|p| p.body.pos));
        l.seen.extend(s.quests.light_spots());
        for shot in s.enc.shots.iter() {
            let p = &shot.p;
            l.seen.push(p.pos);
            // (Those still hanging in the air as well.)
            let room = 34.0 + p.size.x.max(p.size.y) * 0.5;
            l.clear.push(Clear::aloft(p.pos, p.size * 0.5, room));
        }
        for t in (trial_lights.into_iter().chain(lodge_lights))
            .chain(giant_lights)
            .chain(haul_lights)
            .chain(lamp_lights)
            .chain(afterlight)
            .chain(beacon)
        {
            l.push(t);
        }
        if let Some(d) = props.and_then(ZoneProps::daylight) {
            d.sources().for_each(|t| l.push(t));
        }
        if let Some(m) = &s.zone.morning {
            m.sources().for_each(|t| l.push(t));
        }
        {
            let p = s.player.bind();
            let mut lamp = lighting::lantern(gv(p.feet()), 0.0);
            if !p.alive() {
                lamp.energy *= 0.45;
            }
            l.push(lamp);
            l.bodies.push((p.feet(), p.velocity()));
            l.clear
                .push(Clear::new(p.feet() - V2::new(0.0, 16.0), BODY, 46.0));
        }
        // (A photo may be without the others, or without one's own companion.)
        let left_out = crate::nodes::display::mask();
        let others = left_out & part::OTHERS == 0;
        for (id, r) in s.remotes.iter().filter(|_| others) {
            let r = r.bind();
            l.push(lighting::lantern(gv(r.feet()), id.0 as f32 * 3.7));
            l.bodies.push((r.feet(), V2::ZERO));
            l.clear
                .push(Clear::new(r.feet() - V2::new(0.0, 16.0), BODY, 40.0));
        }
        // Glowing companions (cosmetic) carry a small light of their own colour.
        let own = s.player.bind().companion_light();
        let pets = own.filter(|_| left_out & part::PET == 0).into_iter().chain(
            s.remotes
                .values()
                .filter(|_| others)
                .filter_map(|r| r.bind().companion_light()),
        );
        for (pos, color, k) in pets {
            // (A lamplight perk: the light reaches farther.)
            let size = if k > 1.2 {
                lighting::LightSize::Medium
            } else {
                lighting::LightSize::Small
            };
            l.push(lighting::Source::new(gv(pos), color, 0.4 * k.min(1.8), size).halo(0.2));
        }
        // NPCs carry a small warm lamp, so the people you talk to read in the dark.
        for p in s.quests.light_spots() {
            l.clear.push(Clear::new(p - V2::new(0.0, 16.0), BODY, 36.0));
            l.push(
                lighting::Source::new(
                    gv(p + V2::new(0.0, -16.0)),
                    Color::from_rgba(1.0, 0.85, 0.6, 1.0),
                    0.45,
                    lighting::LightSize::Small,
                )
                .halo(0.1),
            );
        }
        // Light pops from combat effects (hits, kills, heals).
        for f in s.combat.fx.bind().light_pops() {
            l.push(
                lighting::Source::new(f.pos, f.color, f.strength(), lighting::LightSize::Medium)
                    .tier(1)
                    .halo(0.25),
            );
        }
        // Projectiles glow (enemy fire warm, deflected shots green).
        for (pos, friendly) in s.enc.shots.glows() {
            let color = if friendly {
                Color::from_rgba(0.6, 1.0, 0.7, 1.0)
            } else {
                Color::from_rgba(1.0, 0.55, 0.3, 1.0)
            };
            l.push(
                lighting::Source::new(gv(pos), color, 0.6, lighting::LightSize::Small).halo(0.15),
            );
        }
        let mut mood = Mood::Calm;
        for e in s.enemies.values() {
            let e = e.bind();
            if !e.alive() {
                continue;
            }
            let b = e.brain();
            // (Nothing gives away one that hides.)
            if b.shows_itself() {
                let body = e.hurtbox();
                l.bodies.push((e.feet(), V2::ZERO));
                let room = body.size.x.max(body.size.y) * 0.5 + 32.0;
                let half = body.size * 0.5;
                // (The place of its "!", before there is one: a shape in front takes its time to go.)
                let [x, y] = b.warn_at();
                l.seen.push(e.feet() + V2::new(x, y - 16.0));
                l.clear.push(if b.def.flies() {
                    Clear::aloft(body.pos + half, half, room)
                } else {
                    Clear::new(body.pos + half, half, room)
                });
            }
            if e.is_boss() {
                use crate::logic::enemy_ai::{beacon, keeper, scales};
                use lighting::BossLight;
                let light = match b.def.ai.boss.style.as_str() {
                    "wraith" => BossLight::Kiln,
                    "beacon" => BossLight::Beacon,
                    "scales" => BossLight::Scales,
                    "keeper" => BossLight::NightLight,
                    _ => BossLight::Lantern,
                };
                if b.fight_active() {
                    mood = Mood::Boss {
                        phase: b.phase,
                        light,
                    };
                }
                let lime = Color::from_rgba(0.88, 1.0, 0.5, 1.0);
                let (color, energy) = match light {
                    BossLight::Kiln => (Color::from_rgba(1.0, 0.5, 0.2, 1.0), 0.75),
                    BossLight::Lantern => (Color::from_rgba(1.0, 0.85, 0.55, 1.0), 0.5),
                    // Dormant it still burns: that is the lure.
                    BossLight::Beacon if beacon::lamp_open(b) => (lime, 1.15),
                    BossLight::Beacon => (lime, 0.7 + 0.08 * f32::from(b.phase)),
                    // Its eye: shut asleep, wide open while the arena is tipped.
                    // A night-light in its ribs: a glimmer through the sheet until that is off, or parted.
                    BossLight::NightLight => {
                        let k = match b.phase {
                            0 => 0.2,
                            _ if keeper::tangled(b) => 1.15,
                            3 => 0.95,
                            p => 0.3 + 0.1 * f32::from(p),
                        };
                        (Color::from_rgba(1.0, 0.9, 0.62, 1.0), k)
                    }
                    BossLight::Scales => {
                        let k = match b.phase {
                            0 => 0.25,
                            _ if scales::eye_open(b) => 1.1,
                            p => 0.6 + 0.06 * f32::from(p),
                        };
                        (Color::from_rgba(1.0, 0.97, 0.86, 1.0), k)
                    }
                };
                // The Falselight's light is its lamp, not its body.
                let at = match light {
                    BossLight::Beacon => beacon::lamp(b, e.feet()),
                    BossLight::Scales => scales::eye(b, e.feet()),
                    BossLight::NightLight => keeper::light(b, e.feet()),
                    _ => e.center(),
                };
                l.push(
                    lighting::Source::new(gv(at), color, energy, lighting::LightSize::Large)
                        .flicker(if light == BossLight::Kiln { 0.1 } else { 0.04 })
                        .tier(1),
                );
                // (Nothing stands before its beam, nor before the sign of it.)
                if let Some(beam) = e.beam() {
                    let along = (0..=16).map(|i| beam.origin.lerp(beam.end, i as f32 / 16.0));
                    l.seen.extend(along);
                }
                // Its beam lights what it sweeps over.
                if let Some(beam) = e.beam().filter(|b| b.live) {
                    let mid = beam.origin.lerp(beam.end, 0.55);
                    for (p, k) in [(beam.end, 1.1), (mid, 0.7)] {
                        l.push(
                            lighting::Source::new(gv(p), lime, k, lighting::LightSize::Medium)
                                .tier(1)
                                .halo(0.3),
                        );
                    }
                }
            } else if matches!(e.kind_key(), "wicklure" | "knelljelly") {
                l.push(Self::drowned_light(&e));
            } else if e.kind_key() == "cinderpot" {
                l.push(
                    lighting::Source::new(
                        gv(e.center()),
                        Color::from_rgba(1.0, 0.55, 0.25, 1.0),
                        0.5,
                        lighting::LightSize::Small,
                    )
                    .flicker(0.08),
                );
            }
        }
        // Resource nodes and stations (`game/professions.rs`).
        s.prof.push_lights(l);
        s.quests.push_lights(l);
        if gloam && mood == Mood::Calm {
            mood = Mood::Gloam;
        }
        if let Some(m) = lodge_mood {
            mood = Mood::Lodge(m);
        }
        l.set_mood(mood);
        let props = s.zone.props.as_ref();
        l.update(view, dt, |i| props.is_some_and(|p| p.lit(i)));
    }

    /// Drowned lights: the lure on its post, the bell as it swells.
    pub(super) fn drowned_light(e: &crate::nodes::enemy::EnemyNode) -> lighting::Source {
        let k = if e.brain().winding_up() { 0.9 } else { 0.5 };
        lighting::Source::new(
            gv(e.center()),
            Color::from_rgba(0.88, 1.0, 0.5, 1.0),
            k,
            lighting::LightSize::Small,
        )
        .flicker(0.05)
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
        let mut cam = Some(s.combat.camera.clone().upcast::<godot::classes::Camera2D>());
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
                    banners::hush();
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
            banners::hush();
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
            self.open_shrine_menu(s, true);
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

/// A zone's name for lists (party rows, travel): a lodging is "<owner>'s Lodging".
pub(super) fn zone_label(s: &Session, zone: &str) -> String {
    if let Some(o) = crate::logic::lodging::owner_of(zone) {
        return match super::lodging::owner_name(s, o) {
            Some(name) => format!("{name}'s Lodging"),
            None => "a Lodging".to_owned(),
        };
    }
    if coop_sim::giant::is_landing(zone) {
        return "the Lowest Landing".to_owned();
    }
    if coop_sim::haul::is_road(zone) {
        return "the Dead Mile".to_owned();
    }
    s.zone
        .world
        .zone(zone)
        .map_or_else(|| zone.to_owned(), |z| z.name.clone())
}

/// "Travel to <ally> (<zone name>)" entries: party members currently in other zones.
/// Party members in other zones (label, zone, who), for the Sounding's well menu.
pub(super) fn ally_targets_pub(s: &Session, mine: u16) -> Vec<(String, String, PlayerId)> {
    ally_targets(s, mine)
}

fn ally_targets(s: &Session, mine: u16) -> Vec<(String, String, PlayerId)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (id, m) in &s.zone.party {
        if Some(*id) == s.my_id {
            continue;
        }
        let z = &m.zone;
        let name = s
            .zone
            .world
            .zone(z)
            .map(|d| way::beside(d, mine))
            .or_else(|| crate::logic::sounding::RoomId::parse(z).map(|r| r.name()))
            .or_else(|| crate::logic::lodging::is_lodge(z).then(|| zone_label(s, z)))
            .or_else(|| {
                let room = coop_sim::giant::is_landing(z) || coop_sim::haul::is_road(z);
                room.then(|| zone_label(s, z))
            });
        if *z != s.zone.zone_id
            && let Some(name) = name
            && seen.insert((m.name.clone(), z.clone()))
        {
            out.push((format!("Travel to {} ({name})", m.name), z.clone(), *id));
        }
    }
    out
}

/// The route bot in a zone with water, hollows or daylight (`--route-planned`: in any): to the exit's arrival
/// point (over a lever, if a gate it opens bars the way) as the pilot would go, riding the tides and
/// waiting for a hollow's turn. `None`: not such a zone, or
/// already at the exit (the simple walk does the last steps).
fn planned_route_input(s: &mut Session, dt: f32) -> Option<MoveInput> {
    use crate::logic::pilot::{Keys, Order, Pilot, Skill, View, nav::Nav};
    let world = s.zone.world.clone();
    let zone = world.zone(&s.zone.zone_id)?;
    let plan = s.zone.route.as_ref()?.plan_all;
    let props = s
        .zone
        .props
        .as_ref()
        .filter(|p| plan || p.has_water() || p.has_hollows() || p.daylight().is_some())?;
    let closed = props.closed_gate_cells();
    let (feet, vel, on_floor, swimming, facing, params) = {
        let p = s.player.bind();
        let mut params = p.controller().params;
        params.air_jumps = 0;
        params.wall_jump = false;
        (
            p.feet(),
            p.velocity(),
            p.on_floor(),
            p.swimming(),
            p.facing(),
            params,
        )
    };
    let (time, clock) = (s.time, s.zone.clock);
    let r = s.zone.route.as_mut()?;
    let exit = r.exits.get(r.next).and_then(|d| zone.exit(*d))?;
    // (One falls in from an exit overhead: the way back starts on the floor under it.)
    let (x, mut y) = (
        (exit.arrival.x / 16.0) as i32,
        (exit.arrival.y / 16.0) as i32 - 1,
    );
    while y + 1 < zone.height && !zone.standable(x, y + 1) {
        y += 1;
    }
    let goal = V2::new(exit.arrival.x, (y + 1) as f32 * 16.0);
    if (feet - goal).length() < 20.0 || feet.y < goal.y && exit.side == Side::Top {
        return None;
    }
    if r.planned
        .as_ref()
        .is_none_or(|p| p.zone != zone.id || p.closed != closed)
    {
        r.planned = Some(Box::new(PlannedRoute {
            zone: zone.id.clone(),
            nav: Nav::new(zone, params, &closed),
            closed,
            pilot: Pilot::new(Skill::GOOD, 5, params),
            lever: None,
            looked: false,
            held: Keys::default(),
        }));
    }
    let p = r.planned.as_mut()?;
    if !p.looked && on_floor {
        p.looked = true;
        if !p.nav.reaches(feet, goal) {
            p.lever = props.levers_left().find(|l| p.nav.reaches(feet, *l));
            godot_print!(
                "[zone] route bot: {} needs a lever first: {:?}",
                zone.id,
                p.lever
            );
        }
    }
    let view = View {
        t: time,
        dt,
        clock,
        feet,
        vel,
        on_floor,
        swimming,
        facing,
        hp: 1,
        max_hp: 1,
        alive: true,
        reach: 30.0,
        ..Default::default()
    };
    let order = Order {
        go: Some((p.lever.unwrap_or(goal), 8.0)),
        ..Default::default()
    };
    if let Some(d) = props.daylight() {
        p.nav.see_lamps(&d.day);
    }
    p.pilot.debug = plan;
    let k = p.pilot.tick(&view, &mut p.nav, &order);
    for n in std::mem::take(&mut p.pilot.notes) {
        godot_print!("[zone] route bot: {n}");
    }
    let was = std::mem::replace(&mut p.held, k);
    r.t += dt;
    Some(MoveInput {
        x: f32::from(i8::from(k.right) - i8::from(k.left)),
        up: false,
        down: k.down,
        jump_pressed: k.jump && !was.jump,
        jump_held: k.jump,
        dash_pressed: k.dash && !was.dash,
        // (A swing at a wall throws one back: not on a way of close jumps.)
        attack_pressed: !plan && (r.t % 0.5) < dt,
        attack_held: false,
        ..MoveInput::default()
    })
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
    // (The world is shared: no per-frame copy of the zone.)
    let world = s.zone.world.clone();
    let zone = world.zone(&s.zone.zone_id);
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
        attack_held: false,
        ..MoveInput::default()
    }
}

/// The foe of one of the zone's spawners, as `kind` (its own, or a rare one standing in for it).
pub(super) fn spawner_enemy(
    zone: &ZoneDef,
    root: &mut Gd<Node2D>,
    level: u16,
    id: EntityId,
    kind: u16,
    spawn: &crate::logic::zone::EnemySpawn,
    home: V2,
) -> Gd<EnemyNode> {
    let mut e = EnemyNode::new_alloc();
    root.add_child(&e);
    let info = SpawnInfo::of(zone, spawn, kind, home, level);
    e.bind_mut().setup(id, kind, home, info);
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::enemy_ai::{EnemyBrain, enemy_def};

    /// The Falselight's helpers strike at less than half their usual strength, the Caretaker's at three
    /// fifths; everybody else's foes, those kinds out in their own zones too, at all of it.
    #[test]
    fn only_some_bosses_helpers_are_lighter() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        let w = crate::logic::world::WorldDef::load_dir(&dir).unwrap();
        for z in w.zones.values() {
            let want = match z.id.as_str() {
                "false_harbour" => 45,
                "last_shutter" => 60,
                _ => 100,
            };
            let spawn = crate::logic::zone::EnemySpawn {
                summon: true,
                ..crate::logic::zone::EnemySpawn::new("inkcuttle")
            };
            let info = SpawnInfo::of(z, &spawn, 1, V2::ZERO, 1);
            assert_eq!(info.harm_pct, want, "{}", z.id);
        }
        let kind = enemy_kind_id("inkcuttle").unwrap();
        let mut b = EnemyBrain::new(enemy_def(kind), V2::ZERO, 58);
        let full = b.scale_damage(6);
        b.harm_pct = 45;
        assert_eq!(b.scale_damage(6), full * 45 / 100);
        assert_eq!(b.scale_damage(0), 0, "harmless stays harmless");
        // Called up again it is still a helper.
        b.make_summon_only();
        b.activate(V2::ZERO);
        assert_eq!(b.harm_pct, 45);
    }
}
