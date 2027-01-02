//! Deeds in play (rules and the list: `logic/deeds/`; docs/DEEDS.md): counting, paying, telling, and
//! their page, a station screen of its own (`Screen::Deeds`) reached from the character menu.
//!
//! - **Counting**: whatever only play can count is noted where it happens (`notes::add`), here or in
//!   the code around; [`Game::deeds_frame`] takes the notes in once a frame, also while a menu pauses
//!   solo play. What the player's body does is watched by `logic/deeds/body.rs`.
//! - **Looking**: once a second everything that can be read off the save is read.
//! - **Paying** ([`Game::deeds_claim`]): markers, dyes and titles are the account's, coins the
//!   character's: a move between the two files (`logic/ledger.rs`). An account that can't be written
//!   (made by a newer version) counts and pays nothing.
//! - **Telling**: what the save showed already when the session began is one line; in play a line
//!   each, two at most at a time (`logic/deeds/herald.rs`). The big ones are told to friends.
//!
//! Everything logs as `[deed] ...`.

use std::collections::HashMap;

use coop_protocol::{AnimState, ClientMsg, EntityId, GameEvent, PlayerId};
use godot::classes::{AtlasTexture, Texture2D};
use godot::prelude::*;

use super::coop::hint_line;
use super::econ::ui_event;
use super::station::{Act, Entry, Icon, Key, Screen};
use super::{Game, Session};
use crate::logic::challenges::Deed as Did;
use crate::logic::cosmetic_catalog::catalog;
use crate::logic::cosmetics;
use crate::logic::deeds::body::{Body, Now};
use crate::logic::deeds::herald::{self, Heard, Herald};
use crate::logic::deeds::{self as rules, Count, DEEDS, Deed, Gift, Group, notes};
use crate::logic::movement::{AttackDir, Contacts, MoveInput};
use crate::logic::quests::QuestEvent;
use crate::logic::quests::data::MusicDeed;
use crate::logic::zone::Biome;
use crate::nodes::projectiles::PROJ_ENTITY_BASE;
use crate::nodes::theme;

/// Seconds between looks at the save.
const LOOK_EVERY: f64 = 1.0;
/// One blow may meet our dash for several ticks: it is dodged once.
const DODGE_EVERY: f32 = 0.35;
/// Seconds in which a wave may be waved back.
const WAVE_BACK: f32 = 10.0;
/// Petting again counts after so many seconds.
const PET_EVERY: f32 = 2.0;
/// Rows of *Nearly there*.
const NEAR: usize = 20;
/// The lantern's cells, 16x16 (`tools/artgen/redraw/deeds_art.py`).
const LANTERNS: &str = "res://assets/ui/deeds.png";
const SHUT: usize = 5;

/// Deed state on `Game`.
#[derive(Default)]
pub(super) struct DeedState {
    /// Real seconds of this session, menus included.
    clock: f64,
    look_t: f64,
    /// What the save showed when the session began has been credited.
    begun: bool,
    /// The deed whose line the HUD shows; the line is made anew when a count moves.
    tracked: Option<String>,
    herald: Herald,
    heard: HashMap<PlayerId, Heard>,
    body: Body,
    /// Foes felled since we were last hurt.
    clean: u32,
    /// Not hurt since the zone's mini-boss was last at full health.
    fair_fight: bool,
    fight_t: f32,
    /// The last foe that fell was ours.
    mine: bool,
    /// Shots we sent back (by number) and whose they were.
    returned: HashMap<u32, EntityId>,
    /// Lamps whose cones we struck and that still have them on.
    cones: std::collections::BTreeSet<String>,
    dodge_t: f32,
    pet_t: f32,
    /// When a friend last waved.
    wave_t: Option<f32>,
}

impl Game {
    /// A session starts.
    pub(super) fn deeds_begin(&mut self) {
        self.deeds = DeedState::default();
        notes::take();
    }

