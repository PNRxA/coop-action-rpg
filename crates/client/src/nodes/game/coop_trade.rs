//! Trade window (face-to-face gifting / trading; rules in `logic/trade.rs`, wire steps in
//! `coop_protocol::TradeStep`). Started from the party window next to a player; the other
//! player gets an invitation (Jump accept, Dash decline). In the window: Up/Down choose a
//! row, Jump toggles a bag item into / out of your offer or presses Ready / Cancel,
//! Left/Right change the coins (by 10; by 100 with Ctrl or the ability modifier); the mouse
//! clicks rows and the coin buttons. Ready locks your offer.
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
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{CanvasLayer, Control, Input, Label, Os, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::items::Item;
use crate::logic::loot::Drop;
use crate::logic::party;
use crate::logic::trade::settle::{News, Settling, Settlings};
use crate::logic::trade::{self, Out, Phase, Trade};
use crate::logic::{custody, identity};
use crate::nodes::audio;
use crate::nodes::theme;

/// An unanswered invitation / request lapses after this long.
const ASK_SECS: f32 = 20.0;
/// The window waits this long for the server (which gives up on a trade after 30 s). The
/// outcome is told whenever it comes.
const SETTLE_SECS: f32 = 40.0;
/// Rows before the bag items in the window.
const ROW_COINS: usize = 0;
const ROW_READY: usize = 1;
const ROW_CANCEL: usize = 2;
const ROW_BAG: usize = 3;
/// Bag rows shown at once.
const BAG_VISIBLE: usize = 7;

pub(super) struct TradeUi {
    layer: Gd<CanvasLayer>,
    root: Option<Gd<Control>>,
    pub(super) trade: Option<Trade>,
    peer_name: String,
    age: f32,
    sel: usize,
    /// Bag slots in our offer (the window's working copy).
    slots: Vec<usize>,
    coins: u32,
    dirty: bool,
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
            root: None,
            trade: None,
            peer_name: String::new(),
            age: 0.0,
            sel: ROW_READY,
            slots: Vec::new(),
            coins: 0,
            dirty: true,
            xp: Default::default(),
            test,
            test_t: 0.0,
            test_step: 0,
            settling: Settlings::default(),
            settle_id: 0,
            live_nonce: 0,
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

    /// Invitation or window up (not while just waiting for an answer to our request).
    pub fn captures_input(&self) -> bool {
        self.trade
            .as_ref()
            .is_some_and(|t| matches!(t.phase, Phase::Invited | Phase::Open | Phase::Settling))
            && !self.test
    }

    /// The window waits for the server's word.
    fn is_settling(&self) -> bool {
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
        self.root.is_some()
            && self
                .trade
                .as_ref()
                .is_some_and(|t| matches!(t.phase, Phase::Open | Phase::Settling))
    }

    fn close(&mut self) {
        if let Some(mut r) = self.root.take() {
            r.queue_free();
        }
        self.trade = None;
        self.settle_id = 0;
        self.slots.clear();
        self.coins = 0;
        self.sel = ROW_READY;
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

fn line(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", theme::FONT);
    l.add_theme_color_override("font_color", color);
    l.set_clip_text(true);
    // (Clipped labels measure short: without this the glyphs' bottoms were cut off.)
    l.set_custom_minimum_size(Vector2::new(0.0, 12.0));
    l
}

/// A clickable row of the trade window: mouse picks it (keyboard / gamepad move the `>`
/// marker themselves, so the button never takes focus).
fn row_button(text: &str, color: Color, row: usize, gd: &Gd<Game>) -> Gd<godot::classes::Button> {
    let mut b = godot::classes::Button::new_alloc();
    b.set_text(text);
    b.set_flat(true);
    b.set_focus_mode(godot::classes::control::FocusMode::NONE);
    // On press, not release: hovering redraws the window (the `>` marker follows the mouse),
    // and a release would land on the redrawn button.
    b.set_action_mode(godot::classes::base_button::ActionMode::PRESS);
    b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
    b.set_clip_text(true);
    b.add_theme_font_size_override("font_size", theme::FONT);
    for st in ["font_color", "font_hover_color", "font_pressed_color"] {
        b.add_theme_color_override(st, color);
    }
    b.add_theme_constant_override("h_separation", 0);
    let mut sb = godot::classes::StyleBoxEmpty::new_gd();
    sb.set_content_margin_all(0.0);
    for st in ["normal", "hover", "pressed", "focus"] {
        b.add_theme_stylebox_override(st, &sb);
    }
    b.set_custom_minimum_size(Vector2::new(0.0, 12.0));
    b.signals()
        .pressed()
        .connect_other(gd, move |g: &mut Game| g.trade_click(row, 0));
    b.signals()
        .mouse_entered()
        .connect_other(gd, move |g: &mut Game| g.trade_hover(row));
    b
}

/// The kit's opaque window panel (the window must read over a bright zone).
fn solid_panel() -> Gd<PanelContainer> {
    let mut panel = PanelContainer::new_alloc();
    theme::apply(&mut panel);
    panel
}

fn item_line(it: &Item) -> String {
    if it.count > 1 {
        format!("{} x{}", it.display_name(), it.count)
    } else {
        it.display_name()
    }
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
        match step {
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
                s.toast(format!("{name} wants to trade"));
                audio::play(crate::logic::audio::ev::TRADE_REQUEST);
            }
            TradeStep::Accept if ours => {
                godot_print!("[trade] accepted by #{}", from.0);
                if let Some(t) = &mut s.coop.trade.trade {
                    t.open();
                }
                s.coop.trade.dirty = true;
            }
            TradeStep::Decline if ours => {
                let name = s.coop.trade.peer_name.clone();
                s.coop.trade.close();
                s.toast(format!("{name} declined"));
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
                s.toast(format!("{name} cancelled the trade"));
                audio::play(crate::logic::audio::ev::UI_CANCEL);
            }
            TradeStep::Cancel => {
                self.trade_call_off(s, |t| t.peer == from.0);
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
                let mut j = std::mem::take(&mut self.character.coop.trades);
                let r = trade::on_peer(
                    &mut j,
                    &mut self.character,
                    &name,
                    nonce,
                    live,
                    Some(trade::JState::Prepared),
                    false,
                );
                self.character.coop.trades = j;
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
                let mut j = std::mem::take(&mut self.character.coop.trades);
                let r = trade::on_peer(
                    &mut j,
                    &mut self.character,
                    &name,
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

    /// Applies what the journal did with a peer's message: saves first, then tells the peer.
    fn trade_resolved(&mut self, s: &mut Session, peer: PlayerId, r: trade::Resolution) {
        if !r.overflow.is_empty() {
            // Never lose anything: what didn't fit pops out at our feet.
            let feet = s.player.bind().feet();
            let drops = r.overflow.iter().cloned().map(Drop::Item).collect();
            self.spawn_drops(s, feet, drops, 0.1);
        }
        if r.changed {
            self.save_character();
            self.sync_character(s);
        }
        if let Some(e) = &r.committed {
            if s.coop.trade.live_nonce == e.nonce {
                s.coop.trade.live_nonce = 0;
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
            let lines: Vec<String> = items.iter().map(item_line).collect();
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
            let peer = s
                .zone
                .party
                .iter()
                .find(|(id, m)| Some(**id) != s.my_id && m.name == e.peer_name)
                .map(|(id, _)| *id);
            let Some(peer) = peer else { continue };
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
            Err(e) => s.toast(format!("Trade: {e}")),
        }
        s.coop.trade.dirty = true;
    }

    fn trade_ready(&mut self, s: &mut Session) {
        if s.coop.trade.is_settling() {
            return;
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
                s.toast(format!("Trade: {e}"));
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
        if !t.agreed() {
            return;
        }
        if let Some(id) = t.by_server() {
            self.trade_settle(s, id);
            return;
        }
        let peer = PlayerId(t.peer);
        let name = member_name(s, peer);
        let Some(t) = &mut s.coop.trade.trade else {
            return;
        };
        let mut j = std::mem::take(&mut self.character.coop.trades);
        let r = trade::prepare(
            t,
            &mut self.character,
            &mut j,
            &name,
            nonce(),
            super::econ::server_now(),
        );
        self.character.coop.trades = j;
        match r {
            Ok(n) => {
                self.save_character();
                self.sync_character(s);
                godot_print!("[trade] prepared nonce={n} with {name}#{}", peer.0);
                s.coop.trade.crash_test("prepared");
                s.coop.trade.live_nonce = n;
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
        // An empty offer, so the other side knows our rev.
        self.trade_push_offer(s);
    }

    /// Window input (only while it captures input).
    pub(super) fn trade_keys(&mut self, s: &mut Session) {
        let Some(phase) = s.coop.trade.trade.as_ref().map(|t| t.phase) else {
            return;
        };
        let back = crate::nodes::hands::back();
        if phase == Phase::Invited {
            if back && !just("ui_accept") {
                let peer = PlayerId(s.coop.trade.trade.as_ref().map_or(0, |t| t.peer));
                send_step(s, peer, TradeStep::Decline);
                s.coop.trade.close();
            } else if just("jump") || just("ui_accept") || just("attack") {
                self.trade_accept(s);
            }
            return;
        }
        if back {
            self.trade_cancel(s);
            return;
        }
        let bag: Vec<usize> = self.character.bag.iter().map(|(i, _)| i).collect();
        let rows = ROW_BAG + bag.len();
        let ui = &mut s.coop.trade;
        let step = crate::nodes::hands::list_step();
        if step != 0 {
            ui.sel = (ui.sel as i32 + step).rem_euclid(rows as i32) as usize;
            ui.dirty = true;
        }
        // (Also when the window has just opened.)
        let moved = ui.dirty;
        // By 100 with the ability modifier (LT) or Ctrl (Shift is a Dash key: it would
        // cancel the trade).
        let step = if Input::singleton().is_action_pressed("ability_mod")
            || Input::singleton().is_key_pressed(godot::global::Key::CTRL)
        {
            100
        } else {
            10
        };
        let locked = ui.trade.as_ref().is_some_and(|t| t.my_ready.is_some());
        let mut changed = false;
        if ui.sel == ROW_COINS && !locked {
            if just("move_right") {
                ui.coins = (ui.coins + step).min(self.character.coins);
                changed = true;
            } else if just("move_left") {
                ui.coins = ui.coins.saturating_sub(step);
                changed = true;
            }
        }
        let confirm = just("jump") || just("ui_accept") || just("attack");
        if confirm {
            match ui.sel {
                ROW_READY => {
                    self.trade_ready(s);
                    return;
                }
                ROW_CANCEL => {
                    self.trade_cancel(s);
                    return;
                }
                ROW_COINS => {}
                n if !locked => {
                    let slot = bag[n - ROW_BAG];
                    if let Some(i) = ui.slots.iter().position(|x| *x == slot) {
                        ui.slots.remove(i);
                    } else if ui.slots.len() < trade::MAX_ITEMS {
                        ui.slots.push(slot);
                    }
                    changed = true;
                }
                _ => s.toast("Your offer is locked (you are ready); cancel to change it"),
            }
        }
        if changed {
            audio::play(crate::logic::audio::ev::UI_MOVE);
            self.trade_push_offer(s);
        }
        if (moved || changed) && crate::nodes::speech::on() {
            crate::nodes::speech::choice(&self.trade_row_said(&s.coop.trade, &bag));
        }
    }

    /// Read aloud: the row the cursor is on, with what it holds.
    fn trade_row_said(&self, ui: &TradeUi, bag: &[usize]) -> String {
        match ui.sel {
            ROW_READY => "Ready".to_owned(),
            ROW_CANCEL => "Cancel".to_owned(),
            ROW_COINS => format!("Coins: {}", ui.coins),
            n => bag
                .get(n - ROW_BAG)
                .and_then(|slot| {
                    let it = self.character.bag.get(*slot)?;
                    let on = if ui.slots.contains(slot) {
                        ", offered"
                    } else {
                        ""
                    };
                    Some(format!("{} x{}{on}", it.display_name(), it.count))
                })
                .unwrap_or_default(),
        }
    }

    pub(super) fn trade_tick(&mut self, s: &mut Session, dt: f32) {
        self.trade_resolve_tick(s, dt);
        let Some(phase) = s.coop.trade.trade.as_ref().map(|t| t.phase) else {
            return;
        };
        s.coop.trade.age += dt;
        self.trade_settle_tick(s);
        if matches!(phase, Phase::Asked | Phase::Invited) && s.coop.trade.age > ASK_SECS {
            godot_print!("[trade] no answer: dropped");
            self.trade_cancel(s);
            return;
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

    /// Mouse: a row was clicked (`dir` -1 / +1 for the coin buttons).
    fn trade_click(&mut self, row: usize, dir: i32) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        s.coop.trade.sel = row;
        s.coop.trade.dirty = true;
        let locked = s
            .coop
            .trade
            .trade
            .as_ref()
            .is_some_and(|t| t.my_ready.is_some());
        match row {
            ROW_READY => self.trade_ready(&mut s),
            ROW_CANCEL => self.trade_cancel(&mut s),
            ROW_COINS if !locked && dir != 0 => {
                let ui = &mut s.coop.trade;
                ui.coins = if dir > 0 {
                    (ui.coins + 10).min(self.character.coins)
                } else {
                    ui.coins.saturating_sub(10)
                };
                self.trade_push_offer(&mut s);
            }
            ROW_COINS => {}
            n if !locked => {
                let bag: Vec<usize> = self.character.bag.iter().map(|(i, _)| i).collect();
                if let Some(slot) = bag.get(n - ROW_BAG).copied() {
                    let ui = &mut s.coop.trade;
                    if let Some(i) = ui.slots.iter().position(|x| *x == slot) {
                        ui.slots.remove(i);
                    } else if ui.slots.len() < trade::MAX_ITEMS {
                        ui.slots.push(slot);
                    }
                    audio::play(crate::logic::audio::ev::UI_MOVE);
                    self.trade_push_offer(&mut s);
                }
            }
            _ => s.toast("Your offer is locked (you are ready); cancel to change it"),
        }
        self.session = Some(s);
    }

    /// Mouse over a row: the `>` marker follows.
    fn trade_hover(&mut self, row: usize) {
        if let Some(s) = &mut self.session
            && s.coop.trade.sel != row
        {
            s.coop.trade.sel = row;
            s.coop.trade.dirty = true;
        }
    }

    fn trade_draw(&mut self, s: &mut Session) {
        // The window owns the screen centre: a ping wheel still up closes (it drew into it).
        s.coop.close_ping_wheel();
        if let Some(mut r) = s.coop.trade.root.take() {
            r.queue_free();
        }
        let Some(t) = s.coop.trade.trade.clone() else {
            return;
        };
        if t.phase == Phase::Asked || !t.is_live() {
            return;
        }
        let name = s.coop.trade.peer_name.clone();
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut panel = solid_panel();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);
        if t.phase == Phase::Invited {
            col.add_child(&line(&format!("{name} wants to trade"), theme::COL_ACCENT));
            col.add_child(&line(
                &super::coop::hint_line(&[("jump", "open the trade"), ("dash", "decline")]),
                theme::dim(),
            ));
            panel.add_child(&col);
            panel.set_position(Vector2::new(220.0, 40.0));
            panel.set_custom_minimum_size(Vector2::new(200.0, 0.0));
            root.add_child(&panel);
            s.coop.trade.layer.add_child(&root);
            s.coop.trade.root = Some(root);
            return;
        }
        let w = 360.0;
        col.add_child(&line(&format!("Trade with {name}"), theme::COL_ACCENT));
        let mut cols = godot::classes::HBoxContainer::new_alloc();
        let mut mine = VBoxContainer::new_alloc();
        let mut theirs = VBoxContainer::new_alloc();
        mine.add_theme_constant_override("separation", 1);
        theirs.add_theme_constant_override("separation", 1);
        mine.set_custom_minimum_size(Vector2::new(w / 2.0 - 6.0, 0.0));
        theirs.set_custom_minimum_size(Vector2::new(w / 2.0 - 6.0, 0.0));
        let my_state = if t.my_ready.is_some() {
            "You: READY"
        } else {
            "You offer:"
        };
        let their_state = if t.their_ready == Some((t.their_rev, t.my_rev)) {
            "They: READY"
        } else if t.they_changed {
            "They changed it!"
        } else {
            "They offer:"
        };
        mine.add_child(&line(my_state, theme::text()));
        theirs.add_child(&line(their_state, theme::text()));
        for (_, it) in &t.mine {
            mine.add_child(&line(&item_line(it), theme::dim()));
        }
        mine.add_child(&line(&format!("{} coins", t.my_coins), theme::dim()));
        for it in &t.theirs {
            theirs.add_child(&line(&item_line(it), theme::dim()));
        }
        theirs.add_child(&line(&format!("{} coins", t.their_coins), theme::dim()));
        cols.add_child(&mine);
        cols.add_child(&theirs);
        col.add_child(&cols);
        let sel = s.coop.trade.sel;
        let mark = |i: usize| if i == sel { "> " } else { "  " };
        let hl = |i: usize| {
            if i == sel {
                theme::COL_ACCENT
            } else {
                theme::text()
            }
        };
        let gd = self.to_gd();
        let mut coins_row = godot::classes::HBoxContainer::new_alloc();
        coins_row.add_theme_constant_override("separation", 4);
        let mut cb = row_button(
            &format!(
                "{}Coins: {}  (of {})",
                mark(ROW_COINS),
                s.coop.trade.coins,
                self.character.coins
            ),
            hl(ROW_COINS),
            ROW_COINS,
            &gd,
        );
        cb.set_custom_minimum_size(Vector2::new(170.0, 0.0));
        coins_row.add_child(&cb);
        for (text, dir) in [("[-10]", -1), ("[+10]", 1)] {
            let mut b = row_button(text, theme::COL_ACCENT, ROW_COINS, &gd);
            b.set_custom_minimum_size(Vector2::new(42.0, 12.0));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Game| g.trade_click(ROW_COINS, dir));
            coins_row.add_child(&b);
        }
        col.add_child(&coins_row);
        let ready_text = if t.phase == Phase::Settling {
            "Settling with the server..."
        } else if t.my_ready.is_some() {
            "Waiting for them..."
        } else {
            "Ready (locks your offer)"
        };
        col.add_child(&row_button(
            &format!("{}{ready_text}", mark(ROW_READY)),
            hl(ROW_READY),
            ROW_READY,
            &gd,
        ));
        col.add_child(&row_button(
            &format!("{}Cancel trade", mark(ROW_CANCEL)),
            hl(ROW_CANCEL),
            ROW_CANCEL,
            &gd,
        ));
        // Two deliberate lines (one wrapped line left "cancel" alone on the second).
        let mut hint = line(
            &format!(
                "{}\n{}",
                super::coop::hint_line(&[("updown", "choose"), ("jump", "pick")]),
                super::coop::hint_line(&[("leftright", "coins"), ("dash", "cancel")])
            ),
            theme::dim(),
        );
        hint.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        hint.set_clip_text(false);
        hint.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        hint.set_custom_minimum_size(Vector2::new(w - 12.0, 0.0));
        col.add_child(&hint);
        col.add_child(&line("Your bag (click or select to offer)", theme::dim()));
        let bag: Vec<(usize, Item)> = self
            .character
            .bag
            .iter()
            .map(|(i, it)| (i, it.clone()))
            .collect();
        let first = sel
            .saturating_sub(ROW_BAG)
            .saturating_sub(BAG_VISIBLE / 2)
            .min(bag.len().saturating_sub(BAG_VISIBLE));
        for (n, (slot, it)) in bag.iter().enumerate().skip(first).take(BAG_VISIBLE) {
            let row = ROW_BAG + n;
            let on = s.coop.trade.slots.contains(slot);
            col.add_child(&row_button(
                &format!(
                    "{}[{}] {}",
                    mark(row),
                    if on { "x" } else { " " },
                    item_line(it)
                ),
                hl(row),
                row,
                &gd,
            ));
        }
        panel.add_child(&col);
        panel.set_custom_minimum_size(Vector2::new(w, 0.0));
        panel.set_position(Vector2::new((640.0 - w) / 2.0, 116.0));
        root.add_child(&panel);
        s.coop.trade.layer.add_child(&root);
        s.coop.trade.root = Some(root);
    }
}
