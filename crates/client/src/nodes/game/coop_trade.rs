//! Trading face to face: the steps on the wire (`coop_protocol::TradeStep`), who settles it and
//! the keys; what it looks like is in `trade_window.rs`, the rules in `logic/trade.rs`. Started
//! from the party window or with Up next to a player; the other one gets an invitation: a card
//! that waits while they are busy and takes keys only once they stand still. Ready locks your
//! offer.
//!
//! When both are ready on the same offers, and both said they can use the server's store, each
//! side hands its half to the server (`StoreOp::Trade` through `Game::store_ask`) and the
//! window waits for the outcome ([`Phase::Settling`], `logic/trade/settle.rs`). The goods don't
//! depend on the window: it may close, the connection drop or the game end; the outcome comes
//! with the next join at the latest, whatever the other side does.
//!
//! Without a store each side moves what it gives into its saved trade journal (escrow) and says
//! so (`Prepared`), and takes what it gets once it has heard the other side is prepared too
//! (`logic/trade.rs`: a dropped connection or a crash in between is resolved the next time both
//! are online, never duplicating or losing anything).
//!
//! Test hook `--trade-crash=prepared|committed`: the process exits right after saving that
//! step (our half in the journal; the goods we got) and before telling anyone, like a crash or
//! a pulled cable; the next start resolves it.
//!
//! Test hook `--trade-test`: two bots next to each other trade (the lower id asks, the other
//! accepts); each offers its last bag item (the asker also 25 coins), then both get ready.

use coop_protocol::{
    ClientMsg, Delivery, GameEvent, Goods, PlayerId, PublicId, StoreAnswer, StoreOp, TradeStep,
};
use godot::builtin::Side;
use godot::classes::{CanvasLayer, Control, Input, Os};
use godot::prelude::*;

use super::trade_window::{Focus, Win};
use super::{Game, Session};
use crate::logic::items::Item;
use crate::logic::party;
use crate::logic::plausible;
use crate::logic::trade::settle::{News, Settling, Settlings};
use crate::logic::trade::{self, Out, Peer, Phase, Trade};
use crate::logic::{custody, identity};
use crate::nodes::{audio, hands, notices, prefs, speech};

/// An unanswered invitation lapses after this long, longer with Settings -> Access -> Messages stay
/// or Time to react ([`patience`]).
const ASK_SECS: f32 = 20.0;
/// Who asked waits for the slowest of friends: their game says so when the invitation lapses.
const ASKED_SECS: f32 = ASK_SECS * MOST_TIME + 3.0;
/// The most those options give (300 %).
const MOST_TIME: f32 = 3.0;

/// What becomes of a request of ours to `to`, with the trade there is (its phase and who with).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Go,
    /// The one we asked before may take a minute to answer: that request is withdrawn first.
    Instead,
    /// They haven't answered yet.
    Waits,
    Busy,
}

fn ask(live: Option<(Phase, u32)>, to: u32) -> Ask {
    match live {
        None => Ask::Go,
        Some((Phase::Asked, who)) if who == to => Ask::Waits,
        Some((Phase::Asked, _)) => Ask::Instead,
        Some(_) => Ask::Busy,
    }
}

/// Somebody asks us while our own request to another waits, longer than most take to answer: theirs
/// goes first.
fn gives_way(phase: Option<Phase>, age: f32) -> bool {
    phase == Some(Phase::Asked) && age > ASK_SECS
}

/// How long an unanswered trade waits in `phase`, with our options (1.0 = 100 %).
fn patience(phase: Phase, stay: f32, react: f32) -> f32 {
    match phase {
        Phase::Asked => ASKED_SECS,
        _ => ASK_SECS * stay.max(react).clamp(1.0, MOST_TIME),
    }
}
/// The window waits this long for the server (which gives up on a trade after 30 s). The
/// outcome is told whenever it comes.
const SETTLE_SECS: f32 = 40.0;
/// Standing still this long before an invitation takes keys.
const ARM_SECS: f32 = 0.35;
/// An open trade ends when the two are further apart than this (somebody was knocked away or
/// fell).
const FAR: f32 = trade::RANGE * 2.0;
/// After the other side changed its offer, Ready waits this long.
const LOOK_SECS: f32 = 1.0;
/// While the coins run, they are told to the other side this often.
const COINS_EVERY: f32 = 0.3;
/// What they offer is read aloud once it has stood this long (their coins run in small steps).
const SETTLED_SECS: f32 = 0.8;
/// Slower than this counts as standing (somebody may run on after a tap).
const STILL_SPEED: f32 = 5.0;

pub(super) struct TradeUi {
    pub(super) layer: Gd<CanvasLayer>,
    /// The invitation on screen.
    pub(super) card: Option<Gd<Control>>,
    pub(super) win: Option<Win>,
    pub(super) trade: Option<Trade>,
    pub(super) peer_name: String,
    age: f32,
    pub(super) focus: Focus,
    /// Bag slots in our offer (the window's working copy).
    pub(super) slots: Vec<usize>,
    pub(super) coins: u32,
    pub(super) dirty: bool,
    /// A line in the window instead of the key hints.
    pub(super) msg: Option<String>,
    /// Where the mouse was when it last chose a row.
    pub(super) mouse: Option<Vector2>,
    /// The invitation waits: we are in a menu, a fight...
    pub(super) hidden: bool,
    /// The invitation takes keys (we stand still).
    pub(super) armed: bool,
    /// How long we have stood still.
    still: f32,
    hold: trade::CoinHold,
    /// One step of the coins (each press on their row changes it).
    pub(super) coin_step: u32,
    /// Read aloud: the invitation's lines, their last offer, that they are ready.
    pub(super) card_said: String,
    offer_said: String,
    ready_said: bool,
    /// The coins changed and the other side doesn't know yet; seconds since they were told.
    untold: bool,
    told_t: f32,
    /// Seconds since the other side changed its offer.
    theirs_t: f32,
    /// Partners that already paid trade XP this session.
    xp: trade::XpLedger,
    test: bool,
    test_t: f32,
    test_step: u8,
    /// Trades the server is settling, and the one of them the window shows.
    settling: Settlings,
    settle_id: u64,
    /// Our journal entry for the live trade (after we prepared).
    live_nonce: u64,
    /// Whom that trade is with.
    live_peer: Option<PlayerId>,
    /// Unfinished trades the player was told about.
    told: std::collections::BTreeSet<u64>,
    /// Seconds to the next resolution round for unfinished journal entries.
    sync_t: f32,
    crash_at: Option<String>,
}

