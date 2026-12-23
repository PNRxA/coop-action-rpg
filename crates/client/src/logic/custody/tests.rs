//! Two characters and the server's real custody record, with every message in between lost, and
//! either client or the server killed, after every step.

use std::collections::VecDeque;

use coop_protocol::{Appearance, Place, PlayerKey, PublicId, StoreRefusal, StoreState};
use coop_server::store::core::{Core, Effect, TRADE_WAIT, Who};

use super::*;
use crate::logic::items::{HEARTY_DRAUGHT, RED_TONIC};
use crate::logic::trade::{Out, Trade};

const INFO: StoreInfo = StoreInfo {
    state: StoreState::Kept,
    world_id: 7,
    server_id: 8,
    since: 0,
};

const KEYS: Keys = Keys {
    server: HostPublic([8; 32]),
    world: HostPublic([7; 32]),
};

const HERE: Here = Here {
    info: INFO,
    proven: Some(KEYS),
};

fn who(i: usize) -> Who {
    Who {
        player: PublicId::of_hash(&hash(i)),
        character: 10 + i as u64,
    }
}

fn hash(i: usize) -> [u8; 32] {
    PlayerKey([i as u8 + 1; 32]).public().hash()
}

fn chest() -> Place {
    Place::Shared("chest".into())
}

/// To the server.
#[derive(Debug, Clone)]
enum Up {
    Ask(StoreReq),
    Confirm(Vec<u64>),
}

struct Client {
    c: Character,
    disk: Character,
    connected: bool,
    up: VecDeque<Up>,
    down: VecDeque<Effect>,
}

/// The server as the hub runs it: effects wait for the disk.
struct Server {
    core: Core,
    disk: Core,
    waiting: Vec<Effect>,
}

struct Sim {
    clients: Vec<Client>,
    server: Server,
    now: u64,
    next: u64,
    /// The number of the last trade.
    trade: u64,
}

/// One thing that can happen next.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Up(usize),
    Down(usize),
    Commit,
}

impl Sim {
    fn new() -> Self {
        let mut core = Core::default();
        let clients = (0..2)
            .map(|i| {
                assert!(core.player_joins(
                    who(i).player,
                    &hash(i),
                    ["Ann", "Bea"][i],
                    &Appearance::default(),
                    1,
                    |_| false
                ));
                let mut c = Character::new(["Ann", "Bea"][i]);
                c.bag = Default::default();
                c.coins = 100;
                c.bag
                    .add(Item::new([RED_TONIC, HEARTY_DRAUGHT][i], 3))
                    .unwrap();
                Client {
                    disk: c.clone(),
                    c,
                    connected: true,
                    up: VecDeque::new(),
                    down: VecDeque::new(),
                }
            })
            .collect();
        Self {
            clients,
            server: Server {
                disk: core.clone(),
                core,
                waiting: Vec::new(),
            },
            now: 10,
            next: 1000,
            trade: 0,
        }
    }

    fn save(&mut self, i: usize) {
        self.clients[i].disk = self.clients[i].c.clone();
    }

    /// The player gives everything in slot 0 and some coins.
    fn give(&mut self, i: usize, coins: u32, op: StoreOp) {
        let item = self.clients[i].c.bag.get(0).cloned();
        let give: Vec<_> = item.into_iter().map(|it| (0, it)).collect();
        self.hand_over(i, &give, coins, op);
    }

    fn hand_over(&mut self, i: usize, give: &[(usize, Item)], coins: u32, op: StoreOp) {
        self.next += 1;
        let cl = &mut self.clients[i];
        if let Ok(req) = ask(&mut cl.c, &HERE, "w", self.next, give, coins, op, self.now) {
            self.save(i);
            self.clients[i].up.push_back(Up::Ask(req));
        }
    }

    /// A request that gives no item.
    fn say(&mut self, i: usize, coins: u32, op: StoreOp) {
        self.next += 1;
        let cl = &mut self.clients[i];
        if let Ok(req) = ask(&mut cl.c, &HERE, "w", self.next, &[], coins, op, self.now) {
            self.save(i);
            self.clients[i].up.push_back(Up::Ask(req));
        }
    }

    fn listing(&self) -> u64 {
        let l = self.server.core.market.listings.first();
        l.map_or(1, |l| l.id)
    }

    fn take(&mut self, i: usize, from: Place) {
        self.next += 1;
        let Some(held) = self.server.core.shelf(&from).first().map(|h| h.id) else {
            return;
        };
        let op = StoreOp::Take { from, held };
        let cl = &mut self.clients[i];
        if let Ok(req) = ask(&mut cl.c, &HERE, "w", self.next, &[], 0, op, self.now) {
            self.save(i);
            self.clients[i].up.push_back(Up::Ask(req));
        }
    }

    fn steps(&self) -> Vec<Step> {
        let mut out = Vec::new();
        for (i, c) in self.clients.iter().enumerate() {
            if c.connected && !c.up.is_empty() {
                out.push(Step::Up(i));
            }
            if c.connected && !c.down.is_empty() {
                out.push(Step::Down(i));
            }
        }
        if self.server.core != self.server.disk || !self.server.waiting.is_empty() {
            out.push(Step::Commit);
        }
        out
    }

    fn step(&mut self, s: Step) {
        match s {
            Step::Up(i) => match self.clients[i].up.pop_front() {
                Some(Up::Ask(r)) => {
                    let done = self.server.core.request(who(i), "x", r, self.now);
                    self.server.waiting.extend(done.effects);
                }
                Some(Up::Confirm(ids)) => {
                    self.server.core.confirm(who(i), &ids);
                    self.server.waiting.push(Effect::Confirmed(who(i), ids));
                }
                None => {}
            },
            Step::Commit => {
                self.server.disk = self.server.core.clone();
                for e in std::mem::take(&mut self.server.waiting) {
                    let (Effect::Answer(w, ..) | Effect::Deliver(w, _) | Effect::Confirmed(w, _)) =
                        &e;
                    let i = usize::from(*w == who(1));
                    if self.clients[i].connected {
                        self.clients[i].down.push_back(e);
                    }
                }
            }
            Step::Down(i) => {
                let Some(e) = self.clients[i].down.pop_front() else {
                    return;
                };
                let c = &mut self.clients[i].c;
                match e {
                    Effect::Answer(_, id, a) => {
                        if on_answer(c, &HERE, id, &a).is_some() {
                            self.save(i);
                        }
                    }
                    Effect::Deliver(_, d) => match receive(c, &HERE, &d) {
                        Receive::New(_) | Receive::Again => {
                            self.save(i);
                            self.clients[i].up.push_back(Up::Confirm(vec![d.id]));
                        }
                        Receive::NoRoom => {}
                        Receive::Strange | Receive::Unproven => {
                            panic!("an honest delivery refused: {d:?}")
                        }
                    },
                    // (Saved some time, with whatever comes next.)
                    Effect::Confirmed(_, ids) => forget(c, &HERE, &ids),
                }
            }
        }
    }