    /// Every frame of a session, also while a menu pauses it.
    pub(super) fn deeds_frame(&mut self, dt: f64) {
        self.deeds.clock += dt;
        let noted = notes::take();
        // (The UI tour's made-up data is nobody's.)
        if super::ui_tour::made_up() {
            return;
        }
        let Some(mut s) = self.session.take() else {
            return;
        };
        self.account();
        let mut moved = false;
        if !self.rpg.econ.readonly {
            moved = self.deeds_look(&mut s, noted, dt);
        }
        if let Some(line) = self.deeds.herald.tick(self.deeds.clock) {
            godot_print!("[deed] told: {line}");
            s.rpg.hud.push(&line, theme::COL_ACCENT);
        }
        if moved || self.deeds.tracked != self.character.deed {
            self.deeds.tracked = self.character.deed.clone();
            let line = rules::tracked_line(self.acct(), &self.character);
            s.quests.hud.set_deed(line);
        }
        self.session = Some(s);
    }

    /// Counts and pays. True if something moved.
    fn deeds_look(&mut self, s: &mut Session, noted: Vec<notes::Note>, dt: f64) -> bool {
        let mut moved = false;
        if !noted.is_empty() {
            let was = self.acct().deeds.clone();
            moved = rules::count(self.account(), noted);
            for (k, n) in &self.acct().deeds {
                if was.get(k) != Some(n) {
                    godot_print!("[deed] count {k} {n}");
                }
            }
        }
        self.deeds.look_t -= dt;
        if self.deeds.look_t <= 0.0 {
            self.deeds.look_t = LOOK_EVERY;
            let (c, w, world) = (&self.character, &s.zone.progress, &s.zone.world);
            if let Some(a) = &mut self.rpg.econ.account {
                moved |= rules::look(a, c, w, world);
            }
        } else if !moved {
            return false;
        }
        if moved {
            self.econ_mark_dirty();
        }
        let open = self.station_screen() == Some(Screen::Deeds);
        if rules::due(self.acct()) {
            self.deeds_claim(s);
            moved = true;
            if open {
                // (Another lantern is lit.)
                self.station_refresh();
            }
        } else if !self.deeds.begun {
            let (n, of) = rules::total(self.acct());
            godot_print!("[deed] session: {n} of {of}, nothing new");
        }
        self.deeds.begun = true;
        if moved && open {
            let rows = self.deeds_rows_now();
            self.station_update(rows, &self.deeds_purse());
        }
        moved
    }

    /// Pays every step that is reached and says so.
    fn deeds_claim(&mut self, s: &mut Session) {
        let Ok(done) = self.with_account(|c, a| rules::claim(a, c)) else {
            return;
        };
        // The looks among them; they are named with their deed. (Others that came just now say so.)
        let others = self.cosmetics_claim();
        self.save_both_soon();
        for d in &done {
            godot_print!(
                "[deed] done {}/{} coins={} begun={}",
                d.deed().id,
                d.step + 1,
                d.coins(),
                self.deeds.begun
            );
        }
        for l in others {
            s.rpg.hud.push(&l, theme::COL_ACCENT);
        }
        if done.is_empty() {
            return;
        }
        let lines = if self.deeds.begun {
            self.deeds.herald.done(self.deeds.clock, done.clone())
        } else {
            herald::already(&done).into_iter().collect()
        };
        for l in &lines {
            godot_print!("[deed] told: {l}");
            s.rpg.hud.push(l, theme::COL_ACCENT);
        }
        if !lines.is_empty() {
            ui_event("challenge_done");
        }
        if self.deeds.begun {
            for d in done.iter().filter(|d| d.step().big) {
                s.send(ClientMsg::Event(GameEvent::DeedDone {
                    deed: d.num,
                    step: d.step as u8,
                }));
            }
        }
    }

    /// A friend finished a big one, wherever they are.
    pub(super) fn deeds_on_event(&mut self, s: &mut Session, from: PlayerId, num: u16, step: u8) {
        let who = super::coop_trade::member_name(s, from);
        // (No line, no log either: whatever somebody's game sends, it fills neither.)
        let Some(line) = herald::friend_line(&who, num, step) else {
            return;
        };
        let now = self.deeds.clock;
        if !self.deeds.heard.entry(from).or_default().may(now) {
            return;
        }
        godot_print!("[deed] friend: {line}");
        s.rpg.hud.push(&line, theme::text());
    }

