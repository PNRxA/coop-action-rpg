//! Where the giant's hands and head are, what of it one can stand on, and where a blow of its falls: functions of its
//! state and of nothing else.
//!
//! Heights (`up`) are px over the landing's floor; a hand's place is the middle of its palm. The numbers are those of its
//! drawing (`tools/artgen/redraw/fathom_*.py`): change both.

use super::{Does, Ground, Looks, Part, Stage};
use crate::math::{Rect, V2, between};
use crate::weight::Tilt;
use coop_protocol::{GiantHand, GiantSnap};

/// A hand that lies on the floor: how far it reaches to each side, and the top of its knuckles.
pub const HAND_HALF: f32 = 66.0;
pub const KNUCKLES: f32 = 40.0;
/// How near to its middle and how far from it a hand goes.
pub const NEAREST: f32 = 128.0;
pub const FARTHEST: f32 = 380.0;
/// How high a hand is lifted for a slap, and how deep down it is when it is away.
pub const LIFTED: f32 = 170.0;
pub const DEEP: f32 = -190.0;
/// How long a slap falls, and how long after that whoever is under it is struck (s).
pub const FALLS: f32 = 0.12;
pub const STRUCK: f32 = 0.10;
/// Where the fingers of a drumming hand come down (from its middle, for the right hand), when, and how wide.
pub const TAPS: [(f32, f32); 4] = [(-44.0, 0.06), (-15.0, 0.34), (14.0, 0.62), (43.0, 0.90)];
pub const TAP_HALF: f32 = 14.0;

/// Its chin over the floor in the parts of the fight, and how long it takes from one to the next.
const CHIN: [f32; 3] = [-72.0, -20.0, 26.0];
const CHIN_DEEP: f32 = -300.0;
pub const RISES: f32 = 3.0;

/// The head, from its chin: crown, eyes, temples.
pub const CROWN: f32 = 206.0;
pub const EYES: f32 = 105.0;
pub const TEMPLE: V2 = V2::new(112.0, 107.0);
/// What of its head one can stand on: three roofs, and the windings of the old line on either side of its seal. From the
/// middle, over the chin, and half as wide as they are.
pub const ROOFS: [(f32, f32, f32); 5] = [
    (-62.0, 246.0, 20.0),
    (-6.0, 252.0, 24.0),
    (58.0, 246.0, 18.0),
    (-52.0, 162.0, 30.0),
    (64.0, 162.0, 30.0),
];
/// The seal of the old line, on its brow.
pub const SEAL: V2 = V2::new(6.0, 158.0);

