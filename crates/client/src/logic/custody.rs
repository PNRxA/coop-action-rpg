//! This character's side of goods in a server's custody (docs/WORLD_STORE.md#custody). Pure:
//! the game saves and sends (`nodes/game/custody.rs`).
//!
//! | step | here | then the game |
//! | --- | --- | --- |
//! | ask | [`ask`]: the goods leave the bag for [`Custody::open`] | **saves**, then sends |
//! | no answer yet | [`unanswered`] after every join, and now and then | sends again |
//! | answer | [`on_answer`]: the entry goes; if refused, its goods return | saves |
//! | delivery | [`receive`]: goods into the bag and the id into [`Custody::saved`], together | **saves**, then confirms |
//! | the same again | [`receive`] says [`Receive::Again`] | confirms |
//! | delivery that can't be right | [`receive`] says [`Receive::Strange`] | leaves it at the server |
//! | the same, taken to be thrown away ([`discard`]) | [`receive`] says [`Receive::Again`] | **saves**, then confirms |
//! | forgotten by the server | [`forget`] | saves some time |
//!
//! Goods and the record of them are in one file, the character's save, which is replaced whole.
//! So whenever this side dies, its save tells which side has the goods; the server's half of the
//! bargain is that it carries out a request once and repeats a delivery until it is confirmed.
//!
//! A world is known by its key, which it proves on every join ([`Here::proven`]); its numbers
//! anybody who was there can repeat. Nothing a server says changes, ends or even learns of what is
//! between this character and a world it hasn't proven to be. Entries from before there were keys
//! are recognised by the world's number once more and then belong to the key that came with it
//! ([`bind`]).

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{
    Delivery, Goods, Held, HostProof, HostPublic, PublicId, StoreAnswer, StoreInfo, StoreOp,
    StoreReq, StoreState,
};
use serde::{Deserialize, Serialize};

use super::character::Character;
use super::items::Item;
use super::plausible::{self, MAX_COINS};

/// What the server calls the goods of a trade (`Delivery::tag`).
pub const TRADE_TAG: &str = "trade";
/// Requests open at once in one world. (Far fewer than the answers a server remembers.)
pub const MAX_OPEN: usize = 16;
/// And in all worlds together, or a save could grow without end.
pub const MAX_OPEN_ALL: usize = 256;
/// Delivery ids of one world remembered in case the server repeats one. It normally tells when it
/// won't.
const MAX_SAVED: usize = 256;
const MAX_SAVED_ALL: usize = 1024;

/// The world we are in, as far as its server has proven it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Here {
    pub info: StoreInfo,
    /// The keys of server and world. `None`: no custody here.
    pub proven: Option<Keys>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    pub server: HostPublic,
    pub world: HostPublic,
}

impl Here {
    /// From a `Welcome` whose proof was checked (`net.rs` lets no other through). A server that
    /// says it keeps the world and us in it (`known`) and doesn't prove which one it is: for us it
    /// keeps nothing. The flag says that this is so. (Who joined without a key isn't given any
    /// proof, and has nothing in custody.)
    pub fn new(mut info: StoreInfo, proof: Option<&HostProof>, known: bool) -> (Self, bool) {
        let proven = proof.and_then(|p| {
            Some(Keys {
                server: p.server.key,
                world: p.world?.key,
            })
        });
        let keeps = matches!(info.state, StoreState::Kept | StoreState::Trouble);
        let unproven = keeps && known && proven.is_none();
        if unproven {
            info = StoreInfo::default();
        }
        (Self { info, proven }, unproven)
    }

    /// The server's news about its disk. Nothing else about the world changes while we are in it,
    /// and one that isn't kept doesn't begin to be.
    pub fn changed(&mut self, state: StoreState) {
        if matches!(self.info.state, StoreState::Kept | StoreState::Trouble) {
            self.info.state = state;
        }
    }

    fn works(&self) -> Option<Keys> {
        self.proven.filter(|_| self.info.works())
    }

    /// Whether something recorded for the world with this key belongs here. (What has none yet
    /// belongs nowhere before [`bind`].)
    fn is(&self, key: Option<HostPublic>) -> bool {
        key.is_some() && key == self.proven.map(|p| p.world)
    }
}

