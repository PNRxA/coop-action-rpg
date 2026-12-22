//! A character's skills (saved with the character, save v5): XP per skill, bought tree ranks,
//! and the derived numbers (level per skill, points, Total and Combat level).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::data::{NodeDef, SkillCatalog, SkillDef, skills};

/// One skill gaining levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelUp {
    pub skill: String,
    pub from: u16,
    pub to: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuyError {
    Unknown,
    MaxRank,
    /// Needs this skill level.
    LevelTooLow(u16),
    /// Needs a rank in one of the parents (names).
    NeedsParent(String),
    /// Another node of the exclusive group is bought (its name).
    Excluded(String),
    /// Not enough unspent points (cost).
    NoPoints(u8),
}

impl std::fmt::Display for BuyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuyError::Unknown => write!(f, "unknown node"),
            BuyError::MaxRank => write!(f, "already at max rank"),
            BuyError::LevelTooLow(l) => write!(f, "needs skill level {l}"),
            BuyError::NeedsParent(p) => write!(f, "learn {p} first"),
            BuyError::Excluded(o) => write!(f, "you chose {o} instead (respec to switch)"),
            BuyError::NoPoints(c) => write!(f, "needs {c} point(s) of this skill"),
        }
    }
}

impl BuyError {
    /// Why not, in the tree of the skill called `skill` (every skill has points of its own).
    pub fn in_tree(&self, skill: &str) -> String {
        match self {
            BuyError::NoPoints(1) => {
                let an = skill.starts_with(['A', 'E', 'I', 'O', 'U']);
                format!("needs {} {skill} point", if an { "an" } else { "a" })
            }
            BuyError::NoPoints(c) => format!("needs {c} {skill} points"),
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SkillSave {
    /// Total XP per skill id (`skills.json`). Missing = 0 (level 1).
    pub xp: BTreeMap<String, u32>,
    /// Bought ranks per skill id, per node id.
    pub trees: BTreeMap<String, BTreeMap<String, u8>>,
    /// Most recently trained skill (the HUD's progress bar).
    pub last: Option<String>,
}

impl SkillSave {
    pub fn xp(&self, id: &str) -> u32 {
        self.xp.get(id).copied().unwrap_or(0)
    }

    pub fn level(&self, id: &str) -> u16 {
        skills().level_for_xp(self.xp(id))
    }

    /// XP into the current level and XP the level needs (`(0, 0)` at max level).
    pub fn progress(&self, id: &str) -> (u32, u32) {
        let c = skills();
        let l = self.level(id);
        if l >= c.max_level {
            return (0, 0);
        }
        (
            self.xp(id) - c.xp_for_level(l),
            c.xp_for_level(l + 1) - c.xp_for_level(l),
        )
    }

    /// Adds XP to a skill; returns the level-up, if any. Unknown skills are ignored.
    pub fn add_xp(&mut self, id: &str, amount: u32) -> Option<LevelUp> {
        let c = skills();
        c.skill(id)?;
        if amount == 0 {
            return None;
        }
        let from = self.level(id);
        let cap = c.xp_for_level(c.max_level);
        let e = self.xp.entry(id.to_owned()).or_default();
        *e = e.saturating_add(amount).min(cap);
        self.last = Some(id.to_owned());
        let to = self.level(id);
        (to > from).then(|| LevelUp {
            skill: id.to_owned(),
            from,
            to,
        })
    }

    pub fn rank(&self, skill: &str, node: &str) -> u8 {
        self.trees
            .get(skill)
            .and_then(|t| t.get(node))
            .copied()
            .unwrap_or(0)
    }

    /// Points a skill's level has earned (one per level above 1).
    pub fn points_earned(&self, skill: &str) -> u32 {
        u32::from(self.level(skill)) - 1
    }

    pub fn points_spent(&self, skill: &str) -> u32 {
        let Some(def) = skills().skill(skill) else {
            return 0;
        };
        def.tree
            .iter()
            .map(|n| u32::from(self.rank(skill, &n.id)) * u32::from(n.cost))
            .sum()
    }

    pub fn unspent(&self, skill: &str) -> u32 {
        self.points_earned(skill)
            .saturating_sub(self.points_spent(skill))
    }

    /// Unspent points over every tree (the HUD hint).
    pub fn unspent_total(&self) -> u32 {
        skills().skills.iter().map(|s| self.unspent(&s.id)).sum()
    }

    /// The first skill (index in the catalog) whose tree has something to buy now.
    pub fn first_to_spend(&self) -> Option<usize> {
        let buys =
            |s: &super::data::SkillDef| s.tree.iter().any(|n| self.can_buy(&s.id, &n.id).is_ok());
        skills().skills.iter().position(buys)
    }

    /// Whose points wait: `Point to spend: Stride`, `Points to spend in 3 skills` (a point
    /// only buys in its own skill's tree).
    pub fn to_spend_line(&self) -> String {
        let with: Vec<_> = (skills().skills.iter())
            .map(|s| (s, self.unspent(&s.id)))
            .filter(|(_, n)| *n > 0)
            .collect();
        match with.as_slice() {
            [] => "No points to spend".to_owned(),
            [(s, 1)] => format!("Point to spend: {}", s.name),
            [(s, n)] => format!("Points to spend: {} {n}", s.name),
            many => format!("Points to spend in {} skills", many.len()),
        }
    }

    /// Sum of every skill's level.
    pub fn total_level(&self) -> u32 {
        skills()
            .skills
            .iter()
            .map(|s| u32::from(self.level(&s.id)))
            .sum()
    }

    /// The `n` highest skills above level 1 as (wire `num`, level), best first (ties: data
    /// order).
    pub fn top(&self, n: usize) -> Vec<(u8, u16)> {
        let mut v: Vec<(u8, u16)> = skills()
            .skills
            .iter()
            .map(|s| (s.num, self.level(&s.id)))
            .filter(|(_, l)| *l > 1)
            .collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        v.truncate(n);
        v
    }

    /// Highest weapon skill level.
    pub fn best_weapon_level(&self) -> u16 {
        skills()
            .skills
            .iter()
            .filter(|s| s.class.is_some())
            .map(|s| self.level(&s.id))
            .max()
            .unwrap_or(1)
    }

    /// Combat level (`skills.json` `combat_level`): the one number enemy/loot scaling, the shop
    /// and other players see.
    pub fn combat_level(&self) -> u16 {
        combat_level_with(skills(), |id| self.level(id), self.best_weapon_level())
    }

    /// Why a rank of `node` can't be bought now (`Ok` if it can).
    pub fn can_buy(&self, skill: &str, node: &str) -> Result<(), BuyError> {
        let def = skills().skill(skill).ok_or(BuyError::Unknown)?;
        let n = def.node(node).ok_or(BuyError::Unknown)?;
        let r = self.rank(skill, node);
        if r >= n.ranks {
            return Err(BuyError::MaxRank);
        }
        if self.level(skill) < n.req {
            return Err(BuyError::LevelTooLow(n.req));
        }
        if r == 0 {
            if !n.parents.is_empty() && !n.parents.iter().any(|p| self.rank(skill, p) > 0) {
                let names: Vec<&str> = n
                    .parents
                    .iter()
                    .filter_map(|p| def.node(p))
                    .map(|p| p.name.as_str())
                    .collect();
                return Err(BuyError::NeedsParent(names.join(" or ")));
            }
            if let Some(g) = &n.group
                && let Some(o) = def.tree.iter().find(|o| {
                    o.id != n.id && o.group.as_ref() == Some(g) && self.rank(skill, &o.id) > 0
                })
            {
                return Err(BuyError::Excluded(o.name.clone()));
            }
        }
        if self.unspent(skill) < u32::from(n.cost) {
            return Err(BuyError::NoPoints(n.cost));
        }
        Ok(())
    }

    /// A point was spent in any tree.
    pub fn spent_any(&self) -> bool {
        self.trees.values().any(|t| t.values().any(|r| *r > 0))
    }

    /// Buys one rank of `node`; returns the new rank.
    pub fn buy(&mut self, skill: &str, node: &str) -> Result<u8, BuyError> {
        self.can_buy(skill, node)?;
        let r = self
            .trees
            .entry(skill.to_owned())
            .or_default()
            .entry(node.to_owned())
            .or_default();
        *r += 1;
        Ok(*r)
    }

    /// Refunds every point of a tree; returns how many came back.
    pub fn respec(&mut self, skill: &str) -> u32 {
        let spent = self.points_spent(skill);
        self.trees.remove(skill);
        spent
    }

    /// Spends a tree's points in its `auto` order (each node to max rank, skipping what it
    /// can't take yet). Returns ranks bought.
    pub fn auto_spend(&mut self, skill: &str) -> u32 {
        let Some(def) = skills().skill(skill) else {
            return 0;
        };
        let order: Vec<String> = def.auto_order().iter().map(|n| n.id.clone()).collect();
        let mut bought = 0;
        // Repeat: a later node can open an earlier one's group choice / parents.
        loop {
            let before = bought;
            for id in &order {
                while self.buy(skill, id).is_ok() {
                    bought += 1;
                }
            }
            if bought == before {
                return bought;
            }
        }
    }

    /// After loading: unknown skills/nodes dropped, XP capped, and a tree that breaks the rules
    /// (data changed under it: too many points, broken parents/exclusives) is refunded.
    pub fn sanitize(&mut self) {
        let c = skills();
        self.xp.retain(|k, _| c.skill(k).is_some());
        let cap = c.xp_for_level(c.max_level);
        for v in self.xp.values_mut() {
            *v = (*v).min(cap);
        }
        if self.last.as_deref().is_some_and(|l| c.skill(l).is_none()) {
            self.last = None;
        }
        self.trees.retain(|k, _| c.skill(k).is_some());
        let ids: Vec<String> = self.trees.keys().cloned().collect();
        for id in ids {
            let def = c.skill(&id).expect("retained");
            if let Some(t) = self.trees.get_mut(&id) {
                t.retain(|n, r| *r > 0 && def.node(n).is_some());
            }
            if !self.tree_valid(def) {
                self.respec(&id);
            }
        }
        self.trees.retain(|_, t| !t.is_empty());
    }

    fn tree_valid(&self, def: &SkillDef) -> bool {
        let id = def.id.as_str();
        if self.points_spent(id) > self.points_earned(id) {
            return false;
        }
        def.tree.iter().all(|n| {
            let r = self.rank(id, &n.id);
            r == 0
                || (r <= n.ranks
                    && self.level(id) >= n.req
                    && (n.parents.is_empty() || n.parents.iter().any(|p| self.rank(id, p) > 0))
                    && n.group.as_ref().is_none_or(|g| {
                        !def.tree.iter().any(|o| {
                            o.id != n.id && o.group.as_ref() == Some(g) && self.rank(id, &o.id) > 0
                        })
                    }))
        })
    }

    /// Bought nodes of a skill with their ranks.
    pub fn bought<'a>(&'a self, def: &'a SkillDef) -> impl Iterator<Item = (&'a NodeDef, u8)> + 'a {
        def.tree.iter().filter_map(move |n| {
            let r = self.rank(&def.id, &n.id);
            (r > 0).then_some((n, r))
        })
    }
}

/// Combat level from skill levels (`level_of`) and the best weapon level.
pub fn combat_level_with(c: &SkillCatalog, level_of: impl Fn(&str) -> u16, best: u16) -> u16 {
    let f = &c.combat;
    let sum: u32 = f.best_weapon * u32::from(best)
        + f.terms
            .iter()
            .map(|(k, w)| w * u32::from(level_of(k)))
            .sum::<u32>();
    ((sum / f.divisor) as u16).clamp(1, c.max_level)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(level: u16) -> u32 {
        skills().xp_for_level(level)
    }

    #[test]
    fn a_point_is_named_by_its_skill() {
        let mut s = SkillSave::default();
        assert_eq!(s.first_to_spend(), None);
        assert_eq!(s.to_spend_line(), "No points to spend");
        let cat = skills();
        let xp = cat.xp_for_level(2);
        s.xp.insert("stride".into(), xp);
        assert_eq!(s.unspent("stride"), 1);
        assert_eq!(cat.skills[s.first_to_spend().unwrap()].id, "stride");
        assert_eq!(s.to_spend_line(), "Point to spend: Stride");
        s.xp.insert("stonebreak".into(), xp);
        assert_eq!(s.to_spend_line(), "Points to spend in 2 skills");
        let no = BuyError::NoPoints(1);
        assert_eq!(no.in_tree("Stonebreak"), "needs a Stonebreak point");
        assert_eq!(no.in_tree("Emberlore"), "needs an Emberlore point");
        let two = BuyError::NoPoints(2).in_tree("Stride");
        assert_eq!(two, "needs 2 Stride points");
        assert_eq!(BuyError::MaxRank.in_tree("Stride"), "already at max rank");
    }

    #[test]
    fn levels_come_from_xp() {
        let mut s = SkillSave::default();
        assert_eq!(s.level("stride"), 1);
        assert_eq!(s.total_level(), skills().min_total());
        assert_eq!(s.combat_level(), 1);
        let up = s.add_xp("stride", at(5)).unwrap();
        assert_eq!((up.from, up.to), (1, 5));
        assert_eq!(s.last.as_deref(), Some("stride"));
        assert!(s.add_xp("stride", 1).is_none());
        assert!(s.add_xp("no_such_skill", 100).is_none());
        assert_eq!(s.total_level(), skills().min_total() + 4);
        let (cur, need) = s.progress("stride");
        assert_eq!(cur, 1);
        assert_eq!(need, skills().xp_to_next(5));
        s.add_xp("stride", u32::MAX);
        assert_eq!(s.level("stride"), skills().max_level);
        assert_eq!(s.progress("stride"), (0, 0));
    }

    #[test]
    fn combat_level_follows_weapon_toughness_kindle() {
        let mut s = SkillSave::default();
        s.add_xp("stonebreak", at(20));
        // (2*20 + 1 + 1) / 4
        assert_eq!(s.combat_level(), 10);
        s.add_xp("barkhide", at(20));
        s.add_xp("emberlore", at(20));
        assert_eq!(s.combat_level(), 20);
        // Non-combat skills don't move it.
        s.add_xp("haggling", at(40));
        assert_eq!(s.combat_level(), 20);
        // Only the best weapon counts.
        s.add_xp("fangwork", at(10));
        assert_eq!(s.best_weapon_level(), 20);
        assert_eq!(s.combat_level(), 20);
    }

    #[test]
    fn tree_rules() {
        let mut s = SkillSave::default();
        // No points at level 1.
        assert_eq!(
            s.can_buy("barkhide", "thick_skin"),
            Err(BuyError::NoPoints(1))
        );
        s.add_xp("barkhide", at(12));
        assert_eq!(s.unspent("barkhide"), 11);
        // Parent first.
        assert!(matches!(
            s.can_buy("barkhide", "bracing"),
            Err(BuyError::NeedsParent(_))
        ));
        assert_eq!(s.buy("barkhide", "thick_skin"), Ok(1));
        assert_eq!(s.buy("barkhide", "thick_skin"), Ok(2));
        assert_eq!(s.buy("barkhide", "thick_skin"), Ok(3));
        assert_eq!(s.buy("barkhide", "thick_skin"), Err(BuyError::MaxRank));
        assert_eq!(s.buy("barkhide", "bracing"), Ok(1));
        // Level gate (row 3 needs 18).
        s.buy("barkhide", "thornhide").unwrap();
        assert_eq!(
            s.can_buy("barkhide", "bark_reflex"),
            Err(BuyError::LevelTooLow(18))
        );
        s.add_xp("barkhide", at(30) - at(12));
        s.buy("barkhide", "bark_reflex").unwrap();
        // Exclusive choice.
        assert!(matches!(
            s.can_buy("barkhide", "brambleback"),
            Err(BuyError::Excluded(_))
        ));
        let spent = s.points_spent("barkhide");
        assert_eq!(spent, 3 + 1 + 2 + 3);
        // Free respec gives everything back and opens the other side.
        assert_eq!(s.respec("barkhide"), spent);
        assert_eq!(s.unspent("barkhide"), 29);
        assert_eq!(s.rank("barkhide", "thick_skin"), 0);
        s.buy("barkhide", "thick_skin").unwrap();
        s.buy("barkhide", "thornhide").unwrap_err();
        s.buy("barkhide", "hardy").unwrap();
        s.buy("barkhide", "thornhide").unwrap();
        s.buy("barkhide", "stalwart").unwrap();
        assert!(s.buy("barkhide", "brambleback").is_ok());
        // Unknown nodes / skills.
        assert_eq!(s.can_buy("barkhide", "nope"), Err(BuyError::Unknown));
        assert_eq!(s.can_buy("nope", "thick_skin"), Err(BuyError::Unknown));
    }

    #[test]
    fn auto_spend_and_full_tree() {
        let mut s = SkillSave::default();
        s.add_xp("stride", at(50));
        s.auto_spend("stride");
        // At max level every node but one side of the choice is bought.
        let def = skills().skill("stride").unwrap();
        let missing: Vec<&str> = def
            .tree
            .iter()
            .filter(|n| s.rank("stride", &n.id) < n.ranks)
            .map(|n| n.id.as_str())
            .collect();
        assert_eq!(missing.len(), 1, "{missing:?}");
        assert!(def.node(missing[0]).unwrap().group.is_some());
        assert!(s.unspent("stride") <= 3);
    }

    #[test]
    fn sanitize_repairs_bad_saves() {
        let mut s = SkillSave::default();
        s.xp.insert("gone".into(), 50);
        s.add_xp("barkhide", at(3));
        // Two points earned, five "spent": refunded.
        s.trees
            .entry("barkhide".into())
            .or_default()
            .insert("thick_skin".into(), 5);
        s.trees
            .entry("stride".into())
            .or_default()
            .insert("nope".into(), 1);
        s.last = Some("gone".into());
        s.sanitize();
        assert!(!s.xp.contains_key("gone"));
        assert_eq!(s.points_spent("barkhide"), 0);
        assert!(s.trees.is_empty());
        assert!(s.last.is_none());
        let back: SkillSave = serde_json::from_str("{}").unwrap();
        assert_eq!(back, SkillSave::default());
    }
}
