//! Trading face to face: the steps on the wire (`coop_protocol::TradeStep`), the journal and
//! the keys; what it looks like is in `trade_window.rs`, the rules in `logic/trade.rs`. Started
//! from the party window or with Up next to a player; the other one gets an invitation: a card
//! that waits while they are busy and takes keys only once they stand still. Ready
//! locks your offer; when both are ready on the same offers each side moves what it gives
//! into its saved trade journal (escrow) and says so (`Prepared`), and takes what it gets once
//! it has heard the other side is prepared too (`logic/trade.rs`: a dropped connection or a
//! crash in between is resolved the next time both are online, never duplicating or losing
//! anything).
//!
//! Test hook `--trade-crash=prepared|committed`: the process exits right after saving that
//! step (before telling the peer), like a crash or a pulled cable; the next start resolves it.
//!
//! Test hook `--trade-test`: two bots next to each other trade (the lower id asks, the other
//! accepts); each offers its last bag item (the asker also 25 coins), then both get ready.

use coop_protocol::{ClientMsg, GameEvent, PlayerId, TradeStep};
use godot::builtin::Side;
use godot::classes::{CanvasLayer, Control, Input, Os};
use godot::prelude::*;

use super::trade_window::{Focus, Win};
use super::{Game, Session};
use crate::logic::items::Item;
use crate::logic::party;
use crate::logic::trade::{self, Out, Peer, Phase, Trade};
use crate::nodes::audio;

/// An unanswered invitation / request lapses after this long.
const ASK_SECS: f32 = 20.0;
/// Standing still this long before an invitation takes keys.
const ARM_SECS: f32 = 0.35;
/// An open trade ends when the two are further apart than this (somebody was knocked away or
/// fell).
const FAR: f32 = trade::RANGE * 2.0;
/// After the other side changed its offer, Ready waits this long.
const LOOK_SECS: f32 = 1.0;
/// While the coins run, they are told to the other side this often.
const COINS_EVERY: f32 = 0.3;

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
            untold: false,
            told_t: 0.0,
            theirs_t: 0.0,
            xp: Default::default(),
            test,
            test_t: 0.0,
            test_step: 0,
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

    pub(super) fn phase(&self) -> Option<Phase> {
        self.trade.as_ref().map(|t| t.phase)
    }

    /// The window is up, or an invitation we stand still for (not while just waiting for an
    /// answer to our request, nor while the invitation leaves us be).
    pub fn captures_input(&self) -> bool {
        !self.test
            && match self.phase() {
                Some(Phase::Open) => true,
                Some(Phase::Invited) => self.armed && !self.hidden,
                _ => false,
            }
    }

    /// The trade window (not just an invitation) is on screen.
    pub fn window_open(&self) -> bool {
        self.win.is_some() && self.phase() == Some(Phase::Open)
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
        self.slots.clear();
        self.coins = 0;
        self.msg = None;
        self.hidden = false;
        self.armed = false;
        self.still = 0.0;
        self.hold = Default::default();
        self.untold = false;
    }

    /// A line in the window (toasts are hidden under it).
    fn say(&mut self, text: impl Into<String>) {
        self.msg = Some(text.into());
        self.dirty = true;
    }
}

fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

