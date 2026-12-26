//! The effects of named gear as rules: numbers, timers and what a blow is worth. The session
//! (`nodes/game/named.rs`) tells it what happens and carries out what it says; nothing here knows the
//! engine or the network.

use std::collections::{HashMap, VecDeque};

use super::{Power, SetId, Worn};
use crate::logic::math::V2;

/// How near a friend has to be for anything that reaches friends (px).
pub const PARTY: f32 = 96.0;

// Weapons.
pub const SHADE_SECS: f32 = 1.4;
pub const SHADE_PCT: i32 = 60;
pub const PAUSE_SECS: f32 = 1.0;
pub const PAUSE_PCT: i32 = 260;
pub const HASTY_PCT: i32 = 85;
/// A fall this deep (px) makes the hammer's down-slash burst.
pub const DOOR_FALL: f32 = 32.0;
const DOOR_BASE: i32 = 45;
const DOOR_PER_TILE: i32 = 10;
const DOOR_MOST: i32 = 160;
pub const TIP_PCT: i32 = 140;
pub const CLOSE_PCT: i32 = 85;
/// The far part of a reach begins here.
const TIP_FROM: f32 = 0.6;
pub const MAX_SLIPS: u8 = 5;
pub const SLIP_PCT: i32 = 28;
const SLIP_SECS: f32 = 8.0;
pub const AXE_PCT: i32 = 40;
pub const REGARDS_EVERY: u32 = 6;
pub const REGARDS_SELF: i32 = 2;
pub const REGARDS_FRIENDS: i32 = 4;
pub const STRAW_PCT: i32 = 88;
pub const STRAW_BELOW: i32 = 25;
pub const STRAW_BIG_PCT: i32 = 150;
pub const HOMESICK_PCT: i32 = 45;
/// How fast the arbalest loads by itself, percent of the usual.
pub const REPAIRS_PCT: i32 = 60;
pub const KNOCK_PCT: i32 = 35;
pub use coop_sim::lure::COME_RADIUS;
pub const HAND_DOWN: f32 = 128.0;
pub const HEARTH_WARD: i32 = 20;
pub const HEARTH_HEAL: i32 = 2;
pub const HEARTH_EVERY: f32 = 2.5;

// Armour.
const BRACE_AFTER: f32 = 0.35;
pub const STOUT_WARD: i32 = 30;
pub const STOUT_SECS: f32 = 4.0;
/// (More than one plain jump comes down from.)
pub const WELCOME_FALL: f32 = 64.0;
pub const WELCOME_PCT: i32 = 60;
const WELCOME_EVERY: f32 = 1.5;
pub const MATRON_OWN: i32 = 20;
pub const APRON_PCT: i32 = 4;
pub const PROMPT_SECS: f32 = 2.5;
pub const ECHO_PCT: i32 = 45;
/// Seconds an ability's echo waits for a blow, and between the two blows.
const ECHO_WAITS: f32 = 4.0;
pub const ECHO_AFTER: f32 = 0.22;
pub const CUE_KINDLE: i32 = 4;
/// Factor on a down-slash's bounce: the height goes with its square.
pub const STILT_BOUNCE: f32 = 1.155;
pub const GLIDE_SECS: f32 = 1.5;
pub const JUGGLE_SECS: f32 = 0.7;
const JUGGLE_EVERY: f32 = 3.0;
pub const DUSTER_PCT: i32 = 40;
/// Between two cuts, or two dashes given back, by the same foe.
const THROUGH_EVERY: f32 = 1.5;
pub const STANDIN_SECS: f32 = 2.0;
pub const STANDIN_EVERY: f32 = 12.0;
pub const STANDIN_RADIUS: f32 = 160.0;

