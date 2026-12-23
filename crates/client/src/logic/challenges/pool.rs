//! What a character can do now ([`Known`]) and the templates a set is picked from.
//!
//! **The same for everybody where it can be.** The date alone ranks the templates for a slot and,
//! inside a template, its options (rendezvous hashing: rank = hash of date, slot and a stable
//! id). A character takes the first that suits it, so two who can do the same get the same,
//! whatever their class or world, and learning one more place changes as little as possible.
//!
//! Foes, zones and nodes come from the level files, their levels from `balance.json`, weapon
//! styles from `skills.json`: a new biome, foe or weapon skill is in the pool by itself.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{
    Category, Challenge, Goal, NAMED, Named, OPENS_AT_ZONES, PAY, SLOTS, walk, week_of_day,
};
use crate::logic::balance::balance;
use crate::logic::bounties::{self, Hunts, hunts};
use crate::logic::character::Character;
use crate::logic::crafting::{Discover, recipes};
use crate::logic::enemy_ai::{enemy_def, kind_id};
use crate::logic::items::DefId;
use crate::logic::kit::kit;
use crate::logic::music::tunes;
use crate::logic::party::FAR_ABOVE;
use crate::logic::prof::data::ids as prof_ids;
use crate::logic::prof::prof;
use crate::logic::quests::quests;
use crate::logic::shop as pell;
use crate::logic::skills::skills;
use crate::logic::stats::MAX_LEVEL;
use crate::logic::trials::TrialKind;
use crate::logic::world::{WorldDef, WorldProgress};
use crate::logic::world_events::{PERIOD, ScheduleCfg, event_of_slot};
use crate::logic::zone::ObjKind;

/// A named foe's zone may be this many levels above the character.
const NAMED_ABOVE: u16 = 2;

/// Combat level the Sounding's rooms (level 50) are fair at.
pub const SOUNDING_LEVEL: u16 = 40;
/// Combat level a trial is fair at: a weapon that was used a little, the basics learned.
pub const TRIALS_LEVEL: u16 = 5;

/// Whether a zone of `zone` suits a character of Combat level `level`: at most [`FAR_ABOVE`]
/// above them. Nobody gets past [`MAX_LEVEL`], so there nothing is too far.
pub fn suits(zone: u16, level: u16) -> bool {
    level >= MAX_LEVEL || zone <= level + FAR_ABOVE
}

/// A zone the character knows, can get to alone, and that isn't far above them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KnownZone {
    pub id: String,
    pub name: String,
    pub level: u16,
    /// `Biome::id`.
    pub biome: String,
    /// The start zone.
    pub start: bool,
    /// Exits to go through from the start zone.
    pub hops: u32,
    /// The same on foot, without the ways that only open from the far side: how far it is for
    /// someone who starts in town.
    pub way: u32,
    /// Spawners per kind, placed elites too: no bosses, none that wait to be called up. (The
    /// fallen come back when someone rests, so they never run out.)
    pub foes: BTreeMap<String, u32>,
    /// Placed elites: spawners that are elite in every session. (Which others are is rolled anew
    /// each time: those count when they fall, but nothing is asked on their account.)
    pub elites: u32,
    /// Bosses that live here.
    pub bosses: Vec<String>,
    /// Nodes the character can gather from, per skill.
    pub nodes: BTreeMap<String, u32>,
    /// What those nodes always give.
    pub yields: BTreeSet<DefId>,
    /// The Sounding's well is here.
    pub sounding: bool,
}

/// What a character can do now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    /// Combat level.
    pub level: u16,
    pub zones: Vec<KnownZone>,
    /// The kinds that may be asked for: the Bounty Board's own rule ([`hunts`]), for `zones`.
    pub hunts: Hunts,
    /// The board's hunts can be done: at least half of those it can post for this character
    /// (who may have been to more places than they can get to alone) are in `hunts`.
    pub board: bool,
    /// Weapon skills with a weapon at hand: one owned, or a training one they can pay for.
    pub styles: Vec<String>,
    /// An ability that hurts foes is on the bar.
    pub ability: bool,
    /// Production skills with something to make at their level.
    pub crafts: Vec<String>,
    /// Bosses defeated before, in a zone of `zones`.
    pub bosses: Vec<String>,
    /// Named foes that turn up in a zone of `zones`.
    pub named: Vec<Named>,
    /// World events run around them when they play alone: not before the tutorial is done.
    pub events: bool,
    /// They own an instrument and the sheet of a written tune.
    pub music: bool,
}