/// Goods between this character and the worlds that hold some for it (`CoopSave::custody`, a
/// defaulted field added with protocol v22).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "OnDisk", into = "OnDisk")]
pub struct Custody {
    /// Requests without an answer, oldest first, with what was given along.
    pub open: Vec<Open>,
    /// Deliveries in this save that the server may still repeat, oldest first.
    pub saved: Vec<Saved>,
    /// Items that came back while the bag was full. They go in when there is room.
    pub owed: Vec<Item>,
}

/// A delivery in this save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    pub world: u64,
    pub id: u64,
    /// `None`: saved before there were keys.
    pub world_key: Option<HostPublic>,
}

/// [`Custody`] as it is written. `saved` keeps the shape it had before there were keys, so that an
/// older game still opens the save; it drops `saved_keys`, and its entries count as old ones then.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct OnDisk {
    open: Vec<Open>,
    saved: Vec<(u64, u64)>,
    /// One for each of `saved`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    saved_keys: Vec<Option<HostPublic>>,
    owed: Vec<Item>,
}

impl From<Custody> for OnDisk {
    fn from(c: Custody) -> Self {
        Self {
            open: c.open,
            saved: c.saved.iter().map(|s| (s.world, s.id)).collect(),
            saved_keys: c.saved.iter().map(|s| s.world_key).collect(),
            owed: c.owed,
        }
    }
}

impl From<OnDisk> for Custody {
    fn from(d: OnDisk) -> Self {
        let keys = if d.saved_keys.len() == d.saved.len() {
            d.saved_keys
        } else {
            vec![None; d.saved.len()]
        };
        let saved = d.saved.into_iter().zip(keys);
        Self {
            open: d.open,
            saved: saved
                .map(|((world, id), world_key)| Saved {
                    world,
                    id,
                    world_key,
                })
                .collect(),
            owed: d.owed,
        }
    }
}

/// One unanswered request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Open {
    /// The world it is for (`StoreInfo::{world_id, server_id}`, its code).
    pub world: u64,
    #[serde(default)]
    pub server: u64,
    #[serde(default)]
    pub code: String,
    pub req: StoreReq,
    /// Unix seconds.
    #[serde(default)]
    pub since: u64,
    /// The keys the world and its server proved. `None`: asked before there were keys.
    #[serde(default)]
    pub world_key: Option<HostPublic>,
    #[serde(default)]
    pub server_key: Option<HostPublic>,
    /// It takes a parcel that can't be right only to be rid of it: see [`receive`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub discard: bool,
}

impl Open {
    /// The parcel it takes to throw away.
    fn discards(&self) -> Option<u64> {
        match self.req.op {
            StoreOp::Take { held, .. } if self.discard => Some(held),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskError {
    /// This world isn't kept on the server (or its disk is in trouble right now).
    NoStore,
    /// Too many requests without an answer.
    Busy,
    /// The bag no longer holds what was to be given, or there aren't enough coins.
    Changed,
    TooMuch,
    /// Whoever gets it would refuse it (`logic/plausible.rs`), so it stays here.
    Strange,
    /// We joined without a key, or this world has no room for another player.
    NoIdentity,
}

impl std::fmt::Display for AskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AskError::NoStore => "this server isn't keeping the world right now",
            AskError::Busy => "still waiting for the server's answer",
            AskError::Changed => "your bag changed; try again",
            AskError::TooMuch => "too much at once",
            AskError::Strange => "no other game would take that, so it stays with you",
            AskError::NoIdentity => "this server doesn't know you, so it can't keep that for you",
        })
    }
}

/// What the wire carries for `item`.
pub fn pack(item: &Item) -> Option<String> {
    serde_json::to_string(item).ok()
}

/// The items of our own `goods` (a journal's) that this game knows. What comes from others goes
/// through [`plausible::goods`].
pub fn unpack(goods: &Goods) -> Vec<Item> {
    goods
        .items
        .iter()
        .filter_map(|j| serde_json::from_str::<Item>(j).ok())
        .filter(|i| i.is_valid() && i.count > 0)
        .collect()
}

/// Whether another request to this world can be open (`None`: no), and which one goes for it.
///
/// With as many everywhere as there may be, one about a parcel elsewhere makes room: we send those
/// by ourselves, so servers that never answer could keep us from asking others. (Nothing was
/// handed over with it, and what it asked for comes without it, or stays where it is.)
fn room(c: &Character, here: &Here) -> Option<Option<usize>> {
    let open = &c.coop.custody.open;
    let mine = |o: &Open| here.is(o.world_key);
    if open.iter().filter(|o| mine(o)).count() >= MAX_OPEN {
        return None;
    }
    if open.len() < MAX_OPEN_ALL {
        return Some(None);
    }
    let idle = |o: &Open| {
        !mine(o)
            && matches!(o.req.op, StoreOp::Take { .. } | StoreOp::Move { .. })
            && o.req.give.is_empty()
    };
    open.iter().position(idle).map(Some)
}

