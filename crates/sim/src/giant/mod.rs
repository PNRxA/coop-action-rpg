//! Old Fathom, the giant at the Lowest Landing (docs/OLD_FATHOM.md): its rules, without a zone, an engine or a
//! clock.
//!
//! - [`fight`]: the course of the fight ([`fight::Fight`]). Its state is what the wire carries
//!   ([`GiantSnap`]): a zone that is made again goes on from it, and every game runs its timers on between two
//!   messages.
//! - [`pose`]: where its hands, its head and what it wears are, as a function of that state. Whoever draws it,
//!   stands on it or is struck by it asks there, so that all of them mean the same place. A game asks with its
//!   own timers: a blow falls as long after its warning as it should, however late the message was.
//! - [`crew`]: how its hold grows with the number of players.
//! - [`seen`]: the fight as one game shows it, between two messages.
//! - [`calls`]: when it comes by the clock.
//!
//! What can be struck of it are foes of the zone like all others ([`Part`], kinds of the archetype `part`): blows, shots,
//! statuses and health work as for every foe. They don't move or think: the zone puts them where the pose says.

pub mod calls;
pub mod crew;
pub mod fight;
pub mod pose;
pub mod seen;

pub use coop_protocol::{GiantHand, GiantLantern, GiantSnap};

use coop_protocol::EntityId;

use super::math::V2;
use super::zone::{Cell, ObjKind, TILE, ZoneDef};

/// The landing's zone (`godot/levels/landing/`), and the folder of rooms like it.
pub const ZONE: &str = "lowest_landing";
pub const LEVELS_DIR: &str = "res://levels/landing";
/// As strong as the end of the story.
pub const LEVEL: u16 = 66;
pub const NAME: &str = "Old Fathom";

pub fn is_landing(zone: &str) -> bool {
    zone == ZONE
}

/// Parts of the fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum Stage {
    /// Nobody has called it.
    #[default]
    Calm = 0,
    /// It is on its way: time to come down here. (`t` runs down.)
    Coming = 1,
    /// It comes up and takes hold.
    Rising = 2,
    Hands = 3,
    Haul = 4,
    Over = 5,
    /// It is content, puts something down and lets go.
    LetsGo = 6,
    /// The lamp is out, or nobody stands any more: it goes.
    Goes = 7,
}

impl Stage {
    pub fn from_num(n: u8) -> Self {
        match n {
            1 => Self::Coming,
            2 => Self::Rising,
            3 => Self::Hands,
            4 => Self::Haul,
            5 => Self::Over,
            6 => Self::LetsGo,
            7 => Self::Goes,
            _ => Self::Calm,
        }
    }

    pub fn num(self) -> u8 {
        self as u8
    }

    /// It holds on and can be made to let go.
    pub fn fights(self) -> bool {
        matches!(self, Self::Hands | Self::Haul | Self::Over)
    }

    /// It is here, or on its way.
    pub fn busy(self) -> bool {
        self != Self::Calm
    }
}

/// What a hand does (wire: `GiantHand::does`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Does {
    /// Down in the dusk.
    #[default]
    Away = 0,
    /// Comes up and takes hold.
    Rise = 1,
    /// Lies on the landing and holds on.
    Grip = 2,
    /// Goes to another place, a little over the floor.
    Shift = 3,
    /// Goes up over somebody: a slap follows.
    Lift = 4,
    /// Comes down (in the first moment), then lies there.
    Slap = 5,
    /// Draws back for a sweep.
    Draw = 6,
    /// Flat over the floor.
    Sweep = 7,
    /// Fingers go up.
    Tap = 8,
    /// They come down, one after the other.
    Drum = 9,
    /// A finger is cocked.
    Cock = 10,
    Flick = 11,
    /// It lies open: nothing holds.
    Open = 12,
    /// Pulls at a mooring line.
    Haul = 13,
    /// Goes out for the Low Lamp.
    Reach = 14,
    /// Lies over it.
    Cover = 15,
    /// Struck away from it.
    Flinch = 16,
    /// Lets go and sinks.
    Sink = 17,
    /// Puts something down, very carefully.
    Give = 18,
    Wave = 19,
}

