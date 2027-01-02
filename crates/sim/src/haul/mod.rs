//! The Dead Mile (docs/LAMP_CART.md): a hand cart with a great lamp is brought along a dead road through the dark. Everybody does
//! something else: push, fetch oil, keep foes off, work what lies ahead.
//!
//! - [`road`]: the road, put together from pieces by the seed in its zone's id.
//! - [`run`]: the journey, a plain state machine. The zone runs it (`zone_sim/haul.rs`); players ask with `HaulAct` and hear
//!   `HaulState`.
//! - here: its id, its numbers by how many are there, and where there is light.

pub mod chores;
pub mod road;
pub mod run;

use crate::math::V2;
use crate::sounding::Scaling;
use coop_protocol::{HaulSnap, PlayerId};
pub use road::Road;

/// A journey that everybody has left goes on if somebody is back within this time (s): a lost connection, a game started again.
pub const HELD: f32 = 90.0;
/// Zone id prefix of a journey.
pub const PREFIX: &str = "haul-";
pub const NAME: &str = "The Dead Mile";
/// Its foes' level: the opener's Combat level, at most this.
pub const MAX_LEVEL: u16 = 50;
/// Where Hob Tallow stands.
pub const GATE: &str = "cinder_gate";

/// A journey, by its zone's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaulId {
    /// What the road is made from: another number is another road.
    pub seed: u32,
    pub level: u16,
}

