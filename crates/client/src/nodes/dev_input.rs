//! Input of the developer tools (`game/dev/ui.rs`): opens them on their keys, and from that very
//! event until they are closed (and the closing key is up) keeps every input for them.
//!
//! The game polls actions all over, so handled events alone would not keep it still: the input
//! map is blanked meanwhile ([`prefs::blank_input`]) and the tools move by the raw events seen
//! here ([`Nav`], drained once a tick by `Game::dev_ui_tick`). What is typed goes on to the
//! tools' text field through the GUI as usual.

use godot::classes::{
    Engine, INode, Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion,
    InputEventKey, InputEventMouseButton, LineEdit, Os, TextEdit,
};
use godot::global::{JoyAxis, JoyButton, Key, MouseButton};
use godot::prelude::*;

use super::prefs;
use crate::logic::bindings::keys;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Menu,
    Console,
}

/// What a key, button or stick means to the open tool.
#[derive(Debug, Clone, PartialEq)]
pub enum Nav {
    /// The key of a tool: opens it, or closes it if it is the open one.
    Toggle(Tool),
    Close,
    Accept,
    /// Up / Down.
    Step(i32),
    /// Left / Right; `true`: in big steps (Shift).
    Adjust(i32, bool),
    /// Page Up / Page Down.
    Page(i32),
    /// Home / End.
    End(bool),
    /// Tab / Shift+Tab, X.
    Tab(i32),
    /// LB / RB.
    Section(i32),
    Wheel(i32),
    /// Ctrl+C with nothing selected in the text field.
    Copy,
    /// Y: over to the other tool.
    Other,
    /// A key pressed in play that a command is bound to (`bind`).
    Bound(String),
}

/// A held D-pad / stick direction repeats after this long, then this often (seconds).
const REPEAT_FIRST: f64 = 0.4;
const REPEAT_NEXT: f64 = 0.07;
/// A stick counts as pushed past the first, as let go under the second.
const STICK: (f32, f32) = (0.6, 0.4);
/// Lines per wheel notch.
const WHEEL_LINES: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Key(Key),
    Pad(i32, JoyButton),
}

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct DevInput {
    base: Base<Node>,
    /// The open tool.
    open: Option<Tool>,
    /// The open tool's text field (what is typed goes there).
    edit: Option<Gd<LineEdit>>,
    /// Closed, but the key that did it is still down.
    closing: bool,
    /// The last key or button pressed while the tools had the input.
    last: Option<Held>,
    /// Presses since the tools closed: the game gets them with the input map.
    late: Vec<(Held, Gd<InputEvent>)>,
    events: Vec<Nav>,
    /// The held direction and the seconds until it repeats.
    repeat: Option<(Nav, f64)>,
    /// Stick axes pushed: -1, 0, 1 for X, Y, LT, RT.
    axes: [i32; 4],
    /// Some key runs a command (`bind`).
    pub binds: bool,
}

#[godot_api]
impl INode for DevInput {
    fn ready(&mut self) {
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
    }

    fn input(&mut self, ev: Gd<InputEvent>) {
        if self.captures() {
            prefs::note_device(&ev);
            if self.take(&ev)
                && let Some(mut vp) = self.base().get_viewport()
            {
                vp.set_input_as_handled();
            }
            return;
        }
        // A key being picked in Settings -> Controls is only that.
        if !prefs::dev_tools() || prefs::capture_guard() || !pressed(&ev) {
            return;
        }
        let tool = if prefs::is_bound("dev_menu", &ev) {
            Tool::Menu
        } else if prefs::is_bound("dev_console", &ev) {
            Tool::Console
        } else {
            self.run_bound(&ev);
            return;
        };
        if printable(&ev) && self.typing_elsewhere() {
            return;
        }
        // Everything is ours from this event on.
        self.begin(tool);
        self.last = held(&ev);
        self.events.push(Nav::Toggle(tool));
        if let Some(mut vp) = self.base().get_viewport() {
            vp.set_input_as_handled();
        }
    }

    fn process(&mut self, dt: f64) {
        // Real seconds, whatever `timescale` is.
        let dt = dt / Engine::singleton().get_time_scale().max(0.01);
        if self.closing {
            let down = self.last.is_some_and(|h| match h {
                Held::Key(k) => {
                    let i = Input::singleton();
                    i.is_physical_key_pressed(k) || i.is_key_pressed(k)
                }
                Held::Pad(d, b) => Input::singleton().is_joy_button_pressed(d, b),
            });
            if !down {
                self.release();
            }
            return;
        }
        if let Some((nav, left)) = &mut self.repeat {
            *left -= dt;
            if *left <= 0.0 {
                *left = REPEAT_NEXT;
                self.events.push(nav.clone());
            }
        }
    }

