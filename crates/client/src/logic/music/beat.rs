//! The clock and the beat a zone shares.
//!
//! The relay answers `ClientMsg::Clock` with its own time; from the quickest questions and the
//! quickest answers each client knows the server's clock to a few milliseconds ([`SharedClock`]). A beat is only a tempo: beat
//! `k` falls at `k * 60000 / bpm` ms of that clock, so everyone who knows the tempo has the same
//! beat and the same bars without a message per beat, late joiners included.
//!
//! Which tempo is on is a last-writer-wins value ([`BeatState`]): the newest change by the shared
//! clock counts, whatever order the messages arrive in.

use std::collections::VecDeque;

/// The tempi on offer: beats per minute and what they are called.
pub const TEMPI: [(u16, &str); 3] = [(72, "Slow"), (96, "Walking"), (120, "Lively")];
/// Beats in a bar.
pub const BAR: u32 = 4;

/// Answers kept to pick the quickest from.
const KEEP: usize = 160;
/// ...and for how long (seconds): two clocks run apart by a few ms in that time.
const KEEP_SECS: f64 = 120.0;
/// Answers before it is trusted: a single one can be far off when the machine is busy.
const TRUST: usize = 4;
/// While notes sound the clock is moved by no more than this per answer (ms).
const SLEW_MS: f64 = 1.5;
/// Further off than this it is set at once.
const JUMP_MS: f64 = 60.0;
/// Answers that contradict each other by more than two clocks run apart: one was set anew.
const RESET_MS: f64 = 20.0;

/// A beat set further in the future than this is not believed (ms).
const AHEAD_MS: i32 = 10_000;

/// The server's clock as this client knows it. Local times are seconds of `nodes::now_secs`,
/// server times milliseconds since 1970.
#[derive(Debug, Clone, Default)]
pub struct SharedClock {
    samples: VecDeque<Answer>,
    offset: Option<f64>,
}

/// The server minus the local clock lies between `least` and `most` (ms).
#[derive(Debug, Clone, Copy)]
struct Answer {
    /// The server's time less that of the question: too much by its way there.
    most: f64,
    /// The server's time less that of the answer: too little by its way back.
    least: f64,
    /// Local seconds.
    when: f64,
}

impl SharedClock {
    /// Alone: any clock will do.
    pub fn solo(unix_ms: u64, now: f64) -> Self {
        Self {
            samples: VecDeque::new(),
            offset: Some(unix_ms as f64 - now * 1000.0),
        }
    }

    /// An answer: asked at `sent`, here at `now` (local seconds), the server's time between them.
    /// `playing`: notes are sounding, so it may not jump.
    pub fn answer(&mut self, sent: f64, now: f64, server_ms: u64, playing: bool) {
        let rtt = (now - sent) * 1000.0;
        if !(0.0..10_000.0).contains(&rtt) {
            return;
        }
        let a = Answer {
            most: server_ms as f64 - sent * 1000.0,
            least: server_ms as f64 - now * 1000.0,
            when: now,
        };
        self.samples.push_back(a);
        while self.samples.len() > KEEP
            || self
                .samples
                .front()
                .is_some_and(|s| now - s.when > KEEP_SECS)
        {
            self.samples.pop_front();
        }
        let (mut most, mut least) = self.bounds();
        if least > most + RESET_MS {
            self.samples.clear();
            self.samples.push_back(a);
            (most, least) = (a.most, a.least);
        }
        // Each way from its own quickest. (Not the quickest round trip: behind an uneven network
        // that is one where both ways happened to be fairly quick, and off by half of what they
        // differ.)
        let best = (most + least) / 2.0;
        self.offset = Some(match self.offset {
            Some(o) if playing && (best - o).abs() < JUMP_MS => {
                o + (best - o).clamp(-SLEW_MS, SLEW_MS)
            }
            _ => best,
        });
    }

