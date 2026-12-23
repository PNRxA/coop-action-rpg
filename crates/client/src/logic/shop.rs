//! The hub merchant: staples, rotating gear, selling, buy-back and cosmetics.
//!
//! Rotating stock is rolled from a seed of the **world code and the UTC day**, so friends in the
//! same world see the same stock without any network message. Each stock slot rolls an
//! equipment slot, a rank within that slot's item list, a rarity, a level offset and its affix
//! rolls; the concrete base item and item level then adapt to the viewer's level (players of the
//! same level see identical items; others see the same slots, rarities and rolls at their own
//! level). Every character can buy each rotating item once per day.

use coop_protocol::{EquipSlot, Rarity, Slot};

use super::account::Account;
use super::balance::{balance, percent};
use super::character::Character;
use super::cosmetics::{self, DyeSource};
use super::econ::SoldItem;
use super::items::{DefId, ITEM_DB, Item, ItemDef, item_def, roll_affixes};
use super::loot::{Rng, roll_rarity};

/// Seconds per shop day.
pub const DAY_SECS: u64 = 86_400;

pub fn day_number(unix_secs: u64) -> u32 {
    (unix_secs / DAY_SECS) as u32
}

/// The shop day on the shared clock: local Unix seconds corrected by `offset` (server clock
/// minus local clock, learned from `Welcome::server_time`; 0 when solo), so everyone in a
/// world rolls the same stock and bounties even with wrong local clocks.
pub fn shared_day(local_unix_secs: u64, offset: i64) -> u32 {
    day_number(local_unix_secs.saturating_add_signed(offset))
}

/// FNV-1a over the world code, mixed with the day and a salt.
pub fn world_seed(world: &str, day: u32, salt: u32) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in world
        .bytes()
        .chain(day.to_le_bytes())
        .chain(salt.to_le_bytes())
    {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h.max(1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShopError {
    NotEnoughCoins(u32),
    BagFull,
    SoldOut,
    NoItem,
    AlreadyOwned,
    NotForSale,
}

impl std::fmt::Display for ShopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShopError::NotEnoughCoins(n) => write!(f, "need {n} coins"),
            ShopError::BagFull => write!(f, "bag is full"),
            ShopError::SoldOut => write!(f, "sold out today"),
            ShopError::NoItem => write!(f, "nothing there"),
            ShopError::AlreadyOwned => write!(f, "already unlocked"),
            ShopError::NotForSale => write!(f, "not for sale"),
        }
    }
}

/// One rotating-stock slot: the viewer-independent rolls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockRoll {
    pub slot: EquipSlot,
    pub rank_per_mille: u32,
    pub rarity: Rarity,
    pub level_offset: i32,
    pub seed: u32,
}

/// The day's rotating rolls for `world` (identical for everyone in that world).
pub fn stock_rolls(world: &str, day: u32) -> Vec<StockRoll> {
    stock_rolls_n(world, day, 0)
}

/// [`stock_rolls`] plus `extra` slots (Haggling's back room): the extra slots come after the
/// shared ones, so everyone still sees the same first slots.
pub fn stock_rolls_n(world: &str, day: u32, extra: usize) -> Vec<StockRoll> {
    let b = balance();
    let mut rng = Rng::new(world_seed(world, day, 0x5409));
    (0..b.shop.gear_slots + extra)
        .map(|_| {
            let slot = EquipSlot::ALL[rng.below(EquipSlot::ALL.len() as u32) as usize];
            let rank_per_mille = rng.below(1000);
            let rarity = roll_rarity(&mut rng, b.shop.rarity_bonus_per_mille);
            let offs = &b.shop.level_offsets;
            let level_offset = offs[rng.below(offs.len().max(1) as u32) as usize % offs.len()];
            StockRoll {
                slot,
                rank_per_mille,
                rarity,
                level_offset,
                seed: rng.next_u32(),
            }
        })
        .collect()
}

/// Item level of the best drops there are (the Great Balance's).
const MAX_ITEM_LEVEL: i32 = 68;

