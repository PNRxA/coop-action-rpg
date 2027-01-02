//! Old Fathom in play (rules: `coop_sim::giant`; design: docs/OLD_FATHOM.md).
//!
//! - **The landing** is a room of its own ([`Game::giant_ensure`]); one goes down by the Low Line in Riggers' Rest, and from
//!   every shrine and waypoint while the giant is on its way or here.
//! - **The fight** is the zone's: `GiantState` says how it stands, `GiantAct` asks. What each hand does runs on here from the moment
//!   we hear of it ([`Seen`]), and where it is, what can be stood on and where it strikes comes from that alone
//!   (`giant::pose`). So every player is struck, shoved and carried by the hand they see.
//! - **Its parts** are ordinary foes; they are put where the pose has them, on this screen as in the zone.
//! - **The end** is settled by every game for its own player (`logic/giant.rs`, `game/giant_pay.rs`).
//! - **Notices** (`GiantNotice`, world-wide) and the clock say when it comes.
//!
//! What it looks like: `nodes/giant_view.rs`. Test bot: `game/giant_bot.rs`.

use coop_protocol::{ClientMsg, EntityId, GameEvent, GiantSnap, PlayerId};
use coop_sim::giant::pose::{self, Blow};
use coop_sim::giant::seen::Seen;
use coop_sim::giant::{
    self as gi, Act, Does, Ground, LAMP_REACH, Looks, NAME, Part, Stage, TAKE_REACH, WINCH_REACH,
    ZONE, calls, is_landing,
};
use godot::prelude::*;

use super::travel::{Arrival, MenuOpt};
use super::{Game, Session};
use crate::logic::interact::{Candidate, Source};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::sounds::Rank;
use crate::logic::trials::clock as mm_ss;
use crate::logic::zone::{ObjKind, ZoneDef};
use crate::nodes::giant_view::{GiantView, Left};
use crate::nodes::{audio, captions, theme};

/// A request the state doesn't show yet is made again after this long (s).
const RETRY: f32 = 1.2;
/// Whoever is down gets up at the landing's shrine after this long, unless a friend is quicker (s).
const UP_AGAIN: f32 = 6.0;
/// What the world hears of it is news for this long (s).
const NEWS: f32 = 50.0;
/// The speed of the low wave of a slap (px/s).
const WAVE: f32 = 185.0;
/// Shots of ours alone carry this in place of a player's number.
const OWN_SHOTS: PlayerId = PlayerId(u32::MAX - 7);
/// Whoever has levelled the Great Balance can call it.
pub(super) const GATE_BOSS: &str = "counterpoise";
/// A character that isn't that far is paid as at most so many levels above its own.
const ALONG: u16 = 20;
/// Where the Low Line hangs.
pub(super) const TOP: &str = "riggers_rest";

/// Things to use, by their number in the arbiter (lanterns: from [`LANTERN`] on, by their id).
const BELL: usize = 0;
const LINE: usize = 1;
const WINCH: usize = 2;
const CARRIED: usize = 4;
const LANTERN: usize = 16;

/// Choices in its menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    Down,
    Call,
    Ring,
    Leave,
}

/// What the world said of it last.
#[derive(Debug, Clone, Copy)]
struct News {
    stage: Stage,
    secs: f32,
    players: u8,
    age: f32,
}

/// What we did in the fight under way.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Mine {
    pub fight: u64,
    pub m: crate::logic::giant::Mine,
}

pub(super) struct GiantSession {
    /// We are at the landing: its ground.
    pub ground: Option<Ground>,
    pub seen: Seen,
    pub view: Option<GiantView>,
    pub mine: Mine,
    news: Option<News>,
    /// Announced already: the slot, and which horn (1 far, 2 near, 3 here).
    horn: (u64, u8),
    every: u64,
    /// The last of its times by the clock at which it has been, as far as we heard.
    slot: u64,
    horn_t: f32,
    pending: Option<(Act, u32, f32)>,
    /// The lantern we brought last: it counts once.
    brought: Option<u8>,
    /// The winch we turn.
    pub turning: Option<usize>,
    turn_t: f32,
    /// Blows that have met us: hand (2: the head), move, which one of it.
    met: [(u16, u8); 3],
    /// Slaps whose waves are on their way.
    waved: [u16; 2],
    tapped: [(u16, u8); 2],
    shots: u32,
    down_t: f32,
    /// How it looked in the last frame, for what is new.
    was: Was,
    /// The fight that is settled here, and the call we paid for.
    settled: u64,
    /// How many fights were, in this session.
    pub ends: u32,
    paid: Option<u32>,
    keep_t: f32,
    /// How long we have been calmly elsewhere.
    away_t: f32,
    greeted: bool,
    results: bool,
    /// Where we came down from.
    from: Option<(String, V2)>,
    pub bot: super::giant_bot::GiantBot,
}

#[derive(Debug, Clone, Copy, Default)]
struct Was {
    stage: Stage,
    moves: [u16; 3],
    fed: u8,
    flare: bool,
    winch: [u8; 2],
    /// The side it is about to pull at.
    pull: Option<usize>,
    low: bool,
    fight: u64,
    hold: f32,
    secs: f32,
}

fn user_args() -> Vec<String> {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    args.as_slice().iter().map(|a| a.to_string()).collect()
}

impl GiantSession {
    pub fn new() -> Self {
        let args = user_args();
        let hooks = coop_sim::zone_sim::Hooks::parse(args.iter().map(String::as_str));
        Self {
            ground: None,
            seen: Seen::default(),
            view: None,
            mine: Mine::default(),
            news: None,
            horn: (0, 0),
            every: hooks.giant_every.unwrap_or(calls::EVERY),
            slot: 0,
            horn_t: 0.0,
            pending: None,
            brought: None,
            turning: None,
            turn_t: 0.0,
            met: [(0, 0xff); 3],
            waved: [0; 2],
            tapped: [(0, 0xff); 2],
            shots: 0,
            down_t: 0.0,
            was: Was::default(),
            settled: 0,
            ends: 0,
            paid: None,
            keep_t: 0.0,
            away_t: 0.0,
            greeted: false,
            results: false,
            from: None,
            bot: super::giant_bot::GiantBot::from_args(&args),
        }
    }

    pub fn here(&self) -> bool {
        self.ground.is_some()
    }

    pub fn stage(&self) -> Stage {
        if self.here() {
            self.seen.stage()
        } else {
            Stage::Calm
        }
    }

    /// Nothing we asked for is still under way.
    pub fn idle(&self) -> bool {
        self.pending.is_none()
    }

    /// It is up, and holds on.
    pub fn fights(&self) -> bool {
        self.stage().fights()
    }

    /// The fight as we know it, for a zone that goes on from it.
    pub fn snap(&self) -> Option<GiantSnap> {
        (self.here() && self.seen.heard()).then(|| self.seen.s.clone())
    }

