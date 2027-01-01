//! Accessibility options as data, engine-free: what each one is called, the one line that explains
//! it, its values, and the presets that turn on a sensible group. The Access page
//! (`nodes/game/access_page.rs`) and the first-launch step are drawn from [`OPTIONS`], so an option
//! added here is on both, is read aloud, and is checked by the tests below.
//!
//! The values live in [`super::prefs::Settings`] (`docs/SETTINGS.md`); `nodes::prefs` has one
//! accessor for each, with the calm switch already applied.

use serde::{Deserialize, Serialize};

use super::prefs::{Atmosphere, HoldMode, Settings, UI_SCALES, WeatherLevel};

/// A colour for outlines and the marker. Off by default everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outline {
    #[default]
    Off,
    White,
    Yellow,
    Cyan,
    Magenta,
    Orange,
    Green,
}

impl Outline {
    pub const ALL: [Outline; 7] = [
        Outline::Off,
        Outline::White,
        Outline::Yellow,
        Outline::Cyan,
        Outline::Magenta,
        Outline::Orange,
        Outline::Green,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Outline::Off => "Off",
            Outline::White => "White",
            Outline::Yellow => "Yellow",
            Outline::Cyan => "Cyan",
            Outline::Magenta => "Magenta",
            Outline::Orange => "Orange",
            Outline::Green => "Green",
        }
    }
    /// `0xRRGGBB`, or nothing when off.
    pub fn rgb(self) -> Option<u32> {
        Some(match self {
            Outline::Off => return None,
            Outline::White => 0xffffff,
            Outline::Yellow => 0xffe000,
            Outline::Cyan => 0x00e5ff,
            Outline::Magenta => 0xff4dff,
            Outline::Orange => 0xff9500,
            Outline::Green => 0x5cff5c,
        })
    }
}

/// Least darkening of the scenery with high contrast.
pub const CONTRAST_DIM: f32 = 0.5;

/// The outlines in effect (you, foes, hazards): with high contrast none is off, because the people,
/// foes and spikes of a dark cave are as dark as the rock behind them. A chosen colour stays.
pub fn outlines(a: &super::prefs::Access) -> [Outline; 3] {
    let or = |o: Outline, with_contrast: Outline| match o {
        Outline::Off if a.high_contrast => with_contrast,
        o => o,
    };
    [
        or(a.outline_me, Outline::White),
        or(a.outline_foes, Outline::Orange),
        or(a.outline_hazards, Outline::Magenta),
    ]
}

/// Darkening of the scenery in effect, 0..1.
pub fn dimming(a: &super::prefs::Access) -> f32 {
    let asked = f32::from(a.dim_background) / 100.0;
    if a.high_contrast {
        asked.max(CONTRAST_DIM)
    } else {
        asked
    }
}

/// How much the game helps to aim ranged weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AimAssist {
    Off,
    /// What everybody has.
    #[default]
    Normal,
    Strong,
}

impl AimAssist {
    pub const ALL: [AimAssist; 3] = [AimAssist::Off, AimAssist::Normal, AimAssist::Strong];
    pub fn label(self) -> &'static str {
        match self {
            AimAssist::Off => "Off",
            AimAssist::Normal => "Normal",
            AimAssist::Strong => "Strong",
        }
    }
}

/// Damage taken, percent of the normal amount.
pub const DAMAGE: [u16; 5] = [100, 75, 50, 25, 10];
/// Length of the timing windows, percent.
pub const TIMING: [u16; 4] = [100, 150, 200, 300];
/// Length of foes' wind-ups, percent (only while nobody else is in the zone).
pub const WINDUPS: [u16; 3] = [100, 125, 150];
/// Damage of hazards and falls, percent.
pub const HAZARDS: [u16; 3] = [100, 50, 0];
/// How long messages stay, percent.
pub const NOTICES: [u16; 4] = [100, 150, 200, 300];
/// Background dimming, percent.
pub const DIMMING: [u16; 4] = [0, 25, 50, 75];
/// Speed of the spoken menus, percent.
pub const SPEECH_RATE: [u16; 6] = [50, 75, 100, 150, 200, 300];