    /// The tightest bounds of all answers.
    fn bounds(&self) -> (f64, f64) {
        self.samples
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(m, l), s| {
                (m.min(s.most), l.max(s.least))
            })
    }

    pub fn ready(&self) -> bool {
        self.offset.is_some()
    }

    /// Known well enough to place notes by.
    pub fn trusted(&self) -> bool {
        self.ready() && (self.samples.is_empty() || self.samples.len() >= TRUST)
    }

    /// The quickest round trip of late (ms).
    pub fn rtt(&self) -> Option<f64> {
        self.samples
            .iter()
            .map(|s| s.most - s.least)
            .min_by(f64::total_cmp)
    }

    /// Server milliseconds at local second `t` (0 before the first answer).
    pub fn at(&self, t: f64) -> f64 {
        self.offset.map_or(0.0, |o| t * 1000.0 + o)
    }

    /// Local second of a server time.
    pub fn local(&self, server_ms: f64) -> f64 {
        (server_ms - self.offset.unwrap_or(0.0)) / 1000.0
    }
}

/// The low bits of a server time, as messages carry it.
pub fn short(server_ms: f64) -> u32 {
    (server_ms.max(0.0).round() as u64 & 0xffff_ffff) as u32
}

/// The full time of a [`short`] one, near `now`.
pub fn long(short: u32, now_ms: f64) -> f64 {
    let base = now_ms.max(0.0).round() as u64;
    now_ms.max(0.0).round() + f64::from(short.wrapping_sub(base as u32) as i32)
}

/// Milliseconds of a beat.
pub fn beat_ms(bpm: u16) -> f64 {
    60_000.0 / f64::from(bpm.max(1))
}

pub fn bar_ms(bpm: u16) -> f64 {
    beat_ms(bpm) * f64::from(BAR)
}

/// The beat (with its fraction) at a server time.
pub fn beat_at(bpm: u16, server_ms: f64) -> f64 {
    server_ms / beat_ms(bpm)
}

/// The server time of the first bar line at or after `server_ms`.
pub fn next_bar(bpm: u16, server_ms: f64) -> f64 {
    (server_ms / bar_ms(bpm) - 1e-6).ceil() * bar_ms(bpm)
}

/// The zone's beat: which tempo, set when and by whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BeatState {
    /// 0 = off, else an index into [`TEMPI`] plus one.
    pub tempo: u8,
    /// Shared clock when it was set, short form (0 = never).
    pub set: u32,
    pub by: u32,
}

impl BeatState {
    /// A new beat, set now: newer than the one before whatever that says.
    pub fn next(&self, tempo: u8, now_ms: f64, by: u32) -> Self {
        let now = short(now_ms).max(1);
        let set = if self.set != 0 && (now.wrapping_sub(self.set) as i32) <= 0 {
            self.set.wrapping_add(1).max(1)
        } else {
            now
        };
        Self { tempo, set, by }
    }

    /// Another player's word for it. The newest wins (the higher id on a tie). True if it changed
    /// what we go by.
    pub fn hear(&mut self, other: BeatState, now_ms: f64) -> bool {
        // (From a clock that is far off: nobody could ever set another.)
        if other.set.wrapping_sub(short(now_ms)) as i32 > AHEAD_MS {
            return false;
        }
        let other = BeatState {
            tempo: if usize::from(other.tempo) <= TEMPI.len() {
                other.tempo
            } else {
                0
            },
            ..other
        };
        let newer = other.set.wrapping_sub(self.set) as i32;
        let wins =
            other.set != 0 && (self.set == 0 || newer > 0 || newer == 0 && other.by > self.by);
        let changed = wins && other.tempo != self.tempo;
        if wins {
            *self = other;
        }
        changed
    }

    pub fn bpm(&self) -> Option<u16> {
        tempo_bpm(self.tempo)
    }
}

pub fn tempo_bpm(tempo: u8) -> Option<u16> {
    TEMPI.get(usize::from(tempo).checked_sub(1)?).map(|t| t.0)
}