    /// The lantern `who` carries.
    pub fn carried_by(&self, who: PlayerId) -> Option<u8> {
        let l = self.seen.s.lanterns.iter().find(|l| l.by == Some(who));
        l.filter(|_| self.here()).map(|l| l.id)
    }

    pub fn tilt(&self) -> Option<crate::logic::weight::Tilt> {
        pose::tilt(&self.seen.s, self.ground.as_ref()?)
    }

    /// It has come up at time `slot` of the clock. (On its way it may still turn round, and wait for somebody else.)
    fn used(&mut self, slot: u64, stage: Stage) {
        if stage != Stage::Coming {
            self.slot = self.slot.max(slot);
        }
    }

    /// When it comes by the clock. (At this time it has been already? Then the next.)
    fn when(&self) -> calls::When {
        let now = super::econ::server_now();
        match calls::at(now, self.every) {
            (slot, calls::When::Here(_)) if slot <= self.slot => {
                let next = calls::begins(slot + 1, self.every);
                calls::When::In(next.saturating_sub(now))
            }
            (_, when) => when,
        }
    }

    /// Its breath shoves whoever stands on the floor.
    pub fn air(&self, feet: V2) -> crate::logic::wind::AirCurrent {
        crate::logic::wind::AirCurrent {
            push: (self.ground.as_ref()).map_or(0.0, |g| pose::sigh(&self.seen.s, g, feet)),
            lift: 0.0,
        }
    }
}

thread_local! {
    static ROOM: std::cell::OnceCell<Option<ZoneDef>> = const { std::cell::OnceCell::new() };
}

/// The landing, as the game has it.
pub(super) fn room() -> Option<ZoneDef> {
    ROOM.with(|r| {
        r.get_or_init(|| {
            let path = format!("{}/{ZONE}.zone", gi::LEVELS_DIR);
            let text = godot::classes::FileAccess::get_file_as_string(&path).to_string();
            ZoneDef::parse(&text)
                .inspect_err(|e| godot_error!("[giant] {path}: {e}"))
                .ok()
        })
        .clone()
    })
}

impl Game {
    // ---- The place -----------------------------------------------------------------------------------------

    pub(super) fn giant_ensure(&mut self, s: &mut Session, zone: &str) {
        if !is_landing(zone) || s.zone.world.zone(zone).is_some() {
            return;
        }
        if let Some(z) = room() {
            std::rc::Rc::make_mut(&mut s.zone.world)
                .zones
                .insert(z.id.clone(), z);
        }
    }

    /// We enter a zone (before its foes are built).
    pub(super) fn giant_entered(&mut self, s: &mut Session, zone: &str) {
        self.giant_leaves(s);
        let from = (s.zone.zone_id.clone(), s.player.bind().feet());
        let g = &mut s.giant;
        g.view = None;
        g.seen = Seen::default();
        (g.pending, g.turning, g.was, g.greeted) = (None, None, Was::default(), false);
        g.ground = None;
        if !is_landing(zone) {
            return;
        }
        g.ground = s.zone.world.zone(zone).and_then(Ground::of);
        if g.ground.is_none() {
            godot_error!("[giant] the landing lacks something");
        }
        if !from.0.is_empty() && !is_landing(&from.0) && s.zone.world.zone(&from.0).is_some() {
            g.from = Some(from);
        }
    }

    /// Its parts, its ledges and its picture, in the zone that was just built.
    pub(super) fn giant_build(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        let Some(ground) = s.giant.ground else {
            return;
        };
        let level = crate::logic::dusk::foe_level(ZONE);
        let info = crate::nodes::enemy::SpawnInfo {
            level,
            summon_only: true,
            ..Default::default()
        };
        let parts = Part::ALL.map(|p| (p.id(), p.kind()));
        let ravels = (0..gi::RAVELS).map(|n| (EntityId(gi::RAVEL_BASE + n), "ravel"));
        for (id, kind) in parts.into_iter().chain(ravels) {
            if let Some(kind) = crate::nodes::sheet_sprite::enemy_kind_id(kind) {
                let e = Self::giant_foe(root, id, kind, ground.lamp(), info);
                s.enemies.insert(id, e);
            }
        }
        s.giant.view = GiantView::new(root, &ground);
        s.player.bind_mut().spawn = Self::giant_shrine(s);
    }

    fn giant_foe(
        root: &mut Gd<Node2D>,
        id: EntityId,
        kind: u16,
        at: V2,
        info: crate::nodes::enemy::SpawnInfo,
    ) -> Gd<crate::nodes::enemy::EnemyNode> {
        let mut e = crate::nodes::enemy::EnemyNode::new_alloc();
        e.bind_mut().setup(id, kind, at, info);
        root.add_child(&e);
        e
    }

    fn giant_shrine(s: &Session) -> V2 {
        let z = s.zone.zone();
        z.shrine().map_or(z.spawn, |o| o.feet())
    }

    /// We leave the landing, for another zone or for good.
    pub(super) fn giant_leaves(&mut self, s: &mut Session) {
        if !s.giant.here() {
            return;
        }
        self.giant_keeps(s);
        // (Whoever goes away from what they called has had it. What is won is paid where they are next.)
        self.character.giant.had_it(s.giant.seen.s.fight);
        for key in ["fathom_winch_l", "fathom_winch_r"] {
            audio::set_loop(key, "fathom_winch", None, false);
        }
    }

    // ---- What the zone and the world say ---------------------------------------------------------------------

    pub(super) fn giant_on_event(&mut self, s: &mut Session, ev: GameEvent) {
        match ev {
            GameEvent::GiantState(snap) => self.giant_on_state(s, *snap),
            GameEvent::GiantNotice {
                stage,
                secs,
                players,
                slot,
            } => {
                let stage = Stage::from_num(stage);
                s.giant.used(slot, stage);
                self.giant_on_notice(s, stage, secs, players);
            }
            _ => {}
        }
    }

    pub(super) fn giant_on_state(&mut self, s: &mut Session, snap: GiantSnap) {
        if !s.giant.here() {
            return;
        }
        let first = !s.giant.seen.heard();
        s.giant.used(snap.slot, Stage::from_num(snap.stage));
        s.giant.seen.hears(snap);
        let g = &s.giant.seen;
        if first {
            godot_print!(
                "[giant] state {:?} t={:.1} fight={} secs={:.0} flame={} winch={:?}",
                g.stage(),
                g.s.t,
                g.s.fight,
                g.s.secs,
                g.s.flame,
                g.s.winch
            );
        }
        let fight = g.s.fight;
        if fight != s.giant.mine.fight {
            let m = self.character.giant.mine(fight);
            s.giant.mine = Mine { fight, m };
            // (The lanterns are numbered anew.)
            s.giant.brought = None;
        }
    }

