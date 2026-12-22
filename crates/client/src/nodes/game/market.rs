//! The market between players (hub station; rules in `logic/market.rs`, wire in
//! `coop_protocol::MarketMsg`): the screen inside the shared station layout of
//! `game/station.rs` (Browse, Sell, My stall, Record), and the talking behind it, which goes on
//! wherever the seller is.
//!
//! Everything is saved before anything is said: a station action or a message changes the
//! character, the character is saved, then the answer goes out ([`MarketUi::outbox`], flushed
//! by [`Game::market_tick`]).
//!
//! Test hooks: `--market-sell=ITEM:COUNT:PRICE[,...]` puts things up (and gives them first),
//! `--market-buy=N` buys the N cheapest things on offer, one after another, with
//! `--market-coins=N` in the purse; `--market-crash=aside|asked|sold|told|got` ends the
//! process like a crash: the buyer once the price is put aside and saved / once it was sent,
//! the seller once the sale is saved / once it was told, the buyer once the item is saved.

use std::collections::BTreeMap;

use coop_protocol::{ClientMsg, GameEvent, MarketMsg, PlayerId};
use godot::classes::Os;
use godot::prelude::*;

use super::econ::{server_now, ui_event};
use super::station::{Act, Entry, Icon, Key, Screen};
use super::{Game, Session};
use crate::logic::items::Item;
use crate::logic::market::{self, Ask, Filter, Good, Shelves};
use crate::nodes::theme;

/// The tabs of `Screen::Market`.
pub(super) const TAB_BROWSE: usize = 0;
pub(super) const TAB_SELL: usize = 1;
const TAB_STALL: usize = 2;
const TAB_RECORD: usize = 3;
/// Unanswered messages are repeated this often.
const RESEND_SECS: f32 = 5.0;
/// "Bea has goods at the market" at most this often for one seller.
const NEWS_SECS: f32 = 600.0;
/// Shelves that arrive this soon after joining are announced together.
const JOIN_QUIET_SECS: f32 = 6.0;
/// Paying more than this many times what a thing is worth is asked twice.
const DEAR_TIMES: u32 = 3;

/// What is being put up (or given another price): the row it belongs to, how many, the price.
#[derive(Debug, Clone, PartialEq)]
struct Draft {
    key: Key,
    count: u16,
    price: u32,
}

/// The market as this client sees it (on `Game`: the screen works while the session is out).
#[derive(Default)]
pub(super) struct MarketUi {
    pub shelves: Shelves,
    pub filter: Filter,
    /// Connected to a world, and how many others are in it.
    pub online: bool,
    pub others: usize,
    draft: Option<Draft>,
    /// To be sent on the next tick, after the save: to one player, or to everybody.
    outbox: Vec<(Option<PlayerId>, MarketMsg)>,
    resend_t: f32,
    parcel_t: f32,
    /// The screen shows something that has changed.
    dirty: bool,
    news: BTreeMap<u64, f32>,
    /// Just joined: everybody's shelves arrive at once and get one line together.
    quiet: f32,
    /// Names of the world's players (the screen is drawn while the session is out).
    names: BTreeMap<u32, String>,
    /// Test hook: what just left (`--market-crash=asked|told`).
    crash_sent: Option<&'static str>,
    test: Option<MarketTest>,
}

struct MarketTest {
    sell: Vec<(u16, u16, u32)>,
    buy: u32,
    coins: u32,
    crash: String,
    t: f32,
    beat: u64,
}

impl MarketTest {
    fn from_args() -> Self {
        let mut t = Self {
            sell: Vec::new(),
            buy: 0,
            coins: 0,
            crash: String::new(),
            t: 0.0,
            beat: 0,
        };
        for a in Os::singleton().get_cmdline_user_args().as_slice() {
            let a = a.to_string();
            if let Some(v) = a.strip_prefix("--market-sell=") {
                for one in v.split(',') {
                    let n: Vec<u32> = one.split(':').filter_map(|x| x.parse().ok()).collect();
                    if let [item, count, price] = n[..] {
                        t.sell.push((item as u16, count as u16, price));
                    }
                }
            } else if let Some(v) = a.strip_prefix("--market-buy=") {
                t.buy = v.parse().unwrap_or(0);
            } else if let Some(v) = a.strip_prefix("--market-coins=") {
                t.coins = v.parse().unwrap_or(0);
            } else if let Some(v) = a.strip_prefix("--market-crash=") {
                v.clone_into(&mut t.crash);
            }
        }
        t
    }
}

