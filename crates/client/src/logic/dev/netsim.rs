//! Simulated network conditions (`netsim`): added latency, jitter and loss on this client, both
//! ways. Engine-free and deterministic for a seed; `net.rs` puts a [`Link`] on each direction
//! while conditions are set.
//!
//! The transport is one TCP stream, so conditions act on it as they would on a real one:
//!
//! - **Order never changes.** Jitter delays a message, and everything behind it waits.
//! - **A lost reliable message** arrives after a retransmission ([`retransmit`]), and holds up
//!   what follows (head-of-line blocking).
//! - **A lost latest-wins state** (player states, enemy snapshots) is skipped: the next one takes
//!   its place. Only if none follows does its own late copy arrive, so a player who stopped
//!   moving is never left in the wrong spot (the relay stops repeating a state that stands
//!   still). It never comes after a reliable message sent later than it.

use std::collections::VecDeque;

use crate::logic::loot::Rng;

/// Largest values the command takes.
pub const MAX_MS: u32 = 2000;
pub const MAX_LOSS: u32 = 50;

/// What is simulated, each way: a round trip gets twice the latency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Conditions {
    pub latency_ms: u16,
    /// Up to this much more, at random per message.
    pub jitter_ms: u16,
    /// Percent of messages lost.
    pub loss: u8,
}

impl Conditions {
    pub fn new(latency: u32, jitter: u32, loss: u32) -> Self {
        Self {
            latency_ms: latency.min(MAX_MS) as u16,
            jitter_ms: jitter.min(MAX_MS) as u16,
            loss: loss.min(MAX_LOSS) as u8,
        }
    }

    pub fn off(&self) -> bool {
        *self == Self::default()
    }

    /// One number, so the game thread can hand them over in an atomic (0 = off).
    pub fn pack(&self) -> u64 {
        u64::from(self.latency_ms) | u64::from(self.jitter_ms) << 16 | u64::from(self.loss) << 32
    }

    pub fn unpack(v: u64) -> Self {
        Self {
            latency_ms: v as u16,
            jitter_ms: (v >> 16) as u16,
            loss: (v >> 32) as u8,
        }
    }

    /// `150 ms +30 ms, 5 % loss`.
    pub fn describe(&self) -> String {
        let mut s = format!("{} ms", self.latency_ms);
        if self.jitter_ms > 0 {
            s.push_str(&format!(" +0-{}", self.jitter_ms));
        }
        if self.loss > 0 {
            s.push_str(&format!(", {} % loss", self.loss));
        }
        s
    }
}

/// How long a lost packet takes to be sent again (s): TCP's minimum timeout, or a round trip.
pub fn retransmit(c: &Conditions) -> f64 {
    (2.0 * f64::from(c.latency_ms) / 1000.0).max(0.2)
}

/// How a message may be treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Must arrive, in order.
    Reliable,
    /// Replaced by the next one with this key (a player's state, the zone's snapshot).
    Latest(u32),
}

/// One direction of a simulated connection.
#[derive(Debug)]
pub struct Link<T> {
    rng: Rng,
    /// (arrival, message), in order.
    queue: VecDeque<(f64, T)>,
    /// Lost states waiting to be replaced: (arrival, key, message).
    lost: Vec<(f64, u32, T)>,
    /// Arrival of the last queued message: nothing overtakes it.
    last: f64,
}

impl<T> Link<T> {
    pub fn new(seed: u32) -> Self {
        // (xorshift starts slowly from small seeds.)
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..8 {
            rng.next_u32();
        }
        Self {
            rng,
            queue: VecDeque::new(),
            lost: Vec::new(),
            last: 0.0,
        }
    }

    /// A message handed in at `now` (s).
    pub fn push(&mut self, now: f64, c: &Conditions, class: Class, msg: T) {
        let lost = self.rng.chance(u32::from(c.loss));
        let jitter = if c.jitter_ms > 0 {
            f64::from(self.rng.below(u32::from(c.jitter_ms) + 1))
        } else {
            0.0
        };
        let mut at = now + (f64::from(c.latency_ms) + jitter) / 1000.0;
        if class == Class::Reliable {
            // Nothing overtakes a reliable message: lost states sent before it come first (a
            // snapshot of the zone we left must not turn up in the next one).
            self.last = self.last.max(now + f64::from(c.latency_ms) / 1000.0);
            for (_, _, m) in self.lost.drain(..) {
                self.queue.push_back((self.last, m));
            }
        }
        if let Class::Latest(key) = class {
            // A newer state: the lost one is history.
            self.lost.retain(|l| l.1 != key);
            if lost {
                self.lost.push((at + retransmit(c), key, msg));
                return;
            }
        } else if lost {
            at += retransmit(c);
        }
        at = at.max(self.last);
        self.last = at;
        self.queue.push_back((at, msg));
    }

    /// The next message that has arrived by `now`.
    pub fn pop(&mut self, now: f64) -> Option<T> {
        if self.queue.front().is_some_and(|q| q.0 <= now) {
            return self.queue.pop_front().map(|q| q.1);
        }
        let i = self.lost.iter().position(|l| l.0 <= now)?;
        Some(self.lost.remove(i).2)
    }

