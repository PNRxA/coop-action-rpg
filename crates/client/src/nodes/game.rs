//! `Game`: root node of the main scene. Owns the screens (menu, character creator, play session),
//! the saved character, and the network session, and drives everything once per physics tick.
//!
//! The play loop is deliberately single-threaded: network events are drained from a channel at
//! the start of each tick, so no Godot object is touched off the main thread.
//!
//! Shared combat and game feel live in the child module `game/combat.rs` (hooks `combat_*`).

mod access_page;
mod afterlight;
mod answer;
mod assist;
mod bag_test;
mod bestiary;
mod broken;
mod combat;
mod companions;
mod companions_tab;
mod contrast;
mod coop;
mod coop_event;
mod coop_trade;
mod custody;
mod dev;
mod encounter;
mod feel;
mod kit;
mod kit_menu;
mod lamp_strip;
mod lamps;
mod lamps_bot;
mod local;
mod lodging;
mod lodging_edit;
mod lodging_test;
mod market;
mod settings;

mod challenges;
mod characters;
mod charts;
mod charts_page;
mod cosmetics_play;
mod cosmetics_test;
mod creator;
mod deeds;
mod dressing;
mod duel;
mod duel_bot;
mod duel_ui;
mod dusk;
mod econ;
mod econ_selftest;
mod foe_physics;
mod frontend;
mod frontend_selftest;
mod giant;
mod giant_bot;
mod giant_pay;
mod haul;
mod haul_bot;
mod haul_pay;
mod hints;
mod host_window;
mod interact;
mod joining;
mod magic;
mod menus;
mod mini_play;
mod minis;
mod monkey;
mod music;
mod music_book;
mod music_found;
mod music_test;
mod named;
mod named_gear_page;
mod online;
mod pause;
mod photo;
mod photo_page;
mod pilot;
mod pilot_mini;
mod pilot_ranged;
mod pilot_story;
mod play_menu;
mod prof_station;
mod prof_test;
mod professions;
mod quest_log;
mod quest_selftest;
mod quests;
mod ranged;
mod rares;
mod rpg;
mod selftest;
mod signs;
mod skills;
mod skills_menu;
mod social;
mod sounding;
mod stash_test;
mod station;
mod stuck;
mod trade_window;
mod travel;
mod trials;
mod ui_tour;
mod weather;
mod world_page;

use std::collections::BTreeMap;
use std::path::PathBuf;

use coop_protocol::{
    Appearance, EntityId, EquipSlot, GameEvent, PROTOCOL_VERSION, PartRef, PlayerId, PlayerInfo,
    ServerMsg, Slot, normalize_player_name, normalize_world_code,
};
use godot::classes::{
    CanvasLayer, Control, INode, Input, Label, LineEdit, Node2D, Os, ProjectSettings,
};

use super::hud::NetLine;
use godot::prelude::*;

use super::appearance_rig::{AppearanceRig, variant_count};
use super::enemy::EnemyNode;
use super::fx;
use super::now_secs;
use super::player::PlayerAvatar;
use super::remote_player::RemotePlayer;
use crate::logic::character::Character;
use crate::logic::items::equip_slot_name;
use crate::logic::level::Level;
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::online::{Route, Target, Trip};
use crate::logic::options::LaunchOptions;
use crate::logic::paperdoll::{DYES, SKIN_TONES};
use crate::logic::perf::{self, Sys};
use crate::logic::world_page::code_of;
use crate::net::{NetClient, NetEvent};

const STATE_RATE: f32 = 1.0 / 20.0;
const DEFAULT_SERVER: &str = "ws://127.0.0.1:7777";

/// One play session (solo or online). Lives only while playing.
struct Session {
    world_root: Gd<Node2D>,
    level: Level,
    player: Gd<PlayerAvatar>,
    enemies: BTreeMap<EntityId, Gd<EnemyNode>>,
    remotes: BTreeMap<PlayerId, Gd<RemotePlayer>>,
    net: Option<NetClient>,
    /// How we got to the server, and why we are not there any more (`game/online.rs`).
    online: online::Here,
    world_code: String,
    /// What was typed to get here, with the password if there was one (`code#password`): for
    /// joining again. Never shown or logged; that is `world_code`.
    world_typed: String,
    /// What the server said before the session was there (its welcome; `game/joining.rs`).
    heard: Vec<NetEvent>,
    /// Messages that stopped the game and were skipped (`game/broken.rs`).
    skipped: u32,
    my_id: Option<PlayerId>,
    /// The server lets us use the developer tools in this world.
    dev_let: bool,
    /// The zone's simulation, when there is no server to run it (`game/local.rs`).
    local: local::Local,
    /// Emote wheel, bubbles, chat, profiles, inspect (see `game/social.rs`).
    social: social::SocialSession,
    sent_appearance: Appearance,
    state_timer: f32,
    log_timer: f32,
    time: f32,
    rng: Rng,
    combat: combat::Combat,
    /// Enemy projectiles, elites, the boss fight (see `game/encounter.rs`).
    enc: encounter::Encounter,
    /// What mini-bosses do to our player (`game/minis`).
    minis: minis::Minis,
    rpg: rpg::RpgSession,
    /// Current zone, exits, props, world map, party presence (see `game/travel.rs`).
    zone: travel::ZoneFlow,
    /// Kindle, abilities, relics, statuses (see `game/kit.rs`).
    kit: kit::KitSession,
    /// Bow, arbalest, sling: aiming, quiver, every shot in the air (see `game/ranged.rs`).
    ranged: ranged::RangedSession,
    magic: magic::MagicSession,
    /// Named gear at work (`game/named.rs`).
    named: named::NamedSession,
    /// How dark the world is, in play (see `game/dusk.rs`).
    dusk: dusk::DuskSession,
    /// Skill XP, toasts, sprint / zone haste, auras (see `game/skills.rs`).
    skills: skills::SkillSession,
    /// NPCs, dialogue, quests, the quest tracker (see `game/quests.rs`).
    quests: quests::QuestSession,
    /// Resource nodes, gathering checks, meal / coating buffs (see `game/professions.rs`).
    prof: professions::ProfSession,
    /// Treasure charts: the one in hand, friends', digging (see `game/charts.rs`).
    charts: charts::ChartSession,
    /// Party markers, pings, travel to player, trading, world events (see `game/coop.rs`).
    coop: coop::CoopSession,
    /// The one thing Up acts on this tick (`game/interact.rs`, `logic::interact`).
    interact: crate::logic::interact::Verdict,
    /// Whether a press of Up means "use" or was aim.
    interact_up: crate::logic::interact::UpPress,
    /// The Sounding, the endgame (see `game/sounding.rs`).
    sounding: sounding::SoundingSession,
    /// Lantern Trials, the co-op challenge rooms (see `game/trials.rs`).
    trials: trials::TrialSession,
    /// Old Fathom, the giant at its landing (see `game/giant.rs`).
    giant: giant::GiantSession,
    haul: haul::HaulSession,
    /// Lamps of one's own (see `game/lamps.rs`).
    lamps: lamps::LampSession,
    /// The afterlight before a boss's hall (see `game/afterlight.rs`).
    afterlight: afterlight::AfterlightSession,
    /// Taps in place of holds, running on (`logic::hands`).
    hands: crate::logic::hands::Hands,
    /// Instruments: ours, others', the shared beat, tunes (see `game/music.rs`).
    music: music::MusicSession,
    /// Lodgings, every character's own room (see `game/lodging.rs`).
    lodging: lodging::LodgingSession,
    /// Bonding, perks, petting (see `game/companions.rs`).
    companions: companions::CompanionSession,
    /// What the server keeps: our name there, goods in its custody (see `game/custody.rs`).
    store: custody::StoreSession,
}

impl Session {
    /// The way we came, to go it again. (`None`: solo.)
    fn trip(&self) -> Option<Trip> {
        Some(Trip {
            target: self.online.target.clone()?,
            world: self.world_typed.clone(),
            told: self.online.told,
            hide: self.online.hide,
        })
    }

    fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        godot_print!("[game] {msg}");
        self.rpg.hud.message(&msg);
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
    /// Title / character select / play menu (see `game/frontend.rs`).
    fe: frontend::FrontState,
    /// Pause / system menu (see `game/pause.rs`).
    pause: Option<pause::PauseMenu>,
    /// Settings screen (see `game/settings.rs`).
    settings: settings::SettingsState,
    /// Scripted front-end flow test (`--frontend-test`, see `game/frontend_selftest.rs`).
    fe_test: Option<frontend_selftest::FrontTest>,
    /// Pause menu "Reconnect": the world to join again once the session ended.
    reconnect: Option<Trip>,
    /// Our own server and the tunnels of friends (see `game/online.rs`).
    online: online::Online,
    /// Soak test driver (`--monkey`, see `game/monkey.rs`).
    monkey: Option<monkey::MonkeyRun>,
    /// Physics frame on which a screen closed on a key press (other screens ignore that press).
    keys_used_frame: u64,
    /// Why the last server refused us (shown on the connect screen once the session ended).
    /// `true`: over the password, so the world field is where to go on.
    net_refusal: Option<(String, Option<online::Failed>)>,
    /// The player goes into a world this dark knowingly (`game/dusk.rs`), for this one join.
    dusk_agreed: Option<u8>,
    /// Why we may not change how dark the world is, as far as we know.
    dusk_no: Option<&'static str>,
    /// This player's private key, once read (`game/custody.rs`), and what to say about it.
    player_key: Option<coop_protocol::PlayerKey>,
    store_note: Option<String>,
    /// The human-like player bot (`--pilot`, see `game/pilot.rs`).
    pilot: Option<pilot::PilotRun>,
    /// The dressing room (see `game/dressing.rs`).
    dress: Option<dressing::Dressing>,
    /// Group photo, cosmetic unlocks in play (see `game/cosmetics_play.rs`).
    cos: cosmetics_play::CosPlay,
    /// `--contrast-shots` (see `game/contrast.rs`).
    contrast: contrast::ContrastTour,
    /// Another weather than the zone's own, for this run.
    weather: weather::Wanted,
    /// `--foe-physics` (see `game/foe_physics.rs`).
    foe_physics: Option<foe_physics::FoePhysics>,
    /// `--ui-tour`: every screen, checked and captured (see `game/ui_tour.rs`).
    tour: Option<ui_tour::UiTour>,
    /// Sound captions of the session (Settings -> Access).
    captions: Option<super::captions::Captions>,
    /// Signs for sounds at the edge of the view (Settings -> Access).
    sound_signs: Option<super::sound_signs::SoundSigns>,
    signs: signs::Signs,
    /// Onboarding hint cards and the Help screen (see `game/hints.rs`).
    hint: hints::HintState,
    /// Developer tools: the dev menu, the console, cheats (see `game/dev/`).
    dev: dev::DevState,
    /// Daily and weekly challenges (see `game/challenges.rs`).
    chal: challenges::ChalState,
    deeds: deeds::DeedState,
    /// Photo mode (see `game/photo.rs`).
    photo: photo::PhotoState,
}