/// A random id, never 0.
fn random_id() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    // (Seeded by the system for every map; a clock alone could give two clients the same.)
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u32(std::process::id());
    h.finish().max(1)
}

fn coins(n: u32) -> String {
    if n == 1 {
        "1 coin".to_owned()
    } else {
        format!("{n} coins")
    }
}

impl MarketUi {
    fn say(&mut self, to: Option<PlayerId>, msg: MarketMsg) {
        self.outbox.push((to, msg));
        // What was just said gets its time to be answered.
        self.resend_t = RESEND_SECS;
    }

    fn crash_test(&self, at: &str) {
        if self.test.as_ref().is_some_and(|t| t.crash == at) {
            godot_print!("[market] test: crashing ({at})");
            std::process::exit(3);
        }
    }

    /// Everything on offer, for the filter's choices.
    fn items(&self) -> Vec<&Item> {
        self.shelves.goods().map(|g| &g.item).collect()
    }
}

impl Game {
    // -- the connection -----------------------------------------------------------------------

    /// We joined a world: everybody hears who we are and what we offer, and tells us theirs.
    pub(super) fn market_on_welcome(&mut self) {
        let m = &mut self.character.coop.market;
        if m.uid == 0 {
            m.uid = random_id();
            self.save_character();
        }
        let shelf = self.character.coop.market.shelf(true);
        let ui = &mut self.rpg.market;
        ui.shelves.clear();
        ui.news.clear();
        ui.outbox.clear();
        ui.say(None, shelf);
        ui.quiet = JOIN_QUIET_SECS;
        ui.dirty = true;
        godot_print!(
            "[market] open: {} on offer, {} waiting",
            self.character.coop.market.listings.len(),
            market::resend(&self.character.coop.market).len()
        );
    }

    /// Our shelf changed: everybody hears.
    fn market_announce(&mut self) {
        let shelf = self.character.coop.market.shelf(false);
        self.rpg.market.say(None, shelf);
    }

    pub(super) fn market_on_event(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        to: Option<PlayerId>,
        msg: MarketMsg,
    ) {
        if to.is_some() && to != s.my_id {
            return;
        }
        let me = self.character.coop.market.uid;
        let name = member_name(s, from);
        match msg {
            MarketMsg::Shelf { seller, goods, ask } => {
                let news = self.rpg.market.shelves.set(from.0, seller, &goods);
                self.rpg.market.dirty = true;
                let n = goods.len();
                godot_print!("[market] shelf of {name}#{}: {n}", from.0);
                if ask {
                    let shelf = self.character.coop.market.shelf(false);
                    self.rpg.market.outbox.push((Some(from), shelf));
                    // (They may have come back to settle something.)
                    self.rpg.market.resend_t = self.rpg.market.resend_t.min(1.0);
                }
                let last = self.rpg.market.news.get(&seller).copied();
                if news && last.is_none_or(|t| s.time - t > NEWS_SECS) {
                    self.rpg.market.news.insert(seller, s.time);
                    if self.rpg.market.quiet <= 0.0 {
                        s.toast(format!("{name} has goods at the market"));
                    }
                }
            }
            MarketMsg::Buy {
                seller,
                buyer,
                listing,
                price,
                nonce,
            } if seller == me => {
                let c = &mut self.character;
                let (answer, sold) =
                    market::on_buy(c, buyer, &name, listing, price, nonce, server_now());
                if let Some(sale) = sold {
                    self.save_character();
                    self.sync_character(s);
                    godot_print!(
                        "[market] sold {} to {name}#{} for {price} nonce={nonce} coins={}",
                        sale.item.label(),
                        from.0,
                        self.character.coins
                    );
                    self.rpg.market.crash_test("sold");
                    s.toast(format!(
                        "Market: {name} bought {} for {}",
                        sale.item.label(),
                        coins(price)
                    ));
                    ui_event("market_sold");
                    self.rpg.market.dirty = true;
                    self.rpg.market.say(Some(from), answer);
                    self.market_announce();
                } else {
                    if matches!(answer, MarketMsg::Refused { .. }) {
                        godot_print!("[market] refused {name}#{}: gone nonce={nonce}", from.0);
                    }
                    self.rpg.market.outbox.push((Some(from), answer));
                }
            }
            MarketMsg::Sold { buyer, nonce } if buyer == me => {
                if let Some(b) = market::on_sold(&mut self.character, nonce, server_now()) {
                    self.save_character();
                    self.sync_character(s);
                    godot_print!(
                        "[market] bought {} from {} for {} nonce={nonce} coins={}",
                        b.item.label(),
                        b.seller_name,
                        b.price,
                        self.character.coins
                    );
                    self.rpg.market.crash_test("got");
                    let waits = !self.character.coop.market.parcels.is_empty();
                    self.market_tell(
                        s,
                        format!(
                            "Bought {} from {} for {}{}",
                            b.item.label(),
                            b.seller_name,
                            coins(b.price),
                            if waits { ": no room, kept for you" } else { "" }
                        ),
                    );
                    ui_event("market_bought");
                }
                let seller = self.rpg.market.shelves.uid(from.0);
                let got = MarketMsg::Got { seller, nonce };
                self.rpg.market.outbox.push((Some(from), got));
            }
            MarketMsg::Refused { buyer, nonce } if buyer == me => {
                if let Some(b) = market::on_refused(&mut self.character, nonce) {
                    self.save_character();
                    self.sync_character(s);
                    self.rpg.market.shelves.remove(b.listing);
                    godot_print!(
                        "[market] refused by {}: {} back nonce={nonce} coins={}",
                        b.seller_name,
                        b.price,
                        self.character.coins
                    );
                    self.market_tell(
                        s,
                        format!(
                            "{} is gone already: your {} are back",
                            b.item.label(),
                            coins(b.price)
                        ),
                    );
                    ui_event("ui_error");
                }
            }
            MarketMsg::Got { seller, nonce } if seller == me => {
                let buyer = self.rpg.market.shelves.uid(from.0);
                if market::on_got(&mut self.character, buyer, nonce) {
                    self.save_character_soon();
                    self.rpg.market.dirty = true;
                    godot_print!("[market] settled nonce={nonce} with {name}#{}", from.0);
                }
            }
            _ => {}
        }
    }