fn ease(k: f32) -> f32 {
    let k = between(k, 0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// The sign of a side: left -1, right 1.
pub fn sign(side: usize) -> f32 {
    if side & 1 == 0 { -1.0 } else { 1.0 }
}

/// A hand at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    pub side: usize,
    pub does: Does,
    pub x: f32,
    pub up: f32,
    /// Share of its move that is over.
    pub k: f32,
}

impl Hand {
    /// It lies so still that one can stand on it and strike its knot.
    pub fn rests(&self) -> bool {
        self.does.lies() && self.up <= 0.5
    }

    pub fn at(&self, g: &Ground) -> V2 {
        V2::new(self.x, g.floor - self.up)
    }
}

/// Hand `side` as `h` says.
pub fn hand(side: usize, h: &GiantHand) -> Hand {
    let does = Does::from_num(h.does);
    let len = h.len.max(0.05);
    let k = between(h.t / len, 0.0, 1.0);
    let (x, up) = match does {
        Does::Away => (h.to, DEEP),
        Does::Rise => {
            // Up past the edge, and down onto it.
            let up = if k < 0.7 {
                lerp(DEEP, 62.0, ease(k / 0.7))
            } else {
                62.0 * (1.0 - ((k - 0.7) / 0.18).min(1.0).powi(2))
            };
            (h.to, up)
        }
        Does::Grip | Does::Tap | Does::Drum | Does::Cock | Does::Flick | Does::Open => (h.to, 0.0),
        Does::Shift | Does::Flinch => {
            let high = if does == Does::Flinch { 84.0 } else { 40.0 };
            let arc = 4.0 * k * (1.0 - k);
            (lerp(h.from, h.to, ease(k)), high * arc)
        }
        // (It follows whoever it is meant for in the first half, then it stands still.)
        Does::Lift => (lerp(h.from, h.to, ease(k / 0.6)), LIFTED * ease(k / 0.75)),
        Does::Slap => {
            let fell = between(h.t / FALLS, 0.0, 1.0);
            (h.to, LIFTED * (1.0 - fell * fell))
        }
        Does::Draw => (lerp(h.from, h.to, ease(k / 0.7)), 10.0 * ease(k / 0.7)),
        Does::Sweep => {
            // (Slowly at first: it weighs a ton.)
            let way = if k < 0.25 {
                2.0 * k * k
            } else {
                0.125 + (k - 0.25) * (0.875 / 0.75)
            };
            (lerp(h.from, h.to, way), 0.0)
        }
        Does::Haul => (h.to, 150.0),
        Does::Reach => {
            let up = lerp(0.0, 74.0, ease(k / 0.5)) - lerp(0.0, 14.0, ease((k - 0.5) / 0.5));
            (lerp(h.from, h.to, ease(k)), up)
        }
        Does::Cover => (h.to, 46.0),
        Does::Give => (h.to, 0.0),
        Does::Sink => (lerp(h.from, h.to, k), lerp(0.0, DEEP, k * k)),
        Does::Wave => (h.to, lerp(DEEP, -30.0, ease(k / 0.25))),
    };
    Hand {
        side,
        does,
        x,
        up,
        k,
    }
}

pub fn hands(s: &GiantSnap) -> [Hand; 2] {
    [hand(0, &s.hands[0]), hand(1, &s.hands[1])]
}

/// Its chin over the floor.
pub fn chin(s: &GiantSnap) -> f32 {
    let k = ease(s.t / RISES);
    match Stage::from_num(s.stage) {
        Stage::Calm | Stage::Coming => CHIN_DEEP,
        Stage::Rising => lerp(CHIN_DEEP, CHIN[0], ease((s.t - 2.5) / 4.0)),
        Stage::Hands => CHIN[0],
        Stage::Haul => lerp(CHIN[0], CHIN[1], k),
        Stage::Over => lerp(CHIN[1], CHIN[2], k),
        // It stays a while, and goes slowly.
        Stage::LetsGo => lerp(CHIN[2], CHIN_DEEP, ease((s.t - 9.0) / 6.0)),
        // (From wherever it was: `from` of the head keeps that.)
        Stage::Goes => lerp(s.head.from, CHIN_DEEP, ease((s.t - 2.0) / 5.0)),
    }
}

/// The body of a foe that is this part of it: where its feet are and how large it is. `None`: there is nothing to
/// strike now.
pub fn part(s: &GiantSnap, g: &Ground, p: Part) -> Option<Rect> {
    let stage = Stage::from_num(s.stage);
    if !stage.fights() || s.shut & (1 << p as u8) != 0 {
        return None;
    }
    let at = |x: f32, up: f32, w: f32, h: f32| Rect::from_feet(V2::new(x, g.floor - up), w, h);
    let side = usize::from(matches!(p, Part::KnotRight | Part::SnagRight));
    match p {
        Part::KnotLeft | Part::KnotRight => {
            let h = hand(side, &s.hands[side]);
            match h.does {
                // (It is after the lamp: any blow on the hand tells.)
                Does::Reach | Does::Cover => Some(at(h.x, (h.up - 6.0).max(0.0), 96.0, 60.0)),
                _ if h.rests() && stage == Stage::Hands => {
                    Some(at(h.x + wrist(side), 0.0, 44.0, 44.0))
                }
                _ => None,
            }
        }
        Part::SnagLeft | Part::SnagRight => (stage < Stage::Over).then(|| {
            let up = chin(s) + TEMPLE.y;
            at(g.mid + sign(side) * TEMPLE.x, up - 16.0, 34.0, 36.0)
        }),
        Part::Keeping => (stage == Stage::Over).then(|| at(g.mid, 0.0, 88.0, 84.0)),
        Part::Line => (stage == Stage::Over).then(|| {
            let up = chin(s) + SEAL.y;
            at(g.mid + SEAL.x, up, 34.0, 38.0)
        }),
    }
}

/// From the middle of hand `side` to its wrist: outwards. (Its arms come down in a wide bow.)
pub fn wrist(side: usize) -> f32 {
    sign(side) * 70.0
}

/// Something of it that holds whoever stands on it, from above only: a top edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ledge {
    /// The same one from one moment to the next.
    pub id: u8,
    /// Its middle, and its top.
    pub at: V2,
    pub half: f32,
}

