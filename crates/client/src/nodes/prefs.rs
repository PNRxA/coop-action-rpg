//! User settings at runtime: loads/saves [`Settings`] (`user://settings.json`, shared with the
//! audio director), applies them (input map, window, feel) and tracks the last used input
//! device for button prompts. Also hosts the rebinding capture.
//!
//! Everything is a thread-local behind free functions (main thread only), like `nodes::audio`,
//! so any node can read a setting without a reference to `Game`. The [`InputWatcher`] node
//! (added once by `Game`) sees every input event first.

use std::cell::{Cell, RefCell};

use godot::classes::display_server::WindowMode as GdWindowMode;
use godot::classes::window::ContentScaleStretch;
use godot::classes::{
    DisplayServer, INode, InputEvent, InputEventJoypadButton, InputEventJoypadMotion,
    InputEventKey, InputEventMouseButton, InputEventMouseMotion, InputMap, ProjectSettings,
};
use godot::global::{JoyAxis, JoyButton, Key, MouseButton};
use godot::prelude::*;

use crate::logic::bindings::{ACTIONS, Bind, Device};
use crate::logic::prefs::{PromptStyle, Settings, WindowMode};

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
    let s = Settings::from_json(&read_settings_text());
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
    let before = get();
    let mut s = before.clone();
    f(&mut s);
    s.sanitize();
    if s == before {
        return;
    }
    SETTINGS.with(|c| *c.borrow_mut() = Some(s.clone()));
    if s.controls != before.controls {
        apply_bindings();
    }
    if s.video != before.video {
        apply_video();
    }
    if s.gameplay.prompts != before.gameplay.prompts {
        bump();
    }
    save(&s);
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
    with(|s| s.gameplay.screen_shake)
}

pub fn hitstop_scale() -> f32 {
    with(|s| s.gameplay.hit_stop)
}

/// Hit flash / light pop strength (0..1).
pub fn flash_scale() -> f32 {
    with(|s| s.gameplay.flashes)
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

pub fn chat_bubbles() -> bool {
    with(|s| s.gameplay.chat_bubbles)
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

fn bump() {
    EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
}

/// The binding a prompt for `action` shows.
pub fn prompt_bind(action: &str) -> Option<Bind> {
    let dev = prompt_device();
    with(|s| s.controls.prompt(action, dev))
}

/// Footer hint for menus and station screens, for the device used last: confirm, back,
/// switch tabs (shoulder buttons / Page Up-Down) when `tabs`, close.
pub fn menu_hint(tabs: bool) -> String {
    match prompt_device() {
        Device::Keyboard => {
            let t = if tabs { "  PgUp/PgDn tabs" } else { "" };
            format!("Enter select  Esc back{t}  Tab/I close")
        }
        Device::Gamepad => {
            let t = if tabs { "  (LB)/(RB) tabs" } else { "" };
            format!("(A) select  (B) back{t}  (Select) close")
        }
    }
}

/// The prompt binding of `action` as text: `[E]`, `[B]` (for text-only prompts and toasts).
pub fn key_label(action: &str) -> String {
    match prompt_bind(action) {
        Some(b) => format!("[{}]", b.label()),
        None => format!("[{action}]"),
    }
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

fn gd_event(b: Bind) -> Gd<InputEvent> {
    match b {
        Bind::Key { code } => {
            let mut k = InputEventKey::new_gd();
            k.set_physical_keycode(Key::from_ord(code as i32));
            k.upcast()
        }
        Bind::Button { index } => {
            let mut j = InputEventJoypadButton::new_gd();
            j.set_button_index(JoyButton::from_ord(i32::from(index)));
            j.upcast()
        }
        Bind::Axis { axis, positive } => {
            let mut j = InputEventJoypadMotion::new_gd();
            j.set_axis(JoyAxis::from_ord(i32::from(axis)));
            j.set_axis_value(if positive { 1.0 } else { -1.0 });
            j.upcast()
        }
    }
}

/// Rewrites the events of every action in [`ACTIONS`] (creating missing actions).
pub fn apply_bindings() {
    let mut map = InputMap::singleton();
    let s = get();
    for d in ACTIONS {
        let name = StringName::from(d.id);
        if !map.has_action(&name) {
            map.add_action_ex(&name).deadzone(0.3).done();
        }
        map.action_erase_events(&name);
        if let Some(b) = s.controls.get(d.id) {
            for bind in b.all() {
                map.action_add_event(&name, &gd_event(bind));
            }
        }
    }
    bump();
}

// -- window ---------------------------------------------------------------------------------

pub fn apply_video() {
    let ds = DisplayServer::singleton();
    if ds.get_name() == "headless" {
        return;
    }
    let v = get().video;
    let Some(tree) = godot::classes::Engine::singleton()
        .get_main_loop()
        .and_then(|l| l.try_cast::<godot::classes::SceneTree>().ok())
    else {
        return;
    };
    let mut root = tree.get_root();
    root.set_content_scale_stretch(if v.pixel_perfect {
        ContentScaleStretch::INTEGER
    } else {
        ContentScaleStretch::FRACTIONAL
    });
    let mut ds = DisplayServer::singleton();
    match v.mode {
        WindowMode::Windowed => {
            ds.window_set_mode(GdWindowMode::WINDOWED);
            // Leaving fullscreen restores the window manager's previous state, which may be
            // maximised (asynchronously): the chosen size was then ignored. `settle_window`
            // un-maximises for a moment after.
            WINDOW_SETTLE.with(|c| c.set(90));
            let screen = ds.screen_get_usable_rect().size;
            let mut k = i32::from(v.scale);
            while k > 1 && (BASE.x * k > screen.x || BASE.y * k > screen.y) {
                k -= 1;
            }
            let size = BASE * k;
            ds.window_set_size(size);
            let origin = ds.screen_get_usable_rect().position;
            ds.window_set_position(origin + (screen - size) / 2);
        }
        WindowMode::Fullscreen => ds.window_set_mode(GdWindowMode::FULLSCREEN),
        WindowMode::Exclusive => ds.window_set_mode(GdWindowMode::EXCLUSIVE_FULLSCREEN),
    }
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

/// Watches every input event: last used device, rebinding capture. Added once by `Game`.
#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct InputWatcher {
    base: Base<Node>,
}

#[godot_api]
impl INode for InputWatcher {
    fn input(&mut self, ev: Gd<InputEvent>) {
        let device = if ev.clone().try_cast::<InputEventKey>().is_ok()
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
        };
        if let Some(want) = capturing() {
            let cancel = ev
                .clone()
                .try_cast::<InputEventKey>()
                .is_ok_and(|k| k.is_pressed() && k.get_physical_keycode() == Key::ESCAPE)
                || ev
                    .clone()
                    .try_cast::<InputEventMouseButton>()
                    .is_ok_and(|m| m.is_pressed());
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