/// Candle Thief: how long a stolen gift lasts, a stolen shell and fire.
pub const THEFT_SECS: i32 = 8;
pub const THEFT_SHELL: i32 = 60;
pub const THEFT_BURST_PCT: i32 = 160;
/// Long Shadow: how far a felling blow goes on, and with what.
pub const REACH: f32 = 80.0;
pub const REACH_PCT: i32 = 60;
/// Yesterday's Coat: the share of our health a blow must cost, how far back, how often.
pub const REWIND_SHARE: i32 = 25;
pub const REWIND_BACK: i32 = 2;
pub const REWIND_EVERY: i32 = 20;
/// Deep Pockets: how many shots they hold, and what one does when it is given back: somewhat more than the
/// blow and a half of one that is struck in time and flies back by itself, for it had to wait.
pub const POCKETS: usize = 3;
pub const POCKET_PCT: i32 = 195;
/// How far off (px) a foe may be for one to fly at it.
pub const POCKET_REACH: f32 = 280.0;
/// Owed and Paid: a blow's part that is owed, how long it takes to come off, and what of it (percent) a
/// blow of ours pays; not oftener than `PAID_EVERY`, or a crowd would pay for everything at once.
const OWED_PART: i32 = 3;
pub const OWED_SECS: f32 = 6.0;
pub const PAID_PCT: i32 = 8;
const PAID_EVERY: f32 = 0.25;
/// Between two times that some of it comes off.
const OWED_STEP: f32 = 0.5;
/// Between two looks at where we stand.
const TRAIL_STEP: f32 = 0.25;

// Sets.
pub const BELL_EVERY: i32 = 18;
/// Strength of the shell the Night Door gives, percent taken off a blow.
pub const BELL_SHELL: i32 = 45;
pub const GUARD_PCT: i32 = 33;
pub const SHELL_BURST_PCT: i32 = 120;
pub const MEND_CHEAPER: i32 = 20;
pub const REVIVE_MORE: i32 = 30;
pub const SAVE_EVERY: i32 = 240;
pub const CUE_COOLDOWN: f32 = 1.5;
/// Not oftener than this, and a light is safe from its own maker for as long as `LIT_SAFE`.
pub const CUE_EVERY: f32 = 1.5;
pub const LIT_SAFE: f32 = 1.0;
pub const CUE_PARTY: i32 = 6;
pub const LIFT_PCT: i32 = 4;
pub const MAX_LIFT: u8 = 8;
pub const LIFT_BURST: u8 = 3;
/// Power of the burst for each blow in it.
const LIFT_BURST_PCT: i32 = 26;
/// Time on the ground that ends a flight (px and ticks of a slope or a ledge don't).
const LANDED: f32 = 0.08;
pub const SHAVE_KINDLE: i32 = 12;
const SHAVE_WAITS: f32 = 4.0;
pub const SHAVE_RADIUS: f32 = 80.0;
pub const SHAVE_SLOW: f32 = 1.5;

/// A blow of ours that lands, as far as the pieces care.
#[derive(Debug, Clone, Copy, Default)]
pub struct Blow {
    pub foe: u32,
    /// A charged blow, a full draw, a special.
    pub heavy: bool,
    /// Swung by hand, and how far out along its reach the foe begins (0..1; only then).
    pub reach: Option<f32>,
    pub airborne: bool,
    /// The foe's health left, percent, and whether it is a boss or a mini-boss.
    pub left_pct: i32,
    pub big: bool,
    /// It burns, freezes, is poisoned or limned.
    pub ailing: bool,
    /// Already a crit by the dice.
    pub crit: bool,
    /// Part of a whole blow (burning ground bites often): less than that sets nothing off.
    pub worth: f32,
}

/// What becomes of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub pct: i32,
    /// It crits after all.
    pub sure_crit: bool,
    pub kindle: i32,
    /// The bell rings.
    pub regards: bool,
    /// It lands a second time.
    pub echo: bool,
    /// Slips it collected.
    pub slips: u8,
    /// It takes all the health that is left.
    pub fells: bool,
    /// It met the foe with the tip.
    pub tip: bool,
}

