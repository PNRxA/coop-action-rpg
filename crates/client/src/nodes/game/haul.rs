//! The Dead Mile in play (rules: `coop_sim::haul`; design: docs/LAMP_CART.md).
//!
//! - **The road** is a zone built from its id ([`Game::haul_ensure`]). Hob Tallow opens one, or takes us to friends who are on one.
//! - **The journey** is the zone's: `HaulState` says how it stands, `HaulAct` asks. Between two states the cart rolls on here.
//! - **The dark** is ours: whoever stands in no light burns their own wick down, and then it takes health.
//! - **Falls**: up again at the cart after a few seconds. Whoever comes in late stands at the cart, too.
//! - **The end** is settled by every game for its own player (`logic/haul.rs`, `game/haul_pay.rs`).
//!
//! What it looks like: `nodes/haul_view.rs`. Test hooks and the pilot's eyes: `game/haul_bot.rs`.

use coop_protocol::{ClientMsg, GameEvent, HaulSnap, PlayerId};
use coop_sim::haul::road::{SpanKind, What, WorkKind};
use coop_sim::haul::run::{Act, LYING, Load, Outcome, PUSH_REACH, REACH, Stage};
use coop_sim::haul::{self as hl, HaulId, Lamp, Road, WICK, WICK_FILLS, carried_by, is_road};
use godot::prelude::*;

use super::travel::{Arrival, MenuOpt};
use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::haul::{Ask, Asks, Notes, behind};
use crate::logic::interact::{Candidate, Source};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::trials::clock as mm_ss;
use crate::nodes::haul_view::{Bearer, HaulView, OVER_DARK};
use crate::nodes::{audio, speech, theme};

/// A request the state doesn't show yet is made again after this long, and a hand or shoulder says that it is still there (s).
const RETRY: f32 = 1.2;
/// Whoever is down gets up at the cart after this long, unless a friend is quicker (s).
const UP_AGAIN: f32 = 6.0;
/// What the world hears of a journey is news for this long (s).
const NEWS: f32 = 40.0;
/// The speed of somebody who runs (px/s), to walk as fast as she rolls.
const RUN: f32 = 105.0;
/// How often it is noted that we are on a journey, for whoever drops out of it (s).
const NOTED_EVERY: f32 = 10.0;

/// Things to use, by their number in the arbiter (each from its own hundred on).
const CART: usize = 0;
const CARRIED: usize = 1;
const CHAIN: usize = 2;
const SPOT: usize = 100;
const WORK: usize = 200;
const LAMP: usize = 300;
const LYING_AT: usize = 400;

/// The cage hangs at least so high before anybody climbs after it (px).
const UP_THERE: f32 = 20.0;
/// Nobody reads with a foe nearer than this (px); a note is up for so long (s).
const PEACE: f32 = 240.0;
const NOTE_SECS: f32 = 4.5;
/// How often one hears that the lamp is low (s).
const WARNS_EVERY: f32 = 9.0;

/// Choices in its menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    Open,
    Leave,
    /// The results once more.
    Results,
    /// To the journey we left, as long as it waits.
    Back,
}

/// What we hold on to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hold {
    Cart,
    Work(usize),
}

pub(super) struct HaulSession {
    /// We are on a road: the zone's id, and what it is made of.
    pub road: Option<std::rc::Rc<Road>>,
    pub id: Option<HaulId>,
    pub s: HaulSnap,
    heard: bool,
    pub view: Option<HaulView>,
    /// The cart as shown is so far off from where the zone has it, and comes back to it.
    off: f32,
    pub hold: Option<Hold>,
    hold_t: f32,
    pending: Option<Ask>,
    /// How much of our wick is left (s).
    pub wick: f32,
    bite_t: f32,
    down_t: f32,
    /// What there is to do, as it was last read aloud (without its counts).
    told: String,
    /// It was said where she is, out of the picture.
    pointed: bool,
    /// When the low lamp is heard again.
    warns_at: f32,
    /// Hob's notes on the handle, and the one being read.
    notes: Notes,
    pub(super) note: Option<(Gd<godot::classes::Label>, f32)>,
    present: f32,
    /// Until it is noted again (s).
    noted_t: f32,
    settled: bool,
    last: Option<Vec<(String, Color)>>,
    /// We were set down at the cart (or need not be).
    placed: bool,
    was: Was,
    news: Vec<News>,
    opened: u32,
    from: Option<(String, V2)>,
    pub bot: super::haul_bot::HaulBot,
}

#[derive(Debug, Clone, Default)]
struct News {
    zone: String,
    stage: Stage,
    way: u8,
    players: u8,
    age: f32,
}

/// How it looked in the last frame, for what is new.
#[derive(Debug, Clone, Default)]
struct Was {
    stage: Stage,
    stop: u8,
    lamp: Lamp,
    lamps: u32,
    /// Planks laid, shutters to.
    planks: u8,
    shut: usize,
    oil: f32,
    v: f32,
    home: usize,
    place: Option<hl::road::Kind>,
    cold: bool,
}

impl HaulSession {
    pub fn new() -> Self {
        Self {
            road: None,
            id: None,
            s: HaulSnap::default(),
            heard: false,
            view: None,
            off: 0.0,
            hold: None,
            hold_t: 0.0,
            pending: None,
            wick: WICK,
            bite_t: 0.0,
            down_t: 0.0,
            warns_at: 0.0,
            told: String::new(),
            pointed: false,
            notes: Notes::default(),
            note: None,
            present: 0.0,
            noted_t: 0.0,
            settled: false,
            last: None,
            placed: false,
            was: Was::default(),
            news: Vec::new(),
            opened: 0,
            from: None,
            bot: super::haul_bot::HaulBot::from_args(),
        }
    }

    pub fn here(&self) -> bool {
        self.road.is_some()
    }

    pub fn stage(&self) -> Stage {
        if self.here() {
            Stage::from_num(self.s.stage)
        } else {
            Stage::Waits
        }
    }

    pub fn is_heard(&self) -> bool {
        self.here() && self.heard
    }

    /// The journey as we know it, for a zone that goes on from it.
    pub fn snap(&self) -> Option<HaulSnap> {
        self.is_heard().then(|| self.s.clone())
    }

    /// Where the cart stands on this screen.
    pub fn cart(&self) -> Option<V2> {
        let r = self.road.as_ref()?;
        Some(r.cart(self.s.x, self.s.lift, self.s.stop))
    }

    /// The note on screen, in the world (x, y, w, h): names keep clear of it.
    pub fn note_rect(&self) -> Option<[f32; 4]> {
        let (p, s) = self
            .note
            .as_ref()
            .map(|(l, _)| (l.get_position(), l.get_size()))?;
        Some([p.x, p.y, s.x, s.y])
    }

