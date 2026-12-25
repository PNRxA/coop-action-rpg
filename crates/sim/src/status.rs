//! Status effects on players and enemies: burn, chill, poison, stagger, shielded, haste.
//!
//! A [`StatusSet`] is owned by whoever simulates the bearer (the local player's own client; an
//! enemy's zone authority). Others only see the replicated bit mask (`PlayerState::status`,
//! `EntityState::status`) and draw icons/tints from it ([`StatusSet::from_mask`]).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

pub const STATUSES_EMBEDDED: &str = include_str!("../../../godot/data/statuses.json");

/// What a status does (the code behaviour); its numbers come from data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Burn,
    Chill,
    Poison,
    Stagger,
    Shielded,
    Haste,
    /// Lit up by a focus: the next blow that isn't a focus's strikes it out (docs/MAGIC.md).
    Limned,
}

impl StatusKind {
    /// Whether players can have it. (Only foes are limned: whatever a message says, no player
    /// gets it or shows it.)
    pub fn on_players(self) -> bool {
        self != StatusKind::Limned
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatusDef {
    pub id: String,
    /// Wire id and bit in replicated status masks (0..16).
    pub num: u8,
    pub name: String,
    pub kind: StatusKind,
    /// Seconds between damage ticks (burn/poison).
    #[serde(default)]
    pub tick: f32,
    #[serde(default = "one")]
    pub max_stacks: u8,
    /// Default strength in percent (chill slow, shield absorb, haste speed-up).
    #[serde(default)]
    pub magnitude: i32,
    /// Duration on bosses, percent (0 = immune).
    #[serde(default = "hundred")]
    pub boss_secs_pct: i32,
    #[serde(default)]
    pub color: [u8; 3],
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub blurb: String,
}

fn one() -> u8 {
    1
}
fn hundred() -> i32 {
    100
}

/// `[status id, seconds, power]` in data.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatusRef(pub String, pub f32, pub i32);

/// `statuses.json`: every status, and what foes' blows leave (by the source's name).
#[derive(Debug, Clone, Deserialize)]
pub struct StatusCatalog {
    pub statuses: Vec<StatusDef>,
    #[serde(default)]
    pub enemy_sources: BTreeMap<String, StatusRef>,
}

impl StatusCatalog {
    /// Ids unique, numbers in range, sources resolve.
    pub fn parse(json: &str) -> Result<Self, String> {
        let c: Self = serde_json::from_str(json).map_err(|e| format!("statuses.json: {e}"))?;
        let mut seen = std::collections::BTreeSet::new();
        for s in &c.statuses {
            if s.num >= 16 || !seen.insert(s.num) {
                return Err(format!("status {}: num must be unique and < 16", s.id));
            }
        }
        for (k, st) in &c.enemy_sources {
            c.status_by_id(&st.0)
                .ok_or_else(|| format!("enemy source {k}: unknown status {}", st.0))?;
        }
        Ok(c)
    }

    pub fn status_by_id(&self, id: &str) -> Option<&StatusDef> {
        self.statuses.iter().find(|s| s.id == id)
    }

    pub fn status_by_num(&self, num: u8) -> Option<&StatusDef> {
        self.statuses.iter().find(|s| s.num == num)
    }

    pub fn status_by_kind(&self, kind: StatusKind) -> Option<&StatusDef> {
        self.statuses.iter().find(|s| s.kind == kind)
    }
}

static CATALOG: OnceLock<StatusCatalog> = OnceLock::new();

/// Installs the catalogue from the game's data file (once, before anything reads it).
pub fn install(json: &str) -> Result<(), String> {
    CATALOG
        .set(StatusCatalog::parse(json)?)
        .map_err(|_| "status catalogue already installed".to_owned())
}

/// The statuses (the installed data file, or the embedded copy).
pub fn statuses() -> &'static StatusCatalog {
    CATALOG
        .get_or_init(|| StatusCatalog::parse(STATUSES_EMBEDDED).expect("embedded statuses parse"))
}

/// One active status.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatusInst {
    pub kind: StatusKind,
    /// Wire id / mask bit.
    pub num: u8,
    pub secs: f32,
    /// Damage per tick (burn/poison, per stack) or strength in percent (chill/shielded/haste).
    pub power: i32,
    pub stacks: u8,
    max_stacks: u8,
    tick: f32,
    tick_t: f32,
}

/// What one [`StatusSet::tick`] produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatusTick {
    /// Damage over time due this tick (burn + poison).
    pub dot: i32,
    /// Statuses that ran out (wire ids).
    pub expired: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatusSet {
    list: Vec<StatusInst>,
}

