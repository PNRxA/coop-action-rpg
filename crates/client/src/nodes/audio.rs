//! `AudioDirector`: the audio manager, registered as the `Audio` autoload
//! (`res://scenes/audio.tscn`, see `project.godot`).
//!
//! - Named SFX events from `assets/audio/sfx/manifest.json` → random variation, pitch/volume
//!   jitter, per-event polyphony + cooldown ([`crate::logic::audio`]).
//! - Positional playback (`AudioStreamPlayer2D`) for sounds made by other players and enemies;
//!   the local player's own sounds and UI are non-positional.
//! - Buses Master/Music/SFX/Warnings/UI/Ambience (`default_bus_layout.tres`; created at runtime if the
//!   layout is missing) with volumes persisted in `user://settings.json`.
//! - Music with equal-power crossfades (title / exploration / combat) and manifest loop points,
//!   looped ambience, and keyed looping SFX (wall slide).
//!
//! Gameplay code calls the free functions ([`play`], [`play_at`], [`set_loop`], [`music`]...),
//! which are silent no-ops if the autoload is missing.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use godot::classes::notify::NodeNotification;
use godot::classes::{
    AudioEffectStereoEnhance, AudioServer, AudioStream, AudioStreamPlayer, AudioStreamPlayer2D,
    DisplayServer, FileAccess, INode, ProjectSettings,
};
use godot::prelude::*;

use super::{gv, now_secs};
use crate::logic::audio::{
    AudioBank, Bus, MUSIC_MANIFEST, PlayDecision, SFX_MANIFEST, Track, TrackInfo, VoiceLimiter,
    VolumeSettings, crossfade_gains, distance_gain, jitter, linear_to_db, mono_mix,
    parse_music_manifest,
};
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::tuning::MusicTuning;
use crate::logic::weather::Kind;

pub const SETTINGS_PATH: &str = "user://settings.json";
/// Name of the effect of the mono option.
const MONO: &str = "mono";
/// How far the game's music steps back while players play (it is in other keys).
const DUCK_DB: f32 = -30.0;
const POOL_2D: usize = 32;
const POOL_FLAT: usize = 24;

thread_local! {
    static DIRECTOR: RefCell<Option<Gd<AudioDirector>>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut AudioDirector) -> R) -> Option<R> {
    let gd = DIRECTOR.with(|d| d.borrow().clone())?;
    if !gd.is_instance_valid() {
        return None;
    }
    let mut gd = gd;
    let mut b = gd.bind_mut();
    Some(f(&mut b))
}

/// Plays a non-positional event (local player, UI).
pub fn play(event: &str) {
    with(|d| d.play_event(event, None, 0.0, true));
}

/// Plays an event without its caption: the caller says more (who, where) with
/// `nodes::captions`.
pub fn play_untold(event: &str, pos: Option<V2>) {
    with(|d| d.play_event(event, pos, 0.0, false));
}

/// Plays a non-positional event with an extra volume offset (dB).
pub fn play_db(event: &str, volume_db: f32) {
    with(|d| d.play_event(event, None, volume_db, true));
}

/// Plays a world event at `pos` (other players, enemies): attenuated by distance to the camera.
pub fn play_at(event: &str, pos: V2) {
    with(|d| d.play_event(event, Some(pos), 0.0, true));
}

/// Starts/updates (`Some(pos)`) or stops (`None`) a keyed looping event, e.g. a wall slide.
/// `pos` is ignored for `local` loops (the local player's own).
pub fn set_loop(key: &str, event: &str, pos: Option<V2>, local: bool) {
    with(|d| d.set_loop(key, event, pos, local));
}

/// Stops every keyed loop (session end).
pub fn stop_loops() {
    with(|d| d.stop_loops());
}

/// Switches music (crossfading). `None` fades out.
pub fn music(track: Option<Track>) {
    with(|d| d.set_music(track));
}

pub fn ambience(on: bool) {
    with(|d| d.set_ambience(on));
}

/// The current zone's biome (`ruins`, `crystal`, `foundry`): picks the exploration theme and
/// the ambience bed, crossfading when it changes.
pub fn biome(biome: &str) {
    with(|d| d.set_biome(biome));
}

