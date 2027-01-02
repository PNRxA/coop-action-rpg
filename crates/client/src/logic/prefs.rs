//! User settings (`user://settings.json`): display and video, graphics quality, gameplay feel,
//! accessibility, controls (bindings plus gamepad dead zone and vibration) and the last used
//! play-menu values. Engine-free; `nodes::prefs` loads, applies and saves them. What each
//! option does: `docs/SETTINGS.md`.
//!
//! The file is shared with the audio director, which owns the `audio` key
//! ([`super::audio::VolumeSettings`]); [`Settings::merge_into_json`] writes only this module's
//! keys (`video`, `gameplay`, `controls`, `play`, `online`, ...) and keeps everything else. Loading is
//! tolerant: a missing or broken file, section or field takes its default and out-of-range
//! values are clamped.

use serde::{Deserialize, Serialize};

use super::access::{self, AimAssist, Outline};
use super::bindings::Bindings;
use super::inventory::View;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    #[default]
    Windowed,
    /// Borderless window covering the screen.
    Fullscreen,
    /// Exclusive fullscreen.
    Exclusive,
}

impl WindowMode {
    pub const ALL: [WindowMode; 3] = [
        WindowMode::Windowed,
        WindowMode::Fullscreen,
        WindowMode::Exclusive,
    ];
    pub fn label(self) -> &'static str {
        match self {
            WindowMode::Windowed => "Windowed",
            WindowMode::Fullscreen => "Fullscreen",
            WindowMode::Exclusive => "Exclusive",
        }
    }
}

/// Lights and atmosphere (darkened ambient, lantern lights, ambient particles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightingQuality {
    /// Flat, fully lit world (no ambient darkening, lights or ambient particles).
    Off,
    /// Darkened ambient and fewer lights, no flicker, light particles.
    Low,
    #[default]
    High,
}

impl LightingQuality {
    pub const ALL: [LightingQuality; 3] = [
        LightingQuality::Off,
        LightingQuality::Low,
        LightingQuality::High,
    ];
    pub fn label(self) -> &'static str {
        match self {
            LightingQuality::Off => "Off (flat)",
            LightingQuality::Low => "Low",
            LightingQuality::High => "High",
        }
    }
}

/// Which button glyphs prompts show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptStyle {
    /// Follow the last used device.
    #[default]
    Auto,
    Keyboard,
    Gamepad,
}

impl PromptStyle {
    pub const ALL: [PromptStyle; 3] = [
        PromptStyle::Auto,
        PromptStyle::Keyboard,
        PromptStyle::Gamepad,
    ];
    pub fn label(self) -> &'static str {
        match self {
            PromptStyle::Auto => "Last used device",
            PromptStyle::Keyboard => "Keyboard",
            PromptStyle::Gamepad => "Gamepad",
        }
    }
}

/// How much of the tracked quest the HUD shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackerMode {
    /// Full when something changes, then folds to the quest and its next step; hidden during
    /// boss fights, world events and windows.
    #[default]
    Auto,
    /// Always the whole step (still hidden during boss fights, events and windows).
    Full,
    /// Never shown (quest banners still are).
    Off,
}

impl TrackerMode {
    pub const ALL: [TrackerMode; 3] = [TrackerMode::Auto, TrackerMode::Full, TrackerMode::Off];
    pub fn label(self) -> &'static str {
        match self {
            TrackerMode::Auto => "Auto (folds)",
            TrackerMode::Full => "Always full",
            TrackerMode::Off => "Off",
        }
    }
}

/// How the 640x360 world is scaled to a window that is not an exact multiple of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitFilter {
    /// Nearest neighbour: sharp, but pixels come out uneven (some a screen pixel wider).
    Nearest,
    /// Sharp bilinear: scaled up by the largest whole number with nearest, then the small
    /// rest smoothed, so pixels look even with soft one-pixel seams.
    #[default]
    SharpBilinear,
}

impl FitFilter {
    pub const ALL: [FitFilter; 2] = [FitFilter::Nearest, FitFilter::SharpBilinear];
    pub fn label(self) -> &'static str {
        match self {
            FitFilter::Nearest => "Nearest",
            FitFilter::SharpBilinear => "Sharp bilinear",
        }
    }
}

/// Frame caps offered (0 = uncapped).
pub const FRAME_CAPS: [u16; 5] = [30, 60, 120, 144, 0];
/// UI scales offered, percent (applied as far as the window allows; see
/// [`effective_ui_scale`]).
pub const UI_SCALES: [u16; 3] = [100, 125, 150];

/// Graphics quality presets: each sets the individual options below it (changing one of
/// those makes the preset `Custom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsPreset {
    Low,
    Medium,
    #[default]
    High,
    Custom,
}

impl GraphicsPreset {
    /// The presets a player picks from (Custom is what they become when edited).
    pub const PICK: [GraphicsPreset; 3] = [
        GraphicsPreset::Low,
        GraphicsPreset::Medium,
        GraphicsPreset::High,
    ];
    pub fn label(self) -> &'static str {
        match self {
            GraphicsPreset::Low => "Low",
            GraphicsPreset::Medium => "Medium",
            GraphicsPreset::High => "High",
            GraphicsPreset::Custom => "Custom",
        }
    }
}

/// The parallax backdrop behind (and in front of) the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParallaxMode {
    /// Only the far layer (no mid / near layers, fog band or light shafts).
    Simple,
    #[default]
    Full,
}

impl ParallaxMode {
    pub const ALL: [ParallaxMode; 2] = [ParallaxMode::Simple, ParallaxMode::Full];
    pub fn label(self) -> &'static str {
        match self {
            ParallaxMode::Simple => "Far layer only",
            ParallaxMode::Full => "Full",
        }
    }
}

/// What hangs in the air of a zone and lives in it: mist, light shafts, shade between the lamps,
/// drifting shapes, swaying plants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Atmosphere {
    /// The look before there was any of it.
    Off,
    /// Colours and lamps; no moving mist, dust or insects.
    Reduced,
    #[default]
    Full,
}

