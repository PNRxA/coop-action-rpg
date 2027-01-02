//! User settings at runtime: loads/saves [`Settings`] (`user://settings.json`, shared with the
//! audio director), applies them (input map, window, feel) and tracks the last used input
//! device for button prompts. Also hosts the rebinding capture.
//!
//! Everything is a thread-local behind free functions (main thread only), like `nodes::audio`,
//! so any node can read a setting without a reference to `Game`. The [`InputWatcher`] node
//! (added once by `Game`) sees every input event first.

use std::cell::{Cell, RefCell};

use godot::classes::display_server::WindowMode as GdWindowMode;
use godot::classes::{
    DisplayServer, INode, InputEvent, InputEventJoypadButton, InputEventJoypadMotion,
    InputEventKey, InputEventMouseButton, InputEventMouseMotion, InputMap, ProjectSettings,
};
use godot::global::{JoyAxis, JoyButton, Key, MouseButton};
use godot::prelude::*;

use crate::logic::access::{AimAssist, Outline};
use crate::logic::bindings::{ACTIONS, Bind, Device, Prompt};
use crate::logic::prefs::{Atmosphere, HoldMode, PromptStyle, Settings, WeatherLevel, WindowMode};

pub const SETTINGS_PATH: &str = "user://settings.json";

thread_local! {
    static PATH: RefCell<String> = RefCell::new(SETTINGS_PATH.to_owned());
    /// Mouse wheel steps seen since the last [`take_wheel`] (down positive).
    static WHEEL: Cell<i32> = const { Cell::new(0) };
}

/// Mouse wheel steps since the last call (down / right positive, up / left negative).
/// The wheel comes as momentary button events, so it is counted as they pass, not polled.
pub fn take_wheel() -> i32 {
    WHEEL.with(|w| w.replace(0))
}

/// `user://settings.json`, or `user://settings_<profile>.json` with `--profile=<name>` (so
/// test runs never touch the player's own settings).
fn settings_path() -> String {
    PATH.with(|p| p.borrow().clone())
}

fn pick_path() {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    let profile = args
        .as_slice()
        .iter()
        .find_map(|a| a.to_string().strip_prefix("--profile=").map(str::to_owned));
    if let Some(p) = profile {
        let p: String = p
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(32)
            .collect();
        if !p.is_empty() {
            PATH.with(|c| *c.borrow_mut() = format!("user://settings_{p}.json"));
        }
    }
}
/// Actions and the events that trigger them.
type TakenEvents = Vec<(StringName, Vec<Gd<InputEvent>>)>;

const BASE: Vector2i = Vector2i::new(640, 360);