#[godot_api]
impl INode for Game {
    fn ready(&mut self) {
        install_enemy_roster();
        install_kit_data();
        install_skill_data();
        install_quest_data();
        let args: Vec<String> = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .map(|s| s.to_string())
            .collect();
        self.opts = LaunchOptions::parse(&args);
        super::appearance_rig::set_layered(self.opts.layered_rig);
        install_cosmetics_data();
        let user_dir = ProjectSettings::singleton()
            .globalize_path("user://")
            .to_string();
        self.init_profiles(PathBuf::from(user_dir.clone()));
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

        super::prefs::load();
        // The world view, letterbox and UI scaling (`nodes/display.rs`).
        super::display::install(&mut self.base_mut().clone().upcast());
        let mut watcher = super::prefs::InputWatcher::new_alloc();
        watcher.set_name("InputWatcher");
        self.base_mut().add_child(&watcher);
        super::osk::install(&mut self.base_mut().clone().upcast());
        // Settings -> Access -> Read aloud.
        super::speech::install(&mut self.base_mut().clone().upcast());
        // Frame statistics, the perf harness and the F3 overlay (`nodes/perf.rs`).
        let mut probe = super::perf::PerfProbe::new_alloc();
        probe.set_name("PerfProbe");
        self.base_mut().add_child(&probe);
        // Play-testing: `--input-script=<file>` feeds real input events (smoke tooling).
        super::input_script::install(&mut self.base_mut().clone().upcast());
        // Soak testing: `--monkey=SECS` presses random inputs, then saves and quits.
        self.monkey_install();
        // Play-testing: `--pilot` plays through real key events like a person.
        self.pilot_install();
        // Play menu values remembered from last time (launch flags win).
        let play = super::prefs::get().play;
        if self.opts.connect.is_none() && !play.address.is_empty() {
            self.last_address = play.address;
        }
        if self.opts.world.is_none() && !play.world.is_empty() {
            self.last_world = play.world;
        }

        // Menus and the HUD draw above the zone banner / combat HUD layers (5, 6); hub
        // station screens use 20.
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(10);
        layer.set_name("UiLayer");
        self.base_mut().add_child(&layer);
        self.ui_layer = Some(layer);

        godot_print!(
            "[game] coop-action-rpg extension ready (protocol v{PROTOCOL_VERSION}); save: {}",
            self.save_path.display()
        );
        check_input_map();
        self.dev_install(PathBuf::from(user_dir));
        self.ui_tour_install();

        if self.opts.frontend_test {
            self.fe_test = Some(frontend_selftest::FrontTest::new());
            self.show_menu();
        } else if let Some(url) = self.opts.connect.clone() {
            let world = self.last_world.clone();
            self.begin_join(Trip::to_address(url, world));
        } else if self.online_launch() || self.foe_physics_start() {
        } else if self.opts.solo {
            self.start_session(None);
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
        } else if self.access_step_due() {
            self.show_access_step("continue");
        } else {
            self.show_menu();
        }
    }

    fn physics_process(&mut self, delta: f64) {
        let tick_t0 = std::time::Instant::now();
        let _tick = perf::span(Sys::Tick);
        self.physics_process_inner(delta);
        perf::tick_done(tick_t0);
    }

    fn exit_tree(&mut self) {
        self.challenges_quit();
        self.photo_quit();
        if let Some(mut s) = self.session.take() {
            self.photo_close(&mut s, crate::logic::photo::Why::Ended);
            self.duel_broken(&mut s);
            self.giant_leaves(&mut s);
            self.haul_leaves(&mut s);
            // (What a mini-boss still holds of ours comes back before we save.)
            self.minis_zone_reset(&mut s);
            self.lodging_session_ends(&mut s);
            self.bring_along_at_end(&mut s);
            self.session = Some(s);
        }
        self.save_character();
        self.econ_flush();
        // Every background save is on disk before the game goes.
        crate::logic::savefile::flush();
        self.online_quit();
        super::theme::release();
        super::display::release();
        super::zone_view::release();
        super::sheet_sprite::release();
        super::lighting::release();
        super::appearance_rig::release();
        super::companion::release();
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

/// Loads `res://data/enemies.json` into the enemy catalogue (the build's copy if missing/bad).
fn install_enemy_roster() {
    use crate::logic::enemy_ai::defs::{ENEMIES_PATH, install};
    if !godot::classes::FileAccess::file_exists(ENEMIES_PATH) {
        godot_warn!("{ENEMIES_PATH} missing; using the built-in enemy roster");
        return;
    }
    let text = godot::classes::FileAccess::get_file_as_string(ENEMIES_PATH).to_string();
    match install(&text) {
        Ok(()) => godot_print!(
            "[enemies] roster: {} kinds",
            crate::logic::enemy_ai::catalog().kinds.len()
        ),
        Err(e) => godot_warn!("{ENEMIES_PATH}: {e}; using the built-in roster"),
    }
}

/// Loads `res://data/{abilities,relics,statuses}.json` into the kit catalogue (the build's
/// copies if any is missing or broken).
fn install_kit_data() {
    use crate::logic::kit::data::{
        ABILITIES_EMBEDDED, ABILITIES_PATH, RELICS_EMBEDDED, RELICS_PATH, STATUSES_EMBEDDED,
        STATUSES_PATH, install,
    };
    let read = |path: &str, fallback: &'static str| -> String {
        if godot::classes::FileAccess::file_exists(path) {
            godot::classes::FileAccess::get_file_as_string(path).to_string()
        } else {
            godot_warn!("{path} missing; using the built-in copy");
            fallback.to_owned()
        }
    };
    let (a, r, s) = (
        read(ABILITIES_PATH, ABILITIES_EMBEDDED),
        read(RELICS_PATH, RELICS_EMBEDDED),
        read(STATUSES_PATH, STATUSES_EMBEDDED),
    );
    match install(&a, &r, &s) {
        Ok(()) => {
            let k = crate::logic::kit::kit();
            godot_print!(
                "[ability] kit data: {} abilities, {} relics, {} statuses",
                k.abilities.len(),
                k.relics.len(),
                k.statuses.len()
            );
        }
        Err(e) => godot_warn!("kit data: {e}; using the built-in copies"),
    }
}

/// Loads `res://data/cosmetics.json` into the cosmetics catalogue (the build's copy if
/// missing/bad).
fn install_cosmetics_data() {
    use crate::logic::cosmetic_catalog::{COSMETICS_PATH, install};
    if !godot::classes::FileAccess::file_exists(COSMETICS_PATH) {
        godot_warn!("{COSMETICS_PATH} missing; using the built-in copy");
        return;
    }
    let text = godot::classes::FileAccess::get_file_as_string(COSMETICS_PATH).to_string();
    match install(&text) {
        Ok(()) => godot_print!(
            "[cosmetics] catalogue: {} items",
            crate::logic::cosmetic_catalog::catalog().items.len()
        ),
        Err(e) => godot_warn!("{COSMETICS_PATH}: {e}; using the built-in copy"),
    }
}

/// Loads `res://data/skills.json` into the skill catalogue (the build's copy if missing/bad).
/// After the kit data: trees grant abilities.
fn install_skill_data() {
    use crate::logic::skills::data::{SKILLS_EMBEDDED, SKILLS_PATH, install};
    let text = if godot::classes::FileAccess::file_exists(SKILLS_PATH) {
        godot::classes::FileAccess::get_file_as_string(SKILLS_PATH).to_string()
    } else {
        godot_warn!("{SKILLS_PATH} missing; using the built-in copy");
        SKILLS_EMBEDDED.to_owned()
    };
    match install(&text) {
        Ok(()) => godot_print!(
            "[skills] data: {} skills",
            crate::logic::skills::skills().skills.len()
        ),
        Err(e) => godot_warn!("skills data: {e}; using the built-in copy"),
    }
}

thread_local! {
    /// `--perf-log`: session tick times (µs) since the last report, and when that was.
    static PERF: std::cell::RefCell<(Vec<u64>, f64)> = const { std::cell::RefCell::new((Vec::new(), 0.0)) };
}

/// `--perf-log`: every 5 s, the session tick's average / 99th percentile / worst time and what
/// was in the scene (profiling busy co-op scenes).
fn perf_sample(s: &Session, usec: u64) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let on = *ON.get_or_init(|| {
        Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .any(|a| *a == "--perf-log")
    });
    if !on {
        return;
    }
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        p.0.push(usec);
        if s.time as f64 - p.1 < 5.0 {
            return;
        }
        p.1 = s.time as f64;
        let mut v = std::mem::take(&mut p.0);
        v.sort_unstable();
        let n = v.len().max(1);
        let avg = v.iter().sum::<u64>() as f64 / n as f64 / 1000.0;
        let p99 = v[(n * 99 / 100).min(v.len().saturating_sub(1))] as f64 / 1000.0;
        let max = v.last().copied().unwrap_or(0) as f64 / 1000.0;
        let nodes = godot::classes::Performance::singleton()
            .get_monitor(godot::classes::performance::Monitor::OBJECT_NODE_COUNT);
        godot_print!(
            "[perf] t={:.0} ticks={n} avg={avg:.2}ms p99={p99:.2}ms max={max:.2}ms enemies={} remotes={} nodes={nodes}",
            s.time,
            s.enemies.len(),
            s.remotes.len()
        );
    });
}