    fn giant_on_notice(&mut self, s: &mut Session, stage: Stage, secs: u16, players: u8) {
        let was = s.giant.news.map_or(Stage::Calm, |n| n.stage);
        s.giant.news = stage.busy().then_some(News {
            stage,
            secs: f32::from(secs),
            players,
            age: 0.0,
        });
        if was == stage {
            return;
        }
        godot_print!("[giant] notice {stage:?} secs={secs} players={players}");
        if s.giant.here() || !s.online() {
            return;
        }
        let text = match stage {
            Stage::Coming => format!(
                "Old Fathom is on its way up: at the Lowest Landing in {}. Every shrine leads down",
                mm_ss(f32::from(secs))
            ),
            Stage::Rising => "Old Fathom has hold of the Lowest Landing".to_owned(),
            Stage::LetsGo => "Old Fathom has let go. It looked content".to_owned(),
            _ => return,
        };
        if stage == Stage::Coming {
            Self::giant_horn();
        }
        s.toast(text);
    }

    fn giant_horn() {
        audio::play("fathom_horn");
    }

    /// Far enough in the story to call it.
    pub(super) fn giant_may_call(&self) -> bool {
        self.character.bosses_defeated.contains(GATE_BOSS)
    }

    /// Seconds until it comes, or how long it waits yet, if one can go down for it now.
    fn giant_is_due(&self, s: &Session) -> Option<String> {
        if let Some(n) = s.giant.news.filter(|n| n.age < NEWS) {
            let who = match n.players {
                0 | 1 => String::new(),
                n => format!(", {n} there"),
            };
            return Some(match n.stage {
                Stage::Coming => format!("in {}{who}", mm_ss((n.secs - n.age).max(0.0))),
                Stage::LetsGo | Stage::Goes => return None,
                _ => format!("it is there{who}"),
            });
        }
        match s.giant.when() {
            calls::When::Here(_) => Some("this is its hour".to_owned()),
            calls::When::In(n) if n <= calls::FAR_HORN => Some(format!("in {}", mm_ss(n as f32))),
            calls::When::In(_) => None,
        }
    }

    /// The clock's horns, for whoever is far enough. (Not at the landing: there one sees it.)
    fn giant_clock(&mut self, s: &mut Session, dt: f32) {
        if let Some(n) = &mut s.giant.news {
            n.age += dt;
        }
        s.giant.horn_t -= dt;
        if s.giant.horn_t > 0.0 {
            return;
        }
        s.giant.horn_t = 1.0;
        let (slot, _) = calls::at(super::econ::server_now(), s.giant.every);
        let when = s.giant.when();
        let stage = match when {
            calls::When::Here(_) => 3,
            calls::When::In(n) if n <= calls::NEAR_HORN => 2,
            calls::When::In(n) if n <= calls::FAR_HORN => 1,
            calls::When::In(_) => 0,
        };
        let (told, was) = s.giant.horn;
        let was = if told == slot { was } else { 0 };
        s.giant.horn = (slot, stage);
        // (Who comes in while it waits hears of it once, without the horn.)
        if stage <= was || s.giant.here() || !self.giant_may_call() || s.zone.zone_id.is_empty() {
            return;
        }
        let (text, horn) = match when {
            calls::When::Here(_) => (
                "This is Old Fathom's hour: whoever goes down to the Lowest Landing brings it up. Every shrine leads there".to_owned(),
                was == 2,
            ),
            calls::When::In(n) => (
                format!(
                    "Far below, a horn: Old Fathom comes up in {}",
                    mm_ss(n as f32)
                ),
                true,
            ),
        };
        if horn {
            Self::giant_horn();
        }
        godot_print!("[giant] clock: slot {slot} {when:?}");
        s.toast(text);
    }

    // ---- Asking ----------------------------------------------------------------------------------------------

    pub(super) fn giant_request(&mut self, s: &mut Session, act: Act, arg: u32) {
        let pos = s.player.bind().feet().arr();
        if !matches!(act, Act::Turn | Act::Rest) {
            s.giant.pending = Some((act, arg, RETRY));
        }
        let act = act.num();
        s.send(ClientMsg::Event(GameEvent::GiantAct { act, arg, pos }));
        self.zone_settles(s);
    }

    /// Whether what we asked for has come about, or can't any more.
    fn giant_answered(s: &Session, act: Act, arg: u32) -> bool {
        let g = &s.giant.seen;
        let mine = s.giant.carried_by(s.me()).is_some();
        match act {
            Act::Call => g.stage() != Stage::Calm,
            Act::Ring => g.stage() != Stage::Coming || g.s.t <= gi::fight::RUNG,
            Act::Take => {
                let there = |l: &&coop_protocol::GiantLantern| u32::from(l.id) == arg;
                mine || g
                    .s
                    .lanterns
                    .iter()
                    .find(there)
                    .is_none_or(|l| l.by.is_some())
            }
            Act::Drop | Act::Bring => !mine,
            Act::Turn | Act::Rest => true,
        }
    }

    fn giant_retries(&mut self, s: &mut Session, dt: f32) {
        let Some((act, arg, t)) = &mut s.giant.pending else {
            return;
        };
        *t -= dt;
        let (act, arg, due) = (*act, *arg, *t <= 0.0);
        if Self::giant_answered(s, act, arg) {
            s.giant.pending = None;
            if act == Act::Call {
                self.giant_called(s);
            }
        } else if due {
            self.giant_request(s, act, arg);
        }
    }

    /// Our call has been heard: now it is paid for.
    fn giant_called(&mut self, s: &mut Session) {
        let Some(price) = s.giant.paid.take() else {
            return;
        };
        if s.giant.seen.s.by != Some(s.me()) {
            return s.toast("Somebody was quicker: it is on its way already");
        }
        let now = super::econ::server_now();
        self.character.coins = self.character.coins.saturating_sub(price);
        self.character.giant.called(now, s.giant.seen.s.fight);
        self.save_character_now();
        godot_print!("[giant] called for {price} coins");
        s.toast(if price > 0 {
            format!("A light goes down the line. (-{price} coins)")
        } else {
            "A light goes down the line".to_owned()
        });
    }

    pub(super) fn giant_menu_pick(&mut self, s: &mut Session, pick: Pick) {
        match pick {
            Pick::Down => {
                audio::play(crate::logic::audio::ev::WAYPOINT_TRAVEL);
                godot_print!("[giant] down the Low Line");
                self.start_travel(s, ZONE, Arrival::Spawn);
            }
            // (The menu was open for a while.)
            Pick::Call if s.giant.stage() != Stage::Calm => {
                s.toast("It is on its way already");
            }
            Pick::Call => {
                let price = (self.character.giant).call_costs(super::econ::server_now());
                if self.character.coins < price {
                    audio::play(crate::logic::audio::ev::UI_LOCKED);
                    return s.toast(format!("A light for so long a line costs {price} coins"));
                }
                s.giant.paid = Some(price);
                self.giant_request(s, Act::Call, 0);
            }
            Pick::Ring => {
                audio::play_at(crate::logic::audio::ev::TRIAL_BELL, s.player.bind().feet());
                self.giant_request(s, Act::Ring, 0);
            }
            Pick::Leave => self.giant_go_up(s),
        }
    }

