//! Which button is which note.
//!
//! A keyboard has three rows of seven keys, one octave a row; a gamepad has eight buttons (the
//! D-pad and the four face buttons) and the triggers move them an octave down or up. In the easy
//! scale the buttons walk the pentatonic of C (C D E G A), in which any two notes sound well
//! together, whoever plays them; the full scale has all seven white notes and a sharp button for
//! the five others. A note is a number of semitones above the instrument's lowest C.

use super::Instrument;

/// Keys of a keyboard row.
pub const ROW: u8 = 7;
/// Note keys on a keyboard (`note_1` .. `note_21`).
pub const KEYS: u8 = 3 * ROW;
/// Note buttons of a gamepad (`note_pad_1` .. `note_pad_8`).
pub const PADS: u8 = 8;
/// One more than the highest note any button makes (and the highest a message may carry).
pub const NOTES: u8 = 42;

const PENTATONIC: [u8; 5] = [0, 2, 4, 7, 9];
const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Five notes an octave, none of which clash.
    #[default]
    Easy,
    /// All twelve.
    Full,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Easy => "Easy scale",
            Mode::Full => "Full scale",
        }
    }
    pub fn other(self) -> Self {
        match self {
            Mode::Easy => Mode::Full,
            Mode::Full => Mode::Easy,
        }
    }
    fn steps(self) -> &'static [u8] {
        match self {
            Mode::Easy => &PENTATONIC,
            Mode::Full => &MAJOR,
        }
    }
}

/// A note button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// 0..21: left to right, the lowest row first.
    Key(u8),
    /// 0..8, low to high.
    Pad(u8),
}

/// What else is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shift {
    pub sharp: bool,
    /// Gamepad: an octave down (-1) or up (1).
    pub octave: i8,
}

/// The note of `button` (semitones above the lowest C; drum: `row * 7 + stroke`).
pub fn note(inst: Instrument, mode: Mode, button: Button, shift: Shift) -> u8 {
    let up = shift.octave.clamp(-1, 1);
    if inst == Instrument::Drum {
        // Seven strokes; the rows (or triggers) are soft, plain and strong.
        return match button {
            Button::Key(k) => k.min(KEYS - 1),
            Button::Pad(p) => (1 + up) as u8 * ROW + p % ROW,
        };
    }
    let steps = mode.steps();
    let n = steps.len() as u8;
    let step = match button {
        Button::Key(k) => {
            let k = k.min(KEYS - 1);
            k / ROW * n + k % ROW
        }
        Button::Pad(p) => (1 + up) as u8 * n + p.min(PADS - 1),
    };
    let sharp = u8::from(shift.sharp && mode == Mode::Full);
    step / n * 12 + steps[usize::from(step % n)] + sharp
}

/// `C`, `F#`; a drum's stroke.
pub fn note_name(inst: Instrument, note: u8) -> &'static str {
    if inst == Instrument::Drum {
        return DRUM_STROKES[usize::from(note % ROW)];
    }
    NAMES[usize::from(note % 12)]
}

pub const DRUM_STROKES: [&str; 7] = ["Boom", "Tone", "Low", "Slap", "Rim", "Jingle", "Roll"];

/// The octave a note is in, 0..=3 (colours, the height of notes in the air).
pub fn octave(note: u8) -> u8 {
    note / 12
}

/// How loud a note is struck (dB): only the drum's rows differ.
pub fn level_db(inst: Instrument, note: u8) -> f32 {
    if inst != Instrument::Drum {
        return 0.0;
    }
    match note / ROW {
        0 => -9.0,
        1 => -4.0,
        _ => 0.0,
    }
}

/// The button of `note`, for the guide: the plainest one (no sharp unless it takes one).
pub fn button_for(inst: Instrument, mode: Mode, pad: bool, want: u8) -> Option<(Button, Shift)> {
    let shifts = [
        (false, 0),
        (false, 1),
        (false, -1),
        (true, 0),
        (true, 1),
        (true, -1),
    ];
    shifts.iter().find_map(|&(sharp, octave)| {
        let shift = Shift { sharp, octave };
        if pad {
            (0..PADS)
                .map(Button::Pad)
                .find(|b| note(inst, mode, *b, shift) == want)
        } else if octave != 0 {
            None
        } else {
            (0..KEYS)
                .map(Button::Key)
                .find(|b| note(inst, mode, *b, shift) == want)
        }
        .map(|b| (b, shift))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(mode: Mode, pad: bool) -> Vec<u8> {
        let mut v = Vec::new();
        for sharp in [false, true] {
            for octave in if pad { vec![-1, 0, 1] } else { vec![0] } {
                for b in 0..if pad { PADS } else { KEYS } {
                    let b = if pad { Button::Pad(b) } else { Button::Key(b) };
                    v.push(note(Instrument::Lute, mode, b, Shift { sharp, octave }));
                }
            }
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    #[test]
    fn the_easy_scale_has_no_clash() {
        for pad in [false, true] {
            for n in all(Mode::Easy, pad) {
                assert!(PENTATONIC.contains(&(n % 12)), "{n}");
            }
        }
    }

    #[test]
    fn the_full_scale_is_chromatic_and_both_devices_reach_far() {
        for pad in [false, true] {
            let full = all(Mode::Full, pad);
            for n in 0..36 {
                assert!(full.contains(&n), "note {n} pad={pad}");
            }
            let easy = all(Mode::Easy, pad);
            // (An octave and a half is the least asked for.)
            assert!(easy.last().unwrap() - easy[0] >= 36, "pad={pad}");
            assert!(full.iter().chain(&easy).all(|n| *n < NOTES));
        }
    }

    #[test]
    fn every_row_starts_an_octave_and_goes_up() {
        for mode in [Mode::Easy, Mode::Full] {
            for row in 0..3 {
                let at = |k| {
                    note(
                        Instrument::Lute,
                        mode,
                        Button::Key(row * ROW + k),
                        Shift::default(),
                    )
                };
                assert_eq!(at(0), row * 12);
                assert!((1..ROW).all(|k| at(k) > at(k - 1)));
            }
        }
    }

    #[test]
    fn a_drum_has_seven_strokes_at_three_strengths() {
        let k = |k| {
            note(
                Instrument::Drum,
                Mode::Easy,
                Button::Key(k),
                Shift::default(),
            )
        };
        assert_eq!((k(0), k(7), k(20)), (0, 7, 20));
        let p = |b, octave| {
            let s = Shift {
                sharp: true,
                octave,
            };
            note(Instrument::Drum, Mode::Full, Button::Pad(b), s)
        };
        assert_eq!((p(0, 0), p(7, 0), p(1, -1), p(6, 1)), (7, 7, 1, 20));
        assert!(level_db(Instrument::Drum, 0) < level_db(Instrument::Drum, 14));
    }

    #[test]
    fn the_guide_finds_a_button_for_every_note_of_the_scale() {
        for pad in [false, true] {
            for mode in [Mode::Easy, Mode::Full] {
                for want in all(mode, pad) {
                    let (b, s) = button_for(Instrument::Fiddle, mode, pad, want).unwrap();
                    assert_eq!(note(Instrument::Fiddle, mode, b, s), want);
                }
            }
        }
        // Every easy note is a plain key in the full scale too.
        for n in all(Mode::Easy, false).into_iter().filter(|n| *n < 36) {
            let (_, s) = button_for(Instrument::Lute, Mode::Full, false, n).unwrap();
            assert_eq!(s, Shift::default());
        }
    }
}
