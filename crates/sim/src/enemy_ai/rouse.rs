//! **Roused**: what a foe does about someone who shoots it from out of its sight or reach
//! (docs/RANGED.md, "Foes at range"). Data: `ai.rouse` ([`super::defs::RouseParams`]).
//!
//! Only a **far** hit (more than [`FAR`] px between the shooter and the body, further than any
//! slash) of someone with a ranged weapon rouses ([`EnemyBrain::take_shot`]); without one, every
//! function here returns the ordinary value and the archetype's own brain runs untouched. The
//! same goes for a roused foe with a player close: this is only about the far ones.
//!
//! A roused foe sees further ([`EnemyBrain::sight`]), chases faster and shrugs off the flinch of
//! further far shots; shooters and casters reach further ([`EnemyBrain::reach`]). Its stage is
//! `phase` on the wire, the seconds left are `meter` (tenths), both unused by ordinary foes
//! otherwise, so puppets show it and a zone made again continues it:
//!
//! - [`HUNT`]: its own brain chases; toward a shooter who isn't level it walks below him.
//! - [`LEAP`]: springs up to his ledge or over a gap (`Windup` with a telegraph, `Attack`).
//! - [`COVER`]: it got nowhere for `patience` seconds: backs off behind a guard (the pale ward
//!   of an elite shield; far shots do `cover` %), then tries again.
//!
//! Bosses don't use the stages: shot from afar with nobody close for a while they are **kept at
//! range**, walk faster and swap attacks that can't reach a target up high (`swap`).

use super::super::math::{V2, approach};
use super::{
    Archetype, AttackId, Drive, EnemyBrain, HitResult, Mode, Sense, ambusher, blinker, champion,
    rare, roller, shroud, splicer, warden,
};

/// A hit from further than this (px from the shooter's chest to the body) is a far one. The
/// longest charged slash there can be reaches 83 px from the feet.
pub const FAR: f32 = 90.0;
/// Weapon looks (`Slot::Weapon` variants) of the ranged families (docs/RANGED.md): the tiers up to VI,
/// then Daybright's.
pub const RANGED_LOOKS: [std::ops::RangeInclusive<u16>; 2] = [33..=56, 95..=97];

/// Stages (`EnemyBrain::phase` of an ordinary foe; 0 = calm).
pub const HUNT: u8 = 1;
pub const COVER: u8 = 2;
pub const LEAP: u8 = 3;

const CHEST: f32 = 12.0;
/// A target within this height is on its level.
const LEVEL: f32 = 36.0;
/// How long it keeps its guard up before it tries again.
const COVER_SECS: f32 = 2.5;
const LEAP_WINDUP: f32 = 0.45;
/// It springs at someone at most this far to the side, and this much over his feet.
const LEAP_DX: f32 = 120.0;
const LEAP_OVER: f32 = 24.0;
/// (`nodes/enemy.rs` pulls with the same.)
pub const GRAVITY: f32 = 900.0;
/// Lights and shards for a target up high start this far over him.
const DROP_OVER: f32 = 90.0;

impl EnemyBrain {
    /// Px between someone's chest (standing at `from`) and its body (at `feet`).
    fn gap(&self, feet: V2, from: V2) -> f32 {
        let r = self.hurt_rect(feet);
        let c = from - V2::new(0.0, CHEST);
        let dx = (r.pos.x - c.x).max(c.x - r.pos.x - r.size.x).max(0.0);
        let dy = (r.pos.y - c.y).max(c.y - r.pos.y - r.size.y).max(0.0);
        V2::new(dx, dy).length()
    }

    /// Whether a hit by someone at `from` counts as a far shot.
    pub fn far_from(&self, feet: V2, from: V2) -> bool {
        self.gap(feet, from) > FAR
    }

    /// Whether a shot can touch it at all; what isn't is flown through. Not: under the floor,
    /// or a boss whose fight hasn't started, from afar.
    pub fn shootable(&self, feet: V2, from: V2) -> bool {
        self.alive() && !self.untouchable() && !(self.waiting() && self.far_from(feet, from))
    }

    /// Whether aim assist may give it away: not while it hides.
    pub fn shows_itself(&self) -> bool {
        self.alive()
            && !self.untouchable()
            && !self.hanging()
            && !(self.def.archetype == Archetype::Ambusher && ambusher::disguised(self))
            && !shroud::hidden(self)
            && !rare::hidden(self)
    }