/// The steps in a sleeve: how far out from the wrist, and how high, when the hand lies.
const STEPS: [(f32, f32); 3] = [(14.0, 74.0), (42.0, 108.0), (66.0, 142.0)];

/// How many [`ledges`] there can be.
pub const LEDGES: usize = 2 * (1 + STEPS.len()) + ROOFS.len();

/// What of it one can stand on now.
pub fn ledges(s: &GiantSnap, g: &Ground, mut f: impl FnMut(Ledge)) {
    let stage = Stage::from_num(s.stage);
    if stage == Stage::Calm || stage == Stage::Coming {
        return;
    }
    let mut out = |id: usize, x: f32, up: f32, half: f32| {
        f(Ledge {
            id: id as u8,
            at: V2::new(x, g.floor - up),
            half,
        });
    };
    for h in hands(s) {
        let first = h.side * (1 + STEPS.len());
        // (A hand that goes up slowly takes along whoever stands on it. One that falls leaves them.)
        let still = h.rests()
            || matches!(h.does, Does::Lift | Does::Reach | Does::Cover)
            || h.does == Does::Draw && h.k < 0.35;
        if !still {
            continue;
        }
        out(first, h.x, h.up + KNUCKLES, 48.0);
        if h.rests() {
            let from = h.x + wrist(h.side);
            for (i, (dx, up)) in STEPS.into_iter().enumerate() {
                let x = from + sign(h.side) * dx;
                // (One in the wall holds nobody.)
                if x > g.left + 8.0 && x < g.right - 8.0 {
                    out(first + 1 + i, x, up, 18.0);
                }
            }
        }
    }
    let chin = chin(s);
    let first = 2 * (1 + STEPS.len());
    for (i, (dx, up, half)) in ROOFS.into_iter().enumerate() {
        out(first + i, g.mid + dx, chin + up, half);
    }
}

/// A blow of a hand that strikes now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    pub area: Rect,
    /// Which one of the move's (a drumming hand has four).
    pub nth: u8,
    pub how: Blow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blow {
    Slap,
    Sweep,
    Finger,
    Shake,
}

impl Blow {
    /// Harm before the level of the fight. (As much as its other foes' of the same weight: whoever is under a ton of hand
    /// has made a mistake, but not their last.)
    pub fn damage(self) -> i32 {
        match self {
            Self::Slap => 7,
            Self::Sweep | Self::Finger => 5,
            Self::Shake => 2,
        }
    }

    /// How hard it throws whoever it meets.
    pub fn knock(self) -> f32 {
        match self {
            Self::Slap | Self::Sweep => 1.6,
            Self::Finger => 1.0,
            Self::Shake => 1.3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Slap => "fathom_slap",
            Self::Sweep => "fathom_sweep",
            Self::Finger => "fathom_drum",
            Self::Shake => "fathom_shake",
        }
    }
}

/// `x` where hand `side` can lie.
pub fn within(g: &Ground, side: usize, x: f32) -> f32 {
    g.mid + sign(side) * between((x - g.mid) * sign(side), NEAREST, FARTHEST)
}

/// How far a sweep goes at most.
const SWEEP_FAR: f32 = 340.0;