impl TradeUi {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let test = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .any(|a| *a == "--trade-test");
        Self {
            layer: layer.clone(),
            card: None,
            win: None,
            trade: None,
            peer_name: String::new(),
            age: 0.0,
            focus: Focus::Ready,
            slots: Vec::new(),
            coins: 0,
            dirty: true,
            msg: None,
            mouse: None,
            hidden: false,
            armed: false,
            still: 0.0,
            hold: Default::default(),
            coin_step: 10,
            card_said: String::new(),
            offer_said: String::new(),
            ready_said: false,
            untold: false,
            told_t: 0.0,
            theirs_t: 0.0,
            xp: Default::default(),
            test,
            test_t: 0.0,
            test_step: 0,
            settling: Settlings::default(),
            settle_id: 0,
            live_nonce: 0,
            live_peer: None,
            told: Default::default(),
            sync_t: 3.0,
            crash_at: Os::singleton()
                .get_cmdline_user_args()
                .as_slice()
                .iter()
                .find_map(|a| {
                    a.to_string()
                        .strip_prefix("--trade-crash=")
                        .map(str::to_owned)
                }),
        }
    }

    /// A trade, or a request for one, is on.
    pub(super) fn is_live(&self) -> bool {
        self.trade.as_ref().is_some_and(Trade::is_live)
    }

    pub(super) fn phase(&self) -> Option<Phase> {
        self.trade.as_ref().map(|t| t.phase)
    }

    /// The window is up, or an invitation we stand still for (not while just waiting for an
    /// answer to our request, nor while the invitation leaves us be).
    pub fn captures_input(&self) -> bool {
        !self.test
            && match self.phase() {
                Some(Phase::Open | Phase::Settling) => true,
                Some(Phase::Invited) => self.armed && !self.hidden,
                _ => false,
            }
    }

    /// The window waits for the server's word.
    pub(super) fn is_settling(&self) -> bool {
        let t = self.trade.as_ref();
        t.is_some_and(|t| t.phase == Phase::Settling)
    }

    /// Trade `id` is over: its window closes, if it is still up.
    fn settled(&mut self, id: u64) {
        if self.is_settling() && self.settle_id == id {
            self.close();
        }
    }

    /// `--trade-crash=<at>`: the process ends here.
    pub fn crash_test(&self, at: &str) {
        if self.crash_at.as_deref() != Some(at) {
            return;
        }
        godot_print!(
            "[trade] test: crashing after the {} was saved",
            if at == "prepared" { "escrow" } else { "commit" }
        );
        std::process::exit(3);
    }

    /// The trade window (not just an invitation) is on screen.
    pub fn window_open(&self) -> bool {
        self.win.is_some() && matches!(self.phase(), Some(Phase::Open | Phase::Settling))
    }

    /// Takes the card or the window down and forgets the trade (tells nobody).
    pub(super) fn close(&mut self) {
        if let Some(mut r) = self.card.take() {
            r.queue_free();
        }
        if let Some(mut w) = self.win.take() {
            w.root.queue_free();
        }
        self.trade = None;
        self.settle_id = 0;
        self.slots.clear();
        self.coins = 0;
        self.msg = None;
        self.hidden = false;
        self.armed = false;
        self.still = 0.0;
        self.hold = Default::default();
        self.coin_step = 10;
        self.card_said.clear();
        self.offer_said.clear();
        self.ready_said = false;
        self.untold = false;
    }

    /// A line in the window (toasts are hidden under it).
    fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        speech::say_as("trade", &text, speech::Priority::Normal);
        self.msg = Some(text);
        self.dirty = true;
    }

    /// Reads aloud what the other side offers, once per change, and that they are ready.
    fn say_theirs(&mut self) {
        let Some(t) = &self.trade else { return };
        let ready = t.their_ready == Some((t.their_rev, t.my_rev));
        let tell = |text: &str| {
            speech::say_as("trade", text, speech::Priority::Normal);
        };
        if ready || self.theirs_t >= SETTLED_SECS {
            let offer = trade::offer_text(&t.theirs, t.their_coins);
            if offer != self.offer_said {
                // (Nothing yet is no news.)
                if !self.offer_said.is_empty() || !t.theirs.is_empty() || t.their_coins > 0 {
                    tell(&format!("{} gives: {offer}", self.peer_name));
                }
                self.offer_said = offer;
            }
        }
        if ready && !self.ready_said {
            tell(&format!("{} is ready", self.peer_name));
        }
        self.ready_said = ready;
    }
}

/// A trade that happened, for the news of it.
struct Done<'a> {
    /// Raw `PlayerId` (0: not here any more).
    peer: u32,
    name: &'a str,
    gave: (&'a [Item], u32),
    got: (&'a [Item], u32),
    nonce: u64,
}

fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

/// The id of a player's character (0 = unknown): two players may have the same name, and one
/// player several characters.
pub(super) fn peer_uid(s: &Session, id: PlayerId) -> u64 {
    s.zone
        .party
        .get(&id)
        .map_or(0, |m| trade::uid(m.who, &m.name))
}

/// A party member's name (roster: they may be in another zone).
fn member_name(s: &Session, id: PlayerId) -> String {
    s.zone
        .party
        .get(&id)
        .map_or_else(|| s.remote_name(id), |m| m.name.clone())
}

pub(super) fn nonce() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut x = t ^ 0x9e37_79b9_7f4a_7c15 ^ (u64::from(std::process::id()) << 32);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x.max(1)
}

fn send_step(s: &Session, to: PlayerId, step: TradeStep) {
    s.send(ClientMsg::Event(GameEvent::Trade { to, step }));
}

fn send_out(s: &Session, to: PlayerId, out: Out) {
    let step = match out {
        Out::Offer { rev, items, coins } => TradeStep::Offer { rev, items, coins },
        Out::Ready { rev, peer_rev } => TradeStep::Ready { rev, peer_rev },
        Out::ReadyByServer {
            rev,
            peer_rev,
            nonce,
        } => TradeStep::ReadyByServer {
            rev,
            peer_rev,
            nonce,
        },
    };
    send_step(s, to, step);
}

impl Session {
    /// Why trading waits (a running trial, a boss encounter, a fight); `None` when it may
    /// start. One rule for the "trade with ..." prompt, its Up press and the Party window.
    pub(super) fn trade_wait(&self) -> Option<&'static str> {
        let since = self.time - self.combat.last_fight_t;
        party::trade_wait(
            self.trials.running(),
            party::in_fight(self.enc.boss_active, since),
        )
    }
}