    /// What `who` carries.
    pub fn load_of(&self, who: PlayerId) -> Option<Load> {
        let l = carried_by(&self.s, who).filter(|_| self.here())?;
        Load::from_num(l.kind)
    }
}

impl Game {
    // ---- The place ----------------------------------------------------------------------------------------------

    pub(super) fn haul_ensure(&mut self, s: &mut Session, zone: &str) {
        if !is_road(zone) || s.zone.world.zone(zone).is_some() {
            return;
        }
        if let Some(r) = Road::of_zone(zone) {
            std::rc::Rc::make_mut(&mut s.zone.world)
                .zones
                .insert(zone.to_owned(), r.zone);
        }
    }

    /// We enter a zone (before its foes are built).
    pub(super) fn haul_entered(&mut self, s: &mut Session, zone: &str) {
        self.haul_leaves(s);
        let from = (s.zone.zone_id.clone(), s.player.bind().feet());
        let h = &mut s.haul;
        (h.road, h.id, h.view, h.heard) = (None, None, None, false);
        h.s = HaulSnap::default();
        (h.hold, h.pending, h.off) = (None, None, 0.0);
        (h.wick, h.settled, h.placed) = (WICK, false, false);
        (h.present, h.noted_t) = (self.character.haul.comes(zone), NOTED_EVERY);
        h.notes = Notes::default();
        h.told.clear();
        h.pointed = false;
        (h.was, h.last, h.down_t) = (Was::default(), None, 0.0);
        let Some(id) = HaulId::parse(zone) else {
            return;
        };
        h.road = Some(std::rc::Rc::new(Road::build(&id)));
        h.id = Some(id);
        h.settled = self.character.haul.is_settled(zone);
        if !from.0.is_empty() && !Self::is_room(&from.0) {
            h.from = Some(from);
        }
    }

    pub(super) fn haul_build(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        if let Some(road) = s.haul.road.clone() {
            s.haul.view = HaulView::new(root, &road);
            s.enc.shots.lift(Some(OVER_DARK));
        }
    }

    /// We leave the road, for another zone or for good.
    pub(super) fn haul_leaves(&mut self, s: &mut Session) {
        if !s.haul.here() {
            return;
        }
        self.haul_notes_down(s);
        for (key, event) in LOOPS {
            audio::set_loop(key, event, None, false);
        }
        s.player.bind_mut().set_pose(None, None);
        Self::trials_tracker_warns(s, false);
        if let Some((mut l, _)) = s.haul.note.take() {
            l.queue_free();
        }
        s.enc.shots.lift(None);
    }

    /// A journey nobody came back to in time: whoever comes by its name stands at Hob's again.
    pub(super) fn haul_on_welcome(&mut self, s: &mut Session, stale: bool) {
        if stale && s.haul.here() {
            self.haul_given_up(s);
        }
    }

    /// We are with it: whoever drops out now and comes back in time has been here all the same.
    fn haul_notes_down(&mut self, s: &Session) {
        let h = &s.haul;
        if let (Some(id), Stage::Rolls) = (h.id, h.stage()) {
            let now = super::econ::server_now();
            (self.character.haul).stays(&id.zone_id(), h.present, now);
            self.save_character_soon();
        }
    }

    fn haul_given_up(&mut self, s: &mut Session) {
        self.character.haul.on = None;
        s.haul.present = 0.0;
        godot_print!("[haul] given up: back to Hob");
        s.toast("That journey was given up. Hob has the cart back; he doesn't say how");
        self.haul_go_back(s);
    }

    /// Where whoever leaves the road comes out: where they came from.
    pub(super) fn haul_leads_to(s: &Session) -> String {
        let from = s.haul.from.as_ref().filter(|f| f.0 != hl::GATE);
        from.map_or("Hob Tallow".to_owned(), |f| {
            super::travel::zone_label(s, &f.0)
        })
    }

    pub(super) fn haul_go_back(&mut self, s: &mut Session) {
        if s.haul.load_of(s.me()).is_some() {
            self.haul_request(s, Act::Drop, 0);
        }
        let hob = s.zone.world.zone(hl::GATE).and_then(|z| {
            let is = |o: &&crate::logic::zone::ZoneObject| matches!(&o.kind, crate::logic::zone::ObjKind::Npc(n) if n == "hob");
            z.objects.iter().find(is).map(|o| o.feet())
        });
        let hob = (hl::GATE.to_owned(), hob.unwrap_or_default());
        let (zone, at) = s.haul.from.clone().unwrap_or(hob);
        godot_print!("[haul] back to {zone}");
        let at = if at == V2::ZERO {
            Arrival::Spawn
        } else {
            Arrival::Pos(at)
        };
        self.start_travel(s, &zone, at);
    }

    // ---- What the zone and the world say ---------------------------------------------------------------------------

    pub(super) fn haul_on_event(&mut self, s: &mut Session, ev: GameEvent) {
        match ev {
            GameEvent::HaulState(snap) => self.haul_on_state(s, *snap),
            GameEvent::HaulNotice {
                zone,
                stage,
                way,
                players,
            } => {
                let new = News {
                    stage: Stage::from_num(stage),
                    zone,
                    way,
                    players,
                    age: 0.0,
                };
                let known = s.haul.news.iter().any(|n| n.zone == new.zone);
                let far = s.zone.zone_id != new.zone && s.online();
                if far && !known && !new.stage.over() {
                    s.toast("Somebody is taking Patience along the Dead Mile: ask Hob Tallow, Cinderworks Gate");
                }
                s.haul.news.retain(|n| n.zone != new.zone);
                if !new.stage.over() {
                    s.haul.news.push(new);
                }
                let old = s.haul.news.len().saturating_sub(16);
                s.haul.news.drain(..old);
            }
            _ => {}
        }
    }

    pub(super) fn haul_on_state(&mut self, s: &mut Session, snap: HaulSnap) {
        let me = s.me();
        let h = &mut s.haul;
        if !h.here() {
            return;
        }
        let first = !std::mem::replace(&mut h.heard, true);
        let shown = h.s.x;
        if !first {
            h.present += crate::logic::haul::passed(h.s.secs, snap.secs);
        }
        h.s = snap;
        // (A hop of the cart is no roll: then she is where the zone has her at once.)
        h.off = shown - h.s.x;
        if first || h.off.abs() > 30.0 {
            h.off = 0.0;
        }
        h.s.x += h.off;
        if first {
            godot_print!(
                "[haul] state {:?} x={:.0} oil={:.0} stop={} party={} present={:.0}",
                h.stage(),
                h.s.x,
                h.s.oil,
                h.s.stop,
                h.s.party,
                h.present
            );
        }
        if h.hold.is_some() && h.hold_t < RETRY - 0.6 {
            // The zone has taken our hand off it. (Not one that it hasn't heard of yet.)
            let on = h.s.push.contains(&me) || h.s.turn.iter().any(|t| t.0 == me);
            if !on {
                self.haul_holds(s, None);
            }
        }
    }

