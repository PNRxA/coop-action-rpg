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
//!
//! Up is also where slashes and shots are aimed, so [`UpPress`] decides whether a press of it
//! means "use this": never during or right after an attack, and one that an attack follows
//! within a moment was aim too.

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
    /// Something at the giant's landing (its lanterns, the winches, the bell), and the way down to it.
    Giant,
    /// Something of the Dead Mile: the cart, a can, a winch, a dead lamp.
    Haul,
    /// A dead lamp post and what belongs to it, or a lamp somebody built there.
    Lamp,
    /// The afterlight before a boss's hall.
    Afterlight,
    /// Something in a lodging (a seat, the trophy board, the mirror, a rack...).
    Lodging,
    /// The spade of whoever has a treasure chart in hand (index 0, always where they stand), and the
    /// caches it finds.
    Dig,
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
    // Things and people of the world first, then a spade, other players, and your companion.
    let rank = |c: &Candidate| match c.source {
        Source::Companion => 3,
        Source::Player => 2,
        // (A spade is always in reach: everything there is to use comes first, people and pets don't.)
        Source::Dig if c.index == 0 => 1,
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

/// Up acts this long after it went down (5 frames; an attack until then makes it aim). Short
/// enough that a talk still seems to open on the press.
pub const UP_GRACE: f32 = 0.075;
/// With a ranged weapon Up is held to aim before the shot: there it acts when let go, or after
/// this long.
pub const UP_GRACE_RANGED: f32 = 0.25;
/// Up pressed this soon after an attack still belongs to it (between two slashes).
pub const AFTER_ATTACK: f32 = 0.12;

/// The keys and the weapon this tick, for [`UpPress::step`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UpKeys {
    pub pressed: bool,
    pub held: bool,
    /// Attack is down, a swing runs, or a ranged weapon is up.
    pub attacking: bool,
    /// A ranged weapon is wielded.
    pub ranged: bool,
    /// The player's timing option (1..=3; less counts as 1): how much longer the waits are while
    /// Up stays down, for hands that reach the attack button later.
    pub timing: f32,
}

/// Tells an Up that uses something from one that aims.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UpPress {
    /// The press that waits: what it was for, and when.
    waiting: Option<(Target, f32)>,
    attacked: Option<f32>,
}

impl UpPress {
    /// One tick at time `now` (s) with `target` in reach. Returns what Up uses now.
    pub fn step(&mut self, now: f32, k: UpKeys, target: Option<Target>) -> Option<Target> {
        if k.attacking {
            self.attacked = Some(now);
            self.waiting = None;
            return None;
        }
        // (A second press while one waits doesn't start the wait anew.)
        if k.pressed
            && self.waiting.is_none()
            && self
                .attacked
                .is_none_or(|t| now - t >= AFTER_ATTACK * k.timing.max(1.0))
        {
            // (A companion waits for the end of the tap itself: `companion::Tap`.)
            if target.is_some_and(|t| t.source == Source::Companion) {
                return target;
            }
            self.waiting = target.map(|t| (t, now));
        }
        let (t, since) = self.waiting?;
        let aims = k.ranged && k.held;
        let longer = if k.held { k.timing.max(1.0) } else { 1.0 };
        let grace = longer * if aims { UP_GRACE_RANGED } else { UP_GRACE };
        if now - since < grace {
            return None;
        }
        self.waiting = None;
        // What was in reach at the press, also a step past it. (Players come and go: only one
        // still in reach.)
        (t.source != Source::Player || target == Some(t)).then_some(t)
    }

    /// Something else has the keys (a menu, a talk): the press that waits is void.
    pub fn drop_press(&mut self) {
        self.waiting = None;
    }
}

