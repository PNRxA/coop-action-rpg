//! Production on top of `crafting.rs`: batch crafting at a station, the optional focus hit for
//! a fine batch, the maker's tree (extra outputs, saved ingredients, fine chance), recipe
//! discovery by notes and experiments.

use super::bonus::ProfBonus;
use super::minigame::Hit;
use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::crafting::{
    self, CraftOpts, Crafted, Discover, ForgeError, Recipe, can_craft, craft_ex, recipes_at,
};
use crate::logic::items::Item;
use crate::logic::loot::Rng;

/// What a batch made.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Batch {
    pub made: Vec<Crafted>,
    /// Crafts that came out fine.
    pub fine: u32,
    /// Ingredients the tree saved.
    pub saved: u32,
    /// Extra outputs from the tree.
    pub extra: u32,
}

impl Batch {
    /// Total units of item outputs.
    pub fn units(&self) -> u32 {
        self.made
            .iter()
            .map(|c| match c {
                Crafted::Item(it) => u32::from(it.count),
                _ => 1,
            })
            .sum()
    }
}

/// The maker's tree bonus for a recipe.
pub fn bonus_for(c: &Character, r: &Recipe) -> ProfBonus {
    c.bonuses().prof_of(&r.skill)
}

/// Crafts `r` up to `n` times (stops early when something runs out; fails only if the first
/// can't be made). `focus`: the focus hit for the batch (`Perfect` = every craft fine).
pub fn craft_batch(
    c: &mut Character,
    acct: &mut Account,
    r: &Recipe,
    n: u32,
    focus: Option<Hit>,
    rng: &mut Rng,
) -> Result<Batch, ForgeError> {
    let b = bonus_for(c, r);
    let mut out = Batch::default();
    for i in 0..n.max(1) {
        if let Err(e) = can_craft(c, acct, r) {
            if i == 0 {
                return Err(e);
            }
            break;
        }
        let fine = focus == Some(Hit::Perfect) || rng.chance(b.quality_pct.clamp(0, 90) as u32);
        let extra = u16::from(r.out.item.is_some() && rng.chance(b.yield_pct.clamp(0, 100) as u32));
        // Saved ingredient: one unit of one input comes back.
        let save = (!r.inputs.is_empty() && rng.chance(b.input_save_pct.clamp(0, 50) as u32))
            .then(|| r.inputs[rng.below(r.inputs.len() as u32) as usize].0);
        let made = craft_ex(c, acct, r, rng, CraftOpts { fine, extra })?;
        if let Some(d) = save
            && c.add_item(Item::new(d, 1)).is_ok()
        {
            out.saved += 1;
        }
        out.fine += u32::from(fine);
        out.extra += u32::from(extra);
        out.made.push(made);
    }
    *c.prof.crafted.entry(r.skill.clone()).or_default() += out.made.len() as u32;
    Ok(out)
}

/// How many times `r` could be made from what the character carries now.
pub fn max_batch(c: &Character, acct: &Account, r: &Recipe) -> u32 {
    if can_craft(c, acct, r).is_err() {
        return 0;
    }
    let cost = crafting::craft_cost(c, r);
    let mut n = c.coins.checked_div(cost.coins).unwrap_or(99);
    for (d, k) in &cost.items {
        n = n.min(c.bag.count_of(*d) / u32::from((*k).max(1)));
    }
    // (A dye, a look or a companion is made once.)
    if r.out.dye.is_some() || r.out.cosmetic.is_some() {
        n = n.min(1);
    }
    n.min(99)
}

/// Learns a recipe (notes, experiments, tests). Returns true if it was new.
pub fn learn(acct: &mut Account, recipe: &str) -> bool {
    acct.compendium.recipes.insert(recipe.to_owned())
}

/// Experimenting at `station`: the first undiscovered experiment recipe there that the
/// character has the skill for and at least one of each ingredient: one of each is used up and
/// the recipe is learned.
pub fn experiment(
    c: &mut Character,
    acct: &mut Account,
    station: &str,
) -> Result<&'static Recipe, ForgeError> {
    let found = recipes_at(station).map(|(_, r)| r).find(|r| {
        r.discover == Discover::Experiment
            && !acct.compendium.recipes.contains(&r.id)
            && crafting::skill_ok(c, r)
            && r.inputs.iter().all(|(d, _)| c.bag.count_of(*d) >= 1)
    });
    let r = found.ok_or(ForgeError::NoExperiment)?;
    for (d, _) in &r.inputs {
        c.remove_items(*d, 1);
    }
    learn(acct, &r.id);
    Ok(r)
}