/// Default strength for `power == 0` applications.
fn effective_power(def: &StatusDef, power: i32) -> i32 {
    match def.kind {
        StatusKind::Burn | StatusKind::Poison => power.max(1),
        StatusKind::Stagger => 0,
        _ if power > 0 => power,
        _ => def.magnitude,
    }
}

impl StatusSet {
    /// Applies `def` for `secs` (scaled down on bosses per `boss_secs_pct`). Re-applying
    /// refreshes the duration, keeps the stronger power and adds a stack (up to the maximum).
    /// Returns true if it was not active before.
    pub fn apply(&mut self, def: &StatusDef, secs: f32, power: i32, boss: bool) -> bool {
        let secs = if boss {
            secs * def.boss_secs_pct as f32 / 100.0
        } else {
            secs
        };
        if secs <= 0.0 {
            return false;
        }
        let power = effective_power(def, power);
        if let Some(s) = self.list.iter_mut().find(|s| s.num == def.num) {
            s.secs = s.secs.max(secs);
            s.power = s.power.max(power);
            s.stacks = (s.stacks + 1).min(s.max_stacks);
            return false;
        }
        self.list.push(StatusInst {
            kind: def.kind,
            num: def.num,
            secs,
            power,
            stacks: 1,
            max_stacks: def.max_stacks.max(1),
            tick: def.tick,
            tick_t: 0.0,
        });
        true
    }

    /// [`Self::apply`] by wire id (catalogue lookup). Unknown ids are ignored.
    pub fn apply_num(&mut self, num: u8, secs: f32, power: i32, boss: bool) -> bool {
        statuses()
            .status_by_num(num)
            .is_some_and(|d| self.apply(d, secs, power, boss))
    }

    /// Advances timers; returns the damage-over-time that fell due and what expired.
    pub fn tick(&mut self, dt: f32) -> StatusTick {
        let mut dot = 0;
        let mut out = self.tick_each(dt, |_, harm| dot = harm.saturating_add(dot));
        out.dot = dot;
        out
    }

    /// [`Self::tick`] that shows `harm` the damage of each status (its wire id) by itself, for who
    /// has to know whose it is. `dot` stays 0.
    pub fn tick_each(&mut self, dt: f32, mut harm: impl FnMut(u8, i32)) -> StatusTick {
        let mut out = StatusTick::default();
        for s in &mut self.list {
            let live = dt.min(s.secs);
            s.secs -= dt;
            if s.tick > 0.0 {
                s.tick_t += live;
                while s.tick_t >= s.tick - 1e-4 {
                    s.tick_t -= s.tick;
                    harm(s.num, s.power.saturating_mul(i32::from(s.stacks)));
                }
            }
            if s.secs <= 0.0 {
                out.expired.push(s.num);
            }
        }
        self.list.retain(|s| s.secs > 0.0);
        out
    }

    pub fn get(&self, kind: StatusKind) -> Option<&StatusInst> {
        self.list.iter().find(|s| s.kind == kind)
    }