    // -----------------------------------------------------------------------------------------
    // Noting
    // -----------------------------------------------------------------------------------------

    /// The tap on what counts for challenges, whether there are any or not.
    pub(super) fn deeds_on(&mut self, s: &Session, d: &Did) {
        match d {
            Did::Kill(k) if !k.summoned => {
                self.deeds.mine = k.mine;
                if k.boss
                    && crate::logic::dusk::now() == crate::logic::dusk::DARKEST
                    && crate::logic::dusk::reaches(&s.zone.zone_id)
                {
                    notes::add("nothing_to_see_by", 1);
                }
                if !k.mine {
                    return;
                }
                self.deeds.clean += 1;
                notes::note(notes::Note::Best("clean_room", self.deeds.clean));
                for style in &k.styles {
                    notes::thing("jack", style);
                }
            }
            Did::Hurt => {
                self.deeds.clean = 0;
                self.deeds.fair_fight = false;
                self.deeds.body.hurt();
            }
            Did::Named { .. } if self.deeds.fair_fight && self.deeds.mine => {
                notes::add("not_a_scratch", 1);
            }
            _ => {}
        }
    }

    /// The tap on the quest events of a tick.
    pub(super) fn deeds_quest_events(&mut self, s: &Session, events: &[QuestEvent]) {
        for ev in events {
            match ev {
                QuestEvent::Emote { name, .. } if name == "dance" && Self::boss_beaten_here(s) => {
                    notes::add("victory_lap", 1);
                }
                QuestEvent::Trade => notes::add("fair_swap", 1),
                QuestEvent::Feast { allies } if *allies > 0 => notes::add("table_for_all", 1),
                QuestEvent::WorldEvent {
                    kind,
                    allies: true,
                    done: true,
                } if kind != "trial" => notes::add("all_hands", 1),
                QuestEvent::Combo => notes::add("after_you", 1),
                QuestEvent::Produce { recipe, .. } if recipe.starts_with("cook_") => {
                    notes::thing("larder", recipe);
                }
                QuestEvent::Music { what, .. } => {
                    if *what == MusicDeed::Together {
                        notes::add("in_time", 1);
                    }
                    if s.zone.zone_id == "sunken_belfry" {
                        notes::add("bells_listen", 1);
                    }
                }
                _ => {}
            }
        }
    }

    /// This zone belongs to an act's boss, and it lies beaten.
    fn boss_beaten_here(s: &Session) -> bool {
        let mut bosses = s
            .enemies
            .iter()
            .filter(|(id, e)| e.bind().is_boss() && !super::dev::is_dev_enemy(**id))
            .map(|(_, e)| e.bind().alive())
            .peekable();
        bosses.peek().is_some() && bosses.all(|alive| !alive)
    }

    /// After the local player's tick.
    pub(super) fn deeds_after_player(
        &mut self,
        s: &Session,
        input: &MoveInput,
        out: &crate::nodes::player::TickOut,
        dt: f32,
    ) {
        let now = {
            let p = s.player.bind();
            let c = p.controller();
            let on = Contacts {
                on_floor: p.on_floor(),
                wall: p.wall(),
            };
            let here = (s.zone.zone_id.as_str(), s.zone.zone().biome);
            // (A shot is no foe's head.)
            let foe = |(id, dir): &(EntityId, AttackDir)| {
                *dir == AttackDir::Down && id.0 < PROJ_ENTITY_BASE
            };
            Now {
                bounced: out.hits.iter().any(foe).then(|| c.swing_id()),
                sitting: out.anim == AnimState::Sit,
                alive: p.alive(),
                ..Now::of(here, dt, c, input, &out.events, on, p.feet(), p.velocity())
            }
        };
        if s.coop.duel.on() {
            self.deeds.body.pause(now.feet);
        } else {
            for n in self.deeds.body.tick(&now) {
                notes::note(n);
            }
            let day = s.zone.props.as_ref().and_then(|p| p.daylight());
            if let Some(day) = day.map(|d| &d.day) {
                let (left, minded) = (day.bears(now.feet), day.minded_by_others(now.feet));
                let n = self.deeds.body.on_dust(&now, left, minded);
                n.into_iter().for_each(notes::note);
                // The cones we struck: one that has come off is ours.
                self.deeds.cones.retain(|id| {
                    let on = day.lamp(id).is_some_and(|i| day.lamps()[i].capped());
                    if !on {
                        notes::add("hats_off", 1);
                    }
                    on
                });
            }
        }
        let d = &mut self.deeds;
        d.dodge_t = (d.dodge_t - dt).max(0.0);
        d.pet_t = (d.pet_t - dt).max(0.0);
        d.fight_t -= dt;
        if d.fight_t <= 0.0 {
            d.fight_t = 0.2;
            let mini = EntityId(crate::logic::minis::MINI_ID);
            let fresh = s.enemies.get(&mini).is_some_and(|e| {
                let e = e.bind();
                e.alive() && e.hp() >= e.max_hp()
            });
            d.fair_fight |= fresh;
        }
    }