/// The value of `all` closest to `v`: files edited by hand, values that no longer exist.
pub fn nearest(all: &[u16], v: u16) -> u16 {
    all.iter()
        .copied()
        .min_by_key(|a| a.abs_diff(v))
        .unwrap_or(v)
}

/// The sections of the Access page, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Group {
    #[default]
    Presets,
    Seeing,
    Hearing,
    Reading,
    Hands,
    Assist,
    Motion,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Group::Presets,
        Group::Seeing,
        Group::Hearing,
        Group::Reading,
        Group::Hands,
        Group::Assist,
        Group::Motion,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Group::Presets => "Quick start",
            Group::Seeing => "Seeing",
            Group::Hearing => "Hearing",
            Group::Reading => "Reading",
            Group::Hands => "Hands",
            Group::Assist => "Assist",
            Group::Motion => "Motion, light",
        }
    }
}

/// One option: a row of the Access page.
pub struct Opt {
    /// Widget key and the name in logs.
    pub id: &'static str,
    pub group: Group,
    pub label: &'static str,
    /// One line, at most [`HELP_MAX`] characters.
    pub help: &'static str,
    pub value: fn(&Settings) -> String,
    /// The next (`1`) or previous (`-1`) value.
    pub step: fn(&mut Settings, i32),
}

/// Longest explanation (two rows under the options, in the large font too).
pub const HELP_MAX: usize = 150;

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

fn cycle<T: Copy + PartialEq>(all: &[T], cur: &mut T, d: i32) {
    let i = all.iter().position(|a| a == cur).unwrap_or(0) as i32;
    *cur = all[(i + d).rem_euclid(all.len() as i32) as usize];
}

macro_rules! flag {
    ($id:literal, $group:ident, $label:literal, $help:literal, $($f:ident).+) => {
        Opt {
            id: $id,
            group: Group::$group,
            label: $label,
            help: $help,
            value: |s| on_off(s.$($f).+),
            step: |s, _| s.$($f).+ = !s.$($f).+,
        }
    };
}

macro_rules! percent {
    ($id:literal, $group:ident, $label:literal, $help:literal, $f:ident, $all:ident) => {
        Opt {
            id: $id,
            group: Group::$group,
            label: $label,
            help: $help,
            value: |s| format!("{}%", s.access.$f),
            step: |s, d| cycle(&$all, &mut s.access.$f, d),
        }
    };
}

macro_rules! hold {
    ($id:literal, $label:literal, $help:literal, $f:ident) => {
        Opt {
            id: $id,
            group: Group::Hands,
            label: $label,
            help: $help,
            value: |s| s.access.$f.label().to_owned(),
            step: |s, _| s.access.$f = s.access.$f.toggle(),
        }
    };
}

/// A strength in quarters of the usual amount, up to `$most` of them (as the Gameplay page has it).
macro_rules! quarters {
    ($id:literal, $label:literal, $help:literal, $f:ident, $most:literal) => {
        Opt {
            id: $id,
            group: Group::Motion,
            label: $label,
            help: $help,
            value: |s| format!("{:.0}%", s.gameplay.$f * 100.0),
            step: |s, d| {
                let mut n = (s.gameplay.$f * 4.0).round() as i32;
                n = (n + d).rem_euclid($most + 1);
                s.gameplay.$f = n as f32 / 4.0;
            },
        }
    };
}

macro_rules! outline {
    ($id:literal, $label:literal, $help:literal, $f:ident) => {
        Opt {
            id: $id,
            group: Group::Seeing,
            label: $label,
            help: $help,
            value: |s| s.access.$f.label().to_owned(),
            step: |s, d| cycle(&Outline::ALL, &mut s.access.$f, d),
        }
    };
}

/// 0 normal, 1 large, 2 largest.
pub fn text_size(s: &Settings) -> u8 {
    match (s.video.large_text, s.access.largest_text) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    }
}

pub fn set_text_size(s: &mut Settings, n: u8) {
    s.video.large_text = n > 0;
    s.access.largest_text = n > 1;
}

