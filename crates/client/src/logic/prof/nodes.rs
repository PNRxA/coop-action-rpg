//! Resource nodes: per-player harvest state (every player harvests their own copy, so co-op
//! never competes), respawn timers, the "rich" roll, tier gating, what a harvest yields and the
//! XP it gives.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::bonus::ProfBonus;
use super::data::{NodeDef, ProfCatalog};
use super::minigame::Outcome;
use crate::logic::items::DefId;
use crate::logic::loot::Rng;
use crate::logic::skills::data::SkillCatalog;

/// The professions part of a character save (a defaulted field: older saves load with none).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfSave {
    /// Unix seconds this character last harvested each node (`zone/node3`).
    pub harvested: BTreeMap<String, f64>,
    /// Harvests per node (each respawn is a new cycle for the rich roll).
    pub cycles: BTreeMap<String, u32>,
    /// Units gathered per item (lifetime).
    pub gathered: BTreeMap<DefId, u32>,
    /// Crafts per skill (lifetime).
    pub crafted: BTreeMap<String, u32>,
}

impl ProfSave {
    /// Seconds until this player's copy of node `id` grows back (0 = ready).
    pub fn wait(&self, id: &str, def: &NodeDef, now: f64, b: &ProfBonus) -> f32 {
        let Some(t) = self.harvested.get(id) else {
            return 0.0;
        };
        let respawn = f64::from(respawn_secs(def, b));
        (t + respawn - now).max(0.0) as f32
    }

    pub fn ready(&self, id: &str, def: &NodeDef, now: f64, b: &ProfBonus) -> bool {
        self.wait(id, def, now, b) <= 0.0
    }

    pub fn cycle(&self, id: &str) -> u32 {
        self.cycles.get(id).copied().unwrap_or(0)
    }

    /// Records a harvest of node `id` at `now`.
    pub fn record(&mut self, id: &str, now: f64, items: &[(DefId, u16)]) {
        self.harvested.insert(id.to_owned(), now);
        *self.cycles.entry(id.to_owned()).or_default() += 1;
        for (d, n) in items {
            *self.gathered.entry(*d).or_default() += u32::from(*n);
        }
    }

    /// Forgets harvest times that no longer matter (longer ago than any respawn).
    pub fn prune(&mut self, now: f64) {
        self.harvested.retain(|_, t| now - *t < 3600.0);
    }
}

/// Respawn time of a node for a player with these tree bonuses.
pub fn respawn_secs(def: &NodeDef, b: &ProfBonus) -> f32 {
    def.respawn * (100 - b.respawn_pct.clamp(0, 60)) as f32 / 100.0
}

/// FNV-1a over the node id, the cycle and the player's seed: whether this copy is rich.
pub fn is_rich(cat: &ProfCatalog, id: &str, cycle: u32, who: u32, b: &ProfBonus) -> bool {
    let mut h: u32 = 0x811c_9dc5;
    for byte in id
        .bytes()
        .chain(cycle.to_le_bytes())
        .chain(who.to_le_bytes())
    {
        h ^= u32::from(byte);
        h = h.wrapping_mul(0x0100_0193);
    }
    h % 100 < cat.rich_pct + b.rich_chance_pct.clamp(0, 40) as u32
}

/// A seed per player for the rich roll (FNV of the name).
pub fn player_seed(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for byte in name.bytes() {
        h ^= u32::from(byte);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Why a node can't be harvested now.
#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    /// Needs this skill level.
    Level(u16),
    /// Grows back in this many seconds.
    Respawning(f32),
}

pub fn gate(
    save: &ProfSave,
    id: &str,
    def: &NodeDef,
    level: u16,
    now: f64,
    b: &ProfBonus,
) -> Option<Gate> {
    if level < def.level {
        return Some(Gate::Level(def.level));
    }
    let w = save.wait(id, def, now, b);
    (w > 0.0).then_some(Gate::Respawning(w))
}

/// What a pool bites with for a player at `level` (weighted by the catch table).
pub fn pick_catch(def: &NodeDef, level: u16, rare_pct: i32, rng: &mut Rng) -> Option<DefId> {
    let opts: Vec<(DefId, u32)> = def
        .catches
        .iter()
        .filter(|(_, l, _)| *l <= level)
        .map(|(d, l, w)| {
            // Rarer, higher catches get a boost from "rare find" trees.
            let w = if *l > def.level {
                *w * (100 + rare_pct.clamp(0, 300) as u32) / 100
            } else {
                *w
            };
            (*d, w)
        })
        .collect();
    let total: u32 = opts.iter().map(|o| o.1).sum();
    if total == 0 {
        return None;
    }
    let mut r = rng.below(total);
    for (d, w) in opts {
        if r < w {
            return Some(d);
        }
        r -= w;
    }
    None
}

/// What a finished harvest gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harvest {
    pub items: Vec<(DefId, u16)>,
    pub xp: u32,
    pub rich: bool,
    /// A rare find (gem, trinket...) came with it.
    pub rare: bool,
}