impl Atmosphere {
    pub const ALL: [Atmosphere; 3] = [Atmosphere::Off, Atmosphere::Reduced, Atmosphere::Full];
    /// What it does, on the Graphics and the Access page.
    pub const HELP: &'static str = "Mist, light and shade in the zones. Reduced: colours and lamps, no moving mist, dust or insects. Off: the look without it.";
    pub fn label(self) -> &'static str {
        match self {
            Atmosphere::Off => "Off",
            Atmosphere::Reduced => "Reduced",
            Atmosphere::Full => "Full",
        }
    }
    /// The value called `name` (`--atmosphere=`).
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|a| a.label().eq_ignore_ascii_case(name))
    }
    /// The one the graphics presets have with this lighting: the default to go back to.
    pub fn with_lighting(q: LightingQuality) -> Self {
        match q {
            LightingQuality::Off => Atmosphere::Off,
            LightingQuality::Low => Atmosphere::Reduced,
            LightingQuality::High => Atmosphere::Full,
        }
    }
}

/// The weather underground: rain, spores, ash, mist, glass dust, draughts (docs/WEATHER_AND_PHOTOS.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherLevel {
    Off,
    /// Single drops, flakes and specks and a tint; no mist that rolls.
    Light,
    #[default]
    Full,
}

impl WeatherLevel {
    pub const ALL: [WeatherLevel; 3] = [WeatherLevel::Off, WeatherLevel::Light, WeatherLevel::Full];
    /// What it does, on the Graphics and the Access page.
    pub const HELP: &'static str = "Rain, spores, ash, mist, glass and draughts come and go. Light: single drops and flakes. Off: none, no sound.";
    pub fn label(self) -> &'static str {
        match self {
            WeatherLevel::Off => "Off",
            WeatherLevel::Light => "Light",
            WeatherLevel::Full => "Full",
        }
    }
    /// The one the graphics presets have with this lighting.
    pub fn with_lighting(q: LightingQuality) -> Self {
        match q {
            LightingQuality::Off => WeatherLevel::Off,
            LightingQuality::Low => WeatherLevel::Light,
            LightingQuality::High => WeatherLevel::Full,
        }
    }
}

/// How an action that is normally held works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldMode {
    #[default]
    Hold,
    /// Tap to start, tap again (or move, or let it finish) to stop.
    Toggle,
}

impl HoldMode {
    pub fn label(self) -> &'static str {
        match self {
            HoldMode::Hold => "Hold",
            HoldMode::Toggle => "Tap to toggle",
        }
    }
    pub fn toggle(self) -> Self {
        match self {
            HoldMode::Hold => HoldMode::Toggle,
            HoldMode::Toggle => HoldMode::Hold,
        }
    }
}

pub const MAX_SCALE: u8 = 6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub mode: WindowMode,
    /// Windowed size as a multiple of the 640x360 base viewport (1..=MAX_SCALE).
    pub scale: u8,
    /// Only integer scale factors (crisp pixels, may letterbox).
    pub pixel_perfect: bool,
    /// Lights and atmosphere quality (set by the graphics preset; shown on the Graphics tab).
    pub lighting: LightingQuality,
    /// Filter for the non-integer ("fit") scaling.
    pub fit_filter: FitFilter,
    pub vsync: bool,
    /// Frames per second cap (0 = uncapped; one of [`FRAME_CAPS`]).
    pub frame_cap: u16,
    /// Screen to use (index into the display server's screens; -1 = where the window is).
    pub monitor: i32,
    /// UI scale in percent (one of [`UI_SCALES`]); see [`effective_ui_scale`].
    pub ui_scale: u16,
    /// Larger text: the 7x10 pixel font instead of the 5x7 one for HUD, dialogue, hints,
    /// captions, toasts, chat and description boxes.
    pub large_text: bool,
}

impl Default for Video {
    fn default() -> Self {
        Self {
            mode: WindowMode::Windowed,
            scale: 2,
            pixel_perfect: true,
            lighting: LightingQuality::High,
            fit_filter: FitFilter::SharpBilinear,
            vsync: true,
            frame_cap: 0,
            monitor: -1,
            ui_scale: 100,
            large_text: false,
        }
    }
}

impl Video {
    /// The settings that change the window itself (mode, size, screen, scaling): changing
    /// one asks "keep these settings?" and reverts after 10 s.
    pub fn window_part(&self) -> (WindowMode, u8, bool, i32) {
        (self.mode, self.scale, self.pixel_perfect, self.monitor)
    }
}

/// The UI scale actually used for a requested `percent` when the world is drawn at
/// `world_scale` screen pixels per pixel: never below 1, and above 1 only when the window is
/// at least 2x (1280x720): at 1x a non-integer scale turns 5x7 glyphs into mush.
pub fn effective_ui_scale(percent: u16, world_scale: f32) -> f32 {
    let want = f32::from(percent.clamp(100, 200)) / 100.0;
    if world_scale < 1.99 { 1.0 } else { want }
}

/// Graphics quality (everything here applies live; see `docs/SETTINGS.md` for costs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graphics {
    pub preset: GraphicsPreset,
    /// Effect particles (hits, dust, sparks, title embers), 0..1 of the authored amount.
    pub particles: f32,
    pub parallax: ParallaxMode,
    /// Ambient particles (spores, motes, embers, ash) and light flicker.
    pub ambient: bool,
    /// Interior rock detail: shading, buried features, back walls, foreground accents.
    pub detail: bool,
    /// As chosen; in effect: [`Settings::atmosphere`]. Changed with [`Settings::set_atmosphere`].
    pub atmosphere: Atmosphere,
    /// The same: [`Settings::weather`], [`Settings::set_weather`].
    pub weather: WeatherLevel,
}

impl Default for Graphics {
    fn default() -> Self {
        Self::preset(GraphicsPreset::High)
    }
}

impl Graphics {
    /// The options a preset sets (`Custom` keeps High's).
    pub fn preset(p: GraphicsPreset) -> Self {
        match p {
            GraphicsPreset::Low => Self {
                preset: p,
                particles: 0.25,
                parallax: ParallaxMode::Simple,
                ambient: false,
                detail: false,
                atmosphere: Atmosphere::Off,
                weather: WeatherLevel::Off,
            },
            GraphicsPreset::Medium => Self {
                preset: p,
                particles: 0.5,
                parallax: ParallaxMode::Full,
                ambient: true,
                detail: true,
                atmosphere: Atmosphere::Reduced,
                weather: WeatherLevel::Light,
            },
            GraphicsPreset::High | GraphicsPreset::Custom => Self {
                preset: p,
                particles: 1.0,
                parallax: ParallaxMode::Full,
                ambient: true,
                detail: true,
                atmosphere: Atmosphere::Full,
                weather: WeatherLevel::Full,
            },
        }
    }