    /// News of our own purchase: on the market screen if it is open, else on the HUD.
    fn market_tell(&mut self, s: &mut Session, text: String) {
        self.rpg.market.dirty = true;
        if self.market_is_open() {
            godot_print!("[ui] Market: {text}");
            self.station_say(text);
        } else {
            s.toast(text);
        }
    }

    fn market_is_open(&self) -> bool {
        self.station_screen() == Some(Screen::Market)
    }

    /// The world's roster changed: whoever left took their shelf along.
    pub(super) fn market_on_party(&mut self, s: &Session) {
        let ui = &mut self.rpg.market;
        if ui
            .shelves
            .retain(|p| s.zone.party.contains_key(&PlayerId(p)))
        {
            ui.dirty = true;
        }
    }

    pub(super) fn market_tick(&mut self, s: &mut Session, dt: f32) {
        let online = s.my_id.is_some();
        let others = if online {
            s.zone
                .party
                .keys()
                .filter(|id| Some(**id) != s.my_id)
                .count()
        } else {
            0
        };
        let ui = &mut self.rpg.market;
        if (ui.online, ui.others) != (online, others) {
            (ui.online, ui.others) = (online, others);
            ui.dirty = true;
            if !online {
                ui.shelves.clear();
                ui.outbox.clear();
            }
        }
        if ui.names.len() != s.zone.party.len()
            || s.zone.party.keys().any(|id| !ui.names.contains_key(&id.0))
        {
            ui.names = s
                .zone
                .party
                .iter()
                .map(|(id, m)| (id.0, m.name.clone()))
                .collect();
            ui.dirty = true;
        }
        if online && ui.quiet > 0.0 {
            ui.quiet -= dt;
            let sellers: std::collections::BTreeSet<u32> =
                ui.shelves.goods().map(|g| g.from).collect();
            if ui.quiet <= 0.0 && !sellers.is_empty() {
                let one = sellers.first().and_then(|id| ui.names.get(id));
                s.toast(match one {
                    Some(name) if sellers.len() == 1 => format!("{name} has goods at the market"),
                    _ => format!("{} players have goods at the market", sellers.len()),
                });
            }
        }
        self.market_test(s, dt);
        // A place in the bag for what is kept for us.
        self.rpg.market.parcel_t -= dt;
        if self.rpg.market.parcel_t <= 0.0 && !self.character.coop.market.parcels.is_empty() {
            self.rpg.market.parcel_t = 1.0;
            let got = market::collect_parcels(&mut self.character);
            if !got.is_empty() {
                self.save_character();
                self.sync_character(s);
                let names: Vec<String> = got.iter().map(Item::label).collect();
                self.market_tell(s, format!("Now in your bag: {}", names.join(", ")));
            }
        }
        if online {
            let ui = &mut self.rpg.market;
            ui.resend_t -= dt;
            if ui.resend_t <= 0.0 {
                ui.resend_t = RESEND_SECS;
                for (uid, msg) in market::resend(&self.character.coop.market) {
                    if let Some(p) = ui.shelves.player(uid) {
                        godot_print!("[market] again to #{p}: {msg:?}");
                        ui.outbox.push((Some(PlayerId(p)), msg));
                    }
                }
            }
            for (to, msg) in std::mem::take(&mut ui.outbox) {
                let (asked, told) = (
                    matches!(msg, MarketMsg::Buy { .. }),
                    matches!(msg, MarketMsg::Sold { .. }),
                );
                s.send(ClientMsg::Event(GameEvent::Market { to, msg }));
                if asked || told {
                    self.rpg.market.crash_sent = Some(if asked { "asked" } else { "told" });
                }
            }
        }
        if std::mem::take(&mut self.rpg.market.dirty) && self.market_is_open() {
            self.station_refresh();
        }
    }