impl Default for Outcome {
    fn default() -> Self {
        Self {
            pct: 100,
            sure_crit: false,
            kindle: 0,
            regards: false,
            echo: false,
            slips: 0,
            fells: false,
            tip: false,
        }
    }
}

/// Our own timers and counts.
#[derive(Debug, Clone, Default)]
pub struct Fighter {
    /// Where the shade stands, which way it faces, how long still.
    pub shade: Option<(V2, f32, f32)>,
    /// Since the last swing.
    rest: f32,
    /// The current swing's share (the Long Pause).
    swing_pct: i32,
    slips: HashMap<u32, (u8, f32)>,
    blows: u32,
    cue_cd: f32,
    rewind_cd: f32,
    /// Where we stood, newest last (one every [`TRAIL_STEP`], the last [`REWIND_BACK`] seconds).
    trail: VecDeque<V2>,
    trail_t: f32,
    echo_t: f32,
    /// Blows landed without touching the ground.
    pub lift: u8,
    ground_t: f32,
    sure_t: f32,
    still_t: f32,
    pub stout_t: f32,
    standin_cd: f32,
    /// Highest point (least y) since the feet left the ground.
    top: Option<f32>,
    welcome_cd: f32,
    bell_t: f32,
    through: HashMap<u32, f32>,
    held: HashMap<u32, f32>,
    hearth_t: f32,
    /// The shots in the Deep Pockets.
    pockets: Vec<Caught>,
    debt: Debt,
    paid_cd: f32,
}

/// A shot in a pocket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caught {
    pub kind: u8,
    /// Whose it was.
    pub owner: u32,
    /// Struck in time to send it back.
    pub timed: bool,
}

/// What is still owed of the blows we took. (It stays when the cape comes off.)
#[derive(Debug, Clone, Copy, Default)]
struct Debt {
    left: f32,
    /// When the last blow was added: what a second takes and a blow of ours pays goes by it.
    whole: f32,
    /// Run off since the last time some of it came off.
    due: f32,
    t: f32,
}

/// What the body does this tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct Body {
    pub feet: V2,
    pub on_floor: bool,
    /// Water carries it, or it slides down a wall: no fall goes on.
    pub held: bool,
    pub speed: f32,
    pub busy: bool,
    pub fighting: bool,
}

/// What a tick brought.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tick {
    /// The Long Pause is ready now.
    pub ready: bool,
    /// Landed after a fall of so many px.
    pub landed: Option<f32>,
    /// Heavy Welcome: a thump.
    pub thump: bool,
    /// Featherweight: the burst's power.
    pub burst: Option<i32>,
    /// The Night Door's shell is due.
    pub bell: bool,
}

impl Fighter {
    pub fn new() -> Self {
        Self {
            swing_pct: 100,
            ..Self::default()
        }
    }

    /// Another zone: nobody there knows us.
    pub fn new_zone(&mut self) {
        self.trail.clear();
        self.shade = None;
        self.slips.clear();
        self.through.clear();
        self.held.clear();
        self.lift = 0;
        self.top = None;
    }