/// The weather, told every frame: its loop swells with its strength over the biome's bed.
pub fn weather(w: crate::logic::weather::Weather) {
    with(|d| {
        d.weather_goal =
            crate::logic::audio::weather_event(w.kind).map(|e| (e, w.strength.clamp(0.0, 1.0)));
    });
}

/// The loops of the weather that play, a bit for each kind (`Kind::ALL`), and whether they are as loud as they
/// were told to be.
pub fn weather_loops() -> (u8, bool) {
    with(|d| {
        let goal = d.weather_goal();
        let bit = |e: &str| {
            Kind::ALL
                .iter()
                .position(|k| crate::logic::audio::weather_event(*k) == Some(e))
                .map_or(0, |i| 1u8 << i)
        };
        let far = |v: &WeatherVoice| {
            let to = goal.filter(|g| g.0 == v.event).map_or(0.0, |g| g.1);
            (v.level - to).abs() > 0.05
        };
        let missing = goal.is_some_and(|g| g.1 > 0.05 && !d.weather.iter().any(|v| v.event == g.0));
        (
            d.weather.iter().fold(0, |m, v| m | bit(v.event)),
            !missing && !d.weather.iter().any(far),
        )
    })
    .unwrap_or((0, true))
}

/// Where the listener (camera centre) is, for culling far-away world sounds.
pub fn set_listener(pos: V2) {
    with(|d| d.listener = pos);
}

pub fn set_music_tuning(t: MusicTuning) {
    with(|d| d.music_tuning = t);
}

pub fn volumes() -> VolumeSettings {
    with(|d| d.volumes.clone()).unwrap_or_default()
}

/// Somebody plays an instrument here: the game's own music steps back (eased) until then
/// (`now_secs`; a pause doesn't stop this clock).
pub fn duck_music(until: f64) {
    with(|d| d.duck = until);
}

/// Sets a bus volume (linear 0..1), applies it and persists the settings.
pub fn set_volume(bus: Bus, v: f32) {
    with(|d| {
        d.volumes.set(bus, v);
        d.apply_volumes();
        d.save_settings();
    });
}

/// One-line summary of events played so far (headless verification).
pub fn stats_line() -> String {
    with(|d| d.stats_line()).unwrap_or_else(|| "audio director missing".to_owned())
}

struct Voice<T: GodotClass> {
    player: Gd<T>,
    event: String,
    started: f64,
}

struct LoopVoice {
    player: Gd<AudioStreamPlayer2D>,
    flat: Gd<AudioStreamPlayer>,
    event: String,
    local: bool,
}

/// A weather's loop: how loud it is authored, and how much of that it has now (0 to 1).
struct WeatherVoice {
    event: &'static str,
    player: Gd<AudioStreamPlayer>,
    volume_db: f32,
    level: f32,
}

