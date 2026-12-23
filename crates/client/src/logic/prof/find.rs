//! "Where to find" hints for item tooltips (shown once the item is in the compendium): the nodes
//! that yield it, the enemies that drop it, the stations that make it, the merchant.

use super::data::prof;
use crate::logic::balance::balance;
use crate::logic::crafting::recipes;
use crate::logic::items::DefId;

fn enemy_name(kind: &str) -> String {
    crate::logic::compendium::ENEMY_KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or_else(|| kind.replace('_', " "), |(_, n)| (*n).to_owned())
}

fn station_name(id: &str) -> String {
    match id {
        "forge" => "the forge".to_owned(),
        other => prof().station(other).map_or_else(
            || other.to_owned(),
            |s| format!("the {}", s.name.to_lowercase()),
        ),
    }
}

/// Short sources of `def`, most useful first (at most a few of each kind).
pub fn sources(def: DefId) -> Vec<String> {
    let p = prof();
    let sk = crate::logic::skills::skills();
    let mut out = Vec::new();
    let skill_name = |id: &str| sk.skill(id).map_or(id.to_owned(), |s| s.name.clone());
    let mut nodes: Vec<String> = p
        .nodes
        .iter()
        .filter(|n| n.outputs().contains(&def))
        .map(|n| format!("{} ({} {})", n.name, skill_name(&n.skill), n.level))
        .collect();
    nodes.truncate(3);
    out.extend(nodes);
    let b = balance();
    let mut foes: Vec<String> = b
        .loot
        .kinds
        .iter()
        .filter(|(_, t)| t.table.iter().any(|(d, _)| *d == def))
        // (Nobody goes looking for iron at a mini-boss.)
        .filter(|(k, _)| {
            let d = crate::logic::enemy_ai::catalog().by_name(k);
            d.is_none_or(|d| !d.is_mini() && !d.is_rare())
        })
        .map(|(k, _)| enemy_name(k))
        .collect();
    foes.truncate(3);
    if !foes.is_empty() {
        out.push(format!("Dropped by {}", foes.join(", ")));
    }
    let mut made: Vec<String> = Vec::new();
    for r in recipes() {
        let makes = r.out.item == Some(def) || r.out.gear == Some(def);
        if makes {
            for s in &r.stations {
                let n = station_name(s);
                if !made.contains(&n) {
                    made.push(n);
                }
            }
        }
    }
    if !made.is_empty() {
        out.push(format!("Made at {}", made.join(" or ")));
    }
    if b.shop.staples.contains(&def) {
        out.push("Sold by Pell".to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ore_and_meals_have_sources() {
        let ore = sources(955);
        assert!(ore.iter().any(|s| s.contains("Copper Vein")), "{ore:?}");
        assert!(ore.iter().any(|s| s.starts_with("Dropped by")), "{ore:?}");
        let meal = sources(1201);
        assert!(meal.iter().any(|s| s.contains("kitchen")), "{meal:?}");
    }
}
