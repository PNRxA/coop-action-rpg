//! What comes from the server or, through it, from other players is cut to size before the game
//! sees it: lists and texts to bounds far above anything honest, numbers that end up in a save
//! to what the game can bring about (docs/WORLD_STORE.md#what-a-client-accepts). Pure; the
//! network thread calls [`tidy`] on every message (`net.rs`).
//!
//! Numbers with a fraction (places, speeds, seconds) are what reaches the engine and the maths of
//! the game, where one that is no number spreads, or stops the game. Here is the one place that
//! judges them: a few are put right, because the rest of their message still counts; then
//! `floats.rs` looks at every one that is left, whatever message it is in, and [`tidy`] drops a
//! message that still has a bad one. A new field needs nothing here, unless it may honestly be
//! larger than [`FAR`].
//!
//! Goods are not touched here beyond their size: `logic/plausible.rs` judges them, and what it
//! refuses stays whole on the server.

use std::collections::BTreeMap;

use coop_protocol::store::{MAX_GOODS_ITEMS, MAX_ITEM_BYTES, MAX_STORE_NOTE};
use coop_protocol::{
    ChestLine, DUEL_MAX_ROUNDS, DuelMsg, EnemyAi, EntityState, GameEvent, Goods, Held,
    LODGING_MAX_NOTE, LODGING_MAX_SHOWN, LODGING_MAX_TEXT, LODGING_MAX_TROPHIES, LodgingLayout,
    LodgingMsg, MAX_NAME_LEN, MAX_WORLD_LEN, MAX_ZONE_LEN, MUSIC_MAX_NOTES, MUSIC_MAX_TUNE,
    MarketSale, MusicMsg, PartyMember, PlayerId, PlayerInfo, PlayerProfile, PlayerState, ServerMsg,
    TradeStep, ZoneMemo,
};

use super::duel;

mod floats;

/// Largest message a server may send: twice what it would hold back for one client altogether
/// before it gives that client up. (The largest honest ones are a full letter box, a world page
/// and a full market: well under 3 MB.)
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

/// Players in one list: everybody in a zone, a world, or ever seen in it.
pub const MAX_PEOPLE: usize = 16_384;
/// Entries of any other list (the market has 400 listings, a chest 200 parcels, a zone 1024
/// props).
pub const MAX_ENTRIES: usize = 4096;
/// Letters of a title, an item's name, an id.
const MAX_LABEL: usize = 128;
/// Letters of a chat line, before `social::clean_chat` cuts it to what a line shows.
const MAX_CHAT: usize = 1024;
/// Latest time a server's clock may show (the year 2200): it sets the day of the daily things.
const MAX_CLOCK: u64 = 7_258_118_400;
/// Most damage of one hit (health is an `i32`: what is left of it after a hit must be, too).
const MAX_DAMAGE: i32 = i32::MAX / 4;

/// Farthest place (px), highest speed, longest time (s): forty times the widest level, and more
/// than a day.
const FAR: f32 = 1e5;
/// Of a foe's [`EnemyAi::spot`] and `aim`, which carry more than places: a mini-boss packs where
/// its statues stand into two whole numbers, as large as a float holds exactly.
const PACKED: f32 = 16_777_216.0;
/// Widest circle in which a song, a feast or a photo reaches anybody (px): ten times the widest.
const MAX_REACH: f32 = 2000.0;
/// Longest warning before a shot, a blow or a cast (s). The longest in the game's data is under
/// two; bosses' volleys and the channel of the self-heal stay under this too.
const MAX_WARNING: f32 = 10.0;

/// Cuts a list to `max`. A list that was over it gives its memory back too: the bounds on what
/// waits and what is kept would mean little otherwise.
fn cut<T>(list: &mut Vec<T>, max: usize) {
    if list.len() > max {
        list.truncate(max);
        list.shrink_to_fit();
    }
}

