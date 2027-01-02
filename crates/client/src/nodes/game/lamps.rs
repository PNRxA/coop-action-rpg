//! Lamps of one's own in play (docs/OWN_LAMPS.md): what one does about a dead post, building and dressing the lamp, warming
//! one's hands. Rules: `coop_sim::lamps`, `logic/lamps`; what it looks like: `nodes/lamp_view.rs`.
//!
//! - **How far a post is mended** is the zone's: `LampWork` asks, the prop `lamp/<post>` answers.
//! - **Who keeps which lamp** is the world's (`ClientMsg::Lamp`, `ServerMsg::LampNow`); played alone, the character's own.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{
    AnimState, ClientMsg, GameEvent, Lamp, LampAct, LampNo, PlayerId, PublicId, ServerMsg,
};
use coop_sim::balance::zone_level;
use coop_sim::lamps::work::{Act, EMPTY, GULPS, KNOTS, MENDED, ROUSED, SIT_EVERY};
use coop_sim::lamps::{AT_POST, Post, Reason, posts_in};
use godot::classes::Node2D;
use godot::prelude::*;

use super::professions::GameView;
use super::travel::MenuOpt;
use super::{Game, Session};
use crate::logic::assist;
use crate::logic::audio::ev;
use crate::logic::balance::balance;
use crate::logic::interact::{Candidate, Source};
use crate::logic::lamps::{self, Mine, WHOSE, Whose, key, parts};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::prof::data::{GameKind, prof};
use crate::logic::prof::minigame::{GameInput, Hit, MiniGame, Status};
use crate::logic::quests::QuestEvent;
use crate::logic::quests::data::Action;
use crate::nodes::lamp_view::LampView;
use crate::nodes::world_map::LampMark;
use crate::nodes::{audio, prefs, theme};

/// Things to use, by their number in the arbiter: posts by their own, and what belongs to one from its hundred on.
const PLACE: usize = 100;
/// The can where somebody set it down.
const CAN: usize = 99;
const REACH: f32 = 22.0;
/// A wrong name costs so long (s).
const WRONG: f32 = 10.0;
/// Whoever did the last thing about a post builds there; the zone answers within this (s).
const LAST: f32 = 2.0;
/// So near one is part of it (px).
const TOGETHER: f32 = 220.0;
/// The post of Wick's quest.
const FIRST: (&str, u8) = ("mossgate_walk", 1);
/// A name is one of so many.
const NAMES: usize = 5;
/// What only the others' screens care for: how much is in the can in the sender's hands (0: it is out of them).
const CARRY: u8 = 32;
/// It is said again so often, for whoever comes late (s).
const CARRY_EVERY: f32 = 2.0;
/// How often we look for parts we have come by (s).
const LOOK_EVERY: f32 = 3.0;

/// Choices in its menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    Dress(u8),
    Hang(u8),
    AskIn(u8),
    Ask(u8, PublicId),
    Leave(u8),
    TakeDown(u8),
    Warm(u8),
    /// Its keepers are long gone: our own instead.
    TakeOver(u8),
    /// That player's words and name on lamps are not shown, or are again.
    Hide(u8, PublicId, bool),
    /// Say that it was that one's lamp.
    Name(u8, usize),
}

enum Doing {
    Strike {
        post: u8,
        game: Box<MiniGame>,
        view: Box<GameView>,
    },
    Sit {
        post: u8,
        t: f32,
    },
}

pub(super) struct LampSession {
    pub view: Option<LampView>,
    /// How far each post is mended, as the zone says.
    state: BTreeMap<u8, u8>,
    /// What burns here, by post.
    pub lamps: BTreeMap<u8, Lamp>,
    doing: Option<Doing>,
    /// The can in our hands: whose post it is for, and what is left in it.
    pub can: Option<(u8, u8)>,
    /// Cans somebody of us set down.
    set_down: BTreeMap<u8, (V2, u8)>,
    hp: i32,
    /// What lies about that we have looked at.
    looked: BTreeSet<(u8, usize)>,
    /// Posts we had a hand in.
    helped: BTreeSet<u8>,
    last: Option<(u8, f32)>,
    lock: f32,
    /// The lamp that is being built, as it will be.
    pub strip: Option<super::lamp_strip::Strip>,
    today: BTreeSet<String>,
    /// Lamps we brought along into our own world: nobody is asked to dress them.
    brought: BTreeSet<u8>,
    carry_t: f32,
    look_t: f32,
    /// Lamps of ours in this world, with the hands counted.
    pub ours: Vec<coop_protocol::LampLine>,
    pub bot: super::lamps_bot::LampBot,
}

impl LampSession {
    pub fn new() -> Self {
        Self {
            view: None,
            state: BTreeMap::new(),
            lamps: BTreeMap::new(),
            doing: None,
            can: None,
            set_down: BTreeMap::new(),
            hp: 0,
            looked: BTreeSet::new(),
            helped: BTreeSet::new(),
            last: None,
            lock: 0.0,
            strip: None,
            today: BTreeSet::new(),
            brought: BTreeSet::new(),
            carry_t: 0.0,
            look_t: 0.0,
            ours: Vec::new(),
            bot: super::lamps_bot::LampBot::from_args(),
        }
    }

    pub fn busy(&self) -> bool {
        self.doing.is_some()
    }

    /// The post whose lamp is being dressed.
    pub fn dressing(&self) -> Option<u8> {
        self.strip.as_ref().map(|d| d.post)
    }

    pub fn captures_input(&self) -> bool {
        self.strip.is_some()
    }

    /// Up is not for anything here for so long (s).
    pub fn wait(&mut self, secs: f32) {
        self.lock = self.lock.max(secs);
    }

    pub fn has_helped(&self, post: u8) -> bool {
        self.helped.contains(&post)
    }

    pub fn has_looked(&self, post: u8, i: usize) -> bool {
        self.looked.contains(&(post, i))
    }

    /// Where the can of a dry post is.
    pub fn lies(&self, p: &Post) -> Option<V2> {
        self.set_down.get(&p.id).map(|c| c.0).or(p.place(0))
    }

