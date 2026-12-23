//! Active abilities: casting rules (cost, cooldown, telegraph), the effect maths (damage, heals,
//! shields, statuses — all scaled by the caster's stats and relics) and the small simulations of
//! what an ability leaves in the world (projectiles, areas, the lure decoy).
//!
//! The caster's client simulates its effects and detects their hits on the enemies it displays;
//! the hits go through the normal enemy-hit path (`EntityHit` / `EntityHitStatus` → authority →
//! `HitResolved`). Other clients replay the same effects cosmetically from `AbilityCast`.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::EntityId;

use super::data::{AbilityDef, AbilityKind, SpecialDef, StatusRef, kit};
use super::kindle::Kindle;
use super::relic::RelicBonuses;
use crate::logic::math::{Rect, V2};

/// Ability slots on the bar.
pub const SLOTS: usize = 3;
/// Reserved ability wire id for Hearthmend in `AbilityCast`.
pub const MEND_NUM: u8 = 0;
/// Wire ids 200+ in `AbilityCast` are weapon specials (200 + class id), cosmetic elsewhere.
pub const SPECIAL_NUM_BASE: u8 = 200;
/// Wire id of the full-HP wave relic in `AbilityCast` (cosmetic elsewhere).
pub const WAVE_NUM: u8 = 199;

/// The caster's numbers that abilities scale with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caster {
    pub attack: i32,
    pub max_hp: i32,
    pub defence: i32,
    /// Dash-cooldown reduction stat (Agility), percent; half of it shortens ability cooldowns.
    pub dash_pct: i32,
}

/// A status to inflict, resolved to absolute numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatusApply {
    pub num: u8,
    pub secs: f32,
    pub power: i32,
}

/// Resolves a data status reference: burn/poison power is percent of Attack per tick, the
/// others keep their magnitude (0 = status default). Durations get the relic bonus.
pub fn resolve_status(r: &StatusRef, attack: i32, relics: &RelicBonuses) -> Option<StatusApply> {
    let def = kit().status_by_id(&r.0)?;
    let power = match def.kind {
        super::data::StatusKind::Burn | super::data::StatusKind::Poison => {
            (attack * r.2 / 100).max(1)
        }
        _ => r.2,
    };
    Some(StatusApply {
        num: def.num,
        secs: relics.status_secs(r.1),
        power,
    })
}

/// Damage of one ability hit.
pub fn ability_damage(power_pct: i32, attack: i32, crit: bool) -> i32 {
    let d = (attack * power_pct / 100).max(1);
    if crit { d * 2 } else { d }
}

/// Cooldown after Agility (half the dash-cooldown stat) and relics.
pub fn cooldown(def: &AbilityDef, c: &Caster, relics: &RelicBonuses) -> f32 {
    let agility = (c.dash_pct.clamp(0, 60) / 2) as f32 / 100.0;
    relics.cooldown(def.cooldown * (1.0 - agility)).max(0.5)
}

/// Kindle cost after relics.
pub fn cost(def: &AbilityDef, relics: &RelicBonuses) -> f32 {
    relics.cost(def.cost)
}

/// HP a support heal restores on a player with `target_max_hp`, boosted by the caster's
/// Max HP above the base 30 (Vigor): +1% per 6 extra HP, capped at +60%.
pub fn heal_amount(def: &AbilityDef, c: &Caster, target_max_hp: i32) -> i32 {
    let bonus = ((c.max_hp - 30).max(0) / 6).min(60);
    (target_max_hp * def.heal_pct * (100 + bonus) / 10_000).max(1)
}