/// Cuts `s` to `max` letters and drops control characters. (A text of more lines than one, or
/// one that rings the terminal's bell, is no name.)
fn text(s: &mut String, max: usize) {
    if s.len() <= max && !s.chars().any(char::is_control) {
        return;
    }
    *s = s.chars().filter(|c| !c.is_control()).take(max).collect();
}

fn name(s: &mut String) {
    text(s, MAX_NAME_LEN);
}

/// Goods too large to be true stay too large (or become empty texts), so that they are refused.
fn goods(g: &mut Goods) {
    cut(&mut g.items, MAX_GOODS_ITEMS + 1);
    g.items.iter_mut().for_each(item);
}

fn item(json: &mut String) {
    if json.len() > MAX_ITEM_BYTES {
        *json = String::new();
    }
}

fn held(h: &mut Held) {
    goods(&mut h.goods);
    text(&mut h.tag, MAX_LABEL);
    text(&mut h.note, MAX_STORE_NOTE);
    name(&mut h.from_name);
}

fn sale(x: &mut MarketSale) {
    item(&mut x.item);
    name(&mut x.buyer_name);
}

fn line(l: &mut ChestLine) {
    name(&mut l.name);
    name(&mut l.to);
    goods(&mut l.goods);
}

fn player(p: &mut PlayerInfo) {
    name(&mut p.name);
    p.appearance.sanitize();
    // (They come without one until their first.)
    p.state = p.state.filter(standing);
}

/// Whether a place or a speed can be one.
fn near(p: &[f32; 2]) -> bool {
    p.iter().all(|x| x.abs() <= FAR)
}

fn standing(s: &PlayerState) -> bool {
    near(&s.pos) && near(&s.vel)
}

/// A knock (or a direction) that can't be one is none: what it came with still counts.
fn push(k: &mut [f32; 2]) {
    if !near(k) {
        *k = [0.0; 2];
    }
}

/// Foes that are nowhere are left out (the next snapshot says where they are); what is wrong with
/// the mind of one is forgotten.
fn foes(list: &mut Vec<EntityState>) {
    cut(list, MAX_ENTRIES);
    list.retain(|e| near(&e.pos) && near(&e.vel));
    for e in list {
        let packed = |p: &[f32; 2]| floats::sane(p, PACKED);
        let EnemyAi {
            t, cd, aim, spot, ..
        } = &mut e.ai;
        for secs in [t, cd] {
            if !floats::sane(&*secs, FAR) {
                *secs = 0.0;
            }
        }
        if !packed(aim) {
            *aim = e.pos;
        }
        *spot = spot.filter(packed);
    }
}

fn member(m: &mut PartyMember) {
    name(&mut m.name);
    text(&mut m.zone, MAX_ZONE_LEN);
}

fn memo(m: &mut ZoneMemo) {
    text(&mut m.key, coop_protocol::store::MAX_MEMO_KEY);
    cut(&mut m.value, coop_protocol::store::MAX_MEMO_BYTES);
}

fn layout(l: &mut LodgingLayout) {
    // (`lodging::wire` keeps `LODGING_MAX_ITEMS` of them, and counts what it drops.)
    cut(&mut l.items, MAX_ENTRIES);
    for i in &mut l.items {
        cut(&mut i.shown, LODGING_MAX_SHOWN);
        text(&mut i.text, LODGING_MAX_TEXT);
    }
    cut(&mut l.trophies, LODGING_MAX_TROPHIES);
}

fn profile(p: &mut PlayerProfile) {
    text(&mut p.title, MAX_LABEL);
    cut(&mut p.gear, 16);
    for g in &mut p.gear {
        text(&mut g.name, MAX_LABEL);
    }
    cut(&mut p.top_skills, 16);
}

/// The most XP any foe is worth before its zone's level counts, with room to spare: that is all
/// `EntityDied` says. (Whoever knows the foe asks its own kind: `encounter.rs`.)
pub fn max_kill_xp() -> u32 {
    let kinds = &super::enemy_ai::catalog().kinds;
    foe_xp(u32::MAX, kinds.iter().map(|k| k.xp).max().unwrap_or(0))
}