/// The id of a player's character (0 = unknown): two players may have the same name, and one
/// player several characters.
fn peer_uid(s: &Session, id: PlayerId) -> u64 {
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

fn nonce() -> u64 {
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
        Out::Offer { rev, items, coins } => TradeStep::Offer {
            rev,
            items: items
                .iter()
                .filter_map(|it| serde_json::to_string(it).ok())
                .collect(),
            coins,
        },
        Out::Ready { rev, peer_rev } => TradeStep::Ready { rev, peer_rev },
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
        if let Some(why) = s.trade_wait() {
            // (The Party window's trade too: not while a trial or a fight is on.)
            s.toast(why);
            godot_print!("[trade] not now: {why}");
            return;
        }
        if s.coop.trade.trade.as_ref().is_some_and(Trade::is_live) {
            s.toast("You are already trading");
            return;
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
                if s.coop.trade.trade.as_ref().is_some_and(Trade::is_live) && !ours {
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
                let items: Vec<Item> = items
                    .iter()
                    .filter_map(|j| serde_json::from_str::<Item>(j).ok())
                    .filter(Item::is_valid)
                    .collect();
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
            TradeStep::Cancel if ours => {
                let name = s.coop.trade.peer_name.clone();
                godot_print!("[trade] cancelled by #{}", from.0);
                s.coop.trade.close();
                s.toast(if phase == Some(Phase::Invited) {
                    format!("{name} no longer asks to trade")
                } else {
                    format!("{name} cancelled the trade")
                });
                audio::play(crate::logic::audio::ev::UI_CANCEL);
            }
            // (Only from the peer of that trade: anybody else's late Cancel took our escrow
            // back while the peer went on and got it too.)
            TradeStep::Cancel
                if s.coop.trade.live_nonce != 0 && s.coop.trade.live_peer == Some(from) =>
            {
                // They gave up before preparing (their bag changed): our escrow comes back.
                let n = s.coop.trade.live_nonce;
                let mut j = std::mem::take(&mut self.character.coop.trades);
                let r = trade::abort_unheard(&mut j, &mut self.character, n);
                self.character.coop.trades = j;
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
                let mut j = std::mem::take(&mut self.character.coop.trades);
                let r = trade::on_peer(
                    &mut j,
                    &mut self.character,
                    who,
                    nonce,
                    live,
                    Some(trade::JState::Prepared),
                    false,
                );
                self.character.coop.trades = j;
                if ours && phase == Some(Phase::Open) && !r.changed {
                    // They agreed to the offer we had before our bag changed; the answer tells
                    // them that we didn't, and their window is closed.
                    s.coop.trade.close();
                    s.toast("The offer changed at the last moment: trade again");
                }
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
                let mut j = std::mem::take(&mut self.character.coop.trades);
                let r = trade::on_peer(
                    &mut j,
                    &mut self.character,
                    who,
                    mine,
                    yours,
                    trade::JState::from_wire(state),
                    reply,
                );
                self.character.coop.trades = j;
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
            let gave: Vec<String> = e.gave.iter().map(Item::label).collect();
            let got: Vec<String> = e.got.iter().map(Item::label).collect();
            let after = self.character.coins;
            let before = after + e.gave_coins - e.got_coins;
            godot_print!(
                "[trade] done with #{}: gave=[{}]+{}c got=[{}]+{}c coins {before}->{after} nonce={}",
                peer.0,
                gave.join(", "),
                e.gave_coins,
                got.join(", "),
                e.got_coins,
                e.nonce
            );
            if s.coop.trade.live_nonce == e.nonce {
                s.coop.trade.live_nonce = 0;
                s.coop.trade.live_peer = None;
            }
            s.toast(format!("Traded with {}", e.peer_name));
            audio::play(crate::logic::audio::ev::TRADE_DONE);
            s.quests.push(crate::logic::quests::QuestEvent::Trade);
            // Kinship once per partner (no farming by passing an item back and forth).
            let xp = s.coop.trade.xp.xp_for(&e.peer_name, e.moves_anything());
            if xp > 0.0 {
                self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, xp);
            }
            if s.coop.trade.crash_at.as_deref() == Some("committed") {
                godot_print!("[trade] test: crashing after the commit was saved");
                std::process::exit(3);
            }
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
        if s.coop.trade.untold {
            self.trade_push_offer(s);
        }
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        match t.ready(&self.character) {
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

    /// Both ready on the same offers: move what we give into the journal (escrow), save, tell
    /// them. We take what we get when we hear they are prepared too (`trade_resolved`).
    fn trade_try_commit(&mut self, s: &mut Session) {
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        if !t.agreed() {
            return;
        }
        let peer = PlayerId(t.peer);
        let name = member_name(s, peer);
        let uid = peer_uid(s, peer);
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        let mut j = std::mem::take(&mut self.character.coop.trades);
        let r = trade::prepare(
            t,
            &mut self.character,
            &mut j,
            Peer { name: &name, uid },
            nonce(),
            super::econ::server_now(),
        );
        self.character.coop.trades = j;
        match r {
            Ok(n) => {
                self.save_character();
                self.sync_character(s);
                godot_print!("[trade] prepared nonce={n} with {name}#{}", peer.0);
                if s.coop.trade.crash_at.as_deref() == Some("prepared") {
                    godot_print!("[trade] test: crashing after the escrow was saved");
                    std::process::exit(3);
                }
                s.coop.trade.live_nonce = n;
                s.coop.trade.live_peer = Some(peer);
                send_step(s, peer, TradeStep::Prepared { nonce: n });
                s.toast(format!("Trade with {name} agreed..."));
                // The window closes; the trade finishes when they confirm.
                s.coop.trade.close();
            }
            Err(e) => {
                godot_print!("[trade] commit refused: {e}");
                s.toast(format!("Trade: {e}"));
                // We can't hold our side: they must not wait for us.
                send_step(s, peer, TradeStep::Cancel);
                s.coop.trade.close();
            }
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
    fn trade_busy(&self, s: &Session) -> Option<&'static str> {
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
        // (Dash is no way out of the window: it is Shift and RB, easily pressed in passing.)
        let back = just("menu") || just("ui_cancel");
        match s.coop.trade.phase() {
            Some(Phase::Invited) => {
                if just("jump") || just("ui_accept") {
                    self.trade_answer(s, true);
                } else if back || just("dash") {
                    self.trade_answer(s, false);
                }
                return;
            }
            Some(Phase::Open) => {}
            _ => return,
        }
        if back {
            self.trade_cancel(s);
            return;
        }
        let ui = &s.coop.trade;
        let Some(w) = &ui.win else { return };
        // Jump / Attack confirm too (Enter / A press the focused row themselves).
        if (just("jump") || just("attack")) && !just("ui_accept") {
            w.press(ui.focus);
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
            Focus::Coins | Focus::Theirs(_) => {}
        }
    }

    /// The coins: Left / Right or the mouse on - / +, held.
    fn trade_coins(&mut self, s: &mut Session, dt: f32) {
        let (dir, big) = Self::trade_coin_keys(s);
        let ui = &mut s.coop.trade;
        ui.told_t += dt;
        let by = ui.hold.tick(dt, dir, big);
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
        let ui = &mut s.coop.trade;
        if hidden || pressed || !s.player.bind().on_floor() {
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
    }

    pub(super) fn trade_tick(&mut self, s: &mut Session, dt: f32) {
        self.trade_resolve_tick(s, dt);
        let Some(phase) = s.coop.trade.trade.as_ref().map(|t| t.phase) else {
            return;
        };
        s.coop.trade.age += dt;
        if matches!(phase, Phase::Asked | Phase::Invited) && s.coop.trade.age > ASK_SECS {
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
                    self.character.coins += 100;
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
