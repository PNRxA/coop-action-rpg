//! Daily and weekly challenges in play (rules: `logic/challenges/`): rolling the sets, counting
//! what the player does, paying, and the pages (list and glint shelf), which are tabs of the
//! station screens (`game/station.rs`): the character menu's `Challenges` and the Bounty Board.
//!
//! - **Rolling** ([`Game::challenges_frame`]): twice a second it asks whether today's sets are
//!   there; it runs while a menu pauses solo play too, so an open page turns with the day.
//!   Online nothing is rolled or counted before the server's clock is known (`Welcome`).
//! - **Counting** ([`Game::challenges_deed`]): most deeds come out of the quest event queue
//!   ([`Game::challenges_quest_events`]). Kills come from `enc_kill_rewards`, behind its guard
//!   against a death reported twice; what we hit a foe with is kept here ([`Marks`]) until it
//!   falls or we leave the zone. Online a zone we went into counts a few seconds later
//!   ([`Game::challenges_settle_arrival`]): only then is it known who else is there.
//! - **Paying** ([`Game::challenges_finish`]): glints and the paid slot are the account's, coins,
//!   material and `settled` the character's: a move between the two files (`logic/ledger.rs`), so
//!   a crash between their saves neither loses any of it nor pays twice. When the account can't be written (made by a newer version, a full disk)
//!   nothing is paid at all: the challenge stays done and is paid at a later session's start.
//!
//! Test hooks: `--challenge-day=N`, `--challenge-turn=SECS`, `--challenge-set=<goal,...>`,
//! `--challenge-glints=N` (docs/DEVELOPMENT.md). Everything logs as `[challenge] ...`.

use std::collections::{BTreeSet, HashMap};

use coop_protocol::{EntityId, Rgba8};
use godot::prelude::*;

use super::econ::{now_day, own_day, server_now, ui_event};
use super::station::{Act, Entry, Icon, Key, Screen};
use super::{Game, Session};
use crate::logic::bounties;
use crate::logic::challenges::shop::{self as shelf, What};
use crate::logic::challenges::{
    self as rules, Challenge, Deed, Done, FRIENDS_TEXT, Goal, Kill, Known, NOT_OPEN,
    OPENS_AT_COMBAT, OPENS_AT_ZONES, Row, SLOTS, Set, week_of_day,
};
use crate::logic::cosmetic_catalog::{Extra, catalog};
use crate::logic::cosmetics;
use crate::logic::deeds::notes;
use crate::logic::items::item_def;
use crate::logic::music::tunes;
use crate::logic::quests::QuestEvent;
use crate::logic::quests::data::MusicDeed;
use crate::logic::shop::{DAY_SECS, day_number};
use crate::logic::zone::ObjKind;
use crate::nodes::theme;

/// Seconds between looks at the day and the open page.
const CHECK_EVERY: f64 = 0.5;
/// Progress is on disk this long after it was made, at the latest.
const SAVE_AFTER: f64 = 2.0;
/// Seconds after we arrive in a zone in which a friend who is there, or comes after us, makes it
/// a step in company.
const ARRIVAL: f64 = 5.0;

/// A zone we went into online that wasn't counted yet.
struct Arrival {
    id: String,
    /// It isn't the start zone.
    below: bool,
    /// The day we came in.
    day: u32,
    /// Seconds until it counts as gone to alone.
    left: f64,
}

/// What we hit a living foe with.
#[derive(Debug, Default)]
struct Marks {
    styles: BTreeSet<String>,
    ability: bool,
    /// The last thing that hit it: our bare hands; its own shot, sent back.
    bare: bool,
    own_shot: bool,
}

/// What a look at the pool depends on: asked again only when it changes.
type Seen = (u32, usize, u16);

/// Challenge state on `Game`.
#[derive(Default)]
pub(super) struct ChalState {
    hooks: Option<Hooks>,
    /// Real seconds of this session, menus included.
    clock: f64,
    /// The day the session began on (`--challenge-turn`).
    day0: u32,
    started: bool,
    check_t: f64,
    /// Times the Challenges screen was opened this session.
    opened: u32,
    /// Seconds until the progress made is saved.
    save_t: Option<f64>,
    seen: Option<Seen>,
    known: Known,
    /// The name of the zone with the Sounding's well, once the character has been there.
    well: Option<String>,
    marks: HashMap<EntityId, Marks>,
    arrival: Option<Arrival>,
    /// When the last written tune was over (`clock`).
    tune_t: f64,
    /// What the open page's details say.
    details: Vec<(String, Color)>,
}

/// The two pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    List,
    Shelf,
}

/// The page on tab `tab` of a station screen, if it is one of ours.
pub(super) fn page(screen: Screen, tab: usize) -> Option<Page> {
    match (screen, tab) {
        (Screen::Challenges, 0) | (Screen::Board, 1) => Some(Page::List),
        (Screen::Challenges, 1) | (Screen::Board, 2) => Some(Page::Shelf),
        _ => None,
    }
}

/// What else the day has to offer, under the challenges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Also {
    /// Not open yet.
    Soon,
    Bounty(usize),
    Trial,
    Sounding,
    /// The Sounding's well is still to be found.
    Deeper,
}

// ---------------------------------------------------------------------------------------------
// Test hooks
// ---------------------------------------------------------------------------------------------

#[derive(Default, Clone)]
pub(crate) struct Hooks {
    day: Option<u32>,
    turn: Option<f64>,
    set: Vec<Goal>,
    glints: Option<u32>,
}

impl Hooks {
    fn from_args() -> Self {
        let args = godot::classes::Os::singleton().get_cmdline_user_args();
        let arg = |k: &str| {
            let mut a = args.as_slice().iter().map(|a| a.to_string());
            a.find_map(|a| a.strip_prefix(k).map(str::to_owned))
        };
        let num = |k: &str| arg(k).and_then(|v| v.parse().ok());
        Self {
            day: num("--challenge-day="),
            turn: arg("--challenge-turn=").and_then(|v| v.parse().ok()),
            set: goals(&arg("--challenge-set=").unwrap_or_default()),
            glints: num("--challenge-glints="),
        }
    }
}

/// `--challenge-set`: goals as [`Goal::key`] writes them, with `:N` for how many
/// (`kind/shellgrub:3,air:5,reach/rootwound`).
fn goals(text: &str) -> Vec<Goal> {
    let mut out = Vec::new();
    for g in text.split(',').map(str::trim).filter(|g| !g.is_empty()) {
        match goal(g) {
            // (A daily has no featured trial: it is the week's.)
            Some(Goal::Featured) => {
                godot_error!(
                    "[challenge] --challenge-set: `featured` is a weekly goal, use trial/<key>"
                )
            }
            Some(g) => out.push(g),
            None => godot_error!("[challenge] --challenge-set: no goal `{g}`"),
        }
    }
    out.truncate(SLOTS);
    out
}