/// Shield strength (absorb percent) of a guard: the status magnitude plus Defence, a point each
/// up to 10, less and less after that (never more than 20 in all), capped.
pub fn shield_power(base_pct: i32, c: &Caster) -> i32 {
    let over = (c.defence - 10).max(0);
    (base_pct + c.defence.min(10) + 10 * over / (over + 10)).clamp(10, 90)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastError {
    Unknown,
    Cooldown,
    Kindle,
    Busy,
}

impl std::fmt::Display for CastError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CastError::Unknown => write!(f, "no ability there"),
            CastError::Cooldown => write!(f, "not ready"),
            CastError::Kindle => write!(f, "not enough kindle"),
            CastError::Busy => write!(f, "busy"),
        }
    }
}

/// Per-ability cooldown timers (by wire id).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cooldowns {
    left: BTreeMap<u8, (f32, f32)>,
}

impl Cooldowns {
    pub fn tick(&mut self, dt: f32) {
        for v in self.left.values_mut() {
            v.0 -= dt;
        }
        self.left.retain(|_, v| v.0 > 0.0);
    }

    pub fn start(&mut self, num: u8, secs: f32) {
        self.left.insert(num, (secs, secs.max(0.01)));
    }

    pub fn ready(&self, num: u8) -> bool {
        !self.left.contains_key(&num)
    }

    /// Remaining fraction (1 = just used, 0 = ready).
    pub fn frac(&self, num: u8) -> f32 {
        self.left
            .get(&num)
            .map_or(0.0, |(l, t)| (l / t).clamp(0.0, 1.0))
    }

    pub fn left(&self, num: u8) -> f32 {
        self.left.get(&num).map_or(0.0, |v| v.0)
    }

    pub fn clear(&mut self) {
        self.left.clear();
    }

    /// Everything comes round `secs` sooner.
    pub fn sooner(&mut self, secs: f32) {
        self.tick(secs);
    }
}

/// Checks and pays for a cast (kindle spent, cooldown started). `busy` = the caster can't act
/// (hurt, staggered, channelling, already winding up).
pub fn begin_cast(
    def: &AbilityDef,
    c: &Caster,
    relics: &RelicBonuses,
    kindle: &mut Kindle,
    cds: &mut Cooldowns,
    busy: bool,
) -> Result<(), CastError> {
    if busy {
        return Err(CastError::Busy);
    }
    if !cds.ready(def.num) {
        return Err(CastError::Cooldown);
    }
    if !kindle.spend(cost(def, relics)) {
        return Err(CastError::Kindle);
    }
    cds.start(def.num, cooldown(def, c, relics));
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Effects in the world
// ---------------------------------------------------------------------------------------------

/// What a hit from an effect does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitInfo {
    /// Wire id of the source (ability num, `SPECIAL_NUM_BASE + class`, `WAVE_NUM`).
    pub source: u8,
    /// Percent of Attack per hit (rolled for crit when it lands).
    pub power: i32,
    /// Knockback multiplier.
    pub knock: f32,
    pub status: Option<StatusApply>,
    /// Status stacks to apply (poison specials).
    pub stacks: u8,
    /// Heal the caster this share of the damage dealt, percent.
    pub lifesteal_pct: i32,
}

impl HitInfo {
    pub fn new(source: u8, power: i32) -> Self {
        Self {
            source,
            power,
            knock: 1.0,
            status: None,
            stacks: 1,
            lifesteal_pct: 0,
        }
    }
}

/// A projectile: straight (bolt, waves) or returning (boomerang).
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub pos: V2,
    pub vel: V2,
    pub radius: f32,
    pub age: f32,
    pub life: f32,
    /// Comes back to the caster after half its life.
    pub returning: bool,
    /// Keeps going through enemies (otherwise the first hit ends it).
    pub pierce: bool,
    /// Stops at walls.
    pub solid: bool,
    pub hit: HitInfo,
    /// Entities already hit on this leg (`false` out, `true` back).
    hits: BTreeSet<(bool, EntityId)>,
}