struct MusicFade {
    from: usize,
    progress: f32,
    duration: f32,
}

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct AudioDirector {
    base: Base<Node>,
    bank: AudioBank,
    streams: HashMap<String, Gd<AudioStream>>,
    limiter: VoiceLimiter,
    #[init(val = Rng::new(0x5eed_a0d1))]
    rng: Rng,
    flat: Vec<Voice<AudioStreamPlayer>>,
    world: Vec<Voice<AudioStreamPlayer2D>>,
    loops: BTreeMap<String, LoopVoice>,
    tracks: HashMap<String, TrackInfo>,
    music_players: Vec<Gd<AudioStreamPlayer>>,
    music_active: usize,
    music_track: Option<Track>,
    music_fade: Option<MusicFade>,
    music_tuning: MusicTuning,
    ambience_player: Option<Gd<AudioStreamPlayer>>,
    /// Ambience bed fading in (seconds into the fade, target dB).
    ambience_in: Option<(f32, f32)>,
    /// Previous bed fading out (player, seconds into the fade, start dB).
    ambience_out: Option<(Gd<AudioStreamPlayer>, f32, f32)>,
    weather_goal: Option<(&'static str, f32)>,
    weather: Vec<WeatherVoice>,
    /// Current biome (music / ambience choice); empty = ruins.
    biome: String,
    /// Manifest name of the music playing (a biome change re-picks `Track::Explore`).
    music_name: Option<&'static str>,
    listener: V2,
    mono: bool,
    /// Players make the music until then, and how far the game's own has stepped back (0..1).
    duck: f64,
    ducked: f32,
    volumes: VolumeSettings,
    played: BTreeMap<String, u32>,
    culled: u32,
    /// Headless: count/route playback requests without starting streams.
    dry_run: bool,
    /// Frames left before quitting after a window close request (audio already stopped).
    quit_countdown: Option<u32>,
    /// Silenced for shutdown: nothing new starts.
    shut_down: bool,
}

#[godot_api]
impl INode for AudioDirector {
    fn ready(&mut self) {
        DIRECTOR.with(|d| *d.borrow_mut() = Some(self.to_gd()));
        // Keep running while the tree is paused (menus).
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
        // Headless / no audio device (dummy driver): nothing is audible, and a stream still playing when the
        // engine quits (e.g. `--quit-after`) is reported as a leaked resource. So in headless
        // runs every playback request goes through selection/limiting/voice allocation and is
        // counted, but not started; the self-test instead decodes each stream once.
        self.dry_run = DisplayServer::singleton().get_name() == "headless"
            || AudioServer::singleton().get_driver_name() == "Dummy" && !audio_capture();
        ensure_buses();
        self.load_settings();
        self.apply_volumes();
        self.load_bank();
        for _ in 0..2 {
            let mut p = AudioStreamPlayer::new_alloc();
            p.set_bus(Bus::Music.name());
            self.base_mut().add_child(&p);
            self.music_players.push(p);
        }
        // Streams still playing when the engine quits are reported as leaks: on a window close
        // request, stop all audio and quit a few frames later.
        self.base().get_tree().set_auto_accept_quit(false);
    }

    fn on_notification(&mut self, what: NodeNotification) {
        if what == NodeNotification::WM_CLOSE_REQUEST && self.quit_countdown.is_none() {
            self.shutdown_audio();
            self.quit_countdown = Some(10);
        }
    }

    fn exit_tree(&mut self) {
        DIRECTOR.with(|d| *d.borrow_mut() = None);
        self.shutdown_audio();
    }

    fn process(&mut self, delta: f64) {
        if let Some(n) = &mut self.quit_countdown {
            if *n == 0 {
                self.base().get_tree().quit();
            } else {
                *n -= 1;
            }
            return;
        }
        self.follow_mono();
        self.update_music(delta as f32);
        self.update_ambience(delta as f32);
        self.update_weather(delta as f32);
        self.update_duck(delta as f32);
    }
}

#[godot_api]
impl AudioDirector {
    /// Number of SFX events with at least one loaded stream (tests / debug).
    #[func]
    pub fn event_count(&self) -> i32 {
        self.bank.events.len() as i32
    }

    /// GDScript-facing: play a named event (non-positional).
    #[func]
    pub fn play_named(&mut self, event: GString) {
        self.play_event(&event.to_string(), None, 0.0, true);
    }
}

/// `--audio-capture`: play although the driver is the dummy one, for `--write-movie`, which mixes
/// the sound into its file (test tooling).
fn audio_capture() -> bool {
    godot::classes::Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .contains(&GString::from("--audio-capture"))
}

/// Makes sure every bus exists and sends to Master (in case `default_bus_layout.tres` is
/// missing or was edited).
fn ensure_buses() {
    let mut server = AudioServer::singleton();
    for bus in Bus::ALL {
        if server.get_bus_index(bus.name()) < 0 {
            let idx = server.get_bus_count();
            server.add_bus();
            server.set_bus_name(idx, bus.name());
            server.set_bus_send(idx, Bus::Master.name());
            godot_print!("[audio] created missing bus {}", bus.name());
        }
    }
}

fn read_text(path: &str) -> Option<String> {
    FileAccess::file_exists(path).then(|| FileAccess::get_file_as_string(path).to_string())
}

fn load_stream(path: &str) -> Option<Gd<AudioStream>> {
    match godot::tools::try_load::<AudioStream>(path) {
        Ok(s) => Some(s),
        Err(e) => {
            godot_warn!("[audio] failed to load {path}: {e}");
            None
        }
    }
}

impl AudioDirector {
    /// Stops every voice, loop and track; nothing new plays afterwards.
    fn shutdown_audio(&mut self) {
        if self.shut_down {
            return;
        }
        self.shut_down = true;
        godot_print!(
            "[audio] shutting down audio before quit; {}",
            self.stats_line()
        );
        self.stop_loops();
        self.set_ambience(false);
        self.music_fade = None;
        for p in &mut self.music_players {
            p.stop();
        }
        for v in &mut self.flat {
            v.player.stop();
        }
        for v in &mut self.world {
            v.player.stop();
        }
    }

    fn load_bank(&mut self) {
        let Some(src) = read_text(SFX_MANIFEST) else {
            godot_warn!("[audio] {SFX_MANIFEST} missing; no SFX");
            return;
        };
        match AudioBank::from_manifest(&src) {
            Ok(bank) => self.bank = bank,
            Err(e) => {
                godot_warn!("[audio] bad SFX manifest: {e}");
                return;
            }
        }
        let paths: Vec<String> = self
            .bank
            .events
            .values()
            .flat_map(|e| e.paths.iter().cloned())
            .collect();
        for path in paths {
            if let Some(s) = load_stream(&path) {
                self.streams.insert(path, s);
            }
        }
        if let Some(src) = read_text(MUSIC_MANIFEST) {
            match parse_music_manifest(&src) {
                Ok(t) => self.tracks = t,
                Err(e) => godot_warn!("[audio] bad music manifest: {e}"),
            }
        }
        let music_ok = self
            .tracks
            .values()
            .filter(|t| load_stream(&t.path).is_some())
            .count();
        let missing: Vec<&String> = self
            .bank
            .events
            .iter()
            .filter(|(_, e)| !e.paths.iter().any(|p| self.streams.contains_key(p)))
            .map(|(name, _)| name)
            .collect();
        let server = AudioServer::singleton();
        let buses: Vec<String> = (0..server.get_bus_count())
            .map(|i| server.get_bus_name(i).to_string())
            .collect();
        // Every stream must decode (instantiate a playback without starting it).
        let decodable = self
            .streams
            .values()
            .filter(|s| {
                let mut s = (*s).clone();
                s.instantiate_playback().is_some()
            })
            .count();
        if missing.is_empty() && decodable == self.streams.len() {
            godot_print!(
                "[audio] self-test ok: {} events, {} streams ({} decodable), {} music tracks, buses [{}]{}",
                self.bank.events.len(),
                self.streams.len(),
                decodable,
                music_ok,
                buses.join(", "),
                if self.dry_run {
                    "; headless: playback requests are counted, not started"
                } else {
                    ""
                }
            );
        } else {
            godot_warn!("[audio] events without a loadable stream: {missing:?}");
        }
    }

    fn load_settings(&mut self) {
        self.volumes = read_text(SETTINGS_PATH)
            .map(|s| VolumeSettings::from_settings_json(&s))
            .unwrap_or_default();
    }

    fn save_settings(&self) {
        let existing = read_text(SETTINGS_PATH).unwrap_or_default();
        let json = self.volumes.merge_into_settings_json(&existing);
        let path = ProjectSettings::singleton()
            .globalize_path(SETTINGS_PATH)
            .to_string();
        if let Err(e) = crate::logic::savefile::write_atomic(std::path::Path::new(&path), &json) {
            godot_warn!("[audio] failed to save {path}: {e}");
        }
    }

    fn apply_volumes(&mut self) {
        let mut server = AudioServer::singleton();
        for bus in Bus::ALL {
            let idx = server.get_bus_index(bus.name());
            if idx >= 0 {
                let own = linear_to_db(self.volumes.get(bus));
                let back = if bus == Bus::Music {
                    DUCK_DB * self.ducked
                } else {
                    0.0
                };
                server.set_bus_volume_db(idx, (own + back).max(-80.0));
            }
        }
    }

    /// Settings -> Access -> Mono sound: applied when it changes.
    fn follow_mono(&mut self) {
        let want = super::prefs::mono();
        if self.mono == want {
            return;
        }
        self.mono = want;
        let (sum, _) = mono_mix(want);
        let mut server = AudioServer::singleton();
        let master = server.get_bus_index(Bus::Master.name());
        for i in (0..server.get_bus_effect_count(master)).rev() {
            if server
                .get_bus_effect(master, i)
                .is_some_and(|e| e.get_name() == MONO)
            {
                server.remove_bus_effect(master, i);
            }
        }
        if sum {
            // (No width at all: both sides become their mean.)
            let mut e = AudioEffectStereoEnhance::new_gd();
            e.set_name(MONO);
            e.set_pan_pullout(0.0);
            server.add_bus_effect(master, &e);
        }
        godot_print!("[audio] mono={want}");
    }

    fn panning(&self) -> f32 {
        mono_mix(self.mono).1
    }

    fn update_duck(&mut self, dt: f32) {
        // Away within a second, back slowly: a short rest in the playing shouldn't bring it up.
        let (goal, secs) = if now_secs() < self.duck {
            (1.0, 0.8)
        } else {
            (0.0, 4.0)
        };
        if self.ducked == goal {
            return;
        }
        let step = dt / secs;
        self.ducked += (goal - self.ducked).clamp(-step, step);
        self.apply_volumes();
    }

    fn stats_line(&self) -> String {
        let parts: Vec<String> = self
            .played
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!(
            "music={:?} culled={} played: {}",
            self.music_track,
            self.culled,
            parts.join(" ")
        )
    }

    fn pick_stream(
        &mut self,
        event: &str,
    ) -> Option<(Gd<AudioStream>, crate::logic::audio::EventMix)> {
        let entry = self.bank.get(event)?;
        let mix = entry.mix.with(&self.volumes);
        let paths = entry.paths.clone();
        let i = self.limiter.variation(&mut self.rng, event, paths.len());
        let stream = self.streams.get(&paths[i]).cloned()?;
        Some((stream, mix))
    }

    /// `told`: with its caption, if it has one.
    pub fn play_event(&mut self, event: &str, pos: Option<V2>, extra_db: f32, told: bool) {
        if self.shut_down {
            return;
        }
        let Some(entry) = self.bank.get(event) else {
            return;
        };
        let mix = entry.mix.with(&self.volumes);
        if let Some(p) = pos
            && distance_gain((p - self.listener).length(), mix.max_distance) <= 0.0
        {
            self.culled += 1;
            return;
        }
        // (What nobody could hear has no caption and no sign.)
        if told {
            super::captions::cue(event, pos);
        }
        if let Some(p) = pos {
            super::sound_signs::heard(event, p);
        }
        let now = now_secs();
        let active = match pos {
            Some(_) => count_active(&self.world, event),
            None => count_active(&self.flat, event),
        };
        let decision = self.limiter.decide(event, &mix, now, active);
        if decision == PlayDecision::Skip {
            return;
        }
        let Some((stream, mix)) = self.pick_stream(event) else {
            return;
        };
        let volume = mix.volume_db + extra_db + jitter(&mut self.rng, mix.volume_jitter_db);
        let pitch = 1.0 + jitter(&mut self.rng, mix.pitch_jitter);
        let steal = decision == PlayDecision::StealOldest;
        match pos {
            Some(p) => {
                let mut player = self.take_world_voice(event, steal, now);
                player.set_stream(&stream);
                player.set_bus(mix.bus.name());
                player.set_volume_db(volume);
                player.set_pitch_scale(pitch);
                player.set_max_distance(mix.max_distance.min(10_000.0));
                player.set_attenuation(1.0);
                player.set_panning_strength(self.panning());
                player.set_global_position(gv(p));
                if !self.dry_run {
                    player.play();
                }
            }
            None => {
                let mut player = self.take_flat_voice(event, steal, now);
                player.set_stream(&stream);
                player.set_bus(mix.bus.name());
                player.set_volume_db(volume);
                player.set_pitch_scale(pitch);
                if !self.dry_run {
                    player.play();
                }
            }
        }
        *self.played.entry(event.to_owned()).or_default() += 1;
    }

    fn take_flat_voice(&mut self, event: &str, steal: bool, now: f64) -> Gd<AudioStreamPlayer> {
        let idx = pick_voice(&self.flat, event, steal, POOL_FLAT);
        let idx = match idx {
            Some(i) => i,
            None => {
                let p = AudioStreamPlayer::new_alloc();
                self.base_mut().add_child(&p);
                self.flat.push(Voice {
                    player: p,
                    event: String::new(),
                    started: 0.0,
                });
                self.flat.len() - 1
            }
        };
        let v = &mut self.flat[idx];
        v.player.stop();
        v.event = event.to_owned();
        v.started = now;
        v.player.clone()
    }

    fn take_world_voice(&mut self, event: &str, steal: bool, now: f64) -> Gd<AudioStreamPlayer2D> {
        let idx = pick_voice(&self.world, event, steal, POOL_2D);
        let idx = match idx {
            Some(i) => i,
            None => {
                let p = AudioStreamPlayer2D::new_alloc();
                self.base_mut().add_child(&p);
                self.world.push(Voice {
                    player: p,
                    event: String::new(),
                    started: 0.0,
                });
                self.world.len() - 1
            }
        };
        let v = &mut self.world[idx];
        v.player.stop();
        v.event = event.to_owned();
        v.started = now;
        v.player.clone()
    }

    fn set_loop(&mut self, key: &str, event: &str, pos: Option<V2>, local: bool) {
        let pos = pos.filter(|_| !self.shut_down);
        let Some(pos) = pos else {
            if let Some(mut l) = self.loops.remove(key) {
                l.player.queue_free();
                l.flat.queue_free();
            }
            return;
        };
        if let Some(l) = self.loops.get_mut(key) {
            if l.event == event && l.local == local {
                if !local {
                    l.player.set_global_position(gv(pos));
                }
                return;
            }
            let mut l = self.loops.remove(key).expect("present");
            l.player.queue_free();
            l.flat.queue_free();
        }
        let Some((stream, mix)) = self.pick_stream(event) else {
            return;
        };
        let mut player = AudioStreamPlayer2D::new_alloc();
        let mut flat = AudioStreamPlayer::new_alloc();
        self.base_mut().add_child(&player);
        self.base_mut().add_child(&flat);
        if local {
            flat.set_stream(&stream);
            flat.set_bus(mix.bus.name());
            flat.set_volume_db(mix.volume_db);
            if !self.dry_run {
                flat.play();
            }
        } else {
            player.set_stream(&stream);
            player.set_bus(mix.bus.name());
            player.set_volume_db(mix.volume_db);
            player.set_max_distance(mix.max_distance.min(10_000.0));
            player.set_panning_strength(self.panning());
            player.set_global_position(gv(pos));
            if !self.dry_run {
                player.play();
            }
        }
        *self.played.entry(event.to_owned()).or_default() += 1;
        super::captions::cue(event, (!local).then_some(pos));
        self.loops.insert(
            key.to_owned(),
            LoopVoice {
                player,
                flat,
                event: event.to_owned(),
                local,
            },
        );
    }

    fn stop_loops(&mut self) {
        for (_, mut l) in std::mem::take(&mut self.loops) {
            l.player.queue_free();
            l.flat.queue_free();
        }
        self.weather_goal = None;
        for mut v in self.weather.drain(..) {
            v.player.queue_free();
        }
    }

    /// What was told last; nothing with the setting Off, also while the session stands still and tells
    /// nothing new. (A photo has its own.)
    fn weather_goal(&self) -> Option<(&'static str, f32)> {
        let off = super::prefs::weather() == crate::logic::prefs::WeatherLevel::Off
            && super::weather::picture().is_none();
        self.weather_goal.filter(|_| !off)
    }

    /// The loops of the weather go towards what was told last; what is silent ends.
    fn update_weather(&mut self, dt: f32) {
        const FADE: f32 = 1.2;
        if let Some((event, k)) = self.weather_goal()
            && k > 0.0
            && !self.shut_down
            && !self.weather.iter().any(|v| v.event == event)
        {
            let Some((stream, mix)) = self.pick_stream(event) else {
                self.weather_goal = None;
                return;
            };
            let mut p = AudioStreamPlayer::new_alloc();
            p.set_stream(&stream);
            p.set_bus(mix.bus.name());
            p.set_volume_db(-60.0);
            self.base_mut().add_child(&p);
            if !self.dry_run {
                p.play();
            }
            *self.played.entry(event.to_owned()).or_default() += 1;
            self.weather.push(WeatherVoice {
                event,
                player: p,
                volume_db: mix.volume_db,
                level: 0.0,
            });
        }
        let goal = self.weather_goal();
        self.weather.retain_mut(|v| {
            let to = goal.filter(|g| g.0 == v.event).map_or(0.0, |g| g.1);
            if v.level != to {
                v.level += (to - v.level).clamp(-dt / FADE, dt / FADE);
                let db = linear_to_db(v.level) + v.volume_db;
                v.player.set_volume_db(db.max(-60.0));
            }
            let over = v.level <= 0.0 && to <= 0.0;
            if over {
                v.player.queue_free();
            }
            !over
        });
    }

    fn set_ambience(&mut self, on: bool) {
        if !on {
            if let Some(mut p) = self.ambience_player.take() {
                p.queue_free();
            }
            if let Some((mut p, _, _)) = self.ambience_out.take() {
                p.queue_free();
            }
            self.ambience_in = None;
            return;
        }
        if self.ambience_player.is_some() || self.shut_down {
            return;
        }
        self.start_ambience(false);
    }

    /// Starts the biome's ambience bed (fading in if `fade`).
    fn start_ambience(&mut self, fade: bool) {
        let event = crate::logic::audio::ambience_event(&self.biome);
        let Some((stream, mix)) = self.pick_stream(event) else {
            return;
        };
        let mut p = AudioStreamPlayer::new_alloc();
        p.set_stream(&stream);
        p.set_bus(mix.bus.name());
        p.set_volume_db(if fade { -40.0 } else { mix.volume_db });
        self.base_mut().add_child(&p);
        if !self.dry_run {
            p.play();
        }
        *self.played.entry(event.to_owned()).or_default() += 1;
        self.ambience_player = Some(p);
        self.ambience_in = fade.then_some((0.0, mix.volume_db));
    }

    fn set_biome(&mut self, biome: &str) {
        if self.biome == biome || self.shut_down {
            return;
        }
        let old_bed = crate::logic::audio::ambience_event(&self.biome);
        self.biome = biome.to_owned();
        godot_print!("[audio] biome -> {biome}");
        // Exploration music follows the biome.
        if let Some(t) = self.music_track {
            let name = t.name_in(&self.biome);
            if Some(name) != self.music_name {
                self.music_name = Some(name);
                let stream = self.tracks.get(name).and_then(|i| load_stream(&i.path));
                godot_print!("[audio] music -> {name} (biome)");
                let d = self.music_tuning.crossfade;
                self.start_crossfade(stream, d, 0.0);
            }
        }
        // Crossfade the ambience bed.
        if self.ambience_player.is_some() && crate::logic::audio::ambience_event(biome) != old_bed {
            if let Some((mut p, _, _)) = self.ambience_out.take() {
                p.queue_free();
            }
            if let Some(p) = self.ambience_player.take() {
                let db = p.get_volume_db();
                self.ambience_out = Some((p, 0.0, db));
            }
            self.start_ambience(true);
        }
    }

    fn update_ambience(&mut self, dt: f32) {
        const FADE: f32 = 1.5;
        if let Some((t, target)) = &mut self.ambience_in {
            *t += dt;
            let k = (*t / FADE).min(1.0);
            let db = linear_to_db(k) + *target;
            if let Some(p) = &mut self.ambience_player {
                p.set_volume_db(db.max(-60.0));
            }
            if k >= 1.0 {
                self.ambience_in = None;
            }
        }
        if let Some((p, t, from)) = &mut self.ambience_out {
            *t += dt;
            let k = 1.0 - (*t / FADE).min(1.0);
            p.set_volume_db((linear_to_db(k) + *from).max(-60.0));
            if k <= 0.0
                && let Some((mut p, _, _)) = self.ambience_out.take()
            {
                p.queue_free();
            }
        }
    }

    fn set_music(&mut self, track: Option<Track>) {
        if track == self.music_track || self.shut_down {
            return;
        }
        self.music_track = track;
        let name = track.map(|t| t.name_in(&self.biome));
        self.music_name = name;
        let stream = name
            .and_then(|n| self.tracks.get(n))
            .and_then(|info| load_stream(&info.path));
        godot_print!("[audio] music -> {track:?} ({})", name.unwrap_or("-"));
        let duration = self.music_tuning.crossfade;
        self.start_crossfade(stream, duration, 0.0);
    }

    /// Starts `stream` (or silence) on the idle player and crossfades to it.
    fn start_crossfade(&mut self, stream: Option<Gd<AudioStream>>, duration: f32, at: f32) {
        if self.music_players.len() < 2 {
            return;
        }
        // A fade already in progress: cut its outgoing player now.
        if let Some(f) = self.music_fade.take() {
            self.music_players[f.from].stop();
        }
        let from = self.music_active;
        let to = 1 - from;
        let mut p = self.music_players[to].clone();
        match stream {
            Some(s) => {
                p.set_stream(&s);
                p.set_volume_db(linear_to_db(0.0));
                if !self.dry_run {
                    p.play_ex().from_position(at).done();
                }
            }
            None => p.stop(),
        }
        self.music_active = to;
        self.music_fade = Some(MusicFade {
            from,
            progress: 0.0,
            duration: duration.max(0.01),
        });
    }

    fn update_music(&mut self, dt: f32) {
        if let Some(f) = &mut self.music_fade {
            f.progress += dt / f.duration;
            let (out_g, in_g) = crossfade_gains(f.progress);
            let from = f.from;
            let done = f.progress >= 1.0;
            let active = self.music_active;
            self.music_players[from].set_volume_db(linear_to_db(out_g));
            self.music_players[active].set_volume_db(linear_to_db(in_g));
            if done {
                self.music_players[from].stop();
                self.music_fade = None;
            }
        }
        // Manifest loop points: before the fade-out at the end, crossfade into the top again.
        let Some(track) = self.music_track else {
            return;
        };
        if self.music_fade.is_some() || self.music_players.len() < 2 {
            return;
        }
        let Some((loop_end, loop_start)) = self
            .tracks
            .get(track.name_in(&self.biome))
            .and_then(|t| Some((t.loop_end?, t.loop_start)))
        else {
            return;
        };
        let p = &self.music_players[self.music_active];
        if p.is_playing() && f64::from(p.get_playback_position()) >= loop_end - 0.05 {
            let stream = p.get_stream();
            let d = self.music_tuning.loop_crossfade;
            // Back in past the intro (`loop_start_s` in the manifest), not at the top.
            self.start_crossfade(stream, d, loop_start as f32);
        }
    }
}

fn count_active<T: GodotClass>(voices: &[Voice<T>], event: &str) -> usize
where
    Gd<T>: PlayingQuery,
{
    voices
        .iter()
        .filter(|v| v.event == event && v.player.playing())
        .count()
}

/// Index of the voice to reuse: the oldest voice of `event` when stealing, else any idle voice,
/// else (pool full) the oldest voice overall. `None` = grow the pool.
fn pick_voice<T: GodotClass>(
    voices: &[Voice<T>],
    event: &str,
    steal: bool,
    cap: usize,
) -> Option<usize>
where
    Gd<T>: PlayingQuery,
{
    if steal
        && let Some((i, _)) = voices
            .iter()
            .enumerate()
            .filter(|(_, v)| v.event == event && v.player.playing())
            .min_by(|a, b| a.1.started.total_cmp(&b.1.started))
    {
        return Some(i);
    }
    if let Some(i) = voices.iter().position(|v| !v.player.playing()) {
        return Some(i);
    }
    if voices.len() < cap {
        return None;
    }
    voices
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.started.total_cmp(&b.1.started))
        .map(|(i, _)| i)
}

/// `is_playing` across the two player classes.
pub trait PlayingQuery {
    fn playing(&self) -> bool;
}

impl PlayingQuery for Gd<AudioStreamPlayer> {
    fn playing(&self) -> bool {
        self.is_playing()
    }
}

impl PlayingQuery for Gd<AudioStreamPlayer2D> {
    fn playing(&self) -> bool {
        self.is_playing()
    }
}