/// Where a sweep of hand `side` from `x` ends: the longer way.
pub fn sweep_to(g: &Ground, side: usize, x: f32) -> f32 {
    let inner = within(g, side, g.mid);
    let outer = within(g, side, g.mid + sign(side) * FARTHEST);
    let to = if (x - inner).abs() > (x - outer).abs() {
        inner
    } else {
        outer
    };
    x + between(to - x, -SWEEP_FAR, SWEEP_FAR)
}

/// Where hand `side` strikes in the step that ended `h.t` seconds into its move and took `dt`.
pub fn strike(g: &Ground, side: usize, h: &GiantHand, dt: f32) -> Option<Strike> {
    let now = hand(side, h);
    let floor = |x0: f32, x1: f32, up: f32| Rect::new(x0, g.floor - up, x1 - x0, up);
    match now.does {
        Does::Slap => {
            let live = h.t >= FALLS && h.t - dt < FALLS + STRUCK;
            live.then(|| Strike {
                area: floor(now.x - HAND_HALF, now.x + HAND_HALF, 40.0),
                nth: 0,
                how: Blow::Slap,
            })
        }
        Does::Sweep => {
            // (Over all of its way in this step.)
            let was = GiantHand {
                t: (h.t - dt).max(0.0),
                ..*h
            };
            let was = hand(side, &was).x;
            let (a, b) = (was.min(now.x), was.max(now.x));
            (now.k < 1.0).then(|| Strike {
                area: floor(a - HAND_HALF + 14.0, b + HAND_HALF - 14.0, 26.0),
                nth: 0,
                how: Blow::Sweep,
            })
        }
        Does::Drum => TAPS.iter().enumerate().find_map(|(i, (dx, at))| {
            let live = h.t >= *at && h.t - dt < at + STRUCK;
            live.then(|| {
                let x = tap(side, now.x, *dx);
                Strike {
                    // (Not as high as its knuckles: whoever stands on them isn't meant.)
                    area: floor(x - TAP_HALF, x + TAP_HALF, 38.0),
                    nth: i as u8,
                    how: Blow::Finger,
                }
            })
        }),
        _ => None,
    }
}

/// Where the finger `dx` from the middle of a hand at `x` comes down.
pub fn tap(side: usize, x: f32, dx: f32) -> f32 {
    x + sign(side) * dx
}

/// Whoever is on its roofs or right over them when it shakes its head.
pub fn shaken(s: &GiantSnap, g: &Ground, feet: V2) -> bool {
    let up = g.floor - feet.y;
    let over = up - (chin(s) + CROWN);
    (feet.x - g.mid).abs() < 100.0 && (-50.0..90.0).contains(&over)
}

/// The floor a hand is about to strike: where whoever warns of it draws a mark. (x0, x1).
pub fn marks(g: &Ground, side: usize, h: &GiantHand, mut f: impl FnMut(f32, f32)) {
    match Does::from_num(h.does) {
        Does::Lift => f(h.to - HAND_HALF, h.to + HAND_HALF),
        Does::Draw => {
            let end = sweep_to(g, side, h.to);
            let out = HAND_HALF - 14.0;
            f(h.to.min(end) - out, h.to.max(end) + out);
        }
        Does::Tap | Does::Drum => {
            for (dx, at) in TAPS {
                if Does::from_num(h.does) == Does::Tap || h.t < at {
                    let x = tap(side, h.to, dx);
                    f(x - TAP_HALF, x + TAP_HALF);
                }
            }
        }
        _ => {}
    }
}

// ---- The haul -----------------------------------------------------------------------------------------

/// One pull at the lines: a warning, the weight of it, and level again (s).
pub const PULL_WARN: f32 = 1.6;
const PULL_GOES: f32 = 0.8;
pub const PULL_HOLDS: f32 = 10.0;
pub const PULL: f32 = PULL_WARN + PULL_HOLDS + 2.0;
/// The first one comes after it has risen.
pub const PULL_FROM: f32 = RISES + 1.0;

