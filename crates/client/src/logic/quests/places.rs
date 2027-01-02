//! Where a quest sends the player: whom it names stands in some zone, as this character's story has
//! it, and the foes it asks for live somewhere.

use std::collections::BTreeSet;

use super::data::{DiscoverWhat, NpcDef, ObjKind, Objective, QuestCatalog};
use super::state::{QuestSave, QuestWorld};
use crate::logic::world::WorldDef;

/// Zones where `npc` stands for this character now.
pub fn npc_homes(
    cat: &QuestCatalog,
    q: &QuestSave,
    w: &dyn QuestWorld,
    world: &WorldDef,
    npc: &str,
) -> Vec<String> {
    let def: Option<&NpcDef> = cat.npc(npc);
    if def.is_some_and(|d| d.station.is_some()) {
        return vec![world.start.clone()];
    }
    world
        .zones
        .values()
        .filter(|z| {
            z.objects
                .iter()
                .any(|o| matches!(&o.kind, crate::logic::zone::ObjKind::Npc(id) if id == npc))
                && def
                    .and_then(|d| d.appear.get(&z.id))
                    .is_none_or(|c| q.check(cat, c, w))
        })
        .map(|z| z.id.clone())
        .collect()
}

/// Zones with something that gives `item` (mined, picked, pried or landed), the lowest first.
fn grounds(world: &WorldDef, item: u16) -> Vec<String> {
    let prof = crate::logic::prof::data::prof();
    let gives = |id: &str| {
        prof.nodes.iter().any(|n| {
            n.id == id
                && (n.r#yield.is_some_and(|(i, ..)| i == item)
                    || n.catches.iter().any(|c| c.0 == item))
        })
    };
    let mut out: Vec<(u16, String)> = world
        .zones
        .values()
        .filter(|z| {
            z.objects.iter().any(|o| {
                matches!(&o.kind, crate::logic::zone::ObjKind::Node { kind, .. } if gives(kind))
            })
        })
        .map(|z| {
            (
                crate::logic::balance::balance().zone_level(&z.id),
                z.id.clone(),
            )
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, id)| id).collect()
}

/// Zones a player who wants to do `o` can go to. Ordinary foes live in many, and a plant grows in
/// many: those the character has been to, or the first of them for somebody who has seen none.
fn homes(
    cat: &QuestCatalog,
    q: &QuestSave,
    w: &dyn QuestWorld,
    world: &WorldDef,
    been: &dyn Fn(&str) -> bool,
    o: &Objective,
) -> Vec<String> {
    if let Some(z) = o.zone() {
        return vec![z.to_owned()];
    }
    if let Some(npc) = o.npc() {
        return npc_homes(cat, q, w, world, npc);
    }
    let all = match &o.kind {
        ObjKind::Kill { kind: Some(k), .. } => crate::logic::bestiary::homes(world, k),
        ObjKind::Gather { item: Some(i), .. } | ObjKind::Catch { item: Some(i) } => {
            grounds(world, *i)
        }
        _ => return Vec::new(),
    };
    let known: Vec<String> = all.iter().filter(|z| been(z)).cloned().collect();
    if known.is_empty() {
        all.into_iter().take(1).collect()
    } else {
        known
    }
}

/// Zones quest `id` leads to now (one not begun: with its first step), what it asks for by the way left out
/// while there is something to do, like the talk that ends the step. `been`: the zones one has been to.
pub fn leads_to(
    cat: &QuestCatalog,
    q: &QuestSave,
    w: &dyn QuestWorld,
    world: &WorldDef,
    been: &BTreeSet<String>,
    id: &str,
) -> Vec<String> {
    let p = q.active.get(id);
    let step = (cat.quest(id)).and_then(|d| d.steps.get(p.map_or(0, |p| p.step)));
    let Some(step) = step else { return Vec::new() };
    let done = |i: usize| p.and_then(|p| p.counts.get(i).copied()).unwrap_or(0);
    let open = (step.objectives.iter().enumerate())
        .filter(|(i, o)| !o.optional && done(*i) < o.count)
        .map(|(_, o)| o);
    let busy = open.clone().any(|o| o.npc().is_none());
    let mut out: Vec<String> = Vec::new();
    for o in open.filter(|o| !(busy && o.npc().is_some())) {
        for z in homes(cat, q, w, world, &|z| been.contains(z), o) {
            if !out.contains(&z) {
                out.push(z);
            }
        }
    }
    out
}

/// Zones the active quests point at (world map markers) with the names of the quests, those of the
/// followed quest first. What is marked is what can be done now: not the talk that ends a step while
/// something else of it is open. Haunts of ordinary foes, and where a thing grows, only show for the
/// followed quest, or a few side quests would cover the map.
pub fn zone_marks(
    cat: &QuestCatalog,
    q: &QuestSave,
    w: &dyn QuestWorld,
    world: &WorldDef,
) -> Vec<(String, Vec<String>)> {
    let followed = q.followed(cat);
    let been = |z: &str| w.discovered(DiscoverWhat::Zone, Some(z)) > 0;
    let mut ids: Vec<&String> = q.active.keys().collect();
    ids.sort_by_key(|id| followed.as_ref() != Some(id));
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for id in ids {
        let Some(def) = cat.quest(id) else { continue };
        let Some((step, p)) = q
            .active
            .get(id)
            .and_then(|p| Some((def.steps.get(p.step)?, p)))
        else {
            continue;
        };
        let open: Vec<&Objective> = step
            .objectives
            .iter()
            .zip(&p.counts)
            .filter(|(o, c)| **c < o.count)
            .map(|(o, _)| o)
            .collect();
        let busy = open.iter().any(|o| o.npc().is_none() && !o.optional);
        for o in open {
            let many = matches!(
                &o.kind,
                ObjKind::Kill {
                    zone: None,
                    boss: false,
                    ..
                } | ObjKind::Gather { .. }
                    | ObjKind::Catch { .. }
            );
            if (busy && o.npc().is_some())
                || (many && (o.optional || followed.as_ref() != Some(id)))
            {
                continue;
            }
            for z in homes(cat, q, w, world, &been, o) {
                let at = out.iter().position(|(have, _)| *have == z);
                let at = at.unwrap_or_else(|| {
                    out.push((z, Vec::new()));
                    out.len() - 1
                });
                if !out[at].1.contains(&def.name) {
                    out[at].1.push(def.name.clone());
                }
            }
        }
    }
    out
}

/// The first light that Marl rowed over hangs at Lanternrest's shrine for whoever is to wave at it, and
/// until Wick has written it in. (Afterwards it is Farthing, and somewhere else.)
pub fn first_light_over(q: &QuestSave) -> bool {
    q.active
        .get("the_last_crossing")
        .is_some_and(|p| p.step >= 1)
}
