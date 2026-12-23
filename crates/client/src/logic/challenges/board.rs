//! Sets and what happens to them: rolling, counting deeds, paying, the page's rows.
//!
//! - A set is rolled when its day (week) is first seen and stored whole; what the character
//!   learns later changes nothing in it.
//! - The day counts deeds, not the roll: a deed goes to the set of the day it happened on, and to
//!   the begun, unfinished challenges of the day before. Those stay until that next day ends and
//!   pay for their own day. A week's stay through the first day of the next week.
//! - The sets of the day (week) before and after are kept, so a clock that goes back a day finds
//!   its set as it was, and the ledger refuses a slot that was paid. That holds for the server's
//!   clock and for this computer's, which may be days apart. Older sets go, except those with
//!   something finished whose pay is still to come.

use super::pool::{Known, fill};
use super::{
    AcctChallenges, Category, Challenge, CharChallenges, Deed, FRIENDS_PCT, Goal, MAX_GLINTS,
    NAMED, PAY, SETS_KEPT, SLOTS, Set, week_of_day,
};
use crate::logic::account::Account;
use crate::logic::balance::balance;
use crate::logic::bounties::kind_plural;
use crate::logic::character::Character;
use crate::logic::companion::view::biome_place;
use crate::logic::items::{DefId, Item};
use crate::logic::shop::{DAY_SECS, day_number};
use crate::logic::skills::skills;
use crate::logic::trials::{TrialKind, featured};
use crate::logic::zone::Biome;

fn whole(sets: &[Set], when: u32) -> bool {
    sets.iter().any(|s| s.when == when && s.list.len() == SLOTS)
}

/// Whether [`see`] has something to do on `day`. Cheap enough for every frame, unlike building
/// a [`Known`]; before challenges open it stays true, so ask then only when a zone was entered,
/// a level gained or the page opened.
pub fn stale(c: &CharChallenges, day: u32) -> bool {
    !whole(&c.daily, day) || !whole(&c.weekly, week_of_day(day))
}

/// Rolls the day's and the week's set if they aren't there yet, fills slots a load had to drop,
/// and forgets sets more than a day (a week) away that owe nothing. True if anything changed.
/// Nothing is rolled before challenges open ([`Known::open`]).
///
/// `own`: the day by this computer. Online `day` is the server's, and one whose clock is far off
/// takes nothing away: the sets of the real day wait for us to come back.
pub fn see(c: &mut CharChallenges, k: &Known, day: u32, own: u32) -> bool {
    if !stale(c, day) || !k.open() {
        return false;
    }
    let week = week_of_day(day);
    forget(&mut c.weekly, [week, week_of_day(own)]);
    forget(&mut c.daily, [day, own]);
    let keys = |sets: &[Set], when: u32| -> Vec<String> {
        let now = sets.iter().filter(|s| s.when == when);
        now.flat_map(|s| &s.list).map(|c| c.goal.key()).collect()
    };
    let other = keys(&c.daily, day);
    fill(set_of(&mut c.weekly, week), k, true, day, &other);
    let other = keys(&c.weekly, week);
    fill(set_of(&mut c.daily, day), k, false, day, &other);
    true
}

/// Drops the sets that are over and owe nothing, and the oldest that do beyond [`SETS_KEPT`]
/// (with room for the one that is rolled next).
fn forget(sets: &mut Vec<Set>, now: [u32; 2]) {
    let near = |s: &Set| now.iter().any(|n| s.when.abs_diff(*n) <= 1);
    sets.retain(|s| near(s) || s.list.iter().any(Challenge::owed));
    while sets.len() >= SETS_KEPT {
        let old = (0..sets.len()).filter(|i| !near(&sets[*i]));
        let Some(i) = old.min_by_key(|i| sets[*i].when) else {
            break;
        };
        sets.remove(i);
    }
}

fn set_of(sets: &mut Vec<Set>, when: u32) -> &mut Vec<Challenge> {
    let i = sets.iter().position(|s| s.when == when);
    let i = i.unwrap_or_else(|| {
        sets.push(Set {
            when,
            list: Vec::new(),
        });
        sets.len() - 1
    });
    &mut sets[i].list
}

