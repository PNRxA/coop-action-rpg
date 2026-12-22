//! Bounties from the hub notice board: simple repeatable goals (defeat N of a kind, bring N of a
//! material, open N chests) rewarding coins, a material and XP. Offers are rolled from the world
//! code and the UTC day (like the shop), so friends see the same board; progress is per
//! character. Each offer can be taken once per day.

use serde::{Deserialize, Serialize};

use super::balance::balance;
use super::character::Character;
use super::items::{DefId, Item, item_def};
use super::loot::Rng;
use super::shop::world_seed;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    /// Defeat `count` enemies of kind `kind` (an `enemies.json` id). Party kills count.
    Defeat { kind: String, count: u32 },
    /// Hand in `count` of an item (taken from the bag on completion).
    Collect { def: DefId, count: u32 },
    /// Open `count` treasure chests.
    Chests { count: u32 },
    /// Gather `count` units with a gathering skill (`skills.json` id: delving, foraging,
    /// angling, scrounging). Appended (professions): older saves never contain it.
    Gather { skill: String, count: u32 },
    /// Craft `count` times with a production skill (hearthcraft, stillwork, anvilwork).
    Craft { skill: String, count: u32 },
}

impl Goal {
    pub fn target(&self) -> u32 {
        match self {
            Goal::Defeat { count, .. }
            | Goal::Collect { count, .. }
            | Goal::Chests { count }
            | Goal::Gather { count, .. }
            | Goal::Craft { count, .. } => *count,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Goal::Defeat { kind, count } => format!("Defeat {count} {}", kind_plural(kind)),
            Goal::Collect { def, count } => {
                format!("Bring {count} {}", item_def(*def).map_or("?", |d| d.name))
            }
            Goal::Chests { count } => format!(
                "Open {count} treasure chest{}",
                if *count == 1 { "" } else { "s" }
            ),
            Goal::Gather { skill, count } => {
                let verb = match skill.as_str() {
                    "delving" => "Mine",
                    "foraging" => "Forage",
                    "angling" => "Catch",
                    _ => "Scrounge",
                };
                let what = match skill.as_str() {
                    "angling" => "fish (or anything that bites)",
                    "delving" => "ore or crystal",
                    "foraging" => "herbs or fungi",
                    _ => "salvage",
                };
                format!("{verb} {count} {what}")
            }
            Goal::Craft { skill, count } => {
                let what = match skill.as_str() {
                    "hearthcraft" => "meals",
                    "stillwork" => "brews",
                    _ => "things at the forge",
                };
                format!("Make {count} {what}")
            }
        }
    }
}

/// "Shellgrubs", "Gloam Moths": an enemy kind's name for more than one.
pub fn kind_plural(kind: &str) -> String {
    let name = super::compendium::ENEMY_KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or(kind, |(_, n)| *n);
    if let Some(stem) = name.strip_suffix("man") {
        format!("{stem}men")
    } else if let Some(stem) = name.strip_suffix('y') {
        format!("{stem}ies")
    } else {
        format!("{name}s")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub day: u32,
    pub index: u8,
    pub goal: Goal,
    /// Bonus material reward.
    pub material: (DefId, u16),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveBounty {
    pub day: u32,
    pub index: u8,
    pub goal: Goal,
    /// Kills / chests counted since accepting (collect goals read the bag instead).
    #[serde(default)]
    pub progress: u32,
    pub material: (DefId, u16),
}

impl ActiveBounty {
    pub fn current(&self, c: &Character) -> u32 {
        match &self.goal {
            Goal::Collect { def, .. } => c.bag.count_of(*def),
            _ => self.progress,
        }
        .min(self.goal.target())
    }

    pub fn done(&self, c: &Character) -> bool {
        self.current(c) >= self.goal.target()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BountyError {
    TooMany,
    AlreadyTaken,
    NotDone,
    NoBounty,
    BagFull,
}

impl std::fmt::Display for BountyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            BountyError::TooMany => "too many bounties at once",
            BountyError::AlreadyTaken => "already taken today",
            BountyError::NotDone => "not finished yet",
            BountyError::NoBounty => "no such bounty",
            BountyError::BagFull => "bag is full",
        })
    }
}

