//! Who plays in the zone we are in, and to which beat: what others' messages make of it.
//!
//! A player says what they hold when they take it out and again when somebody comes into the zone,
//! not with every note. So what we have been told must never be forgotten while we are in the zone:
//! [`Band::enter`] is called at the very moment we ask the server for a zone, before any of its
//! messages can be read, and nothing else clears it.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{MusicMsg, PlayerId};

use super::Instrument;
use super::beat::{BeatState, SharedClock};
use super::tunes::{self, Tune};
use super::wire::Inbox;
use crate::logic::captions::Playing;

/// Another player with an instrument out.
#[derive(Debug, Clone)]
pub struct Musician {
    pub inst: Instrument,
    pub inbox: Inbox,
    /// What sounds of theirs here (their releases must end it).
    pub down: BTreeSet<u8>,
    /// The written tune they play to the beat, and the bar it began at.
    pub tune: Option<(&'static Tune, u32)>,
    /// They put it away; what is on the way is still played.
    pub away: bool,
    /// Notes heard of them, and when the last was.
    pub played: u32,
    pub last: f64,
    /// For the caption when they start.
    pub playing: Playing,
}

#[derive(Debug, Default)]
pub struct Band {
    pub others: BTreeMap<PlayerId, Musician>,
    pub beat: BeatState,
}

/// What a message changed.
#[derive(Debug, Clone, Copy)]
pub enum News {
    Nothing,
    TookOut(Instrument),
    PutAway,
    /// The zone has another beat.
    Beat,
    Plays(&'static Tune, u32),
}

impl Band {
    /// We go to another zone: nobody plays there, and no beat is on, until we are told. Returns
    /// whom we heard until now.
    pub fn enter(&mut self) -> Vec<PlayerId> {
        self.beat = BeatState::default();
        std::mem::take(&mut self.others).into_keys().collect()
    }

    /// The server answered what time it is; `by`: what waits moves by so much (seconds).
    pub fn settle(&mut self, now: f64, clock: &SharedClock, by: f64) {
        for m in self.others.values_mut() {
            m.inbox.shift(by);
            m.inbox.settle(now, clock);
        }
    }