    // -- the screen ---------------------------------------------------------------------------

    /// Text of the filter buttons above the list (none on the other tabs).
    pub(super) fn market_bar(&self, tab: usize) -> Vec<String> {
        if tab != TAB_BROWSE || self.rpg.market.shelves.goods().next().is_none() {
            return Vec::new();
        }
        let f = &self.rpg.market.filter;
        Ask::ALL.iter().map(|a| f.label(*a)).collect()
    }

    /// A filter button was pressed.
    pub(super) fn market_bar_press(&mut self, n: usize) {
        let back = godot::classes::Input::singleton().is_action_pressed("ability_mod");
        let ui = &mut self.rpg.market;
        let mut f = ui.filter;
        f.cycle(Ask::ALL[n.min(Ask::ALL.len() - 1)], &ui.items(), back);
        ui.filter = f;
        ui_event("ui_move");
    }

    pub(super) fn market_tab_label(&self, tab: usize, name: &str) -> String {
        let m = &self.character.coop.market;
        match tab {
            TAB_STALL if !m.listings.is_empty() => format!("{name} {}", m.listings.len()),
            TAB_RECORD if m.unseen > 0 => format!("{name} +{}", m.unseen),
            _ => name.to_owned(),
        }
    }

    /// A tab was opened: the record counts as read.
    pub(super) fn market_tab_opened(&mut self, tab: usize) {
        self.rpg.market.draft = None;
        if tab == TAB_RECORD {
            self.character.coop.market.unseen = 0;
        }
    }

    fn market_seller(&self, g: &Good) -> String {
        self.rpg
            .market
            .names
            .get(&g.from)
            .cloned()
            .unwrap_or_else(|| "someone".to_owned())
    }

    pub(super) fn market_entries(&self, tab: usize) -> Vec<Entry> {
        let c = &self.character;
        let m = &c.coop.market;
        let ui = &self.rpg.market;
        let row = |key: Key, it: &Item, right: String| {
            Entry::new(key, it.label(), right)
                .icon(Icon::Item(it.def))
                .color(theme::rarity_color(it.rarity))
        };
        let mut out = Vec::new();
        match tab {
            TAB_BROWSE => {
                let all = ui.shelves.goods().count();
                let goods = ui.filter.view(ui.shelves.goods(), c.combat_level());
                let title = match (ui.online, ui.others, all) {
                    (false, ..) => "A market needs other players",
                    (_, 0, _) => "Nobody else is in this world yet",
                    (_, _, 0) => "Nobody offers anything yet",
                    _ if goods.is_empty() => "Nothing like that is on offer",
                    _ => "",
                };
                if title.is_empty() {
                    out.push(Entry::header(format!("On offer {} of {all}", goods.len())));
                } else {
                    out.push(Entry::header(title));
                }
                for g in goods {
                    let asked = m.buying.iter().any(|b| b.listing == g.id);
                    let right = if asked {
                        "asked".to_owned()
                    } else {
                        format!("{}c", g.price)
                    };
                    let mut e = row(Key::Good(g.id), &g.item, right);
                    if asked {
                        e = e.color(theme::COL_DIM);
                    }
                    out.push(e.poor(!asked && c.coins < g.price));
                }
            }
            TAB_SELL => {
                let max = crate::logic::balance::balance().market.max_listings;
                out.push(Entry::header(format!(
                    "Bag {}/{} - stall {}/{max}",
                    c.bag.used(),
                    c.bag.len(),
                    m.listings.len()
                )));
                for (i, it) in c.bag.iter() {
                    let ok = market::can_list(c, i, 1).is_ok();
                    let e = row(
                        Key::Bag(i),
                        it,
                        if ok {
                            format!("~{}c", market::suggested(c, it))
                        } else {
                            "-".to_owned()
                        },
                    );
                    out.push(if ok { e } else { e.color(theme::COL_DIM) });
                }
            }
            TAB_STALL => {
                out.push(Entry::header(if m.listings.is_empty() {
                    "Your stall is empty".to_owned()
                } else if !ui.online {
                    "Waiting here until you play with others".to_owned()
                } else {
                    format!("On offer {}", m.listings.len())
                }));
                for l in &m.listings {
                    out.push(row(Key::Listing(l.id), &l.item, format!("{}c", l.price)));
                }
            }
            _ => {
                if !m.buying.is_empty() || !m.parcels.is_empty() {
                    out.push(Entry::header("Still open"));
                    for (i, it) in m.parcels.iter().enumerate() {
                        out.push(row(Key::Parcel(i), it, "no room".to_owned()));
                    }
                    for b in &m.buying {
                        out.push(row(
                            Key::Buying(b.nonce),
                            &b.item,
                            format!("{}c aside", b.price),
                        ));
                    }
                }
                out.push(Entry::header(if m.sales.is_empty() {
                    "Nothing sold yet"
                } else {
                    "Sold"
                }));
                for x in &m.sales {
                    out.push(row(
                        Key::Sale(x.nonce, x.buyer),
                        &x.item,
                        format!("+{}c", x.price),
                    ));
                }
                if !m.bought.is_empty() {
                    out.push(Entry::header("Bought"));
                    for (i, b) in m.bought.iter().enumerate() {
                        out.push(row(Key::Bought(i), &b.item, format!("-{}c", b.price)));
                    }
                }
            }
        }
        out
    }

