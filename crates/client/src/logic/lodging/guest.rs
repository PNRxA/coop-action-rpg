//! Visitors: the guest book (other players' words, shown to the owner later, so they are
//! cleaned, length-limited and bounded) and admiring a room (a small Kinship reward to both,
//! once a day per pair and a few times a day per owner, so it can't be farmed).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Most notes a guest book keeps (the oldest go first).
pub const BOOK_MAX: usize = 30;
/// Notes one visitor may leave in one book a day.
pub const NOTES_PER_VISITOR_DAY: usize = 2;
/// Admires an owner is rewarded for a day (from different visitors).
pub const ADMIRES_PER_OWNER_DAY: usize = 5;
/// Earlier days whose admirers are remembered (admires wait on the server while the owner is
/// away, and count for the day they were given).
pub const EARLIER_DAYS: usize = 40;
/// Kinship (flat base XP) for an admire, to the visitor and to the owner.
pub const ADMIRE_XP: f32 = 18.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Note {
    /// Who wrote it (their name as it was).
    pub from: String,
    pub text: String,
    /// Day number it was written.
    pub day: u32,
}

/// Cleans a note: printable ASCII only (the game's font; anything else becomes `?`), control
/// and invisible characters dropped, runs of spaces collapsed, trimmed, at most
/// `LODGING_MAX_NOTE` characters. None if nothing is left.
pub fn sanitize_note(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len().min(coop_protocol::LODGING_MAX_NOTE));
    let mut space = false;
    for ch in raw.chars() {
        if out.chars().count() >= coop_protocol::LODGING_MAX_NOTE {
            break;
        }
        let c = match ch {
            // Line breaks and tabs read as a space.
            '\n' | '\r' | '\t' => ' ',
            c if c.is_control() => continue,
            // Zero-width and direction marks, byte-order mark, soft hyphen: invisible.
            '\u{00ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}' => continue,
            c if c.is_ascii_graphic() || c == ' ' => c,
            _ => '?',
        };
        if c == ' ' {
            if space || out.is_empty() {
                continue;
            }
            space = true;
        } else {
            space = false;
        }
        out.push(c);
    }
    let t = out.trim_end().to_owned();
    (!t.is_empty()).then_some(t)
}

/// Cleans a visitor's name for the book (like a note, at most 24 characters).
pub fn sanitize_name(raw: &str) -> String {
    let mut n = sanitize_note(raw).unwrap_or_else(|| "Someone".to_owned());
    n.truncate(coop_protocol::MAX_NAME_LEN);
    n
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteError {
    Empty,
    /// This visitor already left their notes today.
    TooMany,
}

/// Adds a note to `book` (bounded, the oldest dropped).
pub fn sign(book: &mut Vec<Note>, from: &str, raw: &str, day: u32) -> Result<(), NoteError> {
    let text = sanitize_note(raw).ok_or(NoteError::Empty)?;
    let from = sanitize_name(from);
    let today = book
        .iter()
        .filter(|n| n.day == day && n.from.eq_ignore_ascii_case(&from))
        .count();
    if today >= NOTES_PER_VISITOR_DAY {
        return Err(NoteError::TooMany);
    }
    book.push(Note { from, text, day });
    if book.len() > BOOK_MAX {
        let n = book.len() - BOOK_MAX;
        book.drain(..n);
    }
    Ok(())
}

/// Who admired whom today (names, lower-cased).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AdmireLog {
    pub day: u32,
    /// Rooms this character admired today (owners' names).
    pub given: Vec<String>,
    /// Visitors who admired this character's room today.
    pub received: Vec<String>,
    /// The same of earlier days with admirers, the newest [`EARLIER_DAYS`].
    pub earlier: BTreeMap<u32, Vec<String>>,
}

fn key(name: &str) -> String {
    sanitize_name(name).to_ascii_lowercase()
}

impl AdmireLog {
    fn roll(&mut self, day: u32) {
        if self.day != day {
            let now = self.earlier.remove(&day).unwrap_or_default();
            let before = std::mem::replace(&mut self.received, now);
            if !before.is_empty() {
                self.earlier.insert(self.day, before);
            }
            self.day = day;
            self.given.clear();
            self.trim();
        }
    }

    fn trim(&mut self) {
        while self.earlier.len() > EARLIER_DAYS {
            self.earlier.pop_first();
        }
    }

    /// Can I admire `owner`'s room today (not my own, once a day each)?
    pub fn can_give(&self, me: &str, owner: &str, day: u32) -> bool {
        let o = key(owner);
        o != key(me) && (self.day != day || !self.given.contains(&o))
    }

    /// I admired `owner`'s room (my reward is paid when they count it).
    pub fn give(&mut self, me: &str, owner: &str, day: u32) -> bool {
        if !self.can_give(me, owner, day) {
            return false;
        }
        self.roll(day);
        self.given.push(key(owner));
        true
    }