    pub fn has(&self, kind: StatusKind) -> bool {
        self.get(kind).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = &StatusInst> {
        self.list.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn remove(&mut self, kind: StatusKind) {
        self.list.retain(|s| s.kind != kind);
    }

    /// Replication mask: bit `num` set for each active status.
    pub fn mask(&self) -> u16 {
        self.list.iter().fold(0, |m, s| m | (1 << (s.num & 15)))
    }

    /// Whether somebody who applies status `num` at `power` has the say about its strength: it is
    /// new, or no weaker than what was there.
    pub fn outdone(&self, num: u8, power: i32) -> bool {
        self.list
            .iter()
            .find(|s| s.num == num)
            .is_none_or(|s| power >= s.power)
    }

    /// `secs` have gone by with nobody there to see what it did.
    pub fn outlast(&mut self, secs: f32) {
        for s in &mut self.list {
            s.secs -= secs;
        }
        self.list.retain(|s| s.secs > 0.0);
    }

    /// Movement / action speed multiplier (chill slows, haste quickens).
    pub fn speed_mul(&self) -> f32 {
        let chill = self
            .get(StatusKind::Chill)
            .map_or(0.0, |s| s.power.clamp(0, 90) as f32 / 100.0);
        let haste = self
            .get(StatusKind::Haste)
            .map_or(0.0, |s| s.power.clamp(0, 100) as f32 / 100.0);
        (1.0 - chill) * (1.0 + haste)
    }

    /// Swing cooldown multiplier (haste: shorter; chill: longer).
    pub fn attack_time_mul(&self) -> f32 {
        1.0 / self.speed_mul().max(0.2)
    }

    /// Reeling: can't act.
    pub fn staggered(&self) -> bool {
        self.has(StatusKind::Stagger)
    }

    /// Damage after a Shielded status (which is used up by the hit). Returns
    /// `(damage, absorbed)`.
    pub fn absorb(&mut self, raw: i32) -> (i32, bool) {
        let Some(i) = self
            .list
            .iter()
            .position(|s| s.kind == StatusKind::Shielded)
        else {
            return (raw, false);
        };
        let pct = self.list[i].power.clamp(0, 100);
        self.list.remove(i);
        if raw <= 0 {
            return (raw, true);
        }
        (((raw * (100 - pct)) + 50) / 100, true)
    }

    /// Display-only set rebuilt from a replicated mask (puppets, icons). A client that takes
    /// over an enemy's simulation also starts from this: short tails at a nominal strength.
    pub fn from_mask(mask: u16, tail_secs: f32, dot_power: i32) -> Self {
        let mut s = Self::default();
        for def in &statuses().statuses {
            if mask & (1 << (def.num & 15)) != 0 {
                s.apply(def, tail_secs, dot_power, false);
            }
        }
        s
    }

    /// Remaining seconds (tenths, saturating) and strength per status `num` (0..8), for
    /// `EntityState::{status_secs, status_power}` (protocol v9).
    pub fn wire(&self) -> ([u8; 8], [u16; 8]) {
        let mut secs = [0u8; 8];
        let mut power = [0u16; 8];
        for st in &self.list {
            let i = usize::from(st.num);
            if i < 8 {
                secs[i] = (st.secs * 10.0).ceil().clamp(1.0, 255.0) as u8;
                let p = st.power.max(0) * i32::from(st.stacks.max(1));
                power[i] = p.clamp(0, i32::from(u16::MAX)) as u16;
            }
        }
        (secs, power)
    }

    /// The set a client that takes over an enemy continues with: the replicated durations and
    /// strengths (stacks folded into the power), or a short tail at `dot_power` for a status
    /// the snapshot has no duration for.
    pub fn from_wire(
        mask: u16,
        secs: &[u8; 8],
        power: &[u16; 8],
        tail_secs: f32,
        dot_power: i32,
    ) -> Self {
        let mut s = Self::default();
        for def in &statuses().statuses {
            if mask & (1 << (def.num & 15)) == 0 {
                continue;
            }
            let i = usize::from(def.num);
            let (t, p) = match (secs.get(i), power.get(i)) {
                (Some(&t), Some(&p)) if t > 0 => (f32::from(t) / 10.0, i32::from(p)),
                _ => (tail_secs, dot_power),
            };
            // Durations are already boss-scaled on the old authority.
            s.apply(def, t, p, false);
        }
        s
    }
}

/// Status ids (wire numbers) in a mask, in catalogue order.
pub fn mask_statuses(mask: u16) -> impl Iterator<Item = &'static StatusDef> {
    statuses()
        .statuses
        .iter()
        .filter(move |d| mask & (1 << (d.num & 15)) != 0)
}

/// A player's status mask without what players can't have.
pub fn on_players(mask: u16) -> u16 {
    mask_statuses(mask)
        .filter(|d| d.kind.on_players())
        .fold(0, |m, d| m | 1 << (d.num & 15))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(kind: StatusKind) -> &'static StatusDef {
        statuses().status_by_kind(kind).unwrap()
    }

    #[test]
    fn burn_ticks_and_expires() {
        let mut s = StatusSet::default();
        assert!(s.apply(def(StatusKind::Burn), 1.0, 4, false));
        let mut dot = 0;
        let mut expired = vec![];
        for _ in 0..70 {
            let t = s.tick(1.0 / 60.0);
            dot += t.dot;
            expired.extend(t.expired);
        }
        // Ticks every 0.5 s for 1 s: two ticks of 4.
        assert_eq!(dot, 8);
        assert_eq!(expired, vec![def(StatusKind::Burn).num]);
        assert!(s.is_empty());
    }

    #[test]
    fn poison_stacks_up_to_the_cap_and_refreshes() {
        let mut s = StatusSet::default();
        let p = def(StatusKind::Poison);
        assert!(s.apply(p, 2.0, 3, false));
        for _ in 0..10 {
            assert!(!s.apply(p, 3.0, 3, false));
        }
        let inst = s.get(StatusKind::Poison).unwrap();
        assert_eq!(inst.stacks, p.max_stacks);
        assert!((inst.secs - 3.0).abs() < 1e-6);
        // One tick per second: 3 * stacks.
        let t = s.tick(1.0);
        assert_eq!(t.dot, 3 * i32::from(p.max_stacks));
    }

