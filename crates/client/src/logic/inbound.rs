//! What comes from the server or, through it, from other players is cut to size before the game
//! sees it: lists and texts to bounds far above anything honest, numbers that end up in a save
//! to what the game can bring about (docs/WORLD_STORE.md#what-a-client-accepts). Pure; the
//! network thread calls [`tidy`] on every message (`net.rs`).
//!
//! Goods are not touched here beyond their size: `logic/plausible.rs` judges them, and what it
//! refuses stays whole on the server.

use coop_protocol::store::{MAX_GOODS_ITEMS, MAX_ITEM_BYTES, MAX_STORE_NOTE};
use coop_protocol::{
    ChestLine, GameEvent, Goods, Held, LODGING_MAX_NOTE, LODGING_MAX_SHOWN, LODGING_MAX_TEXT,
    LODGING_MAX_TROPHIES, LodgingLayout, LodgingMsg, MAX_NAME_LEN, MAX_WORLD_LEN, MAX_ZONE_LEN,
    MUSIC_MAX_NOTES, MUSIC_MAX_TUNE, MarketSale, MusicMsg, PartyMember, PlayerInfo, PlayerProfile,
    ServerMsg, TradeStep, ZoneMemo,
};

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
    g.items.truncate(MAX_GOODS_ITEMS + 1);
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
}

fn member(m: &mut PartyMember) {
    name(&mut m.name);
    text(&mut m.zone, MAX_ZONE_LEN);
}

fn memo(m: &mut ZoneMemo) {
    text(&mut m.key, coop_protocol::store::MAX_MEMO_KEY);
    m.value.truncate(coop_protocol::store::MAX_MEMO_BYTES);
}

fn layout(l: &mut LodgingLayout) {
    // (`lodging::wire` keeps `LODGING_MAX_ITEMS` of them, and counts what it drops.)
    l.items.truncate(MAX_ENTRIES);
    for i in &mut l.items {
        i.shown.truncate(LODGING_MAX_SHOWN);
        text(&mut i.text, LODGING_MAX_TEXT);
    }
    l.trophies.truncate(LODGING_MAX_TROPHIES);
}

fn profile(p: &mut PlayerProfile) {
    text(&mut p.title, MAX_LABEL);
    p.gear.truncate(16);
    for g in &mut p.gear {
        text(&mut g.name, MAX_LABEL);
    }
    p.top_skills.truncate(16);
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
        GameEvent::HitEntity { damage, .. }
        | GameEvent::EntityHit { damage, .. }
        | GameEvent::EntityHitStatus { damage, .. } => *damage = (*damage).clamp(0, MAX_DAMAGE),
        GameEvent::EntityDied { xp, pos, .. } => {
            *xp = (*xp).min(max_kill_xp());
            if !pos.iter().all(|p| p.is_finite()) {
                // (Nowhere: no loot falls there.)
                *pos = [0.0; 2];
            }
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
            heal_pct,
            heal_bonus_pct,
            secs,
            power,
            ..
        } => {
            *heal_pct = (*heal_pct).clamp(0, 100);
            *heal_bonus_pct = (*heal_bonus_pct).clamp(0, 400);
            *secs = within(*secs, 60.0);
            *power = (*power).clamp(0, 300);
        }
        GameEvent::CampFeast { secs, power, .. } => {
            *secs = within(*secs, 3600.0);
            *power = (*power).clamp(100, 300);
        }
        GameEvent::PlayerHealed { amount, .. } => *amount = (*amount).clamp(0, MAX_DAMAGE),
        GameEvent::Profile(p) => profile(p),
        GameEvent::Trade {
            step: TradeStep::Offer { items, .. },
            ..
        } => {
            items.truncate(MAX_GOODS_ITEMS + 1);
            items.iter_mut().for_each(item);
        }
        GameEvent::TrialState(t) => t.timers.truncate(256),
        GameEvent::TrialNotice { zone, .. } => text(zone, MAX_ZONE_LEN),
        GameEvent::Lodging { msg, .. } => match msg {
            LodgingMsg::Layout(l) => layout(l),
            LodgingMsg::Note { text: t } => text(t, LODGING_MAX_NOTE * 4),
            _ => {}
        },
        GameEvent::Music { msg, .. } => match msg {
            MusicMsg::Notes { notes, .. } => notes.truncate(MUSIC_MAX_NOTES),
            MusicMsg::Give(t) => {
                name(&mut t.name);
                name(&mut t.by);
                t.notes.truncate(MUSIC_MAX_TUNE);
            }
            _ => {}
        },
        _ => {}
    }
}

fn within(secs: f32, max: f32) -> f32 {
    if secs.is_finite() {
        secs.clamp(0.0, max)
    } else {
        0.0
    }
}

/// `msg`, cut to size. An honest one comes out as it went in.
pub fn tidy(mut msg: ServerMsg) -> ServerMsg {
    match &mut msg {
        ServerMsg::Welcome(w) => {
            text(&mut w.world, MAX_WORLD_LEN);
            w.players.truncate(MAX_PEOPLE);
            w.players.iter_mut().for_each(player);
            w.entities.truncate(MAX_ENTRIES);
            if w.server_time > MAX_CLOCK {
                w.server_time = 0;
            }
        }
        ServerMsg::PlayerJoined(p) => player(p),
        ServerMsg::AppearanceChanged { appearance, .. } => appearance.sanitize(),
        ServerMsg::EntityStates { states, .. } => states.truncate(MAX_ENTRIES),
        ServerMsg::Event { event: e, .. } => event(e),
        ServerMsg::ZoneWelcome(z) => {
            text(&mut z.zone, MAX_ZONE_LEN);
            z.players.truncate(MAX_PEOPLE);
            z.players.iter_mut().for_each(player);
            z.entities.truncate(MAX_ENTRIES);
            z.props.truncate(MAX_ENTRIES);
            z.props.iter_mut().for_each(|(id, _)| text(id, MAX_LABEL));
            z.memos.truncate(MAX_ENTRIES);
            z.memos.iter_mut().for_each(memo);
        }
        ServerMsg::Party { members } => {
            members.truncate(MAX_PEOPLE);
            members.iter_mut().for_each(member);
        }
        ServerMsg::Delivery(d) => {
            goods(&mut d.goods);
            text(&mut d.tag, MAX_LABEL);
            text(&mut d.note, MAX_STORE_NOTE);
            name(&mut d.from_name);
        }
        ServerMsg::Shelf { held: list, .. } => {
            list.truncate(MAX_ENTRIES);
            list.iter_mut().for_each(held);
        }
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
            p.players.truncate(MAX_PEOPLE);
            for p in &mut p.players {
                name(&mut p.name);
                text(&mut p.title, MAX_LABEL);
                if let Some(l) = &mut p.look {
                    l.sanitize();
                }
            }
        }
        ServerMsg::Market(m) => {
            m.goods.truncate(MAX_ENTRIES);
            for l in &mut m.goods {
                item(&mut l.item);
                name(&mut l.seller_name);
            }
            m.sales.truncate(MAX_ENTRIES);
            m.sales.iter_mut().for_each(sale);
        }
        ServerMsg::MarketNews(n) => {
            if let Some(x) = &mut n.sale {
                sale(x);
            }
        }
        ServerMsg::ChestLog { lines } => {
            lines.truncate(MAX_ENTRIES);
            lines.iter_mut().for_each(line);
        }
        _ => {}
    }
    msg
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

    /// Whether it counts, `now` seconds into the session.
    pub fn take(&mut self, now: f32) -> bool {
        self.left = (self.left + (now - self.at).max(0.0) * self.per_sec).min(self.most);
        self.at = now;
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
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