    fn exit_tree(&mut self) {
        self.edit = None;
        self.late.clear();
        prefs::restore_input();
    }
}

fn pressed(ev: &Gd<InputEvent>) -> bool {
    ev.is_pressed() && !ev.is_echo() || ev.clone().try_cast::<InputEventJoypadMotion>().is_ok()
}

/// The key of an event, by its place on the keyboard (scripted text has only the letter).
fn key_of(k: &Gd<InputEventKey>) -> Key {
    match k.get_physical_keycode() {
        Key::NONE => k.get_keycode(),
        p => p,
    }
}

fn held(ev: &Gd<InputEvent>) -> Option<Held> {
    if let Ok(k) = ev.clone().try_cast::<InputEventKey>() {
        return Some(Held::Key(key_of(&k)));
    }
    let b = ev.clone().try_cast::<InputEventJoypadButton>().ok()?;
    Some(Held::Pad(b.get_device(), b.get_button_index()))
}

/// A key that writes something (not F1, arrows, ...).
fn printable(ev: &Gd<InputEvent>) -> bool {
    ev.clone()
        .try_cast::<InputEventKey>()
        .is_ok_and(|k| (key_of(&k).ord() as u32) < keys::ESCAPE)
}

impl DevInput {
    /// The tools have the input (also while the key that closed them is still down).
    fn captures(&self) -> bool {
        self.open.is_some() || self.closing
    }

    fn begin(&mut self, tool: Tool) {
        self.open = Some(tool);
        self.closing = false;
        self.late.clear();
        prefs::blank_input();
    }

    /// `tool` is on screen with this text field.
    pub fn opened(&mut self, tool: Tool, edit: Gd<LineEdit>) {
        self.begin(tool);
        self.repeat = None;
        self.edit = Some(edit);
    }

    /// The tools are gone; the game gets its input back once the key that closed them is up.
    pub fn closed(&mut self) {
        if self.open.take().is_some() {
            self.closing = true;
        }
        self.edit = None;
        self.repeat = None;
        self.axes = [0; 4];
    }

    fn release(&mut self) {
        self.closing = false;
        self.last = None;
        prefs::restore_input();
        // Keys pressed since (running on while Esc comes up) and still down.
        for (_, ev) in std::mem::take(&mut self.late) {
            Input::singleton().parse_input_event(&ev);
        }
    }

    pub fn drain(&mut self) -> Vec<Nav> {
        std::mem::take(&mut self.events)
    }

    fn typing_elsewhere(&self) -> bool {
        self.base()
            .get_viewport()
            .and_then(|v| v.gui_get_focus_owner())
            .is_some_and(|c| {
                c.clone().try_cast::<LineEdit>().is_ok() || c.try_cast::<TextEdit>().is_ok()
            })
    }

    fn run_bound(&mut self, ev: &Gd<InputEvent>) {
        if !self.binds {
            return;
        }
        let Ok(k) = ev.clone().try_cast::<InputEventKey>() else {
            return;
        };
        if self.typing_elsewhere() {
            return;
        }
        // (By its letter, as `bind` names it.)
        let code = match k.get_keycode() {
            Key::NONE => k.get_physical_keycode(),
            c => c,
        };
        let name = Os::singleton().get_keycode_string(code).to_string();
        self.events.push(Nav::Bound(name));
    }

