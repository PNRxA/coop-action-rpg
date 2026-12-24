//! Worlds a server keeps, as the running game meets them: who we are there, goods in its
//! custody, and what it tells about itself. The rules are in `logic/custody.rs`
//! (docs/WORLD_STORE.md).
//!
//! For other features (a market, a shared chest, trades):
//! - `s.store.info.works()`: whether this world is kept right now;
//! - [`Game::store_ask`]: hand goods over with a [`StoreOp`] (or take some);
//! - `s.store.shelves`: what lies in the places we look into (`ClientMsg::StoreLook`);
//! - [`Game::store_answered`], [`Game::store_received`]: hooks by operation and by tag.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{
    Binding, ClientMsg, Delivery, Goods, Held, HostProof, Identity, PROTOCOL_VERSION, Place,
    PlayerKey, PublicId, ServerMsg, StoreAnswer, StoreInfo, StoreOp, StoreRefusal, StoreState,
    WorldPage, WorldPassword,
};
use godot::prelude::*;

use super::{Game, Session, now_secs};
use crate::logic::custody::{self, AskError, Fetch, Here, Receive};
use crate::logic::identity::{self, Found};
use crate::logic::items::Item;
use crate::logic::world_page;
use crate::net::Greeting;

/// How often unanswered requests are sent again on a standing connection. (Normally the answer
/// takes milliseconds; the server ignores what it already has.)
const AGAIN_SECS: f32 = 20.0;
/// Deliveries kept until there is room. (The server has at most 64 on their way to a character.)
/// What is over that comes again with the next join.
const MAX_WAITING: usize = 256;
/// Places looked into at once whose contents are kept. (The server lets us watch 8.)
const MAX_SHELVES: usize = 16;
/// How long after the server's disk works again we ask again.
const AGAIN_SOON: f32 = 1.0;
/// How often parcels and deliveries that found no room are tried again.
const ROOM_SECS: f32 = 3.0;

/// The server's store as this session knows it.
#[derive(Default)]
pub(super) struct StoreSession {
    /// (`Off` too if the server claims to keep the world and doesn't prove which it is.)
    pub info: StoreInfo,
    /// The keys of server and world, proven for this connection.
    proven: Option<custody::Keys>,
    /// Who we are to the others in this world.
    pub who: PublicId,
    /// What lies in the places we look into; our own waiting parcels always.
    pub shelves: BTreeMap<Place, Vec<Held>>,
    /// The last world page asked for.
    pub page: Option<WorldPage>,
    /// Deliveries the bag had no room for.
    waiting: Vec<Delivery>,
    told_no_room: bool,
    told_strange: bool,
    /// Parcels that can't be right and went back to their sender.
    /// (Of the world proven for this session, like all in here: a new welcome starts afresh.)
    sent_back: BTreeSet<u64>,
    /// Deliveries in the character that the server hears of once it is saved.
    confirms: custody::Confirms,
    /// One of them is a trade's goods.
    traded: bool,
    again_t: f32,
    room_t: f32,
}

impl StoreSession {
    fn here(&self) -> Here {
        Here {
            info: self.info,
            proven: self.proven,
        }
    }
}

impl Game {
    /// This player's key, made on the first join ever. `None` when it can't be kept: then we
    /// join as nobody in particular.
    pub(super) fn player_key(&mut self) -> Option<PlayerKey> {
        if self.player_key.is_none() {
            let dir = std::path::PathBuf::from(
                godot::classes::Os::singleton()
                    .get_user_data_dir()
                    .to_string(),
            );
            let file = self
                .opts
                .save_file_name()
                .replacen("character", "player_key", 1);
            match identity::load_or_make(&dir.join(file)) {
                Ok((k, found)) => {
                    // (Never the key itself.)
                    godot_print!("[store] player key: {found:?}");
                    if found == Found::Lost {
                        self.store_note = Some(
                            "Your player key couldn't be read: servers take you for a new player"
                                .into(),
                        );
                    }
                    self.player_key = Some(k);
                }
                Err(e) => godot_warn!("[store] no player key ({e}): joining without one"),
            }
        }
        self.player_key
    }