/// Turns a roll into an item for a viewer of `level`.
pub fn materialise(roll: &StockRoll, level: u16) -> Item {
    let mut pool: Vec<&ItemDef> = ITEM_DB
        .iter()
        .filter(|d| {
            d.equip_slot() == Some(roll.slot) && d.level_req <= level + 1 && !d.is_starter()
        })
        .collect();
    if pool.is_empty() {
        pool = ITEM_DB
            .iter()
            .filter(|d| d.equip_slot() == Some(roll.slot) && !d.is_starter())
            .collect();
    }
    pool.sort_by_key(|d| (d.level_req, d.id));
    let def = pool[(roll.rank_per_mille as usize * pool.len() / 1000).min(pool.len() - 1)];
    let ilvl = (i32::from(level) + roll.level_offset)
        .max(i32::from(def.made_at(1)))
        .clamp(1, MAX_ITEM_LEVEL) as u16;
    let mut rng = Rng::new(roll.seed);
    let affixes = roll_affixes(roll.rarity, ilvl, |n| rng.below(n));
    Item {
        def: def.id,
        rarity: roll.rarity,
        ilvl,
        affixes,
        count: 1,
        upgrades: 0,
    }
}

/// The day's rotating gear for a viewer of `level`.
pub fn gear_stock(world: &str, day: u32, level: u16) -> Vec<Item> {
    stock_rolls(world, day)
        .iter()
        .map(|r| materialise(r, level))
        .collect()
}

/// The rotating gear `c` sees: at its Combat level, plus its Haggling extra slots.
pub fn gear_stock_for(c: &Character, world: &str, day: u32) -> Vec<Item> {
    let extra = c.bonuses().shop_slots.max(0) as usize;
    stock_rolls_n(world, day, extra)
        .iter()
        .map(|r| materialise(r, c.combat_level()))
        .collect()
}

/// What `c` pays for one `item` (Combat-level price, Haggling discount).
pub fn price_for(c: &Character, item: &Item) -> u32 {
    let p = balance().buy_price(item, c.combat_level());
    let d = c.bonuses().buy_discount_pct.clamp(0, 40) as u32;
    percent(p, 100 - d).max(1)
}

/// What the merchant pays `c` for `item` (Haggling bonus; always below the buy price, and at
/// most [`resale_cap`] per unit for things he sells or that are made from what he sells).
pub fn sell_price_for(c: &Character, item: &Item) -> u32 {
    let p = balance().sell_price(item);
    let p = percent(p, 100 + c.bonuses().sell_bonus_pct.clamp(0, 100) as u32);
    match resale_cap(c, item.def) {
        Some(cap) => p.min(cap.saturating_mul(u32::from(item.count.max(1)))),
        None => p,
    }
}

/// Is `def` something the merchant sells (staples and the kit stock at `level`)?
pub fn stocked(def: DefId, level: u16) -> bool {
    balance().shop.staples.contains(&def)
        || crate::logic::kit::drops::shop_stock(level).contains(&def)
}

/// The most the merchant pays `c` for one `def` he sells, or that can be made only from what
/// he sells: `resale_cap_pct` of the cheapest way for `c` to get one from him (his price, or
/// a recipe's inputs + coins over its best yield: a fine craft and the tree's extra). `None`
/// for everything else (loot, gathered goods he doesn't stock...).
pub fn resale_cap(c: &Character, def: DefId) -> Option<u32> {
    let level = c.combat_level();
    let unit = |d: DefId| stocked(d, level).then(|| price_for(c, &Item::new(d, 1)));
    let mut best = unit(def);
    for r in crate::logic::crafting::recipes() {
        if r.out.item != Some(def) {
            continue;
        }
        let cost = crate::logic::crafting::craft_cost(c, r);
        let mut coins = cost.coins;
        let mut all_bought = true;
        for (d, n) in &cost.items {
            match unit(*d) {
                Some(p) => coins += p * u32::from(*n),
                None => all_bought = false,
            }
        }
        if !all_bought {
            continue;
        }
        // Best case: one more from the tree, and for materials one more for a fine craft.
        let fine = item_def(def).is_some_and(|d| d.kind == super::items::ItemKind::Material);
        let yield_ = u32::from(r.out.count.unwrap_or(1).max(1)) + 1 + u32::from(fine);
        let per = coins / yield_;
        best = Some(best.map_or(per, |b| b.min(per)));
    }
    best.map(|b| b * balance().prices.resale_cap_pct.min(99) / 100)
}

