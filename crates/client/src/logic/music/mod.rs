//! Playable instruments: the rules, engine-free. What each instrument is and where it comes
//! from (`catalog`), which button is which note (`scale`), who plays here (`band`), the clock and the beat everyone in a
//! zone shares (`beat`), sending notes and playing others' in time (`wire`), written tunes and
//! the guide through them (`tunes`), what a character keeps (`save`).
//!
//! Play: `nodes/game/music.rs`; voices `nodes/music_voices.rs`; keys `nodes/music_input.rs`.
//! Design and numbers: docs/INSTRUMENTS.md.

pub mod band;
pub mod beat;
pub mod catalog;
pub mod save;
pub mod scale;
pub mod tunes;
pub mod wire;

pub use catalog::Instrument;
pub use save::{MusicSave, OwnTune};
pub use scale::Mode;

/// The machine's clock (Unix ms) at local second `at`, when it is `now` (timing logs of tests).
pub fn music_unix_ms(at: f64, now: f64) -> f64 {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0);
    unix + (at - now) * 1000.0
}
