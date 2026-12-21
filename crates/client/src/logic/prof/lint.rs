//! Data lint (tests): every material has a source and a sink, every recipe is reachable (its
//! inputs can be obtained, its skill and discovery are possible), every profession item is
//! made somewhere, notes and note recipes pair up.

use std::collections::BTreeSet;

use super::data::{ConsumableKind, prof};
use crate::logic::balance::balance;
use crate::logic::crafting::{Discover, recipes};
use crate::logic::items::{DefId, ITEM_DB, ItemKind, item_def};

/// Everything that can be obtained without crafting: node outputs, enemy and biome loot,
/// gems, the merchant's staples, salvage, bounty rewards.
fn raw_sources() -> BTreeSet<DefId> {
    let b = balance();
    let mut s: BTreeSet<DefId> = BTreeSet::new();
    for n in &prof().nodes {
        s.extend(n.outputs());
    }
    for t in b.loot.kinds.values().chain(b.loot.biomes.values()) {
        s.extend(t.table.iter().map(|(d, _)| *d));
    }
    s.extend(b.loot.gems.iter().copied());
    s.extend(b.shop.staples.iter().copied());
    // Salvage gives scrap, tier ore and resonant embers.
    s.insert(crate::logic::items::SCRAP_BUNDLE);
    s.insert(crate::logic::items::RESONANT_EMBER);
    s.extend(b.upgrade.ore_tiers.iter().map(|(_, d)| *d));
    s
}

/// Everything that can be obtained at all (raw sources, then recipes whose inputs are
/// obtainable, to a fixed point).
fn obtainable() -> BTreeSet<DefId> {
    let mut have = raw_sources();
    loop {
        let before = have.len();
        for r in recipes() {
            if r.inputs.iter().all(|(d, _)| have.contains(d))
                && let Some(d) = r.out.item.or(r.out.gear)
            {
                have.insert(d);
            }
        }
        if have.len() == before {
            return have;
        }
    }
}

fn sinks() -> BTreeSet<DefId> {
    let b = balance();
    let mut s: BTreeSet<DefId> = BTreeSet::new();
    for r in recipes() {
        s.extend(r.inputs.iter().map(|(d, _)| *d));
    }
    s.extend(b.upgrade.ore_tiers.iter().map(|(_, d)| *d));
    s.insert(crate::logic::items::GLIMMER_DUST); // upgrades from +5
    s.insert(crate::logic::items::RESONANT_EMBER); // rerolls
    s.extend(b.bounties.collect.iter().copied());
    s
}

#[test]
fn every_material_has_a_source_and_a_sink() {
    let src = obtainable();
    let sink = sinks();
    let mats = ITEM_DB
        .iter()
        .chain(prof().defs())
        .filter(|d| d.kind == ItemKind::Material);
    for d in mats {
        assert!(src.contains(&d.id), "{} ({}) has no source", d.name, d.id);
        assert!(sink.contains(&d.id), "{} ({}) has no use", d.name, d.id);
    }
}

#[test]
fn every_recipe_is_reachable() {
    let have = obtainable();
    let sk = crate::logic::skills::skills();
    let notes: BTreeSet<&str> = prof()
        .consumables
        .iter()
        .filter(|c| c.kind == ConsumableKind::Note)
        .map(|c| c.recipe.as_str())
        .collect();
    let mut ids = BTreeSet::new();
    for r in recipes() {
        assert!(ids.insert(r.id.as_str()), "{} repeated", r.id);
        for (d, n) in &r.inputs {
            assert!(item_def(*d).is_some() && *n > 0, "{}: input {d}", r.id);
            assert!(have.contains(d), "{}: input {d} can't be obtained", r.id);
        }
        assert!(sk.skill(&r.skill).is_some(), "{}: skill {}", r.id, r.skill);
        assert!(r.level >= 1 && r.level <= sk.max_level, "{}: level", r.id);
        if let Some(l) = &r.legacy {
            assert!(sk.skill(l).is_some(), "{}: legacy skill", r.id);
        }
        for st in &r.stations {
            assert!(
                st == "forge" || prof().station(st).is_some(),
                "{}: unknown station {st}",
                r.id
            );
        }
        if r.discover == Discover::Note {
            assert!(
                notes.contains(r.id.as_str()),
                "{}: no recipe note teaches it",
                r.id
            );
        }
        if let Some(f) = r.out.feast {
            let c = prof().consumable(f).expect("feast consumable");
            assert_eq!(c.kind, ConsumableKind::Feast, "{}", r.id);
            assert!(
                r.stations.iter().all(|s| s == "campfire"),
                "{}: feasts only at camp-fires",
                r.id
            );
        }
    }
    for n in notes {
        let r = recipes().iter().find(|r| r.id == n);
        assert!(
            r.is_some_and(|r| r.discover == Discover::Note),
            "note for {n}"
        );
    }
}

