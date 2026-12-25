//! The zone as our game has it: told by the server, or by a simulation of our own when there is none (alone,
//! and going on after a lost connection). The game reacts to what it is told in one place whichever it is:
//! [`Game::handle_event`] for events, [`Game::zone_states`] for foes.
//!
//! Alone the simulation is moved on with the game's own tick, so the pause and the speed of the game are its
//! own too. It hears of everything the server would ([`Session::send`]), and what it answers to a hit of ours
//! is dealt with before anything else happens.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use coop_protocol::{
    ClientMsg, EntityId, EntityState, EventSnap, GameEvent, Hit, PlayerId, PlayerState, TrialSnap,
    Visitor, state_flags,
};
use coop_sim::content::Content;
use coop_sim::zone_sim::{Clock, From, Hooks, Kept, Out, Setup, ZoneSim};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::defs::draw_elite_seed;
use crate::logic::math::V2;
use crate::logic::named::Power;
use crate::logic::quests::quests;
use crate::logic::world_events as we;
use crate::nodes::enemy::{EnemyNode, Told};
use crate::nodes::prefs;

/// How we visit the zone is looked at this often (s).
const LOOK_EVERY: f32 = 0.25;

/// A zone we have left, alone.
struct Left {
    kept: Kept,
    /// A run in it, which waits.
    trial: Option<TrialSnap>,
    at: f32,
}

#[derive(Default)]
pub(super) struct Local {
    /// (Told of things by whoever has the session, also where it only looks at it.)
    sim: RefCell<Option<ZoneSim>>,
    content: Option<Arc<Content>>,
    /// The test hooks among the flags the game was started with.
    hooks: Option<Hooks>,
    /// Zones we were in this session.
    left: BTreeMap<String, Left>,
    /// How we visit the zone, as it was last told.
    pub(super) visitor: Visitor,
    look_t: f32,
    /// What the zone says is being dealt with. (What that leads to waits its turn.)
    settling: bool,
    pub(super) watch: Watch,
}

/// `--interp-log`: how evenly the zone's foes come to the screen.
#[derive(Default)]
pub(super) struct Watch {
    /// The last word of any foe, and the longest we waited for one (s).
    heard: Option<f64>,
    gap: f64,
    /// Where the living of `zone` stood a frame ago.
    zone: String,
    feet: BTreeMap<u32, V2>,
}

/// Nothing alive runs or is thrown this fast (px/s): it was set down somewhere else.
const JUMP: f32 = 1500.0;

impl Watch {
    fn hears(&mut self, now: f64) {
        self.gap = self.heard.map_or(0.0, |t| self.gap.max(now - t));
        self.heard = Some(now);
    }

    /// A frame later. Every jump is logged.
    pub(super) fn frame(&mut self, zone: &str, foes: &BTreeMap<EntityId, Gd<EnemyNode>>, dt: f32) {
        if self.zone != zone {
            *self = Self {
                zone: zone.to_owned(),
                ..Self::default()
            };
        }
        let alive = foes.iter().filter(|(_, e)| e.bind().stands());
        let feet: BTreeMap<u32, V2> = alive.map(|(id, e)| (id.0, e.bind().feet())).collect();
        for (id, to) in &feet {
            let Some(from) = self.feet.get(id) else {
                continue;
            };
            let far = (*to - *from).length();
            if far > JUMP * dt + 8.0 {
                godot_print!("[foes] e={id} jumped {far:.0} px in {dt:.3} s");
            }
        }
        self.feet = feet;
    }

    /// The longest silence since this was asked last (s).
    pub(super) fn silence(&mut self, now: f64) -> f64 {
        let still = self.heard.map_or(0.0, |t| now - t);
        std::mem::take(&mut self.gap).max(still)
    }
}

impl Local {
    pub(super) fn runs(&self) -> bool {
        self.sim.borrow().is_some()
    }

