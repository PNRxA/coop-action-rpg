//! Deeds: the game's achievements (docs/DEEDS.md). Pure rules, unit-tested; the page and the hooks
//! are in `nodes/game/deeds.rs`.
//!
//! - [`list`]: the deeds themselves: names, texts, steps, what they give.
//! - [`measure`]: how far a deed is that can be read off the save ([`Count::Save`]), whoever did it
//!   and whenever: these know what was done before there were deeds.
//! - [`notes`]: what only play can count ([`Count::Live`], [`Count::Set`]): any code may
//!   [`notes::add`] to a counter; the game empties the queue once a tick.
//! - [`body`]: the deeds of jumping, falling, floating and running, from the player's body.
//! - [`herald`]: what is said in the feed, and how much of it.
//!
//! **Done** is the account's: the marker of a step, `deed/<id>/<step>`, is one of
//! `Account::milestones`, which every version of the game keeps (0.2.0 too, which knows no deeds) and
//! the log between the two save files moves ([`super::ledger`]). So a step pays its coins once per
//! account, whatever other characters, crashes, reloads or a visit to an older game do. How far one
//! is stands in `Account::deeds`; an older game drops that: what the save shows is read again, a
//! live counter starts again, and what is done stays done.

pub mod body;
pub mod herald;
pub mod list;
pub mod measure;
pub mod notes;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_body;

use super::account::Account;
use super::character::Character;
use super::world::{WorldDef, WorldProgress};

pub use list::DEEDS;
use notes::Note;

/// Headings of the page, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Story,
    Places,
    Bosses,
    Fighting,
    Hands,
    Feet,
    Together,
    Deep,
    Belongings,
    Secrets,
}

impl Group {
    pub const ALL: [Group; 10] = [
        Group::Story,
        Group::Places,
        Group::Bosses,
        Group::Fighting,
        Group::Hands,
        Group::Feet,
        Group::Together,
        Group::Deep,
        Group::Belongings,
        Group::Secrets,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Group::Story => "Story",
            Group::Places => "Places",
            Group::Bosses => "Big ones",
            Group::Fighting => "Fighting",
            Group::Hands => "Skills and trades",
            Group::Feet => "On foot, mostly",
            Group::Together => "Together",
            Group::Deep => "The deep",
            Group::Belongings => "Belongings",
            Group::Secrets => "Shuttered",
        }
    }
}

/// What a step brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gift {
    Coins(u32),
    Dye(&'static str),
    Title(&'static str),
    /// A cosmetic's unlock key. The catalogue names the step as its source, which is what grants it
    /// (`cosmetic_catalog::source_met`).
    Look(&'static str),
    /// A furnishing for each character's room (`lodging::claim_earned`).
    Furnishing(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub need: u32,
    pub gifts: &'static [Gift],
    /// Friends are told.
    pub big: bool,
}

/// How a deed is counted.
#[derive(Clone, Copy)]
pub enum Count {
    /// Read off the save.
    Save(fn(&View) -> u32),
    /// A counter of its own, from the version that brought deeds.
    Live,
    /// Different things, each noted once (`<deed>/<thing>`).
    Set,
}

pub struct Deed {
    /// On the wire (`GameEvent::DeedDone`): never renumber, never use again.
    pub num: u16,
    /// In saves: never rename.
    pub id: &'static str,
    pub group: Group,
    pub name: &'static str,
    /// What to do.
    pub goal: &'static str,
    /// Hidden until it is done: the page shows this instead of name and goal.
    pub riddle: Option<&'static str>,
    pub count: Count,
    pub steps: &'static [Step],
}

/// What a deed can be read off.
pub struct View<'a> {
    pub c: &'a Character,
    pub a: &'a Account,
    pub w: &'a WorldProgress,
    pub world: &'a WorldDef,
}

pub fn deed(id: &str) -> Option<&'static Deed> {
    DEEDS.iter().find(|d| d.id == id)
}

pub fn by_num(num: u16) -> Option<&'static Deed> {
    DEEDS.iter().find(|d| d.num == num)
}

/// The milestone that says step `i` (from 0) of `id` is done and paid.
pub fn marker(id: &str, i: usize) -> String {
    format!("deed/{id}/{}", i + 1)
}

/// The deed and step (from 0) of a marker this build knows.
pub fn read_marker(key: &str) -> Option<(&'static Deed, usize)> {
    let (id, n) = key.strip_prefix("deed/")?.rsplit_once('/')?;
    let d = deed(id)?;
    let i = n.parse::<usize>().ok()?.checked_sub(1)?;
    (i < d.steps.len() && marker(id, i) == key).then_some((d, i))
}

/// Whether the step a cosmetic or furnishing names (`<id>/<step>`) is done.
pub fn step_done(a: &Account, step: &str) -> bool {
    a.milestones.contains(&format!("deed/{step}"))
}

