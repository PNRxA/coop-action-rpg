//! Friendly duels in play (rules: `logic/duel`, docs/DUELS.md): asking and answering, the two
//! clients' talk, blows given and met, and everything that is noted before a duel and put back after
//! it. The card, the menu and the strip on the HUD are in `duel_ui.rs`, the test bots in
//! `duel_bot.rs`.
//!
//! What a duel uses up is a light of its own ([`Duel::light`]), never health. Kindle, cooldowns,
//! statuses, quiver, glow, meals and what fighting teaches are [`Noted`] when it begins and put back
//! as they were however it ends; nothing of it is ever saved but the tally.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use coop_protocol::{
    ClientMsg, DuelMsg, DuelRing, DuelRules, EntityId, GameEvent, PlayerId, is_run_zone,
};
use godot::classes::{CanvasLayer, Control};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::duel::ask::{Asking, Came, No};
use crate::logic::duel::watch::{Board, News};
use crate::logic::duel::weights::{self, Kind};
use crate::logic::duel::{self, Duel, End, Ev, Ground, How, Stance, Why, ring};
use crate::logic::kit::data::StatusKind;
use crate::logic::math::{Rect, V2};
use crate::logic::movement::AttackDir;
use crate::logic::stats::{CombatProfile, StatBlock};
use crate::logic::trade;
use crate::nodes::kit_fx::Loose;
use crate::nodes::player::HURTBOX;
use crate::nodes::remote_player::RemotePlayer;
use crate::nodes::{audio, notices, prefs, theme};

/// The opponent among the foes our blows are tested against: no foe and no shot has this number.
pub(super) const OPPONENT: EntityId = EntityId(0xE000_0000);
/// A foe that is awake this near keeps a duel from beginning (px).
const FOE_NEAR: f32 = 320.0;
/// How it ended is said for this long after it.
const TAIL_SECS: f32 = 3.0;
/// Watchers this near the ring see its strip on the HUD.
const WATCH_RANGE: f32 = 420.0;
/// The countdown's foot is this far above the floor of the ring: names, titles and the light end below.
const OVER_HEADS: f32 = 84.0;
/// At their place: this near it (px).
const AT_PLACE: f32 = 14.0;

/// What a duel lays hands on, as it was before.
struct Noted {
    kit: super::kit::KitNote,
    trainer: crate::logic::skills::xp::Trainer,
    shooter: crate::logic::ranged::Shooter,
    focus: crate::logic::magic::Focus,
    buffs: crate::logic::prof::buffs::ActiveBuffs,
    rpg: (f32, f32),
    hp: i32,
    blows: u32,
}

pub(super) struct DuelUi {
    pub(super) layer: Gd<CanvasLayer>,
    pub(super) hud: crate::nodes::duel_hud::DuelHud,
    pub(super) asking: Asking,
    /// Whom the request is with.
    pub(super) with: String,
    pub(super) card: Option<Gd<Control>>,
    pub(super) card_said: String,
    /// The card waits: we are in a menu, a fight...
    pub(super) hidden: bool,
    /// The keys that answer it.
    pub(super) keys: super::answer::CardKeys,
    pub(super) dirty: bool,
    pub(super) menu: Option<super::duel_ui::Menu>,
    /// The rules chosen last.
    pub(super) rules: DuelRules,
    live: Option<Duel>,
    /// A duel just over: its last word is said a little longer, in case.
    tail: Option<(Duel, f32)>,
    noted: Option<Box<Noted>>,
    pub(super) board: Board,
    names: BTreeMap<PlayerId, String>,
    pub(super) place: f32,
    seq: u32,
    /// Our blows on their way: by hand?
    sent: BTreeMap<u32, bool>,
    since_dash: f32,
    since_hurt: f32,
    /// A line over the ring for a moment ("Begin", whose round it was).
    pub(super) shout: Option<(String, f32)>,
    /// The duel last logged as seen.
    noticed: u32,
    /// One refusal said at a time.
    quiet: f32,
    pub(super) test: super::duel_bot::DuelTest,
}

impl DuelUi {
    pub(super) fn new(layer: &mut Gd<CanvasLayer>, hud_layer: &mut Gd<CanvasLayer>) -> Self {
        Self {
            layer: layer.clone(),
            hud: crate::nodes::duel_hud::DuelHud::new(hud_layer),
            asking: Asking::default(),
            with: String::new(),
            card: None,
            card_said: String::new(),
            hidden: false,
            keys: Default::default(),
            dirty: false,
            menu: None,
            rules: duel::default_rules(),
            live: None,
            tail: None,
            noted: None,
            board: Board::default(),
            names: BTreeMap::new(),
            place: 0.0,
            seq: 0,
            sent: BTreeMap::new(),
            since_dash: 9.0,
            since_hurt: 9.0,
            shout: None,
            noticed: 0,
            quiet: 0.0,
            test: super::duel_bot::DuelTest::from_args(),
        }
    }

    /// We are in a duel (from the yes to the end).
    pub(super) fn on(&self) -> bool {
        self.live.is_some()
    }

    pub(super) fn live(&self) -> Option<&Duel> {
        self.live.as_ref()
    }

    /// In a duel where neither gear nor skills nor assist options count.
    pub(super) fn even(&self) -> bool {
        self.live.as_ref().is_some_and(|d| d.rules.even)
    }

    pub(super) fn captures_input(&self) -> bool {
        self.menu.is_some()
    }

    /// `who` fights a duel with somebody here.
    pub(super) fn duels(&self, who: PlayerId) -> bool {
        self.board.duels(who)
    }

    /// Foes leave `who` alone, who stands at `feet`.
    pub(super) fn spared(&self, who: PlayerId, feet: V2) -> bool {
        self.board.spared(who, feet)
    }

    pub(super) fn close_card(&mut self) {
        if let Some(mut c) = self.card.take() {
            c.queue_free();
        }
        self.card_said.clear();
        self.hidden = false;
        self.keys.reset();
    }

    pub(super) fn close_menu(&mut self) {
        if let Some(m) = self.menu.take() {
            m.free();
        }
    }
}

impl Session {
    /// What gathers XP for good: in a duel not the trainer that is thrown away after it.
    pub(super) fn own_trainer(&mut self) -> &mut crate::logic::skills::xp::Trainer {
        match &mut self.coop.duel.noted {
            Some(n) => &mut n.trainer,
            None => &mut self.skills.trainer,
        }
    }

