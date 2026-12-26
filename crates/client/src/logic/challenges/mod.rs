//! Daily and weekly challenges: three small goals a day and three bigger ones a week, picked to
//! suit the character, paid in **glints** (chips of lamp glass) that buy looks and nothing else.
//!
//! - this module: goals, what happened ([`Deed`]), the saved parts and what things pay ([`PAY`]);
//! - [`pool`]: what a character can do now ([`Known`]) and the templates sets are picked from;
//! - [`board`]: rolling sets, counting deeds, paying, the rows the page shows;
//! - [`shop`]: what glints buy;
//! - `walk`: which zones a character can get to alone.
//!
//! Each character has its own sets and progress (`Character::challenges`); the account holds the
//! glints and the ledger (`Account::challenges`): a slot (day or week, index) pays once per
//! account, whichever character finishes it. Days are UTC days of the shared clock
//! (`shop::shared_day`); weeks are the Sounding's (`sounding::week_of`), so they follow from the
//! day and the two never disagree.

pub mod board;
pub mod pool;
pub mod shop;
#[cfg(test)]
pub(crate) mod tests;
mod walk;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::items::{DefId, item_def};

pub use board::{
    AlreadyPaid, Done, Paid, Payout, Row, on_deed, pay, see, stale, unpaid, view, wants,
};
pub use pool::Known;

/// Challenges in a set, a day's or a week's.
pub const SLOTS: usize = 3;
/// They open once this many zones with foes are known (and not far above the character).
pub const OPENS_AT_ZONES: usize = 3;
/// ... and the character has seen something of the game: its first quests belong to the story. (One
/// who has sets already, from before this rule, goes on with them: [`may_open`].)
pub const OPENS_AT_COMBAT: u16 = 5;
/// What the page says before that.
pub const NOT_OPEN: &str = "Challenges open at Combat 5, once you know three places with foes.";
/// Whether sets may be rolled for a character of this Combat level: at [`OPENS_AT_COMBAT`], and for
/// whoever has had some.
pub fn may_open(c: &CharChallenges, combat: u16) -> bool {
    combat >= OPENS_AT_COMBAT || !c.daily.is_empty() || !c.weekly.is_empty()
}

/// Said wherever the bonus is explained: company helps, nobody needs it.
pub const FRIENDS_TEXT: &str = "Every challenge can be done alone. Do at least half of one with a friend in your zone for half as many glints again.";

/// What finishing one pays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pay {
    pub glints: u32,
    /// Coins, percent of a bounty at the character's Combat level.
    pub bounty_pct: u32,
    /// Units of one material (min, max).
    pub material: (u16, u16),
}

/// The daily and the weekly pay. No XP and no gear. A day's three pay less than half of the day's
/// three bounties (`logic/exploits.rs`).
pub const PAY: [Pay; 2] = [
    Pay {
        glints: 10,
        bounty_pct: 40,
        material: (1, 2),
    },
    Pay {
        glints: 30,
        bounty_pct: 100,
        material: (3, 3),
    },
];
/// Glints of one done with friends, percent.
pub const FRIENDS_PCT: u32 = 150;

/// Entries the ledger keeps, the latest paid ones (21 days, 10 weeks).
pub const DAILY_KEPT: usize = 64;
pub const WEEKLY_KEPT: usize = 32;
/// Most glints an account can hold.
pub const MAX_GLINTS: u32 = 999_999;

/// The week a day is in (`sounding::week_of` of any second of it).
pub fn week_of_day(day: u32) -> u32 {
    day / 7
}

// ---------------------------------------------------------------------------------------------
// Named foes
// ---------------------------------------------------------------------------------------------

/// A rare foe or mini-boss with a name of its own.
///
/// To add one: append it to [`NAMED`] with the zones it can turn up in, and send
/// [`Deed::Named`] with its `id` (besides the ordinary [`Deed::Kill`]) when the party fells it.
/// The pool does the rest: it is offered, daily and weekly, to characters who know one of its
/// zones. It must be there for a lone player who goes looking, on any day. Ids are saved: never
/// rename one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named {
    pub id: &'static str,
    pub name: &'static str,
    /// Zone ids.
    pub zones: &'static [&'static str],
}

