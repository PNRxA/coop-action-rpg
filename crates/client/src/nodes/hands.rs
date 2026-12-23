//! What the player's hands do, for the game: actions with the gamepad's ability modifier taken
//! into account ([`just_pressed`], [`pressed`]), and the menu keys that go with the bindings.
//! The rules are in `logic/hands.rs` and `logic/bindings.rs`.
//!
//! Gameplay asks here in place of `Input`; menus and dialogues, where the modifier means nothing,
//! ask `Input` as ever.

use std::cell::RefCell;

use godot::classes::{Input, InputEvent, InputEventKey, InputMap, LineEdit, TextEdit};
use godot::global::{JoyAxis, JoyButton, Key as GdKey, MouseButton};
use godot::prelude::*;

use super::prefs;
use crate::logic::bindings::{ACTIONS, Bind, Bindings, Device, Layout, pad};
use crate::logic::hands::{Key, LAYER, ModKeys, Modifier, one_step};

/// An action whose own binding is an input with a second use.
struct Shared {
    id: &'static str,
    /// Bits of those inputs.
    mask: u16,
    /// Its other bindings.
    others: Vec<Bind>,
}

/// A menu event of ours: action, event, from the keyboard.
type Extra = (StringName, Gd<InputEvent>, bool);

#[derive(Default)]
struct State {
    modifier: Modifier,
    /// Actions done with the modifier, and the input map's name for the input.
    layer: Vec<(&'static str, StringName)>,
    shared: Vec<Shared>,
    extras: Vec<Extra>,
    /// Menu events of the engine or the game that the layout uses otherwise.
    dropped: Vec<(StringName, Gd<InputEvent>)>,
    /// A text field has the keys: menu keys that are letters are out of the input map.
    typing: bool,
    /// The keys of the pause menu meanwhile, but for Esc (Backspace for the right hand).
    menu_keys: Vec<Gd<InputEvent>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn layer_action(id: &str) -> StringName {
    StringName::from(&format!("layer_{id}"))
}

/// The bindings changed: the inputs with a second use, and the menu keys.
pub fn rebind(c: &Bindings, deadzone: f32) {
    let mut map = InputMap::singleton();
    let mut layer = Vec::new();
    let mut binds = Vec::new();
    for d in ACTIONS {
        let name = layer_action(d.id);
        let bind = c.layer(d.id);
        if !map.has_action(&name) {
            if bind.is_none() {
                continue;
            }
            map.add_action(&name);
        }
        map.action_erase_events(&name);
        map.action_set_deadzone(&name, deadzone);
        if let Some(b) = bind
            && layer.len() < LAYER
        {
            map.action_add_event(&name, &prefs::gd_event(b));
            layer.push((d.id, name));
            binds.push(b);
        }
    }
    let shared = ACTIONS
        .iter()
        .filter_map(|d| {
            let all: Vec<Bind> = c.get(d.id)?.all().collect();
            let mask = (binds.iter().enumerate())
                .filter(|(_, b)| all.contains(b))
                .fold(0, |m, (i, _)| m | 1 << i);
            (mask != 0).then(|| Shared {
                id: d.id,
                mask,
                others: all.into_iter().filter(|b| !binds.contains(b)).collect(),
            })
        })
        .collect();
    STATE.with_borrow_mut(|s| {
        s.modifier = Modifier::default();
        (s.layer, s.shared) = (layer, shared);
    });
    menu_keys(c);
}

/// Menus can be worked with what the character moves with: the keys around WASD when no arrow
/// key moves, and the half of a gamepad everything is on.
fn menu_keys(c: &Bindings) {
    let mut map = InputMap::singleton();
    STATE.with_borrow_mut(|s| {
        for (a, e, _) in s.extras.drain(..) {
            if map.action_has_event(&a, &e) {
                map.action_erase_event(&a, &e);
            }
        }
        for (a, e) in s.dropped.drain(..) {
            map.action_add_event(&a, &e);
        }
        s.typing = false;
        // (All of the game's own actions were just bound anew.)
        s.menu_keys.clear();
    });
    let mut add: Vec<(&str, Bind)> = Vec::new();
    let keys = |a: &str| -> Vec<Bind> {
        c.get(a)
            .map_or(Vec::new(), |b| b.keys.iter().flatten().copied().collect())
    };
    if c.moves_without_arrows() {
        for (ui, a) in [
            ("ui_left", "move_left"),
            ("ui_right", "move_right"),
            ("ui_up", "move_up"),
            ("ui_down", "move_down"),
            ("ui_accept", "jump"),
            // (Either side of Up, on the left hand's layout: Q and E.)
            ("ui_tab_prev", "use_potion"),
            ("ui_tab_next", "interact"),
        ] {
            add.extend(keys(a).into_iter().map(|b| (ui, b)));
        }
    }
    if Layout::current_on(c, Device::Keyboard) == Some(Layout::RightHand) {
        // (Page Up and Down are far away on small keyboards.)
        add.push(("ui_tab_prev", Bind::key('[' as u32)));
        add.push(("ui_tab_next", Bind::key(']' as u32)));
    }
    // Whatever opens the pause menu also goes back.
    let esc = Bind::key(crate::logic::bindings::keys::ESCAPE);
    let menu = keys("menu").into_iter().filter(|b| *b != esc);
    add.extend(menu.map(|b| ("ui_cancel", b)));
    let mut drop: Vec<(&str, Bind)> = Vec::new();
    if let Some(half) = c.pad_half() {
        // (On the left half Back goes back, not the trigger: it attacks, and Attack confirms in
        // talk and trades.)
        let ((ok, back), (prev, next)) = (c.menu_pad(), c.menu_pad_tabs());
        if half == Layout::LeftPad {
            drop.push(("ui_tab_prev", Bind::button(pad::LB)));
        } else {
            add.extend([
                ("ui_left", Bind::axis(pad::RX, false)),
                ("ui_right", Bind::axis(pad::RX, true)),
                ("ui_up", Bind::axis(pad::RY, false)),
                ("ui_down", Bind::axis(pad::RY, true)),
            ]);
        }
        add.extend([
            ("ui_accept", ok),
            ("ui_cancel", back),
            ("ui_tab_prev", prev),
            ("ui_tab_next", next),
        ]);
    }
    STATE.with_borrow_mut(|s| {
        for (a, b) in drop {
            let (a, want) = (StringName::from(a), prefs::gd_event(b));
            for e in map.action_get_events(&a).iter_shared() {
                if e.is_match(&want) {
                    map.action_erase_event(&a, &e);
                    s.dropped.push((a.clone(), e));
                }
            }
        }
        for (a, b) in add {
            let (a, e) = (StringName::from(a), prefs::gd_event(b));
            let has = (map.action_get_events(&a).iter_shared()).any(|h| h.is_match(&e));
            if map.has_action(&a) && !has {
                map.action_add_event(&a, &e);
                s.extras.push((a, e, b.device() == Device::Keyboard));
            }
        }
    });
}

/// The game ends: lets go of the engine's objects.
pub fn release() {
    STATE.take();
}

/// Every frame: keys that work menus write (or delete) while a text field has them.
pub fn watch_typing(focus: Option<Gd<godot::classes::Control>>) {
    let typing = focus.is_some_and(|c| {
        c.clone().try_cast::<LineEdit>().is_ok() || c.try_cast::<TextEdit>().is_ok()
    });
    STATE.with_borrow_mut(|s| {
        if s.typing == typing || prefs::input_blanked() {
            return;
        }
        s.typing = typing;
        let mut map = InputMap::singleton();
        for (a, e, _) in s.extras.iter().filter(|x| x.2) {
            if typing {
                map.action_erase_event(a, e);
            } else {
                map.action_add_event(a, e);
            }
        }
        if !typing {
            for e in s.menu_keys.drain(..) {
                map.action_add_event("menu", &e);
            }
            return;
        }
        for e in map.action_get_events("menu").iter_shared() {
            let key = e.clone().try_cast::<InputEventKey>();
            if key.is_ok_and(|k| k.get_physical_keycode() != GdKey::ESCAPE) {
                map.action_erase_event("menu", &e);
                s.menu_keys.push(e);
            }
        }
    });
}

/// Every physics frame, before anything asks. `free`: nothing else has the input.
pub fn tick(free: bool, dt: f32) {
    let i = Input::singleton();
    STATE.with_borrow_mut(|s| {
        let mut keys = [Key::default(); LAYER];
        for (k, (_, name)) in keys.iter_mut().zip(&s.layer) {
            *k = Key {
                pressed: i.is_action_just_pressed(name),
                held: i.is_action_pressed(name),
            };
        }
        let m = ModKeys {
            pressed: i.is_action_just_pressed("ability_mod"),
            held: i.is_action_pressed("ability_mod"),
            toggle: prefs::ability_mod_toggle(),
            free,
        };
        let was = s.modifier.armed();
        s.modifier.step(m, &keys[..s.layer.len()], dt);
        if s.modifier.armed() != was {
            godot_print!("[hands] modifier armed: {}", !was);
        }
    });
}

/// "Back" in windows and talk: Pause, the menus' own back, and Dash, unless the same press
/// confirms or moves the choice (Dash can be on any button).
pub fn back() -> bool {
    let i = Input::singleton();
    let just = |a: &str| i.is_action_just_pressed(a);
    just("menu")
        || just("ui_cancel")
        || just("dash")
            && !["ui_accept", "ui_left", "ui_right", "ui_up", "ui_down"]
                .into_iter()
                .any(just)
}

/// Up or Down in lists of the game's own: what moves the character, or the menus' keys.
pub fn list_step() -> i32 {
    let i = Input::singleton();
    let key = |a: &str| Key {
        pressed: i.is_action_just_pressed(a),
        held: i.is_action_pressed(a),
    };
    let step = |a: &str, b: &str| i32::from(one_step(key(a), key(b)));
    step("move_down", "ui_down") - step("move_up", "ui_up")
}

/// Tapped and waiting for a button (Settings -> Access -> Ability modifier).
pub fn armed() -> bool {
    STATE.with_borrow(|s| s.modifier.armed() && prefs::ability_mod_toggle())
}

/// The modifier is held.
pub fn modifier_held() -> bool {
    Input::singleton().is_action_pressed("ability_mod")
}

/// Is this input down right now, on any gamepad?
pub fn is_down(b: Bind) -> bool {
    let i = Input::singleton();
    match b {
        Bind::Key { code } => i.is_physical_key_pressed(GdKey::from_ord(code as i32)),
        Bind::Mouse { button } => {
            i.is_mouse_button_pressed(MouseButton::from_ord(i32::from(button)))
        }
        Bind::Button { index } => {
            let b = JoyButton::from_ord(i32::from(index));
            (0..4).any(|d| i.is_joy_button_pressed(d, b))
        }
        Bind::Axis { axis, positive } => {
            let a = JoyAxis::from_ord(i32::from(axis));
            let sign = if positive { 1.0 } else { -1.0 };
            (0..4).any(|d| i.get_joy_axis(d, a) * sign > 0.5)
        }
    }
}

/// The input that does `action` by itself is busy with its second use.
fn muted(s: &State, action: &str, by: impl Fn(&Modifier, usize) -> bool) -> bool {
    s.shared.iter().any(|x| {
        x.id == action
            && (0..s.layer.len()).any(|i| x.mask >> i & 1 == 1 && by(&s.modifier, i))
            && !x.others.iter().any(|b| is_down(*b))
    })
}

fn layered(s: &State, action: &str) -> Option<usize> {
    s.layer.iter().position(|(id, _)| *id == action)
}

/// `action` was done just now: by an input of its own, or one with the modifier.
pub fn just_pressed(action: &str) -> bool {
    STATE.with_borrow(|s| {
        layered(s, action).is_some_and(|i| s.modifier.fired(i))
            || Input::singleton().is_action_just_pressed(action)
                && !muted(s, action, Modifier::muted)
    })
}

/// `action` is held.
pub fn pressed(action: &str) -> bool {
    STATE.with_borrow(|s| {
        layered(s, action).is_some_and(|i| s.modifier.taken(i))
            || Input::singleton().is_action_pressed(action) && !muted(s, action, Modifier::muted)
    })
}

/// [`pressed`], also when the modifier came down after it: a rising jump goes on.
pub fn still_pressed(action: &str) -> bool {
    STATE.with_borrow(|s| {
        Input::singleton().is_action_pressed(action) && !muted(s, action, Modifier::taken)
    })
}