    pub(super) fn giant_go_up(&mut self, s: &mut Session) {
        if s.giant.carried_by(s.me()).is_some() {
            self.giant_request(s, Act::Drop, 0);
        }
        let (zone, at) = match s.giant.from.clone() {
            Some((z, p)) => (z, Arrival::Pos(p)),
            None => {
                let line = s.zone.world.zone(TOP).and_then(|z| spot(z, "low_line"));
                let at = line.map_or(Arrival::Spawn, |p| Arrival::Pos(p - V2::new(20.0, 0.0)));
                (TOP.to_owned(), at)
            }
        };
        godot_print!("[giant] up again to {zone}");
        self.start_travel(s, &zone, at);
    }

    /// The line at every shrine and waypoint while it is on its way.
    pub(super) fn giant_way_down(&self, s: &Session) -> Option<(String, MenuOpt)> {
        if s.giant.here() {
            return Some((
                "Up again, where you came from".to_owned(),
                MenuOpt::Giant(Pick::Leave),
            ));
        }
        let due = self.giant_is_due(s).filter(|_| self.giant_may_go(s))?;
        Some((
            format!("Down to Old Fathom ({due})"),
            MenuOpt::Giant(Pick::Down),
        ))
    }

    /// Whoever is far enough, or has a friend down there.
    fn giant_may_go(&self, s: &Session) -> bool {
        self.giant_may_call() || s.zone.party.values().any(|m| is_landing(&m.zone))
    }

    /// The Low Line (Riggers' Rest).
    fn giant_line_menu(&mut self, s: &mut Session) {
        let opts = if self.giant_may_go(s) {
            let due = (self.giant_is_due(s)).unwrap_or_else(|| self.giant_next(s));
            vec![
                (
                    "Down to the Lowest Landing".to_owned(),
                    MenuOpt::Giant(Pick::Down),
                ),
                (format!("Old Fathom: {due}"), MenuOpt::Info),
            ]
        } else {
            vec![
                (
                    "Edda has locked the winch. (Level the Great Balance first,".to_owned(),
                    MenuOpt::Info,
                ),
                (
                    "or follow a friend who is down there.)".to_owned(),
                    MenuOpt::Info,
                ),
            ]
        };
        self.show_list_menu(s, "The Low Line", opts, 0);
    }

    /// When it comes by itself.
    fn giant_next(&self, s: &Session) -> String {
        match s.giant.when() {
            calls::When::Here(_) => "this is its hour".to_owned(),
            calls::When::In(n) if n >= 3600 => {
                format!("comes by itself in {} h {:02} min", n / 3600, n % 3600 / 60)
            }
            calls::When::In(n) => format!("comes by itself in {} min", n / 60 + 1),
        }
    }

    /// The bell at the landing.
    fn giant_bell_menu(&mut self, s: &mut Session) {
        let here = s.remotes.len() + 1;
        let mut opts = Vec::new();
        match s.giant.stage() {
            Stage::Calm => {
                if self.giant_may_call() {
                    let price = (self.character.giant).call_costs(super::econ::server_now());
                    let price = match price {
                        0 => "free: it hasn't gone far".to_owned(),
                        n => format!("{n} coins, for all of you"),
                    };
                    opts.push((
                        format!("Send a light down the line ({price})"),
                        MenuOpt::Giant(Pick::Call),
                    ));
                } else {
                    opts.push((
                        "Only who has levelled the Great Balance can call it".to_owned(),
                        MenuOpt::Info,
                    ));
                }
                opts.push((format!("Old Fathom {}", self.giant_next(s)), MenuOpt::Info));
            }
            Stage::Coming => {
                opts.push((
                    format!("Ring: everybody is here ({here}), it may come"),
                    MenuOpt::Giant(Pick::Ring),
                ));
                opts.push((
                    format!("Else it is here in {}", mm_ss(s.giant.seen.s.t)),
                    MenuOpt::Info,
                ));
            }
            _ => opts.push(("It is busy with something else".to_owned(), MenuOpt::Info)),
        }
        opts.push((
            "Up again, where you came from".to_owned(),
            MenuOpt::Giant(Pick::Leave),
        ));
        self.show_list_menu(s, "The Lowest Landing", opts, 0);
    }

    // ---- Using things ----------------------------------------------------------------------------------------

    /// What of the landing Up can be for (and the Low Line's upper end).
    pub(super) fn giant_candidates(&self, s: &Session, feet: V2, out: &mut Vec<Candidate>) {
        let one = |n: usize, at: V2, reach: f32| Candidate::new(Source::Giant, n, at, reach);
        let Some(g) = &s.giant.ground else {
            if s.zone.zone_id == TOP
                && let Some(p) = spot(s.zone.zone(), "low_line")
            {
                out.push(one(LINE, p, 26.0));
            }
            return;
        };
        out.push(one(BELL, g.bell, 24.0));
        if s.giant.carried_by(s.me()).is_some() {
            out.push(one(CARRIED, feet, 90.0).vertical(80.0, 80.0));
            return;
        }
        let snap = &s.giant.seen.s;
        for l in snap.lanterns.iter().filter(|l| l.by.is_none()) {
            let at = V2::from_arr(l.at);
            out.push(one(LANTERN + usize::from(l.id), at, TAKE_REACH));
        }
        for side in 0..2 {
            if s.giant.stage() == Stage::Haul && snap.winch[side] < 100 {
                out.push(one(WINCH + side, g.winches[side], WINCH_REACH));
            }
        }
    }

    fn giant_interact(&mut self, s: &mut Session) {
        let Some(n) = s.interact.of(Source::Giant) else {
            return;
        };
        s.zone.prompt = Some(match n {
            BELL => "Up: ring the bell",
            LINE => "Up: take the Low Line down",
            CARRIED => "Up: set the light down",
            _ if n >= LANTERN => "Up: carry it to the Low Lamp (no fighting meanwhile)",
            _ if s.giant.turning.is_some() => "Turning. Move to let go",
            _ => "Up: turn the winch",
        });
        if !s.interact.pressed_on(Source::Giant, n) {
            return;
        }
        match n {
            BELL => self.giant_bell_menu(s),
            LINE => self.giant_line_menu(s),
            // (Not while it is being handed over.)
            CARRIED if matches!(s.giant.pending, Some((Act::Bring, ..))) => {}
            CARRIED => self.giant_request(s, Act::Drop, 0),
            _ if n >= LANTERN => self.giant_request(s, Act::Take, (n - LANTERN) as u32),
            _ => self.giant_turns(s, Some(n - WINCH)),
        }
    }

