//! Tests of the market rules: every sale survives a client stopped at any moment, and the
//! filters, prices and limits do what the screen says.

use std::collections::{BTreeMap, VecDeque};

use super::*;
use crate::logic::items::{COPPER_ORE, HEARTY_DRAUGHT, IRON_ORE, RED_TONIC};
use crate::logic::loot::Rng;

fn good(id: u64, item: Item, price: u32) -> Good {
    Good {
        id,
        seller: 1,
        from: 1,
        price,
        item,
    }
}

fn gear(def: DefId, ilvl: u16, rarity: Rarity) -> Item {
    Item {
        ilvl,
        rarity,
        ..Item::new(def, 1)
    }
}

// ---- A small world: clients, their saves, and a relay that may cut anyone off ----

/// One client. `disk` is what a restart loads; it is written before anything is sent, exactly
/// like the game does.
#[derive(Clone)]
struct Client {
    name: &'static str,
    c: Character,
    disk: Character,
    online: bool,
    shelves: Shelves,
}

struct World {
    at: Vec<Client>,
    /// Messages on their way to each client, with who sent them.
    to: Vec<VecDeque<(usize, MarketMsg)>>,
    /// Steps (a delivery handled) so far.
    steps: usize,
    /// Stop client `.0` at step `.1`; `.2`: after it saved, before it sent anything.
    kill: Option<(usize, usize, bool)>,
    killed: bool,
    next: u64,
}

const NOW: u64 = 1000;