    /// Everything still on the way, in order (the simulation ends, or the connection does).
    pub fn drain(&mut self) -> Vec<T> {
        let mut out: Vec<T> = self.queue.drain(..).map(|q| q.1).collect();
        out.extend(self.lost.drain(..).map(|l| l.2));
        out
    }

    pub fn waiting(&self) -> usize {
        self.queue.len() + self.lost.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a link at 60 Hz: (arrival, message) of everything pushed at `send` (s).
    fn run(c: Conditions, seed: u32, sent: &[(f64, Class, u32)]) -> Vec<(f64, u32)> {
        let mut l = Link::new(seed);
        let mut out = Vec::new();
        let mut i = 0;
        for f in 0..6000 {
            let now = f64::from(f) / 60.0;
            while i < sent.len() && sent[i].0 <= now {
                l.push(now, &c, sent[i].1, sent[i].2);
                i += 1;
            }
            while let Some(m) = l.pop(now) {
                out.push((now, m));
            }
        }
        assert_eq!(l.waiting(), 0);
        out
    }

    fn reliable(n: u32, every: f64) -> Vec<(f64, Class, u32)> {
        (0..n)
            .map(|i| (f64::from(i) * every, Class::Reliable, i))
            .collect()
    }

    #[test]
    fn latency_alone_delays_everything_equally() {
        let got = run(Conditions::new(150, 0, 0), 1, &reliable(20, 0.1));
        assert_eq!(got.len(), 20);
        for (i, (t, m)) in got.iter().enumerate() {
            assert_eq!(*m, i as u32);
            let late = t - i as f64 * 0.1;
            assert!((0.149..0.19).contains(&late), "message {i}: {late}");
        }
    }

    #[test]
    fn reliable_messages_all_arrive_in_order_whatever_is_lost() {
        for seed in 1..20 {
            let got = run(Conditions::new(80, 60, 30), seed, &reliable(300, 0.02));
            let order: Vec<u32> = got.iter().map(|g| g.1).collect();
            assert_eq!(order, (0..300).collect::<Vec<_>>(), "seed {seed}");
        }
    }

    #[test]
    fn a_lost_reliable_message_costs_a_retransmission() {
        let c = Conditions::new(50, 0, 20);
        let got = run(c, 3, &reliable(200, 0.5));
        let late: Vec<f64> = got.iter().map(|(t, m)| t - f64::from(*m) * 0.5).collect();
        let slow = late.iter().filter(|l| **l > 0.24).count();
        assert!((20..70).contains(&slow), "{slow} of 200 were sent again");
        assert!(late.iter().all(|l| *l < 0.05 + retransmit(&c) + 0.04));
    }

    #[test]
    fn lost_states_are_skipped_but_the_last_one_always_arrives() {
        let c = Conditions::new(40, 10, 25);
        for seed in 1..40 {
            let sent: Vec<_> = (0..100)
                .map(|i| (f64::from(i) * 0.05, Class::Latest(7), i))
                .collect();
            let got: Vec<u32> = run(c, seed, &sent).iter().map(|g| g.1).collect();
            assert!((55..95).contains(&got.len()), "{} arrived", got.len());
            assert!(
                got.is_sorted(),
                "seed {seed}: an old state came after a newer one"
            );
            assert_eq!(got.last(), Some(&99), "seed {seed}");
        }
    }

    #[test]
    fn states_of_different_players_do_not_replace_each_other() {
        let mut l = Link::new(1);
        let c = Conditions::new(10, 0, 50);
        for k in 0..40 {
            l.push(0.0, &c, Class::Latest(k), k);
        }
        let mut got: Vec<u32> = std::iter::from_fn(|| l.pop(9.0)).collect();
        got.sort_unstable();
        assert_eq!(got, (0..40).collect::<Vec<_>>());
    }

    #[test]
    fn the_same_seed_gives_the_same_link() {
        let c = Conditions::new(30, 90, 10);
        let sent = reliable(100, 0.03);
        assert_eq!(run(c, 5, &sent), run(c, 5, &sent));
        assert_ne!(run(c, 5, &sent), run(c, 6, &sent));
    }

    #[test]
    fn no_state_arrives_after_a_reliable_message_sent_later() {
        let c = Conditions::new(20, 30, 40);
        for seed in 1..60 {
            let mut l = Link::new(seed);
            l.push(0.0, &c, Class::Latest(1), "old zone");
            l.push(0.01, &c, Class::Reliable, "new zone");
            let got: Vec<_> = std::iter::from_fn(|| l.pop(5.0)).collect();
            assert_eq!(got, vec!["old zone", "new zone"], "seed {seed}");
        }
    }

    #[test]
    fn draining_keeps_the_order() {
        let mut l = Link::new(1);
        for i in 0..5 {
            l.push(0.0, &Conditions::new(500, 0, 0), Class::Reliable, i);
        }
        assert_eq!(l.pop(0.1), None);
        assert_eq!(l.drain(), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn conditions_survive_packing_and_are_clamped() {
        let c = Conditions::new(150, 30, 5);
        assert_eq!(Conditions::unpack(c.pack()), c);
        assert_eq!(c.describe(), "150 ms +0-30, 5 % loss");
        assert!(Conditions::unpack(0).off() && Conditions::default().pack() == 0);
        assert_eq!(Conditions::new(99_999, 0, 99).latency_ms, 2000);
        assert_eq!(Conditions::new(0, 0, 99).loss, 50);
    }
}