    /// What the box beside the list says when no row is in focus.
    pub(super) fn market_hint(&self, tab: usize) -> Vec<(String, Color)> {
        let ui = &self.rpg.market;
        let text = match tab {
            TAB_BROWSE if !ui.online => {
                "You are playing on your own, and what is on offer here comes from the other \
                 players of your world.\n\nHost or join a world from the title screen to buy \
                 from friends. What you put up now goes on show as soon as you do."
            }
            TAB_BROWSE if ui.others == 0 => {
                "What is on offer here comes from the other players of this world, and you are \
                 the first.\n\nYour own goods are shown to everybody who joins."
            }
            TAB_BROWSE if ui.shelves.goods().next().is_none() => {
                "The others have put nothing up yet.\n\nStart with something of your own: \
                 the Sell tab."
            }
            TAB_BROWSE => {
                "Things the other players of this world have put up.\n\nThe buttons above \
                 narrow the list; each press is the next choice."
            }
            TAB_SELL => {
                "Put things up for the other players. You can go on playing meanwhile: the \
                 coins come to you wherever you are.\n\nWhen you leave the world your goods \
                 leave with you, and are back on show when you return."
            }
            TAB_STALL => "What you have on offer. Take it back or change its price at any time.",
            _ => "What was sold and bought.",
        };
        vec![
            (text.to_owned(), theme::COL_DIM),
            (String::new(), theme::COL_DIM),
            (crate::nodes::prefs::menu_hint(true), theme::COL_DIM),
        ]
    }

