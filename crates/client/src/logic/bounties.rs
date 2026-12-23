//! Bounties from the hub notice board: simple repeatable goals (defeat N of a kind, bring N of a
//! material, open N chests) rewarding coins, a material and XP. Offers are rolled from the world
//! code and the UTC day (like the shop); progress is per character. Each offer can be taken once
//! per day. Hunts are only posted for foes that live where the character has been, so two friends
//! see the same board as far as they have seen the same places.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::balance::balance;
use super::character::Character;
use super::enemy_ai::defs::mix;
use super::items::{DefId, Item, item_def};
use super::loot::Rng;
use super::shop::world_seed;
use super::world::WorldDef;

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

/// A place on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Offer(Offer),
    /// A hunt is due here, but this character has been nowhere yet that has foes to hunt.
    NoHunt,
}

impl Notice {
    pub fn offer(&self) -> Option<&Offer> {
        match self {
            Notice::Offer(o) => Some(o),
            Notice::NoHunt => None,
        }
    }
}

/// A kind is hunted once the places a character has been hold this many of it: a hunt asks for
/// six at least, and with a single one around that is a rest for each.
const PREY: usize = 2;

/// The hunts open to a character: kind -> the visited zones it lives in, those with the most of
/// them first.
pub type Hunts = BTreeMap<String, Vec<String>>;

/// What lives in the zones `visited` holds. Every spawner whose foe a rest brings back counts, a
/// placed elite too; a boss's sleeping minions don't. (Rooms of a trial or a dive are no places
/// in the world and never count as visited.)
pub fn hunts(world: &WorldDef, visited: &BTreeSet<String>) -> Hunts {
    let mut homes: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    for z in world.zones.values().filter(|z| visited.contains(&z.id)) {
        let mut here: BTreeMap<String, usize> = BTreeMap::new();
        for (kind, _) in z.enemy_spawns() {
            *here.entry(kind).or_default() += 1;
        }
        for (kind, n) in here {
            homes.entry(kind).or_default().push((n, z.id.clone()));
        }
    }
    homes
        .into_iter()
        .filter(|(_, at)| at.iter().map(|(n, _)| n).sum::<usize>() >= PREY)
        .map(|(kind, mut at)| {
            at.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            (kind, at.into_iter().map(|(_, z)| z).collect())
        })
        .collect()
}

/// The kind of a hunt notice: the day's draw if it is open to this character, else the first
/// open one in an order of all kinds that belongs to the slot. So whoever has been everywhere
/// has the plain draw, and a new place changes a notice only if its foes come earlier.
fn hunted_kind(drawn: usize, slot_seed: u32, open: &dyn Fn(&str) -> bool) -> Option<String> {
    let kinds = &balance().bounties.kill_kinds;
    if open(&kinds[drawn]) {
        return Some(kinds[drawn].clone());
    }
    kinds
        .iter()
        .filter(|k| open(k))
        .min_by_key(|k| mix(world_seed(k, slot_seed, 0x4B1D)))
        .cloned()
}

/// The board of someone who has been everywhere.
pub fn offers(world: &str, day: u32) -> Vec<Offer> {
    let all = roll(world, day, &|_| true);
    all.iter().filter_map(Notice::offer).cloned().collect()
}

/// `c`'s board: what is due today in `world`, hunts only from `hunts`. A place whose bounty is
/// under way keeps showing it, whatever new kinds have opened since.
pub fn board(c: &Character, world: &str, day: u32, hunts: &Hunts) -> Vec<Notice> {
    let mut out = roll(world, day, &|k| hunts.contains_key(k));
    for a in c.econ.bounties.iter().filter(|a| a.day == day) {
        if let Some(n) = out.get_mut(usize::from(a.index)) {
            *n = Notice::Offer(Offer {
                day,
                index: a.index,
                goal: a.goal.clone(),
                material: a.material,
            });
        }
    }
    out
}