/// Which side it pulls at, `t` seconds into the haul, how far into that pull it is, and how hard (0 to 1). The side whose
/// winch is home is not pulled at any more.
fn pull(s: &GiantSnap) -> Option<(f32, f32, f32)> {
    if Stage::from_num(s.stage) != Stage::Haul || s.t < PULL_FROM {
        return None;
    }
    let home = s.winch.map(|w| w >= 100);
    if home[0] && home[1] {
        return None;
    }
    let t = s.t - PULL_FROM;
    let (n, into) = ((t / PULL) as u32, t % PULL);
    let side = match home {
        [true, false] => 1.0,
        [false, true] => -1.0,
        _ if n.is_multiple_of(2) => -1.0,
        _ => 1.0,
    };
    let ends = PULL_WARN + PULL_HOLDS;
    let hard = if into < PULL_WARN {
        0.0
    } else if into < ends {
        ease((into - PULL_WARN) / PULL_GOES)
    } else {
        1.0 - ease((into - ends) / PULL_GOES)
    };
    Some((side, into, hard))
}

/// How the landing lists: the side it pulls at is heavy, the other light.
pub fn tilt(s: &GiantSnap, g: &Ground) -> Option<Tilt> {
    let (side, _, hard) = pull(s)?;
    (hard > 0.0).then_some(Tilt {
        x: g.mid,
        amount: side * hard,
    })
}

/// It is about to pull at that side (-1, 1).
pub fn pull_warns(s: &GiantSnap) -> Option<f32> {
    let (side, into, _) = pull(s)?;
    (into < PULL_WARN).then_some(side)
}