/// The XP `said` for a foe whose kind is worth `own`.
pub fn foe_xp(said: u32, own: u32) -> u32 {
    said.min(own.saturating_mul(2))
}

fn event(e: &mut GameEvent) {
    match e {
        GameEvent::HitEntity {
            damage, knockback, ..
        }
        | GameEvent::EntityHit {
            damage, knockback, ..
        } => {
            *damage = (*damage).clamp(0, MAX_DAMAGE);
            push(knockback);
        }
        GameEvent::EntityHitStatus {
            damage,
            knockback,
            secs,
            ..
        } => {
            *damage = (*damage).clamp(0, MAX_DAMAGE);
            push(knockback);
            *secs = within(*secs, 600.0);
        }
        // (The answer itself must arrive: it ends the hit in everybody's ledger.)
        GameEvent::HitResolved { knockback, .. } => push(knockback),
        GameEvent::EntityDied { xp, pos, .. } => {
            *xp = (*xp).min(max_kill_xp());
            // (Nowhere: no loot falls there.)
            push(pos);
        }
        // (Its `aim` may be packed like the foe's own, and nobody reads it.)
        GameEvent::EnemyTelegraph { secs, aim, .. } => {
            *secs = within(*secs, MAX_WARNING);
            push(aim);
        }
        GameEvent::ProjectileFired { delay, .. } => *delay = within(*delay, MAX_WARNING),
        GameEvent::AbilityCast { dir, windup, .. } => {
            push(dir);
            *windup = within(*windup, MAX_WARNING);
        }
        GameEvent::PlayerDowned { bleed_out } => *bleed_out = within(*bleed_out, 600.0),
        GameEvent::GroupPhoto { radius, secs, .. } => {
            *radius = within(*radius, MAX_REACH);
            *secs = within(*secs, 60.0);
        }
        GameEvent::LootFound { name, .. } => text(name, MAX_LABEL),
        GameEvent::Chat { text: t } => text(t, MAX_CHAT),
        GameEvent::PropChanged { id, .. } | GameEvent::HazardTriggered { id } => {
            text(id, MAX_LABEL);
        }
        GameEvent::Gathering { node, .. } | GameEvent::Gathered { node, .. } => {
            text(node, MAX_LABEL);
        }
        // What an ally's song or feast does to us: at most twice what the best cook or healer
        // could manage. (What is not a number is nothing.)
        GameEvent::SupportPulse {
            radius,
            heal_pct,
            heal_bonus_pct,
            secs,
            power,
            ..
        } => {
            *radius = within(*radius, MAX_REACH);
            *heal_pct = (*heal_pct).clamp(0, 100);
            *heal_bonus_pct = (*heal_bonus_pct).clamp(0, 400);
            *secs = within(*secs, 60.0);
            *power = (*power).clamp(0, 300);
        }
        GameEvent::CampFeast {
            radius,
            secs,
            power,
            ..
        } => {
            *radius = within(*radius, MAX_REACH);
            *secs = within(*secs, 3600.0);
            *power = (*power).clamp(100, 300);
        }
        GameEvent::PlayerHealed { amount, .. } => *amount = (*amount).clamp(0, MAX_DAMAGE),
        GameEvent::Profile(p) => profile(p),
        GameEvent::Trade {
            step: TradeStep::Offer { items, .. },
            ..
        } => {
            cut(items, MAX_GOODS_ITEMS + 1);
            items.iter_mut().for_each(item);
        }
        GameEvent::TrialState(t) => {
            cut(&mut t.timers, 256);
            // (A run may stand open for as long as its zone does.)
            t.secs = within(t.secs, FAR);
            t.stage_at = within(t.stage_at, FAR);
        }
        GameEvent::TrialNotice { zone, .. } => text(zone, MAX_ZONE_LEN),
        GameEvent::Lodging { msg, .. } => match msg {
            LodgingMsg::Layout(l) => layout(l),
            LodgingMsg::Note { text: t } => text(t, LODGING_MAX_NOTE * 4),
            _ => {}
        },
        GameEvent::Duel { msg, .. } => match msg {
            DuelMsg::State(s) => {
                cut(&mut s.ends, DUEL_MAX_ROUNDS);
                s.light = s.light.min(duel::FULL);
                s.left = within(s.left, 600.0);
                s.rules = duel::sane_rules(s.rules);
            }
            DuelMsg::Ask { rules, .. } => *rules = duel::sane_rules(*rules),
            DuelMsg::Blow {
                weight,
                from,
                knock,
                ..
            } => {
                *weight = (*weight).min(duel::weights::MOST);
                *knock = (*knock).min(300);
                push(from);
            }
            DuelMsg::Met { cost, light, .. } => {
                *cost = (*cost).min(duel::FULL);
                *light = (*light).min(duel::FULL);
            }
            _ => {}
        },
        GameEvent::Music { msg, .. } => match msg {
            MusicMsg::Notes { notes, .. } => cut(notes, MUSIC_MAX_NOTES),
            MusicMsg::Give(t) => {
                name(&mut t.name);
                name(&mut t.by);
                cut(&mut t.notes, MUSIC_MAX_TUNE);
            }
            _ => {}
        },
        _ => {}
    }
}