/// How a set stands on a day.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// Its own day or week.
    Now,
    /// The day after: only what was begun is open.
    Late,
    Shut,
}

fn standing(weekly: bool, when: u32, day: u32) -> Standing {
    let week = week_of_day(day);
    match weekly {
        false if when == day => Standing::Now,
        false if when + 1 == day => Standing::Late,
        true if when == week => Standing::Now,
        true if when + 1 == week && day.is_multiple_of(7) => Standing::Late,
        _ => Standing::Shut,
    }
}

/// The unix second a set's challenges close at.
fn closes(weekly: bool, when: u32, s: Standing) -> u64 {
    let days = if weekly { (when + 1) * 7 } else { when + 1 };
    u64::from(days + u32::from(s == Standing::Late)) * DAY_SECS
}

// ---------------------------------------------------------------------------------------------
// Counting
// ---------------------------------------------------------------------------------------------

/// A finished challenge, to [`pay`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub weekly: bool,
    /// The day or week it belongs to (and pays for).
    pub when: u32,
    pub index: u8,
    pub goal: Goal,
    /// At least half of it was done with another player in the zone.
    pub friends: bool,
    pub material: (DefId, u16),
}

fn done(weekly: bool, when: u32, c: &Challenge) -> Done {
    Done {
        weekly,
        when,
        index: c.index,
        goal: c.goal.clone(),
        friends: c.in_company(),
        material: c.material,
    }
}

/// Counts a deed of `day` toward every open challenge; returns the ones it finished, each once.
/// `with_friend`: another player is in the zone.
pub fn on_deed(c: &mut CharChallenges, d: &Deed, with_friend: bool, day: u32) -> Vec<Done> {
    let mut out = Vec::new();
    for (weekly, sets) in [(false, &mut c.daily), (true, &mut c.weekly)] {
        for s in sets {
            let st = standing(weekly, s.when, day);
            if st == Standing::Shut {
                continue;
            }
            // (A trial that began in the set's own time began the challenge.)
            let begun = matches!(d, Deed::Trial { began, .. }
                if standing(weekly, s.when, *began) == Standing::Now);
            for c in &mut s.list {
                if c.done() || (st == Standing::Late && c.progress == 0 && !begun) {
                    continue;
                }
                let n = step(c, s.when, d).min(c.goal.count() - c.progress);
                c.progress += n;
                if with_friend {
                    c.with_friends += n;
                }
                if n > 0 && c.done() {
                    out.push(done(weekly, s.when, c));
                }
            }
        }
    }
    out
}

/// Whether a deed of `day` could move anything: for the play layer, to skip building deeds that
/// come many times a second.
pub fn wants(c: &CharChallenges, day: u32, f: impl Fn(&Goal) -> bool) -> bool {
    [(false, &c.daily), (true, &c.weekly)]
        .into_iter()
        .flat_map(|(w, sets)| sets.iter().map(move |s| (w, s)))
        .filter(|(w, s)| standing(*w, s.when, day) != Standing::Shut)
        .flat_map(|(_, s)| &s.list)
        .any(|c| !c.done() && f(&c.goal))
}