    fn cut(&mut self, i: usize) {
        let c = &mut self.clients[i];
        c.connected = false;
        c.up.clear();
        c.down.clear();
    }

    /// 0, 1: that client dies (its unsaved state is gone). 2: the server dies. 3, 4: only the
    /// connection of client 0 or 1 drops.
    fn kill(&mut self, victim: usize) {
        match victim {
            0 | 1 => {
                self.cut(victim);
                self.clients[victim].c = self.clients[victim].disk.clone();
            }
            2 => {
                self.server.core = self.server.disk.clone();
                self.server.waiting.clear();
                self.cut(0);
                self.cut(1);
            }
            v => self.cut(v - 3),
        }
    }

    /// What a client does on joining, and the server on being joined.
    fn join(&mut self, i: usize) {
        if self.clients[i].connected {
            return;
        }
        self.clients[i].connected = true;
        for r in unanswered(&self.clients[i].c, &HERE) {
            self.clients[i].up.push_back(Up::Ask(r));
        }
        let saved = unforgotten(&self.clients[i].c, &HERE);
        if !saved.is_empty() {
            self.save(i);
            self.clients[i].up.push_back(Up::Confirm(saved));
        }
        let waiting = &self.server.waiting;
        for d in self.server.core.undelivered(who(i)) {
            let on_its_way = waiting
                .iter()
                .any(|e| matches!(e, Effect::Deliver(_, w) if w.id == d.id));
            if !on_its_way {
                self.clients[i].down.push_back(Effect::Deliver(who(i), d));
            }
        }
    }

    fn time_passes(&mut self) {
        self.now += TRADE_WAIT;
        let done = self.server.core.trades_overdue(self.now);
        self.server.waiting.extend(done.effects);
    }

    /// Runs until nothing is left to do, everyone back.
    fn finish(&mut self, pick: &mut impl FnMut(usize) -> usize) {
        for _ in 0..2 {
            self.join(0);
            self.join(1);
            for n in 0.. {
                assert!(n < 500, "never settles");
                let steps = self.steps();
                if steps.is_empty() {
                    break;
                }
                self.step(steps[pick(steps.len())]);
            }
            // Whatever waits for a trade partner who never asked is over by now.
            self.time_passes();
        }
        while let Some(s) = self.steps().first().copied() {
            self.step(s);
        }
    }

    /// (coins, tonics, draughts) everywhere there are any.
    fn worth(&self) -> [u32; 3] {
        let mut sum = [0; 3];
        let mut goods = |items: &[Item], coins: u32| {
            sum[0] += coins;
            for it in items {
                sum[if it.def == RED_TONIC { 1 } else { 2 }] += u32::from(it.count);
            }
        };
        for c in &self.clients {
            goods(&[], c.c.coins);
            let bag: Vec<Item> = (0..c.c.bag.len())
                .filter_map(|i| c.c.bag.get(i).cloned())
                .collect();
            goods(&bag, 0);
            goods(&c.c.coop.custody.owed, 0);
        }
        for h in self.server.core.places.values().flatten() {
            goods(&unpack(&h.goods), h.goods.coins);
        }
        for l in &self.server.core.market.listings {
            goods(&[serde_json::from_str(&l.item).unwrap()], 0);
        }
        for t in self.server.core.market.tills.values() {
            goods(&[], t.coins);
        }
        sum
    }

    fn assert_settled(&self, ctx: &str) {
        assert_eq!(self.worth(), [200, 3, 3], "{ctx}");
        for c in &self.clients {
            assert!(c.c.coop.custody.open.is_empty(), "{ctx}: open requests");
            assert!(c.c.coop.custody.saved.is_empty(), "{ctx}: unconfirmed");
        }
        let core = &self.server.core;
        assert!(
            core.trades.is_empty() && core.players.values().all(|p| p.deliveries.is_empty()),
            "{ctx}"
        );
    }
}

/// What the players do, one thing after another.
type Script = fn(&mut Sim, usize);

fn chest_script(s: &mut Sim, n: usize) {
    let put = |to| StoreOp::Put {
        to,
        tag: "gift".into(),
        note: String::new(),
    };
    match n {
        0 => s.give(0, 30, put(chest())),
        1 => s.give(1, 5, put(Place::Player(who(0).player))),
        // Both reach for the same parcel.
        2 => {
            s.take(0, chest());
            s.take(1, chest());
        }
        3 => s.take(0, Place::Player(who(0).player)),
        _ => {}
    }
}

/// The two trade windows, up to where both are ready: everything in the bag for everything in
/// the bag, 40 coins for 15.
fn agreed(s: &Sim) -> [Trade; 2] {
    let mut t = [Trade::asked(2), Trade::invited(1)];
    let hear = |t: &mut Trade, o: Out| match o {
        Out::Offer { rev, items, coins } => t.on_offer(rev, items, coins),
        Out::Ready { rev, peer_rev } => t.on_ready(rev, peer_rev),
        Out::ReadyByServer {
            rev,
            peer_rev,
            nonce,
        } => t.on_ready_by_server(rev, peer_rev, nonce),
    };
    t[0].open();
    t[1].open();
    for (i, coins) in [(0, 40), (1, 15)] {
        let c = &s.clients[i].c;
        let slots: Vec<usize> = c.bag.iter().map(|(slot, _)| slot).collect();
        let o = t[i].set_offer(c, &slots, coins).unwrap();
        hear(&mut t[1 - i], o);
    }
    for i in 0..2 {
        let nonce = s.next + i as u64;
        let o = t[i].ready_by_server(&s.clients[i].c, nonce).unwrap();
        hear(&mut t[1 - i], o);
    }
    t
}

/// What the window does when both are ready (`Game::trade_settle`).
fn settle(s: &mut Sim, i: usize, t: &Trade) {
    let op = StoreOp::Trade {
        trade: t.by_server().unwrap(),
        peer: who(1 - i).player,
        want: t.want(),
    };
    s.hand_over(i, &t.mine, t.my_coins, op);
}

fn trade_script(s: &mut Sim, n: usize) {
    if n == 0 {
        let [a, b] = agreed(s);
        settle(s, 0, &a);
        settle(s, 1, &b);
        s.trade = a.by_server().unwrap();
    }
}