impl HaulId {
    pub fn new(seed: u32, level: u16) -> Self {
        Self {
            seed,
            level: level.clamp(1, MAX_LEVEL),
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        let (seed, level) = id.strip_prefix(PREFIX)?.split_once('-')?;
        let seed = u32::from_str_radix(seed, 16).ok()?;
        let level = u16::from_str_radix(level, 16).ok()?;
        let it = Self { seed, level };
        // (One road, one name.)
        ((1..=MAX_LEVEL).contains(&level) && it.zone_id() == id).then_some(it)
    }

    pub fn zone_id(&self) -> String {
        format!("{PREFIX}{:x}-{:x}", self.seed, self.level)
    }

    /// What comes out of the dark is only half there: many and quick to fall, or nobody would get anything else done. None comes
    /// back by itself.
    pub fn scaling(&self) -> Scaling {
        Scaling {
            hp_mul: 0.5,
            dmg_mul: 0.8,
            ..Scaling::NONE
        }
    }
}

pub fn is_road(zone: &str) -> bool {
    zone.starts_with(PREFIX)
}

// ---- By how many are there ------------------------------------------------------------------------------------------

/// A number that is `at[0]` for one player, `at[1]` for two, `at[2]` for four, `at[3]` for eight and more, and lies between them
/// for the others.
fn by(n: usize, at: [f32; 4]) -> f32 {
    let n = n.clamp(1, 8) as f32;
    let (i, k) = match n {
        n if n <= 2.0 => (0, n - 1.0),
        n if n <= 4.0 => (1, (n - 2.0) / 2.0),
        n => (2, (n - 4.0) / 4.0),
    };
    at[i] + (at[i + 1] - at[i]) * k
}

/// How fast she rolls by herself, and what each shoulder adds (px/s).
pub fn rolls(n: usize) -> f32 {
    by(n, [13.0, 8.0, 6.0, 5.0])
}

pub fn pushes(n: usize, hands: usize) -> f32 {
    let each: [f32; 4] = if n <= 1 {
        [5.0, 0.0, 0.0, 0.0]
    } else {
        [6.0, 5.0, 4.0, 3.0]
    };
    each.iter().take(hands).sum()
}

/// More shoulders than this are of no use.
pub const SHOULDERS: usize = 4;

/// What the lamp eats (a second).
pub fn eats(n: usize) -> f32 {
    by(n, [0.45, 0.6, 0.85, 1.3])
}

/// What one can holds.
pub const CAN: f32 = 30.0;

/// How long until there is another can under a cask, or another plank on its pile (s).
pub fn refills(n: usize) -> f32 {
    by(n, [35.0, 28.0, 18.0, 11.0])
}

/// How many winches, shutters or lamps of a place have to be seen to. (There may be fewer there.)
pub fn wanted(n: usize) -> usize {
    match n {
        0..=2 => 1,
        3..=5 => 2,
        _ => 3,
    }
}

pub fn planks_wanted(n: usize) -> usize {
    match n {
        0 | 1 => 1,
        2 | 3 => 2,
        _ => 3,
    }
}

/// How long one person turns at a winch until it is home (s).
pub const WINCH: f32 = 9.0;
/// What it slips back in a second when nobody holds it (percent). Alone it stays where it is.
pub fn slips(n: usize) -> f32 {
    if n <= 1 { 0.0 } else { 3.0 }
}

/// How long a shutter stays shut once it is wound up (s), and how long that takes.
pub fn shut_for(n: usize) -> f32 {
    by(n, [34.0, 24.0, 18.0, 15.0])
}
pub const SHUTTER: f32 = 2.5;

/// How much more the lamp eats where the wind gets at it.
pub const DRAUGHT: f32 = 3.0;

/// How full the lamp has to be to get through where the dark is thick.
pub fn bright(n: usize) -> f32 {
    if n <= 1 { 40.0 } else { 55.0 }
}

/// Foes about at once, and how long it is from one wave to the next (s).
pub fn foes(n: usize) -> usize {
    by(n, [2.0, 3.0, 5.0, 8.0]).round() as usize + n.saturating_sub(8) / 2
}
/// For how many players each foe is made: most of what is more for a party is more of them.
pub fn grown(players: u8) -> u8 {
    players.div_ceil(3)
}

pub fn between_waves(n: usize) -> f32 {
    by(n, [30.0, 27.0, 25.0, 24.0])
}

/// How much of her pace one foe that hangs on to her takes.
pub fn held_by(n: usize) -> f32 {
    by(n, [0.35, 0.28, 0.2, 0.12])
}

/// What somebody's fall costs the lamp.
pub fn fall_costs(n: usize) -> f32 {
    by(n, [15.0, 12.0, 8.0, 5.0])
}

/// How many winches of the cage have to be turned for it to go up at all.
pub fn hoist_hands(n: usize) -> usize {
    if n <= 3 { 1 } else { 2 }
}

/// Whoever has done nothing on the road for so long is no hand (s).
pub const AWAY: f32 = 20.0;
/// The cage has hung for so long with one person at its winches and nobody to help (s): then one is enough, and it goes so fast (px/s).
pub const HANGS: f32 = 20.0;
pub const ONE_PULLS: f32 = 4.0;

/// How fast the cage goes up with so many at its winches, if it wants `wants` of them (px/s).
pub fn hoists(n: usize, hands: usize, wants: usize) -> f32 {
    if hands < wants.max(1) {
        return 0.0;
    }
    if hands < hoist_hands(n) {
        return ONE_PULLS;
    }
    let all: f32 = [8.0, 3.0, 2.0, 1.0].iter().take(hands).sum();
    all * by(n, [0.9, 0.9, 0.7, 0.6])
}

// ---- The lamp, the light, the dark -----------------------------------------------------------------------------------

/// How the lamp looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Lamp {
    #[default]
    Out,
    Low,
    Good,
    Bright,
}

pub const LOW: f32 = 25.0;
pub const GOOD: f32 = 60.0;

impl Lamp {
    pub fn of(oil: f32) -> Self {
        match oil {
            o if o <= 0.0 => Self::Out,
            o if o < LOW => Self::Low,
            o if o < GOOD => Self::Good,
            _ => Self::Bright,
        }
    }
}

/// How far the cart's lamp shines (px).
pub fn shines(oil: f32) -> f32 {
    if oil <= 0.0 {
        0.0
    } else {
        70.0 + 1.5 * oil.min(100.0)
    }
}