/// Takes `give` (bag slots with the item each held) and `coins` out of the character into a new
/// open request `id`. Save, then send what it returns. On an error nothing has changed.
pub fn ask(
    c: &mut Character,
    here: &Here,
    code: &str,
    id: u64,
    give: &[(usize, Item)],
    coins: u32,
    op: StoreOp,
    now: u64,
) -> Result<StoreReq, AskError> {
    let keys = here.works().ok_or(AskError::NoStore)?;
    let spare = room(c, here).ok_or(AskError::Busy)?;
    let mut slots: Vec<usize> = give.iter().map(|(i, _)| *i).collect();
    slots.sort_unstable();
    slots.dedup();
    if coins > c.coins
        || slots.len() != give.len()
        || give.iter().any(|(i, it)| c.bag.get(*i) != Some(it))
    {
        return Err(AskError::Changed);
    }
    if give.iter().any(|(_, it)| !plausible::item(it)) {
        return Err(AskError::Strange);
    }
    let goods = Goods {
        items: give.iter().filter_map(|(_, it)| pack(it)).collect(),
        coins,
    };
    if goods.items.len() != give.len() || !goods.fits() || coins > MAX_COINS {
        return Err(AskError::TooMuch);
    }
    for (i, _) in give {
        c.bag.take(*i);
    }
    c.coins -= coins;
    if let Some(i) = spare {
        c.coop.custody.open.remove(i);
    }
    let req = StoreReq {
        id: id.max(1),
        give: goods,
        op,
    };
    c.coop.custody.open.push(Open {
        world: here.info.world_id,
        server: here.info.server_id,
        code: code.to_owned(),
        req: req.clone(),
        since: now,
        world_key: Some(keys.world),
        server_key: Some(keys.server),
        discard: false,
    });
    Ok(req)
}

/// Marks request `id`, just asked: the parcel it takes is thrown away when it comes. (In the
/// journal, because the parcel may come after a restart.)
pub fn discard(c: &mut Character, id: u64) {
    let open = &mut c.coop.custody.open;
    if let Some(o) = open.iter_mut().find(|o| o.req.id == id) {
        o.discard = true;
    }
}

/// On joining, before anything else: what was recorded for this world before there were keys
/// belongs to its key from now on. Such an entry names its world only by the number, and a request
/// by the code too: whoever shows them first gets it. It happens once. Returns whether anything
/// changed; save some time (until then it is only found again).
pub fn bind(c: &mut Character, here: &Here, code: &str) -> bool {
    let Some(keys) = here.proven else {
        return false;
    };
    let mut any = false;
    let custody = &mut c.coop.custody;
    for o in &mut custody.open {
        let named = o.world == here.info.world_id && (o.code.is_empty() || o.code == code);
        if o.world_key.is_none() && named {
            o.world_key = Some(keys.world);
            o.server_key = Some(keys.server);
            any = true;
        }
    }
    for s in &mut custody.saved {
        if s.world_key.is_none() && s.world == here.info.world_id {
            s.world_key = Some(keys.world);
            any = true;
        }
    }
    any
}

/// Requests this world has not answered, oldest first: send them again.
pub fn unanswered(c: &Character, here: &Here) -> Vec<StoreReq> {
    if here.works().is_none() {
        return Vec::new();
    }
    c.coop
        .custody
        .open
        .iter()
        .filter(|o| here.is(o.world_key))
        .map(|o| o.req.clone())
        .collect()
}

/// Requests for a world that is no more: its server (the same data folder) now has another one
/// under its code. What it held went with it, so the goods return here. (One of the requests may
/// have been carried out unheard before the world was deleted: a trade whose answer got lost, and
/// nobody there since. Then they exist twice; the other way they might be gone.) Returns how
/// many; save if any.
pub fn abandon_lost(c: &mut Character, here: &Here, code: &str) -> usize {
    let Some(keys) = here.works() else {
        return 0;
    };
    let (lost, open): (Vec<Open>, Vec<Open>) = std::mem::take(&mut c.coop.custody.open)
        .into_iter()
        .partition(|o| {
            let same_server = match o.server_key {
                Some(k) => k == keys.server,
                None => o.server != 0 && o.server == here.info.server_id,
            };
            // (An old request may name this very world by its number: not lost then.)
            let this =
                here.is(o.world_key) || o.world_key.is_none() && o.world == here.info.world_id;
            same_server && o.code == code && !this
        });
    c.coop.custody.open = open;
    for o in &lost {
        give_back(c, &o.req.give);
    }
    lost.len()
}