/// Every option of the Access page. Order = order on the page.
pub const OPTIONS: &[Opt] = &[
    // -- seeing
    flag!(
        "contrast",
        Seeing,
        "High contrast",
        "Solid dark panels, white text, a thicker frame around what is selected; in play a darker background and outlines.",
        access.high_contrast
    ),
    Opt {
        id: "large_text",
        group: Group::Seeing,
        label: "Text size",
        help: "Bigger letters in talk, quests, messages, tips and descriptions.",
        value: |s| ["Normal", "Large", "Largest"][usize::from(text_size(s))].to_owned(),
        step: |s, d| {
            let n = (i32::from(text_size(s)) + d).rem_euclid(3) as u8;
            set_text_size(s, n);
        },
    },
    Opt {
        id: "ui_scale",
        group: Group::Seeing,
        label: "UI scale",
        help: "Makes the bars, prompts, messages and small windows bigger. Needs a window of 1280x720 or more.",
        value: |s| format!("{}%", s.video.ui_scale),
        step: |s, d| cycle(&UI_SCALES, &mut s.video.ui_scale, d),
    },
    Opt {
        id: "colorblind",
        group: Group::Seeing,
        label: "Status colours",
        help: "Colours for good and bad and for foes about to strike. Blue and orange suit any colour vision.",
        value: |s| {
            if s.gameplay.colorblind {
                "Blue / orange"
            } else {
                "Green / red"
            }
            .to_owned()
        },
        step: |s, _| s.gameplay.colorblind = !s.gameplay.colorblind,
    },
    outline!(
        "outline_me",
        "Outline: you",
        "A coloured line around your character.",
        outline_me
    ),
    outline!(
        "outline_foes",
        "Outline: foes",
        "A coloured line around foes and what they throw.",
        outline_foes
    ),
    outline!(
        "outline_hazards",
        "Outline: hazards",
        "A coloured line around thorns, spikes, steam vents and whatever else hurts to touch.",
        outline_hazards
    ),
    percent!(
        "dim",
        Seeing,
        "Dim the background",
        "Darkens the scenery behind the ground you stand on, so that people and foes stand out.",
        dim_background,
        DIMMING
    ),
    Opt {
        id: "atmosphere",
        group: Group::Seeing,
        label: "Atmosphere",
        help: Atmosphere::HELP,
        value: |s| s.graphics.atmosphere.label().to_owned(),
        step: |s, d| {
            let mut a = s.graphics.atmosphere;
            cycle(&Atmosphere::ALL, &mut a, d);
            s.set_atmosphere(a);
        },
    },
    Opt {
        id: "weather",
        group: Group::Seeing,
        label: "Weather",
        help: WeatherLevel::HELP,
        value: |s| s.graphics.weather.label().to_owned(),
        step: |s, d| {
            let mut w = s.graphics.weather;
            cycle(&WeatherLevel::ALL, &mut w, d);
            s.set_weather(w);
        },
    },
    flag!(
        "marker",
        Seeing,
        "Show where I am",
        "An arrow over your character at all times.",
        access.marker
    ),
    // -- hearing
    Opt {
        id: "captions",
        group: Group::Hearing,
        label: "Sound captions",
        help: "Words for sounds, with where they come from. All: also what ordinary foes do.",
        value: |s| {
            match (s.access.captions, s.access.captions_all) {
                (false, _) => "Off",
                (true, false) => "Important",
                (true, true) => "All",
            }
            .to_owned()
        },
        step: |s, d| {
            let cur = match (s.access.captions, s.access.captions_all) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            };
            let n = (cur + d).rem_euclid(3);
            s.access.captions = n > 0;
            s.access.captions_all = n > 1;
        },
    },
    flag!(
        "sound_cues",
        Hearing,
        "Sounds as signs",
        "A sign at the edge of the screen points to dangers you could only hear.",
        access.sound_cues
    ),
    flag!(
        "mono",
        Hearing,
        "Mono sound",
        "The same sound in both ears.",
        access.mono
    ),
    // -- reading
    flag!(
        "plain_font",
        Reading,
        "Plain typeface",
        "Smooth, plain letters in place of the pixel ones. Needs a window of 1280x720 or more.",
        access.plain_font
    ),
    percent!(
        "notice_time",
        Reading,
        "Messages stay",
        "How long messages, tips, captions and what people say in passing stay on screen.",
        notice_time,
        NOTICES
    ),
    flag!(
        "speech",
        Reading,
        "Read aloud",
        "Speaks menus, talk, tips and messages with your system's voice.",
        access.speech
    ),
    percent!(
        "speech_rate",
        Reading,
        "Reading speed",
        "How fast the voice speaks.",
        speech_rate,
        SPEECH_RATE
    ),
    // -- hands
    flag!(
        "hold_attack",
        Hands,
        "Hold to keep attacking",
        "Holding Attack repeats it. The charged attack is then on its own button (Controls).",
        access.hold_attack
    ),
    flag!(
        "auto_run",
        Hands,
        "Keep running",
        "Tap a direction to run on by yourself; tap it again, the other one or Down to stop.",
        access.auto_run
    ),
    Opt {
        id: "jump",
        group: Group::Hands,
        label: "Jump",
        help: "Every jump goes as high as a held one.",
        value: |s| match s.access.jump {
            HoldMode::Hold => "Hold for higher".to_owned(),
            HoldMode::Toggle => "Always full".to_owned(),
        },
        step: |s, _| s.access.jump = s.access.jump.toggle(),
    },
    hold!(
        "aim",
        "Aim (ranged)",
        "Tap Aim to plant your feet and aim, tap it again to stop.",
        aim
    ),
    hold!(
        "ability_mod",
        "Ability modifier",
        "Gamepad: tap the modifier, then the ability's button. On an instrument, a tap of Sharp or an octave stays on until the next.",
        ability_mod
    ),
    hold!(
        "wheel",
        "Ping wheel",
        "Tap Ping to open its wheel and pick with a direction and a button.",
        wheel
    ),
    Opt {
        id: "revive_toggle",
        group: Group::Hands,
        label: "Revive",
        help: "Tap once to start helping a fallen friend up; moving stops it.",
        value: |s| {
            if s.gameplay.revive_toggle {
                HoldMode::Toggle
            } else {
                HoldMode::Hold
            }
            .label()
            .to_owned()
        },
        step: |s, _| s.gameplay.revive_toggle = !s.gameplay.revive_toggle,
    },
    hold!(
        "reel",
        "Fishing reel",
        "Tap Attack to start reeling, tap again to stop.",
        reel
    ),
    // -- assist
    percent!(
        "damage",
        Assist,
        "Damage taken",
        "How hard blows hit you. Only you; rewards stay the same.",
        damage_taken,
        DAMAGE
    ),
    percent!(
        "hazards",
        Assist,
        "Hazards",
        "What thorns, spikes, steam and the gloom of a trial cost you. At 0% they only push you back.",
        hazards,
        HAZARDS
    ),
    percent!(
        "timing",
        Assist,
        "Time to react",
        "Longer moments to dodge and deflect, for early and late jumps and slashes, and slower checks in your trades.",
        timing,
        TIMING
    ),
    percent!(
        "windups",
        Assist,
        "Foes' wind-ups",
        "Foes and bosses take longer to strike, while nobody else is in the zone.",
        windups,
        WINDUPS
    ),
    Opt {
        id: "aim_assist",
        group: Group::Assist,
        label: "Aim help",
        help: "How far shots are drawn to the foe you aim at. Strong also turns a slash to a foe right behind you.",
        value: |s| s.access.aim_assist.label().to_owned(),
        step: |s, d| cycle(&AimAssist::ALL, &mut s.access.aim_assist, d),
    },
    // -- motion and light
    flag!(
        "calm",
        Motion,
        "Calm picture",
        "One switch: no shaking, flashing, pulsing, flicker, drifting backdrop or warps.",
        access.calm
    ),
    flag!(
        "flash_limit",
        Motion,
        "Limit flashing",
        "At most two flashes in any second, however busy the fight.",
        access.flash_limit
    ),
    quarters!(
        "shake",
        "Screen shake",
        "How much blows shake the picture.",
        screen_shake,
        6
    ),
    quarters!(
        "flashes",
        "Flashes",
        "How bright hits and bursts flash.",
        flashes,
        4
    ),
    quarters!(
        "hitstop",
        "Hit-stop",
        "The short freeze when a blow lands.",
        hit_stop,
        4
    ),
];