    /// We have warmed our hands at it today.
    pub fn warmed(&self, zone: &str, post: u8) -> bool {
        self.today.contains(&today(zone, post))
    }
}

fn today(zone: &str, post: u8) -> String {
    format!("{}:{}", super::econ::now_day(), key(zone, post))
}

/// Whose lamp a nameless one was: always the same.
pub(super) fn whose(zone: &str, post: u8) -> (usize, &'static Whose) {
    let h = (zone.bytes().chain([post])).fold(7u32, |h, b| h.wrapping_mul(31) ^ u32::from(b));
    let i = h as usize % WHOSE.len();
    (i, &WHOSE[i])
}

fn name_of(npc: &str) -> String {
    let all = crate::logic::quests::data::quests();
    all.npcs
        .get(npc)
        .map_or_else(|| npc.to_owned(), |n| n.name.clone())
}

pub(super) fn whose_name(zone: &str, post: u8) -> &'static str {
    let all = crate::logic::quests::data::quests();
    let npc = whose(zone, post).1.npc;
    all.npcs.get(npc).map_or(npc, |n| &n.name)
}

fn plate(why: Reason) -> &'static str {
    match why {
        Reason::Dry => "Dry. \"Out of oil since a Tuesday.\" A can must be about somewhere",
        Reason::Nested => "Something lives in it. It looks back at you",
        Reason::Crooked => "It leans. Nobody is lit by a lamp that looks at its own feet",
        Reason::Choked => "A vine has it by the neck. It comes from somewhere: three knots hold it",
        Reason::Shy => "The wick is good, the oil is good. It doesn't want to burn for nobody",
        Reason::Named => {
            "The name on the plate is rubbed out. Something of theirs still lies about"
        }
    }
}

fn prompt(why: Reason, state: u8) -> &'static str {
    match why {
        Reason::Dry => "Up: read the plate",
        Reason::Nested if state == ROUSED => "First what came out of it",
        Reason::Nested if state == EMPTY => "Up: take the empty nest out",
        Reason::Nested => "Up: knock",
        Reason::Crooked => "Up: knock it straight",
        Reason::Choked => "Up: read the plate",
        Reason::Shy => "Up: sit down by it",
        Reason::Named => "Up: say whose lamp it was",
    }
}

impl Game {
    // ---- The place ------------------------------------------------------------------------------------------------

    pub(super) fn lamps_build(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        self.lamps_stop(s, None);
        self.strip_close(s, false);
        let l = &mut s.lamps;
        (l.can, l.last) = (None, None);
        l.lamps.clear();
        l.state.clear();
        l.set_down.clear();
        l.looked.clear();
        l.helped.clear();
        l.brought.clear();
        l.view = None;
        let zone = s.zone.zone_id.clone();
        let posts = posts_in(&zone);
        if let Some((posts, lamps)) = (s.zone.world.zone(&zone)).and_then(|z| s.lamps.bot.parade(z))
        {
            let biome = s
                .zone
                .world
                .zone(&zone)
                .map_or(coop_sim::zone::Biome::Ruins, |z| z.biome);
            godot_print!("[lamp] a row of {} in {zone}", lamps.len());
            s.lamps.view = LampView::new(root, &posts, biome);
            s.lamps.lamps = lamps;
            self.lamps_show(s);
            return;
        }
        let Some(z) = s.zone.world.zone(&zone).filter(|_| !posts.is_empty()) else {
            return;
        };
        s.lamps.view = LampView::new(root, posts, z.biome);
        if s.net.is_none() {
            self.lamps_alone(s);
            godot_print!("[lamp] {} burn in {zone}", s.lamps.lamps.len());
            self.lamps_news(s);
        }
    }

    /// Played alone the lamps that burn are our own.
    fn lamps_alone(&mut self, s: &mut Session) {
        let day = super::econ::now_day();
        let all = (self.character.lamps).lamps_in(&s.zone.zone_id, &self.character.name, day);
        s.lamps.lamps = all.into_iter().map(|l| (l.post, l)).collect();
        self.lamps_show(s);
    }

    pub(super) fn lamps_on_welcome(&mut self, s: &mut Session, lamps: Box<[Lamp]>) {
        if s.net.is_none() {
            return;
        }
        s.lamps.lamps = lamps.into_iter().map(|l| (l.post, l)).collect();
        godot_print!("[lamp] {} burn in {}", s.lamps.lamps.len(), s.zone.zone_id);
        self.lamps_show(s);
        s.send(ClientMsg::MyLamps);
        if s.store.page.is_none() {
            // (Whether it is our world: then we may take any lamp down.)
            s.send(ClientMsg::AskWorld);
        }
        // (Our own world has the lamps we built elsewhere, too. In somebody else's the server says nothing to this.)
        let zone = s.zone.zone_id.clone();
        for p in posts_in(&zone) {
            let free = !s.lamps.lamps.contains_key(&p.id);
            if let Some(m) = self
                .character
                .lamps
                .mine
                .get(&key(&zone, p.id))
                .filter(|_| free)
            {
                let (design, hung) = (m.design(), m.hung);
                s.lamps.brought.insert(p.id);
                let act = LampAct::Bring { design, hung };
                s.send(ClientMsg::Lamp { post: p.id, act });
            }
        }
        self.lamps_news(s);
    }

    /// Hands that were warmed at a lamp of ours since we last saw it.
    fn lamps_news(&mut self, s: &mut Session) {
        let zone = s.zone.zone_id.clone();
        let (me, day) = (self.lamps_me(s), super::econ::now_day());
        for (post, l) in &s.lamps.lamps {
            let k = key(&zone, *post);
            let ours = l.keepers.iter().any(|k| k.who == me);
            let Some(m) = self.character.lamps.mine.get_mut(&k).filter(|_| ours) else {
                continue;
            };
            let new = l.warmed.saturating_sub(m.hands);
            m.hands = l.warmed;
            if new == 0 {
                continue;
            }
            let who = match lamps::passers(&zone, *post, l.since, day).1 {
                Some(npc) if s.net.is_none() => format!(", {} the last of them", name_of(npc)),
                _ => String::new(),
            };
            let n = if new == 1 {
                "Somebody".to_owned()
            } else {
                format!("{new} people")
            };
            let line = format!("{n} warmed their hands at your lamp here{who}");
            godot_print!("[lamp] news: {line}");
            s.rpg.hud.push(&line, theme::COL_ACCENT);
            self.save_character_soon();
        }
    }