    pub fn tick(&mut self, w: &Worn, b: Body, dt: f32) -> Tick {
        let mut out = Tick::default();
        if let Some(s) = &mut self.shade {
            s.2 -= dt;
        }
        self.shade = self.shade.filter(|s| s.2 > 0.0 && w.has(Power::Shade));
        for t in [
            &mut self.echo_t,
            &mut self.sure_t,
            &mut self.stout_t,
            &mut self.standin_cd,
            &mut self.welcome_cd,
            &mut self.cue_cd,
            &mut self.rewind_cd,
            &mut self.paid_cd,
        ] {
            *t = (*t - dt).max(0.0);
        }
        for m in [&mut self.through, &mut self.held] {
            m.retain(|_, t| {
                *t -= dt;
                *t > 0.0
            });
        }
        self.slips.retain(|_, (_, t)| {
            *t -= dt;
            *t > 0.0
        });
        let before = self.rest;
        self.rest += dt;
        out.ready =
            w.has(Power::Pause) && before < PAUSE_SECS && self.rest >= PAUSE_SECS && b.fighting;

        self.stood(b, dt);

        // Falls.
        if b.held {
            self.top = None;
        } else if b.on_floor {
            if let Some(top) = self.top.take() {
                let fall = b.feet.y - top;
                out.landed = Some(fall);
                if w.has(Power::HeavyWelcome) && fall >= WELCOME_FALL && self.welcome_cd <= 0.0 {
                    self.welcome_cd = WELCOME_EVERY;
                    out.thump = true;
                }
            }
        } else {
            self.top = Some(self.top.map_or(b.feet.y, |t| t.min(b.feet.y)));
        }
        // Blows in the air.
        if b.on_floor || b.held {
            self.ground_t += dt;
            if self.ground_t >= LANDED && self.lift > 0 {
                let n = std::mem::take(&mut self.lift);
                if n >= LIFT_BURST && w.four(SetId::Featherweight) && b.on_floor {
                    out.burst = Some(i32::from(n) * LIFT_BURST_PCT);
                }
            }
        } else {
            self.ground_t = 0.0;
        }
        // Standing still.
        if b.on_floor && b.speed < 5.0 && !b.busy {
            self.still_t += dt;
        } else {
            self.still_t = 0.0;
        }
        if w.two(SetId::NightDoor) && b.fighting {
            self.bell_t += dt;
            if self.bell_t >= BELL_EVERY as f32 {
                self.bell_t = 0.0;
                out.bell = true;
            }
        }
        out
    }

    /// A dash began at `feet`.
    pub fn dashed(&mut self, w: &Worn, feet: V2, facing: f32) {
        if w.has(Power::Shade) {
            self.shade = Some((feet, facing, SHADE_SECS));
        }
    }

    /// A swing began. True: the shade slashes too.
    pub fn swung(&mut self, w: &Worn) -> bool {
        self.swing_pct = if !w.has(Power::Pause) {
            100
        } else if self.rest >= PAUSE_SECS {
            PAUSE_PCT
        } else {
            HASTY_PCT
        };
        self.rest = 0.0;
        w.has(Power::Shade) && self.shade.is_some()
    }

    /// The Long Pause has been long enough.
    pub fn paused(&self) -> bool {
        self.rest >= PAUSE_SECS
    }

    pub fn blow(&mut self, w: &Worn, b: Blow) -> Outcome {
        let mut o = Outcome::default();
        if w.none() {
            return o;
        }
        let whole = b.worth >= 1.0;
        if let Some(at) = b.reach {
            o.pct = o.pct * self.swing_pct / 100;
            if w.has(Power::ArmsLength) {
                o.tip = at >= TIP_FROM;
                o.pct = o.pct * if o.tip { TIP_PCT } else { CLOSE_PCT } / 100;
            }
        }
        if w.has(Power::SmallPrint) && whole {
            if b.heavy {
                o.slips = self.slips.remove(&b.foe).map_or(0, |s| s.0);
                o.pct = o.pct * (100 + SLIP_PCT * i32::from(o.slips)) / 100;
            } else {
                let s = self.slips.entry(b.foe).or_insert((0, 0.0));
                *s = ((s.0 + 1).min(MAX_SLIPS), SLIP_SECS);
            }
        }
        if w.has(Power::LastStraw) {
            let low = b.left_pct < STRAW_BELOW;
            o.fells = low && !b.big;
            o.pct = o.pct
                * if low && b.big {
                    STRAW_BIG_PCT
                } else {
                    STRAW_PCT
                }
                / 100;
        }
        if w.two(SetId::Featherweight) {
            o.pct = o.pct * (100 + LIFT_PCT * i32::from(self.lift)) / 100;
            if b.airborne && whole {
                self.lift = (self.lift + 1).min(MAX_LIFT);
            }
        }
        if w.two(SetId::CloseShave) && whole && self.sure_t > 0.0 {
            self.sure_t = 0.0;
            o.sure_crit = !b.crit;
        }
        if w.has(Power::OwedAndPaid) && whole && self.paid_cd <= 0.0 && self.debt.left > 0.0 {
            self.paid_cd = PAID_EVERY;
            self.debt.left = (self.debt.left - self.debt.whole * PAID_PCT as f32 / 100.0).max(0.0);
        }
        if w.has(Power::KindRegards) && whole {
            self.blows += 1;
            o.regards = self.blows.is_multiple_of(REGARDS_EVERY);
        }
        if w.has(Power::EchoCoat) && whole && self.echo_t > 0.0 {
            self.echo_t = 0.0;
            o.echo = true;
        }
        if w.has(Power::CueCloak) && whole && b.ailing {
            o.kindle = CUE_KINDLE;
        }
        o
    }