fn goal(text: &str) -> Option<Goal> {
    let (key, count) = match text.split_once(':') {
        Some((k, n)) => (k, n.parse().ok().filter(|n| *n > 0)?),
        None => (text, 1),
    };
    let (what, id) = key.split_once('/').unwrap_or((key, ""));
    let id = id.to_owned();
    Some(match what {
        "kind" => Goal::Kind { kind: id, count },
        "band" => Goal::Band { biome: id, count },
        "elites" => Goal::Elites { count },
        "style" => Goal::Style { skill: id, count },
        "air" => Goal::Air { count },
        "unhurt" => Goal::Unhurt { count },
        "ability" => Goal::Ability { count },
        "visit" => Goal::Visit { count },
        "reach" => Goal::Reach {
            name: super::travel::world_def()
                .zone(&id)
                .map_or_else(|| id.clone(), |z| z.name.clone()),
            zone: id,
        },
        "gather" => Goal::Gather { skill: id, count },
        "craft" => Goal::Craft { skill: id, count },
        "trials" => Goal::Trials { count },
        "trial" => Goal::Trial { trial: id },
        "featured" => Goal::Featured,
        "fathoms" => Goal::Fathoms { count },
        "boss" => Goal::Boss { kind: id },
        "events" => Goal::Events { count },
        "bounties" => Goal::Bounties { count },
        "named" => Goal::Named { id },
        "tunes" => Goal::Tunes { count },
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Words
// ---------------------------------------------------------------------------------------------

/// "3 days 4 h", "5 h 12 min", "12 min".
fn time_left(secs: u64) -> String {
    let (d, h, m) = (secs / DAY_SECS, secs / 3600 % 24, secs / 60 % 60);
    match (d, h, m) {
        (0, 0, 0) => "less than a minute".to_owned(),
        (0, 0, m) => format!("{m} min"),
        (0, h, m) => format!("{h} h {m} min"),
        (1, h, _) => format!("1 day {h} h"),
        (d, h, _) => format!("{d} days {h} h"),
    }
}

/// "paid to Ada", beside a row's title: a long name is cut to what the title leaves room for.
fn paid_to(by: &str, title: &str) -> String {
    /// Letters a row holds, title and right side together.
    const ROW: usize = 58;
    let room = ROW.saturating_sub(title.chars().count() + "paid to ".len());
    if by.chars().count() <= room {
        format!("paid to {by}")
    } else if room >= 4 {
        let name: String = by.chars().take(room - 1).collect();
        format!("paid to {name}~")
    } else {
        "paid".to_owned()
    }
}

/// `daily 20812/0`: a slot in the log.
fn slot_name(weekly: bool, when: u32, index: u8) -> String {
    let w = if weekly { "weekly" } else { "daily" };
    format!("{w} {when}/{index}")
}

/// Every challenge kept, with its slot.
fn each(c: &rules::CharChallenges) -> impl Iterator<Item = (bool, u32, &Challenge)> {
    let daily = c.daily.iter().map(|s| (false, s));
    let weekly = c.weekly.iter().map(|s| (true, s));
    daily
        .chain(weekly)
        .flat_map(|(w, s)| s.list.iter().map(move |c| (w, s.when, c)))
}

fn find(sets: &rules::CharChallenges, weekly: bool, when: u32, index: u8) -> Option<&Challenge> {
    each(sets)
        .find(|(w, n, c)| (*w, *n, c.index) == (weekly, when, index))
        .map(|(_, _, c)| c)
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // The clock and rolling
    // -----------------------------------------------------------------------------------------

    fn challenge_hooks(&mut self) -> &Hooks {
        self.chal.hooks.get_or_insert_with(Hooks::from_args)
    }

    /// Now for challenges: the shared clock, or what the test hooks say.
    fn challenges_now(&self) -> u64 {
        let c = &self.chal;
        let day0 = u64::from(c.day0) * DAY_SECS;
        match &c.hooks {
            // (The day turns `turn` seconds into the session.)
            Some(Hooks { turn: Some(t), .. }) => {
                (day0 + DAY_SECS).saturating_add_signed((c.clock - t).floor() as i64)
            }
            Some(Hooks { day: Some(_), .. }) => day0 + DAY_SECS / 2 + c.clock as u64,
            _ => server_now(),
        }
    }

    pub(super) fn challenges_day(&self) -> u32 {
        day_number(self.challenges_now())
    }

    /// A session starts.
    pub(super) fn challenges_begin(&mut self) {
        let hooks = self.challenge_hooks().clone();
        self.chal = ChalState {
            day0: hooks.day.unwrap_or_else(now_day),
            hooks: Some(hooks),
            ..Default::default()
        };
    }

    /// The clock challenges go by is known, and what is counted is kept. (The UI tour's made-up
    /// data is not: nothing is saved while it is shown.)
    fn challenges_ready(&self, s: &Session) -> bool {
        (s.net.is_none() || s.my_id.is_some()) && !super::ui_tour::made_up()
    }

    /// Every frame of a session, also while a menu pauses it.
    pub(super) fn challenges_frame(&mut self, dt: f64) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        self.chal.clock += dt;
        if let Some(t) = &mut self.chal.save_t {
            *t -= dt;
            if *t <= 0.0 {
                self.chal.save_t = None;
                self.save_character_soon();
            }
        }
        if let Some(a) = &mut self.chal.arrival {
            // (Until the zone has answered nobody can be seen there.)
            if !s.zone.awaiting_welcome {
                a.left -= dt;
            }
            if a.left <= 0.0 || !s.remotes.is_empty() {
                self.challenges_settle_arrival(&mut s);
            }
        }
        self.chal.check_t -= dt;
        let look = self.chal.check_t <= 0.0;
        if look {
            self.chal.check_t = CHECK_EVERY;
            if self.challenges_ready(&s) {
                self.challenges_start(&mut s);
                if self.chal.arrival.is_none() {
                    self.challenges_see(&s, false);
                }
            }
        }
        self.session = Some(s);
        if look {
            self.challenges_page_tick();
        }
    }

    /// Once per session, when the clock is known: pays what was finished and never paid.
    fn challenges_start(&mut self, s: &mut Session) {
        if std::mem::replace(&mut self.chal.started, true) {
            return;
        }
        if let Some(n) = self.challenge_hooks().glints {
            self.account().challenges.glints = n;
            self.econ_mark_dirty();
        }
        // (Before the sets roll over, which forgets the old ones.)
        let owed = {
            self.account();
            rules::unpaid(&self.character.challenges)
        };
        godot_print!(
            "[challenge] session: day {} glints {} owed {} readonly {}",
            self.challenges_day(),
            self.acct().challenges.glints,
            owed.len(),
            self.rpg.econ.readonly
        );
        for d in owed {
            self.challenges_finish(s, &d, true);
        }
    }

    /// Rolls the day's and the week's sets when they aren't there (`force`: a page opens, which
    /// also wants to know the zones as they are now).
    fn challenges_see(&mut self, s: &Session, force: bool) {
        let day = self.challenges_day();
        let sig = (
            day,
            s.zone.progress.discovered.len(),
            self.character.combat_level(),
        );
        if self.chal.seen == Some(sig) && !force {
            return;
        }
        if !rules::stale(&self.character.challenges, day) && !force {
            self.chal.seen = Some(sig);
            return;
        }
        self.chal.seen = Some(sig);
        self.chal.known = Known::of(&self.character, &s.zone.progress, &s.zone.world);
        let mut zones = s.zone.world.zones.values();
        self.chal.well = zones
            .find(|z| z.objects.iter().any(|o| o.kind == ObjKind::Sounding))
            .filter(|z| s.zone.progress.discovered.contains(&z.id))
            .map(|z| z.name.clone());
        if self.chal.arrival.is_some() {
            // (The set a zone is first seen in doesn't count it: that zone goes first.)
            self.chal.seen = None;
            return;
        }
        let mut new = self.challenges_force_set(day);
        if rules::may_open(&self.character.challenges, sig.2) {
            new |= rules::see(
                &mut self.character.challenges,
                &self.chal.known,
                day,
                own_day(),
            );
        }
        if new {
            self.challenges_log_sets(day);
            self.save_character_soon();
        }
    }

    /// `--challenge-set`: the dailies of the day the session began on.
    fn challenges_force_set(&mut self, day: u32) -> bool {
        let want = self.challenge_hooks().set.clone();
        if want.is_empty() || day != self.chal.day0 {
            return false;
        }
        let sets = &mut self.character.challenges.daily;
        let old = sets.iter().position(|s| s.when == day);
        // (A restart with the same flag goes on with them.)
        if old.is_some_and(|i| {
            let have = sets[i].list.iter().map(|c| &c.goal);
            have.take(want.len()).eq(want.iter())
        }) {
            return false;
        }
        if let Some(i) = old {
            sets.remove(i);
        }
        let mat = (crate::logic::items::COPPER_ORE, 1);
        let list = want.into_iter().enumerate();
        let list = list.map(|(i, goal)| Challenge::new(i as u8, goal, mat));
        sets.push(Set {
            when: day,
            list: list.collect(),
        });
        true
    }

    fn challenges_log_sets(&self, day: u32) {
        let c = &self.character.challenges;
        let list = |weekly: bool, when: u32| {
            let of = each(c).filter(|(w, n, _)| (*w, *n) == (weekly, when));
            of.map(|(_, _, c)| format!("{}:{}", c.goal.key(), c.goal.count()))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let week = week_of_day(day);
        godot_print!(
            "[challenge] rolled day={day} [{}] week={week} [{}]",
            list(false, day),
            list(true, week)
        );
        for r in self.challenges_rows().iter().filter(|r| r.late) {
            godot_print!(
                "[challenge] still open: {} {}/{} ({})",
                slot_name(r.weekly, r.when, r.index),
                r.progress,
                r.count,
                r.title
            );
        }
    }

    // -----------------------------------------------------------------------------------------
    // Counting
    // -----------------------------------------------------------------------------------------

    /// Something happened that may count.
    pub(super) fn challenges_deed(&mut self, s: &mut Session, d: &Deed) {
        // (In a friendly duel nothing counts. A real wound does, and ends the duel too.)
        if s.coop.duel.on() && *d != Deed::Hurt {
            return;
        }
        self.deeds_on(s, d);
        if !self.challenges_ready(s) {
            return;
        }
        let day = self.challenges_day();
        // The day turned since the last look.
        if self.chal.seen.is_none_or(|x| x.0 != day) {
            self.challenges_settle_arrival(s);
            self.challenges_see(s, false);
        }
        self.challenges_count(s, d, day);
    }

    /// Counts a deed of `day` for the sets there are.
    fn challenges_count(&mut self, s: &mut Session, d: &Deed, day: u32) {
        let friend = s.net.is_some() && !s.remotes.is_empty();
        let before = self.character.challenges.clone();
        let done = rules::on_deed(&mut self.character.challenges, d, friend, day);
        if self.character.challenges == before {
            return;
        }
        self.chal.save_t.get_or_insert(SAVE_AFTER);
        for ((w, when, was), (_, _, now)) in each(&before).zip(each(&self.character.challenges)) {
            let slot = slot_name(w, when, now.index);
            if now.progress != was.progress {
                godot_print!(
                    "[challenge] step {slot} {} {}/{} friend={friend}",
                    now.goal.key(),
                    now.progress,
                    now.goal.count()
                );
            } else if now.run < was.run {
                godot_print!("[challenge] run over {slot} at {}", was.run);
            }
        }
        for d in done {
            godot_print!(
                "[challenge] done {} {} friends={}",
                slot_name(d.weekly, d.when, d.index),
                d.goal.key(),
                d.friends
            );
            self.challenges_finish(s, &d, false);
        }
    }

    /// [`Self::challenges_deed`] from a station screen (the session is in `self`).
    pub(super) fn challenges_deed_here(&mut self, d: &Deed) {
        if let Some(mut s) = self.session.take() {
            self.challenges_deed(&mut s, d);
            self.session = Some(s);
        }
    }

    /// The tap on the quest events of a tick.
    pub(super) fn challenges_quest_events(&mut self, s: &mut Session, events: &[QuestEvent]) {
        for ev in events {
            let d = match ev {
                QuestEvent::Gather { skill, count, .. } => Deed::Gather {
                    skill: skill.clone(),
                    count: *count,
                },
                // (Trials done together come as one too; they have a deed of their own.)
                QuestEvent::WorldEvent {
                    kind, done: true, ..
                } if kind != "trial" => Deed::Event,
                QuestEvent::Music {
                    what: MusicDeed::Tune,
                    tune,
                    ..
                } => {
                    let secs = tunes::by_id(tune).map_or(0.0, tunes::Tune::secs);
                    let since = self.chal.clock - self.chal.tune_t;
                    self.chal.tune_t = self.chal.clock;
                    if !rules::in_tempo(since, secs) {
                        godot_print!("[challenge] {tune} in {since:.1} s: too fast to count");
                        continue;
                    }
                    Deed::Tune
                }
                _ => continue,
            };
            self.challenges_deed(s, &d);
        }
    }

    /// We went from a zone into zone `id`. Alone it counts at once; online we don't know yet who
    /// is there.
    pub(super) fn challenges_entered(&mut self, s: &mut Session, id: &str, start: bool) {
        if !self.challenges_ready(s) {
            return;
        }
        self.chal.arrival = Some(Arrival {
            id: id.to_owned(),
            below: !start,
            day: self.challenges_day(),
            left: ARRIVAL,
        });
        if s.net.is_none() {
            self.challenges_settle_arrival(s);
        }
    }

    /// Counts the zone we last went into, if it wasn't yet: in company if someone else is there
    /// now. (Also when we leave it or the session ends.) It is for the sets there were when we
    /// came in, so nothing is rolled before it.
    pub(super) fn challenges_settle_arrival(&mut self, s: &mut Session) {
        if let Some(a) = self.chal.arrival.take() {
            let Arrival { id, below, day, .. } = a;
            self.challenges_count(s, &Deed::Zone { id, below }, day);
        }
    }

    /// The game closes: the zone we last went into still counts. (What that finishes is paid when
    /// the character is next played: the tree is coming down.)
    pub(super) fn challenges_quit(&mut self) {
        if let Some(a) = self.chal.arrival.take() {
            let Arrival { id, below, day, .. } = a;
            let sets = &mut self.character.challenges;
            rules::on_deed(sets, &Deed::Zone { id, below }, false, day);
        }
    }

    /// Something of ours other than a weapon's blow or an ability hits a foe (a bomb, a shot sent
    /// back, thorns). Before the hit is sent: it may fell it.
    pub(super) fn challenges_mark_hit(&mut self, eid: EntityId) {
        let m = self.chal.marks.entry(eid).or_default();
        (m.bare, m.own_shot) = (false, false);
    }

    /// A shot we sent back hits a foe (`own`: it is the one that shot it).
    pub(super) fn challenges_mark_returned(&mut self, eid: EntityId, own: bool) {
        self.challenges_mark_hit(eid);
        self.chal.marks.entry(eid).or_default().own_shot = own;
    }

    /// Our weapon's hit landed on a foe (`skill`: the weapon's; none for bare hands).
    pub(super) fn challenges_mark_weapon(&mut self, eid: EntityId, skill: Option<&str>) {
        let m = self.chal.marks.entry(eid).or_default();
        m.styles.extend(skill.map(str::to_owned));
        (m.bare, m.own_shot) = (skill.is_none(), false);
    }

    pub(super) fn challenges_mark_ability(&mut self, eid: EntityId) {
        let m = self.chal.marks.entry(eid).or_default();
        m.ability = true;
        (m.bare, m.own_shot) = (false, false);
    }

    /// We left the zone, or the foe came back to life: nobody hit this one yet.
    pub(super) fn challenges_unmark(&mut self, eid: Option<EntityId>) {
        match eid {
            Some(e) => {
                self.chal.marks.remove(&e);
            }
            None => self.chal.marks.clear(),
        }
    }

    /// Our weapon hit a foe; `air`: we were off the ground (for a shot: when it was loosed).
    pub(super) fn challenges_weapon_landed(&mut self, s: &mut Session, air: bool) {
        if air {
            self.challenges_deed(s, &Deed::AirHit);
        }
    }

    /// Off the ground, and not because we float.
    pub(super) fn in_the_air(s: &Session) -> bool {
        let p = s.player.bind();
        !p.on_floor() && !p.swimming()
    }

    /// A foe fell in our zone (`enc_kill_rewards`, once per death).
    pub(super) fn challenges_kill(&mut self, s: &mut Session, eid: EntityId) {
        // (Not the skills' own record of fights: that one outlives a change of zone, where the
        // foes are numbered anew.)
        let marks = self.chal.marks.remove(&eid);
        let Some(e) = s.enemies.get(&eid) else {
            return;
        };
        let (bare, own_shot) = marks
            .as_ref()
            .map_or((false, false), |m| (m.bare, m.own_shot));
        let k = {
            let e = e.bind();
            // World events wake theirs from a pool: they are as real as any. What the developer
            // tools spawn has no end.
            let event = super::coop_event::is_pool_id(eid);
            let dev = super::dev::is_dev_enemy(eid);
            Kill {
                kind: e.kind_key().to_owned(),
                biome: s.zone.zone().biome.id().to_owned(),
                elite: e.elite().is_elite(),
                boss: e.is_boss(),
                summoned: dev || (e.brain().summon_only && !event),
                mine: marks.is_some(),
                by_ability: marks.as_ref().is_some_and(|m| m.ability),
                styles: marks.map_or_else(Vec::new, |m| m.styles.into_iter().collect()),
            }
        };
        if own_shot && !k.summoned {
            notes::add("own_goal", 1);
        }
        if bare && !k.summoned {
            notes::add("bare_hands", 1);
        }
        self.challenges_deed(s, &Deed::Kill(k));
    }

    // -----------------------------------------------------------------------------------------
    // Paying
    // -----------------------------------------------------------------------------------------

    /// Pays a finished challenge (module docs: what is saved when) and says so in one line.
    fn challenges_finish(&mut self, s: &mut Session, d: &Done, owed: bool) {
        let slot = slot_name(d.weekly, d.when, d.index);
        let what = if d.weekly { "Weekly" } else { "Daily" };
        self.account();
        if self.rpg.econ.readonly {
            godot_print!("[challenge] held {slot}: the account can't be written");
            if !owed {
                let text = format!(
                    "{what} challenge done. It pays when the newer game version runs again."
                );
                s.rpg.hud.push(&text, theme::dim());
                self.save_character();
            }
            return;
        }
        let paid = self.with_account(|c, a| {
            let was = (a.clone(), c.clone());
            rules::pay(a, c, d).map(|p| (p, was))
        });
        let Ok(paid) = paid else { return };
        match paid {
            Ok((p, was)) => {
                if !self.save_both_or_undo(was) {
                    // Not on disk: a restart would pay it again.
                    godot_warn!("[challenge] held {slot}: the account was not saved");
                    s.rpg
                        .hud
                        .push(&format!("{what} challenge: {NOT_SAVED}"), theme::dim());
                    return;
                }
                self.chal.save_t = None;
                godot_print!(
                    "[challenge] paid {slot} glints={} coins={} material={} went={:?} friends={} owed={owed} purse={}",
                    p.glints,
                    p.coins,
                    p.material.label(),
                    p.went,
                    p.friends,
                    self.acct().challenges.glints
                );
                s.rpg
                    .hud
                    .push(&rules::board::finished_line(d, &p), theme::COL_ACCENT);
                ui_event("challenge_done");
            }
            Err(e) => {
                godot_print!("[challenge] refused {slot}: paid to {}", e.by);
                self.save_character();
                if owed {
                    // Said when it was finished; only the character's file didn't know.
                    return;
                }
                let when = if d.weekly { "that week" } else { "that day" };
                let text = format!("{what} challenge done (already paid {when}, to {})", e.by);
                s.rpg.hud.push(&text, theme::dim());
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The pages
// ---------------------------------------------------------------------------------------------

type Line = (String, Color);
/// A notice on the Bounty Board, and where a hunt's prey lives.
type Posted = (bounties::Notice, Option<String>);

/// Why something finished isn't paid when the account's file can't be written.
const NOT_SAVED: &str =
    "Done, not paid yet: your account could not be saved. It pays when you next start playing.";

fn dim(s: impl Into<String>) -> Line {
    (s.into(), theme::dim())
}

fn norm(s: impl Into<String>) -> Line {
    (s.into(), theme::text())
}

fn title(s: impl Into<String>) -> Line {
    (s.into(), theme::COL_ACCENT)
}

/// How one of today's notices stands.
enum Notice {
    Offered,
    /// Taken: how far, of how many.
    Taken(u32, u32),
    /// Finished, to be handed in.
    Ready,
    /// Handed in or given up.
    Over,
}

impl Game {
    fn challenges_rows(&self) -> Vec<Row> {
        rules::view(
            &self.character.challenges,
            &self.acct().challenges,
            self.character.combat_level(),
            self.challenges_now(),
        )
    }

    /// A station screen that has our pages opens: the zones as they are known now.
    pub(super) fn challenges_page_opens(&mut self, s: &Session) {
        self.account();
        if self.challenges_ready(s) {
            self.challenges_see(s, true);
        }
    }

    /// How often a screen with our pages was opened (the first-time card asks).
    pub(super) fn challenges_pages_opened(&self) -> u32 {
        self.chal.opened
    }

    pub(super) fn challenges_page_seen(&mut self) {
        self.chal.opened += 1;
    }

    /// "120 glints", for the window's header.
    pub(super) fn challenges_purse(&self) -> String {
        format!("{} glints", self.acct().challenges.glints)
    }

    pub(super) fn challenges_entries(&self, p: Page, board: &[Posted]) -> Vec<Entry> {
        match p {
            Page::List => self.challenges_list(board),
            Page::Shelf => self.challenges_shelf(),
        }
    }

    fn challenges_list(&self, board: &[Posted]) -> Vec<Entry> {
        let mut out = Vec::new();
        let rows = self.challenges_rows();
        if rows.is_empty() {
            let known = self.challenges_foe_zones();
            let combat = self.character.combat_level();
            let soon = if combat < OPENS_AT_COMBAT {
                format!("Combat {combat}/{OPENS_AT_COMBAT}")
            } else {
                format!("places {known}/{OPENS_AT_ZONES}")
            };
            out.push(Entry::header("Challenges"));
            out.push(Entry::new(Key::Also(Also::Soon), "Not open yet", soon).color(theme::dim()));
        }
        let mut group = None;
        for r in &rows {
            if group != Some((r.weekly, r.late)) {
                group = Some((r.weekly, r.late));
                let name = match (r.weekly, r.late) {
                    (false, false) => "Today",
                    (false, true) => "Begun yesterday",
                    (true, false) => "This week",
                    (true, true) => "Begun last week",
                };
                out.push(Entry::header(format!(
                    "{name} - {} left",
                    time_left(r.left)
                )));
            }
            let (right, color) = match (r.done, &r.paid_by) {
                (true, None) if r.owed => ("done, not paid".to_owned(), theme::good()),
                (true, _) => ("done".to_owned(), theme::good()),
                (_, Some(by)) => (paid_to(by, &r.title), theme::dim()),
                _ => (format!("{}/{}", r.progress, r.count), theme::text()),
            };
            let key = Key::Challenge(r.weekly, r.when, r.index);
            out.push(Entry::new(key, r.title.clone(), right).color(color));
        }
        out.push(Entry::header("Also today"));
        for (i, (n, _)) in board.iter().enumerate() {
            let key = Key::Also(Also::Bounty(i));
            let Some(o) = n.offer() else {
                let text = "Bounty: a hunt, once you have been out";
                out.push(Entry::new(key, text, "").color(theme::dim()));
                continue;
            };
            let (right, color) = match self.challenges_notice(o) {
                Notice::Offered => ("offered".to_owned(), theme::text()),
                Notice::Taken(n, of) => (format!("taken {n}/{of}"), theme::text()),
                Notice::Ready => ("hand it in".to_owned(), theme::good()),
                Notice::Over => ("done".to_owned(), theme::dim()),
            };
            let text = format!("Bounty: {}", o.goal.describe());
            out.push(Entry::new(key, text, right).color(color));
        }
        let (k, _) = crate::logic::trials::featured(super::trials::week_now());
        let due = self.challenges_trial_due();
        out.push(
            Entry::new(
                Key::Also(Also::Trial),
                format!("Featured trial: {}", k.name()),
                if due { "bonus due" } else { "bonus had" },
            )
            .color(if due { theme::text() } else { theme::dim() }),
        );
        out.push(match &self.chal.well {
            Some(_) => {
                let n = self.challenges_fathom();
                let right = match n {
                    0 => "not dived yet".to_owned(),
                    n => format!("fathom {n}"),
                };
                Entry::new(Key::Also(Also::Sounding), "This week's Sounding", right)
            }
            None => Entry::new(Key::Also(Also::Deeper), "Something deeper", "not found yet")
                .color(theme::dim()),
        });
        out
    }

    /// Zones with foes the character knows, not far above them.
    fn challenges_foe_zones(&self) -> usize {
        let z = self.chal.known.zones.iter();
        z.filter(|z| !z.foes.is_empty()).count()
    }

    fn challenges_notice(&self, o: &bounties::Offer) -> Notice {
        let c = &self.character;
        if !bounties::is_taken(c, o) {
            return Notice::Offered;
        }
        let mut mine = c.econ.bounties.iter();
        match mine.find(|b| (b.day, b.index) == (o.day, o.index)) {
            Some(b) if b.done(c) => Notice::Ready,
            Some(b) => Notice::Taken(b.current(c), b.goal.target()),
            None => Notice::Over,
        }
    }

    fn challenges_trial_due(&self) -> bool {
        self.character.trials.featured_week != Some(super::trials::week_now())
    }

    /// Deepest fathom cleared this week.
    fn challenges_fathom(&self) -> u16 {
        let week = crate::logic::sounding::week_of(server_now() as f64);
        self.character.sounding.week_best(week)
    }

    /// What the details box says with nothing in focus.
    pub(super) fn challenges_hint(&self, p: Page) -> Vec<Line> {
        let text = match p {
            Page::List if self.challenges_rows().is_empty() => NOT_OPEN,
            Page::List => FRIENDS_TEXT,
            Page::Shelf => {
                "Glints come from challenges and buy looks, nothing else. Nothing ever leaves the shelf."
            }
        };
        vec![dim(text)]
    }

    pub(super) fn challenges_details(&self, key: &Key, board: &[Posted]) -> Vec<Line> {
        match key {
            Key::Challenge(w, when, i) => self
                .challenges_rows()
                .iter()
                .find(|r| (r.weekly, r.when, r.index) == (*w, *when, *i))
                .map(|r| self.challenges_row_details(r))
                .unwrap_or_default(),
            Key::Also(a) => self.challenges_also_details(*a, board),
            Key::Glint(k) => self.challenges_piece_details(k),
            _ => Vec::new(),
        }
    }

    fn challenges_row_details(&self, r: &Row) -> Vec<Line> {
        let mut out = vec![title(r.title.clone()), norm(r.detail.clone())];
        let Some(c) = find(&self.character.challenges, r.weekly, r.when, r.index) else {
            return out;
        };
        let places = self.chal.known.places(&c.goal);
        if !places.is_empty() {
            let few: Vec<&str> = places.iter().take(2).copied().collect();
            out.push(dim(format!("Where: {}", few.join(", or "))));
        }
        if let Goal::Unhurt { count } = c.goal
            && !r.done
            && c.run > 0
        {
            out.push(norm(format!("This run: {} of {count}", c.run)));
        }
        let me = &self.character.name;
        let day = if r.weekly { "this week" } else { "today" };
        let day = match (r.late, r.weekly) {
            (true, true) => "last week",
            (true, false) => "yesterday",
            _ => day,
        };
        match &r.paid_by {
            Some(by) if r.done && by == me => {
                out.push((format!("Done and paid {day}."), theme::good()))
            }
            Some(by) => {
                let head = if r.done { "Done. Paid" } else { "Paid" };
                out.push((format!("{head} {day} by {by}."), theme::COL_ACCENT));
                out.push(dim("Each pays once for all your characters together."));
                return out;
            }
            None if r.owed => {
                let why = if self.rpg.econ.readonly {
                    "Done, not paid yet: your account was saved by a newer version of the game. It pays there."
                } else {
                    NOT_SAVED
                };
                out.push((why.to_owned(), theme::bad()));
            }
            None if r.done => out.push((format!("Done and paid {day}."), theme::good())),
            None => {}
        }
        if r.done && !r.owed {
            // (What the coins came to then, and where the material went, isn't kept.)
            out.push((format!("Paid: {} glints", r.glints), theme::COL_ACCENT));
        } else {
            let mat = item_def(r.material.0).map_or("?", |d| d.name);
            out.push(norm("Pays:"));
            out.push((format!("  {} glints", r.glints), theme::COL_ACCENT));
            out.push((format!("  {} coins", r.coins), theme::COL_COIN));
            out.push(norm(format!("  {mat} x{}", r.material.1)));
        }
        let more = board_glints(r.weekly, true);
        if r.friends {
            out.push((
                format!(
                    "Friends' bonus{}: {} of {} done with a friend in your zone.",
                    if r.done { "" } else { ", on course" },
                    c.with_friends,
                    r.progress
                ),
                theme::good(),
            ));
        } else if !r.done {
            let so_far = match (c.with_friends, r.progress) {
                (_, 0) => String::new(),
                (n, of) => format!(" So far {n} of {of}."),
            };
            out.push(dim(format!(
                "{more} glints if half of it is done with a friend in your zone.{so_far}"
            )));
        }
        if !r.done {
            out.push(dim(format!("{} left", time_left(r.left))));
            if r.late {
                out.push(dim(format!("Begun {day}: it stays yours until then.")));
            } else if !r.weekly {
                out.push(dim("Once begun, you may finish it tomorrow."));
            }
        }
        out
    }

    fn challenges_also_details(&self, a: Also, board: &[Posted]) -> Vec<Line> {
        match a {
            Also::Soon => vec![
                title("Not open yet"),
                norm(NOT_OPEN),
                dim("(Places far above your level don't count yet.)"),
                dim(
                    "Then there are three small ones every day and three bigger ones every week. They pay glints, coins and a material.",
                ),
            ],
            Also::Bounty(i) => {
                let Some((n, prey)) = board.get(i) else {
                    return Vec::new();
                };
                let Some(o) = n.offer() else {
                    return vec![
                        title("No hunt for you yet"),
                        norm("Hunts are posted for the foes of places you have been."),
                        dim("Take a road out of town, see what lives there, and look again."),
                    ];
                };
                let mut out = vec![title(o.goal.describe())];
                out.push(norm(match self.challenges_notice(o) {
                    Notice::Offered => "Offered on the notice board in Lanternrest.".to_owned(),
                    Notice::Taken(n, of) => format!("Taken: {n} of {of}."),
                    Notice::Ready => {
                        "Finished: hand it in at the notice board in Lanternrest.".to_owned()
                    }
                    Notice::Over => "Handed in or given up. New notices tomorrow.".to_owned(),
                }));
                out.extend(prey.iter().map(dim));
                out.extend(self.bounty_reward_lines(o.material));
                out
            }
            Also::Trial => {
                let (k, m) = crate::logic::trials::featured(super::trials::week_now());
                let mut out = vec![
                    title(format!("{} + {}", k.name(), m.name())),
                    norm("This week's featured Lantern Trial, at the Trial Gate in Lanternrest."),
                    dim(k.blurb()),
                    dim(format!("{}: {}", m.name(), m.describe())),
                ];
                out.push(if self.challenges_trial_due() {
                    let n = crate::logic::trials::FEATURED_SEALS;
                    norm(format!("The first clear this week pays {n} more seals."))
                } else {
                    dim("You had this week's bonus seals. New one next week.")
                });
                if self.character.combat_level() < rules::pool::TRIALS_LEVEL {
                    let n = rules::pool::TRIALS_LEVEL;
                    out.push(dim(format!("Meant for Combat {n} and up.")));
                }
                out
            }
            Also::Sounding => {
                let place = self.chal.well.clone().unwrap_or_default();
                let n = self.challenges_fathom();
                let mut out = vec![
                    title("This week's Sounding"),
                    norm(format!(
                        "Down the well in {place}. The rooms change every week."
                    )),
                    norm(match n {
                        0 => "You haven't cleared a fathom this week.".to_owned(),
                        n => format!("Deepest this week: fathom {n}."),
                    }),
                ];
                let best = self.character.sounding.best;
                if best > 0 {
                    out.push(dim(format!("Deepest ever: fathom {best}.")));
                }
                out
            }
            Also::Deeper => vec![
                title("Something deeper"),
                norm(
                    "Far down, past the places you know, there is more that starts anew every week.",
                ),
                dim("Follow the main quests and you will come by it."),
            ],
        }
    }

    // -- the glint shelf ------------------------------------------------------------------------

    fn challenges_week(&self) -> u32 {
        week_of_day(self.challenges_day())
    }

    fn challenges_shelf(&self) -> Vec<Entry> {
        let (acct, c) = (self.acct(), &self.character);
        let week = self.challenges_week();
        let deal = shelf::deal(week);
        let have = acct.challenges.glints;
        let row = |p: &shelf::Piece| {
            let owned = shelf::owned(acct, c, p);
            let price = shelf::price(p, week);
            let right = if owned {
                "owned".to_owned()
            } else if price < p.price {
                format!("{price} glints, was {}", p.price)
            } else {
                format!("{price} glints")
            };
            Entry::new(Key::Glint(p.key.clone()), piece_label(p), right)
                .icon(piece_icon(p))
                .poor(!owned && have < price)
                .color(if owned { theme::dim() } else { theme::text() })
        };
        let all = shelf::all();
        let (owned, new): (Vec<_>, Vec<_>) = all.iter().partition(|p| shelf::owned(acct, c, p));
        let (first, rest): (Vec<_>, Vec<_>) =
            new.into_iter().partition(|p| deal.as_ref() == Some(&p.key));
        let mut out = Vec::new();
        for (name, list) in [
            (format!("This week {}% off", shelf::DEAL_PCT), first),
            ("On the shelf".to_owned(), rest),
            ("Yours".to_owned(), owned),
        ] {
            if !list.is_empty() {
                out.push(Entry::header(name));
                out.extend(list.into_iter().map(row));
            }
        }
        out
    }

    fn challenges_piece_details(&self, key: &str) -> Vec<Line> {
        let all = shelf::all();
        let Some(p) = all.iter().find(|p| p.key == key) else {
            return Vec::new();
        };
        let have = self.acct().challenges.glints;
        let mut out = vec![match cosmetics::dye(&p.id) {
            Some(d) if p.what == What::Dye => (piece_label(p), crate::nodes::color(d.rgb)),
            _ => title(piece_label(p)),
        }];
        let account = "For all your characters.";
        out.push(norm(match p.what {
            What::Dye => format!("Colours hair, clothes and gear in the wardrobe. {account}"),
            What::Title => format!("Put it on in the Compendium, under Titles. {account}"),
            What::Look | What::Extra(_) => {
                format!("Put it on in the dressing room (Wardrobe). {account}")
            }
            What::Furnishing => {
                "Goes to the storage of this character's own room in Lanternrest.".to_owned()
            }
        }));
        if shelf::owned(self.acct(), &self.character, p) {
            out.push(("Yours".to_owned(), theme::good()));
            return out;
        }
        let price = shelf::price(p, self.challenges_week());
        out.push(if have >= price {
            norm(format!("Price {price} glints (you have {have})"))
        } else {
            (
                format!("Price {price} glints (you have {have})"),
                theme::bad(),
            )
        });
        if price < p.price {
            out.push(norm(format!("{} at other times.", p.price)));
        }
        out.push(dim("It stays on the shelf: no hurry."));
        out
    }

    /// The buttons of a shelf row.
    pub(super) fn challenges_actions(&self, key: &str) -> Vec<(String, Act)> {
        let all = shelf::all();
        let Some(p) = all.iter().find(|p| p.key == key) else {
            return Vec::new();
        };
        if shelf::owned(self.acct(), &self.character, p) {
            return Vec::new();
        }
        let price = shelf::price(p, self.challenges_week());
        vec![(format!("Buy for {price} glints"), Act::Buy(1))]
    }

    /// Buys a piece (a furnishing is the character's, all else the account's). When the two files
    /// can't be written, nothing was bought.
    pub(super) fn challenges_buy(&mut self, key: &str) -> Result<(&'static str, String), String> {
        let week = self.challenges_week();
        let r = self.with_account(|c, a| {
            let was = (a.clone(), c.clone());
            shelf::buy(a, c, key, week).map(|cost| (cost, was))
        })?;
        let (cost, was) = r.map_err(|e| {
            godot_print!("[challenge] not bought {key}: {e}");
            format!("Can't: {e}")
        })?;
        if !self.save_both_or_undo(was) {
            godot_warn!("[challenge] not bought {key}: the account was not saved");
            return Err("Can't: your account could not be saved".to_owned());
        }
        let left = self.acct().challenges.glints;
        godot_print!("[challenge] bought {key} for {cost} glints, {left} left");
        let all = shelf::all();
        let name = all.iter().find(|p| p.key == key).map(piece_label);
        Ok((
            "glint_buy",
            format!("Bought {} for {cost} glints", name.unwrap_or_default()),
        ))
    }

    // -- while it is open -----------------------------------------------------------------------

    /// Keeps the open page true: the time left, progress made by friends meanwhile (co-op goes
    /// on under it), the turn of the day.
    fn challenges_page_tick(&mut self) {
        let Some(rows) = self.station_page_rows() else {
            self.chal.details.clear();
            return;
        };
        if self.station_update(rows, &self.challenges_purse()) {
            godot_print!("[challenge] page: what it shows changed");
        }
        let lines = self.station_live_details();
        if lines != self.chal.details {
            self.station_write_details(&lines);
            self.chal.details = lines;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// UI tour
// ---------------------------------------------------------------------------------------------

/// What the tour's made-up challenges replace.
pub(crate) type Real = (rules::CharChallenges, rules::AcctChallenges, Hooks);

impl Game {
    /// Shows made-up challenges (`open`: rows of every kind; else none are open yet) and a purse
    /// of 115 glints. Returns the real ones, for [`Self::challenges_tour_end`]; nothing is saved
    /// or counted in between (`ui_tour::made_up`).
    pub(super) fn challenges_tour(&mut self, open: bool) -> Real {
        /// The first day of a week: last week's begun ones are still there.
        const DAY: u32 = 20_811;
        let hooks = self.challenge_hooks().clone();
        let me = self.character.name.clone();
        let mut sets = rules::CharChallenges::default();
        let mut acct = rules::AcctChallenges {
            glints: 115,
            ..Default::default()
        };
        self.chal.known = Known::default();
        self.chal.well = None;
        if open {
            let world = super::travel::world_def();
            let p = crate::logic::world::WorldProgress {
                discovered: world.zones.keys().cloned().collect(),
                ..Default::default()
            };
            self.chal.known = Known::of(&self.character, &p, &world);
            let zones = world.zones.values();
            let far = zones.max_by_key(|z| z.name.len());
            self.chal.well = far.map(|z| z.name.clone());
            let foes = self.chal.known.zones.iter().flat_map(|z| z.foes.keys());
            let kind = foes.max_by_key(|k| bounties::kind_plural(k).len());
            let kind = kind.cloned().unwrap_or_default();
            // (One that such a character is really paid, the longest name of them.)
            let ruins = crate::logic::zone::Biome::Ruins.id();
            let table = crate::logic::balance::balance().loot.biomes.get(ruins);
            let mat = table
                .into_iter()
                .flat_map(|t| &t.table)
                .filter_map(|(d, _)| item_def(*d))
                .max_by_key(|d| d.name.len())
                .map_or(crate::logic::items::COPPER_ORE, |d| d.id);
            let one = |index, goal: Goal, progress, with_friends| Challenge {
                progress,
                with_friends,
                run: 2,
                ..Challenge::new(index, goal, (mat, 3))
            };
            let set = |when, list| Set { when, list };
            let paid = |when, index, by: &str| rules::Entry {
                when,
                index,
                by: by.to_owned(),
            };
            sets.daily = vec![
                set(DAY - 1, vec![one(0, Goal::Unhurt { count: 8 }, 5, 1)]),
                set(
                    DAY,
                    vec![
                        one(
                            0,
                            goal(&format!("kind/{kind}:16")).unwrap_or(Goal::Featured),
                            7,
                            5,
                        ),
                        one(1, goal("craft/anvilwork:4").unwrap_or(Goal::Featured), 1, 0),
                        one(
                            2,
                            Goal::Reach {
                                zone: far.map_or_else(String::new, |z| z.id.clone()),
                                name: far.map_or_else(String::new, |z| z.name.clone()),
                            },
                            1,
                            1,
                        ),
                    ],
                ),
            ];
            sets.weekly = vec![
                set(DAY / 7 - 1, vec![one(0, Goal::Trials { count: 4 }, 3, 0)]),
                set(
                    DAY / 7,
                    vec![
                        one(0, goal("band/ruins:90").unwrap_or(Goal::Featured), 0, 0),
                        one(1, Goal::Bounties { count: 4 }, 4, 0),
                        one(2, Goal::Featured, 0, 0),
                    ],
                ),
            ];
            // (Finished and paid; the week's `Bounties` is the one still to be paid.)
            sets.daily[1].list[2].settled = true;
            acct.daily = vec![paid(DAY, 1, "Tamsin-the-Bold-"), paid(DAY, 2, &me)];
            acct.weekly = vec![paid(DAY / 7, 2, "Tamsin-the-Bold-")];
        }
        self.chal.hooks = Some(Hooks {
            day: Some(DAY),
            ..Default::default()
        });
        self.chal.day0 = DAY;
        let had = std::mem::replace(&mut self.character.challenges, sets);
        let purse = std::mem::replace(&mut self.account().challenges, acct);
        (had, purse, hooks)
    }

    /// The made-up page while a friend plays on: what it says changes, the player's focus (on
    /// Close) doesn't, neither with the same rows nor with others.
    pub(super) fn challenges_tour_live(&mut self) {
        self.station_tour_on_close();
        self.character.challenges.daily[1].list[0].progress += 1;
        self.account().challenges.glints += 5;
        self.challenges_page_tick();
        self.station_tour_check_close(true, "8/16", "120 glints");
        self.character.challenges.weekly.remove(0);
        self.challenges_page_tick();
        self.station_tour_check_close(false, "8/16", "120 glints");
    }

    pub(super) fn challenges_tour_end(&mut self, real: Real) {
        self.chal.day0 = real.2.day.unwrap_or_else(now_day);
        self.chal.hooks = Some(real.2);
        self.chal.seen = None;
        self.character.challenges = real.0;
        self.account().challenges = real.1;
    }
}

fn board_glints(weekly: bool, friends: bool) -> u32 {
    rules::board::glints(weekly, friends)
}

fn piece_label(p: &shelf::Piece) -> String {
    match p.what {
        What::Title => format!("Title: {}", p.name),
        w => format!("{} {}", p.name, w.name()),
    }
}

/// How it looks, as far as a row can show it.
fn piece_icon(p: &shelf::Piece) -> Icon {
    let pic = match p.what {
        What::Dye => return cosmetics::dye(&p.id).map_or(Icon::None, |d| Icon::Swatch(d.rgb)),
        What::Look => catalog().item_by_id(&p.id).and_then(super::dressing::thumb),
        What::Extra("badge") => {
            let mut b = catalog().badges.iter();
            b.find(|b| b.id == p.id)
                .and_then(|b| crate::nodes::nameplate::badge_icon(b.num))
        }
        What::Furnishing => super::lodging::piece_icon(&p.id),
        What::Extra("plate") => {
            let mut e = catalog().extras(Extra::Plate).iter();
            let rgb = e.find(|e| e.id == p.id).and_then(|e| e.rgb);
            return rgb.map_or(Icon::None, |[r, g, b]| {
                Icon::Swatch(Rgba8 { r, g, b, a: 255 })
            });
        }
        What::Title | What::Extra(_) => None,
    };
    pic.map_or(Icon::None, |t| Icon::Picture(t.upcast()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_reads_well() {
        assert_eq!(time_left(20), "less than a minute");
        assert_eq!(time_left(61), "1 min");
        assert_eq!(time_left(5 * 3600 + 12 * 60 + 3), "5 h 12 min");
        assert_eq!(time_left(DAY_SECS + 7200), "1 day 2 h");
        assert_eq!(time_left(3 * DAY_SECS + 4 * 3600), "3 days 4 h");
    }

    #[test]
    fn goals_for_stages_read_as_they_are_logged() {
        for (text, n) in [
            ("kind/shellgrub:3", 3),
            ("air:5", 5),
            ("style/thornblade:4", 4),
            ("featured", 1),
        ] {
            let g = goal(text).unwrap();
            assert_eq!(g.count(), n, "{text}");
            assert_eq!(g.key(), text.split(':').next().unwrap());
        }
        assert_eq!(goal("nonsense:3"), None);
        assert_eq!(goal("air:x"), None);
        assert_eq!(goal("air:0"), None);
    }

    #[test]
    fn both_screens_have_both_pages() {
        for sc in [Screen::Challenges, Screen::Board] {
            let tabs: Vec<_> = (0..sc.tabs().len()).filter_map(|t| page(sc, t)).collect();
            assert_eq!(tabs, [Page::List, Page::Shelf]);
        }
        assert_eq!(page(Screen::Board, 0), None);
    }
}