    /// Who we may strike: nobody but the opponent, and only while a round is on.
    fn opponent(&self) -> Option<&Gd<RemotePlayer>> {
        let d = self.coop.duel.live.as_ref().filter(|d| d.fighting())?;
        self.remotes.get(&d.them).filter(|r| r.bind().has_state())
    }

    /// In a duel: what our blows can meet, in place of foes. `None`: no duel.
    pub(super) fn duel_bodies(&self) -> Option<Vec<(EntityId, Rect)>> {
        self.coop.duel.live.as_ref()?;
        let body = |r: &Gd<RemotePlayer>| Rect::from_feet(r.bind().feet(), HURTBOX.x, HURTBOX.y);
        Some(
            self.opponent()
                .map(|r| (OPPONENT, body(r)))
                .into_iter()
                .collect(),
        )
    }

    /// How the opponent moves, for shots that lead them.
    pub(super) fn opponent_speed(&self) -> V2 {
        let state = self.opponent().and_then(|r| r.bind().last_state());
        state.map_or(V2::ZERO, |st| V2::from_arr(st.vel))
    }

    /// Where foe `id` is, if it lives; the opponent too.
    pub(super) fn living(&self, id: EntityId) -> Option<V2> {
        if id == OPPONENT {
            let r = self.opponent()?;
            return Some(r.bind().feet() - V2::new(0.0, HURTBOX.y / 2.0));
        }
        let e = self.enemies.get(&id)?.bind();
        e.alive().then(|| e.center())
    }

    /// The opponent of friend `of`, for what they tie to them.
    pub(super) fn opponent_of(&self, of: PlayerId) -> Option<V2> {
        let foe = self.coop.duel.board.of(of)?.foe;
        let feet = if Some(foe) == self.my_id {
            self.player.bind().feet()
        } else {
            self.remotes.get(&foe)?.bind().feet()
        };
        Some(feet - V2::new(0.0, HURTBOX.y / 2.0))
    }

    /// The assist option for timing, but on even footing.
    pub(super) fn timing(&self) -> f32 {
        if self.coop.duel.even() {
            1.0
        } else {
            prefs::timing()
        }
    }

    /// A feed line for something that has to wait until the duel is over. True: we are in one.
    pub(super) fn duel_forbids(&mut self, what: &str) -> bool {
        if !self.coop.duel.on() {
            return false;
        }
        if self.coop.duel.quiet <= 0.0 {
            self.coop.duel.quiet = 1.5;
            self.toast(format!("{what} in a duel"));
        }
        true
    }
}

fn send(s: &Session, to: Option<PlayerId>, msg: DuelMsg) {
    s.send(ClientMsg::Event(GameEvent::Duel { to, msg }));
}