    /// Lighting quality of a preset.
    pub fn preset_lighting(p: GraphicsPreset) -> LightingQuality {
        match p {
            GraphicsPreset::Low => LightingQuality::Off,
            GraphicsPreset::Medium => LightingQuality::Low,
            GraphicsPreset::High | GraphicsPreset::Custom => LightingQuality::High,
        }
    }
}

/// Accessibility options (the colour-blind status colours and the revive toggle predate this
/// section and stay in `gameplay`, large text in `video`, for old files). What each does, in
/// words: [`super::access::OPTIONS`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Access {
    /// High-contrast UI: opaque dark panels, white body text, brighter dim text and a thicker
    /// focus ring.
    pub high_contrast: bool,
    /// Captions for important sound cues (boss telegraphs, a revive call, the trial bell...).
    pub captions: bool,
    /// The fishing reel: hold Slash to reel, or tap to start / stop reeling.
    pub reel: HoldMode,
    /// The first-launch step was answered (or skipped, or the file is older than it).
    pub asked: bool,
    // -- seeing
    /// With `video.large_text`: larger still.
    pub largest_text: bool,
    pub outline_me: Outline,
    pub outline_foes: Outline,
    pub outline_hazards: Outline,
    /// Percent of darkening over the scenery (one of [`access::DIMMING`]).
    pub dim_background: u16,
    /// An arrow over the player's own character.
    pub marker: bool,
    // -- hearing
    /// With `captions`: ordinary foes' wind-ups and other small cues as well.
    pub captions_all: bool,
    /// Signs at the edge of the view for dangers one could only hear.
    pub sound_cues: bool,
    pub mono: bool,
    // -- reading
    pub plain_font: bool,
    /// Percent of the usual time that messages stay (one of [`access::NOTICES`]).
    pub notice_time: u16,
    pub speech: bool,
    /// Percent (one of [`access::SPEECH_RATE`]).
    pub speech_rate: u16,
    /// 0..1.
    pub speech_volume: f32,
    // -- hands
    pub hold_attack: bool,
    pub auto_run: bool,
    /// `Toggle`: every jump is a full one.
    pub jump: HoldMode,
    pub aim: HoldMode,
    pub ability_mod: HoldMode,
    pub wheel: HoldMode,
    // -- assist (the player's own character only)
    /// Percent of the damage of blows that is taken (one of [`access::DAMAGE`]).
    pub damage_taken: u16,
    /// Percent of the damage of hazards and falls (one of [`access::HAZARDS`]).
    pub hazards: u16,
    /// Percent length of the player's own timing windows (one of [`access::TIMING`]).
    pub timing: u16,
    /// Percent length of foes' wind-ups while alone in the zone (one of [`access::WINDUPS`]).
    pub windups: u16,
    pub aim_assist: AimAssist,
    // -- motion and light
    /// One switch for everything that moves or flashes for effect only.
    pub calm: bool,
    pub flash_limit: bool,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            high_contrast: false,
            captions: false,
            reel: HoldMode::Hold,
            asked: false,
            largest_text: false,
            outline_me: Outline::Off,
            outline_foes: Outline::Off,
            outline_hazards: Outline::Off,
            dim_background: 0,
            marker: false,
            captions_all: false,
            sound_cues: false,
            mono: false,
            plain_font: false,
            notice_time: 100,
            speech: false,
            speech_rate: 100,
            speech_volume: 0.8,
            hold_attack: false,
            auto_run: false,
            jump: HoldMode::Hold,
            aim: HoldMode::Hold,
            ability_mod: HoldMode::Hold,
            wheel: HoldMode::Hold,
            damage_taken: 100,
            hazards: 100,
            timing: 100,
            windups: 100,
            aim_assist: AimAssist::Normal,
            calm: false,
            flash_limit: false,
        }
    }
}

impl Access {
    fn sanitize(&mut self) {
        let fix = |v: &mut u16, all: &[u16]| *v = access::nearest(all, *v);
        fix(&mut self.dim_background, &access::DIMMING);
        fix(&mut self.notice_time, &access::NOTICES);
        fix(&mut self.speech_rate, &access::SPEECH_RATE);
        fix(&mut self.damage_taken, &access::DAMAGE);
        fix(&mut self.hazards, &access::HAZARDS);
        fix(&mut self.timing, &access::TIMING);
        fix(&mut self.windups, &access::WINDUPS);
        self.speech_volume = clamp_mul(self.speech_volume, 1.0);
    }
}

/// The section field by field: one value nobody knows (a file from a newer version, or edited by
/// hand) must not switch off everything else somebody needs to be able to play.
fn access_section(root: &serde_json::Value) -> Access {
    let Some(saved) = root.get("access").and_then(serde_json::Value::as_object) else {
        return Access::default();
    };
    let Ok(serde_json::Value::Object(mut good)) = serde_json::to_value(Access::default()) else {
        return Access::default();
    };
    for (k, v) in saved {
        let Some(old) = good.insert(k.clone(), v.clone()) else {
            good.remove(k);
            continue;
        };
        if serde_json::from_value::<Access>(good.clone().into()).is_err() {
            good.insert(k.clone(), old);
        }
    }
    serde_json::from_value(good.into()).unwrap_or_default()
}

/// Gamepad options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputOpts {
    /// Stick dead zone (0.05..0.6) for every stick action.
    pub deadzone: f32,
    /// Rumble strength (0 = off .. 1).
    pub vibration: f32,
}