impl Shot {
    pub fn new(pos: V2, dir: V2, speed: f32, range: f32, radius: f32, hit: HitInfo) -> Self {
        let dir = if dir.length() > 1e-3 {
            dir * (1.0 / dir.length())
        } else {
            V2::new(1.0, 0.0)
        };
        Self {
            pos,
            vel: dir * speed,
            radius: radius.max(2.0),
            age: 0.0,
            life: (range / speed.max(1.0)).max(0.05),
            returning: false,
            pierce: false,
            solid: true,
            hit,
            hits: BTreeSet::new(),
        }
    }

    /// A boomerang: out for `range`, then back to `owner`.
    pub fn boomerang(pos: V2, dir: V2, speed: f32, range: f32, radius: f32, hit: HitInfo) -> Self {
        let mut s = Self::new(pos, dir, speed, range * 2.0, radius, hit);
        s.returning = true;
        s.pierce = true;
        s.solid = false;
        s
    }

    /// Only the way back of a boomerang: from `pos` (`to` from the owner) straight home.
    pub fn homing(pos: V2, to: V2, speed: f32, radius: f32, hit: HitInfo) -> Self {
        let mut s = Self::boomerang(pos, to, speed, to.length().max(24.0), radius, hit);
        s.age = s.life * 0.5;
        s
    }

    pub fn coming_back(&self) -> bool {
        self.returning && self.age >= self.life * 0.5
    }

    /// Advances; `owner` is where a returning shot flies back to. False when it's done.
    pub fn step(&mut self, dt: f32, owner: V2) -> bool {
        self.age += dt;
        if self.returning {
            let half = self.life * 0.5;
            if self.age < half {
                // Slow down towards the turn.
                let k = 1.0 - self.age / half;
                self.pos += self.vel * (dt * (0.35 + 0.65 * k));
            } else {
                let to = owner - self.pos;
                let d = to.length();
                if d < 12.0 && self.age > half + 0.05 {
                    return false;
                }
                let speed = self.vel.length().max(60.0);
                self.pos += to * (speed * dt / d.max(1e-3)).min(1.0);
            }
            return self.age < self.life * 1.6;
        }
        self.pos += self.vel * dt;
        self.age < self.life
    }

    pub fn rect(&self) -> Rect {
        Rect::new(
            self.pos.x - self.radius,
            self.pos.y - self.radius,
            self.radius * 2.0,
            self.radius * 2.0,
        )
    }

    /// Records a hit on `e`; false if this leg already hit it. A non-piercing shot is spent by
    /// its first hit (the caller removes it).
    pub fn try_hit(&mut self, e: EntityId) -> bool {
        self.hits.insert((self.coming_back(), e))
    }
}

/// An area that deals damage in ticks (bursts, spins, clouds, weapon specials).
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub center: V2,
    /// Follows the caster at this offset (spins, flurries); `None` = fixed.
    pub follow: Option<V2>,
    pub radius: f32,
    /// Hitbox override (flurries hit the swing rectangle) relative to the centre.
    pub half: Option<V2>,
    pub ticks_left: u8,
    pub interval: f32,
    t: f32,
    pub hit: HitInfo,
    /// Total lifetime for drawing (ticks × interval).
    pub life: f32,
    pub age: f32,
}

impl Area {
    pub fn new(center: V2, radius: f32, ticks: u8, interval: f32, hit: HitInfo) -> Self {
        let ticks = ticks.max(1);
        Self {
            center,
            follow: None,
            radius,
            half: None,
            ticks_left: ticks,
            interval: interval.max(0.02),
            t: 0.0,
            hit,
            life: (f32::from(ticks) * interval.max(0.02)).max(0.2),
            age: 0.0,
        }
    }

    /// Advances; returns `(tick_now, alive)`. The first tick fires on the first step.
    pub fn step(&mut self, dt: f32, owner: V2) -> (bool, bool) {
        if let Some(off) = self.follow {
            self.center = owner + off;
        }
        self.age += dt;
        self.t -= dt;
        let mut tick = false;
        if self.ticks_left > 0 && self.t <= 0.0 {
            self.ticks_left -= 1;
            self.t += self.interval;
            tick = true;
        }
        (tick, self.ticks_left > 0 || self.age < self.life)
    }

