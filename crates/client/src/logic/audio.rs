//! Engine-free audio logic: the event table (built from `assets/audio/sfx/manifest.json`),
//! per-event mix rules, variation picking, polyphony/cooldown limiting, distance culling, the
//! music state machine and persisted volume settings. The Godot side (`nodes::audio`) only owns
//! players and buses.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::loot::Rng;

pub const SFX_MANIFEST: &str = "res://assets/audio/sfx/manifest.json";
pub const MUSIC_MANIFEST: &str = "res://assets/audio/music/manifest.json";

/// Audio buses (see `godot/default_bus_layout.tres`). Every bus except Master sends to Master.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Bus {
    Master,
    Music,
    Sfx,
    Ui,
    Ambience,
    /// Dangers and calls for help (`logic/sounds.rs` says which).
    Warnings,
    /// Other players' instruments (`nodes/music_voices.rs`).
    Players,
}

impl Bus {
    pub const ALL: [Bus; 7] = [
        Bus::Master,
        Bus::Music,
        Bus::Sfx,
        Bus::Warnings,
        Bus::Ui,
        Bus::Ambience,
        Bus::Players,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Bus::Master => "Master",
            Bus::Music => "Music",
            Bus::Sfx => "SFX",
            Bus::Ui => "UI",
            Bus::Ambience => "Ambience",
            Bus::Warnings => "Warnings",
            Bus::Players => "Players' music",
        }
    }
}

/// Well-known event names (as written in the SFX manifest's `event` field).
pub mod ev {
    pub const SWING: &str = "player_attack_swing";
    pub const HIT: &str = "player_attack_hit_enemy";
    pub const CLANK: &str = "player_attack_hit_wall";
    pub const POGO: &str = "player_down_slash_bounce";
    pub const JUMP: &str = "player_jump";
    pub const LAND: &str = "player_land";
    pub const DASH: &str = "player_dash";
    pub const FOOTSTEP: &str = "player_footstep";
    pub const HURT: &str = "player_damaged";
    pub const DIED: &str = "player_died";
    pub const HEAL: &str = "player_heal";
    pub const LOW_HEALTH: &str = "player_low_health";
    pub const WALL_SLIDE: &str = "player_wall_slide";
    pub const ENEMY_HURT: &str = "enemy_damaged";
    pub const ENEMY_DIED: &str = "crawler_died";
    pub const ENEMY_IDLE: &str = "crawler_idle";
    pub const ENEMY_SPAWNED: &str = "enemy_spawned";
    pub const ENEMY_ATTACK: &str = "flyer_dive_attack";
    pub const BOSS_ROAR: &str = "boss_roar";
    pub const COIN: &str = "coin_picked_up";
    pub const ITEM: &str = "item_picked_up";
    pub const RARE_ITEM: &str = "rare_item_dropped";
    pub const EQUIP: &str = "item_equipped";
    pub const LEVEL_UP: &str = "player_level_up";
    pub const UI_MOVE: &str = "ui_focus_changed";
    pub const UI_CONFIRM: &str = "ui_accept";
    pub const UI_CANCEL: &str = "ui_cancel";
    pub const JOINED: &str = "coop_player_joined";
    pub const LEFT: &str = "coop_player_left";
    pub const AMBIENCE_CAVE: &str = "ambience_cave";
    pub const CHECKPOINT: &str = "checkpoint_activated";
    pub const CHEST: &str = "chest_opened";
    pub const INVENTORY_OPEN: &str = "inventory_opened";
    pub const INVENTORY_CLOSE: &str = "inventory_closed";
    pub const WAYPOINT: &str = "waypoint_activated";
    pub const WAYPOINT_TRAVEL: &str = "waypoint_travel";
    /// Someone rests at a shrine or waypoint, here.
    pub const REST: &str = "world_rested";
    /// Someone rested elsewhere in the world: the fallen return here too.
    pub const REST_FAR: &str = "world_rested_far";
    /// The first win over a mini-boss, the first of a rare foe.
    pub const MINI_REWARD: &str = "mini_reward";
    pub const FOOTSTEP_MOSS: &str = "footstep_moss";
    pub const FOOTSTEP_CRYSTAL: &str = "footstep_crystal";
    pub const FOOTSTEP_METAL: &str = "footstep_metal";
    pub const FOOTSTEP_WOOD: &str = "footstep_wood";
    pub const AMBIENCE_CRYSTAL: &str = "ambience_crystal";
    // Professions (`sfx/professions`).
    pub const PROF_STRIKE: &str = "prof_strike";
    pub const PROF_STRIKE_PERFECT: &str = "prof_strike_perfect";
    pub const PROF_CRYSTAL: &str = "prof_crystal";
    pub const PROF_CUT: &str = "prof_cut";
    pub const PROF_SNAP_SHUT: &str = "prof_snap_shut";
    pub const PROF_REEL_LOOP: &str = "prof_reel_loop";
    pub const PROF_LINE_SNAP: &str = "prof_line_snap";
    pub const PROF_SPLASH: &str = "prof_splash";
    pub const PROF_PRY: &str = "prof_pry";
    pub const PROF_JAM: &str = "prof_jam";
    pub const PROF_SIZZLE: &str = "prof_sizzle";
    pub const PROF_BUBBLE: &str = "prof_bubble";
    pub const CAMPFIRE_LOOP: &str = "campfire_loop";
    pub const BOMB_THROW: &str = "bomb_throw";
    pub const BOMB_POP: &str = "bomb_pop";
    // Cosmetics (`sfx/ui`, `sfx/world`).
    pub const DRESSING_OPEN: &str = "dressing_open";
    pub const DRESSING_CLOSE: &str = "dressing_close";
    pub const DYE_TICK: &str = "dye_tick";
    pub const CLOTH_RUSTLE: &str = "cloth_rustle";
    pub const COSMETIC_UNLOCK: &str = "cosmetic_unlock";
    pub const CAMERA_SHUTTER: &str = "camera_shutter";
    pub const COMPANION_IDLE: &str = "companion_idle";
    pub const COMPANION_CHIRP_SMALL: &str = "companion_chirp_small";
    pub const COMPANION_CHIRP_MID: &str = "companion_chirp_mid";
    pub const COMPANION_PET: &str = "companion_pet";
    pub const COMPANION_NOSE: &str = "companion_nose";
    pub const COMPANION_FOUND: &str = "companion_found";
    pub const MIRROR_SHIMMER: &str = "mirror_shimmer";
    pub const AMBIENCE_FOUNDRY: &str = "ambience_foundry";
    // Co-op (`game/coop*.rs`).
    pub const PING_HERE: &str = "ping_here";
    pub const PING_HELP: &str = "ping_help";
    pub const PING_LOOT: &str = "ping_loot";
    pub const PING_DANGER: &str = "ping_danger";
    pub const EVENT_HORN: &str = "event_horn";
    pub const EVENT_START: &str = "event_start";
    pub const EVENT_FANFARE: &str = "event_fanfare";
    pub const TRADE_REQUEST: &str = "trade_request";
    pub const TRADE_DONE: &str = "trade_done";
    pub const TRAVEL_HUM: &str = "travel_hum_loop";
    pub const KINDRED_STRIKE: &str = "kindred_strike";
    pub const SHARED_HEARTH: &str = "shared_hearth_loop";
    pub const AMBIENCE_GALE: &str = "ambience_gale";
    // The Slackwater's tides (`nodes/water.rs`).
    pub const TIDE_BELL: &str = "tide_bell";
    pub const TIDE_RISE: &str = "tide_rise";
    pub const WATER_SPLASH: &str = "water_splash";
    pub const WATER_KICK: &str = "water_kick";
    pub const AMBIENCE_TIDE: &str = "ambience_tide";
    // The Plumbless's hollows (docs/PLUMBLESS.md): the chime before a turn, then the change.
    pub const HOLLOW_TURN: &str = "hollow_turn";
    pub const HOLLOW_LIGHT: &str = "hollow_light";
    pub const HOLLOW_HEAVY: &str = "hollow_heavy";
    pub const AMBIENCE_DUSK: &str = "ambience_dusk";
    // The Eaves' daylight (docs/EAVES.md): a light comes, is about to go; a wakelamp wakes, goes out, is capped.
    pub const LIGHT_ON: &str = "light_on";
    pub const LIGHT_GOING: &str = "light_going";
    pub const LAMP_WAKE: &str = "lamp_wake";
    pub const LAMP_OUT: &str = "lamp_out";
    pub const LAMP_CAP: &str = "lamp_cap";
    pub const AMBIENCE_EAVES: &str = "ambience_eaves";
    pub const WEATHER_RAIN: &str = "weather_rain";
    pub const WEATHER_ASH: &str = "weather_ash";
    pub const WEATHER_GLASS: &str = "weather_glass";
    pub const WEATHER_DRAUGHT: &str = "weather_draught";
    pub const WEATHER_MIST: &str = "weather_mist";
    pub const WEATHER_SPORES: &str = "weather_spores";
    // Polish round: cues that had no sound or borrowed an unrelated one.
    pub const TRADE_OPEN: &str = "trade_open";
    pub const TRADE_READY: &str = "trade_ready";
    pub const EVENT_FAIL: &str = "event_fail";
    pub const UI_TAB: &str = "ui_tab";
    pub const UI_LOCKED: &str = "ui_locked";
    pub const SOUNDING_CLEAR: &str = "sounding_clear";
    pub const SOUNDING_VOTE: &str = "sounding_vote";
    // Lodgings (`game/lodging.rs`, `game/lodging_edit.rs`).
    pub const LODGE_PLACE: &str = "lodge_place";
    pub const LODGE_PICKUP: &str = "lodge_pickup";
    pub const LODGE_FLIP: &str = "lodge_flip";
    pub const LODGE_STORE: &str = "lodge_store";
    pub const LODGE_DOOR: &str = "lodge_door";
    // Ranged combat (docs/RANGED.md). `SLING_WHIRL` loops.
    pub const BOW_DRAW: &str = "bow_draw";
    pub const BOW_LOOSE: &str = "bow_loose";
    pub const ARBALEST_CRANK: &str = "arbalest_crank";
    pub const ARBALEST_READY: &str = "arbalest_ready";
    pub const ARBALEST_LOOSE: &str = "arbalest_loose";
    pub const SLING_WHIRL: &str = "sling_whirl";
    pub const SLING_THROW: &str = "sling_throw";
    pub const STONE_SKIP: &str = "stone_skip";
    pub const STONE_SHATTER: &str = "stone_shatter";
    pub const SHOT_HIT_FLESH: &str = "shot_hit_flesh";
    pub const SHOT_HIT_STONE: &str = "shot_hit_stone";
    pub const SHOT_HIT_SHIELD: &str = "shot_hit_shield";
    pub const QUIVER_EMPTY: &str = "quiver_empty";
    pub const QUIVER_REFILL: &str = "quiver_refill";
    // Magic (docs/MAGIC.md). `WISP_HUM` loops.
    pub const WISP_OUT: &str = "wisp_out";
    pub const WISP_HUM: &str = "wisp_hum";
    pub const WISP_HOME: &str = "wisp_home";
    pub const WISP_BURST: &str = "wisp_burst";
    pub const NEEDLE_THROW: &str = "needle_throw";
    pub const KNOT_TIE: &str = "knot_tie";
    pub const THREADS_SNAP: &str = "threads_snap";
    pub const COAL_LOB: &str = "coal_lob";
    pub const SMOULDER_LIGHT: &str = "smoulder_light";
    pub const SMOULDER_FLARE: &str = "smoulder_flare";
    pub const CAST_HIT: &str = "cast_hit";
    pub const GLOW_BRIGHT: &str = "glow_bright";
    pub const GLOW_GUTTER: &str = "glow_gutter";
    pub const LIMN_STRIKE: &str = "limn_strike";
    // Lantern Trials (`game/trials.rs`).
    pub const TRIAL_BELL: &str = "trial_bell";
    pub const TRIAL_PLATE: &str = "trial_plate";
    pub const TRIAL_LOCK: &str = "trial_lock";
    pub const TRIAL_TETHER_SNAP: &str = "trial_tether_snap";
    pub const TRIAL_LANTERN: &str = "trial_lantern";
    // The Dead Mile (docs/LAMP_CART.md). `HAUL_ROLLS` loops.
    pub const HAUL_ROLLS: &str = "haul_rolls";
    pub const HAUL_POUR: &str = "haul_pour";
    pub const HAUL_PLANK: &str = "haul_plank";
    pub const HAUL_SHUTTER: &str = "haul_shutter";
    pub const HAUL_DARK: &str = "haul_dark";
    pub const HAUL_SPILL: &str = "haul_spill";
    // Old Fathom and its ravels (docs/OLD_FATHOM.md). `FATHOM_WINCH` loops.
    pub const FATHOM_HORN: &str = "fathom_horn";
    pub const FATHOM_RISE: &str = "fathom_rise";
    pub const FATHOM_GRIP: &str = "fathom_grip";
    pub const FATHOM_LIFT: &str = "fathom_lift";
    pub const FATHOM_SLAP: &str = "fathom_slap";
    pub const FATHOM_DRAW: &str = "fathom_draw";
    pub const FATHOM_SWEEP: &str = "fathom_sweep";
    pub const FATHOM_TAP: &str = "fathom_tap";
    pub const FATHOM_DRUM: &str = "fathom_drum";
    pub const FATHOM_COCK: &str = "fathom_cock";
    pub const FATHOM_FLICK: &str = "fathom_flick";
    pub const FATHOM_BREATH: &str = "fathom_breath";
    pub const FATHOM_SIGH: &str = "fathom_sigh";
    pub const FATHOM_SWELL: &str = "fathom_swell";
    pub const FATHOM_HUM: &str = "fathom_hum";
    pub const FATHOM_TREMBLE: &str = "fathom_tremble";
    pub const FATHOM_SHAKE: &str = "fathom_shake";
    pub const FATHOM_SHED: &str = "fathom_shed";
    pub const FATHOM_UNDONE: &str = "fathom_undone";
    pub const FATHOM_WINDING: &str = "fathom_winding";
    pub const FATHOM_REACH: &str = "fathom_reach";
    pub const FATHOM_COVER: &str = "fathom_cover";
    pub const FATHOM_HAUL: &str = "fathom_haul";
    pub const FATHOM_WINCH: &str = "fathom_winch";
    pub const FATHOM_WINCH_HOME: &str = "fathom_winch_home";
    pub const FATHOM_FLARE: &str = "fathom_flare";
    pub const FATHOM_LAMP_LOW: &str = "fathom_lamp_low";
    pub const FATHOM_CONTENT: &str = "fathom_content";
    pub const FATHOM_GIVES: &str = "fathom_gives";
    pub const FATHOM_GOES: &str = "fathom_goes";
    pub const RAVEL_HOP: &str = "ravel_hop";
    pub const RAVEL_UNDONE: &str = "ravel_undone";
    pub const RAVEL_IDLE: &str = "ravel_idle";
}

