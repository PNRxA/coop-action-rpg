//! The fight as a game shows it: what the zone said last, with its timers running on.
//!
//! What a hand or the head does begins here when we hear of it, not when the zone began it. So a warning is seen for as
//! long as it should be, however long the message was under way, and the blow after it waits for its end. (The zone deals no blow of
//! a hand itself: every player's own game does, by this.)

use super::{Does, GiantHand, GiantSnap, Looks, Stage};

/// A timer of ours that is off by more than this is put right at once (s): we slept, or came in just now.
const OFF: f32 = 0.6;
/// A blow waits at most so long for the end of its warning.
const WAITS: f32 = 1.5;

#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub s: GiantSnap,
    /// What each hand and the head do once their warning is over.
    next: [Option<GiantHand>; 3],
    heard: bool,
}

fn warns(limb: usize, h: &GiantHand) -> bool {
    if limb < 2 {
        Does::from_num(h.does).warns()
    } else {
        Looks::from_num(h.does).warns()
    }
}

impl Seen {
    /// The zone has said how it stands at all.
    pub fn heard(&self) -> bool {
        self.heard
    }

    pub fn stage(&self) -> Stage {
        Stage::from_num(self.s.stage)
    }

    fn limb(s: &mut GiantSnap, i: usize) -> &mut GiantHand {
        match i {
            2 => &mut s.head,
            _ => &mut s.hands[i],
        }
    }

    /// The zone says how it stands.
    pub fn hears(&mut self, mut new: GiantSnap) {
        super::tame(&mut new);
        let (first, old) = (!self.heard, &mut self.s);
        self.heard = true;
        if first || old.fight != new.fight || !Stage::from_num(new.stage).busy() {
            self.next = [None; 3];
            *old = new;
            return;
        }
        // (The coming counts down for everybody by the zone's word.)
        let same = old.stage == new.stage && new.stage != Stage::Coming.num();
        if same && (old.t - new.t).abs() < OFF {
            new.t = old.t;
        }
        if (old.secs - new.secs).abs() < OFF {
            new.secs = old.secs;
        }
        for (i, next) in self.next.iter_mut().enumerate() {
            let was = *Self::limb(old, i);
            let now = Self::limb(&mut new, i);
            if was.no == now.no && was.does == now.does {
                // (A blow and its warning go on as they are seen.)
                if (was.t - now.t).abs() < OFF || warns(i, now) {
                    now.t = was.t;
                }
                continue;
            }
            let left = was.len - was.t;
            if warns(i, &was) && left > 0.0 && left < WAITS && was.no.wrapping_add(1) == now.no {
                // (Told again while it waits, it begins no later for that.)
                *next = Some(GiantHand { t: 0.0, ..*now });
                *now = was;
            } else {
                *next = None;
            }
        }
        *old = new;
    }

    /// Time goes by.
    pub fn runs(&mut self, dt: f32) {
        let s = &mut self.s;
        match Stage::from_num(s.stage) {
            Stage::Calm => return,
            Stage::Coming => {
                s.t = (s.t - dt).max(0.0);
                return;
            }
            stage => {
                s.t += dt;
                if stage.fights() {
                    s.secs += dt;
                }
            }
        }
        for (i, next) in self.next.iter_mut().enumerate() {
            let h = Self::limb(s, i);
            h.t += dt;
            if h.t >= h.len
                && let Some(n) = next.take()
            {
                *h = GiantHand {
                    t: h.t - h.len,
                    ..n
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;
    use crate::giant::fight::{Did, Fight, Now, One};
    use crate::giant::{Ground, ZONE, pose};
    use crate::math::V2;
    use coop_protocol::PlayerId;

    /// Over a connection whose messages take now 30, now 300 ms: every blow has had its whole warning.
    #[test]
    fn no_blow_is_seen_before_its_warning_is_over() {
        const DT: f32 = 1.0 / 60.0;
        let g = Ground::of(&Content::built_in().zone(ZONE).unwrap()).unwrap();
        let mut f = Fight::new(g, 7);
        let mut did = Vec::new();
        f.call(1, Some(PlayerId(1)), &mut did);
        f.hurry();
        let mut seen = Seen::default();
        let mut way: std::collections::VecDeque<(f32, GiantSnap)> = [].into();
        let mut warned = [0.0f32; 2];
        let mut blows = 0;
        let (mut now, mut dice) = (0.0f32, 5u32);
        while now < 150.0 {
            now += DT;
            did.clear();
            let people = [One {
                id: PlayerId(1),
                feet: V2::new(g.mid + 220.0 * (now * 0.3).sin(), g.floor),
                stands: true,
            }];
            let here = Now {
                people: &people,
                left: [1.0; 6],
                ravels: 0,
            };
            f.tick(DT, &here, &mut did);
            if did.contains(&Did::Say) {
                dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let late = 0.03 + (dice >> 16) as f32 % 270.0 / 1000.0;
                // (In order, as the connection keeps them.)
                let at = way.back().map_or(0.0, |w| w.0).max(now + late);
                way.push_back((at, f.s.clone()));
            }
            while way.front().is_some_and(|w| w.0 <= now) {
                seen.hears(way.pop_front().unwrap().1);
            }
            seen.runs(DT);
            for side in 0..2 {
                let h = seen.s.hands[side];
                let does = Does::from_num(h.does);
                if matches!(does, Does::Lift | Does::Tap | Does::Draw) {
                    warned[side] += DT;
                } else {
                    let live = pose::strike(&g, side, &h, DT);
                    if live.is_some() && warned[side] > 0.0 {
                        blows += 1;
                        assert!(warned[side] >= 0.84, "{does:?} after {:.2} s", warned[side]);
                    }
                    if live.is_some() || matches!(does, Does::Grip) {
                        warned[side] = 0.0;
                    }
                }
            }
        }
        assert!(blows > 15, "{blows} blows");
        // It hasn't fallen behind for that.
        assert!((seen.s.secs - f.s.secs).abs() < 0.7);
    }

    #[test]
    fn whoever_comes_late_sees_it_as_it_stands() {
        let s = GiantSnap {
            stage: Stage::Haul.num(),
            t: 40.0,
            secs: 200.0,
            fight: 9,
            ..Default::default()
        };
        let mut seen = Seen::default();
        assert!(!seen.heard());
        seen.hears(s.clone());
        seen.runs(0.5);
        assert_eq!((seen.stage(), seen.s.t), (Stage::Haul, 40.5));
        // Told again a little later, it doesn't jump; a long way off, it does.
        seen.hears(GiantSnap {
            t: 40.2,
            ..s.clone()
        });
        assert_eq!(seen.s.t, 40.5);
        seen.hears(GiantSnap {
            t: 60.0,
            ..s.clone()
        });
        assert_eq!(seen.s.t, 60.0);
        seen.hears(GiantSnap::default());
        assert_eq!(seen.stage(), Stage::Calm);
    }
}