    pub(super) fn market_details(&self, tab: usize, key: &Key) -> Vec<(String, Color)> {
        let c = &self.character;
        let m = &c.coop.market;
        let ui = &self.rpg.market;
        let dim = |s: String| (s, theme::COL_DIM);
        let norm = |s: String| (s, theme::COL_TEXT);
        let now = server_now();
        match key {
            Key::Good(id) => {
                let Some(g) = ui.shelves.good(*id) else {
                    return vec![dim("This is gone.".into())];
                };
                let mut out = vec![super::station::price_line(g.price, c.coins, "")];
                out.push(dim(format!(
                    "From {}. Worth about {}.",
                    self.market_seller(g),
                    market::worth(&g.item)
                )));
                if m.buying.iter().any(|b| b.listing == g.id) {
                    out.push(norm("Asked for: waiting for the answer.".into()));
                }
                out.extend(self.item_lines(&g.item));
                out
            }
            Key::Bag(i) if tab == TAB_SELL => {
                let Some(it) = c.bag.get(*i) else {
                    return Vec::new();
                };
                let mut out = Vec::new();
                let draft = ui.draft.as_ref().filter(|d| d.key == *key);
                let mut some = it.clone();
                some.count = draft.map_or(it.count, |d| d.count);
                if let Err(e) = market::can_list(c, *i, some.count) {
                    out.push((format!("Can't: {e}"), theme::bad()));
                }
                out.push(norm(format!(
                    "A fair price {}, Pell pays {}",
                    market::suggested(c, &some),
                    crate::logic::shop::sell_price_for(c, &some)
                )));
                out.extend(self.item_lines(it));
                out
            }
            Key::Listing(id) => {
                let Some(l) = m.listing(*id) else {
                    return Vec::new();
                };
                let mut out = vec![
                    norm(format!("On offer for {}", coins(l.price))),
                    dim(format!(
                        "Put up {}. A fair price {}.",
                        market::ago(l.since, now),
                        market::suggested(c, &l.item)
                    )),
                ];
                out.extend(self.item_lines(&l.item));
                out
            }
            Key::Sale(nonce, buyer) => {
                let sale = m
                    .sales
                    .iter()
                    .find(|x| (x.nonce, x.buyer) == (*nonce, *buyer));
                let Some(x) = sale else {
                    return Vec::new();
                };
                let mut out = vec![
                    norm(format!("{} bought it for {}", x.buyer_name, coins(x.price))),
                    dim(market::ago(x.when, now)),
                ];
                if !x.settled {
                    out.push(dim(format!(
                        "{} gets it as soon as you are in one world again.",
                        x.buyer_name
                    )));
                }
                out.extend(self.item_lines(&x.item));
                out
            }
            Key::Bought(i) => {
                let Some(b) = m.bought.get(*i) else {
                    return Vec::new();
                };
                let mut out = vec![
                    norm(format!("From {} for {}", b.seller_name, coins(b.price))),
                    dim(market::ago(b.when, now)),
                ];
                out.extend(self.item_lines(&b.item));
                out
            }
            Key::Buying(nonce) => {
                let Some(b) = m.buying.iter().find(|b| b.nonce == *nonce) else {
                    return Vec::new();
                };
                let mut out = vec![
                    norm(format!("Asked {} for it", b.seller_name)),
                    dim(format!(
                        "{} are put aside. As soon as you and {} are in one world again you \
                         have the thing or the coins.",
                        coins(b.price),
                        b.seller_name
                    )),
                ];
                out.extend(self.item_lines(&b.item));
                out
            }
            Key::Parcel(i) => {
                let Some(it) = m.parcels.get(*i) else {
                    return Vec::new();
                };
                let mut out = vec![norm(
                    "Yours. It comes to you as soon as there is room in your bag.".into(),
                )];
                out.extend(self.item_lines(it));
                out
            }
            _ => self.market_hint(tab),
        }
    }

    pub(super) fn market_actions(&self, tab: usize, key: &Key, sure: bool) -> Vec<(String, Act)> {
        let ui = &self.rpg.market;
        let c = &self.character;
        match key {
            Key::Good(id) => {
                let Some(g) = ui.shelves.good(*id) else {
                    return Vec::new();
                };
                if c.coop.market.buying.iter().any(|b| b.listing == g.id) {
                    return Vec::new();
                }
                let text = if sure {
                    format!("Really pay {}?", coins(g.price))
                } else {
                    format!("Buy for {}", coins(g.price))
                };
                vec![(text, Act::MarketBuy)]
            }
            Key::Bag(i) if tab == TAB_SELL => {
                let Some(it) = c.bag.get(*i) else {
                    return Vec::new();
                };
                let Some(d) = ui.draft.as_ref().filter(|d| d.key == *key) else {
                    // (Not chosen yet: anything but "nothing to do here".)
                    return vec![(String::new(), Act::MarketList)];
                };
                let what = if it.count > 1 {
                    format!("Put up {} for {}", d.count, coins(d.price))
                } else {
                    format!("Put up for {}", coins(d.price))
                };
                let mut v = vec![(what, Act::MarketList)];
                if it.count > 1 {
                    v.extend(steps([1, 5, 20], Act::MarketCount));
                }
                v.extend(steps(market::price_steps(it), Act::MarketPrice));
                v
            }
            Key::Listing(id) => {
                let Some(l) = c.coop.market.listing(*id) else {
                    return Vec::new();
                };
                let mut v = Vec::new();
                let draft = ui.draft.as_ref().filter(|d| d.key == *key);
                match draft {
                    Some(d) if d.price != l.price => {
                        v.push((
                            format!("Ask {} instead", coins(d.price)),
                            Act::MarketReprice,
                        ));
                    }
                    _ => v.push(("Take it back".to_owned(), Act::MarketTake)),
                }
                v.extend(steps(market::price_steps(&l.item), Act::MarketPrice));
                v
            }
            _ => Vec::new(),
        }
    }