impl Does {
    pub const ALL: [Self; 20] = [
        Self::Away,
        Self::Rise,
        Self::Grip,
        Self::Shift,
        Self::Lift,
        Self::Slap,
        Self::Draw,
        Self::Sweep,
        Self::Tap,
        Self::Drum,
        Self::Cock,
        Self::Flick,
        Self::Open,
        Self::Haul,
        Self::Reach,
        Self::Cover,
        Self::Flinch,
        Self::Sink,
        Self::Give,
        Self::Wave,
    ];

    pub fn from_num(n: u8) -> Self {
        Self::ALL.get(usize::from(n)).copied().unwrap_or_default()
    }

    pub fn num(self) -> u8 {
        self as u8
    }

    /// A blow follows: this is its warning.
    pub fn warns(self) -> bool {
        matches!(
            self,
            Self::Lift | Self::Draw | Self::Tap | Self::Cock | Self::Reach
        )
    }

    /// It rests on the landing, so that its knot can be struck and its arm climbed.
    pub fn lies(self) -> bool {
        matches!(
            self,
            Self::Grip
                | Self::Slap
                | Self::Tap
                | Self::Drum
                | Self::Cock
                | Self::Flick
                | Self::Open
                | Self::Give
        )
    }
}

/// What the head does (wire: `GiantHand::does` of `GiantSnap::head`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Looks {
    #[default]
    Calm = 0,
    /// Draws breath, then sighs: everybody on the floor is shoved away from it.
    Breath = 1,
    Sigh = 2,
    /// Fills its cheeks, then hums one low note: rings along the floor.
    Swell = 3,
    Hum = 4,
    /// Its roofs tremble, then it shakes its head.
    Tremble = 5,
    Shake = 6,
    /// Masonry falls out of its hair onto marked spots.
    Shed = 7,
    /// Dazzled by the lamp.
    Dazzled = 8,
}

impl Looks {
    pub const ALL: [Self; 9] = [
        Self::Calm,
        Self::Breath,
        Self::Sigh,
        Self::Swell,
        Self::Hum,
        Self::Tremble,
        Self::Shake,
        Self::Shed,
        Self::Dazzled,
    ];

    pub fn from_num(n: u8) -> Self {
        Self::ALL.get(usize::from(n)).copied().unwrap_or_default()
    }

    pub fn num(self) -> u8 {
        self as u8
    }

    pub fn warns(self) -> bool {
        matches!(
            self,
            Self::Breath | Self::Swell | Self::Tremble | Self::Shed
        )
    }
}

/// What players ask the landing for (wire: `GameEvent::GiantAct`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Act {
    /// A light goes down the line: it comes. (Whoever asks has paid for it.)
    Call = 1,
    /// The bell: everybody is here, it may come now.
    Ring = 2,
    /// Take lost lantern `arg`; set it down; bring it to the Low Lamp.
    Take = 3,
    Drop = 4,
    Bring = 5,
    /// Turn winch `arg` (0 left, 1 right); let go of it.
    Turn = 6,
    Rest = 7,
}

impl Act {
    pub fn from_num(n: u8) -> Option<Self> {
        Some(match n {
            1 => Self::Call,
            2 => Self::Ring,
            3 => Self::Take,
            4 => Self::Drop,
            5 => Self::Bring,
            6 => Self::Turn,
            7 => Self::Rest,
            _ => return None,
        })
    }

    pub fn num(self) -> u8 {
        self as u8
    }
}

/// What can be struck of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Part {
    KnotLeft = 0,
    KnotRight = 1,
    SnagLeft = 2,
    SnagRight = 3,
    Keeping = 4,
    Line = 5,
}