    #[test]
    fn chill_and_haste_change_speed() {
        let mut s = StatusSet::default();
        assert_eq!(s.speed_mul(), 1.0);
        s.apply(def(StatusKind::Chill), 2.0, 0, false);
        let chilled = s.speed_mul();
        assert!((chilled - 0.65).abs() < 1e-4, "default 35% slow: {chilled}");
        assert!(s.attack_time_mul() > 1.0);
        s.apply(def(StatusKind::Haste), 2.0, 0, false);
        assert!(s.speed_mul() > chilled);
        s.remove(StatusKind::Chill);
        assert!((s.speed_mul() - 1.25).abs() < 1e-4);
        assert!(s.attack_time_mul() < 1.0);
    }

    #[test]
    fn a_player_is_never_limned() {
        let foe = StatusSet::from_mask(u16::MAX, 2.0, 1);
        assert!(foe.has(StatusKind::Limned));
        let all = foe.mask();
        let bit = 1 << def(StatusKind::Limned).num;
        assert_eq!(on_players(all), all & !bit);
        assert_eq!(on_players(bit), 0);
        // It neither slows nor hurts, and one shows as one icon.
        let mut s = StatusSet::default();
        s.apply(def(StatusKind::Limned), 4.0, 60, false);
        assert_eq!((s.speed_mul(), s.tick(1.0).dot), (1.0, 0));
        assert_eq!(mask_statuses(s.mask()).count(), 1);
    }

    #[test]
    fn shield_absorbs_one_hit() {
        let mut s = StatusSet::default();
        assert_eq!(s.absorb(10), (10, false));
        s.apply(def(StatusKind::Shielded), 5.0, 70, false);
        assert_eq!(s.absorb(10), (3, true));
        assert_eq!(s.absorb(10), (10, false), "used up");
        // Default magnitude when power is 0.
        s.apply(def(StatusKind::Shielded), 5.0, 0, false);
        assert_eq!(s.get(StatusKind::Shielded).unwrap().power, 60);
    }

    #[test]
    fn bosses_resist_and_stagger_is_immune_on_bosses() {
        let mut s = StatusSet::default();
        assert!(!s.apply(def(StatusKind::Stagger), 1.0, 0, true));
        assert!(s.apply(def(StatusKind::Stagger), 1.0, 0, false));
        assert!(s.staggered());
        let mut b = StatusSet::default();
        b.apply(def(StatusKind::Chill), 4.0, 0, true);
        assert!(b.get(StatusKind::Chill).unwrap().secs < 4.0);
    }

    #[test]
    fn mask_round_trip() {
        let mut s = StatusSet::default();
        s.apply(def(StatusKind::Burn), 1.0, 2, false);
        s.apply(def(StatusKind::Haste), 1.0, 0, false);
        let m = s.mask();
        let r = StatusSet::from_mask(m, 0.5, 1);
        assert_eq!(r.mask(), m);
        let names: Vec<_> = mask_statuses(m).map(|d| d.id.as_str()).collect();
        assert_eq!(names, vec!["burn", "haste"]);
    }

    #[test]
    fn wire_round_trip_keeps_durations_and_power() {
        // Regression: a new authority used to restart enemy statuses as 1 s tails.
        let mut s = StatusSet::default();
        s.apply(def(StatusKind::Burn), 6.0, 3, false);
        s.apply(def(StatusKind::Poison), 8.0, 2, false);
        s.apply(def(StatusKind::Poison), 8.0, 2, false); // 2 stacks
        s.apply(def(StatusKind::Chill), 4.0, 0, false);
        s.tick(0.5);
        let (secs, power) = s.wire();
        let r = StatusSet::from_wire(s.mask(), &secs, &power, 1.0, 1);
        assert_eq!(r.mask(), s.mask());
        let burn = r.get(StatusKind::Burn).unwrap();
        assert!((burn.secs - 5.5).abs() < 0.11, "{}", burn.secs);
        assert_eq!(burn.power, 3);
        let poison = r.get(StatusKind::Poison).unwrap();
        assert_eq!(
            poison.power * i32::from(poison.stacks),
            4,
            "damage per tick kept"
        );
        assert!(poison.secs > 7.0);
        assert!((r.get(StatusKind::Chill).unwrap().secs - 3.5).abs() < 0.11);
        // No duration on the wire (e.g. a mask from an old snapshot): short tail.
        let t = StatusSet::from_wire(1, &[0; 8], &[0; 8], 1.0, 9);
        assert_eq!(t.get(StatusKind::Burn).unwrap().power, 9);
        assert!((t.get(StatusKind::Burn).unwrap().secs - 1.0).abs() < 1e-4);
    }
}