/// Rolls a harvest: the yield (pools: `catch`), extras, rare finds, XP. Quality (0..100)
/// raises the count and the rare chance; rich nodes multiply the yield and the XP.
#[allow(clippy::too_many_arguments)]
pub fn harvest(
    cat: &ProfCatalog,
    skills: &SkillCatalog,
    def: &NodeDef,
    outcome: Outcome,
    level: u16,
    rich: bool,
    catch: Option<DefId>,
    b: &ProfBonus,
    gather_xp_pct: i32,
    rng: &mut Rng,
) -> Harvest {
    let q = outcome.quality.min(100);
    let mut items: Vec<(DefId, u16)> = Vec::new();
    let mut add = |d: DefId, n: u16| {
        if n == 0 {
            return;
        }
        match items.iter_mut().find(|(x, _)| *x == d) {
            Some(e) => e.1 += n,
            None => items.push((d, n)),
        }
    };
    let mul = if rich { cat.rich_yield_mul } else { 1 };
    if let Some(c) = catch {
        add(c, mul);
    } else if let Some((d, lo, hi)) = def.r#yield {
        // Quality picks within the range; a great job can reach the top end.
        let span = u32::from(hi - lo);
        let base = u32::from(lo) + (span * q + rng.below(100)) / 100;
        let mut n = base.min(u32::from(hi)) as u16;
        if rng.chance(b.yield_pct.clamp(0, 100) as u32) {
            n += 1;
        }
        add(d, n * mul);
    }
    for (d, pm) in &def.extra {
        if rng.below(1000) < *pm {
            add(*d, 1);
        }
    }
    let mut rare = false;
    let rare_mul = 100 + b.rare_find_pct.clamp(0, 400) as u32 + q / 2 + outcome.perfects * 10;
    for (d, pm) in &def.rare {
        if rng.below(1000) < pm * rare_mul / 100 {
            add(*d, 1);
            rare = true;
        }
    }
    let lvl = level.max(1);
    let mut xp = crate::logic::skills::xp::scaled(skills, def.xp, lvl);
    let qmin = cat.quality_xp_min_pct as f32;
    xp *= (qmin + (100.0 - qmin) * q as f32 / 100.0) / 100.0;
    if rich {
        xp *= cat.rich_xp_pct as f32 / 100.0;
    }
    xp *= (100 + gather_xp_pct.clamp(0, 100)) as f32 / 100.0;
    Harvest {
        items,
        xp: xp.round().max(1.0) as u32,
        rich,
        rare,
    }
}

