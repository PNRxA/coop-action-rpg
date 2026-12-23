//! The keys of an instrument in hand.
//!
//! While it is active this node hears every key and button first and turns the bound ones into
//! notes on the spot: the sound starts inside the input event, not at the next tick. The game polls
//! its actions all over, so the input map is blank meanwhile (`prefs::blank_input`, as for the
//! developer tools). What was played ([`Stroke`]) and asked for ([`Act`]) is drained once a tick by
//! `game/music.rs`.

use godot::classes::notify::NodeNotification;
use godot::classes::{INode, InputEvent};
use godot::prelude::*;

use super::music_voices::{self, Who};
use super::{hands, now_secs, prefs};
use crate::logic::bindings::{Bind, Device, keys, pad};
use crate::logic::music::scale::{self, Button, Latch, Shift};
use crate::logic::music::wire::Stroke;
use crate::logic::music::{Instrument, Mode};

/// Something other than a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    PutAway,
    Scale,
    Beat,
    Book,
    Record,
    Chat,
}

/// What a bound input does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Note(Button),
    Sharp,
    Octave(i8),
    Act(Act),
}

impl Does {
    /// What it does to the notes while held.
    fn shift(self) -> Shift {
        Shift {
            sharp: self == Does::Sharp,
            octave: match self {
                Does::Octave(o) => o,
                _ => 0,
            },
        }
    }
}

/// A held modifier (or button of an [`Act`], which would report itself again).
struct Mod {
    bind: Bind,
    does: Does,
    since: f64,
    /// Notes played before it.
    before: u32,
}

fn does(action: &str) -> Option<Does> {
    let num = |p: &str| action.strip_prefix(p)?.parse::<u8>().ok()?.checked_sub(1);
    if let Some(n) = num("note_pad_") {
        return Some(Does::Note(Button::Pad(n)));
    }
    if let Some(n) = num("note_") {
        return Some(Does::Note(Button::Key(n)));
    }
    Some(match action {
        "music_sharp" => Does::Sharp,
        "music_down" => Does::Octave(-1),
        "music_up" => Does::Octave(1),
        "music_scale" => Does::Act(Act::Scale),
        "music_beat" => Does::Act(Act::Beat),
        "music_book" => Does::Act(Act::Book),
        "music_record" => Does::Act(Act::Record),
        _ => return None,
    })
}

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct MusicInput {
    base: Base<Node>,
    /// The instrument whose keys these are; `None`: the game has its input.
    inst: Option<Instrument>,
    pub mode: Mode,
    /// Bound inputs, and the prompts' epoch they were read at.
    binds: Vec<(Bind, Does)>,
    epoch: u32,
    /// Held inputs and the note each started.
    down: Vec<(Bind, u8)>,
    mods: Vec<Mod>,
    /// What taps left on (Settings -> Access -> Ability modifier: tap).
    latch: Latch,
    /// Notes played with these keys.
    played: u32,
    /// The input that put it away.
    away_by: Option<Bind>,
    strokes: Vec<Stroke>,
    acts: Vec<Act>,
    /// The developer tools are over it: they keep the input map blank themselves.
    aside: bool,
    /// Put away, but the key that did it is still down (its echoes must not open the pause menu).
    closing: Option<Bind>,
}

#[godot_api]
impl INode for MusicInput {
    fn ready(&mut self) {
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
    }

    fn input(&mut self, ev: Gd<InputEvent>) {
        if self.closing.is_some() {
            self.handled();
            return;
        }
        let Some(inst) = self.inst else { return };
        if self.aside || prefs::capture_guard() {
            return;
        }
        let Some((bind, pressed)) = prefs::bind_event(&ev) else {
            // (An echo of one of ours.)
            return;
        };
        if self.press(inst, bind, pressed) {
            prefs::note_device(&ev);
            self.handled();
        }
    }

    fn process(&mut self, _dt: f64) {
        if let Some(b) = self.closing
            && !hands::is_down(b)
        {
            self.closing = None;
            prefs::restore_input();
        }
    }

    fn on_notification(&mut self, what: NodeNotification) {
        // Releases go to another window from now on.
        if matches!(
            what,
            NodeNotification::WM_WINDOW_FOCUS_OUT | NodeNotification::APPLICATION_FOCUS_OUT
        ) {
            self.let_go();
        }
    }

    fn exit_tree(&mut self) {
        let had = self.inst.take().is_some() && !self.aside;
        if had || self.closing.take().is_some() {
            prefs::restore_input();
        }
    }
}

impl MusicInput {
    fn handled(&self) {
        if let Some(mut vp) = self.base().get_viewport() {
            vp.set_input_as_handled();
        }
    }

    /// The keys are this instrument's from now on.
    pub fn begin(&mut self, inst: Instrument, mode: Mode) {
        self.let_go();
        self.inst = Some(inst);
        self.mode = mode;
        self.closing = None;
        self.aside = false;
        self.epoch = prefs::epoch().wrapping_sub(1);
        prefs::blank_input();
    }