/// What a shut gate waits for, for whoever stands before it. `left`: the foes that keep it shut, `boss`: the
/// name of one among them that is no "1 left". A boss's own gate and a trial's speak for themselves.
pub fn gate_words(
    trigger: &super::zone::GateTrigger,
    left: usize,
    boss: Option<&str>,
) -> Option<String> {
    use super::zone::GateTrigger::{Boss, Clear, Lever, Room, RoomLatch, Trial};
    match trigger {
        Lever(_) => Some("Shut: a lever opens this gate".to_owned()),
        Room(_) | RoomLatch(_) => Some(format!("Shut while foes are near: {left} left")),
        Clear if boss.is_some() => boss.map(|b| {
            let name = b.strip_prefix("The ").unwrap_or(b);
            format!("Shut while the {name} stands")
        }),
        Clear => Some(format!("Shut while foes are here: {left} left")),
        Boss | Trial(_) => None,
    }
    .filter(|_| left > 0 || matches!(trigger, Lever(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NPC: Target = Target {
        source: Source::Npc,
        index: 0,
    };

    /// Plays frames at 60 Hz: Up is down in `up`, attack in `attack` (frame ranges). Returns
    /// the frame something was used in.
    fn play(up: &[(i32, i32)], attack: &[(i32, i32)], ranged: bool) -> Option<i32> {
        let down = |r: &[(i32, i32)], f: i32| r.iter().any(|(a, b)| (*a..*b).contains(&f));
        let mut u = UpPress::default();
        (0..120).find(|&f| {
            let k = UpKeys {
                pressed: down(up, f) && !down(up, f - 1),
                held: down(up, f),
                attacking: down(attack, f),
                ranged,
                timing: 1.0,
            };
            u.step(10.0 + f as f32 / 60.0, k, Some(NPC)).is_some()
        })
    }

    #[test]
    fn up_alone_uses_within_a_few_frames() {
        assert_eq!(play(&[(5, 9)], &[], false), Some(10));
        assert_eq!(play(&[(5, 100)], &[], false), Some(10), "held on");
        // With a bow: a tap as promptly, a long one when let go, a hold in the end.
        assert_eq!(play(&[(5, 9)], &[], true), Some(10));
        assert_eq!(play(&[(5, 13)], &[], true), Some(13));
        assert_eq!(play(&[(5, 100)], &[], true), Some(20));
        // Tapped twice in a hurry: once, and no later.
        assert_eq!(play(&[(5, 7), (8, 10)], &[], false), Some(10));
    }

    #[test]
    fn up_with_an_attack_uses_nothing() {
        for ranged in [false, true] {
            // Attack held, then Up; both at once; Up a few frames ahead.
            assert_eq!(play(&[(10, 30)], &[(5, 20)], ranged), None);
            assert_eq!(play(&[(5, 30)], &[(5, 20)], ranged), None);
            for lead in 1..5 {
                assert_eq!(play(&[(5, 30)], &[(5 + lead, 20)], ranged), None, "{lead}");
                // (Up let go before the attack, too.)
                assert_eq!(play(&[(5, 6)], &[(5 + lead, 20)], ranged), None, "{lead}");
            }
            // Between two slashes, and right after the last.
            assert_eq!(play(&[(22, 40)], &[(5, 20), (30, 45)], ranged), None);
            assert_eq!(play(&[(25, 40)], &[(5, 20)], ranged), None);
            // A moment later Up is "use" again.
            assert!(play(&[(33, 36)], &[(5, 20)], ranged).is_some());
        }
        // An archer looks up for longer before shooting.
        assert_eq!(play(&[(5, 40)], &[(18, 30)], true), None);
    }

    #[test]
    fn longer_windows_wait_longer_for_the_attack() {
        // Up held; the frame it is used in, with the timing option at `timing`.
        let used = |ranged, held_for: i32, timing| {
            let mut u = UpPress::default();
            (0..120).find(|&f| {
                let k = UpKeys {
                    pressed: f == 0,
                    held: f < held_for,
                    attacking: false,
                    ranged,
                    timing,
                };
                u.step(10.0 + f as f32 / 60.0, k, Some(NPC)).is_some()
            })
        };
        let (usual, slow) = (used(true, 100, 1.0).unwrap(), used(true, 100, 3.0).unwrap());
        assert!((slow - 3 * usual).abs() <= 3, "{usual} {slow}");
        assert_eq!(used(false, 100, 0.0), used(false, 100, 1.0));
        assert_eq!(
            used(false, 5, 3.0),
            used(false, 5, 1.0),
            "a tap as promptly"
        );
    }

    #[test]
    fn the_press_keeps_its_target() {
        let up = UpKeys {
            pressed: true,
            held: true,
            ..UpKeys::default()
        };
        let friend = Target {
            source: Source::Player,
            index: 0,
        };
        // Running past the townsperson: the press was for them.
        let mut u = UpPress::default();
        assert_eq!(u.step(1.0, up, Some(NPC)), None);
        assert_eq!(u.step(1.1, UpKeys::default(), None), Some(NPC));
        assert_eq!(u.step(1.2, UpKeys::default(), Some(NPC)), None, "once");
        // A friend who walked off isn't asked to trade.
        assert_eq!(u.step(2.0, up, Some(friend)), None);
        assert_eq!(u.step(2.1, UpKeys::default(), None), None);
        // Nothing in reach at the press: nothing later. A menu voids it.
        assert_eq!(u.step(3.0, up, None), None);
        assert_eq!(u.step(3.1, UpKeys::default(), Some(NPC)), None);
        assert_eq!(u.step(4.0, up, Some(NPC)), None);
        u.drop_press();
        assert_eq!(u.step(4.1, UpKeys::default(), Some(NPC)), None);
    }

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

    /// Petting has a tap rule of its own, measured from the press: Up reaches it at once.
    #[test]
    fn a_companion_hears_of_up_at_once_but_not_in_a_fight() {
        let pet = Some(Target {
            source: Source::Companion,
            index: 0,
        });
        let up = UpKeys {
            pressed: true,
            held: true,
            ranged: true,
            ..UpKeys::default()
        };
        let mut u = UpPress::default();
        assert_eq!(u.step(1.0, up, pet), pet);
        let shot = UpKeys {
            attacking: true,
            ..up
        };
        assert_eq!(u.step(2.0, shot, pet), None);
        assert_eq!(u.step(2.05, up, pet), None, "right after a shot");
    }

    /// The Crucible Hall's gate waits for everybody within 40 tiles, and its only sign stood behind it.
    #[test]
    fn a_shut_gate_says_what_it_waits_for() {
        use crate::logic::zone::{GateTrigger, ObjKind};
        let mut shut = 0;
        for z in crate::logic::barriers::world().zones.values() {
            for o in &z.objects {
                let ObjKind::Gate(t) = &o.kind else {
                    continue;
                };
                if matches!(t, GateTrigger::Boss | GateTrigger::Trial(_)) {
                    continue;
                }
                shut += 1;
                let words = gate_words(t, 3, None).unwrap();
                let says = words.contains("lever") || words.contains("3 left");
                assert!(says, "{}: {words}", z.id);
            }
        }
        assert!(shut > 10, "{shut}");
        assert_eq!(
            gate_words(&GateTrigger::Room(9), 0, None),
            None,
            "about to open"
        );
        assert_eq!(gate_words(&GateTrigger::Boss, 1, None), None);
        // The way on behind the Great Kiln said "1 left" of the Kilnwraith.
        for (boss, said) in [
            ("Kilnwraith", "Kilnwraith"),
            ("The Falselight", "Falselight"),
        ] {
            assert_eq!(
                gate_words(&GateTrigger::Clear, 1, Some(boss)),
                Some(format!("Shut while the {said} stands"))
            );
        }
    }
}