    /// Whether aim assist bends a shot to it: never to a sleeping mini-boss, which is only woken on
    /// purpose. (One aimed straight at it still lands.) To a rare foe that hides once it was struck.
    pub fn draws_aim(&self) -> bool {
        let found = rare::hidden(self) && !self.untouchable() && self.hp < self.max_hp;
        (self.shows_itself() || found) && !champion::asleep(self)
    }

    /// A boss asleep or still roaring.
    fn waiting(&self) -> bool {
        self.def.is_boss() && (self.phase == 0 || self.mode == Mode::Intro)
    }

    /// [`Self::blocks`] for a shot by someone at `from` flying along `knock`. From afar a
    /// rolling shell turns stones from above too, and a folded Wicklure's glass turns everything.
    pub fn blocks_shot(&self, knock: V2, feet: V2, from: V2) -> bool {
        self.blocks(knock)
            || (self.far_from(feet, from)
                && (roller::rolling(self)
                    || (self.def.archetype == Archetype::Ambusher && ambusher::disguised(self))))
    }

    /// What a shot by someone at `from` does to it, in damage: less behind its guard.
    pub fn shot_damage(&self, damage: i32, feet: V2, from: V2) -> i32 {
        // (Nothing is won against a mini-boss from beyond its reach.)
        if champion::out_of_reach(self, from) {
            (damage / 10).max(1)
        } else if self.is_ordinary() && self.guarding() && self.far_from(feet, from) {
            // (A mini-boss's ward counts from any side, in `worth`.)
            (damage * self.def.ai.rouse.cover / 100).max(1)
        } else {
            damage
        }
    }

    /// Applies a hit by someone with a ranged weapon at `from`: like
    /// [`Self::take_hit_from`] up close; a far one rouses it.
    pub fn take_shot(&mut self, damage: i32, knock: V2, feet: V2, from: V2) -> HitResult {
        if !self.far_from(feet, from) {
            return self.take_hit_from(damage, knock);
        }
        if !self.shootable(feet, from) {
            return HitResult::Ignored;
        }
        // (A chant breaks at any hit, and so does a splicer's line.)
        let steady =
            self.roused() && !matches!(self.def.archetype, Archetype::Mender | Archetype::Splicer);
        let result = if self.blocks_shot(knock, feet, from) {
            self.flash();
            HitResult::Blocked
        } else {
            self.land_hit(self.shot_damage(damage, feet, from), knock, steady)
        };
        if self.alive() {
            self.rouse();
        }
        result
    }

    /// Someone far away shoots at it (or at whoever called it).
    pub fn rouse(&mut self) {
        self.rouse_t = self.def.ai.rouse.secs;
        // (Mini-bosses keep `phase` and `meter` for themselves, like bosses, and rare foes have ways of
        // their own.)
        if self.is_ordinary() && self.phase == 0 {
            self.phase = HUNT;
            self.rouse_wait = 0.0;
        }
    }

    /// Uses the stages below (neither boss, mini-boss nor rare foe).
    pub fn is_ordinary(&self) -> bool {
        !self.def.is_boss()
            && !matches!(
                self.def.archetype,
                Archetype::Champion | Archetype::Rare | Archetype::Part
            )
    }

    pub fn roused(&self) -> bool {
        self.rouse_t > 0.0
    }

    /// Its guard is up against far shots (shown as a ward by every client).
    pub fn guarding(&self) -> bool {
        self.alive()
            && (self.is_ordinary() && self.phase == COVER && free(self) || champion::warded(self))
    }

    /// How far it notices players.
    pub(super) fn sight(&self) -> f32 {
        let far = if self.roused() {
            self.def.ai.rouse.sight
        } else {
            0.0
        };
        self.def.aggro.max(far)
    }

    /// How far up and down its ranged answer finds a target (`usual`: its ordinary limit).
    pub(super) fn sight_y(&self, usual: f32) -> f32 {
        if self.roused() {
            usual.max(self.def.ai.rouse.height)
        } else {
            usual
        }
    }

    /// The same for a boss: whoever shot it is in the fight, however high he stands.
    pub(super) fn boss_sight_y(&self, usual: f32) -> f32 {
        if self.roused() {
            usual.max(self.def.ai.rouse.sight)
        } else {
            usual
        }
    }

    /// Reach of its (ranged) attack.
    pub(super) fn reach(&self) -> f32 {
        let far = if self.roused() {
            self.def.ai.rouse.range
        } else {
            0.0
        };
        self.def.ai.range.max(far)
    }

    pub(super) fn chase_speed(&self) -> f32 {
        self.def.chase_speed * self.haste
    }
}

