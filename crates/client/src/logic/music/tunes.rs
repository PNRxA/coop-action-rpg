//! Written tunes (`godot/data/tunes.json`) and the guide through one: which note comes next, and
//! how much of it was played.
//!
//! Without a beat the guide waits: it stays on a note until it is played. To the zone's beat the
//! tune runs with the bars and goes round and round, so anybody can join in anywhere. Every tune
//! is written as a round at one bar, which is how far behind others hear you.

use std::sync::OnceLock;

use serde::Deserialize;

use super::beat::{BAR, beat_ms};
use super::scale::Mode;
use super::{Instrument, scale};

#[derive(Debug, Clone, Deserialize)]
pub struct Tune {
    pub id: String,
    pub name: String,
    pub line: String,
    pub bpm: u16,
    pub bars: u32,
    /// 1 easy to 3 lively.
    pub level: u8,
    notes: Vec<(f64, f64, u8)>,
}

/// One written note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Written {
    /// Beats from the start, and how long.
    pub beat: f64,
    pub len: f64,
    /// Semitones above the instrument's lowest C.
    pub note: u8,
}

#[derive(Debug, Deserialize)]
struct File {
    tunes: Vec<Tune>,
}

pub const TUNES_EMBEDDED: &str = include_str!("../../../../../godot/data/tunes.json");

pub fn tunes() -> &'static [Tune] {
    static T: OnceLock<Vec<Tune>> = OnceLock::new();
    T.get_or_init(|| {
        serde_json::from_str::<File>(TUNES_EMBEDDED)
            .expect("tunes")
            .tunes
    })
}

/// A tune's number on the wire: its place in the file plus one (append only).
pub fn num(id: &str) -> u16 {
    tunes()
        .iter()
        .position(|t| t.id == id)
        .map_or(0, |i| i as u16 + 1)
}

pub fn by_num(n: u16) -> Option<&'static Tune> {
    tunes().get(usize::from(n).checked_sub(1)?)
}

pub fn by_id(id: &str) -> Option<&'static Tune> {
    tunes().iter().find(|t| t.id == id)
}

impl Tune {
    pub fn len(&self) -> usize {
        self.notes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }
    pub fn beats(&self) -> f64 {
        f64::from(self.bars * BAR)
    }
    /// Beats of one round to the beat: a bar of rest comes after the last note, in which others hear
    /// it.
    pub fn round(&self) -> f64 {
        self.beats() + f64::from(BAR)
    }
    pub fn note(&self, i: usize) -> Written {
        let (beat, len, step) = self.notes[i];
        let note = scale::note(
            Instrument::Lute,
            Mode::Easy,
            // Steps of the easy scale, five to a row.
            scale::Button::Key(step / 5 * scale::ROW + step % 5),
            scale::Shift::default(),
        );
        // (Step 15 and up lie beyond the third row's octave.)
        let note = if step >= 15 {
            36 + [0, 2, 4, 7, 9][usize::from(step - 15).min(4)]
        } else {
            note
        };
        Written { beat, len, note }
    }
    /// Seconds one time through takes at its own tempo.
    pub fn secs(&self) -> f64 {
        self.beats() * beat_ms(self.bpm) / 1000.0
    }
}

/// A press counts for the note it was meant for: the same note in any octave, and on a drum any
/// stroke.
pub fn matches(inst: Instrument, played: u8, written: u8) -> bool {
    inst == Instrument::Drum || played % 12 == written % 12
}

/// To the beat a press this far off its note still counts (beats).
pub const WINDOW: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pace {
    /// Waits for each note.
    Waiting,
    /// With the zone's beat; began at this beat of the shared clock.
    Beat { start: f64 },
}

/// Following a tune.
#[derive(Debug, Clone)]
pub struct Guide {
    pub tune: &'static Tune,
    pub pace: Pace,
    /// Waiting: the note it waits for. To the beat: the first that can still be played.
    pub next: usize,
    /// Notes played this time through.
    pub hits: usize,
    done: Vec<bool>,
    /// Where the tune is, in beats (waiting: at the note it waits for).
    pub at: f64,
}

