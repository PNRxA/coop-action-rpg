//! Playable instruments: the rules, engine-free. What each instrument is and where it comes
//! from (`catalog`), which button is which note (`scale`), the clock and the beat everyone in a
//! zone shares (`beat`), sending notes and playing others' in time (`wire`), written tunes and
//! the guide through them (`tunes`), what a character keeps (`save`).
//!
//! Play: `nodes/game/music.rs`; voices `nodes/music_voices.rs`; keys `nodes/music_input.rs`.
//! Design and numbers: docs/INSTRUMENTS.md.

pub mod beat;
pub mod catalog;
pub mod save;
pub mod scale;
pub mod tunes;
pub mod wire;

pub use catalog::Instrument;
pub use save::{MusicSave, OwnTune};
pub use scale::Mode;