/// The options a section shows. Reading has the text size too, where one looks for it.
pub fn rows(group: Group) -> impl Iterator<Item = &'static Opt> {
    let also = (group == Group::Reading)
        .then(|| option("large_text"))
        .flatten();
    also.into_iter()
        .chain(OPTIONS.iter().filter(move |o| o.group == group))
}

/// Puts one option back to its default. (That of atmosphere and weather is what the graphics presets have
/// with the lighting in use: a slow machine on Medium does not get the full one.)
pub fn reset(o: &Opt, s: &mut Settings) {
    if o.id == "atmosphere" {
        s.set_atmosphere(Atmosphere::with_lighting(s.video.lighting));
        return;
    }
    if o.id == "weather" {
        s.set_weather(WeatherLevel::with_lighting(s.video.lighting));
        return;
    }
    let want = (o.value)(&Settings::default());
    for _ in 0..16 {
        if (o.value)(s) == want {
            break;
        }
        (o.step)(s, 1);
    }
}

/// Every option as `id=value`, for the log.
pub fn in_effect(s: &Settings) -> String {
    let all: Vec<String> = OPTIONS
        .iter()
        .map(|o| format!("{}={}", o.id, (o.value)(s).replace(' ', "_")))
        .collect();
    all.join(" ")
}