/// How one event is mixed and limited.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventMix {
    pub bus: Bus,
    pub volume_db: f32,
    /// Random volume offset in ±dB.
    pub volume_jitter_db: f32,
    /// Random pitch scale offset (±, e.g. 0.06 = ±6%).
    pub pitch_jitter: f32,
    /// Max simultaneous voices of this event; the oldest voice is stolen beyond that.
    pub max_voices: usize,
    /// Minimum seconds between two starts of this event (protects against stacking).
    pub cooldown: f64,
    /// World sounds from other sources are attenuated/culled beyond this distance (px).
    pub max_distance: f32,
    /// A warning's bus and volume while the player has not set the Warnings volume.
    pub unset: Option<(Bus, f32)>,
}

impl EventMix {
    const fn sfx(volume_db: f32, max_voices: usize, cooldown: f64) -> Self {
        Self {
            bus: Bus::Sfx,
            volume_db,
            volume_jitter_db: 1.5,
            pitch_jitter: 0.06,
            max_voices,
            cooldown,
            max_distance: 420.0,
            unset: None,
        }
    }

    const fn ui(volume_db: f32, cooldown: f64) -> Self {
        Self {
            bus: Bus::Ui,
            volume_db,
            volume_jitter_db: 0.0,
            pitch_jitter: 0.0,
            max_voices: 2,
            cooldown,
            max_distance: f32::INFINITY,
            unset: None,
        }
    }

    /// The mix to play with: with a settings file from before the Warnings volume, warnings stay
    /// on the bus they came from until the player moves that slider.
    pub fn with(self, v: &VolumeSettings) -> Self {
        match self.unset {
            Some((bus, volume_db)) if v.warnings.is_none() => Self {
                bus,
                volume_db,
                ..self
            },
            _ => self,
        }
    }
}

/// Mix rules per event; unknown events get [`default_mix`] for their manifest category. Warnings
/// have a volume of their own and are, at the volumes the game starts with, as loud as the rest of
/// their kind.
pub fn event_mix(event: &str, category: &str) -> EventMix {
    let mut mix = base_mix(event, category);
    if super::sounds::is_warning(event) {
        let v = VolumeSettings::default();
        mix.unset = Some((mix.bus, mix.volume_db));
        mix.volume_db += linear_to_db(v.get(mix.bus)) - linear_to_db(v.get(Bus::Warnings));
        mix.bus = Bus::Warnings;
    }
    mix
}

/// How far Old Fathom is heard (px): from one end of its landing to the other.
const FATHOM_EARSHOT: f32 = 1100.0;