    /// A friendly duel was fought to the end with the character `friend` (0: unknown).
    pub(super) fn deeds_dueled(&mut self, friend: u64) {
        notes::add("no_hard_feelings", 1);
        if friend != 0 {
            notes::thing("nothing_personal", &format!("{friend:x}"));
        }
    }

    /// Everything a duel must leave alone, in one word (`duel_ledger`).
    pub(super) fn deeds_ledger(&self) -> String {
        let mine = |k: &str| k == "no_hard_feelings" || k.starts_with("nothing_personal/");
        let a = self.rpg.econ.account.as_ref();
        let n: u64 = a.map_or(0, |a| {
            let other = a.deeds.iter().filter(|(k, _)| !mine(k));
            other.map(|(_, n)| u64::from(*n)).sum()
        });
        let d = &self.deeds;
        let (ran, climbing) = d.body.lasting();
        format!("{n}/{}/{}/{climbing}/{ran:.3}", d.clean, d.fair_fight)
    }

    /// We went into another zone: its foes are others.
    pub(super) fn deeds_zone_reset(&mut self) {
        self.deeds.fair_fight = false;
        self.deeds.returned.clear();
        self.deeds.cones.clear();
    }

    /// We struck the cone on lamp `id`.
    pub(super) fn deeds_cone(&mut self, id: &str) {
        self.deeds.cones.insert(id.to_owned());
    }

    /// A crumbling ledge began to shake under our feet.
    pub(super) fn deeds_ledge(&mut self, s: &Session) {
        let feet = s.player.bind().feet();
        self.deeds.body.shook(feet);
    }

    /// We sent a shot of `owner`'s back as our own, number `seq`.
    pub(super) fn deeds_deflected(&mut self, s: &Session, seq: u32, owner: EntityId) {
        notes::add("return_to_sender", 1);
        if s.zone.zone().biome == Biome::Crystal {
            notes::add("answering_back", 1);
        }
        self.deeds.returned.insert(seq, owner);
    }

    /// Whether our shot `seq` was `eid`'s own.
    pub(super) fn deeds_was_theirs(&mut self, seq: u32, eid: EntityId) -> bool {
        self.deeds.returned.remove(&seq) == Some(eid)
    }

    /// A blow went through our dash.
    pub(super) fn deeds_dodged(&mut self) {
        if self.deeds.dodge_t <= 0.0 {
            notes::add("not_there", 1);
        }
        self.deeds.dodge_t = DODGE_EVERY;
    }

    pub(super) fn deeds_petted(&mut self) {
        if self.deeds.pet_t <= 0.0 {
            notes::add("good_light", 1);
            self.deeds.pet_t = PET_EVERY;
        }
    }

    pub(super) fn deeds_waved_at(&mut self, s: &Session) {
        self.deeds.wave_t = Some(s.time);
    }

    pub(super) fn deeds_waves(&mut self, s: &Session) {
        let since = |t: f32| s.time - t;
        if self
            .deeds
            .wave_t
            .take()
            .is_some_and(|t| since(t) < WAVE_BACK)
        {
            notes::add("manners", 1);
        }
    }