    /// It never reached them: I may admire `owner`'s room again today.
    pub fn take_back(&mut self, owner: &str, day: u32) {
        if self.day == day {
            let o = key(owner);
            self.given.retain(|g| *g != o);
        }
    }

    /// `visitor` admired my room on `day` while I was away; it is `today` now. The same rules as
    /// [`Self::receive`], for that day. (Days older than all remembered ones don't count.)
    pub fn receive_late(&mut self, me: &str, visitor: &str, day: u32, today: u32) -> bool {
        if day >= today {
            return self.receive(me, visitor, today);
        }
        let v = key(visitor);
        self.roll(today);
        let too_old = self.earlier.len() >= EARLIER_DAYS
            && self
                .earlier
                .first_key_value()
                .is_some_and(|(d, _)| day < *d);
        if v == key(me) || too_old {
            return false;
        }
        let that_day = self.earlier.entry(day).or_default();
        if that_day.contains(&v) || that_day.len() >= ADMIRES_PER_OWNER_DAY {
            return false;
        }
        that_day.push(v);
        self.trim();
        true
    }

    /// `visitor` admired my room: counted (both rewarded) once a day per visitor and at most
    /// [`ADMIRES_PER_OWNER_DAY`] a day.
    pub fn receive(&mut self, me: &str, visitor: &str, day: u32) -> bool {
        let v = key(visitor);
        if v == key(me) {
            return false;
        }
        self.roll(day);
        if self.received.contains(&v) || self.received.len() >= ADMIRES_PER_OWNER_DAY {
            return false;
        }
        self.received.push(v);
        true
    }
}

/// The day an admire was given: the visitor's word (`note`) if it is about when the server got
/// it (`at`, Unix seconds; the day may have turned on the way), else the server's.
pub fn admire_day(note: &str, at: u64) -> u32 {
    let got = crate::logic::shop::day_number(at);
    match note.trim().parse::<u32>() {
        Ok(day) if day.abs_diff(got) <= 1 => day,
        _ => got,
    }
}

