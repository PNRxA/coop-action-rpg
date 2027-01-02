//! `InputScript`: plays an input script (`logic/input_script.rs`) through Godot's real input
//! pipeline, for play-testing like a person would (title screen, menus, focus, rebinding,
//! movement) under `xvfb-run`. Enabled with `--input-script=<file>`; screenshots go to
//! `--input-shots=<dir>` (default: next to the script). Runs while the tree is paused.
//!
//! With `--input-follow` the game goes on after the last step and plays whole lines added to the file
//! (`echo 'key D 1' >> steps`), so one can look at a shot before deciding what to press next.
//!
//! Every step is logged as `[input] ...`; the end is logged as `[input] script done`.

use godot::classes::{
    Control, DisplayServer, INode, Input, InputEventJoypadButton, InputEventJoypadMotion,
    InputEventKey, InputEventMouseButton, InputEventMouseMotion, Node, Os,
};
use godot::global::{JoyAxis, JoyButton, Key, MouseButton, MouseButtonMask};
use godot::prelude::*;

use crate::logic::input_script::{Step, TAP_SECS, parse, shot_file};

/// Seconds between two looks of a `waitfor` or `waitfile` step.
const WAIT_FOR_EVERY: f32 = 0.1;
/// And of `--input-follow` for new lines: whoever steers by what the game answers can't wait long.
const FOLLOW_EVERY: f32 = 0.02;

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct InputScript {
    base: Base<Node>,
    steps: Vec<Step>,
    next: usize,
    /// Seconds until the next step may run.
    wait: f64,
    /// Releases due later: (seconds left, release).
    pending: Vec<(f64, Release)>,
    shots_dir: String,
    shot_no: usize,
    /// Characters left of a `type` step.
    typing: Vec<char>,
    /// Where the scripted mouse is (view coordinates).
    mouse_at: Vector2,
    /// The script to read on in, with how much of it was read (`--input-follow`).
    follow: Option<(String, usize)>,
}

#[derive(Clone)]
enum Release {
    Key(Key),
    Pad(JoyButton),
    Axis(JoyAxis),
    /// A mouse button up at a window position.
    Mouse(Vector2, MouseButton),
}

/// Reads `--input-script=` / `--input-shots=` from the user args.
pub fn from_args() -> Option<(String, String)> {
    let args = Os::singleton().get_cmdline_user_args();
    let mut script = None;
    let mut shots = None;
    for a in args.as_slice() {
        let a = a.to_string();
        if let Some(v) = a.strip_prefix("--input-script=") {
            script = Some(v.to_owned());
        } else if let Some(v) = a.strip_prefix("--input-shots=") {
            shots = Some(v.to_owned());
        }
    }
    let script = script?;
    let shots = shots.unwrap_or_else(|| {
        std::path::Path::new(&script)
            .parent()
            .map(|p| p.join("shots").to_string_lossy().into_owned())
            .unwrap_or_else(|| "shots".into())
    });
    Some((script, shots))
}

/// Adds an `InputScript` under `parent` when `--input-script=` was given.
pub fn install(parent: &mut Gd<Node>) {
    let Some((path, shots)) = from_args() else {
        return;
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            godot_error!("[input] cannot read {path}: {e}");
            return;
        }
    };
    let steps = match parse(&text) {
        Ok(s) => s,
        Err(e) => {
            godot_error!("[input] {path}: {e}");
            return;
        }
    };
    godot_print!(
        "[input] script {path}: {} steps, shots in {shots}",
        steps.len()
    );
    let mut node = InputScript::new_alloc();
    {
        let mut b = node.bind_mut();
        b.steps = steps;
        b.shots_dir = shots;
        b.wait = 0.5;
        b.follow = (Os::singleton().get_cmdline_user_args().as_slice().iter())
            .any(|a| *a == "--input-follow")
            .then(|| (path.clone(), text.len()));
    }
    node.set_name("InputScript");
    node.set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
    parent.add_child(&node);
}