/// Haggling XP for selling `item` for `earned` coins: nothing for what the merchant stocks
/// himself (flipping his own goods trains nothing), otherwise by the coins earned.
pub fn sale_xp(c: &Character, item: &Item, earned: u32, coins_per_xp: f32) -> u32 {
    if stocked(item.def, c.combat_level()) || bought_here(c, item) {
        return 0;
    }
    (earned as f32 / coins_per_xp.max(1.0)).round() as u32
}

/// How many purchases [`CharEcon::bought`](super::econ::CharEcon::bought) remembers.
pub const PURCHASES_KEPT: usize = 32;

/// Haggling XP for spending `spent` coins at the merchant (at least 1 for any purchase).
pub fn buy_xp(spent: u32, coins_per_xp: f32) -> u32 {
    ((spent as f32 / coins_per_xp.max(1.0)).round() as u32).max(1)
}

/// Remembers that `item` was bought for `xp` Haggling XP (selling it back owes that back).
pub fn record_purchase(c: &mut Character, item: Item, xp: u32) {
    c.econ.bought.insert(0, super::econ::Purchase { item, xp });
    c.econ.bought.truncate(PURCHASES_KEPT);
}

/// Remembers gear that came from another player: whoever got it from the merchant learned from
/// buying it, so selling it to him teaches nobody a second time.
pub fn record_from_player(c: &mut Character, item: &Item) {
    if item.def().is_some_and(|d| !d.stackable()) {
        record_purchase(c, item.clone(), 0);
    }
}

/// Same item as a remembered purchase (stack size aside)?
fn same_goods(a: &Item, b: &Item) -> bool {
    a.def == b.def
        && a.rarity == b.rarity
        && a.ilvl == b.ilvl
        && a.affixes == b.affixes
        && a.upgrades == b.upgrades
}

/// Was `item` (or part of its stack) bought from the merchant recently?
pub fn bought_here(c: &Character, item: &Item) -> bool {
    c.econ.bought.iter().any(|p| same_goods(&p.item, item))
}

/// Selling `item` back: the Haggling XP its purchase paid (for as many as are sold) is owed
/// back, and those purchases are forgotten. Returns the XP added to `haggle_debt`.
pub fn reclaim_purchase(c: &mut Character, item: &Item) -> u32 {
    let mut left = u32::from(item.count);
    let mut owed = 0;
    for p in &mut c.econ.bought {
        if left == 0 {
            break;
        }
        if !same_goods(&p.item, item) || p.item.count == 0 {
            continue;
        }
        let n = left.min(u32::from(p.item.count));
        let have = u32::from(p.item.count);
        // Round up: a part of a purchase never keeps a fraction of its XP.
        let xp = (p.xp * n).div_ceil(have).min(p.xp);
        owed += xp;
        p.xp -= xp;
        p.item.count -= n as u16;
        left -= n;
    }
    c.econ.bought.retain(|p| p.item.count > 0);
    c.econ.haggle_debt = c.econ.haggle_debt.saturating_add(owed);
    owed
}

/// Staples with their unit price for `c`.
pub fn staples_for(c: &Character) -> Vec<(Item, u32)> {
    staples(c.combat_level())
        .into_iter()
        .map(|(it, _)| {
            let p = price_for(c, &it);
            (it, p)
        })
        .collect()
}

/// Where a staple stands in the Buy list, top to bottom, with its heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelf {
    Tonics,
    Training,
    Rest,
}