/// How many steps `d` is for `c` (and what it remembers between them). `when`: its set's day or
/// week.
fn step(c: &mut Challenge, when: u32, d: &Deed) -> u32 {
    let yes = |b: bool| u32::from(b);
    match (&c.goal, d) {
        (Goal::Unhurt { .. }, Deed::Hurt) => {
            c.run = 0;
            0
        }
        (Goal::Unhurt { .. }, Deed::Kill(k)) if k.mine && !k.summoned => {
            c.run += 1;
            c.run.saturating_sub(c.progress)
        }
        (Goal::Kind { kind, .. }, Deed::Kill(k)) => yes(!k.summoned && k.kind == *kind),
        (Goal::Band { biome, .. }, Deed::Kill(k)) => yes(!k.summoned && k.biome == *biome),
        (Goal::Elites { .. }, Deed::Kill(k)) => yes(!k.summoned && k.elite),
        (Goal::Boss { kind }, Deed::Kill(k)) => yes(!k.summoned && k.boss && k.kind == *kind),
        (Goal::Style { skill, .. }, Deed::Kill(k)) => {
            yes(!k.summoned && k.mine && k.styles.contains(skill))
        }
        (Goal::Ability { .. }, Deed::Kill(k)) => yes(!k.summoned && k.mine && k.by_ability),
        (Goal::Air { .. }, Deed::AirHit) => 1,
        (Goal::Visit { .. }, Deed::Zone { id, below: true }) if !c.seen.contains(id) => {
            c.seen.push(id.clone());
            1
        }
        (Goal::Reach { zone, .. }, Deed::Zone { id, .. }) => yes(id == zone),
        (Goal::Gather { skill, .. }, Deed::Gather { skill: s, count })
        | (Goal::Craft { skill, .. }, Deed::Craft { skill: s, count }) => {
            if s == skill {
                *count
            } else {
                0
            }
        }
        (Goal::Trials { .. }, Deed::Trial { .. }) => 1,
        (Goal::Trial { trial }, Deed::Trial { trial: t, .. }) => yes(t == trial),
        (Goal::Featured, Deed::Trial { featured, .. }) => yes(*featured == Some(when)),
        (Goal::Fathoms { .. }, Deed::Fathom)
        | (Goal::Events { .. }, Deed::Event)
        | (Goal::Bounties { .. }, Deed::Bounty)
        | (Goal::Tunes { .. }, Deed::Tune) => 1,
        (Goal::Named { id }, Deed::Named { id: n }) => yes(n == id),
        _ => 0,
    }
}

// ---------------------------------------------------------------------------------------------
// Paying
// ---------------------------------------------------------------------------------------------

/// Where a payout's material went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paid {
    Bag,
    /// The bag was full.
    Stash,
    /// The stash too: its worth came as coins (counted in [`Payout::coins`]).
    Coins,
}

/// What a finished challenge paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payout {
    pub glints: u32,
    pub coins: u32,
    pub material: Item,
    pub went: Paid,
    /// The bonus for company is in `glints`.
    pub friends: bool,
}

/// This slot already paid the account: to `by`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlreadyPaid {
    pub by: String,
}

/// Glints a challenge pays.
pub fn glints(weekly: bool, friends: bool) -> u32 {
    let n = PAY[usize::from(weekly)].glints;
    if friends { n * FRIENDS_PCT / 100 } else { n }
}

/// Coins a challenge pays a character of Combat level `level`.
pub fn coins(weekly: bool, level: u16) -> u32 {
    balance().bounty_reward(level).0 * PAY[usize::from(weekly)].bounty_pct / 100
}

/// Pays a finished challenge, once per slot and account. Nothing is ever lost to a full bag.
/// Paid or refused, the challenge is settled. Save both files after it.
pub fn pay(acct: &mut Account, c: &mut Character, d: &Done) -> Result<Payout, AlreadyPaid> {
    let ch = &mut c.challenges;
    let sets = if d.weekly {
        &mut ch.weekly
    } else {
        &mut ch.daily
    };
    for s in sets.iter_mut().filter(|s| s.when == d.when) {
        for c in s.list.iter_mut().filter(|c| c.index == d.index) {
            c.settled = c.done();
        }
    }
    if !acct.challenges.note(d.weekly, d.when, d.index, &c.name) {
        let by = acct.challenges.paid_by(d.weekly, d.when, d.index);
        return Err(AlreadyPaid {
            by: by.unwrap_or_default().to_owned(),
        });
    }
    let glints = glints(d.weekly, d.friends);
    let purse = &mut acct.challenges.glints;
    *purse = purse.saturating_add(glints).min(MAX_GLINTS);
    let mut coins = coins(d.weekly, c.combat_level());
    let material = Item::new(d.material.0, d.material.1);
    let went = if c.add_item(material.clone()).is_ok() {
        Paid::Bag
    } else if acct.stash.add(material.clone()).is_ok() {
        Paid::Stash
    } else {
        coins += balance().sell_price(&material);
        Paid::Coins
    };
    c.coins = c.coins.saturating_add(coins);
    Ok(Payout {
        glints,
        coins,
        material,
        went,
        friends: d.friends,
    })
}

