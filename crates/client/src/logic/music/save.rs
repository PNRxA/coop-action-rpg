//! What a character keeps of their music (`Character::music`): instruments, sheets, tunes learned
//! and tunes of their own. A defaulted field within save v5: older saves load with none.

use std::collections::BTreeSet;

use coop_protocol::{MUSIC_MAX_TUNE, MusicTune};
use serde::{Deserialize, Serialize};

use super::scale::NOTES;
use super::wire::{RELEASE, Stroke};
use super::{Instrument, tunes};

/// Own tunes kept, and tunes of others waiting to be kept or dropped.
pub const KEEP: usize = 6;
pub const WAITING: usize = 4;
/// Longest recording (seconds).
pub const LONGEST: f64 = 40.0;
const NAME_MAX: usize = 24;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSave {
    /// Instrument keys owned.
    pub instruments: BTreeSet<String>,
    /// Tune ids held as sheets.
    pub sheets: BTreeSet<String>,
    /// Tune ids played through well.
    pub learned: BTreeSet<String>,
    /// The instrument last taken out.
    pub last: String,
    /// Playing the full scale.
    pub full: bool,
    pub own: Vec<OwnTune>,
    /// Given by others, not kept yet.
    pub waiting: Vec<OwnTune>,
    /// Tunes recorded so far (names).
    pub made: u32,
}

/// A recorded tune (see `MusicTune`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnTune {
    pub name: String,
    pub by: String,
    pub instrument: String,
    pub notes: Vec<(u16, u8)>,
}