/// The option called `id`.
pub fn option(id: &str) -> Option<&'static Opt> {
    OPTIONS.iter().find(|o| o.id == id)
}

/// A group of options turned on together. Turning it on never weakens a stronger choice; turning
/// it off puts what it set back to the defaults and leaves everything else alone.
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub on: fn(&mut Settings),
}

fn text_at_least(s: &mut Settings, n: u8) {
    set_text_size(s, text_size(s).max(n));
}

fn at_least(cur: &mut u16, v: u16) {
    *cur = (*cur).max(v);
}

fn at_most(cur: &mut u16, v: u16) {
    *cur = (*cur).min(v);
}

fn some_outline(cur: &mut Outline, o: Outline) {
    if *cur == Outline::Off {
        *cur = o;
    }
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "see",
        label: "Easier to see",
        help: "High contrast, large text, blue and orange, outlines, a darker background without mist or weather, a marker.",
        on: |s| {
            s.access.high_contrast = true;
            text_at_least(s, 1);
            s.gameplay.colorblind = true;
            some_outline(&mut s.access.outline_me, Outline::White);
            some_outline(&mut s.access.outline_foes, Outline::Orange);
            some_outline(&mut s.access.outline_hazards, Outline::Magenta);
            at_least(&mut s.access.dim_background, 50);
            s.access.marker = true;
            // Off, not Reduced: the shade between the lamps hides people and foes too.
            if s.graphics.atmosphere != Atmosphere::Off {
                s.set_atmosphere(Atmosphere::Off);
            }
            if s.graphics.weather != WeatherLevel::Off {
                s.set_weather(WeatherLevel::Off);
            }
        },
    },
    Preset {
        id: "hear",
        label: "Playing without sound",
        help: "Captions for everything that matters, and signs at the edge for dangers out of sight.",
        on: |s| {
            s.access.captions = true;
            s.access.captions_all = true;
            s.access.sound_cues = true;
        },
    },
    Preset {
        id: "read",
        label: "Easier to read",
        help: "Large, plain letters, and messages that stay twice as long.",
        on: |s| {
            text_at_least(s, 1);
            s.access.plain_font = true;
            at_least(&mut s.access.notice_time, 200);
        },
    },
    Preset {
        id: "speak",
        label: "Read to me",
        help: "Menus, talk, tips and messages are spoken; messages stay twice as long.",
        on: |s| {
            s.access.speech = true;
            at_least(&mut s.access.notice_time, 200);
        },
    },
    Preset {
        id: "hands",
        label: "Easier on the hands",
        help: "Taps instead of holds, one press to keep attacking and running, full jumps.",
        on: |s| {
            s.access.hold_attack = true;
            s.access.auto_run = true;
            s.access.jump = HoldMode::Toggle;
            s.access.aim = HoldMode::Toggle;
            s.access.ability_mod = HoldMode::Toggle;
            s.access.wheel = HoldMode::Toggle;
            s.access.reel = HoldMode::Toggle;
            s.gameplay.revive_toggle = true;
        },
    },
    Preset {
        id: "time",
        label: "More time to react",
        help: "Half damage, twice the time to dodge and deflect, slower foes when alone, aim help.",
        on: |s| {
            at_most(&mut s.access.damage_taken, 50);
            at_most(&mut s.access.hazards, 50);
            at_least(&mut s.access.timing, 200);
            at_least(&mut s.access.windups, 150);
            s.access.aim_assist = AimAssist::Strong;
        },
    },
    Preset {
        id: "calm",
        label: "Calm picture",
        help: "No shaking, flashing, pulsing, flicker, drifting backdrop or warps.",
        on: |s| {
            s.access.calm = true;
            s.access.flash_limit = true;
        },
    },
];