/// The dye or title comes from this step.
pub fn source_of(gift: Gift) -> Option<(&'static Deed, usize)> {
    DEEDS.iter().find_map(|d| {
        let i = d.steps.iter().position(|s| s.gifts.contains(&gift))?;
        Some((d, i))
    })
}

/// A deed brings this cosmetic (its unlock key).
pub fn brings(key: &str) -> bool {
    let gifts = DEEDS.iter().flat_map(|d| d.steps).flat_map(|s| s.gifts);
    gifts
        .into_iter()
        .any(|g| matches!(g, Gift::Look(k) if *k == key))
}

/// Where a gift is from, for the lists of dyes and titles. A shuttered one gives nothing away.
pub fn source_text(d: &Deed, i: usize) -> String {
    match (d.riddle.is_some(), d.steps.len()) {
        (true, _) => "a shuttered deed".to_owned(),
        (_, 1) => format!("the deed \"{}\"", d.name),
        (_, n) => format!("the deed \"{}\", step {} of {n}", d.name, i + 1),
    }
}

impl Deed {
    /// Steps done.
    pub fn done(&self, a: &Account) -> usize {
        (0..self.steps.len())
            .filter(|i| a.milestones.contains(&marker(self.id, *i)))
            .count()
    }

    pub fn finished(&self, a: &Account) -> bool {
        self.done(a) == self.steps.len()
    }

    /// Nothing of it may be said yet but its riddle.
    pub fn shut(&self, a: &Account) -> bool {
        self.riddle.is_some() && self.done(a) == 0
    }

    /// What the last step needs.
    pub fn most(&self) -> u32 {
        self.steps.last().map_or(1, |s| s.need)
    }

    /// The step under way (the last one when all are done).
    pub fn next(&self, a: &Account) -> usize {
        let open = |i: &usize| !a.milestones.contains(&marker(self.id, *i));
        (0..self.steps.len())
            .find(open)
            .unwrap_or(self.steps.len() - 1)
    }

    /// How far it is: what is stored, or more where a step is known to be done (an older game drops
    /// the counters).
    pub fn progress(&self, a: &Account) -> u32 {
        let done = (0..self.steps.len())
            .filter(|i| a.milestones.contains(&marker(self.id, *i)))
            .map(|i| self.steps[i].need)
            .max()
            .unwrap_or(0);
        self.stored(a).max(done)
    }

    fn stored(&self, a: &Account) -> u32 {
        match self.count {
            Count::Set => {
                let prefix = format!("{}/", self.id);
                let of = a.deeds.range(prefix.clone()..);
                of.take_while(|(k, _)| k.starts_with(&prefix)).count() as u32
            }
            _ => a.deeds.get(self.id).copied().unwrap_or(0),
        }
    }

    /// The share of the step under way that is done, 0 to 1.
    pub fn share(&self, a: &Account) -> f32 {
        let s = &self.steps[self.next(a)];
        (self.progress(a) as f32 / s.need.max(1) as f32).min(1.0)
    }
}

/// Takes in what play has noted. True if a counter moved.
pub fn count(a: &mut Account, notes: impl IntoIterator<Item = Note>) -> bool {
    let mut moved = false;
    for n in notes {
        let Some(d) = deed(n.id()) else { continue };
        match n {
            Note::Add(..) | Note::Best(..) => {
                // (From the step that is known to be done, if an older game dropped the counter.)
                let was = d.progress(a);
                let now = match n {
                    Note::Add(_, by) => was.saturating_add(by),
                    Note::Best(_, n) => was.max(n),
                    Note::Thing(..) => was,
                };
                let now = now.min(d.most());
                if now > was {
                    a.deeds.insert(d.id.to_owned(), now);
                    moved = true;
                }
            }
            Note::Thing(id, what) => {
                // (What a full set still meets isn't kept.)
                if d.stored(a) < d.most() {
                    moved |= a.deeds.insert(format!("{id}/{what}"), 1).is_none();
                }
            }
        }
    }
    moved
}