thread_local! {
    /// `[net] traffic` log: seconds since the last line and the totals then.
    static TRAFFIC: std::cell::Cell<(f32, (u64, u64, u64, u64))> =
        const { std::cell::Cell::new((0.0, (0, 0, 0, 0))) };
}

/// Every 10 s online: bytes / messages per second received and sent over the last window
/// (bandwidth per client at different party sizes; see docs/COOP.md).
/// `--interp-log`: how smoothly each remote player moved on screen (every 5 s), with how far
/// away they are (the relay sends far players at 5 Hz).
fn interp_log(s: &mut Session, dt: f32) {
    thread_local! {
        static T: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    }
    local::watch_foes(s, dt);
    let t = T.with(|c| {
        let t = c.get() + dt;
        c.set(if t >= 5.0 { 0.0 } else { t });
        t
    });
    if t < 5.0 {
        return;
    }
    let silence = s.local.watch.silence(crate::nodes::now_secs());
    godot_print!(
        "[foes] in={} {} here, longest silence {silence:.2} s",
        s.zone.zone_id,
        s.enemies.len()
    );
    let me = s.player.bind().feet();
    for (id, r) in s.remotes.iter_mut() {
        let m = std::mem::take(&mut r.bind_mut().motion);
        let d = r.bind().feet() - me;
        godot_print!(
            "[interp] #{} dist={:.0},{:.0} far={} frames={} max={:.0}px/s jumps={} stalls={} delay={:.2}",
            id.0,
            d.x.abs(),
            d.y.abs(),
            d.x.abs() > 720.0 || d.y.abs() > 440.0,
            m.frames,
            m.max_speed,
            m.jumps,
            m.stalls,
            m.delay
        );
    }
}

fn traffic_log(s: &Session, dt: f32) {
    if s.net.is_none() {
        return;
    }
    TRAFFIC.with(|c| {
        let (mut t, last) = c.get();
        t += dt;
        if t < 10.0 {
            c.set((t, last));
            return;
        }
        let now = crate::net::traffic::totals();
        let rate = |a: u64, b: u64| (a - b) as f32 / t;
        godot_print!(
            "[net] traffic in={:.0}B/s out={:.0}B/s msgs_in={:.1}/s msgs_out={:.1}/s remotes={} enemies={}",
            rate(now.0, last.0),
            rate(now.1, last.1),
            rate(now.2, last.2),
            rate(now.3, last.3),
            s.remotes.len(),
            s.enemies.len()
        );
        c.set((0.0, now));
    });
}

/// Loads `res://data/{npcs,dialogue,quests}.json` (+ `skills.json` `quest_xp`) into the quest
/// catalogue (the build's copies if any is missing or broken).
fn install_quest_data() {
    use crate::logic::quests::data::{
        DIALOGUE_EMBEDDED, DIALOGUE_PATH, NPCS_EMBEDDED, NPCS_PATH, QUESTS_EMBEDDED, QUESTS_PATH,
        install,
    };
    use crate::logic::skills::data::{SKILLS_EMBEDDED, SKILLS_PATH};
    let read = |path: &str, fallback: &'static str| -> String {
        if godot::classes::FileAccess::file_exists(path) {
            godot::classes::FileAccess::get_file_as_string(path).to_string()
        } else {
            godot_warn!("{path} missing; using the built-in copy");
            fallback.to_owned()
        }
    };
    let (n, d, q, s) = (
        read(NPCS_PATH, NPCS_EMBEDDED),
        read(DIALOGUE_PATH, DIALOGUE_EMBEDDED),
        read(QUESTS_PATH, QUESTS_EMBEDDED),
        read(SKILLS_PATH, SKILLS_EMBEDDED),
    );
    match install(&n, &d, &q, &s) {
        Ok(()) => {
            let c = crate::logic::quests::quests();
            godot_print!(
                "[quest] data: {} npcs, {} dialogues, {} quests",
                c.npcs.len(),
                c.dialogues.len(),
                c.quests.len()
            );
        }
        Err(e) => godot_warn!("quest data: {e}; using the built-in copies"),
    }
}