    /// Developer tools: `n` more towards `d` (all of it when none is given).
    pub(super) fn deeds_dev(&mut self, d: &'static Deed, n: Option<u32>) -> String {
        let to = n.map_or(d.most(), |n| d.progress(self.acct()).saturating_add(n));
        let to = to.min(d.most());
        let a = self.account();
        if matches!(d.count, Count::Set) {
            for i in 0..to {
                a.deeds.insert(format!("{}/dev{i}", d.id), 1);
            }
        } else {
            a.deeds.insert(d.id.to_owned(), to);
        }
        self.deeds.look_t = 0.0;
        self.econ_mark_dirty();
        format!("{}: {to} of {}", d.name, d.most())
    }
}

// ---------------------------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------------------------

type Line = (String, Color);

fn dim(s: impl Into<String>) -> Line {
    (s.into(), theme::dim())
}

fn norm(s: impl Into<String>) -> Line {
    (s.into(), theme::text())
}

/// The lantern of a deed: lit as far as its steps are done.
fn lantern(done: usize, of: usize, shut: bool) -> Icon {
    let cell = match (shut, done) {
        (true, _) => SHUT,
        (_, 0) => 0,
        (_, n) if n == of => 4,
        (_, n) => (n * 4 / of).clamp(1, 3),
    };
    let Some(tex) =
        theme::texture(LANTERNS).or_else(|| godot::tools::try_load::<Texture2D>(LANTERNS).ok())
    else {
        return Icon::None;
    };
    let mut a = AtlasTexture::new_gd();
    a.set_atlas(&tex);
    a.set_region(Rect2::new(
        Vector2::new(cell as f32 * 16.0, 0.0),
        Vector2::new(16.0, 16.0),
    ));
    Icon::Picture(a.upcast())
}

/// What a gift looks like, if there is something to see.
fn picture(g: &Gift) -> Option<Gd<Texture2D>> {
    match g {
        Gift::Look(key) => {
            let (kind, id) = key.split_once('/')?;
            let cat = catalog();
            if kind == "item" {
                return Some(super::dressing::thumb(cat.item_by_id(id)?)?.upcast());
            }
            let b = cat.badges.iter().find(|b| kind == "badge" && b.id == id)?;
            crate::nodes::nameplate::badge_icon(b.num).map(|t| t.upcast())
        }
        Gift::Furnishing(key) => super::lodging::piece_icon(key).map(|t| t.upcast()),
        Gift::Dye(id) => super::station::swatch(cosmetics::dye(id)?.rgb),
        Gift::Coins(_) | Gift::Title(_) => None,
    }
}

impl Game {
    /// "31 of 80", in the window's header.
    pub(super) fn deeds_purse(&self) -> String {
        let (n, of) = rules::total(self.acct());
        format!("{n} of {of} done")
    }

    fn deeds_rows_now(&self) -> Vec<Entry> {
        let tab = self.rpg.econ.station.as_ref().map_or(0, |st| st.tab);
        self.deeds_entries(tab)
    }

    pub(super) fn deeds_entries(&self, tab: usize) -> Vec<Entry> {
        let a = self.acct();
        let mut out = Vec::new();
        match tab {
            0 => {
                for g in Group::ALL {
                    let of = DEEDS.iter().filter(|d| d.group == g);
                    let done = of.clone().filter(|d| d.finished(a)).count();
                    let n = of.clone().count();
                    out.push(Entry::header(format!("{} {done}/{n}", g.name())));
                    out.extend(of.map(|d| self.deeds_row(d)));
                }
            }
            1 => {
                let mut near: Vec<(&Deed, f32)> = DEEDS
                    .iter()
                    .filter(|d| !d.finished(a) && !d.shut(a))
                    .map(|d| (d, d.share(a)))
                    .filter(|(_, share)| *share > 0.0)
                    .collect();
                near.sort_by(|x, y| y.1.total_cmp(&x.1));
                near.truncate(NEAR);
                out.push(Entry::header(if near.is_empty() {
                    "Nothing is begun yet. All of them are under All."
                } else {
                    "Closest first"
                }));
                out.extend(near.into_iter().map(|(d, _)| self.deeds_row(d)));
            }
            _ => {
                let done: Vec<&Deed> = DEEDS.iter().filter(|d| d.done(a) > 0).collect();
                let whole = done.iter().filter(|d| d.finished(a));
                let part = done.iter().filter(|d| !d.finished(a));
                for (name, list) in [
                    ("Done", whole.collect::<Vec<_>>()),
                    ("Done in part", part.collect()),
                ] {
                    if !list.is_empty() {
                        out.push(Entry::header(format!("{name} ({})", list.len())));
                        out.extend(list.into_iter().map(|d| self.deeds_row(d)));
                    }
                }
                if out.is_empty() {
                    out.push(Entry::header(
                        "None yet. The first ones come by themselves.",
                    ));
                }
            }
        }
        out
    }

