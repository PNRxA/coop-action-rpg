//! The market and the friends' chest (hub stations; docs/MARKET.md): their screens inside the
//! shared station layout of `game/station.rs`, and what the server tells about them. What may be
//! put up and for how much is `logic/market.rs`; every action is a request to the server that
//! keeps the world (`game/custody.rs`), which saves the character before anything is sent.
//!
//! Test hooks (they do what a player would): `--market-sell=ITEM:COUNT:PRICE[,...]` gives things
//! and puts them up, `--market-buy=N` buys the N cheapest things of others, `--market-collect`
//! fetches the coins, `--market-coins=N` fills the purse, `--chest-put=ITEM:COUNT`,
//! `--chest-take=N`, `--chest-gift=NAME:ITEM:COUNT`; `--market-crash=asked|saved` ends the process
//! like a crash once a request is saved and sent / once a delivery is saved, before it is confirmed.

use coop_protocol::market::{MAX_LISTINGS_EACH, chest};
use coop_protocol::{
    ChestAct, ChestLine, ClientMsg, Delivery, Held, KnownPlayer, MarketNews, MarketSale,
    MarketView, Place, PublicId, ServerMsg, StoreAnswer, StoreOp, StoreState,
};
use godot::classes::Os;
use godot::prelude::*;

use super::econ::{server_now, ui_event};
use super::station::{Act, Entry, Icon, Key, PriceTo, Screen};
use super::{Game, Session};
use crate::logic::custody::unpack;
use crate::logic::inventory::{Show, View, order};
use crate::logic::items::Item;
use crate::logic::market::{self, Ask, Filter, Good};
use crate::logic::online;
use crate::logic::plausible;
use crate::nodes::theme;

/// The tabs of `Screen::Market`.
const TAB_BROWSE: usize = 0;
const TAB_SELL: usize = 1;
const TAB_STALL: usize = 2;
const TAB_SOLD: usize = 3;
/// The tabs of `Screen::Chest`.
const TAB_TAKE: usize = 0;
const TAB_PUT: usize = 1;
const TAB_GIFT: usize = 2;
/// Paying more than this many times what a thing is worth is asked twice.
const DEAR_TIMES: u32 = 3;

/// Whether the server can hold anything for us, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Keeper {
    #[default]
    Alone,
    /// The connection is gone.
    Offline,
    /// The server doesn't keep worlds (`--no-store`, or not this one).
    Off,
    /// It can't write at the moment.
    Trouble,
    /// It doesn't know who we are (no player key).
    Nobody,
    Works,
}

impl Keeper {
    fn of(s: &Session) -> Self {
        let st = &s.store;
        match (s.my_id, st.info.state) {
            (None, _) if s.online.target.is_some() => Keeper::Offline,
            (None, _) => Keeper::Alone,
            (_, StoreState::Trouble) => Keeper::Trouble,
            (_, StoreState::Kept) if st.who.is_none() => Keeper::Nobody,
            (_, StoreState::Kept) => Keeper::Works,
            _ => Keeper::Off,
        }
    }

    /// The headline of an empty screen.
    fn title(self) -> &'static str {
        match self {
            Keeper::Alone => "Needs other players",
            Keeper::Offline => "Not connected",
            Keeper::Off => "This server keeps nothing",
            Keeper::Trouble => "The server can't save right now",
            Keeper::Nobody => "The server doesn't know you",
            Keeper::Works => "",
        }
    }

    /// `waits`: where the things are while there is no connection.
    fn why(self, chest: bool, waits: &str) -> String {
        let what = if chest { "The chest" } else { "The market" };
        match self {
            Keeper::Alone => format!(
                "You are playing on your own. {what} is shared by the players of an online world, \
                 and its server looks after the things in it.\n\nHost or join a world from the \
                 title screen to use it."
            ),
            Keeper::Offline => format!(
                "The connection is gone, and {} is on the other side. {waits}",
                what.to_lowercase()
            ),
            Keeper::Off => format!(
                "{what} needs a server that keeps its worlds. This one runs without storage, or \
                 has no room for this world: whoever hosts it can change that."
            ),
            Keeper::Trouble => format!(
                "The server's disk takes nothing at the moment, so it promises nothing either. \
                 What is in {} is safe. Try again later.",
                what.to_lowercase()
            ),
            Keeper::Nobody => format!(
                "{what} needs to know whose things are whose. Either this world already knows as \
                 many players as it can (whoever hosts it can start another), or your player key \
                 can't be kept on this computer: is its disk full, or the folder read-only?"
            ),
            Keeper::Works => String::new(),
        }
    }
}

/// What is being put up, given another price or put into the chest: the row it belongs to, how
/// many (of coins too), the price.
#[derive(Debug, Clone, PartialEq)]
struct Draft {
    key: Key,
    count: u32,
    price: u32,
}

/// The market and the chest as this client sees them (on `Game`: the screens work while the
/// session is out).
#[derive(Default)]
pub(super) struct MarketUi {
    keeper: Keeper,
    /// Where the things are when the world is out of reach.
    waits: String,
    /// Who we are in this world.
    me: PublicId,
    goods: Vec<Good>,
    coins: u32,
    sold: u32,
    sales: Vec<MarketSale>,
    /// The chest and its log.
    held: Vec<Held>,
    log: Vec<ChestLine>,
    /// Who else belongs to this world, last seen first; whom the next gift is for.
    people: Vec<KnownPlayer>,
    to: usize,
    filter: Filter,
    draft: Option<Draft>,
    /// To be sent on the next tick (looks; everything else goes through `store_ask`).
    outbox: Vec<ClientMsg>,
    /// The screen shows something that has changed.
    dirty: bool,
    test: Option<MarketTest>,
}

#[derive(Default)]
struct MarketTest {
    sell: Vec<(u16, u16, u32)>,
    put: Vec<(u16, u16)>,
    gift: Option<(String, u16, u16)>,
    take: u32,
    buy: u32,
    coins: u32,
    collect: bool,
    crash: String,
    looked: bool,
    t: f32,
    beat: u64,
}