impl Game {
    /// Ask `who` (in our zone) to trade.
    pub(super) fn trade_request(&mut self, s: &mut Session, who: PlayerId) {
        if s.duel_forbids("No trading") {
            return;
        }
        if let Some(why) = s.trade_wait() {
            // (The Party window's trade too: not while a trial or a fight is on.)
            s.toast(why);
            godot_print!("[trade] not now: {why}");
            return;
        }
        let live = s.coop.trade.trade.as_ref().filter(|t| t.is_live());
        match ask(live.map(|t| (t.phase, t.peer)), who.0) {
            Ask::Go => {}
            Ask::Instead => self.trade_cancel(s),
            Ask::Waits => {
                let name = s.coop.trade.peer_name.clone();
                s.toast(format!("{name} hasn't answered yet"));
                return;
            }
            Ask::Busy => {
                s.toast("You are already trading");
                return;
            }
        }
        let feet = s.player.bind().feet();
        let near = s
            .remotes
            .get(&who)
            .is_some_and(|r| (r.bind().feet() - feet).length() <= trade::RANGE);
        if !near {
            s.toast("Walk up to them to trade");
            return;
        }
        let name = s.remote_name(who);
        godot_print!("[trade] asking {name}#{}", who.0);
        s.coop.trade.trade = Some(Trade::asked(who.0));
        s.coop.trade.peer_name = name.clone();
        s.coop.trade.age = 0.0;
        send_step(s, who, TradeStep::Request);
        s.toast(format!("Asked {name} to trade"));
        audio::play(crate::logic::audio::ev::TRADE_OPEN);
    }

    pub(super) fn trade_on_event(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        to: PlayerId,
        step: TradeStep,
    ) {
        if Some(to) != s.my_id {
            return;
        }
        let ours = s
            .coop
            .trade
            .trade
            .as_ref()
            .is_some_and(|t| t.peer == from.0 && t.is_live());
        let phase = s.coop.trade.phase();
        match step {
            // We asked each other at the same moment: that is a yes from both.
            TradeStep::Request if ours && phase == Some(Phase::Asked) => {
                godot_print!("[trade] we both asked: #{}", from.0);
                self.trade_opened(s, from);
            }
            TradeStep::Request => {
                if gives_way(phase, s.coop.trade.age) {
                    self.trade_cancel(s);
                }
                if s.coop.trade.is_live() && !ours
                    || s.coop.duel.on()
                    || !prefs::trade_requests()
                {
                    send_step(s, from, TradeStep::Decline);
                    return;
                }
                let name = s.remote_name(from);
                godot_print!("[trade] {name}#{} asks to trade", from.0);
                s.coop.trade.close();
                s.coop.trade.trade = Some(Trade::invited(from.0));
                s.coop.trade.peer_name = name.clone();
                s.coop.trade.age = 0.0;
                s.coop.trade.dirty = true;
                if self.trade_busy(s).is_some() {
                    // (The card waits until they are free; else it says so itself.)
                    s.toast(format!("{name} wants to trade"));
                }
                audio::play(crate::logic::audio::ev::TRADE_REQUEST);
            }
            TradeStep::Accept if ours => {
                godot_print!("[trade] accepted by #{}", from.0);
                self.trade_opened(s, from);
            }
            TradeStep::Decline if ours => {
                let name = s.coop.trade.peer_name.clone();
                s.coop.trade.close();
                s.toast(format!("{name} doesn't want to trade now"));
            }
            TradeStep::Offer { rev, items, coins } if ours => {
                godot_print!(
                    "[trade] offer from #{} rev={rev} items={} coins={coins}",
                    from.0,
                    items.len()
                );
                if let Some(t) = &mut s.coop.trade.trade {
                    t.on_offer(rev, items, coins);
                }
                s.coop.trade.theirs_t = 0.0;
                s.coop.trade.dirty = true;
            }
            TradeStep::Ready { rev, peer_rev } if ours => {
                godot_print!("[trade] #{} ready rev={rev}/{peer_rev}", from.0);
                if let Some(t) = &mut s.coop.trade.trade {
                    t.on_ready(rev, peer_rev);
                }
                s.coop.trade.dirty = true;
                self.trade_try_commit(s);
            }
            TradeStep::ReadyByServer {
                rev,
                peer_rev,
                nonce,
            } if ours => {
                godot_print!(
                    "[trade] #{} ready rev={rev}/{peer_rev}, by the server",
                    from.0
                );
                if let Some(t) = &mut s.coop.trade.trade {
                    t.on_ready_by_server(rev, peer_rev, nonce);
                }
                s.coop.trade.dirty = true;
                self.trade_try_commit(s);
            }
            TradeStep::Cancel if ours => {
                let name = s.coop.trade.peer_name.clone();
                godot_print!("[trade] cancelled by #{}", from.0);
                // (Our half may be with the server already, waiting for theirs.)
                let id = s.coop.trade.settle_id;
                self.trade_call_off(s, |t| t.id == id);
                s.coop.trade.close();
                s.toast(match phase {
                    Some(Phase::Invited) => format!("{name} no longer asks to trade"),
                    // (Their invitation lapsed: a no would have been a Decline.)
                    Some(Phase::Asked) => format!("{name} didn't answer"),
                    _ => format!("{name} cancelled the trade"),
                });
                audio::play(crate::logic::audio::ev::UI_CANCEL);
            }
            TradeStep::Cancel => {
                self.trade_call_off(s, |t| t.peer == from.0);
                // They gave up before preparing (their bag changed): our escrow comes back.
                // (Only from the peer of that trade: anybody else's late Cancel took our escrow
                // back while the peer went on and got it too.)
                let ours = s.coop.trade.live_peer == Some(from);
                let n = if ours { s.coop.trade.live_nonce } else { 0 };
                let r = crate::logic::lend::lend(
                    &mut self.character,
                    |c| &mut c.coop.trades,
                    |c, j| trade::abort_unheard(j, c, n),
                );
                if let Some(r) = r {
                    godot_print!("[trade] cancelled by #{} before they prepared", from.0);
                    self.trade_resolved(s, from, r);
                }
            }
            TradeStep::Done => {
                godot_print!("[trade] #{} finished their half", from.0);
            }
            TradeStep::Prepared { nonce } => {
                let name = member_name(s, from);
                let live = s.coop.trade.live_nonce;
                godot_print!("[trade] {name}#{} prepared nonce={nonce}", from.0);
                let who = Peer {
                    name: &name,
                    uid: peer_uid(s, from),
                };
                let r = crate::logic::lend::lend(
                    &mut self.character,
                    |c| &mut c.coop.trades,
                    |c, j| {
                        trade::on_peer(j, c, who, nonce, live, Some(trade::JState::Prepared), false)
                    },
                );
                self.trade_resolved(s, from, r);
            }
            TradeStep::Sync {
                mine,
                yours,
                state,
                reply,
            } => {
                let name = member_name(s, from);
                godot_print!(
                    "[trade] sync from {name}#{}: theirs={mine} ours={yours} state={state} reply={reply}",
                    from.0
                );
                let who = Peer {
                    name: &name,
                    uid: peer_uid(s, from),
                };
                let r = crate::logic::lend::lend(
                    &mut self.character,
                    |c| &mut c.coop.trades,
                    |c, j| {
                        trade::on_peer(
                            j,
                            c,
                            who,
                            mine,
                            yours,
                            trade::JState::from_wire(state),
                            reply,
                        )
                    },
                );
                self.trade_resolved(s, from, r);
            }
            _ => {}
        }
    }