impl World {
    fn new(chars: Vec<(&'static str, Character)>) -> Self {
        let n = chars.len();
        let at = chars
            .into_iter()
            .enumerate()
            .map(|(i, (name, mut c))| {
                c.coop.market.uid = 100 + i as u64;
                Client {
                    name,
                    disk: c.clone(),
                    c,
                    online: true,
                    shelves: Shelves::default(),
                }
            })
            .collect();
        let mut w = Self {
            at,
            to: vec![VecDeque::new(); n],
            steps: 0,
            kill: None,
            killed: false,
            next: 5000,
        };
        for i in 0..n {
            w.join(i);
        }
        w
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn cast(&mut self, from: usize, msg: &MarketMsg) {
        for i in 0..self.at.len() {
            if i != from && self.at[i].online {
                self.to[i].push_back((from, msg.clone()));
            }
        }
    }

    fn send(&mut self, from: usize, to: usize, msg: MarketMsg) {
        if self.at[to].online {
            self.to[to].push_back((from, msg));
        }
    }

    /// What a client does when it joins: its shelf to everyone, please answer.
    fn join(&mut self, i: usize) {
        let m = self.at[i].c.coop.market.shelf(true);
        self.cast(i, &m);
    }

    /// The five-second round: whatever waits for an answer is said again.
    fn round(&mut self) {
        for i in 0..self.at.len() {
            if !self.at[i].online {
                continue;
            }
            for (uid, msg) in resend(&self.at[i].c.coop.market) {
                if let Some(p) = self.at[i].shelves.player(uid) {
                    self.send(i, p as usize, msg);
                }
            }
        }
    }

    fn save(&mut self, i: usize) {
        self.at[i].disk = self.at[i].c.clone();
    }

    /// The process dies: memory and whatever was on its way to it are gone. What it had sent
    /// before is with the relay and still arrives.
    fn crash(&mut self, i: usize) {
        self.at[i].online = false;
        self.at[i].c = self.at[i].disk.clone();
        self.at[i].shelves.clear();
        self.to[i].clear();
        for o in &mut self.at {
            o.shelves.retain(|p| p as usize != i);
        }
    }

    fn back(&mut self, i: usize) {
        // Through the real save format.
        let json = self.at[i].disk.to_json();
        self.at[i].c = Character::from_json(&json).unwrap();
        self.at[i].online = true;
        self.join(i);
    }

    /// Whether client `i` is to die now, at this point of its step.
    fn dies(&mut self, i: usize, after_save: bool) -> bool {
        if self.killed || self.kill != Some((i, self.steps, after_save)) {
            return false;
        }
        self.killed = true;
        self.crash(i);
        true
    }

    /// Client `i` handles its next message, as `nodes/game/market.rs` does.
    fn deliver(&mut self, i: usize) {
        let Some((from, msg)) = self.to[i].pop_front() else {
            return;
        };
        self.steps += 1;
        let me = self.at[i].c.coop.market.uid;
        let mut out: Option<MarketMsg> = None;
        let mut shelf = false;
        match msg {
            MarketMsg::Shelf { seller, goods, ask } => {
                self.at[i].shelves.set(from as u32, seller, &goods);
                if ask {
                    out = Some(self.at[i].c.coop.market.shelf(false));
                }
            }
            MarketMsg::Buy {
                seller,
                buyer,
                listing,
                price,
                nonce,
            } if seller == me => {
                let (answer, sold) =
                    on_buy(&mut self.at[i].c, buyer, "x", listing, price, nonce, NOW);
                shelf = sold.is_some();
                out = Some(answer);
            }
            MarketMsg::Sold { buyer, nonce } if buyer == me => {
                on_sold(&mut self.at[i].c, nonce, NOW);
                let seller = self.at[i].shelves.uid(from as u32);
                out = Some(MarketMsg::Got { seller, nonce });
            }
            MarketMsg::Refused { buyer, nonce } if buyer == me => {
                on_refused(&mut self.at[i].c, nonce);
            }
            MarketMsg::Got { seller, nonce } if seller == me => {
                let buyer = self.at[i].shelves.uid(from as u32);
                on_got(&mut self.at[i].c, buyer, nonce);
            }
            _ => {}
        }
        if self.dies(i, false) {
            return;
        }
        self.save(i);
        if self.dies(i, true) {
            return;
        }
        if let Some(m) = out {
            self.send(i, from, m);
        }
        if shelf {
            let m = self.at[i].c.coop.market.shelf(false);
            self.cast(i, &m);
        }
    }

    /// Delivers until nothing is on its way, picking whose turn it is with `rng`.
    fn settle(&mut self, rng: &mut Rng) {
        for _ in 0..500 {
            let busy: Vec<usize> = (0..self.at.len())
                .filter(|i| !self.to[*i].is_empty())
                .collect();
            if busy.is_empty() {
                return;
            }
            self.deliver(busy[rng.below(busy.len() as u32) as usize]);
        }
        panic!("messages never end");
    }

    /// Everyone comes back and is given time.
    fn everyone_settles(&mut self, rng: &mut Rng) {
        for i in 0..self.at.len() {
            if !self.at[i].online {
                self.back(i);
            }
        }
        self.settle(rng);
        for _ in 0..3 {
            self.round();
            self.settle(rng);
        }
    }

    fn click_buy(&mut self, i: usize, listing: u64) -> Result<(), MarketError> {
        let g = self.at[i]
            .shelves
            .good(listing)
            .cloned()
            .ok_or(MarketError::Gone)?;
        let nonce = self.id();
        let msg = buy(&mut self.at[i].c, &g, "s", nonce, NOW)?;
        self.save(i);
        self.send(i, g.from as usize, msg);
        Ok(())
    }

    /// Everything there is, wherever it is: coins and items by kind. A sale not yet
    /// acknowledged is the buyer's price aside and the seller's coins at once, so this only
    /// adds up when nothing is pending.
    fn total(&self) -> (u32, BTreeMap<DefId, u32>) {
        let mut coins = 0;
        let mut items: BTreeMap<DefId, u32> = BTreeMap::new();
        for a in &self.at {
            let m = &a.c.coop.market;
            coins += a.c.coins + m.coins_aside();
            a.c.bag
                .iter()
                .map(|(_, it)| it)
                .chain(m.listings.iter().map(|l| &l.item))
                .chain(&m.parcels)
                .for_each(|it| *items.entry(it.def).or_default() += u32::from(it.count));
        }
        (coins, items)
    }

    fn nothing_pending(&self) -> bool {
        self.at.iter().all(|a| {
            let m = &a.c.coop.market;
            m.buying.is_empty() && m.sales.iter().all(|s| s.settled) && a.disk == a.c
        })
    }
}

fn person(coins: u32, items: &[Item]) -> Character {
    let mut c = Character::new("Wanderer");
    c.bag = Default::default();
    c.coins = coins;
    for it in items {
        c.bag.add(it.clone()).unwrap();
    }
    c
}

/// Ann sells iron; Bea and Cat, who share a name, both want it at once.
fn two_buyers() -> (World, u64) {
    let mut w = World::new(vec![
        ("Ann", person(10, &[Item::new(IRON_ORE, 9)])),
        ("Bea", person(500, &[])),
        ("Cat", person(700, &[])),
    ]);
    let mut rng = Rng::new(1);
    w.settle(&mut rng);
    let id = w.id();
    list(&mut w.at[0].c, 0, 5, 120, id, NOW).unwrap();
    w.save(0);
    let m = w.at[0].c.coop.market.shelf(false);
    w.cast(0, &m);
    w.settle(&mut rng);
    w.steps = 0;
    (w, id)
}

/// Stops every client at every step of a sale, before and after its save, in many orders of
/// delivery, with a second buyer and a seller who takes the thing back in between: always
/// exactly one owner, the price paid once, everyone else has their coins back.
#[test]
fn a_client_stopped_at_any_step_never_duplicates_or_loses_anything() {
    let mut ends = BTreeMap::new();
    let mut late_kills = 0;
    let mut most_steps = 0;
    for seed in 1..=25u32 {
        for victim in 0..3 {
            for kill_at in 0..16 {
                for after_save in [false, true] {
                    for unlist_at in [None, Some(0), Some(2)] {
                        let (mut w, id) = two_buyers();
                        let before = w.total();
                        let mut rng = Rng::new(seed * 7919);
                        w.kill = Some((victim, kill_at, after_save));
                        w.click_buy(1, id).unwrap();
                        w.click_buy(2, id).unwrap();
                        if kill_at == 0 {
                            // Right after the click: saved, perhaps not even sent.
                            if after_save && victim > 0 {
                                w.to[0].retain(|(from, _)| *from != victim);
                            }
                            w.killed = true;
                            w.crash(victim);
                        }
                        for step in 0..500 {
                            if unlist_at == Some(step)
                                && w.at[0].online
                                && unlist(&mut w.at[0].c, id).is_ok()
                            {
                                w.save(0);
                                let m = w.at[0].c.coop.market.shelf(false);
                                w.cast(0, &m);
                            }
                            let busy: Vec<usize> =
                                (0..3).filter(|i| !w.to[*i].is_empty()).collect();
                            if busy.is_empty() {
                                break;
                            }
                            w.deliver(busy[rng.below(busy.len() as u32) as usize]);
                        }
                        most_steps = most_steps.max(w.steps);
                        late_kills += usize::from(w.killed && kill_at > 0);
                        w.everyone_settles(&mut rng);
                        let ctx = format!(
                            "seed {seed}: {} stopped at {kill_at} (saved {after_save}), \
                             taken back at {unlist_at:?}",
                            w.at[victim].name
                        );
                        assert!(w.nothing_pending(), "{ctx}: something is left open");
                        assert_eq!(w.total(), before, "{ctx}");
                        let iron = |i: usize, w: &World| w.at[i].c.bag.count_of(IRON_ORE);
                        let listed = w.at[0].c.coop.market.listing(id).is_some();
                        let end = match (iron(1, &w), iron(2, &w)) {
                            (5, 0) => "bea",
                            (0, 5) => "cat",
                            (0, 0) if listed => "still on offer",
                            (0, 0) => "taken back",
                            other => panic!("{ctx}: {other:?}"),
                        };
                        let coins: Vec<u32> = w.at.iter().map(|a| a.c.coins).collect();
                        let want = match end {
                            "bea" => vec![130, 380, 700],
                            "cat" => vec![130, 500, 580],
                            _ => vec![10, 500, 700],
                        };
                        assert_eq!(coins, want, "{ctx}: {end}");
                        *ends.entry(end).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    assert!(ends.len() >= 3, "every ending happens: {ends:?}");
    assert!(late_kills > 800, "{late_kills} clients stopped mid-way");
    assert!(
        most_steps < 16,
        "the stops don't reach every step ({most_steps})"
    );
}

/// Long random days at the market: people list, take back, change prices, buy each other's
/// goods, drop out at any moment (saved or not, sent or not) and come back later. Whenever all
/// are back and have settled, nothing was minted and nothing is missing.
#[test]
fn random_days_with_crashes_conserve_everything() {
    let mut sales = 0;
    let mut crashes = 0;
    for seed in 1..=150u32 {
        let mut rng = Rng::new(seed.wrapping_mul(2_654_435_761));
        let goods = [
            Item::new(IRON_ORE, 40),
            Item::new(COPPER_ORE, 60),
            Item::new(RED_TONIC, 9),
            gear(101, 7, Rarity::Rare),
            gear(203, 12, Rarity::Epic),
        ];
        let mut w = World::new(
            ["Ann", "Bea", "Cat", "Dee"]
                .into_iter()
                .map(|n| (n, person(400, &goods)))
                .collect(),
        );
        w.settle(&mut rng);
        let before = w.total();
        for _ in 0..160 {
            let i = rng.below(4) as usize;
            if !w.at[i].online {
                if rng.below(3) == 0 {
                    w.back(i);
                }
                continue;
            }
            match rng.below(12) {
                0 | 1 => {
                    let slots: Vec<usize> = w.at[i].c.bag.iter().map(|(s, _)| s).collect();
                    if slots.is_empty() {
                        continue;
                    }
                    let slot = slots[rng.below(slots.len() as u32) as usize];
                    let id = w.id();
                    let n = 1 + rng.below(12) as u16;
                    if list(&mut w.at[i].c, slot, n, 1 + rng.below(90), id, NOW).is_ok() {
                        w.save(i);
                        let m = w.at[i].c.coop.market.shelf(false);
                        w.cast(i, &m);
                    }
                }
                2 => {
                    let Some(id) = w.at[i].c.coop.market.listings.first().map(|l| l.id) else {
                        continue;
                    };
                    let new = w.id();
                    if rng.below(2) == 0 {
                        let _ = unlist(&mut w.at[i].c, id);
                    } else {
                        reprice(&mut w.at[i].c, id, new, 1 + rng.below(90)).unwrap();
                    }
                    w.save(i);
                    let m = w.at[i].c.coop.market.shelf(false);
                    w.cast(i, &m);
                }
                3..=5 => {
                    let ids: Vec<u64> = w.at[i].shelves.goods().map(|g| g.id).collect();
                    if !ids.is_empty() {
                        let _ = w.click_buy(i, ids[rng.below(ids.len() as u32) as usize]);
                    }
                }
                6 => {
                    crashes += 1;
                    w.crash(i);
                }
                7 => {
                    // Stopped in the middle of handling its next message.
                    w.killed = false;
                    w.kill = Some((i, w.steps + 1, rng.below(2) == 0));
                    w.deliver(i);
                    crashes += usize::from(w.killed);
                    w.kill = None;
                }
                8 => w.round(),
                _ => {
                    for _ in 0..3 {
                        w.deliver(i);
                    }
                }
            }
        }
        w.everyone_settles(&mut rng);
        assert!(w.nothing_pending(), "seed {seed}");
        assert_eq!(w.total(), before, "seed {seed}");
        sales +=
            w.at.iter()
                .map(|a| a.c.coop.market.sales.len())
                .sum::<usize>();
    }
    assert!(
        sales > 300 && crashes > 500,
        "{sales} sales, {crashes} crashes"
    );
}

/// A `Buy` said twice buys once; a late copy after a refusal can't buy either.
#[test]
fn repeated_and_late_messages_do_nothing_twice() {
    let mut a = person(0, &[Item::new(IRON_ORE, 3)]);
    list(&mut a, 0, 3, 50, 77, 1).unwrap();
    let (m, sale) = on_buy(&mut a, 9, "Bea", 77, 50, 1, 2);
    assert_eq!(m, MarketMsg::Sold { buyer: 9, nonce: 1 });
    assert_eq!(sale.unwrap().price, 50);
    let (m, sale) = on_buy(&mut a, 9, "Bea", 77, 50, 1, 2);
    assert_eq!(m, MarketMsg::Sold { buyer: 9, nonce: 1 });
    assert!(sale.is_none());
    assert_eq!(a.coins, 50, "paid once");
    // Another buyer with the same nonce is another sale.
    let (m, _) = on_buy(&mut a, 8, "Bea", 77, 50, 1, 2);
    assert_eq!(m, MarketMsg::Refused { buyer: 8, nonce: 1 });
    // The price a buyer saw is the price they pay, or nothing.
    a.bag.add(Item::new(IRON_ORE, 2)).unwrap();
    list(&mut a, 0, 2, 40, 78, 1).unwrap();
    reprice(&mut a, 78, 79, 60).unwrap();
    for (listing, price) in [(78, 40), (78, 60), (79, 40)] {
        let (m, _) = on_buy(&mut a, 9, "Bea", listing, price, 5, 2);
        assert_eq!(m, MarketMsg::Refused { buyer: 9, nonce: 5 });
    }
    assert!(on_got(&mut a, 9, 1) && !on_got(&mut a, 9, 1));
    let mut b = person(10, &[]);
    assert!(on_sold(&mut b, 1, 0).is_none() && on_refused(&mut b, 1).is_none());
    assert_eq!(b, person(10, &[]));
}

#[test]
fn what_does_not_fit_waits_as_a_parcel_and_unlocks_its_look() {
    let mut b = person(100, &[]);
    let hat = gear(204, 6, Rarity::Common);
    let g = good(1, hat.clone(), 30);
    buy(&mut b, &g, "Ann", 5, 0).unwrap();
    assert_eq!((b.coins, b.coop.market.coins_aside()), (70, 30));
    // The bag filled up while the seller answered.
    while b.bag.used() < b.bag.len() {
        b.bag.add(Item::new(112, 1)).unwrap();
    }
    assert!(on_sold(&mut b, 5, 0).is_some());
    assert_eq!(b.coop.market.parcels, vec![hat.clone()]);
    assert!(collect_parcels(&mut b).is_empty());
    b.bag.take(3);
    assert_eq!(collect_parcels(&mut b), vec![hat.clone()]);
    assert_eq!(b.bag.get(3), Some(&hat));
    assert!(b.owned_looks.contains(&hat.def().unwrap().visual.unwrap()));
    assert!(b.coop.market.parcels.is_empty());
}

#[test]
fn a_full_bag_counts_what_is_on_its_way() {
    let mut b = person(1000, &[]);
    while b.bag.used() < b.bag.len() - 1 {
        b.bag.add(Item::new(112, 1)).unwrap();
    }
    buy(
        &mut b,
        &good(1, gear(204, 6, Rarity::Rare), 30),
        "Ann",
        5,
        0,
    )
    .unwrap();
    let other = good(2, gear(205, 6, Rarity::Rare), 30);
    assert_eq!(can_buy(&b, &other), Err(MarketError::BagFull));
    let same = good(1, gear(204, 6, Rarity::Rare), 30);
    assert_eq!(can_buy(&b, &same), Err(MarketError::Asked));
    b.coins = 3;
    assert_eq!(can_buy(&b, &other), Err(MarketError::NotEnoughCoins(30)));
}

#[test]
fn listing_splits_stacks_and_keeps_to_the_limits() {
    let mut a = person(0, &[Item::new(COPPER_ORE, 30)]);
    let part = list(&mut a, 0, 12, 90, 1, 0).unwrap();
    assert_eq!((part.count, a.bag.count_of(COPPER_ORE)), (12, 18));
    let (lo, hi) = bounds(&part);
    for p in [lo - 1, hi + 1] {
        assert_eq!(
            list(&mut a, 0, 12, p, 2, 0),
            Err(MarketError::Price(lo, hi))
        );
    }
    let max = balance().market.max_listings;
    for i in 1..max {
        list(&mut a, 0, 1, 1, 10 + i as u64, 0).unwrap();
    }
    assert_eq!(
        list(&mut a, 0, 1, 1, 99, 0),
        Err(MarketError::StallFull(max))
    );
    assert!(max <= MARKET_MAX_GOODS, "a whole stall fits one message");
    assert_eq!(unlist(&mut a, 1).unwrap().count, 12);
    assert_eq!(unlist(&mut a, 1), Err(MarketError::Gone));
    // The bag was full: it stays on offer.
    let mut full = person(0, &[gear(101, 3, Rarity::Rare)]);
    list(&mut full, 0, 1, 9, 5, 0).unwrap();
    while full.bag.used() < full.bag.len() {
        full.bag.add(Item::new(112, 1)).unwrap();
    }
    assert_eq!(unlist(&mut full, 5), Err(MarketError::BagFull));
    assert!(full.coop.market.listing(5).is_some());
}

#[test]
fn what_a_quest_needs_stays_in_the_bag() {
    use crate::logic::quests::{quests, state::QuestProgress};
    let (id, step, item, count) = quests()
        .quests
        .iter()
        .flat_map(|(id, q)| q.steps.iter().enumerate().map(move |(n, s)| (id, n, s)))
        .find_map(|(id, n, s)| {
            s.objectives.iter().find_map(|o| match o.kind {
                ObjKind::Collect { item } | ObjKind::Deliver { item, .. } => {
                    Some((id.clone(), n, item, o.count))
                }
                _ => None,
            })
        })
        .expect("a quest asks for items");
    let mut a = person(0, &[Item::new(item, count as u16 + 2)]);
    assert!(can_list(&a, 0, count as u16).is_ok());
    let p = QuestProgress {
        step,
        ..Default::default()
    };
    a.quests.active.insert(id, p);
    assert!(can_list(&a, 0, 2).is_ok(), "the ones to spare");
    assert!(matches!(
        can_list(&a, 0, 3),
        Err(MarketError::Quest(_, n)) if n == count
    ));
}

#[test]
fn suggested_prices_suit_both_sides() {
    let c = person(0, &[]);
    let level = 20;
    for it in [
        gear(101, level, Rarity::Common),
        gear(203, level, Rarity::Epic),
        Item::new(IRON_ORE, 20),
        Item::new(HEARTY_DRAUGHT, 3),
        Item::new(701, 1),
    ] {
        let p = suggested(&c, &it);
        let sells = crate::logic::shop::sell_price_for(&c, &it);
        let buys = balance().buy_price(&Item::new(it.def, 1), level) * u32::from(it.count);
        let buys = if it.count > 1 {
            buys
        } else {
            balance().buy_price(&it, level)
        };
        let (lo, hi) = bounds(&it);
        assert!(p > sells, "{}: {p} against {sells} from Pell", it.label());
        assert!(p < buys, "{}: {p} against {buys} at Pell's", it.label());
        assert!(lo < p && p < hi);
        let s = price_steps(&it);
        assert!(s[0] < s[1] && s[1] < s[2]);
    }
}

#[test]
fn filters_offer_what_is_there_and_nothing_else() {
    let goods = [
        good(1, gear(101, 3, Rarity::Common), 50),
        good(2, gear(131, 14, Rarity::Rare), 20),
        good(3, gear(203, 27, Rarity::Epic), 90),
        good(4, Item::new(IRON_ORE, 5), 20),
    ];
    let items: Vec<&Item> = goods.iter().map(|g| &g.item).collect();
    let ids = |f: &Filter| {
        f.view(goods.iter(), 10)
            .iter()
            .map(|g| g.id)
            .collect::<Vec<_>>()
    };
    let mut f = Filter::default();
    assert_eq!(ids(&f), [2, 4, 1, 3], "cheapest first");
    assert!(!f.narrows());
    let mut kinds = Vec::new();
    loop {
        f.cycle(Ask::Kind, &items, false);
        let Some(k) = f.kind else { break };
        kinds.push(k);
        assert!(!ids(&f).is_empty(), "{k:?} is on offer");
    }
    assert_eq!(kinds, [Kind::Weapon, Kind::Head, Kind::Material]);
    // A class picks its kind; every class there is can be asked for.
    f.cycle(Ask::Class, &items, false);
    assert_eq!(f.class, Some(WeaponClass::ShortBlade));
    assert_eq!((f.kind, ids(&f)), (Some(Kind::Weapon), vec![1]));
    f.cycle(Ask::Class, &items, false);
    assert_eq!((f.class, ids(&f)), (Some(WeaponClass::Bow), vec![2]));
    f.cycle(Ask::Kind, &items, false);
    assert_eq!((f.kind, f.class), (Some(Kind::Head), None));
    f = Filter::default();
    f.cycle(Ask::Rarity, &items, false);
    assert_eq!((f.rarity, ids(&f)), (Some(Rarity::Rare), vec![2, 3]));
    f.cycle(Ask::Rarity, &items, true);
    assert_eq!(f, Filter::default());
    let mut levels = Vec::new();
    loop {
        f.cycle(Ask::Level, &items, false);
        if f.level == Level::Any {
            break;
        }
        levels.push((f.label(Ask::Level), ids(&f)));
    }
    assert_eq!(levels[0].0, "I can use");
    assert_eq!(levels[1], ("Lv 1-10".to_owned(), vec![1]));
    assert_eq!(levels[2], ("Lv 11-20".to_owned(), vec![2]));
    assert_eq!(levels[3], ("Lv 21-30".to_owned(), vec![3]));
    f.cycle(Ask::Sort, &items, false);
    assert_eq!(ids(&f), [3, 1, 2, 4]);
    // An answer stays when the last such thing is sold (and can be left).
    f = Filter {
        kind: Some(Kind::Relic),
        ..Filter::default()
    };
    assert!(ids(&f).is_empty() && f.narrows());
    f.cycle(Ask::Kind, &items, false);
    assert_ne!(f.kind, Some(Kind::Relic));
}

#[test]
fn every_weapon_class_can_be_asked_for() {
    for class in WeaponClass::ALL {
        let d = crate::logic::items::ITEM_DB
            .iter()
            .find(|d| d.weapon_class() == Some(class))
            .unwrap();
        let it = Item::new(d.id, 1);
        let mut f = Filter::default();
        f.cycle(Ask::Class, &[&it], false);
        assert_eq!(f.class, Some(class));
        assert!(f.shows(&it, 60) && f.label(Ask::Class) == class.name());
    }
}

#[test]
fn shelves_take_only_what_makes_sense_and_forget_who_left() {
    let j = |it: &Item| serde_json::to_string(it).unwrap();
    let ok = Item::new(IRON_ORE, 5);
    let g = |id, price, item: String| MarketGood { id, price, item };
    let mut s = Shelves::default();
    let goods = vec![
        g(1, 10, j(&ok)),
        g(2, 0, j(&ok)),
        g(3, 10, "not an item".into()),
        g(4, 10, j(&Item::new(60000, 1))),
        g(
            5,
            10,
            j(&Item {
                count: 5,
                ..Item::new(101, 1)
            }),
        ),
        g(6, 10, format!("{}{}", " ".repeat(4000), j(&ok))),
    ];
    assert!(s.set(7, 70, &goods), "somebody has something on offer now");
    assert!(!s.set(7, 70, &goods), "no news the second time");
    assert_eq!(s.goods().map(|g| g.id).collect::<Vec<_>>(), [1]);
    let many: Vec<MarketGood> = (0..200).map(|i| g(i, 1, j(&ok))).collect();
    s.set(8, 80, &many);
    assert_eq!(s.goods().count(), 1 + MARKET_MAX_GOODS);
    assert_eq!((s.uid(8), s.player(80), s.player(81)), (80, Some(8), None));
    assert_eq!((s.uid(9), s.player(0)), (0, None));
    assert!(s.retain(|p| p != 8) && !s.retain(|_| true));
    assert_eq!(s.goods().count(), 1);
    s.remove(1);
    assert_eq!(s.goods().count(), 0);
}

#[test]
fn the_record_is_bounded_but_open_sales_stay() {
    let mut a = person(0, &[]);
    for n in 0..80u64 {
        a.bag.add(Item::new(COPPER_ORE, 1)).unwrap();
        list(&mut a, 0, 1, 1, 1000 + n, 0).unwrap();
        on_buy(&mut a, 9, "Bea", 1000 + n, 1, n, n);
        // The first two buyers never came back.
        if n > 1 {
            assert!(on_got(&mut a, 9, n));
        }
    }
    let m = &a.coop.market;
    assert_eq!(m.sales.len(), RECORD_KEPT + 2);
    assert_eq!(m.sales.iter().filter(|s| !s.settled).count(), 2);
    assert_eq!(m.sales[0].nonce, 79, "newest first");
    assert_eq!((m.unseen, a.coins), (80, 80));
    assert_eq!(resend(m).len(), 2);
}

#[test]
fn times_read_like_a_person_says_them() {
    let h = 3600;
    for (s, want) in [
        (5, "just now"),
        (130, "2 min ago"),
        (3 * h, "3 h ago"),
        (30 * h, "yesterday"),
        (80 * h, "3 days ago"),
    ] {
        assert_eq!(ago(10_000_000, 10_000_000 + s), want);
    }
    assert_eq!(ago(20, 10), "just now", "clocks that disagree");
}