/// Ann puts her tonics up; Bea buys them while Ann takes them back or asks for more; Ann
/// collects whatever there is; then the other way round, and a gift.
fn market_script(s: &mut Sim, n: usize) {
    let listing = s.listing();
    match n {
        0 => s.give(0, 0, StoreOp::MarketList { price: 30 }),
        1 => {
            s.say(1, 30, StoreOp::MarketBuy { listing });
            match s.now % 3 {
                0 => s.say(0, 0, StoreOp::MarketCancel { listing }),
                1 => s.say(0, 0, StoreOp::MarketPrice { listing, price: 45 }),
                _ => s.say(1, 30, StoreOp::MarketBuy { listing }),
            }
        }
        2 => {
            s.say(0, 0, StoreOp::MarketCollect);
            s.say(0, 0, StoreOp::MarketCollect);
            s.give(1, 0, StoreOp::MarketList { price: 7 });
        }
        3 => {
            s.say(0, 7, StoreOp::MarketBuy { listing });
            s.say(1, 0, StoreOp::MarketCollect);
        }
        _ => {
            let op = StoreOp::Put {
                to: Place::Player(who(1).player),
                tag: "gift".into(),
                note: String::new(),
            };
            s.give(0, 3, op);
        }
    }
}

/// The first player thinks better of it, too late or not.
fn fickle_script(s: &mut Sim, n: usize) {
    match n {
        0 => trade_script(s, 0),
        1 => call_off(s, 0),
        _ => {}
    }
}

/// The same while both halves are still on their way; then the two agree again.
fn hasty_script(s: &mut Sim, n: usize) {
    match n {
        0 => {
            trade_script(s, 0);
            call_off(s, 0);
        }
        // (The half that came after the cancel waits alone, until the server gives up on it.)
        1 => s.time_passes(),
        2 if s.clients.iter().all(|c| c.c.coop.custody.open.is_empty()) => trade_script(s, 0),
        _ => {}
    }
}

fn call_off(s: &mut Sim, i: usize) {
    let trade = s.trade;
    s.hand_over(i, &[], 0, StoreOp::TradeCancel { trade });
}

/// Plays `script`, letting `order` choose what happens next and killing `victim` after `at`
/// steps. Returns whether that moment came.
fn play(script: Script, order: usize, at: usize, victim: usize) -> (Sim, bool) {
    let mut s = Sim::new();
    let mut n = 0;
    // (0: first come; 1: last come; 2: the server's disk is slow; 3: by turns.)
    let mut pick = move |len: usize| {
        n += 1;
        match order {
            0 => 0,
            1 => len - 1,
            2 => len.saturating_sub(2),
            _ => n % len,
        }
    };
    let mut count = 0;
    let mut killed = false;
    for part in 0..5 {
        script(&mut s, part);
        loop {
            if count == at && !killed {
                s.kill(victim);
                killed = true;
                s.join(0);
                s.join(1);
            }
            let steps = s.steps();
            if steps.is_empty() {
                break;
            }
            s.step(steps[pick(steps.len())]);
            count += 1;
        }
    }
    s.finish(&mut pick);
    (s, killed)
}

#[test]
fn whoever_dies_at_any_step_nothing_is_lost_or_doubled() {
    for (name, script) in [
        ("chest", chest_script as Script),
        ("trade", trade_script as Script),
        ("fickle", fickle_script as Script),
        ("market", market_script as Script),
        ("hasty", hasty_script as Script),
    ] {
        for order in 0..4 {
            let mut moments = 0;
            for at in 0.. {
                let mut any = false;
                for victim in 0..5 {
                    let (s, killed) = play(script, order, at, victim);
                    s.assert_settled(&format!("{name}, order {order}, {victim} after {at}"));
                    any |= killed;
                }
                if !any {
                    break;
                }
                moments = at;
            }
            assert!(moments >= 8, "{name}: only {moments} steps");
        }
    }
}

/// The same with everything at random, and several deaths in one story.
#[test]
fn many_deaths_in_a_row_are_no_worse() {
    let mut trades = [0, 0];
    for seed in 1..=3000u64 {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut dice = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) as usize % n.max(1)
        };
        let mut s = Sim::new();
        let trade = seed % 3 != 0;
        let script: Script = [chest_script, trade_script, fickle_script][seed as usize % 3];
        for part in 0..5 {
            script(&mut s, part);
            for _ in 0..dice(25) {
                if dice(8) == 0 {
                    s.kill(dice(5));
                }
                if dice(4) == 0 {
                    s.join(dice(2));
                }
                if dice(12) == 0 {
                    s.time_passes();
                }
                let steps = s.steps();
                if !steps.is_empty() {
                    s.step(steps[dice(steps.len())]);
                }
            }
        }
        s.finish(&mut dice);
        s.assert_settled(&format!("seed {seed}"));
        if trade {
            // Both halves or neither.
            let got = |i: usize, def| s.clients[i].c.bag.count_of(def);
            let swapped = got(0, HEARTY_DRAUGHT) == 3;
            assert_eq!(swapped, got(1, RED_TONIC) == 3, "seed {seed}");
            assert_eq!(s.clients[0].c.coins, if swapped { 75 } else { 100 });
            trades[usize::from(swapped)] += 1;
        }
    }
    assert!(trades.iter().all(|n| *n > 50), "{trades:?}");
}

/// Random days at the market, everybody dying again and again, at every kind of moment. The
/// sales that came about paid their price once; each thing has one owner.
#[test]
fn market_days_full_of_deaths_lose_nothing() {
    let (mut sales, mut deaths) = (0, 0);
    for seed in 1..=2000u64 {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut dice = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) as usize % n.max(1)
        };
        let mut s = Sim::new();
        s.now += seed % 3;
        for part in 0..5 {
            market_script(&mut s, part);
            for _ in 0..dice(25) {
                if dice(8) == 0 {
                    s.kill(dice(5));
                    deaths += 1;
                }
                if dice(3) == 0 {
                    s.join(dice(2));
                }
                if dice(40) == 0 {
                    // A month goes by: what is still on offer goes home.
                    s.now += coop_protocol::market::LISTING_SECS;
                    let done = s.server.core.market_overdue(s.now);
                    s.server.waiting.extend(done.effects);
                }
                let steps = s.steps();
                if !steps.is_empty() {
                    s.step(steps[dice(steps.len())]);
                }
            }
        }
        s.finish(&mut dice);
        s.assert_settled(&format!("seed {seed}"));
        let m = &s.server.core.market;
        sales += m.tills.values().map(|t| t.sales.len()).sum::<usize>();
    }
    assert!(
        sales > 300 && deaths > 3000,
        "{sales} sales, {deaths} deaths"
    );
}