impl MarketTest {
    fn from_args() -> Self {
        let mut t = Self::default();
        for a in Os::singleton().get_cmdline_user_args().as_slice() {
            let a = a.to_string();
            let n = |v: &str| -> Vec<u32> { v.split(':').filter_map(|x| x.parse().ok()).collect() };
            if let Some(v) = a.strip_prefix("--market-sell=") {
                for one in v.split(',') {
                    if let [item, count, price] = n(one)[..] {
                        t.sell.push((item as u16, count as u16, price));
                    }
                }
            } else if let Some(v) = a.strip_prefix("--chest-put=") {
                if let [item, count] = n(v)[..] {
                    t.put.push((item as u16, count as u16));
                }
            } else if let Some(v) = a.strip_prefix("--chest-gift=") {
                let who = v.split(':').next().unwrap_or_default();
                if let [item, count] = n(v)[..] {
                    t.gift = Some((who.to_owned(), item as u16, count as u16));
                }
            } else if let Some(v) = a.strip_prefix("--chest-take=") {
                t.take = v.parse().unwrap_or(0);
            } else if let Some(v) = a.strip_prefix("--market-buy=") {
                t.buy = v.parse().unwrap_or(0);
            } else if let Some(v) = a.strip_prefix("--market-coins=") {
                t.coins = v.parse().unwrap_or(0);
            } else if a == "--market-collect" {
                t.collect = true;
            } else if let Some(v) = a.strip_prefix("--market-crash=") {
                v.clone_into(&mut t.crash);
            }
        }
        t
    }
}

fn waits(s: &Session) -> String {
    let target = s.online.target.as_ref();
    target.map_or_else(String::new, |t| online::goods_wait(t, &s.online.host))
}

fn coins(n: u32) -> String {
    if n == 1 {
        "1 coin".to_owned()
    } else {
        format!("{n} coins")
    }
}

fn label_of(json: &str) -> String {
    serde_json::from_str::<Item>(json).map_or_else(|_| "something".to_owned(), |it| it.label())
}

/// A parcel in a few words.
fn goods_text(items: &[Item], n: u32) -> String {
    let mut parts: Vec<String> = items.iter().map(Item::label).collect();
    if n > 0 || parts.is_empty() {
        parts.push(coins(n));
    }
    parts.join(", ")
}

impl MarketUi {
    fn good(&self, id: u64) -> Option<&Good> {
        self.goods.iter().find(|g| g.id == id)
    }

    fn mine(&self) -> impl Iterator<Item = &Good> {
        self.goods.iter().filter(|g| g.seller == self.me)
    }

    fn others(&self) -> impl Iterator<Item = &Good> {
        self.goods.iter().filter(|g| g.seller != self.me)
    }

    /// Whom a gift would be for.
    fn friend(&self) -> Option<&KnownPlayer> {
        self.people.get(self.to % self.people.len().max(1))
    }
}

impl Game {
    // -- what the server says -----------------------------------------------------------------

    /// We joined a world: nothing of the last one counts here.
    pub(super) fn market_on_welcome(&mut self, s: &Session) {
        let ui = &mut self.rpg.market;
        *ui = MarketUi {
            test: ui.test.take(),
            filter: ui.filter,
            keeper: Keeper::of(s),
            me: s.store.who,
            dirty: true,
            ..Default::default()
        };
    }

    /// Whether `msg` was about the market or the chest.
    pub(super) fn market_on_msg(&mut self, s: &mut Session, msg: ServerMsg) {
        let ui = &mut self.rpg.market;
        ui.dirty = true;
        match msg {
            ServerMsg::Market(MarketView {
                goods,
                coins,
                sold,
                sales,
            }) => {
                ui.goods = goods.iter().filter_map(Good::of).collect();
                (ui.coins, ui.sold, ui.sales) = (coins, sold, sales);
                godot_print!(
                    "[market] on offer {} (ours {}), {} coins wait from {sold} sales",
                    ui.goods.len(),
                    ui.mine().count(),
                    ui.coins
                );
            }
            ServerMsg::MarketNews(MarketNews {
                sale,
                coins: n,
                sold,
            }) => {
                let text = match sale {
                    Some(x) => {
                        ui_event("market_sold");
                        let (what, price) = (label_of(&x.item), coins(x.price));
                        format!("Market: {} bought {what} for {price}", x.buyer_name)
                    }
                    None => format!(
                        "Sold at the market: {}. {} wait for you there",
                        if sold == 1 {
                            "1 thing".to_owned()
                        } else {
                            format!("{sold} things")
                        },
                        coins(n)
                    ),
                };
                godot_print!("[market] news: {n} coins wait from {sold} sales");
                s.toast(text);
            }
            ServerMsg::ChestLog { lines } => ui.log = lines,
            _ => {}
        }
    }

    /// The chest's contents, and who belongs to this world (`game/custody.rs` hears both).
    pub(super) fn market_on_shelf(&mut self, place: &Place, held: &[Held]) {
        if *place == chest() {
            self.rpg.market.held = held.to_vec();
            self.rpg.market.dirty = true;
        }
    }

    pub(super) fn market_on_page(&mut self, players: &[KnownPlayer]) {
        let ui = &mut self.rpg.market;
        let kept = ui.friend().map(|p| p.who);
        ui.people = players.iter().filter(|p| p.who != ui.me).cloned().collect();
        let at = ui.people.iter().position(|p| Some(p.who) == kept);
        ui.to = at.unwrap_or(0);
        ui.dirty = true;
    }

    /// One of our requests has its final answer.
    pub(super) fn market_answered(&mut self, s: &mut Session, op: &StoreOp, a: &StoreAnswer) {
        let ok = *a == StoreAnswer::Done;
        let text = match op {
            StoreOp::MarketList { price } if ok => format!("On offer now for {}", coins(*price)),
            StoreOp::MarketList { .. } => "The market has no room: it is back in your bag".into(),
            StoreOp::MarketBuy { .. } if !ok => {
                "Somebody was faster, or the price changed: your coins are back".into()
            }
            StoreOp::MarketPrice { price, .. } if ok => format!("Now for {}", coins(*price)),
            StoreOp::MarketPrice { .. } | StoreOp::MarketCancel { .. } if !ok => {
                "It was sold just now".into()
            }
            StoreOp::Put { to, .. } if ok && *to == chest() => "It is in the chest".into(),
            StoreOp::Put { tag, .. } if ok && tag == "gift" => {
                "Left for them: they get it when they are here".into()
            }
            StoreOp::Put { to, tag, .. } if !ok && (*to == chest() || tag == "gift") => {
                "The server had no place for it: it is back in your bag".into()
            }
            StoreOp::Take { from, .. } if !ok && *from == chest() => "Somebody was faster".into(),
            StoreOp::MarketCollect if !ok => "There are no coins waiting any more".into(),
            _ => return,
        };
        godot_print!("[market] {op:?}: {a:?}");
        ui_event(if ok { "market_list" } else { "ui_error" });
        self.market_tell(s, text);
    }

