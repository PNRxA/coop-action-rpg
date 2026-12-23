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
//! | forgotten by the server | [`forget`] | saves some time |
//!
//! Goods and the record of them are in one file, the character's save, which is replaced whole.
//! So whenever this side dies, its save tells which side has the goods; the server's half of the
//! bargain is that it carries out a request once and repeats a delivery until it is confirmed.

use std::collections::BTreeSet;

use coop_protocol::{Delivery, Goods, Held, PublicId, StoreAnswer, StoreInfo, StoreOp, StoreReq};
use serde::{Deserialize, Serialize};

use super::character::Character;
use super::items::Item;
use super::plausible::{self, MAX_COINS};

/// What the server calls the goods of a trade (`Delivery::tag`).
pub const TRADE_TAG: &str = "trade";
/// Requests open at once. (Far fewer than the answers a server remembers.)
pub const MAX_OPEN: usize = 16;
/// Delivery ids remembered in case the server repeats one. It normally tells when it won't.
const MAX_SAVED: usize = 256;

/// Goods between this character and the worlds that hold some for it (`CoopSave::custody`, a
/// defaulted field added with protocol v22).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custody {
    /// Requests without an answer, oldest first, with what was given along.
    pub open: Vec<Open>,
    /// Deliveries in this save, as (world id, delivery id), that the server may still repeat.
    pub saved: Vec<(u64, u64)>,
    /// Items that came back while the bag was full. They go in when there is room.
    pub owed: Vec<Item>,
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

/// Takes `give` (bag slots with the item each held) and `coins` out of the character into a new
/// open request `id`. Save, then send what it returns. On an error nothing has changed.
pub fn ask(
    c: &mut Character,
    world: &StoreInfo,
    code: &str,
    id: u64,
    give: &[(usize, Item)],
    coins: u32,
    op: StoreOp,
    now: u64,
) -> Result<StoreReq, AskError> {
    if !world.works() {
        return Err(AskError::NoStore);
    }
    if c.coop.custody.open.len() >= MAX_OPEN {
        return Err(AskError::Busy);
    }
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
    let req = StoreReq {
        id: id.max(1),
        give: goods,
        op,
    };
    c.coop.custody.open.push(Open {
        world: world.world_id,
        server: world.server_id,
        code: code.to_owned(),
        req: req.clone(),
        since: now,
    });
    Ok(req)
}

/// Requests this world has not answered, oldest first: send them again.
pub fn unanswered(c: &Character, world: &StoreInfo) -> Vec<StoreReq> {
    if !world.works() {
        return Vec::new();
    }
    c.coop
        .custody
        .open
        .iter()
        .filter(|o| o.world == world.world_id)
        .map(|o| o.req.clone())
        .collect()
}

/// Requests for a world that is no more: its server (the same data folder) now has another one
/// under its code. What it held went with it, so the goods return here. (One of the requests may
/// have been carried out unheard before the world was deleted: a trade whose answer got lost, and
/// nobody there since. Then they exist twice; the other way they might be gone.) Returns how
/// many; save if any.
pub fn abandon_lost(c: &mut Character, world: &StoreInfo, code: &str) -> usize {
    if !world.works() {
        return 0;
    }
    let (lost, open): (Vec<Open>, Vec<Open>) = std::mem::take(&mut c.coop.custody.open)
        .into_iter()
        .partition(|o| {
            o.server != 0
                && o.server == world.server_id
                && o.code == code
                && o.world != world.world_id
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
/// Returns the finished request (`None`: it was finished before); save.
pub fn on_answer(c: &mut Character, id: u64, answer: &StoreAnswer) -> Option<Open> {
    let i = c.coop.custody.open.iter().position(|o| o.req.id == id)?;
    let o = c.coop.custody.open.remove(i);
    if matches!(answer, StoreAnswer::Refused(_)) {
        give_back(c, &o.req.give);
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
pub fn next_parcel(c: &Character, parcels: &[Held], behind: bool) -> Fetch {
    let (mut no_room, mut strange) = (false, false);
    for h in parcels {
        let asked = c
            .coop
            .custody
            .open
            .iter()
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
    parcels: &[Held],
    me: PublicId,
    tried: &BTreeSet<u64>,
) -> Option<(u64, PublicId)> {
    if c.coop.custody.open.len() >= MAX_OPEN {
        return None;
    }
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
    /// It was saved before; the server didn't hear. Confirm (once the save is on the disk).
    Again,
    /// The bag has no room: nothing happened, the goods stay on the server.
    NoRoom,
    /// Something in it can't be right: nothing of it is taken, and it is not confirmed.
    Strange,
}

/// Goods arriving from world `world`.
pub fn receive(c: &mut Character, world: u64, d: &Delivery) -> Receive {
    if c.coop.custody.saved.contains(&(world, d.id)) {
        return Receive::Again;
    }
    let Some(items) = plausible::goods(&d.goods) else {
        return Receive::Strange;
    };
    let mut bag = c.bag.clone();
    if items.iter().any(|it| bag.add(it.clone()).is_err()) {
        return Receive::NoRoom;
    }
    c.bag = bag;
    c.coins = c.coins.saturating_add(d.goods.coins);
    let saved = &mut c.coop.custody.saved;
    saved.push((world, d.id));
    if saved.len() > MAX_SAVED {
        saved.remove(0);
    }
    Receive::New(items)
}

/// Deliveries of world `world` in this save of which the server hasn't said that it forgot them:
/// confirm them again after joining.
pub fn unforgotten(c: &Character, world: u64) -> Vec<u64> {
    let saved = &c.coop.custody.saved;
    saved
        .iter()
        .filter(|(w, _)| *w == world)
        .map(|(_, id)| *id)
        .collect()
}

/// The server will never send these again.
pub fn forget(c: &mut Character, world: u64, ids: &[u64]) {
    c.coop
        .custody
        .saved
        .retain(|(w, id)| *w != world || !ids.contains(id));
}

#[cfg(test)]
mod tests;