    /// Slips on a foe (drawn over it).
    pub fn slips(&self) -> impl Iterator<Item = (u32, u8)> + '_ {
        self.slips.iter().map(|(id, (n, _))| (*id, *n))
    }

    /// An ability of ours went off.
    pub fn cast(&mut self, w: &Worn) {
        if w.has(Power::EchoCoat) {
            self.echo_t = ECHO_WAITS;
        }
    }

    pub fn echo_waits(&self) -> bool {
        self.echo_t > 0.0
    }

    /// A blow went through us in a dash. True: it counts.
    pub fn shaved(&mut self, w: &Worn) -> bool {
        // (One dash through a flurry is one dodge.)
        if !w.two(SetId::CloseShave) || self.sure_t > SHAVE_WAITS - 0.4 {
            return false;
        }
        self.sure_t = SHAVE_WAITS;
        true
    }

    pub fn sure(&self) -> bool {
        self.sure_t > 0.0
    }

    /// We dash through foe `id`: whether that does anything again.
    pub fn through(&mut self, w: &Worn, id: u32) -> bool {
        if !(w.has(Power::Duster) || w.has(Power::Goodbyes)) || self.through.contains_key(&id) {
            return false;
        }
        self.through.insert(id, THROUGH_EVERY);
        true
    }

    /// An up-slash meets foe `id`: whether it stays up there.
    pub fn juggles(&mut self, w: &Worn, id: u32, big: bool) -> bool {
        if !w.has(Power::Juggler) || big || self.held.contains_key(&id) {
            return false;
        }
        self.held.insert(id, JUGGLE_EVERY);
        true
    }

    /// Shots from in front ring off.
    pub fn braced(&self, w: &Worn) -> bool {
        w.has(Power::Keyhole) && self.still_t >= BRACE_AFTER
    }

    /// We were hit. True: the stand-in takes our place.
    pub fn hurt(&mut self, w: &Worn) -> bool {
        self.still_t = 0.0;
        if w.has(Power::Doorkeeper) && self.stout_t <= 0.0 {
            self.stout_t = STOUT_SECS;
        }
        if w.has(Power::StandIn) && self.standin_cd <= 0.0 {
            self.standin_cd = STANDIN_EVERY;
            return true;
        }
        false
    }

    /// How far we have come down (px) since the top of this flight.
    pub fn fall(&self, feet: V2) -> f32 {
        self.top.map_or(0.0, |t| feet.y - t)
    }

    /// A down-slash of the Cellar Door lands: the power of the burst, if the fall was deep enough.
    /// `bounce`: it met a foe and springs off again (on the floor the flight ends by itself, [`Self::tick`]).
    pub fn door(&mut self, w: &Worn, feet: V2, bounce: bool) -> Option<i32> {
        let fall = self.fall(feet);
        if !w.has(Power::CellarDoor) || fall < DOOR_FALL {
            return None;
        }
        if bounce {
            self.top = Some(feet.y);
        }
        Some((DOOR_BASE + DOOR_PER_TILE * (fall / super::TILE) as i32).min(DOOR_MOST))
    }

    fn stood(&mut self, b: Body, dt: f32) {
        self.trail_t += dt;
        if self.trail_t < TRAIL_STEP || !b.on_floor || b.held {
            return;
        }
        self.trail_t = 0.0;
        // (Carried off by a door, a gate or a friend: what was before is somewhere else.)
        if self
            .trail
            .back()
            .is_some_and(|p| (*p - b.feet).length() > 120.0)
        {
            self.trail.clear();
        }
        self.trail.push_back(b.feet);
        while self.trail.len() > (REWIND_BACK as f32 / TRAIL_STEP) as usize {
            self.trail.pop_front();
        }
    }

    /// A blow is about to cost `cost` of `max` health: where Yesterday's Coat puts us instead.
    pub fn rewinds(&mut self, w: &Worn, cost: i32, max: i32) -> Option<V2> {
        let heavy = i64::from(cost) * 100 >= i64::from(max) * i64::from(REWIND_SHARE);
        if !w.has(Power::Yesterday) || !heavy || self.rewind_cd > 0.0 {
            return None;
        }
        let to = self.trail.front().copied()?;
        self.trail.clear();
        self.rewind_cd = REWIND_EVERY as f32;
        Some(to)
    }

    /// We struck a shot out of the air. True: it is in a pocket now.
    pub fn pocket(&mut self, w: &Worn, shot: Caught) -> bool {
        let room = w.has(Power::DeepPockets) && self.pockets.len() < POCKETS;
        if room {
            self.pockets.push(shot);
        }
        room
    }

    /// Shots in the pockets.
    pub fn pocketed(&self) -> usize {
        self.pockets.len()
    }

    /// A charged blow: everything that is in there.
    pub fn turn_out(&mut self, w: &Worn) -> Vec<Caught> {
        let all = std::mem::take(&mut self.pockets);
        if w.has(Power::DeepPockets) {
            all
        } else {
            Vec::new()
        }
    }

    /// Which part of a blow of `amount` is only owed.
    pub fn only_owed(w: &Worn, amount: i32) -> i32 {
        if w.has(Power::OwedAndPaid) {
            (amount / OWED_PART).max(0)
        } else {
            0
        }
    }

    /// A blow landed, `amount` of which is owed.
    pub fn owe(&mut self, amount: i32) {
        if amount > 0 {
            self.debt.left += amount as f32;
            self.debt.whole = self.debt.left;
        }
    }

    /// What is still owed.
    pub fn owes(&self) -> i32 {
        self.debt.left.ceil() as i32
    }

    /// `dt` more: how much of what is owed comes off now, of `hp`. The last point of health it never takes.
    pub fn collect(&mut self, hp: i32, dt: f32) -> i32 {
        let d = &mut self.debt;
        if hp <= 0 {
            *d = Debt::default();
            return 0;
        }
        let run = (d.whole / OWED_SECS * dt).min(d.left);
        d.left -= run;
        d.due += run;
        d.t += dt;
        // (A thousandth short of nothing is nothing.)
        let over = d.left < 0.01;
        if d.t < OWED_STEP && !over {
            return 0;
        }
        let n = if over { d.due.round() } else { d.due.floor() };
        d.due -= n;
        d.t = 0.0;
        if over {
            *d = Debt::default();
        }
        (n as i32).min(hp - 1)
    }

    /// The Candle Thief covers itself like the elite did.
    pub fn covered(&mut self) {
        self.stout_t = self.stout_t.max(THEFT_SECS as f32);
    }

    /// A light of ours was struck out: whether Call and Answer pays for it (not for every foe of a crowd).
    pub fn cued(&mut self) -> bool {
        let pays = self.cue_cd <= 0.0;
        if pays {
            self.cue_cd = CUE_EVERY;
        }
        pays
    }

    /// Standing at a hearth for `dt` more: whether it warms now.
    pub fn hearth(&mut self, dt: f32) -> bool {
        self.hearth_t += dt;
        let due = self.hearth_t >= HEARTH_EVERY;
        if due {
            self.hearth_t = 0.0;
        }
        due
    }
}