    /// A row was chosen: start from a fair price (or the one it has).
    pub(super) fn market_select(&mut self, tab: usize, key: &Key) {
        let c = &self.character;
        self.rpg.market.draft = match key {
            Key::Bag(i) if tab == TAB_SELL => c.bag.get(*i).map(|it| Draft {
                key: key.clone(),
                count: it.count,
                price: market::suggested(c, it),
            }),
            Key::Listing(id) => c.coop.market.listing(*id).map(|l| Draft {
                key: key.clone(),
                count: l.item.count,
                price: l.price,
            }),
            _ => None,
        };
    }

    /// The - and + buttons: they change what is about to be put up, nothing else. Returns
    /// whether `act` was one.
    pub(super) fn market_adjust(&mut self, act: Act) -> bool {
        if !matches!(act, Act::MarketCount(_) | Act::MarketPrice(_)) {
            return false;
        }
        let Some(mut d) = self.rpg.market.draft.take() else {
            return true;
        };
        let c = &self.character;
        let item = match &d.key {
            Key::Bag(i) => c.bag.get(*i),
            Key::Listing(id) => c.coop.market.listing(*id).map(|l| &l.item),
            _ => None,
        };
        let Some(item) = item else {
            return true;
        };
        let mut some = item.clone();
        some.count = d.count.clamp(1, item.count);
        match act {
            Act::MarketCount(n) => {
                // Another amount at the same price each.
                let each = f64::from(d.price) / f64::from(some.count);
                let to = (i32::from(some.count) + n).clamp(1, i32::from(item.count)) as u16;
                some.count = to;
                d.price = (each * f64::from(to)).round() as u32;
            }
            Act::MarketPrice(n) => d.price = d.price.saturating_add_signed(n),
            _ => {}
        }
        let (lo, hi) = market::bounds(&some);
        d.count = some.count;
        d.price = d.price.clamp(lo, hi);
        self.rpg.market.draft = Some(d);
        ui_event("ui_move");
        true
    }

    /// Asked twice: paying far more than a thing is worth.
    pub(super) fn market_is_dear(&self, key: &Key) -> bool {
        let Key::Good(id) = key else { return false };
        self.rpg
            .market
            .shelves
            .good(*id)
            .is_some_and(|g| g.price > market::worth(&g.item).saturating_mul(DEAR_TIMES).max(50))
    }

    pub(super) fn market_apply(
        &mut self,
        act: Act,
        key: &Key,
    ) -> Result<(&'static str, String), String> {
        let e = |x: market::MarketError| format!("Can't: {x}");
        let now = server_now();
        let c = &mut self.character;
        let done = match (act, key) {
            (Act::MarketBuy, Key::Good(id)) => {
                let g = self.rpg.market.shelves.good(*id).cloned();
                let g = g.ok_or(market::MarketError::Gone).map_err(e)?;
                let who = self.market_seller(&g);
                let c = &mut self.character;
                let msg = market::buy(c, &g, &who, random_id(), now).map_err(e)?;
                self.save_character();
                godot_print!(
                    "[market] asked {who}#{} for {} at {}: {msg:?}",
                    g.from,
                    g.item.label(),
                    g.price
                );
                self.rpg.market.crash_test("aside");
                self.rpg.market.say(Some(PlayerId(g.from)), msg);
                return Ok(("ui_confirm", format!("Asked {who} for {}", g.item.label())));
            }
            (Act::MarketList, Key::Bag(i)) => {
                let d = self.rpg.market.draft.clone().filter(|d| d.key == *key);
                let d = d.ok_or("Can't: nothing chosen")?;
                let it = market::list(c, *i, d.count, d.price, random_id(), now).map_err(e)?;
                godot_print!("[market] listed {} for {}", it.label(), d.price);
                let text = format!("Put up {} for {}", it.label(), coins(d.price));
                ("market_list", text)
            }
            (Act::MarketTake, Key::Listing(id)) => {
                let it = market::unlist(c, *id).map_err(e)?;
                godot_print!("[market] took back {}", it.label());
                ("market_take", format!("Took back {}", it.label()))
            }
            (Act::MarketReprice, Key::Listing(id)) => {
                let d = self.rpg.market.draft.clone().filter(|d| d.key == *key);
                let d = d.ok_or("Can't: nothing chosen")?;
                market::reprice(c, *id, random_id(), d.price).map_err(e)?;
                godot_print!("[market] another price: {}", d.price);
                ("market_list", format!("Now for {}", coins(d.price)))
            }
            _ => return Err("Can't do that here".to_owned()),
        };
        self.rpg.market.draft = None;
        self.market_announce();
        Ok(done)
    }