#[godot_api]
impl INode for InputScript {
    fn process(&mut self, delta: f64) {
        // Releases first, so a tap is never shorter than its frames.
        let mut due = Vec::new();
        self.pending.retain_mut(|(t, r)| {
            *t -= delta;
            if *t <= 0.0 {
                due.push(r.clone());
                false
            } else {
                true
            }
        });
        for r in due {
            release(r);
        }
        if let Some(c) = (!self.typing.is_empty()).then(|| self.typing.remove(0)) {
            type_char(c);
            return;
        }
        self.wait -= delta;
        while self.wait <= 0.0 && self.typing.is_empty() {
            let Some(step) = self.steps.get(self.next).cloned() else {
                if self.follow.is_some() {
                    self.read_on();
                    self.wait = f64::from(FOLLOW_EVERY);
                    return;
                }
                if self.next == self.steps.len() {
                    godot_print!("[input] script done");
                    self.next += 1;
                }
                return;
            };
            self.next += 1;
            self.run(step);
        }
    }
}

impl InputScript {
    /// Takes the whole lines added to the script since it was last read.
    fn read_on(&mut self) {
        let Some((path, read)) = &mut self.follow else {
            return;
        };
        let text = std::fs::read_to_string(&*path).unwrap_or_default();
        let new = text.get(*read..).unwrap_or_default();
        let Some(end) = new.rfind('\n') else {
            return;
        };
        *read += end + 1;
        match parse(&new[..end]) {
            Ok(steps) => self.steps.extend(steps),
            Err(e) => godot_print!("[input] {e}"),
        }
    }