    /// The game gets its input back (once `after`, the key that ended it, is up).
    pub fn end(&mut self, after: Option<Bind>) {
        self.let_go();
        if after.is_some() {
            self.latch = Latch::default();
        }
        if self.inst.take().is_none() || std::mem::take(&mut self.aside) {
            return;
        }
        let by = self.away_by.take();
        self.closing = by.or(after).filter(|b| hands::is_down(*b));
        if self.closing.is_none() {
            prefs::restore_input();
        }
    }

    /// Out of the developer tools' way: they have the input now, blank map and all.
    pub fn step_aside(&mut self) {
        if !std::mem::replace(&mut self.aside, true) {
            self.let_go();
        }
    }

    pub fn active(&self) -> bool {
        self.inst.is_some()
    }

    /// Whatever is held is let go of.
    pub fn let_go(&mut self) {
        let at = now_secs();
        for (_, note) in std::mem::take(&mut self.down) {
            music_voices::end(Who::Me, note);
            self.strokes.push(Stroke {
                at,
                note,
                on: false,
            });
        }
        self.mods.clear();
    }

    pub fn drain(&mut self) -> (Vec<Stroke>, Vec<Act>) {
        (
            std::mem::take(&mut self.strokes),
            std::mem::take(&mut self.acts),
        )
    }

    /// Notes held now (the strip lights their keys).
    pub fn held(&self) -> Vec<u8> {
        self.down.iter().map(|d| d.1).collect()
    }

    pub fn shift(&self) -> Shift {
        if prefs::ability_mod_toggle() {
            return self.latch.shift();
        }
        Shift {
            sharp: self.mods.iter().any(|m| m.does == Does::Sharp),
            octave: self.mods.iter().map(|m| m.does.shift().octave).sum(),
        }
    }

    /// The input that puts it away (the pause menu's).
    pub fn away(gamepad: bool) -> Bind {
        prefs::music_away(if gamepad {
            Device::Gamepad
        } else {
            Device::Keyboard
        })
    }

    /// One input went down or up. True if it is ours.
    fn press(&mut self, inst: Instrument, bind: Bind, pressed: bool) -> bool {
        if self.epoch != prefs::epoch() {
            self.epoch = prefs::epoch();
            self.binds = prefs::music_binds()
                .into_iter()
                .filter_map(|(b, a)| Some((b, does(a)?)))
                .collect();
        }
        if !pressed {
            // (An axis at rest ends either direction.)
            let same = |b: Bind| match (b, bind) {
                (Bind::Axis { axis: a, .. }, Bind::Axis { axis: b, .. }) => a == b,
                _ => b == bind,
            };
            let (played, now) = (self.played, now_secs());
            for m in self.mods.iter().filter(|m| same(m.bind)) {
                let notes = played != m.before;
                self.latch.release(m.does.shift(), now - m.since, notes);
            }
            self.mods.retain(|m| !same(m.bind));
            let Some(i) = self.down.iter().position(|d| same(d.0)) else {
                return false;
            };
            let (_, note) = self.down.remove(i);
            // (Another key may hold the same note.)
            if !self.down.iter().any(|d| d.1 == note) {
                music_voices::end(Who::Me, note);
                self.strokes.push(Stroke {
                    at: now_secs(),
                    note,
                    on: false,
                });
            }
            return true;
        }
        let fixed = [Bind::key(keys::ESCAPE), Bind::button(pad::START)];
        if fixed.contains(&bind) || [Self::away(false), Self::away(true)].contains(&bind) {
            self.away_by = Some(bind);
            self.acts.push(Act::PutAway);
            return true;
        }
        let Some(does) = self.binds.iter().find(|b| b.0 == bind).map(|b| b.1) else {
            // Chat keeps its own key.
            if prefs::get()
                .controls
                .get("chat")
                .is_some_and(|c| c.all().any(|b| b == bind))
            {
                self.acts.push(Act::Chat);
                return true;
            }
            return false;
        };
        match does {
            Does::Note(b) => {
                if self.down.iter().any(|d| d.0 == bind) {
                    return true;
                }
                let note = scale::note(inst, self.mode, b, self.shift());
                music_voices::start(Who::Me, inst, note, None);
                self.strokes.push(Stroke {
                    at: now_secs(),
                    note,
                    on: true,
                });
                self.down.push((bind, note));
                self.played += 1;
            }
            // (A trigger or a stick reports itself many times on its way down.)
            _ if self.mods.iter().any(|m| m.bind == bind) => {}
            _ => {
                self.mods.push(Mod {
                    bind,
                    does,
                    since: now_secs(),
                    before: self.played,
                });
                match does {
                    Does::Act(a) => self.acts.push(a),
                    _ if prefs::ability_mod_toggle() => self.latch.press(does.shift()),
                    _ => {}
                }
            }
        }
        true
    }
}
