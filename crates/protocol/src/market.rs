//! The market of a world its server keeps, and the friends' chest (protocol v22,
//! docs/MARKET.md). Everything that moves goods is a [`crate::StoreOp`] with the promises of
//! `store.rs`; here is what the players are shown.

use serde::{Deserialize, Serialize};

use crate::store::{Goods, Place, PublicId};

/// Listings one player may have in a world, and all of them together.
pub const MAX_LISTINGS_EACH: usize = 12;
pub const MAX_LISTINGS: usize = 400;
/// Highest price of a listing.
pub const MAX_PRICE: u32 = 500_000;
/// A listing goes back to its owner after this long (seconds).
pub const LISTING_SECS: u64 = 30 * 86_400;
/// Sales a seller's record keeps.
pub const MAX_SALES: usize = 30;
/// Lines of the chest's log, and items named in one of them.
pub const MAX_CHEST_LINES: usize = 60;
pub const MAX_LINE_ITEMS: usize = 4;

/// The friends' chest: a container everyone in the world may put into and take from.
pub fn chest() -> Place {
    Place::Shared("chest".into())
}

/// Something on offer.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MarketListing {
    /// Unique in the world.
    pub id: u64,
    /// Client-side item JSON.
    pub item: String,
    pub price: u32,
    pub seller: PublicId,
    pub seller_name: String,
    /// Put up, and until when it stays (Unix seconds).
    pub at: u64,
    pub until: u64,
}

/// Something that was sold.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MarketSale {
    pub item: String,
    pub price: u32,
    pub buyer_name: String,
    pub at: u64,
}

/// The market as one player sees it (`ServerMsg::Market`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MarketView {
    /// Everything on offer, their own included, oldest first.
    pub goods: Vec<MarketListing>,
    /// Coins waiting for them, from how many sales.
    pub coins: u32,
    pub sold: u32,
    /// What they sold, newest first (those paid out long ago too, as far as it is kept).
    pub sales: Vec<MarketSale>,
}

/// `ServerMsg::MarketNews`, to the seller alone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MarketNews {
    /// What was sold just now; `None`: they just joined.
    pub sale: Option<MarketSale>,
    /// Coins waiting for them, from how many sales.
    pub coins: u32,
    pub sold: u32,
}

/// Append only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChestAct {
    Put,
    Took,
    /// Left for one player ([`ChestLine::to`]). What it was is between the two.
    Gift,
}

/// One line of the chest's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChestLine {
    pub at: u64,
    pub who: PublicId,
    pub name: String,
    pub act: ChestAct,
    /// (At most [`MAX_LINE_ITEMS`] of the items.)
    pub goods: Goods,
    /// Whom a gift is for.
    pub to: String,
}