    /// What didn't fit into the bag: kept in the save, and put into the bag when there is room
    /// (`custody::settle_owed`). The caller saves.
    fn keep_safe(&mut self, s: &mut Session, items: Vec<Item>) {
        if items.is_empty() {
            return;
        }
        godot_print!("[trade] no room for {} stack(s): kept", items.len());
        self.character.coop.custody.owed.extend(items);
        s.toast("Your bag is full: the rest is kept for you until there is room");
    }

    /// Applies what the journal did with a peer's message: saves first, then tells the peer.
    fn trade_resolved(&mut self, s: &mut Session, peer: PlayerId, r: trade::Resolution) {
        self.keep_safe(s, r.overflow.clone());
        if r.changed {
            self.save_character();
            self.sync_character(s);
        }
        if let Some(e) = &r.committed {
            if s.coop.trade.live_nonce == e.nonce {
                s.coop.trade.live_nonce = 0;
                s.coop.trade.live_peer = None;
            }
            self.trade_done(
                s,
                &Done {
                    peer: peer.0,
                    name: &e.peer_name,
                    gave: (&e.gave, e.gave_coins),
                    got: (&e.got, e.got_coins),
                    nonce: e.nonce,
                },
            );
            let coins = e.gave_coins.max(e.got_coins);
            let moved = coins > 0 || !e.gave.is_empty() || !e.got.is_empty();
            self.trade_reward(s, &e.peer_name, moved);
            s.coop.trade.crash_test("committed");
        }
        if let Some(e) = &r.aborted {
            godot_print!(
                "[trade] aborted nonce={} with {}: escrow back ({} items, {} coins)",
                e.nonce,
                e.peer_name,
                e.gave.len(),
                e.gave_coins
            );
            if s.coop.trade.live_nonce == e.nonce {
                s.coop.trade.live_nonce = 0;
                s.coop.trade.live_peer = None;
            }
            s.toast(format!(
                "The trade with {} didn't go through: your items are back",
                e.peer_name
            ));
        }
        if r.deleted {
            godot_print!(
                "[trade] journal: {} unfinished",
                self.character.coop.trades.len()
            );
        }
        if let Some((mine, yours, state, reply)) = r.send {
            send_step(
                s,
                peer,
                TradeStep::Sync {
                    mine,
                    yours,
                    state,
                    reply,
                },
            );
        }
    }

    /// A trade happened, one way or the other: the news, the quest, the XP.
    fn trade_done(&mut self, s: &mut Session, d: &Done) {
        let list = |items: &[Item]| {
            let lines: Vec<String> = items.iter().map(Item::label).collect();
            lines.join(", ")
        };
        let after = self.character.coins;
        let before = after.saturating_add(d.gave.1).saturating_sub(d.got.1);
        godot_print!(
            "[trade] done with #{}: gave=[{}]+{}c got=[{}]+{}c coins {before}->{after} nonce={}",
            d.peer,
            list(d.gave.0),
            d.gave.1,
            list(d.got.0),
            d.got.1,
            d.nonce
        );
        s.toast(format!("Traded with {}", d.name));
        audio::play(crate::logic::audio::ev::TRADE_DONE);
    }