/// The options a preset sets, by id.
pub fn preset_options(p: &Preset) -> impl Iterator<Item = &'static Opt> {
    let base = Settings::default();
    let mut with = base.clone();
    (p.on)(&mut with);
    OPTIONS
        .iter()
        .filter(move |o| (o.value)(&with) != (o.value)(&base))
}

/// Whether every option of the preset is at least as strong as the preset sets it.
pub fn preset_on(p: &Preset, s: &Settings) -> bool {
    let mut with = s.clone();
    (p.on)(&mut with);
    with == *s
}

pub fn set_preset(p: &Preset, s: &mut Settings, on: bool) {
    if on {
        (p.on)(s);
        return;
    }
    // Back to the defaults. What another preset that is on also wants stays, and so does what is
    // not as this one sets it: the player chose that.
    let mut set = Settings::default();
    (p.on)(&mut set);
    let kept: Vec<&'static str> = PRESETS
        .iter()
        .filter(|q| q.id != p.id && preset_on(q, s))
        .flat_map(|q| preset_options(q).map(|o| o.id))
        .collect();
    for o in preset_options(p).filter(|o| !kept.contains(&o.id)) {
        if (o.value)(s) == (o.value)(&set) {
            reset(o, s);
        }
    }
}

/// Every option any preset sets, back to its default, whoever set it.
pub fn reset_presets(s: &mut Settings) {
    PRESETS
        .iter()
        .flat_map(preset_options)
        .for_each(|o| reset(o, s));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_reaches_the_world_and_a_chosen_colour_stays() {
        let mut s = Settings::default();
        assert_eq!(outlines(&s.access), [Outline::Off; 3]);
        assert_eq!(dimming(&s.access), 0.0);
        s.access.high_contrast = true;
        s.access.outline_foes = Outline::Cyan;
        let [me, foes, hazards] = outlines(&s.access);
        assert!(me != Outline::Off && hazards != Outline::Off && me != hazards);
        assert_eq!(foes, Outline::Cyan);
        assert_eq!(dimming(&s.access), CONTRAST_DIM);
        s.access.dim_background = 75;
        assert_eq!(dimming(&s.access), 0.75);
    }

    #[test]
    fn every_option_says_what_it_does_and_steps_through_its_values() {
        let mut seen = std::collections::HashSet::new();
        for o in OPTIONS {
            assert!(seen.insert(o.id), "{} twice", o.id);
            assert!(!o.help.is_empty() && o.help.len() <= HELP_MAX, "{}", o.id);
            assert!(o.help.ends_with('.'), "{}: a sentence", o.id);
            assert!(o.label.len() <= 26, "{}: {}", o.id, o.label);
            let start = Settings::default();
            let first = (o.value)(&start);
            // Forwards through every value and back to the first; backwards too.
            for d in [1, -1] {
                let mut s = start.clone();
                let mut values = vec![first.clone()];
                loop {
                    (o.step)(&mut s, d);
                    let v = (o.value)(&s);
                    if v == first {
                        break;
                    }
                    assert!(!values.contains(&v), "{}: {v} twice", o.id);
                    values.push(v);
                }
                assert!(values.len() >= 2, "{}", o.id);
            }
        }
    }

    #[test]
    fn a_page_resets_and_the_log_names_every_option() {
        let mut s = Settings::default();
        for o in OPTIONS {
            (o.step)(&mut s, 1);
        }
        let line = in_effect(&s);
        for o in OPTIONS {
            assert!(line.contains(&format!("{}=", o.id)), "{}", o.id);
        }
        for g in Group::ALL {
            assert_eq!(rows(g).count() == 0, g == Group::Presets, "{g:?}");
            rows(g).for_each(|o| reset(o, &mut s));
        }
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn options_survive_the_file() {
        for o in OPTIONS {
            let mut s = Settings::default();
            (o.step)(&mut s, 1);
            let back = Settings::from_json(&s.merge_into_json("{}"));
            assert_eq!(back, s, "{}", o.id);
        }
    }

    #[test]
    fn presets_turn_on_and_off_and_leave_the_rest_alone() {
        for p in PRESETS {
            assert!(
                p.help.len() <= HELP_MAX && p.help.ends_with('.'),
                "{}",
                p.id
            );
            assert!(preset_options(p).count() >= 2, "{}", p.id);
            let mut s = Settings::default();
            assert!(!preset_on(p, &s), "{} is on by default", p.id);
            s.gameplay.hints = false;
            s.input.vibration = 0.2;
            let before = s.clone();
            set_preset(p, &mut s, true);
            assert!(preset_on(p, &s), "{}", p.id);
            set_preset(p, &mut s, false);
            assert_eq!(s, before, "{}", p.id);
        }
        // Two presets that share an option: turning one off keeps the other whole.
        let of = |id: &str| PRESETS.iter().find(|p| p.id == id).unwrap();
        let mut s = Settings::default();
        set_preset(of("see"), &mut s, true);
        set_preset(of("read"), &mut s, true);
        set_preset(of("see"), &mut s, false);
        assert!(preset_on(of("read"), &s));
        assert!(!s.access.high_contrast);
    }

    #[test]
    fn a_preset_never_weakens_a_choice_and_gives_it_back() {
        let mut chosen = Settings::default();
        set_text_size(&mut chosen, 2);
        let a = &mut chosen.access;
        (a.notice_time, a.dim_background, a.timing) = (300, 75, 300);
        (a.damage_taken, a.hazards) = (10, 0);
        a.outline_foes = Outline::Cyan;
        for p in PRESETS {
            let mut s = chosen.clone();
            assert!(!preset_on(p, &s), "{}", p.id);
            set_preset(p, &mut s, true);
            assert!(preset_on(p, &s), "{}", p.id);
            for id in [
                "large_text",
                "notice_time",
                "dim",
                "timing",
                "damage",
                "hazards",
            ] {
                let o = option(id).unwrap();
                assert_eq!((o.value)(&s), (o.value)(&chosen), "{}: {id}", p.id);
            }
            assert_eq!(s.access.outline_foes, Outline::Cyan);
            set_preset(p, &mut s, false);
            assert_eq!(s, chosen, "{}", p.id);
        }
    }

    #[test]
    fn the_atmosphere_goes_back_to_that_of_the_graphics_preset() {
        use crate::logic::prefs::{Graphics, GraphicsPreset};
        let see = &PRESETS[0];
        for g in GraphicsPreset::PICK {
            let mut s = Settings {
                graphics: Graphics::preset(g),
                ..Settings::default()
            };
            s.video.lighting = Graphics::preset_lighting(g);
            let before = s.clone();
            set_preset(see, &mut s, true);
            assert_eq!(s.graphics.atmosphere, Atmosphere::Off);
            assert_eq!(s.graphics.weather, WeatherLevel::Off);
            set_preset(see, &mut s, false);
            assert_eq!(s, before, "{g:?}");
        }
    }

    #[test]
    fn the_reset_of_quick_start_reaches_presets_that_were_changed() {
        let mut s = Settings::default();
        PRESETS.iter().for_each(|p| set_preset(p, &mut s, true));
        s.access.marker = false;
        s.access.speech = false;
        set_text_size(&mut s, 2);
        reset_presets(&mut s);
        assert_eq!(s, Settings::default());
    }
}