    /// Goods for us are in the character (saved right after this).
    pub(super) fn market_received(&mut self, s: &mut Session, d: &Delivery, items: &[Item]) {
        // (Whatever it is, the bag on the screen has changed.)
        self.rpg.market.dirty = true;
        let from_other = d.from != s.store.who;
        market::received(&mut self.character, items, from_other);
        let what = goods_text(items, d.goods.coins);
        let text = match d.tag.as_str() {
            "market/bought" => format!("Bought {what} from {} for {}c", d.from_name, d.note),
            "market/back" => format!("{what} is back in your bag"),
            "market/expired" => format!("Nobody bought it in a month: {what} is back"),
            "market/coins" => format!("{what} from the market"),
            // (A gift says so itself, `store_received`.)
            "gift" if !from_other => format!("Took {what}"),
            "chest" => format!("Took {what} from the chest"),
            _ => return,
        };
        godot_print!(
            "[market] got `{}`: {what}, coins={}",
            d.tag,
            self.character.coins
        );
        let sound = match d.tag.as_str() {
            "market/bought" => "market_bought",
            "market/coins" => "market_sold",
            _ => "market_take",
        };
        ui_event(sound);
        self.market_tell(s, text);
    }

    /// News of our own doing: on the screen if it is open, else on the HUD.
    pub(super) fn market_tell(&mut self, s: &mut Session, text: String) {
        self.rpg.market.dirty = true;
        if self.market_is_open() {
            godot_print!("[ui] Market: {text}");
            self.station_say(text);
        } else {
            s.toast(text);
        }
    }

    fn market_is_open(&self) -> bool {
        self.station_screen().is_some_and(Screen::is_market)
    }

    /// One of the two screens opens: how things stand, and tell us when they change.
    pub(super) fn market_opened(&mut self, s: &Session, screen: Screen) {
        let ui = &mut self.rpg.market;
        ui.keeper = Keeper::of(s);
        ui.waits = waits(s);
        ui.draft = None;
        ui.outbox.extend(looks(screen, true));
    }

    pub(super) fn market_closed(&mut self, screen: Screen) {
        self.rpg.market.outbox.extend(looks(screen, false));
    }

    pub(super) fn market_tick(&mut self, s: &mut Session, dt: f32) {
        let keeper = Keeper::of(s);
        if self.rpg.market.keeper != keeper {
            self.rpg.market.keeper = keeper;
            self.rpg.market.waits = waits(s);
            self.rpg.market.dirty = true;
        }
        self.market_test(s, dt);
        for m in std::mem::take(&mut self.rpg.market.outbox) {
            s.send(m);
        }
        if std::mem::take(&mut self.rpg.market.dirty) && self.market_is_open() {
            self.station_refresh();
        }
    }

    // -- the screens --------------------------------------------------------------------------