impl Shelf {
    pub const ALL: [Shelf; 3] = [Shelf::Tonics, Shelf::Training, Shelf::Rest];

    pub fn of(def: DefId) -> Self {
        use super::items::{ItemKind, PotionEffect};
        match item_def(def) {
            // (Recipe notes are used up like a tonic, but aren't one.)
            Some(d) if matches!(d.kind, ItemKind::Potion(PotionEffect::Prof(_))) => Shelf::Rest,
            Some(d) if matches!(d.kind, ItemKind::Potion(_)) => Shelf::Tonics,
            Some(d) if d.is_starter() => Shelf::Training,
            _ => Shelf::Rest,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Shelf::Tonics => "Tonics - always in stock",
            Shelf::Training => "Training weapons - every kind",
            Shelf::Rest => "Materials and more",
        }
    }
}

/// Always-available staples with their unit price for a buyer of `level` (plus the kit items
/// in stock at that level: relics, Lorestones, movement unlocks).
pub fn staples(level: u16) -> Vec<(Item, u32)> {
    balance()
        .shop
        .staples
        .iter()
        .copied()
        .chain(crate::logic::kit::drops::shop_stock(level))
        .map(|d| {
            let it = Item::new(d, 1);
            let p = balance().buy_price(&it, level);
            (it, p)
        })
        .collect()
}

fn roll_day(c: &mut Character, day: u32) {
    if c.econ.shop_day != day {
        c.econ.shop_day = day;
        c.econ.shop_bought.clear();
    }
}

pub fn is_sold_out(c: &Character, day: u32, index: usize) -> bool {
    c.econ.shop_day == day && c.econ.shop_bought.contains(&(index as u8))
}

/// Buys rotating item `index`.
pub fn buy_gear(c: &mut Character, world: &str, day: u32, index: usize) -> Result<Item, ShopError> {
    let stock = gear_stock_for(c, world, day);
    let item = stock.get(index).cloned().ok_or(ShopError::NoItem)?;
    if is_sold_out(c, day, index) {
        return Err(ShopError::SoldOut);
    }
    let price = price_for(c, &item);
    if c.coins < price {
        return Err(ShopError::NotEnoughCoins(price));
    }
    if !c.bag.can_fit(&item) {
        return Err(ShopError::BagFull);
    }
    c.add_item(item.clone()).map_err(|_| ShopError::BagFull)?;
    c.coins -= price;
    roll_day(c, day);
    c.econ.shop_bought.push(index as u8);
    Ok(item)
}

/// Buys `count` of a staple.
pub fn buy_staple(c: &mut Character, def: u16, count: u16) -> Result<Item, ShopError> {
    if !balance().shop.staples.contains(&def)
        && !crate::logic::kit::drops::shop_stock(c.combat_level()).contains(&def)
    {
        return Err(ShopError::NotForSale);
    }
    // Relics and unlocks don't stack: one at a time.
    let max = super::items::item_def(def).map_or(1, |d| d.max_stack.max(1));
    let item = Item::new(def, count.clamp(1, max));
    let price = price_for(c, &Item::new(def, 1)) * u32::from(item.count);
    if c.coins < price {
        return Err(ShopError::NotEnoughCoins(price));
    }
    if !c.bag.can_fit(&item) {
        return Err(ShopError::BagFull);
    }
    c.add_item(item.clone()).map_err(|_| ShopError::BagFull)?;
    c.coins -= price;
    Ok(item)
}

/// Sells the whole stack in bag slot `i`; it goes to the front of the buy-back list.
pub fn sell(c: &mut Character, i: usize) -> Result<u32, ShopError> {
    sell_ex(c, i, 0)
}

/// [`sell`], remembering `xp` (the Haggling XP the sale paid) with the buy-back entry.
pub fn sell_ex(c: &mut Character, i: usize, xp: u32) -> Result<u32, ShopError> {
    let price = sell_price_for(c, c.bag.get(i).ok_or(ShopError::NoItem)?);
    let item = c.bag.take(i).ok_or(ShopError::NoItem)?;
    // Selling the merchant's own goods back undoes the purchase's Haggling XP.
    reclaim_purchase(c, &item);
    c.coins = c.coins.saturating_add(price);
    c.econ.buyback.insert(0, SoldItem { item, price, xp });
    c.econ.buyback.truncate(balance().prices.buyback_slots);
    Ok(price)
}