/// The mini-bosses (docs/MINIBOSSES.md): each always sleeps in its place, and is back after a rest. Not
/// the rare foes, which one may look for all week in vain.
pub const NAMED: &[Named] = &[
    Named {
        id: "tollbar",
        name: "Old Tollbar",
        zones: &["mossgate_walk"],
    },
    Named {
        id: "tangle",
        name: "Mother Tangle",
        zones: &["rootwound"],
    },
    Named {
        id: "clapper",
        name: "the Cracked Bell",
        zones: &["sunken_belfry"],
    },
    Named {
        id: "siphon",
        name: "Old Siphon",
        zones: &["ivy_cistern"],
    },
    Named {
        id: "eavesdrop",
        name: "the Eavesdropper",
        zones: &["whisper_nook"],
    },
    Named {
        id: "wickweaver",
        name: "Wickweaver",
        zones: &["hollow_drop"],
    },
    Named {
        id: "sevenfold",
        name: "Sevenfold",
        zones: &["prism_chimney"],
    },
    Named {
        id: "echoheron",
        name: "the Twice-Heard",
        zones: &["echo_pools"],
    },
    Named {
        id: "clutchstone",
        name: "Clutchstone",
        zones: &["geode_hollow"],
    },
    Named {
        id: "snuffer",
        name: "the Snuffer",
        zones: &["glimmer_hall"],
    },
    Named {
        id: "grist",
        name: "Foreman Grist",
        zones: &["cinder_gate"],
    },
    Named {
        id: "slagwife",
        name: "the Slagwife",
        zones: &["slag_galleries"],
    },
    Named {
        id: "wheeze",
        name: "Wheeze",
        zones: &["bellows_shaft"],
    },
    Named {
        id: "gantry",
        name: "Old Gantry",
        zones: &["crucible_hall"],
    },
    Named {
        id: "strongbox",
        name: "the Strongbox",
        zones: &["ember_vault"],
    },
    Named {
        id: "kiteabbot",
        name: "the Kite-Abbot",
        zones: &["gale_stair"],
    },
    Named {
        id: "weathercock",
        name: "the Weathercock",
        zones: &["windbreak_gallery"],
    },
    Named {
        id: "cantor",
        name: "Cantor Nine",
        zones: &["chime_spires"],
    },
    Named {
        id: "standard",
        name: "the Last Standard",
        zones: &["banner_bridges"],
    },
    Named {
        id: "heldbreath",
        name: "the Held Breath",
        zones: &["breathing_hall"],
    },
    Named {
        id: "saintnobody",
        name: "Saint Nobody",
        zones: &["hollow_reliquary"],
    },
    Named {
        id: "saltwidow",
        name: "the Salt Widow",
        zones: &["weeping_steps"],
    },
    Named {
        id: "sluicejaw",
        name: "Sluicejaw",
        zones: &["tidelocks"],
    },
    Named {
        id: "figurehead",
        name: "the Figurehead",
        zones: &["wreckers_row"],
    },
    Named {
        id: "ferrymaster",
        name: "the Ferrymaster",
        zones: &["pearl_cellar"],
    },
    Named {
        id: "divernought",
        name: "Diver Nought",
        zones: &["bell_deeps"],
    },
    Named {
        id: "stairwright",
        name: "the Stairwright",
        zones: &["loose_stair"],
    },
    Named {
        id: "upstairs",
        name: "the Upstairs Neighbour",
        zones: &["upside_row"],
    },
    Named {
        id: "linewalker",
        name: "the Linewalker",
        zones: &["slack_lines"],
    },
    Named {
        id: "assayer",
        name: "the Assayer",
        zones: &["assay_room"],
    },
    Named {
        id: "deadweight",
        name: "Deadweight",
        zones: &["long_plumb"],
    },
    Named {
        id: "bellpull",
        name: "Old Bellpull",
        zones: &["long_rope"],
    },
    Named {
        id: "wingchair",
        name: "the Good Chair",
        zones: &["covered_rooms"],
    },
    Named {
        id: "housemartlet",
        name: "the Lodger",
        zones: &["rafter_walk"],
    },
    Named {
        id: "tallboy",
        name: "the Tallboy",
        zones: &["lumber_room"],
    },
    Named {
        id: "halfpast",
        name: "Half-Past",
        zones: &["clock_case"],
    },
];