/// What visitors left while the owner was away, in one line (`None`: nothing).
pub fn away_news(signed: &[String], admired: &[String]) -> Option<String> {
    fn who(names: &[String]) -> Option<String> {
        let mut names = names.to_vec();
        names.sort_unstable();
        names.dedup();
        Some(match names.as_slice() {
            [] => return None,
            [a] => a.clone(),
            [a, b] => format!("{a} and {b}"),
            [a, b, more @ ..] => format!("{a}, {b} and {} more", more.len()),
        })
    }
    let parts: Vec<String> = [
        who(signed).map(|w| format!("{w} signed your guest book")),
        who(admired).map(|w| format!("{w} admired your lodging")),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| format!("While you were away: {}", parts.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admires_that_waited_count_for_their_day() {
        let mut o = AdmireLog::default();
        assert!(o.receive("Owner", "Ann", 10));
        // Away until day 13. Ann again on the 10th: no. Ann and Bob on later days: once each.
        assert!(!o.receive_late("Owner", "Ann", 10, 13));
        assert!(o.receive_late("Owner", "Bob", 10, 13));
        assert!(o.receive_late("Owner", "Ann", 11, 13));
        assert!(!o.receive_late("Owner", "ANN", 11, 13));
        assert!(!o.receive_late("Owner", "Owner", 12, 13));
        // Today, whichever way it comes.
        assert!(o.receive_late("Owner", "Ann", 13, 13));
        assert!(!o.receive("Owner", "Ann", 13));
        // At most a handful of admirers a day, also in days past.
        let paid = (0..40)
            .filter(|i| o.receive_late("Owner", &format!("Alt{i}"), 12, 13))
            .count();
        assert_eq!(paid, ADMIRES_PER_OWNER_DAY);
        // A visitor of a later day changes nothing about what this character gave today.
        assert!(o.give("Owner", "Cid", 13));
        assert!(o.receive_late("Owner", "Dee", 11, 13));
        assert!(!o.can_give("Owner", "Cid", 13));
    }

    #[test]
    fn a_long_absence_stays_bounded() {
        let mut o = AdmireLog::default();
        for day in 0..500 {
            assert!(o.receive_late("Owner", "Ann", day, 1000));
        }
        assert_eq!(o.earlier.len(), EARLIER_DAYS);
        // What was forgotten can't be counted again.
        assert!((0..500).all(|day| !o.receive_late("Owner", "Ann", day, 1000)));
        // It survives a save; an old save has none.
        let json = serde_json::to_string(&o).unwrap();
        assert_eq!(serde_json::from_str::<AdmireLog>(&json).unwrap(), o);
        let old: AdmireLog =
            serde_json::from_str(r#"{"day":3,"given":["a"],"received":[]}"#).unwrap();
        assert!(old.earlier.is_empty());
    }

    #[test]
    fn a_refused_admire_can_be_given_again() {
        let mut a = AdmireLog::default();
        assert!(a.give("Ann", "Bob", 7));
        a.take_back("bob", 7);
        assert!(a.give("Ann", "Bob", 7));
        a.take_back("Bob", 8);
        assert!(!a.can_give("Ann", "Bob", 7));
    }

    #[test]
    fn a_made_up_day_is_not_believed() {
        let at = 100 * 86_400 + 5;
        assert_eq!(admire_day("100", at), 100);
        assert_eq!(admire_day("99", at), 99, "given just before midnight");
        for lie in ["7", "4000000000", "-1", "", "x"] {
            assert_eq!(admire_day(lie, at), 100, "{lie}");
        }
    }

    #[test]
    fn the_news_is_one_line() {
        let n = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(away_news(&[], &[]), None);
        assert_eq!(
            away_news(&n(&["Bob", "Bob"]), &n(&["Ann", "Bob"])).as_deref(),
            Some(
                "While you were away: Bob signed your guest book; Ann and Bob admired your lodging"
            )
        );
        assert_eq!(
            away_news(&[], &n(&["D", "A", "C", "B"])).as_deref(),
            Some("While you were away: A, B and 2 more admired your lodging")
        );
    }

    #[test]
    fn notes_are_cleaned_and_bounded() {
        assert_eq!(
            sanitize_note("  hello\tthere \n friend  ").as_deref(),
            Some("hello there friend")
        );
        assert_eq!(
            sanitize_note("a\u{0}b\u{7}c\u{1b}[31m").as_deref(),
            Some("abc[31m")
        );
        assert_eq!(
            sanitize_note("x\u{202e}y\u{200b}z\u{feff}").as_deref(),
            Some("xyz")
        );
        assert_eq!(
            sanitize_note("caf\u{e9} \u{1f600}").as_deref(),
            Some("caf? ?")
        );
        assert_eq!(sanitize_note("   \n\t "), None);
        assert_eq!(sanitize_note("\u{200b}\u{200b}"), None);
        let long = "w".repeat(500);
        assert_eq!(
            sanitize_note(&long).unwrap().len(),
            coop_protocol::LODGING_MAX_NOTE
        );
        assert_eq!(sanitize_name("\u{0}"), "Someone");
        assert!(sanitize_name(&"n".repeat(99)).len() <= coop_protocol::MAX_NAME_LEN);
    }

    #[test]
    fn the_book_keeps_the_newest_and_limits_each_visitor() {
        let mut book = Vec::new();
        assert_eq!(sign(&mut book, "Ann", "", 1), Err(NoteError::Empty));
        sign(&mut book, "Ann", "Nice room", 1).unwrap();
        sign(&mut book, "ann", "Love the rug", 1).unwrap();
        assert_eq!(sign(&mut book, "ANN", "Third!", 1), Err(NoteError::TooMany));
        sign(&mut book, "Ann", "Next day", 2).unwrap();
        for i in 0..100 {
            sign(&mut book, &format!("V{i}"), "hi", 3).unwrap();
        }
        assert_eq!(book.len(), BOOK_MAX);
        assert_eq!(book.last().unwrap().from, "V99");
    }

    #[test]
    fn admiring_cannot_be_farmed() {
        let (mut ann, mut bob) = (AdmireLog::default(), AdmireLog::default());
        let mut ann_xp = 0;
        let mut bob_xp = 0;
        // Two friends admire each other's rooms over and over on one day.
        for _ in 0..50 {
            if ann.give("Ann", "Bob", 7) && bob.receive("Bob", "Ann", 7) {
                ann_xp += 1;
                bob_xp += 1;
            }
            if bob.give("Bob", "Ann", 7) && ann.receive("Ann", "Bob", 7) {
                ann_xp += 1;
                bob_xp += 1;
            }
        }
        assert_eq!((ann_xp, bob_xp), (2, 2));
        // Your own room doesn't count.
        assert!(!ann.can_give("Ann", "ann", 7));
        assert!(!ann.receive("Ann", "Ann", 7));
        // A new day, once more.
        assert!(ann.give("Ann", "Bob", 8));
        assert!(!ann.give("Ann", "Bob", 8));
        // An owner is paid for at most a handful of admirers a day.
        let mut owner = AdmireLog::default();
        let paid = (0..40)
            .filter(|i| owner.receive("Owner", &format!("Alt{i}"), 9))
            .count();
        assert_eq!(paid, ADMIRES_PER_OWNER_DAY);
    }
}