    pub(super) fn hears(&self, me: PlayerId, ev: &GameEvent) {
        if let Some(z) = self.sim.borrow_mut().as_mut() {
            z.hears(me, ev);
        }
    }

    fn take_out(&self) -> Vec<Out> {
        let mut z = self.sim.borrow_mut();
        z.as_mut().map(ZoneSim::take_out).unwrap_or_default()
    }

    /// The world is another one now (its dark, a rest): the foes of zones we left are none of it any more.
    /// What was opened there stays open. (Not in a run: it is the same for everybody.)
    pub(super) fn forget_foes(&mut self) {
        for (zone, l) in &mut self.left {
            if !coop_protocol::is_run_zone(zone) {
                l.kept.entities.clear();
                l.kept.event = None;
            }
        }
    }

    pub(super) fn set_dusk(&self, step: u8) {
        if let Some(z) = self.sim.borrow_mut().as_mut() {
            z.set_dusk(step);
        }
    }

    /// Puts the zone's simulation down: we leave it for another zone, or for good.
    fn put_down(&mut self, zone: &str, at: f32) {
        if let Some(z) = self.sim.borrow_mut().take() {
            let (kept, trial) = (z.kept(), z.trial());
            self.left.insert(zone.to_owned(), Left { kept, trial, at });
        }
    }
}

/// The levels and numbers this game plays with, for whoever simulates its zones.
pub(super) fn zone_content() -> Arc<Content> {
    let world = (*super::travel::world_def()).clone();
    let mut c = Content::new(world, super::combat::load_tuning());
    for z in super::trials::base_rooms() {
        c.trial_rooms.insert(z.id.clone(), z);
    }
    Arc::new(c)
}

impl Session {
    /// Tells the server, or the zone alone if there is none.
    pub(super) fn send(&self, msg: ClientMsg) {
        if let Some(n) = &self.net {
            n.send(msg);
        } else if let ClientMsg::Event(ev) = &msg {
            self.local.hears(self.me(), ev);
        }
    }

    /// The zone tells us through the server. (Our own simulation writes its log itself.)
    pub(super) fn online(&self) -> bool {
        self.net.is_some()
    }