impl Default for InputOpts {
    fn default() -> Self {
        Self {
            deadzone: 0.3,
            vibration: 0.6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gameplay {
    /// Camera shake multiplier (0 = off, 1 = default, up to 1.5).
    pub screen_shake: f32,
    /// Hit-stop length multiplier (0 = off, 1 = default).
    pub hit_stop: f32,
    pub damage_numbers: bool,
    pub prompts: PromptStyle,
    /// Chat bubbles over other players' heads.
    pub chat_bubbles: bool,
    /// Other players' companions are shown (and heard).
    pub others_companions: bool,
    /// Friends may ask us to trade, and to a friendly duel. Off: they read that we don't want to.
    pub trade_requests: bool,
    pub duel_requests: bool,
    /// Hit flashes and light pops (0 = off, 1 = default).
    pub flashes: f32,
    /// The quest tracker on the HUD.
    pub quest_tracker: TrackerMode,
    /// First-time hints (onboarding); off hides them (they stay in Help).
    pub hints: bool,
    /// Colour-blind-safe status colours: blue / orange instead of green / red for better /
    /// worse and ready / not (shapes and words are shown either way).
    pub colorblind: bool,
    /// Reviving a downed ally: a tap starts it and it keeps going (until you move or tap
    /// again) instead of holding the key.
    pub revive_toggle: bool,
}

impl Default for Gameplay {
    fn default() -> Self {
        Self {
            screen_shake: 1.0,
            hit_stop: 1.0,
            damage_numbers: true,
            prompts: PromptStyle::Auto,
            chat_bubbles: true,
            others_companions: true,
            trade_requests: true,
            duel_requests: true,
            flashes: 1.0,
            quest_tracker: TrackerMode::Auto,
            hints: true,
            colorblind: false,
            revive_toggle: false,
        }
    }
}

/// Values remembered from the play menu.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayPrefs {
    pub address: String,
    pub world: String,
}

/// More hosted worlds than anybody visits; the oldest go first.
const GOODS_TOLD_MAX: usize = 50;

/// Host online / Join with code (`logic/online.rs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlinePrefs {
    /// The player's own Lilypad server. Empty: the one the game was built with. `off`: none.
    pub server: String,
    /// Friends don't see this computer's internet address, at the price of a slower way: when we
    /// host,
    pub hide_hosting: bool,
    /// and when we join with a code. Each is chosen on its own page.
    pub hide_joining: bool,
    /// Friends at once in a world we host.
    pub seats: u8,
    /// The code of our world is shown as `****-****` (for pictures and streams); copying gives it.
    pub hide_code: bool,
    /// Servers with worlds of their own that were joined by a code, by their keys.
    pub servers: Vec<super::online::KnownServer>,
    /// Hosted worlds whose chest or market has said with whom the things in it are (their codes,
    /// which nobody can join by).
    pub goods_told: Vec<String>,
    /// Words that others wrote on their lamps are not shown (docs/OWN_LAMPS.md)...
    pub hide_lamp_words: bool,
    /// ...or not those of these players, nor their names there (`PublicId` in hex).
    pub hidden_keepers: Vec<String>,
}

/// Most players kept in [`OnlinePrefs::hidden_keepers`]; the oldest goes.
const HIDDEN_MAX: usize = 256;

impl OnlinePrefs {
    pub fn hides_keeper(&self, who: &str) -> bool {
        self.hidden_keepers.iter().any(|h| h == who)
    }

    pub fn hide_keeper(&mut self, who: &str, on: bool) {
        self.hidden_keepers.retain(|h| h != who);
        if on {
            self.hidden_keepers.push(who.to_owned());
            let old = self.hidden_keepers.len().saturating_sub(HIDDEN_MAX);
            self.hidden_keepers.drain(..old);
        }
    }
}

impl Default for OnlinePrefs {
    fn default() -> Self {
        Self {
            server: String::new(),
            hide_hosting: false,
            hide_joining: false,
            seats: super::online::SEATS,
            hide_code: false,
            servers: Vec::new(),
            goods_told: Vec::new(),
            hide_lamp_words: false,
            hidden_keepers: Vec::new(),
        }
    }
}

/// Developer tools: the dev menu (F1) and the console (~).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DevPrefs {
    pub tools: bool,
}

impl Default for DevPrefs {
    fn default() -> Self {
        Self { tools: true }
    }
}

/// Instruments (docs/INSTRUMENTS.md). (How loud others play is a volume, `audio.players`.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicPrefs {
    /// Other players' instruments are heard.
    pub others: bool,
    /// The pulse of the shared beat is heard (the lamp shows it either way).
    pub pulse: bool,
    /// Names of players whose instruments are not heard.
    pub muted: Vec<String>,
}

impl Default for MusicPrefs {
    fn default() -> Self {
        Self {
            others: true,
            pulse: true,
            muted: Vec::new(),
        }
    }
}

/// Most names kept in [`MusicPrefs::muted`]; the oldest goes.
const MUTED_MAX: usize = 64;

impl MusicPrefs {
    pub fn hears(&self, name: &str) -> bool {
        self.others && !self.is_muted(name)
    }
    pub fn is_muted(&self, name: &str) -> bool {
        self.muted.iter().any(|n| n == name)
    }
    pub fn set_muted(&mut self, name: &str, muted: bool) {
        self.muted.retain(|n| n != name);
        if muted {
            self.muted.push(name.to_owned());
        }
    }
}

/// How each page lists what somebody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lists {
    pub bag: View,
    pub stash: View,
    /// The friends' chest of a world.
    pub chest: View,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    pub video: Video,
    pub graphics: Graphics,
    pub gameplay: Gameplay,
    pub access: Access,
    pub input: InputOpts,
    pub controls: Bindings,
    pub play: PlayPrefs,
    pub online: OnlinePrefs,
    pub dev: DevPrefs,
    pub music: MusicPrefs,
    /// Photo mode's last look, frame and size.
    pub photo: super::photo::Kept,
    pub lists: Lists,
}

fn section<T: for<'de> Deserialize<'de> + Default>(root: &serde_json::Value, key: &str) -> T {
    root.get(key)
        .and_then(|v| serde_json::from_value::<T>(v.clone()).ok())
        .unwrap_or_default()
}

impl Settings {
    /// What somebody wrote on a lamp is not shown: nobody's is, or theirs isn't, or they are muted altogether.
    pub fn hides_words(&self, who: &str, name: &str) -> bool {
        self.online.hide_lamp_words || self.online.hides_keeper(who) || self.music.is_muted(name)
    }
}

/// The `online` section. Whoever hid their address when there was one setting for both ways
/// (`hide_address`) goes on hiding it in both, until they choose otherwise. (Read by themselves:
/// a value nobody can read elsewhere in the section must not show anybody's address.)
fn online_section(root: &serde_json::Value) -> OnlinePrefs {
    let on = |key: &str| root.get("online")?.get(key)?.as_bool();
    let before = on("hide_address").unwrap_or(false);
    OnlinePrefs {
        hide_hosting: on("hide_hosting").unwrap_or(before),
        hide_joining: on("hide_joining").unwrap_or(before),
        ..section(root, "online")
    }
}

