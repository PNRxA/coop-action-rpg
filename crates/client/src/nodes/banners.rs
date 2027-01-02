//! The one queue of the big banners in the middle of the screen (`logic::banners`): each place says
//! what it has to show here, and asks every tick whether it is its turn.

use std::cell::RefCell;

use godot::classes::Label;
use godot::prelude::*;

use super::notices::secs;
use crate::logic::banners::{Banner, Place, Turn, Turns};

/// A banner with another one waiting goes after this long.
const SHORT: f32 = 2.2;

thread_local! {
    static TURNS: RefCell<Turns> = RefCell::default();
}

/// `place` has something to show, as soon as it is its turn.
pub fn say(place: Place, title: &str, sub: &str, for_secs: f32) {
    let b = Banner {
        place,
        title: title.to_owned(),
        sub: sub.to_owned(),
        secs: secs(for_secs),
        again: false,
    };
    TURNS.with_borrow_mut(|t| t.say(b, secs(SHORT)));
}

/// What `place` shows or wants to show is out of date.
pub fn forget(place: Place) {
    TURNS.with_borrow_mut(|t| t.forget(place));
}

/// Nothing shows or waits any more (another session, a picture).
pub fn hush() {
    TURNS.with_borrow_mut(|t| *t = Turns::default());
}

/// One tick of `place`, whose layer is `visible`: fades and hides its `labels`, and returns what
/// they have to show from now on.
pub fn tick(place: Place, labels: &mut [&mut Gd<Label>], dt: f32, visible: bool) -> Option<Banner> {
    let turn = TURNS.with_borrow_mut(|t| t.step(place, dt, visible, secs(SHORT)));
    let (a, new) = match turn {
        Turn::Off => {
            for l in labels {
                if l.is_visible() {
                    l.set_visible(false);
                }
            }
            return None;
        }
        Turn::Stays(a) => (a, None),
        Turn::New(b) => (b.secs.min(1.0), Some(b)),
    };
    for l in labels {
        l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
    }
    new
}
