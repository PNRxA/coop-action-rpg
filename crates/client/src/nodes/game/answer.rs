//! The buttons of a card that comes up in the middle of play (an invitation to trade, a duel), and
//! the keys that answer it: `logic/answer.rs` has the rule. The mouse just clicks.

use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{Button, ColorRect, HBoxContainer, Input};
use godot::prelude::*;

use super::coop::hint_line;
use super::{Game, Session};
use crate::logic::answer::{Answer, Hands};
use crate::logic::bindings::ACTIONS;
use crate::nodes::{prefs, theme};

/// Slower than this counts as standing (somebody may run on after a tap).
const STILL_SPEED: f32 = 5.0;

/// The state of a card's keys, and its two buttons while it is up.
#[derive(Default)]
pub(super) struct CardKeys {
    answer: Answer,
    /// What shows how far yes and no are.
    fills: Option<[Gd<ColorRect>; 2]>,
    /// What the card says of its keys now: built anew when that changes.
    says: (bool, Option<bool>),
    /// UI tour: a hold half-way.
    pub(super) posed: Option<f32>,
}

fn taps() -> bool {
    prefs::revive_toggle()
}

/// The hands as they are; `shown`: the card is on screen and nothing else has the keys.
fn hands(s: &Session, shown: bool) -> Hands {
    let i = Input::singleton();
    let bit = |id: &str| {
        let n = ACTIONS.iter().position(|a| a.id == id);
        n.map_or(0, |n| 1u128 << n)
    };
    let down = ACTIONS
        .iter()
        .enumerate()
        .filter(|(_, a)| i.is_action_pressed(a.id))
        .fold(0, |m, (n, _)| m | 1u128 << n);
    let p = s.player.bind();
    // (The left mouse button and the right stick are no actions: the weapon is up.)
    let aims = s.ranged.aiming() || s.magic.aiming();
    Hands {
        shown,
        still: p.on_floor() && p.velocity().x.abs() <= STILL_SPEED && !aims,
        down,
        yes: bit("jump"),
        no: bit("dash"),
        taps: taps(),
    }
}

impl CardKeys {
    /// The card is gone, or another one came.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// One tick. What was answered, and whether the card has to be built anew.
    pub(super) fn tick(&mut self, s: &Session, shown: bool, dt: f32) -> (Option<bool>, bool) {
        let got = self.answer.tick(dt, &hands(s, shown));
        self.paint();
        let says = (self.answer.ready(), self.answer.again());
        (got, std::mem::replace(&mut self.says, says) != says)
    }

    fn paint(&mut self) {
        let now = match self.posed {
            Some(f) => Some((true, f)),
            None => self.answer.fill(taps()),
        };
        for (i, f) in self.fills.iter_mut().flatten().enumerate() {
            if !f.is_instance_valid() {
                continue;
            }
            let on = now.filter(|(yes, _)| *yes == (i == 0));
            f.set_anchor(godot::builtin::Side::RIGHT, on.map_or(0.0, |(_, f)| f));
        }
    }

    pub(super) fn ready(&self) -> bool {
        self.answer.ready()
    }

    /// The line about the keys. `yes`, `no`: what they do.
    pub(super) fn hint(&self, yes: &str, no: &str) -> String {
        if let Some(y) = self.answer.again() {
            let part = if y { ("jump", yes) } else { ("dash", no) };
            format!("Once more: {}", hint_line(&[part]))
        } else if self.answer.ready() || self.posed.is_some() {
            let how = if taps() { "Tap twice" } else { "Hold" };
            format!("{how} {}", hint_line(&[("jump", yes), ("dash", no)]))
        } else {
            "Stand still to answer".to_owned()
        }
    }

    /// The row with the two buttons; a click calls `press` with the answer.
    pub(super) fn buttons(
        &mut self,
        game: &Gd<Game>,
        words: [&str; 2],
        press: fn(&mut Game, bool),
    ) -> Gd<HBoxContainer> {
        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 4);
        let fills = [0, 1].map(|i| {
            let mut b = Button::new_alloc();
            b.set_text(words[i]);
            // With the focus here, Space would press it in mid-jump.
            b.set_focus_mode(FocusMode::NONE);
            b.set_h_size_flags(SizeFlags::EXPAND_FILL);
            b.signals()
                .pressed()
                .connect_other(game, move |g: &mut Game| press(g, i == 0));
            let mut f = ColorRect::new_alloc();
            // (A veil that leaves the word readable, and a solid bar at the foot.)
            f.set_color(theme::alpha(theme::COL_ACCENT, 0.2));
            let mut bar = ColorRect::new_alloc();
            bar.set_color(theme::COL_ACCENT);
            bar.set_mouse_filter(MouseFilter::IGNORE);
            bar.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
            bar.set_offset(godot::builtin::Side::TOP, -3.0);
            f.add_child(&bar);
            f.set_mouse_filter(MouseFilter::IGNORE);
            f.set_anchors_preset(LayoutPreset::FULL_RECT);
            f.set_anchor(godot::builtin::Side::RIGHT, 0.0);
            b.add_child(&f);
            row.add_child(&b);
            f
        });
        self.fills = Some(fills);
        self.paint();
        row
    }
}