/// Buys back buy-back entry `i` for what the merchant paid.
pub fn buy_back(c: &mut Character, i: usize) -> Result<Item, ShopError> {
    let e = c.econ.buyback.get(i).ok_or(ShopError::NoItem)?;
    if c.coins < e.price {
        return Err(ShopError::NotEnoughCoins(e.price));
    }
    if !c.bag.can_fit(&e.item) {
        return Err(ShopError::BagFull);
    }
    let e = c.econ.buyback.remove(i);
    c.coins -= e.price;
    // Undoing a sale takes back the Haggling XP it paid (owed until earned again).
    c.econ.haggle_debt = c.econ.haggle_debt.saturating_add(e.xp);
    c.add_item(e.item.clone()).map_err(|_| ShopError::BagFull)?;
    // A sale that paid nothing (his own goods) comes back as his goods: selling it again
    // pays nothing either. A sale that paid XP pays it again (its debt evens that out).
    if e.xp == 0 {
        record_purchase(c, e.item.clone(), 0);
    }
    Ok(e.item)
}

/// Unlocks a shop dye for the whole account.
pub fn buy_dye(c: &mut Character, acct: &mut Account, id: &str) -> Result<u32, ShopError> {
    let d = cosmetics::dye(id).ok_or(ShopError::NoItem)?;
    let DyeSource::Shop(price) = d.source else {
        return Err(ShopError::NotForSale);
    };
    if acct.dyes.contains(d.id) {
        return Err(ShopError::AlreadyOwned);
    }
    if c.coins < price {
        return Err(ShopError::NotEnoughCoins(price));
    }
    c.coins -= price;
    acct.dyes.insert(d.id.to_owned());
    Ok(price)
}

/// Unlocks a gear look (appearance only) for the whole account.
pub fn buy_look(
    c: &mut Character,
    acct: &mut Account,
    slot: Slot,
    variant: u16,
) -> Result<u32, ShopError> {
    if !cosmetics::all_looks().contains(&(slot, variant)) {
        return Err(ShopError::NotForSale);
    }
    if c.owned_looks.contains(&(slot, variant)) || acct.looks.contains(&(slot, variant)) {
        return Err(ShopError::AlreadyOwned);
    }
    let price = cosmetics::look_price(slot, variant);
    if c.coins < price {
        return Err(ShopError::NotEnoughCoins(price));
    }
    c.coins -= price;
    acct.looks.insert((slot, variant));
    c.owned_looks.insert((slot, variant));
    acct.compendium.see_look(slot, variant);
    Ok(price)
}

#[cfg(test)]
mod tests {

    #[test]
    fn every_training_weapon_has_its_place_near_the_top() {
        let on = |shelf| {
            let of = staples(1).into_iter().map(|(it, _)| it.def);
            of.filter(|d| Shelf::of(*d) == shelf).collect::<Vec<_>>()
        };
        let sold = on(Shelf::Training);
        for d in ITEM_DB.iter().filter(|d| d.is_starter()) {
            assert!(sold.contains(&d.id), "{}", d.name);
        }
        // Few enough above them that they show without scrolling.
        let tonics = on(Shelf::Tonics);
        assert!((1..=4).contains(&tonics.len()), "{tonics:?}");
        assert!(!on(Shelf::Rest).is_empty());
    }