    // ---- Asking ------------------------------------------------------------------------------------------------------

    pub(super) fn haul_request(&mut self, s: &mut Session, act: Act, arg: u32) {
        if !matches!(act, Act::Push | Act::Turn | Act::Rest) {
            s.haul.pending = Some(Ask::new(act, arg, RETRY));
        }
        self.haul_says(s, act, arg);
    }

    fn haul_says(&mut self, s: &mut Session, act: Act, arg: u32) {
        let pos = s.player.bind().feet().arr();
        let act = act as u8;
        s.send(ClientMsg::Event(GameEvent::HaulAct { act, arg, pos }));
        self.zone_settles(s);
    }

    /// Whether what we asked for has come about, or can't any more.
    fn haul_answered(s: &Session, act: Act, arg: u32) -> bool {
        let h = &s.haul;
        let mine = carried_by(&h.s, s.me()).is_some();
        match act {
            Act::Take if arg >= LYING => {
                let free =
                    |l: &&coop_protocol::HaulLoad| u32::from(l.id) == arg - LYING && l.by.is_none();
                mine || !h.s.loads.iter().any(|l| free(&l))
            }
            Act::Take => mine || h.s.spots.get(arg as usize).is_none_or(|t| *t > 0),
            Act::Drop => !mine,
            Act::Light => !mine || h.s.lamps & 1 << arg.min(31) != 0,
            Act::Ring => !Self::haul_rests(s),
            Act::Push | Act::Turn | Act::Rest => true,
        }
    }

    fn haul_retries(&mut self, s: &mut Session, dt: f32) {
        let Some(mut ask) = s.haul.pending.take() else {
            return;
        };
        if Self::haul_answered(s, ask.act, ask.arg) {
            return;
        }
        let now = ask.tick(dt);
        if now != Asks::GivesUp {
            s.haul.pending = Some(ask);
        }
        if now == Asks::Again {
            self.haul_says(s, ask.act, ask.arg);
        }
    }

    /// The cart stands at the Halfway House and waits for a hand on her bell.
    pub(super) fn haul_rests(s: &Session) -> bool {
        let (Some(r), h) = (&s.haul.road, &s.haul) else {
            return false;
        };
        let stop = r.stops.get(usize::from(h.s.stop));
        stop.is_some_and(|st| st.what == What::Rest && h.s.x >= st.x - 4.0)
    }

    /// Hob's menu.
    pub(super) fn haul_menu(&mut self, s: &mut Session) {
        let level = self.character.combat_level().min(hl::MAX_LEVEL);
        let day = super::econ::now_day();
        let due = if self.character.haul.is_due(day) {
            "today's pay is still to come"
        } else {
            "done today: a sixth of the pay"
        };
        let mut opts = vec![
            (
                format!("Take Patience out (level {level}; {due})"),
                MenuOpt::Haul(Pick::Open),
            ),
            (
                "10 to 15 minutes, alone or with any number. Friends can come after you".to_owned(),
                MenuOpt::Info,
            ),
        ];
        let waits = (self.character.haul.waits(super::econ::server_now())).filter(|r| {
            !s.zone
                .party
                .values()
                .any(|m| Some(m.id) != s.my_id && m.zone == **r)
        });
        if waits.is_some() {
            let back = "Go back to Patience: she waits where you left her, not for long".to_owned();
            opts.insert(0, (back, MenuOpt::Haul(Pick::Back)));
        }
        for m in s.zone.party.values() {
            if Some(m.id) == s.my_id || !is_road(&m.zone) {
                continue;
            }
            let news = s.haul.news.iter().find(|n| n.zone == m.zone);
            let how = news.map_or("on the road".to_owned(), |n| match n.stage {
                Stage::Waits => "about to start".to_owned(),
                _ => format!("{} % of the way, {} there", n.way, n.players),
            });
            opts.push((
                format!("Go after {} ({how})", m.name),
                MenuOpt::Ally(m.zone.clone(), m.id),
            ));
        }
        self.show_list_menu(s, "Hob Tallow's yard", opts, 0);
    }

    pub(super) fn haul_menu_pick(&mut self, s: &mut Session, pick: Pick) {
        match pick {
            Pick::Open => self.haul_open(s, None),
            Pick::Leave => self.haul_go_back(s),
            Pick::Back => {
                if let Some(road) = self.character.haul.on.as_ref().map(|o| o.road.clone()) {
                    audio::play(ev::WAYPOINT_TRAVEL);
                    self.start_travel(s, &road, Arrival::Spawn);
                }
            }
            Pick::Results => {
                if let Some(lines) = s.haul.last.clone() {
                    Self::trials_results_show(s, &lines);
                }
            }
        }
    }

    /// A new road (`seed`: this one, for tests), and we go there.
    pub(super) fn haul_open(&mut self, s: &mut Session, seed: Option<u32>) {
        s.haul.opened = s.haul.opened.wrapping_add(1);
        // (Every journey is a road of its own: a zone that somebody left behind is never found again.)
        let now = super::econ::server_now() as u32;
        let who = s.my_id.map_or(0, |p| p.0).wrapping_mul(0x9e37_79b9);
        let dice = now ^ who ^ s.haul.opened.wrapping_mul(0x85eb_ca6b);
        let dice = dice ^ std::process::id().rotate_left(13);
        let seed = seed.unwrap_or_else(|| crate::logic::enemy_ai::defs::mix(dice));
        let id = HaulId::new(seed, self.character.combat_level());
        godot_print!("[haul] opened {}", id.zone_id());
        audio::play(ev::WAYPOINT_TRAVEL);
        self.start_travel(s, &id.zone_id(), Arrival::Spawn);
    }

    /// Up at the cart, when it is nothing to push: at the rest, and at the end.
    fn haul_cart_menu(&mut self, s: &mut Session) {
        let mut opts = Vec::new();
        if s.haul.last.is_some() {
            opts.push((
                "Show the results again".to_owned(),
                MenuOpt::Haul(Pick::Results),
            ));
        }
        let back = format!("Back to {}", Self::haul_leads_to(s));
        opts.push((back, MenuOpt::Haul(Pick::Leave)));
        self.show_list_menu(s, hl::NAME, opts, 0);
    }

    // ---- Using things --------------------------------------------------------------------------------------------------