    /// Takes hold of a winch, or lets go of it.
    pub(super) fn giant_turns(&mut self, s: &mut Session, side: Option<usize>) {
        if s.giant.turning == side {
            return;
        }
        s.giant.turning = side;
        s.giant.turn_t = RETRY;
        match side {
            Some(n) => {
                Self::cosmetic_craft_pose(s);
                self.giant_request(s, Act::Turn, n as u32);
            }
            None => {
                s.player.bind_mut().set_pose(None, None);
                self.giant_request(s, Act::Rest, 0);
            }
        }
    }

    /// The bearer strikes nobody; whoever turns a winch stands there until they want something else.
    pub(super) fn giant_input(&mut self, s: &mut Session, mut input: MoveInput) -> MoveInput {
        if !s.giant.here() {
            return input;
        }
        if s.giant.turning.is_some() {
            let wants = input.x.abs() > 0.3
                || input.jump_pressed
                || input.dash_pressed
                || input.attack_pressed;
            if wants {
                self.giant_turns(s, None);
            } else {
                return MoveInput::default();
            }
        }
        if s.giant.carried_by(s.me()).is_some() {
            input.attack_pressed = false;
            input.attack_held = false;
            input.aim = false;
            input.stick = None;
            input.dash_pressed = false;
        }
        input
    }

    /// Hands full.
    pub(super) fn giant_hands_full(s: &Session) -> bool {
        s.giant.here() && (s.giant.turning.is_some() || s.giant.carried_by(s.me()).is_some())
    }

    fn giant_work(&mut self, s: &mut Session, dt: f32) {
        let stands = s.player.bind().alive() && s.combat.vitals.is_alive();
        if let (Some(side), Some(g)) = (s.giant.turning, s.giant.ground) {
            let near = (s.player.bind().feet() - g.winches[side]).length() < WINCH_REACH + 12.0;
            let goes = s.giant.stage() == Stage::Haul && s.giant.seen.s.winch[side] < 100;
            // (A blow alone doesn't get anybody off it. One that throws them out of reach does.)
            if !stands || !near || !goes {
                self.giant_turns(s, None);
            } else {
                s.giant.mine.m.turned += dt;
                s.giant.turn_t -= dt;
                if s.giant.turn_t <= 0.0 {
                    s.giant.turn_t = RETRY;
                    self.giant_request(s, Act::Turn, side as u32);
                }
            }
        }
        // At the Low Lamp a light is handed over without another press.
        if let Some(g) = s.giant.ground
            && s.giant.carried_by(s.me()).is_some()
            && s.giant.fights()
            && stands
            && !matches!(s.giant.pending, Some((Act::Bring, ..)))
        {
            let d = s.player.bind().feet() - g.lamp();
            if d.x.abs() < LAMP_REACH && d.y.abs() < 40.0 {
                self.giant_request(s, Act::Bring, 0);
                let id = s.giant.carried_by(s.me());
                if id != std::mem::replace(&mut s.giant.brought, id) {
                    s.giant.mine.m.carried += 1;
                    crate::logic::giant::lantern_brought();
                }
            }
        }
    }

    // ---- What it does to us ----------------------------------------------------------------------------------

    /// A blow of its on our player, by the level of the fight.
    fn giant_hits(&mut self, s: &mut Session, how: Blow, by: Part, from_x: f32) -> bool {
        let Some(e) = s.enemies.get(&by.id()) else {
            return false;
        };
        let raw = e.bind().projectile_damage(how.damage());
        s.combat.hurt_cause = how.name();
        self.combat_damage_player_knock(s, raw, from_x, Some(by.id()), how.knock())
    }

    fn giant_strikes(&mut self, s: &mut Session, g: &Ground, dt: f32) {
        let feet = s.player.bind().feet();
        let up = s.player.bind().alive() && s.combat.vitals.is_alive();
        for side in 0..2 {
            let h = s.giant.seen.s.hands[side];
            let Some(k) = pose::strike(g, side, &h, dt) else {
                continue;
            };
            if k.how == Blow::Slap && std::mem::replace(&mut s.giant.waved[side], h.no) != h.no {
                self.giant_lands(s, g, side, h.to);
            }
            if k.how == Blow::Finger
                && std::mem::replace(&mut s.giant.tapped[side], (h.no, k.nth)) != (h.no, k.nth)
            {
                audio::play_at("fathom_drum", k.area.center());
            }
            let id = (h.no, k.nth);
            if !up || s.giant.met[side] == id || !s.player.bind().hurtbox().intersects(&k.area) {
                continue;
            }
            let from = match k.how {
                Blow::Sweep => h.from,
                _ => k.area.center().x,
            };
            // (Dodged with a dash it still counts as met only once it has passed: the area moves on.)
            if self.giant_hits(s, k.how, Part::knot(side), from) {
                s.giant.met[side] = id;
            }
        }
        let head = s.giant.seen.s.head;
        // Its hum: two rings each way along the floor.
        if Looks::from_num(head.does) == Looks::Hum {
            for at in [0.05, 0.85] {
                if head.t >= at && head.t - dt < at {
                    Self::giant_rings(s, V2::new(g.mid, g.floor), 40.0, Part::Line);
                }
            }
        }
        let id = (head.no, 0);
        if up
            && Looks::from_num(head.does) == Looks::Shake
            && s.giant.met[2] != id
            && pose::shaken(&s.giant.seen.s, g, feet)
        {
            s.giant.met[2] = id;
            self.giant_hits(s, Blow::Shake, Part::Line, g.mid);
        }
    }

    /// A hand comes down on the landing: dust, and a low wave both ways.
    fn giant_lands(&mut self, s: &mut Session, g: &Ground, side: usize, x: f32) {
        let at = V2::new(x, g.floor);
        audio::play_at("fathom_slap", at);
        let near = 1.0 - ((s.player.bind().feet() - at).length() / 700.0).min(1.0);
        s.combat.camera.bind_mut().add_trauma(0.15 + 0.4 * near);
        {
            let mut fx = s.combat.fx.bind_mut();
            for dx in [-56.0, 0.0, 56.0] {
                let facing = if dx < 0.0 { -1 } else { 1 };
                fx.dust(at + V2::new(dx, 0.0), crate::nodes::fx::Dust::Land, facing);
            }
        }
        Self::giant_rings(s, at, pose::HAND_HALF + 6.0, Part::knot(side));
    }

    /// A low wave each way from `at`, `out` px from it. (Every game has its own: it meets nobody but its own player.)
    fn giant_rings(s: &mut Session, at: V2, out: f32, by: Part) {
        let kind = crate::logic::enemy_ai::projectile_id("fathom_wave");
        let owner = by.id();
        let base = crate::logic::enemy_ai::projectile_def(kind).map_or(0, |d| d.damage);
        let damage = (s.enemies.get(&owner)).map_or(base, |e| e.bind().projectile_damage(base));
        for way in [-1.0, 1.0] {
            s.giant.shots = s.giant.shots.wrapping_add(1);
            let key = (OWN_SHOTS, s.giant.shots);
            let from = at + V2::new(way * out, -6.0);
            let vel = V2::new(way * WAVE, 0.0);
            s.enc
                .shots
                .spawn(key, owner, kind, from, vel, 0.0, damage, &s.level);
        }
    }

