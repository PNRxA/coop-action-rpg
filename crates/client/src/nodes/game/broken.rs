//! What happens when the game's own code panics in the middle of a session. The engine goes on
//! after it, but the session was in the hands of the code that fell over, and went with it: no
//! character saved, no menu, only what was last drawn.
//!
//! - In a message from the network: that message is skipped and the game goes on. Somebody else sent
//!   it, and could send it to everybody.
//! - In the rest of a tick, or in one message after another: the session ends as if the player had
//!   quit it, saved, with a sentence on the menu.
//!
//! (gdext's own hook has printed where it was by then.)
//!
//! Test hook: `--test-panic=SECS[,SECS[,SECS]]`: a message that comes after that long panics; so does the
//! tick then.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use godot::prelude::*;

use super::{Game, Session};
use crate::net::NetEvent;

/// So many messages of one session may fall over; then something is wrong with the session.
const MOST_SKIPPED: u32 = 20;

/// `f`, unless it panics. (What it was changing stays as it was at that moment. A session is used on
/// or ended with that, as gdext itself does with the game.)
fn contained<R>(f: impl FnOnce() -> R) -> Option<R> {
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// Which part of the test hook is due.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Message,
    Tick,
    /// Photo mode's keys, once it is open.
    Photo,
}

thread_local! {
    /// When each part panics; it does so once.
    static TEST: RefCell<Option<Vec<(Part, f32)>>> = const { RefCell::new(None) };
}

pub(super) fn test_panic(part: Part, now: f32) {
    let due = TEST.with_borrow_mut(|t| {
        let left = t.get_or_insert_with(|| {
            let arg = crate::nodes::arg_value("--test-panic").unwrap_or_default();
            let secs = arg.split(',').map(|x| x.parse().ok());
            let parts = [Part::Message, Part::Tick, Part::Photo]
                .into_iter()
                .zip(secs);
            parts.filter_map(|(p, t)| Some((p, t?))).collect()
        });
        let i = left.iter().position(|(p, at)| *p == part && now >= *at);
        i.map(|i| left.remove(i)).is_some()
    });
    assert!(!due, "--test-panic");
}

impl Game {
    /// [`Self::handle_net`], and on with the next one if it panics.
    pub(super) fn handle_net_safely(&mut self, s: &mut Session, ev: NetEvent, now: f64) {
        let ok = contained(|| {
            if matches!(ev, NetEvent::Message(_)) {
                test_panic(Part::Message, s.time);
            }
            self.handle_net(s, ev, now);
        });
        if ok.is_none() {
            s.skipped += 1;
            godot_warn!("[net] a message stopped the game: skipped ({})", s.skipped);
            assert!(s.skipped <= MOST_SKIPPED, "too many messages like that");
        }
    }

    /// The session's part of a tick: whether it goes on. `None`: it can't.
    pub(super) fn tick_safely(
        &mut self,
        s: &mut Session,
        f: impl FnOnce(&mut Self, &mut Session) -> bool,
    ) -> Option<bool> {
        contained(|| {
            test_panic(Part::Tick, s.time);
            f(self, s)
        })
    }

    /// Ends a session that can't go on, as far as it lets us.
    pub(super) fn session_broke(&mut self, s: Session) {
        godot_warn!("[game] the session can't go on: saving, back to the menu");
        let failed = s.trip().map(super::online::Failed::at);
        contained(|| self.save_character());
        let mut world = s.world_root.clone();
        if contained(|| self.end_session(s)).is_none() && world.is_instance_valid() {
            world.queue_free();
        }
        self.reconnect = None;
        self.net_refusal = None;
        self.join_failed(
            "Something went wrong in the game, and it had to stop. Your character is saved".into(),
            failed,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_ends_where_it_is_contained() {
        let mut done = 0;
        assert_eq!(contained(|| done += 1), Some(()));
        let n: Option<u8> = contained(|| {
            done += 1;
            // (What brought it up: a foe at a place that is no number.)
            let r = std::hint::black_box(f32::NAN);
            1.0f32.clamp(r, r) as u8
        });
        assert_eq!((n, done), (None, 2));
    }
}