/// Keeps a text to what the game's font has, and short.
fn clean(s: &str) -> String {
    let s: String = s
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.chars()
        .take(NAME_MAX)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

impl OwnTune {
    pub fn inst(&self) -> Option<Instrument> {
        Instrument::from_key(&self.instrument)
    }

    /// Seconds from the first press to the end.
    pub fn secs(&self) -> f64 {
        self.notes.last().map_or(0.0, |n| f64::from(n.0) / 100.0)
    }

    pub fn presses(&self) -> usize {
        self.notes.iter().filter(|n| n.1 & RELEASE == 0).count()
    }

    pub fn to_wire(&self) -> MusicTune {
        MusicTune {
            name: self.name.clone(),
            by: self.by.clone(),
            instrument: self.inst().map_or(0, Instrument::num),
            notes: self.notes.clone(),
        }
    }

    /// A tune somebody sent, made safe; `None` if there is nothing to play in it.
    pub fn from_wire(t: MusicTune) -> Option<Self> {
        let mut own = Self {
            name: clean(&t.name),
            by: clean(&t.by),
            instrument: Instrument::from_num(t.instrument)?.key().to_owned(),
            notes: t.notes,
        };
        own.sanitize();
        if own.name.is_empty() {
            own.name = "A tune".into();
        }
        (own.presses() > 0).then_some(own)
    }

    /// Notes in order, within the longest time, and every press released.
    fn sanitize(&mut self) {
        self.notes.truncate(MUSIC_MAX_TUNE);
        let end = (LONGEST * 100.0) as u16;
        self.notes.retain(|n| n.0 <= end && n.1 & !RELEASE < NOTES);
        self.notes.sort_by_key(|n| n.0);
        let mut down: Vec<u8> = Vec::new();
        for (_, k) in &self.notes {
            down.retain(|d| *d != k & !RELEASE);
            if k & RELEASE == 0 {
                down.push(*k);
            }
        }
        let last = self.notes.last().map_or(0, |n| n.0);
        self.notes
            .extend(down.into_iter().map(|k| (last, k | RELEASE)));
    }
}

/// Two words for a tune without a name.
pub fn suggest_name(n: u32) -> String {
    const A: [&str; 10] = [
        "Slow", "Amber", "Lost", "Mossy", "Late", "Copper", "Quiet", "Drowsy", "Second", "Windy",
    ];
    const B: [&str; 11] = [
        "Drip", "Lantern", "Stair", "Kettle", "Moth", "Pocket", "Tinder", "Echo", "Rope", "Puddle",
        "Ember",
    ];
    format!(
        "{} {}",
        A[n as usize % A.len()],
        B[n as usize * 3 % B.len()]
    )
}

impl MusicSave {
    pub fn owned(&self) -> impl Iterator<Item = Instrument> + '_ {
        Instrument::ALL.into_iter().filter(|i| self.has(*i))
    }

    pub fn has(&self, i: Instrument) -> bool {
        self.instruments.contains(i.key())
    }

    /// True the first time.
    pub fn give(&mut self, i: Instrument) -> bool {
        self.instruments.insert(i.key().to_owned())
    }

    pub fn give_sheet(&mut self, id: &str) -> bool {
        tunes::by_id(id).is_some() && self.sheets.insert(id.to_owned())
    }

    /// The one to take out: the last one played, else any.
    pub fn at_hand(&self) -> Option<Instrument> {
        Instrument::from_key(&self.last)
            .filter(|i| self.has(*i))
            .or_else(|| self.owned().next())
    }

    /// Keeps a recording; `None` when there is no room or nothing was played.
    pub fn keep(&mut self, by: &str, inst: Instrument, strokes: &[Stroke]) -> Option<&OwnTune> {
        let first = strokes.iter().find(|s| s.on)?.at;
        if self.own.len() >= KEEP {
            return None;
        }
        let mut t = OwnTune {
            name: suggest_name(self.made),
            by: clean(by),
            instrument: inst.key().to_owned(),
            notes: strokes
                .iter()
                .filter(|s| s.at >= first && s.at - first <= LONGEST)
                .map(|s| {
                    let at = ((s.at - first) * 100.0).round() as u16;
                    (at, s.note | if s.on { 0 } else { RELEASE })
                })
                .collect(),
        };
        t.sanitize();
        self.made += 1;
        self.own.push(t);
        self.own.last()
    }

    /// Somebody gave a tune. False if there are too many waiting already.
    pub fn receive(&mut self, t: OwnTune) -> bool {
        if self.waiting.contains(&t) || self.own.contains(&t) {
            return true;
        }
        if self.waiting.len() >= WAITING {
            return false;
        }
        self.waiting.push(t);
        true
    }

    /// Keeps waiting tune `i`. False if there is no room.
    pub fn accept(&mut self, i: usize) -> bool {
        if i >= self.waiting.len() || self.own.len() >= KEEP {
            return false;
        }
        let t = self.waiting.remove(i);
        self.own.push(t);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(at: f64, note: u8, on: bool) -> Stroke {
        Stroke { at, note, on }
    }

    #[test]
    fn a_recording_starts_with_its_first_note_and_leaves_none_hanging() {
        let mut m = MusicSave::default();
        assert!(
            m.keep("Ann", Instrument::Lute, &[s(1.0, 4, false)])
                .is_none()
        );
        let t = m
            .keep(
                "Ann",
                Instrument::Fiddle,
                &[
                    s(1.0, 9, false),
                    s(5.0, 4, true),
                    s(5.5, 4, false),
                    s(6.0, 7, true),
                    s(99.0, 1, true),
                ],
            )
            .unwrap()
            .clone();
        assert_eq!(
            t.notes,
            [(0, 4), (50, 4 | RELEASE), (100, 7), (100, 7 | RELEASE)]
        );
        assert_eq!((t.presses(), t.inst()), (2, Some(Instrument::Fiddle)));
        for _ in 1..KEEP {
            assert!(
                m.keep("Ann", Instrument::Lute, &[s(0.0, 1, true)])
                    .is_some()
            );
        }
        assert!(
            m.keep("Ann", Instrument::Lute, &[s(0.0, 1, true)])
                .is_none(),
            "full"
        );
        let names: BTreeSet<&str> = m.own.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names.len(), KEEP);
    }

    #[test]
    fn a_tune_given_arrives_whole_and_a_bad_one_harmless() {
        let mut ann = MusicSave::default();
        ann.keep(
            "Ann",
            Instrument::Bars,
            &[s(0.0, 4, true), s(0.4, 4, false)],
        );
        let t = OwnTune::from_wire(ann.own[0].to_wire()).unwrap();
        assert_eq!(t, ann.own[0]);
        let mut bob = MusicSave::default();
        assert!(bob.receive(t.clone()) && bob.receive(t), "twice is once");
        assert_eq!(bob.waiting.len(), 1);
        assert!(bob.accept(0) && !bob.accept(0));
        assert_eq!(bob.own[0].by, "Ann");

        let bad = MusicTune {
            name: "\u{202e}x\u{0}".repeat(400),
            by: String::new(),
            instrument: 2,
            notes: (0..60_000u32)
                .map(|i| (i as u16, (i % 256) as u8))
                .collect(),
        };
        let t = OwnTune::from_wire(bad.clone()).unwrap();
        assert!(t.name.len() <= NAME_MAX && t.notes.len() <= MUSIC_MAX_TUNE + usize::from(NOTES));
        assert!(t.secs() <= LONGEST);
        assert!(
            OwnTune::from_wire(MusicTune {
                instrument: 99,
                ..bad.clone()
            })
            .is_none()
        );
        assert!(
            OwnTune::from_wire(MusicTune {
                notes: vec![(0, RELEASE)],
                ..bad
            })
            .is_none()
        );
    }

    #[test]
    fn an_old_or_odd_save_loads() {
        let m: MusicSave = serde_json::from_str("{}").unwrap();
        assert_eq!(m, MusicSave::default());
        assert_eq!(m.at_hand(), None);
        let m: MusicSave =
            serde_json::from_str(r#"{"instruments":["kazoo","drum"],"last":"kazoo","x":1}"#)
                .unwrap();
        assert_eq!(m.at_hand(), Some(Instrument::Drum));
    }

    #[test]
    fn a_full_tune_stays_small() {
        let t = MusicTune {
            name: "n".repeat(NAME_MAX),
            by: "b".repeat(NAME_MAX),
            instrument: 1,
            notes: vec![(4000, 0xff); MUSIC_MAX_TUNE],
        };
        assert!(coop_protocol::encode(&t).unwrap().len() < 2048);
    }
}