/// Whether a file without `access.asked` was written by an older version. The volume sliders write
/// `audio` alone, and this version's do too, on the options page of a first launch: only the old
/// ones know no volume for warnings.
fn from_before_the_step(root: &serde_json::Value) -> bool {
    const OURS: [&str; 7] = [
        "video", "graphics", "gameplay", "input", "controls", "play", "dev",
    ];
    OURS.iter().any(|k| root.get(k).is_some())
        || root
            .get("audio")
            .is_some_and(|a| a.is_object() && a.get("warnings").is_none())
}

fn clamp_mul(v: f32, max: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, max)
    } else {
        1.0
    }
}

impl Settings {
    pub fn from_json(src: &str) -> Self {
        let root = serde_json::from_str::<serde_json::Value>(src).unwrap_or_default();
        let mut s = Self {
            video: section(&root, "video"),
            graphics: section(&root, "graphics"),
            gameplay: section(&root, "gameplay"),
            access: access_section(&root),
            input: section(&root, "input"),
            controls: root
                .get("controls")
                .map(Bindings::from_json)
                .unwrap_or_default(),
            play: section(&root, "play"),
            online: online_section(&root),
            dev: section(&root, "dev"),
            music: section(&root, "music"),
            photo: section(&root, "photo"),
            lists: section(&root, "lists"),
        };
        // Settings saved before the first-launch step existed: this is no first launch.
        if root.pointer("/access/asked").is_none() && from_before_the_step(&root) {
            s.access.asked = true;
        }
        // Saved before there was an atmosphere: the one its preset has now.
        if root.pointer("/graphics/atmosphere").is_none() {
            s.graphics.atmosphere = Graphics::preset(s.graphics.preset).atmosphere;
        }
        if root.pointer("/graphics/weather").is_none() {
            // (Whoever took the mist away, by "Easier to see" or by hand, wants none of this either.)
            s.graphics.weather = match s.graphics.atmosphere {
                Atmosphere::Off => WeatherLevel::Off,
                _ => Graphics::preset(s.graphics.preset).weather,
            };
        }
        s.sanitize();
        s
    }

    /// Changes the atmosphere. The preset is then the one all the options make up, else Custom.
    pub fn set_atmosphere(&mut self, a: Atmosphere) {
        self.graphics.atmosphere = a;
        self.find_preset();
    }

    /// The same for the weather.
    pub fn set_weather(&mut self, w: WeatherLevel) {
        self.graphics.weather = w;
        self.find_preset();
    }

    fn find_preset(&mut self) {
        self.graphics.preset = GraphicsPreset::PICK
            .into_iter()
            .find(|&p| {
                let mut g = self.graphics.clone();
                g.preset = p;
                g == Graphics::preset(p) && self.video.lighting == Graphics::preset_lighting(p)
            })
            .unwrap_or(GraphicsPreset::Custom);
    }

    /// The atmosphere in effect: none without lighting, nothing that drifts with the calm picture.
    pub fn atmosphere(&self) -> Atmosphere {
        if self.video.lighting == LightingQuality::Off {
            Atmosphere::Off
        } else if self.access.calm {
            self.graphics.atmosphere.min(Atmosphere::Reduced)
        } else {
            self.graphics.atmosphere
        }
    }

    /// The weather in effect: none without atmosphere, no mist that rolls with a reduced one.
    pub fn weather(&self) -> WeatherLevel {
        match self.atmosphere() {
            Atmosphere::Off => WeatherLevel::Off,
            Atmosphere::Reduced => self.graphics.weather.min(WeatherLevel::Light),
            Atmosphere::Full => self.graphics.weather,
        }
    }

    pub fn sanitize(&mut self) {
        self.video.scale = self.video.scale.clamp(1, MAX_SCALE);
        if !FRAME_CAPS.contains(&self.video.frame_cap) {
            self.video.frame_cap = FRAME_CAPS
                .iter()
                .copied()
                .filter(|&c| c != 0)
                .min_by_key(|&c| (i32::from(c) - i32::from(self.video.frame_cap)).abs())
                .unwrap_or(0);
        }
        if !UI_SCALES.contains(&self.video.ui_scale) {
            self.video.ui_scale = 100;
        }
        self.video.monitor = self.video.monitor.clamp(-1, 15);
        self.graphics.particles = clamp_mul(self.graphics.particles, 1.0);
        self.input.deadzone = if self.input.deadzone.is_finite() {
            self.input.deadzone.clamp(0.05, 0.6)
        } else {
            0.3
        };
        self.input.vibration = clamp_mul(self.input.vibration, 1.0);
        self.gameplay.screen_shake = clamp_mul(self.gameplay.screen_shake, 1.5);
        self.gameplay.hit_stop = clamp_mul(self.gameplay.hit_stop, 1.0);
        self.gameplay.flashes = clamp_mul(self.gameplay.flashes, 1.0);
        self.access.sanitize();
        let extra = self.music.muted.len().saturating_sub(MUTED_MAX);
        self.music.muted.drain(..extra);
        self.play.address = self.play.address.trim().chars().take(200).collect();
        self.online.server = self.online.server.trim().chars().take(400).collect();
        let extra = self.online.goods_told.len().saturating_sub(GOODS_TOLD_MAX);
        self.online.goods_told.drain(..extra);
        self.online.seats = self.online.seats.clamp(1, super::online::MAX_SEATS);
        // (With its password, `code#password`.)
        let max = super::world_page::MAX_WORLD_FIELD;
        self.play.world = self.play.world.trim().chars().take(max).collect();
    }

    /// Writes this module's sections into an existing settings file, keeping its other keys.
    pub fn merge_into_json(&self, existing: &str) -> String {
        let mut root = serde_json::from_str::<serde_json::Value>(existing)
            .ok()
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        if let Some(obj) = root.as_object_mut() {
            let mut put = |k: &str, v: serde_json::Result<serde_json::Value>| {
                if let Ok(v) = v {
                    obj.insert(k.to_owned(), v);
                }
            };
            put("video", serde_json::to_value(&self.video));
            put("graphics", serde_json::to_value(&self.graphics));
            put("gameplay", serde_json::to_value(&self.gameplay));
            put("access", serde_json::to_value(&self.access));
            put("input", serde_json::to_value(&self.input));
            put("controls", Ok(self.controls.to_json()));
            put("play", serde_json::to_value(&self.play));
            put("online", serde_json::to_value(&self.online));
            put("dev", serde_json::to_value(&self.dev));
            put("music", serde_json::to_value(&self.music));
            put("photo", serde_json::to_value(&self.photo));
            put("lists", serde_json::to_value(self.lists));
        }
        serde_json::to_string_pretty(&root).unwrap_or_default()
    }
}