    fn deeds_row(&self, d: &'static Deed) -> Entry {
        let a = self.acct();
        let (done, of) = (d.done(a), d.steps.len());
        let icon = lantern(done, of, d.shut(a));
        let key = Key::Deed(d.num);
        if d.shut(a) {
            return Entry::new(key, "???", "a riddle")
                .icon(icon)
                .color(theme::dim());
        }
        let need = d.steps[d.next(a)].need;
        let tracked = self.character.deed.as_deref() == Some(d.id);
        let right = match (done == of, need) {
            (true, _) => "done".to_owned(),
            (_, 1) if tracked => "tracked".to_owned(),
            (_, 1) => String::new(),
            _ => {
                let pin = if tracked { "tracked " } else { "" };
                format!("{pin}{}/{need}", d.progress(a).min(need))
            }
        };
        let color = if done == of {
            theme::good()
        } else {
            theme::text()
        };
        Entry::new(key, d.name, right)
            .icon(icon)
            .preview(self.deeds_picture(d))
            .color(color)
    }

    /// What the details show over the text: what the step under way brings, else the lantern.
    fn deeds_picture(&self, d: &Deed) -> Option<Gd<Texture2D>> {
        let a = self.acct();
        let next = d.steps[d.next(a)].gifts.iter();
        next.filter_map(picture).next()
    }

    pub(super) fn deeds_hint(&self) -> Vec<Line> {
        vec![
            dim("Things worth doing, for all your characters together. Nothing here runs out."),
            dim(hint_line(&[(
                "confirm",
                "on one: keep it in sight while you play",
            )])),
        ]
    }

    pub(super) fn deeds_details(&self, num: u16) -> Vec<Line> {
        let a = self.acct();
        let Some(d) = rules::by_num(num) else {
            return Vec::new();
        };
        if let (Some(riddle), true) = (d.riddle, d.shut(a)) {
            return vec![
                ("???".to_owned(), theme::COL_ACCENT),
                norm(riddle),
                dim("A shuttered lantern: what it is shows once it is done."),
            ];
        }
        let mut out = vec![(d.name.to_owned(), theme::COL_ACCENT), norm(d.goal)];
        let (next, all) = (d.next(a), d.finished(a));
        for (i, s) in d.steps.iter().enumerate() {
            let done = a.milestones.contains(&rules::marker(d.id, i));
            let gifts: Vec<String> = s.gifts.iter().map(|g| g.describe()).collect();
            let gifts = gifts.join(", ");
            let what = if d.steps.len() == 1 && (s.need == 1 || done) {
                let verb = if done { "Brought" } else { "Brings" };
                format!("{verb}: {gifts}")
            } else if done {
                format!("+ {}: {gifts}", s.need)
            } else if i == next {
                let n = d.progress(a).min(s.need);
                format!("- {n} of {}: {gifts}", s.need)
            } else {
                format!("- {}: {gifts}", s.need)
            };
            out.push(if done {
                (what, theme::good())
            } else if i == next {
                norm(what)
            } else {
                dim(what)
            });
        }
        if d.group == Group::Together {
            out.push(dim("This one takes a friend."));
        }
        if !all {
            let on = self.character.deed.as_deref() == Some(d.id);
            let what = if on {
                "stop tracking it"
            } else {
                "track it while you play"
            };
            out.push(dim(hint_line(&[("confirm", what)])));
        }
        if !all && !matches!(d.count, Count::Save(_)) {
            out.push(dim("Counted since version 0.3."));
        }
        if self.rpg.econ.readonly {
            out.push((
                "Nothing counts here: your account was saved by a newer version of the game."
                    .to_owned(),
                theme::bad(),
            ));
        }
        out
    }