/// Wire `meter`: a boss's stagger meter, an ordinary foe's tenths of a second still roused.
pub(super) fn wire(b: &EnemyBrain) -> u8 {
    if !b.is_ordinary() || !b.alive() {
        b.meter
    } else {
        (b.rouse_t * 10.0).ceil().clamp(0.0, 255.0) as u8
    }
}

pub(super) fn restore(b: &mut EnemyBrain) {
    if b.is_ordinary() {
        b.rouse_t = f32::from(b.meter) / 10.0;
        b.meter = 0;
    }
}

/// Not in the middle of an attack, a fall, a climb...
fn free(b: &EnemyBrain) -> bool {
    matches!(b.mode, Mode::Idle | Mode::Chase | Mode::Prowl) && !b.hanging() && !shroud::hidden(b)
}

fn calm(b: &mut EnemyBrain) {
    b.rouse_t = 0.0;
    b.rouse_wait = 0.0;
    b.phase = 0;
}

fn stage(b: &mut EnemyBrain, stage: u8) {
    b.phase = stage;
    b.rouse_wait = 0.0;
}

/// Before the archetype's own brain: `Some` when being roused decides this tick.
pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Option<Drive> {
    b.haste = 1.0;
    if b.def.is_boss() {
        boss_tick(b, s);
    }
    if !b.is_ordinary() || !b.roused() {
        return None;
    }
    let dt = s.dt;
    let rp = &b.def.ai.rouse;
    b.rouse_t -= dt;
    if b.phase == LEAP {
        b.rouse_t = b.rouse_t.max(0.1);
        if let Some(d) = leap(b, s) {
            return Some(d);
        }
        stage(b, HUNT);
    }
    if !b.roused() {
        calm(b);
        return None;
    }
    if !free(b) {
        return None;
    }
    let target = s
        .targets
        .iter()
        .copied()
        .enumerate()
        .min_by(|(_, p), (_, q)| b.gap(s.pos, *p).total_cmp(&b.gap(s.pos, *q)));
    let Some((i, t)) = target.filter(|(_, t)| (*t - s.pos).length() < rp.sight) else {
        stage(b, HUNT);
        return None;
    };
    if !b.far_from(s.pos, t) {
        // Close enough for its own ways.
        stage(b, HUNT);
        return None;
    }
    b.haste = rp.haste;
    if rp.cover >= 100 && rp.leap <= 0.0 {
        return None;
    }
    b.rouse_wait += dt;
    let d = t - s.pos;
    let level = d.y.abs() < LEVEL;
    // Its longer reach gets to him right now (a roll only along his floor).
    let shoots = b.cd <= 0.0
        && rp.range > 0.0
        && (level || rp.height > 0.0)
        && d.length() <= b.reach()
        && blinker::gets_to(b, s, t);
    let mends =
        b.def.archetype == Archetype::Mender && b.cd <= 0.0 && s.wounded || splicer::wants(b, s);
    if b.phase == COVER {
        if b.rouse_wait >= COVER_SECS {
            stage(b, HUNT);
        }
        return if shoots || mends {
            None
        } else {
            Some(take_cover(b, s, t))
        };
    }
    let stopped = s.vel.x.abs() < 6.0;
    let grounded = s.on_floor && !s.airborne.get(i).copied().unwrap_or(false);
    if grounded
        && b.cd <= 0.0
        && (-LEVEL..=rp.leap).contains(&-d.y)
        && rp.leap > 0.0
        && d.x.abs() <= LEAP_DX
        && (!level || stopped)
    {
        b.face_toward(t.x, s.pos.x);
        b.phase = LEAP;
        let n = if b.def.archetype == Archetype::Dropper {
            AttackId::Pounce
        } else {
            AttackId::Lunge
        };
        b.begin_windup(n, LEAP_WINDUP, t);
        return Some(Drive::ground(0.0));
    }
    // Getting closer counts, on his level or on the way to a ledge it can spring up to.
    let leapable = rp.leap > 0.0 && -d.y <= rp.leap && d.x.abs() > LEAP_DX;
    if !stopped && (level || leapable) {
        b.rouse_wait = 0.0;
    }
    if b.rouse_wait > rp.patience && rp.cover < 100 && !shoots {
        stage(b, COVER);
        return Some(take_cover(b, s, t));
    }
    if level || rp.height > 0.0 {
        return None;
    }
    // Below or above him: as close as the floor goes.
    take_over(b);
    b.face_toward(t.x, s.pos.x);
    let go = d.x.abs() > 8.0 && !b.blocked_ahead(s);
    Some(walk(b, s, go))
}