/// Reads off the save what can be, and keeps the best any character came to. True if that changed.
pub fn look(a: &mut Account, c: &Character, w: &WorldProgress, world: &WorldDef) -> bool {
    let mut better: Vec<(&'static str, u32)> = Vec::new();
    {
        let v = View { c, a, w, world };
        for d in DEEDS {
            if let Count::Save(f) = d.count
                && !d.finished(a)
            {
                let n = f(&v).min(d.most());
                if n > d.stored(a) {
                    better.push((d.id, n));
                }
            }
        }
    }
    let changed = !better.is_empty();
    for (id, n) in better {
        a.deeds.insert(id.to_owned(), n);
    }
    changed
}

/// Whether [`claim`] would find something.
pub fn due(a: &Account) -> bool {
    DEEDS.iter().any(|d| {
        let n = d.progress(a);
        (0..d.steps.len()).any(|i| n >= d.steps[i].need && !a.milestones.contains(&marker(d.id, i)))
    }) || missing(a)
}

/// A dye or title of a done step isn't there (an older game doesn't know it and dropped it).
fn missing(a: &Account) -> bool {
    given(a).any(|g| match g {
        Gift::Dye(d) => !a.dyes.contains(d),
        Gift::Title(t) => !a.titles.contains(t),
        _ => false,
    })
}

fn given(a: &Account) -> impl Iterator<Item = Gift> + '_ {
    DEEDS.iter().flat_map(move |d| {
        d.steps
            .iter()
            .enumerate()
            .filter(|(i, _)| a.milestones.contains(&marker(d.id, *i)))
            .flat_map(|(_, s)| s.gifts.iter().copied())
    })
}

/// A step just done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Done {
    pub num: u16,
    pub step: usize,
}

impl Done {
    pub fn deed(&self) -> &'static Deed {
        by_num(self.num).unwrap_or(&DEEDS[0])
    }

    pub fn step(&self) -> &'static Step {
        &self.deed().steps[self.step]
    }

    pub fn coins(&self) -> u32 {
        let coins = |g: &Gift| if let Gift::Coins(n) = g { *n } else { 0 };
        self.step().gifts.iter().map(coins).sum()
    }
}

/// Marks and pays every step that is reached: coins to `c`, dyes and titles to the account (looks
/// and furnishings follow the marker by themselves). Run it inside `ledger::both`.
pub fn claim(a: &mut Account, c: &mut Character) -> Vec<Done> {
    let mut out = Vec::new();
    // (One done may finish another, which counts deeds.)
    loop {
        let before = out.len();
        for d in DEEDS {
            let n = d.progress(a);
            for (step, s) in d.steps.iter().enumerate() {
                if n < s.need || !a.milestones.insert(marker(d.id, step)) {
                    continue;
                }
                let done = Done { num: d.num, step };
                c.coins = c.coins.saturating_add(done.coins());
                out.push(done);
            }
        }
        measure::recount(a);
        if out.len() == before {
            break;
        }
    }
    let gifts: Vec<Gift> = given(a).collect();
    for g in gifts {
        match g {
            Gift::Dye(d) => _ = a.dyes.insert(d.to_owned()),
            Gift::Title(t) => _ = a.titles.insert(t.to_owned()),
            _ => {}
        }
    }
    out
}

/// Deeds finished, and how many there are. (A shuttered one is counted: the page says "???".)
pub fn total(a: &Account) -> (usize, usize) {
    let done = DEEDS.iter().filter(|d| d.finished(a)).count();
    (done, DEEDS.len())
}

impl Gift {
    /// "60 coins", "Paprika (dye)", "Usually Elsewhere (title)", "Tin Mug (hip)".
    pub fn describe(self) -> String {
        let (name, what) = match self {
            Gift::Coins(n) => return format!("{n} coins"),
            Gift::Dye(id) => {
                let d = super::cosmetics::dye(id);
                (d.map_or(id, |d| d.name).to_owned(), "dye")
            }
            Gift::Title(id) => {
                let t = super::compendium::title_name(id);
                (t.unwrap_or(id).to_owned(), "title")
            }
            Gift::Look(key) => {
                let what = match key.split_once('/') {
                    Some(("badge", _)) => "badge",
                    Some(("plate", _)) => "title style",
                    Some(("stance", _)) => "stance",
                    Some(("item", id)) => match id.split('_').next() {
                        Some("headgear") => "hat",
                        Some("cape") => "back",
                        Some("hip") => "hip",
                        Some("face") => "face",
                        _ => "look",
                    },
                    _ => "look",
                };
                let name = super::cosmetic_catalog::key_name(key);
                (name.unwrap_or_else(|| key.to_owned()), what)
            }
            Gift::Furnishing(key) => {
                let d = super::lodging::catalog::catalog().get(key);
                let name = d.map_or(key, |d| d.name.as_str());
                (name.to_owned(), "furnishing")
            }
        };
        format!("{name} ({what})")
    }
}

/// The tracked deed's line under the quests: "Not There 37/100". None when it is done, unknown or
/// still shuttered.
pub fn tracked_line(a: &Account, c: &Character) -> Option<String> {
    let d = deed(c.deed.as_deref()?)?;
    if d.finished(a) || d.shut(a) {
        return None;
    }
    let need = d.steps[d.next(a)].need;
    Some(if need == 1 {
        format!("Deed: {}", d.name)
    } else {
        format!("Deed: {} {}/{need}", d.name, d.progress(a).min(need))
    })
}