fn span(rng: &mut Rng, (lo, hi): (u32, u32)) -> u32 {
    lo + rng.below(hi.saturating_sub(lo) + 1)
}

/// Today's board for `world`.
pub fn offers(world: &str, day: u32) -> Vec<Offer> {
    let b = &balance().bounties;
    let mut rng = Rng::new(world_seed(world, day, 0xB0B7));
    let first = rng.below(5) as usize;
    (0..b.offers_per_day)
        .map(|i| {
            // Cycle the goal types so a board always has some variety.
            let goal = match (first + i) % 5 {
                3 if !b.gather_skills.is_empty() => Goal::Gather {
                    skill: b.gather_skills[rng.below(b.gather_skills.len() as u32) as usize]
                        .clone(),
                    count: span(&mut rng, b.gather_count),
                },
                4 if !b.craft_skills.is_empty() => Goal::Craft {
                    skill: b.craft_skills[rng.below(b.craft_skills.len() as u32) as usize].clone(),
                    count: span(&mut rng, b.craft_count),
                },
                0 if !b.kill_kinds.is_empty() => Goal::Defeat {
                    kind: b.kill_kinds[rng.below(b.kill_kinds.len() as u32) as usize].clone(),
                    count: span(&mut rng, b.kill_count),
                },
                1 if !b.collect.is_empty() => Goal::Collect {
                    def: b.collect[rng.below(b.collect.len() as u32) as usize],
                    count: span(&mut rng, b.collect_count),
                },
                _ => Goal::Chests {
                    count: span(&mut rng, b.chest_count),
                },
            };
            let mats = &balance().loot.biomes;
            let pool: Vec<DefId> = mats
                .values()
                .flat_map(|t| t.table.iter().map(|(d, _)| *d))
                .collect();
            let mat = pool[rng.below(pool.len().max(1) as u32) as usize % pool.len().max(1)];
            let (lo, hi) = b.reward_material_count;
            let n = lo + rng.below(u32::from(hi.saturating_sub(lo)) + 1) as u16;
            Offer {
                day,
                index: i as u8,
                goal,
                material: (mat, n),
            }
        })
        .collect()
}

fn roll_day(c: &mut Character, day: u32) {
    if c.econ.bounty_day != day {
        c.econ.bounty_day = day;
        c.econ.bounties_taken.clear();
    }
}

pub fn is_taken(c: &Character, o: &Offer) -> bool {
    c.econ.bounty_day == o.day && c.econ.bounties_taken.contains(&o.index)
}

pub fn accept(c: &mut Character, o: &Offer) -> Result<(), BountyError> {
    if is_taken(c, o) {
        return Err(BountyError::AlreadyTaken);
    }
    if c.econ.bounties.len() >= balance().bounties.max_active {
        return Err(BountyError::TooMany);
    }
    roll_day(c, o.day);
    c.econ.bounties_taken.push(o.index);
    c.econ.bounties.push(ActiveBounty {
        day: o.day,
        index: o.index,
        goal: o.goal.clone(),
        progress: 0,
        material: o.material,
    });
    Ok(())
}

/// Whether an unfinished bounty still asks for enemies of `kind`.
pub fn wants_kill(c: &Character, kind: &str) -> bool {
    c.econ.bounties.iter().any(
        |b| matches!(&b.goal, Goal::Defeat { kind: k, count } if k == kind && b.progress < *count),
    )
}

/// Counts a defeated enemy of `kind` toward matching bounties.
pub fn on_kill(c: &mut Character, kind: &str) {
    for b in &mut c.econ.bounties {
        if matches!(&b.goal, Goal::Defeat { kind: k, .. } if k == kind) {
            b.progress += 1;
        }
    }
}