/// Entity ids: the parts, then the ravels that sleep in its beard. (Spawners count from 0, world events have
/// 900 to 911, a mini-boss 920, the developer tools 5000 on.)
pub const PART_BASE: u32 = 940;
pub const RAVEL_BASE: u32 = 950;
pub const RAVELS: u32 = 24;

impl Part {
    pub const ALL: [Self; 6] = [
        Self::KnotLeft,
        Self::KnotRight,
        Self::SnagLeft,
        Self::SnagRight,
        Self::Keeping,
        Self::Line,
    ];

    pub fn id(self) -> EntityId {
        EntityId(PART_BASE + self as u32)
    }

    pub fn of(id: EntityId) -> Option<Self> {
        let n = id.0.checked_sub(PART_BASE)?;
        Self::ALL.get(n as usize).copied()
    }

    /// The knot of the left (0) or right (1) hand, and the snag at that temple.
    pub fn knot(side: usize) -> Self {
        [Self::KnotLeft, Self::KnotRight][side & 1]
    }

    pub fn snag(side: usize) -> Self {
        [Self::SnagLeft, Self::SnagRight][side & 1]
    }

    /// Its kind in `enemies.json`.
    pub fn kind(self) -> &'static str {
        match self {
            Self::KnotLeft | Self::KnotRight => "fathom_knot",
            Self::SnagLeft | Self::SnagRight => "fathom_snag",
            Self::Keeping => "fathom_keeping",
            Self::Line => "fathom_line",
        }
    }

    /// Its share of the whole hold, percent. (The winches have the rest: [`WINCH_SHARE`] each.)
    pub fn share(self) -> f32 {
        match self {
            Self::KnotLeft | Self::KnotRight => 15.0,
            Self::SnagLeft | Self::SnagRight => 7.0,
            Self::Keeping | Self::Line => 20.0,
        }
    }

    /// The part of the fight by the end of which it is undone.
    pub fn stage(self) -> Stage {
        match self {
            Self::KnotLeft | Self::KnotRight => Stage::Hands,
            Self::SnagLeft | Self::SnagRight => Stage::Haul,
            Self::Keeping | Self::Line => Stage::Over,
        }
    }
}

pub const WINCH_SHARE: f32 = 8.0;

pub fn is_ravel(id: EntityId) -> bool {
    (RAVEL_BASE..RAVEL_BASE + RAVELS).contains(&id.0)
}

/// Anything of its: no gate, summoner or quest counts them.
pub fn is_its(id: EntityId) -> bool {
    Part::of(id).is_some() || is_ravel(id)
}

/// The landing as the fight needs it, read off its level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// Its middle: the Low Lamp's column, where the giant stands behind it.
    pub mid: f32,
    pub floor: f32,
    /// The open floor. West of it is the alcove, where nothing reaches.
    pub left: f32,
    pub right: f32,
    pub winches: [V2; 2],
    pub bell: V2,
}

impl Ground {
    pub fn of(z: &ZoneDef) -> Option<Self> {
        let props = |name: &'static str| {
            let is = move |k: &ObjKind| matches!(k, ObjKind::Prop(p) if p == name);
            z.objects
                .iter()
                .filter(move |o| is(&o.kind))
                .map(|o| o.feet())
        };
        let lamp = props("low_lamp").next()?;
        let mut winches: Vec<V2> = props("landing_winch").collect();
        winches.sort_by(|a, b| a.x.total_cmp(&b.x));
        let [l, r] = winches.as_slice() else {
            return None;
        };
        // (Open from the slabs down to the floor, each way: the alcove has a roof.)
        let row = (lamp.y / TILE) as i32 - 1;
        let open = |x: i32| (0..12).all(|d| z.cell(x, row - d) != Cell::Solid);
        let col = (lamp.x / TILE) as i32;
        let first = (0..=col).rev().take_while(|x| open(*x)).last()?;
        let last = (col..z.width).take_while(|x| open(*x)).last()?;
        Some(Self {
            mid: lamp.x,
            floor: lamp.y,
            left: first as f32 * TILE,
            right: (last + 1) as f32 * TILE,
            winches: [*l, *r],
            bell: props("landing_bell").next()?,
        })
    }

    /// Out on the landing, where it can get at one.
    pub fn out(&self, feet: V2) -> bool {
        feet.x > self.left && feet.x < self.right
    }

    pub fn lamp(&self) -> V2 {
        V2::new(self.mid, self.floor)
    }
}