    /// A message of `from`, who is in the zone. `hears`: we listen to them (their notes are
    /// dropped else, but not who plays what).
    pub fn tell(
        &mut self,
        from: PlayerId,
        msg: &MusicMsg,
        hears: bool,
        now: f64,
        clock: &SharedClock,
    ) -> News {
        match msg {
            MusicMsg::Hold { instrument } => {
                let known = self.others.get_mut(&from);
                match (Instrument::from_num(*instrument), known) {
                    (Some(inst), Some(m)) => {
                        let same = m.inst == inst && !m.away;
                        m.inst = inst;
                        m.away = false;
                        if same {
                            News::Nothing
                        } else {
                            News::TookOut(inst)
                        }
                    }
                    (Some(inst), None) => {
                        self.others.insert(
                            from,
                            Musician {
                                inst,
                                inbox: Inbox::default(),
                                down: BTreeSet::new(),
                                tune: None,
                                away: false,
                                played: 0,
                                last: f64::MIN,
                                playing: Playing::default(),
                            },
                        );
                        News::TookOut(inst)
                    }
                    (None, Some(m)) => {
                        m.away = true;
                        m.tune = None;
                        News::PutAway
                    }
                    (None, None) => News::Nothing,
                }
            }
            MusicMsg::Notes { at, beat, notes } => {
                if let Some(m) = self.others.get_mut(&from).filter(|_| hears) {
                    let inst = m.inst.num();
                    m.inbox.hear(now, clock, *at, *beat, inst, notes);
                }
                News::Nothing
            }
            MusicMsg::Beat { tempo, set, by } => {
                let beat = BeatState {
                    tempo: *tempo,
                    set: *set,
                    by: by.0,
                };
                // (Until we know what time it is, we can't tell a beat from the far future.)
                let now_ms = if clock.ready() {
                    clock.at(now)
                } else {
                    f64::from(beat.set)
                };
                if self.beat.hear(beat, now_ms) {
                    News::Beat
                } else {
                    News::Nothing
                }
            }
            MusicMsg::Tune { tune, bar } => {
                let Some(m) = self.others.get_mut(&from) else {
                    return News::Nothing;
                };
                m.tune = tunes::by_num(*tune).map(|t| (t, *bar));
                m.tune.map_or(News::Nothing, |(t, bar)| News::Plays(t, bar))
            }
            MusicMsg::Give(_) => News::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::music::beat;
    use coop_protocol::MusicNote;

    const CID: PlayerId = PlayerId(3);
    const DORA: PlayerId = PlayerId(4);
    const SERVER: f64 = 1_790_000_000_000.0;

    /// What time it is as a beat says it (32 bits of milliseconds) is above 2^31 for weeks on end.
    #[test]
    fn a_beat_heard_before_the_clock_is_kept_in_any_month() {
        for days in 0..60 {
            let server = SERVER + f64::from(days) * 86_400_000.0;
            let msg = MusicMsg::Beat {
                tempo: 2,
                set: beat::short(server - 5000.0),
                by: CID,
            };
            let mut b = Band::default();
            let news = b.tell(CID, &msg, true, 0.1, &SharedClock::default());
            assert!(matches!(news, News::Beat), "day {days}");
            assert_eq!(b.beat.tempo, 2);
        }
    }

    enum What {
        Msg(PlayerId, MusicMsg),
        /// The server answers what time it is.
        Clock,
    }
    use What::{Clock, Msg};

    fn hold(from: PlayerId, i: Instrument) -> What {
        Msg(
            from,
            MusicMsg::Hold {
                instrument: i.num(),
            },
        )
    }

    fn note(from: PlayerId, t: f64, tempo: u8, key: u8) -> What {
        let at = beat::short(SERVER + t * 1000.0);
        let notes = vec![MusicNote { ago: 0, key }];
        Msg(
            from,
            MusicMsg::Notes {
                at,
                beat: tempo,
                notes,
            },
        )
    }

    /// What a client makes of `events` (when each arrives, seconds after it asked for the zone),
    /// read in ticks of which the first is `first` seconds long: per player, notes heard after `from`.
    fn heard(events: &[(f64, What)], first: f64, from: f64) -> [Vec<(u8, u8)>; 2] {
        let mut band = Band::default();
        let mut clock = SharedClock::default();
        let mut out = [Vec::new(), Vec::new()];
        band.enter();
        let (mut t, mut next) = (first, 0);
        while t < from + 30.0 {
            while next < events.len() && events[next].0 <= t {
                match &events[next].1 {
                    Msg(who, m) => {
                        band.tell(*who, m, true, t, &clock);
                    }
                    Clock => {
                        clock = SharedClock::solo((SERVER + t * 1000.0) as u64, t);
                        band.settle(t, &clock, 0.0);
                    }
                }
                next += 1;
            }
            for (i, who) in [CID, DORA].iter().enumerate() {
                if let Some(m) = band.others.get_mut(who) {
                    let due = m.inbox.take(t);
                    out[i].extend(
                        due.iter()
                            .filter(|k| k.0.on && k.0.at > from)
                            .map(|k| (k.0.note, k.1)),
                    );
                }
            }
            t += 1.0 / 60.0;
        }
        out
    }

    /// A newcomer hears everybody who plays, however the first answers fall: all of them before its
    /// first tick is through (a slow start), one player's before and another's after, notes between
    /// them, the clock known first or last.
    #[test]
    fn a_newcomer_hears_everyone_in_whatever_order_they_answer() {
        let (drum, bars) = (Instrument::Drum, Instrument::Bars);
        for first in [0.0, 0.05, 0.3, 1.0, 3.0] {
            for cid in [0.01, 0.1, 0.5] {
                for dora in [0.01, 0.2, 0.9] {
                    for clock in [0.005, 0.15, 2.0] {
                        for tempo in [0, 3] {
                            let mut ev = vec![
                                (cid, hold(CID, drum)),
                                (dora, hold(DORA, bars)),
                                (clock, Clock),
                            ];
                            for (from, at) in [(CID, cid), (DORA, dora)] {
                                let by = CID;
                                let set = beat::short(SERVER - 5000.0);
                                ev.push((at, Msg(from, MusicMsg::Beat { tempo, set, by })));
                            }
                            for i in 0..80 {
                                let t = f64::from(i) * 0.25;
                                ev.push((t + 0.02, note(CID, t, tempo, 1)));
                                ev.push((t + 0.12, note(DORA, t, tempo, 20)));
                            }
                            ev.sort_by(|a, b| a.0.total_cmp(&b.0));
                            let [c, d] = heard(&ev, first, 8.0);
                            let why = format!(
                                "{first} {cid} {dora} {clock} {tempo}: {} {}",
                                c.len(),
                                d.len()
                            );
                            // Twelve seconds of notes are due after the eighth.
                            assert!(c.len() >= 45 && d.len() >= 45, "{why}");
                            assert!(c.iter().all(|n| *n == (1, drum.num())), "{why}");
                            assert!(d.iter().all(|n| *n == (20, bars.num())), "{why}");
                        }
                    }
                }
            }
        }
    }

    /// Notes to a beat that came before the clock was known sound on it all the same.
    #[test]
    fn early_notes_wait_for_the_clock() {
        for clock_at in [0.1, 0.9, 1.9] {
            let mut b = Band::default();
            let mut clock = SharedClock::default();
            let mut told = |w, t, clock: &SharedClock| {
                if let Msg(who, m) = w {
                    b.tell(who, &m, true, t, clock);
                }
            };
            told(hold(CID, Instrument::Drum), 0.0, &clock);
            for i in 0..4 {
                let t = f64::from(i) * 0.02;
                told(note(CID, t, 3, i as u8), t + 0.01, &clock);
            }
            // The first answer is 90 ms off; nothing is played by it alone. The fifth finds the time
            // for what is waiting already, too.
            let server = |off: f64| (SERVER + clock_at * 1000.0 + off) as u64;
            for (rtt, off) in [
                (0.2, 90.0),
                (0.15, 60.0),
                (0.15, 60.0),
                (0.1, 40.0),
                (0.0, 0.0),
            ] {
                assert!(rtt != 0.2 || !clock.trusted());
                let was = clock.local(SERVER);
                let first = !clock.ready();
                clock.answer(clock_at - rtt, clock_at, server(off - rtt * 500.0), false);
                let by = if first {
                    0.0
                } else {
                    clock.local(SERVER) - was
                };
                b.settle(clock_at, &clock, by);
            }
            let due = b.others.get_mut(&CID).unwrap().inbox.take(99.0);
            assert_eq!(due.len(), 4, "clock at {clock_at}");
            for (i, (k, _)) in due.iter().enumerate() {
                // A bar at 120 is two seconds.
                assert!((k.at - 2.0 - i as f64 * 0.02).abs() < 0.003, "{}", k.at);
            }
        }
    }

    /// Another instrument, put away and out again, gone and back: heard each time.
    #[test]
    fn whoever_comes_back_or_changes_instrument_is_heard() {
        let (lute, drum) = (Instrument::Lute, Instrument::Drum);
        let away = || Msg(CID, MusicMsg::Hold { instrument: 0 });
        let mut ev = vec![(0.0, Clock), (0.01, hold(CID, drum))];
        ev.push((3.0, hold(CID, lute)));
        ev.push((5.0, away()));
        ev.push((5.0, hold(CID, drum)));
        ev.push((7.0, away()));
        ev.push((9.0, hold(CID, lute)));
        for i in 0..80 {
            let t = 0.1 + f64::from(i) * 0.25;
            ev.push((t + 0.02, note(CID, t, 0, 1)));
        }
        ev.sort_by(|a, b| a.0.total_cmp(&b.0));
        let [c, _] = heard(&ev, 0.0, 0.0);
        let of = |i: Instrument| c.iter().filter(|n| n.1 == i.num()).count();
        assert_eq!((c.len(), of(lute) + of(drum)), (80, 80));
        assert!(of(lute) > 50 && of(drum) > 25, "{} {}", of(lute), of(drum));

        // Gone to another zone and back (or we were): told again, heard again.
        let clock = SharedClock::solo(SERVER as u64, 0.0);
        let mut b = Band::default();
        let say = |b: &mut Band, w: What| match w {
            Msg(who, m) => b.tell(who, &m, true, 1.0, &clock),
            Clock => News::Nothing,
        };
        assert!(matches!(say(&mut b, hold(CID, drum)), News::TookOut(i) if i == drum));
        assert_eq!(b.enter(), [CID]);
        assert!(b.others.is_empty() && b.enter().is_empty());
        assert!(matches!(say(&mut b, hold(CID, lute)), News::TookOut(i) if i == lute));
        say(&mut b, note(CID, 1.0, 0, 4));
        assert!(!b.others[&CID].inbox.is_empty());
    }

    /// One we don't listen to is known, and heard as soon as we do.
    #[test]
    fn a_muted_player_is_heard_once_unmuted() {
        let clock = SharedClock::solo(SERVER as u64, 0.0);
        let mut b = Band::default();
        let mut say = |w, hears| {
            if let Msg(who, m) = w {
                b.tell(who, &m, hears, 1.0, &clock);
            }
            b.others[&CID].inbox.is_empty()
        };
        assert!(say(hold(CID, Instrument::Lute), false));
        assert!(say(note(CID, 1.0, 0, 4), false));
        assert!(!say(note(CID, 1.0, 0, 4), true));
    }
}