/// A time through is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finished {
    pub hits: usize,
    pub of: usize,
}

impl Finished {
    /// Played well enough to have it down.
    pub fn learned(self) -> bool {
        self.hits * 10 >= self.of * 6
    }
}

impl Guide {
    pub fn new(tune: &'static Tune, pace: Pace) -> Self {
        Self {
            tune,
            pace,
            next: 0,
            hits: 0,
            done: vec![false; tune.len()],
            at: 0.0,
        }
    }

    fn again(&mut self) -> Finished {
        let f = Finished {
            hits: self.hits,
            of: self.tune.len(),
        };
        self.next = 0;
        self.hits = 0;
        self.done.fill(false);
        f
    }

    /// To the beat: where the zone is now (beats of the shared clock). Returns the result when a
    /// time through ends.
    pub fn tick(&mut self, zone_beat: f64) -> Option<Finished> {
        let Pace::Beat { start } = self.pace else {
            return None;
        };
        let was = self.at;
        let since = zone_beat - start;
        self.at = if since < 0.0 {
            since
        } else {
            since % self.tune.round()
        };
        // (A little before the end the round is over, so an early first note of the next counts.)
        let mut over = None;
        if was >= 0.0 && self.at < was - self.tune.round() / 2.0 {
            over = Some(self.again());
        }
        while self.next < self.tune.len() && self.tune.note(self.next).beat < self.at - WINDOW {
            self.next += 1;
        }
        over
    }

    /// A press. True if it was a note of the tune; the result if it was the last one.
    pub fn press(&mut self, inst: Instrument, note: u8) -> (bool, Option<Finished>) {
        match self.pace {
            Pace::Waiting => {
                if self.next >= self.tune.len()
                    || !matches(inst, note, self.tune.note(self.next).note)
                {
                    return (false, None);
                }
                self.done[self.next] = true;
                self.hits += 1;
                self.next += 1;
                let over = (self.next == self.tune.len()).then(|| self.again());
                self.at = self.tune.note(self.next).beat;
                (true, over)
            }
            Pace::Beat { .. } => {
                let near = (self.next..self.tune.len())
                    .take_while(|i| self.tune.note(*i).beat <= self.at + WINDOW)
                    .filter(|i| !self.done[*i] && matches(inst, note, self.tune.note(*i).note))
                    .min_by(|a, b| {
                        let off = |i: usize| (self.tune.note(i).beat - self.at).abs();
                        off(*a).total_cmp(&off(*b))
                    });
                let Some(i) = near else {
                    return (false, None);
                };
                self.done[i] = true;
                self.hits += 1;
                (true, None)
            }
        }
    }

    /// Was note `i` played this time?
    pub fn played(&self, i: usize) -> bool {
        self.done[i]
    }