#[test]
fn every_profession_item_is_made_or_found() {
    let have = obtainable();
    let feasts: BTreeSet<DefId> = recipes().iter().filter_map(|r| r.out.feast).collect();
    for c in &prof().consumables {
        match c.kind {
            ConsumableKind::Feast => assert!(feasts.contains(&c.id), "{}: no feast recipe", c.name),
            ConsumableKind::Note => {}
            _ => assert!(have.contains(&c.id), "{}: no recipe", c.name),
        }
    }
    for g in &prof().gear {
        assert!(have.contains(&g.id), "{}: no recipe", g.name);
    }
}

#[test]
fn every_production_skill_spans_its_levels() {
    for skill in ["hearthcraft", "stillwork", "anvilwork"] {
        let levels: Vec<u16> = recipes()
            .iter()
            .filter(|r| r.skill == skill)
            .map(|r| r.level)
            .collect();
        assert!(levels.contains(&1), "{skill}: a level-1 recipe");
        assert!(levels.iter().any(|l| *l >= 35), "{skill}: late recipes");
        assert!(levels.len() >= 8, "{skill}: {} recipes", levels.len());
    }
}

/// The zone files place known nodes and stations, every gathering skill has nodes in every
/// biome, the node tiers follow the world (low tiers near the hub), camp-fires sit at rest
/// waypoints, and no node is so close to another interactable object that Up would do both.
#[test]
fn zones_place_nodes_well() {
    use crate::logic::world::WorldDef;
    use crate::logic::zone::ObjKind;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let w = WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")));
    let p = prof();
    let mut by_biome: std::collections::BTreeMap<(String, String), u32> = Default::default();
    let mut fires = 0;
    for z in w.zones.values() {
        let interactive: Vec<(i32, i32)> = z
            .objects
            .iter()
            .filter(|o| {
                matches!(
                    o.kind,
                    ObjKind::Shrine
                        | ObjKind::Chest { .. }
                        | ObjKind::Lever
                        | ObjKind::Sign(_)
                        | ObjKind::Merchant
                        | ObjKind::Station(_)
                        | ObjKind::Waypoint
                        | ObjKind::Node { .. }
                        | ObjKind::Craft(_)
                )
            })
            .map(|o| o.cell)
            .collect();
        for o in &z.objects {
            let (near, min) = match &o.kind {
                ObjKind::Node { kind, .. } => {
                    let def = p
                        .node(kind)
                        .unwrap_or_else(|| panic!("{}: unknown node {kind}", o.id));
                    *by_biome
                        .entry((z.biome.id().to_owned(), def.skill.clone()))
                        .or_default() += 1;
                    (true, 3)
                }
                ObjKind::Craft(id) => {
                    assert!(p.station(id).is_some(), "{}: unknown station {id}", o.id);
                    if id == "campfire" {
                        fires += 1;
                        assert!(
                            z.waypoint().is_some() || z.start,
                            "{}: camp-fires belong at rest waypoints",
                            o.id
                        );
                    }
                    (true, 4)
                }
                _ => (false, 0),
            };
            if !near {
                continue;
            }
            for c in &interactive {
                if *c == o.cell {
                    continue;
                }
                let (dx, dy) = ((c.0 - o.cell.0).abs(), (c.1 - o.cell.1).abs());
                assert!(
                    dx >= min || dy >= 2,
                    "{}: too close to another interactable at {c:?}",
                    o.id
                );
            }
        }
    }
    for biome in ["ruins", "crystal", "foundry"] {
        for skill in super::data::ids::GATHERING {
            assert!(
                by_biome
                    .get(&(biome.to_owned(), skill.to_owned()))
                    .copied()
                    .unwrap_or(0)
                    >= 2,
                "{biome}: no {skill} nodes"
            );
        }
    }
    assert!(fires >= 5, "camp-fires at the rest waypoints ({fires})");
}
