//! The market and the friends' chest in a world's record (docs/MARKET.md). Like the rest of
//! `core.rs`: plain functions, everything checked before anything changes, and one file, so a
//! sale (the listing gone, the coins in the seller's till, the item on its way) is on the disk
//! whole or not at all.
//!
//! The server never looks into an item: what may be put up and what it is worth is the
//! client's to judge. Here are the limits, whose listing it is, and who gets what.

use std::collections::{BTreeMap, VecDeque};

use coop_protocol::market::{
    LISTING_SECS, MAX_CHEST_LINES, MAX_LINE_ITEMS, MAX_LISTINGS, MAX_LISTINGS_EACH, MAX_PRICE,
    MAX_SALES, chest,
};
use coop_protocol::store::MAX_GOODS_COINS;
use coop_protocol::{
    ChestAct, ChestLine, Goods, Held, MarketListing, MarketNews, MarketSale, MarketView, Place,
    PublicId, StoreRefusal,
};
use serde::{Deserialize, Serialize};

use super::core::{Applied, Core, MAX_PARCEL_BYTES, RECORD_BYTES, Who, bytes_of, text_bytes};

/// `Core::market`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Market {
    /// Oldest first.
    pub listings: Vec<MarketListing>,
    pub tills: BTreeMap<PublicId, Till>,
}

/// What a seller earned.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Till {
    /// Not collected yet, and from how many sales.
    pub coins: u32,
    pub sold: u32,
    /// Newest first.
    pub sales: VecDeque<MarketSale>,
}

/// Bytes of listings (everybody at the market is sent all of them), and of the sales written
/// down: history, so the oldest give way instead of taking room from goods.
pub const MAX_LISTING_BYTES: usize = 384 * 1024;
pub const MAX_SALE_BYTES: usize = 512 * 1024;
/// Bytes of the chest's log; its oldest lines give way too.
pub const MAX_CHEST_LOG_BYTES: usize = 256 * 1024;

/// What a listing takes in the file.
fn listing_bytes(item: &str, seller: &str) -> usize {
    text_bytes(item) + text_bytes(seller) + RECORD_BYTES
}

impl Market {
    /// Drops the oldest sales while they take too much room.
    fn trim_sales(&mut self) {
        let size = |s: &MarketSale| text_bytes(&s.item) + text_bytes(&s.buyer_name) + 80;
        let mut all: usize = self.tills.values().flat_map(|t| &t.sales).map(size).sum();
        while all > MAX_SALE_BYTES {
            let oldest = self
                .tills
                .values_mut()
                .filter(|t| !t.sales.is_empty())
                .min_by_key(|t| t.sales.back().map_or(0, |s| s.at));
            let Some(s) = oldest.and_then(|t| t.sales.pop_back()) else {
                return;
            };
            all -= size(&s);
        }
    }

    pub fn bytes(&self) -> usize {
        let size = |l: &MarketListing| listing_bytes(&l.item, &l.seller_name);
        self.listings.iter().map(size).sum()
    }

    /// Has something here that would be lost with the player.
    pub fn needs(&self, who: PublicId) -> bool {
        self.tills.get(&who).is_some_and(|t| t.coins > 0)
            || self.listings.iter().any(|l| l.seller == who)
    }

    fn mine(&self, who: Who, id: u64) -> Result<usize, StoreRefusal> {
        self.listings
            .iter()
            .position(|l| l.id == id && l.seller == who.player)
            .ok_or(StoreRefusal::Gone)
    }

    pub fn view(&self, who: PublicId) -> MarketView {
        let till = self.tills.get(&who).cloned().unwrap_or_default();
        MarketView {
            goods: self.listings.clone(),
            coins: till.coins,
            sold: till.sold,
            sales: till.sales.into(),
        }
    }

    pub fn news(&self, who: PublicId, sale: Option<MarketSale>) -> MarketNews {
        let till = self.tills.get(&who);
        MarketNews {
            sale,
            coins: till.map_or(0, |t| t.coins),
            sold: till.map_or(0, |t| t.sold),
        }
    }
}

fn price_ok(price: u32) -> Result<(), StoreRefusal> {
    if (1..=MAX_PRICE).contains(&price) {
        Ok(())
    } else {
        Err(StoreRefusal::Invalid)
    }
}

impl Core {
    pub(super) fn market_list(
        &mut self,
        who: Who,
        name: &str,
        give: Goods,
        price: u32,
        now: u64,
        done: &mut Applied,
    ) -> Result<(), StoreRefusal> {
        price_ok(price)?;
        let ([item], 0) = (&give.items[..], give.coins) else {
            return Err(StoreRefusal::Invalid);
        };
        // (It may have to come back one day: only to a player this world knows.)
        if !self.players.contains_key(&who.player) {
            return Err(StoreRefusal::Invalid);
        }
        let all = &self.market.listings;
        let new = listing_bytes(item, name);
        if all.len() >= MAX_LISTINGS
            || all.iter().filter(|l| l.seller == who.player).count() >= MAX_LISTINGS_EACH
            || self.market.bytes() + new > MAX_LISTING_BYTES
            || self.goods_bytes() + new > MAX_PARCEL_BYTES
        {
            return Err(StoreRefusal::Full);
        }
        self.market.listings.push(MarketListing {
            id: super::random_id(),
            item: item.clone(),
            price,
            seller: who.player,
            seller_name: name.to_owned(),
            at: now,
            until: now + LISTING_SECS,
        });
        done.market = true;
        Ok(())
    }

