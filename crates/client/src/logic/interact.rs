//! The interaction arbiter: one Up press, one target, one prompt.
//!
//! Props (chests, levers, signs, shrines, waypoints, hub stations), quest NPCs, production
//! stations and resource nodes all answer Up. Each system reports the things the player is in
//! reach of as [`Candidate`]s; [`pick`] chooses exactly one, and only that system shows its
//! prompt and reacts to the press. Revive (hold Interact) uses another input and is never a
//! candidate here.
//!
//! Rules, in order:
//! 1. Out of reach (horizontal `reach`, vertical `above` / `below` the feet) never wins.
//! 2. Something you can use beats something that only explains why you can't (a node that needs
//!    a higher level or is growing back).
//! 3. The nearest wins, measured horizontally, with a [`BEHIND_PENALTY`] for targets behind the
//!    player (so the one you face wins when two are about equally close).
//! 4. Ties (within 0.5 px): by [`Source`] order (NPC, station, prop, node), then by index.
//!
//! Other players (Up: trade) are candidates too, but only win when nothing else is in reach,
//! so a friend standing at the merchant never takes the merchant's Up press. Your own companion
//! (Up: pet it) comes after even them.

use super::math::V2;

/// Extra distance (px) a target behind the player counts as.
pub const BEHIND_PENALTY: f32 = 10.0;
/// Below this offset (px) a target counts as straight ahead, not behind.
const AHEAD_SLACK: f32 = 3.0;

/// Which system a candidate belongs to; also the tie-break order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Npc,
    Station,
    Prop,
    Node,
    /// A Lantern Trial's lantern (take, set down, deliver).
    Trial,
    /// Something in a lodging (a seat, the trophy board, the mirror, a rack...).
    Lodging,
    /// Another player (trade).
    Player,
    /// Your own companion (a petting): it is always beside you, so it only wins when nothing and
    /// nobody else is in reach.
    Companion,
}

/// What the player is in reach of: `index` is the owning system's own index.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub source: Source,
    pub index: usize,
    /// Anchor (feet / base) of the target.
    pub pos: V2,
    /// Horizontal reach (px).
    pub reach: f32,
    /// How far above the target's anchor the player's feet may be (px).
    pub above: f32,
    /// How far below it (px).
    pub below: f32,
    /// False when Up would only explain why it can't be used yet.
    pub usable: bool,
}

impl Candidate {
    pub fn new(source: Source, index: usize, pos: V2, reach: f32) -> Self {
        Self {
            source,
            index,
            pos,
            reach,
            above: 24.0,
            below: 8.0,
            usable: true,
        }
    }

    pub fn vertical(mut self, above: f32, below: f32) -> Self {
        self.above = above;
        self.below = below;
        self
    }

    pub fn usable(mut self, usable: bool) -> Self {
        self.usable = usable;
        self
    }

    /// In reach of feet at `feet`.
    pub fn in_reach(&self, feet: V2) -> bool {
        (self.pos.x - feet.x).abs() <= self.reach
            && feet.y >= self.pos.y - self.above
            && feet.y <= self.pos.y + self.below
    }
}

/// The chosen target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Target {
    pub source: Source,
    pub index: usize,
}

/// Picks the one target Up acts on for a player at `feet` facing `facing` (-1 / +1).
pub fn pick(feet: V2, facing: f32, cands: &[Candidate]) -> Option<Target> {
    let score = |c: &Candidate| {
        let dx = c.pos.x - feet.x;
        let behind = dx * facing.signum() < -AHEAD_SLACK;
        dx.abs() + if behind { BEHIND_PENALTY } else { 0.0 }
    };
    // Things and people of the world first, then other players, then your companion.
    let rank = |c: &Candidate| match c.source {
        Source::Companion => 2,
        Source::Player => 1,
        _ => 0,
    };
    let best = cands.iter().filter(|c| c.in_reach(feet)).map(rank).min();
    cands
        .iter()
        .filter(|c| c.in_reach(feet) && Some(rank(c)) == best)
        .min_by(|a, b| {
            (!a.usable)
                .cmp(&!b.usable)
                .then_with(|| {
                    let (sa, sb) = (score(a), score(b));
                    if (sa - sb).abs() <= 0.5 {
                        std::cmp::Ordering::Equal
                    } else {
                        sa.total_cmp(&sb)
                    }
                })
                .then_with(|| a.source.cmp(&b.source))
                .then_with(|| a.index.cmp(&b.index))
        })
        .map(|c| Target {
            source: c.source,
            index: c.index,
        })
}

/// The arbiter's verdict for this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Verdict {
    pub target: Option<Target>,
    /// Up was pressed this tick and gameplay input is free (no menu, dialogue, overlay...).
    pub pressed: bool,
}

impl Verdict {
    /// The index of `source`'s chosen target, if it won.
    pub fn of(&self, source: Source) -> Option<usize> {
        self.target.filter(|t| t.source == source).map(|t| t.index)
    }

