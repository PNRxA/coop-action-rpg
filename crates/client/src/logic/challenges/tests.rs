//! The sweep (every set of 400 days is possible for a new, a middle and a finished character, by
//! a check that shares nothing with the pool but the data), and the rules one by one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

use coop_protocol::EquipSlot;

use super::board::{coins, glints, title};
use super::pool::{rank, templates};
use super::shop::{self, BuyError};
use super::*;
use crate::logic::account::Account;
use crate::logic::balance::balance;
use crate::logic::character::Character;
use crate::logic::enemy_ai::{enemy_def, kind_id};
use crate::logic::items::Item;
use crate::logic::music::{Instrument, tunes};
use crate::logic::skills::skills;
use crate::logic::trials::TrialKind;
use crate::logic::world::{WorldDef, WorldProgress};
use crate::logic::zone::{ObjKind, ZoneDef};

/// A day in 2026, the last of its week.
const DAY: u32 = 20_600;

fn world() -> &'static WorldDef {
    static W: OnceLock<WorldDef> = OnceLock::new();
    W.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{e:#?}"))
    })
}

fn progress(zones: impl IntoIterator<Item = String>) -> WorldProgress {
    WorldProgress {
        discovered: zones.into_iter().collect(),
        ..Default::default()
    }
}

fn in_biomes(b: &[&str]) -> WorldProgress {
    let zones = world().zones.values();
    progress(
        zones
            .filter(|z| b.contains(&z.biome.id()))
            .map(|z| z.id.clone()),
    )
}

fn at_level(name: &str, level: u16) -> Character {
    let mut c = Character::new(name);
    for s in &skills().skills {
        c.skills
            .xp
            .insert(s.id.clone(), skills().xp_for_level(level));
    }
    c
}

/// Three zones, nothing trained, not a coin.
fn newcomer() -> (Character, WorldProgress) {
    let zones = ["hub", "mossgate_walk", "rootwound", "sunken_belfry"];
    (Character::new("Nia"), progress(zones.map(str::to_owned)))
}

/// Acts 1 to 3, level 30, two bosses down.
fn middling() -> (Character, WorldProgress) {
    let mut c = at_level("Mo", 30);
    c.coins = 500;
    c.kit.learn("cinder_bolt");
    c.bosses_defeated.insert("colossus".into());
    c.bosses_defeated.insert("kilnwraith".into());
    c.music.give(Instrument::Lute);
    c.music.give_sheet("mossgate_step");
    (c, in_biomes(&["ruins", "crystal", "foundry"]))
}

/// Everywhere, level 50, every boss down.
fn finished() -> (Character, WorldProgress) {
    let mut c = at_level("Fay", 50);
    c.coins = 50_000;
    c.kit.learn("cinder_bolt");
    for z in world().zones.values() {
        for (e, _) in z.enemy_spawners() {
            if enemy_def(kind_id(&e.kind).unwrap()).is_boss() {
                c.bosses_defeated.insert(e.kind);
            }
        }
    }
    c.music.give(Instrument::Drum);
    for t in tunes::tunes() {
        c.music.give_sheet(&t.id);
    }
    (c, progress(world().zones.keys().cloned()))
}

/// The newcomer with the tutorial still to finish.
fn learning() -> (Character, WorldProgress) {
    let (mut c, p) = newcomer();
    c.quests
        .active
        .insert("first_light".into(), Default::default());
    (c, p)
}

/// Level 26, no boss beaten; a friend took them past the Shardcrown.
fn carried() -> (Character, WorldProgress) {
    let mut p = in_biomes(&["ruins", "crystal"]);
    p.discovered.insert("slag_galleries".into());
    (at_level("Cal", 26), p)
}

type Someone = (&'static str, (Character, WorldProgress));

fn everyone() -> [Someone; 3] {
    [
        ("new", newcomer()),
        ("middle", middling()),
        ("finished", finished()),
    ]
}

fn known(who: &(Character, WorldProgress)) -> Known {
    Known::of(&who.0, &who.1, world())
}

fn list(sets: &[Set], when: u32) -> &[Challenge] {
    sets.iter()
        .find(|s| s.when == when)
        .map_or(&[], |s| &s.list)
}

/// With a clock like the server's.
fn see(c: &mut CharChallenges, k: &Known, day: u32) -> bool {
    super::see(c, k, day, day)
}

fn rolled(k: &Known, day: u32) -> CharChallenges {
    let mut c = CharChallenges::default();
    see(&mut c, k, day);
    c
}

// ---------------------------------------------------------------------------------------------
// Is it possible? Straight from the level files, recipes and schedules, alone.
// ---------------------------------------------------------------------------------------------

/// Everything `Known` could have got wrong, worked out again from the data.
struct Judge<'a> {
    c: &'a Character,
    p: &'a WorldProgress,
    /// Production skills they can make something with from what Pell sells.
    makes: std::cell::OnceCell<BTreeSet<String>>,
    /// Zones they have been to that aren't far above them.
    zones: Vec<&'a ZoneDef>,
}

impl<'a> Judge<'a> {
    fn new((c, p): &'a (Character, WorldProgress)) -> Self {
        // (Nobody gets past Combat 50: there no place is too far.)
        let level = c.combat_level();
        let top = if level >= 50 { u16::MAX } else { level + 8 };
        let alone = Self::alone(c, p);
        let been = p.discovered.iter().map(|id| world().zone(id).unwrap());
        Self {
            c,
            p,
            makes: Default::default(),
            zones: been
                .filter(|z| balance().zone_levels[&z.id] <= top)
                .filter(|z| alone.contains(z.id.as_str()))
                .collect(),
        }
    }