/// A shareable world code for "Host": two words + two digits, from `seed`.
pub fn random_world_code(seed: u64) -> String {
    const A: [&str; 16] = [
        "amber", "mossy", "quiet", "bright", "hollow", "silver", "ember", "misty", "lucky",
        "sunken", "crystal", "gentle", "wild", "rusty", "velvet", "drowsy",
    ];
    const B: [&str; 16] = [
        "lantern", "grotto", "moth", "spire", "brook", "shell", "hollow", "bell", "root", "shard",
        "glade", "cairn", "ember", "pool", "nook", "gate",
    ];
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    format!(
        "{}-{}-{:02}",
        A[(x & 15) as usize],
        B[((x >> 8) & 15) as usize],
        (x >> 16) % 100
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::audio::VolumeSettings;
    use crate::logic::bindings::{Bind, Device, keys};

    /// A filter left on weapons hid the helmet found the next day. The order stays.
    #[test]
    fn a_new_start_shows_everything_in_the_order_chosen() {
        use crate::logic::inventory::{Show, SortBy, View};
        let mut s = Settings::default();
        let view = View {
            sort: SortBy::Level,
            back: true,
            show: Show::Weapons,
        };
        s.lists = Lists {
            bag: view,
            stash: view,
            chest: view,
        };
        // (Also out of a file that an older version wrote.)
        let file = s.merge_into_json("{}");
        assert!(file.contains("weapons"), "{file}");
        let all = View {
            show: Show::All,
            ..view
        };
        let next = Settings::from_json(&file).lists;
        assert_eq!((next.bag, next.stash, next.chest), (all, all, all));
    }

    #[test]
    fn roundtrip_keeps_audio_and_unknown_keys() {
        let mut s = Settings::default();
        s.video.mode = WindowMode::Fullscreen;
        s.video.scale = 3;
        s.gameplay.screen_shake = 0.5;
        s.gameplay.hit_stop = 0.0;
        s.gameplay.damage_numbers = false;
        s.gameplay.prompts = PromptStyle::Gamepad;
        s.play.address = "example.org:7777".into();
        s.online.server = "lily.example.org".into();
        s.online.seats = 11;
        s.online.hide_joining = true;
        s.play.world = "amber-moth-12".into();
        s.controls
            .assign("use_potion", 0, Bind::key(keys::ch('G')))
            .unwrap();
        let vol = VolumeSettings {
            music: 0.25,
            ..Default::default()
        };
        let existing = vol.merge_into_settings_json(r#"{"future": {"x": 1}}"#);
        let json = s.merge_into_json(&existing);
        assert_eq!(Settings::from_json(&json), s);
        // The audio director's section and unknown keys survive.
        assert_eq!(VolumeSettings::from_settings_json(&json), vol);
        assert!(json.contains("\"future\""));
        // ...and the audio director writing again keeps ours.
        let json2 = VolumeSettings::default().merge_into_settings_json(&json);
        assert_eq!(Settings::from_json(&json2), s);
    }

    #[test]
    fn muted_musicians_are_kept() {
        let mut s = Settings::from_json("{}");
        assert!(
            s.music.hears("Ann") && s.music.pulse,
            "old files hear everyone"
        );
        s.music.set_muted("Ann", true);
        s.music.set_muted("Ann", true);
        let mut s = Settings::from_json(&s.merge_into_json(""));
        assert_eq!(s.music.muted, ["Ann"]);
        assert!(!s.music.hears("Ann") && s.music.hears("Bob"));
        s.music.set_muted("Ann", false);
        s.music.others = false;
        assert!(!s.music.hears("Ann") && !s.music.is_muted("Ann"));
        (0..200).for_each(|i| s.music.set_muted(&i.to_string(), true));
        s.sanitize();
        assert_eq!(
            (s.music.muted.len(), s.music.is_muted("199")),
            (MUTED_MAX, true)
        );
    }

    #[test]
    fn tolerant_loading() {
        assert_eq!(Settings::from_json("garbage"), Settings::default());
        assert_eq!(Settings::from_json(""), Settings::default());
        let s = Settings::from_json(
            r#"{"video": {"scale": 99, "mode": "bogus"},
                "gameplay": {"screen_shake": 7.0, "hit_stop": -1, "damage_numbers": false},
                "controls": "nope",
                "play": {"world": "  w1  "}}"#,
        );
        // A bad enum value drops the whole section to defaults; the rest load.
        assert_eq!(s.video, Video::default());
        assert_eq!(s.gameplay.screen_shake, 1.5);
        assert_eq!(s.gameplay.hit_stop, 0.0);
        assert!(!s.gameplay.damage_numbers);
        assert_eq!(s.controls, Bindings::default());
        assert_eq!(s.play.world, "w1");
        let s = Settings::from_json(r#"{"video": {"scale": 0}}"#);
        assert_eq!(s.video.scale, 1);
        assert!(s.video.pixel_perfect);
    }

    #[test]
    fn comfort_settings_default_for_old_files_and_roundtrip() {
        // A settings file from before the comfort options: they take their defaults.
        let old = Settings::from_json(
            r#"{"gameplay": {"screen_shake": 0.5, "hit_stop": 1, "damage_numbers": true, "prompts": "auto", "chat_bubbles": true}}"#,
        );
        assert_eq!(old.gameplay.screen_shake, 0.5);
        assert_eq!(old.gameplay.flashes, 1.0);
        assert_eq!(old.gameplay.quest_tracker, TrackerMode::Auto);
        assert!(old.gameplay.hints);
        assert!(!old.gameplay.colorblind);
        assert!(!old.gameplay.revive_toggle);
        let mut s = Settings::default();
        s.gameplay.flashes = 0.25;
        s.gameplay.quest_tracker = TrackerMode::Off;
        s.gameplay.hints = false;
        s.gameplay.colorblind = true;
        s.gameplay.revive_toggle = true;
        assert_eq!(Settings::from_json(&s.merge_into_json("{}")), s);
        let s = Settings::from_json(r#"{"gameplay": {"flashes": 9}}"#);
        assert_eq!(s.gameplay.flashes, 1.0);
    }

    #[test]
    fn options_default_for_old_files_and_roundtrip() {
        // A settings file from before the display / graphics / accessibility options.
        let old = Settings::from_json(
            r#"{"video": {"mode": "windowed", "scale": 3, "pixel_perfect": true, "lighting": "low"}}"#,
        );
        assert_eq!(old.video.scale, 3);
        assert_eq!(old.video.lighting, LightingQuality::Low);
        assert!(old.video.vsync);
        assert_eq!(old.video.frame_cap, 0);
        assert_eq!(old.video.monitor, -1);
        assert_eq!(old.video.ui_scale, 100);
        assert!(!old.video.large_text);
        assert_eq!(old.video.fit_filter, FitFilter::SharpBilinear);
        assert_eq!(old.graphics, Graphics::default());
        let asked = Access {
            asked: true,
            ..Access::default()
        };
        assert_eq!(old.access, asked);
        assert!(old.access.asked);
        assert_eq!(old.input, InputOpts::default());
        let mut s = Settings::default();
        s.video.vsync = false;
        s.video.frame_cap = 144;
        s.video.monitor = 1;
        s.video.ui_scale = 150;
        s.video.large_text = true;
        s.video.pixel_perfect = false;
        s.video.fit_filter = FitFilter::Nearest;
        s.graphics = Graphics::preset(GraphicsPreset::Low);
        s.graphics.preset = GraphicsPreset::Custom;
        s.graphics.detail = true;
        s.access.high_contrast = true;
        s.access.captions = true;
        s.access.reel = HoldMode::Toggle;
        s.input.deadzone = 0.15;
        s.input.vibration = 0.0;
        assert_eq!(Settings::from_json(&s.merge_into_json("{}")), s);
        // Out of range values are pulled in.
        let s = Settings::from_json(
            r#"{"video": {"frame_cap": 100, "ui_scale": 333, "monitor": 99},
                "graphics": {"particles": 7}, "input": {"deadzone": 2, "vibration": -1}}"#,
        );
        assert_eq!(s.video.frame_cap, 120);
        assert_eq!(s.video.ui_scale, 100);
        assert_eq!(s.video.monitor, 15);
        assert_eq!(s.graphics.particles, 1.0);
        assert_eq!(s.input.deadzone, 0.6);
        assert_eq!(s.input.vibration, 0.0);
    }

    #[test]
    fn access_defaults_for_old_files_and_keeps_what_it_can_read() {
        // A file of the version before: the three options it had, and no first-launch step.
        let old = Settings::from_json(
            r#"{"gameplay": {"colorblind": true}, "video": {"large_text": true},
                "access": {"high_contrast": true, "captions": true, "reel": "toggle"}}"#,
        );
        let want = Access {
            high_contrast: true,
            captions: true,
            reel: HoldMode::Toggle,
            asked: true,
            ..Access::default()
        };
        assert_eq!(old.access, want);
        assert!(old.gameplay.colorblind && old.video.large_text);
        // Only the volume was ever changed: an old player's file, unless this version wrote it.
        let audio = |a: &str| Settings::from_json(&format!(r#"{{"audio": {a}}}"#));
        assert!(audio(r#"{"music": 0.3}"#).access.asked);
        assert!(!audio(r#"{"music": 0.3, "warnings": 0.9}"#).access.asked);
        // A fresh install has not been asked; once written, the answer counts.
        assert!(!Settings::from_json("").access.asked);
        let fresh = Settings::default().merge_into_json("{}");
        assert!(!Settings::from_json(&fresh).access.asked);
        // One unknown value or key costs only itself.
        let s = Settings::from_json(
            r#"{"access": {"outline_foes": "plaid", "outline_me": "cyan", "from_the_future": 3,
                "damage_taken": 60, "timing": 9999, "hazards": -4, "speech_volume": 7, "calm": true}}"#,
        );
        assert_eq!(s.access.outline_foes, Outline::Off);
        assert_eq!(s.access.outline_me, Outline::Cyan);
        assert_eq!(s.access.damage_taken, 50);
        assert_eq!(s.access.timing, 300);
        assert_eq!(s.access.hazards, 100);
        assert_eq!(s.access.speech_volume, 1.0);
        assert!(s.access.calm);
    }

    #[test]
    fn presets_and_ui_scale() {
        let low = Graphics::preset(GraphicsPreset::Low);
        let high = Graphics::preset(GraphicsPreset::High);
        assert!(low.particles < high.particles);
        assert!(!low.ambient && !low.detail && low.parallax == ParallaxMode::Simple);
        assert_eq!(
            Graphics::preset_lighting(GraphicsPreset::Low),
            LightingQuality::Off
        );
        assert_eq!(effective_ui_scale(150, 1.0), 1.0);
        assert_eq!(effective_ui_scale(150, 2.0), 1.5);
        assert_eq!(effective_ui_scale(125, 3.0), 1.25);
        assert_eq!(effective_ui_scale(50, 3.0), 1.0);
    }

    #[test]
    fn the_weather_follows_the_preset_and_the_atmosphere() {
        use WeatherLevel::{Full, Light, Off};
        for (p, w) in GraphicsPreset::PICK.into_iter().zip([Off, Light, Full]) {
            assert_eq!(Graphics::preset(p).weather, w);
            assert_eq!(WeatherLevel::with_lighting(Graphics::preset_lighting(p)), w);
        }
        let mut s = Settings::default();
        assert_eq!(s.weather(), Full);
        s.set_atmosphere(Atmosphere::Reduced);
        assert_eq!((s.weather(), s.graphics.weather), (Light, Full));
        s.set_atmosphere(Atmosphere::Off);
        assert_eq!(s.weather(), Off);
        s.set_atmosphere(Atmosphere::Full);
        s.access.calm = true;
        assert_eq!(s.weather(), Light, "its tint and its sound");
        s.access.calm = false;
        s.set_weather(Off);
        assert_eq!(
            (s.weather(), s.graphics.preset),
            (Off, GraphicsPreset::Custom)
        );
        s.set_weather(Full);
        assert_eq!(s.graphics.preset, GraphicsPreset::High);
        // Files from before there was any.
        let of = |g: &str| {
            Settings::from_json(&format!(r#"{{"graphics": {g}}}"#))
                .graphics
                .weather
        };
        assert_eq!(of("{}"), Full);
        assert_eq!(of(r#"{"preset": "medium"}"#), Light);
        assert_eq!(of(r#"{"preset": "low"}"#), Off);
        assert_eq!(of(r#"{"preset": "custom", "atmosphere": "off"}"#), Off);
        assert_eq!(of(r#"{"preset": "custom", "atmosphere": "full"}"#), Full);
        assert_eq!(of(r#"{"weather": "light"}"#), Light);
        assert_eq!(of(r#"{"weather": "hail"}"#), Full);
    }

    #[test]
    fn the_atmosphere_follows_the_preset_the_lighting_and_the_calm_picture() {
        use Atmosphere::{Full, Off, Reduced};
        for (p, a) in GraphicsPreset::PICK.into_iter().zip([Off, Reduced, Full]) {
            assert_eq!(Graphics::preset(p).atmosphere, a);
            assert_eq!(
                Atmosphere::with_lighting(Graphics::preset_lighting(p)),
                a,
                "{p:?}"
            );
        }
        let mut s = Settings::default();
        assert_eq!(s.atmosphere(), Full);
        // Alone it makes the preset Custom; put back, the preset is itself again.
        s.set_atmosphere(Reduced);
        assert_eq!(s.graphics.preset, GraphicsPreset::Custom);
        assert_eq!(Settings::from_json(&s.merge_into_json("{}")), s);
        s.set_atmosphere(Full);
        assert_eq!(s, Settings::default());
        s.access.calm = true;
        assert_eq!((s.atmosphere(), s.graphics.atmosphere), (Reduced, Full));
        s.set_atmosphere(Off);
        assert_eq!(s.atmosphere(), Off);
        s.access.calm = false;
        s.set_atmosphere(Full);
        s.video.lighting = LightingQuality::Off;
        assert_eq!(s.atmosphere(), Off);
        // Files from before it, and one with a word nobody knows.
        let of = |g: &str| Settings::from_json(&format!(r#"{{"graphics": {g}}}"#)).graphics;
        assert_eq!(of("{}").atmosphere, Full);
        assert_eq!(of(r#"{"preset": "medium"}"#).atmosphere, Reduced);
        assert_eq!(of(r#"{"preset": "low"}"#).atmosphere, Off);
        assert_eq!(of(r#"{"preset": "custom"}"#).atmosphere, Full);
        assert_eq!(of(r#"{"atmosphere": "off"}"#).atmosphere, Off);
        assert_eq!(of(r#"{"atmosphere": "thick"}"#).atmosphere, Full);
        assert_eq!(Atmosphere::named("reduced"), Some(Reduced));
        assert_eq!(Atmosphere::named("thick"), None);
    }

    #[test]
    fn controls_partial_file_merges_defaults() {
        let s = Settings::from_json(
            r#"{"controls": {"jump": {"keys": [{"t":"key","code":80}, null, null], "pad": [{"t":"button","index":0}, null]}}}"#,
        );
        let j = s.controls.get("jump").unwrap();
        assert_eq!(j.first(Device::Keyboard), Some(Bind::key(80)));
        assert_eq!(s.controls.get("attack"), Bindings::default().get("attack"));
    }

    #[test]
    fn world_codes() {
        let a = random_world_code(1);
        assert_eq!(a, random_world_code(1));
        assert_ne!(a, random_world_code(2));
        assert_eq!(coop_protocol::normalize_world_code(&a), a);
    }

    #[test]
    fn online_settings_are_tidied() {
        let s = Settings::from_json(r#"{"online": {"seats": 0, "server": " off "}}"#);
        assert_eq!((s.online.seats, s.online.server.as_str()), (1, "off"));
        let s = Settings::from_json(r#"{"online": {"seats": 200}}"#);
        assert_eq!(s.online.seats, crate::logic::online::MAX_SEATS);
        let s = Settings::from_json("{}");
        assert_eq!(s.online, OnlinePrefs::default());
        assert_eq!(s.online.seats, 7);
        assert!(!s.online.hide_hosting && !s.online.hide_joining);
    }

    #[test]
    fn whoever_is_muted_writes_nothing_on_lamps_either() {
        let mut s = Settings::default();
        assert!(!s.hides_words("7", "Bea"));
        s.music.set_muted("Bea", true);
        assert!(s.hides_words("7", "Bea") && !s.hides_words("8", "Cy"));
        s.online.hide_keeper("8", true);
        assert!(s.hides_words("8", "Cy"));
        s.music.set_muted("Bea", false);
        assert!(!s.hides_words("7", "Bea"));
        s.online.hide_lamp_words = true;
        assert!(s.hides_words("7", "Bea"));
    }

    #[test]
    fn whoever_hid_their_address_goes_on_hiding_it() {
        let hides = |online: &str| {
            let s = Settings::from_json(&format!(r#"{{"online": {online}}}"#));
            (s.online.hide_hosting, s.online.hide_joining)
        };
        // One setting for both, as it was.
        let old = r#"{"hide_address": true, "address_explained": true, "seats": 3}"#;
        assert_eq!(hides(old), (true, true));
        assert_eq!(hides(r#"{"hide_address": false}"#), (false, false));
        assert_eq!(hides("{}"), (false, false));
        // Also if something else there makes no sense.
        let broken = r#"{"hide_address": true, "seats": "many"}"#;
        assert_eq!(hides(broken), (true, true));
        let broken = r#"{"hide_joining": true, "seats": "many"}"#;
        assert_eq!(hides(broken), (false, true));
        // What is chosen since then counts, each by itself, and the old one is gone from the file.
        let file = format!(r#"{{"online": {old}}}"#);
        let mut s = Settings::from_json(&file);
        s.online.hide_hosting = false;
        let file = s.merge_into_json(&file);
        assert!(!file.contains("hide_address") && !file.contains("address_explained"));
        let s = Settings::from_json(&file);
        assert!(!s.online.hide_hosting && s.online.hide_joining);
        assert_eq!(s.online.seats, 3);
    }
}