fn within(x: f32, max: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, max)
    } else {
        0.0
    }
}

/// `msg`, cut to size. An honest one comes out as it went in; one with a number that can't be right
/// doesn't come out at all.
pub fn tidy(mut msg: ServerMsg) -> Option<ServerMsg> {
    let mut most = FAR;
    match &mut msg {
        ServerMsg::Welcome(w) => {
            text(&mut w.world, MAX_WORLD_LEN);
            cut(&mut w.players, MAX_PEOPLE);
            w.players.iter_mut().for_each(player);
            foes(&mut w.entities);
            most = PACKED;
            if w.server_time > MAX_CLOCK {
                w.server_time = 0;
            }
        }
        ServerMsg::PlayerJoined(p) => player(p),
        ServerMsg::PlayerState { state, .. } if !standing(state) => return None,
        ServerMsg::AppearanceChanged { appearance, .. } => appearance.sanitize(),
        ServerMsg::EntityStates { states, .. } => {
            foes(states);
            most = PACKED;
        }
        ServerMsg::Event { event: e, .. } => event(e),
        ServerMsg::ZoneWelcome(z) => {
            text(&mut z.zone, MAX_ZONE_LEN);
            cut(&mut z.players, MAX_PEOPLE);
            z.players.iter_mut().for_each(player);
            foes(&mut z.entities);
            most = PACKED;
            // (A kept world may stand empty for years; a day of it does what a year does.)
            z.empty_secs = within(z.empty_secs, FAR);
            cut(&mut z.props, MAX_ENTRIES);
            z.props.iter_mut().for_each(|(id, _)| text(id, MAX_LABEL));
            cut(&mut z.memos, MAX_ENTRIES);
            z.memos.iter_mut().for_each(memo);
        }
        ServerMsg::Party { members } => {
            cut(members, MAX_PEOPLE);
            members.iter_mut().for_each(member);
        }
        ServerMsg::Delivery(d) => {
            goods(&mut d.goods);
            text(&mut d.tag, MAX_LABEL);
            text(&mut d.note, MAX_STORE_NOTE);
            name(&mut d.from_name);
        }
        ServerMsg::Shelf { held: list, .. } => {
            cut(list, MAX_ENTRIES);
            list.iter_mut().for_each(held);
        }
        ServerMsg::DeliveriesDone { ids } => cut(ids, MAX_ENTRIES),
        ServerMsg::Dusk { by, .. } => name(by),
        ServerMsg::DuskRefused(coop_protocol::DuskRefusal::Fight { name: who }) => name(who),
        ServerMsg::ZoneMemo(m) => memo(m),
        ServerMsg::StoredLodging {
            name: n, layout: l, ..
        } => {
            name(n);
            if let Some(l) = l {
                layout(l);
            }
        }
        ServerMsg::WorldPage(p) => {
            cut(&mut p.players, MAX_PEOPLE);
            for p in &mut p.players {
                name(&mut p.name);
                text(&mut p.title, MAX_LABEL);
                if let Some(l) = &mut p.look {
                    l.sanitize();
                }
            }
        }
        ServerMsg::Market(m) => {
            cut(&mut m.goods, MAX_ENTRIES);
            for l in &mut m.goods {
                item(&mut l.item);
                name(&mut l.seller_name);
            }
            cut(&mut m.sales, MAX_ENTRIES);
            m.sales.iter_mut().for_each(sale);
        }
        ServerMsg::MarketNews(n) => {
            if let Some(x) = &mut n.sale {
                sale(x);
            }
        }
        ServerMsg::ChestLog { lines } => {
            cut(lines, MAX_ENTRIES);
            lines.iter_mut().for_each(line);
        }
        _ => {}
    }
    floats::sane(&msg, most).then_some(msg)
}

