//! Notes over the network, in time.
//!
//! A player's presses and releases go out in short batches ([`Outbox`]), each note with how long
//! before the batch it was played. The receiver plays them a fixed time after they were played
//! ([`Inbox`]), so the rhythm comes out as it was played however unevenly the batches arrive.
//!
//! - Without a beat that time is [`DELAY`]: long enough for a batch to fill and for the network's
//!   ups and downs, short enough to feel like now.
//! - To the zone's beat it is exactly one bar. Nobody can hear another in the same instant, but a
//!   bar late every note still falls on its beat, on the same beat of the bar it was played on: a
//!   drum pattern, a bass line or the other half of a round fits what you play now, on both sides.
//!
//! Every limit is applied when sending and again when receiving.

use coop_protocol::{MUSIC_MAX_NOTES, MusicNote};

use super::beat::{self, SharedClock, bar_ms, tempo_bpm};
use super::scale::NOTES;

/// Seconds between batches while notes are played.
pub const BATCH: f64 = 0.08;
/// Without a beat others hear a note this long after it was played, plus the network's quickest
/// time (seconds).
pub const DELAY: f64 = 0.25;
/// A note this late is left out rather than played out of time.
pub const LATE: f64 = 0.06;
/// Nothing sounds longer than this without a new press (also what ends a note whose release never
/// came).
pub const MAX_HOLD: f64 = 8.0;
/// Presses a second in the long run, and at once.
pub const RATE: f64 = 20.0;
pub const BURST: f64 = 40.0;
/// Notes one player can have waiting to be played.
const QUEUE: usize = 256;
/// Batches one player can have waiting for the clock.
const EARLY: usize = 64;
pub const RELEASE: u8 = 0x80;

/// A press or release, as played or as due.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    /// Local seconds.
    pub at: f64,
    pub note: u8,
    pub on: bool,
}

/// Lets so many through a second.
#[derive(Debug, Clone)]
struct Bucket {
    left: f64,
    at: f64,
}

impl Bucket {
    fn new() -> Self {
        Self {
            left: BURST,
            at: 0.0,
        }
    }
    fn take(&mut self, now: f64) -> bool {
        self.left = (self.left + (now - self.at).max(0.0) * RATE).min(BURST);
        self.at = self.at.max(now);
        if self.left < 1.0 {
            return false;
        }
        self.left -= 1.0;
        true
    }
}

/// What we played and have not sent yet.
#[derive(Debug, Clone)]
pub struct Outbox {
    waiting: Vec<Stroke>,
    /// Notes others hear from us now: their release must be sent whatever happens.
    sounding: Vec<u8>,
    bucket: Bucket,
    /// Presses nobody else heard, because there were too many.
    pub dropped: u32,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
            sounding: Vec::new(),
            bucket: Bucket::new(),
            dropped: 0,
        }
    }
}

impl Outbox {
    pub fn play(&mut self, s: Stroke) {
        if s.on {
            if !self.bucket.take(s.at) {
                self.dropped += 1;
                return;
            }
            if !self.sounding.contains(&s.note) {
                self.sounding.push(s.note);
            }
        } else {
            let Some(i) = self.sounding.iter().position(|n| *n == s.note) else {
                return;
            };
            self.sounding.swap_remove(i);
        }
        self.waiting.push(s);
    }

    /// The next batch, if it is time for one.
    pub fn batch(&mut self, now: f64) -> Option<Vec<MusicNote>> {
        let first = self.waiting.first()?;
        if now - first.at < BATCH && self.waiting.len() < MUSIC_MAX_NOTES {
            return None;
        }
        let n = self.waiting.len().min(MUSIC_MAX_NOTES);
        Some(
            self.waiting
                .drain(..n)
                .map(|s| MusicNote {
                    ago: ((now - s.at) * 1000.0).round().clamp(0.0, 255.0) as u8,
                    key: s.note | if s.on { 0 } else { RELEASE },
                })
                .collect(),
        )
    }

    pub fn clear(&mut self) {
        self.waiting.clear();
        self.sounding.clear();
    }
}