fn roll(world: &str, day: u32, open: &dyn Fn(&str) -> bool) -> Vec<Notice> {
    let b = &balance().bounties;
    let mut rng = Rng::new(world_seed(world, day, 0xB0B7));
    let first = rng.below(5) as usize;
    (0..b.offers_per_day)
        .map(|i| {
            // Cycle the goal types so a board always has some variety.
            let goal = match (first + i) % 5 {
                3 if !b.gather_skills.is_empty() => Some(Goal::Gather {
                    skill: b.gather_skills[rng.below(b.gather_skills.len() as u32) as usize]
                        .clone(),
                    count: span(&mut rng, b.gather_count),
                }),
                4 if !b.craft_skills.is_empty() => Some(Goal::Craft {
                    skill: b.craft_skills[rng.below(b.craft_skills.len() as u32) as usize].clone(),
                    count: span(&mut rng, b.craft_count),
                }),
                0 if !b.kill_kinds.is_empty() => {
                    let drawn = rng.below(b.kill_kinds.len() as u32) as usize;
                    // (The dice go on alike either way: the rest of the board is everyone's.)
                    let count = span(&mut rng, b.kill_count);
                    let slot_seed = world_seed(world, day, i as u32);
                    hunted_kind(drawn, slot_seed, open).map(|kind| Goal::Defeat { kind, count })
                }
                1 if !b.collect.is_empty() => Some(Goal::Collect {
                    def: b.collect[rng.below(b.collect.len() as u32) as usize],
                    count: span(&mut rng, b.collect_count),
                }),
                _ => Some(Goal::Chests {
                    count: span(&mut rng, b.chest_count),
                }),
            };
            let mats = &balance().loot.biomes;
            let pool: Vec<DefId> = mats
                .values()
                .flat_map(|t| t.table.iter().map(|(d, _)| *d))
                .collect();
            let mat = pool[rng.below(pool.len().max(1) as u32) as usize % pool.len().max(1)];
            let (lo, hi) = b.reward_material_count;
            let n = lo + rng.below(u32::from(hi.saturating_sub(lo)) + 1) as u16;
            goal.map_or(Notice::NoHunt, |goal| {
                Notice::Offer(Offer {
                    day,
                    index: i as u8,
                    goal,
                    material: (mat, n),
                })
            })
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

    fn world() -> WorldDef {
        WorldDef::load_dir(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../godot/levels"
        )))
        .unwrap()
    }

    fn been(zones: &[&str]) -> BTreeSet<String> {
        zones.iter().map(|z| (*z).to_owned()).collect()
    }

    /// The kinds of the hunts on a board.
    fn hunted(board: &[Notice]) -> Vec<String> {
        let kind = |n: &Notice| match &n.offer()?.goal {
            Goal::Defeat { kind, .. } => Some(kind.clone()),
            _ => None,
        };
        board.iter().filter_map(kind).collect()
    }

    #[test]
    fn every_hunted_kind_lives_somewhere() {
        let w = world();
        let all = hunts(&w, &w.zones.keys().cloned().collect());
        for k in &balance().bounties.kill_kinds {
            assert!(all.contains_key(k), "{k} can't be hunted anywhere");
        }
    }

    /// A hunt is for what a rest brings back in numbers: never a mini-boss, a rare foe or a boss.
    #[test]
    fn nobody_is_sent_after_mini_bosses_or_rare_foes() {
        let special = |k: &str| {
            let d = crate::logic::enemy_ai::catalog().by_name(k).unwrap();
            d.is_mini() || d.is_rare() || d.is_boss()
        };
        for k in &balance().bounties.kill_kinds {
            assert!(!special(k), "{k}");
        }
        for day in 0..2000 {
            for o in offers("w", day) {
                if let Goal::Defeat { kind, .. } = &o.goal {
                    assert!(!special(kind), "day {day}: {kind}");
                }
            }
        }
    }

    /// Someone who has been everywhere has the board as it was before hunts went by place.
    #[test]
    fn a_far_travelled_board_is_the_plain_draw() {
        let w = world();
        let all = hunts(&w, &w.zones.keys().cloned().collect());
        let c = Character::new("Ada");
        let mut kinds = BTreeSet::new();
        for day in 0..400 {
            let b = board(&c, "w", day, &all);
            let offers = offers("w", day);
            assert!(b.iter().filter_map(Notice::offer).eq(offers.iter()));
            assert_eq!(b.len(), offers.len());
            kinds.extend(hunted(&b));
        }
        assert_eq!(kinds.len(), balance().bounties.kill_kinds.len());
    }

    /// Zone by zone in the order of their levels: only what lives where one has been, the other
    /// notices the same for everyone, and a new place changes a hunt only to one of its foes.
    #[test]
    fn hunts_go_by_the_places_you_have_been() {
        let w = world();
        let c = Character::new("Ada");
        let mut zones: Vec<&str> = w.zones.keys().map(String::as_str).collect();
        zones.sort_by_key(|z| (*z != w.start, balance().zone_level(z), *z));
        assert_eq!(zones[0], w.start);
        let mut visited = BTreeSet::new();
        let mut before: Vec<Vec<Notice>> = Vec::new();
        for (n, zone) in zones.iter().enumerate() {
            visited.insert((*zone).to_owned());
            let open = hunts(&w, &visited);
            let boards: Vec<Vec<Notice>> = (0..60).map(|d| board(&c, "w", d, &open)).collect();
            for (day, b) in boards.iter().enumerate() {
                assert_eq!(b.len(), balance().bounties.offers_per_day);
                for (slot, all) in b.iter().zip(offers("w", day as u32)) {
                    match slot {
                        Notice::Offer(o) if !matches!(o.goal, Goal::Defeat { .. }) => {
                            assert_eq!(*o, all);
                        }
                        Notice::Offer(o) => {
                            assert_eq!((o.index, o.material), (all.index, all.material));
                            assert_eq!(o.goal.target(), all.goal.target());
                        }
                        Notice::NoHunt => {
                            assert!(open.is_empty() && matches!(all.goal, Goal::Defeat { .. }));
                        }
                    }
                }
                for k in hunted(b) {
                    assert!(open[&k].iter().all(|z| visited.contains(z)));
                    if let Some(prev) = before.get(day) {
                        assert!(
                            hunted(prev).contains(&k) || open[&k].contains(&(*zone).to_owned()),
                            "{zone} brought {k} from elsewhere"
                        );
                    }
                }
            }
            // In town alone there is something to do every day; hunts begin with the first foes.
            assert!(boards.iter().all(|b| b.iter().any(|n| n.offer().is_some())));
            assert_eq!(open.is_empty(), n == 0, "{zone}");
            before = boards;
        }
    }

    /// Out of town for the first time: the hunt is one a new character can do there, more than
    /// one of it standing and none of them far above.
    #[test]
    fn the_first_hunts_are_for_the_first_road() {
        let w = world();
        let open = hunts(&w, &been(&["hub", "mossgate_walk"]));
        assert!(open.keys().any(|k| k == "shellgrub"), "{open:?}");
        let c = Character::new("Ada");
        for day in 0..60 {
            let b = board(&c, "w", day, &open);
            assert!(!b.contains(&Notice::NoHunt));
            for k in hunted(&b) {
                let zone = w.zone("mossgate_walk").unwrap();
                let n = zone.enemy_spawns().iter().filter(|(e, _)| *e == k).count();
                assert!(n >= PREY, "{k}: {n}");
            }
        }
        // Rooms and unknown zones in a save add nothing.
        assert_eq!(
            hunts(&w, &been(&["trial-l-1-5-0", "gone", "hub"])),
            Hunts::new()
        );
    }

    /// A notice taken stays taken, and shows what was taken, when a new place would change it.
    #[test]
    fn a_taken_hunt_stays_as_it_was() {
        let w = world();
        let early = hunts(&w, &been(&["hub", "mossgate_walk"]));
        let all = hunts(&w, &w.zones.keys().cloned().collect());
        let mut c = Character::new("Ada");
        let (day, slot) = (0..200)
            .find_map(|d| {
                let (a, b) = (board(&c, "w", d, &early), board(&c, "w", d, &all));
                (0..a.len()).find(|i| a[*i] != b[*i]).map(|i| (d, i))
            })
            .unwrap();
        let mine = board(&c, "w", day, &early)[slot].offer().unwrap().clone();
        accept(&mut c, &mine).unwrap();
        let later = board(&c, "w", day, &all);
        assert_eq!(later[slot], Notice::Offer(mine.clone()));
        assert!(is_taken(&c, &mine));
        // Dropped or done: another kind may stand there, still taken.
        abandon(&mut c, 0).unwrap();
        let other = board(&c, "w", day, &all)[slot].offer().unwrap().clone();
        assert_ne!(other, mine);
        assert_eq!(accept(&mut c, &other), Err(BountyError::AlreadyTaken));
        // One taken before hunts went by place, for a kind never met, still counts.
        let mut old = Character::new("Bo");
        let far = offers("w", day)[slot].clone();
        accept(&mut old, &far).unwrap();
        let Goal::Defeat { kind, count } = &far.goal else {
            panic!("a hunt");
        };
        (0..*count).for_each(|_| on_kill(&mut old, kind));
        assert!(complete(&mut old, 0).is_ok());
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