impl Known {
    /// Reads it off the save and the level files. It walks every known zone's objects: not for
    /// every frame (see [`super::stale`]).
    pub fn of(c: &Character, p: &WorldProgress, w: &WorldDef) -> Self {
        Self::with_levels(c, p, w, |z| balance().zone_level(z))
    }

    /// [`Self::of`] with the zones' levels as `level_of` says.
    pub(super) fn with_levels(
        c: &Character,
        p: &WorldProgress,
        w: &WorldDef,
        level_of: impl Fn(&str) -> u16,
    ) -> Self {
        let level = c.combat_level();
        let hops = hops(w);
        let way = walk::from([w.start.as_str()], w, |_| true);
        let lit = p.waypoints.iter().map(String::as_str);
        let reach = walk::from(lit.chain([w.start.as_str()]), w, |boss| {
            c.bosses_defeated.contains(boss)
        });
        let zones: Vec<KnownZone> = w
            .zones
            .values()
            .filter(|z| z.start || p.discovered.contains(&z.id))
            .filter(|z| reach.contains_key(z.id.as_str()))
            .filter(|z| suits(level_of(&z.id), level))
            .map(|z| {
                let mut k = KnownZone {
                    id: z.id.clone(),
                    name: z.name.clone(),
                    level: level_of(&z.id),
                    biome: z.biome.id().to_owned(),
                    start: z.start,
                    hops: hops.get(z.id.as_str()).copied().unwrap_or(0),
                    way: way.get(z.id.as_str()).copied().unwrap_or(u32::MAX),
                    ..Default::default()
                };
                for o in &z.objects {
                    match &o.kind {
                        ObjKind::Enemy(e) if !e.summon => {
                            if kind_id(&e.kind).is_some_and(|id| enemy_def(id).is_boss()) {
                                k.bosses.push(e.kind.clone());
                            } else {
                                k.elites += u32::from(e.elite);
                                *k.foes.entry(e.kind.clone()).or_default() += 1;
                            }
                        }
                        ObjKind::Node { kind, .. } => {
                            if let Some(n) = prof().nodes.iter().find(|n| n.id == *kind)
                                && n.level <= c.skill_level(&n.skill)
                            {
                                *k.nodes.entry(n.skill.clone()).or_default() += 1;
                                k.yields.extend(n.r#yield.iter().map(|y| y.0));
                            }
                        }
                        ObjKind::Sounding => k.sounding = true,
                        _ => {}
                    }
                }
                k
            })
            .collect();
        let here = zones.iter().map(|z| z.id.clone()).collect();
        let hunts = hunts(w, &here);
        // (Without any hunt open, the board has a gap where one is due.)
        let posted = bounties::hunts(w, &p.discovered);
        let posted: Vec<_> = (balance().bounties.kill_kinds.iter())
            .filter(|k| posted.contains_key(*k))
            .collect();
        let fit = posted.iter().filter(|k| hunts.contains_key(**k)).count();
        let bosses = zones
            .iter()
            .flat_map(|z| &z.bosses)
            .filter(|b| c.bosses_defeated.contains(*b))
            .cloned()
            .collect();
        let named = NAMED.iter().filter(|n| n.known_in(&zones, level)).copied();
        Self {
            level,
            hunts,
            board: fit > 0 && fit * 2 >= posted.len(),
            styles: styles(c),
            ability: c
                .kit
                .bar
                .iter()
                .flatten()
                .any(|id| kit().ability(id).is_some_and(|a| a.kind.is_offensive())),
            crafts: crafts(c, &zones),
            bosses,
            named: named.collect(),
            events: !c.quests.onboarding(quests()),
            music: c.music.at_hand().is_some()
                && c.music.sheets.iter().any(|t| tunes::by_id(t).is_some()),
            zones,
        }
    }

    /// Challenges have opened: enough zones with foes are known.
    pub fn open(&self) -> bool {
        self.zones.iter().filter(|z| !z.foes.is_empty()).count() >= OPENS_AT_ZONES
    }

    /// Zones to go to: not the start, and no arena (its doors shut behind you).
    fn below(&self) -> impl Iterator<Item = &KnownZone> {
        self.zones
            .iter()
            .filter(|z| !z.start && z.bosses.is_empty())
    }

    /// How many of a kind there are, everywhere.
    fn spawners(&self, kind: &str) -> u32 {
        self.zones.iter().filter_map(|z| z.foes.get(kind)).sum()
    }

    fn sounding(&self) -> bool {
        self.level >= SOUNDING_LEVEL && self.zones.iter().any(|z| z.sounding)
    }

    /// Where a goal can be done, for the page: names of known zones, nearest first. Empty when
    /// it can be done anywhere (or the goal says where).
    pub fn places(&self, g: &Goal) -> Vec<&str> {
        let mut z: Vec<&KnownZone> = self
            .zones
            .iter()
            .filter(|z| match g {
                Goal::Kind { kind, .. } => z.foes.contains_key(kind),
                Goal::Band { biome, .. } => z.biome == *biome && !z.foes.is_empty(),
                Goal::Elites { .. } => z.elites > 0,
                Goal::Gather { skill, .. } => z.nodes.contains_key(skill),
                Goal::Fathoms { .. } => z.sounding,
                Goal::Boss { kind } => z.bosses.contains(kind),
                Goal::Named { id } => self
                    .named
                    .iter()
                    .any(|n| n.id == id && n.zones.contains(&z.id.as_str())),
                _ => false,
            })
            .collect();
        z.sort_by_key(|z| (z.way, z.level));
        z.into_iter().map(|z| z.name.as_str()).collect()
    }

    /// The biome whose materials suit the level: that of the hardest zone with foes that isn't
    /// above it.
    fn material_biome(&self) -> &str {
        self.zones
            .iter()
            .filter(|z| !z.foes.is_empty())
            .filter(|z| z.level <= self.level)
            .max_by_key(|z| z.level)
            .map_or("", |z| &z.biome)
    }
}

impl Named {
    /// In a known zone, and no harder than its level makes it: these are fights of their own.
    fn known_in(&self, zones: &[KnownZone], level: u16) -> bool {
        let mut here = zones.iter().filter(|z| self.zones.contains(&z.id.as_str()));
        here.any(|z| z.level.min(MAX_LEVEL) <= level + NAMED_ABOVE)
    }
}

/// Exits between the start zone and every other.
fn hops(w: &WorldDef) -> BTreeMap<&str, u32> {
    let mut out = BTreeMap::new();
    let mut q = VecDeque::from([(w.start.as_str(), 0)]);
    while let Some((id, n)) = q.pop_front() {
        if out.contains_key(id) {
            continue;
        }
        out.insert(id, n);
        if let Some(z) = w.zone(id) {
            q.extend(z.exits.iter().map(|e| (e.target_zone.as_str(), n + 1)));
        }
    }
    out
}

fn styles(c: &Character) -> Vec<String> {
    let owned = c.equipment.values().chain(c.bag.iter().map(|(_, i)| i));
    let usable = owned
        .filter(|i| c.can_equip(i).is_ok())
        .filter_map(|i| i.def()?.weapon_class());
    let training = pell::staples_for(c)
        .into_iter()
        .filter(|(i, price)| *price <= c.coins && i.def().is_some_and(|d| d.is_starter()))
        .filter_map(|(i, _)| i.def()?.weapon_class());
    let classes: Vec<_> = usable.chain(training).collect();
    skills()
        .skills
        .iter()
        .filter(|s| s.class.is_some_and(|k| classes.contains(&k)))
        .map(|s| s.id.clone())
        .collect()
}

/// Production skills with a recipe that is known from the start, open at their level, can be
/// made again and again, and needs only what Pell always sells and known nodes give (or what can
/// be made from that).
fn crafts(c: &Character, zones: &[KnownZone]) -> Vec<String> {
    let mut have: BTreeSet<DefId> = balance().shop.staples.iter().copied().collect();
    have.extend(zones.iter().flat_map(|z| &z.yields));
    let open: Vec<_> = recipes()
        .iter()
        .filter(|r| r.discover == Discover::Known && c.skill_level(&r.skill) >= r.level)
        .filter(|r| r.out.item.or(r.out.gear).or(r.out.feast).is_some())
        .collect();
    let mut can = BTreeSet::new();
    loop {
        let before = have.len();
        for r in &open {
            if r.inputs.iter().all(|(d, _)| have.contains(d)) {
                can.insert(r.skill.as_str());
                have.extend(r.out.item);
            }
        }
        if have.len() == before {
            break;
        }
    }
    prof_ids::PRODUCTION
        .into_iter()
        .filter(|s| can.contains(s))
        .map(str::to_owned)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Templates
// ---------------------------------------------------------------------------------------------

/// A count at Combat level 0 and at 50, straight in between.
#[derive(Clone, Copy)]
struct Span(u32, u32);

impl Span {
    fn at(self, level: u16) -> u32 {
        self.0 + (self.1 - self.0) * u32::from(level.min(50)) / 50
    }
}

/// What a template is asked with.
struct Ask<'a> {
    known: &'a Known,
    weekly: bool,
    day: u32,
}

impl Ask<'_> {
    fn n(&self, day: Span, week: Span) -> u32 {
        (if self.weekly { week } else { day }).at(self.known.level)
    }