// ---------------------------------------------------------------------------------------------
// Goals and deeds
// ---------------------------------------------------------------------------------------------

/// What a challenge is about. No two of a set share one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Fight,
    Style,
    Explore,
    Craft,
    Trial,
    Depths,
    Boss,
    Together,
    Music,
}

/// What to do. Saved: append only, never rename. (A goal this build doesn't know is dropped on
/// load and its slot picked again.)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    /// Defeat foes of a kind (`enemies.json` key). Party kills count.
    Kind { kind: String, count: u32 },
    /// Defeat foes in a biome (`Biome::id`). Party kills count.
    Band { biome: String, count: u32 },
    /// Defeat elites. Party kills count.
    Elites { count: u32 },
    /// Defeat foes you hit with a weapon skill's weapon (`skills.json` id).
    Style { skill: String, count: u32 },
    /// Land hits while off the ground.
    Air { count: u32 },
    /// Defeat foes in a row without being hit (progress: the best run).
    Unhurt { count: u32 },
    /// Defeat foes an ability of yours hit.
    Ability { count: u32 },
    /// Go into different zones other than Lanternrest.
    Visit { count: u32 },
    /// Go into one zone (`name`: what it is called).
    Reach { zone: String, name: String },
    /// Gather units with a gathering skill.
    Gather { skill: String, count: u32 },
    /// Craft with a production skill.
    Craft { skill: String, count: u32 },
    /// Clear Lantern Trials, any of them.
    Trials { count: u32 },
    /// Clear one trial (`TrialKind::key`).
    Trial { trial: String },
    /// Clear the week's featured trial.
    Featured,
    /// Clear fathoms of the Sounding.
    Fathoms { count: u32 },
    /// Defeat a boss again. Party kills count.
    Boss { kind: String },
    /// See world events through.
    Events { count: u32 },
    /// Hand in bounties.
    Bounties { count: u32 },
    /// Defeat a named foe ([`NAMED`]). Party kills count.
    Named { id: String },
    /// Play written tunes through, any of them.
    Tunes { count: u32 },
}

/// Something that happened, as the game reports it to [`on_deed`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    /// A foe fell in the player's zone, to anyone in the party.
    Kill(Kill),
    /// The player's hit landed on a foe while the player was off the ground.
    AirHit,
    /// Something hurt the player.
    Hurt,
    /// The player went into a zone. Send it before [`see`], so the zone a set is first rolled in
    /// doesn't count for it. Not for a session that starts in a zone.
    Zone {
        id: String,
        /// It isn't the start zone (`!ZoneDef::start`).
        below: bool,
    },
    /// Units the player gathered with a gathering skill.
    Gather { skill: String, count: u32 },
    /// Crafts the player made with a production skill.
    Craft { skill: String, count: u32 },
    /// The player cleared a trial (once per run: `TrialSave::record` returned something).
    Trial {
        trial: String,
        /// The day the run began (left its lobby): it counts for that day's set too.
        began: u32,
        /// The week whose featured trial it was: the run's own (`WeekLock`), if it was one.
        featured: Option<u32>,
    },
    /// The player cleared a fathom (once per run and depth: `SoundingSave::cleared`).
    Fathom,
    /// A world event the player had a part in reached its goal.
    Event,
    /// The player handed in a bounty.
    Bounty,
    /// A named foe fell in the player's zone, to anyone in the party.
    Named { id: String },
    /// The player played a written tune through well (`Finished::learned`), in a time it can be
    /// played in ([`in_tempo`]).
    Tune,
}

