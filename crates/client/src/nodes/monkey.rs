//! `MonkeyInput`: presses random input actions (`logic/monkey.rs`) through the real input map,
//! for soak tests (`--monkey=SECS`, smoke stage `monkey`). Every press is the action's first
//! bound event, so menus, rebinding and focus behave as with a player. Outside a session (the
//! title / character screens) it only presses Accept, which plays straight back in.

use godot::classes::{
    INode, Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion, InputEventKey,
    InputMap, Node,
};
use godot::prelude::*;

use crate::logic::monkey::Monkey;

#[derive(GodotClass)]
#[class(base = Node, no_init)]
pub struct MonkeyInput {
    base: Base<Node>,
    monkey: Monkey,
    wait: f32,
    /// Held: (action, seconds left).
    held: Vec<(&'static str, f32)>,
    /// Set by the game: false on the title / character screens.
    pub in_session: bool,
    pub presses: u64,
}

impl MonkeyInput {
    pub fn create(seed: u32) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            base,
            monkey: Monkey::new(seed),
            wait: 1.0,
            held: Vec::new(),
            in_session: false,
            presses: 0,
        })
    }

    /// Presses or releases `action` with its first bound event (key, pad button or axis),
    /// through `Input::parse_input_event`: the path a real device's events take.
    pub fn send(action: &str, pressed: bool) {
        let mut map = InputMap::singleton();
        if !map.has_action(action) {
            return;
        }
        let Some(ev) = map.action_get_events(action).iter_shared().next() else {
            return;
        };
        let ev: Gd<InputEvent> = match ev.clone().try_cast::<InputEventKey>() {
            Ok(k) => {
                let mut e = InputEventKey::new_gd();
                e.set_keycode(k.get_keycode());
                e.set_physical_keycode(k.get_physical_keycode());
                e.set_pressed(pressed);
                e.upcast()
            }
            Err(ev) => match ev.try_cast::<InputEventJoypadButton>() {
                Ok(b) => {
                    let mut e = InputEventJoypadButton::new_gd();
                    e.set_device(0);
                    e.set_button_index(b.get_button_index());
                    e.set_pressed(pressed);
                    e.upcast()
                }
                Err(ev) => match ev.try_cast::<InputEventJoypadMotion>() {
                    Ok(m) => {
                        let mut e = InputEventJoypadMotion::new_gd();
                        e.set_device(0);
                        e.set_axis(m.get_axis());
                        e.set_axis_value(if pressed { m.get_axis_value() } else { 0.0 });
                        e.upcast()
                    }
                    Err(_) => return,
                },
            },
        };
        Input::singleton().parse_input_event(&ev);
    }

    /// Lets go of everything (the run is over).
    pub fn release_all(&mut self) {
        for (a, _) in std::mem::take(&mut self.held) {
            Self::send(a, false);
        }
    }
}

#[godot_api]
impl INode for MonkeyInput {
    fn process(&mut self, delta: f64) {
        let dt = delta as f32;
        self.held.retain_mut(|(a, t)| {
            *t -= dt;
            if *t <= 0.0 {
                Self::send(a, false);
                false
            } else {
                true
            }
        });
        self.wait -= dt;
        if self.wait > 0.0 {
            return;
        }
        if !self.in_session {
            // Title -> Play -> character -> Solo: Accept on the default focus.
            self.wait = 1.0;
            Self::send("ui_accept", true);
            self.held.push(("ui_accept", 0.06));
            return;
        }
        let p = self.monkey.next_press();
        self.wait = p.after;
        if self.held.iter().any(|(a, _)| *a == p.action) {
            return;
        }
        Self::send(p.action, true);
        self.held.push((p.action, p.hold));
        self.presses += 1;
    }
}