    /// Whole days left in the week after this one.
    fn days_left(&self) -> u32 {
        6 - self.day % 7
    }
}

/// A kind of challenge: every way it could be asked of this character (empty: not possible).
struct Template {
    /// Goes into the hash: never rename one.
    id: &'static str,
    cat: Category,
    daily: bool,
    weekly: bool,
    options: fn(&Ask) -> Vec<Goal>,
}

const fn t(
    id: &'static str,
    cat: Category,
    (daily, weekly): (bool, bool),
    options: fn(&Ask) -> Vec<Goal>,
) -> Template {
    Template {
        id,
        cat,
        daily,
        weekly,
        options,
    }
}

const DAY: (bool, bool) = (true, false);
const WEEK: (bool, bool) = (false, true);
const BOTH: (bool, bool) = (true, true);

/// Everything a set can ask. A daily is 5 to 15 minutes of ordinary play, a weekly about an hour
/// spread over the week.
const TEMPLATES: &[Template] = &[
    t("kind", Category::Fight, DAY, |a| {
        let n = a.n(Span(10, 16), Span(0, 0));
        let kinds = a.known.hunts.keys().map(|k| (k, a.known.spawners(k)));
        // (A pair of bosses would be a hunt, but isn't one of `foes`.)
        let kinds = kinds.filter(|(_, s)| *s > 0);
        kinds
            .map(|(k, s)| Goal::Kind {
                kind: k.clone(),
                count: n.min(s * 3),
            })
            .collect()
    }),
    t("band", Category::Fight, WEEK, |a| {
        let mut per: BTreeMap<&str, u32> = BTreeMap::new();
        for z in &a.known.zones {
            *per.entry(&z.biome).or_default() += z.foes.values().sum::<u32>();
        }
        per.into_iter()
            .filter(|(_, s)| *s >= 10)
            .map(|(b, _)| Goal::Band {
                biome: b.to_owned(),
                count: a.n(Span(0, 0), Span(50, 90)),
            })
            .collect()
    }),
    t("elites", Category::Fight, WEEK, |a| {
        let s: u32 = a.known.zones.iter().map(|z| z.elites).sum();
        one(s >= 2, || Goal::Elites {
            count: a.n(Span(0, 0), Span(5, 10)).min(s * 3),
        })
    }),
    t("unhurt", Category::Fight, DAY, |a| {
        one(true, || Goal::Unhurt {
            count: a.n(Span(5, 8), Span(0, 0)),
        })
    }),
    t("named", Category::Fight, BOTH, |a| {
        let named = a.known.named.iter();
        named.map(|n| Goal::Named { id: n.id.into() }).collect()
    }),
    t("style", Category::Style, BOTH, |a| {
        let count = a.n(Span(10, 15), Span(50, 80));
        each(&a.known.styles, |skill| Goal::Style { skill, count })
    }),
    t("air", Category::Style, BOTH, |a| {
        one(true, || Goal::Air {
            count: a.n(Span(20, 35), Span(120, 200)),
        })
    }),
    t("ability", Category::Style, DAY, |a| {
        one(a.known.ability, || Goal::Ability {
            count: a.n(Span(6, 10), Span(0, 0)),
        })
    }),
    t("boss", Category::Boss, WEEK, |a| {
        each(&a.known.bosses, |kind| Goal::Boss { kind })
    }),
    t("visit", Category::Explore, BOTH, |a| {
        // (A week's visits only once there is some world to see.)
        let known = a.known.below().count() as u32;
        one(known >= if a.weekly { 8 } else { 3 }, || Goal::Visit {
            count: a.n(Span(4, 6), Span(8, 16)).min(known),
        })
    }),
    t("reach", Category::Explore, DAY, |a| {
        let far = a.known.below().filter(|z| z.hops >= 2);
        far.map(|z| Goal::Reach {
            zone: z.id.clone(),
            name: z.name.clone(),
        })
        .collect()
    }),
    t("gather", Category::Craft, BOTH, |a| {
        let mut nodes: BTreeMap<&str, u32> = BTreeMap::new();
        for (s, n) in a.known.zones.iter().flat_map(|z| &z.nodes) {
            *nodes.entry(s).or_default() += n;
        }
        let n = a.n(Span(6, 10), Span(30, 50));
        nodes
            .into_iter()
            .filter(|(_, nodes)| *nodes >= 2)
            .map(|(s, _)| Goal::Gather {
                skill: s.to_owned(),
                // (A pool gives one fish at a time.)
                count: if s == prof_ids::ANGLING { n / 2 } else { n },
            })
            .collect()
    }),
    t("craft", Category::Craft, BOTH, |a| {
        let count = a.n(Span(3, 4), Span(12, 16));
        each(&a.known.crafts, |skill| Goal::Craft { skill, count })
    }),
    t("trials", Category::Trial, BOTH, |a| {
        one(a.known.level >= TRIALS_LEVEL, || Goal::Trials {
            count: a.n(Span(1, 1), Span(3, 4)),
        })
    }),
    t("trial", Category::Trial, DAY, |a| {
        let all = TrialKind::ALL.iter();
        all.filter(|_| a.known.level >= TRIALS_LEVEL)
            .map(|k| Goal::Trial {
                trial: k.key().to_owned(),
            })
            .collect()
    }),
    t("featured", Category::Trial, WEEK, |a| {
        one(a.known.level >= TRIALS_LEVEL, || Goal::Featured)
    }),
    t("fathoms", Category::Depths, BOTH, |a| {
        one(a.known.sounding(), || Goal::Fathoms {
            count: a.n(Span(3, 3), Span(10, 10)),
        })
    }),
    t("events", Category::Together, WEEK, |a| {
        // Enough for someone who plays an hour a day (one in 24 of them) to see twice as many.
        let seen = events_in(a.known, a.day) / 24;
        one(a.known.events && seen >= 4, || Goal::Events {
            count: if seen >= 6 { 3 } else { 2 },
        })
    }),
    t("bounties", Category::Together, WEEK, |a| {
        // While enough boards are left: a newcomer can do as few as four of five days' notices
        // (chests not counted: they fill again only in a new session).
        one(a.known.board && a.days_left() >= 5, || Goal::Bounties {
            count: 4,
        })
    }),
    t("tunes", Category::Music, BOTH, |a| {
        // (Half a minute each when it goes well, the same one again or not.)
        one(a.known.music, || Goal::Tunes {
            count: a.n(Span(3, 5), Span(12, 20)),
        })
    }),
];