    fn run(&mut self, step: Step) {
        match step {
            Step::Wait(s) => {
                self.wait = f64::from(s);
            }
            Step::Key(name, hold) => {
                let k = key(&name);
                godot_print!("[input] key {name} {hold}");
                key_event(k, true);
                let hold = f64::from(hold.max(TAP_SECS));
                self.pending.push((hold, Release::Key(k)));
                // Taps don't block; holds do (plus a frame so the release lands first).
                self.wait = if hold > f64::from(TAP_SECS) {
                    hold + 0.02
                } else {
                    f64::from(TAP_SECS) * 2.0
                };
            }
            Step::KeyDown(name) => {
                godot_print!("[input] down {name}");
                key_event(key(&name), true);
            }
            Step::KeyUp(name) => {
                godot_print!("[input] up {name}");
                key_event(key(&name), false);
            }
            Step::Pad(b, hold) => {
                let b = JoyButton::from_ord(b);
                godot_print!("[input] pad {b:?} {hold}");
                pad_event(b, true);
                let hold = f64::from(hold.max(TAP_SECS));
                self.pending.push((hold, Release::Pad(b)));
                self.wait = if hold > f64::from(TAP_SECS) {
                    hold + 0.02
                } else {
                    f64::from(TAP_SECS) * 2.0
                };
            }
            Step::PadDown(b) => pad_event(JoyButton::from_ord(b), true),
            Step::PadUp(b) => pad_event(JoyButton::from_ord(b), false),
            Step::Axis(a, v, secs) => {
                let a = JoyAxis::from_ord(a);
                godot_print!("[input] axis {a:?} {v} {secs}");
                axis_event(a, v);
                self.pending.push((f64::from(secs), Release::Axis(a)));
                self.wait = f64::from(secs) + 0.02;
            }
            Step::AxisTo(a, v) => {
                let a = JoyAxis::from_ord(a);
                godot_print!("[input] axis {a:?} to {v}");
                axis_event(a, v);
            }
            Step::TypeFile(path) => {
                // (It may hold a join code, which is in no log.)
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                godot_print!(
                    "[input] type what is in {path}: {} letters",
                    text.trim().len()
                );
                self.typing = text.trim().chars().collect();
            }
            Step::WaitFor(text, secs) => {
                let there = self.shows(&text);
                self.wait_for(there, text, secs, Step::WaitFor);
            }
            Step::WaitFile(path, secs) => {
                let there = std::path::Path::new(&path).exists();
                self.wait_for(there, path, secs, Step::WaitFile);
            }
            Step::Type(text) => {
                godot_print!("[input] type '{text}'");
                self.typing = text.chars().collect();
            }
            Step::Shot(name) => self.shot(&name),
            Step::Focus => {
                let owner = self
                    .base()
                    .get_viewport()
                    .and_then(|v| v.gui_get_focus_owner());
                match owner {
                    Some(c) => {
                        let text = c
                            .get("text")
                            .try_to::<GString>()
                            .map(|s| s.to_string())
                            .unwrap_or_default();
                        godot_print!(
                            "[input] focus: {} ({}) '{}'",
                            c.get_path(),
                            c.get_class(),
                            super::notices::masked(&text)
                        );
                    }
                    None => godot_print!("[input] focus: none"),
                }
            }
            Step::Words => self.words(),
            Step::State(name) => {
                let line = self
                    .base()
                    .get_parent()
                    .and_then(|p| p.try_cast::<super::game::Game>().ok())
                    .map(|g| g.bind().input_state_line())
                    .unwrap_or_default();
                godot_print!("[input] state {name}: {line}");
            }
            Step::Log(text) => godot_print!("[input] {text}"),
            Step::Video(mode, scale) => {
                use crate::logic::prefs::WindowMode;
                if mode == "maximized" {
                    // Not a setting: what a window manager's maximise button does.
                    DisplayServer::singleton()
                        .window_set_mode(godot::classes::display_server::WindowMode::MAXIMIZED);
                } else {
                    let m = match mode.as_str() {
                        "fullscreen" => WindowMode::Fullscreen,
                        "exclusive" => WindowMode::Exclusive,
                        _ => WindowMode::Windowed,
                    };
                    super::prefs::update(|s| {
                        s.video.mode = m;
                        if scale > 0 {
                            s.video.scale = scale;
                        }
                    });
                }
                self.wait = 0.8;
                self.log_window(&format!("video {mode} {scale}"));
            }
            Step::Layout(name) => {
                use crate::logic::bindings::Layout;
                match Layout::ALL.into_iter().find(|l| l.label() == name) {
                    Some(l) => {
                        super::prefs::update(|s| {
                            l.apply(&mut s.controls);
                            l.settings(s);
                        });
                        godot_print!("[input] layout {name}");
                    }
                    None => godot_error!("[input] no layout '{name}'"),
                }
            }
            Step::Option(id) => match crate::logic::access::option(&id) {
                Some(o) => {
                    super::prefs::update(|s| (o.step)(s, 1));
                    godot_print!("[input] option {id}: {}", (o.value)(&super::prefs::get()));
                }
                None => godot_error!("[input] no option '{id}'"),
            },
            Step::Window => self.log_window("window"),
            Step::Mouse(x, y) => {
                godot_print!("[input] mouse {x} {y}");
                self.mouse_move(Vector2::new(x, y));
            }
            Step::Click(x, y, b) => {
                godot_print!("[input] click {x} {y} {b}");
                self.click(Vector2::new(x, y), b);
            }
            Step::MouseHold(on) => {
                godot_print!("[input] mouse {}", if on { "down" } else { "up" });
                self.mouse_button(self.mouse_at, MouseButton::LEFT, on);
            }
            Step::ClickOn(text) => match self.find_control(&text) {
                Some((path, at)) => {
                    godot_print!("[input] clickon '{text}': {path} at {at:?}");
                    self.click(at, 1);
                }
                None => godot_print!("[input] clickon '{text}': nothing visible shows that text"),
            },
            Step::MouseOn(text) => match self.find_control(&text) {
                Some((path, at)) => {
                    godot_print!("[input] mouseon '{text}': {path} at {at:?}");
                    self.mouse_move(at);
                }
                None => godot_print!("[input] mouseon '{text}': nothing visible shows that text"),
            },
            Step::Wheel(n) => {
                godot_print!("[input] wheel {n}");
                let b = if n < 0 {
                    MouseButton::WHEEL_UP
                } else {
                    MouseButton::WHEEL_DOWN
                };
                for _ in 0..n.unsigned_abs() {
                    self.mouse_button(self.mouse_at, b, true);
                    self.mouse_button(self.mouse_at, b, false);
                }
            }
            Step::Check(name) => {
                let root = self.base().get_tree().get_root().upcast::<Node>();
                crate::nodes::ui_check::check_and_log(root, &name);
            }
            Step::Quit => {
                godot_print!("[input] quit");
                self.base().get_tree().quit();
            }
        }
    }

