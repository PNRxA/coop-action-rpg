//! Trade window (face-to-face gifting / trading; rules in `logic/trade.rs`, wire steps in
//! `coop_protocol::TradeStep`). Started from the party window next to a player; the other
//! player gets an invitation (Jump accept, Dash decline). In the window: Up/Down choose a
//! row, Jump toggles a bag item into / out of your offer or presses Ready / Cancel,
//! Left/Right change the coins (by 10; by 100 with Ctrl or the ability modifier); the mouse
//! clicks rows and the coin buttons. Ready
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
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{CanvasLayer, Control, Input, Label, Os, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::items::Item;
use crate::logic::loot::Drop;
use crate::logic::party;
use crate::logic::trade::{self, Out, Phase, Trade};
use crate::nodes::audio;
use crate::nodes::theme;

/// An unanswered invitation / request lapses after this long.
const ASK_SECS: f32 = 20.0;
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
            .is_some_and(|t| matches!(t.phase, Phase::Invited | Phase::Open))
            && !self.test
    }

    /// The trade window (not just an invitation) is on screen.
    pub fn window_open(&self) -> bool {
        self.root.is_some() && self.trade.as_ref().is_some_and(|t| t.phase == Phase::Open)
    }

    fn close(&mut self) {
        if let Some(mut r) = self.root.take() {
            r.queue_free();
        }
        self.trade = None;
        self.slots.clear();
        self.coins = 0;
        self.sel = ROW_READY;
    }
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
                s.toast(format!("{name} cancelled the trade"));
                audio::play(crate::logic::audio::ev::UI_CANCEL);
            }
            TradeStep::Cancel if s.coop.trade.live_nonce != 0 => {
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
            let gave: Vec<String> = e.gave.iter().map(item_line).collect();
            let got: Vec<String> = e.got.iter().map(item_line).collect();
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
                s.toast(format!("Trade: {e}"));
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
                if s.coop.trade.crash_at.as_deref() == Some("prepared") {
                    godot_print!("[trade] test: crashing after the escrow was saved");
                    std::process::exit(3);
                }
                s.coop.trade.live_nonce = n;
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
        let ready_text = if t.my_ready.is_some() {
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