    /// Where they get to without a friend, from town and the waypoints they lit: an arena lets
    /// nobody through before its boss is beaten, and the old lift in town only opens from below.
    fn alone(c: &Character, p: &WorldProgress) -> BTreeSet<&'static str> {
        let mut seen = BTreeSet::new();
        let mut todo: Vec<&str> = vec!["hub"];
        todo.extend(p.waypoints.iter().map(String::as_str));
        while let Some(id) = todo.pop() {
            let z = &world().zones[id];
            let mut foes = z.enemy_spawners().into_iter();
            let shut =
                foes.any(|(e, _)| Self::boss(&e.kind) && !c.bosses_defeated.contains(&e.kind));
            if seen.insert(z.id.as_str()) && !shut {
                let ways = z.exits.iter().map(|e| e.target_zone.as_str());
                todo.extend(ways.filter(|to| (id, *to) != ("hub", "cinder_lift")));
            }
        }
        seen
    }

    /// Foes up from the start that `f` picks. (Resting brings them back.)
    fn foes(&self, f: impl Fn(&ZoneDef, &str, bool) -> bool) -> u32 {
        let mut n = 0;
        for z in &self.zones {
            for (e, _) in z.enemy_spawners() {
                n += u32::from(!e.summon && f(z, &e.kind, e.elite));
            }
        }
        n
    }

    fn boss(kind: &str) -> bool {
        enemy_def(kind_id(kind).unwrap()).is_boss()
    }

    /// Units a skill's nodes give in `secs`, the least they can, walking past each as it grows
    /// back (every node of every zone can be reached: `reach.rs`).
    fn units(&self, skill: &str, secs: f32) -> u32 {
        let mut n = 0;
        for z in &self.zones {
            for o in &z.objects {
                let ObjKind::Node { kind, .. } = &o.kind else {
                    continue;
                };
                let d = crate::logic::prof::prof().node(kind).unwrap();
                if d.skill == skill && self.c.skill_level(skill) >= d.level {
                    let least = d.r#yield.map_or(1, |y| u32::from(y.1));
                    n += least * (1 + (secs / d.respawn) as u32);
                }
            }
        }
        n
    }

    /// How many of `item` their nodes give in `secs`, the least (pools: the item's share).
    fn gathered(&self, item: DefId, secs: f32) -> u32 {
        let mut n = 0;
        for z in &self.zones {
            for o in &z.objects {
                let ObjKind::Node { kind, .. } = &o.kind else {
                    continue;
                };
                let d = crate::logic::prof::prof().node(kind).unwrap();
                let level = self.c.skill_level(&d.skill);
                let times = 1 + (secs / d.respawn) as u32;
                if level < d.level {
                    continue;
                }
                if let Some(y) = d.r#yield.filter(|y| y.0 == item) {
                    n += times * u32::from(y.1);
                }
                let bites = d.catches.iter().filter(|c| c.1 <= level);
                let all: u32 = bites.clone().map(|c| c.2).sum();
                let its: u32 = bites.filter(|c| c.0 == item).map(|c| c.2).sum();
                n += (times * its).checked_div(all).unwrap_or(0);
            }
        }
        n
    }

    /// Makes something with `skill`, `count` times, out of what they gather in half of `secs`
    /// and what Pell always sells: really buys and crafts it. Returns the coins it took.
    fn craft(&self, skill: &str, count: u32, secs: f32) -> Option<u32> {
        use crate::logic::crafting::{craft, recipes};
        let mut best = None;
        'recipes: for r in recipes().iter().filter(|r| r.skill == skill) {
            let mut c = self.c.clone();
            c.bag = Default::default();
            c.coins = 100_000;
            let mut a = Account::default();
            let mut rng = crate::logic::loot::Rng::new(3);
            let mut free: BTreeMap<DefId, u32> = r
                .inputs
                .iter()
                .map(|(d, _)| (*d, self.gathered(*d, secs / 2.0)))
                .collect();
            for _ in 0..count {
                for (d, n) in &r.inputs {
                    let left = free.get_mut(d).unwrap();
                    if let Some(rest) = left.checked_sub(u32::from(*n)) {
                        *left = rest;
                        c.add_item(Item::new(*d, *n)).unwrap();
                    } else if crate::logic::shop::buy_staple(&mut c, *d, *n).is_err() {
                        continue 'recipes;
                    }
                }
                if craft(&mut c, &mut a, r, &mut rng).is_err() {
                    continue 'recipes;
                }
            }
            let spent = 100_000 - c.coins;
            best = Some(best.map_or(spent, |b: u32| b.min(spent)));
        }
        best
    }

    /// Events that start in the hour `h` of each day after `day` until the week ends.
    fn events_at(&self, h: u64, day: u32) -> u32 {
        use crate::logic::world_events::{ScheduleCfg, event_of_slot};
        let cfg = ScheduleCfg::default();
        let end = (day / 7 + 1) * 7;
        let mut n = 0;
        for d in day + 1..end {
            for q in 0..4 {
                let e = event_of_slot((u64::from(d) * 24 + h) * 4 + q, &cfg);
                assert_eq!(e.start / 3600, u64::from(d) * 24 + h);
                n += u32::from(self.zones.iter().any(|z| z.id == e.zone));
            }
        }
        n
    }

    /// Bounties on the boards after `day` until the week ends that this character can do.
    fn bounties(&self, world: &str, day: u32) -> u32 {
        use crate::logic::bounties::{Goal as B, Notice, board, hunts};
        let hunts = hunts(crate::logic::challenges::tests::world(), &self.p.discovered);
        let staples = &balance().shop.staples;
        let makes = self.makes.get_or_init(|| {
            let all = balance().bounties.craft_skills.iter();
            all.filter(|s| self.craft(s, 1, 0.0).is_some())
                .cloned()
                .collect()
        });
        let mut n = 0;
        for d in day + 1..(day / 7 + 1) * 7 {
            let board = board(self.c, world, d, &hunts);
            for o in board.iter().filter_map(Notice::offer) {
                n += u32::from(match &o.goal {
                    B::Defeat { kind, count } => self.foes(|_, k, _| k == kind) * 6 >= *count,
                    B::Collect { def, count } => {
                        staples.contains(def) || self.gathered(*def, 3600.0) >= *count
                    }
                    B::Gather { skill, count } => self.units(skill, 3600.0) >= *count,
                    B::Craft { skill, .. } => makes.contains(skill),
                    // (They fill up again only in a new session: not counted on.)
                    B::Chests { .. } => false,
                });
            }
        }
        n
    }

    /// Why `g` can't be done by this character alone from `day` on, or nothing.
    fn problem(&self, g: &Goal, weekly: bool, day: u32) -> Option<String> {
        let level = self.c.combat_level();
        let secs = if weekly { 3600.0 } else { 900.0 };
        let ok = match g {
            Goal::Kind { kind, count } => {
                // At most four rounds of resting and going back.
                !Self::boss(kind) && self.foes(|_, k, _| k == kind) * 4 >= *count
            }
            Goal::Band { biome, count } => {
                let n = self.foes(|z, k, _| z.biome.id() == biome && !Self::boss(k));
                n * 10 >= *count
            }
            Goal::Elites { count } => self.foes(|_, k, e| e && !Self::boss(k)) * 4 >= *count,
            Goal::Style { skill, .. } => {
                let class = skills().skill(skill).unwrap().class.unwrap();
                let mine = |i: &Item| {
                    let d = i.def().unwrap();
                    d.weapon_class() == Some(class) && d.level_req <= level
                };
                let bag = self.c.bag.iter().map(|(_, i)| i);
                let stock = balance().shop.staples.iter().map(|d| Item::new(*d, 1));
                self.c.equipment.get(&EquipSlot::Weapon).is_some_and(mine)
                    || bag.into_iter().any(mine)
                    || stock.into_iter().any(|i| {
                        mine(&i) && crate::logic::shop::price_for(self.c, &i) <= self.c.coins
                    })
            }
            Goal::Air { .. } | Goal::Unhurt { .. } => self.foes(|_, k, _| !Self::boss(k)) >= 8,
            Goal::Ability { .. } => self.c.kit.bar.iter().flatten().any(|id| {
                let a = crate::logic::kit::kit().ability(id).unwrap();
                a.power > 0
            }),
            Goal::Visit { count } => {
                let open = self.zones.iter().filter(|z| {
                    !z.start && !z.enemy_spawners().iter().any(|(e, _)| Self::boss(&e.kind))
                });
                open.count() as u32 >= *count
            }
            Goal::Reach { zone, name } => {
                let z = self.zones.iter().find(|z| z.id == *zone);
                z.is_some_and(|z| {
                    z.name == *name
                        && !z.start
                        && !z.enemy_spawners().iter().any(|(e, _)| Self::boss(&e.kind))
                        // Not next door to the start.
                        && z.exits.iter().all(|e| !world().zones[&e.target_zone].start)
                })
            }
            Goal::Gather { skill, count } => self.units(skill, secs) >= *count,
            Goal::Craft { skill, count } => {
                let coins = self.craft(skill, *count, secs);
                // Affordable from a few minutes' play: under two bounties.
                coins.is_some_and(|c| c <= 2 * balance().bounty_reward(level).0)
            }
            Goal::Trials { count } => level >= 5 && *count <= 5,
            Goal::Trial { trial } => {
                level >= 5 && TrialKind::ALL.iter().any(|k| k.base_zone() == trial)
            }
            Goal::Featured => level >= 5,
            Goal::Fathoms { count } => {
                let well = |z: &&ZoneDef| z.objects.iter().any(|o| o.kind == ObjKind::Sounding);
                level >= 40 && *count <= 10 && self.zones.iter().any(well)
            }
            Goal::Boss { kind } => {
                Self::boss(kind)
                    && self.c.bosses_defeated.contains(kind)
                    && self.foes(|_, k, _| k == kind) == 1
            }
            Goal::Events { count } => {
                // An hour a day, at almost any hour of it.
                let fine = (0..24).filter(|h| self.events_at(*h, day) >= *count);
                fine.count() >= 20 && !self.c.quests.onboarding(crate::logic::quests::quests())
            }
            Goal::Bounties { count } => {
                let worlds = ["solo", "AB12CD", "lantern", "goldworld", "zz"];
                worlds.iter().all(|w| self.bounties(w, day) >= *count)
            }
            Goal::Tunes { count } => {
                // The longest one they have, three times as slow as it is written.
                let sheets = self.c.music.sheets.iter().filter_map(|t| tunes::by_id(t));
                let long = sheets.map(tunes::Tune::secs).max_by(f64::total_cmp);
                self.c.music.owned().count() > 0
                    && long.is_some_and(|t| t * 3.0 * f64::from(*count) <= f64::from(secs))
            }
            Goal::Named { id } => NAMED
                .iter()
                .find(|n| n.id == id)
                .is_some_and(|n| self.zones.iter().any(|z| n.zones.contains(&z.id.as_str()))),
        };
        (!ok).then(|| format!("{g:?}"))
    }
}