/// One player is gone for good right after their half reached the server: the other has what
/// they agreed on, without them.
#[test]
fn the_other_side_needs_nobody_to_come_back() {
    for goer in 0..2 {
        let mut s = Sim::new();
        let t = agreed(&s);
        settle(&mut s, goer, &t[goer]);
        s.step(Step::Up(goer));
        s.step(Step::Commit);
        s.kill(goer);
        let stayer = 1 - goer;
        settle(&mut s, stayer, &t[stayer]);
        while let Some(next) = s.steps().first().copied() {
            s.step(next);
        }
        let c = &s.clients[stayer].c;
        assert_eq!(c.coins, [75, 125][stayer]);
        assert_eq!(c.bag.count_of([HEARTY_DRAUGHT, RED_TONIC][stayer]), 3);
        assert!(c.coop.custody.open.is_empty());
        s.finish(&mut |_| 0);
        s.assert_settled(&format!("{goer} gone"));
        assert_eq!(s.clients[goer].c.coins, [75, 125][goer]);
    }
}

/// One side can't send its half after all (its bag changed, its disk is full): it cancels, and
/// the other asks to call it off, or doesn't even get to that.
#[test]
fn a_half_that_never_comes_gives_the_other_back() {
    for told in [true, false] {
        let mut s = Sim::new();
        let [a, _] = agreed(&s);
        settle(&mut s, 0, &a);
        assert_eq!(s.clients[0].c.coins, 60);
        if told {
            let trade = a.by_server().unwrap();
            s.hand_over(0, &[], 0, StoreOp::TradeCancel { trade });
        }
        while let Some(next) = s.steps().first().copied() {
            s.step(next);
        }
        assert_eq!(s.clients[0].c.coins == 100, told);
        s.time_passes();
        while let Some(next) = s.steps().first().copied() {
            s.step(next);
        }
        s.assert_settled(&format!("told: {told}"));
        assert_eq!(s.clients[0].c.coins, 100);
    }
}

/// The same two trade twice in a row, the second time what they just got: two numbers, two
/// swaps, everybody has their own again.
#[test]
fn two_trades_in_a_row_are_two() {
    let mut s = Sim::new();
    let mut numbers = Vec::new();
    for _ in 0..2 {
        let t = agreed(&s);
        assert_eq!(t[0].by_server(), t[1].by_server());
        numbers.push(t[0].by_server().unwrap());
        settle(&mut s, 0, &t[0]);
        settle(&mut s, 1, &t[1]);
        while let Some(next) = s.steps().first().copied() {
            s.step(next);
        }
        s.assert_settled("in a row");
    }
    assert_ne!(numbers[0], numbers[1]);
    assert_eq!(s.clients[0].c.coins, 50);
    assert_eq!(s.clients[0].c.bag.count_of(RED_TONIC), 3);
    assert_eq!(s.clients[1].c.bag.count_of(HEARTY_DRAUGHT), 3);
}

#[test]
fn goods_that_do_not_fit_are_never_dropped() {
    let mut c = Character::new("Ann");
    c.bag = Default::default();
    c.coins = 10;
    c.bag.add(Item::new(RED_TONIC, 3)).unwrap();
    let it = c.bag.get(0).cloned().unwrap();
    let op = StoreOp::Put {
        to: chest(),
        tag: "gift".into(),
        note: String::new(),
    };
    let r = ask(&mut c, &HERE, "w", 1, &[(0, it)], 4, op, 0).unwrap();
    // Meanwhile the bag fills up, then the request is refused.
    while c.bag.used() < c.bag.len() {
        c.bag.add(Item::new(112, 1)).unwrap();
    }
    let a = StoreAnswer::Refused(StoreRefusal::Full);
    assert!(on_answer(&mut c, &HERE, r.id, &a).is_some());
    assert!(on_answer(&mut c, &HERE, r.id, &a).is_none(), "only once");
    assert_eq!((c.coins, c.coop.custody.owed.len()), (10, 1));
    // A delivery without room stays where it is.
    let d = Delivery {
        id: 3,
        goods: r.give.clone(),
        ..Default::default()
    };
    let before = c.clone();
    assert_eq!(receive(&mut c, &HERE, &d), Receive::NoRoom);
    assert_eq!(c, before);
    // Room again: what is owed goes in first.
    c.bag.take(0);
    assert!(settle_owed(&mut c) && c.coop.custody.owed.is_empty());
    assert_eq!(c.bag.count_of(RED_TONIC), 3);
}

/// A note for the guest book reaches a player whose bag is full.
#[test]
fn a_parcel_without_goods_needs_no_room() {
    let mut c = Character::new("Ann");
    let parcel = |id, items: &[Item]| Held {
        id,
        goods: Goods {
            items: items.iter().filter_map(pack).collect(),
            coins: 0,
        },
        tag: "lodge/note".into(),
        note: "hello".into(),
        ..Default::default()
    };
    let shelf = [parcel(1, &[Item::new(RED_TONIC, 1)]), parcel(2, &[])];
    c.bag = Default::default();
    assert_eq!(next_parcel(&c, &HERE, &shelf, false), Fetch::Take(1));
    assert_eq!(next_parcel(&c, &HERE, &shelf, true), Fetch::Take(2));
    while c.bag.used() < c.bag.len() {
        c.bag.add(Item::new(112, 1)).unwrap();
    }
    assert_eq!(next_parcel(&c, &HERE, &shelf, false), Fetch::Take(2));
    assert_eq!(next_parcel(&c, &HERE, &shelf[..1], false), Fetch::NoRoom);
    assert_eq!(next_parcel(&c, &HERE, &[], true), Fetch::Nothing);
    // On its way already: not twice.
    let op = StoreOp::Take {
        from: Place::Player(who(0).player),
        held: 2,
    };
    ask(&mut c, &HERE, "w", 1, &[], 0, op, 0).unwrap();
    assert_eq!(next_parcel(&c, &HERE, &shelf, false), Fetch::NoRoom);
    let d = Delivery {
        id: 2,
        note: "hello".into(),
        ..Default::default()
    };
    assert_eq!(receive(&mut c, &HERE, &d), Receive::New(Vec::new()));
    assert_eq!(receive(&mut c, &HERE, &d), Receive::Again);
}