    /// View (640x360) point -> window point (the root viewport's stretch transform).
    fn to_window(&self, p: Vector2) -> Vector2 {
        // View point -> the UI layers' place in the window (letterbox, fit: `nodes/display.rs`).
        let l = super::display::current();
        let p = Vector2::new(l.ui_origin.0, l.ui_origin.1) + p * l.ui_layer_scale;
        match self.base().get_viewport() {
            Some(v) => v.get_final_transform() * p,
            None => p,
        }
    }

    fn mouse_move(&mut self, p: Vector2) {
        let w = self.to_window(p);
        let mut ev = InputEventMouseMotion::new_gd();
        ev.set_position(w);
        ev.set_global_position(w);
        ev.set_relative(w - self.to_window(self.mouse_at));
        self.mouse_at = p;
        Input::singleton().parse_input_event(&ev);
    }

    fn mouse_button(&self, p: Vector2, b: MouseButton, pressed: bool) {
        let w = self.to_window(p);
        let mut ev = InputEventMouseButton::new_gd();
        ev.set_position(w);
        ev.set_global_position(w);
        ev.set_button_index(b);
        ev.set_pressed(pressed);
        if pressed && b == MouseButton::LEFT {
            ev.set_button_mask(MouseButtonMask::LEFT);
        }
        Input::singleton().parse_input_event(&ev);
    }

    fn click(&mut self, p: Vector2, button: i32) {
        self.mouse_move(p);
        let b = if button == 2 {
            MouseButton::RIGHT
        } else {
            MouseButton::LEFT
        };
        self.mouse_button(p, b, true);
        self.pending
            .push((f64::from(TAP_SECS), Release::Mouse(self.to_window(p), b)));
    }

    /// The middle (view coordinates) of the first visible control whose `text` is `text`.
    fn find_control(&self, text: &str) -> Option<(String, Vector2)> {
        self.find_shown(|t| t.trim() == text)
    }

    /// Looks again soon, as the same step (`step`), if `there` is not so yet.
    fn wait_for(&mut self, there: bool, what: String, secs: f32, step: fn(String, f32) -> Step) {
        if there {
            godot_print!("[input] there: '{what}'");
        } else if secs <= 0.0 {
            godot_error!("[input] '{what}' never came");
        } else {
            self.next -= 1;
            self.steps[self.next] = step(what, secs - WAIT_FOR_EVERY);
            self.wait = f64::from(WAIT_FOR_EVERY);
        }
    }

    /// Whether some visible control has `text` in its words.
    fn shows(&self, text: &str) -> bool {
        self.find_shown(|t| t.contains(text)).is_some()
    }

    fn find_shown(&self, fits: impl Fn(&str) -> bool) -> Option<(String, Vector2)> {
        let root = self.base().get_tree().get_root();
        let mut stack: Vec<Gd<Node>> = vec![root.upcast()];
        while let Some(n) = stack.pop() {
            for c in n.get_children().iter_shared() {
                stack.push(c);
            }
            let Ok(c) = n.try_cast::<Control>() else {
                continue;
            };
            if !c.is_visible_in_tree() {
                continue;
            }
            let t = c.get("text").try_to::<GString>().map(|s| s.to_string());
            if t.is_ok_and(|t| fits(&t)) {
                let r = c.get_global_rect();
                return Some((c.get_path().to_string(), r.center()));
            }
        }
        None
    }