/// A stroke waiting for its time.
#[derive(Debug, Clone, Copy)]
struct Due {
    k: Stroke,
    /// The instrument it was played on.
    inst: u8,
    /// Its time is of the shared clock (it was played to the beat).
    shared: bool,
}

/// One other player's notes, waiting for their time.
#[derive(Debug, Clone)]
pub struct Inbox {
    due: Vec<Due>,
    /// Per note, how much later than played its last press sounds: its release keeps to that, also
    /// when the beat changed in between.
    after: Vec<(u8, f64)>,
    /// Batches to a beat that came before we knew the shared clock (a newcomer's first moments): they
    /// wait for it, or they would sound anywhere but on the beat.
    early: Vec<(u32, u8, u8, Vec<MusicNote>)>,
    /// Local time minus the sender's stamp of the quickest batch (seconds): how their times read
    /// here. Kept through a phrase, so the rhythm never shifts within one.
    anchor: Option<f64>,
    last: f64,
    bucket: Bucket,
    /// Notes left out: came too late, or too many.
    pub late: u32,
    pub dropped: u32,
}

impl Default for Inbox {
    fn default() -> Self {
        Self {
            due: Vec::new(),
            after: Vec::new(),
            early: Vec::new(),
            anchor: None,
            last: f64::MIN,
            bucket: Bucket::new(),
            late: 0,
            dropped: 0,
        }
    }
}

impl Inbox {
    /// A batch that arrived at `now`.
    pub fn hear(
        &mut self,
        now: f64,
        clock: &SharedClock,
        at: u32,
        tempo: u8,
        inst: u8,
        notes: &[MusicNote],
    ) {
        if !clock.trusted() && tempo_bpm(tempo).is_some() {
            if self.early.len() < EARLY {
                let notes = notes.iter().take(MUSIC_MAX_NOTES).copied().collect();
                self.early.push((at, tempo, inst, notes));
            }
            return;
        }
        self.settle(now, clock);
        // When it was sent, by our own clock (as far as the two agree).
        let sent = clock.local(beat::long(at, clock.at(now)));
        let transit = now - sent;
        // A pause ends a phrase: the next one may take a better measure.
        let pause = now - self.last > 1.0 && self.due.is_empty();
        self.last = now;
        let bar = tempo_bpm(tempo).map(|b| bar_ms(b) / 1000.0);
        // By the shared clock a bar later; if the clocks are worlds apart (not asked yet), as
        // without a beat.
        let (shared, base, delay) =
            match bar.filter(|_| clock.ready() && (-0.1..5.0).contains(&transit)) {
                Some(bar) => (true, sent, bar),
                None => {
                    let a = match self.anchor.filter(|a| !pause && (transit - a).abs() < 2.0) {
                        Some(a) => a,
                        None => transit,
                    };
                    self.anchor = Some(a);
                    (false, sent + a, DELAY)
                }
            };
        for n in notes.iter().take(MUSIC_MAX_NOTES) {
            let on = n.key & RELEASE == 0;
            let note = n.key & !RELEASE;
            let played = sent - f64::from(n.ago) / 1000.0;
            let mut after = base - sent + delay;
            if !on && let Some(a) = self.after.iter().find(|a| a.0 == note) {
                after = a.1;
            }
            let at = played + after;
            if note >= NOTES {
                continue;
            }
            if on {
                if now - at > LATE {
                    self.late += 1;
                    continue;
                }
                if self.due.len() >= QUEUE || !self.bucket.take(now) {
                    self.dropped += 1;
                    continue;
                }
                self.after.retain(|a| a.0 != note);
                // (Before the clock is known the two times have nothing to do with each other.)
                if clock.ready() {
                    self.after.push((note, after));
                }
            } else if self.due.len() >= 2 * QUEUE {
                continue;
            }
            let i = self.due.partition_point(|d| d.k.at <= at);
            let k = Stroke { at, note, on };
            self.due.insert(i, Due { k, inst, shared });
        }
    }

    /// The clock is known: what waited for it gets its time (or is too late by now).
    pub fn settle(&mut self, now: f64, clock: &SharedClock) {
        if clock.trusted() {
            for (at, tempo, inst, notes) in std::mem::take(&mut self.early) {
                self.hear(now, clock, at, tempo, inst, &notes);
            }
        }
    }