/// Whether a written tune of `secs` seconds can have been played through in the `since` seconds
/// after the one before it. Without a beat the notes may come as fast as one likes, and on a drum
/// any stroke is right: drumming on the keys is not playing it.
pub fn in_tempo(since: f64, secs: f64) -> bool {
    since >= secs / 2.0
}

/// A fallen foe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kill {
    /// `enemies.json` key.
    pub kind: String,
    /// `Biome::id` of the zone.
    pub biome: String,
    pub elite: bool,
    pub boss: bool,
    /// Called up by another foe (hushmotes, a boss's helpers): there is no end of them, so they
    /// never count.
    pub summoned: bool,
    /// The player hit it.
    pub mine: bool,
    /// Weapon skills (`skills.json` ids) the player hit it with, the last blow's included.
    pub styles: Vec<String>,
    /// An ability of the player's hit it.
    pub by_ability: bool,
}

impl Goal {
    /// How much it takes.
    pub fn count(&self) -> u32 {
        match self {
            Goal::Kind { count, .. }
            | Goal::Band { count, .. }
            | Goal::Elites { count }
            | Goal::Style { count, .. }
            | Goal::Air { count }
            | Goal::Unhurt { count }
            | Goal::Ability { count }
            | Goal::Visit { count }
            | Goal::Gather { count, .. }
            | Goal::Craft { count, .. }
            | Goal::Trials { count }
            | Goal::Fathoms { count }
            | Goal::Events { count }
            | Goal::Bounties { count }
            | Goal::Tunes { count } => *count,
            Goal::Reach { .. }
            | Goal::Trial { .. }
            | Goal::Featured
            | Goal::Boss { .. }
            | Goal::Named { .. } => 1,
        }
    }

    pub fn category(&self) -> Category {
        match self {
            Goal::Kind { .. }
            | Goal::Band { .. }
            | Goal::Elites { .. }
            | Goal::Unhurt { .. }
            | Goal::Named { .. } => Category::Fight,
            Goal::Style { .. } | Goal::Air { .. } | Goal::Ability { .. } => Category::Style,
            Goal::Visit { .. } | Goal::Reach { .. } => Category::Explore,
            Goal::Gather { .. } | Goal::Craft { .. } => Category::Craft,
            Goal::Trials { .. } | Goal::Trial { .. } | Goal::Featured => Category::Trial,
            Goal::Fathoms { .. } => Category::Depths,
            Goal::Boss { .. } => Category::Boss,
            Goal::Events { .. } | Goal::Bounties { .. } => Category::Together,
            Goal::Tunes { .. } => Category::Music,
        }
    }

    /// The goal without its count: two with the same one are the same thing to do.
    pub fn key(&self) -> String {
        match self {
            Goal::Kind { kind, .. } => format!("kind/{kind}"),
            Goal::Band { biome, .. } => format!("band/{biome}"),
            Goal::Elites { .. } => "elites".into(),
            Goal::Style { skill, .. } => format!("style/{skill}"),
            Goal::Air { .. } => "air".into(),
            Goal::Unhurt { .. } => "unhurt".into(),
            Goal::Ability { .. } => "ability".into(),
            Goal::Visit { .. } => "visit".into(),
            Goal::Reach { zone, .. } => format!("reach/{zone}"),
            Goal::Gather { skill, .. } => format!("gather/{skill}"),
            Goal::Craft { skill, .. } => format!("craft/{skill}"),
            Goal::Trials { .. } => "trials".into(),
            Goal::Trial { trial } => format!("trial/{trial}"),
            Goal::Featured => "featured".into(),
            Goal::Fathoms { .. } => "fathoms".into(),
            Goal::Boss { kind } => format!("boss/{kind}"),
            Goal::Events { .. } => "events".into(),
            Goal::Bounties { .. } => "bounties".into(),
            Goal::Named { id } => format!("named/{id}"),
            Goal::Tunes { .. } => "tunes".into(),
        }
    }

