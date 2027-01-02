//! What a character has of the afterlit bosses (docs/REMATCHES.md): wins and best times, and the words of
//! the menu at an afterlight.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Longest time that is kept (s). One who left a fight standing overnight has no time at all.
const LONGEST: f32 = 3600.0;

/// Wins over one of them. Times in tenths of a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Wins {
    pub n: u32,
    /// The best alone and in company, of fights seen from the roar to the fall.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alone: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub together: Option<u32>,
}

/// `Character::afterlit`, by what the boss counts as (`colossus`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AfterlitSave(BTreeMap<String, Wins>);

/// What a win was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Won {
    pub first: bool,
    /// Better than the best before it (not the first time of all).
    pub record: bool,
    pub tenths: Option<u32>,
}

impl AfterlitSave {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn of(&self, boss: &str) -> Wins {
        self.0.get(boss).copied().unwrap_or_default()
    }

    pub fn beaten(&self, boss: &str) -> bool {
        self.of(boss).n > 0
    }

    /// How many of them were beaten.
    pub fn count(&self) -> u32 {
        self.0.values().filter(|w| w.n > 0).count() as u32
    }

    /// `boss` fell. `secs`: how long the fight took, if it was seen from its beginning; `players`: how many
    /// stood in it.
    pub fn won(&mut self, boss: &str, secs: Option<f32>, players: u32) -> Won {
        let w = self.0.entry(boss.to_owned()).or_default();
        let first = w.n == 0;
        w.n = w.n.saturating_add(1);
        let secs = secs.filter(|s| (1.0..LONGEST).contains(s));
        let tenths = secs.map(|s| (s * 10.0).round() as u32);
        let best = if players > 1 {
            &mut w.together
        } else {
            &mut w.alone
        };
        let record = matches!((tenths, *best), (Some(t), Some(b)) if t < b);
        if let Some(t) = tenths {
            *best = Some(best.map_or(t, |b| b.min(t)));
        }
        Won {
            first,
            record,
            tenths,
        }
    }
}

/// `3:07.4`
pub fn clock(tenths: u32) -> String {
    format!("{}:{:02}.{}", tenths / 600, tenths % 600 / 10, tenths % 10)
}

/// The best times in one line.
pub fn best_line(w: Wins) -> String {
    match (w.alone, w.together) {
        (None, None) if w.n > 0 => "Beaten, but nobody timed it".to_owned(),
        (None, None) => "Not beaten yet".to_owned(),
        (Some(a), None) => format!("Best time: {} alone", clock(a)),
        (None, Some(t)) => format!("Best time: {} in company", clock(t)),
        (Some(a), Some(t)) => {
            format!("Best time: {} alone, {} in company", clock(a), clock(t))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_time_is_kept_alone_and_together() {
        let mut s = AfterlitSave::default();
        assert!(s.is_empty() && !s.beaten("colossus"));
        let w = s.won("colossus", Some(187.42), 1);
        assert_eq!((w.first, w.record, w.tenths), (true, false, Some(1874)));
        assert!(s.won("colossus", Some(150.0), 1).record);
        assert!(!s.won("colossus", Some(160.0), 1).record);
        // Another list, and a fight that was come into is no time.
        assert!(!s.won("colossus", Some(90.0), 3).record);
        let late = s.won("colossus", None, 3);
        assert_eq!((late.record, late.tenths), (false, None));
        let w = s.of("colossus");
        assert_eq!((w.n, w.alone, w.together), (5, Some(1500), Some(900)));
        assert_eq!(best_line(w), "Best time: 2:30.0 alone, 1:30.0 in company");
        assert_eq!(s.won("kilnwraith", Some(f32::NAN), 1).tenths, None);
        assert_eq!(best_line(s.of("kilnwraith")), "Beaten, but nobody timed it");
        assert_eq!(s.count(), 2);
    }

    #[test]
    fn a_save_without_it_and_one_from_later_can_be_read() {
        let c: crate::logic::character::Character = serde_json::from_str("{}").unwrap();
        assert!(c.afterlit.is_empty());
        let text = serde_json::to_string(&c).unwrap();
        assert!(!text.contains("afterlit"), "nothing to say of it");
        let s: AfterlitSave =
            serde_json::from_str(r#"{"colossus":{"n":2,"alone":700,"new":1}}"#).unwrap();
        assert_eq!(s.of("colossus").alone, Some(700));
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"colossus":{"n":2,"alone":700}}"#
        );
    }
}