/// A number for a new duel.
fn new_id() -> u32 {
    (super::coop_trade::nonce() as u32).max(1)
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Who we are in a duel
    // -----------------------------------------------------------------------------------------

    /// Our numbers: on even footing those of a plain character with the same kind of weapon. (Max
    /// HP stays: a duel has nothing to do with it.)
    pub(super) fn combat_now(&self, s: &Session) -> CombatProfile {
        let own = self.character.combat();
        if !s.coop.duel.even() {
            return own;
        }
        CombatProfile {
            max_hp: own.max_hp,
            ..CombatProfile::new(&StatBlock::default(), self.weapon_class())
        }
    }

    // -----------------------------------------------------------------------------------------
    // Whether there may be one
    // -----------------------------------------------------------------------------------------

    /// Why no duel can begin here and now (our side of it).
    pub(super) fn duel_not_now(&self, s: &Session) -> Option<&'static str> {
        let zone = s.zone.zone_id.as_str();
        let feet = s.player.bind().feet();
        if s.my_id.is_none() || s.zone.awaiting_welcome {
            Some("No duels alone")
        } else if s.coop.duel.on() {
            Some("You are in a duel already")
        } else if !s.combat.vitals.is_alive() || !s.player.bind().alive() {
            Some("Not while you are down")
        } else if is_run_zone(zone) {
            Some("No duels in a trial or the Sounding")
        } else if s.enc.boss_active
            || s.enemies.values().any(|e| {
                let e = e.bind();
                e.is_boss() && e.alive()
            })
        {
            Some("Not under the eyes of a boss")
        } else if s.trade_wait().is_some() {
            Some("After the fight")
        } else if s.lodging.here.is_some() {
            Some("Not between somebody's furniture")
        } else if s.coop.wev.running_here() {
            Some("After the event")
        } else if s.enemies.values().any(|e| {
            let e = e.bind();
            let b = e.brain();
            e.alive() && b.draws_aim() && b.touchable() && (e.feet() - feet).length() < FOE_NEAR
        }) {
            Some("Too close to a foe")
        } else {
            None
        }
    }

    /// What we are in the middle of, when a yes comes to our question.
    fn duel_tied(&self, s: &Session) -> bool {
        s.quests.captures_input()
            || s.quests.dialogue_open()
            || s.social.captures_input()
            || s.lodging.captures_input()
            || s.zone.overlay_open()
            || s.zone.fade_active()
            || s.coop.trade.is_live()
            || self.prof_busy(s)
    }

    // -----------------------------------------------------------------------------------------
    // Asking
    // -----------------------------------------------------------------------------------------

    /// Asks `who` to a duel by the rules chosen last.
    pub(super) fn duel_ask(&mut self, s: &mut Session, who: PlayerId) {
        let name = s.remote_name(who);
        if let Some(why) = self.duel_not_now(s) {
            s.toast(why);
            godot_print!("[duel] not now: {why}");
            return;
        }
        if s.coop.trade.is_live() {
            s.toast("Finish the trade first");
            return;
        }
        if s.coop.duel.asking.asked().is_some_and(|r| r.who == who) {
            s.toast(format!("{name} hasn't answered yet"));
            return;
        }
        if s.coop.duel.asking.invited().is_some_and(|r| r.who == who) {
            // (They asked us just now: that is a yes.)
            self.duel_answer(s, true);
            return;
        }
        let feet = s.player.bind().feet();
        let Some(at) = s.remotes.get(&who).map(|r| r.bind().feet()) else {
            return;
        };
        if (at - feet).length() > trade::RANGE {
            s.toast("Walk up to them first");
            return;
        }
        if s.coop.duel.duels(who) {
            s.toast(format!("{name} is in a duel already"));
            return;
        }
        if let Err(why) = ring::find(s.zone.zone(), feet, at) {
            s.toast(why);
            godot_print!("[duel] no ring: {why}");
            return;
        }
        if let Some(r) = s.coop.duel.asking.invited().copied() {
            self.duel_decline(s, r.who, r.id, No::Busy);
        }
        let (id, rules) = (new_id(), s.coop.duel.rules);
        if let Some((before, old)) = s.coop.duel.asking.ask(id, who, rules) {
            send(s, Some(before), DuelMsg::Withdraw { id: old });
        }
        s.coop.duel.with.clone_from(&name);
        s.coop.duel.close_card();
        godot_print!(
            "[duel] asking {name}#{}: {}",
            who.0,
            duel::rules_text(rules)
        );
        send(s, Some(who), DuelMsg::Ask { id, rules });
        s.toast(format!("Asked {name} to a duel"));
        audio::play(ev::TRADE_OPEN);
    }

    fn duel_decline(&mut self, s: &mut Session, who: PlayerId, id: u32, why: No) {
        godot_print!("[duel] no to #{}: {why:?}", who.0);
        send(s, Some(who), DuelMsg::Decline { id, why: why.num() });
    }

    /// The card's answer.
    pub(super) fn duel_answer(&mut self, s: &mut Session, yes: bool) {
        let Some(r) = s.coop.duel.asking.invited().copied() else {
            return;
        };
        s.coop.duel.asking.now = None;
        s.coop.duel.close_card();
        if !yes {
            self.duel_decline(s, r.who, r.id, No::Declined);
            s.coop.duel.asking.refused(r.who);
            audio::play(ev::UI_CANCEL);
            return;
        }
        let feet = s.player.bind().feet();
        let at = s.remotes.get(&r.who).map(|p| p.bind().feet());
        let near = at.is_some_and(|p| (p - feet).length() <= trade::RANGE * 2.0);
        let tied = self.duel_tied(s).then_some("You are busy");
        let found = match (self.duel_not_now(s).or(tied), at) {
            (Some(why), _) => Err((why, No::Busy)),
            (None, Some(at)) if near => {
                ring::find(s.zone.zone(), feet, at).map_err(|why| (why, No::Room))
            }
            _ => Err(("They are too far away", No::Busy)),
        };
        match found {
            Err((why, no)) => {
                s.toast(why);
                self.duel_decline(s, r.who, r.id, no);
            }
            Ok(ring) => {
                godot_print!("[duel] accepted #{}", r.who.0);
                send(s, Some(r.who), DuelMsg::Accept { id: r.id, ring });
                self.duel_start(s, r.id, r.who, r.rules, ring);
            }
        }
    }

    pub(super) fn duel_on_event(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        to: Option<PlayerId>,
        msg: DuelMsg,
    ) {
        if to.is_some() && to != s.my_id {
            return;
        }
        // (Questions and answers are for one alone.)
        let private = matches!(
            msg,
            DuelMsg::Ask { .. }
                | DuelMsg::Accept { .. }
                | DuelMsg::Decline { .. }
                | DuelMsg::Withdraw { .. }
        );
        if private && to.is_none() {
            return;
        }
        match msg {
            DuelMsg::Ask { id, rules } => self.duel_asked(s, from, id, rules),
            DuelMsg::Accept { id, ring } => {
                let r = s.coop.duel.asking.answered(from, id);
                let feet = s.player.bind().feet();
                let good = ring::sane(&ring)
                    && ring::near(&ring, feet, 2.0 * trade::RANGE)
                    && s.remotes.contains_key(&from);
                let Some(r) = r.filter(|_| good) else {
                    // (Withdrawn while the yes was on its way. Nobody else's business.)
                    let why = Why::Stale.num();
                    send(s, Some(from), DuelMsg::Off { id, why });
                    return;
                };
                let tied = self.duel_tied(s).then_some("you are busy");
                if let Some(why) = self.duel_not_now(s).or(tied) {
                    s.toast(format!("No duel now: {why}"));
                    let why = Why::Stale.num();
                    send(s, None, DuelMsg::Off { id, why });
                    return;
                }
                godot_print!("[duel] accepted by #{}", from.0);
                self.duel_start(s, id, from, r.rules, ring);
            }
            DuelMsg::Decline { id, why } => {
                if s.coop.duel.asking.answered(from, id).is_some() {
                    let name = s.coop.duel.with.clone();
                    let why = No::from_num(why);
                    godot_print!("[duel] #{} said no: {why:?}", from.0);
                    s.toast(why.text(&name));
                }
            }
            DuelMsg::Withdraw { id } => {
                if s.coop.duel.asking.withdrawn(from, id) {
                    godot_print!("[duel] #{} asks no longer", from.0);
                    s.coop.duel.close_card();
                }
            }
            DuelMsg::Blow {
                id,
                round,
                seq,
                kind,
                weight,
                from: at,
                knock,
            } => {
                let ours = s.coop.duel.live.as_ref().is_some_and(|d| {
                    d.id == id && d.them == from && d.round() == round && d.fighting()
                });
                if let Some(d) = s.coop.duel.live.as_mut().filter(|d| d.them == from) {
                    d.heard();
                }
                if ours && let Some(kind) = Kind::from_num(kind) {
                    self.duel_blow(
                        s,
                        seq,
                        kind,
                        weight,
                        V2::from_arr(at),
                        f32::from(knock) / 100.0,
                    );
                }
            }
            msg => self.duel_heard(s, from, msg),
        }
    }

    /// What the two fighters say to the zone.
    fn duel_heard(&mut self, s: &mut Session, from: PlayerId, msg: DuelMsg) {
        if s.remotes.contains_key(&from) {
            let name = s.remote_name(from);
            s.coop.duel.names.insert(from, name);
        }
        let news = s.coop.duel.board.on_msg(from, &msg);
        let mine = s.coop.duel.live.as_ref().map(|d| (d.id, d.them));
        let with_us = |id: u32| mine == Some((id, from));
        match msg {
            DuelMsg::State(snap) if with_us(snap.id) => {
                let d = s.coop.duel.live.as_mut().expect("a duel");
                let evs = d.on_snap(&snap);
                self.duel_happens(s, evs, false);
            }
            DuelMsg::Off { id, why } if with_us(id) => {
                let d = s.coop.duel.live.as_mut().expect("a duel");
                let evs = d.off(Why::from_num(why));
                self.duel_happens(s, evs, false);
            }
            DuelMsg::Met {
                id,
                seq,
                how,
                cost,
                light,
            } => {
                let how = How::from_num(how);
                self.duel_show(s, from, how, cost);
                if with_us(id) {
                    self.duel_met(s, seq, how);
                    godot_print!("[duel] our blow seq={seq}: {how:?} cost={cost} light={light}");
                }
            }
            _ => {}
        }
        if let Some(n) = news {
            self.duel_news(s, n);
        }
        Self::duel_notice(s, from);
    }

    /// Logs a duel once we know both sides of it (smoke stages: somebody who came late does too).
    fn duel_notice(s: &mut Session, from: PlayerId) {
        let ui = &s.coop.duel;
        let Some(a) = ui.board.of(from).filter(|a| a.id != ui.noticed) else {
            return;
        };
        let Some(b) = ui.board.of(a.foe).filter(|b| b.id == a.id) else {
            return;
        };
        let (x, y) = ui.board.score_of(from);
        let name = |id| {
            if id == s.me() {
                "us".to_owned()
            } else {
                s.remote_name(id)
            }
        };
        godot_print!(
            "[duel] seen: {} and {} ring={:.0}..{:.0} phase={} light={}/{} score={x}-{y}",
            name(from),
            name(a.foe),
            a.ring.x0,
            a.ring.x1,
            a.phase,
            a.light,
            b.light
        );
        s.coop.duel.noticed = a.id;
    }

    fn duel_asked(&mut self, s: &mut Session, from: PlayerId, id: u32, rules: DuelRules) {
        let name = s.remote_name(from);
        let Some(me) = s.my_id else { return };
        // (From another zone, or while we change ours: nobody we could fight.)
        let here = s.remotes.contains_key(&from) && !s.zone.awaiting_welcome;
        let busy = !here
            || s.coop.duel.on()
            || s.coop.trade.is_live()
            || is_run_zone(&s.zone.zone_id)
            || s.lodging.here.is_some();
        let takes = prefs::duel_requests();
        let came = s.coop.duel.asking.came(me, from, id, rules, takes, busy);
        // (A flood of them fills no log either.)
        if came == Came::Nothing {
            return;
        }
        godot_print!(
            "[duel] {name}#{} asks: {}",
            from.0,
            duel::rules_text(duel::sane_rules(rules))
        );
        match came {
            Came::Nothing => {}
            Came::No(why) => self.duel_decline(s, from, id, why),
            // (Theirs says yes to ours in a moment.)
            Came::Wait => godot_print!("[duel] we both asked: #{} says yes", from.0),
            Came::Yes => {
                godot_print!("[duel] we both asked: yes to #{}", from.0);
                self.duel_answer(s, true);
            }
            Came::Show { withdraw } => {
                if let Some((who, old)) = withdraw {
                    send(s, Some(who), DuelMsg::Withdraw { id: old });
                }
                s.coop.duel.close_card();
                s.coop.duel.with.clone_from(&name);
                s.coop.duel.dirty = true;
                if self.duel_busy(s) {
                    s.toast(format!("{name} asks you to a duel"));
                }
                audio::play(ev::TRADE_REQUEST);
            }
        }
    }

    /// The card can't be on screen now.
    pub(super) fn duel_busy(&self, s: &Session) -> bool {
        self.trade_busy(s).is_some()
            || s.coop.duel.menu.is_some()
            // (One card at a time: one hold must not answer two.)
            || s.coop.trade.phase() == Some(crate::logic::trade::Phase::Invited)
    }

    // -----------------------------------------------------------------------------------------
    // Beginning and end
    // -----------------------------------------------------------------------------------------

    fn duel_start(
        &mut self,
        s: &mut Session,
        id: u32,
        them: PlayerId,
        rules: DuelRules,
        ring: DuelRing,
    ) {
        self.close_menu();
        self.close_station();
        self.close_pause();
        s.zone.close_overlay();
        s.coop.close_for_travel();
        s.coop.duel.close_menu();
        s.coop.duel.close_card();
        self.music_put_away(s, None);
        s.social.music_hold = false;
        let (feet, blows, hp) = {
            let p = s.player.bind();
            (p.feet(), s.combat.blows, p.hp)
        };
        let their = s.remotes.get(&them).map_or(feet, |r| r.bind().feet());
        let me = s.me();
        self.magic_put_out(s);
        self.ranged_spend(s);
        let noted = Noted {
            kit: s.kit.note(),
            trainer: s.skills.trainer.clone(),
            shooter: s.ranged.shooter().clone(),
            focus: s.magic.focus().clone(),
            buffs: s.prof.buffs.clone(),
            rpg: (s.rpg.potion_cd, s.rpg.fury),
            hp,
            blows,
        };
        godot_print!("[duel] before: {}", self.duel_ledger(s));
        let might = weights::might(&s.prof.buffs.apply(self.character.combat()));
        let ui = &mut s.coop.duel;
        ui.noted = Some(Box::new(noted));
        ui.tail = None;
        ui.place = duel::place(&ring, feet.x, their.x, me, them);
        ui.sent.clear();
        (ui.since_dash, ui.since_hurt) = (9.0, 9.0);
        ui.shout = None;
        ui.live = Some(Duel::new(id, them, rules, ring, might));
        s.player.bind_mut().dueling = true;
        self.apply_character(s);
        self.duel_fresh(s);
        let name = s.remote_name(them);
        s.coop.duel.with.clone_from(&name);
        s.coop.duel.names.insert(them, name.clone());
        s.toast(format!(
            "A duel with {name}: {}. Take your place",
            duel::rules_text(rules)
        ));
        audio::play(ev::TRADE_READY);
        godot_print!(
            "[duel] with {name}#{} id={id} rules=[{}] ring={:.0}..{:.0} y={:.0}",
            them.0,
            duel::rules_text(rules),
            ring.x0,
            ring.x1,
            ring.y,
        );
    }

    /// A new round: what fighting uses up is all there.
    fn duel_fresh(&mut self, s: &mut Session) {
        self.magic_put_out(s);
        self.ranged_spend(s);
        s.kit.duel_fresh();
        s.ranged.refill();
        s.magic.cool();
        s.coop.duel.since_hurt = 9.0;
    }

    /// Everything as it was before the duel.
    fn duel_put_back(&mut self, s: &mut Session) {
        let Some(n) = s.coop.duel.noted.take() else {
            return;
        };
        self.magic_put_out(s);
        self.ranged_spend(s);
        s.kit.put_back(n.kit);
        s.skills.trainer = n.trainer;
        s.skills.last_kindle = s.kit.kindle.cur;
        s.ranged.set_shooter(n.shooter);
        s.magic.set_focus(n.focus);
        s.prof.buffs = n.buffs;
        (s.rpg.potion_cd, s.rpg.fury) = n.rpg;
        {
            let mut p = s.player.bind_mut();
            p.dueling = false;
            p.controller_mut().rooted = false;
        }
        self.apply_character(s);
        godot_print!("[duel] after: {}", self.duel_ledger(s));
    }

    /// Everything a duel must not change, for the log (the smoke stages compare the two lines).
    fn duel_ledger(&self, s: &Session) -> String {
        let c = &self.character;
        let xp: u64 = c.skills.xp.values().map(|x| u64::from(*x)).sum();
        let p = s.player.bind();
        format!(
            "hp={}/{} kindle={:.2} status={:#x} quiver={} glow={:.1} potions={} items={} coins={} xp={xp} deeds={}",
            p.hp,
            p.max_hp,
            s.kit.kindle.cur,
            s.kit.status.mask(),
            s.ranged.shooter().quiver.cur,
            s.magic.focus().glow.cur,
            c.healing_potions(),
            c.bag.iter().map(|(_, i)| u64::from(i.count)).sum::<u64>(),
            c.coins,
            self.deeds_ledger()
        )
    }

    /// What our duel's rules brought about. `ours`: we noticed it (else they told us).
    fn duel_happens(&mut self, s: &mut Session, evs: Vec<Ev>, ours: bool) {
        for e in evs {
            let Some(d) = s.coop.duel.live.as_ref() else {
                return;
            };
            let (st, id) = (d.standing(), d.id);
            let name = s.coop.duel.with.clone();
            match e {
                Ev::Count(n) => {
                    godot_print!("[duel] {n}");
                    audio::play(ev::UI_MOVE);
                    crate::nodes::speech::say_as(
                        "duel",
                        &n.to_string(),
                        crate::nodes::speech::Priority::Normal,
                    );
                }
                Ev::Fresh => self.duel_fresh(s),
                Ev::Begin => {
                    godot_print!("[duel] begin round={}", d.round());
                    audio::play(ev::TRIAL_BELL);
                    self.duel_shout(s, "Begin", 1.2);
                }
                Ev::Round(who) => {
                    let light = d.light;
                    godot_print!(
                        "[duel] round over: {} ({}-{}) light={light}",
                        match who {
                            Ordering::Greater => "ours",
                            Ordering::Less => "theirs",
                            Ordering::Equal => "drawn",
                        },
                        st.mine,
                        st.theirs
                    );
                    s.coop.duel.sent.clear();
                    let text = match who {
                        Ordering::Greater => "Your round".to_owned(),
                        Ordering::Less => format!("{name}'s round"),
                        Ordering::Equal if st.again => "Drawn: once more".to_owned(),
                        Ordering::Equal => "Drawn".to_owned(),
                    };
                    audio::play(if who == Ordering::Greater {
                        ev::TRIAL_LOCK
                    } else {
                        ev::TRIAL_PLATE
                    });
                    self.duel_shout(s, &text, 2.0);
                }
                Ev::Ended(end) => {
                    if ours && let End::Off(why) = end {
                        send(s, None, DuelMsg::Off { id, why: why.num() });
                    }
                    self.duel_over(s, end);
                    return;
                }
            }
        }
    }

    fn duel_shout(&mut self, s: &mut Session, text: &str, secs: f32) {
        crate::nodes::speech::say_as("duel", text, crate::nodes::speech::Priority::Normal);
        s.coop.duel.shout = Some((text.to_owned(), secs));
    }

    fn duel_over(&mut self, s: &mut Session, end: End) {
        let Some(mut d) = s.coop.duel.live.take() else {
            return;
        };
        let st = d.standing();
        let name = s.coop.duel.with.clone();
        let them = d.them;
        d.say_again();
        // (Before anything else: what we say last goes out even if we are leaving.)
        self.duel_say(s, &mut d);
        s.coop.duel.tail = Some((d, TAIL_SECS));
        self.duel_put_back(s);
        let score = format!("{}-{}", st.mine, st.theirs);
        let text = match end {
            End::Won if st.over.is_none() => format!("{name} gave up: the duel is yours"),
            End::Lost if st.over.is_none() => format!("You gave up: the duel is {name}'s"),
            End::Won => format!("You beat {name} {score}"),
            End::Lost => format!("{name} beat you {}-{}", st.theirs, st.mine),
            End::Drawn => format!("You and {name} are even, {score}"),
            End::Off(why) => format!("The duel is off: {}. Nobody won", why.text()),
        };
        godot_print!("[duel] over: {end:?} {score}");
        s.toast(text);
        self.duel_shout(
            s,
            match end {
                End::Won => "You won",
                End::Lost => "You lost",
                End::Drawn => "A draw",
                End::Off(_) => "Broken off",
            },
            2.5,
        );
        audio::play(match end {
            End::Won => ev::EVENT_FANFARE,
            End::Off(_) => ev::UI_CANCEL,
            _ => ev::TRADE_DONE,
        });
        if end.counts() {
            let uid = super::coop_trade::peer_uid(s, them);
            self.duel_finished(s, end == End::Won, uid);
        }
    }

    /// The one place where a duel fought to an end leaves something behind: the tally. (No XP, no
    /// coins, nothing for quests or challenges; two deeds.) `friend`: the other character's id, 0 = unknown.
    fn duel_finished(&mut self, s: &mut Session, won: bool, friend: u64) {
        self.character.duels.add(won);
        let t = self.character.duels;
        godot_print!(
            "[duel] finished won={won} friend={friend:x} tally={}/{}",
            t.won,
            t.fought
        );
        self.deeds_dueled(friend);
        self.save_character_soon();
        s.social.resend_profile();
    }

    fn duel_say(&self, s: &mut Session, d: &mut Duel) {
        let Some(snap) = d.take_say() else { return };
        let me = s.me();
        // (The line for everybody else is not ours to read: we have our own.)
        let msg = DuelMsg::State(snap);
        s.coop.duel.board.on_msg(me, &msg);
        send(s, None, msg);
    }

    /// We leave the zone, on foot or by any other way: the duel is the other's.
    pub(super) fn duel_leaves_zone(&mut self, s: &mut Session) {
        self.duel_give_up(s, "left the ring for good");
        if let Some(r) = s.coop.duel.asking.asked().copied() {
            send(s, Some(r.who), DuelMsg::Withdraw { id: r.id });
        } else if let Some(r) = s.coop.duel.asking.invited().copied() {
            self.duel_decline(s, r.who, r.id, No::Declined);
        }
        s.coop.duel.asking.now = None;
        s.coop.duel.close_card();
        s.coop.duel.close_menu();
        s.coop.duel.board.clear();
        (s.coop.duel.tail, s.coop.duel.shout) = (None, None);
    }

    /// We fell into a shaft that leads out of the zone. In a duel we are set down at our place again,
    /// without the round. False: no duel.
    pub(super) fn duel_fell(&mut self, s: &mut Session) -> bool {
        let place = s.coop.duel.place;
        let Some(d) = s.coop.duel.live.as_mut() else {
            return false;
        };
        godot_print!("[duel] fell out of the ring");
        // (From a little above: the ring may rise there.)
        let at = V2::new(place, d.ring.y - 40.0);
        let evs = d.fell();
        s.player.bind_mut().teleport(at);
        self.duel_happens(s, evs, true);
        true
    }

    pub(super) fn duel_give_up(&mut self, s: &mut Session, why: &str) {
        let Some(d) = s.coop.duel.live.as_mut() else {
            return;
        };
        godot_print!("[duel] given up: {why}");
        let evs = d.give_up();
        self.duel_happens(s, evs, true);
    }

    /// The connection, or the session, is over: as if there had been no duel.
    pub(super) fn duel_broken(&mut self, s: &mut Session) {
        if let Some(d) = s.coop.duel.live.as_mut() {
            let evs = d.off(Why::Gone);
            self.duel_happens(s, evs, true);
        }
        s.coop.duel.asking.now = None;
        s.coop.duel.close_card();
        s.coop.duel.close_menu();
        s.coop.duel.board.clear();
        s.coop.duel.tail = None;
    }

    /// `gone`: they left the world, else only the zone.
    pub(super) fn duel_on_player_left(&mut self, s: &mut Session, id: PlayerId, gone: bool) {
        if let Some(r) = s.coop.duel.asking.left(id) {
            s.coop.duel.close_card();
            if r.ours {
                godot_print!("[duel] #{} left before they answered", id.0);
            }
        }
        if s.coop.duel.menu.as_ref().is_some_and(|m| m.who == id) {
            s.coop.duel.close_menu();
        }
        if let Some(n) = s.coop.duel.board.left(id, gone) {
            self.duel_news(s, n);
        }
        if let Some(d) = s.coop.duel.live.as_mut().filter(|d| d.them == id) {
            let evs = if gone {
                d.off(Why::Gone)
            } else {
                d.they_left()
            };
            self.duel_happens(s, evs, true);
        }
    }

    /// Somebody came in, or the zone has a new authority: how it stands, once more.
    pub(super) fn duel_say_again(s: &mut Session) {
        if let Some(d) = &mut s.coop.duel.live {
            d.say_again();
        }
    }

    /// The feed's line for everybody who watches.
    fn duel_news(&mut self, s: &mut Session, n: News) {
        let name = |id: PlayerId| {
            let known = s.coop.duel.names.get(&id).cloned();
            known.unwrap_or_else(|| s.remote_name(id))
        };
        let (a, b, text) = match n {
            News::Began(a, b) => (a, b, format!("{} and {} fight a duel", name(a), name(b))),
            News::Won {
                by,
                over,
                score: (x, y),
                gave_up,
            } => {
                let (w, l) = (name(by), name(over));
                let text = if gave_up {
                    format!("{w} won the duel: {l} gave up")
                } else {
                    format!("{w} beat {l} {x}-{y}")
                };
                (by, over, text)
            }
            News::Drawn(a, b) => (a, b, format!("{} and {} are even", name(a), name(b))),
            News::Off(a, b, _) => (
                a,
                b,
                format!("The duel of {} and {} was broken off", name(a), name(b)),
            ),
        };
        if [a, b].contains(&s.me()) {
            return;
        }
        godot_print!("[duel] news: {text}");
        s.rpg.hud.push(&text, theme::text());
    }

    // -----------------------------------------------------------------------------------------
    // Blows
    // -----------------------------------------------------------------------------------------

    /// A blow of ours meets the opponent as we see them. `share`: how well it was done; `from`: where
    /// it comes from; `at`: where it strikes.
    pub(super) fn duel_strike(
        &mut self,
        s: &mut Session,
        kind: Kind,
        weight: u16,
        from: V2,
        at: V2,
        knock: f32,
    ) {
        let Some((id, round, them)) = s
            .coop
            .duel
            .live
            .as_ref()
            .filter(|d| d.fighting())
            .map(|d| (d.id, d.round(), d.them))
        else {
            return;
        };
        let hits = s.coop.duel.live.as_ref().is_some_and(|d| d.rules.hits);
        let weight = if hits && !kind.small() {
            weights::hit(self.weapon_class(), kind)
        } else {
            weight
        };
        let ui = &mut s.coop.duel;
        ui.seq = ui.seq.wrapping_add(1);
        let seq = ui.seq;
        if ui.sent.len() > 64 {
            ui.sent.pop_first();
        }
        ui.sent.insert(seq, kind.by_hand());
        send(
            s,
            None,
            DuelMsg::Blow {
                id,
                round,
                seq,
                kind: kind.num(),
                weight,
                from: from.arr(),
                knock: (knock.clamp(0.0, 3.0) * 100.0) as u16,
            },
        );
        godot_print!("[duel] blow seq={seq} {} weight={weight}", kind.name());
        // At once: something was struck. (What it did, they say.)
        if !kind.small() {
            let class = self.weapon_class();
            let push = at - from;
            s.combat.fx.bind_mut().weapon_hit(at, push, false, class);
            let stop = s.combat.tuning.hitstop.hit;
            self.combat_shot_stop(s, if kind.by_hand() { stop } else { stop * 0.35 });
            if let Some(r) = s.remotes.get_mut(&them) {
                r.bind_mut().freeze(stop);
            }
        }
        // (What a blow gives is there for the round; it goes with it.)
        let k = &crate::logic::kit::kit().kindle;
        let gain = match kind {
            Kind::Heavy | Kind::FullShot | Kind::Burst => k.per_heavy,
            Kind::Ability | Kind::Special => k.per_ability_hit,
            k2 if k2.small() => 1.0,
            _ => k.per_hit,
        };
        s.kit.kindle.gain(gain);
    }

    /// A blow of our weapon, `share` as good as usual.
    pub(super) fn duel_weapon(
        &mut self,
        s: &mut Session,
        kind: Kind,
        share: f32,
        from: V2,
        at: V2,
    ) {
        let weight = weights::blow(self.weapon_class(), kind, share);
        let knock = weights::knock(self.weapon_class(), kind);
        self.duel_strike(s, kind, weight, from, at, knock);
    }

    /// Our swing meets the opponent (`combat_after_player`).
    pub(super) fn duel_swing(&mut self, s: &mut Session, dir: AttackDir) {
        let (feet, heavy) = {
            let p = s.player.bind();
            (p.feet(), p.swing_heavy())
        };
        let Some(at) = s.living(OPPONENT) else { return };
        let kind = match dir {
            _ if heavy => Kind::Heavy,
            AttackDir::Down => Kind::Down,
            _ => Kind::Swing,
        };
        if dir == AttackDir::Down {
            audio::play(ev::POGO);
        }
        let from = feet - V2::new(0.0, HURTBOX.y / 2.0);
        self.duel_weapon(s, kind, 1.0, from, at);
    }

    /// Their blow arrives: what becomes of it is ours to say.
    fn duel_blow(
        &mut self,
        s: &mut Session,
        seq: u32,
        kind: Kind,
        weight: u16,
        from: V2,
        knock: f32,
    ) {
        let (stance, feet) = {
            let p = s.player.bind();
            let c = p.controller();
            // (A plunging slash faces nobody.)
            let down = matches!(p.attack_hitbox(), Some((_, AttackDir::Down, _)));
            let ui = &s.coop.duel;
            let stance = Stance {
                since_dash: ui.since_dash,
                since_hurt: ui.since_hurt,
                swing: c.swing_age().filter(|_| !down && !c.ranged),
                facing: p.facing(),
                x: p.feet().x,
            };
            (stance, p.feet())
        };
        let safe = s
            .coop
            .duel
            .live
            .as_ref()
            .map_or(0.0, |d| duel::safe_secs(d.rules));
        let window = s.combat.tuning.combat.parry_window * s.timing();
        let how = duel::judge(&stance, kind, from.x, window, safe);
        let d = s.coop.duel.live.as_mut().expect("a duel");
        let (rules, their) = (d.rules, d.seen.as_ref().map_or(d.might, |x| x.might));
        let ratio = if rules.even {
            1.0
        } else {
            weights::soft_ratio(their, d.might)
        };
        let mut evs = Vec::new();
        let mut cost = 0;
        if how == How::Taken {
            let shell = !kind.small() && s.kit.status.has(StatusKind::Shielded);
            cost = duel::cost(rules, kind, weight, ratio, shell);
            if shell {
                s.kit.status.remove(StatusKind::Shielded);
                audio::play("shell_break");
            }
            d.hurt(cost, &mut evs);
        }
        let (id, light) = (d.id, d.light);
        godot_print!(
            "[duel] their blow seq={seq} {}: {how:?} cost={cost} light={light}",
            kind.name()
        );
        if how != How::Nothing {
            let me = s.me();
            let msg = DuelMsg::Met {
                id,
                seq,
                how: how.num(),
                cost,
                light,
            };
            s.coop.duel.board.on_msg(me, &msg);
            send(s, None, msg);
            self.duel_show(s, me, how, cost);
        }
        match how {
            How::Taken if !kind.small() => {
                s.coop.duel.since_hurt = 0.0;
                self.kit_break_mend(s, "a duel");
                s.player.bind_mut().duel_hurt(from.x, knock, safe);
                let (stop, shake) = (s.combat.tuning.hitstop.hurt, s.combat.tuning.shake.hurt);
                self.combat_shot_stop(s, stop);
                s.combat.camera.bind_mut().add_trauma(shake * 0.7);
            }
            How::Deflected => {
                let push = V2::new(feet.x - from.x, 0.0);
                let hand = feet - V2::new(push.x.signum() * 10.0, 16.0);
                s.combat.fx.bind_mut().clank(hand, push);
                s.combat.camera.bind_mut().add_trauma(0.12);
            }
            _ => {}
        }
        self.duel_happens(s, evs, true);
    }

    /// They said what became of our blow.
    fn duel_met(&mut self, s: &mut Session, seq: u32, how: How) {
        let by_hand = s.coop.duel.sent.remove(&seq).unwrap_or(false);
        if how == How::Deflected && by_hand {
            // The arm feels it.
            let mut p = s.player.bind_mut();
            let back = -f32::from(p.facing());
            p.controller_mut()
                .impulse(V2::new(back * 170.0, -30.0), 0.12);
        }
    }

    /// What everybody sees and hears of a blow on `who`.
    fn duel_show(&mut self, s: &mut Session, who: PlayerId, how: How, cost: u16) {
        let me = who == s.me();
        let feet = if me {
            s.player.bind().feet()
        } else {
            match s.remotes.get(&who) {
                Some(r) => r.bind().feet(),
                None => return,
            }
        };
        let hits = s.coop.duel.board.of(who).is_some_and(|d| d.rules.hits);
        let fb = s.combat.tuning.feedback.clone();
        match how {
            How::Taken => {
                let small = cost < duel::PER_HIT / 2 && hits || !hits && cost < 30;
                if !small {
                    audio::play_at(ev::HURT, feet);
                }
                if let Some(r) = s.remotes.get_mut(&who) {
                    r.bind_mut().flash(fb.flash_time);
                }
                // (In a duel to hits: whole flames; the strip shows the halves.)
                let n = if hits {
                    i32::from((cost + duel::PER_HIT / 2) / duel::PER_HIT)
                } else {
                    i32::from(cost.div_ceil(duel::FULL / 100))
                };
                if n > 0 {
                    s.combat.fx.bind_mut().damage_number(
                        feet - V2::new(0.0, 34.0),
                        n,
                        false,
                        me,
                        fb.damage_number_life,
                        fb.damage_number_rise,
                    );
                }
            }
            How::Deflected => {
                audio::play_at(ev::CLANK, feet);
                if !me {
                    let at = feet - V2::new(0.0, 16.0);
                    s.combat.fx.bind_mut().clank(at, V2::new(0.0, -20.0));
                }
            }
            How::Dodged => {
                let mut fx = s.combat.fx.bind_mut();
                fx.play("duel_dodge", "", feet - V2::new(0.0, 14.0), 1.0);
            }
            How::Nothing => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // Every tick
    // -----------------------------------------------------------------------------------------

    pub(super) fn duel_tick(&mut self, s: &mut Session, dt: f32) {
        let ui = &mut s.coop.duel;
        ui.quiet -= dt;
        ui.board.tick(dt);
        if let Some((_, t)) = &mut ui.shout {
            *t -= dt;
            if *t <= 0.0 {
                ui.shout = None;
            }
        }
        self.duel_asking_tick(s, dt);
        self.duel_menu_tick(s);
        if s.coop.duel.on() {
            self.duel_live_tick(s, dt);
        }
        if let Some((mut d, t)) = s.coop.duel.tail.take() {
            d.tick(
                dt,
                Ground {
                    at_place: true,
                    inside: true,
                    far: false,
                },
            );
            self.duel_say(s, &mut d);
            if t > dt {
                s.coop.duel.tail = Some((d, t - dt));
            }
        }
        self.duel_plates(s);
        self.duel_hud(s);
        self.duel_test_tick(s, dt);
    }

    fn duel_asking_tick(&mut self, s: &mut Session, dt: f32) {
        let more = notices::secs(1.0).max(prefs::timing());
        if let Some(r) = s.coop.duel.asking.tick(dt, more) {
            let name = s.coop.duel.with.clone();
            if r.ours {
                godot_print!("[duel] no answer: dropped");
                s.toast(format!("{name} didn't answer"));
                send(s, Some(r.who), DuelMsg::Withdraw { id: r.id });
            } else {
                self.duel_decline(s, r.who, r.id, No::Declined);
                s.coop.duel.asking.refused(r.who);
                s.coop.duel.close_card();
            }
        }
        if s.coop.duel.asking.invited().is_some() {
            self.duel_card_tick(s, dt);
        }
    }

    fn duel_live_tick(&mut self, s: &mut Session, dt: f32) {
        let (feet, dashing, hp, up) = {
            let p = s.player.bind();
            let c = p.controller();
            let up = p.alive() && s.combat.vitals.is_alive();
            (p.feet(), c.is_dashing() || c.is_ghost(), p.hp, up)
        };
        let ui = &mut s.coop.duel;
        ui.since_dash = if dashing { 0.0 } else { ui.since_dash + dt };
        ui.since_hurt += dt;
        let noted = ui.noted.as_ref().map(|n| (n.hp, n.blows));
        let d = ui.live.as_mut().expect("a duel");
        // Something real got at us: that comes first.
        let harmed = noted.is_some_and(|(h, b)| hp < h || s.combat.blows != b) || !up;
        let evs = if harmed {
            d.off(Why::Harm)
        } else {
            let ground = Ground {
                at_place: (feet.x - ui.place).abs() < AT_PLACE,
                inside: ring::inside(&d.ring, feet),
                far: !ring::near(&d.ring, feet, ring::FAR),
            };
            d.tick(dt, ground)
        };
        self.duel_happens(s, evs, true);
        if let Some(mut d) = s.coop.duel.live.take() {
            self.duel_say(s, &mut d);
            s.coop.duel.live = Some(d);
        }
    }

    /// The light of who duels in place of their health, on their nameplates.
    fn duel_plates(&mut self, s: &mut Session) {
        // (Also when there is no duel left: the last ones have to go.)
        for (id, r) in &mut s.remotes {
            let board = &s.coop.duel.board;
            let light = board
                .of(*id)
                .filter(|_| board.duels(*id))
                .map(|d| (d.light, d.rules.hits));
            r.bind_mut().set_duel(light);
        }
    }

    // -----------------------------------------------------------------------------------------
    // The ring
    // -----------------------------------------------------------------------------------------

    /// Posts, chalk and places of every duel in the zone, among what the kit layer draws.
    pub(super) fn duel_draw(s: &Session, out: &mut Vec<Loose>) {
        let ui = &s.coop.duel;
        if !ui.board.any() {
            return;
        }
        let time = s.time;
        let floor = |r: &DuelRing, x: f32| {
            let near = |y: f32| (y - r.y).abs() <= 3.0 * crate::logic::level::TILE;
            let ground = s.level.solids.iter().chain(&s.level.platforms);
            ground
                .filter(|b| b.pos.x <= x && x < b.pos.x + b.size.x && near(b.pos.y))
                .map(|b| b.pos.y)
                // (The top of what stands there, not what it stands on.)
                .min_by(f32::total_cmp)
                .unwrap_or(r.y)
        };
        for (who, d) in ui.board.all() {
            let r = d.ring;
            if !ring::sane(&r) {
                continue;
            }
            let put = |key, x: f32, left, frame| Loose {
                key,
                at: V2::new(x, floor(&r, x)),
                left,
                age: time,
                frame,
                alpha: 1.0,
                back: true,
            };
            let tiles = ((r.x1 - r.x0) / crate::logic::level::TILE) as u32;
            for i in 1..tiles.saturating_sub(1).min(64) {
                let x = r.x0 + (i as f32 + 0.5) * crate::logic::level::TILE;
                out.push(put("duel_chalk", x, false, Some(i % 4)));
            }
            out.push(put("duel_post", r.x0 + 8.0, false, None));
            out.push(put("duel_post", r.x1 - 8.0, true, None));
            // The countdown, over the heads and their names. (Off the screen it is not said twice.)
            let (phase, left) = match &ui.live {
                Some(l) if l.id == d.id => (l.phase.num(), l.left()),
                _ => (d.phase, ui.board.left_of(who)),
            };
            if let Some((frame, alpha)) = duel::sign(phase, left) {
                let mid = ((r.x0 + r.x1) / 2.0).round();
                out.push(Loose {
                    at: V2::new(mid, r.y - OVER_HEADS),
                    alpha,
                    back: false,
                    ..put("duel_count", mid, false, Some(frame))
                });
            }
        }
        if let Some(d) = &ui.live
            && matches!(d.phase, duel::Phase::Places { .. } | duel::Phase::Count)
        {
            out.push(Loose {
                key: "duel_place",
                at: V2::new(ui.place, floor(&d.ring, ui.place)),
                left: false,
                age: time,
                frame: None,
                alpha: 1.0,
                back: true,
            });
        }
    }

    /// The duel whose strip we see: ours, or one we stand near.
    pub(super) fn duel_in_view(s: &Session) -> Option<PlayerId> {
        let ui = &s.coop.duel;
        if ui.live.is_some() || ui.tail.is_some() {
            return Some(s.me());
        }
        let feet = s.player.bind().feet();
        let near = |r: &DuelRing| {
            let x = feet.x.clamp(r.x0.min(r.x1), r.x1.max(r.x0));
            (feet - V2::new(x, r.y)).length()
        };
        ui.board
            .all()
            .map(|(who, d)| (who, near(&d.ring)))
            .filter(|(_, d)| *d < WATCH_RANGE)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(who, _)| who)
    }
}