/// Counts gathered units toward matching bounties (`skill` = the gathering skill).
pub fn on_gather(c: &mut Character, skill: &str, _item: DefId, n: u32) {
    for b in &mut c.econ.bounties {
        if matches!(&b.goal, Goal::Gather { skill: s, .. } if s == skill) {
            b.progress += n;
        }
    }
}

/// Counts crafts toward matching bounties.
pub fn on_craft(c: &mut Character, skill: &str, n: u32) {
    for b in &mut c.econ.bounties {
        if matches!(&b.goal, Goal::Craft { skill: s, .. } if s == skill) {
            b.progress += n;
        }
    }
}

pub fn on_chest(c: &mut Character) {
    for b in &mut c.econ.bounties {
        if matches!(b.goal, Goal::Chests { .. }) {
            b.progress += 1;
        }
    }
}

/// What turning in a bounty paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payout {
    pub coins: u32,
    /// Skill XP and the skill it went to (the goal's skill: the wielded weapon's for kills,
    /// Gleaning for gathering and chests).
    pub xp: u32,
    pub skill: String,
    pub level_up: Option<crate::logic::skills::LevelUp>,
    pub material: Item,
}

/// The skill a bounty's XP trains.
pub fn bounty_skill(c: &Character, goal: &Goal) -> String {
    use crate::logic::skills::{skills, xp::ids};
    match goal {
        Goal::Defeat { .. } => skills()
            .weapon_skill(
                c.wielded()
                    .unwrap_or(crate::logic::stats::WeaponClass::ShortBlade),
            )
            .id
            .clone(),
        Goal::Gather { skill, .. } | Goal::Craft { skill, .. } => skill.clone(),
        _ => ids::GLEANING.to_owned(),
    }
}

/// Turns in active bounty `i` if it's finished.
pub fn complete(c: &mut Character, i: usize) -> Result<Payout, BountyError> {
    let b = c.econ.bounties.get(i).ok_or(BountyError::NoBounty)?;
    if !b.done(c) {
        return Err(BountyError::NotDone);
    }
    let material = Item::new(b.material.0, b.material.1);
    let mut after = c.clone();
    let b = after.econ.bounties.remove(i);
    if let Goal::Collect { def, count } = b.goal {
        after.remove_items(def, count as u16);
    }
    if after.add_item(material.clone()).is_err() {
        return Err(BountyError::BagFull);
    }
    let (coins, xp) = balance().bounty_reward(after.combat_level());
    after.coins = after.coins.saturating_add(coins);
    let skill = bounty_skill(&after, &b.goal);
    let xp = xp * crate::logic::skills::skills().kill.bounty_skill_pct / 100;
    let level_up = after.add_skill_xp(&skill, xp);
    *c = after;
    Ok(Payout {
        coins,
        xp,
        skill,
        level_up,
        material,
    })
}