/// The light of a waylamp, of a can, of a cask.
pub const WAYLAMP: f32 = 96.0;
pub const GLOW: f32 = 52.0;
pub const CASK: f32 = 40.0;
/// The lamp hangs so high over the road (px).
pub const LAMP_UP: f32 = 46.0;

/// How long one's own wick burns in the dark (s), how much faster it fills in the light, and what the dark takes of Max HP in a
/// second once it is burnt down.
pub const WICK: f32 = 9.0;
pub const WICK_FILLS: f32 = 3.0;
pub const DARK_TAKES: f32 = 0.04;

/// Every light on the road that one can stand in, and how far it reaches.
pub fn lights(s: &HaulSnap, road: &Road, mut f: impl FnMut(V2, f32)) {
    let cart = road.cart(s.x, s.lift, s.stop);
    let thick = road.in_span(s.x, road::SpanKind::Thick);
    let r = shines(s.oil) * if thick { 0.75 } else { 1.0 };
    f(cart - V2::new(0.0, LAMP_UP), r);
    for (i, l) in road.lamps.iter().enumerate() {
        if s.lamps & 1 << i != 0 {
            f(*l - V2::new(0.0, 34.0), WAYLAMP);
        }
    }
    for l in s.loads.iter().filter(|l| l.kind == run::Load::Can as u8) {
        f(V2::from_arr(l.at) - V2::new(0.0, 12.0), GLOW);
    }
    for p in road.spots.iter().filter(|p| p.load == run::Load::Can) {
        f(p.at - V2::new(0.0, 12.0), CASK);
    }
}

/// Whether the dark leaves somebody alone who stands at `feet`.
pub fn is_lit(s: &HaulSnap, road: &Road, feet: V2) -> bool {
    if road.is_homely(feet.x) || s.stage == run::Stage::There as u8 {
        return true;
    }
    let body = feet - V2::new(0.0, 12.0);
    let mut lit = false;
    lights(s, road, |at, r| lit |= (at - body).length() <= r);
    lit
}

// ---- What comes over the wire ----------------------------------------------------------------------------------------

/// More of either than anybody needs.
const MANY: usize = 64;

/// Makes a state from the wire one that can be shown, whatever a server says.
pub fn tame(s: &mut HaulSnap) {
    let within = |v: &mut f32, lo: f32, hi: f32| {
        *v = if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
    };
    s.stage = run::Stage::from_num(s.stage) as u8;
    within(&mut s.secs, 0.0, 1e5);
    within(&mut s.x, 0.0, FAR);
    within(&mut s.v, -200.0, 200.0);
    within(&mut s.lift, 0.0, 2000.0);
    within(&mut s.oil, 0.0, 100.0);
    within(&mut s.cold, 0.0, 100.0);
    s.works.truncate(MANY);
    s.spots.truncate(MANY);
    s.loads.truncate(MANY);
    s.push.truncate(MANY);
    s.turn.truncate(MANY);
    for l in &mut s.loads {
        l.at.iter_mut().for_each(|v| within(v, -FAR, FAR));
    }
}

/// The journey as its zone last knew it, if it can't go on: lost where it was. (What was over stays so.)
pub fn broken_off(s: &HaulSnap) -> HaulSnap {
    let mut s = s.clone();
    if !run::Stage::from_num(s.stage).over() {
        s.stage = run::Stage::Lost as u8;
    }
    s
}

/// Wider than any road (px).
const FAR: f32 = 2e4;

/// Who turns work `i`.
pub fn turners(s: &HaulSnap, i: usize) -> impl Iterator<Item = PlayerId> + '_ {
    let at = move |t: &&(PlayerId, u8)| usize::from(t.1) == i;
    s.turn.iter().filter(at).map(|t| t.0)
}

/// What `who` carries.
pub fn carried_by(s: &HaulSnap, who: PlayerId) -> Option<&coop_protocol::HaulLoad> {
    s.loads.iter().find(|l| l.by == Some(who))
}

#[cfg(test)]
mod tests;