/// How hard its sigh shoves whoever is on the floor at `feet` away from its middle (px/s; the sign is the way). On a slab or on
/// one of its hands one is over it.
pub fn sigh(s: &GiantSnap, g: &Ground, feet: V2) -> f32 {
    if Looks::from_num(s.head.does) != Looks::Sigh {
        return 0.0;
    }
    let d = feet.x - g.mid;
    let up = g.floor - feet.y;
    if !g.out(feet) || !(-8.0..44.0).contains(&up) {
        return 0.0;
    }
    let k = between(s.head.t / s.head.len.max(0.1), 0.0, 1.0);
    let blows = ease(k / 0.15) * (1.0 - ease((k - 0.85) / 0.15));
    let near = 1.0 - 0.5 * between(d.abs() / 480.0, 0.0, 1.0);
    120.0 * blows * near * if d < 0.0 { -1.0 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;
    use crate::giant::ZONE;

    fn ground() -> Ground {
        Ground::of(&Content::built_in().zone(ZONE).unwrap()).unwrap()
    }

    fn doing(does: Does, len: f32, from: f32, to: f32) -> GiantHand {
        GiantHand {
            does: does.num(),
            no: 1,
            t: 0.0,
            len,
            from,
            to,
        }
    }

    /// Nothing of it hops: within a move it goes no faster than a hand that falls.
    #[test]
    fn hands_go_smoothly() {
        let g = ground();
        for does in Does::ALL {
            let len = if does == Does::Slap { 3.0 } else { 1.0 };
            let mut h = doing(does, len, g.mid + 200.0, g.mid + 340.0);
            let mut last = hand(1, &h);
            let dt = 1.0 / 60.0;
            while h.t < len {
                h.t += dt;
                let now = hand(1, &h);
                let v = V2::new(now.x - last.x, now.up - last.up).length() / dt;
                assert!(v < 3200.0, "{does:?} at {:.2}: {v:.0} px/s", h.t);
                last = now;
            }
        }
        // A slap falls from where its lift has ended, and whatever lies lies on the floor.
        let mut up = doing(Does::Lift, 1.0, 0.0, 100.0);
        up.t = 1.0;
        let down = hand(1, &doing(Does::Slap, 3.0, 100.0, 100.0));
        assert_eq!((hand(1, &up).x, hand(1, &up).up), (down.x, down.up));
        for does in Does::ALL.into_iter().filter(|d| d.lies()) {
            let mut h = doing(does, 1.0, 0.0, 0.0);
            h.t = 0.9;
            assert_eq!(hand(0, &h).up, 0.0, "{does:?}");
        }
    }

    /// Everybody can get out of every blow: it is jumped, or one runs from under it while it is announced.
    #[test]
    fn blows_can_be_dodged() {
        let g = ground();
        let dt = 1.0 / 60.0;
        let mut h = doing(Does::Slap, 3.0, 900.0, 900.0);
        let mut n = 0;
        while h.t < 3.0 {
            h.t += dt;
            if let Some(s) = strike(&g, 1, &h, dt) {
                n += 1;
                assert!(s.area.size.x <= 134.0 && s.area.pos.y >= g.floor - 44.0);
            }
        }
        assert!((5..=8).contains(&n), "{n} steps");
        // A sweep is lower than a jump is high, however long the step.
        let mut h = doing(Does::Sweep, 1.0, 860.0, 1240.0);
        let (mut a, mut b) = (f32::MAX, f32::MIN);
        while h.t < 1.0 {
            h.t += dt;
            if let Some(s) = strike(&g, 1, &h, dt) {
                assert!(s.area.size.y <= 28.0);
                (a, b) = (a.min(s.area.pos.x), b.max(s.area.pos.x + s.area.size.x));
            }
        }
        assert!(a < 860.0 && b > 1240.0);
        // Four fingers, each where its mark was.
        let mut h = doing(Does::Drum, 1.2, 1000.0, 1000.0);
        let mut marked = Vec::new();
        marks(&g, 1, &h, |x0, x1| marked.push((x0, x1)));
        let mut seen = [false; 4];
        while h.t < 1.2 {
            h.t += dt;
            if let Some(s) = strike(&g, 1, &h, dt) {
                let (x0, x1) = marked[usize::from(s.nth)];
                assert_eq!((s.area.pos.x, s.area.pos.x + s.area.size.x), (x0, x1));
                seen[usize::from(s.nth)] = true;
            }
        }
        assert_eq!(seen, [true; 4]);
        // A blow happens once, also for a game that hangs.
        let mut h = doing(Does::Slap, 3.0, 900.0, 900.0);
        h.t = 1.0;
        assert!(strike(&g, 1, &h, 1.0).is_some() && strike(&g, 1, &h, dt).is_none());
    }

    /// One gets from the floor onto the hand, up its sleeve, and over the slabs onto the crown: no step is higher than a
    /// jump.
    #[test]
    fn there_is_a_way_up() {
        const JUMP: f32 = 48.0;
        let g = ground();
        let mut s = GiantSnap {
            stage: Stage::Over.num(),
            t: 60.0,
            ..Default::default()
        };
        for d in [NEAREST, 200.0, 300.0, FARTHEST] {
            s.hands = [0, 1].map(|side| {
                let x = g.mid + sign(side) * d;
                doing(Does::Grip, 5.0, x, x)
            });
            let mut tops = Vec::new();
            ledges(&s, &g, |l| tops.push(l));
            assert!(tops.len() >= LEDGES - 4);
            for side in 0..2 {
                let mut last = g.floor;
                let of = |l: &&Ledge| usize::from(l.id) / 4 == side;
                for l in tops.iter().filter(of) {
                    assert!(last - l.at.y <= JUMP && l.at.y < last, "{l:?}");
                    assert!(l.at.x > g.left && l.at.x < g.right);
                    last = l.at.y;
                }
            }
        }
        // The crown from the highest slabs beside it.
        let z = Content::built_in().zone(ZONE).unwrap();
        let level = crate::level::Level::from_zone(&z);
        let mut roofs = Vec::new();
        ledges(&s, &g, |l| roofs.extend((l.id >= 8).then_some(l)));
        let ways = [
            (roofs[0], -1.0),
            (roofs[2], 1.0),
            (roofs[3], -1.0),
            (roofs[4], 1.0),
        ];
        for (roof, side) in ways {
            let near = level.platforms.iter().any(|p| {
                let edge = if side < 0.0 {
                    p.pos.x + p.size.x
                } else {
                    p.pos.x
                };
                let gap = (roof.at.x + side * roof.half - edge) * -side;
                (0.0..=80.0).contains(&gap) && p.pos.y - roof.at.y <= JUMP
            });
            assert!(near, "no slab near {roof:?}");
        }
        for w in roofs[..3].windows(2) {
            assert!((w[0].at.y - w[1].at.y).abs() <= JUMP);
        }
    }

    #[test]
    fn what_can_be_struck_goes_with_the_stage() {
        let g = ground();
        let mut s = GiantSnap {
            hands: [0, 1].map(|side| {
                let x = g.mid + sign(side) * 250.0;
                doing(Does::Grip, 5.0, x, x)
            }),
            ..Default::default()
        };
        let there = |s: &GiantSnap| Part::ALL.map(|p| part(s, &g, p).is_some());
        for (stage, want) in [
            (Stage::Coming, [false; 6]),
            (Stage::Hands, [true, true, true, true, false, false]),
            (Stage::Haul, [false, false, true, true, false, false]),
            (Stage::Over, [false, false, false, false, true, true]),
            (Stage::LetsGo, [false; 6]),
        ] {
            (s.stage, s.t) = (stage.num(), 10.0);
            assert_eq!(there(&s), want, "{stage:?}");
        }
        // The snags of the first part are within a jump's reach of the floor, those of the second are not.
        let up = |s: &GiantSnap| g.floor - part(s, &g, Part::SnagLeft).unwrap().pos.y;
        s.stage = Stage::Hands.num();
        assert!(up(&s) < 90.0);
        s.stage = Stage::Haul.num();
        assert!(up(&s) > 90.0);
        s.shut = 1 << Part::SnagLeft as u8;
        assert!(part(&s, &g, Part::SnagLeft).is_none() && part(&s, &g, Part::SnagRight).is_some());
        s.shut = 0;
        // A hand that is after the lamp can be struck wherever it is.
        s.stage = Stage::Over.num();
        s.hands[1] = doing(Does::Reach, 3.0, g.mid + 250.0, g.mid);
        s.hands[1].t = 2.0;
        assert!(part(&s, &g, Part::KnotRight).is_some());
    }

    #[test]
    fn it_pulls_at_one_side_and_then_the_other() {
        let g = ground();
        let mut s = GiantSnap {
            stage: Stage::Haul.num(),
            ..Default::default()
        };
        let mut sides = Vec::new();
        let mut last = 0.0f32;
        for i in 0..60 * 60 {
            s.t = i as f32 / 60.0;
            let a = tilt(&s, &g).map_or(0.0, |t| t.amount);
            assert!((a - last).abs() < 0.05, "at {}", s.t);
            if a.abs() == 1.0 && sides.last() != Some(&a) {
                sides.push(a);
            }
            if a == 0.0 && last == 0.0 && pull_warns(&s).is_none() {
                assert!(s.t < PULL_FROM || (s.t - PULL_FROM) % PULL > PULL_WARN + PULL_HOLDS);
            }
            last = a;
        }
        assert_eq!(sides, [-1.0, 1.0, -1.0, 1.0]);
        // Not where the winch has taken the line back.
        s.winch = [100, 40];
        s.t = PULL_FROM + 5.0;
        assert_eq!(tilt(&s, &g).unwrap().amount, 1.0);
        s.winch = [100, 100];
        assert_eq!(tilt(&s, &g), None);
    }

    #[test]
    fn a_sigh_shoves_outwards_and_not_under_the_roof() {
        let g = ground();
        let mut s = GiantSnap {
            head: doing(Does::Away, 2.0, 0.0, 0.0),
            ..Default::default()
        };
        s.head.does = Looks::Sigh.num();
        s.head.t = 1.0;
        let at = |dx: f32| sigh(&s, &g, V2::new(g.mid + dx, g.floor));
        assert!(at(-100.0) < -60.0 && at(100.0) > 60.0);
        assert!(at(400.0) < at(100.0));
        assert_eq!(sigh(&s, &g, g.bell), 0.0);
        s.head.does = Looks::Hum.num();
        assert_eq!(sigh(&s, &g, V2::new(g.mid + 50.0, g.floor)), 0.0);
    }
}