    pub fn rect(&self) -> Rect {
        let h = self.half.unwrap_or(V2::new(self.radius, self.radius));
        Rect::new(
            self.center.x - h.x,
            self.center.y - h.y,
            h.x * 2.0,
            h.y * 2.0,
        )
    }

    /// Circle (or the override box) against an enemy hurtbox.
    pub fn touches(&self, r: &Rect) -> bool {
        if self.half.is_some() {
            return self.rect().intersects(r);
        }
        circle_hits_rect(self.center, self.radius, r)
    }
}

/// Lure decoy: enemies near it chase it until it gutters out (then it bursts).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoy {
    pub pos: V2,
    pub secs: f32,
    pub radius: f32,
    /// Bosses and mini-bosses don't fall for it.
    pub small: bool,
}

impl Decoy {
    pub fn step(&mut self, dt: f32) -> bool {
        self.secs -= dt;
        self.secs > 0.0
    }

    /// The decoy pulls this enemy (by its position).
    pub fn pulls(&self, enemy: V2) -> bool {
        (enemy - self.pos).length() <= self.radius
    }
}

pub fn circle_hits_rect(c: V2, r: f32, rect: &Rect) -> bool {
    (rect.nearest(c) - c).length() <= r
}

/// The things a cast puts into the world, built from the definition and the caster.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CastEffects {
    pub shots: Vec<Shot>,
    pub areas: Vec<Area>,
    pub decoy: Option<Decoy>,
    /// Teleport by this offset (blink), checked against walls by the caller.
    pub blink: Option<V2>,
    pub iframes: f32,
    /// Self status (guard) or party status (hymn).
    pub status: Option<StatusApply>,
    /// Party heal (pulse): percent of each target's Max HP etc. — see [`heal_amount`].
    pub heal: bool,
    /// Radius of support effects.
    pub radius: f32,
    /// Plunge down first (slam in the air).
    pub plunge: bool,
}

/// Effects of ability `def` cast at `feet` facing `facing` (±1), aimed `aim` (unit vector or
/// zero for "facing"), by caster `c`. `airborne` changes slams and spins.
pub fn cast_effects(
    def: &AbilityDef,
    c: &Caster,
    relics: &RelicBonuses,
    feet: V2,
    facing: f32,
    airborne: bool,
) -> CastEffects {
    let mut out = CastEffects {
        radius: def.radius,
        ..Default::default()
    };
    let chest = feet + V2::new(0.0, -14.0);
    let fwd = V2::new(facing, 0.0);
    let mut hit = HitInfo::new(def.num, def.power);
    hit.knock = def.knock;
    hit.status = def
        .status
        .as_ref()
        .and_then(|s| resolve_status(s, c.attack, relics));
    match def.kind {
        AbilityKind::Bolt => {
            out.shots.push(Shot::new(
                chest + fwd * 8.0,
                fwd,
                def.speed,
                def.range,
                def.radius,
                hit,
            ));
        }
        AbilityKind::Boomerang => {
            out.shots.push(Shot::boomerang(
                chest + fwd * 8.0,
                fwd,
                def.speed,
                def.range,
                def.radius,
                hit,
            ));
        }
        AbilityKind::Slam => {
            out.plunge = airborne;
            out.areas.push(Area::new(
                feet + V2::new(0.0, -8.0),
                def.radius,
                1,
                0.2,
                hit,
            ));
        }
        AbilityKind::Nova => {
            out.areas.push(Area::new(chest, def.radius, 1, 0.25, hit));
        }
        AbilityKind::Spin => {
            let mut a = Area::new(chest, def.radius, def.ticks, def.interval, hit);
            a.follow = Some(V2::new(0.0, -14.0));
            out.areas.push(a);
        }
        AbilityKind::Cloud => {
            let ticks = ((def.secs / def.interval.max(0.05)).round() as u8).max(1);
            out.areas.push(Area::new(
                feet + V2::new(facing * 26.0, -16.0),
                def.radius,
                ticks,
                def.interval,
                hit,
            ));
        }
        AbilityKind::Blink => {
            out.blink = Some(fwd * def.range);
            out.iframes = def.iframes;
        }
        AbilityKind::Guard => {
            out.status = hit.status.map(|mut s| {
                let base = kit().status_by_num(s.num).map_or(60, |d| d.magnitude);
                s.power = shield_power(if s.power > 0 { s.power } else { base }, c);
                s
            });
        }
        AbilityKind::Pulse => {
            out.heal = true;
        }
        AbilityKind::Hymn => {
            out.status = hit.status;
        }
        AbilityKind::Lure => {
            out.decoy = Some(Decoy {
                pos: feet + fwd * 20.0,
                secs: def.secs,
                radius: def.radius,
                small: false,
            });
        }
    }
    out
}