    /// Who runs the zone, for the log.
    pub(super) fn zone_by(&self) -> &'static str {
        if self.online() { "server" } else { "solo" }
    }

    /// What we say of ourselves.
    pub(super) fn my_state(&self) -> PlayerState {
        let mut st = self.player.bind().state();
        let feet = crate::logic::math::V2::from_arr(st.pos);
        if self.my_id.is_some_and(|me| self.coop.duel.spared(me, feet)) {
            st.flags |= state_flags::SPARED;
        }
        if self.named.worn.has(Power::ComeAlong) {
            st.flags |= state_flags::LURES;
        }
        st
    }
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // What the zone knows of us
    // -----------------------------------------------------------------------------------------

    /// Still in the opening quests.
    fn novice(&self) -> bool {
        let q = &self.character.quests;
        !q.started || (quests().quests.iter()).any(|(k, def)| def.onboarding && q.is_active(k))
    }

    fn visits(&self, s: &Session) -> Visitor {
        let learning = self.character.quests.onboarding(quests());
        let own = s.coop.wev.own_schedule();
        Visitor {
            novice: self.novice(),
            spared: we::news(own, learning, false, true, !s.online()).1,
            windups: prefs::windups().clamp(1.0, 2.0),
        }
    }

    /// The zone we go into: how we visit it, from the first moment on.
    pub(super) fn visits_anew(&self, s: &mut Session) -> Visitor {
        s.local.look_t = 0.0;
        s.local.visitor = self.visits(s);
        s.local.visitor
    }

    /// Tells the zone if we are another kind of visitor now (a quest done, an option set).
    fn visits_tick(&self, s: &mut Session, dt: f32) {
        s.local.look_t += dt;
        if s.local.look_t < LOOK_EVERY || s.zone.awaiting_welcome {
            return;
        }
        s.local.look_t = 0.0;
        let now = self.visits(s);
        if now != s.local.visitor {
            s.local.visitor = now;
            s.send(ClientMsg::Event(GameEvent::Visits(now)));
        }
        // (Nobody else may notice: it holds for one who is alone here.)
        let windups = crate::logic::assist::windups(now.windups, s.remotes.len());
        for e in s.enemies.values_mut() {
            e.bind_mut().set_windups(windups);
        }
    }

    // -----------------------------------------------------------------------------------------
    // What the zone says
    // -----------------------------------------------------------------------------------------

    /// Snapshots of foes, from whoever runs the zone. `first`: how it stood when we came in; nothing of that
    /// happens now.
    pub(super) fn zone_states(
        &mut self,
        s: &mut Session,
        states: &[EntityState],
        now: f64,
        first: bool,
    ) {
        let told = if s.online() { Told::Late } else { Told::Now };
        s.local.watch.hears(now);
        for st in states {
            self.dev_adopt_enemy(s, st);
            self.rare_adopt(s, st);
            let kept = |e: &mut Gd<EnemyNode>| e.bind_mut().keeps_state(now, st);
            if !first && told == Told::Late && s.enemies.get_mut(&st.id).is_some_and(kept) {
                continue;
            }
            self.zone_shows(s, st, now, first);
        }
    }

    /// Every frame: what was kept back, for a strike must not come before its warning was long enough on the
    /// screen (`logic/warned.rs`).
    pub(super) fn zone_kept(&mut self, s: &mut Session, now: f64) {
        Self::enc_shots_due(s, now, false);
        let ids: Vec<EntityId> = s.enemies.keys().copied().collect();
        for id in ids {
            let due = |s: &mut Session| s.enemies.get_mut(&id)?.bind_mut().due_state(now);
            while let Some(st) = due(s) {
                self.zone_shows(s, &st, now, false);
            }
        }
    }

    /// A foe shows how it stands.
    fn zone_shows(&mut self, s: &mut Session, st: &EntityState, now: f64, first: bool) {
        use crate::logic::audio::ev;
        let told = if s.online() { Told::Late } else { Told::Now };
        let Some(e) = s.enemies.get_mut(&st.id) else {
            return;
        };
        let t = e.bind_mut().apply_state(now, st, told);
        if first || !(t.returned || t.respawned) {
            return;
        }
        let feet = e.bind().feet();
        s.combat.fx.bind_mut().enemy_spawn(feet);
        if t.respawned {
            // Its next death is a new kill.
            s.combat.rewarded.remove(&st.id);
            self.forget_hits(s, Some(st.id));
            crate::nodes::audio::play_at(ev::ENEMY_SPAWNED, feet);
        }
    }

    /// Everything our own simulation has said since the last time.
    pub(super) fn zone_settles(&mut self, s: &mut Session) {
        if s.local.settling {
            return;
        }
        s.local.settling = true;
        loop {
            let out = s.local.take_out();
            if out.is_empty() {
                break;
            }
            for o in out {
                match o {
                    Out::Event(ev) | Out::Answer(_, ev) => self.handle_event(s, PlayerId::ZONE, ev),
                    // (There is nobody else in the world.)
                    Out::World(..) => {}
                    Out::Tell(_, line) => self.dev_told(&line),
                    Out::Log(line) => godot_print!("{line}"),
                }
            }
        }
        s.local.settling = false;
    }

    /// A tick of the zone, if it is ours to run.
    pub(super) fn zone_tick(&mut self, s: &mut Session, dt: f32, now: f64) {
        self.visits_tick(s, dt);
        // (A tick that broke off in the middle of it leaves no trace.)
        s.local.settling = false;
        if s.online() {
            self.zone_kept(s, now);
            return;
        }
        let (me, st, clock) = (s.me(), s.my_state(), self.zone_clock(s));
        let states = {
            let mut z = s.local.sim.borrow_mut();
            let Some(z) = z.as_mut() else {
                return;
            };
            z.state(me, &st);
            z.tick(dt, clock);
            z.states(true)
        };
        // (Who has just come may have done something already.)
        let new = (states.iter().copied()).filter(|st| !s.enemies.contains_key(&st.id));
        let new: Vec<EntityState> = new.collect();
        self.zone_states(s, &new, now, false);
        self.zone_settles(s);
        self.zone_states(s, &states, now, false);
    }

    /// The time in the zone: what cycles runs on the clock everybody has. A bot playing alone uses the
    /// session's own time instead: under `--fixed-fps` a frame budget then means the same tides, platforms
    /// and gusts on any machine.
    pub(super) fn cycle_of(&self, s: &Session) -> f64 {
        if self.opts.bot && !s.online() {
            f64::from(s.time)
        } else {
            super::econ::cycle_clock()
        }
    }

    fn zone_clock(&self, s: &Session) -> Clock {
        Clock {
            cycle: self.cycle_of(s),
            unix: super::econ::server_now(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Our own simulation
    // -----------------------------------------------------------------------------------------

    fn zone_make(&mut self, s: &mut Session, id: &str, from: From) -> bool {
        let content = s.local.content.get_or_insert_with(zone_content);
        let hooks = s.local.hooks.get_or_insert_with(|| {
            let args = crate::nodes::args();
            Hooks::parse(args.iter().map(String::as_str))
        });
        let visitor = s.local.visitor;
        // (A zone nobody has drawn a number for goes by this session's.)
        let seed = draw_elite_seed(s.enc.elite_number, s.enc.rests).into();
        let clock = Clock {
            cycle: if self.opts.bot {
                f64::from(s.time)
            } else {
                super::econ::cycle_clock()
            },
            unix: super::econ::server_now(),
        };
        let setup = Setup {
            zone: id,
            dusk: crate::logic::dusk::now(),
            seed,
            from,
            clock,
            hooks,
            first: visitor,
        };
        let sim = ZoneSim::new(content, setup).map(|mut z| {
            z.enters(PlayerId(0), visitor);
            z
        });
        *s.local.sim.get_mut() = sim;
        s.local.runs()
    }

    /// Alone we leave the zone: how it stands is kept for when we come back.
    pub(super) fn zone_leaves(&mut self, s: &mut Session) {
        let id = s.zone.zone_id.clone();
        s.local.put_down(&id, s.time);
    }

    /// Alone we are in the zone `id`, whose foes have just been built: as we left it, if we were here before.
    pub(super) fn zone_enters(&mut self, s: &mut Session, id: &str) {
        self.visits_anew(s);
        let left = s.local.left.remove(id).map(|mut l| {
            if l.kept.entities.is_empty() {
                l.kept.seed = draw_elite_seed(s.enc.elite_number, s.enc.rests).into();
            }
            l
        });
        let from = match &left {
            None => From::Fresh,
            // (A run goes on where it was: it waits while nobody is there.)
            Some(l) if l.trial.is_some() => From::Going {
                kept: &l.kept,
                trial: l.trial.as_ref(),
                event: None,
                scale: 1,
            },
            Some(l) => From::Memory {
                kept: &l.kept,
                empty_secs: (s.time - l.at).max(0.0),
            },
        };
        if !self.zone_make(s, id, from) {
            return;
        }
        // What we opened here before is open, on the screen and in the zone.
        let done: Vec<String> = s.zone.props.as_ref().map_or(Vec::new(), |p| p.opened());
        let me = s.me();
        for id in done {
            s.local.hears(me, &GameEvent::PropChanged { id, state: 1 });
        }
        for (id, state) in left.map(|l| l.kept.props).unwrap_or_default() {
            self.apply_shared_prop(s, &id, state);
        }
        self.zone_begins(s);
        let stale = s.local.sim.borrow().as_ref().is_some_and(ZoneSim::stale);
        self.trials_on_welcome(s, stale);
    }

    /// The first look at our own simulation.
    fn zone_begins(&mut self, s: &mut Session) {
        let (me, st) = (s.me(), s.my_state());
        let states = {
            let mut z = s.local.sim.borrow_mut();
            let Some(z) = z.as_mut() else {
                return;
            };
            z.state(me, &st);
            z.states(true)
        };
        self.zone_states(s, &states, crate::nodes::now_secs(), true);
        self.zone_settles(s);
        self.zone_arrived(s);
    }

    /// The connection is gone: the zone goes on from what is on the screen, with our hits that nobody has
    /// answered. `was`: our number until now.
    pub(super) fn zone_takes_over(&mut self, s: &mut Session, was: Option<PlayerId>) {
        let id = s.zone.zone_id.clone();
        if s.zone.awaiting_welcome || was.is_none() {
            // (We had never seen how it stood.)
            s.zone.awaiting_welcome = false;
            return self.zone_enters(s, &id);
        }
        self.visits_anew(s);
        let me = s.me();
        let mut props = s.zone.told.clone();
        if let Some(p) = &s.zone.props {
            props.extend(p.opened().into_iter().map(|id| (id, 1)));
            let shut = p.sealed_boss_gate().is_some();
            let gates = p.boss_gates().into_iter();
            props.extend(gates.map(|(id, _)| (id, if shut { 2 } else { 1 })));
        }
        let kept = Kept {
            entities: s.enemies.values().map(|e| e.bind().state()).collect(),
            props,
            seed: s.zone.seed,
            event: None,
        };
        let trial = s.trials.snap().map(|mut t| {
            t.carrier = t.carrier.map(|c| if Some(c) == was { me } else { c });
            t
        });
        let event: Option<EventSnap> = s.coop.wev.snap();
        Self::enc_shots_due(s, 0.0, true);
        let shots = s.enc.shots.snaps(PlayerId::ZONE);
        let from = From::Going {
            kept: &kept,
            trial: trial.as_ref(),
            event: event.as_ref(),
            scale: s.combat.scale_players.clamp(1, 255) as u8,
        };
        let hits = s.combat.own.take();
        if !self.zone_make(s, &id, from) {
            return;
        }
        if let Some(z) = s.local.sim.get_mut() {
            z.resume_shots(&shots);
        }
        godot_print!(
            "[zone] goes on here: {} shot(s) in the air, {} hit(s) of ours to settle",
            shots.len(),
            hits.len()
        );
        s.local.look_t = LOOK_EVERY;
        s.local.state_now(me, &s.my_state());
        for d in s.kit.decoys() {
            s.local.hears(me, &super::kit::lure(&d));
        }
        for h in hits {
            s.local.hears(me, &GameEvent::Hit(h));
        }
        self.zone_settles(s);
    }

    /// A hit of ours goes to the zone. Alone its answer is dealt with at once.
    pub(super) fn zone_hit(&mut self, s: &mut Session, hit: Hit) {
        s.send(ClientMsg::Event(GameEvent::Hit(hit)));
        if !s.online() {
            self.zone_settles(s);
        }
    }

    /// We stand in a zone and see how it is. In one that is cleared a quest may still want foes of: say how to
    /// get them back (at the next look).
    pub(super) fn zone_arrived(&mut self, s: &mut Session) {
        let fallen = s.enemies.values().map(|e| e.bind());
        let fallen = fallen.filter(|e| !e.stands() && !e.is_boss() && !e.brain().summon_only);
        s.quests.arrived = fallen.map(|e| e.kind_key()).collect();
    }
}

impl Local {
    fn state_now(&self, me: PlayerId, st: &PlayerState) {
        if let Some(z) = self.sim.borrow_mut().as_mut() {
            z.state(me, st);
        }
    }
}