fn base_mix(event: &str, category: &str) -> EventMix {
    use ev::*;
    match event {
        SWING => EventMix::sfx(-4.0, 4, 0.03),
        HIT => EventMix::sfx(-1.0, 4, 0.03),
        CLANK => EventMix::sfx(-5.0, 2, 0.08),
        POGO => EventMix::sfx(-3.0, 2, 0.05),
        JUMP => EventMix::sfx(-8.0, 2, 0.05),
        LAND => EventMix::sfx(-7.0, 2, 0.08),
        DASH => EventMix::sfx(-5.0, 2, 0.1),
        FOOTSTEP | FOOTSTEP_MOSS | FOOTSTEP_CRYSTAL | FOOTSTEP_METAL | FOOTSTEP_WOOD => EventMix {
            volume_jitter_db: 2.5,
            pitch_jitter: 0.1,
            ..EventMix::sfx(-15.0, 3, 0.06)
        },
        HURT => EventMix::sfx(-2.0, 2, 0.1),
        DIED => EventMix::sfx(-2.0, 1, 0.5),
        HEAL => EventMix::sfx(-4.0, 1, 0.2),
        REST => EventMix {
            pitch_jitter: 0.0,
            max_distance: 420.0,
            ..EventMix::sfx(-4.0, 2, 0.5)
        },
        REST_FAR => EventMix {
            pitch_jitter: 0.0,
            ..EventMix::ui(-11.0, 1.0)
        },
        LOW_HEALTH => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-9.0, 1, 0.6)
        },
        WALL_SLIDE => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-10.0, 4, 0.0)
        },
        ENEMY_HURT => EventMix::sfx(-5.0, 3, 0.05),
        ENEMY_DIED => EventMix::sfx(-3.0, 3, 0.05),
        ENEMY_IDLE => EventMix {
            max_distance: 260.0,
            ..EventMix::sfx(-12.0, 2, 1.5)
        },
        ENEMY_SPAWNED => EventMix {
            max_distance: 300.0,
            ..EventMix::sfx(-10.0, 2, 0.3)
        },
        ENEMY_ATTACK => EventMix {
            pitch_jitter: 0.12,
            ..EventMix::sfx(-11.0, 2, 0.25)
        },
        UI_MOVE => EventMix::ui(-10.0, 0.04),
        UI_TAB => EventMix::ui(-9.0, 0.05),
        UI_LOCKED => EventMix::ui(-6.0, 0.15),
        TRADE_OPEN | TRADE_READY | SOUNDING_VOTE => EventMix::ui(-6.0, 0.2),
        UI_CONFIRM => EventMix::ui(-6.0, 0.05),
        UI_CANCEL => EventMix::ui(-6.0, 0.05),
        JOINED | LEFT => EventMix::ui(-4.0, 0.3),
        LEVEL_UP => EventMix::ui(-3.0, 0.5),
        COIN | ITEM | EQUIP => EventMix {
            pitch_jitter: 0.05,
            ..EventMix::ui(-6.0, 0.04)
        },
        RARE_ITEM => EventMix::ui(-3.0, 0.3),
        AMBIENCE_CAVE | AMBIENCE_CRYSTAL | AMBIENCE_FOUNDRY | AMBIENCE_GALE | AMBIENCE_TIDE
        | AMBIENCE_DUSK | AMBIENCE_EAVES => EventMix {
            bus: Bus::Ambience,
            ..EventMix::ui(-8.0, 0.0)
        },
        // Over that bed at full strength, under everything else.
        WEATHER_RAIN | WEATHER_ASH | WEATHER_GLASS | WEATHER_DRAUGHT | WEATHER_MIST
        | WEATHER_SPORES => EventMix {
            bus: Bus::Ambience,
            ..EventMix::ui(
                match event {
                    WEATHER_ASH => -10.0,
                    WEATHER_MIST => -12.0,
                    WEATHER_DRAUGHT => -13.0,
                    WEATHER_GLASS => -18.0,
                    // A steady tone, and hardly to be there.
                    WEATHER_SPORES => -21.0,
                    _ => -14.0,
                },
                0.0,
            )
        },
        "hazard_conveyor" => EventMix {
            max_distance: 300.0,
            ..EventMix::sfx(-14.0, 1, 0.0)
        },
        "hazard_steam_vent" | "hazard_vent_warning" => EventMix {
            max_distance: 320.0,
            ..EventMix::sfx(-9.0, 3, 0.1)
        },
        ev::TIDE_BELL | ev::TIDE_RISE => EventMix {
            max_distance: 420.0,
            ..EventMix::sfx(-8.0, 2, 0.4)
        },
        // A cue to act on: always the same pitch and level.
        ev::HOLLOW_TURN => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            max_distance: 420.0,
            ..EventMix::sfx(-8.0, 2, 0.4)
        },
        // The same: a creak, whenever a light is about to go.
        ev::LIGHT_GOING => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            max_distance: 420.0,
            ..EventMix::sfx(-8.0, 2, 0.4)
        },
        ev::LIGHT_ON | ev::LAMP_WAKE | ev::LAMP_OUT | ev::LAMP_CAP => EventMix {
            max_distance: 360.0,
            ..EventMix::sfx(-10.0, 3, 0.2)
        },
        // The light file is about 6 dB hotter than the heavy one.
        ev::HOLLOW_LIGHT => EventMix::sfx(-14.0, 2, 0.4),
        ev::HOLLOW_HEAVY => EventMix::sfx(-8.0, 2, 0.4),
        ev::WATER_SPLASH => EventMix::sfx(-8.0, 3, 0.12),
        ev::WATER_KICK => EventMix::sfx(-11.0, 2, 0.1),
        "swarm_buzz" | "burrower_dig" => EventMix {
            max_distance: 240.0,
            ..EventMix::sfx(-13.0, 2, 1.2)
        },
        // Quests / dialogue (`sfx/dialogue`, `sfx/ui/quest_*`): on the UI bus, blips quiet
        // and rate limited.
        e if e.starts_with("dialogue_blip") => EventMix::ui(-14.0, 0.05),
        "dialogue_open" => EventMix::ui(-10.0, 0.2),
        "quest_accepted" | "quest_complete" => EventMix::ui(-4.0, 0.5),
        // Co-op: pings are short and rate limited by the ping cooldown already; the event
        // horn / sting / fanfare stand out; the loops sit under the action.
        ev::PING_HERE | ev::PING_HELP | ev::PING_LOOT | ev::PING_DANGER => EventMix::ui(-6.0, 0.1),
        ev::EVENT_HORN => EventMix::ui(-5.0, 2.0),
        ev::EVENT_START | ev::EVENT_FANFARE => EventMix::ui(-4.0, 1.0),
        ev::TRADE_REQUEST | ev::TRADE_DONE => EventMix::ui(-6.0, 0.3),
        ev::KINDRED_STRIKE => EventMix::ui(-8.0, 0.3),
        ev::TRAVEL_HUM => EventMix::ui(-12.0, 0.0),
        ev::SHARED_HEARTH => EventMix::ui(-14.0, 0.0),
        "quest_updated" => EventMix::ui(-8.0, 0.2),
        "skill_level_up" => EventMix::ui(-4.0, 0.5),
        // Professions: the local player's checks (no distance), other players' at the node.
        ev::PROF_REEL_LOOP => EventMix::sfx(-12.0, 1, 0.0),
        ev::CAMPFIRE_LOOP => EventMix {
            max_distance: 220.0,
            ..EventMix::sfx(-10.0, 1, 0.0)
        },
        ev::PROF_STRIKE | ev::PROF_CUT | ev::PROF_PRY => EventMix::sfx(-6.0, 3, 0.05),
        ev::PROF_STRIKE_PERFECT | ev::PROF_CRYSTAL => EventMix::sfx(-8.0, 2, 0.1),
        ev::PROF_SIZZLE | ev::PROF_BUBBLE => EventMix::ui(-8.0, 0.3),
        ev::BOMB_POP => EventMix::sfx(-4.0, 3, 0.05),
        ev::DYE_TICK => EventMix::ui(-10.0, 0.04),
        ev::CLOTH_RUSTLE => EventMix::ui(-8.0, 0.08),
        // One cooldown per event keeps a crowd of companions from chattering.
        ev::COMPANION_IDLE | ev::COMPANION_CHIRP_SMALL | ev::COMPANION_CHIRP_MID => EventMix {
            max_distance: 200.0,
            ..EventMix::sfx(-14.0, 2, 1.0)
        },
        ev::COMPANION_PET => EventMix {
            max_distance: 200.0,
            ..EventMix::sfx(-8.0, 2, 0.5)
        },
        // A cue to act on: always the same pitch and level.
        ev::COMPANION_NOSE => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-8.0, 1, 1.0)
        },
        ev::COMPANION_FOUND => EventMix::ui(-4.0, 0.5),
        "skill_node_learned" => EventMix::ui(-6.0, 0.1),
        // Ranged combat: looses and impacts come several times a second, so they sit under the
        // melee swings and hits; the cooldowns make one sound of a three-arrow fan.
        ev::BOW_DRAW => EventMix::sfx(-10.0, 1, 0.1),
        ev::BOW_LOOSE => EventMix::sfx(-4.0, 3, 0.05),
        ev::ARBALEST_CRANK => EventMix::sfx(-9.0, 1, 0.15),
        ev::ARBALEST_READY => EventMix {
            pitch_jitter: 0.02,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-5.0, 1, 0.2)
        },
        ev::ARBALEST_LOOSE => EventMix::sfx(-1.0, 2, 0.08),
        ev::SLING_WHIRL => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-14.0, 2, 0.0)
        },
        ev::SLING_THROW => EventMix::sfx(-5.0, 3, 0.05),
        ev::STONE_SKIP => EventMix::sfx(-3.0, 3, 0.04),
        ev::STONE_SHATTER => EventMix::sfx(0.0, 2, 0.08),
        ev::SHOT_HIT_FLESH => EventMix::sfx(-1.0, 4, 0.04),
        ev::SHOT_HIT_STONE => EventMix::sfx(-6.0, 3, 0.05),
        ev::SHOT_HIT_SHIELD => EventMix::sfx(-5.0, 2, 0.08),
        ev::QUIVER_EMPTY => EventMix {
            pitch_jitter: 0.03,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-5.0, 1, 0.2)
        },
        ev::QUIVER_REFILL => EventMix::sfx(-12.0, 1, 0.12),
        // Magic: casts come as often as shots do and sit at their level; the specials stand out.
        ev::WISP_OUT => EventMix::sfx(-7.0, 2, 0.08),
        ev::WISP_HUM => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-20.0, 2, 0.0)
        },
        ev::WISP_HOME => EventMix::sfx(-11.0, 2, 0.1),
        ev::WISP_BURST => EventMix::sfx(0.0, 2, 0.1),
        ev::NEEDLE_THROW => EventMix::sfx(-7.0, 3, 0.05),
        ev::KNOT_TIE => EventMix::sfx(-7.0, 3, 0.05),
        ev::THREADS_SNAP => EventMix::sfx(-6.0, 2, 0.1),
        ev::COAL_LOB => EventMix::sfx(-5.0, 3, 0.05),
        ev::SMOULDER_LIGHT => EventMix::sfx(-4.0, 3, 0.06),
        ev::SMOULDER_FLARE => EventMix::sfx(-2.0, 2, 0.1),
        ev::CAST_HIT => EventMix::sfx(-4.0, 3, 0.05),
        // Heard at every climb into the bright band: quiet, and always the same.
        ev::GLOW_BRIGHT => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-12.0, 1, 0.3)
        },
        ev::GLOW_GUTTER => EventMix {
            pitch_jitter: 0.02,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-4.0, 1, 0.3)
        },
        ev::LIMN_STRIKE => EventMix::sfx(-2.0, 3, 0.05),
        // Old Fathom (`tools/audiogen/build_fathom.py`). It is as wide as its landing: what it does
        // at one end is heard at the other. Its voice and the lamp's glass are in the key of its
        // theme, so their pitch stays.
        ev::FATHOM_HORN => EventMix::ui(-7.0, 2.0),
        ev::FATHOM_RISE
        | ev::FATHOM_HUM
        | ev::FATHOM_SWELL
        | ev::FATHOM_CONTENT
        | ev::FATHOM_GOES
        | ev::FATHOM_FLARE => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            max_distance: FATHOM_EARSHOT,
            ..EventMix::sfx(-6.0, 1, 0.5)
        },
        // Cues to act on: always the same.
        ev::FATHOM_COVER | ev::FATHOM_LAMP_LOW | ev::FATHOM_HAUL => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            max_distance: FATHOM_EARSHOT,
            ..EventMix::sfx(-3.0, 1, 0.5)
        },
        ev::FATHOM_SLAP | ev::FATHOM_UNDONE => EventMix {
            max_distance: FATHOM_EARSHOT,
            ..EventMix::sfx(-2.0, 2, 0.1)
        },
        // Four fingers, one after the other, and maybe of both hands.
        ev::FATHOM_DRUM => EventMix {
            max_distance: FATHOM_EARSHOT,
            ..EventMix::sfx(-5.0, 4, 0.04)
        },
        // It goes on for ten minutes: under everything else.
        ev::HAUL_ROLLS => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-13.0, 1, 0.0)
        },
        ev::HAUL_POUR | ev::HAUL_PLANK | ev::HAUL_SHUTTER => EventMix::sfx(-5.0, 2, 0.1),
        // (One's own wick: a cue to act on.)
        ev::HAUL_DARK => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-5.0, 1, 1.0)
        },
        ev::HAUL_SPILL => EventMix::sfx(-3.0, 1, 0.5),
        ev::FATHOM_WINCH => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            ..EventMix::sfx(-8.0, 2, 0.0)
        },
        // The quiet end: a small file on purpose.
        ev::FATHOM_GIVES => EventMix {
            max_distance: FATHOM_EARSHOT,
            ..EventMix::sfx(0.0, 1, 0.5)
        },
        e if e.starts_with("fathom_") => EventMix {
            max_distance: FATHOM_EARSHOT,
            ..EventMix::sfx(-6.0, 2, 0.1)
        },
        ev::RAVEL_HOP => EventMix {
            pitch_jitter: 0.12,
            max_distance: 260.0,
            ..EventMix::sfx(-13.0, 3, 0.08)
        },
        ev::RAVEL_IDLE => EventMix {
            pitch_jitter: 0.1,
            max_distance: 260.0,
            ..EventMix::sfx(-9.0, 2, 1.5)
        },
        // Mini-bosses and rare foes (`tools/audiogen/build_minis.py`). Steady, bright sounds are
        // several dB hotter than the ones made of knocks: the first arm of a pair evens them out.
        "grist_wake" | "deadweight_wake" | "weathercock_wake" | "saltwidow_wake"
        | "eavesdrop_wake" | "snuffer_wake" | "sevenfold_wake" => EventMix {
            pitch_jitter: 0.02,
            max_distance: 560.0,
            ..EventMix::sfx(-7.0, 1, 1.0)
        },
        e if e.ends_with("_wake") => EventMix {
            pitch_jitter: 0.02,
            max_distance: 560.0,
            ..EventMix::sfx(-3.0, 1, 1.0)
        },
        "wheeze_own" | "sevenfold_own" | "grist_own" | "siphon_own" | "tollbar_own"
        | "saltwidow_own" => EventMix::sfx(-9.0, 2, 0.2),
        e if e.ends_with("_own") => EventMix::sfx(-5.0, 2, 0.2),
        // What an attentive player notices a rare foe by: over the ambience, under the fight.
        "cutpurse_idle" | "stillshard_idle" | "shoalmother_idle" | "crumbcaller_idle"
        | "cinderstoat_idle" | "glasshare_idle" => EventMix {
            pitch_jitter: 0.03,
            ..EventMix::sfx(-12.0, 1, 1.5)
        },
        e if e.ends_with("_idle") => EventMix {
            pitch_jitter: 0.03,
            ..EventMix::sfx(-9.0, 1, 1.5)
        },
        // The beat of a whole hall: always the same, and one sound however many strike.
        "quarterjack_raise" | "quarterjack_strike" | "halfpast_tock" => EventMix {
            pitch_jitter: 0.0,
            volume_jitter_db: 0.0,
            max_distance: 420.0,
            ..EventMix::sfx(-6.0, 1, 0.3)
        },
        "swathe_breath" => EventMix {
            pitch_jitter: 0.04,
            max_distance: 200.0,
            ..EventMix::sfx(-12.0, 2, 0.4)
        },
        // (The whole arena hears what it is about to do.)
        e if e.starts_with("keeper_") => EventMix {
            pitch_jitter: 0.02,
            max_distance: 700.0,
            ..EventMix::sfx(-5.0, 2, 0.1)
        },
        "mini_reward" => EventMix::ui(-3.0, 0.5),
        "rare_glint" => EventMix::sfx(-14.0, 2, 0.5),
        "mini_crystal_fall" | "mini_foundry_fall" => EventMix::sfx(-6.0, 2, 0.3),
        e if e.starts_with("mini_") && e.ends_with("_fall") => EventMix::sfx(-3.0, 2, 0.3),
        e if e.starts_with("mini_") => EventMix::sfx(-7.0, 2, 0.15),
        e if e.starts_with("rare_") => EventMix::sfx(-7.0, 2, 0.1),
        _ => default_mix(category),
    }
}