    pub(super) fn haul_candidates(&self, s: &Session, feet: V2, out: &mut Vec<Candidate>) {
        let h = &s.haul;
        let (Some(r), true, Some(cart)) = (&h.road, h.heard, h.cart()) else {
            return;
        };
        let one = |n: usize, at: V2, reach: f32| Candidate::new(Source::Haul, n, at, reach);
        // (When it is over, too: somebody may be down there yet.)
        if h.s.lift > UP_THERE
            && let Some(c) = r.chain().filter(|c| (c.y - feet.y).abs() < 30.0)
            // (Not for those who stand on her deck: they want the winches.)
            && r.cage(&h.s).is_some_and(|deck| feet.y > deck.y + 14.0)
        {
            out.push(one(CHAIN, c, 60.0));
            return;
        }
        if h.stage().over() {
            out.push(one(CART, cart, 48.0));
            return;
        }
        if let Some(load) = h.load_of(s.me()) {
            // (At a dead lamp nobody wants to put the oil down.)
            let dead = |i: &usize| h.s.lamps & 1 << i == 0 && (r.lamps[*i] - feet).length() < REACH;
            if load == Load::Can
                && let Some(i) = (0..r.lamps.len()).find(dead)
            {
                out.push(one(LAMP + i, r.lamps[i], REACH));
                return;
            }
            out.push(one(CARRIED, feet + V2::new(0.0, 1.0), 90.0).vertical(80.0, 80.0));
            return;
        }
        for (i, p) in r.spots.iter().enumerate() {
            if h.s.spots.get(i).is_none_or(|t| *t == 0) {
                out.push(one(SPOT + i, p.at, REACH));
            }
        }
        for l in h.s.loads.iter().filter(|l| l.by.is_none()) {
            out.push(one(LYING_AT + usize::from(l.id), V2::from_arr(l.at), REACH));
        }
        for (i, w) in r.works.iter().enumerate() {
            let done = h.s.works.get(i).copied().unwrap_or(0);
            let wants = match w.kind {
                WorkKind::Winch => done < 100,
                WorkKind::Shutter => true,
                WorkKind::Cage => self.haul_hoists(s),
            };
            if let Some(at) = r.work_at(i, &h.s).filter(|_| wants) {
                out.push(one(WORK + i, at, REACH));
            }
        }
        if !self.haul_hoists(s) {
            out.push(one(CART, cart - V2::new(26.0, 0.0), 40.0));
            // (Whoever takes hold of her front walks round to the handle.)
            out.push(one(CART, cart + V2::new(20.0, 0.0), 26.0));
        }
    }

    /// Where she is when she is out of the picture, and how her lamp burns: for a mark at its edge.
    pub(super) fn haul_marker(
        s: &mut Session,
        out: impl Fn(&Session, V2) -> bool,
    ) -> Option<(String, Color, V2)> {
        let h = &s.haul;
        if h.stage() != Stage::Rolls || !h.is_heard() {
            return None;
        }
        let at = h.cart()? - V2::new(0.0, 30.0);
        if !out(s, at) {
            return None;
        }
        let oil = s.haul.s.oil;
        // (Said once on a journey.)
        if !std::mem::replace(&mut s.haul.pointed, true) {
            let where_to = crate::logic::haul::whereabouts(s.player.bind().feet(), at);
            speech::say_as("marker", where_to, speech::Priority::Low);
        }
        let col = match Lamp::of(oil) {
            Lamp::Out | Lamp::Low => theme::bad(),
            _ => theme::COL_ACCENT,
        };
        Some((format!("Patience {oil:.0} %"), col, at))
    }

    /// The cage goes up now, if somebody turns.
    pub(super) fn haul_hoists(&self, s: &Session) -> bool {
        let (Some(r), h) = (&s.haul.road, &s.haul) else {
            return false;
        };
        let stop = r.stops.get(usize::from(h.s.stop));
        stop.is_some_and(|st| st.what == What::Hoist && h.s.x >= st.x - 4.0)
    }

    fn haul_interact(&mut self, s: &mut Session) {
        let Some(n) = s.interact.of(Source::Haul) else {
            return;
        };
        let Some(r) = s.haul.road.clone() else {
            return;
        };
        let held = s.haul.hold;
        let over = s.haul.stage().over();
        let rests = Self::haul_rests(s);
        let slope = r.in_span(s.haul.s.x, SpanKind::Slope);
        s.zone.prompt = Some(match n {
            CART if over => "Up: back to Hob, or the results",
            CART if rests => "Up: ring her bell: on we go",
            CART if held.is_some() && slope => "Holding her back. Move away to let go",
            CART if held.is_some() => "Pushing. Move away to let go",
            CART if slope => "Up: hold her back",
            CART => "Up: put your shoulder to her",
            CARRIED => "Up: put it down",
            CHAIN => "Up: up the chain, after her",
            _ if n >= LYING_AT => "Up: pick it up",
            _ if n >= LAMP => "Up: light the lamp with it",
            _ if n >= WORK => match (held, r.works[n - WORK].kind) {
                (Some(Hold::Work(_)), _) => "Turning. Move to let go",
                (_, WorkKind::Shutter) => "Up: wind the shutter to",
                (_, WorkKind::Cage) => "Up: turn: the cage goes up",
                _ => "Up: turn the winch",
            },
            _ if r.spots[n - SPOT].load == Load::Plank => "Up: take a plank",
            _ => "Up: take the oil",
        });
        if !s.interact.pressed_on(Source::Haul, n) {
            return;
        }
        match n {
            CART if over => self.haul_cart_menu(s),
            CART if rests => {
                if let Some(v) = &mut s.haul.view {
                    v.rings();
                }
                audio::play_at(ev::TRIAL_BELL, s.player.bind().feet());
                self.haul_request(s, Act::Ring, 0);
            }
            CART => self.haul_holds(s, Some(Hold::Cart)),
            CARRIED => self.haul_request(s, Act::Drop, 0),
            CHAIN => {
                let at = Self::haul_beside(s);
                s.player.bind_mut().teleport(at);
                s.combat.fx.bind_mut().sparkle(at);
                audio::play_at("fathom_winch_home", at);
                godot_print!("[haul] up the chain");
            }
            _ if n >= LYING_AT => {
                self.haul_request(s, Act::Take, LYING + (n - LYING_AT) as u32);
            }
            _ if n >= LAMP => self.haul_request(s, Act::Light, (n - LAMP) as u32),
            _ if n >= WORK => self.haul_holds(s, Some(Hold::Work(n - WORK))),
            _ => self.haul_request(s, Act::Take, (n - SPOT) as u32),
        }
    }