    /// Its parts stand where the pose has them.
    fn giant_parts(s: &mut Session, g: &Ground) {
        let snap = &s.giant.seen.s;
        // (One that is drawn tight for a moment is to be seen, but not to be had.)
        let all = GiantSnap {
            shut: 0,
            ..snap.clone()
        };
        for p in Part::ALL {
            if let Some(e) = s.enemies.get_mut(&p.id()) {
                let open = pose::part(snap, g, p).is_some();
                // (They are drawn for its right side.)
                let left = matches!(p, Part::SnagLeft | Part::KnotLeft);
                let facing = if left { -1 } else { 1 };
                e.bind_mut().put(pose::part(&all, g, p), open, facing);
            }
        }
    }

    /// Everybody down here gets up again soon: at the landing's shrine, and without a loss.
    pub(super) fn giant_life(&mut self, s: &mut Session, dt: f32) -> bool {
        if !s.giant.here() || s.combat.vitals.is_alive() {
            s.giant.down_t = 0.0;
            return false;
        }
        s.giant.down_t += dt;
        if s.giant.down_t < UP_AGAIN {
            return true;
        }
        s.giant.down_t = 0.0;
        s.player.bind_mut().spawn = Self::giant_shrine(s);
        s.gets_up();
        s.player.bind_mut().respawn_at_spawn();
        let feet = s.player.bind().feet();
        s.combat.camera.bind_mut().snap(feet);
        s.combat.fx.bind_mut().sparkle(feet);
        audio::play(crate::logic::audio::ev::HEAL);
        godot_print!("[giant] up again at the shrine");
        true
    }

    // ---- What we did, and the end ------------------------------------------------------------------------------

    /// A blow of ours on something of its.
    pub(super) fn giant_struck(
        &mut self,
        s: &mut Session,
        id: EntityId,
        dmg: i32,
        max: i32,
        killed: bool,
    ) {
        if !s.giant.here() {
            return;
        }
        if let Some(p) = Part::of(id) {
            // (Of the whole hold but the winches, how much of one player's part.)
            let crew = f32::from(s.giant.seen.s.crew.max(10)) / 10.0;
            let all = 100.0 - 2.0 * gi::WINCH_SHARE;
            s.giant.mine.m.blows += dmg.max(0) as f32 / max.max(1) as f32 * p.share() / all * crew;
        } else if killed && gi::is_ravel(id) {
            s.giant.mine.m.guarded += 1;
        }
    }

    pub(super) fn giant_got_up(s: &mut Session) {
        if s.giant.fights() {
            s.giant.mine.m.raised += 1;
        }
    }

    fn giant_keeps(&mut self, s: &mut Session) {
        let mine = s.giant.mine;
        if mine.fight != 0 && s.giant.settled != mine.fight && mine.m.present > 0.0 {
            self.character.giant.keep(mine.fight, mine.m);
        }
    }

    /// The fight is over. It is noted at once, so that nothing that happens to the game takes the pay away.
    fn giant_ends(&mut self, s: &mut Session, won: bool) {
        let (mine, was) = (s.giant.mine, s.giant.was);
        if mine.fight == 0 || s.giant.settled == mine.fight {
            return;
        }
        s.giant.settled = mine.fight;
        let o = crate::logic::giant::Outcome {
            won,
            secs: was.secs,
            hold: was.hold,
            // (Whoever was brought along by friends is paid as somebody a little further than they are.)
            level: crate::logic::dusk::foe_level(ZONE).min(self.character.combat_level() + ALONG),
            dusk: crate::logic::dusk::now(),
        };
        let save = &mut self.character.giant;
        save.had_it(mine.fight);
        if !save.is_settled(mine.fight) {
            save.keep(mine.fight, mine.m);
            save.won = Some((mine.fight, o));
        }
        if !won {
            save.lost(super::econ::server_now());
        }
        self.save_character_now();
    }

    /// What is noted is paid: at the landing once it has put its gift down, or wherever we are if we didn't wait for that.
    fn giant_settles(&mut self, s: &mut Session) {
        let Some((fight, o)) = self.character.giant.won.take() else {
            return;
        };
        let (won, was) = (o.won, o);
        s.giant.ends += 1;
        let m = self.character.giant.mine(fight);
        let day = super::econ::now_day();
        let pay = self.character.giant.settle(fight, &o, &m, day);
        let mut lines = vec![(
            if won {
                "Old Fathom has let go".to_owned()
            } else {
                "Old Fathom goes down again".to_owned()
            },
            theme::COL_ACCENT,
        )];
        lines.push((
            if won {
                format!("It held on for {}", mm_ss(was.secs))
            } else {
                format!(
                    "{} % of its hold was left. A call within a quarter of an hour is free",
                    (was.hold * 100.0).ceil()
                )
            },
            theme::text(),
        ));
        godot_print!(
            "[giant] settled fight={} won={won} secs={:.0} hold={:.2} present={:.0} blows={:.2} turned={:.0} \
             carried={} guarded={} raised={} paid={}",
            fight,
            was.secs,
            was.hold,
            m.present,
            m.blows,
            m.turned,
            m.carried,
            m.guarded,
            m.raised,
            pay.is_some()
        );
        if let Some(pay) = pay {
            let at = s.player.bind().feet();
            let given = self.giant_pays(s, &pay, at);
            lines.extend(given.into_iter().map(|l| (l, theme::text())));
        }
        self.save_character_now();
        if won {
            audio::play_untold(crate::logic::audio::ev::EVENT_FANFARE, None);
            captions::always("fanfare: Old Fathom is content", None, Rank::Main);
        }
        Self::trials_results_show(s, &lines);
    }

    // ---- The tick --------------------------------------------------------------------------------------------

    pub(super) fn giant_tick(&mut self, s: &mut Session, dt: f32) {
        self.giant_clock(s, dt);
        self.giant_interact(s);
        self.giant_bot(s, dt);
        let Some(g) = s.giant.ground else {
            self.giant_elsewhere(s, dt);
            return;
        };
        if s.zone.awaiting_welcome || !s.giant.seen.heard() {
            Self::giant_parts(s, &g);
            return;
        }
        s.giant.seen.runs(dt);
        self.giant_retries(s, dt);
        self.giant_news(s, &g);
        if s.giant.fights() {
            s.giant.mine.m.present += dt;
            s.giant.keep_t += dt;
            if s.giant.keep_t > 10.0 {
                s.giant.keep_t = 0.0;
                self.giant_keeps(s);
            }
        }
        self.giant_work(s, dt);
        Self::giant_parts(s, &g);
        self.giant_strikes(s, &g, dt);
        self.giant_look(s, &g, dt);
        Self::giant_rattles(s, &g);
        self.giant_tracker(s);
    }