    /// `source`'s target `index` was pressed this tick.
    pub fn pressed_on(&self, source: Source, index: usize) -> bool {
        self.pressed && self.of(source) == Some(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(source: Source, index: usize, x: f32, reach: f32) -> Candidate {
        Candidate::new(source, index, V2::new(x, 100.0), reach)
    }

    const FEET: V2 = V2 { x: 100.0, y: 100.0 };

    #[test]
    fn nearest_in_reach_wins() {
        let cs = [
            c(Source::Prop, 0, 120.0, 20.0),
            c(Source::Npc, 0, 112.0, 20.0),
        ];
        assert_eq!(
            pick(FEET, 1.0, &cs),
            Some(Target {
                source: Source::Npc,
                index: 0
            })
        );
        // Out of reach never wins, even alone.
        assert_eq!(pick(FEET, 1.0, &[c(Source::Prop, 0, 130.0, 20.0)]), None);
    }

    #[test]
    fn facing_breaks_near_ties() {
        // Station 6 px behind, NPC 12 px ahead: facing the NPC picks it ...
        let cs = [
            c(Source::Station, 0, 94.0, 36.0),
            c(Source::Npc, 0, 112.0, 20.0),
        ];
        assert_eq!(pick(FEET, 1.0, &cs).unwrap().source, Source::Npc);
        // ... facing the station picks the station.
        assert_eq!(pick(FEET, -1.0, &cs).unwrap().source, Source::Station);
        // Something far ahead doesn't beat something right behind.
        let cs = [
            c(Source::Prop, 0, 98.0, 20.0),
            c(Source::Npc, 0, 118.0, 20.0),
        ];
        assert_eq!(pick(FEET, 1.0, &cs).unwrap().source, Source::Prop);
    }

    #[test]
    fn exact_ties_are_deterministic() {
        let a = c(Source::Node, 3, 110.0, 30.0);
        let b = c(Source::Station, 1, 110.0, 30.0);
        let d = c(Source::Node, 1, 110.0, 30.0);
        for order in [[a, b, d], [d, b, a], [b, a, d]] {
            assert_eq!(
                pick(FEET, 1.0, &order),
                Some(Target {
                    source: Source::Station,
                    index: 1
                })
            );
        }
        let order = [a, d];
        assert_eq!(pick(FEET, 1.0, &order).unwrap().index, 1);
    }

    #[test]
    fn usable_beats_gated() {
        let cs = [
            c(Source::Node, 0, 101.0, 30.0).usable(false),
            c(Source::Prop, 0, 118.0, 20.0),
        ];
        assert_eq!(pick(FEET, 1.0, &cs).unwrap().source, Source::Prop);
        // A gated node alone still wins (its prompt explains why).
        assert_eq!(pick(FEET, 1.0, &cs[..1]).unwrap().source, Source::Node);
    }

    #[test]
    fn vertical_reach() {
        // A tall prop whose anchor is 40 px below the feet (standing on its top step).
        let tall = Candidate::new(Source::Prop, 0, V2::new(100.0, 140.0), 20.0);
        assert!(!tall.in_reach(FEET));
        assert!(tall.vertical(48.0, 8.0).in_reach(FEET));
        // On a ledge above the player: out of reach.
        let ledge = Candidate::new(Source::Prop, 0, V2::new(100.0, 60.0), 20.0);
        assert!(!ledge.in_reach(FEET));
    }

    #[test]
    fn verdict_routes_the_press_to_one_system() {
        let v = Verdict {
            target: Some(Target {
                source: Source::Npc,
                index: 2,
            }),
            pressed: true,
        };
        assert!(v.pressed_on(Source::Npc, 2));
        assert!(!v.pressed_on(Source::Npc, 1));
        assert!(!v.pressed_on(Source::Prop, 2));
        assert_eq!(v.of(Source::Station), None);
    }

    #[test]
    fn players_and_companions_only_win_when_nothing_else_is_in_reach() {
        let me = V2::new(100.0, 100.0);
        let npc = Candidate::new(Source::Npc, 0, V2::new(130.0, 100.0), 40.0);
        let friend = Candidate::new(Source::Player, 0, V2::new(104.0, 100.0), 40.0);
        // The friend is closer, but the NPC (in reach) keeps the Up press.
        assert_eq!(
            pick(me, 1.0, &[friend, npc]).map(|t| t.source),
            Some(Source::Npc)
        );
        assert_eq!(
            pick(me, 1.0, &[friend]).map(|t| t.source),
            Some(Source::Player)
        );
        // Your companion, always at your feet, comes after both.
        let pet = Candidate::new(Source::Companion, 0, me, 24.0);
        for (cands, want) in [
            (vec![pet, friend, npc], Source::Npc),
            (vec![pet, friend], Source::Player),
            (vec![pet, npc.usable(false)], Source::Npc),
            (vec![pet], Source::Companion),
        ] {
            assert_eq!(pick(me, 1.0, &cands).map(|t| t.source), Some(want));
        }
        for source in [
            Source::Npc,
            Source::Station,
            Source::Prop,
            Source::Node,
            Source::Trial,
            Source::Lodging,
        ] {
            let thing = Candidate::new(source, 3, V2::new(118.0, 100.0), 20.0);
            let far = Candidate::new(source, 3, V2::new(160.0, 100.0), 20.0);
            let win = |c: Candidate| pick(me, 1.0, &[pet, c]).map(|t| t.source);
            assert_eq!(win(thing), Some(source), "{source:?} in reach");
            assert_eq!(win(far), Some(Source::Companion), "{source:?} out of reach");
        }
        // An NPC out of reach doesn't block the trade.
        let far = Candidate::new(Source::Npc, 0, V2::new(300.0, 100.0), 40.0);
        assert_eq!(
            pick(me, 1.0, &[far, friend]).map(|t| t.source),
            Some(Source::Player)
        );
    }
}
