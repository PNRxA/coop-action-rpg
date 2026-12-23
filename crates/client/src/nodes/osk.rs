//! The on-screen keyboard: opens when a gamepad accepts a text field, or a screen asks for it
//! ([`request`]). Its keys and rules are in `logic/osk.rs`.
//!
//! The game polls actions, so while this is open the input map is blank, like under the
//! developer tools ([`prefs::blank_input`]), and the raw events are read here. The game gets its
//! input back once the button that closed it is up. The text goes into the field at the end:
//! Done is an Enter in it, Cancel leaves it as it was.

use std::cell::{Cell as StdCell, RefCell};

use godot::classes::control::{FocusMode, GrowDirection, LayoutPreset, MouseFilter};
use godot::classes::text_server::OverrunBehavior;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, INode, InputEvent,
    InputEventJoypadButton, InputEventJoypadMotion, InputEventKey, Label, LineEdit, PanelContainer,
    VBoxContainer,
};
use godot::global::{JoyButton, Key};
use godot::prelude::*;

use super::{audio, prefs, theme, ui};
use crate::logic::audio::ev;
use crate::logic::bindings::{Bind, Device, Layout, pad};
use crate::logic::osk::{COLS, Cell, End, Osk, ROWS, Shift, TOOLS};
use crate::logic::speech::char_name;

/// Over every screen, under the developer tools.
const LAYER: i32 = 60;
const KEY_W: f32 = 31.0;
const KEY_H: f32 = 17.0;
/// A held direction repeats after this long, then this often (seconds).
const REPEAT: (f64, f64) = (0.4, 0.09);

thread_local! {
    static REQUEST: RefCell<Option<Gd<LineEdit>>> = const { RefCell::new(None) };
    static OPEN: StdCell<bool> = const { StdCell::new(false) };
    /// The last field written into, until it is asked for.
    static OUTCOME: StdCell<Option<(InstanceId, End)>> = const { StdCell::new(None) };
}

/// Opens it for `edit` on the next frame, for somebody who plays with a gamepad.
pub fn request(edit: &Gd<LineEdit>) {
    if prefs::prompt_device() == Device::Gamepad {
        REQUEST.with_borrow_mut(|r| *r = Some(edit.clone()));
    }
}

/// On screen, or about to be.
pub fn is_open() -> bool {
    OPEN.get() || REQUEST.with_borrow(|r| r.is_some())
}

/// How the keyboard for `edit` ended, once.
pub fn outcome(edit: &Gd<LineEdit>) -> Option<End> {
    let (id, end) = OUTCOME.get()?;
    (id == edit.instance_id()).then(|| {
        OUTCOME.set(None);
        end
    })
}

/// What a gamepad input means here.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Nav {
    Step(i32, i32),
    /// The chosen key.
    Press,
    Key(Cell),
}

struct View {
    layer: Gd<CanvasLayer>,
    text: Gd<Label>,
    keys: Vec<Vec<Gd<Button>>>,
    edit: Gd<LineEdit>,
    osk: Osk,
}

/// Added once by `Game`.
#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct OnScreenKeyboard {
    base: Base<Node>,
    view: Option<View>,
    /// Closed; waits for the button that did it to come up.
    closing: Option<Bind>,
    /// The held direction and the seconds until it repeats.
    repeat: Option<(i32, i32, f64)>,
    /// Which way each axis is pushed.
    axes: [i32; 6],
    /// The last thing pressed was a letter of a real keyboard: its Enter ends.
    typed: bool,
}

#[godot_api]
impl INode for OnScreenKeyboard {
    fn ready(&mut self) {
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
    }

    fn input(&mut self, ev: Gd<InputEvent>) {
        if self.view.is_none() && self.closing.is_none() {
            if let Some(e) = self.accepted_field(&ev) {
                self.open(e);
                self.handled();
            }
            return;
        }
        if self.take(&ev) {
            prefs::note_device(&ev);
            self.handled();
        }
    }

    fn process(&mut self, dt: f64) {
        if let Some(b) = self.closing {
            if !super::hands::is_down(b) {
                self.closing = None;
                prefs::restore_input();
            }
            return;
        }
        if let Some(e) = REQUEST.with_borrow_mut(Option::take)
            && e.is_instance_valid()
            && e.is_inside_tree()
            && !prefs::input_blanked()
        {
            self.open(e);
        }
        let Some(v) = &self.view else { return };
        // (The screen under it went away: the session ended, a friend's trade came up.)
        if !v.edit.is_instance_valid() || !v.edit.is_visible_in_tree() {
            self.close();
            return;
        }
        // (The developer tools gave the input back.)
        prefs::blank_input();
        if let Some((x, y, left)) = self.repeat {
            if left <= dt {
                self.repeat = Some((x, y, REPEAT.1));
                self.nav(Nav::Step(x, y), None);
            } else {
                self.repeat = Some((x, y, left - dt));
            }
        }
    }

