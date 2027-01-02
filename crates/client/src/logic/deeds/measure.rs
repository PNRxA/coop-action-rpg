//! What can be read off the save. Each of these counts for any character of the account, at any time;
//! the best any of them came to is kept (`super::look`), so a sold, taken off or spent thing takes
//! nothing back.

use coop_protocol::Slot;

use super::View;
use crate::logic::account::Account;
use crate::logic::companion::bond;
use crate::logic::lodging::catalog::catalog as furnishings;
use crate::logic::named::{self, SetId};
use crate::logic::quests::data::QuestKind;
use crate::logic::quests::quests;
use crate::logic::skills::skills;
use crate::logic::trials::{Rank, TrialKind};
use crate::logic::world::on_map;
use crate::logic::zone::Biome;

/// The quest that ends each act.
pub const ACT_ENDS: [&str; 7] = [
    "lost_lines",
    "what_it_carried",
    "embers_home",
    "first_breath",
    "the_last_crossing",
    "even_keel",
    "still_in_use",
];

/// The act bosses, in their order.
pub const BOSSES: [&str; 6] = [
    "colossus",
    "kilnwraith",
    "soughmother",
    "falselight",
    "counterpoise",
    "caretaker",
];

/// What a pool gives that is a fish (not ore, not somebody's lost trinket).
pub const FISH: [u16; 13] = [
    1021, 1022, 1023, 1024, 1025, 1026, 1028, 1029, 1030, 1041, 1042, 1043, 1044,
];

fn n(count: usize) -> u32 {
    count as u32
}

pub fn acts(v: &View) -> u32 {
    let done = |q: &&&str| v.c.quests.done.contains(**q);
    n(ACT_ENDS.iter().filter(done).count())
}

pub fn side_quests(v: &View) -> u32 {
    let side = |q: &&String| quests().quest(q).is_some_and(|d| d.kind == QuestKind::Side);
    n(v.c.quests.done.iter().filter(side).count())
}

pub fn people(v: &View) -> u32 {
    let known = |id: &&String| v.c.quests.talked.contains_key(*id);
    n(quests().npcs.keys().filter(known).count())
}

/// Furnishings standing or hanging in one's own room.
pub fn room(v: &View) -> u32 {
    let known = |key: &str| furnishings().get(key).is_some();
    n(v.c
        .lodging
        .room
        .items
        .iter()
        .filter(|p| known(&p.key))
        .count())
}

fn places(v: &View, biome: Biome) -> u32 {
    let mine = |id: &String| v.w.discovered.contains(id) || v.a.compendium.zones.contains(id);
    let there = v.world.zones.values().filter(|z| z.biome == biome);
    n(there.filter(|z| on_map(&z.id) && mine(&z.id)).count())
}

pub fn ruins(v: &View) -> u32 {
    places(v, Biome::Ruins)
}

pub fn crystal(v: &View) -> u32 {
    places(v, Biome::Crystal)
}

pub fn foundry(v: &View) -> u32 {
    places(v, Biome::Foundry)
}

pub fn gale(v: &View) -> u32 {
    places(v, Biome::Gale)
}

pub fn tide(v: &View) -> u32 {
    places(v, Biome::Tide)
}

pub fn dusk(v: &View) -> u32 {
    places(v, Biome::Dusk)
}

pub fn eaves(v: &View) -> u32 {
    places(v, Biome::Eaves)
}

/// Waypoints lit. (The start zone's always is, and isn't always in the list.)
pub fn beacons(v: &View) -> u32 {
    let lit = |z: &&crate::logic::zone::ZoneDef| {
        z.waypoint().is_some() && (z.start || v.w.waypoints.contains(&z.id))
    };
    n(v.world.zones.values().filter(lit).count())
}

pub fn wallpaper(v: &View) -> u32 {
    n(v.w.secrets.len())
}

fn felled(v: &View, boss: &str) -> bool {
    v.c.bosses_defeated.contains(boss) || v.a.compendium.kills_of(boss) > 0
}

pub fn colossus(v: &View) -> u32 {
    u32::from(felled(v, BOSSES[0]))
}

pub fn kilnwraith(v: &View) -> u32 {
    u32::from(felled(v, BOSSES[1]))
}

pub fn soughmother(v: &View) -> u32 {
    u32::from(felled(v, BOSSES[2]))
}

pub fn falselight(v: &View) -> u32 {
    u32::from(felled(v, BOSSES[3]))
}

pub fn counterpoise(v: &View) -> u32 {
    u32::from(felled(v, BOSSES[4]))
}

pub fn caretaker(v: &View) -> u32 {
    u32::from(felled(v, BOSSES[5]))
}

/// Bosses beaten twice or more.
pub fn encores(v: &View) -> u32 {
    let twice = |b: &&&str| v.a.compendium.kills_of(b) >= 2;
    n(BOSSES.iter().filter(twice).count())
}

pub fn minis(v: &View) -> u32 {
    let mine = v.c.minis_beaten.values().filter(|k| **k > 0).count();
    n(mine.max(v.a.compendium.minis.len()))
}

pub fn rares(v: &View) -> u32 {
    n(v.a.compendium.rares.len())
}

/// Relics worn.
pub fn relics(v: &View) -> u32 {
    n(v.c.kit.relics.len())
}