/// The tempo (1..) of a tune's bpm: the nearest on offer.
pub fn tempo_of(bpm: u16) -> u8 {
    (0..TEMPI.len())
        .min_by_key(|i| TEMPI[*i].0.abs_diff(bpm))
        .map_or(1, |i| i as u8 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::dev::netsim::{Class, Conditions, Link};

    #[test]
    fn two_clients_agree_on_the_time_through_jitter() {
        // The server's clock runs at local * 1000 + 5e11 for A and is 7000 s off for B.
        let truth = |t: f64| t * 1000.0 + 5e11;
        let mut rng = crate::logic::loot::Rng::new(9);
        let mut client = |skew: f64| {
            let mut c = SharedClock::default();
            for i in 0..12 {
                let sent = 10.0 + f64::from(i) * 0.4;
                let (up, down) = (
                    0.02 + f64::from(rng.below(60)) / 1000.0,
                    0.02 + f64::from(rng.below(60)) / 1000.0,
                );
                let server = truth(sent + up);
                c.answer(sent + skew, sent + up + down + skew, server as u64, false);
            }
            c
        };
        let (a, b) = (client(0.0), client(7000.0));
        let (ta, tb) = (a.at(20.0), b.at(7020.0));
        assert!((ta - truth(20.0)).abs() < 20.0, "{}", ta - truth(20.0));
        assert!((ta - tb).abs() < 25.0, "{}", ta - tb);
        assert!((a.local(a.at(3.25)) - 3.25).abs() < 1e-4);
    }

    #[test]
    fn the_clock_never_jumps_under_playing_hands() {
        let mut c = SharedClock::default();
        c.answer(1.0, 1.1, 1_000_000, false);
        let before = c.at(5.0);
        // A quicker answer says 20 ms otherwise.
        c.answer(2.0, 2.01, 1_000_975, true);
        assert!((c.at(5.0) - before).abs() <= SLEW_MS + 1e-3);
        // Hopelessly off is put right at once.
        c.answer(3.0, 3.005, 9_000_000, true);
        assert!((c.at(3.0) - 9_000_000.0).abs() < 10.0);
        // Nonsense is ignored.
        let at = c.at(4.0);
        c.answer(4.0, 3.0, 1, false);
        assert_eq!(c.at(4.0), at);
    }

    /// One answer may be far off (a busy machine): it takes some before notes are placed by it.
    #[test]
    fn the_clock_is_trusted_after_a_few_answers() {
        let mut c = SharedClock::default();
        for i in 0..8 {
            assert_eq!(c.trusted(), i >= TRUST, "answer {i}");
            let t = 1.0 + i as f64 * 0.1;
            // The first is slow and 50 ms off.
            let (rtt, off) = if i == 0 { (0.1, 50.0) } else { (0.01, 0.0) };
            let server = 1_000_000.0 + (t - rtt / 2.0) * 1000.0 + off;
            c.answer(t - rtt, t, server as u64, false);
        }
        assert!((c.at(9.0) - 1_009_000.0).abs() < 3.0, "{}", c.at(9.0));
        assert!(
            SharedClock::solo(5, 1.0).trusted(),
            "alone there is nobody to ask"
        );
    }

    /// A client behind `c` that asks as the game does (`asks`: when), among its other messages;
    /// returns (its estimate, that of the quickest round trip) less the truth, ms.
    fn estimate(c: &Conditions, seed: u32, asks: &[f64]) -> (f64, f64) {
        const TRUE: f64 = 1_790_000_000_000.0;
        let mut up = Link::new(seed * 2 + 1);
        let mut down = Link::new(seed * 2 + 2);
        let mut clock = SharedClock::default();
        let (mut asked, mut quickest) = (0, (f64::INFINITY, 0.0));
        let end = asks.last().unwrap() + 1.0;
        for f in 0..(end * 60.0) as u32 {
            // The frames are a little uneven, and in no step with the server.
            let now = (f64::from(f) + f64::from(f * 7 % 5) * 0.04) / 60.0;
            while let Some(m) = down.pop(now) {
                if let Some((sent, server)) = m {
                    clock.answer(sent, now, server as u64, false);
                    let rtt = (now - sent) * 1000.0;
                    if rtt < quickest.0 {
                        quickest = (rtt, server - (sent + now) * 500.0 - TRUE);
                    }
                }
            }
            while let Some(m) = up.pop(now) {
                let m: Option<f64> = m;
                if let Some(sent) = m {
                    let back = Some((sent, TRUE + now * 1000.0));
                    down.push(now, c, Class::Reliable, back);
                }
            }
            // In the order of a tick: the question, then our state; 20 states a second both ways.
            if asks.get(asked).is_some_and(|t| *t <= now) {
                up.push(now, c, Class::Reliable, Some(now));
                asked += 1;
            }
            if f % 3 == 0 {
                up.push(now, c, Class::Latest(0), None);
                down.push(now, c, Class::Latest(0), None);
            }
        }
        (clock.at(0.0) - TRUE, quickest.1)
    }

    /// 60 ms and up to 80 more each way, at random (`--netsim=60,80`, as in `music-duet`).
    #[test]
    fn the_clock_is_good_behind_an_uneven_network() {
        let c = Conditions::new(60, 80, 0);
        let spread = |asks: &[f64]| {
            let (mut ours, mut quickest): (Vec<f64>, Vec<f64>) = (0..300)
                .map(|seed| estimate(&c, seed, asks))
                .map(|(a, b)| (a.abs(), b.abs()))
                .unzip();
            ours.sort_by(f64::total_cmp);
            quickest.sort_by(f64::total_cmp);
            let at = |v: &[f64]| [v[150], v[270], v[299]].map(|x| (x * 10.0).round() / 10.0);
            eprintln!(
                "{} answers: median, 90 %, worst: {:?}; by the quickest round trip {:?}",
                asks.len(),
                at(&ours),
                at(&quickest)
            );
            (at(&ours), at(&quickest))
        };
        let first: Vec<f64> = (0..24).map(|i| f64::from(i) * 0.2).collect();
        let more: Vec<f64> = first
            .iter()
            .copied()
            .chain((0..30).map(|i| 5.0 + f64::from(i)))
            .collect();
        let (ours, quickest) = spread(&first);
        assert!(ours[1] < quickest[1] && ours[2] < quickest[2]);
        let (later, _) = spread(&more);
        assert!(later[1] < ours[1], "it gets better with more answers");
    }

    /// The server's clock is set anew while we know it: the old answers go.
    #[test]
    fn a_clock_set_anew_is_followed() {
        for step in [-3_000_i64, 3_000] {
            let mut c = SharedClock::default();
            for i in 0..40_i64 {
                let t = i as f64;
                let server = 1_000_000 + i * 1000 + if i >= 20 { step } else { 0 };
                c.answer(t - 0.02, t + 0.02, server as u64, true);
            }
            assert!((c.at(50.0) - (1_050_000 + step) as f64).abs() < 1.0);
        }
    }

    #[test]
    fn short_times_come_back() {
        for now in [1_790_000_000_123.0, 4_294_967_290.0, 4_294_967_300.0] {
            for d in [-3000.0, 0.0, 250.0, 4000.0] {
                assert_eq!(long(short(now + d), now), now + d);
            }
        }
    }

    #[test]
    fn bars_fall_where_everyone_expects_them() {
        for (bpm, _) in TEMPI {
            let now = 1_790_000_000_123.0;
            let bar = next_bar(bpm, now);
            assert!(bar >= now && bar - now <= bar_ms(bpm));
            let beat = beat_at(bpm, bar);
            assert!((beat - beat.round()).abs() < 1e-6 && (beat.round() as u64).is_multiple_of(4));
            assert!(
                (next_bar(bpm, bar) - bar).abs() < 1.0,
                "a bar line is its own next"
            );
        }
        assert_eq!((tempo_of(72), tempo_of(100), tempo_of(120)), (1, 2, 3));
        assert_eq!(
            (tempo_bpm(0), tempo_bpm(2), tempo_bpm(9)),
            (None, Some(96), None)
        );
    }

    #[test]
    fn the_newest_beat_wins_in_any_order() {
        let set = [
            BeatState {
                tempo: 1,
                set: u32::MAX - 5,
                by: 3,
            },
            BeatState {
                tempo: 2,
                set: 4,
                by: 1,
            },
            BeatState {
                tempo: 3,
                set: 4,
                by: 2,
            },
        ];
        for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2], [2, 0, 1]] {
            let mut b = BeatState::default();
            for i in order {
                b.hear(set[i], 5.0);
            }
            assert_eq!(b, set[2]);
        }
        let mut b = set[1];
        assert!(
            !b.hear(BeatState::default(), 5.0),
            "somebody who knows of none says nothing"
        );
        b.hear(
            BeatState {
                tempo: 77,
                set: 9,
                by: 9,
            },
            9.0,
        );
        assert_eq!(b.bpm(), None);
        // One from the far future is not believed, and what we set next counts for everyone.
        let mut b = set[1];
        assert!(!b.hear(
            BeatState {
                tempo: 3,
                set: 90_000,
                by: 9
            },
            5.0
        ));
        let odd = BeatState {
            tempo: 3,
            set: 9_000,
            by: 9,
        };
        assert!(b.hear(odd, 5.0));
        let mine = b.next(1, 6.0, 2);
        let mut other = odd;
        assert!(other.hear(mine, 6.0) && other == mine);
    }
}