pub fn default_mix(category: &str) -> EventMix {
    match category {
        "ui" => EventMix::ui(-6.0, 0.05),
        "world" => EventMix::sfx(-6.0, 2, 0.1),
        _ => EventMix::sfx(-6.0, 3, 0.05),
    }
}

/// One manifest entry (only the fields we use).
#[derive(Debug, Clone, Deserialize)]
struct ManifestSound {
    path: String,
    #[serde(default)]
    category: String,
    event: String,
    #[serde(default, rename = "loop")]
    looping: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct SfxManifest {
    sounds: Vec<ManifestSound>,
}

/// One named event: its variations and mix.
#[derive(Debug, Clone, PartialEq)]
pub struct EventEntry {
    pub paths: Vec<String>,
    pub mix: EventMix,
    pub looping: bool,
}

/// All SFX events by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioBank {
    pub events: BTreeMap<String, EventEntry>,
}

impl AudioBank {
    /// Builds the event table from the SFX manifest. Variants (`_01/_02/_03`) share an event.
    pub fn from_manifest(json: &str) -> Result<Self, serde_json::Error> {
        let m: SfxManifest = serde_json::from_str(json)?;
        let mut bank = AudioBank::default();
        for s in m.sounds {
            let entry = bank
                .events
                .entry(s.event.clone())
                .or_insert_with(|| EventEntry {
                    paths: Vec::new(),
                    mix: event_mix(&s.event, &s.category),
                    looping: s.looping,
                });
            entry.paths.push(s.path);
            entry.looping |= s.looping;
        }
        for e in bank.events.values_mut() {
            e.paths.sort();
        }
        Ok(bank)
    }