    pub(super) fn deeds_actions(&self, num: u16) -> Vec<(String, Act)> {
        let a = self.acct();
        let Some(d) = rules::by_num(num).filter(|d| !d.finished(a) && !d.shut(a)) else {
            return Vec::new();
        };
        let on = self.character.deed.as_deref() == Some(d.id);
        let text = if on { "Stop tracking" } else { "Track" };
        vec![(text.to_owned(), Act::Track)]
    }

    pub(super) fn deeds_track(&mut self, num: u16) -> Result<(&'static str, String), String> {
        let d = rules::by_num(num).ok_or("Nothing to track")?;
        let on = self.character.deed.as_deref() == Some(d.id);
        self.character.deed = (!on).then(|| d.id.to_owned());
        godot_print!("[deed] tracking {:?}", self.character.deed);
        let text = if on {
            format!("No longer tracking {}", d.name)
        } else {
            format!("Tracking {}", d.name)
        };
        Ok(("title_set", text))
    }
}

// ---------------------------------------------------------------------------------------------
// UI tour
// ---------------------------------------------------------------------------------------------

impl Game {
    /// Shows an account that is some way on; returns the real one, for [`Self::deeds_tour_end`].
    /// Nothing is saved or counted in between (`ui_tour::made_up`).
    pub(super) fn deeds_tour(&mut self) -> Real {
        let real = Real {
            account: Box::new(self.account().clone()),
            looks: self.character.owned_looks.clone(),
            tracked: self.character.deed.clone(),
            lodging: self.character.lodging.clone(),
        };
        let a = self.account();
        a.deeds.clear();
        a.milestones.retain(|m| !m.starts_with("deed/"));
        for (i, d) in DEEDS.iter().enumerate() {
            for step in 0..d.steps.len().min(i % 4) {
                a.milestones.insert(rules::marker(d.id, step));
            }
            if !d.finished(a) && d.riddle.is_none() && i % 3 != 0 {
                let n = d.steps[d.next(a)].need * 7 / 8;
                a.deeds.insert(d.id.to_owned(), n);
            }
        }
        // (Wherever it stands in the list.)
        for step in 1..4 {
            a.milestones.remove(&rules::marker("sleeping_things", step));
        }
        a.milestones.insert(rules::marker("sleeping_things", 0));
        // (Near enough to be on the page of the closest.)
        a.deeds.insert("sleeping_things".to_owned(), 9);
        // (The longest numbers.)
        a.milestones.remove(&rules::marker("worn_soles", 2));
        self.character.deed = Some("sleeping_things".to_owned());
        real
    }

    pub(super) fn deeds_tour_end(&mut self, real: Real) {
        *self.account() = *real.account;
        self.character.owned_looks = real.looks;
        self.character.deed = real.tracked;
        self.character.lodging = real.lodging;
        self.deeds.tracked = None;
        if let Some(s) = &mut self.session {
            s.quests.hud.set_deed(None);
        }
    }

    /// The made-up tracked deed on the HUD.
    pub(super) fn deeds_tour_tracked(&mut self) {
        let line = rules::tracked_line(self.acct(), &self.character);
        if let Some(s) = &mut self.session {
            s.quests.hud.set_deed(line);
        }
    }
}

/// What the tour's made-up deeds replace.
pub(crate) struct Real {
    account: Box<crate::logic::account::Account>,
    looks: std::collections::BTreeSet<(coop_protocol::Slot, u16)>,
    tracked: Option<String>,
    lodging: crate::logic::lodging::LodgingSave,
}