    /// Parts one has come by, told once.
    fn lamps_look(&mut self, s: &mut Session) {
        // (Nobody is told of parts who has never built a lamp: then all at once, by the strip.)
        if self.character.lamps.mended.is_empty() {
            return;
        }
        let mut new = Vec::new();
        for (kind, n) in parts::earned(&self.character) {
            let p = parts::get(kind, n);
            if self.character.lamps.told.insert(p.key.to_owned()) {
                new.push(p.name);
            }
        }
        if !new.is_empty() {
            godot_print!("[lamp] new parts: {}", new.join(", "));
            let line = format!("New for your lamps: {}", new.join(", "));
            s.rpg.hud.push(&line, theme::COL_ACCENT);
            self.save_character_soon();
        }
    }

    /// A friend does something about a post; what we see of it is the can in their hands.
    pub(super) fn lamps_on_work(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        _post: u8,
        what: u8,
        arg: u8,
    ) {
        if what != CARRY || s.my_id == Some(from) {
            return;
        }
        let at = s.remotes.get(&from).map(|r| (r.bind().feet(), 1));
        if let Some(v) = &mut s.lamps.view {
            v.bears(from, at.filter(|_| arg > 0));
        }
    }

    /// Cans go along with whoever has them.
    fn lamps_bearers(&mut self, s: &mut Session, dt: f32) {
        let me = s.me();
        let own = s.lamps.can.map(|_| {
            let p = s.player.bind();
            (p.feet(), p.facing())
        });
        let Some(v) = &mut s.lamps.view else {
            return;
        };
        let had = v.bearers().contains(&me);
        v.bears(me, own);
        for who in v.bearers().into_iter().filter(|w| *w != me) {
            let at = s.remotes.get(&who).map(|r| {
                let r = r.bind();
                (r.feet(), r.facing())
            });
            v.bears(who, at);
        }
        s.lamps.carry_t -= dt;
        let (post, arg) = s.lamps.can.unwrap_or((0, 0));
        if had != (arg > 0) || arg > 0 && s.lamps.carry_t <= 0.0 {
            s.lamps.carry_t = CARRY_EVERY;
            let what = CARRY;
            s.send(ClientMsg::Event(GameEvent::LampWork { post, what, arg }));
        }
    }