    pub fn get(&self, event: &str) -> Option<&EventEntry> {
        self.events.get(event)
    }
}

/// Picks a variation index in `0..n`, never repeating `last` when there is a choice.
pub fn pick_variation(rng: &mut Rng, n: usize, last: Option<usize>) -> usize {
    if n <= 1 {
        return 0;
    }
    match last {
        Some(l) if l < n => {
            let i = rng.below(n as u32 - 1) as usize;
            if i >= l { i + 1 } else { i }
        }
        _ => rng.below(n as u32) as usize,
    }
}

/// Uniform random value in `[-amount, amount]`.
pub fn jitter(rng: &mut Rng, amount: f32) -> f32 {
    if amount <= 0.0 {
        return 0.0;
    }
    let u = rng.below(10_001) as f32 / 10_000.0;
    (u * 2.0 - 1.0) * amount
}

/// Linear gain for a world sound `dist` pixels from the listener (1 at 0, 0 at `max`).
/// Matches Godot's `AudioStreamPlayer2D` attenuation curve with exponent 1.
pub fn distance_gain(dist: f32, max: f32) -> f32 {
    if !max.is_finite() {
        return 1.0;
    }
    if max <= 0.0 {
        return 0.0;
    }
    (1.0 - dist / max).clamp(0.0, 1.0)
}

/// What to do with a request to play an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayDecision {
    Play,
    /// Play, but stop the oldest voice of this event first (polyphony limit).
    StealOldest,
    /// Dropped (cooldown).
    Skip,
}

/// Cooldown + polyphony bookkeeping, and the last variation per event (no immediate repeats).
#[derive(Debug, Clone, Default)]
pub struct VoiceLimiter {
    last_start: HashMap<String, f64>,
    last_variation: HashMap<String, usize>,
}

impl VoiceLimiter {
    /// Decides whether `event` may start at `now` with `active` voices already playing.
    pub fn decide(&mut self, event: &str, mix: &EventMix, now: f64, active: usize) -> PlayDecision {
        if let Some(t) = self.last_start.get(event)
            && now - t < mix.cooldown
        {
            return PlayDecision::Skip;
        }
        self.last_start.insert(event.to_owned(), now);
        if active >= mix.max_voices.max(1) {
            PlayDecision::StealOldest
        } else {
            PlayDecision::Play
        }
    }

    /// Picks the variation for `event` and remembers it.
    pub fn variation(&mut self, rng: &mut Rng, event: &str, n: usize) -> usize {
        let i = pick_variation(rng, n, self.last_variation.get(event).copied());
        self.last_variation.insert(event.to_owned(), i);
        i
    }
}

/// Music tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Track {
    Title,
    /// Exploration music of the current biome (see [`explore_track`]).
    Explore,
    Combat,
    /// Boss fight (forced while a boss is engaged in the zone).
    Boss,
    /// The second boss's own theme (the Kilnwraith).
    Boss2,
    /// The third boss's own theme (the Soughmother).
    Boss3,
    /// The fourth boss's own theme (the Falselight).
    Boss4,
    /// The fifth boss's own theme (the Counterpoise).
    Boss5,
    /// The sixth boss's own theme (the Caretaker).
    Boss6,
    /// The giant for groups (Old Fathom, docs/OLD_FATHOM.md).
    Fathom,
}

impl Track {
    /// Manifest name in the ruins (the default biome); [`Track::name_in`] for any biome.
    pub const fn manifest_name(self) -> &'static str {
        match self {
            Track::Title => "title_menu",
            Track::Explore => "exploration_ruins",
            Track::Combat | Track::Boss => "combat_boss",
            Track::Boss2 => "boss_kilnwraith",
            Track::Boss3 => "boss_soughmother",
            Track::Boss4 => "boss_falselight",
            Track::Boss5 => "boss_counterpoise",
            Track::Boss6 => "boss_caretaker",
            Track::Fathom => "boss_fathom",
        }
    }

    /// Manifest name with the biome's own exploration theme.
    pub fn name_in(self, biome: &str) -> &'static str {
        match self {
            Track::Explore => explore_track(biome),
            t => t.manifest_name(),
        }
    }
}

/// Exploration theme per biome (`zone.biome` ids).
pub fn explore_track(biome: &str) -> &'static str {
    // A lodging (`lodge<n>`): its music box's tune (`logic::lodging::catalog::MUSIC`).
    if let Some(n) = biome.strip_prefix("lodge") {
        let i: usize = n.parse().unwrap_or(0);
        return super::lodging::catalog::MUSIC
            .get(i)
            .map_or("exploration_hub", |m| m.1);
    }
    match biome {
        "crystal" => "exploration_caverns",
        "foundry" => "exploration_foundry",
        "gale" => "exploration_gale",
        "tide" => "exploration_tide",
        "dusk" => "exploration_dusk",
        "eaves" => "exploration_eaves",
        // Lanternrest (the start zone) has its own theme.
        "hub" => "exploration_hub",
        _ => "exploration_ruins",
    }
}

/// Ambience bed per biome.
pub fn ambience_event(biome: &str) -> &'static str {
    match biome {
        "crystal" => ev::AMBIENCE_CRYSTAL,
        "foundry" => ev::AMBIENCE_FOUNDRY,
        "gale" => ev::AMBIENCE_GALE,
        "tide" => ev::AMBIENCE_TIDE,
        "dusk" => ev::AMBIENCE_DUSK,
        "eaves" => ev::AMBIENCE_EAVES,
        _ => ev::AMBIENCE_CAVE,
    }
}

/// The loop of a weather over that bed (docs/WEATHER_AND_PHOTOS.md).
pub fn weather_event(kind: super::weather::Kind) -> Option<&'static str> {
    use super::weather::Kind;
    match kind {
        Kind::Rain => Some(ev::WEATHER_RAIN),
        Kind::Ash => Some(ev::WEATHER_ASH),
        Kind::Glass => Some(ev::WEATHER_GLASS),
        Kind::Draught => Some(ev::WEATHER_DRAUGHT),
        Kind::Mist => Some(ev::WEATHER_MIST),
        Kind::Spores => Some(ev::WEATHER_SPORES),
        Kind::Clear => None,
    }
}

/// Footstep event per surface (`logic::zone::Surface`).
pub fn footstep_event(surface: super::zone::Surface) -> &'static str {
    use super::zone::Surface;
    match surface {
        Surface::Stone => ev::FOOTSTEP,
        Surface::Moss => ev::FOOTSTEP_MOSS,
        Surface::Crystal => ev::FOOTSTEP_CRYSTAL,
        Surface::Metal => ev::FOOTSTEP_METAL,
        Surface::Wood => ev::FOOTSTEP_WOOD,
    }
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestTrack {
    name: String,
    path: String,
    #[serde(default)]
    suggested_loop_end_s: Option<f64>,
    #[serde(default)]
    loop_start_s: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
struct MusicManifest {
    tracks: Vec<ManifestTrack>,
}

/// A music track's file and loop end (seconds; `None` = loop the whole file).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackInfo {
    pub path: String,
    pub loop_end: Option<f64>,
    /// Where the loop comes back in (seconds; past a quiet intro). 0 = the top.
    pub loop_start: f64,
}

pub fn parse_music_manifest(json: &str) -> Result<HashMap<String, TrackInfo>, serde_json::Error> {
    let m: MusicManifest = serde_json::from_str(json)?;
    Ok(m.tracks
        .into_iter()
        .map(|t| {
            (
                t.name,
                TrackInfo {
                    path: t.path,
                    loop_end: t.suggested_loop_end_s,
                    loop_start: t.loop_start_s.unwrap_or(0.0).max(0.0),
                },
            )
        })
        .collect())
}

/// Chooses exploration vs combat music with hysteresis so it doesn't flap.
#[derive(Debug, Clone)]
pub struct MusicDirector {
    pub current: Track,
    threat_t: f32,
    calm_t: f32,
}

impl Default for MusicDirector {
    fn default() -> Self {
        Self {
            current: Track::Explore,
            threat_t: 0.0,
            calm_t: 0.0,
        }
    }
}