    /// An event while the tools have the input. Returns true if it ends here; the rest (typing,
    /// the mouse) goes on to the tools' own controls, which cover the view.
    fn take(&mut self, ev: &Gd<InputEvent>) -> bool {
        if let Ok(m) = ev.clone().try_cast::<InputEventMouseButton>() {
            let by = match m.get_button_index() {
                MouseButton::WHEEL_UP => -WHEEL_LINES,
                MouseButton::WHEEL_DOWN => WHEEL_LINES,
                _ => return false,
            };
            if m.is_pressed() && !self.closing {
                self.events.push(Nav::Wheel(by));
            }
            return true;
        }
        if let Ok(m) = ev.clone().try_cast::<InputEventJoypadMotion>() {
            self.stick(m.get_axis(), m.get_axis_value());
            return true;
        }
        let Some(h) = held(ev) else {
            return false;
        };
        if self.closing {
            self.late.retain(|(l, _)| *l != h);
            if ev.is_pressed() && !ev.is_echo() && self.last != Some(h) {
                self.late.push((h, ev.clone()));
            }
            return true;
        }
        if !ev.is_pressed() {
            if matches!(h, Held::Pad(..)) {
                self.repeat = None;
            }
            return true;
        }
        self.last = Some(h);
        if !ev.is_echo()
            && let Some(t) = self.toggled(ev)
        {
            self.events.push(Nav::Toggle(t));
            return true;
        }
        match h {
            Held::Pad(_, b) => {
                let (nav, repeats) = match b {
                    JoyButton::A => (Nav::Accept, false),
                    JoyButton::B | JoyButton::START => (Nav::Close, false),
                    JoyButton::X => (Nav::Tab(1), false),
                    JoyButton::Y => (Nav::Other, false),
                    JoyButton::LEFT_SHOULDER => (Nav::Section(-1), false),
                    JoyButton::RIGHT_SHOULDER => (Nav::Section(1), false),
                    JoyButton::DPAD_UP => (Nav::Step(-1), true),
                    JoyButton::DPAD_DOWN => (Nav::Step(1), true),
                    JoyButton::DPAD_LEFT => (Nav::Adjust(-1, false), true),
                    JoyButton::DPAD_RIGHT => (Nav::Adjust(1, false), true),
                    _ => return true,
                };
                self.push(nav, repeats);
                true
            }
            Held::Key(k) => self.key(ev, k),
        }
    }

    /// The tool whose key this is (a letter bound to one is only a letter while they are open).
    fn toggled(&self, ev: &Gd<InputEvent>) -> Option<Tool> {
        if let Some(Held::Key(k)) = held(ev)
            && (k == Key::SPACE
                || char::from_u32(k.ord() as u32).is_some_and(char::is_alphanumeric))
            && (k.ord() as u32) < 128
        {
            return None;
        }
        if prefs::is_bound("dev_menu", ev) {
            Some(Tool::Menu)
        } else if prefs::is_bound("dev_console", ev) {
            Some(Tool::Console)
        } else {
            None
        }
    }

    fn key(&mut self, ev: &Gd<InputEvent>, k: Key) -> bool {
        let Ok(e) = ev.clone().try_cast::<InputEventKey>() else {
            return true;
        };
        let once = !e.is_echo();
        let shift = e.is_shift_pressed();
        let menu = self.open == Some(Tool::Menu);
        let nav = match k {
            // Toggle keys held down must not write themselves.
            _ if !once && self.toggled(ev).is_some() => return true,
            Key::ESCAPE => once.then_some(Nav::Close),
            Key::ENTER | Key::KP_ENTER => once.then_some(Nav::Accept),
            Key::TAB => Some(Nav::Tab(if shift { -1 } else { 1 })),
            Key::UP => Some(Nav::Step(-1)),
            Key::DOWN => Some(Nav::Step(1)),
            Key::PAGEUP => Some(Nav::Page(-1)),
            Key::PAGEDOWN => Some(Nav::Page(1)),
            // In the console these move the text cursor.
            Key::LEFT if menu => Some(Nav::Adjust(-1, shift)),
            Key::RIGHT if menu => Some(Nav::Adjust(1, shift)),
            Key::HOME if menu => Some(Nav::End(false)),
            Key::END if menu => Some(Nav::End(true)),
            Key::C
                if e.is_command_or_control_pressed()
                    && !self.edit.as_ref().is_some_and(|e| e.has_selection()) =>
            {
                once.then_some(Nav::Copy)
            }
            // Typing: only ever into our own field.
            _ => return !self.edit.as_ref().is_some_and(|e| e.has_focus()),
        };
        if let Some(n) = nav {
            self.events.push(n);
        }
        true
    }

    fn push(&mut self, nav: Nav, repeats: bool) {
        self.repeat = repeats.then(|| (nav.clone(), REPEAT_FIRST));
        self.events.push(nav);
    }

    fn stick(&mut self, axis: JoyAxis, v: f32) {
        let i = match axis {
            JoyAxis::LEFT_X => 0,
            JoyAxis::LEFT_Y => 1,
            JoyAxis::TRIGGER_LEFT => 2,
            JoyAxis::TRIGGER_RIGHT => 3,
            _ => return,
        };
        let was = self.axes[i];
        let now = if v.abs() > STICK.0 {
            v.signum() as i32
        } else if v.abs() < STICK.1 {
            0
        } else {
            was
        };
        if now == was || self.closing {
            return;
        }
        self.axes[i] = now;
        if now == 0 {
            self.repeat = None;
            return;
        }
        let nav = match i {
            0 => Nav::Adjust(now, false),
            1 => Nav::Step(now),
            2 => Nav::Page(-1),
            _ => Nav::Page(1),
        };
        self.push(nav, true);
    }
}