    /// The tip, once one stands before a dead post.
    pub(super) fn lamps_hint(&self, s: &Session) -> Option<&'static str> {
        let feet = s.player.bind().feet();
        let near = |p: &&Post| (p.feet() - feet).length() < 90.0;
        let dead = |p: &&Post| !s.lamps.lamps.contains_key(&p.id);
        let posts = posts_in(&s.zone.zone_id).iter();
        (s.lamps.view.is_some() && posts.filter(near).any(|p| dead(&p))).then_some("dead_lamp")
    }

    /// Lamps of ours in this world, and dead posts we have seen and not put right.
    pub(super) fn lamp_marks(&self, s: &Session) -> Vec<LampMark> {
        let book = &self.character.lamps;
        let mut out = Vec::new();
        let mut mark = |zone: &str, n: u8, burns: bool, tip: String| {
            if let Some(p) = posts_in(zone).iter().find(|p| p.id == n) {
                out.push(LampMark {
                    zone: zone.to_owned(),
                    pos: p.feet(),
                    burns,
                    tip,
                });
            }
        };
        if s.net.is_some() {
            for l in &s.lamps.ours {
                let whose = if l.first {
                    "Your lamp"
                } else {
                    "A lamp you share"
                };
                let tip = format!("{whose}: {} warmed their hands", l.warmed);
                mark(&l.zone, l.post, true, tip);
            }
        } else {
            for (zone, n) in book.mine.keys().filter_map(|k| lamps::split(k)) {
                mark(zone, n, true, "Your lamp".to_owned());
            }
        }
        // (Wick has told where the first one is.)
        let first = key(FIRST.0, FIRST.1);
        let told = self.character.quests.is_active("nobodys_round") && !book.seen.contains(&first);
        let seen = book.seen.iter().chain(told.then_some(&first));
        for k in seen.filter(|k| !book.mended.contains(*k)) {
            if let Some((zone, n)) = lamps::split(k) {
                mark(zone, n, false, "A dead lamp".to_owned());
            }
        }
        out
    }

    pub(super) fn lamps_show(&mut self, s: &mut Session) {
        let state: BTreeMap<u8, u8> = (posts_in(&s.zone.zone_id).iter())
            .map(|p| (p.id, Self::post_state(s, p)))
            .collect();
        let mut all = s.lamps.lamps.clone();
        let built = s.lamps.dressing();
        // (What one is choosing is on one's own screen at once.)
        if let Some((post, m)) = s.lamps.strip.as_ref().map(|t| (t.post, &t.mine))
            && let Some(l) = all.get_mut(&post)
        {
            l.design = m.design();
            let me = self.lamps_me(s);
            if let Some(k) = l.keepers.iter_mut().find(|k| k.who == me) {
                k.hung = m.hung;
            }
        }
        if let Some(v) = &mut s.lamps.view {
            v.show(&all, |p| state.get(&p).copied().unwrap_or(0));
            v.front(built);
            for (post, (at, _)) in &s.lamps.set_down {
                v.can(*post, Some(*at));
            }
            if let Some((post, _)) = s.lamps.can {
                v.can(post, None);
            }
        }
    }

    pub(super) fn lamps_lights(s: &Session) -> Vec<crate::nodes::lighting::Source> {
        (s.lamps.view.as_ref()).map_or_else(Vec::new, |v| v.lights(&s.lamps.lamps))
    }

    /// Who we are on a lamp.
    pub(super) fn lamps_me(&self, s: &Session) -> PublicId {
        let me = s.my_id.and_then(|id| s.zone.party.get(&id));
        me.filter(|_| s.net.is_some())
            .map_or(PublicId::default(), |m| m.who)
    }

    pub(super) fn post_state(s: &Session, p: &Post) -> u8 {
        s.lamps.state.get(&p.id).copied().unwrap_or(0)
    }

    fn lamp_work(s: &Session, post: u8, act: Act) {
        let (what, arg) = act.wire();
        s.send(ClientMsg::Event(GameEvent::LampWork { post, what, arg }));
    }

    // ---- What one is told -------------------------------------------------------------------------------------------

    /// The zone says how far a post is mended.
    pub(super) fn lamps_on_prop(&mut self, s: &mut Session, post: u8, state: u8) {
        let Some(p) = posts_in(&s.zone.zone_id).iter().find(|p| p.id == post) else {
            return;
        };
        godot_print!("[lamp] post {post} ({}) stands at {state}", p.why.id());
        let was = s.lamps.state.insert(post, state).unwrap_or(0);
        let says = [2, 5, 8].iter().position(|at| was < *at && *at <= state);
        if let Some(i) = says.filter(|_| p.why == Reason::Shy && s.lamps.busy()) {
            s.rpg
                .hud
                .push(lamps::shy(&s.zone.zone_id, post, i), theme::COL_ACCENT);
        }
        if state == ROUSED && p.why == Reason::Nested {
            audio::play(ev::ENEMY_SPAWNED);
        }
        if state == MENDED {
            self.lamps_stop(s, None);
            let feet = s.player.bind().feet();
            let near = (p.feet() - feet).length() < TOGETHER;
            // (Who kept the way clear, or the lodgers busy, had a part in it.)
            if s.lamps.helped.contains(&post) || near {
                self.lamp_mended(s, p);
            }
            if s.lamps.last.is_some_and(|(n, _)| n == post) && !s.lamps.lamps.contains_key(&post) {
                self.lamp_light(s, post);
            }
        }
        self.lamps_show(s);
    }

    /// We had a part in it: paid once for each post.
    fn lamp_mended(&mut self, s: &mut Session, p: &Post) {
        if !self
            .character
            .lamps
            .mended
            .insert(key(&s.zone.zone_id, p.id))
        {
            return;
        }
        let (coins, xp) = balance().bounty_reward(zone_level(&s.zone.zone_id));
        let of = |v: u32| (v as f32 * lamps::PAY).round() as u32;
        self.character.earn(of(coins));
        godot_print!(
            "[lamp] mended {}/{} coins={} xp={}",
            s.zone.zone_id,
            p.id,
            of(coins),
            of(xp)
        );
        let mut line = format!("A dead lamp put right: +{} coins", of(coins));
        if let Some(x) = self.giant_xp(s, of(xp)) {
            line.push_str(&format!(", {x}"));
        }
        s.rpg.hud.push(&line, theme::COL_ACCENT);
        audio::play(ev::PROF_STRIKE_PERFECT);
        self.sync_character(s);
        self.save_character_soon();
    }

    pub(super) fn lamps_on_msg(&mut self, s: &mut Session, msg: ServerMsg) {
        match msg {
            ServerMsg::LampNow { post, lamp, by } => self.lamp_now(s, post, lamp, by),
            ServerMsg::LampNo { post, why } => {
                godot_print!("[lamp] post {post}: no, {why:?}");
                s.lamps.last = None;
                let line = match why {
                    LampNo::Nothing => "Nothing burns here any more",
                    LampNo::Taken => "Somebody was quicker. They can share it: Up at it",
                    LampNo::OneEach => "You have a lamp in this place already. One each",
                    LampNo::Full => "Four share it: there is no hook left",
                    LampNo::NotYours => "That is for its keeper to say",
                    LampNo::Nobody => "This world keeps no lamps. Yours stands in your own",
                    LampNo::Again => "Your hands are warm already",
                };
                s.rpg.hud.push(line, theme::dim());
                if why == LampNo::Nobody {
                    self.lamp_noted(s, post, self.character.lamps.first_look());
                }
            }
            ServerMsg::MyLamps { lamps } => s.lamps.ours = lamps,
            _ => {}
        }
    }

    fn lamp_now(&mut self, s: &mut Session, post: u8, lamp: Option<Lamp>, by: PlayerId) {
        let was = s.lamps.lamps.get(&post).cloned();
        let ours = s.my_id == Some(by);
        let me = self.lamps_me(s);
        match lamp {
            Some(l) => {
                if was.is_none() {
                    audio::play(ev::LAMP_WAKE);
                    godot_print!("[lamp] lit {}/{post} by #{}", s.zone.zone_id, by.0);
                }
                if let Some(k) = l.keepers.iter().position(|k| k.who == me).filter(|_| ours) {
                    let mut m = Mine {
                        since: l.since,
                        ..Default::default()
                    };
                    m.dress(&l.design, l.keepers[k].hung);
                    let brought = s.lamps.brought.contains(&post) && was.is_none();
                    if k == 0 && !brought {
                        m.hands = l.warmed;
                        self.lamp_noted(s, post, m);
                    } else if was
                        .as_ref()
                        .is_some_and(|w| w.keepers.len() < l.keepers.len())
                    {
                        godot_print!("[lamp] shares {}/{post}", s.zone.zone_id);
                    }
                }
                if ours && was.as_ref().is_some_and(|w| w.warmed < l.warmed) {
                    godot_print!("[lamp] warmed {}/{post}", s.zone.zone_id);
                    self.character.lamps.hands += 1;
                    self.save_character_soon();
                    let line = "You warm your hands. Somebody will be glad to hear it";
                    s.rpg.hud.push(line, theme::COL_ACCENT);
                }
                let asks = |l: &Lamp| l.asked.contains(&me);
                if asks(&l) && !was.as_ref().is_some_and(asks) {
                    let line = "You are asked to share the lamp here: Up at it";
                    s.rpg.hud.push(line, theme::COL_ACCENT);
                }
                s.lamps.lamps.insert(post, l);
            }
            None => {
                s.lamps.lamps.remove(&post);
                if s.lamps.dressing() == Some(post) {
                    self.strip_close(s, false);
                }
            }
        }
        let first = s.lamps.lamps.get(&post).and_then(|l| l.keepers.first());
        if ours && s.lamps.brought.remove(&post) {
            godot_print!("[lamp] brought {}/{post} along", s.zone.zone_id);
        } else if ours && was.is_none() && first.is_some_and(|k| k.who == me) {
            s.lamps.last = None;
            s.send(ClientMsg::MyLamps);
            self.lamp_dress(s, post);
        }
        self.lamps_show(s);
    }

    /// A lamp of ours goes into our book.
    fn lamp_noted(&mut self, s: &mut Session, post: u8, m: Mine) {
        s.quests.push(QuestEvent::Action(Action::LightLamp));
        let l = &mut self.character.lamps;
        l.last = Some(m.clone());
        l.mine.insert(key(&s.zone.zone_id, post), m);
        self.save_character_soon();
    }

    // ---- Building it --------------------------------------------------------------------------------------------------

    /// Asks the world for something at a post; played alone it is done at once.
    fn lamp_ask(&mut self, s: &mut Session, post: u8, act: LampAct) {
        if s.net.is_some() {
            s.send(ClientMsg::Lamp { post, act });
            return;
        }
        let zone = s.zone.zone_id.clone();
        let k = key(&zone, post);
        match act {
            LampAct::Light { design, hung, .. } => {
                let mut m = Mine {
                    since: super::econ::now_day(),
                    ..Default::default()
                };
                m.dress(&design, hung);
                self.lamp_noted(s, post, m);
                audio::play(ev::LAMP_WAKE);
                godot_print!("[lamp] lit {k} alone");
                self.lamps_alone(s);
                s.lamps.last = None;
                self.lamp_dress(s, post);
                return;
            }
            LampAct::Dress(d) => {
                if let Some(m) = self.character.lamps.mine.get(&k).cloned() {
                    let mut m = m;
                    let hung = m.hung;
                    m.dress(&d, hung);
                    self.lamp_noted(s, post, m);
                }
            }
            LampAct::Hang(hung) => {
                if let Some(m) = self.character.lamps.mine.get(&k).cloned() {
                    self.lamp_noted(s, post, Mine { hung, ..m });
                }
            }
            LampAct::Leave | LampAct::TakeDown => {
                self.character.lamps.mine.remove(&k);
                self.save_character_soon();
            }
            LampAct::Ask(_) | LampAct::Warm | LampAct::Bring { .. } => {}
        }
        self.lamps_alone(s);
    }

    fn lamp_light(&mut self, s: &mut Session, post: u8) {
        s.lamps.brought.remove(&post);
        let feet = s.player.bind().feet();
        let near = (s.remotes.iter())
            .filter(|(_, r)| (r.bind().feet() - feet).length() < TOGETHER)
            .filter_map(|(id, _)| s.zone.party.get(id));
        let with: Vec<PublicId> = near.map(|m| m.who).take(3).collect();
        let k = key(&s.zone.zone_id, post);
        let book = &self.character.lamps;
        let m = book
            .mine
            .get(&k)
            .cloned()
            .unwrap_or_else(|| book.first_look());
        let (design, hung) = (m.design(), m.hung);
        self.lamp_ask(s, post, LampAct::Light { design, hung, with });
    }

    /// The strip over a lamp of ours, or over one we share.
    fn lamp_dress(&mut self, s: &mut Session, post: u8) {
        let me = self.lamps_me(s);
        let Some(l) = s.lamps.lamps.get(&post) else {
            return;
        };
        let at = l.keepers.iter().position(|k| k.who == me);
        let mut m = Mine {
            since: l.since,
            ..Default::default()
        };
        m.dress(&l.design, at.map_or(0, |i| l.keepers[i].hung));
        self.strip_open(s, post, m, at == Some(0));
    }

    pub(super) fn lamps_menu_pick(&mut self, s: &mut Session, pick: Pick) {
        match pick {
            Pick::Dress(post) => self.lamp_dress(s, post),
            Pick::Hang(post) => self.lamp_dress(s, post),
            Pick::AskIn(post) => self.lamp_ask_menu(s, post),
            Pick::Ask(post, who) => {
                self.lamp_ask(s, post, LampAct::Ask(who));
                s.rpg
                    .hud
                    .push("Asked. They hang something on it at the lamp", theme::dim());
            }
            Pick::Leave(post) => self.lamp_ask(s, post, LampAct::Leave),
            Pick::TakeDown(post) => self.lamp_ask(s, post, LampAct::TakeDown),
            Pick::TakeOver(post) => self.lamp_light(s, post),
            Pick::Warm(post) => self.lamp_warm(s, post),
            Pick::Hide(post, who, on) => {
                prefs::update(|p| p.online.hide_keeper(&who.to_string(), on));
                self.lamp_menu(s, post);
            }
            Pick::Name(post, i) => self.lamp_named(s, post, i),
        }
    }

    /// It shall look like that from now on.
    pub(super) fn lamp_dressed(&mut self, s: &mut Session, post: u8, m: &Mine, first: bool) {
        let me = self.lamps_me(s);
        let Some(l) = s.lamps.lamps.get(&post) else {
            return;
        };
        let hung = l.keepers.iter().find(|k| k.who == me).map(|k| k.hung);
        if first && l.design != m.design() {
            godot_print!("[lamp] dressed {}/{post}: {m:?}", s.zone.zone_id);
            self.lamp_ask(s, post, LampAct::Dress(m.design()));
        }
        if hung != Some(m.hung) {
            self.lamp_ask(s, post, LampAct::Hang(m.hung));
        }
        self.lamps_show(s);
    }

    /// Up at a lamp that burns.
    fn lamp_menu(&mut self, s: &mut Session, post: u8) {
        let Some(l) = s.lamps.lamps.get(&post) else {
            return;
        };
        let me = self.lamps_me(s);
        let at = l.keepers.iter().position(|k| k.who == me);
        let online = prefs::get().online;
        let hidden = |who: PublicId| who != me && online.hides_keeper(&who.to_string());
        let name = |k: &coop_protocol::LampKeeper| {
            if hidden(k.who) {
                "Somebody".to_owned()
            } else {
                k.name.clone()
            }
        };
        let names: Vec<String> = l.keepers.iter().map(name).collect();
        let first = l.keepers.first().map_or(me, |k| k.who);
        let title = match at {
            Some(0) if names.len() == 1 => "Your lamp".to_owned(),
            _ => format!("{}'s lamp", names.join(" and ")),
        };
        let info = |t: String| (t, MenuOpt::Info);
        let mut opts = Vec::new();
        // (Whoever is muted is so here, too.)
        let muted =
            |k: &coop_protocol::LampKeeper| k.who != me && prefs::music(|m| m.is_muted(&k.name));
        let quiet = (l.keepers.first())
            .is_some_and(|k| first != me && prefs::get().hides_words(&first.to_string(), &k.name));
        if !l.design.words.is_empty() {
            opts.push(info(if quiet {
                "(words hidden)".to_owned()
            } else {
                format!("\"{}\"", l.design.words)
            }));
        }
        opts.push(info(format!("Hands warmed here: {}", l.warmed)));
        let sel = opts.len();
        let pick = |t: &str, p: Pick| (t.to_owned(), MenuOpt::Lamp(p));
        match at {
            Some(0) => opts.push(pick("Dress it anew", Pick::Dress(post))),
            Some(_) => opts.push(pick("Hang something else on it", Pick::Hang(post))),
            None => opts.push(pick("Warm your hands", Pick::Warm(post))),
        }
        if at.is_none() && !l.asked.contains(&me) && l.keepers.len() < 4 {
            opts.push(info("Its keeper can ask you to share it".to_owned()));
        }
        if l.asked.contains(&me) && at.is_none() {
            opts.push(pick("Share it: hang something on it", Pick::Hang(post)));
        }
        if at.is_some() && s.net.is_some() {
            opts.push(pick("Ask somebody to share it", Pick::AskIn(post)));
            if l.keepers.len() > 1 {
                opts.push(pick("Leave it to the others", Pick::Leave(post)));
            }
        }
        for k in l.keepers.iter().filter(|k| k.who != me) {
            let on = !hidden(k.who);
            let line = if on {
                if muted(k) {
                    format!("{} is muted: hide the name, too", k.name)
                } else {
                    format!("Hide what {} writes on lamps", k.name)
                }
            } else {
                "Show again what was hidden".to_owned()
            };
            opts.push((line, MenuOpt::Lamp(Pick::Hide(post, k.who, on))));
        }
        if l.gone && at.is_none() {
            let line = "Nobody has seen to it for long: build your own here";
            opts.push(pick(line, Pick::TakeOver(post)));
        }
        let founder = s.store.page.as_ref().is_some_and(|p| p.founder);
        if at == Some(0) || founder {
            opts.push(pick("Take it down", Pick::TakeDown(post)));
        }
        self.show_list_menu(s, &title, opts, sel);
    }

    fn lamp_ask_menu(&mut self, s: &mut Session, post: u8) {
        let here = s.remotes.keys().filter_map(|id| s.zone.party.get(id));
        let mut opts: Vec<(String, MenuOpt)> = here
            .filter(|m| m.who != PublicId::default())
            .map(|m| (m.name.clone(), MenuOpt::Lamp(Pick::Ask(post, m.who))))
            .collect();
        if opts.is_empty() {
            opts.push(("Nobody else is here".to_owned(), MenuOpt::Info));
        }
        self.show_list_menu(s, "Who shall share it?", opts, 0);
    }

    fn lamp_warm(&mut self, s: &mut Session, post: u8) {
        s.player
            .bind_mut()
            .set_pose(Some(AnimState::Forage), Some(1.6));
        s.lamps.today.insert(today(&s.zone.zone_id, post));
        self.lamp_ask(s, post, LampAct::Warm);
    }

    // ---- Mending ----------------------------------------------------------------------------------------------------------

    pub(super) fn lamps_candidates(&self, s: &Session, feet: V2, out: &mut Vec<Candidate>) {
        if s.lamps.view.is_none() || s.lamps.busy() || self.chart_digs_here(s, feet) {
            return;
        }
        let one = |n: usize, at: V2| Candidate::new(Source::Lamp, n, at, REACH);
        for p in posts_in(&s.zone.zone_id) {
            let n = usize::from(p.id);
            let (x, y) = AT_POST;
            out.push(Candidate::new(Source::Lamp, n, p.feet(), x).vertical(y, 10.0));
            let state = Self::post_state(s, p);
            // (Nor does whoever put it right once have anything to do here.)
            let known = self.character.lamps.is_mended(&s.zone.zone_id, p.id);
            if s.lamps.lamps.contains_key(&p.id) || state >= MENDED || known {
                continue;
            }
            match p.why {
                Reason::Dry if s.lamps.can.is_none() => {
                    let lies = s.lamps.set_down.get(&p.id).map(|c| c.0);
                    out.extend(lies.or(p.place(0)).map(|at| one(PLACE * n, at)));
                }
                Reason::Choked => out.extend(
                    (0..usize::from(KNOTS))
                        .filter(|i| state & 1 << i == 0)
                        .filter_map(|i| Some(one(PLACE * n + i, p.place(i)?))),
                ),
                Reason::Named => out.extend(
                    (0..p.places.len()).filter_map(|i| Some(one(PLACE * n + i, p.place(i)?))),
                ),
                _ => {}
            }
        }
        if s.lamps.can.is_some() {
            out.push(one(CAN, feet).usable(false));
        }
    }

    /// Whoever works at a post stands still; whoever carries oil neither fights nor dashes.
    pub(super) fn lamps_input(&mut self, s: &mut Session, mut input: MoveInput) -> MoveInput {
        match &s.lamps.doing {
            Some(Doing::Sit { .. }) => {
                let up = input.x.abs() > 0.3
                    || input.jump_pressed
                    || input.dash_pressed
                    || input.attack_pressed;
                if !up || s.lamps.bot.sits() {
                    return MoveInput::default();
                }
                self.lamps_stop(s, None);
            }
            Some(Doing::Strike { .. }) => return MoveInput::default(),
            None => {}
        }
        if s.lamps.can.is_some() {
            input.attack_pressed = false;
            input.attack_held = false;
            input.aim = false;
            input.stick = None;
            input.dash_pressed = false;
        }
        input
    }

    fn lamps_stop(&mut self, s: &mut Session, why: Option<&str>) {
        if let Some(d) = s.lamps.doing.take() {
            match d {
                Doing::Strike { mut view, .. } => {
                    view.free();
                    Self::cosmetic_gather_pose(s, "delving", false);
                }
                Doing::Sit { .. } => s.player.bind_mut().set_pose(None, None),
            }
            s.lamps.lock = 0.4;
        }
        if let Some(w) = why {
            s.rpg.hud.push(w, theme::dim());
        }
    }

    /// We did something about a post.
    fn lamp_did(s: &mut Session, post: u8, act: Act) {
        s.lamps.helped.insert(post);
        s.lamps.last = Some((post, LAST));
        Self::lamp_work(s, post, act);
    }

    pub(super) fn post_used(&mut self, s: &mut Session, p: &Post) {
        let post = p.id;
        let state = Self::post_state(s, p);
        let k = key(&s.zone.zone_id, post);
        if self.character.lamps.seen.insert(k) {
            self.save_character_soon();
        }
        if s.lamps.lamps.contains_key(&post) {
            self.lamp_menu(s, post);
            return;
        }
        if state >= MENDED || self.character.lamps.is_mended(&s.zone.zone_id, post) {
            self.lamp_light(s, post);
            return;
        }
        match p.why {
            Reason::Dry => match s.lamps.can {
                Some((of, gulps)) if of == post => {
                    s.lamps.can = None;
                    s.lamps.set_down.remove(&post);
                    audio::play(ev::HAUL_POUR);
                    Self::lamp_did(s, post, Act::Pour(gulps));
                }
                _ => s.rpg.hud.push(plate(p.why), theme::COL_ACCENT),
            },
            Reason::Nested if state == ROUSED => {}
            Reason::Nested if state == EMPTY => Self::lamp_did(s, post, Act::Clear),
            Reason::Nested => {
                s.rpg
                    .hud
                    .push("You knock. Somebody is home", theme::COL_ACCENT);
                Self::lamp_did(s, post, Act::Rouse);
            }
            Reason::Crooked => self.post_strikes(s, p),
            Reason::Choked => s.rpg.hud.push(plate(p.why), theme::COL_ACCENT),
            Reason::Shy => {
                s.player.bind_mut().set_pose(Some(AnimState::Sit), None);
                s.rpg.hud.push(plate(p.why), theme::COL_ACCENT);
                s.lamps.doing = Some(Doing::Sit { post, t: 0.0 });
            }
            Reason::Named => self.post_names(s, p),
        }
    }

    fn post_strikes(&mut self, s: &mut Session, p: &Post) {
        let window = self.character.bonuses().prof_of("delving").window_pct;
        let seed = s.rng.next_u32();
        let game = MiniGame::new(&prof().tuning, GameKind::Strike, 1, window, None, seed);
        let mut view = GameView::new(&mut s.prof.world_ui(), p.feet() - V2::new(0.0, 84.0));
        view.set_prompts(&game.prompts());
        Self::cosmetic_gather_pose(s, "delving", true);
        s.lamps.hp = s.player.bind().hp;
        s.lamps.doing = Some(Doing::Strike {
            post: p.id,
            game: Box::new(game),
            view: Box::new(view),
        });
    }

    fn post_names(&mut self, s: &mut Session, p: &Post) {
        let (right, _) = whose(&s.zone.zone_id, p.id);
        let looked = (0..3)
            .filter(|i| s.lamps.looked.contains(&(p.id, *i)))
            .count();
        let mut opts = vec![(
            format!("{} ({looked} of 3 things looked at)", plate(p.why)),
            MenuOpt::Info,
        )];
        // (The right one and its neighbours in the list, from a place that is always the same.)
        let from = (right + WHOSE.len() - usize::from(p.id) % NAMES) % WHOSE.len();
        for i in (0..NAMES).map(|i| (from + i) % WHOSE.len()) {
            opts.push((name_of(WHOSE[i].npc), MenuOpt::Lamp(Pick::Name(p.id, i))));
        }
        self.show_list_menu(s, "Whose lamp was it?", opts, 1);
    }

    fn lamp_named(&mut self, s: &mut Session, post: u8, i: usize) {
        let (right, w) = whose(&s.zone.zone_id, post);
        if i == right {
            let line = format!("{}'s lamp. It remembers", name_of(w.npc));
            s.rpg.hud.push(&line, theme::COL_ACCENT);
            Self::lamp_did(s, post, Act::Name);
        } else {
            s.lamps.lock = WRONG;
            audio::play(ev::UI_CANCEL);
            s.rpg
                .hud
                .push("The wick smokes, and thinks of somebody else", theme::dim());
        }
    }

    /// Something that belongs to a post: a can, a knot, a thing that lies about.
    pub(super) fn place_used(&mut self, s: &mut Session, p: &Post, i: usize) {
        match p.why {
            Reason::Dry => {
                let left = s.lamps.set_down.remove(&p.id).map_or(GULPS, |c| c.1);
                s.lamps.can = Some((p.id, left));
                s.lamps.hp = s.player.bind().hp;
                audio::play(ev::HAUL_POUR);
                s.rpg.hud.push(
                    "Hands full: no fighting, and mind your step",
                    theme::COL_ACCENT,
                );
                self.lamps_show(s);
            }
            Reason::Choked => {
                audio::play(ev::PROF_STRIKE);
                let at = p.place(i).unwrap_or_default() - V2::new(0.0, 8.0);
                s.combat
                    .fx
                    .bind_mut()
                    .hit_spark(at, V2::new(0.0, -1.0), false);
                Self::lamp_did(s, p.id, Act::Cut(i as u8));
            }
            Reason::Named => {
                let (_, w) = whose(&s.zone.zone_id, p.id);
                s.lamps.looked.insert((p.id, i));
                s.lamps.helped.insert(p.id);
                s.rpg.hud.push(w.left[i % 3], theme::COL_ACCENT);
            }
            _ => {}
        }
    }

    pub(super) fn lamps_tick(&mut self, s: &mut Session, dt: f32) {
        self.strip_tick(s, dt);
        if s.lamps.view.is_none() {
            return;
        }
        self.lamps_bot(s, dt);
        self.lamps_bearers(s, dt);
        s.lamps.look_t -= dt;
        if s.lamps.look_t <= 0.0 {
            s.lamps.look_t = LOOK_EVERY;
            self.lamps_look(s);
        }
        if let Some(v) = &mut s.lamps.view {
            v.tick(dt);
        }
        s.lamps.lock = (s.lamps.lock - dt).max(0.0);
        s.lamps.last = s
            .lamps
            .last
            .and_then(|(p, t)| (t > dt).then_some((p, t - dt)));
        self.lamps_hurt(s);
        match s.lamps.doing.take() {
            Some(Doing::Strike { post, game, view }) => self.strike_tick(s, post, game, view, dt),
            Some(Doing::Sit { post, t }) => self.sit_tick(s, post, t + dt),
            None => self.lamps_interact(s),
        }
    }

    /// A blow taken spills oil, and ends what one was doing.
    fn lamps_hurt(&mut self, s: &mut Session) {
        let (alive, hp, feet) = {
            let p = s.player.bind();
            (p.alive(), p.hp, p.feet())
        };
        let hurt = hp < s.lamps.hp;
        s.lamps.hp = hp;
        if !alive || hurt {
            self.strip_blow(s);
            self.lamps_stop(s, None);
        }
        let Some((post, gulps)) = s.lamps.can else {
            return;
        };
        if !alive {
            s.lamps.can = None;
            s.lamps.set_down.insert(post, (feet, gulps));
            self.lamps_show(s);
        } else if hurt {
            audio::play(ev::HAUL_SPILL);
            s.lamps.can = (gulps > 1).then_some((post, gulps - 1));
            let line = match gulps {
                1 => "Spilt, all of it. The can is where it was",
                _ => "Some of the oil is spilt",
            };
            s.rpg.hud.push(line, theme::COL_ACCENT);
            self.lamps_show(s);
        }
    }

    fn lamps_interact(&mut self, s: &mut Session) {
        let Some(n) = s.interact.of(Source::Lamp) else {
            return;
        };
        if s.lamps.captures_input()
            || !s.player.bind().alive()
            || s.zone.overlay_open()
            || s.zone.fade_active()
        {
            return;
        }
        if s.lamps.lock > 0.0 {
            return;
        }
        let pressed = s.interact.pressed_on(Source::Lamp, n);
        if n == CAN {
            s.zone.prompt = Some("Up: set the can down");
            if pressed && let Some((post, gulps)) = s.lamps.can.take() {
                let feet = s.player.bind().feet();
                s.lamps.set_down.insert(post, (feet, gulps));
                self.lamps_show(s);
            }
            return;
        }
        let (post, place) = if n < PLACE {
            (n, None)
        } else {
            (n / PLACE, Some(n % PLACE))
        };
        let Some(p) = (posts_in(&s.zone.zone_id).iter()).find(|p| usize::from(p.id) == post) else {
            return;
        };
        let state = Self::post_state(s, p);
        let known = self.character.lamps.is_mended(&s.zone.zone_id, p.id);
        s.zone.prompt = Some(match (place, p.why) {
            (Some(_), Reason::Dry) => "Up: take the can of oil",
            (Some(_), Reason::Choked) => "Up: cut the knot",
            (Some(_), _) => "Up: look at it",
            (None, _) if let Some(l) = s.lamps.lamps.get(&p.id) => {
                let me = self.lamps_me(s);
                if l.keepers.iter().any(|k| k.who == me) {
                    "Up: see to your lamp"
                } else if l.asked.contains(&me) {
                    "Up: share this lamp"
                } else {
                    "Up: warm your hands"
                }
            }
            (None, _) if state >= MENDED || known => "Up: light your lamp here",
            (None, Reason::Dry) if s.lamps.can.is_some_and(|c| c.0 == p.id) => "Up: pour it in",
            (None, why) => prompt(why, state),
        });
        if pressed {
            match place {
                Some(i) => self.place_used(s, p, i),
                None => self.post_used(s, p),
            }
        }
    }

    fn strike_tick(
        &mut self,
        s: &mut Session,
        post: u8,
        mut game: Box<MiniGame>,
        mut view: Box<GameView>,
        dt: f32,
    ) {
        let bot = self.opts.prof_bot;
        if !bot && super::professions::just("dash") {
            s.lamps.doing = Some(Doing::Strike { post, game, view });
            self.lamps_stop(s, Some("Stopped"));
            return;
        }
        let input = if bot {
            game.bot()
        } else if self.menu_is_open() {
            GameInput::default()
        } else {
            super::professions::read_game_input()
        };
        let st = game.tick(assist::check_dt(dt, prefs::timing()), input);
        if let Some(hit) = game.take_hit() {
            audio::play(match hit {
                Hit::Perfect => ev::PROF_STRIKE_PERFECT,
                Hit::Good => ev::PROF_STRIKE,
                Hit::Miss => ev::UI_CANCEL,
            });
            if hit != Hit::Miss {
                let blow = if hit == Hit::Perfect { 2 } else { 1 };
                Self::lamp_did(s, post, Act::Strike(blow));
            }
        }
        view.show(game.view());
        view.set_prompts(&game.prompts());
        s.lamps.doing = Some(Doing::Strike { post, game, view });
        // (It goes on until the post stands.)
        match st {
            Status::Running => {}
            Status::Done(_) => {
                self.lamps_stop(s, None);
                let posts = posts_in(&s.zone.zone_id);
                if let Some(p) = posts.iter().find(|p| p.id == post) {
                    self.post_strikes(s, p);
                }
            }
            Status::Failed(_) => self.lamps_stop(s, Some("It slips. Up: try again")),
        }
    }

    fn sit_tick(&mut self, s: &mut Session, post: u8, t: f32) {
        let t = if t >= SIT_EVERY {
            let plays = s.music.playing().is_some();
            Self::lamp_did(s, post, Act::Sit(1 + u8::from(plays)));
            t - SIT_EVERY
        } else {
            t
        };
        s.zone.prompt = Some("You keep it company");
        s.lamps.doing = Some(Doing::Sit { post, t });
    }
}