/// The best node a player of `level` can work in a skill (highest level ≤ `level`).
pub fn best_node<'a>(cat: &'a ProfCatalog, skill: &str, level: u16) -> Option<&'a NodeDef> {
    cat.nodes_of(skill)
        .into_iter()
        .filter(|n| n.level <= level)
        .max_by_key(|n| n.level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::prof::data::prof;
    use crate::logic::skills::skills;

    fn outcome(q: u32) -> Outcome {
        Outcome {
            quality: q,
            perfects: 0,
            misses: 0,
        }
    }

    #[test]
    fn respawn_and_gates() {
        let p = prof();
        let def = p.node("copper_vein").unwrap();
        let b = ProfBonus::default();
        let mut s = ProfSave::default();
        assert!(s.ready("hub/node0", def, 1000.0, &b));
        assert_eq!(gate(&s, "hub/node0", def, 1, 1000.0, &b), None);
        s.record("hub/node0", 1000.0, &[(955, 2)]);
        assert!(!s.ready("hub/node0", def, 1010.0, &b));
        assert!(matches!(
            gate(&s, "hub/node0", def, 1, 1010.0, &b),
            Some(Gate::Respawning(w)) if (w - (def.respawn - 10.0)).abs() < 0.01
        ));
        assert!(s.ready("hub/node0", def, 1000.0 + f64::from(def.respawn), &b));
        // Another node (another player's copy is a different save) is unaffected.
        assert!(s.ready("hub/node1", def, 1010.0, &b));
        // Trees make it come back sooner.
        let fast = ProfBonus {
            respawn_pct: 50,
            ..Default::default()
        };
        assert!(s.ready(
            "hub/node0",
            def,
            1000.0 + f64::from(def.respawn) * 0.5,
            &fast
        ));
        // Level gate.
        let iron = p.node("iron_lode").unwrap();
        assert_eq!(gate(&s, "x", iron, 9, 0.0, &b), Some(Gate::Level(10)));
        assert_eq!(s.gathered.get(&955), Some(&2));
        s.prune(1000.0 + 4000.0);
        assert!(s.harvested.is_empty());
    }

    #[test]
    fn rich_roll_is_deterministic_and_rare() {
        let p = prof();
        let b = ProfBonus::default();
        let who = player_seed("Ada");
        let mut rich = 0;
        for cycle in 0..2000 {
            let r = is_rich(p, "hub/node0", cycle, who, &b);
            assert_eq!(r, is_rich(p, "hub/node0", cycle, who, &b));
            rich += u32::from(r);
        }
        let pct = rich * 100 / 2000;
        assert!(pct.abs_diff(p.rich_pct) <= 3, "{pct}%");
        // Two players see different rich cycles (independent copies).
        let other = player_seed("Bo");
        assert!((0..200).any(|c| is_rich(p, "a", c, who, &b) != is_rich(p, "a", c, other, &b)));
    }

    #[test]
    fn harvest_quality_rich_and_xp() {
        let p = prof();
        let s = skills();
        let def = p.node("copper_vein").unwrap();
        let b = ProfBonus::default();
        let mut rng = Rng::new(5);
        let mut low = 0u32;
        let mut high = 0u32;
        for _ in 0..400 {
            let h = harvest(p, s, def, outcome(0), 1, false, None, &b, 0, &mut rng);
            low += h
                .items
                .iter()
                .filter(|i| i.0 == 955)
                .map(|i| u32::from(i.1))
                .sum::<u32>();
            let h = harvest(p, s, def, outcome(100), 1, false, None, &b, 0, &mut rng);
            high += h
                .items
                .iter()
                .filter(|i| i.0 == 955)
                .map(|i| u32::from(i.1))
                .sum::<u32>();
        }
        assert!(high > low, "quality raises the yield ({low} vs {high})");
        let plain = harvest(p, s, def, outcome(100), 1, false, None, &b, 0, &mut rng);
        let rich = harvest(p, s, def, outcome(100), 1, true, None, &b, 0, &mut rng);
        assert!(rich.xp > plain.xp && rich.rich);
        let ore = |h: &Harvest| h.items.iter().find(|i| i.0 == 955).map_or(0, |i| i.1);
        assert!(
            ore(&rich) >= 2 * def.r#yield.unwrap().1,
            "rich yield doubles"
        );
        // XP grows with level; bad quality gives less.
        let l1 = harvest(p, s, def, outcome(100), 1, false, None, &b, 0, &mut rng).xp;
        let l20 = harvest(p, s, def, outcome(100), 20, false, None, &b, 0, &mut rng).xp;
        let l1_bad = harvest(p, s, def, outcome(0), 1, false, None, &b, 0, &mut rng).xp;
        assert!(l20 > l1 && l1_bad < l1);
        // Meals add gathering XP.
        let fed = harvest(p, s, def, outcome(100), 1, false, None, &b, 20, &mut rng).xp;
        assert!(fed > l1);
    }

    #[test]
    fn catches_follow_level() {
        let p = prof();
        let pool = p.node("mud_pool").unwrap();
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let c = pick_catch(pool, 1, 0, &mut rng).unwrap();
            assert!(
                c == 1021 || c == 969,
                "level 1 only gets mudskips and junk: {c}"
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..400 {
            seen.insert(pick_catch(pool, 20, 0, &mut rng).unwrap());
        }
        assert!(seen.contains(&1022) && seen.contains(&1021));
        assert_eq!(
            best_node(p, "angling", 25).map(|n| n.id.as_str()),
            Some("glow_pool")
        );
    }
}