/// A hint for an experiment recipe nobody has found: the skill level and one ingredient.
pub fn experiment_hint(c: &Character, acct: &Account, station: &str) -> Option<String> {
    recipes_at(station)
        .map(|(_, r)| r)
        .find(|r| {
            r.discover == Discover::Experiment
                && !acct.compendium.recipes.contains(&r.id)
                && crafting::skill_ok(c, r)
        })
        .and_then(|r| r.inputs.first())
        .and_then(|(d, _)| crate::logic::items::item_def(*d))
        .map(|d| format!("Something new might come of {}...", d.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::crafting::recipe;
    use crate::logic::skills::skills;

    fn cook() -> Character {
        let mut c = Character::new("Cook");
        c.coins = 10_000;
        c
    }

    #[test]
    fn batch_crafts_until_something_runs_out() {
        let mut c = cook();
        let mut acct = Account::default();
        let mut rng = Rng::new(4);
        let r = recipe("cook_grilled_mudskip").unwrap();
        assert!(craft_batch(&mut c, &mut acct, r, 5, None, &mut rng).is_err());
        c.add_item(Item::new(1021, 3)).unwrap();
        c.add_item(Item::new(1031, 3)).unwrap();
        assert_eq!(max_batch(&c, &acct, r), 3);
        let b = craft_batch(&mut c, &mut acct, r, 5, None, &mut rng).unwrap();
        assert_eq!(b.made.len(), 3, "stops when the fish runs out");
        assert_eq!(c.bag.count_of(1021), 0);
        assert!(c.bag.count_of(1201) >= 3);
        assert_eq!(c.prof.crafted.get("hearthcraft"), Some(&3));
    }

    #[test]
    fn a_perfect_focus_makes_a_fine_batch() {
        let mut c = cook();
        let mut acct = Account::default();
        let mut rng = Rng::new(4);
        let r = recipe("cook_grilled_mudskip").unwrap();
        c.add_item(Item::new(1021, 2)).unwrap();
        c.add_item(Item::new(1031, 2)).unwrap();
        let b = craft_batch(&mut c, &mut acct, r, 2, Some(Hit::Perfect), &mut rng).unwrap();
        assert_eq!(b.fine, 2);
        let (_, fine) = c.bag.iter().find(|(_, it)| it.def == 1201).expect("made");
        assert!(fine.rarity > coop_protocol::Rarity::Common);
        assert!(fine.display_name().starts_with("Fine "));
    }

    #[test]
    fn notes_and_experiments_discover_recipes() {
        let mut c = cook();
        let mut acct = Account::default();
        let r = recipe("cook_bellcap_pie").unwrap();
        assert_eq!(r.discover, Discover::Note);
        c.skills
            .xp
            .insert(r.skill.clone(), skills().xp_for_level(r.level));
        assert_eq!(can_craft(&c, &acct, r), Err(ForgeError::Unknown));
        assert!(learn(&mut acct, &r.id));
        assert!(!matches!(can_craft(&c, &acct, r), Err(ForgeError::Unknown)));

        // An experiment recipe: carry one of each ingredient and try.
        let x = crate::logic::crafting::recipes()
            .iter()
            .find(|r| {
                r.discover == Discover::Experiment && r.stations.iter().any(|s| s == "kitchen")
            })
            .expect("a kitchen experiment");
        c.skills
            .xp
            .insert(x.skill.clone(), skills().xp_for_level(x.level));
        assert_eq!(
            experiment(&mut c, &mut acct, "kitchen").err(),
            Some(ForgeError::NoExperiment)
        );
        assert!(experiment_hint(&c, &acct, "kitchen").is_some());
        for (d, _) in &x.inputs {
            c.add_item(Item::new(*d, 2)).unwrap();
        }
        let got = experiment(&mut c, &mut acct, "kitchen").unwrap();
        assert_eq!(got.id, x.id);
        assert!(acct.compendium.recipes.contains(&x.id));
        for (d, _) in &x.inputs {
            assert_eq!(c.bag.count_of(*d), 1, "one of each used up");
        }
    }

    #[test]
    fn moved_brews_stay_open_to_old_smiths() {
        // Tonics moved from the forge to the still: Anvilwork at the old level still qualifies.
        let r = recipe("wrath_tincture").unwrap();
        assert_eq!(r.skill, "stillwork");
        let mut c = cook();
        let acct = Account::default();
        assert!(matches!(
            can_craft(&c, &acct, r),
            Err(ForgeError::NeedsSkill(_, _))
        ));
        c.skills
            .xp
            .insert("anvilwork".into(), skills().xp_for_level(r.level));
        assert!(!matches!(
            can_craft(&c, &acct, r),
            Err(ForgeError::NeedsSkill(_, _) | ForgeError::LevelTooLow(_))
        ));
    }
}