    /// Logs what can be read on screen, each text with its place.
    fn words(&self) {
        let mut found: Vec<(i32, i32, String)> = Vec::new();
        let mut stack: Vec<Gd<Node>> = vec![self.base().get_tree().get_root().upcast()];
        while let Some(n) = stack.pop() {
            stack.extend(n.get_children().iter_shared());
            let Ok(c) = n.try_cast::<Control>() else {
                continue;
            };
            let text = c.get("text").try_to::<GString>().unwrap_or_default();
            let text = text.to_string().trim().replace('\n', " / ");
            if c.is_visible_in_tree() && !text.is_empty() && c.get_modulate().a > 0.05 {
                let at = c.get_global_rect().position;
                found.push((at.y as i32, at.x as i32, super::notices::masked(&text)));
            }
        }
        found.sort();
        for (y, x, text) in found {
            godot_print!("[words] {x},{y} {text}");
        }
    }

    fn log_window(&self, what: &str) {
        let ds = DisplayServer::singleton();
        let vp = self
            .base()
            .get_viewport()
            .map(|v| v.get_visible_rect().size)
            .unwrap_or_default();
        let root = self.base().get_tree().get_root();
        godot_print!(
            "[input] {what}: mode={:?} window={:?} screen={:?} viewport={:?} scale={}",
            ds.window_get_mode(),
            ds.window_get_size(),
            ds.screen_get_size(),
            vp,
            root.get_content_scale_factor()
        );
    }

    fn shot(&mut self, name: &str) {
        self.shot_no += 1;
        if DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|tex| tex.get_image())
        else {
            return;
        };
        std::fs::create_dir_all(&self.shots_dir).ok();
        let path = std::path::Path::new(&self.shots_dir).join(shot_file(self.shot_no, name));
        img.save_png(path.to_string_lossy().as_ref());
        godot_print!("[input] shot {}", path.display());
    }
}

fn key(name: &str) -> Key {
    // (The engine has names for keys like `;` and `]`; their codes are the characters.)
    let sign = name.chars().next().filter(char::is_ascii_punctuation);
    let k = match sign.filter(|_| name.len() == 1) {
        Some(c) => Key::from_ord(c as i32),
        None => Os::singleton().find_keycode_from_string(name),
    };
    if k == Key::NONE {
        godot_error!("[input] unknown key '{name}'");
    }
    k
}

fn key_event(key: Key, pressed: bool) {
    let mut ev = InputEventKey::new_gd();
    ev.set_keycode(key);
    ev.set_physical_keycode(key);
    ev.set_pressed(pressed);
    Input::singleton().parse_input_event(&ev);
}

fn type_char(c: char) {
    let mut ev = InputEventKey::new_gd();
    let code = if c.is_ascii_alphabetic() {
        c.to_ascii_uppercase() as i32
    } else {
        c as i32
    };
    ev.set_keycode(Key::from_ord(code));
    ev.set_unicode(c as u32);
    ev.set_pressed(true);
    Input::singleton().parse_input_event(&ev);
    let mut up = InputEventKey::new_gd();
    up.set_keycode(Key::from_ord(code));
    up.set_pressed(false);
    Input::singleton().parse_input_event(&up);
}

fn pad_event(b: JoyButton, pressed: bool) {
    let mut ev = InputEventJoypadButton::new_gd();
    ev.set_device(0);
    ev.set_button_index(b);
    ev.set_pressed(pressed);
    ev.set_pressure(if pressed { 1.0 } else { 0.0 });
    Input::singleton().parse_input_event(&ev);
}

fn axis_event(a: JoyAxis, v: f32) {
    let mut ev = InputEventJoypadMotion::new_gd();
    ev.set_device(0);
    ev.set_axis(a);
    ev.set_axis_value(v);
    Input::singleton().parse_input_event(&ev);
}

fn release(r: Release) {
    match r {
        Release::Key(k) => key_event(k, false),
        Release::Pad(b) => pad_event(b, false),
        Release::Axis(a) => axis_event(a, 0.0),
        Release::Mouse(w, b) => {
            let mut ev = InputEventMouseButton::new_gd();
            ev.set_position(w);
            ev.set_global_position(w);
            ev.set_button_index(b);
            ev.set_pressed(false);
            Input::singleton().parse_input_event(&ev);
        }
    }
}