    /// Takes hold of the cart or a winch, or lets go.
    pub(super) fn haul_holds(&mut self, s: &mut Session, hold: Option<Hold>) {
        if s.haul.hold == hold {
            return;
        }
        s.haul.hold = hold;
        s.haul.hold_t = RETRY;
        match hold {
            Some(Hold::Work(n)) => {
                // (At the cage's winch one stands on the cage, not on the ground it has just left, nor beside it.)
                let r = s.haul.road.clone();
                let feet = s.player.bind().feet();
                let on =
                    r.filter(|r| r.works[n].kind == WorkKind::Cage && !r.aboard(&s.haul.s, feet));
                if let Some(at) = on.and_then(|r| r.work_at(n, &s.haul.s)) {
                    s.player.bind_mut().teleport(at - V2::new(0.0, 1.0));
                }
                Self::cosmetic_craft_pose(s);
                self.haul_request(s, Act::Turn, n as u32);
            }
            Some(Hold::Cart) => {
                s.player.bind_mut().set_pose(None, None);
                self.haul_request(s, Act::Push, 0);
            }
            None => {
                s.player.bind_mut().set_pose(None, None);
                self.haul_request(s, Act::Rest, 0);
            }
        }
    }

    /// Which of those who push we are, from her on.
    fn haul_place(s: &Session) -> usize {
        let me = s.me();
        s.haul.s.push.iter().position(|p| *p == me).unwrap_or(0)
    }

    pub(super) fn haul_input(&mut self, s: &mut Session, mut input: MoveInput) -> MoveInput {
        if !s.haul.here() {
            return input;
        }
        if let Some(hold) = s.haul.hold {
            let wants = input.x.abs() > 0.3
                || input.jump_pressed
                || input.dash_pressed
                || input.attack_pressed;
            if wants {
                self.haul_holds(s, None);
            } else if let (Hold::Cart, Some(cart)) = (hold, s.haul.cart()) {
                // We walk along behind her.
                let at = cart.x - behind(Self::haul_place(s));
                let off = at - s.player.bind().feet().x;
                let x = (s.haul.s.v + off * 5.0) / RUN;
                return MoveInput {
                    x: if off.abs() < 1.5 && s.haul.s.v.abs() < 1.0 {
                        0.0
                    } else {
                        x.clamp(-1.0, 1.0)
                    },
                    ..MoveInput::default()
                };
            } else {
                return MoveInput::default();
            }
        }
        if s.haul.load_of(s.me()).is_some() {
            input.attack_pressed = false;
            input.attack_held = false;
            input.aim = false;
            input.stick = None;
            input.dash_pressed = false;
        }
        input
    }

    /// Hands full.
    pub(super) fn haul_hands_full(s: &Session) -> bool {
        s.haul.here() && (s.haul.hold.is_some() || s.haul.load_of(s.me()).is_some())
    }

    /// What we hold on to is still there, and the zone hears that we are.
    fn haul_work(&mut self, s: &mut Session, dt: f32) {
        let Some(hold) = s.haul.hold else {
            return;
        };
        let stands = s.player.bind().alive() && s.combat.vitals.is_alive();
        let feet = s.player.bind().feet();
        let (Some(r), Some(cart)) = (s.haul.road.clone(), s.haul.cart()) else {
            return;
        };
        let (near, act, arg) = match hold {
            Hold::Cart => {
                let d = feet - cart;
                let near = d.x.abs() < PUSH_REACH + 40.0 && d.y.abs() < 44.0;
                (near && !self.haul_hoists(s), Act::Push, 0)
            }
            Hold::Work(i) => {
                let at = r.work_at(i, &s.haul.s);
                let near = at.is_some_and(|at| (at - feet).length() < REACH + 22.0);
                let done = s.haul.s.works.get(i).copied().unwrap_or(0);
                let wants = match r.works[i].kind {
                    WorkKind::Winch => done < 100,
                    WorkKind::Shutter => true,
                    WorkKind::Cage => self.haul_hoists(s),
                };
                (near && wants, Act::Turn, i as u32)
            }
        };
        if !stands || !near || s.haul.stage().over() {
            // (Struck off her, or she has run away from us: nobody has let go by themselves.)
            let lost = hold == Hold::Cart && stands && !s.haul.stage().over();
            if lost && !self.haul_hoists(s) {
                s.toast("You have lost hold of her");
            }
            self.haul_holds(s, None);
            return;
        }
        s.haul.hold_t -= dt;
        if s.haul.hold_t <= 0.0 {
            s.haul.hold_t = RETRY;
            self.haul_request(s, act, arg);
        }
    }

    // ---- The dark, falls --------------------------------------------------------------------------------------------------

    fn haul_dark(&mut self, s: &mut Session, dt: f32) {
        let Some(r) = s.haul.road.clone() else {
            return;
        };
        let (feet, up) = {
            let p = s.player.bind();
            (p.feet(), p.alive() && !p.downed)
        };
        let me = s.me();
        let h = &mut s.haul;
        // (What we carry is where we are.)
        if let Some(l) = h.s.loads.iter_mut().find(|l| l.by == Some(me)) {
            l.at = feet.arr();
        }
        let lit = !up || h.stage().over() || hl::is_lit(&h.s, &r, feet);
        // (Each player's own wick: the option stretches it like their other windows.)
        let slow = crate::nodes::prefs::timing().max(0.5);
        if lit {
            h.wick = (h.wick + dt * WICK_FILLS).min(WICK);
            h.bite_t = 0.0;
            return;
        }
        let was = h.wick;
        h.wick = (h.wick - dt / slow).max(0.0);
        if was > 3.0 && h.wick <= 3.0 {
            audio::play_at(ev::HAUL_DARK, feet);
        }
        if h.wick > 0.0 || crate::nodes::prefs::hazards() <= 0.0 {
            return;
        }
        h.bite_t += dt;
        if h.bite_t >= 1.0 {
            h.bite_t = 0.0;
            let max = s.player.bind().max_hp;
            let ward = s.kit.relics.hazard_ward_pct.clamp(0, 80);
            let dmg = crate::logic::haul::dark_bite(max, ward);
            godot_print!("[haul] the dark bites ({dmg})");
            // (No armour keeps it out, and a ward only as much as is taken off already.)
            let worn = self.character.combat();
            let through = |d: &i32| worn.damage_taken(d * (100 - ward) / 100) >= dmg;
            let dmg = (dmg..dmg * 200).find(through);
            let dmg = dmg.unwrap_or_default();
            s.combat.hurt_cause = "the_dark";
            // (It is no fight: who is stuck in the dark may still ask for the way back to the cart.)
            let fought = s.combat.last_fight_t;
            self.combat_damage_player_knock(s, dmg, feet.x, None, 0.0);
            s.combat.last_fight_t = fought;
        }
    }

    /// Everybody on the road gets up again soon: at the cart, and without a loss.
    pub(super) fn haul_life(&mut self, s: &mut Session, dt: f32) -> bool {
        if !s.haul.here() || s.combat.vitals.is_alive() {
            s.haul.down_t = 0.0;
            return false;
        }
        s.haul.down_t += dt;
        if s.haul.down_t < UP_AGAIN {
            return true;
        }
        s.haul.down_t = 0.0;
        s.haul.wick = WICK;
        let at = Self::haul_beside(s);
        s.player.bind_mut().spawn = at;
        s.gets_up();
        s.player.bind_mut().respawn_at_spawn();
        let feet = s.player.bind().feet();
        s.combat.camera.bind_mut().snap(feet);
        s.combat.fx.bind_mut().sparkle(feet);
        audio::play(ev::HEAL);
        godot_print!("[haul] up again at the cart");
        true
    }