/// The state its own brain finds when it goes on: on the chase, with nothing half done.
fn take_over(b: &mut EnemyBrain) {
    b.aggro = true;
    (b.mode, b.t) = if b.def.archetype == Archetype::Dropper {
        (Mode::Prowl, b.def.ai.give_up)
    } else {
        (Mode::Chase, 0.0)
    };
}

fn walk(b: &EnemyBrain, s: &Sense, go: bool) -> Drive {
    Drive::ground(if go {
        f32::from(b.facing) * b.chase_speed() * b.speed_mul()
    } else {
        approach(s.vel.x, 0.0, 900.0 * s.dt)
    })
}

/// Behind its guard: shield-bearers (and a splicer with a friend on its line) hold their ground facing the shooter, others back away.
fn take_cover(b: &mut EnemyBrain, s: &Sense, t: V2) -> Drive {
    take_over(b);
    if b.def.archetype == Archetype::Warden {
        warden::link(b, s);
    }
    b.face_toward(t.x, s.pos.x);
    // (A splicer holding a line would walk out of its own thread.)
    if matches!(b.def.archetype, Archetype::Guard | Archetype::Warden) || splicer::link(b).is_some()
    {
        return walk(b, s, false);
    }
    b.facing = -b.facing;
    // (No further than it can still see him: there it stands behind its guard.)
    let go = !b.blocked_ahead(s) && (t - s.pos).length() < b.sight() * 0.9;
    walk(b, s, go)
}

/// The spring up to him. `None` when it is over (or was knocked out of it).
fn leap(b: &mut EnemyBrain, s: &Sense) -> Option<Drive> {
    match b.mode {
        Mode::Windup => {
            b.t -= s.dt;
            if b.t > 0.0 {
                return Some(walk(b, s, false));
            }
            let d = b.aim - s.pos;
            let vy = (2.0 * GRAVITY * ((-d.y).max(0.0) + LEAP_OVER)).sqrt();
            let down = LEAP_OVER + d.y.max(0.0);
            let flight = vy / GRAVITY + (2.0 * down / GRAVITY).sqrt();
            b.mode = Mode::Attack;
            b.t = flight + 0.3;
            // (`aim` is its flight from here on.)
            b.aim = V2::new(d.x / flight, 0.0);
            Some(Drive {
                vy: Some(-vy),
                ..Drive::ground(b.aim.x)
            })
        }
        Mode::Attack => {
            b.t -= s.dt;
            if b.t <= 0.0 || (s.on_floor && s.vel.y >= 0.0) {
                take_over(b);
                b.cd = b.def.ai.cooldown / b.speed_mul();
                return None;
            }
            Some(Drive::ground(b.aim.x))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Bosses
// ---------------------------------------------------------------------------------------------

/// `rouse_wait` counts how long nobody has been close.
fn boss_tick(b: &mut EnemyBrain, s: &Sense) {
    b.rouse_t = (b.rouse_t - s.dt).max(0.0);
    if s.targets.iter().any(|t| !b.far_from(s.pos, *t)) {
        b.rouse_wait = 0.0;
    } else {
        b.rouse_wait += s.dt;
    }
    if kept_at_range(b) {
        b.haste = b.def.ai.rouse.haste;
    }
}

/// Shot from afar lately, and nobody has come close for a while.
fn kept_at_range(b: &EnemyBrain) -> bool {
    b.roused() && b.rouse_wait >= b.def.ai.rouse.patience
}

/// Kept at range by a target too high for what `swap` lists.
pub(super) fn out_of_reach(b: &EnemyBrain, t: V2) -> bool {
    kept_at_range(b) && b.home.y - t.y > b.def.ai.rouse.height
}

/// The attack to take instead of `a` against a target it is kept away from.
pub(super) fn boss_answer(b: &EnemyBrain, a: AttackId, t: V2) -> AttackId {
    if !out_of_reach(b, t) {
        return a;
    }
    let swap = &b.def.ai.rouse.swap;
    swap.get(a.name()).map_or(a, |to| AttackId::from_name(to))
}

/// Where what falls on `t` starts: `usual`, or higher up over a shooter on a ledge.
pub(super) fn drop_from(b: &EnemyBrain, usual: f32, t: V2) -> f32 {
    if kept_at_range(b) {
        usual.min(t.y - DROP_OVER)
    } else {
        usual
    }
}