    pub(super) fn market_buy(
        &mut self,
        who: Who,
        name: &str,
        give: &Goods,
        listing: u64,
        now: u64,
        done: &mut Applied,
    ) -> Result<(), StoreRefusal> {
        if !give.items.is_empty() {
            return Err(StoreRefusal::Invalid);
        }
        self.can_deliver(who)?;
        let m = &mut self.market;
        let i = m
            .listings
            .iter()
            .position(|l| l.id == listing && l.price == give.coins)
            .ok_or(StoreRefusal::Gone)?;
        let seller = m.listings[i].seller;
        if seller == who.player {
            return Err(StoreRefusal::Invalid);
        }
        let had = m.tills.get(&seller).map_or(0, |t| t.coins);
        let coins = had.checked_add(give.coins).ok_or(StoreRefusal::Full)?;
        let till = m.tills.entry(seller).or_default();
        till.coins = coins;
        till.sold += 1;
        let l = m.listings.remove(i);
        let sale = MarketSale {
            item: l.item.clone(),
            price: l.price,
            buyer_name: name.to_owned(),
            at: now,
        };
        till.sales.push_front(sale.clone());
        till.sales.truncate(MAX_SALES);
        done.sold.push((seller, sale));
        m.trim_sales();
        self.market_out(who, l, "market/bought", now, done);
        Ok(())
    }

    pub(super) fn market_price(
        &mut self,
        who: Who,
        listing: u64,
        price: u32,
        done: &mut Applied,
    ) -> Result<(), StoreRefusal> {
        price_ok(price)?;
        let i = self.market.mine(who, listing)?;
        self.market.listings[i].price = price;
        done.market = true;
        Ok(())
    }

    pub(super) fn market_cancel(
        &mut self,
        who: Who,
        listing: u64,
        now: u64,
        done: &mut Applied,
    ) -> Result<(), StoreRefusal> {
        self.can_deliver(who)?;
        let i = self.market.mine(who, listing)?;
        let l = self.market.listings.remove(i);
        self.market_out(who, l, "market/back", now, done);
        Ok(())
    }

    pub(super) fn market_collect(
        &mut self,
        who: Who,
        now: u64,
        done: &mut Applied,
    ) -> Result<(), StoreRefusal> {
        self.can_deliver(who)?;
        let till = self.market.tills.get_mut(&who.player);
        let till = till.filter(|t| t.coins > 0).ok_or(StoreRefusal::Gone)?;
        // (What is more than a client takes at once waits for the next time they collect.)
        let coins = till.coins.min(MAX_GOODS_COINS);
        till.coins -= coins;
        let sold = till.sold;
        if till.coins == 0 {
            till.sold = 0;
        }
        let parcel = Held {
            id: super::random_id(),
            goods: Goods {
                items: Vec::new(),
                coins,
            },
            tag: "market/coins".into(),
            note: sold.to_string(),
            from: who.player,
            from_name: String::new(),
            at: now,
        };
        self.deliver(who, parcel, done);
        done.market = true;
        Ok(())
    }

    /// A listing's item on its way to `who` (for the buyer with its price as the note).
    fn market_out(&mut self, who: Who, l: MarketListing, tag: &str, now: u64, done: &mut Applied) {
        self.deliver(who, parcel(l, tag, now), done);
        done.market = true;
    }

    /// Listings whose time is up go to their owner's letter box, whatever lies there already.
    pub fn market_overdue(&mut self, now: u64) -> Applied {
        let mut done = Applied::default();
        let all = std::mem::take(&mut self.market.listings);
        let (over, kept): (Vec<_>, Vec<_>) = all.into_iter().partition(|l| l.until <= now);
        self.market.listings = kept;
        for l in over {
            let to = Place::Player(l.seller);
            self.put_back(&to, parcel(l, "market/expired", now));
            done.places.push(to);
            done.changed = true;
            done.market = true;
        }
        done
    }

    /// Writes down what somebody did at the chest, if `place` is the chest or it is a gift.
    pub(super) fn chest_note(
        &mut self,
        who: Who,
        name: &str,
        place: &Place,
        act: ChestAct,
        goods: &Goods,
        now: u64,
        done: &mut Applied,
    ) {
        let (act, goods, to) = match place {
            p if *p == chest() => {
                let mut g = goods.clone();
                g.items.truncate(MAX_LINE_ITEMS);
                (act, g, String::new())
            }
            Place::Player(p) if act == ChestAct::Put && *p != who.player => {
                let to = self.players.get(p).map(|p| p.name.clone());
                (ChestAct::Gift, Goods::default(), to.unwrap_or_default())
            }
            _ => return,
        };
        self.chest_log.push_front(ChestLine {
            at: now,
            who: who.player,
            name: name.to_owned(),
            act,
            goods,
            to,
        });
        self.chest_log.truncate(MAX_CHEST_LINES);
        let mut left = MAX_CHEST_LOG_BYTES;
        let fit = self.chest_log.iter().take_while(|l| {
            let size = bytes_of(&l.goods) + text_bytes(&l.name) + text_bytes(&l.to);
            let fits = size <= left;
            left = left.saturating_sub(size);
            fits
        });
        let fit = fit.count();
        self.chest_log.truncate(fit);
        done.chest = true;
    }
}

fn parcel(l: MarketListing, tag: &str, now: u64) -> Held {
    Held {
        id: super::random_id(),
        goods: Goods {
            items: vec![l.item],
            coins: 0,
        },
        tag: tag.into(),
        note: l.price.to_string(),
        from: l.seller,
        from_name: l.seller_name,
        at: now,
    }
}