    #[test]
    fn every_weapon_class_can_be_trained_from_level_1() {
        // Weapons need Combat level, not their own skill: a level-1 character must be able to
        // get a weapon of every class (the merchant's staples or the starting short blade).
        use crate::logic::items::ItemKind;
        use crate::logic::stats::WeaponClass;
        let mut have: Vec<WeaponClass> = vec![WeaponClass::ShortBlade];
        for (it, _price) in staples(1) {
            let d = it.def().unwrap();
            if let ItemKind::Equip { class: Some(c), .. } = d.kind {
                assert_eq!(d.level_req, 1, "{} in stock at level 1", d.name);
                have.push(c);
            }
        }
        for c in WeaponClass::ALL {
            assert!(have.contains(&c), "no level-1 {c:?} to buy");
        }
        // Training weapons never show up as loot or rotating stock.
        let mut rng = crate::logic::loot::Rng::new(3);
        for _ in 0..2000 {
            let it = crate::logic::loot::roll_equipment(&mut rng, 1, Rarity::Common, 0);
            assert!(!it.def().unwrap().is_starter());
        }
    }

    use super::*;
    use crate::logic::items::{CRAWLER_SHELL, RED_TONIC};

    #[test]
    fn same_world_and_day_same_stock() {
        let a = gear_stock("friends", 20_000, 7);
        let b = gear_stock("friends", 20_000, 7);
        assert_eq!(a, b);
        assert_eq!(a.len(), balance().shop.gear_slots);
        assert_ne!(a, gear_stock("friends", 20_001, 7), "rotates daily");
        assert_ne!(a, gear_stock("strangers", 20_000, 7), "per world");
        // A friend of another level sees the same slots and rarities, at their level.
        let low = gear_stock("friends", 20_000, 2);
        for (x, y) in a.iter().zip(&low) {
            assert_eq!(x.rarity, y.rarity);
            assert_eq!(x.def().unwrap().equip_slot(), y.def().unwrap().equip_slot());
            assert!(y.level_req() <= 3);
        }
        assert_eq!(day_number(86_400 * 3 + 5), 3);
        // Two players either side of midnight by their own clocks agree on the server's day.
        let server = 86_400 * 10 + 60; // 00:01 on day 10 at the server
        let a_local = server - 120; // a's clock is 2 minutes slow (day 9)
        let b_local = server + 30;
        let (oa, ob) = (
            server as i64 - a_local as i64,
            server as i64 - b_local as i64,
        );
        assert_eq!(day_number(a_local), 9);
        assert_eq!(shared_day(a_local, oa), 10);
        assert_eq!(shared_day(b_local, ob), 10);
        assert_eq!(shared_day(5, -10), 0, "never underflows");
    }

    #[test]
    fn stock_is_level_appropriate() {
        for day in 0..30 {
            for lvl in [1u16, 5, 12, 25] {
                for it in gear_stock("w", day, lvl) {
                    assert!(it.level_req() <= lvl + 1, "{it:?} for {lvl}");
                    assert!(it.ilvl + 1 >= lvl, "ilvl near the viewer's level");
                }
            }
        }
    }