fn give_back(c: &mut Character, goods: &Goods) {
    c.coins = c.coins.saturating_add(goods.coins);
    c.coop.custody.owed.extend(unpack(goods));
    settle_owed(c);
}

/// Puts owed items into the bag as far as there is room. Returns whether anything moved.
pub fn settle_owed(c: &mut Character) -> bool {
    let mut moved = false;
    let mut left = Vec::new();
    for it in std::mem::take(&mut c.coop.custody.owed) {
        let count = it.count;
        match c.bag.add(it) {
            Ok(()) => moved = true,
            Err(rest) => {
                moved |= rest.count != count;
                left.push(rest);
            }
        }
    }
    c.coop.custody.owed = left;
    moved
}

/// The server's final word on request `id`. If refused, what was given is back in the character.
/// Returns the finished request (`None`: it was finished before, or it is another world's); save.
pub fn on_answer(c: &mut Character, here: &Here, id: u64, answer: &StoreAnswer) -> Option<Open> {
    let mine = |o: &Open| o.req.id == id && here.is(o.world_key);
    let i = c.coop.custody.open.iter().position(mine)?;
    let o = c.coop.custody.open.remove(i);
    if matches!(answer, StoreAnswer::Refused(_)) {
        give_back(c, &o.req.give);
    } else if let Some(parcel) = o.discards() {
        // (Its delivery has the parcel's number. We forget the request, so this remembers it.)
        note_saved(c, here, parcel);
    }
    Some(o)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fetch {
    Take(u64),
    /// Something is waiting, but the bag has no room for any of it.
    NoRoom,
    /// Nothing but parcels that can't be right: they stay where they are.
    Strange,
    Nothing,
}

/// The next parcel to fetch of those lying there for us, oldest first. One that needs no room (a
/// note without goods) never waits behind one that does. `behind`: a delivery already waits for
/// room, so nothing else that needs any is fetched.
pub fn next_parcel(c: &Character, here: &Here, parcels: &[Held], behind: bool) -> Fetch {
    let (mut no_room, mut strange) = (false, false);
    for h in parcels {
        let asked = c
            .coop
            .custody
            .open
            .iter()
            .filter(|o| here.is(o.world_key))
            .any(|o| matches!(o.req.op, StoreOp::Take { held, .. } if held == h.id));
        if asked {
            continue;
        }
        let Some(items) = plausible::goods(&h.goods) else {
            strange = true;
            continue;
        };
        let mut bag = c.bag.clone();
        if !items.is_empty() && (behind || items.into_iter().any(|it| bag.add(it).is_err())) {
            no_room = true;
            continue;
        }
        return Fetch::Take(h.id);
    }
    if no_room {
        Fetch::NoRoom
    } else if strange {
        Fetch::Strange
    } else {
        Fetch::Nothing
    }
}

/// A parcel lying there for `me` that can't be right, and who gets it back: else a stranger's could
/// fill the letter box for good. Each once (`tried`), so that two games can't play ball with it.
pub fn to_send_back(
    c: &Character,
    here: &Here,
    parcels: &[Held],
    me: PublicId,
    tried: &BTreeSet<u64>,
) -> Option<(u64, PublicId)> {
    room(c, here)?;
    parcels
        .iter()
        .find(|h| {
            !h.from.is_none()
                && h.from != me
                && !tried.contains(&h.id)
                && plausible::goods(&h.goods).is_none()
        })
        .map(|h| (h.id, h.from))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Receive {
    /// In the character now: save, then confirm.
    New(Vec<Item>),
    /// It was saved before (or there is nothing to save); the server didn't hear. Confirm (once the save is on the disk).
    Again,
    /// The bag has no room: nothing happened, the goods stay on the server.
    NoRoom,
    /// From a server that hasn't proven which world it is: nothing happened.
    Unproven,
    /// Something in it can't be right: nothing of it is taken, and it is not confirmed.
    Strange,
}

/// Goods arriving from the world we are in.
pub fn receive(c: &mut Character, here: &Here, d: &Delivery) -> Receive {
    if here.proven.is_none() {
        return Receive::Unproven;
    }
    if is_saved(c, here, d.id) {
        return Receive::Again;
    }
    let Some(items) = plausible::goods(&d.goods) else {
        // One we wanted to be rid of counts as saved, without its goods: like those it is then
        // confirmed until the server has heard it. (Or it would lie there for good, and 64 of them
        // leave no place for anything we buy or trade.)
        let mut open = c.coop.custody.open.iter();
        if open.any(|o| here.is(o.world_key) && o.discards() == Some(d.id)) {
            note_saved(c, here, d.id);
            return Receive::Again;
        }
        return Receive::Strange;
    };
    let mut bag = c.bag.clone();
    if items.iter().any(|it| bag.add(it.clone()).is_err()) {
        return Receive::NoRoom;
    }
    c.bag = bag;
    c.coins = c.coins.saturating_add(d.goods.coins);
    note_saved(c, here, d.id);
    Receive::New(items)
}

fn is_saved(c: &Character, here: &Here, id: u64) -> bool {
    let known = |s: &Saved| s.id == id && here.is(s.world_key);
    c.coop.custody.saved.iter().any(known)
}

/// Remembers that this save is done with a delivery.
fn note_saved(c: &mut Character, here: &Here, id: u64) {
    let Some(keys) = here.proven else {
        return;
    };
    if !is_saved(c, here, id) {
        c.coop.custody.saved.push(Saved {
            world: here.info.world_id,
            id,
            world_key: Some(keys.world),
        });
        trim_saved(&mut c.coop.custody.saved);
    }
}

/// Deliveries in the character whose save, and the word to the server that follows it, is still to
/// come. One save does for all of them, with a pause before the next: each waits for the disk, and
/// how many deliveries come, or come again, is up to the server.
#[derive(Debug, Default)]
pub struct Confirms {
    ids: BTreeSet<u64>,
    due: bool,
    /// No save before this (seconds into the session).
    from: f32,
}

impl Confirms {
    /// The shortest time between two saves.
    const EVERY: f32 = 0.25;

    pub fn add(&mut self, id: u64) {
        self.ids.insert(id);
        self.due = true;
    }

    /// The disk didn't take the last ones: once more.
    pub fn again(&mut self) {
        self.due = !self.ids.is_empty();
    }

    /// Whether to save now. Then [`Self::saved`], if it worked.
    pub fn start(&mut self, now: f32) -> bool {
        if !self.due || now < self.from {
            return false;
        }
        self.due = false;
        self.from = now + Self::EVERY;
        true
    }

    /// The deliveries to confirm.
    pub fn saved(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.ids).into_iter().collect()
    }
}

/// Keeps the list within its bounds: the oldest entry goes, of the newest entry's world if that
/// one has too many, else of the world with the most (so no server pushes out what another may
/// repeat).
fn trim_saved(saved: &mut Vec<Saved>) {
    let whose = |s: &Saved| (s.world_key, s.world_key.map_or(s.world, |_| 0));
    let Some(newest) = saved.last().map(whose) else {
        return;
    };
    let mut count = BTreeMap::new();
    for s in saved.iter() {
        *count.entry(whose(s)).or_insert(0usize) += 1;
    }
    let crowded = if count[&newest] > MAX_SAVED {
        Some(newest)
    } else if saved.len() > MAX_SAVED_ALL {
        count.into_iter().max_by_key(|(_, n)| *n).map(|(w, _)| w)
    } else {
        None
    };
    if let Some(w) = crowded
        && let Some(i) = saved.iter().position(|s| whose(s) == w)
    {
        saved.remove(i);
    }
}

/// Deliveries of this world in this save of which the server hasn't said that it forgot them:
/// confirm them again after joining.
pub fn unforgotten(c: &Character, here: &Here) -> Vec<u64> {
    let saved = &c.coop.custody.saved;
    saved
        .iter()
        .filter(|s| here.is(s.world_key))
        .map(|s| s.id)
        .collect()
}

/// The server will never send these again.
pub fn forget(c: &mut Character, here: &Here, ids: &[u64]) {
    c.coop
        .custody
        .saved
        .retain(|s| !here.is(s.world_key) || !ids.contains(&s.id));
}

#[cfg(test)]
mod tests;