    /// We know the shared clock better: what waits for a time of it moves by so much (seconds).
    pub fn shift(&mut self, by: f64) {
        for d in self.due.iter_mut().filter(|d| d.shared) {
            d.k.at += by;
        }
        self.due.sort_by(|a, b| a.k.at.total_cmp(&b.k.at));
    }

    /// What is due until `now` (seconds; ask for half a frame ahead, so notes start as close to
    /// their time as frames allow).
    pub fn take(&mut self, now: f64) -> Vec<(Stroke, u8)> {
        let n = self.due.partition_point(|d| d.k.at <= now);
        self.due.drain(..n).map(|d| (d.k, d.inst)).collect()
    }

    /// Put away: nothing more of theirs is played, but what is on the way ends properly.
    pub fn finish(&mut self) {
        // (Theirs is a bar behind: let the last bar ring out.)
        self.anchor = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_empty(&self) -> bool {
        self.due.is_empty() && self.early.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::loot::Rng;

    const SERVER: f64 = 1_790_000_000_000.0;

    /// A clock whose owner started `boot` seconds before the server's reference.
    fn clock(boot: f64, error_ms: f64) -> SharedClock {
        SharedClock::solo((SERVER + error_ms) as u64, boot)
    }

    /// Plays strokes through an outbox, a jittery ordered network and an inbox; returns, per
    /// press heard, how long after it was played (seconds).
    fn over_the_wire(tempo: u8, jitter_ms: u32, seed: u32) -> (Vec<f64>, Inbox) {
        let (ca, cb) = (clock(5.0, 0.0), clock(900.0, 6.0));
        let mut rng = Rng::new(seed);
        let (mut out, mut inbox) = (Outbox::default(), Inbox::default());
        let mut played = Vec::new();
        for i in 0..40 {
            // Uneven on purpose: a rhythm to keep.
            let at = 5.0 + f64::from(i) * 0.21 + f64::from(i % 3) * 0.05;
            played.push(Stroke {
                at,
                note: (i % 17) as u8,
                on: true,
            });
            played.push(Stroke {
                at: at + 0.1,
                note: (i % 17) as u8,
                on: false,
            });
        }
        played.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut air: Vec<(f64, u32, Vec<MusicNote>)> = Vec::new();
        let mut last = 0.0f64;
        let mut heard = Vec::new();
        let mut next = 0;
        for f in 0..900 {
            let t = 5.0 + f64::from(f) / 60.0;
            while next < played.len() && played[next].at <= t {
                out.play(played[next]);
                next += 1;
            }
            if let Some(b) = out.batch(t) {
                let arrive = t + 0.02 + f64::from(rng.below(jitter_ms.max(1))) / 1000.0;
                last = last.max(arrive);
                air.push((last, beat::short(ca.at(t)), b));
            }
            // B's clock reads 895 s more.
            while air.first().is_some_and(|a| a.0 <= t) {
                let (_, at, b) = air.remove(0);
                inbox.hear(t + 895.0, &cb, at, tempo, 1, &b);
            }
            for (s, _) in inbox.take(t + 895.0 + 1.0 / 120.0) {
                if s.on {
                    heard.push((s.note, t));
                }
            }
        }
        let ons: Vec<&Stroke> = played.iter().filter(|s| s.on).collect();
        assert_eq!(heard.len(), ons.len(), "none lost at {jitter_ms} ms");
        let after = heard.iter().zip(&ons).map(|((n, t), s)| {
            assert_eq!(*n, s.note, "in order");
            t - s.at
        });
        (after.collect(), inbox)
    }

    #[test]
    fn rhythm_survives_jitter() {
        for seed in 1..6 {
            let (after, inbox) = over_the_wire(0, 120, seed);
            let (min, max) = after
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            // Frames are 16.7 ms; nothing else may show.
            assert!(max - min < 0.026, "spread {:.3}", max - min);
            assert!(min > DELAY && max < DELAY + 0.2, "{min:.3} {max:.3}");
            assert_eq!((inbox.late, inbox.dropped), (0, 0));
        }
    }

    #[test]
    fn to_a_beat_everything_comes_a_bar_later() {
        for tempo in 1..=3 {
            let bar = bar_ms(tempo_bpm(tempo).unwrap()) / 1000.0;
            let (after, _) = over_the_wire(tempo, 150, 3);
            for a in after {
                assert!((a - bar).abs() < 0.025, "{a} for a bar of {bar}");
            }
        }
    }

    #[test]
    fn a_late_note_is_left_out_but_a_release_never_is() {
        let c = clock(0.0, 0.0);
        let mut i = Inbox::default();
        let n = |ago, key| MusicNote { ago, key };
        i.hear(1.0, &c, beat::short(c.at(1.0)), 0, 1, &[n(0, 5)]);
        // Half a second on the way: past its time.
        let at = beat::short(c.at(1.1));
        i.hear(1.6, &c, at, 0, 1, &[n(0, 6), n(0, 5 | RELEASE)]);
        let got: Vec<(u8, bool)> = i.take(9.0).iter().map(|(s, _)| (s.note, s.on)).collect();
        assert_eq!(got, [(5, true), (5, false)]);
        assert_eq!(i.late, 1);
    }

    /// The beat changed while a note was held, or the instrument right after: the note keeps its length
    /// and its sound.
    #[test]
    fn a_note_ends_as_long_after_it_began_as_it_was_held() {
        for (first, then) in [(1, 0), (1, 3), (0, 1), (3, 1)] {
            let c = clock(0.0, 0.0);
            let mut i = Inbox::default();
            let n = |key| [MusicNote { ago: 0, key }];
            i.hear(1.01, &c, beat::short(c.at(1.0)), first, 3, &n(5));
            i.hear(2.01, &c, beat::short(c.at(2.0)), then, 5, &n(5 | RELEASE));
            i.hear(2.02, &c, beat::short(c.at(2.0)), then, 5, &n(6));
            let got = i.take(99.0);
            let at = |on| {
                got.iter()
                    .find(|g| g.0.note == 5 && g.0.on == on)
                    .unwrap()
                    .0
                    .at
            };
            assert!(
                (at(false) - at(true) - 1.0).abs() < 0.02,
                "{first} -> {then}"
            );
            assert!(
                got.iter()
                    .all(|g| g.1 == if g.0.on && g.0.note == 5 { 3 } else { 5 })
            );
        }
    }

    #[test]
    fn a_flood_is_cut_on_both_sides() {
        let mut out = Outbox::default();
        for i in 0..500 {
            let at = 1.0 + f64::from(i) / 500.0;
            out.play(Stroke {
                at,
                note: (i % 40) as u8,
                on: true,
            });
        }
        let limit = BURST + RATE + 1.0;
        assert!(f64::from(500 - out.dropped) <= limit);
        let c = clock(0.0, 0.0);
        let mut i = Inbox::default();
        let flood = vec![MusicNote { ago: 0, key: 3 }; 5000];
        for k in 0..100 {
            i.hear(
                1.0 + f64::from(k) / 100.0,
                &c,
                beat::short(c.at(1.0)),
                0,
                1,
                &flood,
            );
        }
        assert!(i.take(1e9).len() as f64 <= limit);
        // Bad notes and times never sound or panic.
        for at in [0, u32::MAX, 12345] {
            i.hear(
                3.0,
                &c,
                at,
                200,
                1,
                &[MusicNote {
                    ago: 255,
                    key: 0x7f,
                }],
            );
        }
        assert!(i.is_empty());
    }

    #[test]
    fn releases_follow_only_presses_that_were_sent() {
        let mut out = Outbox::default();
        out.play(Stroke {
            at: 1.0,
            note: 4,
            on: false,
        });
        assert_eq!(out.batch(9.0), None);
        out.play(Stroke {
            at: 1.0,
            note: 4,
            on: true,
        });
        assert_eq!(out.batch(1.05), None, "a batch fills first");
        out.play(Stroke {
            at: 1.06,
            note: 4,
            on: false,
        });
        let b = out.batch(1.09).unwrap();
        assert_eq!(
            b.iter().map(|n| (n.ago, n.key)).collect::<Vec<_>>(),
            [(90, 4), (30, 4 | RELEASE)]
        );
    }
}