/// Drops an active bounty (its offer stays used for today).
pub fn abandon(c: &mut Character, i: usize) -> Result<(), BountyError> {
    if i >= c.econ.bounties.len() {
        return Err(BountyError::NoBounty);
    }
    c.econ.bounties.remove(i);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_is_shared_and_daily() {
        let a = offers("friends", 100);
        assert_eq!(a, offers("friends", 100));
        assert_eq!(a.len(), balance().bounties.offers_per_day);
        assert_ne!(a, offers("friends", 101));
        // Three notices = three different goal types.
        let kinds: std::collections::HashSet<_> =
            a.iter().map(|o| std::mem::discriminant(&o.goal)).collect();
        assert_eq!(kinds.len(), 3);
        // Over a few days every goal type shows up.
        let all: Vec<Goal> = (0..20)
            .flat_map(|d| offers("w", d))
            .map(|o| o.goal)
            .collect();
        assert!(all.iter().any(|g| matches!(g, Goal::Defeat { .. })));
        assert!(all.iter().any(|g| matches!(g, Goal::Collect { .. })));
        assert!(all.iter().any(|g| matches!(g, Goal::Chests { .. })));
        assert!(all.iter().any(|g| matches!(g, Goal::Gather { .. })));
        assert!(all.iter().any(|g| matches!(g, Goal::Craft { .. })));
        for g in &all {
            assert!(g.target() >= 1 && !g.describe().contains('?'));
        }
    }

    #[test]
    fn accept_progress_complete() {
        let mut c = Character::new("Ada");
        let kill = Offer {
            day: 1,
            index: 0,
            goal: Goal::Defeat {
                kind: "shellgrub".into(),
                count: 2,
            },
            material: (953, 2),
        };
        let collect = Offer {
            day: 1,
            index: 1,
            goal: Goal::Collect { def: 951, count: 3 },
            material: (955, 1),
        };
        let chest = Offer {
            day: 1,
            index: 2,
            goal: Goal::Chests { count: 1 },
            material: (958, 1),
        };
        for o in [&kill, &collect, &chest] {
            accept(&mut c, o).unwrap();
        }
        assert_eq!(accept(&mut c, &kill), Err(BountyError::AlreadyTaken));
        on_kill(&mut c, "stonehorn");
        on_kill(&mut c, "shellgrub");
        assert_eq!(complete(&mut c, 0), Err(BountyError::NotDone));
        on_kill(&mut c, "shellgrub");
        let coins = c.coins;
        let p = complete(&mut c, 0).unwrap();
        assert_eq!(c.coins, coins + p.coins);
        assert!(p.xp > 0 && c.bag.count_of(953) == 2);
        // Collect: hand in from the bag.
        c.add_item(Item::new(951, 5)).unwrap();
        complete(&mut c, 0).unwrap();
        assert_eq!(c.bag.count_of(951), 2);
        on_chest(&mut c);
        complete(&mut c, 0).unwrap();
        assert!(c.econ.bounties.is_empty());
        // Next day the same indices are fresh.
        let mut next = kill.clone();
        next.day = 2;
        assert!(accept(&mut c, &next).is_ok());
        assert!(abandon(&mut c, 0).is_ok());
        assert_eq!(accept(&mut c, &next), Err(BountyError::AlreadyTaken));
    }

    #[test]
    fn gather_and_craft_bounties() {
        let mut c = Character::new("Ada");
        let g = Offer {
            day: 3,
            index: 0,
            goal: Goal::Gather {
                skill: "delving".into(),
                count: 4,
            },
            material: (953, 1),
        };
        let k = Offer {
            day: 3,
            index: 1,
            goal: Goal::Craft {
                skill: "hearthcraft".into(),
                count: 2,
            },
            material: (953, 1),
        };
        accept(&mut c, &g).unwrap();
        accept(&mut c, &k).unwrap();
        on_gather(&mut c, "foraging", 953, 5);
        on_gather(&mut c, "delving", 955, 3);
        assert_eq!(complete(&mut c, 0), Err(BountyError::NotDone));
        on_gather(&mut c, "delving", 955, 1);
        let p = complete(&mut c, 0).unwrap();
        assert_eq!(p.skill, "delving", "the gathering skill gets the XP");
        on_craft(&mut c, "hearthcraft", 2);
        let p = complete(&mut c, 0).unwrap();
        assert_eq!(p.skill, "hearthcraft");
        assert!(g.goal.describe().starts_with("Mine 4"));
    }

    #[test]
    fn active_cap() {
        let mut c = Character::new("Ada");
        for i in 0..balance().bounties.max_active {
            let o = Offer {
                day: 0,
                index: i as u8,
                goal: Goal::Chests { count: 1 },
                material: (953, 1),
            };
            accept(&mut c, &o).unwrap();
        }
        let o = Offer {
            day: 0,
            index: 9,
            goal: Goal::Chests { count: 1 },
            material: (953, 1),
        };
        assert_eq!(accept(&mut c, &o), Err(BountyError::TooMany));
    }
}