    /// Notes from `back` beats before now to `ahead` after, with how far off they are (beats).
    pub fn upcoming(&self, back: f64, ahead: f64) -> impl Iterator<Item = (usize, f64, Written)> {
        let at = self.at;
        (0..self.tune.len())
            .map(move |i| (i, self.tune.note(i)))
            .map(move |(i, n)| (i, n.beat - at, n))
            .filter(move |(_, d, _)| (-back..=ahead).contains(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tunes_are_playable_in_the_easy_scale() {
        assert!((6..=12).contains(&tunes().len()));
        let mut ids: Vec<&str> = tunes().iter().map(|t| t.id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), tunes().len());
        for t in tunes() {
            assert!(
                super::super::beat::TEMPI.iter().any(|x| x.0 == t.bpm),
                "{}",
                t.id
            );
            assert!((8..=16).contains(&t.bars) && t.len() >= 12, "{}", t.id);
            assert!(t.line.len() <= 80 && !t.name.is_empty());
            assert!(t.secs() < 60.0);
            let mut end = 0.0;
            for i in 0..t.len() {
                let n = t.note(i);
                assert!(n.beat >= end - 1e-9 && n.len > 0.0, "{} note {i}", t.id);
                end = n.beat + n.len;
                for pad in [false, true] {
                    let (b, s) =
                        scale::button_for(Instrument::Lute, Mode::Easy, pad, n.note, |_, _| true)
                            .unwrap_or_else(|| panic!("{} note {i} has no button", t.id));
                    assert_eq!(scale::note(Instrument::Lute, Mode::Easy, b, s), n.note);
                }
            }
            assert!(end <= t.beats() + 1e-9, "{}", t.id);
            assert_eq!(by_num(num(&t.id)).unwrap().id, t.id);
        }
        assert_eq!(
            (num("nothing"), by_num(0).is_none(), by_num(999).is_none()),
            (0, true, true)
        );
    }

    /// Two people a bar apart: on the strong beats they never sound a second or a seventh.
    #[test]
    fn every_tune_is_a_round_at_one_bar() {
        for t in tunes() {
            let at = |b: f64| {
                let b = b.rem_euclid(t.round());
                (0..t.len())
                    .map(|i| t.note(i))
                    .find(|n| n.beat <= b + 1e-9 && b < n.beat + n.len - 1e-9)
            };
            for bar in 0..=t.bars {
                for strong in [0.0, 2.0] {
                    let b = f64::from(bar * BAR) + strong;
                    if let (Some(a), Some(c)) = (at(b), at(b - f64::from(BAR))) {
                        let gap = (i32::from(a.note) - i32::from(c.note)).rem_euclid(12);
                        assert!(
                            ![1, 2, 10, 11].contains(&gap),
                            "{} bar {bar} beat {strong}",
                            t.id
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_guide_waits_for_each_note() {
        let t = &tunes()[0];
        let mut g = Guide::new(t, Pace::Waiting);
        let wrong = (t.note(0).note + 1) % 12;
        assert_eq!(g.press(Instrument::Lute, wrong), (false, None));
        assert_eq!(g.tick(1e6), None);
        for i in 0..t.len() {
            assert_eq!(g.next, i);
            // Any octave will do.
            let (hit, over) = g.press(Instrument::Lute, t.note(i).note % 12 + 12);
            assert!(hit);
            assert_eq!(over.is_some(), i + 1 == t.len());
            if let Some(f) = over {
                assert!(f.learned() && f.hits == t.len());
            }
        }
        assert_eq!((g.next, g.hits), (0, 0), "ready to go again");
        assert!(g.press(Instrument::Drum, 3).0, "a drummer plays the rhythm");
    }

    #[test]
    fn to_the_beat_it_goes_round_and_counts() {
        let t = &tunes()[0];
        let start = 4000.0;
        let mut g = Guide::new(t, Pace::Beat { start });
        g.tick(start - 4.0);
        assert!(g.at < 0.0, "a bar to get ready");
        let mut done = Vec::new();
        let mut i = 0;
        let steps = (t.round() * 20.0) as i32 * 2;
        for k in -20..steps {
            let b = f64::from(k) / 20.0;
            if let Some(f) = g.tick(start + b) {
                done.push(f);
            }
            // The first time every note is played a little late; the second time none is.
            while i < t.len() && t.note(i).beat + 0.2 <= b {
                assert!(g.press(Instrument::Whistle, t.note(i).note).0, "note {i}");
                assert!(g.played(i));
                assert!(!g.press(Instrument::Whistle, (t.note(i).note + 1) % 12).0);
                i += 1;
            }
        }
        g.tick(start + 2.0 * t.round() + 0.1)
            .into_iter()
            .for_each(|f| done.push(f));
        assert_eq!(done.len(), 2);
        assert_eq!((done[0].hits, done[1].hits), (t.len(), 0));
        assert!(done[0].learned() && !done[1].learned());
        assert!(
            g.upcoming(1.0, 8.0)
                .all(|(_, d, _)| (-1.0..=8.0).contains(&d))
        );
    }
}