/// Finished challenges that were never settled (the game stopped between the two, the account
/// couldn't be written): pay these when a character is loaded. [`pay`] still refuses a slot the
/// ledger knows.
pub fn unpaid(c: &CharChallenges) -> Vec<Done> {
    let mut out = Vec::new();
    for (weekly, sets) in [(false, &c.daily), (true, &c.weekly)] {
        for s in sets {
            let owed = s.list.iter().filter(|c| c.owed());
            out.extend(owed.map(|c| done(weekly, s.when, c)));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------------------------

/// One line of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub weekly: bool,
    pub when: u32,
    pub index: u8,
    pub category: Category,
    /// "Defeat 12 Shellgrubs".
    pub title: String,
    /// How it counts: "Party kills in your zone count.", ...
    pub detail: String,
    /// Progress and how much it takes.
    pub progress: u32,
    pub count: u32,
    pub done: bool,
    /// Finished, and its pay is still to come.
    pub owed: bool,
    /// Begun yesterday (last week) and still open.
    pub late: bool,
    /// Seconds until it closes.
    pub left: u64,
    /// Who was paid for the slot, this character or another of the account's.
    pub paid_by: Option<String>,
    /// What finishing it pays as it stands (`friends`: with the bonus for company).
    pub glints: u32,
    pub coins: u32,
    pub material: (DefId, u16),
    pub friends: bool,
}

/// The page's rows at unix second `now` (the shared clock) for a character of Combat level
/// `level`: today's, yesterday's begun ones, the week's, last week's begun ones. Empty before
/// challenges open ([`super::NOT_OPEN`]). Where to go is [`Known::places`].
pub fn view(c: &CharChallenges, a: &AcctChallenges, level: u16, now: u64) -> Vec<Row> {
    let day = day_number(now);
    let mut out = Vec::new();
    for (weekly, sets) in [(false, &c.daily), (true, &c.weekly)] {
        for want in [Standing::Now, Standing::Late] {
            for s in sets.iter() {
                if standing(weekly, s.when, day) != want {
                    continue;
                }
                let late = want == Standing::Late;
                let open = |c: &&Challenge| !late || (c.progress > 0 && !c.done());
                out.extend(s.list.iter().filter(open).map(|c| Row {
                    weekly,
                    when: s.when,
                    index: c.index,
                    category: c.goal.category(),
                    title: title(&c.goal, s.when),
                    detail: detail(&c.goal).to_owned(),
                    progress: c.progress,
                    count: c.goal.count(),
                    done: c.done(),
                    owed: c.owed(),
                    late,
                    left: closes(weekly, s.when, want).saturating_sub(now),
                    paid_by: a.paid_by(weekly, s.when, c.index).map(str::to_owned),
                    glints: glints(weekly, c.in_company()),
                    coins: coins(weekly, level),
                    material: c.material,
                    friends: c.in_company(),
                }));
            }
        }
    }
    out
}

/// `n` of something: "1 trial", "3 trials".
fn some(n: u32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The goal in a line. `when`: its day or week (the featured trial depends on it).
pub fn title(g: &Goal, when: u32) -> String {
    let one_kind = |kind: &str| {
        let kinds = crate::logic::compendium::ENEMY_KINDS.iter();
        kinds
            .clone()
            .find(|(k, _)| *k == kind)
            .map_or(kind.to_owned(), |(_, n)| (*n).to_owned())
    };
    match g {
        Goal::Kind { kind, count } => format!("Defeat {count} {}", kind_plural(kind)),
        Goal::Band { biome, count } => {
            let place = biome_place(Biome::parse(biome));
            format!("Defeat {count} foes in the {place}")
        }
        Goal::Elites { count } => format!("Defeat {count} elites"),
        Goal::Style { skill, count } => {
            let class = skills().skill(skill).and_then(|s| s.class);
            let weapon = class.map_or("weapon", |c| c.name()).to_lowercase();
            format!("Defeat {count} foes with the {weapon}")
        }
        Goal::Air { count } => format!("Land {count} hits off the ground"),
        Goal::Unhurt { count } => format!("Defeat {count} foes in a row unhurt"),
        Goal::Ability { count } => format!("Defeat {count} foes with abilities"),
        Goal::Visit { count } => format!("Visit {count} different places"),
        Goal::Reach { name, .. } => format!("Go to {name}"),
        Goal::Gather { .. } | Goal::Craft { .. } => as_bounty(g).describe(),
        Goal::Trials { count } => format!("Clear {}", some(*count, "Lantern Trial")),
        Goal::Trial { trial } => format!("Clear the {}", trial_name(trial)),
        Goal::Featured => {
            let (k, m) = featured(when);
            format!("Featured trial: {} + {}", k.name(), m.name())
        }
        Goal::Fathoms { count } => format!("Clear {} of the Sounding", some(*count, "fathom")),
        Goal::Boss { kind } => format!("Defeat the {} again", one_kind(kind)),
        Goal::Events { count } => format!("See {} through", some(*count, "world event")),
        Goal::Bounties { count } => format!("Hand in {count} bounties"),
        Goal::Tunes { count } => format!("Play {}", some(*count, "written tune")),
        Goal::Named { id } => {
            let n = NAMED.iter().find(|n| n.id == id);
            format!("Defeat {}", n.map_or(id.as_str(), |n| n.name))
        }
    }
}

fn trial_name(key: &str) -> &str {
    let k = TrialKind::ALL.into_iter().find(|k| k.key() == key);
    k.map_or(key, |k| k.name())
}

/// Gathering and crafting read as the notice board words them.
fn as_bounty(g: &Goal) -> crate::logic::bounties::Goal {
    use crate::logic::bounties::Goal as B;
    match g {
        Goal::Gather { skill, count } => B::Gather {
            skill: skill.clone(),
            count: *count,
        },
        Goal::Craft { skill, count } => B::Craft {
            skill: skill.clone(),
            count: *count,
        },
        _ => B::Chests { count: g.count() },
    }
}

/// How the goal counts and whose deeds do.
pub fn detail(g: &Goal) -> &'static str {
    match g {
        Goal::Kind { .. }
        | Goal::Band { .. }
        | Goal::Elites { .. }
        | Goal::Boss { .. }
        | Goal::Named { .. } => "Party kills in your zone count.",
        Goal::Style { .. } => "Your own: foes you hit with it.",
        Goal::Air { .. } => "Your own hits, while jumping or falling.",
        Goal::Unhurt { .. } => "Your own. A hit starts the run over; your best run is kept.",
        Goal::Ability { .. } => "Your own: foes an ability of yours hit.",
        Goal::Visit { .. } => "Your own steps. Lanternrest doesn't count.",
        Goal::Reach { .. } => "Walk or travel there yourself. There already? Leave and come back.",
        Goal::Gather { .. } => "What you gather yourself, anywhere.",
        Goal::Craft { .. } => "What you make yourself.",
        Goal::Trials { .. } => "At the Trial Gate. The same one again is fine.",
        Goal::Trial { .. } => "At the Trial Gate, alone or together.",
        Goal::Featured => "At the Trial Gate, alone or together.",
        Goal::Fathoms { .. } => "Any run, any depth.",
        Goal::Events { .. } => "Take part until the goal is met, alone or together.",
        Goal::Bounties { .. } => "From the notice board in Lanternrest.",
        Goal::Tunes { .. } => "Any sheet in your tune book, played through in good time.",
    }
}

/// The feed's one line for a finished challenge.
pub fn finished_line(d: &Done, p: &Payout) -> String {
    let what = if d.weekly { "Weekly" } else { "Daily" };
    let friends = if p.friends { " (with friends)" } else { "" };
    let material = match p.went {
        Paid::Bag => format!(", {}", p.material.label()),
        Paid::Stash => format!(", {} (in the stash)", p.material.label()),
        Paid::Coins => String::new(),
    };
    format!(
        "{what} challenge done: {} glints{friends}, {} coins{material}",
        p.glints, p.coins
    )
}