    /// Not at the landing: what is owed from there. (A game that was closed or crashed in the middle comes here, too.)
    fn giant_elsewhere(&mut self, s: &mut Session, dt: f32) {
        let calm = !s.zone.fade_active() && !s.zone.awaiting_welcome && s.player.bind().alive();
        s.giant.away_t = if calm { s.giant.away_t + dt } else { 0.0 };
        if s.giant.away_t < 1.5 {
            return;
        }
        if let Some(fight) = self.character.giant.paid_for {
            // (Nobody left it, and nobody saw its end.)
            self.character.giant.broke_off(fight);
            self.save_character_soon();
        }
        self.giant_settles(s);
    }

    /// The rattle of the winches that are turned.
    fn giant_rattles(s: &Session, g: &Ground) {
        for side in 0..2 {
            let on = s.giant.stage() == Stage::Haul && s.giant.seen.s.turning[side] > 0;
            let at = on.then_some(g.winches[side]);
            audio::set_loop(
                ["fathom_winch_l", "fathom_winch_r"][side],
                "fathom_winch",
                at,
                false,
            );
        }
    }

    /// What of it is left, by what the parts on this screen have.
    pub(super) fn giant_hold(s: &Session) -> f32 {
        gi::hold(&s.giant.seen.s, |p| {
            let e = s.enemies.get(&p.id()).map(|e| e.bind());
            e.map_or(0.0, |e| e.bar_hp() as f32 / e.max_hp().max(1) as f32)
        })
    }

    /// The bar of its hold, in the place of a boss's life.
    pub(super) fn giant_bar(&mut self, s: &mut Session, dt: f32) -> bool {
        if !s.giant.here() {
            return false;
        }
        let stage = s.giant.stage();
        let active = stage == Stage::Rising || stage.fights();
        if active != s.enc.boss_active {
            s.enc.boss_active = active;
            use crate::logic::audio::Track;
            audio::music(Some(if active {
                Track::Fathom
            } else {
                Track::Explore
            }));
        }
        let bar = stage.fights().then(|| {
            let left = (Self::giant_hold(s) * 1000.0).ceil() as i32;
            (NAME, left, 1000, stage.num() - Stage::Rising.num(), 3)
        });
        s.enc.hud.set(bar, dt);
        true
    }

    /// What is new since the last frame: words, sounds, the end.
    fn giant_news(&mut self, s: &mut Session, g: &Ground) {
        let now = &s.giant.seen.s;
        let stage = Stage::from_num(now.stage);
        let hold = Self::giant_hold(s);
        let new = Was {
            stage,
            moves: [now.hands[0].no, now.hands[1].no, now.head.no],
            fed: now.fed,
            flare: now.flare > 0,
            winch: now.winch,
            pull: pose::pull_warns(now).map(|side| usize::from(side > 0.0)),
            low: stage.fights() && now.flame <= 25,
            fight: now.fight,
            hold: if stage.fights() {
                hold
            } else {
                s.giant.was.hold
            },
            secs: if stage.fights() {
                now.secs
            } else {
                s.giant.was.secs
            },
        };
        let hands = now.hands.map(|h| (Does::from_num(h.does), h.to));
        let head = Looks::from_num(now.head.does);
        let was = std::mem::replace(&mut s.giant.was, new);
        let first = !std::mem::replace(&mut s.giant.greeted, true);
        if new.stage != was.stage || first {
            self.giant_turned(s, was, new, first);
        }
        if first {
            return;
        }
        let eyes = V2::new(g.mid, g.floor - pose::chin(&s.giant.seen.s) - pose::EYES);
        for side in 0..2 {
            if new.moves[side] == was.moves[side] {
                continue;
            }
            let (does, x) = hands[side];
            let at = V2::new(x, g.floor - 20.0);
            let sound = match does {
                Does::Rise | Does::Reach => "fathom_reach",
                Does::Grip if was.stage == Stage::Rising => "fathom_grip",
                Does::Lift => "fathom_lift",
                Does::Draw => "fathom_draw",
                Does::Sweep => "fathom_sweep",
                Does::Tap => "fathom_tap",
                Does::Cock => "fathom_cock",
                Does::Flick => "fathom_flick",
                Does::Flinch => "fathom_winding",
                Does::Cover => "fathom_cover",
                Does::Give => "fathom_gives",
                _ => continue,
            };
            audio::play_at(sound, at);
        }
        if new.moves[2] != was.moves[2] {
            let sound = match head {
                Looks::Breath => "fathom_breath",
                Looks::Sigh => "fathom_sigh",
                Looks::Swell => "fathom_swell",
                Looks::Hum => "fathom_hum",
                Looks::Tremble => "fathom_tremble",
                Looks::Shake => "fathom_shake",
                Looks::Shed => "fathom_shed",
                Looks::Calm | Looks::Dazzled => "",
            };
            if !sound.is_empty() {
                audio::play_at(sound, eyes);
            }
        }
        if new.flare && !was.flare {
            audio::play_at("fathom_flare", g.lamp());
            s.toast("The Low Lamp flares: it is dazzled. Everything of it lies open");
        } else if new.fed > was.fed {
            audio::play_at(crate::logic::audio::ev::TRIAL_LANTERN, g.lamp());
        }
        if let Some(side) = new.pull.filter(|_| was.pull.is_none()) {
            audio::play_at("fathom_haul", g.winches[side]);
        }
        if new.low && !was.low {
            audio::play_at("fathom_lamp_low", g.lamp());
            s.toast("The Low Lamp burns low: bring it a light");
        }
        for side in 0..2 {
            if new.winch[side] >= 100 && was.winch[side] < 100 && stage == Stage::Haul {
                audio::play_at("fathom_winch_home", g.winches[side]);
                let which = ["left", "right"][side];
                s.toast(format!("The {which} winch is home"));
            }
        }
    }