    /// "I'm stuck": to her side, with empty hands (or it would be a way to carry oil).
    pub(super) fn haul_to_cart(&mut self, s: &mut Session) {
        if s.haul.load_of(s.me()).is_some() {
            self.haul_request(s, Act::Drop, 0);
        }
        self.haul_holds(s, None);
        let at = Self::haul_beside(s);
        s.player.bind_mut().teleport(at);
        s.combat.camera.bind_mut().snap(at);
        s.combat.fx.bind_mut().sparkle(at);
        godot_print!("[haul] stuck: back to the cart");
    }

    /// We stand at the cart already, as far as "I'm stuck" goes.
    pub(super) fn haul_at_cart(s: &Session) -> bool {
        let off = Self::haul_beside(s) - s.player.bind().feet();
        off.length() <= crate::logic::stuck::AT_REST_POINT
    }

    /// Where one stands at the cart.
    fn haul_beside(s: &Session) -> V2 {
        match &s.haul.road {
            Some(r) => r.beside(&s.haul.s),
            None => s.zone.zone().spawn,
        }
    }

    /// Whoever comes to a journey that is under way stands at the cart.
    fn haul_placed(&mut self, s: &mut Session) {
        if std::mem::replace(&mut s.haul.placed, true) {
            return;
        }
        if s.haul.stage() == Stage::Waits && s.haul.present > 0.0 {
            // (She was under way with us: the server has begun anew since.)
            return self.haul_given_up(s);
        }
        if s.haul.stage() == Stage::Rolls
            && s.haul.s.x > s.haul.road.as_ref().map_or(0.0, |r| r.from) + 40.0
        {
            let at = Self::haul_beside(s);
            s.player.bind_mut().teleport(at);
            s.combat.camera.bind_mut().snap(at);
            godot_print!("[haul] set down at the cart, at {:.0}", at.x);
        }
    }

    // ---- The end --------------------------------------------------------------------------------------------------------------

    fn haul_settles(&mut self, s: &mut Session) {
        if s.haul.settled || !s.haul.stage().over() {
            return;
        }
        s.haul.settled = true;
        let (Some(r), Some(id)) = (s.haul.road.clone(), s.haul.id) else {
            return;
        };
        let o = Outcome::of(&s.haul.s, &r, id.level);
        let day = super::econ::now_day();
        let pay = (self.character.haul).settle(&id.zone_id(), &o, s.haul.present, day);
        godot_print!(
            "[haul] settled won={} way={:.2} secs={:.0} falls={} lamps={} party={} present={:.0} paid={}",
            o.won,
            o.way,
            o.secs,
            o.falls,
            o.lamps,
            s.haul.s.party,
            s.haul.present,
            pay.is_some()
        );
        let mut lines = vec![if o.won {
            ("Mile's End is lit".to_owned(), theme::COL_ACCENT)
        } else {
            ("The dark has the cart".to_owned(), theme::COL_ACCENT)
        }];
        lines.push((
            if o.won {
                format!(
                    "{} on the road, {} fall{}, {} waylamp{} lit",
                    mm_ss(o.secs),
                    o.falls,
                    if o.falls == 1 { "" } else { "s" },
                    o.lamps,
                    if o.lamps == 1 { "" } else { "s" }
                )
            } else {
                format!(
                    "{:.0} % of the way. Hob has her back by morning. He won't say how",
                    o.way * 100.0
                )
            },
            theme::text(),
        ));
        if let Some(pay) = pay {
            let at = s.player.bind().feet();
            let given = self.haul_pays(s, &pay, at);
            lines.extend(given.into_iter().map(|l| (l, theme::text())));
        }
        self.save_character_now();
        if o.won {
            audio::play_untold(ev::EVENT_FANFARE, None);
        }
        s.haul.last = Some(lines.clone());
        Self::trials_results_show(s, &lines);
    }

    // ---- The tick --------------------------------------------------------------------------------------------------------------

    pub(super) fn haul_tick(&mut self, s: &mut Session, dt: f32) {
        for n in &mut s.haul.news {
            n.age += dt;
        }
        s.haul.news.retain(|n| n.age < NEWS);
        self.haul_bot(s, dt);
        let Some(r) = s.haul.road.clone() else {
            return;
        };
        if s.zone.awaiting_welcome || !s.haul.heard {
            return;
        }
        self.haul_runs(s, &r, dt);
        self.haul_placed(s);
        self.haul_retries(s, dt);
        self.haul_interact(s);
        self.haul_work(s, dt);
        self.haul_dark(s, dt);
        if s.haul.stage() == Stage::Rolls {
            s.haul.noted_t -= dt;
            if s.haul.noted_t <= 0.0 {
                s.haul.noted_t = NOTED_EVERY;
                self.haul_notes_down(s);
            }
        }
        self.haul_news(s, &r);
        self.haul_look(s, &r, dt);
        self.haul_settles(s);
        self.haul_notes(s, dt);
        self.haul_tracker(s, &r);
    }