/// How far out along a reach of `reach` px a foe begins whose nearest edge is `near` px away.
pub fn along(near: f32, reach: f32) -> f32 {
    (near / reach.max(1.0)).clamp(0.0, 1.0)
}

/// What a named piece shows on every screen: numbers in `AbilityCast` (abilities have 1-99, the relic
/// wave and the class specials 199 and up). Append only.
pub mod sign {
    /// The shade slashes.
    pub const SHADE_CUT: u8 = 100;
    pub const DOOR: u8 = 101;
    pub const THUMP: u8 = 102;
    pub const AXE: u8 = 103;
    pub const REGARDS: u8 = 104;
    pub const HOMESICK: u8 = 105;
    pub const KNOCK: u8 = 106;
    pub const SHELL: u8 = 107;
    pub const FEATHERS: u8 = 108;
    /// A light of the sender's was struck out: kindle for whoever is near.
    pub const CUE: u8 = 109;
    pub const STANDIN: u8 = 110;
    pub const SHAVE: u8 = 111;
    /// The sender dashed and left a shade.
    pub const SHADE: u8 = 112;
    /// A light goes to whoever is worst hurt (`dir`: where, from `pos`).
    pub const MOTE: u8 = 113;
    /// The second blow of an echo.
    pub const ECHO: u8 = 114;