fn one(can: bool, goal: impl FnOnce() -> Goal) -> Vec<Goal> {
    can.then(goal).into_iter().collect()
}

fn each(ids: &[String], goal: impl Fn(String) -> Goal) -> Vec<Goal> {
    ids.iter().cloned().map(goal).collect()
}

/// World events of the real schedule in known zones, from the day after `day` to the week's end.
fn events_in(k: &Known, day: u32) -> u32 {
    let cfg = ScheduleCfg::default();
    let slot = |d: u32| u64::from(d) * pell::DAY_SECS / PERIOD;
    (slot(day + 1)..slot((week_of_day(day) + 1) * 7))
        .map(|s| event_of_slot(s, &cfg).zone)
        .filter(|z| k.zones.iter().any(|x| x.id == *z))
        .count() as u32
}

/// Ids of the templates a day's or a week's set is picked from.
#[cfg(test)]
pub(super) fn templates(weekly: bool) -> Vec<&'static str> {
    let of = |t: &&Template| if weekly { t.weekly } else { t.daily };
    TEMPLATES.iter().filter(of).map(|t| t.id).collect()
}

/// Which categories a slot may hold: a fight, something that isn't, anything else.
fn fits(index: usize, c: Category) -> bool {
    use Category::*;
    match index {
        0 => matches!(c, Fight | Style | Boss),
        1 => matches!(c, Explore | Craft | Together | Music),
        _ => true,
    }
}