/// How often something others merely say may earn us something ("you healed me", "you revived
/// me"): in bursts up to `most`, then `per_sec`. Far above what a full zone of friends does; it
/// is there so that a stream of such messages can't fill a character's skills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Allowance {
    most: f32,
    per_sec: f32,
    left: f32,
    at: f32,
}

impl Allowance {
    pub const fn new(most: f32, per_sec: f32) -> Self {
        Self {
            most,
            per_sec,
            left: most,
            at: 0.0,
        }
    }

    fn now(&self, now: f32) -> f32 {
        (self.left + (now - self.at).max(0.0) * self.per_sec).min(self.most)
    }

    fn full(&self, now: f32) -> bool {
        self.now(now) >= self.most
    }

    /// Whether it counts, `now` seconds into the session.
    pub fn take(&mut self, now: f32) -> bool {
        self.left = self.now(now);
        self.at = now;
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
    }
}

/// An [`Allowance`] for each player who makes us answer: how much of it we do. What we say then
/// goes out in our name, so somebody who asks without end would make us flood others.
#[derive(Debug, Clone, PartialEq)]
pub struct Answers {
    each: Allowance,
    by: BTreeMap<PlayerId, Allowance>,
    /// When those who have been quiet were last left out.
    swept: f32,
}

impl Answers {
    /// Blows of one player we settle as a zone's authority. A whirl among forty foes is 400 in
    /// half a second, and nobody goes on like that; the server minds a sender from 1000 messages a
    /// second on.
    pub const fn hits() -> Self {
        Self::new(Allowance::new(2000.0, 400.0))
    }

    /// Knocks at our door (and praise for the room) of one player.
    pub const fn knocks() -> Self {
        Self::new(Allowance::new(20.0, 1.0))
    }

    const fn new(each: Allowance) -> Self {
        Self {
            each,
            by: BTreeMap::new(),
            swept: 0.0,
        }
    }

    /// Whether `who` gets an answer, `now` seconds into the session.
    pub fn to(&mut self, who: PlayerId, now: f32) -> bool {
        if self.by.len() >= MAX_PEOPLE && !self.by.contains_key(&who) {
            // (Whoever has been quiet for long enough counts as new anyway.)
            if now >= self.swept + 1.0 {
                self.swept = now;
                self.by.retain(|_, a| !a.full(now));
            }
            if self.by.len() >= MAX_PEOPLE {
                return false;
            }
        }
        let new = Allowance {
            at: now,
            ..self.each
        };
        self.by.entry(who).or_insert(new).take(now)
    }
}

/// The [`Allowance`]s of one session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Credits {
    pub healed: Allowance,
    pub revived: Allowance,
    pub feasts: Allowance,
    pub admired: Allowance,
}

impl Default for Credits {
    fn default() -> Self {
        Self {
            healed: Allowance::new(300.0, 10.0),
            revived: Allowance::new(30.0, 0.5),
            feasts: Allowance::new(30.0, 0.2),
            admired: Allowance::new(30.0, 0.05),
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_floats;
