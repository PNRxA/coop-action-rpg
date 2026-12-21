//! User settings (`user://settings.json`): video, gameplay feel, controls and the last used
//! play-menu values. Engine-free; `nodes::prefs` loads, applies and saves them.
//!
//! The file is shared with the audio director, which owns the `audio` key
//! ([`super::audio::VolumeSettings`]); [`Settings::merge_into_json`] writes only this module's
//! keys (`video`, `gameplay`, `controls`, `play`) and keeps everything else. Loading is
//! tolerant: a missing or broken file, section or field takes its default and out-of-range
//! values are clamped.

use serde::{Deserialize, Serialize};

use super::bindings::Bindings;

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

pub const MAX_SCALE: u8 = 6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub mode: WindowMode,
    /// Windowed size as a multiple of the 640x360 base viewport (1..=MAX_SCALE).
    pub scale: u8,
    /// Only integer scale factors (crisp pixels, may letterbox).
    pub pixel_perfect: bool,
    /// Lights and atmosphere quality.
    pub lighting: LightingQuality,
}

impl Default for Video {
    fn default() -> Self {
        Self {
            mode: WindowMode::Windowed,
            scale: 2,
            pixel_perfect: true,
            lighting: LightingQuality::High,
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    pub video: Video,
    pub gameplay: Gameplay,
    pub controls: Bindings,
    pub play: PlayPrefs,
}

fn section<T: for<'de> Deserialize<'de> + Default>(root: &serde_json::Value, key: &str) -> T {
    root.get(key)
        .and_then(|v| serde_json::from_value::<T>(v.clone()).ok())
        .unwrap_or_default()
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
            gameplay: section(&root, "gameplay"),
            controls: root
                .get("controls")
                .map(Bindings::from_json)
                .unwrap_or_default(),
            play: section(&root, "play"),
        };
        s.sanitize();
        s
    }

    pub fn sanitize(&mut self) {
        self.video.scale = self.video.scale.clamp(1, MAX_SCALE);
        self.gameplay.screen_shake = clamp_mul(self.gameplay.screen_shake, 1.5);
        self.gameplay.hit_stop = clamp_mul(self.gameplay.hit_stop, 1.0);
        self.gameplay.flashes = clamp_mul(self.gameplay.flashes, 1.0);
        self.play.address = self.play.address.trim().chars().take(200).collect();
        self.play.world = self.play.world.trim().chars().take(64).collect();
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
            put("gameplay", serde_json::to_value(&self.gameplay));
            put("controls", Ok(self.controls.to_json()));
            put("play", serde_json::to_value(&self.play));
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
}