thread_local! {
    static SETTINGS: RefCell<Option<Settings>> = const { RefCell::new(None) };
    static DEVICE: Cell<Device> = const { Cell::new(Device::Keyboard) };
    /// Bumped whenever prompts should be redrawn (device or bindings changed).
    static EPOCH: Cell<u32> = const { Cell::new(0) };
    /// Frames left in which a windowed setting is re-applied if the window manager restores a
    /// maximised state after fullscreen (it does so asynchronously).
    static WINDOW_SETTLE: Cell<u32> = const { Cell::new(0) };
    /// Rebinding: waiting for an input of this device; the captured bind lands in `CAPTURED`.
    static CAPTURE: Cell<Option<Device>> = const { Cell::new(None) };
    static CAPTURED: Cell<Option<CaptureResult>> = const { Cell::new(None) };
    /// The developer tools have the input: every action's events, taken out of the input map.
    /// Who has the input map blank: the tools (and instruments, the on-screen keys), photo mode.
    static BLANK_FOR: Cell<(bool, bool)> = const { Cell::new((false, false)) };
    static BLANKED: RefCell<Option<TakenEvents>> =
        const { RefCell::new(None) };
    /// Frame the last capture ended (its key press must not also act as "back").
    static CAPTURE_END: Cell<u64> = const { Cell::new(0) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureResult {
    Bound(Bind),
    /// Backspace / Delete: clear the slot.
    Cleared,
    Cancelled,
}

fn frame() -> u64 {
    godot::classes::Engine::singleton().get_process_frames()
}

fn read_settings_text() -> String {
    let path = ProjectSettings::singleton()
        .globalize_path(&settings_path())
        .to_string();
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Loads the settings file (once; later calls are no-ops) and applies it.
pub fn load() {
    if SETTINGS.with(|s| s.borrow().is_some()) {
        return;
    }
    pick_path();
    let mut s = Settings::from_json(&read_settings_text());
    // `--graphics=low|medium|high`: a preset for this run only (perf harness scenes).
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    if let Some(p) = args
        .as_slice()
        .iter()
        .find_map(|a| a.to_string().strip_prefix("--graphics=").map(str::to_owned))
    {
        use crate::logic::prefs::{Graphics, GraphicsPreset};
        let preset = match p.as_str() {
            "low" => Some(GraphicsPreset::Low),
            "medium" => Some(GraphicsPreset::Medium),
            "high" => Some(GraphicsPreset::High),
            _ => None,
        };
        if let Some(preset) = preset {
            s.graphics = Graphics::preset(preset);
            s.video.lighting = Graphics::preset_lighting(preset);
            godot_print!("[settings] graphics preset {preset:?} for this run (--graphics)");
        }
    }
    // `--atmosphere=off|reduced|full`: the same for the atmosphere alone, over the preset's.
    if let Some(a) = args.as_slice().iter().find_map(|a| {
        a.to_string()
            .strip_prefix("--atmosphere=")
            .and_then(Atmosphere::named)
    }) {
        s.set_atmosphere(a);
        godot_print!("[settings] atmosphere {a:?} for this run (--atmosphere)");
    }
    SETTINGS.with(|c| *c.borrow_mut() = Some(s));
    apply_bindings();
    apply_video();
}

/// A copy of the current settings.
pub fn get() -> Settings {
    SETTINGS.with(|s| s.borrow().clone().unwrap_or_default())
}

fn with<R>(f: impl FnOnce(&Settings) -> R) -> R {
    SETTINGS.with(|s| match s.borrow().as_ref() {
        Some(s) => f(s),
        None => f(&Settings::default()),
    })
}

/// Changes settings, saves them and re-applies what changed.
pub fn update(f: impl FnOnce(&mut Settings)) {
    if change(f) {
        save(&get());
    }
}

/// Changes and applies settings without saving them (a window change waiting for "Keep").
pub fn update_unsaved(f: impl FnOnce(&mut Settings)) {
    change(f);
}

/// Saves the current settings (after "Keep").
pub fn save_now() {
    save(&get());
}

/// Screens the display server knows (1 headless).
pub fn screen_count() -> i32 {
    DisplayServer::singleton().get_screen_count().max(1)
}

thread_local! {
    static CHANGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Goes up with every change of any setting.
pub fn changes() -> u32 {
    CHANGES.get()
}

fn change(f: impl FnOnce(&mut Settings)) -> bool {
    let before = get();
    let mut s = before.clone();
    f(&mut s);
    s.sanitize();
    if s == before {
        return false;
    }
    SETTINGS.with(|c| *c.borrow_mut() = Some(s.clone()));
    CHANGES.set(CHANGES.get().wrapping_add(1));
    if s.controls != before.controls {
        apply_bindings();
    }
    if s.video != before.video {
        apply_video();
    }
    if s.video.large_text != before.video.large_text
        || s.access.largest_text != before.access.largest_text
        || s.access.plain_font != before.access.plain_font
        || s.access.high_contrast != before.access.high_contrast
    {
        super::theme::refresh();
        bump();
    }
    if s.input.deadzone != before.input.deadzone {
        apply_bindings();
    }
    if s.gameplay.prompts != before.gameplay.prompts {
        bump();
    }
    true
}

fn save(s: &Settings) {
    let json = s.merge_into_json(&read_settings_text());
    let path = ProjectSettings::singleton()
        .globalize_path(&settings_path())
        .to_string();
    if let Err(e) = crate::logic::savefile::write_atomic(std::path::Path::new(&path), &json) {
        godot_warn!("[settings] failed to save {path}: {e}");
    }
}

pub fn shake_scale() -> f32 {
    with(|s| {
        if s.access.calm {
            0.0
        } else {
            s.gameplay.screen_shake
        }
    })
}

pub fn hitstop_scale() -> f32 {
    with(|s| {
        if s.access.calm {
            0.0
        } else {
            s.gameplay.hit_stop
        }
    })
}

/// Hit flash / light pop strength (0..1).
pub fn flash_scale() -> f32 {
    with(|s| {
        if s.access.calm {
            0.0
        } else {
            s.gameplay.flashes
        }
    })
}

/// Settings -> Access -> Calm picture: nothing shakes, flashes, pulses, flickers, drifts or warps
/// for effect only. Ask this before anything new that does.
pub fn calm() -> bool {
    with(|s| s.access.calm)
}

/// A pulse, blink or flicker drawn to catch the eye: `now` as it is, or the steady `rest` with the
/// calm picture or Flashes at 0 (what it says stays on screen, it just stops blinking).
pub fn steady(now: f32, rest: f32) -> f32 {
    if flash_scale() <= 0.0 { rest } else { now }
}

/// Whether what blinks faster than about twice a second holds still: with [`steady`]'s options, or
/// with Limit flashing.
pub fn no_fast_blinks() -> bool {
    flash_scale() <= 0.0 || flash_limit()
}

/// [`steady`] for a blink faster than about twice a second.
pub fn steady_fast(now: f32, rest: f32) -> f32 {
    if no_fast_blinks() { rest } else { now }
}

/// [`steady`] for a shiver or a bob, with the calm picture or Screen shake at 0.
pub fn still(now: f32, rest: f32) -> f32 {
    if shake_scale() <= 0.0 { rest } else { now }
}

/// At most two flashes a second.
pub fn flash_limit() -> bool {
    with(|s| s.access.flash_limit)
}

pub fn tracker_mode() -> crate::logic::prefs::TrackerMode {
    with(|s| s.gameplay.quest_tracker)
}

pub fn hints_on() -> bool {
    with(|s| s.gameplay.hints)
}

pub fn colorblind() -> bool {
    with(|s| s.gameplay.colorblind)
}

pub fn revive_toggle() -> bool {
    with(|s| s.gameplay.revive_toggle)
}

pub fn damage_numbers() -> bool {
    with(|s| s.gameplay.damage_numbers)
}

/// Lights and atmosphere quality (read every frame by `nodes::lighting`; no allocation).
pub fn lighting() -> crate::logic::prefs::LightingQuality {
    with(|s| s.video.lighting)
}

/// Graphics quality options (read every frame by lighting, effects and the backdrop; no
/// allocation).
pub fn particles() -> f32 {
    with(|s| s.graphics.particles)
}

pub fn parallax() -> crate::logic::prefs::ParallaxMode {
    with(|s| {
        if s.access.calm {
            crate::logic::prefs::ParallaxMode::Simple
        } else {
            s.graphics.parallax
        }
    })
}

pub fn ambient() -> bool {
    with(|s| s.graphics.ambient && !s.access.calm)
}

pub fn detail() -> bool {
    with(|s| s.graphics.detail)
}

/// The atmosphere in effect: Off without lighting, at most Reduced with the calm picture.
pub fn atmosphere() -> Atmosphere {
    with(Settings::atmosphere)
}

/// Whether what the atmosphere shows moves at all (plants, light, mist). Without ambient effects or
/// with the calm picture everything stands still.
pub fn atmosphere_moves() -> bool {
    atmosphere() != Atmosphere::Off && ambient()
}

/// The weather in effect: Off without atmosphere, at most Light with a reduced one.
pub fn weather() -> WeatherLevel {
    with(Settings::weather)
}

/// What the display layout depends on (read every frame by `nodes::display`; no allocation):
/// whole-pixel scaling, UI scale percent, nearest filter.
pub fn display_key() -> (bool, u16, bool) {
    with(|s| {
        (
            s.video.pixel_perfect,
            s.video.ui_scale,
            s.video.fit_filter == crate::logic::prefs::FitFilter::Nearest,
        )
    })
}

pub fn high_contrast() -> bool {
    with(|s| s.access.high_contrast)
}

pub fn large_text() -> bool {
    with(|s| s.video.large_text)
}

pub fn captions() -> bool {
    with(|s| s.access.captions)
}

pub fn access() -> crate::logic::prefs::Access {
    with(|s| s.access.clone())
}

// One accessor for each (read every frame, no allocation).

/// 0 normal, 1 large, 2 largest.
pub fn text_size() -> u8 {
    with(crate::logic::access::text_size)
}

pub fn outline_me() -> Outline {
    with(|s| crate::logic::access::outlines(&s.access)[0])
}

pub fn outline_foes() -> Outline {
    with(|s| crate::logic::access::outlines(&s.access)[1])
}

pub fn outline_hazards() -> Outline {
    with(|s| crate::logic::access::outlines(&s.access)[2])
}

/// Darkening of the scenery, 0..1.
pub fn dim_background() -> f32 {
    with(|s| crate::logic::access::dimming(&s.access))
}

pub fn marker() -> bool {
    with(|s| s.access.marker)
}

/// Captions for small cues too.
pub fn captions_all() -> bool {
    with(|s| s.access.captions && s.access.captions_all)
}

pub fn sound_cues() -> bool {
    with(|s| s.access.sound_cues)
}

pub fn mono() -> bool {
    with(|s| s.access.mono)
}

pub fn plain_font() -> bool {
    with(|s| s.access.plain_font)
}

/// Factor on the time messages stay (1..3).
pub fn notice_time() -> f32 {
    with(|s| f32::from(s.access.notice_time) / 100.0)
}

pub fn speech() -> bool {
    with(|s| s.access.speech)
}

pub fn hold_attack() -> bool {
    with(|s| s.access.hold_attack)
}

pub fn auto_run() -> bool {
    with(|s| s.access.auto_run)
}

pub fn full_jumps() -> bool {
    with(|s| s.access.jump == HoldMode::Toggle)
}

pub fn aim_toggle() -> bool {
    with(|s| s.access.aim == HoldMode::Toggle)
}

/// The options about holding and pressing, for `logic::hands`.
pub fn hands() -> crate::logic::hands::Opts {
    crate::logic::hands::Opts {
        hold_attack: hold_attack(),
        auto_run: auto_run(),
        full_jumps: full_jumps(),
        aim_toggle: aim_toggle(),
    }
}

/// The half of a gamepad that everything is on.
pub fn pad_half() -> Option<crate::logic::bindings::Layout> {
    with(|s| s.controls.pad_half())
}

/// The right stick walks (a layout for one half of a gamepad), so it doesn't aim.
pub fn right_stick_moves() -> bool {
    with(|s| s.controls.right_stick_moves())
}

pub fn ability_mod_toggle() -> bool {
    with(|s| s.access.ability_mod == HoldMode::Toggle)
}

pub fn wheel_toggle() -> bool {
    with(|s| s.access.wheel == HoldMode::Toggle)
}

/// Factor on the damage of blows to the player's own character (0.1..1).
pub fn damage_taken() -> f32 {
    with(|s| f32::from(s.access.damage_taken) / 100.0)
}

/// Factor on the damage of hazards and falls (0..1).
pub fn hazards() -> f32 {
    with(|s| f32::from(s.access.hazards) / 100.0)
}

/// Factor on the player's own timing windows (1..3).
pub fn timing() -> f32 {
    with(|s| f32::from(s.access.timing) / 100.0)
}

/// Factor on foes' wind-ups (1..1.5). Only while nobody else is in the zone.
pub fn windups() -> f32 {
    with(|s| f32::from(s.access.windups) / 100.0)
}

pub fn aim_assist() -> AimAssist {
    with(|s| s.access.aim_assist)
}

/// Rumble strength (0 = off).
pub fn vibration() -> f32 {
    with(|s| s.input.vibration)
}

/// Shakes every connected gamepad: `weak` / `strong` motors (0..1) for `secs`, scaled by the
/// Vibration setting.
pub fn rumble(weak: f32, strong: f32, secs: f32) {
    let k = vibration();
    if k <= 0.0 {
        return;
    }
    let mut input = godot::classes::Input::singleton();
    for pad in input.get_connected_joypads().iter_shared() {
        input
            .start_joy_vibration_ex(pad as i32, (weak * k).min(1.0), (strong * k).min(1.0))
            .duration(secs)
            .done();
    }
}

pub fn trade_requests() -> bool {
    with(|s| s.gameplay.trade_requests)
}

pub fn duel_requests() -> bool {
    with(|s| s.gameplay.duel_requests)
}

pub fn chat_bubbles() -> bool {
    with(|s| s.gameplay.chat_bubbles)
}

/// Whether other players' companions are shown.
pub fn others_companions() -> bool {
    with(|s| s.gameplay.others_companions)
}

// -- devices and prompts --------------------------------------------------------------------

/// Device whose glyphs prompts show (setting, or the last used device).
pub fn prompt_device() -> Device {
    match with(|s| s.gameplay.prompts) {
        PromptStyle::Auto => DEVICE.with(Cell::get),
        PromptStyle::Keyboard => Device::Keyboard,
        PromptStyle::Gamepad => Device::Gamepad,
    }
}

/// Changes whenever prompts need redrawing.
pub fn epoch() -> u32 {
    EPOCH.with(Cell::get)
}

/// Prompts and measured text are to be built anew (the font changed under them).
pub fn redraw_prompts() {
    bump();
}

fn bump() {
    EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
}

/// The binding of `action` on the prompt device.
pub fn prompt_bind(action: &str) -> Option<Bind> {
    let dev = prompt_device();
    with(|s| s.controls.prompt(action, dev))
}

/// How `action` is done on the prompt device.
pub fn prompt_how(action: &str) -> Prompt {
    let dev = prompt_device();
    with(|s| s.controls.how(action, dev))
}

/// The buttons of a gamepad that confirm and go back in menus.
pub fn menu_pad() -> (Bind, Bind) {
    with(|s| s.controls.menu_pad())
}

/// What turns the tabs of a menu, for the device used last.
pub fn tab_keys() -> String {
    match prompt_device() {
        Device::Keyboard => "PgUp/PgDn".to_owned(),
        Device::Gamepad => {
            let (prev, next) = with(|s| s.controls.menu_pad_tabs());
            format!("({})/({})", prev.label(), next.label())
        }
    }
}

/// Footer hint for menus and station screens, for the device used last: confirm, back,
/// switch tabs (shoulder buttons / Page Up-Down) when `tabs`, close.
pub fn menu_hint(tabs: bool) -> String {
    let t = if tabs {
        format!("  {} tabs", tab_keys())
    } else {
        String::new()
    };
    match prompt_device() {
        Device::Keyboard => {
            format!(
                "Enter select  Esc back{t}  {} close",
                bind_text("inventory")
            )
        }
        Device::Gamepad => {
            let (ok, back) = menu_pad();
            format!(
                "({}) select  ({}) back{t}  {} close",
                ok.label(),
                back.label(),
                bind_text("inventory")
            )
        }
    }
}

/// How to go a page at a time through a long list, to follow [`menu_hint`].
pub fn page_hint() -> String {
    match prompt_device() {
        Device::Keyboard => "  Ctrl+Up/Down page".to_owned(),
        Device::Gamepad => format!("  {}+Up/Down page", bind_text("ability_mod")),
    }
}

/// Every binding of `action` for the prompt device, plain: `Tab/I`, `(Select)`.
fn bind_text(action: &str) -> String {
    let dev = prompt_device();
    let all: Vec<String> = with(|s| {
        s.controls.get(action).map_or(Vec::new(), |b| {
            b.slots(dev)
                .iter()
                .flatten()
                .map(|b| match dev {
                    Device::Keyboard => b.label(),
                    Device::Gamepad => format!("({})", b.label()),
                })
                .collect()
        })
    });
    if all.is_empty() {
        "-".to_owned()
    } else {
        all.join("/")
    }
}

/// How `action` is done, as text: `[E]`, `[B]`, `[LT+X]`, `-` when nothing does it on this device
/// (for text-only prompts and toasts).
pub fn key_label(action: &str) -> String {
    prompt_how(action).text()
}

fn set_device(d: Device) {
    if DEVICE.with(|c| c.replace(d)) != d {
        bump();
    }
}

/// Test hook: pretend the last input came from `d`.
pub fn force_device(d: Device) {
    set_device(d);
}

// -- input map ------------------------------------------------------------------------------

pub fn gd_event(b: Bind) -> Gd<InputEvent> {
    match b {
        Bind::Key { code } => {
            let mut k = InputEventKey::new_gd();
            k.set_physical_keycode(Key::from_ord(code as i32));
            k.upcast()
        }
        Bind::Mouse { button } => {
            let mut m = InputEventMouseButton::new_gd();
            m.set_device(ANY_DEVICE);
            m.set_button_index(MouseButton::from_ord(i32::from(button)));
            m.upcast()
        }
        Bind::Button { index } => {
            let mut j = InputEventJoypadButton::new_gd();
            j.set_device(ANY_DEVICE);
            j.set_button_index(JoyButton::from_ord(i32::from(index)));
            j.upcast()
        }
        Bind::Axis { axis, positive } => {
            let mut j = InputEventJoypadMotion::new_gd();
            j.set_device(ANY_DEVICE);
            j.set_axis(JoyAxis::from_ord(i32::from(axis)));
            j.set_axis_value(if positive { 1.0 } else { -1.0 });
            j.upcast()
        }
    }
}

/// (Any device: an adaptive controller is often the second gamepad.)
const ANY_DEVICE: i32 = -1;

/// Rewrites the events of every action in [`ACTIONS`] (creating missing actions).
pub fn apply_bindings() {
    // Under the developer tools: the new bindings count once the map comes back.
    let blanked = input_blanked();
    give_events();
    super::game::ensure_pad_ui_actions();
    let mut map = InputMap::singleton();
    let s = get();
    for d in ACTIONS {
        let name = StringName::from(d.id);
        if !map.has_action(&name) {
            map.add_action_ex(&name).deadzone(s.input.deadzone).done();
        }
        map.action_set_deadzone(&name, s.input.deadzone);
        map.action_erase_events(&name);
        if let Some(b) = s.controls.get(d.id) {
            for bind in b.all() {
                map.action_add_event(&name, &gd_event(bind));
            }
        }
    }
    super::hands::rebind(&s.controls, s.input.deadzone);
    if blanked {
        take_events();
    }
    bump();
}

/// Actions text fields work with (`LineEdit` asks the input map); the game polls none of them.
fn is_text_action(name: &str) -> bool {
    name.starts_with("ui_text_")
        || matches!(
            name,
            "ui_cut" | "ui_copy" | "ui_paste" | "ui_undo" | "ui_redo" | "ui_swap_input_direction"
        )
}

/// Takes the input away from the game and its menus: they poll actions
/// (`Input.is_action_just_pressed`), which marking an event as handled does not stop, so every
/// action loses its events until [`restore_input`]. What is held is let go.
pub fn blank_input() {
    BLANK_FOR.with(|b| b.set((true, b.get().1)));
    take_events();
}

pub fn restore_input() {
    BLANK_FOR.with(|b| b.set((false, b.get().1)));
    if !photo_has_input() {
        give_events();
    }
}

/// The same for photo mode, which goes by the keys themselves: nothing that asks for an action, now or
/// later, hears of them. The developer tools may come and go over it.
pub fn blank_for_photo(on: bool) {
    BLANK_FOR.with(|b| b.set((b.get().0, on)));
    if on {
        take_events();
    } else if !tools_have_input() {
        give_events();
    }
}

/// The developer tools (an instrument, the on-screen keys) have the input, whatever photo mode has.
pub fn tools_have_input() -> bool {
    BLANK_FOR.get().0
}

fn photo_has_input() -> bool {
    BLANK_FOR.get().1
}

fn take_events() {
    if input_blanked() {
        return;
    }
    let mut map = InputMap::singleton();
    let mut input = godot::classes::Input::singleton();
    let mut kept = Vec::new();
    for name in map.get_actions().iter_shared() {
        if is_text_action(&name.to_string()) {
            continue;
        }
        let events: Vec<Gd<InputEvent>> = map.action_get_events(&name).iter_shared().collect();
        map.action_erase_events(&name);
        if input.is_action_pressed(&name) {
            input.action_release(&name);
        }
        kept.push((name, events));
    }
    BLANKED.with(|b| *b.borrow_mut() = Some(kept));
}

fn give_events() {
    let Some(kept) = BLANKED.with(|b| b.borrow_mut().take()) else {
        return;
    };
    let mut map = InputMap::singleton();
    for (name, events) in kept {
        for ev in events {
            map.action_add_event(&name, &ev);
        }
    }
}

/// Actions are not heard: something has the input for itself. For the few places that read keys without an action.
pub fn input_blanked() -> bool {
    BLANKED.with(|b| b.borrow().is_some())
}

/// Is `ev` (a press) one of the inputs bound to `action`? Reads the settings, so it works
/// while the input map is blank.
pub fn is_bound(action: &str, ev: &Gd<InputEvent>) -> bool {
    let Some(got) = bind_of(ev, Device::Keyboard).or_else(|| bind_of(ev, Device::Gamepad)) else {
        return false;
    };
    with(|s| {
        s.controls
            .get(action)
            .is_some_and(|b| b.all().any(|x| x == got))
    })
}

/// Settings -> Gameplay -> Developer tools.
pub fn dev_tools() -> bool {
    with(|s| s.dev.tools)
}

// -- window ---------------------------------------------------------------------------------

pub fn apply_video() {
    let v = get().video;
    super::display::refresh();
    // Frame cap (works headless too: tests and servers read it back).
    let mut engine = godot::classes::Engine::singleton();
    engine.set_max_fps(i32::from(v.frame_cap));
    let ds = DisplayServer::singleton();
    if ds.get_name() == "headless" {
        godot_print!(
            "[settings] video (headless, window not touched): mode={} scale={} integer={} filter={} vsync={} cap={} monitor={} ui={}% large_text={}",
            v.mode.label(),
            v.scale,
            v.pixel_perfect,
            v.fit_filter.label(),
            v.vsync,
            v.frame_cap,
            v.monitor,
            v.ui_scale,
            v.large_text
        );
        return;
    }
    let mut ds = DisplayServer::singleton();
    // Screen: only one that exists (a monitor unplugged since keeps the current one).
    let screens = ds.get_screen_count();
    if v.monitor >= 0 && v.monitor < screens && ds.window_get_current_screen() != v.monitor {
        // Fullscreen windows move only when windowed first.
        if ds.window_get_mode() != GdWindowMode::WINDOWED {
            ds.window_set_mode(GdWindowMode::WINDOWED);
        }
        ds.window_set_current_screen(v.monitor);
    }
    ds.window_set_vsync_mode(if v.vsync {
        godot::classes::display_server::VSyncMode::ENABLED
    } else {
        godot::classes::display_server::VSyncMode::DISABLED
    });
    match v.mode {
        WindowMode::Windowed => {
            ds.window_set_mode(GdWindowMode::WINDOWED);
            // Leaving fullscreen restores the window manager's previous state, which may be
            // maximised (asynchronously): the chosen size was then ignored. `settle_window`
            // un-maximises for a moment after.
            WINDOW_SETTLE.with(|c| c.set(90));
            let screen = ds
                .screen_get_usable_rect_ex()
                .screen(ds.window_get_current_screen())
                .done();
            let mut k = i32::from(v.scale);
            while k > 1 && (BASE.x * k > screen.size.x || BASE.y * k > screen.size.y) {
                k -= 1;
            }
            let size = BASE * k;
            ds.window_set_size(size);
            ds.window_set_position(screen.position + (screen.size - size) / 2);
        }
        WindowMode::Fullscreen => ds.window_set_mode(GdWindowMode::FULLSCREEN),
        WindowMode::Exclusive => ds.window_set_mode(GdWindowMode::EXCLUSIVE_FULLSCREEN),
    }
    // What the display server actually did (drivers may refuse vsync or exclusive mode).
    godot_print!(
        "[settings] video applied: mode={} (now {:?}) screen {}/{} window {}x{} vsync={} (now {:?}) cap={} filter={} ui={}% large_text={}",
        v.mode.label(),
        ds.window_get_mode(),
        ds.window_get_current_screen(),
        screens,
        ds.window_get_size().x,
        ds.window_get_size().y,
        v.vsync,
        ds.window_get_vsync_mode(),
        v.frame_cap,
        v.fit_filter.label(),
        v.ui_scale,
        v.large_text
    );
}

/// Called every frame: after a switch to windowed, undo a maximise the window manager
/// restored from before fullscreen, and apply the chosen size again.
pub fn settle_window() {
    let left = WINDOW_SETTLE.with(Cell::get);
    if left == 0 {
        return;
    }
    WINDOW_SETTLE.with(|c| c.set(left - 1));
    let mut ds = DisplayServer::singleton();
    if get().video.mode == WindowMode::Windowed && ds.window_get_mode() == GdWindowMode::MAXIMIZED {
        godot_print!("[settings] window manager restored a maximised window: back to windowed");
        ds.window_set_mode(GdWindowMode::WINDOWED);
        apply_video();
        WINDOW_SETTLE.with(|c| c.set(0));
    }
}

// -- rebinding capture ----------------------------------------------------------------------

/// Starts waiting for the next press of `device` (Esc / a mouse click cancels).
pub fn begin_capture(device: Device) {
    CAPTURED.with(|c| c.set(None));
    CAPTURE.with(|c| c.set(Some(device)));
}

pub fn capturing() -> Option<Device> {
    CAPTURE.with(Cell::get)
}

/// Capturing now or a capture ended in the last few frames (menus ignore "back" then).
pub fn capture_guard() -> bool {
    capturing().is_some() || frame() <= CAPTURE_END.with(Cell::get) + 2
}

pub fn cancel_capture() {
    CAPTURE.with(|c| c.set(None));
}

/// The captured input, once (also `Cancelled`).
pub fn take_captured() -> Option<CaptureResult> {
    CAPTURED.with(Cell::take)
}

/// Test hook: feeds a capture result as if the player pressed something.
pub fn inject_capture(r: CaptureResult) {
    CAPTURE.with(|c| c.set(None));
    CAPTURED.with(|c| c.set(Some(r)));
    CAPTURE_END.with(|c| c.set(frame()));
}

/// Path of the settings file in use (logs / tests).
pub fn path() -> String {
    ProjectSettings::singleton()
        .globalize_path(&settings_path())
        .to_string()
}

/// Bind for a pressed input event of `device`, if any.
fn bind_of(ev: &Gd<InputEvent>, device: Device) -> Option<Bind> {
    match device {
        Device::Keyboard => {
            if let Ok(m) = ev.clone().try_cast::<InputEventMouseButton>() {
                let button = m.get_button_index().ord();
                // (Not the left one and not the wheel.)
                let free = matches!(button, 2 | 3 | 8 | 9);
                return (free && m.is_pressed()).then_some(Bind::Mouse {
                    button: button as u8,
                });
            }
            let k = ev.clone().try_cast::<InputEventKey>().ok()?;
            if !k.is_pressed() || k.is_echo() {
                return None;
            }
            let code = k.get_physical_keycode().ord();
            (code != 0).then(|| Bind::key(code as u32))
        }
        Device::Gamepad => {
            if let Ok(b) = ev.clone().try_cast::<InputEventJoypadButton>() {
                return b
                    .is_pressed()
                    .then(|| Bind::button(b.get_button_index().ord() as u8));
            }
            let m = ev.clone().try_cast::<InputEventJoypadMotion>().ok()?;
            let v = m.get_axis_value();
            (v.abs() > 0.6).then(|| Bind::axis(m.get_axis().ord() as u8, v > 0.0))
        }
    }
}

/// The input of an event and whether it went down (`None`: echoes, the mouse, a stick between).
/// A stick or trigger is down past its first mark and up under the second.
pub fn bind_event(ev: &Gd<InputEvent>) -> Option<(Bind, bool)> {
    if let Ok(m) = ev.clone().try_cast::<InputEventJoypadMotion>() {
        let (axis, v) = (m.get_axis().ord() as u8, m.get_axis_value());
        return match v.abs() {
            a if a > 0.5 => Some((Bind::axis(axis, v > 0.0), true)),
            a if a < 0.35 => Some((Bind::axis(axis, true), false)),
            _ => None,
        };
    }
    if let Some(b) = bind_of(ev, Device::Keyboard).or_else(|| bind_of(ev, Device::Gamepad)) {
        return Some((b, true));
    }
    if ev.is_pressed() {
        return None;
    }
    if let Ok(k) = ev.clone().try_cast::<InputEventKey>() {
        return Some((Bind::key(k.get_physical_keycode().ord() as u32), false));
    }
    let b = ev.clone().try_cast::<InputEventJoypadButton>().ok()?;
    Some((Bind::button(b.get_button_index().ord() as u8), false))
}

/// Every input of the actions that count with an instrument in hand.
pub fn music_binds() -> Vec<(Bind, &'static str)> {
    use crate::logic::bindings::{Set, set_of};
    with(|s| {
        ACTIONS
            .iter()
            .filter(|a| set_of(a.id) == Set::Music)
            .filter_map(|a| s.controls.get(a.id).map(|b| (a.id, b)))
            .flat_map(|(id, b)| b.all().map(move |x| (x, id)))
            .collect()
    })
}

/// Everything of the gamepad is on one half of it.
pub fn pad_is_half() -> bool {
    with(|s| s.controls.pad_half().is_some())
}

/// What puts an instrument away on `device`.
pub fn music_away(device: Device) -> Bind {
    with(|s| s.controls.music_away(device))
}

/// Settings -> Audio: other players' instruments, the pulse of the beat, who is muted.
pub fn music<R>(f: impl FnOnce(&crate::logic::prefs::MusicPrefs) -> R) -> R {
    with(|s| f(&s.music))
}

/// The device an event comes from (`None`: mouse motion, a stick at rest).
fn device_of(ev: &Gd<InputEvent>) -> Option<Device> {
    if ev.clone().try_cast::<InputEventKey>().is_ok()
        || ev.clone().try_cast::<InputEventMouseButton>().is_ok()
    {
        Some(Device::Keyboard)
    } else if ev.clone().try_cast::<InputEventMouseMotion>().is_ok() {
        None
    } else if let Ok(m) = ev.clone().try_cast::<InputEventJoypadMotion>() {
        (m.get_axis_value().abs() > 0.5).then_some(Device::Gamepad)
    } else if ev.clone().try_cast::<InputEventJoypadButton>().is_ok() {
        Some(Device::Gamepad)
    } else {
        None
    }
}

/// Notes the device `ev` came from (the [`InputWatcher`] doesn't see what the developer tools
/// keep to themselves).
pub fn note_device(ev: &Gd<InputEvent>) {
    if let Some(d) = device_of(ev) {
        set_device(d);
    }
}

/// Watches every input event: last used device, rebinding capture. Added once by `Game`.
#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct InputWatcher {
    base: Base<Node>,
}

#[godot_api]
impl INode for InputWatcher {
    fn input(&mut self, ev: Gd<InputEvent>) {
        let device = device_of(&ev);
        if let Some(want) = capturing() {
            let cancel = ev
                .clone()
                .try_cast::<InputEventKey>()
                .is_ok_and(|k| k.is_pressed() && k.get_physical_keycode() == Key::ESCAPE)
                || ev
                    .clone()
                    .try_cast::<InputEventMouseButton>()
                    .is_ok_and(|m| m.is_pressed() && bind_of(&ev, want).is_none());
            let clear = ev.clone().try_cast::<InputEventKey>().is_ok_and(|k| {
                k.is_pressed() && matches!(k.get_physical_keycode(), Key::BACKSPACE | Key::DELETE)
            });
            let got = if cancel {
                Some(CaptureResult::Cancelled)
            } else if clear {
                Some(CaptureResult::Cleared)
            } else {
                bind_of(&ev, want).map(CaptureResult::Bound)
            };
            if let Some(r) = got {
                CAPTURE.with(|c| c.set(None));
                CAPTURED.with(|c| c.set(Some(r)));
                CAPTURE_END.with(|c| c.set(frame()));
            }
            // Nothing else sees input while capturing (no button presses, no menu actions).
            if let Some(mut vp) = self.base().get_viewport() {
                vp.set_input_as_handled();
            }
        }
        if let Ok(m) = ev.clone().try_cast::<InputEventMouseButton>()
            && m.is_pressed()
        {
            let step = match m.get_button_index() {
                MouseButton::WHEEL_UP | MouseButton::WHEEL_LEFT => -1,
                MouseButton::WHEEL_DOWN | MouseButton::WHEEL_RIGHT => 1,
                _ => 0,
            };
            if step != 0 {
                WHEEL.with(|w| w.set((w.get() + step).clamp(-16, 16)));
            }
        }
        if let Some(d) = device {
            set_device(d);
        }
    }
}