    /// Makes the `Hello` for a world once its code is known: who we are there, with this password,
    /// having come by `binding`. (The network thread adds the key for the connection.)
    pub(super) fn store_greeting(&mut self, password: Option<&str>, binding: Binding) -> Greeting {
        let password = WorldPassword(password.unwrap_or_default().to_owned());
        if self.character.coop.id == 0 {
            self.character.coop.id = identity::random_id();
            self.save_character();
        }
        let character = self.character.coop.id;
        let master = self.player_key();
        let name = self.character.name.clone();
        let appearance = self.character.effective_appearance();
        let dusk = self.dusk_dares();
        Box::new(move |code| {
            let key = master.map(|k| k.for_world(code));
            let hello = ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                name,
                world: code.to_owned(),
                appearance,
                who: Identity {
                    key: key.map(|k| k.public()),
                    character,
                    password,
                    binding,
                    dusk,
                    ..Default::default()
                },
            };
            (hello, key)
        })
    }

    /// The `Welcome` told what the server does with this world.
    /// `proof` holds for this connection if it is there at all (`net.rs`).
    pub(super) fn store_on_welcome(
        &mut self,
        s: &mut Session,
        info: StoreInfo,
        who: PublicId,
        proof: Option<&HostProof>,
    ) {
        godot_print!(
            "[store] world {:016x} on server {:016x}: {:?}, we are {who}",
            info.world_id,
            info.server_id,
            info.state
        );
        let (here, unproven) = Here::new(info, proof, !who.is_none());
        let info = here.info;
        s.store = StoreSession {
            info,
            proven: here.proven,
            who,
            ..Default::default()
        };
        if let Some(note) = self.store_note.take() {
            s.toast(note);
        }
        // Not on every join: only when a server that keeps worlds doesn't keep this one.
        if let Some(note) = world_page::on_joining(info.state) {
            s.toast(note);
        }
        if unproven {
            godot_warn!("[store] the server doesn't prove which world this is: no custody");
            s.toast("This server can't prove which world this is: trades and chests are off here");
        }
        if custody::bind(&mut self.character, &here, &s.world_code) {
            self.save_character_soon();
        }
        let back = custody::abandon_lost(&mut self.character, &here, &s.world_code);
        if back > 0 {
            self.store_save(s);
            s.toast("This world was made anew: what you had sent to the old one is back");
        }
        self.store_resend(s);
    }

    pub(super) fn store_on_msg(&mut self, s: &mut Session, msg: ServerMsg) {
        match msg {
            ServerMsg::StoreAnswer { id, answer } => {
                let Some(done) =
                    custody::on_answer(&mut self.character, &s.store.here(), id, &answer)
                else {
                    return;
                };
                self.store_save(s);
                godot_print!("[store] request {id:016x}: {answer:?}");
                self.store_answered(s, &done.req.op, &done.req.give, &answer);
            }
            ServerMsg::Delivery(d) => self.store_deliver(s, d),
            ServerMsg::DeliveriesDone { ids } => {
                custody::forget(&mut self.character, &s.store.here(), &ids);
                self.save_character_soon();
            }
            ServerMsg::Shelf { place, held } => {
                let mine = place == Place::Player(s.store.who);
                self.market_on_shelf(&place, &held);
                let known = s.store.shelves.contains_key(&place);
                if mine || known || s.store.shelves.len() < MAX_SHELVES {
                    s.store.shelves.insert(place, held);
                }
                if mine {
                    self.store_fetch(s);
                }
            }
            ServerMsg::StoreChanged(info) => {
                godot_print!("[store] {:?}", info.state);
                let was = s.store.info.state;
                let mut here = s.store.here();
                here.changed(info.state);
                s.store.info = here.info;
                let info = here.info;
                match info.state {
                    StoreState::Trouble => s.toast(
                        "The server can't save the world at the moment. Playing on; trades and chests wait",
                    ),
                    StoreState::Kept if was == StoreState::Trouble => {
                        s.toast("The server saves the world again");
                        // (Not at once: it may say so any number of times, and we save first.)
                        s.store.again_t = s.store.again_t.min(AGAIN_SOON);
                    }
                    _ => {}
                }
            }
            ServerMsg::StoredLodging {
                owner,
                name,
                layout,
                reason,
            } => self.lodging_on_stored(s, owner, &name, layout, reason),
            ServerMsg::ZoneMemo(m) if !s.zone.awaiting_welcome => Self::zone_memo_heard(s, m),
            ServerMsg::WorldPage(page) => {
                self.market_on_page(&page.players);
                s.store.page = Some(page);
                self.lodging_page_arrived(s);
                self.world_page_refresh(s);
                self.dusk_look(s);
            }
            msg
            @ (ServerMsg::Market(_) | ServerMsg::MarketNews(_) | ServerMsg::ChestLog { .. }) => {
                self.market_on_msg(s, msg)
            }
            _ => {}
        }
    }

    /// Sends a request, with these bag slots (and what each holds) and coins. The goods are in
    /// the saved journal before anything is sent; the outcome comes to [`Self::store_answered`].
    pub(super) fn store_ask(
        &mut self,
        s: &mut Session,
        give: &[(usize, Item)],
        coins: u32,
        op: StoreOp,
    ) -> Result<u64, AskError> {
        self.store_ask_for(s, give, coins, op, false)
    }

    /// [`Self::store_ask`]; `discard`: for a parcel that is thrown away when it comes.
    fn store_ask_for(
        &mut self,
        s: &mut Session,
        give: &[(usize, Item)],
        coins: u32,
        op: StoreOp,
        discard: bool,
    ) -> Result<u64, AskError> {
        if s.store.who.is_none() {
            // The server wouldn't answer, now or ever.
            return Err(AskError::NoIdentity);
        }
        let before = self.character.clone();
        let id = identity::random_id();
        let now = now_secs() as u64;
        let req = custody::ask(
            &mut self.character,
            &s.store.here(),
            &s.world_code,
            id,
            give,
            coins,
            op,
            now,
        )?;
        if discard {
            custody::discard(&mut self.character, id);
        }
        if !self.store_save(s) {
            // Nothing has been sent: as if it had never been asked.
            self.character = before;
            return Err(AskError::NoStore);
        }
        godot_print!(
            "[store] request {id:016x}: {} items, {} coins",
            req.give.items.len(),
            req.give.coins
        );
        if matches!(req.op, StoreOp::Trade { .. }) {
            s.coop.trade.crash_test("prepared");
        }
        s.send(ClientMsg::Store(req));
        Ok(id)
    }

    /// Saves the character *now* and shows the change. `false`: the disk didn't take it, so
    /// nothing may be promised to the server.
    fn store_save(&mut self, s: &mut Session) -> bool {
        self.sync_character(s);
        let saved = self.try_save_character();
        if !saved {
            godot_warn!("[store] the character can't be saved: telling the server nothing");
        }
        saved
    }

    /// Sends what the server hasn't answered: open requests, and deliveries it hasn't said it
    /// forgot.
    fn store_resend(&mut self, s: &mut Session) {
        s.store.again_t = AGAIN_SECS;
        let here = s.store.here();
        let open = custody::unanswered(&self.character, &here);
        let ids = custody::unforgotten(&self.character, &here);
        if !here.info.works() || (open.is_empty() && ids.is_empty()) || !self.store_save(s) {
            return;
        }
        if !open.is_empty() {
            godot_print!("[store] asking again: {} open requests", open.len());
        }
        for r in open {
            s.send(ClientMsg::Store(r));
        }
        if !ids.is_empty() {
            s.send(ClientMsg::StoreConfirm { ids });
        }
    }

    fn store_deliver(&mut self, s: &mut Session, d: Delivery) {
        let got = custody::receive(&mut self.character, &s.store.here(), &d);
        let id = d.id;
        match &got {
            Receive::NoRoom => {
                Self::store_wait(s, d);
                self.store_no_room(s);
                return;
            }
            // Not taken and not confirmed: it stays at the server, whole.
            Receive::Strange => {
                godot_print!(
                    "[store] delivery {id:016x} `{}` from {} can't be right: left there",
                    d.tag,
                    d.from_name
                );
                s.store.waiting.retain(|w| w.id != id);
                self.store_strange(s);
                return;
            }
            // What the parcel means besides its goods belongs into the same save.
            Receive::New(items) => {
                godot_print!(
                    "[store] delivery {id:016x} `{}` from {}: {} items, {} coins",
                    d.tag,
                    d.from_name,
                    items.len(),
                    d.goods.coins
                );
                self.store_received(s, &d, items);
            }
            Receive::Again => {}
            Receive::Unproven => return,
        }
        s.store.waiting.retain(|w| w.id != id);
        s.store.confirms.add(id);
        s.store.traded |= d.tag == custody::TRADE_TAG;
    }

    /// After the messages of a tick: saves the character with what was delivered, once for all of
    /// it, and tells the server.
    pub(super) fn store_settle(&mut self, s: &mut Session) {
        if !s.store.confirms.start(s.time) {
            return;
        }
        if !self.store_save(s) {
            // In memory but not on the disk: say so later ([`Self::store_tick`]).
            return;
        }
        self.market_crash("saved");
        if std::mem::take(&mut s.store.traded) {
            s.coop.trade.crash_test("committed");
        }
        let ids = s.store.confirms.saved();
        s.send(ClientMsg::StoreConfirm { ids });
    }

    /// Keeps a delivery to try again soon.
    fn store_wait(s: &mut Session, d: Delivery) {
        let waiting = &mut s.store.waiting;
        if waiting.len() < MAX_WAITING && !waiting.iter().any(|w| w.id == d.id) {
            waiting.push(d);
        }
    }

    /// Something for us can't be right (`logic/plausible.rs`): said once, however much there is.
    fn store_strange(&mut self, s: &mut Session) {
        if !std::mem::replace(&mut s.store.told_strange, true) {
            self.market_tell(
                s,
                "Something left for you here can't be real: it goes back".into(),
            );
        }
    }

    fn store_no_room(&mut self, s: &mut Session) {
        if !std::mem::replace(&mut s.store.told_no_room, true) {
            self.market_tell(
                s,
                "Something is waiting for you: make room in your bag".into(),
            );
        }
    }

    /// Fetches the parcels waiting for us, one after another.
    fn store_fetch(&mut self, s: &mut Session) {
        let me = Place::Player(s.store.who);
        if s.store.who.is_none() || !s.store.info.works() {
            return;
        }
        let shelf = s.store.shelves.get(&me).map_or(&[][..], Vec::as_slice);
        let behind = !s.store.waiting.is_empty();
        let here = s.store.here();
        if let Some((held, to)) = custody::to_send_back(
            &self.character,
            &here,
            shelf,
            s.store.who,
            &s.store.sent_back,
        ) {
            s.store.sent_back.insert(held);
            let to = Place::Player(to);
            let from = me.clone();
            self.store_strange(s);
            if let Err(e) = self.store_ask(s, &[], 0, StoreOp::Move { from, held, to }) {
                godot_print!("[store] can't send a parcel back: {e}");
            }
            return;
        }
        let held = match custody::next_parcel(&self.character, &here, shelf, behind) {
            Fetch::Take(held) => held,
            Fetch::NoRoom => return self.store_no_room(s),
            nothing => {
                s.store.told_no_room &= behind;
                if nothing == Fetch::Strange {
                    self.store_strange(s);
                }
                return;
            }
        };
        if let Err(e) = self.store_ask(s, &[], 0, StoreOp::Take { from: me, held }) {
            godot_print!("[store] can't fetch a parcel: {e}");
        }
    }

    pub(super) fn store_tick(&mut self, s: &mut Session, dt: f32) {
        s.store.room_t -= dt;
        if s.store.room_t <= 0.0 {
            s.store.room_t = ROOM_SECS;
            if !self.character.coop.custody.owed.is_empty()
                && custody::settle_owed(&mut self.character)
            {
                self.store_save(s);
            }
            // (Those that couldn't be saved.)
            s.store.confirms.again();
            for d in std::mem::take(&mut s.store.waiting) {
                self.store_deliver(s, d);
            }
            self.store_fetch(s);
        }
        let mine = &self.character.coop.custody;
        if s.net.is_none() || (mine.open.is_empty() && mine.saved.is_empty()) {
            s.store.again_t = AGAIN_SECS;
            return;
        }
        s.store.again_t -= dt;
        if s.store.again_t <= 0.0 {
            self.store_resend(s);
        }
    }

    // -- Hooks ------------------------------------------------------------------------------

    /// A request has its final answer (saved). If refused, `give` is back in the bag (or owed
    /// until there is room).
    fn store_answered(&mut self, s: &mut Session, op: &StoreOp, give: &Goods, a: &StoreAnswer) {
        self.market_answered(s, op, a);
        match (op, a) {
            (StoreOp::Put { to, tag, note }, _) if tag.starts_with("lodge/") => {
                self.lodging_answered(s, to, tag, note, a);
            }
            (StoreOp::Trade { trade, peer, want }, _) => {
                self.trade_answered(s, *trade, *peer, give, want, a);
            }
            (StoreOp::Put { .. }, StoreAnswer::Refused(_)) => {
                s.toast("The server had no place for it: it is back in your bag");
            }
            // The sender has no room for it, or isn't known any more. No game would take it (nor
            // send it), so it goes.
            (StoreOp::Move { from, held, .. }, StoreAnswer::Refused(why))
                if *from == Place::Player(s.store.who)
                    && *why != StoreRefusal::Gone
                    && s.store.sent_back.contains(held) =>
            {
                let (from, held) = (from.clone(), *held);
                let take = StoreOp::Take { from, held };
                if let Err(e) = self.store_ask_for(s, &[], 0, take, true) {
                    godot_print!("[store] can't clear a parcel away: {e}");
                }
            }
            (StoreOp::Take { from, .. }, StoreAnswer::Refused(_))
                if *from != Place::Player(s.store.who) =>
            {
                s.toast("Somebody else was faster");
            }
            _ => {}
        }
    }

    /// A delivery is in the character (not saved yet: that follows, with whatever changes here).
    fn store_received(&mut self, s: &mut Session, d: &Delivery, items: &[Item]) {
        self.market_received(s, d, items);
        let from = match d.tag.as_str() {
            "gift" if d.from != s.store.who => format!("From {}", d.from_name),
            // (The trade's own news says it all, if it was agreed in this session.)
            custody::TRADE_TAG if !self.trade_received(s, d) => {
                format!("From your trade with {}", d.from_name)
            }
            tag if tag.starts_with("lodge/") => {
                self.lodging_received(s, d);
                if d.goods.is_empty() {
                    return;
                }
                format!("From {}", d.from_name)
            }
            _ => return,
        };
        let what = match (items.len(), d.goods.coins) {
            (0, c) => format!("{c} coins"),
            (1, 0) => items[0].display_name(),
            (n, 0) => format!("{n} things"),
            (n, c) => format!("{n} things and {c} coins"),
        };
        s.toast(format!("{from}: {what}"));
    }
}