    /// Whoever only pushes, in peace, reads what Hob has tied to the handle.
    fn haul_notes(&mut self, s: &mut Session, dt: f32) {
        let me = s.player.bind().feet();
        let about = |e: &Gd<crate::nodes::enemy::EnemyNode>| {
            let e = e.bind();
            e.alive() && (e.feet() - me).length() < PEACE
        };
        let calm = s.haul.hold == Some(Hold::Cart)
            && s.haul.stage() == Stage::Rolls
            && s.haul.s.v > 2.0
            // (Hob's yard has enough to read.)
            && s.haul.s.stop >= 3
            && Lamp::of(s.haul.s.oil) > Lamp::Low
            && s.time - s.combat.last_fight_t > 5.0
            && !s.enemies.values().any(about);
        let seed = s.haul.id.map_or(0, |i| i.seed);
        let new = self.character.haul.done == 0;
        let text = s.haul.notes.tick(dt, calm, seed, new);
        if let Some(text) = text {
            godot_print!("[haul] note: {text}");
            if let Some((mut l, _)) = s.haul.note.take() {
                l.queue_free();
            }
            let (mut l, _) = super::quests::bark_label(text, &mut s.enc.root.clone());
            l.set_z_index(OVER_DARK);
            s.haul.note = Some((l, crate::nodes::notices::secs(NOTE_SECS)));
        }
        let Some((l, t)) = &mut s.haul.note else {
            return;
        };
        // (A foe is there, or one has let go: it is no time for reading.)
        *t = (*t - dt).min(if calm { f32::MAX } else { 0.3 });
        if *t <= 0.0 {
            l.queue_free();
            s.haul.note = None;
            return;
        }
        let size = l.get_size();
        l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, t.clamp(0.0, 1.0)));
        l.set_position(Vector2::new((me.x + 22.0 - size.x).max(2.0), me.y - 50.0 - size.y).round());
    }

    /// Between two states: she rolls on, the clocks run.
    fn haul_runs(&mut self, s: &mut Session, r: &Road, dt: f32) {
        let h = &mut s.haul;
        if h.stage() != Stage::Rolls {
            return;
        }
        let back = h.off * (dt * 4.0).min(1.0);
        h.off -= back;
        let next = r.stops.get(usize::from(h.s.stop)).map_or(f32::MAX, |s| s.x);
        h.s.x = (h.s.x - back + h.s.v * dt).min(next.max(h.s.x));
        let hoists = r
            .stops
            .get(usize::from(h.s.stop))
            .is_some_and(|st| st.what == What::Hoist && h.s.x >= st.x - 4.0);
        if hoists {
            let hands = (h.s.turn.iter())
                .filter(|t| {
                    (r.works.get(usize::from(t.1))).is_some_and(|w| w.kind == WorkKind::Cage)
                })
                .count();
            h.s.lift = (h.s.lift + hl::hoists(h.s.hands.max(1).into(), hands) * dt).min(r.rise);
        }
    }

    /// What is new since the last frame: words and sounds.
    fn haul_news(&mut self, s: &mut Session, r: &Road) {
        let now = &s.haul.s;
        let lamp = Lamp::of(now.oil);
        let home = (r.works.iter().zip(&now.works))
            .filter(|(w, v)| w.kind == WorkKind::Winch && **v >= 100)
            .count();
        let shut = (r.works.iter().zip(&now.works))
            .filter(|(w, v)| w.kind == WorkKind::Shutter && **v > 0)
            .count();
        let stop = r.stops.get(usize::from(now.stop));
        let hole = stop.is_some_and(|st| st.what == What::Planks);
        let new = Was {
            stage: Stage::from_num(now.stage),
            stop: now.stop,
            lamp,
            lamps: now.lamps,
            planks: if hole { now.count } else { 0 },
            shut,
            oil: now.oil,
            v: now.v,
            home,
            place: hl::run::place(now, r),
            cold: now.cold > 50.0,
        };
        let was = std::mem::replace(&mut s.haul.was, new.clone());
        let cart = r.cart(s.haul.s.x, s.haul.s.lift, s.haul.s.stop);
        if was.place.is_none() {
            return;
        }
        if new.stage != was.stage {
            godot_print!(
                "[haul] {:?} -> {:?} by={}",
                was.stage,
                new.stage,
                s.zone_by()
            );
            match new.stage {
                Stage::Rolls => {
                    if let Some(v) = &mut s.haul.view {
                        v.rings();
                    }
                    audio::play_at(ev::TRIAL_BELL, cart);
                }
                Stage::There => s.enc.hud.banner("MILE'S END", 3.5),
                Stage::Lost => s.enc.hud.banner("THE DARK HAS HER", 3.5),
                Stage::Waits => {}
            }
        }
        if new.place != was.place
            && let Some(p) = new.place
            && new.stage == Stage::Rolls
        {
            s.enc.hud.banner(&p.name().to_uppercase(), 2.4);
        }
        if new.stop > was.stop {
            if let Some(v) = &mut s.haul.view {
                v.rings();
            }
            audio::play_at("fathom_winch_home", cart);
        }
        if new.oil > was.oil + 4.0 && new.stage == Stage::Rolls && !Self::haul_rests(s) {
            audio::play_at(ev::HAUL_POUR, cart);
        }
        if new.lamps & !was.lamps != 0 {
            audio::play_at(ev::TRIAL_LANTERN, s.player.bind().feet());
            s.toast("A waylamp burns. It stays lit, and nobody is in the dark beside it");
        }
        if new.planks > was.planks {
            audio::play_at(ev::HAUL_PLANK, s.player.bind().feet());
        }
        if new.shut > was.shut {
            audio::play_at(ev::HAUL_SHUTTER, s.player.bind().feet());
        }
        if new.home > was.home {
            audio::play_at("fathom_winch_home", s.player.bind().feet());
        }
        if new.lamp < was.lamp {
            match new.lamp {
                Lamp::Low => {
                    s.toast("Her lamp burns low: bring oil");
                }
                Lamp::Out => {
                    s.enc.hud.banner("THE LAMP IS OUT", 2.5);
                    s.toast("The dark drags her back. One can lights her again");
                }
                _ => {}
            }
        }
        // (Heard wherever one is, and again while it lasts: whoever turns a winch doesn't look at numbers.)
        if new.stage == Stage::Rolls && new.lamp <= Lamp::Low {
            if s.time >= s.haul.warns_at || new.lamp < was.lamp {
                s.haul.warns_at = s.time + WARNS_EVERY;
                audio::play_at("fathom_lamp_low", s.player.bind().feet());
            }
        } else {
            s.haul.warns_at = 0.0;
        }
        if new.cold && !was.cold {
            s.toast("It is getting cold round the cart. Oil, quickly");
        }
        if was.v > 40.0 && new.v < 10.0 && was.stop == new.stop {
            audio::play_at(ev::HAUL_SPILL, cart);
            s.combat.camera.bind_mut().add_trauma(0.45);
            if new.oil + 8.0 < was.oil {
                s.toast("She hit the bottom and spilled oil. Two hands hold her back");
            }
        }
    }

    fn haul_look(&mut self, s: &mut Session, r: &Road, dt: f32) {
        // A foe that strikes comes out of the dark as it winds up, with its mark and the line of its attack.
        for e in s.enemies.values_mut() {
            let strikes = e.bind().brain().attacking();
            let z = if strikes { OVER_DARK } else { 0 };
            if e.get_z_index() != z {
                e.set_z_index(z);
            }
        }
        // Who carries what: seen where they are here, not where the zone had them.
        let me = s.me();
        let mut bearers = Vec::new();
        for l in &mut s.haul.s.loads {
            let Some(by) = l.by else {
                continue;
            };
            let (feet, facing) = if by == me {
                let p = s.player.bind();
                (p.feet(), f32::from(p.facing()))
            } else if let Some(r) = s.remotes.get(&by) {
                (r.bind().feet(), f32::from(r.bind().facing()))
            } else {
                continue;
            };
            l.at = feet.arr();
            bearers.push(Bearer {
                load: l.id,
                feet,
                facing,
            });
        }
        let feet = s.player.bind().feet();
        let others = s.remotes.values().filter(|r| r.bind().has_state());
        let mut people: Vec<V2> = others.map(|r| r.bind().feet()).collect();
        people.insert(0, feet);
        let wick =
            (s.haul.wick < WICK && s.player.bind().alive()).then_some((s.haul.wick / WICK, feet));
        let view = s.combat.camera.get_screen_center_position();
        let zoom = s.combat.camera.get_zoom().x.max(0.1);
        let wide = s.combat.camera.get_viewport_rect().size / zoom;
        if let Some(v) = &mut s.haul.view {
            v.show(&s.haul.s, r, &bearers, &people, wick, view, wide, dt);
        }
        // What is to be heard all the time.
        let h = &s.haul.s;
        let cart = r.cart(h.x, h.lift, h.stop);
        let rolls = (h.v.abs() > 2.0).then_some(cart);
        let turned = h.turn.first().and_then(|t| r.work_at(usize::from(t.1), h));
        for ((key, event), at) in LOOPS.into_iter().zip([rolls, turned]) {
            audio::set_loop(key, event, at, false);
        }
    }

    fn haul_tracker(&mut self, s: &mut Session, r: &Road) {
        let h = &s.haul;
        let n = s.remotes.len() + 1;
        let stop = r.stops.get(usize::from(h.s.stop));
        let way = r.way(h.s.x) * 100.0;
        let place = hl::run::place(&h.s, r).map_or(hl::NAME, |k| k.name());
        let lamp = match Lamp::of(h.s.oil) {
            Lamp::Out => format!("LAMP OUT   cold {:.0} %", h.s.cold),
            Lamp::Low => format!("Oil {:.0} %, low   way {way:.0} %", h.s.oil),
            _ => format!("Oil {:.0} %   way {way:.0} %", h.s.oil),
        };
        let todo = match h.load_of(s.me()) {
            Some(Load::Can) => "Oil in hand: to the cart, or to a dead lamp".to_owned(),
            Some(Load::Plank) => "A plank: to the hole in the road".to_owned(),
            None => Self::haul_todo(s, r, stop, n),
        };
        let view = match h.stage() {
            Stage::Waits => (
                hl::NAME.to_owned(),
                format!("{n} here. Friends can come after you through Hob"),
                None,
                "Put your shoulder to her: she starts when you do".to_owned(),
            ),
            Stage::Rolls => (
                format!("{place}  {}", mm_ss(h.s.secs)),
                lamp,
                Some(h.s.oil / 100.0),
                todo,
            ),
            Stage::There => (
                "Mile's End is lit".to_owned(),
                mm_ss(h.s.secs),
                Some(1.0),
                "Up at the cart: back to Hob".to_owned(),
            ),
            Stage::Lost => (
                "The dark has the cart".to_owned(),
                format!("{way:.0} % of the way"),
                None,
                "Up at the cart: back to Hob".to_owned(),
            ),
        };
        let low = h.stage() == Stage::Rolls && Lamp::of(h.s.oil) <= Lamp::Low;
        Self::trials_tracker_warns(s, low);
        // (Read aloud when it is something else, not at every plank.)
        let gist = view.3.replace(|c: char| c.is_ascii_digit(), "");
        if gist != s.haul.told {
            speech::say_as("task", &view.3, speech::Priority::Normal);
            s.haul.told = gist;
        }
        self.trials_draw_tracker(s, Some(view));
    }

    /// What the cart wants next.
    fn haul_todo(s: &Session, r: &Road, stop: Option<&hl::road::Stop>, n: usize) -> String {
        let h = &s.haul.s;
        let hands = usize::from(h.hands.max(1));
        if Lamp::of(h.oil) <= Lamp::Low {
            return "Bring oil: the casks have a small light".to_owned();
        }
        if r.in_span(h.x, SpanKind::Thick) && h.oil < hl::bright(n) {
            return format!("Too thick: she wants {:.0} % of oil here", hl::bright(n));
        }
        if let Some(sp) = r.span(h.x, SpanKind::Draught) {
            let works = r.works_of(sp.piece).collect::<Vec<_>>();
            let want = hl::wanted(hands).min(works.len());
            let shut = works.iter().filter(|w| h.works[**w] > 0).count();
            if shut < want {
                return format!("The wind drinks her oil: shutters to, {shut}/{want}");
            }
        }
        if r.in_span(h.x, SpanKind::Slope) {
            return "Downhill: hold her back (Up at the cart)".to_owned();
        }
        let Some(st) = stop else {
            return String::new();
        };
        let near = st.x - h.x < 420.0;
        let done =
            |all: &mut dyn Iterator<Item = usize>| all.filter(|w| h.works[*w] >= 100).count();
        match st.what {
            What::Push => "Put your shoulder to her".to_owned(),
            What::Pour => "Take the oil from the cask up there, and bring it to her".to_owned(),
            What::Gate if near => {
                let all = r.works_of(st.piece).count();
                let want = hl::wanted(hands).min(2).min(all);
                let home = done(&mut r.works_of(st.piece));
                format!("The grille is too low for the lamp: winches {home}/{want}")
            }
            What::Planks if near => format!(
                "A hole in the road: planks {}/{}",
                h.count,
                hl::planks_wanted(hands)
            ),
            What::Lamps if near => {
                let lit = r.lamps_of(st.piece).filter(|i| h.lamps & 1 << i != 0);
                let want = hl::wanted(hands).min(r.lamps_of(st.piece).count());
                format!("A door of dark: light the lamps, {}/{want}", lit.count())
            }
            What::Hall if h.x >= st.x - 4.0 => {
                format!("Something holds the wheels: {} left", h.count)
            }
            What::Rest if h.x >= st.x - 4.0 => {
                "A rest. Ring her bell when you are ready".to_owned()
            }
            What::Hoist if h.x >= st.x - 4.0 => {
                let want = hl::hoist_hands(hands);
                let on = h.turn.len();
                if on > 0 && on < want {
                    "One more at the other winch: with one the cage goes slowly".to_owned()
                } else {
                    format!("Turn the cage's winches ({want} wanted), and keep her lit")
                }
            }
            What::Hoist if near && h.oil < 85.0 => "The Long Hoist: fill her lamp first".to_owned(),
            What::End if near => "Nearly there".to_owned(),
            _ => "Push, fetch oil, keep them off her".to_owned(),
        }
    }

    pub(super) fn haul_lights(s: &Session) -> (Vec<crate::nodes::lighting::Source>, bool) {
        match (&s.haul.view, &s.haul.road) {
            (Some(v), Some(r)) => (v.lights(&s.haul.s, r), s.haul.stage() != Stage::There),
            _ => (Vec::new(), false),
        }
    }
}

/// Sounds that go on: her wheels, and a winch that is turned.
const LOOPS: [(&str, &str); 2] = [("haul_rolls", "haul_rolls"), ("haul_winch", "fathom_winch")];