    /// What a trade with `name` earns, once it is certain (the goods may still be on their way).
    fn trade_reward(&mut self, s: &mut Session, name: &str, moved: bool) {
        s.quests.push(crate::logic::quests::QuestEvent::Trade);
        // Kinship once per partner (no farming by passing an item back and forth).
        let xp = s.coop.trade.xp.xp_for(name, moved);
        if xp > 0.0 {
            self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, xp);
        }
    }

    // -- By the server ----------------------------------------------------------------------

    /// Who `peer` is to the server, if it can settle a trade between us as far as we know.
    fn trade_peer_who(s: &Session, peer: PlayerId) -> Option<PublicId> {
        let me = s.store.who;
        let who = s.zone.party.get(&peer)?.who;
        // (Two characters of one player are one to the server.)
        (s.store.info.works() && !me.is_none() && !who.is_none() && who != me).then_some(who)
    }

    /// Both agreed that the server settles it: our half leaves for the server, through the
    /// saved journal.
    fn trade_settle(&mut self, s: &mut Session, id: u64) {
        let Some(t) = s.coop.trade.trade.clone() else {
            return;
        };
        let peer = PlayerId(t.peer);
        let name = member_name(s, peer);
        let (gave, want) = (t.give(), t.want());
        let sent = match (t.check(&self.character), Self::trade_peer_who(s, peer)) {
            (Err(e), _) => Err(e.to_string()),
            (_, None) => Err(custody::AskError::NoStore.to_string()),
            (Ok(()), Some(who)) => {
                let op = StoreOp::Trade {
                    trade: id,
                    peer: who,
                    want: want.clone(),
                };
                self.store_ask(s, &t.mine, t.my_coins, op)
                    .map(|_| who)
                    .map_err(|e| e.to_string())
            }
        };
        match sent {
            Ok(who) => {
                godot_print!(
                    "[trade] settling with the server nonce={id} with {name}#{}",
                    peer.0
                );
                let ui = &mut s.coop.trade;
                ui.settling.sent(Settling {
                    id,
                    who,
                    peer: peer.0,
                    name,
                    gave,
                    want,
                    ..Default::default()
                });
                ui.settle_id = id;
                ui.age = 0.0;
                if let Some(t) = &mut ui.trade {
                    t.phase = Phase::Settling;
                }
                ui.dirty = true;
            }
            Err(e) => self.trade_refuse(s, peer, &e),
        }
    }

    /// We can't hold our side of what was agreed: nothing of ours moved, and they must not wait.
    fn trade_refuse(&mut self, s: &mut Session, peer: PlayerId, why: &str) {
        godot_print!("[trade] commit refused: {why}");
        s.toast(format!("Trade: {why}"));
        send_step(s, peer, TradeStep::Cancel);
        s.coop.trade.close();
    }

    /// Asks the server to call off the trades `pick` chooses. (Too late, and nothing changes.)
    fn trade_call_off(&mut self, s: &mut Session, pick: impl Fn(&Settling) -> bool) {
        for trade in s.coop.trade.settling.call_off(pick) {
            godot_print!("[trade] calling off nonce={trade}");
            if let Err(e) = self.store_ask(s, &[], 0, StoreOp::TradeCancel { trade }) {
                // The server gives up by itself.
                godot_print!("[trade] can't call it off: {e}");
            }
        }
    }

    /// The server's word on a trade. If it is off, `gave` is ours again by now.
    pub(super) fn trade_answered(
        &mut self,
        s: &mut Session,
        id: u64,
        who: PublicId,
        gave: &Goods,
        want: &Goods,
        answer: &StoreAnswer,
    ) {
        if matches!(answer, StoreAnswer::Done) {
            let name = s.coop.trade.settling.name_of(id);
            let name = name.unwrap_or_else(|| Self::trade_partner(s, who).1);
            self.trade_reward(s, &name, !gave.is_empty() || !want.is_empty());
            self.save_character_soon();
            let over = match s.coop.trade.settling.on_done(id) {
                News::Over(t) => t,
                News::Half => {
                    // Their goods follow (at once, or when the bag has room).
                    s.coop.trade.settled(id);
                    return;
                }
                // Agreed before a restart: the server's word is all the news there will be.
                News::Unknown => {
                    let (peer, name) = Self::trade_partner(s, who);
                    Settling {
                        id,
                        who,
                        peer,
                        name,
                        gave: gave.clone(),
                        want: want.clone(),
                        ..Default::default()
                    }
                }
            };
            self.trade_over(s, &over);
            return;
        }
        let name = match s.coop.trade.settling.on_refused(id) {
            Some(t) => t.name,
            None => Self::trade_partner(s, who).1,
        };
        godot_print!(
            "[trade] aborted nonce={id} with {name}: escrow back ({} items, {} coins)",
            gave.items.len(),
            gave.coins
        );
        s.coop.trade.settled(id);
        s.toast(format!(
            "The trade with {name} didn't go through: your items are back"
        ));
    }

    /// Their goods are in our bag (about to be saved). `false`: from a trade before a restart.
    pub(super) fn trade_received(&mut self, s: &mut Session, d: &Delivery) -> bool {
        match s.coop.trade.settling.on_goods(d.from, &d.goods) {
            News::Over(t) => self.trade_over(s, &t),
            News::Half => {}
            News::Unknown => {
                godot_print!("[trade] goods of an earlier trade with {}", d.from_name);
                return false;
            }
        }
        true
    }

    fn trade_over(&mut self, s: &mut Session, t: &Settling) {
        s.coop.trade.settled(t.id);
        self.trade_done(
            s,
            &Done {
                peer: t.peer,
                name: &t.name,
                gave: (&custody::unpack(&t.gave), t.gave.coins),
                got: (&custody::unpack(&t.want), t.want.coins),
                nonce: t.id,
            },
        );
    }

    /// The connection id (0: not here) and name of the player `who`.
    fn trade_partner(s: &Session, who: PublicId) -> (u32, String) {
        s.zone
            .party
            .iter()
            .find(|(_, m)| m.who == who)
            .map_or((0, "your partner".into()), |(id, m)| (id.0, m.name.clone()))
    }

    /// The window doesn't wait where no answer can come now, nor for ever.
    fn trade_settle_tick(&mut self, s: &mut Session) {
        if !s.coop.trade.is_settling() {
            return;
        }
        let name = s.coop.trade.peer_name.clone();
        let why = if s.net.is_none() {
            format!("The server settles the trade with {name}: you hear of it when you are back")
        } else if !s.store.info.works() {
            format!("The trade with {name} waits until the server can save again")
        } else if s.coop.trade.age > SETTLE_SECS {
            format!("No word on the trade with {name} yet: the server will tell")
        } else {
            return;
        };
        godot_print!("[trade] the window stops waiting");
        s.coop.trade.close();
        s.toast(why);
    }

    // -- Without a store: the journal between the two ----------------------------------------

    /// Unfinished journal entries (a dropped connection mid-trade): ask the peer whenever they
    /// are online in this world, until resolved.
    fn trade_resolve_tick(&mut self, s: &mut Session, dt: f32) {
        if self.character.coop.trades.is_empty() || s.my_id.is_none() {
            return;
        }
        s.coop.trade.sync_t -= dt;
        if s.coop.trade.sync_t > 0.0 {
            return;
        }
        s.coop.trade.sync_t = 5.0;
        let now = super::econ::server_now();
        let live = s.coop.trade.live_nonce;
        for e in self.character.coop.trades.clone() {
            // The live trade's own messages are still on their way.
            if e.nonce == live && now < e.since + 5 {
                continue;
            }
            let here = s
                .zone
                .party
                .iter()
                .filter(|(id, _)| Some(**id) != s.my_id)
                .map(|(id, m)| {
                    let uid = peer_uid(s, *id);
                    (*id, Peer { name: &m.name, uid })
                });
            let Some(peer) = e.pick_peer(here) else {
                if s.coop.trade.told.insert(e.nonce) {
                    godot_print!("[trade] unfinished with {}: not here", e.peer_name);
                    s.toast(format!(
                        "Your trade with {} is unfinished: it is settled when you both play here",
                        e.peer_name
                    ));
                }
                continue;
            };
            godot_print!(
                "[trade] resolving nonce={} with {}#{} (we are {:?})",
                e.nonce,
                e.peer_name,
                peer.0,
                e.state
            );
            send_step(
                s,
                peer,
                TradeStep::Sync {
                    mine: e.nonce,
                    yours: e.peer_nonce,
                    state: trade::JState::wire(Some(e.state)),
                    reply: false,
                },
            );
        }
    }

    pub(super) fn trade_on_player_left(&mut self, s: &mut Session, id: PlayerId) {
        if s.coop
            .trade
            .trade
            .as_ref()
            .is_some_and(|t| t.peer == id.0 && t.is_live())
        {
            if s.coop.trade.is_settling() {
                // The server has our half, and settles it without them.
                s.coop.trade.dirty = true;
                return;
            }
            godot_print!("[trade] partner left: cancelled");
            s.coop.trade.close();
            s.toast("Trade cancelled: they left");
        }
    }

    /// Our offer changed in the window: tell the peer.
    fn trade_push_offer(&mut self, s: &mut Session) {
        let (slots, coins) = (s.coop.trade.slots.clone(), s.coop.trade.coins);
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        match t.set_offer(&self.character, &slots, coins) {
            Ok(out) => {
                let peer = PlayerId(t.peer);
                send_out(s, peer, out);
            }
            Err(e) => s.coop.trade.say(format!("Can't: {e}")),
        }
        s.coop.trade.untold = false;
        s.coop.trade.told_t = 0.0;
        s.coop.trade.dirty = true;
    }

    fn trade_ready(&mut self, s: &mut Session) {
        if s.coop.trade.is_settling() {
            return;
        }
        if s.coop.trade.untold {
            self.trade_push_offer(s);
        }
        let peer = s.coop.trade.trade.as_ref().map(|t| PlayerId(t.peer));
        let by_server = peer.is_some_and(|p| Self::trade_peer_who(s, p).is_some());
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        let ready = if by_server {
            t.ready_by_server(&self.character, identity::random_id())
        } else {
            t.ready(&self.character)
        };
        match ready {
            Ok(out) => {
                let peer = PlayerId(t.peer);
                godot_print!("[trade] ready");
                send_out(s, peer, out);
                audio::play(crate::logic::audio::ev::TRADE_READY);
                self.trade_try_commit(s);
            }
            Err(e) => {
                s.coop.trade.say(format!("Can't: {e}"));
                audio::play(crate::logic::audio::ev::UI_CANCEL);
            }
        }
        s.coop.trade.dirty = true;
    }

    /// Both ready on the same offers: the server settles it if both said so; else move what we
    /// give into the journal (escrow), save, tell them. We take what we get when we hear they are prepared too (`trade_resolved`).
    fn trade_try_commit(&mut self, s: &mut Session) {
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        if t.crossed() {
            let peer = PlayerId(t.peer);
            self.trade_refuse(s, peer, "your bag changed at the last moment, trade again");
            return;
        }
        if !t.agreed() {
            return;
        }
        if let Some(id) = t.by_server() {
            self.trade_settle(s, id);
            return;
        }
        let peer = PlayerId(t.peer);
        let name = member_name(s, peer);
        let uid = peer_uid(s, peer);
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        let r = crate::logic::lend::lend(
            &mut self.character,
            |c| &mut c.coop.trades,
            |c, j| {
                trade::prepare(
                    t,
                    c,
                    j,
                    Peer { name: &name, uid },
                    nonce(),
                    super::econ::server_now(),
                )
            },
        );
        match r {
            Ok(n) => {
                self.save_character();
                self.sync_character(s);
                godot_print!("[trade] prepared nonce={n} with {name}#{}", peer.0);
                s.coop.trade.crash_test("prepared");
                s.coop.trade.live_nonce = n;
                s.coop.trade.live_peer = Some(peer);
                send_step(s, peer, TradeStep::Prepared { nonce: n });
                s.toast(format!("Trade with {name} agreed..."));
                // The window closes; the trade finishes when they confirm.
                s.coop.trade.close();
            }
            Err(e) => self.trade_refuse(s, peer, &e.to_string()),
        }
    }

    fn trade_cancel(&mut self, s: &mut Session) {
        if let Some(t) = &s.coop.trade.trade {
            let peer = PlayerId(t.peer);
            if t.is_live() {
                send_step(s, peer, TradeStep::Cancel);
            }
        }
        godot_print!("[trade] cancelled");
        if s.coop.trade.is_settling() {
            // The outcome is told when the server says it (it may have happened already).
            let id = s.coop.trade.settle_id;
            self.trade_call_off(s, |t| t.id == id);
            s.toast("Calling the trade off...");
        }
        s.coop.trade.close();
        audio::play(crate::logic::audio::ev::UI_CANCEL);
    }

    fn trade_accept(&mut self, s: &mut Session) {
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        t.open();
        let peer = PlayerId(t.peer);
        godot_print!("[trade] accepted #{}", peer.0);
        send_step(s, peer, TradeStep::Accept);
        s.coop.trade.dirty = true;
        s.coop.trade.theirs_t = 0.0;
        // An empty offer, so the other side knows our rev.
        self.trade_push_offer(s);
    }

    /// The invitation's answer.
    pub(super) fn trade_answer(&mut self, s: &mut Session, yes: bool) {
        if yes {
            self.trade_accept(s);
        } else {
            let peer = PlayerId(s.coop.trade.trade.as_ref().map_or(0, |t| t.peer));
            godot_print!("[trade] declined #{}", peer.0);
            send_step(s, peer, TradeStep::Decline);
            s.coop.trade.close();
            audio::play(crate::logic::audio::ev::UI_CANCEL);
        }
    }

    /// They said yes (or asked us too). We may have opened something while we waited: a look
    /// into the bag gives way to the trade.
    fn trade_opened(&mut self, s: &mut Session, peer: PlayerId) {
        if !s.coop.trade.test {
            self.close_menu();
            self.close_station();
            self.close_pause();
            s.zone.close_overlay();
            self.music_put_away(s, None);
            // (Else it holds the keys until the next tick, and we would count as busy.)
            s.social.music_hold = false;
            if let Some(why) = self.trade_busy(s) {
                self.trade_stop(s, why);
                return;
            }
        }
        if let Some(t) = &mut s.coop.trade.trade {
            t.open();
        }
        s.coop.trade.dirty = true;
        s.coop.trade.theirs_t = 0.0;
        godot_print!("[trade] window open with #{}", peer.0);
    }

    /// Why a trade can't be on screen now.
    pub(super) fn trade_busy(&self, s: &Session) -> Option<&'static str> {
        if !s.combat.vitals.is_alive() {
            Some("you are down")
        } else if s.trials.running() {
            Some("a trial is on")
        } else if s.trade_wait().is_some() {
            Some("you are in a fight")
        } else if self.menu_is_open()
            || s.quests.captures_input()
            || s.quests.dialogue_open()
            || s.social.captures_input()
            || s.lodging.captures_input()
            || s.zone.overlay_open()
            || s.zone.fade_active()
            || s.coop.window_busy()
            || s.coop.duel.on()
            || self.prof_busy(s)
        {
            Some("you are busy")
        } else {
            None
        }
    }

    /// Ends the trade for a reason of ours, and says it.
    fn trade_stop(&mut self, s: &mut Session, why: &str) {
        godot_print!("[trade] stopped: {why}");
        self.trade_cancel(s);
        s.toast(format!("Trade cancelled: {why}"));
    }

    /// Keys while the window or an invitation has them.
    pub(super) fn trade_keys(&mut self, s: &mut Session) {
        let ok = just("ui_accept");
        match s.coop.trade.phase() {
            Some(Phase::Invited) => {
                // (One button may do two of these things; the one that confirms menus says yes.)
                // (Dash is also a direction of the menus on half a gamepad: here nothing moves.)
                if (hands::back() || hands::just_pressed("dash")) && !ok {
                    self.trade_answer(s, false);
                } else if hands::just_pressed("jump") || ok {
                    self.trade_answer(s, true);
                }
                return;
            }
            Some(Phase::Open | Phase::Settling) => {}
            _ => return,
        }
        // (Dash is no way out of the window: it is Shift and RB, easily pressed in passing.)
        if (just("menu") || just("ui_cancel")) && !ok {
            self.trade_cancel(s);
            return;
        }
        let ui = &s.coop.trade;
        let Some(w) = &ui.win else { return };
        // Jump / Attack confirm too (Enter / A press the focused row themselves).
        if (just("jump") || just("attack")) && !ok {
            w.press(ui.focus);
        }
        // (Every way to move with a gamepad works menus by itself.)
        if prefs::prompt_device() == crate::logic::bindings::Device::Gamepad {
            return;
        }
        for (key, engine, side) in [
            ("move_up", "ui_up", Side::TOP),
            ("move_down", "ui_down", Side::BOTTOM),
            ("move_left", "ui_left", Side::LEFT),
            ("move_right", "ui_right", Side::RIGHT),
        ] {
            if just(key) && !just(engine) {
                w.step(ui.focus, side);
            }
        }
    }

    /// A row of the window was picked.
    pub(super) fn trade_do(&mut self, s: &mut Session, f: Focus) {
        let Some(t) = &s.coop.trade.trade else { return };
        let (locked, empty) = (t.my_ready.is_some(), !t.moves_anything());
        s.coop.trade.msg = None;
        s.coop.trade.dirty = true;
        match f {
            Focus::Cancel => self.trade_cancel(s),
            _ if s.coop.trade.is_settling() => {
                s.coop
                    .trade
                    .say("The server has your offer: wait, or cancel");
            }
            Focus::Ready if locked => s.coop.trade.say("Waiting for them to be ready"),
            Focus::Ready if empty && s.coop.trade.coins == 0 => {
                s.coop.trade.say("Nobody has offered anything yet");
            }
            Focus::Ready if s.coop.trade.theirs_t < LOOK_SECS => {
                s.coop
                    .trade
                    .say("They just changed their offer: look again");
            }
            Focus::Ready => self.trade_ready(s),
            Focus::Bag(_) if locked => {
                s.coop
                    .trade
                    .say("Your offer is locked: cancel to change it");
            }
            Focus::Bag(slot) => {
                let ui = &mut s.coop.trade;
                if let Some(i) = ui.slots.iter().position(|x| *x == slot) {
                    ui.slots.remove(i);
                } else if let Some(it) = self.character.bag.get(slot)
                    && !plausible::item(it)
                {
                    ui.say(format!("Can't: {}", trade::TradeError::Strange));
                    audio::play(crate::logic::audio::ev::UI_CANCEL);
                    return;
                } else if ui.slots.len() < trade::MAX_ITEMS {
                    ui.slots.push(slot);
                } else {
                    ui.say(format!("At most {} stacks at a time", trade::MAX_ITEMS));
                    audio::play(crate::logic::audio::ev::UI_CANCEL);
                    return;
                }
                audio::play(crate::logic::audio::ev::UI_MOVE);
                self.trade_push_offer(s);
            }
            Focus::Coins => {
                let ui = &mut s.coop.trade;
                ui.coin_step = trade::next_coin_step(ui.coin_step, self.character.coins);
                speech::say_as(
                    "value",
                    &format!("steps of {}", ui.coin_step),
                    speech::Priority::Focus,
                );
                audio::play(crate::logic::audio::ev::UI_MOVE);
            }
            Focus::Theirs(_) => {}
        }
    }

    /// The coins: Left / Right or the mouse on - / +, held.
    fn trade_coins(&mut self, s: &mut Session, dt: f32) {
        let (dir, big) = Self::trade_coin_keys(s);
        let ui = &mut s.coop.trade;
        ui.told_t += dt;
        let by = ui.hold.tick(dt, dir, big) * i64::from(ui.coin_step) / 10;
        if by != 0 && ui.trade.as_ref().is_some_and(|t| t.my_ready.is_some()) {
            ui.say("Your offer is locked: cancel to change it");
        } else if by != 0 {
            let coins = trade::step_coins(ui.coins, by, self.character.coins);
            if coins != ui.coins {
                ui.coins = coins;
                ui.untold = true;
                ui.msg = None;
                ui.dirty = true;
                audio::play(crate::logic::audio::ev::UI_MOVE);
            }
        }
        if ui.untold && (dir == 0 || ui.told_t >= COINS_EVERY) {
            self.trade_push_offer(s);
        }
    }

    /// An invitation waits while we are busy, and takes keys only once we stand still with
    /// nothing pressed (it came in mid-jump, and Jump is the yes).
    fn trade_invited(&mut self, s: &mut Session, dt: f32) {
        let hidden = self.trade_busy(s).is_some();
        let i = Input::singleton();
        let pressed = [
            "move_left",
            "move_right",
            "move_up",
            "move_down",
            "jump",
            "attack",
            "dash",
        ]
        .iter()
        .any(|a| i.is_action_pressed(*a));
        // (The left mouse button and the right stick are no actions: the weapon is up.)
        let pressed = pressed || s.ranged.aiming() || s.magic.aiming();
        let ui = &mut s.coop.trade;
        let moves = s.player.bind().velocity().x.abs() > STILL_SPEED;
        if hidden || pressed || moves || !s.player.bind().on_floor() {
            ui.still = 0.0;
        } else {
            ui.still += dt;
        }
        let armed = ui.still >= ARM_SECS;
        if hidden != ui.hidden || armed != ui.armed {
            (ui.hidden, ui.armed) = (hidden, armed);
            ui.dirty = true;
        }
    }

    /// The open trade against the world around it: ends it when we are down, a fight or a trial
    /// began or we are too far apart; offers again when the bag changed under the offer.
    fn trade_watch(&mut self, s: &mut Session, dt: f32) {
        let Some(peer) = s.coop.trade.trade.as_ref().map(|t| PlayerId(t.peer)) else {
            return;
        };
        s.coop.trade.theirs_t += dt;
        let feet = s.player.bind().feet();
        let near = s
            .remotes
            .get(&peer)
            .is_some_and(|r| (r.bind().feet() - feet).length() <= FAR);
        let why = if s.coop.trade.test {
            None
        } else if near {
            self.trade_busy(s)
        } else {
            Some("you are too far apart")
        };
        if let Some(why) = why {
            self.trade_stop(s, why);
            return;
        }
        let again = s
            .coop
            .trade
            .trade
            .as_mut()
            .and_then(|t| t.refresh(&self.character).map(|out| (out, t.my_coins)));
        if let Some((out, coins)) = again {
            godot_print!("[trade] our bag changed: offered again");
            send_out(s, peer, out);
            let ui = &mut s.coop.trade;
            ui.slots = ui
                .trade
                .iter()
                .flat_map(|t| t.mine.iter().map(|(i, _)| *i))
                .collect();
            ui.coins = ui.coins.min(coins);
            ui.say("Your bag changed, and your offer with it: look again");
        }
        self.trade_coins(s, dt);
        s.coop.trade.say_theirs();
    }

    pub(super) fn trade_tick(&mut self, s: &mut Session, dt: f32) {
        self.trade_resolve_tick(s, dt);
        let Some(phase) = s.coop.trade.trade.as_ref().map(|t| t.phase) else {
            return;
        };
        s.coop.trade.age += dt;
        if !super::ui_tour::fake(|f| f.bag.is_some()) {
            // (The UI tour's made-up trade waits for no server.)
            self.trade_settle_tick(s);
        }
        let wait = patience(phase, notices::secs(1.0), prefs::timing());
        if matches!(phase, Phase::Asked | Phase::Invited) && s.coop.trade.age > wait {
            godot_print!("[trade] no answer: dropped");
            if phase == Phase::Asked {
                s.toast(format!("{} didn't answer", s.coop.trade.peer_name));
            }
            self.trade_cancel(s);
            return;
        }
        // (Alone there is nobody to trade with: the UI tour's made-up window.)
        if s.my_id.is_some() {
            match phase {
                Phase::Invited => self.trade_invited(s, dt),
                Phase::Open => self.trade_watch(s, dt),
                _ => {}
            }
        }
        self.trade_test(s, dt);
        if s.coop.trade.dirty {
            s.coop.trade.dirty = false;
            self.trade_draw(s);
        }
    }

    /// `--trade-test`: the lower id asks, the other accepts; both offer their first bag item
    /// and 25 coins, then get ready.
    fn trade_test(&mut self, s: &mut Session, dt: f32) {
        if !s.coop.trade.test {
            return;
        }
        s.coop.trade.test_t += dt;
        let Some(t) = &s.coop.trade.trade else {
            return;
        };
        match (t.phase, s.coop.trade.test_step) {
            (Phase::Invited, _) if s.coop.trade.test_t > 1.0 => {
                s.coop.trade.test_t = 0.0;
                self.trade_accept(s);
            }
            (Phase::Open, 0) if s.coop.trade.test_t > 1.0 => {
                s.coop.trade.test_t = 0.0;
                s.coop.trade.test_step = 1;
                // The last bag item (a fresh character's first slot holds its tonics), and
                // coins (granted by the test if it has none).
                let last = self.character.bag.iter().map(|(i, _)| i).last();
                s.coop.trade.slots = last.into_iter().collect();
                if self.character.coins < 25 {
                    self.character.earn(100);
                    godot_print!("[trade] test: +100 coins");
                }
                // The asker (lower id) adds coins, so the two offers differ.
                let asker = s.my_id.is_some_and(|me| me.0 < t.peer);
                s.coop.trade.coins = if asker { 25 } else { 0 };
                self.trade_push_offer(s);
            }
            (Phase::Open, 1) if s.coop.trade.test_t > 2.0 && t.their_rev > 0 => {
                s.coop.trade.test_step = 2;
                self.trade_ready(s);
            }
            _ => {}
        }
    }

    /// Test hook: start a trade with the nearest player (lower id asks).
    pub(super) fn trade_test_start(&mut self, s: &mut Session) {
        if !s.coop.trade.test
            || s.coop.trade.trade.is_some()
            || s.coop.trade.test_step > 0
            || s.trade_wait().is_some()
        {
            return;
        }
        let Some(me) = s.my_id else { return };
        let feet = s.player.bind().feet();
        let near = s
            .remotes
            .iter()
            .find(|(_, r)| (r.bind().feet() - feet).length() <= trade::RANGE)
            .map(|(id, _)| *id);
        if let Some(who) = near
            && me < who
            && s.time > 4.0
        {
            self.trade_request(s, who);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_stuck_with_a_request_that_waits() {
        assert_eq!(ask(None, 2), Ask::Go);
        assert_eq!(ask(Some((Phase::Asked, 2)), 2), Ask::Waits);
        assert_eq!(ask(Some((Phase::Asked, 2)), 3), Ask::Instead);
        assert_eq!(ask(Some((Phase::Invited, 2)), 3), Ask::Busy);
        assert_eq!(ask(Some((Phase::Open, 2)), 3), Ask::Busy);
        assert!(!gives_way(Some(Phase::Asked), ASK_SECS));
        assert!(gives_way(Some(Phase::Asked), ASK_SECS + 1.0));
        assert!(!gives_way(Some(Phase::Open), ASKED_SECS));
    }

    #[test]
    fn an_invitation_waits_as_the_options_say_and_the_asker_longer() {
        assert_eq!(patience(Phase::Invited, 1.0, 1.0), 20.0);
        assert_eq!(patience(Phase::Invited, 2.0, 1.0), 40.0);
        assert_eq!(patience(Phase::Invited, 1.0, 3.0), 60.0);
        // Never shorter than usual, and the one who asked is still there at the slowest answer.
        assert_eq!(patience(Phase::Invited, 0.5, 0.0), 20.0);
        assert!(patience(Phase::Asked, 1.0, 1.0) > patience(Phase::Invited, 9.0, 9.0));
    }
}