    #[test]
    fn buy_sell_buyback() {
        let mut c = Character::new("Ada");
        c.coins = 10_000;
        let it = buy_gear(&mut c, "w", 5, 0).unwrap();
        assert!(c.bag.iter().any(|(_, i)| *i == it));
        assert_eq!(buy_gear(&mut c, "w", 5, 0), Err(ShopError::SoldOut));
        assert!(buy_gear(&mut c, "w", 6, 0).is_ok(), "new day, new stock");
        let before = c.coins;
        buy_staple(&mut c, RED_TONIC, 3).unwrap();
        assert_eq!(
            before - c.coins,
            3 * balance().buy_price(&Item::new(RED_TONIC, 1), 1)
        );
        assert_eq!(buy_staple(&mut c, 101, 1), Err(ShopError::NotForSale));
        // Kit stock: relics come one at a time, at their data price.
        let mut k = Character::new("K");
        let xp = crate::logic::skills::skills().xp_for_level(5);
        for id in ["thornblade", "barkhide", "emberlore"] {
            k.skills.xp.insert(id.into(), xp);
        }
        k.coins = 10_000;
        let wick = crate::logic::kit::RELIC_ITEM_BASE
            + crate::logic::kit::kit()
                .relic_by_id("ember_wick")
                .unwrap()
                .num;
        let got = buy_staple(&mut k, wick, 5).unwrap();
        assert_eq!(got.count, 1);
        assert_eq!(
            10_000 - k.coins,
            crate::logic::balance::kit_shop_price(wick).unwrap()
        );
        // A relic not sold by the merchant can't be bought.
        let plume = crate::logic::kit::RELIC_ITEM_BASE
            + crate::logic::kit::kit()
                .relic_by_id("gale_plume")
                .unwrap()
                .num;
        assert_eq!(buy_staple(&mut k, plume, 1), Err(ShopError::NotForSale));

        c.add_item(Item::new(CRAWLER_SHELL, 4)).unwrap();
        let i = c.bag.find(CRAWLER_SHELL).unwrap();
        let coins = c.coins;
        let got = sell(&mut c, i).unwrap();
        assert_eq!(c.coins, coins + got);
        assert_eq!(c.bag.count_of(CRAWLER_SHELL), 0);
        assert_eq!(c.econ.buyback[0].item.count, 4);
        buy_back(&mut c, 0).unwrap();
        assert_eq!(c.bag.count_of(CRAWLER_SHELL), 4);
        assert_eq!(c.coins, coins, "buy-back costs what was paid");
        // Buy-back list is bounded.
        for _ in 0..10 {
            c.add_item(Item::new(101, 1)).unwrap();
            let i = c.bag.find(101).unwrap();
            sell(&mut c, i).unwrap();
        }
        assert_eq!(c.econ.buyback.len(), balance().prices.buyback_slots);
        c.coins = 0;
        assert!(matches!(
            buy_back(&mut c, 0),
            Err(ShopError::NotEnoughCoins(_))
        ));
    }

    #[test]
    fn haggling_changes_prices_and_stock() {
        let mut c = Character::new("H");
        let it = Item::new(RED_TONIC, 1);
        let full = price_for(&c, &it);
        // (Loot the merchant doesn't stock and can't be made from his goods: tonics are capped
        // by what brewing them from his stock costs.)
        let mut tonics = Item::new(951, 10);
        tonics.ilvl = 1;
        let sell = sell_price_for(&c, &tonics);
        let base = gear_stock_for(&c, "w", 3);
        assert_eq!(base, gear_stock("w", 3, 1));
        c.skills.xp.insert(
            "haggling".into(),
            crate::logic::skills::skills().xp_for_level(40),
        );
        c.skills.auto_spend("haggling");
        assert!(price_for(&c, &it) < full);
        assert!(sell_price_for(&c, &tonics) > sell);
        assert!(sell_price_for(&c, &it) < price_for(&c, &it));
        let more = gear_stock_for(&c, "w", 3);
        assert!(more.len() > base.len());
        assert_eq!(&more[..base.len()], &base[..], "shared slots stay the same");
    }

    #[test]
    fn cosmetics_unlock_account_wide() {
        let mut acct = Account::default();
        let mut c = Character::new("Ada");
        c.coins = 1_000;
        assert!(buy_dye(&mut c, &mut acct, "crimson").is_ok());
        assert_eq!(
            buy_dye(&mut c, &mut acct, "crimson"),
            Err(ShopError::AlreadyOwned)
        );
        assert_eq!(
            buy_dye(&mut c, &mut acct, "lantern_gold"),
            Err(ShopError::NotForSale)
        );
        assert!(!c.owns_look(Slot::Cape, 5));
        buy_look(&mut c, &mut acct, Slot::Cape, 5).unwrap();
        assert!(c.owns_look(Slot::Cape, 5));
        let mut other = Character::new("Bo");
        acct.sync_character(&mut other);
        assert!(other.owns_look(Slot::Cape, 5), "shared with alts");
        c.coins = 0;
        assert!(matches!(
            buy_look(&mut c, &mut acct, Slot::Weapon, 8),
            Err(ShopError::NotEnoughCoins(_))
        ));
    }
}