    /// Back to where the sender stood (from `pos`, and to there).
    pub const REWIND: u8 = 115;
    /// A felling blow goes on.
    pub const REACH: u8 = 116;
    /// The Candle Thief at work, and its fire.
    pub const THEFT: u8 = 117;
    pub const FIRE: u8 = 118;
    /// The Deep Pockets are turned out.
    pub const POCKETS: u8 = 119;

    pub const LAST: u8 = 139;

    pub const fn is(num: u8) -> bool {
        num >= SHADE_CUT && num <= LAST
    }

    /// Its stagger is for ordinary foes only.
    pub const fn shakes(num: u8) -> bool {
        matches!(num, THUMP | SHELL)
    }

    pub const fn name(num: u8) -> &'static str {
        match num {
            SHADE_CUT | SHADE => "Shade",
            DOOR => "Cellar Door",
            THUMP => "Heavy Welcome",
            AXE => "Round Trip",
            REGARDS => "Kind Regards",
            HOMESICK => "Homesick",
            KNOCK => "Knock-On Effect",
            SHELL => "Night Door",
            FEATHERS => "Featherweight",
            CUE => "Call and Answer",
            STANDIN => "Stand-In",
            SHAVE => "Close Shave",
            MOTE => "Lamplit Apron",
            ECHO => "Echo",
            REWIND => "Yesterday's Coat",
            REACH => "Long Shadow",
            THEFT | FIRE => "Candle Thief",
            POCKETS => "Deep Pockets",
            _ => "named gear",
        }
    }

    /// The effect sheet that shows it (none: it is drawn another way).
    pub const fn art(num: u8) -> &'static str {
        match num {
            SHADE_CUT => "named_shade_cut",
            DOOR | THUMP => "named_quake",
            AXE => "named_axe",
            REGARDS | CUE => "named_mend",
            HOMESICK => "shot_arrow",
            KNOCK => "named_knock",
            POCKETS => "named_glint",
            SHELL => "named_shell_burst",
            FEATHERS => "named_feathers",
            SHAVE => "named_glint",
            ECHO => "named_echo",
            REWIND => "named_rewind",
            REACH => "named_reach",
            THEFT => "named_theft",
            FIRE => "named_shell_burst",
            _ => "",
        }
    }
}