    /// Text of the buttons above the list.
    pub(super) fn market_bar(&self, screen: Screen, tab: usize) -> Vec<String> {
        let ui = &self.rpg.market;
        match (screen, tab) {
            _ if ui.keeper != Keeper::Works => Vec::new(),
            (Screen::Market, TAB_BROWSE) if ui.others().next().is_some() => {
                Ask::ALL.iter().map(|a| ui.filter.label(*a)).collect()
            }
            (Screen::Chest, TAB_GIFT) => {
                let to = ui.friend().map(|p| format!("A gift for {}", p.name));
                to.into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn market_bar_press(&mut self, screen: Screen, n: usize) {
        let i = godot::classes::Input::singleton();
        let back = i.is_action_pressed("ability_mod") || i.is_key_pressed(godot::global::Key::CTRL);
        let ui = &mut self.rpg.market;
        if screen == Screen::Chest {
            let all = ui.people.len().max(1);
            ui.to = (ui.to + if back { all - 1 } else { 1 }) % all;
        } else {
            let mut f = ui.filter;
            let items: Vec<&Item> = ui.others().map(|g| &g.item).collect();
            f.cycle(Ask::ALL[n.min(Ask::ALL.len() - 1)], &items, back);
            ui.filter = f;
        }
        ui_event("ui_move");
    }

    pub(super) fn market_tab_label(&self, screen: Screen, tab: usize, name: &str) -> String {
        let ui = &self.rpg.market;
        match (screen, tab, ui.mine().count()) {
            (Screen::Market, TAB_STALL, n) if n > 0 => format!("{name} {n}"),
            (Screen::Market, TAB_SOLD, _) if ui.sold > 0 => format!("{name} +{}", ui.sold),
            _ => name.to_owned(),
        }
    }

    pub(super) fn market_tab_opened(&mut self) {
        self.rpg.market.draft = None;
    }

    /// Listings we asked for and what is on its way.
    fn market_asked(&self, id: u64) -> bool {
        self.character
            .coop
            .custody
            .open
            .iter()
            .any(|o| match o.req.op {
                StoreOp::MarketBuy { listing }
                | StoreOp::MarketCancel { listing }
                | StoreOp::MarketPrice { listing, .. } => listing == id,
                StoreOp::Take { held, .. } => held == id,
                _ => false,
            })
    }

    pub(super) fn market_entries(&self, screen: Screen, tab: usize) -> Vec<Entry> {
        let c = &self.character;
        let ui = &self.rpg.market;
        let row = |key: Key, it: &Item, right: String| {
            Entry::new(key, it.label(), right)
                .icon(Icon::Item(it.def))
                .color(theme::rarity_color(it.rarity))
        };
        if ui.keeper != Keeper::Works {
            return vec![Entry::header(ui.keeper.title())];
        }
        let mut out = Vec::new();
        match (screen, tab) {
            (Screen::Market, TAB_BROWSE) => {
                let all = ui.others().count();
                let goods = ui.filter.view(ui.others(), c.combat_level());
                out.push(Entry::header(match (all, goods.len()) {
                    (0, _) => "Nobody offers anything yet".to_owned(),
                    (_, 0) => "Nothing like that is on offer".to_owned(),
                    (_, n) => format!("On offer {n} of {all}"),
                }));
                for g in goods {
                    let asked = self.market_asked(g.id);
                    let right = if asked {
                        "asked".to_owned()
                    } else {
                        format!("{}c", g.price)
                    };
                    let mut e = row(Key::Good(g.id), &g.item, right);
                    if asked {
                        e = e.color(theme::dim());
                    }
                    out.push(e.poor(!asked && c.coins < g.price));
                }
            }
            (Screen::Market, TAB_STALL) => {
                let n = ui.mine().count();
                out.push(Entry::header(if n == 0 {
                    "Your stall is empty".to_owned()
                } else {
                    format!("On offer {n}/{MAX_LISTINGS_EACH}")
                }));
                for g in ui.mine() {
                    out.push(row(Key::Listing(g.id), &g.item, format!("{}c", g.price)));
                }
            }
            (Screen::Market, TAB_SOLD) => {
                if ui.coins > 0 {
                    let e =
                        Entry::new(Key::Till, "Coins waiting for you", format!("{}c", ui.coins));
                    out.push(e.color(theme::COL_COIN));
                }
                out.push(Entry::header(if ui.sales.is_empty() {
                    "Nothing sold yet"
                } else {
                    "Sold, newest first"
                }));
                for (i, x) in ui.sales.iter().enumerate() {
                    if let Ok(it) = serde_json::from_str::<Item>(&x.item) {
                        out.push(row(Key::Sale(i), &it, format!("+{}c", x.price)));
                    }
                }
            }
            (Screen::Chest, TAB_TAKE) => {
                out.push(Entry::header(if ui.held.is_empty() {
                    "The chest is empty".to_owned()
                } else {
                    format!("In the chest {}", ui.held.len())
                }));
                let rows = self.chest_view(Self::list_view(screen));
                if rows.is_empty() && !ui.held.is_empty() {
                    out.push(Entry::header("Nothing of this kind"));
                }
                for (h, found) in rows {
                    let right = if self.market_asked(h.id) {
                        "asked".to_owned()
                    } else {
                        // (Whole in the details.)
                        h.from_name.chars().take(10).collect()
                    };
                    let Some(items) = found else {
                        let e = Entry::new(Key::Held(h.id), "Something odd", right);
                        out.push(e.color(theme::dim()));
                        continue;
                    };
                    let text = goods_text(&items, h.goods.coins);
                    let mut e = Entry::new(Key::Held(h.id), text, right);
                    e = match items.first() {
                        Some(it) => e
                            .icon(Icon::Item(it.def))
                            .color(theme::rarity_color(it.rarity)),
                        None => e.color(theme::COL_COIN),
                    };
                    out.push(e);
                }
            }
            // What the bag holds: to sell, to put in, to give.
            (_, TAB_SELL | TAB_GIFT) => {
                let sell = screen == Screen::Market;
                if tab == TAB_GIFT && !sell && ui.people.is_empty() {
                    return vec![Entry::header("Nobody else has been here yet")];
                }
                let listed = ui.mine().count();
                if !sell {
                    let e = Entry::new(Key::CoinsIn, "Coins", format!("{}c", c.coins));
                    out.push(e.color(theme::COL_COIN));
                }
                let view = if sell {
                    Self::bag_order()
                } else {
                    Self::list_view(screen)
                };
                let rows = c.bag.view(view);
                let shown = super::menus::items_shown(view, rows.len(), c.bag.used());
                let mut title = format!("Bag: {shown}");
                if sell {
                    title.push_str(&format!(" - stall {listed}/{MAX_LISTINGS_EACH}"));
                }
                out.push(Entry::header(title));
                for (i, it) in rows.iter().filter_map(|i| Some((*i, c.bag.get(*i)?))) {
                    let ok = if sell {
                        market::can_list(c, i, 1, listed).is_ok()
                    } else {
                        market::can_part(c, i, 1).is_ok()
                    };
                    let right = match (ok, sell) {
                        (false, _) => "-".to_owned(),
                        (_, true) => format!("~{}c", market::suggested(c, it)),
                        _ => String::new(),
                    };
                    let e = row(Key::Bag(i), it, right);
                    out.push(if ok { e } else { e.color(theme::dim()) });
                }
            }
            _ => {
                if ui.log.is_empty() {
                    out.push(Entry::header("Nobody has used the chest yet"));
                }
                // (The times as headings: a line has no room for one beside two names.)
                let (now, mut last) = (server_now(), String::new());
                for (i, l) in ui.log.iter().enumerate() {
                    let when = market::ago(l.at, now);
                    if when != last {
                        out.push(Entry::header(when.clone()));
                        last = when;
                    }
                    out.push(Entry::new(Key::Line(i), line_text(l), ""));
                }
            }
        }
        out
    }

    /// What lies in the chest as `view` shows it: by the first thing in each parcel. Coins and what can't
    /// be right come after the things, and count as other.
    fn chest_view(&self, view: View) -> Vec<(&Held, Option<Vec<Item>>)> {
        let held = &self.rpg.market.held;
        // (Oldest first, as the server has them.)
        let all = held.iter().map(|h| (h, plausible::goods(&h.goods)));
        let (things, rest): (Vec<_>, Vec<_>) =
            all.partition(|(_, items)| items.as_ref().is_some_and(|v| !v.is_empty()));
        let first: Vec<(usize, &Item, u32)> = things
            .iter()
            .enumerate()
            .filter_map(|(i, (h, items))| {
                let got = held.iter().position(|x| x.id == h.id)? as u32;
                Some((i, items.as_ref()?.first()?, got + 1))
            })
            .filter(|(_, it, _)| view.show.shows(it))
            .collect();
        let order = order(
            first.iter().map(|(_, it, got)| (*it, *got)),
            view.sort,
            view.back,
        );
        let order: Vec<usize> = order.into_iter().map(|i| first[i].0).collect();
        let mut things: Vec<Option<_>> = things.into_iter().map(Some).collect();
        let mut out: Vec<_> = order.into_iter().filter_map(|i| things[i].take()).collect();
        if matches!(view.show, Show::All | Show::Other) {
            out.extend(rest);
        }
        out
    }

    /// Whether a tab of the chest lists items as the player chooses: how many of how many.
    pub(super) fn market_lists(&self, tab: usize, show: Show) -> Option<(usize, usize)> {
        let ui = &self.rpg.market;
        if ui.keeper != Keeper::Works {
            return None;
        }
        let bag = &self.character.bag;
        match tab {
            TAB_TAKE if !ui.held.is_empty() => {
                let view = View {
                    show,
                    ..View::default()
                };
                Some((self.chest_view(view).len(), ui.held.len()))
            }
            TAB_GIFT if ui.people.is_empty() => None,
            TAB_PUT | TAB_GIFT => Some((
                bag.iter().filter(|(_, it)| show.shows(it)).count(),
                bag.used(),
            )),
            _ => None,
        }
    }

    /// What the box beside the list says when no row is in focus.
    pub(super) fn market_hint(&self, screen: Screen, tab: usize) -> Vec<(String, Color)> {
        let ui = &self.rpg.market;
        let text = match (screen, tab) {
            _ if ui.keeper != Keeper::Works => ui.keeper.why(screen == Screen::Chest, &ui.waits),
            (Screen::Market, TAB_BROWSE) if ui.others().next().is_none() => {
                "The players of this world sell to each other here, also while they are away. \
                 So far nobody does.\n\nStart with something of your own: the Sell tab."
                    .into()
            }
            (Screen::Market, TAB_BROWSE) => {
                "What the players of this world have put up.\n\nThe buttons above narrow the \
                 list; each press is the next choice."
                    .into()
            }
            (Screen::Market, TAB_SELL) => {
                "Put things up for the other players. The server keeps them and sells them while \
                 you play or are away; the coins wait here for you.\n\nWhat nobody wants comes \
                 back to you after 30 days."
                    .into()
            }
            (Screen::Market, TAB_STALL) => {
                "What you have on offer. Take it back or change its price at any time.".into()
            }
            (Screen::Market, _) => "What others bought from you, and the coins for it.".into(),
            (_, TAB_TAKE) => {
                "Everybody in this world shares this chest: take what you need, leave what you \
                 don't."
                    .into()
            }
            (_, TAB_PUT) => "What you put in, anybody in this world may take.".into(),
            (_, TAB_GIFT) => {
                "Leave something for one friend, here or not: it is handed to them when they next \
                 play. The button above chooses who."
                    .into()
            }
            _ => "Who put in and took what.".into(),
        };
        vec![
            (text, theme::dim()),
            (String::new(), theme::dim()),
            (crate::nodes::prefs::menu_hint(true), theme::dim()),
        ]
    }

    pub(super) fn market_details(
        &self,
        screen: Screen,
        tab: usize,
        key: &Key,
    ) -> Vec<(String, Color)> {
        let c = &self.character;
        let ui = &self.rpg.market;
        let dim = |s: String| (s, theme::dim());
        let norm = |s: String| (s, theme::text());
        let now = server_now();
        let mut out = Vec::new();
        match key {
            Key::Good(id) => {
                let Some(g) = ui.good(*id) else {
                    return vec![dim("This is gone.".into())];
                };
                out.push(super::station::price_line(g.price, c.coins, ""));
                let worth = market::worth(&g.item);
                out.push(dim(format!("From {}. Worth about {worth}.", g.seller_name)));
                out.extend(self.item_lines(&g.item));
            }
            Key::Bag(i) => {
                let Some(it) = c.bag.get(*i) else {
                    return out;
                };
                let draft = ui.draft.as_ref().filter(|d| d.key == *key);
                let mut some = it.clone();
                some.count = draft.map_or(it.count, |d| d.count as u16);
                let sell = screen == Screen::Market;
                let ok = if sell {
                    market::can_list(c, *i, some.count, ui.mine().count())
                } else {
                    market::can_part(c, *i, some.count)
                };
                if let Err(e) = ok {
                    out.push((format!("Can't: {e}"), theme::bad()));
                }
                if sell {
                    out.push(norm(format!(
                        "A fair price {}, Pell pays {}",
                        market::suggested(c, &some),
                        crate::logic::shop::sell_price_for(c, &some)
                    )));
                }
                out.extend(self.item_lines(it));
            }
            Key::CoinsIn => {
                out.push(norm(format!("You carry {}", coins(c.coins))));
                if tab == TAB_PUT {
                    out.push(dim("Anybody in this world may take them.".into()));
                }
            }
            Key::Listing(id) => {
                let Some(g) = ui.good(*id) else {
                    return vec![dim("This is gone.".into())];
                };
                let days = g.until.saturating_sub(now).div_ceil(86_400);
                out.push(norm(format!("On offer for {}", coins(g.price))));
                out.push(dim(format!(
                    "Put up {}, {days} days left. A fair price {}.",
                    market::ago(g.at, now),
                    market::suggested(c, &g.item)
                )));
                out.extend(self.item_lines(&g.item));
            }
            Key::Till => {
                let n = ui.sold;
                out.push(norm(format!("{} from {n} sold", coins(ui.coins))));
                out.push(dim("The server keeps them until you take them.".into()));
            }
            Key::Sale(i) => {
                let Some(x) = ui.sales.get(*i) else {
                    return out;
                };
                let price = coins(x.price);
                out.push(norm(format!("{} bought it for {price}", x.buyer_name)));
                out.push(dim(market::ago(x.at, now)));
                if let Ok(it) = serde_json::from_str::<Item>(&x.item) {
                    out.extend(self.item_lines(&it));
                }
            }
            Key::Held(id) => {
                let Some(h) = ui.held.iter().find(|h| h.id == *id) else {
                    return vec![dim("This is gone.".into())];
                };
                out.push(norm(format!(
                    "{} put it in, {}",
                    h.from_name,
                    market::ago(h.at, now)
                )));
                let Some(items) = plausible::goods(&h.goods) else {
                    out.push(dim("This can't be real: it stays in the chest.".into()));
                    return out;
                };
                if h.goods.coins > 0 {
                    out.push((coins(h.goods.coins), theme::COL_COIN));
                }
                for it in items {
                    out.extend(self.item_lines(&it));
                }
            }
            Key::Line(i) => {
                if let Some(l) = ui.log.get(*i) {
                    out.push(norm(line_text(l)));
                    out.push(dim(market::ago(l.at, now)));
                }
            }
            _ => return self.market_hint(screen, tab),
        }
        out
    }

    pub(super) fn market_actions(
        &self,
        screen: Screen,
        tab: usize,
        key: &Key,
        sure: bool,
    ) -> Vec<(String, Act)> {
        let ui = &self.rpg.market;
        let c = &self.character;
        let draft = ui.draft.as_ref().filter(|d| d.key == *key);
        match key {
            Key::Good(id) => match ui.good(*id) {
                Some(g) if !self.market_asked(*id) => {
                    let text = if sure {
                        format!("Really pay {}?", coins(g.price))
                    } else {
                        format!("Buy for {}", coins(g.price))
                    };
                    vec![(text, Act::MarketBuy)]
                }
                _ => Vec::new(),
            },
            Key::Bag(_) | Key::CoinsIn => {
                let (max, step) = match key {
                    Key::Bag(i) => match c.bag.get(*i) {
                        Some(it) => (u32::from(it.count), [1, 5, 20]),
                        None => return Vec::new(),
                    },
                    _ if c.coins == 0 => return Vec::new(),
                    _ => (c.coins, market::coin_steps(c.coins)),
                };
                let act = match (screen, tab) {
                    (Screen::Market, _) => Act::MarketList,
                    (_, TAB_GIFT) => Act::ChestGift,
                    _ => Act::ChestPut,
                };
                let Some(d) = draft else {
                    // (Not chosen yet: anything but "nothing to do here".)
                    return vec![(String::new(), act)];
                };
                let many = match key {
                    Key::CoinsIn => format!(" {}", coins(d.count)),
                    _ if max > 1 => format!(" {}", d.count),
                    _ => String::new(),
                };
                let text = match act {
                    Act::MarketList if max > 1 => format!("Put up{many} for {}", coins(d.price)),
                    Act::MarketList => format!("Put up for {}", coins(d.price)),
                    Act::ChestGift => {
                        let to = ui.friend().map_or("?", |p| p.name.as_str());
                        format!("Leave{many} for {to}")
                    }
                    _ => format!("Put{many} into the chest"),
                };
                let mut v = vec![(text, act)];
                if max > 1 {
                    v.extend(steps(step, Act::MarketCount));
                }
                if let (Act::MarketList, Key::Bag(i)) = (act, key)
                    && let Some(it) = c.bag.get(*i)
                {
                    v.extend(steps(market::price_steps(it), Act::MarketPrice));
                    v.extend(price_to());
                }
                v
            }
            Key::Listing(id) => {
                let Some(g) = ui.good(*id).filter(|_| !self.market_asked(*id)) else {
                    return Vec::new();
                };
                let mut v = match draft {
                    Some(d) if d.price != g.price => {
                        vec![(
                            format!("Ask {} instead", coins(d.price)),
                            Act::MarketReprice,
                        )]
                    }
                    _ => vec![("Take it back".to_owned(), Act::MarketTake)],
                };
                v.extend(steps(market::price_steps(&g.item), Act::MarketPrice));
                v.extend(price_to());
                v
            }
            Key::Till => vec![(format!("Take {}", coins(ui.coins)), Act::MarketCollect)],
            Key::Held(id) if !self.market_asked(*id) => {
                vec![("Take it".to_owned(), Act::ChestTake)]
            }
            _ => Vec::new(),
        }
    }

    /// A row was chosen: start from all of it and a fair price (or the one it has).
    pub(super) fn market_select(&mut self, key: &Key) {
        let c = &self.character;
        let draft = |count, price| {
            Some(Draft {
                key: key.clone(),
                count,
                price,
            })
        };
        self.rpg.market.draft = match key {
            Key::Bag(i) => c
                .bag
                .get(*i)
                .and_then(|it| draft(it.count.into(), market::suggested(c, it))),
            Key::CoinsIn => draft(c.coins.min(100), 0),
            // (The price it was chosen at: another one is another decision.)
            Key::Good(id) => self.rpg.market.good(*id).and_then(|g| draft(1, g.price)),
            Key::Listing(id) => self
                .rpg
                .market
                .good(*id)
                .and_then(|g| draft(g.item.count.into(), g.price)),
            _ => None,
        };
    }

    /// Read aloud: what the button for `act` changes, as it is now.
    pub(super) fn market_value(&self, screen: Screen, act: Act) -> Option<String> {
        let d = self.rpg.market.draft.as_ref()?;
        let price = coins(d.price);
        match act {
            Act::MarketCount(_) if d.key == Key::CoinsIn => Some(coins(d.count)),
            Act::MarketCount(_) if screen == Screen::Market => {
                Some(format!("{} for {price}", d.count))
            }
            Act::MarketCount(_) => Some(d.count.to_string()),
            Act::MarketPrice(_) | Act::MarketPriceTo(_) => Some(price),
            _ => None,
        }
    }

    /// Read aloud: how much the list shows with these filters.
    pub(super) fn market_bar_value(&self, screen: Screen) -> Option<String> {
        let ui = &self.rpg.market;
        let level = self.character.combat_level();
        (screen == Screen::Market).then(|| {
            let n = ui.filter.view(ui.others(), level).len();
            format!("shows {n} of {}", ui.others().count())
        })
    }

    /// The - and + buttons: they change what is about to be done, nothing else. Returns whether
    /// `act` was one.
    pub(super) fn market_adjust(&mut self, act: Act) -> bool {
        if !matches!(
            act,
            Act::MarketCount(_) | Act::MarketPrice(_) | Act::MarketPriceTo(_)
        ) {
            return false;
        }
        let Some(mut d) = self.rpg.market.draft.take() else {
            return true;
        };
        ui_event("ui_move");
        let c = &self.character;
        let item = match &d.key {
            Key::Bag(i) => c.bag.get(*i),
            Key::Listing(id) => self.rpg.market.good(*id).map(|g| &g.item),
            _ => None,
        };
        let Some(item) = item else {
            // Coins.
            if let Act::MarketCount(n) = act {
                d.count = d.count.saturating_add_signed(n).clamp(1, c.coins.max(1));
            }
            self.rpg.market.draft = Some(d);
            return true;
        };
        let mut some = item.clone();
        some.count = d.count.clamp(1, item.count.into()) as u16;
        match act {
            Act::MarketCount(n) => {
                // Another amount at the same price each.
                let each = f64::from(d.price) / f64::from(some.count);
                let to = (i32::from(some.count) + n).clamp(1, i32::from(item.count)) as u16;
                some.count = to;
                d.price = (each * f64::from(to)).round() as u32;
            }
            Act::MarketPrice(n) => d.price = d.price.saturating_add_signed(n),
            Act::MarketPriceTo(PriceTo::Half) => d.price /= 2,
            Act::MarketPriceTo(PriceTo::Fair) => d.price = market::suggested(c, &some),
            Act::MarketPriceTo(PriceTo::Double) => d.price = d.price.saturating_mul(2),
            _ => {}
        }
        let (lo, hi) = market::bounds(&some);
        d.count = some.count.into();
        d.price = d.price.clamp(lo, hi);
        self.rpg.market.draft = Some(d);
        true
    }

    /// Asked twice: paying far more than a thing is worth.
    pub(super) fn market_is_dear(&self, key: &Key) -> bool {
        let Key::Good(id) = key else { return false };
        self.rpg
            .market
            .good(*id)
            .is_some_and(|g| g.price > market::worth(&g.item).saturating_mul(DEAR_TIMES).max(50))
    }

    /// A station action: the session is at home.
    pub(super) fn market_apply(
        &mut self,
        act: Act,
        key: &Key,
    ) -> Result<(&'static str, String), String> {
        let mut s = self.session.take().ok_or("Can't do that now")?;
        let r = self.market_do(&mut s, act, key);
        self.session = Some(s);
        r.map(|text| ("ui_confirm", text))
    }

    fn market_do(&mut self, s: &mut Session, act: Act, key: &Key) -> Result<String, String> {
        let e = |x: market::MarketError| format!("Can't: {x}");
        if Keeper::of(s) != Keeper::Works {
            return Err(Keeper::of(s).title().to_owned());
        }
        let ui = &self.rpg.market;
        let draft = ui.draft.clone().filter(|d| d.key == *key);
        let listed = ui.mine().count();
        let to = ui.friend().map(|p| (p.who, p.name.clone()));
        // (slot and count to give, coins, what for, what to say)
        let mut part: Option<(usize, u16)> = None;
        let mut pay = 0;
        let (op, text) = match (act, key) {
            (Act::MarketBuy, Key::Good(id)) => {
                let g = ui.good(*id).cloned().ok_or("It is gone")?;
                if draft.is_some_and(|d| d.price != g.price) {
                    return Err(format!("The price changed: {} now", coins(g.price)));
                }
                market::can_buy(&self.character, &g).map_err(e)?;
                pay = g.price;
                let text = format!("Buying {}...", g.item.label());
                (StoreOp::MarketBuy { listing: g.id }, text)
            }
            (Act::MarketList, Key::Bag(i)) => {
                let d = draft.ok_or("Can't: nothing chosen")?;
                let mut it = self.character.bag.get(*i).cloned().ok_or("It is gone")?;
                it.count = d.count.clamp(1, it.count.into()) as u16;
                market::can_list(&self.character, *i, it.count, listed).map_err(e)?;
                market::check_price(&it, d.price).map_err(e)?;
                part = Some((*i, it.count));
                let text = format!("Putting up {}...", it.label());
                (StoreOp::MarketList { price: d.price }, text)
            }
            (Act::MarketReprice, Key::Listing(id)) => {
                let d = draft.ok_or("Can't: nothing chosen")?;
                let g = ui.good(*id).ok_or("It is gone")?;
                market::check_price(&g.item, d.price).map_err(e)?;
                let (listing, price) = (*id, d.price);
                (StoreOp::MarketPrice { listing, price }, "Asking...".into())
            }
            (Act::MarketTake, Key::Listing(id)) => {
                ui.good(*id).ok_or("It is gone")?;
                let op = StoreOp::MarketCancel { listing: *id };
                (op, "Taking it back...".into())
            }
            (Act::MarketCollect, Key::Till) => (StoreOp::MarketCollect, "One moment...".into()),
            (Act::ChestTake, Key::Held(held)) => {
                let h = ui.held.iter().find(|h| h.id == *held).ok_or("It is gone")?;
                plausible::goods(&h.goods)
                    .ok_or("Can't: that can't be real, so it stays in the chest")?;
                let (from, held) = (chest(), *held);
                (StoreOp::Take { from, held }, "Taking it...".into())
            }
            (Act::ChestPut | Act::ChestGift, Key::Bag(_) | Key::CoinsIn) => {
                let d = draft.ok_or("Can't: nothing chosen")?;
                match key {
                    Key::Bag(i) => {
                        market::can_part(&self.character, *i, d.count as u16).map_err(e)?;
                        part = Some((*i, d.count as u16));
                    }
                    _ => pay = d.count.min(self.character.coins),
                }
                let (to, tag, text) = if act == Act::ChestGift {
                    let (who, name) = to.ok_or("Can't: nobody to give it to")?;
                    (
                        Place::Player(who),
                        "gift",
                        format!("Leaving it for {name}..."),
                    )
                } else {
                    (chest(), "chest", "Putting it in...".to_owned())
                };
                let op = StoreOp::Put {
                    to,
                    tag: tag.into(),
                    note: String::new(),
                };
                (op, text)
            }
            _ => return Err("Can't do that here".to_owned()),
        };
        // (Only once everything else is in order: it may split a stack.)
        let give = match part {
            Some((slot, n)) => vec![market::count_out(&mut self.character, slot, n).map_err(e)?],
            None => Vec::new(),
        };
        self.store_ask(s, &give, pay, op)
            .map_err(|x| format!("Can't: {x}"))?;
        self.rpg.market.draft = None;
        self.rpg.market.dirty = true;
        self.market_crash("asked");
        Ok(text)
    }

    // -- tests --------------------------------------------------------------------------------

    /// `--market-crash`: the process ends here, as if the power went (what was sent before may
    /// still arrive).
    pub(super) fn market_crash(&self, at: &str) {
        let t = self.rpg.market.test.as_ref();
        if t.is_some_and(|t| t.crash == at) {
            std::thread::sleep(std::time::Duration::from_millis(300));
            godot_print!("[market] test: crashing ({at})");
            std::process::exit(3);
        }
    }

    fn market_test(&mut self, s: &mut Session, dt: f32) {
        let ui = &mut self.rpg.market;
        let t = ui.test.get_or_insert_with(MarketTest::from_args);
        t.t += dt;
        if t.t < 3.0 || ui.keeper != Keeper::Works {
            return;
        }
        let fill = std::mem::take(&mut t.coins);
        if fill > 0 {
            self.character.earn(fill);
            self.save_character();
            return;
        }
        let busy = t.buy > 0
            || t.take > 0
            || t.collect
            || t.gift.is_some()
            || !t.sell.is_empty()
            || !t.put.is_empty();
        if !busy {
            return;
        }
        if !std::mem::replace(&mut t.looked, true) {
            ui.outbox.extend(looks(Screen::Market, true));
            ui.outbox.extend(looks(Screen::Chest, true));
            return;
        }
        // Every other second on the dot, so that two clients reach for the same thing.
        let beat = (super::econ::cycle_clock() / 2.0) as u64;
        if std::mem::replace(&mut t.beat, beat) == beat || t.t < 4.0 {
            return;
        }
        let draft = |key: Key, count: u32, price: u32| Draft { key, count, price };
        let have = |c: &mut crate::logic::character::Character, item: u16, n: u16| {
            let _ = c.add_item(Item::new(item, n));
            Key::Bag(c.bag.find(item).unwrap_or(0))
        };
        let todo = if let Some((item, n, price)) = t.sell.pop() {
            let key = have(&mut self.character, item, n);
            ui.draft = Some(draft(key.clone(), n.into(), price));
            Some((Act::MarketList, key))
        } else if let Some((item, n)) = t.put.pop() {
            let key = have(&mut self.character, item, n);
            ui.draft = Some(draft(key.clone(), n.into(), 0));
            Some((Act::ChestPut, key))
        } else if let Some((name, item, n)) = t.gift.clone() {
            let Some(i) = ui.people.iter().position(|p| p.name == name) else {
                return;
            };
            t.gift = None;
            ui.to = i;
            let key = have(&mut self.character, item, n);
            ui.draft = Some(draft(key.clone(), n.into(), 0));
            Some((Act::ChestGift, key))
        } else if t.collect && ui.coins > 0 {
            t.collect = false;
            Some((Act::MarketCollect, Key::Till))
        } else if t.take > 0 && !ui.held.is_empty() {
            t.take -= 1;
            ui.held.first().map(|h| (Act::ChestTake, Key::Held(h.id)))
        } else if t.buy > 0 {
            let c = &self.character;
            let others = ui.goods.iter().filter(|g| g.seller != ui.me);
            let view = Filter::default().view(others, c.combat_level());
            let g = view.into_iter().find(|g| market::can_buy(c, g).is_ok());
            let id = g.map(|g| g.id);
            t.buy -= u32::from(id.is_some());
            id.map(|id| (Act::MarketBuy, Key::Good(id)))
        } else {
            None
        };
        if let Some((act, key)) = todo {
            let r = self.market_do(s, act, &key);
            godot_print!("[market] test: {act:?} {key:?}: {r:?}");
        }
    }

    /// UI tour: the screens as a busy world fills them (`Keeper::Alone`: as they are solo).
    pub(super) fn market_tour(&mut self, screen: Screen, tab: usize, busy: bool, choose: bool) {
        self.open_station_here(screen);
        let ui = &mut self.rpg.market;
        if busy {
            let now = server_now();
            ui.keeper = Keeper::Works;
            ui.me = PublicId(1);
            ui.filter.sort = market::Sort::Dearest;
            ui.goods = market::tour_goods();
            for g in &mut ui.goods {
                (g.at, g.until) = (now - 7200, now + 20 * 86_400);
            }
            (ui.coins, ui.sold) = (123_456, 12);
            ui.sales = ui
                .goods
                .iter()
                .filter_map(|g| {
                    Some(MarketSale {
                        item: serde_json::to_string(&g.item).ok()?,
                        price: g.price,
                        buyer_name: "Marzipan Tuppence".into(),
                        at: g.at,
                    })
                })
                .collect();
            let held = |g: &Good| {
                Some(Held {
                    id: g.id,
                    goods: coop_protocol::Goods {
                        items: vec![serde_json::to_string(&g.item).ok()?],
                        coins: 0,
                    },
                    from_name: g.seller_name.clone(),
                    at: g.at,
                    ..Default::default()
                })
            };
            ui.held = ui.goods.iter().filter_map(held).collect();
            let line = |(i, h): (usize, &Held)| ChestLine {
                at: now - 1800 * i as u64,
                who: PublicId(2),
                name: "Marzipan Tuppence".into(),
                act: [ChestAct::Put, ChestAct::Took, ChestAct::Gift][i % 3],
                goods: h.goods.clone(),
                to: "Bartholomew Finch".into(),
            };
            ui.log = ui.held.iter().enumerate().map(line).collect();
            ui.people = vec![KnownPlayer {
                name: "Bartholomew Finch".into(),
                ..Default::default()
            }];
        }
        self.station_set_tab(tab);
        let keys = self.station_keys();
        let first = keys.iter().position(|k| match k {
            Key::Bag(i) => self.character.bag.get(*i).is_some_and(|it| it.count > 1),
            k => *k != Key::Header && !matches!(k, Key::CoinsIn | Key::Till),
        });
        if let (Some(i), true) = (first, choose) {
            self.station_select(i);
        }
    }
}

impl Game {
    /// UI tour: the open chest with `n` parcels, one of them chosen.
    pub(super) fn chest_tour_many(&mut self, n: usize) {
        let mut much = crate::logic::inventory::Inventory::default();
        super::bag_test::fill(&mut much, n, &mut crate::logic::loot::Rng::new(5));
        let now = server_now();
        let who = ["Marzipan Tuppence", "Bo", "Bartholomew Finch"];
        self.rpg.market.held = much
            .iter()
            .filter_map(|(i, it)| {
                Some(Held {
                    id: i as u64 + 1,
                    goods: coop_protocol::Goods {
                        items: vec![serde_json::to_string(it).ok()?],
                        coins: 0,
                    },
                    from_name: who[i % who.len()].into(),
                    at: now - 600 * (n - i.min(n)) as u64,
                    ..Default::default()
                })
            })
            .collect();
        self.station_set_tab(TAB_TAKE);
        let row = |k: &Key| matches!(k, Key::Held(_));
        if let Some(i) = self.station_keys().iter().position(row) {
            self.station_select(i);
        }
    }
}

/// What a screen asks the server for: now and on every change, or no longer.
fn looks(screen: Screen, watch: bool) -> Vec<ClientMsg> {
    if screen == Screen::Market {
        return vec![ClientMsg::MarketLook { watch }];
    }
    let place = chest();
    let mut out = vec![ClientMsg::StoreLook { place, watch }];
    if watch {
        out.extend([ClientMsg::ChestLook, ClientMsg::AskWorld]);
    }
    out
}

fn line_text(l: &ChestLine) -> String {
    let what = || goods_text(&unpack(&l.goods), l.goods.coins);
    match l.act {
        ChestAct::Put => format!("{} put in {}", l.name, what()),
        ChestAct::Took => format!("{} took {}", l.name, what()),
        ChestAct::Gift => format!("{} left a gift for {}", l.name, l.to),
    }
}

/// Large sums in a few presses.
fn price_to() -> [(String, Act); 3] {
    [
        ("half", PriceTo::Half),
        ("fair", PriceTo::Fair),
        ("double", PriceTo::Double),
    ]
    .map(|(t, to)| (t.to_owned(), Act::MarketPriceTo(to)))
}

/// The buttons `-c -b -a +a +b +c`.
fn steps(by: [u32; 3], act: fn(i32) -> Act) -> Vec<(String, Act)> {
    let minus = by
        .iter()
        .rev()
        .map(|x| (format!("-{x}"), act(-(*x as i32))));
    let plus = by.iter().map(|x| (format!("+{x}"), act(*x as i32)));
    minus.chain(plus).collect()
}