    fn exit_tree(&mut self) {
        self.view = None;
        REQUEST.with_borrow_mut(|r| *r = None);
        OPEN.set(false);
        prefs::restore_input();
        super::hands::release();
    }
}

impl OnScreenKeyboard {
    fn handled(&self) {
        if let Some(mut vp) = self.base().get_viewport() {
            vp.set_input_as_handled();
        }
    }

    /// The text field that a gamepad's accept is meant for.
    fn accepted_field(&self, ev: &Gd<InputEvent>) -> Option<Gd<LineEdit>> {
        let by_pad = ev.clone().try_cast::<InputEventJoypadButton>().is_ok();
        // (Under the developer tools no action has events.)
        if !by_pad || !ev.is_action_pressed("ui_accept") || prefs::capture_guard() {
            return None;
        }
        let c = self.base().get_viewport()?.gui_get_focus_owner()?;
        let e = c.try_cast::<LineEdit>().ok()?;
        (e.is_editable() && e.is_visible_in_tree()).then_some(e)
    }

    fn open(&mut self, edit: Gd<LineEdit>) {
        let osk = Osk::new(
            &edit.get_text().to_string(),
            usize::try_from(edit.get_max_length()).unwrap_or(0),
        );
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("OnScreenKeyboard");
        layer.set_layer(LAYER);
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut shade = ColorRect::new_alloc();
        shade.set_color(theme::alpha(theme::COL_SHADE, 0.6));
        shade.set_size(Vector2::new(640.0, 360.0));
        shade.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&shade);
        let mut panel = PanelContainer::new_alloc();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        // The text is shown here too: the field itself may be under the keys.
        let mut inset = PanelContainer::new_alloc();
        inset.set_theme_type_variation("InsetPanel");
        let mut text = Label::new_alloc();
        text.set_custom_minimum_size(Vector2::new(KEY_W * COLS as f32, 12.0));
        text.set_clip_text(true);
        text.set_text_overrun_behavior(OverrunBehavior::NO_TRIMMING);
        inset.add_child(&text);
        col.add_child(&inset);
        let me = self.to_gd();
        let mut keys = Vec::new();
        for r in 0..=ROWS {
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", 0);
            let widths = if r < ROWS {
                vec![1; COLS]
            } else {
                TOOLS.iter().map(|(_, w)| *w).collect()
            };
            let mut list = Vec::new();
            for (c, w) in widths.into_iter().enumerate() {
                let mut b = ui::button("");
                b.set_focus_mode(FocusMode::NONE);
                b.set_custom_minimum_size(Vector2::new(KEY_W * w as f32, KEY_H));
                b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
                b.signals()
                    .pressed()
                    .connect_other(&me, move |k: &mut Self| k.clicked(r, c));
                row.add_child(&b);
                list.push(b);
            }
            col.add_child(&row);
            keys.push(list);
        }
        let mut hint = Label::new_alloc();
        hint.set_text(self.hint());
        hint.set_theme_type_variation("DimLabel");
        hint.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        hint.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        col.add_child(&hint);
        panel.add_child(&col);
        // (By itself, not in a container over the whole view: those don't grow with the UI scale.)
        panel.set_anchors_preset(LayoutPreset::CENTER);
        panel.set_h_grow_direction(GrowDirection::BOTH);
        panel.set_v_grow_direction(GrowDirection::BOTH);
        root.add_child(&panel);
        layer.add_child(&root);
        self.base_mut().add_child(&layer);
        OUTCOME.set(None);
        OPEN.set(true);
        self.axes = [0; 6];
        self.repeat = None;
        self.typed = false;
        prefs::blank_input();
        audio::play(ev::INVENTORY_OPEN);
        godot_print!("[osk] opened for {}", edit.get_name());
        super::speech::say_as("title", "On-screen keyboard", super::speech::Priority::Talk);
        self.view = Some(View {
            layer,
            text,
            keys,
            edit,
            osk,
        });
        self.refresh();
    }

    fn half() -> Option<Layout> {
        prefs::pad_half()
    }

    fn hint(&self) -> &'static str {
        match (prefs::prompt_device(), Self::half()) {
            (Device::Keyboard, _) => "Arrows and Enter, or type. Esc: cancel",
            (_, Some(Layout::LeftPad)) => "(LB) key  (LT) delete  (L3) done  (Back) cancel",
            (_, Some(_)) => "(A) key  (X) delete  (Y) space  (Start) done  (B) cancel",
            _ => "(A) key  (X) delete  (Y) space  (LB)/(RB) move  (Start) done  (B) cancel",
        }
    }

    fn refresh(&mut self) {
        let Some(v) = &mut self.view else { return };
        let k = &v.osk;
        // A long text shows the part around the caret.
        let text: Vec<char> = k.text().chars().collect();
        let at = k.caret();
        let mut from = 0;
        let shown = loop {
            let mut s: String = text[from..at].iter().collect();
            s.push('|');
            if from == at || theme::text_width(&v.text, &s) < KEY_W * COLS as f32 * 0.8 {
                s.extend(&text[at..]);
                break s;
            }
            from += 1;
        };
        v.text.set_text(&shown);
        let place = k.place();
        for (r, row) in v.keys.iter_mut().enumerate() {
            for (c, b) in row.iter_mut().enumerate() {
                let label = if r < ROWS {
                    k.char_at(r, c).to_string()
                } else {
                    match TOOLS[c].0 {
                        Cell::Shift if k.shift() == Shift::Lock => "ABC",
                        Cell::Shift if k.shift() == Shift::Once => "Abc",
                        Cell::Shift => "abc",
                        Cell::Page if k.symbols() => "a-z",
                        Cell::Page => "#+=",
                        Cell::Left => "<",
                        Cell::Right => ">",
                        Cell::Space => "Space",
                        Cell::Delete => "Del",
                        Cell::Done => "Done",
                        _ => "Cancel",
                    }
                    .to_owned()
                };
                if b.get_text() != label.as_str() {
                    b.set_text(&label);
                }
                theme::set_tab(b, place == (r, c));
            }
        }
    }

    fn clicked(&mut self, row: usize, col: usize) {
        let Some(v) = &self.view else { return };
        let cell = if row < ROWS {
            Cell::Char(v.osk.char_at(row, col))
        } else {
            TOOLS[col].0
        };
        self.nav(Nav::Key(cell), None);
    }

    fn nav(&mut self, n: Nav, by: Option<Bind>) {
        let Some(v) = &mut self.view else { return };
        let cell = match n {
            Nav::Step(x, y) => {
                v.osk.step(x, y);
                audio::play(ev::UI_MOVE);
                super::speech::choice(&cell_name(v.osk.chosen()));
                self.refresh();
                return;
            }
            Nav::Press => v.osk.chosen(),
            Nav::Key(c) => c,
        };
        let (did, end) = v.osk.press(cell);
        if !did {
            audio::play(ev::UI_CANCEL);
        } else if by.is_some() {
            // (A click has its own sound.)
            audio::play(ev::UI_CONFIRM);
        }
        if super::speech::on() && did {
            // What was typed, then how it reads now.
            let text = super::speech::readable(&v.edit, &v.osk.text());
            super::speech::choice(&match cell {
                Cell::Char(c) => format!("{}. {text}", char_name(c)),
                Cell::Space | Cell::Delete => format!("{}. {text}", cell_name(cell)),
                _ => cell_name(cell),
            });
        }
        self.refresh();
        if let Some(end) = end {
            self.finish(end, by);
        }
    }

    fn finish(&mut self, end: End, by: Option<Bind>) {
        let Some(v) = &self.view else { return };
        let (mut edit, text) = (v.edit.clone(), v.osk.text());
        // (Not what: it can be a password, or a code that nobody has kept secret yet.)
        godot_print!("[osk] {end:?}: {} characters", text.chars().count());
        // (First: the input stays blank until this is up.)
        self.closing = by;
        self.close();
        OUTCOME.set(Some((edit.instance_id(), end)));
        if end == End::Done {
            edit.set_text(&text);
            edit.set_caret_column(text.chars().count() as i32);
            // What the field's screen listens to; later, so that it may take the field away.
            let t = text.to_variant();
            edit.call_deferred("emit_signal", &["text_changed".to_variant(), t.clone()]);
            edit.call_deferred("emit_signal", &["text_submitted".to_variant(), t]);
        }
    }

    fn close(&mut self) {
        if let Some(mut v) = self.view.take() {
            v.layer.queue_free();
        }
        OPEN.set(false);
        self.repeat = None;
        if self.closing.is_none() {
            prefs::restore_input();
        }
    }

    /// An event while it is open. True if it ends here (the mouse goes on to the keys).
    fn take(&mut self, ev: &Gd<InputEvent>) -> bool {
        if let Ok(k) = ev.clone().try_cast::<InputEventKey>() {
            if k.is_pressed() && self.view.is_some() {
                self.key(&k);
            }
            return true;
        }
        if let Ok(m) = ev.clone().try_cast::<InputEventJoypadMotion>() {
            let axis = m.get_axis().ord();
            let v = m.get_axis_value();
            let Some(was) = usize::try_from(axis)
                .ok()
                .and_then(|a| self.axes.get_mut(a))
            else {
                return true;
            };
            let now = match v {
                v if v > 0.6 => 1,
                v if v < -0.6 => -1,
                v if v.abs() < 0.4 => 0,
                _ => *was,
            };
            if std::mem::replace(was, now) != now {
                let axis = axis as u8;
                match axis {
                    pad::LX | pad::RX => self.push(now, 0),
                    pad::LY | pad::RY => self.push(0, now),
                    _ if now > 0 => self.button(Bind::axis(axis, true)),
                    _ => {}
                }
            }
            return true;
        }
        let Ok(b) = ev.clone().try_cast::<InputEventJoypadButton>() else {
            return false;
        };
        let (x, y) = match b.get_button_index() {
            JoyButton::DPAD_LEFT => (-1, 0),
            JoyButton::DPAD_RIGHT => (1, 0),
            JoyButton::DPAD_UP => (0, -1),
            JoyButton::DPAD_DOWN => (0, 1),
            other => {
                if b.is_pressed() {
                    self.button(Bind::button(other.ord() as u8));
                }
                return true;
            }
        };
        if b.is_pressed() {
            self.push(x, y);
        } else {
            self.repeat = None;
        }
        true
    }

    fn push(&mut self, x: i32, y: i32) {
        self.repeat = None;
        if (x, y) != (0, 0) && self.view.is_some() {
            self.repeat = Some((x, y, REPEAT.0));
            self.nav(Nav::Step(x, y), None);
        }
    }

    fn button(&mut self, b: Bind) {
        let nav = match (Self::half(), b) {
            (Some(Layout::LeftPad), Bind::Button { index }) => match index {
                pad::LB => Nav::Press,
                pad::LSTICK => Nav::Key(Cell::Done),
                pad::BACK => Nav::Key(Cell::Cancel),
                _ => return,
            },
            (Some(Layout::LeftPad), Bind::Axis { axis: pad::LT, .. }) => Nav::Key(Cell::Delete),
            (_, Bind::Button { index }) => match index {
                pad::A => Nav::Press,
                pad::B => Nav::Key(Cell::Cancel),
                pad::X => Nav::Key(Cell::Delete),
                pad::Y => Nav::Key(Cell::Space),
                pad::LB => Nav::Key(Cell::Left),
                pad::RB => Nav::Key(Cell::Right),
                pad::START => Nav::Key(Cell::Done),
                _ => return,
            },
            (_, Bind::Axis { axis: pad::LT, .. }) => Nav::Key(Cell::Shift),
            (_, Bind::Axis { axis: pad::RT, .. }) => Nav::Key(Cell::Page),
            _ => return,
        };
        self.nav(nav, Some(b));
    }

    fn key(&mut self, k: &Gd<InputEventKey>) {
        let code = match k.get_physical_keycode() {
            Key::NONE => k.get_keycode(),
            c => c,
        };
        let by = Some(Bind::key(code.ord() as u32));
        let typed = std::mem::take(&mut self.typed);
        let nav = match code {
            Key::LEFT => Nav::Step(-1, 0),
            Key::RIGHT => Nav::Step(1, 0),
            Key::UP => Nav::Step(0, -1),
            Key::DOWN => Nav::Step(0, 1),
            Key::ESCAPE if !k.is_echo() => Nav::Key(Cell::Cancel),
            Key::ENTER | Key::KP_ENTER if !k.is_echo() => {
                if typed {
                    Nav::Key(Cell::Done)
                } else {
                    Nav::Press
                }
            }
            Key::BACKSPACE => {
                self.typed = typed;
                Nav::Key(Cell::Delete)
            }
            _ => {
                let c = char::from_u32(k.get_unicode()).filter(|c| *c >= ' ');
                let Some(c) = c else { return };
                self.typed = true;
                Nav::Key(Cell::Char(c))
            }
        };
        self.nav(nav, by);
    }
}

/// What Read aloud calls a key: this keyboard has a cursor of its own, not the focus.
fn cell_name(c: Cell) -> String {
    match c {
        Cell::Char(c) => return char_name(c),
        Cell::Shift => "capital letters",
        Cell::Page => "signs or letters",
        Cell::Left => "cursor left",
        Cell::Right => "cursor right",
        Cell::Space => "space",
        Cell::Delete => "delete",
        Cell::Done => "done",
        _ => "cancel",
    }
    .to_owned()
}

pub fn install(parent: &mut Gd<Node>) {
    let mut k = OnScreenKeyboard::new_alloc();
    k.set_name("Osk");
    parent.add_child(&k);
}