#[test]
fn a_world_that_is_gone_gives_open_requests_back() {
    let mut c = Character::new("Ann");
    c.coins = 10;
    let op = StoreOp::Put {
        to: chest(),
        tag: "gift".into(),
        note: String::new(),
    };
    ask(&mut c, &HERE, "w", 1, &[], 4, op, 0).unwrap();
    // Another world, another server, a server in trouble: the request waits.
    let other = here(99, [9; 32], [8; 32]);
    assert_eq!(abandon_lost(&mut c, &other, "else"), 0);
    // (Its number says that it is the same server. Its key doesn't.)
    let moved = here(99, [9; 32], [10; 32]);
    assert_eq!(abandon_lost(&mut c, &moved, "w"), 0);
    let mut off = other;
    off.info.state = StoreState::Unreadable;
    assert_eq!(abandon_lost(&mut c, &off, "w"), 0);
    assert!(unanswered(&c, &other).is_empty() && unanswered(&c, &HERE).len() == 1);
    // The same server made this world anew: what was asked of the old one is gone with it.
    assert_eq!(abandon_lost(&mut c, &other, "w"), 1);
    assert_eq!((c.coins, c.coop.custody.open.len()), (10, 0));
}

fn delivery(id: u64, items: &[String], coins: u32) -> Delivery {
    Delivery {
        id,
        goods: Goods {
            items: items.to_vec(),
            coins,
        },
        tag: "gift".into(),
        ..Default::default()
    }
}

