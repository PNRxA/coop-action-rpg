//! The dev menu's Items tab.

use super::content;
use super::menu::{Row, View};
use super::menu_character::grouped;
use super::names::{Named, Names};
use super::registry::Domain;
use crate::logic::items::item_def;

pub fn rows(names: &Names, view: &View) -> Vec<Row> {
    let mut v = vec![
        Row::heading("Kits"),
        Row::action("Typical player of this zone", "kit").note("skills, gear, tonics"),
        Row::number(
            "Typical player of level",
            "kit {}",
            f32::from(view.combat_level.max(1)),
            (
                1.0,
                f32::from(crate::logic::skills::skills().max_level),
                1.0,
            ),
        ),
        Row::action("Empty the bag", "empty_bag"),
        Row::heading("Unlock"),
        Row::action("Everything", "unlock all"),
        Row::action("Cosmetics and dyes", "unlock cosmetics"),
        Row::action("Titles", "unlock titles"),
        Row::action("Recipes", "unlock recipes"),
        Row::action("Compendium", "unlock compendium"),
        Row::action("Map and waypoints", "unlock map"),
        Row::action("Abilities", "unlock abilities"),
    ];
    grouped(&mut v, names.list(Domain::Item, None), item);
    grouped(&mut v, names.list(Domain::Cosmetic, None), |c| {
        Row::action(&c.label, format!("unlock {}", c.id)).note("cosmetic")
    });
    v
}

/// Gear is put on (pick its rarity); things that stack come in amounts.
fn item(n: &Named) -> Row {
    let options = |l: &[&str]| -> Vec<(String, String)> {
        l.iter()
            .map(|o| ((*o).to_owned(), (*o).to_owned()))
            .collect()
    };
    if content::is_gear(&n.id) {
        return Row::choice(
            &n.label,
            format!("equip {} {{}}", n.id),
            options(content::RARITIES),
        )
        .note("wear");
    }
    let one = match content::thing(&n.id) {
        Some(content::Thing::Item(d)) => item_def(d).is_none_or(|d| !d.stackable()),
        _ => true,
    };
    if one {
        return Row::action(&n.label, format!("give {}", n.id)).note("give");
    }
    Row::choice(
        &n.label,
        format!("give {} {{}}", n.id),
        options(&["1", "5", "20", "99"]),
    )
    .note("give")
}
