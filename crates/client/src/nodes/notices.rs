//! The notice log: one line for everything the game says to the player on screen, with the game
//! time it came up, so a run can be read back minute by minute (`--notice-log`, always on with
//! `--pilot-story`; `scripts/first_hour_report.py`, docs/FIRST_HOUR.md). A test tool: silent
//! without the flag. Every notice is also read aloud from here (`nodes/speech.rs`).
//!
//! `[notice] <seconds> <kind> | <text>`; kinds: `tip` (a hint card), `banner` (new quest / quest
//! complete), `boss` (the big centred line), `toast` (a level-up), `msg` (a game message in the
//! feed), `feed` (loot and rewards in the feed), `zone` (a zone's name), `tracker` (the quest
//! tracker's text changed; not a notice, but what the player is asked to do).

use std::cell::Cell;

use godot::classes::{Engine, Os};
use godot::obj::Singleton;

thread_local! {
    static ON: Cell<Option<bool>> = const { Cell::new(None) };
}

fn on() -> bool {
    ON.with(|c| match c.get() {
        Some(v) => v,
        None => {
            let v = Os::singleton()
                .get_cmdline_user_args()
                .as_slice()
                .iter()
                .any(|a| {
                    let a = a.to_string();
                    a == "--notice-log" || a.starts_with("--pilot-story")
                });
            c.set(Some(v));
            v
        }
    })
}

/// Game seconds since the start (physics ticks, so the same at any `--fixed-fps` speed).
pub fn clock() -> f64 {
    let e = Engine::singleton();
    e.get_physics_frames() as f64 / f64::from(e.get_physics_ticks_per_second().max(1))
}

/// How long something to read stays that is on screen for `secs` by default: Settings -> Access ->
/// Messages stay. Everything that goes by itself takes its time from here.
pub fn secs(secs: f32) -> f32 {
    secs * super::prefs::notice_time()
}

thread_local! {
    /// Join codes seen on screen: whoever has one gets in, and logs are passed around.
    static SECRETS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// From now on `code` is in no log ([`masked`]).
pub fn keep_secret(code: &str) {
    SECRETS.with_borrow_mut(|s| {
        if !code.is_empty() && !s.iter().any(|c| c == code) {
            s.push(code.to_owned());
        }
    });
}

/// `text` as a log may have it.
pub fn masked(text: &str) -> String {
    SECRETS.with_borrow(|s| {
        s.iter().fold(text.to_owned(), |t, code| {
            t.replace(code.as_str(), crate::logic::online::HIDDEN_CODE)
        })
    })
}

/// `text` came up on screen as a `kind` (see the module's head).
pub fn log(kind: &str, text: &str) {
    super::speech::notice(kind, text);
    if on() && !text.is_empty() {
        godot::global::godot_print!(
            "[notice] {:.1} {kind} | {}",
            clock(),
            masked(text).replace('\n', " / ")
        );
    }
}