    /// Whether what it names exists in this build (a save from another one may name more).
    fn is_known(&self) -> bool {
        let skill = |s: &str| super::skills::skills().skill(s).is_some();
        match self {
            Goal::Kind { kind, .. } | Goal::Boss { kind } => {
                super::enemy_ai::kind_id(kind).is_some()
            }
            Goal::Band { biome, .. } => super::zone::Biome::parse(biome).is_some(),
            Goal::Style { skill: s, .. }
            | Goal::Gather { skill: s, .. }
            | Goal::Craft { skill: s, .. } => skill(s),
            Goal::Trial { trial } => super::trials::TrialKind::ALL
                .iter()
                .any(|k| k.key() == trial),
            Goal::Named { id } => NAMED.iter().any(|n| n.id == id),
            Goal::Reach { zone, .. } => super::balance::balance().zone_levels.contains_key(zone),
            _ => true,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The saved parts
// ---------------------------------------------------------------------------------------------

/// One challenge of a set, as it was picked, and how far it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    /// Its slot (0..[`SLOTS`]).
    pub index: u8,
    pub goal: Goal,
    #[serde(default)]
    pub progress: u32,
    /// Steps of `progress` made with another player in the zone.
    #[serde(default)]
    pub with_friends: u32,
    /// The current run ([`Goal::Unhurt`]).
    #[serde(default)]
    pub run: u32,
    /// Zones already counted ([`Goal::Visit`]).
    #[serde(default)]
    pub seen: Vec<String>,
    /// The material it pays.
    pub material: (DefId, u16),
    /// Finished and dealt with: paid, or refused because the slot had paid someone before. Kept
    /// here because the account's ledger forgets old payments. A save without it: `false`, and
    /// the ledger is asked again.
    #[serde(default)]
    pub settled: bool,
}

impl Challenge {
    /// As it is picked, nothing done yet.
    pub fn new(index: u8, goal: Goal, material: (DefId, u16)) -> Self {
        Self {
            index,
            goal,
            progress: 0,
            with_friends: 0,
            run: 0,
            seen: Vec::new(),
            material,
            settled: false,
        }
    }

    /// Finished, and its pay is still to come.
    pub fn owed(&self) -> bool {
        self.done() && !self.settled
    }

    pub fn done(&self) -> bool {
        self.progress >= self.goal.count()
    }

    /// At least half of what was done so far was done in company.
    pub fn in_company(&self) -> bool {
        self.with_friends > 0 && self.with_friends * 2 >= self.progress
    }

    /// Clamped to what the game writes; `false`: nothing this build can use.
    fn sanitize(&mut self) -> bool {
        let n = self.goal.count();
        if usize::from(self.index) >= SLOTS
            || !(1..=MAX_COUNT).contains(&n)
            || !self.goal.is_known()
            || item_def(self.material.0).is_none()
        {
            return false;
        }
        self.progress = self.progress.min(n);
        self.with_friends = self.with_friends.min(self.progress);
        self.run = self.run.min(n);
        self.seen.truncate(n as usize);
        self.material.1 = self.material.1.clamp(1, PAY[1].material.1);
        self.settled &= self.done();
        true
    }
}

/// Far above any count the pool gives.
const MAX_COUNT: u32 = 1000;

/// A day's or a week's challenges.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Set {
    /// The day or week it belongs to.
    pub when: u32,
    #[serde(deserialize_with = "lenient")]
    pub list: Vec<Challenge>,
}

/// Most sets kept: the current one and its neighbours (yesterday's begun ones, a clock that went
/// back), and older ones with something finished that was never paid ([`Challenge::owed`]).
const SETS_KEPT: usize = 16;

/// A character's challenges (`Character::challenges`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct CharChallenges {
    pub daily: Vec<Set>,
    pub weekly: Vec<Set>,
}

/// A slot the account was paid for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Day or week.
    pub when: u32,
    pub index: u8,
    /// The character it was paid to.
    pub by: String,
}

/// The account's side (`Account::challenges`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct AcctChallenges {
    pub glints: u32,
    /// What was paid, oldest payment first (payment, not day: a clock that was once far ahead
    /// must not push out what is paid now).
    pub daily: Vec<Entry>,
    pub weekly: Vec<Entry>,
}