/// What can't be right is not taken, in no part, and the server isn't told that it was.
#[test]
fn junk_from_a_stranger_stays_where_it_is() {
    let good = pack(&Item::new(RED_TONIC, 2)).unwrap();
    let huge = format!(
        r#"{{"def":101,"rarity":"Legendary","ilvl":65535,"upgrades":255,"affixes":[{}]}}"#,
        vec![r#"{"stat":"Attack","value":2000000000}"#; 200_000].join(",")
    );
    let strong = r#"{"def":101,"affixes":[{"stat":"Attack","value":2000000000}]}"#;
    let mut c = Character::new("Ann");
    c.coins = 5;
    let before = c.clone();
    let bad = [
        "{".to_owned(),
        r#"{"def":65000}"#.to_owned(),
        r#"{"def":901,"count":0}"#.to_owned(),
        r#"{"def":901,"count":60000}"#.to_owned(),
        strong.to_owned(),
        huge,
    ];
    for (i, b) in bad.iter().enumerate() {
        let d = delivery(i as u64 + 1, &[good.clone(), b.clone()], 3);
        assert_eq!(receive(&mut c, &HERE, &d), Receive::Strange, "{i}");
    }
    let rich = delivery(90, &[], MAX_COINS + 1);
    assert_eq!(receive(&mut c, &HERE, &rich), Receive::Strange);
    assert_eq!(c, before, "nothing taken, nothing to confirm");
    // The next honest one goes on as ever.
    let d = delivery(91, &[good], MAX_COINS);
    assert!(matches!(receive(&mut c, &HERE, &d), Receive::New(i) if i.len() == 1));
    assert_eq!(c.coins, MAX_COINS + 5);
    assert_eq!(unforgotten(&c, &HERE), [91]);
    // A full purse stays full.
    c.coins = u32::MAX - 1;
    receive(&mut c, &HERE, &delivery(92, &[], MAX_COINS));
    assert_eq!(c.coins, u32::MAX);
}

#[test]
fn a_strange_parcel_is_not_fetched_and_holds_nothing_up() {
    let c = Character::new("Ann");
    let parcel = |id, item: &str| Held {
        id,
        goods: Goods {
            items: vec![item.to_owned()],
            coins: 0,
        },
        ..Default::default()
    };
    let good = pack(&Item::new(RED_TONIC, 1)).unwrap();
    let shelf = [parcel(1, r#"{"def":101,"count":9}"#), parcel(2, &good)];
    assert_eq!(next_parcel(&c, &HERE, &shelf, false), Fetch::Take(2));
    assert_eq!(next_parcel(&c, &HERE, &shelf, true), Fetch::NoRoom);
    assert_eq!(next_parcel(&c, &HERE, &shelf[..1], false), Fetch::Strange);
}

#[test]
fn a_strange_parcel_goes_back_once() {
    let c = Character::new("Ann");
    let (me, other) = (PublicId(1), PublicId(2));
    let parcel = |id, from, item: &str| Held {
        id,
        from,
        goods: Goods {
            items: vec![item.to_owned()],
            coins: 0,
        },
        ..Default::default()
    };
    let bad = r#"{"def":101,"count":9}"#;
    let good = pack(&Item::new(RED_TONIC, 1)).unwrap();
    let shelf = [
        parcel(1, other, &good),
        parcel(2, me, bad),
        parcel(3, other, bad),
        parcel(4, PublicId::NONE, bad),
    ];
    let mut tried = std::collections::BTreeSet::new();
    assert_eq!(
        to_send_back(&c, &HERE, &shelf, me, &tried),
        Some((3, other))
    );
    tried.insert(3);
    assert_eq!(to_send_back(&c, &HERE, &shelf, me, &tried), None);
}

/// The way out has the same judge; the way home from one's own journal has none.
#[test]
fn what_nobody_would_take_is_not_sent() {
    let mut odd = Item::new(101, 1);
    odd.ilvl = u16::MAX;
    let mut c = Character::new("Ann");
    c.bag = Default::default();
    c.bag.add(odd.clone()).unwrap();
    c.coins = u32::MAX;
    let before = c.clone();
    let op = || StoreOp::Put {
        to: chest(),
        tag: "chest".into(),
        note: String::new(),
    };
    let r = ask(&mut c, &HERE, "w", 1, &[(0, odd.clone())], 0, op(), 0);
    assert_eq!(r, Err(AskError::Strange));
    let r = ask(&mut c, &HERE, "w", 1, &[], MAX_COINS + 1, op(), 0);
    assert_eq!(r, Err(AskError::TooMuch));
    assert_eq!(c, before);
    assert!(ask(&mut c, &HERE, "w", 1, &[], MAX_COINS, op(), 0).is_ok());
    // Sent by an older build, and refused by the server: it comes back as it was.
    c.bag.take(0);
    c.coop.custody.open[0].req.give = Goods {
        items: vec![pack(&odd).unwrap()],
        coins: MAX_COINS,
    };
    on_answer(&mut c, &HERE, 1, &StoreAnswer::Refused(StoreRefusal::Full)).unwrap();
    assert_eq!((c.bag.get(0), c.coins), (Some(&odd), u32::MAX));
}

/// A save that took such things before: it loads, nothing is thrown away, and every number the
/// game makes of it stays a number.
#[test]
fn a_save_with_absurd_things_in_it_works() {
    let affixes = crate::logic::stats::Stat::ALL
        .into_iter()
        .cycle()
        .take(3000)
        .map(|stat| crate::logic::items::Affix {
            stat,
            value: i32::MAX,
        })
        .collect();
    let mut odd = Item::new(101, u16::MAX);
    odd.rarity = coop_protocol::Rarity::Legendary;
    (odd.ilvl, odd.upgrades, odd.affixes) = (u16::MAX, u8::MAX, affixes);
    let mut low = odd.clone();
    low.def = 201;
    low.upgrades = 0;
    low.affixes.iter_mut().for_each(|a| a.value = i32::MIN);
    let mut c = Character::new("Ann");
    c.coins = u32::MAX;
    c.bag = Default::default();
    c.bag.put_at(0, odd.clone()).unwrap();
    c.bag.put_at(1, low.clone()).unwrap();
    c.equipment
        .insert(coop_protocol::EquipSlot::Weapon, odd.clone());
    c.equipment
        .insert(coop_protocol::EquipSlot::Head, low.clone());
    let mut c = Character::from_json(&c.to_json()).unwrap();
    assert_eq!((c.bag.get(0), c.bag.get(1)), (Some(&odd), Some(&low)));
    let worn: Vec<&Item> = c.equipment.values().collect();
    assert!(worn.contains(&&odd) && worn.contains(&&low));
    for it in [&odd, &low] {
        let _ = (it.power(), it.label(), it.stats());
        let _ = crate::logic::items::tooltip(it, Some(&odd), 1);
        let _ = (
            crate::logic::shop::sell_price_for(&c, it),
            crate::logic::shop::price_for(&c, it),
            crate::logic::market::suggested(&c, it),
            crate::logic::crafting::upgrade_cost_for(&c, it),
            crate::logic::crafting::reroll_cost_for(&c, it),
            crate::logic::crafting::salvage_yield_for(&c, it),
        );
    }
    let p = c.combat();
    assert!(p.combo_damage(true, 2) > 0 && p.damage_taken(100) >= 0);
    c.bag.sort();
    assert!(c.apply_death_penalty() > 0);
    c.earn(u32::MAX);
    assert_eq!(c.coins, u32::MAX);
}

/// World number `world` with these keys on the server 8.
fn here(world: u64, world_key: [u8; 32], server_key: [u8; 32]) -> Here {
    Here {
        info: StoreInfo {
            world_id: world,
            ..INFO
        },
        proven: Some(Keys {
            server: HostPublic(server_key),
            world: HostPublic(world_key),
        }),
    }
}

fn gift_to_the_chest() -> StoreOp {
    StoreOp::Put {
        to: chest(),
        tag: "gift".into(),
        note: String::new(),
    }
}

/// A server that repeats the numbers of a world (anybody who was there knows them), with a key of
/// its own or none: it is another world.
fn impostors() -> [Here; 2] {
    [
        here(7, [66; 32], [66; 32]),
        Here {
            info: INFO,
            proven: None,
        },
    ]
}

#[test]
fn an_impostor_neither_learns_nor_ends_a_request() {
    for bad in impostors() {
        let mut c = Character::new("Ann");
        c.coins = 100;
        ask(&mut c, &HERE, "w", 55, &[], 100, gift_to_the_chest(), 0).unwrap();
        let before = c.clone();
        assert!(unanswered(&c, &bad).is_empty(), "not sent");
        for a in [StoreAnswer::Done, StoreAnswer::Refused(StoreRefusal::Gone)] {
            assert!(on_answer(&mut c, &bad, 55, &a).is_none());
        }
        assert!(!bind(&mut c, &bad, "w"));
        // Under any code, with any number.
        let mut anew = bad;
        anew.info.world_id = 99;
        assert_eq!(abandon_lost(&mut c, &bad, "w"), 0);
        assert_eq!(abandon_lost(&mut c, &anew, "w"), 0);
        assert_eq!(c, before);
        // The world itself still can.
        assert_eq!(unanswered(&c, &HERE).len(), 1);
        assert!(on_answer(&mut c, &HERE, 55, &StoreAnswer::Done).is_some());
    }
}

#[test]
fn an_impostor_cannot_have_a_delivery_taken_twice() {
    for bad in impostors() {
        let mut c = Character::new("Ann");
        c.coins = 0;
        let d = Delivery {
            id: 9,
            goods: Goods {
                items: vec![],
                coins: 10,
            },
            ..Default::default()
        };
        assert_eq!(receive(&mut c, &HERE, &d), Receive::New(vec![]));
        assert!(unforgotten(&c, &bad).is_empty());
        forget(&mut c, &bad, &[9]);
        assert_eq!(receive(&mut c, &HERE, &d), Receive::Again);
        assert_eq!(c.coins, 10);
    }
    let mut c = Character::new("Ann");
    let before = c.clone();
    let d = Delivery {
        id: 1,
        ..Default::default()
    };
    assert_eq!(receive(&mut c, &impostors()[1], &d), Receive::Unproven);
    assert_eq!(c, before);
}

/// Servers without end that take requests and never answer, or send deliveries and never forget
/// them, take nothing from the custody of others.
#[test]
fn other_worlds_do_not_use_up_the_room() {
    let mut c = Character::new("Ann");
    c.coins = 1000;
    let put = gift_to_the_chest;
    ask(&mut c, &HERE, "w", 1, &[], 5, put(), 0).unwrap();
    let d = |id| Delivery {
        id,
        ..Default::default()
    };
    receive(&mut c, &HERE, &d(1));
    let mut id = 100;
    for w in 0..40u8 {
        let there = here(7, [100 + w; 32], [100 + w; 32]);
        for n in 0..MAX_OPEN {
            id += 1;
            let op = StoreOp::Take {
                from: Place::Player(who(0).player),
                held: id,
            };
            let r = ask(&mut c, &there, "w", id, &[], 0, op.clone(), 0);
            assert!(r.is_ok(), "world {w}, request {n}: {r:?}");
        }
        let op = StoreOp::Take {
            from: chest(),
            held: 1,
        };
        let odd = Held {
            id: 5,
            goods: Goods {
                items: vec!["{".into()],
                coins: 0,
            },
            from: who(1).player,
            ..Default::default()
        };
        let back = |h| to_send_back(&c, h, std::slice::from_ref(&odd), who(0).player, &[].into());
        assert_eq!(back(&there), None, "no room there");
        assert!(back(&HERE).is_some(), "but here");
        assert_eq!(
            ask(&mut c, &there, "w", 2, &[], 0, op, 0),
            Err(AskError::Busy),
            "enough for one world"
        );
        for _ in 0..300 {
            id += 1;
            receive(&mut c, &there, &d(id));
        }
    }
    let custody = &c.coop.custody;
    assert!(custody.open.len() <= MAX_OPEN_ALL && custody.saved.len() <= MAX_SAVED_ALL);
    assert_eq!(unanswered(&c, &HERE).len(), 1, "never thrown out");
    assert_eq!(receive(&mut c, &HERE, &d(1)), Receive::Again);
    ask(&mut c, &HERE, "w", 3, &[], 5, put(), 0).unwrap();
    // What hands something over is never thrown out, wherever.
    let mut c = Character::new("Ann");
    c.coins = 1000;
    for n in 0..MAX_OPEN_ALL {
        let w = (n / MAX_OPEN) as u8 + 100;
        let there = here(7, [w; 32], [w; 32]);
        ask(&mut c, &there, "w", 1 + n as u64, &[], 1, put(), 0).unwrap();
    }
    let r = ask(&mut c, &HERE, "w", 999, &[], 1, put(), 0);
    assert_eq!((r, c.coins), (Err(AskError::Busy), 744));
}

/// What a save says from before there were keys: the world's number is believed once more.
#[test]
fn old_entries_belong_to_the_key_that_first_comes_with_their_number() {
    let mut c = Character::new("Ann");
    c.coins = 100;
    for (id, there) in [(1, HERE), (2, here(70, [70; 32], [80; 32]))] {
        ask(&mut c, &there, "w", id, &[], 5, gift_to_the_chest(), 0).unwrap();
        let d = Delivery {
            id,
            ..Default::default()
        };
        receive(&mut c, &there, &d);
    }
    let mut json: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
    let custody = find(&mut json, "custody");
    for o in custody["open"].as_array_mut().unwrap() {
        let o = o.as_object_mut().unwrap();
        assert!(o.remove("world_key").is_some() && o.remove("server_key").is_some());
    }
    assert_eq!(custody["saved"], serde_json::json!([[7, 1], [70, 2]]));
    custody.as_object_mut().unwrap().remove("saved_keys");
    let mut c = Character::from_json(&json.to_string()).unwrap();
    assert!(c.coop.custody.open.iter().all(|o| o.world_key.is_none()));
    assert_eq!(c.coop.custody.saved.len(), 2);
    // Without a proof there is nothing to bind to. Under another code the world's number says
    // nothing about a request.
    let old = c.clone();
    assert!(!bind(&mut c, &impostors()[1], "w"));
    assert_eq!(c, old);
    c.coop.custody.saved.clear();
    assert!(!bind(&mut c, &HERE, "elsewhere"));
    assert_eq!(abandon_lost(&mut c, &HERE, "elsewhere"), 0);
    assert!(unanswered(&c, &HERE).is_empty());
    let mut c = old;
    assert!(
        bind(&mut c, &HERE, "w") && !bind(&mut c, &HERE, "w"),
        "once"
    );
    let mut c = Character::from_json(&c.to_json()).unwrap();
    let keys: Vec<_> = c.coop.custody.saved.iter().map(|s| s.world_key).collect();
    assert_eq!(keys, [Some(KEYS.world), None], "the other world's waits");
    let impostor = impostors()[0];
    assert!(unanswered(&c, &impostor).is_empty() && unforgotten(&c, &impostor).is_empty());
    assert_eq!(unanswered(&c, &HERE).len(), 1);
    // An old request of a world its server (by its number) has made anew comes back.
    assert_eq!(abandon_lost(&mut c, &HERE, "w"), 1);
    assert_eq!(c.coins, 95);
}

/// The first value under `key`, however deep.
fn find<'a>(v: &'a mut serde_json::Value, key: &str) -> &'a mut serde_json::Value {
    fn path(v: &serde_json::Value, key: &str) -> Option<String> {
        let o = v.as_object()?;
        if o.contains_key(key) {
            return Some(format!("/{key}"));
        }
        o.iter()
            .find_map(|(k, v)| Some(format!("/{k}{}", path(v, key)?)))
    }
    let p = path(v, key).unwrap();
    v.pointer_mut(&p).unwrap()
}

/// A request without a code (from before it was written down) is known by the number alone.
#[test]
fn an_old_request_without_a_code_is_found_by_its_number() {
    let mut c = Character::new("Ann");
    ask(&mut c, &HERE, "", 1, &[], 0, gift_to_the_chest(), 0).unwrap();
    (
        c.coop.custody.open[0].world_key,
        c.coop.custody.open[0].server_key,
    ) = (None, None);
    assert!(bind(&mut c, &HERE, "w"));
    assert_eq!(unanswered(&c, &HERE).len(), 1);
}

/// A request for a parcel open in another world, by chance or on purpose under the same number,
/// hides nothing that lies here.
#[test]
fn a_parcel_of_another_world_hides_none_here() {
    let mut c = Character::new("Ann");
    let there = here(70, [70; 32], [80; 32]);
    let op = StoreOp::Take {
        from: Place::Player(who(0).player),
        held: 5,
    };
    ask(&mut c, &there, "w", 1, &[], 0, op.clone(), 0).unwrap();
    let shelf = [Held {
        id: 5,
        note: "hello".into(),
        ..Default::default()
    }];
    assert_eq!(next_parcel(&c, &there, &shelf, false), Fetch::Nothing);
    assert_eq!(next_parcel(&c, &HERE, &shelf, false), Fetch::Take(5));
    ask(&mut c, &HERE, "w", 2, &[], 0, op, 0).unwrap();
    assert_eq!(next_parcel(&c, &HERE, &shelf, false), Fetch::Nothing);
}

#[test]
fn without_a_proof_a_kept_world_is_none() {
    use coop_protocol::secure::Role;
    use coop_protocol::{HostKey, Transcript};
    let t = Transcript::of(b"a", b"b");
    let server = HostKey([1; 32]).sign(Role::Server, &t);
    let world = Some(HostKey([2; 32]).sign(Role::World, &t));
    let proof = |world| Some(HostProof { server, world });
    let (h, unproven) = Here::new(INFO, proof(world).as_ref(), true);
    assert!(!unproven && h.info == INFO && h.proven.is_some());
    for p in [None, proof(None)] {
        let (mut h, unproven) = Here::new(INFO, p.as_ref(), true);
        assert!(unproven && h.info.state == StoreState::Off && h.proven.is_none());
        h.changed(StoreState::Kept);
        assert!(!h.info.works(), "not later either");
    }
    // Honest servers that prove no world: they keep none, or not this one.
    for state in [StoreState::Off, StoreState::Full, StoreState::Unreadable] {
        let (h, unproven) = Here::new(StoreInfo { state, ..INFO }, proof(None).as_ref(), true);
        assert!(!unproven && h.info.state == state);
    }
    // Who joined without a key still reads what the server does with the world.
    let (mut h, unproven) = Here::new(INFO, None, false);
    assert!(!unproven && h.info.works());
    h.changed(StoreState::Trouble);
    assert_eq!(h.info.state, StoreState::Trouble);
    let mut c = Character::new("Ann");
    let r = ask(&mut c, &HERE, "w", 1, &[], 0, gift_to_the_chest(), 0);
    assert!(r.is_ok());
    h.changed(StoreState::Kept);
    let r = ask(&mut c, &h, "w", 2, &[], 0, gift_to_the_chest(), 0);
    assert_eq!(r, Err(AskError::NoStore));
}

/// An older game opens the save too: `saved` is what it was, and only the keys are extra.
#[test]
fn an_older_game_still_reads_what_is_saved() {
    let key = HostPublic([7; 32]);
    let saved = |id, world_key| Saved {
        world: 9,
        id,
        world_key,
    };
    let c = Custody {
        saved: vec![saved(1, None), saved(2, Some(key))],
        ..Default::default()
    };
    let mut v = serde_json::to_value(&c).unwrap();
    assert_eq!(v["saved"], serde_json::json!([[9, 1], [9, 2]]));
    assert_eq!(serde_json::from_value::<Custody>(v.clone()).unwrap(), c);
    // It writes the save without what it doesn't know: then those are old entries.
    v.as_object_mut().unwrap().remove("saved_keys");
    v["saved"].as_array_mut().unwrap().remove(0);
    let back: Custody = serde_json::from_value(v).unwrap();
    assert_eq!(back.saved, [saved(2, None)]);
}

/// A parcel no game takes, on its way to be thrown away: the request, and the delivery that comes.
fn thrown_away(c: &mut Character) -> Delivery {
    let odd = delivery(77, &["{}".to_owned()], 5);
    assert_eq!(receive(c, &HERE, &odd), Receive::Strange, "stays there");
    let take = StoreOp::Take {
        from: Place::Player(who(0).player),
        held: odd.id,
    };
    ask(c, &HERE, "w", 1, &[], 0, take, 0).unwrap();
    discard(c, 1);
    odd
}

/// Quitting and starting again: only the save is left.
fn restarted(c: &Character) -> Character {
    let json = serde_json::to_string(&c.coop.custody).unwrap();
    let mut back = c.clone();
    back.coop.custody = serde_json::from_str(&json).unwrap();
    back
}

#[test]
fn what_is_thrown_away_is_confirmed_until_the_server_hears_it() {
    for (answer_first, restart) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut c = Character::new("Ann");
        let (coins, bag) = (c.coins, c.bag.clone());
        let odd = thrown_away(&mut c);
        let done = |c: &mut Character| on_answer(c, &HERE, 1, &StoreAnswer::Done).is_some();
        if answer_first {
            assert!(done(&mut c));
        }
        if restart {
            c = restarted(&c);
        }
        assert_eq!(receive(&mut c, &HERE, &odd), Receive::Again);
        // The confirmation is lost (too many at once, or the disk is in trouble), and we go.
        c = restarted(&c);
        assert_eq!(unforgotten(&c, &HERE), [odd.id], "said again");
        assert_eq!(receive(&mut c, &HERE, &odd), Receive::Again);
        if !answer_first {
            assert!(done(&mut c));
        }
        assert_eq!(c.coop.custody.saved.len(), 1);
        assert_eq!((c.coins, &c.bag), (coins, &bag), "nothing of it is taken");
        forget(&mut c, &HERE, &[odd.id]);
        assert_eq!(c.coop.custody, Custody::default());
    }
}

