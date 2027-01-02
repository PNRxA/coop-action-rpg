//! What lies where a chart leads, and where scraps come from (docs/CHARTS.md#rewards). Everybody rolls for
//! themselves: a share is a whole one, however many are there.

use super::{Chart, Grade, SCRAP};
use crate::logic::balance::balance;
use crate::logic::items::{DefId, Item};
use crate::logic::loot::{Drop, Rng};
use crate::logic::prof::data::prof;
use crate::logic::zone::{ObjKind, ZoneDef};

/// Coins in a cache, as a share (percent) of what a bounty pays at the level of the place. A bounty and a
/// chart take about the same time.
fn coins_pct(g: Grade) -> u32 {
    match g {
        Grade::Plain => 45,
        Grade::Faded => 60,
        Grade::Crooked => 75,
        Grade::Torn => 90,
        Grade::Riddled => 110,
    }
}

/// Of a place in the middle of a hunt, percent of a last one.
const ON_THE_WAY: u32 = 40;

/// Coins in one share of `c`, before chance has its say. `level`: of whoever takes it; a place too easy for
/// them pays by its own level, one too hard by theirs.
pub fn coins(c: &Chart, level: u16) -> u32 {
    let at = c
        .level()
        .min(level + 4)
        .clamp(1, crate::logic::stats::MAX_LEVEL);
    let whole = balance().bounty_reward(at).0 * coins_pct(c.grade) / 100;
    if c.last() {
        whole
    } else {
        whole * ON_THE_WAY / 100
    }
}

/// One share. `materials`: what foes and nodes of the region leave, to pick from.
pub fn share(c: &Chart, level: u16, materials: &[DefId], rng: &mut Rng) -> Vec<Drop> {
    let whole = coins(c, level);
    let pct = 85 + rng.below(31);
    let mut out = vec![Drop::Coins((whole * pct / 100).max(1))];
    let rolls = match (c.last(), c.grade) {
        (false, _) => 1,
        (true, Grade::Plain | Grade::Faded) => 2,
        (true, _) => 3,
    };
    for _ in 0..rolls {
        if !materials.is_empty() {
            let m = materials[rng.below(materials.len() as u32) as usize];
            out.push(Drop::Item(Item::new(m, 2 + rng.below(3) as u16)));
        }
    }
    // (Now and then a corner of another one: a hunt may lead on.)
    if c.last() && rng.chance(25) {
        out.push(Drop::Item(Item::new(SCRAP, 1)));
    }
    out
}

/// What is to be had in `z`: what its foes leave most often, and what its nodes give.
pub fn materials_of(z: &ZoneDef) -> Vec<DefId> {
    let mut out: Vec<DefId> = Vec::new();
    for o in &z.objects {
        let def = match &o.kind {
            ObjKind::Enemy(e) => balance()
                .loot
                .kinds
                .get(&e.kind)
                .and_then(|t| t.table.iter().max_by_key(|d| d.1))
                .map(|d| d.0),
            ObjKind::Node { kind, .. } => prof().node(kind).and_then(|n| n.r#yield).map(|y| y.0),
            _ => None,
        };
        if let Some(d) = def.filter(|d| !out.contains(d)) {
            out.push(d);
        }
    }
    out
}

/// Where a scrap may turn up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Kill,
    Elite,
    Boss,
    Chest,
    /// A harvest of the scrounging skill.
    Rubbish,
}

/// Chance of a scrap, per mille.
pub fn scrap_per_mille(s: Source) -> u32 {
    match s {
        Source::Kill => 12,
        Source::Elite => 60,
        Source::Boss => 150,
        Source::Chest => 300,
        Source::Rubbish => 50,
    }
}

pub fn finds_scrap(s: Source, rng: &mut Rng) -> bool {
    rng.below(1000) < scrap_per_mille(s)
}