/// Somebody this close (px) can take a lantern, bring it to the lamp, turn a winch. (The zone allows a little more
/// than the game shows: whoever asks has moved on since.)
pub const TAKE_REACH: f32 = 30.0;
pub const LAMP_REACH: f32 = 40.0;
pub const WINCH_REACH: f32 = 34.0;
pub const SLACK: f32 = 60.0;

/// Lanterns that can lie about at once, and the longest anything of it takes (s).
pub const LANTERNS: usize = 16;
const LONG: f32 = 3600.0;

/// `s` without what no state of it can hold, whoever sent it.
pub fn tame(s: &mut GiantSnap) {
    let within = |v: &mut f32, lo: f32, hi: f32| {
        *v = if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
    };
    s.stage = Stage::from_num(s.stage).num();
    within(&mut s.t, 0.0, LONG);
    within(&mut s.secs, 0.0, LONG);
    s.crew = s.crew.clamp(10, (crew::MOST * 10.0) as u16);
    s.flame = s.flame.min(100);
    s.need = s.need.max(1);
    s.fed = s.fed.min(s.need - 1);
    s.flare = s.flare.min((fight::FLARE * 10.0) as u8);
    s.winch = s.winch.map(|w| w.min(100));
    let [l, r] = &mut s.hands;
    for (n, h) in [l, r, &mut s.head].into_iter().enumerate() {
        h.does = if n < 2 {
            Does::from_num(h.does).num()
        } else {
            Looks::from_num(h.does).num()
        };
        within(&mut h.t, 0.0, LONG);
        within(&mut h.len, 0.0, LONG);
        within(&mut h.from, -FAR, FAR);
        within(&mut h.to, -FAR, FAR);
    }
    s.lanterns.truncate(LANTERNS);
    for l in &mut s.lanterns {
        l.at.iter_mut().for_each(|v| within(v, -FAR, FAR));
    }
}

/// Wider than any level (px).
const FAR: f32 = 1e4;

/// Nobody has called it, and by the clock it comes as if it had stood as `s`.
pub fn quiet(s: &GiantSnap) -> GiantSnap {
    GiantSnap {
        slot: s.slot,
        ..Default::default()
    }
}

/// Nobody is with it any more. What came by the clock and wasn't seen by anybody may come yet, as long as it waits.
pub fn given_up(s: &GiantSnap) -> GiantSnap {
    let unseen = s.stage == Stage::Coming.num() && s.by.is_none();
    GiantSnap {
        slot: s.slot.saturating_sub(u64::from(unseen)),
        ..Default::default()
    }
}

/// The sheet row of a part: how many of its windings are still tight.
pub fn part_row(b: &crate::enemy_ai::EnemyBrain) -> &'static str {
    let part = match b.def.key.as_str() {
        "fathom_snag" => Part::SnagLeft,
        "fathom_keeping" => Part::Keeping,
        _ => Part::KnotLeft,
    };
    let left = b.hp as f32 / b.max_hp.max(1) as f32;
    // (The fewer it began with, the later in the rows it begins.)
    match crew::tight(part, left) {
        3.. => "idle",
        2 => "idle_2",
        _ => "idle_1",
    }
}