impl MusicDirector {
    /// Advances by `dt` with the current threat flag; returns the new track when it changes.
    pub fn update(
        &mut self,
        dt: f32,
        threat: bool,
        enter_delay: f32,
        exit_delay: f32,
    ) -> Option<Track> {
        if threat {
            self.threat_t += dt;
            self.calm_t = 0.0;
        } else {
            self.calm_t += dt;
            self.threat_t = 0.0;
        }
        let next = match self.current {
            Track::Combat if self.calm_t >= exit_delay => Track::Explore,
            Track::Explore | Track::Title if self.threat_t >= enter_delay => Track::Combat,
            t => t,
        };
        (next != self.current).then(|| {
            self.current = next;
            next
        })
    }
}

/// Fires once per footfall of a looping run cycle, in sync with the displayed animation:
/// the run row has `frames` frames at `fps`, and a foot lands on each frame in `step_frames`.
#[derive(Debug, Clone, Default)]
pub struct StepTracker {
    running_t: Option<f32>,
}

impl StepTracker {
    pub fn update(
        &mut self,
        running: bool,
        dt: f32,
        fps: f32,
        frames: u32,
        step_frames: &[u32],
    ) -> bool {
        if !running || fps <= 0.0 || frames == 0 {
            self.running_t = None;
            return false;
        }
        let Some(t) = self.running_t else {
            // Entering the run cycle: frame 0 shows now (the animation restarts on change).
            self.running_t = Some(0.0);
            return step_frames.contains(&0);
        };
        let nt = t + dt;
        self.running_t = Some(nt);
        let before = (t * fps).floor() as u64;
        let after = (nt * fps).floor() as u64;
        (before + 1..=after).any(|f| step_frames.contains(&((f % u64::from(frames)) as u32)))
    }
}

/// Per-bus linear volumes, persisted under the `audio` key of `user://settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VolumeSettings {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub ui: f32,
    pub ambience: f32,
    /// `None` (a file from before it, until the slider is moved): each warning is as loud as the
    /// bus it came from makes it ([`EventMix::with`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warnings: Option<f32>,
    /// Other players' instruments.
    pub players: f32,
}

impl Default for VolumeSettings {
    fn default() -> Self {
        Self {
            master: 0.9,
            music: 0.7,
            sfx: 0.9,
            ui: 0.8,
            ambience: 0.7,
            warnings: Some(0.9),
            players: 0.8,
        }
    }
}

impl VolumeSettings {
    pub fn get(&self, bus: Bus) -> f32 {
        match bus {
            Bus::Master => self.master,
            Bus::Music => self.music,
            Bus::Sfx => self.sfx,
            Bus::Ui => self.ui,
            Bus::Ambience => self.ambience,
            // (Not set: most of them are effects.)
            Bus::Warnings => self.warnings.unwrap_or(self.sfx),
            Bus::Players => self.players,
        }
    }

    pub fn set(&mut self, bus: Bus, v: f32) {
        let v = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            1.0
        };
        match bus {
            Bus::Master => self.master = v,
            Bus::Music => self.music = v,
            Bus::Sfx => self.sfx = v,
            Bus::Ui => self.ui = v,
            Bus::Ambience => self.ambience = v,
            Bus::Warnings => self.warnings = Some(v),
            Bus::Players => self.players = v,
        }
    }

    /// Reads the `audio` section of a settings file; anything missing/invalid → defaults.
    pub fn from_settings_json(src: &str) -> Self {
        serde_json::from_str::<serde_json::Value>(src)
            .ok()
            .and_then(|v| v.get("audio").cloned())
            .and_then(|a| serde_json::from_value::<VolumeSettings>(a).ok())
            .map(|mut s| {
                for bus in Bus::ALL {
                    if bus != Bus::Warnings || s.warnings.is_some() {
                        s.set(bus, s.get(bus));
                    }
                }
                s
            })
            .unwrap_or_default()
    }

    /// Writes the `audio` section into an existing settings file, keeping its other keys.
    pub fn merge_into_settings_json(&self, existing: &str) -> String {
        let mut root = serde_json::from_str::<serde_json::Value>(existing)
            .ok()
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        if let (Some(obj), Ok(v)) = (root.as_object_mut(), serde_json::to_value(self)) {
            obj.insert("audio".to_owned(), v);
        }
        serde_json::to_string_pretty(&root).unwrap_or_default()
    }
}

/// How the mono option is done: whether the sum of both sides goes to both ears (an effect on the
/// Master bus), and how far positional sounds are panned before it (Godot's `panning_strength`).
/// Off: no effect at all, so the mix is untouched.
pub fn mono_mix(mono: bool) -> (bool, f32) {
    if mono { (true, 0.0) } else { (false, 1.0) }
}

/// Linear gain → decibels (silence clamps to -80 dB).
pub fn linear_to_db(v: f32) -> f32 {
    if v <= 0.0001 { -80.0 } else { 20.0 * v.log10() }
}