/// Sixty-four of them, and a server that hears only every third confirmation.
#[test]
fn thrown_away_parcels_never_stay_for_good() {
    let mut c = Character::new("Ann");
    let mut there: Vec<Delivery> = Vec::new();
    for id in 1..=64 {
        let mut d = delivery(id, &["{}".to_owned()], 0);
        d.tag = "gift".into();
        let take = StoreOp::Take {
            from: Place::Player(who(0).player),
            held: id,
        };
        ask(&mut c, &HERE, "w", 1000 + id, &[], 0, take, 0).unwrap();
        discard(&mut c, 1000 + id);
        on_answer(&mut c, &HERE, 1000 + id, &StoreAnswer::Done).unwrap();
        assert_eq!(receive(&mut c, &HERE, &d), Receive::Again);
        if id % 3 != 0 {
            there.push(d);
        } else {
            forget(&mut c, &HERE, &[id]);
        }
    }
    let ids = unforgotten(&c, &HERE);
    there.retain(|d| !ids.contains(&d.id));
    assert!(there.is_empty(), "{there:?}");
}

#[test]
fn a_parcel_that_is_right_after_all_is_not_thrown_away() {
    let mut c = Character::new("Ann");
    let coins = c.coins;
    let take = StoreOp::Take {
        from: Place::Player(who(0).player),
        held: 5,
    };
    ask(&mut c, &HERE, "w", 1, &[], 0, take, 0).unwrap();
    discard(&mut c, 1);
    assert_eq!(
        receive(&mut c, &HERE, &delivery(5, &[], 9)),
        Receive::New(vec![])
    );
    assert_eq!(c.coins, coins + 9);
}

/// A hundred thousand deliveries in a frame, and on for ten seconds: the disk is asked four times
/// a second, and every delivery is confirmed after a save.
#[test]
fn a_stream_of_deliveries_is_saved_together() {
    let mut w = Confirms::default();
    let (mut saves, mut told) = (0, BTreeSet::new());
    for id in 0..100_000 {
        w.add(id);
    }
    for frame in 0..600u64 {
        w.add(frame % 7);
        w.add(200_000 + frame);
        if w.start(frame as f32 / 60.0) {
            saves += 1;
            told.extend(w.saved());
        }
    }
    assert!((35..=41).contains(&saves), "{saves}");
    if w.start(11.0) {
        told.extend(w.saved());
    }
    assert_eq!(told.len(), 100_600);
    // Nothing to say, nothing to save; the first one after a quiet time is not kept waiting.
    assert!(!w.start(20.0));
    w.add(1);
    assert!(w.start(20.0));
    // The disk didn't take it: again when asked to, with the same ones.
    assert!(!w.start(30.0));
    w.again();
    assert!(w.start(33.0));
    assert_eq!(w.saved(), [1]);
    w.again();
    assert!(!w.start(40.0));
}