/// Rank of `id` for a slot (FNV-1a, stirred). Pinned by a test: everyone must agree on it, and
/// so must the next build.
pub(super) fn rank(weekly: bool, when: u32, index: usize, id: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let head = [u8::from(weekly), index as u8];
    for b in head.into_iter().chain(when.to_le_bytes()).chain(id.bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^ (h >> 33)
}

/// Fills the empty slots of a set for `day` (or its week). `other`: goals of the week's (or
/// day's) set, none of which may turn up here too.
pub(super) fn fill(list: &mut Vec<Challenge>, k: &Known, weekly: bool, day: u32, other: &[String]) {
    let when = if weekly { week_of_day(day) } else { day };
    let ask = Ask {
        known: k,
        weekly,
        day,
    };
    for i in 0..SLOTS {
        if list.iter().any(|c| usize::from(c.index) == i) {
            continue;
        }
        let cats: Vec<Category> = list.iter().map(|c| c.goal.category()).collect();
        let mut order: Vec<&Template> = TEMPLATES
            .iter()
            .filter(|t| if weekly { t.weekly } else { t.daily })
            .filter(|t| !cats.contains(&t.cat))
            .collect();
        // (What fits the slot first; the rest only when nothing does.)
        order.sort_by_key(|t| (!fits(i, t.cat), rank(weekly, when, i, t.id)));
        let goal = order.into_iter().find_map(|t| {
            (t.options)(&ask)
                .into_iter()
                .filter(|g| !other.contains(&g.key()))
                .min_by_key(|g| rank(weekly, when, i, &g.key()))
        });
        if let Some(goal) = goal {
            let mat = material(k, weekly, when, i);
            list.push(Challenge::new(i as u8, goal, mat));
        }
    }
    list.sort_by_key(|c| c.index);
}

/// The material a slot pays: one that the foes of the character's level drop.
fn material(k: &Known, weekly: bool, when: u32, index: usize) -> (DefId, u16) {
    let tables = &balance().loot.biomes;
    let table = tables
        .get(k.material_biome())
        .or_else(|| tables.get(crate::logic::zone::Biome::Ruins.id()));
    let def = table
        .into_iter()
        .flat_map(|t| &t.table)
        .map(|(d, _)| *d)
        .min_by_key(|d| rank(weekly, when, index, &format!("material/{d}")))
        .unwrap_or(crate::logic::items::COPPER_ORE);
    let (lo, hi) = PAY[usize::from(weekly)].material;
    let n = rank(weekly, when, index, "count") % u64::from(hi - lo + 1);
    (def, lo + n as u16)
}