#[test]
fn every_set_of_400_days_is_full_varied_and_possible_alone() {
    let mut bad = Vec::new();
    let more = [("learning", learning()), ("carried", carried())];
    for (name, who) in everyone().iter().chain(&more) {
        let k = known(who);
        assert!(k.open(), "{name}");
        let judge = Judge::new(who);
        // (Most goals come up again and again: judged once each.)
        let mut fine: BTreeSet<String> = BTreeSet::new();
        let mut kept = CharChallenges::default();
        for day in DAY..DAY + 400 {
            let week = day / 7;
            see(&mut kept, &k, day);
            // Someone who first looks today, whatever day of the week it is.
            let fresh = rolled(&k, day);
            for c in [&kept, &fresh] {
                let (d, w) = (list(&c.daily, day), list(&c.weekly, week));
                let keys: BTreeSet<String> = d.iter().chain(w).map(|c| c.goal.key()).collect();
                assert_eq!((d.len(), w.len(), keys.len()), (3, 3, 6), "{name} {day}");
                for set in [d, w] {
                    let cats: BTreeSet<Category> = set.iter().map(|c| c.goal.category()).collect();
                    assert_eq!(cats.len(), 3, "{name} {day}: {set:?}");
                    use Category::*;
                    assert!(matches!(set[0].goal.category(), Fight | Style | Boss));
                    let calm = set[1].goal.category();
                    assert!(matches!(calm, Explore | Craft | Together | Music));
                }
            }
            // (What the week asks was fit for the day it was rolled on, which is a fresh one's.)
            let sets = [
                (false, list(&fresh.daily, day)),
                (true, list(&fresh.weekly, week)),
            ];
            for (weekly, set) in sets {
                for c in set {
                    let when = match c.goal {
                        Goal::Events { .. } | Goal::Bounties { .. } => day,
                        _ => 0,
                    };
                    if !fine.insert(format!("{weekly} {when} {:?}", c.goal)) {
                        continue;
                    }
                    if let Some(p) = judge.problem(&c.goal, weekly, day) {
                        bad.push(format!("{name}, day {day}: {p}"));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "impossible:\n{}", bad.join("\n"));
}

#[test]
fn every_template_turns_up_and_none_dominates() {
    for (name, who) in &everyone() {
        let k = known(who);
        for (weekly, n, most) in [(false, 400, 20), (true, 400, 22)] {
            let mut seen: BTreeMap<String, u32> = BTreeMap::new();
            for i in 0..n {
                // (Weeks from their first day, when all there is can still be asked.)
                let day = if weekly { (DAY / 7 + i) * 7 } else { DAY + i };
                let c = rolled(&k, day);
                let set = if weekly {
                    list(&c.weekly, day / 7)
                } else {
                    list(&c.daily, day)
                };
                for c in set {
                    let key = c.goal.key();
                    let id = key.split('/').next().unwrap().to_owned();
                    *seen.entry(id).or_default() += 1;
                }
            }
            println!("{name} weekly={weekly}: {seen:?}");
            // A share of all that is picked; a newcomer has less to pick from.
            let most = if *name == "new" { 34 } else { most };
            for (id, times) in &seen {
                let pct = times * 100 / (n * 3);
                assert!(pct <= most, "{name} {id}: {pct} % ({seen:?})");
            }
            if *name == "finished" {
                for t in templates(weekly) {
                    let want = t != "named" || !NAMED.is_empty();
                    let times = seen.get(t).copied().unwrap_or(0);
                    assert!(!want || times * 100 >= n * 3, "{t}: {times} ({seen:?})");
                }
            }
        }
    }
}

/// Every foe that ordinary spawners have, every biome with foes and every weapon skill come up
/// for the finished character: nothing is a hand list.
#[test]
fn foes_biomes_and_styles_come_from_the_data() {
    let k = known(&finished());
    let kinds: BTreeSet<&String> = k.zones.iter().flat_map(|z| z.foes.keys()).collect();
    let mut want = BTreeSet::new();
    for z in world().zones.values() {
        for (e, _) in z.enemy_spawners() {
            let boss = enemy_def(kind_id(&e.kind).unwrap()).is_boss();
            if !boss && !e.summon {
                want.insert(e.kind);
            }
        }
    }
    assert_eq!(kinds, want.iter().collect());
    assert!(!want.contains("hushmote"), "only ever called up");
    let weapons = skills().skills.iter().filter(|s| s.weapon.is_some());
    assert_eq!(k.styles.len(), weapons.count(), "{:?}", k.styles);
    let mut seen = BTreeSet::new();
    for day in DAY..DAY + 3000 {
        for s in rolled(&k, day).daily {
            seen.extend(s.list.iter().map(|c| c.goal.key()));
        }
    }
    for kind in &want {
        let spawners: u32 = k.zones.iter().filter_map(|z| z.foes.get(kind)).sum();
        assert!(
            spawners < 2 || seen.contains(&format!("kind/{kind}")),
            "{kind} never comes up"
        );
    }
    for s in &k.styles {
        assert!(seen.contains(&format!("style/{s}")), "{s} never comes up");
    }
}

#[test]
fn everything_shown_reads_well() {
    for (name, who) in &everyone() {
        let k = known(who);
        let a = AcctChallenges::default();
        for day in (DAY..DAY + 400).step_by(3) {
            let c = rolled(&k, day);
            let now = u64::from(day) * 86_400 + 3600;
            let rows = view(&c, &a, k.level, now);
            assert_eq!(rows.len(), 6);
            for r in rows {
                assert!(r.title.len() <= 60, "{name}: {}", r.title);
                assert!(
                    !r.title.contains('_') && !r.title.contains('?'),
                    "{}",
                    r.title
                );
                assert!(!r.title.contains("the The"), "{}", r.title);
                assert!(
                    r.detail.ends_with('.') && r.detail.len() <= 70,
                    "{}",
                    r.detail
                );
                assert!(r.left > 0 && !r.done && !r.late);
                assert!(item_def(r.material.0).is_some());
            }
            for c in c.daily.iter().chain(&c.weekly).flat_map(|s| &s.list) {
                let nowhere = k.places(&c.goal).is_empty();
                let hunt = matches!(
                    c.goal,
                    Goal::Kind { .. } | Goal::Band { .. } | Goal::Elites { .. }
                ) || matches!(c.goal, Goal::Gather { .. } | Goal::Boss { .. });
                assert!(!hunt || !nowhere, "{:?} is nowhere", c.goal);
            }
        }
    }
}

/// What is paid fits the character: foes drop it in a place they can go to alone, of their level
/// or below. What only a boss leaves behind is never paid.
#[test]
fn materials_fit_the_level_and_are_no_boss_spoils() {
    let loot = &balance().loot;
    let of_boss = |k: &str| kind_id(k).is_some_and(|id| enemy_def(id).is_boss());
    let drops = |boss: bool| -> BTreeSet<u16> {
        let kinds = loot.kinds.iter().filter(|(k, _)| of_boss(k) == boss);
        kinds.flat_map(|(_, t)| &t.table).map(|(d, _)| *d).collect()
    };
    let spoils: BTreeSet<u16> = drops(true).difference(&drops(false)).copied().collect();
    assert!(spoils.len() >= 4, "{spoils:?}");
    // A character of every level, too: all places known, only those of their level open.
    let mut who: Vec<(String, (Character, WorldProgress))> = everyone()
        .into_iter()
        .chain([("learning", learning()), ("carried", carried())])
        .map(|(n, w)| (n.to_owned(), w))
        .collect();
    let all = WorldProgress {
        discovered: world().zones.keys().cloned().collect(),
        waypoints: world().zones.keys().cloned().collect(),
        ..Default::default()
    };
    for level in (1..=50).step_by(7) {
        who.push((
            format!("level {level}"),
            (at_level("Ada", level), all.clone()),
        ));
    }
    for (name, who) in &who {
        let k = known(who);
        let mut fits = BTreeSet::new();
        for z in &k.zones {
            let def = world().zone(&z.id).unwrap();
            if balance().zone_levels[&z.id] <= k.level && !def.enemy_spawners().is_empty() {
                fits.extend(loot.biomes[def.biome.id()].table.iter().map(|(d, _)| *d));
            }
        }
        // (Nothing of their level yet: the first biome's.)
        if fits.is_empty() {
            fits.extend(loot.biomes["ruins"].table.iter().map(|(d, _)| *d));
        }
        for day in DAY..DAY + 400 {
            let c = rolled(&k, day);
            for c in c.daily.iter().chain(&c.weekly).flat_map(|s| &s.list) {
                let (d, item) = (c.material.0, item_def(c.material.0).unwrap().name);
                assert!(!spoils.contains(&d), "{name}, day {day}: {item}");
                assert!(fits.contains(&d), "{name}, day {day}: {item}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Opening, the same for friends
// ---------------------------------------------------------------------------------------------

#[test]
fn the_first_hour_has_none_and_who_has_some_keeps_them() {
    let mut ch = CharChallenges::default();
    assert!(!may_open(&ch, 1) && !may_open(&ch, OPENS_AT_COMBAT - 1));
    assert!(may_open(&ch, OPENS_AT_COMBAT));
    assert!(NOT_OPEN.contains(&format!("Combat {OPENS_AT_COMBAT}")));
    // A character of an older build, below that level, with sets already.
    ch.daily.push(Set {
        when: DAY,
        list: Vec::new(),
    });
    assert!(may_open(&ch, 1));
}

#[test]
fn they_open_at_three_zones_with_foes() {
    let c = Character::new("Nia");
    let some = |z: &[&str]| Known::of(&c, &progress(z.iter().map(|s| s.to_string())), world());
    let mut ch = CharChallenges::default();
    for zones in [
        &["hub"][..],
        &["hub", "mossgate_walk", "rootwound"],
        // (A friend took them far down: nothing there suits them.)
        &[
            "hub",
            "mossgate_walk",
            "rootwound",
            "bell_deeps",
            "tidelocks",
        ],
    ] {
        assert!(!some(zones).open(), "{zones:?}");
        assert!(!see(&mut ch, &some(zones), DAY));
        assert_eq!(ch, CharChallenges::default());
        assert!(view(&ch, &AcctChallenges::default(), 1, 86_400 * u64::from(DAY)).is_empty());
    }
    let k = some(&["hub", "mossgate_walk", "rootwound", "sunken_belfry"]);
    assert!(see(&mut ch, &k, DAY));
    assert!(!stale(&ch, DAY));
    assert!(!see(&mut ch, &k, DAY), "nothing to do the second time");
}

/// Combat stops at 50 and the zones go on past it: up there nothing is too far, below it the
/// rule of eight levels stays. With a made-up zone of level 66, a boss in it.
#[test]
fn nothing_is_too_far_at_the_top_level() {
    assert_eq!(crate::logic::stats::MAX_LEVEL, 50);
    assert!(pool::suits(66, 50) && pool::suits(57, 49) && pool::suits(9, 1));
    assert!(!pool::suits(58, 49) && !pool::suits(66, 49) && !pool::suits(10, 1));
    let mut w = world().clone();
    let mut deep = w.zones["shardcrown_arena"].clone();
    (deep.id, deep.name) = ("deepest".into(), "Deepest".into());
    for z in w.zones.values_mut() {
        for e in &mut z.exits {
            if e.target_zone == "shardcrown_arena" {
                e.target_zone = "deepest".into();
            }
        }
    }
    w.zones.remove("shardcrown_arena");
    w.zones.insert(deep.id.clone(), deep);
    let known = |level: u16, beaten: bool| {
        let (mut c, _) = finished();
        c.skills = at_level("Fay", level).skills;
        if !beaten {
            c.bosses_defeated.clear();
        }
        let p = progress(w.zones.keys().cloned());
        Known::with_levels(&c, &p, &w, |z| match z {
            "deepest" => 66,
            z => balance().zone_level(z),
        })
    };
    let deepest = |k: &Known| k.zones.iter().any(|z| z.id == "deepest" && z.level == 66);
    let boss = |k: &Known| k.bosses.contains(&"colossus".to_owned());
    let top = known(50, true);
    assert!(deepest(&top) && boss(&top));
    assert!(deepest(&known(50, false)) && !boss(&known(50, false)));
    for level in [42, 49] {
        let k = known(level, true);
        assert_eq!(k.level, level);
        assert!(!deepest(&k) && !boss(&k), "{level}");
    }
}

/// Acts 6 and 7 lie above Combat 50 altogether (59 to 66, 67 to 74). For the finished character their
/// zones, foes, nodes and bosses are in the pool like all others, and come up.
#[test]
fn the_plumbless_and_the_eaves_are_in_the_pool() {
    in_the_pool("dusk", "counterpoise");
    in_the_pool("eaves", "caretaker");
}

fn in_the_pool(biome: &str, boss: &str) {
    let who = finished();
    let k = known(&who);
    let act: Vec<&ZoneDef> = (world().zones.values())
        .filter(|z| z.biome.id() == biome)
        .collect();
    assert!(act.len() >= 7, "{}", act.len());
    let mut foes = BTreeSet::new();
    for z in &act {
        let level = balance().zone_level(&z.id);
        assert!(level > 58, "{}: {level}", z.id);
        let here = k.zones.iter().find(|x| x.id == z.id);
        foes.extend(here.unwrap_or_else(|| panic!("{}", z.id)).foes.keys());
    }
    assert!(foes.len() >= 5, "{foes:?}");
    assert!(k.bosses.contains(&boss.to_owned()));
    let mut seen = BTreeSet::new();
    for day in DAY..DAY + 4000 {
        let c = rolled(&k, day);
        let sets = c.daily.iter().chain(&c.weekly);
        seen.extend(sets.flat_map(|s| &s.list).map(|c| c.goal.key()));
    }
    assert!(seen.contains(&format!("boss/{boss}")) && seen.contains(&format!("band/{biome}")));
    for z in &act {
        let far = !z.enemy_spawners().iter().any(|(e, _)| Judge::boss(&e.kind));
        assert!(
            !far || seen.contains(&format!("reach/{}", z.id)),
            "{}",
            z.id
        );
    }
    for f in foes {
        let spawners: u32 = k.zones.iter().filter_map(|z| z.foes.get(f)).sum();
        assert!(spawners < 2 || seen.contains(&format!("kind/{f}")), "{f}");
    }
    // One level below the top the rule of eight levels still keeps it out.
    let mut c = who.0.clone();
    c.skills = at_level("Fay", 49).skills;
    let k = Known::of(&c, &who.1, world());
    assert!(k.zones.iter().all(|z| z.biome != biome));
}

/// Places a friend took someone to count once they can get there alone.
#[test]
fn only_places_one_can_get_to_alone_count() {
    let has = |(c, p): &(Character, WorldProgress), z: &str| {
        Known::of(c, p, world()).zones.iter().any(|x| x.id == z)
    };
    let mut who = carried();
    assert!(has(&who, "glimmer_hall"));
    assert!(has(&who, "shardcrown_arena"), "up to the boss");
    assert!(!has(&who, "slag_galleries"));
    // The waypoint next door, or the boss that stood in the way.
    let mut lit = who.clone();
    lit.1.unlock_waypoint("cinder_gate");
    assert!(has(&lit, "slag_galleries"));
    who.0.bosses_defeated.insert("colossus".into());
    assert!(has(&who, "slag_galleries"));
    // The old lift opens from below only.
    let mut lift = carried();
    lift.0.skills = at_level("Cal", 50).skills;
    lift.1
        .discovered
        .extend(["cinder_lift".into(), "gale_stair".into()]);
    assert!(!has(&lift, "cinder_lift") && !has(&lift, "gale_stair"));
    lift.1.unlock_waypoint("cinder_lift");
    assert!(has(&lift, "cinder_lift") && has(&lift, "gale_stair"));
    // Near in steps, far on foot: "nearest places" goes by the second.
    let k = known(&finished());
    let zone = |id: &str| k.zones.iter().find(|z| z.id == id).unwrap();
    assert_eq!(zone("cinder_lift").hops, 1);
    assert!(zone("cinder_lift").way > zone("crucible_hall").way);
}

/// With every boss beaten the walk goes everywhere, and only the lift is shut from town. (So a
/// new gate that shuts something off is noticed here.)
#[test]
fn the_walk_goes_everywhere_but_through_the_lift() {
    let all = walk::from(["hub"], world(), |_| true);
    let everything: Vec<&str> = world().zones.keys().map(String::as_str).collect();
    assert_eq!(all.keys().copied().collect::<Vec<_>>(), everything);
    let graph = |id: &str| {
        known(&finished())
            .zones
            .iter()
            .find(|z| z.id == id)
            .unwrap()
            .hops
    };
    let longer: Vec<_> = everything.iter().filter(|z| all[**z] > graph(z)).collect();
    assert!(longer.contains(&&"cinder_lift"), "{longer:?}");
    assert!(!longer.contains(&&"cinder_gate"), "{longer:?}");
    // And a character who has beaten nobody gets as far as the first boss.
    let none = walk::from(["hub"], world(), |_| false);
    assert!(none.contains_key("shardcrown_arena") && !none.contains_key("cinder_gate"));
}

/// Four bounties before the week ends, taken up on the last day they are offered on: whatever the
/// boards of the days left hold (a gap where no hunt is open, too), enough can be done alone.
#[test]
fn four_bounties_are_always_there() {
    let mut offered = 0;
    let more = [("learning", learning()), ("carried", carried())];
    for (name, who) in everyone().iter().chain(&more) {
        let judge = Judge::new(who);
        offered += u32::from(known(who).board);
        for week in DAY / 7..DAY / 7 + 300 {
            let p = judge.problem(&Goal::Bounties { count: 4 }, true, week * 7 + 1);
            assert_eq!(p, None, "{name}, week {week}");
        }
    }
    assert_eq!(offered, 5);
    // Never out of town: the hunts are gaps, and none of this is open.
    let k = Known::of(
        &Character::new("Nia"),
        &progress(["hub".to_owned()]),
        world(),
    );
    assert!(!k.board && k.hunts.is_empty() && !k.open());
}

/// Which ordinary foes turn out elite is rolled anew each session: nothing is asked on their
/// account, only on that of the ones the level files place.
#[test]
fn elites_are_asked_for_only_where_they_are_placed() {
    let (c, p) = finished();
    let mut w = world().clone();
    let elites = |k: &Known| k.zones.iter().map(|z| z.elites).sum::<u32>();
    let asked = |k: &Known| {
        (DAY / 7..DAY / 7 + 400).any(|w| {
            let c = rolled(k, w * 7);
            list(&c.weekly, w)
                .iter()
                .any(|c| matches!(c.goal, Goal::Elites { .. }))
        })
    };
    let k = Known::of(&c, &p, &w);
    assert!(elites(&k) >= 2 && asked(&k));
    for o in w.zones.values_mut().flat_map(|z| &mut z.objects) {
        if let ObjKind::Enemy(e) = &mut o.kind {
            e.elite = false;
        }
    }
    let k = Known::of(&c, &p, &w);
    assert!(elites(&k) == 0 && !asked(&k));
    // One that rolled elite counts all the same.
    let mut c = one_goal(Goal::Elites { count: 1 });
    let mut kill = grub();
    kill.elite = true;
    assert_eq!(on_deed(&mut c, &Deed::Kill(kill), false, DAY).len(), 1);
}

/// The kinds are the Bounty Board's hunts of the places one can get to alone: a friend's way
/// past a boss puts a hunt on the board, but no challenge.
#[test]
fn kinds_go_by_the_boards_rule() {
    let who = carried();
    let k = known(&who);
    let posted = crate::logic::bounties::hunts(world(), &who.1.discovered);
    assert!(posted.contains_key("cinderpot") && !k.hunts.contains_key("cinderpot"));
    assert!(k.hunts.keys().all(|kind| posted.contains_key(kind)));
    let asked: BTreeSet<String> = (DAY..DAY + 2000)
        .flat_map(|d| rolled(&k, d).daily)
        .flat_map(|s| s.list)
        .filter_map(|c| match c.goal {
            Goal::Kind { kind, .. } => Some(kind),
            _ => None,
        })
        .collect();
    assert_eq!(asked, k.hunts.keys().cloned().collect());
}

/// Written tunes are for whoever can play one now.
#[test]
fn tunes_are_asked_of_who_has_an_instrument_and_a_sheet() {
    let offered = |c: &Character, weekly: bool| {
        let k = known(&(c.clone(), newcomer().1));
        (DAY / 7..DAY / 7 + 400).any(|w| {
            let c = rolled(&k, w * 7);
            let set = if weekly {
                list(&c.weekly, w)
            } else {
                list(&c.daily, w * 7)
            };
            set.iter().any(|c| matches!(c.goal, Goal::Tunes { .. }))
        })
    };
    let mut c = newcomer().0;
    assert!(!offered(&c, false) && !offered(&c, true));
    c.music.give(Instrument::Whistle);
    assert!(!offered(&c, false) && !offered(&c, true), "nothing to play");
    c.music.sheets.insert("a_tune_of_a_newer_game".into());
    assert!(!known(&(c.clone(), newcomer().1)).music);
    c.music.give_sheet("wick_trims_the_flame");
    assert!(offered(&c, false) && offered(&c, true));
    c.music.instruments.clear();
    assert!(
        !offered(&c, false) && !offered(&c, true),
        "nothing to play it on"
    );
    // Drumming on the keys gets through a sheet in seconds. Nobody plays at twice the pace.
    for t in tunes::tunes() {
        assert!(in_tempo(t.secs() * 0.8, t.secs()));
        assert!(!in_tempo(t.len() as f64 / 20.0, t.secs()), "{}", t.id);
    }
}

/// Alone in the tutorial no world event starts: none is asked for.
#[test]
fn no_events_are_asked_for_during_the_tutorial() {
    let offered = |k: &Known| {
        (DAY / 7..DAY / 7 + 400).any(|w| {
            let c = rolled(k, w * 7);
            let mut of = list(&c.weekly, w).iter();
            of.any(|c| matches!(c.goal, Goal::Events { .. }))
        })
    };
    assert!(known(&newcomer()).events && offered(&known(&newcomer())));
    assert!(!known(&learning()).events && !offered(&known(&learning())));
}

/// Everybody agrees on the ranking, in this build and the next.
#[test]
fn the_ranking_is_pinned() {
    assert_eq!(rank(false, 20_600, 0, "kind"), RANK_PIN.0);
    assert_eq!(rank(true, 2_942, 2, "craft/anvilwork"), RANK_PIN.1);
}
const RANK_PIN: (u64, u64) = (13955108657959890298, 10140914551855363301);

#[test]
fn friends_who_can_do_the_same_get_the_same() {
    let (a, p) = finished();
    let mut b = a.clone();
    b.name = "Ben".into();
    b.coins += 1000;
    b.kit.learn("moonhook");
    let (ka, kb) = (Known::of(&a, &p, world()), Known::of(&b, &p, world()));
    for day in DAY..DAY + 60 {
        assert_eq!(rolled(&ka, day), rolled(&kb, day));
    }
    // One of them hasn't been to one place: most of it is still the same.
    let mut less = p.clone();
    less.discovered.remove("wreckers_row");
    let kc = Known::of(&b, &less, world());
    let (mut same, mut all) = (0, 0);
    for day in DAY..DAY + 200 {
        let (x, y) = (rolled(&ka, day), rolled(&kc, day));
        for (x, y) in list(&x.daily, day).iter().zip(list(&y.daily, day)) {
            all += 1;
            same += u32::from(x.goal.key() == y.goal.key());
        }
    }
    assert!(same * 100 >= all * 85, "{same} of {all}");
}

/// Learning more, levelling up or losing a weapon changes nothing in a set that was rolled.
#[test]
fn a_set_stays_as_it_was_rolled() {
    let mut c = rolled(&known(&newcomer()), DAY);
    let before = c.clone();
    assert!(!see(&mut c, &known(&finished()), DAY));
    assert_eq!(c, before);
}

// ---------------------------------------------------------------------------------------------
// Counting
// ---------------------------------------------------------------------------------------------

fn one_goal(goal: Goal) -> CharChallenges {
    CharChallenges {
        daily: vec![Set {
            when: DAY,
            list: vec![Challenge::new(0, goal, (953, 1))],
        }],
        weekly: Vec::new(),
    }
}

fn grub() -> Kill {
    Kill {
        kind: "shellgrub".into(),
        biome: "ruins".into(),
        mine: true,
        ..Default::default()
    }
}

/// Sends deeds until something finishes; how many it took.
fn until_done(c: &mut CharChallenges, d: &Deed) -> Option<u32> {
    (1..=50).find(|_| !on_deed(c, d, false, DAY).is_empty())
}

#[test]
fn each_goal_counts_its_own_deeds() {
    let kill = |f: &dyn Fn(&mut Kill)| {
        let mut k = grub();
        f(&mut k);
        Deed::Kill(k)
    };
    let zone = |id: &str| Deed::Zone {
        id: id.into(),
        below: id != "hub",
    };
    let ally = kill(&|k| k.mine = false);
    let summoned = kill(&|k| {
        *k = Kill {
            summoned: true,
            elite: true,
            boss: true,
            by_ability: true,
            styles: vec!["fangwork".into()],
            ..k.clone()
        }
    });
    let bow = kill(&|k| k.styles = vec!["quickstring".into(), "fangwork".into()]);
    let gather = |s: &str| Deed::Gather {
        skill: s.into(),
        count: 1,
    };
    let craft = |s: &str| Deed::Craft {
        skill: s.into(),
        count: 1,
    };
    let trial = |t: &str, featured: bool| Deed::Trial {
        trial: t.into(),
        began: DAY,
        // (`one_goal`'s set is `DAY`'s.)
        featured: featured.then_some(DAY),
    };
    let s = |x: &str| x.to_owned();
    // (goal, what counts, what doesn't)
    let cases: Vec<(Goal, Vec<Deed>, Vec<Deed>)> = vec![
        (
            Goal::Kind {
                kind: s("shellgrub"),
                count: 2,
            },
            vec![kill(&|_| ()), ally.clone()],
            vec![
                summoned.clone(),
                kill(&|k| k.kind = s("driplurk")),
                Deed::Hurt,
            ],
        ),
        (
            Goal::Band {
                biome: s("ruins"),
                count: 2,
            },
            vec![ally.clone()],
            vec![summoned.clone(), kill(&|k| k.biome = s("tide"))],
        ),
        (
            Goal::Elites { count: 2 },
            vec![kill(&|k| (k.elite, k.mine) = (true, false))],
            vec![summoned.clone(), ally.clone()],
        ),
        (
            Goal::Boss {
                kind: s("shellgrub"),
            },
            vec![kill(&|k| (k.boss, k.mine) = (true, false))],
            vec![summoned.clone(), kill(&|_| ())],
        ),
        (
            Goal::Style {
                skill: s("fangwork"),
                count: 2,
            },
            vec![bow.clone()],
            vec![summoned.clone(), kill(&|_| ()), Deed::AirHit],
        ),
        (
            Goal::Ability { count: 2 },
            vec![kill(&|k| k.by_ability = true)],
            vec![summoned.clone(), bow],
        ),
        (
            Goal::Air { count: 2 },
            vec![Deed::AirHit],
            vec![kill(&|_| ())],
        ),
        (
            Goal::Unhurt { count: 2 },
            vec![kill(&|_| ())],
            vec![summoned, ally, Deed::Hurt],
        ),
        (
            Goal::Reach {
                zone: s("rootwound"),
                name: s("Rootwound"),
            },
            vec![zone("rootwound")],
            vec![zone("hub")],
        ),
        (
            Goal::Gather {
                skill: s("angling"),
                count: 2,
            },
            vec![gather("angling")],
            vec![gather("delving"), craft("angling")],
        ),
        (
            Goal::Craft {
                skill: s("stillwork"),
                count: 2,
            },
            vec![craft("stillwork")],
            vec![craft("anvilwork")],
        ),
        (
            Goal::Trials { count: 2 },
            vec![trial("tethered_hall", false)],
            vec![Deed::Fathom],
        ),
        (
            Goal::Trial {
                trial: s("tethered_hall"),
            },
            vec![trial("tethered_hall", false)],
            vec![trial("twinlock_vault", true)],
        ),
        (
            Goal::Featured,
            vec![trial("twinlock_vault", true)],
            vec![trial("twinlock_vault", false)],
        ),
        (
            Goal::Fathoms { count: 2 },
            vec![Deed::Fathom],
            vec![Deed::Event],
        ),
        (
            Goal::Events { count: 2 },
            vec![Deed::Event],
            vec![Deed::Bounty],
        ),
        (
            Goal::Bounties { count: 2 },
            vec![Deed::Bounty],
            vec![Deed::Event],
        ),
        (
            Goal::Tunes { count: 2 },
            vec![Deed::Tune],
            vec![Deed::Bounty, Deed::Event],
        ),
    ];
    for (goal, yes, no) in cases {
        for d in &no {
            let mut c = one_goal(goal.clone());
            assert_eq!(until_done(&mut c, d), None, "{goal:?} counted {d:?}");
            assert_eq!(c.daily[0].list[0].progress, 0, "{goal:?} counted {d:?}");
        }
        for d in &yes {
            let mut c = one_goal(goal.clone());
            assert!(wants(&c, DAY, |g| *g == goal));
            assert_eq!(until_done(&mut c, d), Some(goal.count()), "{goal:?} {d:?}");
            assert!(!wants(&c, DAY, |_| true));
            // Done is said once.
            assert_eq!(until_done(&mut c, d), None);
        }
    }
    // Different zones, Lanternrest left out.
    let mut c = one_goal(Goal::Visit { count: 2 });
    for z in ["hub", "rootwound", "rootwound", "hub"] {
        assert!(on_deed(&mut c, &zone(z), false, DAY).is_empty(), "{z}");
    }
    assert_eq!(on_deed(&mut c, &zone("tidelocks"), false, DAY).len(), 1);
}

#[test]
fn a_hit_starts_only_the_run_over() {
    let mut c = one_goal(Goal::Unhurt { count: 3 });
    let kill = Deed::Kill(grub());
    let at = |c: &CharChallenges| (c.daily[0].list[0].progress, c.daily[0].list[0].run);
    for _ in 0..2 {
        assert!(on_deed(&mut c, &kill, false, DAY).is_empty());
    }
    on_deed(&mut c, &Deed::Hurt, false, DAY);
    assert_eq!(at(&c), (2, 0), "the best run stays");
    on_deed(&mut c, &kill, true, DAY);
    assert_eq!(at(&c), (2, 1));
    on_deed(&mut c, &kill, true, DAY);
    assert_eq!(at(&c), (2, 2));
    assert_eq!(on_deed(&mut c, &kill, true, DAY).len(), 1);
}

#[test]
fn half_of_it_in_company_pays_half_again() {
    let kill = Deed::Kill(grub());
    for (with, friends) in [(0, false), (1, false), (2, true), (4, true)] {
        let mut c = one_goal(Goal::Kind {
            kind: "shellgrub".into(),
            count: 4,
        });
        let mut done = Vec::new();
        for i in 0..4 {
            done.extend(on_deed(&mut c, &kill, i < with, DAY));
        }
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].friends, friends, "{with} of 4");
        let (mut a, mut me) = (Account::default(), Character::new("Ada"));
        let p = pay(&mut a, &mut me, &done[0]).unwrap();
        assert_eq!(p.glints, if friends { 15 } else { 10 });
        assert_eq!(a.challenges.glints, p.glints);
    }
    assert_eq!((glints(true, false), glints(true, true)), (30, 45));
}

/// The hook for rare foes with names, with one made up.
#[test]
fn a_named_foe_goes_the_whole_way() {
    let old = Named {
        id: "old_grudge",
        name: "Old Grudge",
        zones: &["rootwound"],
    };
    let mut k = known(&finished());
    k.named.push(old);
    let goal = Goal::Named { id: old.id.into() };
    assert_eq!(k.places(&goal), ["Rootwound Terrace"]);
    let day = (DAY..DAY + 200).find(|d| {
        let c = rolled(&k, *d);
        list(&c.daily, *d).iter().any(|c| c.goal == goal)
    });
    let day = day.expect("never offered");
    let mut c = rolled(&k, day);
    let other = Deed::Named {
        id: "nobody".into(),
    };
    assert!(on_deed(&mut c, &other, false, day).is_empty());
    let done = on_deed(&mut c, &Deed::Named { id: old.id.into() }, false, day);
    assert!(done.iter().any(|d| d.goal == goal), "{done:?}");
    assert!((DAY..DAY + 700).step_by(7).any(|d| {
        let c = rolled(&k, d);
        list(&c.weekly, d / 7).iter().any(|c| c.goal == goal)
    }));
    // The real list: zones that exist, ids once.
    let ids: BTreeSet<&str> = NAMED.iter().map(|n| n.id).collect();
    assert_eq!(ids.len(), NAMED.len());
    for z in NAMED.iter().flat_map(|n| n.zones) {
        assert!(world().zone(z).is_some(), "{z}");
    }
    // Every mini-boss, by its name, where it lives.
    for d in crate::logic::minis::mini_kinds() {
        let n = NAMED.iter().find(|n| n.id == d.key);
        let n = n.unwrap_or_else(|| panic!("{} is missing", d.key));
        assert!(n.name.eq_ignore_ascii_case(&d.name), "{}", d.key);
        let z = world().zone(n.zones[0]).unwrap();
        let sleeps = z.miniboss.as_ref().is_some_and(|m| m.0 == d.key);
        let stands = z
            .objects
            .iter()
            .any(|o| matches!(&o.kind, ObjKind::Enemy(e) if e.kind == d.key));
        assert!(sleeps || stands, "{} isn't in {}", d.key, z.id);
    }
    assert_eq!(NAMED.len(), crate::logic::minis::mini_kinds().count());
    // One far above a character isn't asked for.
    let mut c = finished();
    let asked = |c: &_, id: &str| known(c).named.iter().any(|n| n.id == id);
    assert!(asked(&c, "deadweight") && asked(&c, "tollbar"));
    c.0 = at_level("Ada", 6);
    assert!(asked(&c, "tollbar") && asked(&c, "clapper") && !asked(&c, "siphon"));
}

// ---------------------------------------------------------------------------------------------
// Days, weeks and clocks
// ---------------------------------------------------------------------------------------------

/// Moves a challenge on by `n` without a deed.
fn begin(sets: &mut [Set], when: u32, index: usize, n: u32) {
    let s = sets.iter_mut().find(|s| s.when == when).unwrap();
    s.list[index].progress = n;
}

/// The deed that moves `g`, of a set of day or week `when`, on `day`.
fn deed_for(g: &Goal, when: u32, day: u32) -> Deed {
    let mut k = grub();
    let s = String::clone;
    match g {
        Goal::Kind { kind, .. } => k.kind = s(kind),
        Goal::Band { biome, .. } => k.biome = s(biome),
        Goal::Elites { .. } => k.elite = true,
        Goal::Boss { kind } => (k.kind, k.boss) = (s(kind), true),
        Goal::Style { skill, .. } => k.styles = vec![s(skill)],
        Goal::Ability { .. } => k.by_ability = true,
        Goal::Unhurt { .. } => {}
        Goal::Air { .. } => return Deed::AirHit,
        Goal::Visit { .. } => {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Deed::Zone {
                id: format!("z{n}"),
                below: true,
            };
        }
        Goal::Reach { zone, .. } => {
            return Deed::Zone {
                id: s(zone),
                below: true,
            };
        }
        Goal::Gather { skill, .. } => {
            return Deed::Gather {
                skill: s(skill),
                count: 1,
            };
        }
        Goal::Craft { skill, .. } => {
            return Deed::Craft {
                skill: s(skill),
                count: 1,
            };
        }
        Goal::Trials { .. } | Goal::Featured => {
            return Deed::Trial {
                trial: "twinlock_vault".into(),
                began: day,
                featured: Some(when),
            };
        }
        Goal::Trial { trial } => {
            return Deed::Trial {
                trial: s(trial),
                began: day,
                featured: None,
            };
        }
        Goal::Fathoms { .. } => return Deed::Fathom,
        Goal::Events { .. } => return Deed::Event,
        Goal::Bounties { .. } => return Deed::Bounty,
        Goal::Tunes { .. } => return Deed::Tune,
        Goal::Named { id } => return Deed::Named { id: s(id) },
    }
    Deed::Kill(k)
}

/// Plays every open challenge of `day` to its end; what that finished.
pub(crate) fn play_out(c: &mut CharChallenges, day: u32) -> Vec<Done> {
    let mut out = Vec::new();
    loop {
        let rows = view(c, &AcctChallenges::default(), 1, u64::from(day) * 86_400);
        let Some(r) = rows.iter().find(|r| !r.done) else {
            return out;
        };
        let sets = if r.weekly { &c.weekly } else { &c.daily };
        let open = list(sets, r.when).iter().find(|c| c.index == r.index);
        let d = deed_for(&open.unwrap().goal, r.when, day);
        out.extend(on_deed(c, &d, false, day));
    }
}

#[test]
fn a_begun_day_stays_open_until_the_next_one_ends() {
    let k = known(&finished());
    // (Two days of one week.)
    let day = DAY / 7 * 7 + 2;
    let mut c = rolled(&k, day);
    let goal = list(&c.daily, day)[0].goal.clone();
    begin(&mut c.daily, day, 0, 1);
    see(&mut c, &k, day + 1);
    let a = AcctChallenges::default();
    let noon = |d: u32| u64::from(d) * 86_400 + 43_200;
    let late: Vec<Row> = view(&c, &a, 50, noon(day + 1))
        .into_iter()
        .filter(|r| r.late)
        .collect();
    assert_eq!(late.len(), 1, "the begun one, not the two untouched");
    assert_eq!((late[0].when, late[0].index), (day, 0));
    assert_eq!(late[0].left, 43_200);
    // It is finished the day after and pays for its own day.
    begin(&mut c.daily, day, 0, goal.count().saturating_sub(1).max(1));
    if goal.count() > 1 {
        let done = on_deed(&mut c, &deed_for(&goal, day, day + 1), false, day + 1);
        assert!(
            done.iter()
                .any(|d| !d.weekly && (d.when, d.index) == (day, 0))
        );
    }
    // Two days on it is gone.
    begin(&mut c.daily, day, 0, 1);
    assert!(
        !view(&c, &a, 50, noon(day + 2))
            .iter()
            .any(|r| r.when == day)
    );
    see(&mut c, &k, day + 2);
    assert!(list(&c.daily, day).is_empty());
    assert_eq!(c.daily.len(), 2);
}

#[test]
fn an_untouched_one_does_not_start_the_day_after() {
    let mut c = one_goal(Goal::Air { count: 2 });
    assert!(on_deed(&mut c, &Deed::AirHit, false, DAY + 1).is_empty());
    assert_eq!(c.daily[0].list[0].progress, 0);
    on_deed(&mut c, &Deed::AirHit, false, DAY);
    assert_eq!(on_deed(&mut c, &Deed::AirHit, false, DAY + 1).len(), 1);
}

#[test]
fn a_begun_week_stays_open_through_the_first_day_of_the_next() {
    let k = known(&finished());
    let week = DAY / 7;
    let last = week * 7 + 6;
    let mut c = rolled(&k, last);
    begin(&mut c.weekly, week, 1, 1);
    let a = AcctChallenges::default();
    let late = |c: &CharChallenges, day: u32| {
        let rows = view(c, &a, 50, u64::from(day) * 86_400 + 60);
        rows.into_iter().filter(|r| r.weekly && r.late).count()
    };
    let open = |c: &CharChallenges| usize::from(list(&c.weekly, week)[1].goal.count() > 1);
    see(&mut c, &k, last + 1);
    assert_eq!(late(&c, last + 1), open(&c));
    assert_eq!(list(&c.weekly, week + 1).len(), 3);
    see(&mut c, &k, last + 2);
    assert_eq!(late(&c, last + 2), 0);
    // The week follows from the day.
    for day in [DAY, last, last + 1] {
        let secs = f64::from(day) * 86_400.0 + 5.0;
        assert_eq!(week_of_day(day), crate::logic::sounding::week_of(secs));
    }
}

/// A trial that crosses midnight counts for the day and week it began in, and the featured one
/// only for its own week.
#[test]
fn a_trial_counts_where_it_began() {
    let last = DAY / 7 * 7 + 6;
    let week = last / 7;
    let own = |goal: Goal, when: u32| Set {
        when,
        list: vec![Challenge::new(0, goal, (953, 1))],
    };
    let hall = Goal::Trial {
        trial: "tethered_hall".into(),
    };
    let fresh = CharChallenges {
        daily: vec![own(hall.clone(), last), own(hall, last + 1)],
        weekly: vec![own(Goal::Featured, week), own(Goal::Featured, week + 1)],
    };
    let run = |began: u32, featured: Option<u32>, day: u32| {
        let mut c = fresh.clone();
        let d = Deed::Trial {
            trial: "tethered_hall".into(),
            began,
            featured,
        };
        let done = on_deed(&mut c, &d, false, day);
        let done = done.iter().map(|d| (d.weekly, d.when));
        done.collect::<Vec<_>>()
    };
    // Rung in before midnight, cleared after it: the old week's, never the new one's.
    assert_eq!(
        run(last, Some(week), last + 1),
        [(false, last), (false, last + 1), (true, week)]
    );
    // Begun after midnight: nothing untouched of the day before starts now.
    assert_eq!(
        run(last + 1, Some(week + 1), last + 1),
        [(false, last + 1), (true, week + 1)]
    );
    assert_eq!(run(last + 1, None, last + 1), [(false, last + 1)]);
    // A run left standing for days is too late for its week.
    assert_eq!(run(last, Some(week), last + 2), []);
}

#[test]
fn a_clock_that_goes_back_and_forth_finds_the_same_sets() {
    let who = finished();
    let k = known(&who);
    let day = DAY / 7 * 7; // The first day of a week: both roll over.
    let mut c = rolled(&k, day);
    begin(&mut c.daily, day, 1, 1);
    begin(&mut c.weekly, day / 7, 0, 1);
    let (d, w) = (c.daily.clone(), c.weekly.clone());
    // (Something was learnt or lost in between: a roll would come out differently.)
    let less = known(&middling());
    for _ in 0..5 {
        see(&mut c, &less, day - 1);
        see(&mut c, &less, day);
        assert_eq!(list(&c.daily, day), list(&d, day));
        assert_eq!(list(&c.weekly, day / 7), list(&w, day / 7));
        see(&mut c, &less, day + 1);
        see(&mut c, &less, day);
        assert_eq!(list(&c.daily, day), list(&d, day));
    }
    assert!(c.daily.len() <= 3 && c.weekly.len() <= 3);
    // Deeds go to the day they happen on: tomorrow's set waits.
    see(&mut c, &less, day + 1);
    let tomorrow = list(&c.daily, day + 1).to_vec();
    play_out(&mut c, day);
    assert_eq!(list(&c.daily, day + 1), tomorrow);
}

// ---------------------------------------------------------------------------------------------
// Pay
// ---------------------------------------------------------------------------------------------

#[test]
fn a_slot_pays_one_character_of_the_account() {
    let k = known(&finished());
    let mut acct = Account::default();
    let (mut ada, mut bo) = (Character::new("Ada"), Character::new("Bo"));
    ada.challenges = rolled(&k, DAY);
    bo.challenges = rolled(&known(&newcomer()), DAY);
    let done = play_out(&mut ada.challenges, DAY);
    assert_eq!(done.len(), 6);
    assert_eq!(unpaid(&ada.challenges).len(), 6);
    for d in &done {
        pay(&mut acct, &mut ada, d).unwrap();
        let again = pay(&mut acct, &mut ada, d);
        assert_eq!(again, Err(AlreadyPaid { by: "Ada".into() }));
    }
    assert!(unpaid(&ada.challenges).is_empty());
    assert_eq!(acct.challenges.glints, 3 * 10 + 3 * 30);
    // The other one's slots say who had them, and pay nothing.
    let rows = view(&bo.challenges, &acct.challenges, 1, u64::from(DAY) * 86_400);
    assert_eq!(rows.len(), 6);
    assert!(
        rows.iter()
            .all(|r| r.paid_by.as_deref() == Some("Ada") && !r.done)
    );
    let coins = bo.coins;
    for d in play_out(&mut bo.challenges, DAY) {
        assert!(pay(&mut acct, &mut bo, &d).is_err());
    }
    assert_eq!((bo.coins, acct.challenges.glints), (coins, 120));
    // The next day is theirs.
    see(&mut bo.challenges, &k, DAY + 1);
    let next = play_out(&mut bo.challenges, DAY + 1);
    assert!(next.iter().filter(|d| !d.weekly).count() == 3);
    assert!(
        next.iter()
            .all(|d| pay(&mut acct, &mut bo, d).is_ok() || d.weekly)
    );
}

/// A character nobody played for weeks: the ledger has forgotten its slots by then, it hasn't.
#[test]
fn a_parked_character_is_not_paid_again() {
    let k = known(&finished());
    let mut acct = Account::default();
    let (mut ada, mut bo) = (Character::new("Ada"), Character::new("Bo"));
    ada.challenges = rolled(&k, DAY);
    bo.challenges = rolled(&k, DAY);
    for d in play_out(&mut ada.challenges, DAY) {
        pay(&mut acct, &mut ada, &d).unwrap();
    }
    // Refused is settled too.
    for d in play_out(&mut bo.challenges, DAY) {
        pay(&mut acct, &mut bo, &d).unwrap_err();
    }
    for day in DAY + 1..DAY + 300 {
        for index in 0..3 {
            for (weekly, when) in [(false, day), (true, day / 7)] {
                acct.challenges.note(weekly, when, index, "Cy");
            }
        }
    }
    assert_eq!(acct.challenges.paid_by(false, DAY, 0), None, "forgotten");
    assert_eq!(acct.challenges.paid_by(true, DAY / 7, 0), None);
    for c in [&ada, &bo] {
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(unpaid(&back.challenges), [], "{}", c.name);
    }
}

/// Finished while the account couldn't be written: it waits, however many days go by.
#[test]
fn what_is_owed_waits_for_its_pay() {
    let k = known(&finished());
    let (mut acct, mut ada) = (Account::default(), Character::new("Ada"));
    ada.challenges = rolled(&k, DAY);
    let owed = play_out(&mut ada.challenges, DAY);
    assert_eq!(owed.len(), 6);
    let row = &view(
        &ada.challenges,
        &acct.challenges,
        1,
        u64::from(DAY) * 86_400,
    )[0];
    assert!(row.done && row.owed);
    for day in DAY + 1..DAY + 40 {
        see(&mut ada.challenges, &k, day);
        ada = Character::from_json(&ada.to_json()).unwrap();
        let rows = view(
            &ada.challenges,
            &acct.challenges,
            1,
            u64::from(day) * 86_400,
        );
        assert!(
            rows.iter().all(|r| !r.done),
            "the page has only what is open"
        );
        // Days without anything owed are forgotten as before.
        assert!(ada.challenges.daily.len() <= 4 && ada.challenges.weekly.len() <= 4);
    }
    assert_eq!(unpaid(&ada.challenges), owed);
    for d in &owed {
        pay(&mut acct, &mut ada, d).unwrap();
    }
    assert_eq!(acct.challenges.glints, 120);
    see(&mut ada.challenges, &k, DAY + 40);
    assert!(list(&ada.challenges.daily, DAY).is_empty());
    // Bounded: the oldest goes first, what is open now never.
    let mut c = CharChallenges::default();
    for day in DAY..DAY + 60 {
        see(&mut c, &k, day);
        play_out(&mut c, day);
        assert!(c.daily.len() <= SETS_KEPT && c.weekly.len() <= SETS_KEPT);
        assert_eq!(list(&c.daily, day).len(), 3);
        assert_eq!(list(&c.weekly, day / 7).len(), 3);
    }
    assert_eq!(c.daily.len(), SETS_KEPT);
    assert_eq!(c.daily[0].when, DAY + 60 - SETS_KEPT as u32);
}

/// The figures in docs/CHALLENGES.md.
#[test]
fn the_pay_is_what_the_docs_say() {
    for (level, daily, weekly) in [(1, 23, 58), (25, 157, 394)] {
        assert_eq!((coins(false, level), coins(true, level)), (daily, weekly));
    }
}

#[test]
fn a_full_bag_loses_nothing() {
    let filler = |i: usize| Item::new([101, 102, 103][i % 3], 1);
    let done = Done {
        weekly: true,
        when: 5,
        index: 0,
        goal: Goal::Featured,
        friends: false,
        material: (953, 3),
    };
    let (mut a, mut c) = (Account::default(), Character::new("Ada"));
    while c.bag.add(filler(0)).is_ok() {}
    let p = pay(&mut a, &mut c, &done).unwrap();
    assert_eq!((p.went, a.stash.count_of(953)), (Paid::Stash, 3));
    let plain = p.coins;
    assert_eq!(plain, coins(true, c.combat_level()));
    a.stash = Default::default();
    a.sanitize();
    while a.stash.add(filler(1)).is_ok() {}
    let had = c.coins;
    let next = Done { when: 6, ..done };
    let p = pay(&mut a, &mut c, &next).unwrap();
    assert_eq!(p.went, Paid::Coins);
    assert!(p.coins > plain);
    assert_eq!(c.coins, had + p.coins);
}

// ---------------------------------------------------------------------------------------------
// Saves
// ---------------------------------------------------------------------------------------------

#[test]
fn what_a_newer_game_wrote_is_left_out_and_its_slot_filled() {
    let who = finished();
    let k = known(&who);
    let mut c = who.0.clone();
    c.challenges = rolled(&k, DAY);
    begin(&mut c.challenges.daily, DAY, 0, 1);
    let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
    let ch = &mut v["character"]["challenges"];
    ch["daily"][0]["list"][1]["goal"] = serde_json::json!({"Juggle": {"count": 3}});
    ch["daily"][0]["list"][2]["goal"] =
        serde_json::json!({"Kind": {"kind": "moonwhale", "count": 3}});
    ch["weekly"][0]["future"] = serde_json::json!([1, 2]);
    ch["hourly"] = serde_json::json!({});
    let mut back = Character::from_json(&v.to_string()).unwrap();
    assert_eq!(list(&back.challenges.daily, DAY).len(), 1);
    assert_eq!(back.challenges.weekly, c.challenges.weekly);
    assert!(stale(&back.challenges, DAY));
    assert!(see(&mut back.challenges, &k, DAY));
    let day = list(&back.challenges.daily, DAY);
    assert_eq!(day.iter().map(|c| c.index).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(
        day[0],
        list(&c.challenges.daily, DAY)[0],
        "the rest is as it was"
    );
    // Nor can anyone go to a zone that isn't there. (Every one that is has a level.)
    let reach = |zone: &str| Goal::Reach {
        zone: zone.into(),
        name: "Somewhere".into(),
    };
    for (goal, stays) in [(reach("moon_pier"), 0), (reach("rootwound"), 1)] {
        c.challenges = one_goal(goal);
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(list(&back.challenges.daily, DAY).len(), stays);
    }
    for z in world().zones.keys() {
        assert!(balance().zone_levels.contains_key(z), "{z} has no level");
    }
    // Nonsense for the whole field is an empty field, not a lost character.
    for x in [
        serde_json::json!("?"),
        serde_json::json!([1]),
        serde_json::json!(null),
    ] {
        v["character"]["challenges"] = x;
        let c = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(c.challenges, CharChallenges::default());
    }
}

#[test]
fn what_is_loaded_is_bounded() {
    let one = serde_json::json!({"index": 0, "goal": {"Air": {"count": 5}}, "progress": 900,
        "with_friends": 901, "run": 77, "seen": vec!["z"; 500], "material": [953, 9999]});
    let mut far = one.clone();
    far["index"] = serde_json::json!(9);
    let mut huge = one.clone();
    huge["goal"]["Air"]["count"] = serde_json::json!(4_000_000);
    let set = serde_json::json!({"when": 1, "list": [one, one, far, huge]});
    let v = serde_json::json!({"daily": vec![set; 50], "weekly": 3});
    let c: CharChallenges = serde_json::from_value(v).unwrap();
    assert_eq!((c.daily.len(), c.weekly.len()), (SETS_KEPT, 0));
    assert_eq!(c.daily[0].list.len(), 1);
    let x = &c.daily[0].list[0];
    assert_eq!((x.progress, x.with_friends, x.run), (5, 5, 5));
    assert_eq!((x.seen.len(), x.material.1), (5, 3));
    let paid: Vec<_> = (0..500)
        .map(|i| serde_json::json!({"when": i, "index": 0, "by": "Ada"}))
        .collect();
    let v = serde_json::json!({"glints": 1e15 as u64, "daily": paid, "weekly": paid});
    let a: AcctChallenges = serde_json::from_value(v).unwrap();
    assert_eq!(a.glints, MAX_GLINTS);
    assert_eq!((a.daily.len(), a.weekly.len()), (DAILY_KEPT, WEEKLY_KEPT));
    assert_eq!(a.paid_by(false, 499, 0), Some("Ada"), "the latest are kept");
}

// ---------------------------------------------------------------------------------------------
// The shop
// ---------------------------------------------------------------------------------------------

#[test]
fn the_shop_sells_everything_once_all_or_nothing() {
    let (mut a, mut c) = (Account::default(), Character::new("Ada"));
    let all = shop::all();
    for key in [
        "dye/tallowlight",
        "dye/wickblue",
        "dye/lampblack_rose",
        "title/day_keeper",
        "title/wick_trimmer",
        "title/the_everlit",
    ] {
        assert!(all.iter().any(|p| p.key == key), "{key}");
    }
    let keys: BTreeSet<&String> = all.iter().map(|p| &p.key).collect();
    assert_eq!(keys.len(), all.len());
    for p in &all {
        assert!((50..=200).contains(&p.price), "{p:?}");
        assert!(!p.name.contains('_'), "{p:?} has no name");
        // One glint short: nothing happens.
        let week = 7;
        let cost = shop::price(p, week);
        a.challenges.glints = cost - 1;
        let before = (a.clone(), c.clone());
        let r = shop::buy(&mut a, &mut c, &p.key, week);
        assert_eq!(r, Err(BuyError::CantAfford(cost)));
        assert_eq!((&a, &c), (&before.0, &before.1));
        a.challenges.glints = cost + 3;
        assert!(!shop::owned(&a, &c, p));
        assert_eq!(shop::buy(&mut a, &mut c, &p.key, week), Ok(cost));
        assert!(shop::owned(&a, &c, p));
        assert_eq!(a.challenges.glints, 3);
        a.challenges.glints = 1000;
        assert_eq!(
            shop::buy(&mut a, &mut c, &p.key, week),
            Err(BuyError::Owned)
        );
        assert_eq!(a.challenges.glints, 1000);
    }
    assert_eq!(
        shop::buy(&mut a, &mut c, "dye/crimson", 1),
        Err(BuyError::Unknown),
        "the merchant's"
    );
    // All of it is still there after saving and loading.
    let a = Account::from_json(&a.to_json()).unwrap();
    let c = Character::from_json(&c.to_json()).unwrap();
    assert!(all.iter().all(|p| shop::owned(&a, &c, p)));
}

/// The pieces that come with the art (cosmetics.json, furnishings.json). Until they are in, this
/// only says so; once the first is there, all have to be, at their price.
#[test]
fn the_shop_has_the_pieces_with_art() {
    let all = shop::all();
    let want = [
        ("Tally Lamp", 90),
        ("Glintworked", 120),
        ("Glintglass Brim", 150),
        ("Tallykeeper's Mantle", 180),
        ("Pocket Almanac", 100),
        ("Almanac Board", 90),
        ("Jar of Glints", 70),
    ];
    let has =
        |(name, price): &(&str, u32)| all.iter().any(|p| p.name == *name && p.price == *price);
    let missing: Vec<_> = want.iter().filter(|w| !has(w)).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn every_piece_is_the_deal_in_its_turn() {
    let all = shop::all();
    let n = all.len() as u32;
    let mut seen = BTreeSet::new();
    for week in 2_900..2_900 + n {
        let cheap: Vec<_> = all
            .iter()
            .filter(|p| shop::price(p, week) < p.price)
            .collect();
        assert_eq!(cheap.len(), 1, "one a week");
        assert_eq!(shop::price(cheap[0], week), cheap[0].price * 3 / 4);
        seen.insert(cheap[0].key.clone());
    }
    assert_eq!(seen.len(), all.len());
}

#[test]
fn the_featured_goal_names_the_weeks_trial() {
    let week = DAY / 7;
    let (k, m) = crate::logic::trials::featured(week);
    let t = title(&Goal::Featured, week);
    assert!(t.contains(k.name()) && t.contains(m.name()), "{t}");
}

/// Playing for a while on a server that thinks it is the year 2199 (or 1970) costs nothing here.
#[test]
fn a_server_with_a_wrong_clock_takes_nothing_away() {
    let k = known(&finished());
    for wrong in [83_900, 7, DAY + 30, DAY - 30] {
        let mut c = rolled(&k, DAY);
        for s in c.daily.iter_mut().chain(&mut c.weekly) {
            s.list[0].progress = 1;
        }
        let before = c.clone();
        for day in wrong..wrong + 20 {
            super::see(&mut c, &k, day, DAY);
            assert_eq!(list(&c.daily, day).len(), SLOTS);
            assert!(c.daily.len() <= SETS_KEPT && c.weekly.len() <= SETS_KEPT);
        }
        super::see(&mut c, &k, DAY, DAY);
        assert_eq!(list(&c.daily, DAY), list(&before.daily, DAY), "{wrong}");
        let week = week_of_day(DAY);
        assert_eq!(list(&c.weekly, week), list(&before.weekly, week), "{wrong}");
    }
}