    // -- tests --------------------------------------------------------------------------------

    fn market_test(&mut self, s: &mut Session, dt: f32) {
        let mut t = self
            .rpg
            .market
            .test
            .take()
            .unwrap_or_else(MarketTest::from_args);
        if std::mem::take(&mut self.rpg.market.crash_sent).is_some_and(|at| t.crash == at) {
            // (A moment for the message to leave the process.)
            t.t = f32::NEG_INFINITY;
            std::thread::sleep(std::time::Duration::from_millis(300));
            godot_print!("[market] test: crashing ({})", t.crash);
            std::process::exit(3);
        }
        t.t += dt;
        if t.t > 3.0 && s.my_id.is_some() {
            if t.coins > 0 {
                self.character.coins += std::mem::take(&mut t.coins);
                self.save_character();
            }
            for (item, count, price) in std::mem::take(&mut t.sell) {
                let it = Item::new(item, count);
                let _ = self.character.add_item(it);
                let slot = self.character.bag.find(item).unwrap_or(0);
                let r = market::list(
                    &mut self.character,
                    slot,
                    count,
                    price,
                    random_id(),
                    server_now(),
                );
                godot_print!("[market] test: put up {item} x{count} for {price}: {r:?}");
                self.save_character();
                self.market_announce();
            }
            // Every fourth second on the dot, so that two clients reach for the same thing.
            let beat = (super::econ::cycle_clock() / 4.0) as u64;
            let due = std::mem::replace(&mut t.beat, beat) != beat;
            if t.buy > 0 && t.t > 4.0 && due {
                let c = &self.character;
                let sort = Filter::default();
                let view = sort.view(self.rpg.market.shelves.goods(), c.combat_level());
                let next = view
                    .into_iter()
                    .find(|g| market::can_buy(c, g).is_ok())
                    .map(|g| g.id);
                if let Some(id) = next {
                    t.buy -= 1;
                    t.t = 3.0;
                    let coins = self.character.coins;
                    self.rpg.market.test = Some(t);
                    let r = self.market_apply(Act::MarketBuy, &Key::Good(id));
                    godot_print!("[market] test: buy with {coins}: {r:?}");
                    return;
                }
            }
        }
        self.rpg.market.test = Some(t);
    }

    /// UI tour: a busy market nobody has to be there for (`goods` rows of long names).
    pub(super) fn market_tour(&mut self, tab: usize, goods: bool, focus: &str) {
        let ui = &mut self.rpg.market;
        ui.shelves.clear();
        ui.filter = Filter {
            sort: market::Sort::Dearest,
            ..Filter::default()
        };
        (ui.online, ui.others) = (goods, usize::from(goods) * 2);
        if goods {
            let (a, b) = market::tour_goods();
            ui.names = [
                (901, "Marzipan Tuppence".to_owned()),
                (902, "Bea".to_owned()),
            ]
            .into();
            ui.shelves.set(901, 1, &a);
            ui.shelves.set(902, 2, &b);
        }
        self.open_station_here(Screen::Market);
        self.station_tour_focus(tab, focus);
    }

    /// UI tour: a stack about to be put up, with its amount and price buttons.
    pub(super) fn market_tour_sell(&mut self) {
        self.market_tour(TAB_SELL, true, "Red Tonic");
        let row = self.station_keys().iter().position(|k| {
            matches!(k, Key::Bag(i) if self.character.bag.get(*i).is_some_and(|it| it.count > 1))
        });
        if let Some(i) = row {
            self.station_select(i);
        }
    }
}

/// A party member's name (roster: they may be in another zone).
fn member_name(s: &Session, id: PlayerId) -> String {
    s.zone
        .party
        .get(&id)
        .map_or_else(|| s.remote_name(id), |m| m.name.clone())
}

/// The buttons `-c -b -a +a +b +c`.
fn steps<T: TryInto<i32> + Copy>(by: [T; 3], act: fn(i32) -> Act) -> Vec<(String, Act)> {
    let n = by.map(|x| x.try_into().unwrap_or(1));
    let minus = n.iter().rev().map(|x| (format!("-{x}"), act(-x)));
    let plus = n.iter().map(|x| (format!("+{x}"), act(*x)));
    minus.chain(plus).collect()
}