/// The burst a lure leaves when it gutters out.
pub fn lure_burst(def: &AbilityDef, c: &Caster, relics: &RelicBonuses, pos: V2) -> Area {
    let _ = (c, relics);
    Area::new(
        pos + V2::new(0.0, -8.0),
        40.0,
        1,
        0.2,
        HitInfo::new(def.num, def.power),
    )
}

/// Effects of a charged heavy swing's class special (`dagger` and `scythe` only change the
/// swing itself: see [`special_hit_mods`]).
pub fn special_effects(
    class: crate::logic::stats::WeaponClass,
    sp: &SpecialDef,
    c: &Caster,
    relics: &RelicBonuses,
    feet: V2,
    facing: f32,
) -> CastEffects {
    use crate::logic::stats::WeaponClass as W;
    let mut out = CastEffects::default();
    let chest = feet + V2::new(0.0, -14.0);
    let fwd = V2::new(facing, 0.0);
    let mut hit = HitInfo::new(SPECIAL_NUM_BASE + class as u8, sp.power);
    hit.status = sp
        .status
        .as_ref()
        .and_then(|s| resolve_status(s, c.attack, relics));
    match class {
        W::ShortBlade => {
            let mut a = Area::new(chest + fwd * 18.0, sp.radius, sp.ticks, sp.interval, hit);
            a.follow = Some(V2::new(facing * 18.0, -14.0));
            a.half = Some(V2::new(sp.radius * 0.6, 12.0));
            // The swing itself is the first hit; the flurry follows.
            a.t_offset(sp.interval);
            out.areas.push(a);
        }
        W::LongBlade => {
            let mut s = Shot::new(chest + fwd * 10.0, fwd, sp.speed, sp.range, sp.radius, hit);
            s.pierce = true;
            out.shots.push(s);
        }
        W::Hammer => {
            for d in [-1.0f32, 1.0] {
                let mut s = Shot::new(
                    feet + V2::new(d * 8.0, -6.0),
                    V2::new(d, 0.0),
                    sp.speed,
                    sp.range,
                    sp.radius,
                    hit,
                );
                s.pierce = true;
                out.shots.push(s);
            }
        }
        W::Spear => {
            let mut a = Area::new(chest + fwd * 20.0, sp.radius, 1, sp.secs.max(0.1), hit);
            a.follow = Some(V2::new(facing * 20.0, -14.0));
            a.half = Some(V2::new(sp.radius, 10.0));
            a.life = sp.secs.max(0.1);
            out.areas.push(a);
            out.blink = None;
        }
        W::Axe | W::Staff => {
            let mut a = Area::new(chest, sp.radius, sp.ticks, sp.interval, hit);
            a.follow = Some(V2::new(0.0, -14.0));
            out.areas.push(a);
        }
        // (A ranged class's special is the full-draw shot itself: `logic/ranged.rs`.)
        W::Dagger | W::Scythe | W::Bow | W::Arbalest | W::Sling => {}
        // (A focus's is what it lit: `game/magic.rs`.)
        W::Wisplamp | W::Spindle | W::Censer => {}
    }
    out
}