/// Linear gain for a crossfade at progress `t` in `0..=1` (equal-power).
pub fn crossfade_gains(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (t.cos(), t.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{ "sounds": [
        { "path": "res://a/slash_02.wav", "category": "player", "event": "player_attack_swing" },
        { "path": "res://a/slash_01.wav", "category": "player", "event": "player_attack_swing" },
        { "path": "res://a/slide.wav", "category": "player", "event": "player_wall_slide", "loop": true },
        { "path": "res://a/new.wav", "category": "ui", "event": "something_new" }
    ] }"#;

    #[test]
    fn manifest_groups_variations_by_event() {
        let bank = AudioBank::from_manifest(MANIFEST).unwrap();
        let swing = bank.get(ev::SWING).unwrap();
        assert_eq!(
            swing.paths,
            vec!["res://a/slash_01.wav", "res://a/slash_02.wav"]
        );
        assert_eq!(swing.mix.bus, Bus::Sfx);
        assert!(bank.get(ev::WALL_SLIDE).unwrap().looping);
        assert_eq!(bank.get("something_new").unwrap().mix.bus, Bus::Ui);
    }

    #[test]
    fn real_manifest_has_every_hooked_event() {
        let src = include_str!("../../../../godot/assets/audio/sfx/manifest.json");
        let bank = AudioBank::from_manifest(src).unwrap();
        for e in [
            ev::SWING,
            ev::HIT,
            ev::CLANK,
            ev::POGO,
            ev::JUMP,
            ev::LAND,
            ev::DASH,
            ev::FOOTSTEP,
            ev::HURT,
            ev::DIED,
            ev::HEAL,
            ev::LOW_HEALTH,
            ev::WALL_SLIDE,
            ev::ENEMY_HURT,
            ev::ENEMY_DIED,
            ev::ENEMY_IDLE,
            ev::ENEMY_SPAWNED,
            ev::ENEMY_ATTACK,
            ev::ITEM,
            ev::RARE_ITEM,
            ev::LEVEL_UP,
            ev::UI_MOVE,
            ev::UI_CONFIRM,
            ev::UI_CANCEL,
            ev::JOINED,
            ev::LEFT,
            ev::AMBIENCE_CAVE,
            ev::PROF_STRIKE,
            ev::PROF_STRIKE_PERFECT,
            ev::PROF_CRYSTAL,
            ev::PROF_CUT,
            ev::PROF_SNAP_SHUT,
            ev::PROF_REEL_LOOP,
            ev::PROF_LINE_SNAP,
            ev::PROF_SPLASH,
            ev::PROF_PRY,
            ev::PROF_JAM,
            ev::PROF_SIZZLE,
            ev::PROF_BUBBLE,
            ev::CAMPFIRE_LOOP,
            ev::BOMB_THROW,
            ev::BOMB_POP,
            ev::DRESSING_OPEN,
            ev::DRESSING_CLOSE,
            ev::DYE_TICK,
            ev::CLOTH_RUSTLE,
            ev::COSMETIC_UNLOCK,
            ev::CAMERA_SHUTTER,
            ev::COMPANION_IDLE,
            ev::COMPANION_CHIRP_SMALL,
            ev::COMPANION_CHIRP_MID,
            ev::COMPANION_PET,
            ev::COMPANION_NOSE,
            ev::COMPANION_FOUND,
            ev::MIRROR_SHIMMER,
            ev::AMBIENCE_CRYSTAL,
            ev::AMBIENCE_FOUNDRY,
            ev::AMBIENCE_GALE,
            ev::FOOTSTEP_MOSS,
            ev::FOOTSTEP_CRYSTAL,
            ev::FOOTSTEP_METAL,
            ev::FOOTSTEP_WOOD,
            ev::WAYPOINT,
            ev::WAYPOINT_TRAVEL,
            ev::REST,
            ev::REST_FAR,
            "hazard_steam_vent",
            "hazard_vent_warning",
            "hazard_crumble",
            "hazard_conveyor",
            "bulwark_bash",
            "bulwark_block",
            "burrower_erupt",
            "lobber_launch",
            "lobber_burst",
            "swarm_dart",
            "kilnwraith_roar",
            "kilnwraith_dash",
            "kilnwraith_dive",
            "kilnwraith_fan",
            "ability_bolt_cast",
            "ability_blink",
            "ability_boomerang",
            "ability_slam",
            "ability_frost",
            "ability_spin",
            "ability_shell",
            "ability_pulse",
            "ability_chime",
            "ability_lure",
            "ability_spores",
            "mend_complete",
            "class_special",
            "status_burn_tick",
            "status_poison_tick",
            "status_chill_apply",
            "status_stagger",
            "double_jump",
            "wall_jump",
            // Wired in game/kit.rs and kit_menu.rs.
            "ability_bolt_impact",
            "shell_break",
            "kindle_full",
            "relic_equip",
            // Co-op.
            ev::PING_HERE,
            ev::PING_HELP,
            ev::PING_LOOT,
            ev::PING_DANGER,
            ev::EVENT_HORN,
            ev::EVENT_START,
            ev::EVENT_FANFARE,
            ev::TRADE_REQUEST,
            ev::TRADE_DONE,
            ev::TRAVEL_HUM,
            ev::KINDRED_STRIKE,
            ev::SHARED_HEARTH,
            // The Plumbless: its hollows, foes and boss (not all named in the roster).
            ev::HOLLOW_TURN,
            ev::HOLLOW_LIGHT,
            ev::HOLLOW_HEAVY,
            ev::LIGHT_ON,
            ev::LIGHT_GOING,
            ev::LAMP_WAKE,
            ev::LAMP_OUT,
            ev::LAMP_CAP,
            "thudkin_windup",
            "thudkin_land",
            "thudkin_death",
            "glintwing_aim",
            "glintwing_shot",
            "glintwing_death",
            "lacuna_fade",
            "lacuna_step",
            "lacuna_reave",
            "lacuna_death",
            "lintelhob_butt",
            "lintelhob_clang",
            "lintelhob_death",
            "lodehulk_lift",
            "lodehulk_press",
            "lodehulk_death",
            "splicer_tie",
            "splicer_snap",
            "splicer_death",
            "assayer_step",
            "assayer_throw",
            "assayer_death",
            ev::MINI_REWARD,
            "poise_roar",
            "poise_pan",
            "poise_swing",
            "poise_tip",
            "poise_level",
            "poise_heave",
            "poise_whirl",
            "poise_line_snap",
            "poise_death",
            // The Eaves: what its foes and the Caretaker do after a telegraph.
            "dustkin_roll",
            "douser_drop",
            "swathe_fall",
            "castor_bounce",
            "castor_tip",
            "pincushion_pins",
            "quarterjack_strike",
            "keeper_sheet_fall",
            "keeper_unveil",
            "bellpull_rung",
            "housemartlet_drop",
            "halfpast_tock",
            // Mini-bosses and rare foes (theirs from the roster are checked below).
            "mini_reward",
            "rare_glint",
            // Ranged combat.
            ev::BOW_DRAW,
            ev::BOW_LOOSE,
            ev::ARBALEST_CRANK,
            ev::ARBALEST_READY,
            ev::ARBALEST_LOOSE,
            ev::SLING_WHIRL,
            ev::SLING_THROW,
            ev::STONE_SKIP,
            ev::STONE_SHATTER,
            ev::SHOT_HIT_FLESH,
            ev::SHOT_HIT_STONE,
            ev::SHOT_HIT_SHIELD,
            ev::QUIVER_EMPTY,
            ev::QUIVER_REFILL,
            // Magic.
            ev::WISP_OUT,
            ev::WISP_HUM,
            ev::WISP_HOME,
            ev::WISP_BURST,
            ev::NEEDLE_THROW,
            ev::KNOT_TIE,
            ev::THREADS_SNAP,
            ev::COAL_LOB,
            ev::SMOULDER_LIGHT,
            ev::SMOULDER_FLARE,
            ev::CAST_HIT,
            ev::GLOW_BRIGHT,
            ev::GLOW_GUTTER,
            ev::LIMN_STRIKE,
            // Old Fathom.
            ev::FATHOM_HORN,
            ev::FATHOM_RISE,
            ev::FATHOM_GRIP,
            ev::FATHOM_LIFT,
            ev::FATHOM_SLAP,
            ev::FATHOM_DRAW,
            ev::FATHOM_SWEEP,
            ev::FATHOM_TAP,
            ev::FATHOM_DRUM,
            ev::FATHOM_COCK,
            ev::FATHOM_FLICK,
            ev::FATHOM_BREATH,
            ev::FATHOM_SIGH,
            ev::FATHOM_SWELL,
            ev::FATHOM_HUM,
            ev::FATHOM_TREMBLE,
            ev::FATHOM_SHAKE,
            ev::FATHOM_SHED,
            ev::FATHOM_UNDONE,
            ev::FATHOM_WINDING,
            ev::FATHOM_REACH,
            ev::FATHOM_COVER,
            ev::FATHOM_HAUL,
            ev::FATHOM_WINCH,
            ev::FATHOM_WINCH_HOME,
            ev::HAUL_ROLLS,
            ev::HAUL_POUR,
            ev::HAUL_PLANK,
            ev::HAUL_SHUTTER,
            ev::HAUL_DARK,
            ev::HAUL_SPILL,
            ev::FATHOM_FLARE,
            ev::FATHOM_LAMP_LOW,
            ev::FATHOM_CONTENT,
            ev::FATHOM_GIVES,
            ev::FATHOM_GOES,
            ev::RAVEL_HOP,
            ev::RAVEL_UNDONE,
            ev::RAVEL_IDLE,
        ] {
            assert!(bank.get(e).is_some(), "manifest lacks event {e}");
        }
        // Every biome has its music, ambience and footsteps.
        for biome in [
            "ruins", "crystal", "foundry", "gale", "tide", "dusk", "eaves",
        ] {
            assert!(bank.get(ambience_event(biome)).unwrap().looping, "{biome}");
            assert_eq!(
                bank.get(ambience_event(biome)).unwrap().mix.bus,
                Bus::Ambience
            );
        }
        for surface in [
            crate::logic::zone::Surface::Stone,
            crate::logic::zone::Surface::Moss,
            crate::logic::zone::Surface::Crystal,
            crate::logic::zone::Surface::Metal,
            crate::logic::zone::Surface::Wood,
        ] {
            assert!(bank.get(footstep_event(surface)).is_some(), "{surface:?}");
        }
        // Every enemy sound named in the roster exists.
        for k in &crate::logic::enemy_ai::catalog().kinds {
            let s = &k.sounds;
            for e in [&s.attack, &s.death, &s.idle, &s.roar, &s.block]
                .into_iter()
                .flatten()
                .chain(s.attacks.values())
            {
                assert!(bank.get(e).is_some(), "{}: sound {e}", k.key);
            }
        }
        assert_eq!(bank.get(ev::SWING).unwrap().paths.len(), 3);
        // The ranged sounds heard most have three takes; only the whirl loops.
        for e in [
            ev::BOW_LOOSE,
            ev::ARBALEST_LOOSE,
            ev::SLING_THROW,
            ev::STONE_SKIP,
            ev::SHOT_HIT_FLESH,
            ev::SHOT_HIT_STONE,
            ev::NEEDLE_THROW,
        ] {
            assert_eq!(bank.get(e).unwrap().paths.len(), 3, "{e}");
            assert!(!bank.get(e).unwrap().looping, "{e}");
        }
        for e in [
            ev::COMPANION_CHIRP_SMALL,
            ev::COMPANION_CHIRP_MID,
            "thudkin_land",
            "glintwing_shot",
            ev::KNOT_TIE,
            ev::COAL_LOB,
            ev::CAST_HIT,
            ev::FATHOM_DRUM,
        ] {
            assert_eq!(bank.get(e).unwrap().paths.len(), 2, "{e}");
        }
        assert!(bank.get(ev::SLING_WHIRL).unwrap().looping);
        assert!(bank.get(ev::WISP_HUM).unwrap().looping);
        assert!(bank.get(ev::FATHOM_WINCH).unwrap().looping);
        assert!(bank.get(ev::HAUL_ROLLS).unwrap().looping);
        assert!(bank.get(ev::AMBIENCE_CAVE).unwrap().looping);
        assert_eq!(bank.get(ev::AMBIENCE_CAVE).unwrap().mix.bus, Bus::Ambience);
        let music = include_str!("../../../../godot/assets/audio/music/manifest.json");
        let tracks = parse_music_manifest(music).unwrap();
        for t in [
            Track::Title,
            Track::Explore,
            Track::Combat,
            Track::Boss2,
            Track::Boss3,
            Track::Boss4,
            Track::Boss5,
            Track::Boss6,
            Track::Fathom,
        ] {
            assert!(tracks.contains_key(t.manifest_name()), "{t:?}");
        }
        for biome in [
            "ruins", "crystal", "foundry", "gale", "tide", "dusk", "eaves",
        ] {
            let name = Track::Explore.name_in(biome);
            assert!(tracks[name].loop_end.is_some(), "{biome}: {name}");
        }
        assert_eq!(tracks["exploration_ruins"].loop_end, Some(72.0));
        assert_eq!(tracks["title_menu"].loop_end, Some(58.5));
        // Tracks with a quiet intro come back in past it (no dip at the loop point).
        for (name, t) in &tracks {
            if let Some(end) = t.loop_end {
                assert!(
                    t.loop_start < end - 10.0,
                    "{name}: loop start {}",
                    t.loop_start
                );
            }
        }
        assert!(tracks["combat_boss"].loop_start > 0.0);
        assert!(tracks["exploration_foundry"].loop_start > 0.0);
    }

    #[test]
    fn warnings_have_their_own_volume_and_sound_as_before() {
        let v = VolumeSettings::default();
        for e in crate::logic::sounds::TELLS {
            let (was, is) = (base_mix(e.event, "enemies"), event_mix(e.event, "enemies"));
            assert_eq!(is.bus == Bus::Warnings, e.warning, "{}", e.event);
            let db = |m: &EventMix| m.volume_db + linear_to_db(v.get(m.bus));
            assert!((db(&was) - db(&is)).abs() < 1e-4, "{}", e.event);
        }
        let new = VolumeSettings::from_settings_json(r#"{"audio":{"sfx":0.35,"warnings":1.0}}"#);
        assert_eq!(new.get(Bus::Warnings), 1.0);
        let back = VolumeSettings::from_settings_json(&new.merge_into_settings_json("{}"));
        assert_eq!(back, new);
    }

    #[test]
    fn an_old_settings_file_keeps_every_warning_as_loud_as_it_was() {
        let json = include_str!("../../../../godot/assets/audio/sfx/manifest.json");
        let categories: BTreeMap<String, String> = serde_json::from_str::<SfxManifest>(json)
            .unwrap()
            .sounds
            .into_iter()
            .map(|s| (s.event, s.category))
            .collect();
        let bank = AudioBank::from_manifest(json).unwrap();
        let mut from_ui = 0;
        for (sfx, ui) in [(0.0, 0.8), (0.9, 0.0), (0.35, 0.8), (0.9, 0.2), (0.5, 0.5)] {
            let file = format!(r#"{{"audio":{{"sfx":{sfx},"ui":{ui}}}}}"#);
            let mut v = VolumeSettings::from_settings_json(&file);
            let db = |m: &EventMix, v: &VolumeSettings| m.volume_db + linear_to_db(v.get(m.bus));
            for (event, e) in &bank.events {
                let was = base_mix(event, &categories[event]);
                assert_eq!(
                    e.mix.with(&v),
                    EventMix {
                        unset: e.mix.unset,
                        ..was
                    },
                    "{event}"
                );
                assert_eq!(db(&e.mix.with(&v), &v), db(&was, &v), "{event}: {file}");
                from_ui += i32::from(e.mix.unset.is_some_and(|u| u.0 == Bus::Ui));
            }
            // Saving something else keeps it so, also after a restart.
            v.set(Bus::Music, 0.1);
            let saved = v.merge_into_settings_json(&file);
            assert_eq!(VolumeSettings::from_settings_json(&saved), v);
            assert_eq!((v.warnings, v.get(Bus::Warnings)), (None, sfx));
            // The slider takes them all over.
            v.set(Bus::Warnings, 0.6);
            let v = VolumeSettings::from_settings_json(&v.merge_into_settings_json(&saved));
            for t in crate::logic::sounds::TELLS.iter().filter(|t| t.warning) {
                assert_eq!(bank.events[t.event].mix.with(&v).bus, Bus::Warnings);
            }
            assert_eq!(v.get(Bus::Warnings), 0.6);
        }
        assert!(from_ui >= 10, "the two pings are warnings from the UI bus");
        // No settings yet: the slider counts from the start.
        assert_eq!(VolumeSettings::from_settings_json("{}").warnings, Some(0.9));
    }

    #[test]
    fn mono_is_an_effect_only_while_it_is_on() {
        assert_eq!(mono_mix(false), (false, 1.0));
        assert_eq!(mono_mix(true), (true, 0.0));
    }

    #[test]
    fn variations_never_repeat_back_to_back() {
        let mut rng = Rng::new(7);
        let mut lim = VoiceLimiter::default();
        let mut prev = None;
        let mut seen = [0; 3];
        for _ in 0..300 {
            let i = lim.variation(&mut rng, "e", 3);
            assert!(i < 3);
            assert_ne!(Some(i), prev);
            seen[i] += 1;
            prev = Some(i);
        }
        assert!(seen.iter().all(|&n| n > 50), "roughly uniform: {seen:?}");
        assert_eq!(pick_variation(&mut rng, 1, Some(0)), 0);
        assert_eq!(pick_variation(&mut rng, 0, None), 0);
    }

    #[test]
    fn cooldown_and_polyphony() {
        let mix = EventMix::sfx(0.0, 2, 0.05);
        let mut lim = VoiceLimiter::default();
        assert_eq!(lim.decide("hit", &mix, 1.0, 0), PlayDecision::Play);
        assert_eq!(lim.decide("hit", &mix, 1.01, 1), PlayDecision::Skip);
        assert_eq!(lim.decide("hit", &mix, 1.06, 1), PlayDecision::Play);
        assert_eq!(lim.decide("hit", &mix, 1.2, 2), PlayDecision::StealOldest);
        // Events are independent.
        assert_eq!(lim.decide("other", &mix, 1.2, 0), PlayDecision::Play);
    }

    #[test]
    fn jitter_stays_in_range() {
        let mut rng = Rng::new(3);
        for _ in 0..1000 {
            let j = jitter(&mut rng, 0.1);
            assert!((-0.1..=0.1).contains(&j));
        }
        assert_eq!(jitter(&mut rng, 0.0), 0.0);
    }

    #[test]
    fn distance_attenuation() {
        assert_eq!(distance_gain(0.0, 400.0), 1.0);
        assert!((distance_gain(200.0, 400.0) - 0.5).abs() < 1e-6);
        assert_eq!(distance_gain(500.0, 400.0), 0.0);
        assert_eq!(distance_gain(1e6, f32::INFINITY), 1.0);
    }

    #[test]
    fn music_has_hysteresis() {
        let mut m = MusicDirector::default();
        assert_eq!(m.update(0.1, true, 0.4, 5.0), None);
        assert_eq!(m.update(0.1, false, 0.4, 5.0), None, "threat must persist");
        for _ in 0..3 {
            assert_eq!(m.update(0.1, true, 0.4, 5.0), None);
        }
        assert_eq!(m.update(0.1, true, 0.4, 5.0), Some(Track::Combat));
        // Brief calm doesn't drop out of combat.
        for _ in 0..40 {
            assert_eq!(m.update(0.1, false, 0.4, 5.0), None);
        }
        m.update(0.1, true, 0.4, 5.0);
        let mut changed = None;
        for _ in 0..60 {
            changed = changed.or(m.update(0.1, false, 0.4, 5.0));
        }
        assert_eq!(changed, Some(Track::Explore));
    }

    #[test]
    fn footsteps_follow_run_cycle() {
        // 6 frames at 12 fps, feet down on frames 0 and 3 → a step every 0.25 s.
        let mut s = StepTracker::default();
        let dt = 1.0 / 60.0;
        let mut steps = 0;
        assert!(
            s.update(true, dt, 12.0, 6, &[0, 3]),
            "first contact on entering the run"
        );
        for _ in 0..59 {
            steps += i32::from(s.update(true, dt, 12.0, 6, &[0, 3]));
        }
        assert_eq!(steps, 3, "1 s of running = 4 steps including the first");
        assert!(!s.update(false, dt, 12.0, 6, &[0, 3]));
        assert!(
            s.update(true, dt, 12.0, 6, &[0, 3]),
            "restarts on re-entering"
        );
    }

    #[test]
    fn volume_settings_persist_and_keep_other_keys() {
        let mut v = VolumeSettings::default();
        v.set(Bus::Music, 0.25);
        v.set(Bus::Sfx, 7.0);
        assert_eq!(v.sfx, 1.0);
        let json = v.merge_into_settings_json(r#"{ "graphics": { "vsync": true } }"#);
        assert!(json.contains("vsync"));
        assert_eq!(VolumeSettings::from_settings_json(&json), v);
        assert_eq!(
            VolumeSettings::from_settings_json("garbage"),
            VolumeSettings::default()
        );
        assert_eq!(
            VolumeSettings::from_settings_json(r#"{"audio":{"music":0.5}}"#).music,
            0.5
        );
    }

    #[test]
    fn db_and_crossfade_math() {
        assert_eq!(linear_to_db(1.0), 0.0);
        assert_eq!(linear_to_db(0.0), -80.0);
        assert!((linear_to_db(0.5) + 6.02).abs() < 0.01);
        let (a, b) = crossfade_gains(0.5);
        assert!((a * a + b * b - 1.0).abs() < 1e-5, "equal power");
        assert_eq!(crossfade_gains(0.0), (1.0, 0.0));
    }
}