/// Godot's built-in `ui_accept` / `ui_cancel` have no gamepad buttons, so a gamepad could move
/// through every menu (the D-pad is in `ui_up`/`ui_down`) but never press a button or back
/// out. Bottom face button = accept, right face button = back (on every device).
pub(super) fn ensure_pad_ui_actions() {
    use godot::classes::{InputEventJoypadButton, InputEventKey};
    use godot::global::{JoyButton, Key};
    let mut map = godot::classes::InputMap::singleton();
    // Menu / station tab switching: shoulder buttons, Page Up / Page Down.
    for (action, button, key) in [
        ("ui_tab_prev", JoyButton::LEFT_SHOULDER, Key::PAGEUP),
        ("ui_tab_next", JoyButton::RIGHT_SHOULDER, Key::PAGEDOWN),
    ] {
        if map.has_action(action) {
            continue;
        }
        map.add_action(action);
        let mut ev = InputEventJoypadButton::new_gd();
        ev.set_device(-1);
        ev.set_button_index(button);
        map.action_add_event(action, &ev);
        let mut k = InputEventKey::new_gd();
        k.set_keycode(key);
        map.action_add_event(action, &k);
    }
    for (action, button) in [("ui_accept", JoyButton::A), ("ui_cancel", JoyButton::B)] {
        if !map.has_action(action) {
            continue;
        }
        let has = map.action_get_events(action).iter_shared().any(|e| {
            e.try_cast::<InputEventJoypadButton>()
                .is_ok_and(|j| j.get_button_index() == button)
        });
        if !has {
            let mut ev = InputEventJoypadButton::new_gd();
            ev.set_device(-1);
            ev.set_button_index(button);
            map.action_add_event(action, &ev);
        }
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
    use super::hands::{just_pressed, pressed, still_pressed};
    MoveInput {
        x: Input::singleton().get_axis("move_left", "move_right"),
        up: pressed("move_up"),
        down: pressed("move_down"),
        jump_pressed: just_pressed("jump"),
        jump_held: still_pressed("jump"),
        dash_pressed: just_pressed("dash"),
        attack_pressed: just_pressed("attack"),
        attack_held: pressed("attack"),
        aim: pressed("aim"),
        stick: None,
    }
}

impl Game {
    /// Before anything asks for input: the ability modifier, and whether somebody is typing.
    fn hands_tick(&mut self, dt: f32) {
        let focus = self
            .base()
            .get_viewport()
            .and_then(|v| v.gui_get_focus_owner());
        super::hands::watch_typing(focus);
        let menu = self.menu_is_open() || self.pause_is_open();
        let free = !menu
            && self.session.as_ref().is_some_and(|s| {
                !s.social.captures_input()
                    && !s.quests.captures_input()
                    && !s.coop.captures_input()
                    && !s.zone.overlay_open()
                    // (Decorating uses gameplay actions.)
                    && (!s.lodging.captures_input() || s.lodging.edit.is_some())
                    && !s.music.captures_input()
                    && !self.prof_busy(s)
            });
        super::hands::tick(free, dt);
        let mouse = free && !self.dev_ui_open();
        if !mouse && let Some(s) = &mut self.session {
            s.ranged.cut_click();
        }
        // (A menu alone stops the clock: the session's own tick, which rests them too, doesn't run.)
        if !free && let Some(s) = &mut self.session {
            s.hands.rest();
        }
    }

    /// Something has the input that a weapon would act on.
    fn weapon_captured(&self, s: &Session) -> bool {
        self.menu_is_open()
            || s.social.captures_input()
            || s.quests.captures_input()
            || s.coop.captures_input()
            || s.lodging.captures_input()
            || s.zone.overlay_open()
            || self.prof_busy(s)
    }

    /// The mouse is the weapon's: not a bot's game, not a click on a developer tool, which leaves
    /// the game running, nor during a fade.
    fn mouse_free(&self, s: &Session) -> bool {
        !self.opts.bot && !self.dev_ui_open() && !s.zone.fade_active()
    }

    /// The player's own input, through the options for taps in place of holds.
    fn hands_input(&mut self, s: &mut Session, dt: f32) -> MoveInput {
        let run = f32::from(s.hands.running());
        let (body, feet) = {
            let p = s.player.bind();
            let c = p.controller();
            let ranged = s.ranged.state();
            let ahead = crate::logic::math::Rect::from_feet(
                p.feet() + V2::new(run * 16.0, 0.0),
                26.0,
                26.0,
            );
            let body = crate::logic::hands::Body {
                on_floor: p.on_floor(),
                hurt: c.is_hurt() || c.is_stunned() || !p.alive(),
                danger: run != 0.0 && s.zone.props.as_ref().is_some_and(|z| z.spikes_in(&ahead)),
                ready: ranged.map_or(c.attack_ready(), |r| r.ready),
                charged: c.charged(),
                ranged: ranged.is_some(),
                draws: s.ranged.draws(),
                draw: ranged.and_then(|r| r.draw),
            };
            (s.magic.in_hand(body), p.feet())
        };
        let was = s.hands.running();
        let charge = super::hands::just_pressed("charge");
        let mut raw = read_input();
        // (The left mouse button also casts with a focus and shoots with a ranged weapon: the same
        // options hold for it.)
        if let Some(pressed) = self.magic_click(s).or(self.ranged_click(s)) {
            raw.attack_held = true;
            raw.attack_pressed |= pressed;
        }
        let out = s.hands.step(super::prefs::hands(), raw, charge, body, dt);
        if s.hands.running() != was {
            godot_print!("[hands] runs on: {} at {:.0}", s.hands.running(), feet.x);
        }
        out
    }
}

/// What only the zone itself can say.
fn zone_says(ev: &GameEvent) -> bool {
    use crate::logic::projectile::FRIENDLY_BIT;
    match ev {
        GameEvent::HitResolved { .. }
        | GameEvent::EntityDied { .. }
        | GameEvent::EnemyScale { .. }
        | GameEvent::EnemyTelegraph { .. }
        | GameEvent::EnemyCue { .. }
        | GameEvent::TrialState(_)
        | GameEvent::GiantState(_)
        | GameEvent::HaulState(_)
        | GameEvent::WorldEventState { .. } => true,
        GameEvent::ProjectileFired { kind, .. } => kind & FRIENDLY_BIT == 0,
        _ => false,
    }
}

/// The left mouse button is down.
fn left_button() -> bool {
    use godot::global::MouseButton;
    Input::singleton().is_mouse_button_pressed(MouseButton::LEFT)
}

/// What the connect screen says about a server that refused us.
fn refusal(reason: coop_protocol::RejectReason) -> String {
    match reason {
        coop_protocol::RejectReason::VersionMismatch { server } => {
            crate::net::version_refusal(server, PROTOCOL_VERSION)
        }
        coop_protocol::RejectReason::NotJoined => "The server refused the join".into(),
        coop_protocol::RejectReason::Password { given: false } => {
            "This world has a password. Type it after the code: code#password".into()
        }
        coop_protocol::RejectReason::Password { given: true } => {
            "That isn't this world's password. It goes after the code: code#password".into()
        }
        coop_protocol::RejectReason::NewWorlds => {
            "There is no world with this code yet, and this server has made many new ones just \
             now. Check the code, or try again in a few minutes"
                .into()
        }
        coop_protocol::RejectReason::ServerFull => "This server is full. Try again later".into(),
        coop_protocol::RejectReason::Removed => "The host has removed you from this world".into(),
        // (With the player's own strength: `Game::dusk_refusal`.)
        coop_protocol::RejectReason::Darker { .. } => "This world is dark now".into(),
        coop_protocol::RejectReason::WrongWay => {
            "This server can't be joined by its address. Ask its host how to get in".into()
        }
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
        attack_held: false,
        ..MoveInput::default()
    }
}

// ---------------------------------------------------------------------------------------------
// Screens
// ---------------------------------------------------------------------------------------------

impl Game {
    /// The frame's work (`physics_process`, timed as a whole for the perf harness).
    fn physics_process_inner(&mut self, delta: f64) {
        super::perf::mark_startup(if self.session.is_some() {
            "first session tick"
        } else {
            "first menu frame"
        });
        // Looks composed in the background become textures (a small budget per frame).
        super::appearance_rig::pump();
        self.dev_tick(delta as f32);
        self.ui_tour_tick();
        self.foe_physics_tick();
        self.monkey_tick(delta as f32);
        self.selftest_tick(delta as f32);
        self.frontend_test_tick(delta as f32);
        self.settings_poll();
        self.hands_tick(delta as f32);
        self.frontend_tick(delta as f32);
        self.online_tick(delta as f32);
        self.joining_tick();
        self.dressing_tick(delta as f32);
        self.companions_tab_tick(delta as f32);
        self.photo_frame(delta as f32);
        self.menu_hotkeys();
        self.challenges_frame(delta);
        self.deeds_frame(delta);
        // Professions: the focus hit over a station screen (runs while paused).
        self.prof_frame(delta as f32);
        let paused = self.sim_paused();
        let Some(mut s) = self.session.take() else {
            return;
        };
        let quit = std::mem::take(&mut self.rpg.quit_requested);
        if paused || self.pause_is_open() {
            s.music.let_go(self.dev_ui_open());
            s.social.note_ui_had_keys();
            // (An Up just before the pause opens nothing after it.)
            s.interact_up.drop_press();
        }
        Self::zone_pauses(&mut s, paused);
        let t0 = godot::classes::Time::singleton().get_ticks_usec();
        let ticked = self.tick_safely(&mut s, |g, s| {
            let still = g.contrast_tick(s);
            let goes_on = !quit && (paused || still || g.tick_session(s, delta as f32));
            g.photo_mode_tick(s, delta as f32, paused || still);
            g.weather_frame(s, paused);
            goes_on
        });
        let Some(keep) = ticked else {
            return self.session_broke(s);
        };
        use super::captions::Cover;
        let cover = if self.dev_hud_hidden() || paused {
            Cover::Frozen
        } else if self.menu_is_open() || self.pause_is_open() {
            Cover::Menu
        } else {
            Cover::No
        };
        Self::signs_gather(&s, &mut self.signs);
        if let Some(c) = &mut self.captions {
            c.tick(delta as f32, cover, Self::player_in_view(&s));
        }
        if let Some(g) = &mut self.sound_signs {
            let dt = if paused { 0.0 } else { delta as f32 };
            g.tick(dt, cover != Cover::No, &self.signs.cues, &self.signs.taken);
        }
        perf_sample(&s, godot::classes::Time::singleton().get_ticks_usec() - t0);
        if keep {
            self.session = Some(s);
        } else {
            self.end_session(s);
            if let Some(trip) = self.reconnect.take() {
                godot_print!(
                    "[net] reconnecting to {trip:?} world '{}'",
                    code_of(&trip.world)
                );
                self.travel_again(trip);
            } else if let Some((text, failed)) = self.net_refusal.take() {
                self.join_failed(text, failed);
            } else {
                self.online_leave();
                self.show_menu();
            }
        }
        let menu_cover = self.rpg.menu.is_some() || self.station_is_open();
        let mut hint_busy_out = None;
        if let Some(s) = &mut self.session {
            // The HUD (layer 10) would cover the world map / shrine overlays (layer 5) and
            // the settings screen.
            // Same for the character menu and station screens (HUD digits and icons used to
            // show through on top of them).
            let covered = s.zone.overlay_open()
                || s.music.book_open()
                || self.pause.as_ref().is_some_and(|p| p.in_settings || p.in_help)
                || menu_cover
                // (The HUD's potion count, name and ability slots drew over its footer.)
                || self.dress.is_some()
                // Lodging windows and edit mode (the edit panel sits where the quick bar is).
                || s.lodging.captures_input()
                || s.coop.trade.window_open()
                || self.photo.is_open();
            s.rpg.hud.set_visible(!covered);
            s.coop.wev.set_covered(covered);
            s.trials.set_covered(covered);
            s.rpg.hud.set_feed_lift(s.social.chat_height());
            s.rpg.hud.set_feed_room(s.music.feed_room);
            // The toast column sits under the event tracker as it is laid out now (its
            // wrapped lines settle a frame after the text changes).
            let top = s
                .coop
                .wev
                .tracker_bottom()
                .or(s.trials.tracker_bottom())
                .map_or(30.0, |b| (b + 2.0).max(30.0));
            // (And under a mini-boss's bar up there.)
            let top = s.enc.hud.top_bottom().map_or(top, |b| top.max(b + 2.0));
            // (And over "You fell", "DOWN", "Reviving ...".)
            let top = s
                .combat
                .hud
                .status_bottom()
                .map_or(top, |b| top.max(b + 2.0));
            let top = s.coop.duel.hud.bottom().map_or(top, |b| top.max(b + 2.0));
            // (A level-up from a quest's reward used to lie over the speaker's lines.)
            let top = s.quests.dialogue_bottom().map_or(top, |b| top.max(b + 2.0));
            s.skills.toasts.set_top(top);
            let grown = super::display::ui_scale() > 1.0;
            s.skills
                .toasts
                .set_single(grown && s.quests.dialogue_open());
            let y = if s.rpg.hud.res_shown() { 36.0 } else { 30.0 };
            s.skills.toasts.set_current_y(y);
            // (The inspect panel sits over the toast column: a skill toast under it read as
            // overlapping text, `ui-audit`.)
            s.skills
                .toasts
                .set_visible(!covered && !s.social.inspect_open());
            let menu = self.rpg.menu.is_some() || self.rpg.econ.station.is_some();
            s.quests.set_hud_visible(
                !covered
                    && !menu
                    && !s.quests.dialogue_open()
                    && !s.social.inspect_open()
                    // (A trade's invitation sits where the banners do: they wait.)
                    && s.coop.trade.card.is_none(),
            );
            // HUD priority (docs/UI.md): the quest tracker steps aside for a boss fight, a
            // world event here, a co-op window, the emote wheel / chat line, inspect.
            let busy = s.enc.boss_active
                || ui_tour::fake(|f| f.boss.is_some())
                || s.coop.wev.running_here()
                || s.trials.running()
                || s.haul.here()
                || s.coop.window_on_screen()
                || s.lodging.captures_input()
                // (An instrument in hand has the keys, but leaves the screen to them.)
                || s.social.wheel_is_open()
                || s.social.chat_is_open()
                || s.social.dev_hold
                || s.music.book_open()
                || s.social.inspect_open();
            s.quests.hud.set_suppressed(busy);
            // (A chart in hand hangs where the tracker does.)
            s.charts
                .set_covered(covered || menu || s.quests.dialogue_open());
            s.quests.hud.set_covered(s.charts.holds_place());
            s.quests.hud.make_room(s.skills.toasts.bottom());
            let hint_busy = busy
                || s.trials.results_up()
                || covered
                || menu
                || self.pause.is_some()
                || s.quests.dialogue_open()
                || !s.combat.vitals.is_alive();
            hint_busy_out = Some(hint_busy);
        }
        if let Some(busy) = hint_busy_out
            && let Some(mut s) = self.session.take()
        {
            self.hints_tick(&mut s, busy, delta as f32);
            self.session = Some(s);
        }
    }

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

    /// The front end's root: the title screen (see `game/frontend.rs`).
    fn show_menu(&mut self) {
        self.show_title();
    }

    /// The character creator: the dressing room in creator mode (every free piece, plus
    /// whatever the account has unlocked).
    fn show_creator(&mut self) {
        self.clear_ui();
        self.open_dressing(true);
    }

    fn refresh_creator(&mut self) {
        let look = self.character.effective_appearance();
        if let Some(p) = &mut self.preview {
            p.bind_mut().set_appearance(&look);
        }
        let c = &self.character;
        let p = c.combat();
        let mut text = format!(
            "{}  Combat {}\nHP {}  ATK {}  DEF {}\nCRIT {}%  SPD x{:.2}\n\nEquipped:\n",
            c.name,
            c.combat_level(),
            p.max_hp,
            p.attack,
            p.defence,
            p.crit_pct,
            p.speed_mul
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
        text.push_str(&format!("\nItems {}", c.bag.used()));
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
        self.dressing_sync_draft();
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
        self.dressing_sync_draft();
    }

    fn cycle_skin(&mut self, delta: i32) {
        let n = SKIN_TONES.len() as i32;
        let i = SKIN_TONES
            .iter()
            .position(|s| *s == self.character.appearance.skin)
            .map_or(0, |i| i as i32);
        self.character.appearance.skin = SKIN_TONES[(i + delta).rem_euclid(n) as usize];
        self.refresh_creator();
        self.dressing_sync_draft();
    }

    fn on_creator_done(&mut self) {
        if let Some(mut d) = self.dress.take() {
            d.root.queue_free();
        }
        self.preview = None;
        if self.fe.new.is_some() {
            return self.fe_new_done();
        }
        self.save_character();
        self.show_character_select();
    }

    /// Saves the character now (the Sounding's records).
    pub(super) fn save_character_now(&self) {
        self.save_character();
    }

    fn save_character(&self) {
        self.try_save_character();
    }

    /// Saves the character; `true` once it is on the disk.
    fn try_save_character(&self) -> bool {
        if self.save_path.as_os_str().is_empty() || ui_tour::made_up() {
            return false;
        }
        let _span = perf::span(Sys::Save);
        match self.character.save_to(&self.save_path) {
            Ok(()) => true,
            Err(e) => {
                godot_warn!("failed to save character: {e}");
                false
            }
        }
    }

    /// Saves the character on the background writer (frequent saves: kills, pickups,
    /// level-ups, harvests). Same file, same order; a later [`Self::save_character`] (trades,
    /// menus, quitting) waits for it.
    fn save_character_soon(&self) {
        if self.save_path.as_os_str().is_empty() || ui_tour::made_up() {
            return;
        }
        let _span = perf::span(Sys::Save);
        self.character.save_to_soon(&self.save_path);
    }
}

// ---------------------------------------------------------------------------------------------
// Play session
// ---------------------------------------------------------------------------------------------

impl Game {
    /// What a session, and a server before it, needs of the character.
    fn ready_to_play(&mut self) {
        self.ensure_profile();
        self.companion_reconcile();
        self.companion_launch();
    }

    /// Starts playing at once: solo, or (a Reconnect) while still connecting.
    fn start_session(&mut self, trip: Option<Trip>) {
        self.ready_to_play();
        self.start_session_on(trip, None);
    }

    /// Starts playing, on the connection that has been made if there is one.
    fn start_session_on(&mut self, trip: Option<Trip>, made: Option<joining::Welcomed>) {
        self.fe.joining = None;
        self.fe.new = None;
        self.clear_ui();
        // Local clock until a server's `Welcome` says otherwise.
        econ::set_server_time(None);
        super::banners::hush();
        self.challenges_begin();
        self.deeds_begin();
        self.dusk_begin(trip.is_some(), made.as_ref().map_or(&[], |m| &m.heard));
        let mut world_root = Node2D::new_alloc();
        world_root.set_name("World");
        self.base_mut().add_child(&world_root);
        super::display::adopt_world(&mut world_root);
        let mut host = self.base().clone().upcast::<Node>();
        self.captions = Some(super::captions::Captions::new(&mut host));
        self.sound_signs = Some(super::sound_signs::SoundSigns::new(&mut host));
        let (mut online, world_typed) = self.online_here(trip.as_ref(), made.as_ref());
        let world = code_of(&world_typed).to_owned();
        let world_code = normalize_world_code(&world);
        let zone = travel::ZoneFlow::new(&mut world_root, &world, &self.save_path);
        let level = zone.level();

        let look = self.character.effective_appearance();
        let mut player = PlayerAvatar::new_alloc();
        player.set_name("LocalPlayer");
        world_root.add_child(&player);
        {
            let mut p = player.bind_mut();
            p.setup(level.spawn, &look, level.pixel_size());
            p.apply_combat(&self.character.combat(), self.character.combat_level());
            p.hp = p.max_hp;
        }

        let combat = combat::Combat::new(&mut world_root, &mut player, level.pixel_size());
        let kit_layer = match &self.ui_layer {
            Some(l) => l.clone(),
            None => {
                let l = CanvasLayer::new_alloc();
                self.base_mut().add_child(&l);
                self.ui_layer = Some(l.clone());
                l
            }
        };
        let mut kit_layer = kit_layer;
        let kit = kit::KitSession::new(&mut world_root, &mut kit_layer);
        let mut enc = encounter::Encounter::new(&mut world_root);
        let ranged = ranged::RangedSession::new(&mut world_root, &mut kit_layer);
        let magic = magic::MagicSession::new(&mut world_root, &mut kit_layer);
        // Enemies are spawned per zone by `enter_zone`.
        let enemies = BTreeMap::new();

        let mut layer = match &self.ui_layer {
            Some(layer) => layer.clone(),
            None => {
                let mut layer = CanvasLayer::new_alloc();
                layer.set_layer(10);
                self.base_mut().add_child(&layer);
                self.ui_layer = Some(layer.clone());
                layer
            }
        };
        let mut rpg = rpg::RpgSession::new(&mut layer);
        rpg.hud.set_portrait(&look);
        let social = social::SocialSession::new(&mut layer);
        let skills = skills::SkillSession::new(&mut layer);
        let quests = quests::QuestSession::new(&mut layer);
        let prof = professions::ProfSession::new(&mut layer);
        let charts = charts::ChartSession::new(&mut layer);

        let coop = coop::CoopSession::new(&mut world_root);
        let giant = giant::GiantSession::new();
        let haul = haul::HaulSession::new();
        let lamps = lamps::LampSession::new();
        let trials = trials::TrialSession::new(&mut world_root);
        let lodging = lodging::LodgingSession::new(&mut world_root);
        let mut host = self.base().clone().upcast::<Node>();
        let music = music::MusicSession::new(&mut world_root, &mut host, &mut layer);
        let (net, heard) = match (made, &trip) {
            (Some(m), _) => (Some(m.net), m.heard),
            (None, Some(t)) => {
                godot_print!(
                    "[net] connecting to {t:?} world '{world_code}' (zone '{}')",
                    zone.zone_id
                );
                let net = self.net_connect(t);
                if net.is_none() {
                    // (The way has closed just now: why is said in a moment.)
                    online.lost_now();
                }
                (net, Vec::new())
            }
            (None, None) => (None, Vec::new()),
        };

        // (`--seed=N`: the same loot and dice every time, for tests.)
        let seed = godot::classes::Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .find_map(|a| a.to_string().strip_prefix("--seed=")?.parse().ok())
            .unwrap_or_else(|| {
                // (The wall clock: engine time alone is nearly the same at every start.)
                let t = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_micros() as u64);
                (t as u32 ^ (t >> 32) as u32 ^ std::process::id()).max(1)
            });
        // Which foes roll elite differs from session to session (`logic/enemy_ai/defs.rs`).
        enc.elite_number = self.opts.elite_seed.unwrap_or(seed);
        godot_print!("[enemies] elite number {}", enc.elite_number);
        let mut s = Session {
            world_root,
            level,
            player,
            enemies,
            remotes: BTreeMap::new(),
            net,
            online,
            world_code,
            world_typed,
            heard,
            skipped: 0,
            my_id: None,
            dev_let: false,
            local: Default::default(),
            social,
            sent_appearance: look,
            state_timer: 0.0,
            log_timer: 0.0,
            time: 0.0,
            rng: Rng::new(seed),
            combat,
            enc,
            minis: minis::Minis::default(),
            rpg,
            zone,
            kit,
            ranged,
            magic,
            named: named::NamedSession::new(),
            dusk: Default::default(),
            skills,
            quests,
            prof,
            charts,
            coop,
            interact: Default::default(),
            interact_up: Default::default(),
            hands: Default::default(),
            // Test hooks `--sounding-bot=<depth>`, `--sounding-seed=<week>:<run>`.
            sounding: {
                let args = Os::singleton().get_cmdline_user_args();
                let arg = |k: &str| {
                    args.as_slice()
                        .iter()
                        .find_map(|a| a.to_string().strip_prefix(k).map(str::to_owned))
                };
                let mut sd = sounding::SoundingSession::new(
                    arg("--sounding-bot=").and_then(|v| v.parse().ok()),
                );
                sd.seed = arg("--sounding-seed=").and_then(|v| {
                    let (w, r) = v.split_once(':')?;
                    Some((w.parse().ok()?, r.parse().ok()?))
                });
                sd
            },
            trials,
            giant,
            haul,
            lamps,
            afterlight: Default::default(),
            lodging,
            music,
            companions: Default::default(),
            store: Default::default(),
        };
        self.ranged_test_weapon(&mut s);
        self.kit_refresh(&mut s);
        self.prof_test_start(&mut s);
        self.quests_session_started(&mut s);
        self.zone_session_started(&mut s);
        let mode = if s.net.is_some() { "online" } else { "solo" };
        {
            // The comfort options in effect (input-script checks that they survive a restart).
            use super::prefs as p;
            godot_print!(
                "[prefs] in effect: flashes={:.2} tracker={:?} hints={} colorblind={} (bad #{}) revive_toggle={}",
                p::flash_scale(),
                p::tracker_mode(),
                p::hints_on(),
                p::colorblind(),
                super::theme::bad().to_html_without_alpha(),
                p::revive_toggle()
            );
            // The display, graphics, accessibility and gamepad options as the engine has them
            // (smoke stage `options` checks they survive a restart).
            let all = p::get();
            let l = super::display::current();
            let t = super::theme::ui_theme();
            let large_font = t
                .get_font("font", "BodyLabel")
                .is_some_and(|f| f.get_path().to_string().contains("large"));
            let hc = t.get_color("font_color", "DimLabel") == super::theme::HC_DIM;
            let dz = godot::classes::InputMap::singleton().action_get_deadzone("move_left");
            godot_print!(
                "[options] in effect: max_fps={} ui_scale={:.2} integer={} filter={} vsync={} large_font={} high_contrast={} captions={} reel={:?} deadzone={:.2} vibration={:.2} preset={:?} lighting={:?} particles={:.2} parallax={:?} ambient={} detail={} atmosphere={:?} atmosphere_moves={} weather={:?}",
                godot::classes::Engine::singleton().get_max_fps(),
                l.ui_scale,
                all.video.pixel_perfect,
                all.video.fit_filter.label(),
                all.video.vsync,
                large_font,
                hc,
                p::captions(),
                all.access.reel,
                dz,
                p::vibration(),
                all.graphics.preset,
                p::lighting(),
                p::particles(),
                p::parallax(),
                p::ambient(),
                p::detail(),
                p::atmosphere(),
                p::atmosphere_moves(),
                p::weather()
            );
            godot_print!(
                "[access] in effect: {}",
                crate::logic::access::in_effect(&all)
            );
        }
        s.toast(format!(
            "Session started ({mode}) as {}",
            self.character.name
        ));
        self.session = Some(s);
        // Test hook `--slow-start=MS`: a slow machine's first tick, before which everybody has answered.
        if let Some(ms) = super::arg_value("--slow-start").and_then(|v| v.parse().ok()) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }

    fn end_session(&mut self, mut s: Session) {
        self.photo_close(&mut s, crate::logic::photo::Why::Ended);
        self.duel_broken(&mut s);
        self.giant_leaves(&mut s);
        self.haul_leaves(&mut s);
        if let Some(mut c) = self.captions.take() {
            c.free();
        }
        if let Some(mut g) = self.sound_signs.take() {
            g.free();
        }
        self.combat_end(&mut s);
        self.minis_zone_reset(&mut s);
        self.bring_along_at_end(&mut s);
        self.challenges_settle_arrival(&mut s);
        self.lodging_session_ends(&mut s);
        self.dev_session_ended();
        self.close_menu();
        self.close_pause();
        self.hints_clear();
        let Session {
            mut world_root,
            net,
            mut rpg,
            mut zone,
            mut social,
            mut kit,
            mut ranged,
            mut magic,
            mut skills,
            mut quests,
            mut prof,
            mut charts,
            mut coop,
            mut music,
            ..
        } = s;
        music.free();
        coop.free();
        quests.free();
        prof.free();
        charts.free();
        skills.free();
        kit.free();
        ranged.free();
        magic.free();
        rpg.free();
        zone.free();
        social.free();
        self.online_let_go(net); // sends Leave
        world_root.queue_free();
        self.save_character();
        self.econ_flush();
        godot_print!("[game] session ended");
    }

    /// Returns false to end the session.
    fn tick_session(&mut self, s: &mut Session, dt: f32) -> bool {
        let prev_t = s.time;
        s.time += dt;
        let now = now_secs();

        // 1. Network events.
        let span = perf::span(Sys::Net);
        let mut events = std::mem::take(&mut s.heard);
        events.extend(s.net.as_ref().map(NetClient::poll).unwrap_or_default());
        for ev in events {
            self.handle_net_safely(s, ev, now);
        }
        self.store_settle(s);
        drop(span);
        let span = perf::span(Sys::Player);

        // 2. Input.
        let coop_input = self.coop_input(s, dt);
        let zone_input = self.zone_input(s, dt);
        let prof_input = self.prof_input(s).or_else(|| self.charts_input(s));
        let mut by_hand = false;
        let input = if self.menu_is_open()
            || s.social.captures_input()
            || s.quests.captures_input()
            || s.coop.captures_input()
            || s.lodging.captures_input()
            || s.music.captures_input()
            || coop_input.is_some()
        {
            MoveInput::default()
        } else if let Some(i) = prof_input {
            i
        } else if let Some(i) = zone_input {
            i
        } else if let Some(i) = self.giant_bot_input(s, dt) {
            i
        } else if self.opts.bot {
            bot_input(s.time, prev_t)
        } else {
            by_hand = true;
            self.hands_input(s, dt)
        };
        if !by_hand {
            // Whatever has the input now, nothing goes on by itself after it.
            s.hands.rest();
            s.ranged.cut_click();
        }
        let input = self.combat_input(s, input, dt);
        let input = self.kit_input(s, input, dt);
        let input = self.quest_input(s, input);
        let input = self.duel_bot_input(s, input, dt);
        // Test hook `--wait-for-party=N`: hold still until N players share the zone.
        let input = if self.opts.bot && self.party_missing(s) {
            MoveInput::default()
        } else {
            input
        };
        // Lantern Trials: the lantern's bearer can't attack or dash.
        let input = self.trials_input(s, input);
        let input = self.giant_input(s, input);
        let input = self.haul_input(s, input);
        let input = self.lamps_input(s, input);
        let input = Self::minis_input(s, input);
        // Ranged weapons: attack draws and looses, the aim turns the body.
        let input = self.ranged_input(s, input);
        // Focuses: attack casts, the aim steers.
        let input = self.magic_input(s, input);

        // 3. Local player.
        let boxes: Vec<_> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().brain().touchable())
            .map(|(id, e)| (*id, e.bind().hurtbox()))
            .chain(s.enc.shots.strike_boxes())
            .collect();
        // (In a duel our blade is for one alone.)
        let boxes = s.duel_bodies().unwrap_or(boxes);
        self.assist_before_player(s, &input, &boxes);
        let out = s.player.bind_mut().tick(dt, &input, &boxes);
        // Relic waves, class specials, plunges.
        self.named_after_player(s, &out, dt);
        self.kit_after_player(s, &out);
        // Swing/hit/move feedback, combat events and hits.
        self.combat_after_player(s, &out, dt);
        self.ranged_after_player(s, &out, dt);
        self.magic_after_player(s, dt);
        // Skill XP from moving/fighting, sprint, auras, toasts (`game/skills.rs`).
        self.skills_after_player(s, &out, dt);
        self.quests_after_player(s, &out);
        self.deeds_after_player(s, &input, &out, dt);
        // One target for Up among NPCs, stations, props and resource nodes.
        self.interact_tick(s);
        drop(span);
        // NPCs, dialogue, quest events.
        let span = perf::span(Sys::Quests);
        self.quests_tick(s, dt);
        drop(span);
        // 3b. Zone: exits, props, hazards, checkpoints.
        let span = perf::span(Sys::Zone);
        self.tick_zone(s, dt);
        self.sounding_tick(s, dt);
        self.trials_tick(s, dt);
        self.giant_tick(s, dt);
        self.haul_tick(s, dt);
        self.lamps_tick(s, dt);
        self.afterlight_tick(s, dt);
        self.lodging_tick(s, dt);
        self.dev_session_tick(s, dt);
        drop(span);
        // `--pilot`: the keys for the next frame (`game/pilot.rs`).
        self.pilot_tick(s, dt);
        // 3c. Resource nodes, gathering checks, buffs (`game/professions.rs`).
        let span = perf::span(Sys::Prof);
        self.prof_tick(s, dt);
        self.charts_tick(s, dt);
        drop(span);
        if s.player.bind().feet().y > s.level.pixel_size().y + 64.0 {
            let spawn = s.level.spawn;
            s.player.bind_mut().teleport(spawn);
        }

        // 4. Contact damage (each client handles its own character; victim-authoritative).
        let span = perf::span(Sys::Enemies);
        self.combat_contact_damage(s);

        // 5. The zone, if it is ours to run, and its foes.
        self.zone_tick(s, dt, now);
        self.combat_enemies(s, dt, now);
        drop(span);
        // 5b. Projectiles, elites, the boss fight.
        let span = perf::span(Sys::Encounter);
        self.enc_tick(s, dt);
        feel::frame(s, now);
        self.minis_tick(s, dt);
        self.ranged_tick(s, dt);
        self.magic_tick(s, dt);
        drop(span);
        // 5c. Abilities, statuses, Hearthmend, kit HUD.
        let span = perf::span(Sys::Kit);
        self.named_tick(s, dt);
        self.dusk_tick(s, dt);
        self.kit_tick(s, dt);
        drop(span);

        // 6. Remote puppets.
        let span = perf::span(Sys::Remotes);
        for r in s.remotes.values_mut() {
            r.bind_mut().update(now, dt);
        }
        self.combat_friends_arcs(s);
        self.ranged_remote_whirl(s);
        if let Some((_, secs)) = self.opts.block_after.take_if(|b| s.time >= b.0) {
            godot_print!("[game] test hook: standing still for {secs} s");
            std::thread::sleep(std::time::Duration::from_secs_f32(secs.clamp(0.0, 60.0)));
            godot_print!("[game] test hook: going on");
        }
        if self.opts.interp_log {
            interp_log(s, dt);
        }
        drop(span);
        // Remote audio, downed/revive, camera, music, combat HUD.
        let span = perf::span(Sys::Post);
        self.combat_post(s, dt);
        drop(span);
        // Party markers, pings, travel channel, synergies, trades, world events.
        let span = perf::span(Sys::Coop);
        self.join_ally_look(s, dt);
        self.coop_tick(s, dt);
        self.companions_tick(s, dt);
        self.music_tick(s, dt);
        self.trade_test_start(s);
        drop(span);

        // 6b. Loot, chests, checkpoints, potions, HUD.
        let accept = !self.menu_is_open()
            && !s.social.captures_input()
            && !s.quests.captures_input()
            && !s.coop.captures_input()
            && !s.lodging.captures_input()
            && !s.music.captures_input()
            && !s.zone.overlay_open();
        let span = perf::span(Sys::Hud);
        self.rpg_tick(s, dt, accept);
        drop(span);

        // 7. Outgoing snapshots.
        let _span = perf::span(Sys::Send);
        perf::update_scene(|sc| {
            sc.remotes = (s.remotes.len() + self.cos.test.crowd_len()) as u32;
            sc.enemies = s.enemies.len() as u32;
        });
        if s.net.is_some() && s.my_id.is_some() {
            s.state_timer += dt;
            if s.state_timer >= STATE_RATE {
                s.state_timer = 0.0;
                let st = s.my_state();
                if let Some(n) = &s.net {
                    n.send_state(st);
                }
            }
        }

        // (The debug view shows where everything ended up this tick.)
        self.dev_debug_session(s);

        // 8. Social (emotes, bubbles, chat, profiles) + periodic log.
        self.social_tick(s, dt);
        traffic_log(s, dt);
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
                "[status] t={:.1} me={:?} pos=({:.0},{:.0}) online={} remotes=[{}]",
                s.time,
                s.my_id.map(|i| i.0),
                p.x,
                p.y,
                s.net.is_some(),
                others.join(", ")
            );
        }
        true
    }

    /// Everyone in the world gets XP and their own loot roll for each kill.
    /// Everyone in the world gets XP; each player rolls their own loot, popping out at `pos`.
    fn grant_kill_rewards(&mut self, s: &mut Session, xp: u32, enemy_level: u16, pos: V2) {
        self.grant_kill_rewards_for(s, None, xp, None, enemy_level, false, pos);
    }

    /// [`Self::grant_kill_rewards`] with the enemy kind id (`enemies.json` key; `None` = the
    /// enemy nearest `pos`), its level and elite flag: XP scales with the zone level (and elite),
    /// loot tables follow kind + biome, and the kill counts for bounties and the compendium.
    #[allow(clippy::too_many_arguments)]
    fn grant_kill_rewards_for(
        &mut self,
        s: &mut Session,
        eid: Option<EntityId>,
        xp: u32,
        kind: Option<&str>,
        enemy_level: u16,
        elite: bool,
        pos: V2,
    ) {
        let xp = self.scaled_kill_xp(s, xp, elite);
        self.give_kill_xp(s, eid, xp, enemy_level);
        if pos != V2::ZERO {
            self.on_kill_loot(s, pos, kind, enemy_level, elite);
        }
        self.sync_character(s);
        self.save_character_soon();
    }

    /// Kill XP of a foe that isn't paid by the usual rule (`xp` before the zone's scaling).
    fn grant_kill_xp(&mut self, s: &mut Session, eid: EntityId, xp: u32, enemy_level: u16) {
        let xp = self.scaled_kill_xp(s, xp, false);
        self.give_kill_xp(s, Some(eid), xp, enemy_level);
    }

    fn give_kill_xp(&mut self, s: &mut Session, eid: Option<EntityId>, xp: u32, enemy_level: u16) {
        if xp > 0 {
            godot_print!("[game] +{xp} XP from a kill");
        }
        // Kill XP is skill XP: split over the skills used in the fight (`game/skills.rs`).
        self.skills_kill(s, eid, xp, enemy_level);
    }

    /// Pushes character stats/appearance to the avatar and (if changed) to other players.
    fn sync_character(&self, s: &mut Session) {
        self.apply_character(s);
    }

    fn spawn_remote(&mut self, s: &mut Session, info: PlayerInfo, now: f64) {
        if Some(info.id) == s.my_id
            || s.remotes.contains_key(&info.id)
            || s.remotes.len() >= crate::logic::inbound::MAX_PEOPLE
        {
            return;
        }
        let mut r = RemotePlayer::new_alloc();
        r.set_name(&format!("Remote_{}", info.id.0));
        s.world_root.add_child(&r);
        let mut look = info.appearance.clone();
        look.sanitize();
        r.bind_mut().setup(&info.name, &look);
        if let Some(st) = info.state {
            r.bind_mut().push_state(now, st);
        }
        s.remotes.insert(info.id, r);
        Self::companion_seen(s, info.id);
    }

    /// The connection is gone: we go on alone, where we are.
    fn go_offline(&mut self, s: &mut Session) {
        self.duel_broken(s);
        s.net = None;
        s.store = Default::default();
        let was = s.my_id.take();
        for (id, mut r) in std::mem::take(&mut s.remotes) {
            s.quests.stops_talking(id);
            r.queue_free();
        }
        s.zone.party.clear();
        self.zone_takes_over(s, was);
        self.music_on_disconnected(s);
    }

    fn handle_net(&mut self, s: &mut Session, ev: NetEvent, now: f64) {
        let msg = match ev {
            NetEvent::Message(m) => m,
            NetEvent::Clock {
                sent,
                server_ms,
                at,
            } => {
                self.music_on_clock(s, sent, server_ms, at.elapsed().as_secs_f64());
                return;
            }
            NetEvent::TheWorld { host, only, .. } => {
                // (A Reconnect through a tunnel.)
                (s.online.host, s.online.told) = (host, only);
                return;
            }
            NetEvent::Disconnected(reason) => {
                godot_print!("[net] disconnected: {reason}");
                if s.net.is_none() {
                    // (Said already: the host removed us, and hung up behind it.)
                    return;
                }
                if self.net_refusal.is_some() {
                    // Refused: the connect screen says why (no "playing offline").
                    return;
                }
                self.go_offline(s);
                if !matches!(s.online.target, Some(Target::Address(_)) | None) {
                    // (Our own server, or the tunnel, says why in a moment.)
                    return self.online_on_lost(s, false);
                }
                let friendly = crate::net::friendly_reason(&reason);
                s.toast(format!(
                    "{friendly}. Playing offline; {} -> Reconnect to retry",
                    crate::nodes::prefs::key_label("menu")
                ));
                return;
            }
        };
        // After `SetZone`, zone-scoped messages still in flight from the zone we left are
        // dropped until our `ZoneWelcome` arrives (entity ids repeat across zones).
        let zone_scoped = match &msg {
            ServerMsg::PlayerJoined(_)
            | ServerMsg::PlayerLeft { .. }
            | ServerMsg::PlayerState { .. }
            | ServerMsg::AppearanceChanged { .. }
            | ServerMsg::EntityStates { .. } => true,
            ServerMsg::Event { event, .. } => !matches!(
                event,
                GameEvent::Chat { .. }
                    | GameEvent::TrialNotice { .. }
                    | GameEvent::GiantNotice { .. }
                    | GameEvent::HaulNotice { .. }
                    | GameEvent::DeedDone { .. }
                    | GameEvent::Lodging { to: Some(_), .. }
                    // (Their steps reach us in any zone: one lost on the way through a door
                    // left the other side waiting.)
                    | GameEvent::Trade { .. }
                    | GameEvent::Duel { to: Some(_), .. }
            ),
            _ => false,
        };
        if zone_scoped && s.zone.awaiting_welcome {
            return;
        }
        match msg {
            ServerMsg::Welcome(w) => {
                let names: Vec<String> = w
                    .players
                    .iter()
                    .map(|p| format!("{}#{}", p.name, p.id.0))
                    .collect();
                godot_print!(
                    "[net] welcome: id={} world='{}' present=[{}]",
                    w.your_id.0,
                    w.world,
                    names.join(", ")
                );
                s.my_id = Some(w.your_id);
                s.world_code = w.world.clone();
                s.dev_let = w.dev;
                Self::music_on_welcome(s);
                // Shop stock / bounties roll from the server's day (protocol v9).
                econ::set_server_time((w.server_time > 0).then_some(w.server_time));
                // This welcome describes the default zone ""; our zone's `ZoneWelcome` (answer
                // to the `SetZone` sent right behind the `Hello`) carries the real snapshot.
                self.online_on_welcome(s);
                self.dusk_apply(s, w.dusk);
                match &s.online.target {
                    Some(Target::Own | Target::Code(_)) => {
                        let name = s.online.world_name(&w.world);
                        s.toast(format!("Joined: {name}"));
                    }
                    _ => s.toast(format!("Joined world '{}'", w.world)),
                }
                self.store_on_welcome(s, w.store, w.who, w.proof.as_deref());
                self.market_on_welcome(s);
            }
            ServerMsg::Rejected(coop_protocol::RejectReason::Removed) if s.my_id.is_some() => {
                // In the middle of a game: it goes on without the others.
                godot_print!("[net] removed by the host");
                self.go_offline(s);
                self.online_on_lost(s, true);
            }
            ServerMsg::Rejected(reason) => {
                godot_print!("[net] rejected: {reason:?}");
                let dark = self.dusk_refusal(&reason);
                let password = matches!(reason, coop_protocol::RejectReason::Password { .. });
                // Back to the connect screen with the reason (not a session that carries on
                // offline under a "connection lost" toast: the server closes the socket next).
                let failed = s.trip().map(|t| online::Failed {
                    dark: dark.as_ref().map(|(step, _)| *step),
                    ..online::Failed::refused(t, password)
                });
                let target = s.online.target.take().unwrap_or(Target::Own);
                s.net = None;
                let text = dark.map_or_else(
                    || online::refusal(reason, &target, &s.online.host),
                    |(_, text)| text,
                );
                self.net_refusal = Some((text, failed));
                self.rpg.quit_requested = true;
            }
            ServerMsg::PlayerJoined(info) => {
                godot_print!("[net] player joined: {}#{}", info.name, info.id.0);
                let (id, name) = (info.id, info.name.clone());
                self.spawn_remote(s, info, now);
                self.combat_on_player_joined();
                s.social.resend_profile();
                if s.remotes.contains_key(&id) {
                    self.coop_on_player_joined(s, id);
                    self.lodging_on_player_joined(s, id);
                    self.music_on_player_joined(s);
                    self.charts_on_player_joined(s);
                }
                if !self.host_window_said(s, id) {
                    s.toast(format!("{name} dropped in"));
                }
            }
            ServerMsg::PlayerLeft { id } => {
                let name = s.remote_name(id);
                // The party roster arrives first, so it already says where they went.
                let elsewhere = Self::party_elsewhere(s, id);
                match &elsewhere {
                    Some(z) => godot_print!("[net] player left the zone: {name}#{} -> {z}", id.0),
                    None => godot_print!("[net] player left: {name}#{}", id.0),
                }
                s.quests.stops_talking(id);
                if let Some(mut r) = s.remotes.remove(&id) {
                    r.queue_free();
                }
                self.combat_on_player_left(s, id, elsewhere.is_none());
                self.kit_on_player_left(s, id);
                self.ranged_on_player_left(s, id);
                self.magic_on_player_left(s, id);
                self.coop_on_player_left(s, id);
                self.duel_on_player_left(s, id, elsewhere.is_none());
                self.music_on_player_left(s, id);
                s.toast(match elsewhere {
                    Some(z) => format!("{name} went to {z}"),
                    None => format!("{name} left"),
                });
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
            ServerMsg::AppearanceChanged { id, mut appearance } => {
                appearance.sanitize();
                godot_print!(
                    "[net] appearance changed: {} code={} companion={}",
                    s.remote_name(id),
                    crate::logic::outfit::encode(&appearance),
                    appearance.style.companion
                );
                if let Some(r) = s.remotes.get_mut(&id) {
                    r.bind_mut().set_appearance(&appearance);
                }
                Self::companion_seen(s, id);
            }
            ServerMsg::EntityStates { states } => {
                self.zone_states(s, &states, now, false);
            }
            ServerMsg::Event { from, event } => {
                let _by = fx::by_other(from != PlayerId::ZONE);
                self.handle_event(s, from, event);
            }
            ServerMsg::ZoneWelcome(zw) => {
                self.on_zone_welcome(s, zw, now);
                s.social.resend_profile();
            }
            // (`NetEvent::Clock`)
            ServerMsg::Clock { .. } => {}
            ServerMsg::Party { members } => {
                self.on_party(s, members);
                self.trials_on_party(s);
            }
            msg @ (ServerMsg::StoreAnswer { .. }
            | ServerMsg::Delivery(_)
            | ServerMsg::DeliveriesDone { .. }
            | ServerMsg::Shelf { .. }
            | ServerMsg::StoreChanged(_)
            | ServerMsg::StoredLodging { .. }
            | ServerMsg::WorldPage(_)
            | ServerMsg::Market(_)
            | ServerMsg::MarketNews(_)
            | ServerMsg::ChestLog { .. }) => self.store_on_msg(s, msg),
            msg @ (ServerMsg::Dusk { .. } | ServerMsg::DuskRefused(_)) => self.dusk_on_msg(s, msg),
            // Answered by the network thread (`net.rs`).
            ServerMsg::Prove { .. } | ServerMsg::TheWorld { .. } => {}
            // Unpacked by the network thread (`net.rs`).
            ServerMsg::Bundle { .. } => {}
            msg @ (ServerMsg::LampNow { .. }
            | ServerMsg::LampNo { .. }
            | ServerMsg::MyLamps { .. }) => {
                self.lamps_on_msg(s, msg);
            }
            ServerMsg::DevTools { allowed } => self.dev_on_let(s, allowed),
            ServerMsg::DevUsed { id, name } => self.dev_on_used(s, id, &name),
            ServerMsg::Gone8 | ServerMsg::Gone18 => {}
        }
    }

    /// Something happened in the zone or the world: said by another player, or by the zone itself
    /// ([`PlayerId::ZONE`]), whoever runs it.
    fn handle_event(&mut self, s: &mut Session, from: PlayerId, event: GameEvent) {
        if from != PlayerId::ZONE && zone_says(&event) {
            return;
        }
        self.coop_observe(s, from, &event);
        match event {
            GameEvent::Attack { .. } => {
                // Remote slash VFX hook; the puppet's anim state already shows the swing.
            }
            GameEvent::EntityDied {
                entity,
                xp,
                pos,
                kind,
                ..
            } => {
                self.rare_fell(s, entity, kind);
                self.enc_kill_rewards(s, entity, xp, V2::from_arr(pos));
            }
            GameEvent::LootFound { name, .. } => {
                let who = s.remote_name(from);
                s.toast(format!("{who} found {name}"));
            }
            GameEvent::Chat { text } => self.social_on_chat(s, from, &text),
            GameEvent::DeedDone { deed, step } => self.deeds_on_event(s, from, deed, step),
            GameEvent::Emote { id } => self.social_on_emote(s, from, id),
            GameEvent::Profile(p) => self.social_on_profile(s, from, p),
            GameEvent::SkillLevelUp {
                skill,
                level,
                combat,
                ..
            } => self.skills_on_remote_level_up(s, from, skill, level, combat),
            GameEvent::Talking { active } => self.quests_on_remote_talking(s, from, active),
            GameEvent::GroupPhoto { pos, radius, secs } => {
                self.photo_on_event(s, from, pos, radius, secs)
            }
            ev @ (GameEvent::Ping { .. }
            | GameEvent::Trade { .. }
            | GameEvent::WorldEventState { .. }
            | GameEvent::WorldEventPoints { .. }) => self.coop_handle_event(s, from, ev),
            ev @ (GameEvent::TrialState(_)
            | GameEvent::TrialAct { .. }
            | GameEvent::TrialNotice { .. }) => self.trials_handle_event(s, from, ev),
            ev @ (GameEvent::GiantState(_)
            | GameEvent::GiantAct { .. }
            | GameEvent::GiantNotice { .. }) => self.giant_on_event(s, ev),
            ev @ (GameEvent::HaulState(_)
            | GameEvent::HaulAct { .. }
            | GameEvent::HaulNotice { .. }) => self.haul_on_event(s, ev),
            GameEvent::LampWork { post, what, arg } => {
                self.lamps_on_work(s, from, post, what, arg);
            }
            ev @ (GameEvent::ShotLoosed { .. } | GameEvent::ShotEnded { .. }) => {
                self.ranged_on_event(s, from, ev)
            }
            ev @ (GameEvent::FocusCast { .. } | GameEvent::FocusLit { .. }) => {
                self.magic_on_event(s, from, ev)
            }
            GameEvent::Lodging { to, msg } => self.lodging_handle_event(s, from, to, msg),
            GameEvent::Companion { act } => self.companion_on_event(s, from, act),
            GameEvent::Music { msg, .. } => self.music_on_event(s, from, msg),
            GameEvent::Duel { to, msg } => self.duel_on_event(s, from, to, msg),
            GameEvent::Dev { line } => {
                if from == PlayerId::ZONE {
                    self.dev_told(&line);
                }
            }
            ev @ (GameEvent::Gathering { .. }
            | GameEvent::Gathered { .. }
            | GameEvent::CampFeast { .. }) => self.prof_on_event(s, from, ev),
            other => self.handle_combat_event(s, from, other),
        }
    }

    /// Connection line for the HUD.
    fn net_line(&self, s: &Session) -> NetLine {
        if let Some(l) = ui_tour::fake(|f| f.net.clone()) {
            return l;
        }
        match (&s.net, s.my_id) {
            (None, _) if s.online.target.is_some() => NetLine::Offline,
            (None, _) => NetLine::Solo,
            (Some(_), None) => NetLine::Connecting(
                s.online
                    .target
                    .as_ref()
                    .map_or_else(|| "?".into(), Target::on_the_hud),
            ),
            (Some(_), Some(_)) => NetLine::Online {
                world: match &s.online.target {
                    Some(t @ Target::Code(_)) => {
                        // (A long name would reach into the middle of the HUD.)
                        let host = super::hud::short_world(&s.online.host);
                        format!("In {}", t.world_name(&s.world_code, &host))
                    }
                    _ => s.online.world_name(&s.world_code),
                },
                hosted: matches!(s.online.target, Some(Target::Own | Target::Code(_))),
                relayed: matches!(s.online.target, Some(Target::Code(_)))
                    && matches!(self.online_route(), Some((Route::Relayed, _))),
                silent: Self::online_silence(s),
                host: matches!(s.online.target, Some(Target::Own)),
                players: s.zone.party.len().max(s.remotes.len() + 1),
            },
        }
    }
}