    /// Another part of the fight begins, or it is over.
    fn giant_turned(&mut self, s: &mut Session, was: Was, new: Was, first: bool) {
        godot_print!(
            "[giant] {:?} -> {:?} fight={} secs={:.0} hold={:.2} crew={} by={}",
            was.stage,
            new.stage,
            new.fight,
            new.secs,
            new.hold,
            s.giant.seen.s.crew,
            s.zone_by()
        );
        let lost = new.stage == Stage::Calm || new.fight != was.fight;
        if lost && (was.stage.fights() || matches!(was.stage, Stage::Coming | Stage::Rising)) {
            // (Neither content nor gone: the zone lost it. Whoever paid has their next call free, by the credit.)
            if was.stage.fights() {
                s.toast("The line went slack, and Old Fathom with it. Nobody's fault");
            }
            if self.character.giant.broke_off(was.fight) {
                s.toast("Your next call is free");
                self.save_character_soon();
            }
            if new.stage == Stage::Calm {
                return;
            }
        }
        let banner = match new.stage {
            Stage::Rising => "OLD FATHOM",
            Stage::Hands => "HANDS ON THE EDGE",
            Stage::Haul => "THE HAUL",
            Stage::Over => "ARM OVER ARM",
            Stage::LetsGo => "IT LETS GO",
            Stage::Goes if s.giant.seen.s.flame == 0 => "THE LAMP IS OUT",
            Stage::Goes => "IT GOES DOWN AGAIN",
            Stage::Calm | Stage::Coming => "",
        };
        if !banner.is_empty() && !(first && new.stage.fights()) {
            s.enc.hud.banner(banner, 3.0);
        }
        match new.stage {
            Stage::Rising => audio::play("fathom_rise"),
            Stage::LetsGo => audio::play("fathom_content"),
            Stage::Goes => audio::play("fathom_goes"),
            _ => {}
        }
        if new.stage == Stage::Coming && !first {
            Self::giant_horn();
        }
        if new.stage == Stage::LetsGo && s.giant.mine.m.present > 0.0 {
            self.giant_ends(s, true);
        }
        if new.stage == Stage::Goes && was.stage.fights() {
            self.giant_ends(s, false);
            self.giant_settles(s);
        }
    }

    /// Its picture, its ledges, and the pay when it has put its gift down.
    fn giant_look(&mut self, s: &mut Session, g: &Ground, dt: f32) {
        let snap = &s.giant.seen.s;
        // (If the zone has lost it before that: at once.)
        if snap.stage != Stage::LetsGo.num() || snap.t > 6.4 {
            self.giant_settles(s);
        }
        // Who carries what: seen where they are here, not where the zone had them.
        let me = s.me();
        let bearers: Vec<(u8, V2)> = (s.giant.seen.s.lanterns.iter())
            .filter_map(|l| {
                let by = l.by?;
                let at = if by == me {
                    s.player.bind().feet()
                } else {
                    s.remotes.get(&by)?.bind().feet()
                };
                Some((l.id, at))
            })
            .collect();
        let feet = s.player.bind().feet();
        let view = s.combat.camera.get_screen_center_position();
        let left = Left(Part::ALL.map(|p| {
            let e = s.enemies.get(&p.id()).map(|e| e.bind());
            e.map_or(0.0, |e| e.bar_hp() as f32 / e.max_hp().max(1) as f32)
        }));
        if let Some(v) = &mut s.giant.view {
            v.show(&s.giant.seen.s, g, &left, &bearers, feet, view, dt);
        }
    }

    fn giant_tracker(&mut self, s: &mut Session) {
        let snap = &s.giant.seen.s;
        let here = s.remotes.len() + 1;
        let left = |p: Part| {
            let e = s.enemies.get(&p.id());
            e.is_some_and(|e| e.bind().alive())
        };
        let count = |ps: [Part; 2]| ps.into_iter().filter(|p| left(*p)).count();
        let stage = Stage::from_num(snap.stage);
        let mine = if s.giant.carried_by(s.me()).is_some() {
            Some("You carry a light: to the Low Lamp".to_owned())
        } else if snap.flare > 0 {
            Some("Dazzled: strike whatever holds!".to_owned())
        } else {
            None
        };
        let flame = format!(
            "Low Lamp {} %   lights {}/{}",
            snap.flame, snap.fed, snap.need
        );
        let bar = Some(f32::from(snap.flame) / 100.0);
        let title = |s: &str| format!("{s}  {}", mm_ss(snap.secs));
        let view = match stage {
            Stage::Calm => (
                "The Lowest Landing".to_owned(),
                format!("Old Fathom {}", self.giant_next(s)),
                None,
                "The bell calls it".to_owned(),
            ),
            Stage::Coming => (
                "Old Fathom is on its way".to_owned(),
                format!("Here in {}", mm_ss(snap.t.ceil())),
                None,
                format!("{here} here. Ring the bell once you are all"),
            ),
            Stage::Rising => (
                NAME.to_owned(),
                "It takes hold".to_owned(),
                None,
                String::new(),
            ),
            Stage::Hands => {
                let (knots, snags) = (
                    count([Part::KnotLeft, Part::KnotRight]),
                    count([Part::SnagLeft, Part::SnagRight]),
                );
                let todo = format!("Undo what holds: knots {knots}, snags {snags}");
                (title("Hands on the edge"), flame, bar, mine.unwrap_or(todo))
            }
            Stage::Haul => {
                let w = snap.winch;
                let snags = count([Part::SnagLeft, Part::SnagRight]);
                let todo = format!("Winches {} % and {} %, snags {snags}", w[0], w[1]);
                (title("The haul"), flame, bar, mine.unwrap_or(todo))
            }
            Stage::Over => {
                let reach = snap
                    .hands
                    .iter()
                    .any(|h| matches!(Does::from_num(h.does), Does::Reach | Does::Cover));
                let todo = match (reach, left(Part::Keeping), left(Part::Line)) {
                    (true, ..) => "A hand at the lamp: strike it away!",
                    (_, true, true) => "Undo the Keeping and the old line",
                    (_, true, _) => "The Keeping, under its chin",
                    _ => "The old line, up on its brow",
                };
                (
                    title("Arm over arm"),
                    flame,
                    bar,
                    mine.unwrap_or(todo.to_owned()),
                )
            }
            Stage::LetsGo => (
                NAME.to_owned(),
                "It lets go".to_owned(),
                None,
                if snap.t > 11.0 {
                    "Far down, it waves".to_owned()
                } else {
                    String::new()
                },
            ),
            Stage::Goes => (NAME.to_owned(), "It goes".to_owned(), None, String::new()),
        };
        self.trials_draw_tracker(s, Some(view));
    }

    /// Lights of its, of the lamp and of the lanterns.
    pub(super) fn giant_lights(s: &Session) -> Vec<crate::nodes::lighting::Source> {
        match (&s.giant.view, &s.giant.ground) {
            (Some(v), Some(g)) => v.lights(&s.giant.seen.s, g),
            _ => Vec::new(),
        }
    }

    /// We wave while it does.
    pub(super) fn giant_waves(&mut self, s: &mut Session) {
        let waves = Does::from_num(s.giant.seen.s.hands[1].does) == Does::Wave;
        if s.giant.stage() == Stage::LetsGo
            && waves
            && !std::mem::replace(&mut s.giant.results, true)
        {
            godot_print!("[giant] it waved, and so did we");
            crate::logic::giant::waved_back();
        }
    }
}

/// Where the prop `name` of a zone stands.
pub(super) fn spot(z: &ZoneDef, name: &str) -> Option<V2> {
    let is = |k: &ObjKind| matches!(k, ObjKind::Prop(p) if p == name);
    z.objects.iter().find(|o| is(&o.kind)).map(|o| o.feet())
}