/// The entries of a list this build can read; the others are left out, not an error.
fn entries<T: serde::de::DeserializeOwned>(v: &Value) -> Vec<T> {
    v.as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .filter_map(|x| serde_json::from_value(x.clone()).ok())
            .collect()
    })
}

fn lenient<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    Ok(entries(&Value::deserialize(d)?))
}

fn keep_last<T>(v: &mut Vec<T>, n: usize) {
    v.drain(..v.len().saturating_sub(n));
}

impl From<Value> for CharChallenges {
    fn from(v: Value) -> Self {
        let mut c = Self {
            daily: entries(&v["daily"]),
            weekly: entries(&v["weekly"]),
        };
        for sets in [&mut c.daily, &mut c.weekly] {
            keep_last(sets, SETS_KEPT);
            for s in sets.iter_mut() {
                let mut taken = [false; SLOTS];
                s.list.retain_mut(|c| {
                    c.sanitize() && !std::mem::replace(&mut taken[usize::from(c.index)], true)
                });
            }
        }
        c
    }
}

impl From<Value> for AcctChallenges {
    fn from(v: Value) -> Self {
        let mut a = Self {
            glints: v["glints"].as_u64().unwrap_or(0).min(MAX_GLINTS.into()) as u32,
            daily: entries(&v["daily"]),
            weekly: entries(&v["weekly"]),
        };
        keep_last(&mut a.daily, DAILY_KEPT);
        keep_last(&mut a.weekly, WEEKLY_KEPT);
        a
    }
}

/// A paid slot in the log of moves between the two files (`logic/ledger.rs`):
/// `daily/<day>/<index>/<by>`.
fn read_paid(key: &str) -> Option<(bool, u32, u8, &str)> {
    let mut parts = key.splitn(4, '/');
    let weekly = match parts.next()? {
        "daily" => false,
        "weekly" => true,
        _ => return None,
    };
    let (when, index) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some((weekly, when, index, parts.next()?))
}

impl CharChallenges {
    /// The account paid this slot to the character: done and settled, also in an older save.
    pub fn settle_paid(&mut self, key: &str) {
        let Some((weekly, when, index, _)) = read_paid(key) else {
            return;
        };
        let sets = if weekly {
            &mut self.weekly
        } else {
            &mut self.daily
        };
        for s in sets.iter_mut().filter(|s| s.when == when) {
            for c in s.list.iter_mut().filter(|c| c.index == index) {
                c.progress = c.goal.count();
                c.settled = true;
            }
        }
    }
}

impl AcctChallenges {
    /// Every paid slot, as [`Self::note_paid`] reads it.
    pub fn paid(&self) -> impl Iterator<Item = String> + '_ {
        [("daily", &self.daily), ("weekly", &self.weekly)]
            .into_iter()
            .flat_map(|(what, l)| l.iter().map(move |e| (what, e)))
            .map(|(what, e)| format!("{what}/{}/{}/{}", e.when, e.index, e.by))
    }

    pub fn note_paid(&mut self, key: &str) {
        if let Some((weekly, when, index, by)) = read_paid(key) {
            self.note(weekly, when, index, by);
        }
    }

    fn ledger(&self, weekly: bool) -> &Vec<Entry> {
        if weekly { &self.weekly } else { &self.daily }
    }

    /// Who was paid for a slot, if anyone was.
    pub fn paid_by(&self, weekly: bool, when: u32, index: u8) -> Option<&str> {
        self.ledger(weekly)
            .iter()
            .find(|e| (e.when, e.index) == (when, index))
            .map(|e| e.by.as_str())
    }

    /// Notes a payment; `false` if the slot was paid before.
    fn note(&mut self, weekly: bool, when: u32, index: u8, by: &str) -> bool {
        if self.paid_by(weekly, when, index).is_some() {
            return false;
        }
        let e = Entry {
            when,
            index,
            by: by.to_owned(),
        };
        let (list, n) = if weekly {
            (&mut self.weekly, WEEKLY_KEPT)
        } else {
            (&mut self.daily, DAILY_KEPT)
        };
        list.push(e);
        keep_last(list, n);
        true
    }
}