/// How much of its hold is left, 0 to 1. `left`: of each part, `None`: it isn't due yet or is undone, by the
/// stage.
pub fn hold(s: &GiantSnap, left: impl Fn(Part) -> f32) -> f32 {
    let stage = Stage::from_num(s.stage);
    let of = |p: Part| match stage {
        Stage::Calm | Stage::Coming | Stage::Rising => 1.0,
        Stage::LetsGo => 0.0,
        // (One of an earlier part of the fight is undone, whatever stands there now.)
        _ if p.stage() < stage => 0.0,
        _ if p.stage() > stage && p.stage() == Stage::Over => 1.0,
        _ => left(p).clamp(0.0, 1.0),
    };
    let parts: f32 = Part::ALL.iter().map(|p| of(*p) * p.share()).sum();
    let winches: f32 = (s.winch.iter())
        .map(|w| match stage {
            Stage::Over | Stage::LetsGo => 0.0,
            _ => 1.0 - f32::from(*w) / 100.0,
        })
        .sum();
    ((parts + winches * WINCH_SHARE) / 100.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    #[test]
    fn numbers_are_what_they_mean() {
        for (n, d) in (0..).zip(Does::ALL) {
            assert_eq!((d.num(), Does::from_num(n)), (n, d));
        }
        for (n, l) in (0..).zip(Looks::ALL) {
            assert_eq!((l.num(), Looks::from_num(n)), (n, l));
        }
        for n in 0..=7 {
            assert_eq!(Stage::from_num(n).num(), n);
        }
        assert_eq!(Stage::from_num(200), Stage::Calm);
        assert!((1..=7).all(|n| Act::from_num(n).is_some_and(|a| a.num() == n)));
        for p in Part::ALL {
            assert_eq!(Part::of(p.id()), Some(p));
            assert!(!is_ravel(p.id()) && !crate::world_events::is_pool(p.id()));
        }
        assert_eq!(Part::of(EntityId(RAVEL_BASE)), None);
        let all: f32 = Part::ALL.iter().map(|p| p.share()).sum();
        assert_eq!(all + 2.0 * WINCH_SHARE, 100.0);
    }

    #[test]
    fn the_landing_has_what_the_fight_needs() {
        let z = Content::built_in().zone(ZONE).expect("the landing");
        let g = Ground::of(&z).expect("its ground");
        // Wide enough for both hands, level, and its middle in the middle.
        assert!(g.right - g.left >= 58.0 * TILE);
        assert!((g.mid - (g.left + g.right) / 2.0).abs() <= TILE);
        assert!(g.winches[0].x < g.mid - 300.0 && g.winches[1].x > g.mid + 300.0);
        assert!(g.winches.iter().all(|w| w.y == g.floor && g.out(*w)));
        for p in [z.spawn, g.bell, z.shrine().expect("a shrine").feet()] {
            assert!(!g.out(p), "{p:?} is under the roof");
        }
        let row = (g.floor / TILE) as i32;
        let cols = (g.left / TILE) as i32..(g.right / TILE) as i32;
        assert!(cols.clone().all(|x| z.cell(x, row) == Cell::Solid));
        // Nothing but evening under it.
        assert!(cols.clone().all(|x| z.cell(x, row + 2) == Cell::Air));
        assert!(z.exits.is_empty() && z.enemy_spawners().is_empty());
    }

    #[test]
    fn its_hold_only_ever_comes_down() {
        let mut s = GiantSnap::default();
        let mut last = 1.1;
        for stage in 2..=6 {
            for left in [1.0, 0.5, 0.0] {
                s.stage = stage;
                if stage == Stage::Haul.num() {
                    s.winch = [(100.0 - left * 100.0) as u8; 2];
                }
                let h = hold(&s, |_| left);
                assert!(
                    h <= last + 1e-6,
                    "stage {stage} left {left}: {h} after {last}"
                );
                last = h;
            }
            // (The snags are there from the first part on.)
            if stage == 3 {
                last = hold(&s, |p| if p.stage() == Stage::Hands { 0.0 } else { 1.0 });
            }
        }
        assert_eq!(last, 0.0);
    }
}