pub fn best_skill(v: &View) -> u32 {
    let mine = v.c.skills.top(1).first().map_or(1, |(_, l)| u32::from(*l));
    mine.max(v.a.compendium.best_skill)
}

/// Skills at level 10 or more.
pub fn rounded(v: &View) -> u32 {
    let there = |s: &&crate::logic::skills::data::SkillDef| v.c.skill_level(&s.id) >= 10;
    n(skills().skills.iter().filter(there).count())
}

/// Kinds of fish landed.
pub fn fish(v: &View) -> u32 {
    let got = |f: &&u16| v.c.prof.gathered.get(*f).is_some_and(|n| *n > 0);
    n(FISH.iter().filter(got).count())
}

/// The best upgrade of anything one has.
pub fn upgrade(v: &View) -> u32 {
    let bag = v.c.bag.iter().map(|(_, i)| i);
    let stash = v.a.stash.iter().map(|(_, i)| i);
    let all = bag.chain(stash).chain(v.c.equipment.values());
    all.map(|i| u32::from(i.upgrades)).max().unwrap_or(0)
}

/// Named pieces that any character has had.
pub fn named(v: &View) -> u32 {
    let had = |p: &&named::Piece| {
        v.a.compendium.items.contains(&p.def.id) || v.c.named.had.contains(&p.def.id)
    };
    n(named::pieces().iter().filter(had).count())
}

/// Whether Old Fathom was seen off.
pub fn fathom(v: &View) -> u32 {
    u32::from(v.c.giant.wins > 0)
}

pub fn road_lamps(v: &View) -> u32 {
    u32::from(v.c.afterlit.beaten("colossus"))
}

pub fn own_lamps(v: &View) -> u32 {
    v.c.lamps.mended.len() as u32
}

pub fn shut_that_door(v: &View) -> u32 {
    u32::from(v.c.afterlit.beaten("kilnwraith"))
}

pub fn for_whom(v: &View) -> u32 {
    u32::from(v.c.afterlit.beaten("soughmother"))
}

pub fn fair_warning(v: &View) -> u32 {
    u32::from(v.c.afterlit.beaten("falselight"))
}

pub fn paid_in_full(v: &View) -> u32 {
    u32::from(v.c.afterlit.beaten("counterpoise"))
}

pub fn as_it_was(v: &View) -> u32 {
    BOSSES.iter().filter(|b| v.c.afterlit.beaten(b)).count() as u32
}

/// What Old Fathom gave back.
pub fn pockets(v: &View) -> u32 {
    n(v.c.giant.had.len())
}

/// Pieces of one set worn at once.
pub fn matching(v: &View) -> u32 {
    let worn = v.c.named_worn();
    let of = SetId::ALL.iter().map(|s| u32::from(worn.count(*s)));
    of.max().unwrap_or(0)
}

pub fn fathoms(v: &View) -> u32 {
    u32::from(v.c.sounding.best)
}

/// Lantern Trials cleared at Gold.
pub fn golds(v: &View) -> u32 {
    let gold = |k: &TrialKind| {
        let best = v.c.trials.best(*k);
        best.is_some_and(|b| b.rank == Some(Rank::Gold))
    };
    n(TrialKind::ALL.into_iter().filter(gold).count())
}

/// The darkest world one has been in.
pub fn daylight(v: &View) -> u32 {
    u32::from(v.c.named.dark)
}

pub fn companions(v: &View) -> u32 {
    n(bond::met(v.a))
}

/// The closest bond with a companion.
pub fn closest(v: &View) -> u32 {
    let levels = v.a.companions.values().map(|b| u32::from(b.level()));
    levels.max().unwrap_or(0)
}

/// Dyes that had to be come by.
pub fn dyes(v: &View) -> u32 {
    n(v.a.dyes.len())
}

pub fn instruments(v: &View) -> u32 {
    n(v.c.music.owned().count())
}

/// Tunes of one's own.
pub fn own_tunes(v: &View) -> u32 {
    v.c.music.made
}

/// One dye on hat, top, legs and back.
pub fn one_dye(v: &View) -> u32 {
    let on = |s: Slot| v.c.dyes.get(&s);
    let hat = on(Slot::Headgear);
    let same = [Slot::Top, Slot::Bottom, Slot::Cape]
        .into_iter()
        .all(|s| on(s) == hat);
    u32::from(hat.is_some() && same)
}

/// Deeds finished, without the two that count deeds.
fn finished(a: &Account, hidden: bool) -> u32 {
    let of = super::DEEDS.iter().filter(|d| !META.contains(&d.id));
    let of = of.filter(|d| !hidden || d.riddle.is_some());
    n(of.filter(|d| d.finished(a)).count())
}

/// The deeds that count deeds.
pub const META: [&str; 2] = ["windows", "loose_shutters"];

pub fn windows(v: &View) -> u32 {
    finished(v.a, false)
}

pub fn shutters(v: &View) -> u32 {
    finished(v.a, true)
}

/// Counts the deeds again after some were claimed.
pub(super) fn recount(a: &mut Account) {
    for (id, hidden) in [(META[0], false), (META[1], true)] {
        let now = finished(a, hidden);
        let now = super::deed(id).map_or(now, |d| now.min(d.most()));
        if now > a.deeds.get(id).copied().unwrap_or(0) {
            a.deeds.insert(id.to_owned(), now);
        }
    }
}