impl Area {
    /// Delays the first tick.
    pub fn t_offset(&mut self, secs: f32) {
        self.t = secs;
        self.life += secs;
    }
}

/// How a class special changes the heavy swing's own hit: extra status (dagger), lifesteal
/// (scythe).
pub fn special_hit_mods(
    class: crate::logic::stats::WeaponClass,
    sp: &SpecialDef,
    c: &Caster,
    relics: &RelicBonuses,
) -> (Option<StatusApply>, u8, i32) {
    use crate::logic::stats::WeaponClass as W;
    match class {
        W::Dagger => (
            sp.status
                .as_ref()
                .and_then(|s| resolve_status(s, c.attack, relics)),
            sp.stacks.max(1),
            0,
        ),
        W::Scythe => (None, 1, sp.lifesteal_pct),
        _ => (None, 1, 0),
    }
}

/// The relic wave thrown by slashes at full HP.
pub fn full_hp_wave(power: i32, feet: V2, dir: [i8; 2]) -> Shot {
    let d = V2::new(f32::from(dir[0]), f32::from(dir[1]));
    let mut s = Shot::new(
        feet + V2::new(0.0, -14.0) + d * 12.0,
        d,
        240.0,
        90.0,
        8.0,
        HitInfo::new(WAVE_NUM, power),
    );
    s.pierce = true;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caster() -> Caster {
        Caster {
            attack: 20,
            max_hp: 60,
            defence: 4,
            dash_pct: 20,
        }
    }

    fn def(id: &str) -> &'static AbilityDef {
        kit().ability(id).unwrap()
    }

    #[test]
    fn cast_pays_kindle_and_starts_cooldown() {
        let d = def("cinder_bolt");
        let c = caster();
        let r = RelicBonuses::default();
        let mut k = Kindle::new(100.0);
        let mut cds = Cooldowns::default();
        assert_eq!(
            begin_cast(d, &c, &r, &mut k, &mut cds, false),
            Err(CastError::Kindle)
        );
        k.gain(100.0);
        assert_eq!(
            begin_cast(d, &c, &r, &mut k, &mut cds, true),
            Err(CastError::Busy)
        );
        assert_eq!(begin_cast(d, &c, &r, &mut k, &mut cds, false), Ok(()));
        assert!((k.cur - (100.0 - d.cost)).abs() < 1e-4);
        assert_eq!(
            begin_cast(d, &c, &r, &mut k, &mut cds, false),
            Err(CastError::Cooldown)
        );
        assert!(cds.frac(d.num) > 0.99);
        // Agility shortens the cooldown: dash 20% -> 10% shorter.
        let cd = cooldown(d, &c, &r);
        assert!((cd - d.cooldown * 0.9).abs() < 1e-4, "{cd}");
        let mut t = 0.0;
        while !cds.ready(d.num) {
            cds.tick(0.1);
            t += 0.1;
        }
        assert!((t - cd).abs() < 0.11);
        assert_eq!(cds.frac(d.num), 0.0);
    }

    #[test]
    fn relics_cut_cost_and_cooldown() {
        let d = def("rootquake");
        let c = caster();
        let r = RelicBonuses {
            cooldown_pct: 20,
            ability_cost_pct: 20,
            ..Default::default()
        };
        assert!(cooldown(d, &c, &r) < cooldown(d, &c, &RelicBonuses::default()));
        assert!((cost(d, &r) - d.cost * 0.8).abs() < 1e-4);
    }

    #[test]
    fn damage_heal_and_shield_scale_with_stats() {
        assert_eq!(ability_damage(120, 20, false), 24);
        assert_eq!(ability_damage(120, 20, true), 48);
        assert_eq!(ability_damage(1, 1, false), 1);
        let pulse = def("lantern_pulse");
        let weak = Caster {
            max_hp: 30,
            ..caster()
        };
        let tough = Caster {
            max_hp: 150,
            ..caster()
        };
        assert_eq!(heal_amount(pulse, &weak, 100), pulse.heal_pct);
        assert!(heal_amount(pulse, &tough, 100) > heal_amount(pulse, &weak, 100));
        // Heals scale with the *target's* max HP.
        assert!(heal_amount(pulse, &weak, 200) > heal_amount(pulse, &weak, 100));
        assert_eq!(shield_power(60, &caster()), 64);
        assert_eq!(
            shield_power(
                60,
                &Caster {
                    defence: 99,
                    ..caster()
                }
            ),
            78,
            "a lot of Defence is not a lot of shield"
        );
    }

    #[test]
    fn statuses_resolve_against_attack_and_relics() {
        let r = RelicBonuses {
            status_secs_pct: 50,
            ..Default::default()
        };
        let s = resolve_status(&StatusRef("burn".into(), 2.0, 25), 20, &r).unwrap();
        assert_eq!(s.power, 5);
        assert!((s.secs - 3.0).abs() < 1e-4);
        let chill = resolve_status(&StatusRef("chill".into(), 2.0, 0), 20, &r).unwrap();
        assert_eq!(chill.power, 0, "0 = the status default");
        assert!(resolve_status(&StatusRef("nope".into(), 2.0, 0), 20, &r).is_none());
    }

    #[test]
    fn every_ability_produces_its_effect() {
        let c = caster();
        let r = RelicBonuses::default();
        for d in &kit().abilities {
            let e = cast_effects(d, &c, &r, V2::new(100.0, 100.0), 1.0, false);
            let anything = !e.shots.is_empty()
                || !e.areas.is_empty()
                || e.decoy.is_some()
                || e.blink.is_some()
                || e.status.is_some()
                || e.heal;
            assert!(anything, "{} does nothing", d.id);
            if d.kind.is_offensive() && d.kind != AbilityKind::Lure {
                assert!(!e.shots.is_empty() || !e.areas.is_empty(), "{}", d.id);
            }
        }
        // Slam in the air plunges; guard's shield scales with Defence.
        let slam = cast_effects(def("rootquake"), &c, &r, V2::ZERO, 1.0, true);
        assert!(slam.plunge);
        let guard = cast_effects(def("barkward"), &c, &r, V2::ZERO, 1.0, false);
        assert_eq!(guard.status.unwrap().power, 60 + c.defence);
        let blink = cast_effects(def("wisp_step"), &c, &r, V2::ZERO, -1.0, false);
        assert!(blink.blink.unwrap().x < 0.0 && blink.iframes > 0.0);
    }

    #[test]
    fn bolt_flies_its_range_and_hits_once() {
        let mut s = Shot::new(
            V2::ZERO,
            V2::new(1.0, 0.0),
            300.0,
            240.0,
            6.0,
            HitInfo::new(1, 100),
        );
        let mut steps = 0;
        while s.step(1.0 / 60.0, V2::ZERO) {
            steps += 1;
        }
        assert!((s.pos.x - 240.0).abs() < 6.0, "{}", s.pos.x);
        assert!((steps as f32 / 60.0 - 0.8).abs() < 0.05);
        assert!(s.try_hit(EntityId(3)));
        assert!(!s.try_hit(EntityId(3)));
    }

    #[test]
    fn boomerang_goes_out_and_comes_back_hitting_twice() {
        let mut s = Shot::boomerang(
            V2::ZERO,
            V2::new(1.0, 0.0),
            270.0,
            120.0,
            8.0,
            HitInfo::new(7, 90),
        );
        assert!(s.try_hit(EntityId(1)));
        let mut far: f32 = 0.0;
        let mut back_hit = false;
        let mut n = 0;
        while s.step(1.0 / 60.0, V2::new(0.0, 0.0)) && n < 600 {
            far = far.max(s.pos.x);
            if s.coming_back() && !back_hit {
                back_hit = s.try_hit(EntityId(1));
            }
            n += 1;
        }
        assert!(far > 60.0 && far < 140.0, "turned at {far}");
        assert!(back_hit, "the return leg hits again");
        assert!(s.pos.length() < 20.0, "returned to the owner");
    }

    #[test]
    fn areas_tick_on_schedule_and_follow() {
        let mut a = Area::new(V2::ZERO, 30.0, 4, 0.12, HitInfo::new(4, 70));
        a.follow = Some(V2::new(0.0, -14.0));
        let mut ticks = 0;
        let mut frames = 0;
        loop {
            let (t, alive) = a.step(1.0 / 60.0, V2::new(50.0, 0.0));
            ticks += usize::from(t);
            frames += 1;
            if !alive || frames > 300 {
                break;
            }
        }
        assert_eq!(ticks, 4);
        assert_eq!(a.center, V2::new(50.0, -14.0));
        assert!(a.touches(&Rect::new(70.0, -20.0, 10.0, 10.0)));
        assert!(!a.touches(&Rect::new(90.0, -20.0, 10.0, 10.0)));
    }

    #[test]
    fn lure_pulls_nearby_enemies_until_it_gutters() {
        let c = caster();
        let e = cast_effects(
            def("glare_lure"),
            &c,
            &RelicBonuses::default(),
            V2::ZERO,
            1.0,
            false,
        );
        let mut d = e.decoy.unwrap();
        assert!(d.pulls(V2::new(100.0, 0.0)));
        assert!(!d.pulls(V2::new(400.0, 0.0)));
        let mut t = 0.0;
        while d.step(0.1) {
            t += 0.1;
        }
        assert!((t - def("glare_lure").secs).abs() < 0.15);
    }

    #[test]
    fn weapon_specials_differ_per_class() {
        use crate::logic::stats::WeaponClass;
        let c = caster();
        let r = RelicBonuses::default();
        for class in WeaponClass::ALL {
            let sp = kit().special(class);
            let e = special_effects(class, sp, &c, &r, V2::ZERO, 1.0);
            let (status, stacks, steal) = special_hit_mods(class, sp, &c, &r);
            let something =
                !e.shots.is_empty() || !e.areas.is_empty() || status.is_some() || steal > 0;
            // A focus's special is what it lit (`game/magic.rs`).
            if class.is_magic() {
                assert!(e.shots.is_empty() && e.areas.is_empty(), "{class:?}");
                assert!(sp.power > 0 && !sp.name.is_empty(), "{class:?}");
                continue;
            }
            // A ranged class's special is the full-draw shot itself (`ranged.json`).
            if let Some(d) = crate::logic::ranged::ranged(class) {
                assert!(
                    !something && sp.power > 0 && !sp.name.is_empty(),
                    "{class:?}"
                );
                let s = d.special;
                assert!(s.count > 1 || s.pierce > d.pierce || s.burst_shards > 0);
                continue;
            }
            assert!(something, "{class:?} has no special");
            if class == WeaponClass::Dagger {
                assert!(status.is_some() && stacks >= 2);
            }
        }
        // Hammer: shockwaves both ways; long blade: one wave forward.
        let h = special_effects(
            WeaponClass::Hammer,
            kit().special(WeaponClass::Hammer),
            &c,
            &r,
            V2::ZERO,
            1.0,
        );
        assert_eq!(h.shots.len(), 2);
        assert!(h.shots[0].vel.x * h.shots[1].vel.x < 0.0);
    }

    #[test]
    fn a_body_at_no_place_is_not_hit() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let body = Rect::from_feet(V2::new(bad, 0.0), 10.0, 20.0);
            circle_hits_rect(V2::ZERO, 50.0, &body);
            assert!(!circle_hits_rect(V2::new(bad, bad), 50.0, &body));
        }
    }
}
