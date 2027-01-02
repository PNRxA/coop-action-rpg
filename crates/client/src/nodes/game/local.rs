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
use crate::logic::kit::data::StatusKind;
use crate::logic::math::{Rect, V2};
use crate::logic::named::Power;
use crate::logic::quests::quests;
use crate::logic::rest::view_rect;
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

/// What turns by the clock stands still while a menu pauses the game we play alone: a ledge in moving light
/// would be gone from under us, without its warning, when we go on.
#[derive(Default)]
struct Pause {
    /// All the time it has lasted so far, and since when it does now (s).
    lasted: f64,
    since: Option<f64>,
}

impl Pause {
    fn is(&mut self, on: bool, clock: f64) {
        if on {
            self.since.get_or_insert(clock);
        } else if let Some(since) = self.since.take() {
            // (A computer's clock can be set back.)
            self.lasted += (clock - since).max(0.0);
        }
    }

    fn cycle(&self, clock: f64) -> f64 {
        self.since.unwrap_or(clock) - self.lasted
    }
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
    pause: Pause,
    pub(super) watch: Watch,
}

/// `--interp-log`: how evenly the zone's foes come to the screen.
#[derive(Default)]
pub(super) struct Watch {
    /// The last word of any foe, and the longest we waited for one (s).
    heard: Option<f64>,
    gap: f64,
    /// Where the living of `zone` stand on the picture that is being made, and stood on the one before.
    zone: String,
    feet: BTreeMap<u32, V2>,
    before: BTreeMap<u32, V2>,
    /// Which picture that is, its last tick's time, and that of the one before.
    picture: u64,
    at: f64,
    before_at: f64,
    /// The ticks of this picture (s).
    ticks: f32,
}

/// A tick of the game, for [`Watch`].
#[derive(Clone, Copy)]
struct Tick {
    /// By the clock on the wall (s): foes the server tells us of are placed by it.
    now: f64,
    dt: f32,
    /// The picture it is for. After a stall several ticks at once go into one.
    picture: u64,
}

/// A foe was set down somewhere else.
#[derive(Debug, PartialEq)]
struct Jump {
    id: u32,
    /// How far (px), and in what time (s).
    far: f32,
    secs: f32,
}

/// Nothing alive runs or is thrown this fast (px/s): it was set down somewhere else.
const JUMP: f32 = 1500.0;

impl Watch {
    fn hears(&mut self, now: f64) {
        self.gap = self.heard.map_or(0.0, |t| self.gap.max(now - t));
        self.heard = Some(now);
    }

    /// A tick later the living stand at `feet` (`None`: nobody has told us yet). Who jumped from one picture
    /// to the next, once the next is done. A tick is always as long as any other, also when we stood still for
    /// a quarter of a second before it: what counts is how much time really went by. What happens out of
    /// `sight` is no jump: the server doesn't tell us of foes far away, so they stand where they last were
    /// until we come near.
    fn tick(
        &mut self,
        zone: &str,
        feet: Option<BTreeMap<u32, V2>>,
        sight: Rect,
        t: Tick,
    ) -> Vec<Jump> {
        if self.zone != zone {
            *self = Self {
                zone: zone.to_owned(),
                ..Self::default()
            };
        }
        let mut jumps = Vec::new();
        if self.picture != t.picture {
            // (Without a screen the game may run faster than the clock.)
            let secs = ((self.at - self.before_at) as f32).max(self.ticks);
            for (id, to) in &self.feet {
                let Some(from) = self.before.get(id) else {
                    continue;
                };
                let (id, far) = (*id, (*to - *from).length());
                if far > JUMP * secs + 8.0 && (sight.contains(*from) || sight.contains(*to)) {
                    jumps.push(Jump { id, far, secs });
                }
            }
            self.before = std::mem::take(&mut self.feet);
            (self.before_at, self.picture, self.ticks) = (self.at, t.picture, 0.0);
        }
        self.feet = feet.unwrap_or_default();
        // (One that is gone for a tick is another one when it comes again.)
        self.before.retain(|id, _| self.feet.contains_key(id));
        self.at = t.now;
        self.ticks += t.dt;
        jumps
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
    /// What was opened there stays open, and a world event there goes on. (Not in a run: it is the same
    /// for everybody.)
    pub(super) fn forget_foes(&mut self) {
        for (zone, l) in &mut self.left {
            if !coop_protocol::is_run_zone(zone) {
                l.kept.entities.clear();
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
            let (mut kept, trial) = (z.kept(), z.trial());
            // (Nor is anybody at a lamp.)
            coop_sim::zone_sim::daylight::without_lamps(&mut kept.props);
            if trial.is_none() {
                // Nobody is left in there to fight: a sealed arena opens. (The server does the same.)
                let posts = |id: &String| coop_sim::lamps::post_of_prop(id).is_some();
                for id in z.own_props().into_iter().filter(|id| !posts(id)) {
                    if let Some(state) = kept.props.get_mut(&id) {
                        *state = 1;
                    }
                }
            }
            self.left.insert(zone.to_owned(), Left { kept, trial, at });
        }
    }
}

/// `--interp-log`, every tick: each jump of a foe is logged.
pub(super) fn watch_foes(s: &mut Session, dt: f32) {
    let feet = (!s.zone.awaiting_welcome).then(|| {
        let alive = s.enemies.iter().filter(|(_, e)| e.bind().stands());
        alive.map(|(id, e)| (id.0, e.bind().feet())).collect()
    });
    let (me, size) = (s.player.bind().feet(), s.level.pixel_size());
    let sight = view_rect(me, size, &s.combat.tuning.camera);
    let tick = Tick {
        now: crate::nodes::now_secs(),
        dt,
        picture: godot::classes::Engine::singleton().get_process_frames(),
    };
    for Jump { id, far, secs } in s.local.watch.tick(&s.zone.zone_id, feet, sight, tick) {
        godot_print!("[foes] e={id} jumped {far:.0} px in {secs:.3} s");
    }
}

/// The levels and numbers this game plays with, for whoever simulates its zones.
pub(super) fn zone_content() -> Arc<Content> {
    let world = (*super::travel::world_def()).clone();
    let mut c = Content::new(world, super::combat::load_tuning());
    for z in super::trials::base_rooms() {
        c.trial_rooms.insert(z.id.clone(), z);
    }
    if let Some(z) = super::giant::room() {
        c.landing = Arc::new(z);
    }
    Arc::new(c)
}

/// The lights our unanswered `hits` struck out on the screen burn in the zone that settles those hits.
fn relight(foes: &mut [EntityState], hits: &[Hit]) {
    let kit = crate::logic::kit::kit();
    let Some(light) = kit.status_by_kind(StatusKind::Limned).map(|d| d.num) else {
        return;
    };
    for st in foes {
        // (One the server has put out has no time left.)
        let burns = st.status_secs[usize::from(light)] > 0;
        if burns && hits.iter().any(|h| h.strikes && h.entity == st.id) {
            st.status |= 1 << light;
        }
    }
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
        // (Alone, one we were paid for has nobody left to run for.)
        let paid = !s.online() && s.coop.wev.paid_now(&self.character.coop.events);
        Visitor {
            novice: self.novice(),
            spared: paid || we::news(own, learning, false, true, !s.online()).1,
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
    /// and gusts on any machine. Alone it waits while the game is paused.
    pub(super) fn cycle_of(&self, s: &Session) -> f64 {
        if self.opts.bot && !s.online() {
            f64::from(s.time)
        } else if s.online() {
            super::econ::cycle_clock()
        } else {
            s.local.pause.cycle(super::econ::cycle_clock())
        }
    }

    /// Every frame, paused or not.
    pub(super) fn zone_pauses(s: &mut Session, paused: bool) {
        let on = paused && !s.online();
        s.local.pause.is(on, super::econ::cycle_clock());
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
        let cycle = self.cycle_of(s);
        let content = s.local.content.get_or_insert_with(zone_content);
        let hooks = s.local.hooks.get_or_insert_with(|| {
            let args = crate::nodes::args();
            Hooks::parse(args.iter().map(String::as_str))
        });
        let visitor = s.local.visitor;
        // (A zone nobody has drawn a number for goes by this session's.)
        let seed = draw_elite_seed(s.enc.elite_number, s.enc.rests).into();
        let clock = Clock {
            cycle,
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
            // (Lamps as they burn now, not as they were when we were told.)
            let lamps = p.daylight().into_iter().flat_map(|d| d.day.lamps());
            props.extend(lamps.map(|l| (l.id.clone(), l.word())));
        }
        let hits = s.combat.own.take();
        let mut entities: Vec<_> = s.enemies.values().map(|e| e.bind().state()).collect();
        relight(&mut entities, &hits);
        let kept = Kept {
            entities,
            props,
            seed: s.zone.seed,
            event: None,
            giant: s.giant.snap().map(|mut g| {
                for l in &mut g.lanterns {
                    l.by = l.by.map(|c| if Some(c) == was { me } else { c });
                }
                g
            }),
            haul: s.haul.snap().map(|mut h| {
                let mine = |c: &mut PlayerId| {
                    if Some(*c) == was {
                        *c = me;
                    }
                };
                h.loads
                    .iter_mut()
                    .filter_map(|l| l.by.as_mut())
                    .for_each(mine);
                h.push.iter_mut().for_each(mine);
                h.turn.iter_mut().for_each(|t| mine(&mut t.0));
                h
            }),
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
        self.charts_zone_goes_on(s);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::zone::GateTrigger;

    /// We were in zone `id`, as `from` left it.
    fn visited(id: &str, hooks: &str, unix: u64, from: From) -> Local {
        let setup = Setup {
            zone: id,
            dusk: 0,
            seed: 1,
            from,
            clock: Clock { cycle: 0.0, unix },
            hooks: &Hooks::parse(hooks.split(' ')),
            first: Visitor::default(),
        };
        let mut z = ZoneSim::new(&Content::built_in(), setup).unwrap();
        z.enters(PlayerId(0), Visitor::default());
        z.tick(0.05, setup.clock);
        Local {
            sim: RefCell::new(Some(z)),
            ..Default::default()
        }
    }

    #[test]
    fn a_menu_holds_the_light_under_our_feet() {
        let mut p = Pause::default();
        p.is(false, 1000.0);
        assert_eq!(p.cycle(1001.5), 1001.5);
        for clock in [1002.0, 1005.0, 1030.0] {
            p.is(true, clock);
            assert_eq!(p.cycle(clock), 1002.0, "it stands");
        }
        p.is(false, 1030.0);
        assert_eq!(p.cycle(1030.5), 1002.5, "and goes on from there");
        p.is(true, 1031.0);
        p.is(false, 900.0);
        assert_eq!(p.cycle(900.0), 872.0, "the computer's clock was set back");
    }

    #[test]
    fn a_boss_fight_we_leave_keeps_no_gate_shut() {
        let zone = Content::built_in().zone("sough_arena").unwrap();
        let boss = |o: &&crate::logic::zone::ZoneObject| {
            o.kind == crate::logic::zone::ObjKind::Gate(GateTrigger::Boss)
        };
        let gate = zone.objects.iter().find(boss).unwrap().id.clone();
        let mut l = visited("sough_arena", "", 0, From::Fresh);
        // A fight, as it goes on.
        let mut kept = l.sim.get_mut().take().unwrap().kept();
        kept.props = [(gate.clone(), 2), ("lever".to_owned(), 1)].into();
        let going = From::Going {
            kept: &kept,
            trial: None,
            event: None,
            scale: 1,
        };
        let setup = Setup {
            zone: "sough_arena",
            dusk: 0,
            seed: 1,
            from: going,
            clock: Clock::default(),
            hooks: &Hooks::default(),
            first: Visitor::default(),
        };
        let z = ZoneSim::new(&Content::built_in(), setup).unwrap();
        assert_eq!(z.kept().props[&gate], 2);
        *l.sim.get_mut() = Some(z);
        l.put_down("sough_arena", 0.0);
        let props = &l.left["sough_arena"].kept.props;
        assert_eq!((props[&gate], props["lever"]), (1, 1));
    }

    #[test]
    fn a_foe_that_jumps_in_sight_is_noticed() {
        let mut w = Watch::default();
        let sight = Rect::new(0.0, 0.0, 640.0, 360.0);
        let mut n = 0;
        let mut tick = |zone: &str, x: Option<f32>| {
            n += 1;
            let feet = x.map(|x| [(3, V2::new(x, 100.0))].into());
            let t = Tick {
                now: f64::from(n) / 60.0,
                dt: 1.0 / 60.0,
                picture: n as u64,
            };
            w.tick(zone, feet, sight, t)
        };
        // (It is said with the next picture.)
        let mut at = |zone: &str, x: f32| (tick(zone, Some(x)).len(), tick(zone, Some(x)));
        assert_eq!(at("a", 100.0), (0, vec![]));
        assert_eq!(at("a", 130.0), (0, vec![]));
        let (_, jumps) = at("a", 170.0);
        assert_eq!((jumps.len(), jumps[0].id, jumps[0].far), (1, 3, 40.0));
        // Into sight, and out of it; not beyond.
        assert_eq!(at("a", 700.0).1.len(), 1);
        assert!(at("a", 900.0).1.is_empty());
        assert_eq!(at("a", 600.0).1.len(), 1);
        // Another zone's, or not told yet where it is.
        assert_eq!(at("b", 100.0), (0, vec![]));
        assert!(tick("b", None).is_empty());
        assert!((0..3).all(|_| tick("b", Some(300.0)).is_empty()));
    }

    /// A foe that runs at 230 px/s, told of 15 times a second, on a screen that stands still for a quarter of a
    /// second: the ticks it missed are made up for at once. `held`: a blow holds it just then. `hop`: it is set
    /// down so far away (px) a second later. What the watch says.
    fn stalls(held: bool, hop: f32) -> Vec<Jump> {
        use crate::logic::interp::InterpBuffer;
        const TICK: f64 = 1.0 / 60.0;
        let (mut w, mut b) = (Watch::default(), InterpBuffer::steady());
        let sight = Rect::new(0.0, 0.0, 2000.0, 360.0);
        let at = |t: f64| V2::new((230.0 * t) as f32 + if t < 2.0 { 0.0 } else { hop }, 100.0);
        let (mut told, mut jumps, mut shown) = (0, Vec::new(), at(0.0));
        for n in 0..180 {
            // (Fifteen ticks are due at the end of it: eight go into a picture at most.)
            let due = f64::from(n) * TICK;
            let (now, picture) = match n {
                60..68 => (1.25 + f64::from(n - 60) * 0.001, 60),
                68..75 => (1.26 + f64::from(n - 68) * 0.001, 61),
                75 => (1.2665, 75),
                _ => (due, n as u64),
            };
            while f64::from(told) / 15.0 <= now {
                let t = f64::from(told) / 15.0;
                if hop > 0.0 && (2.0..2.0 + 1.0 / 15.0).contains(&t) {
                    b.reset(now, at(t));
                } else {
                    b.push(now, at(t), V2::new(230.0, 0.0));
                }
                told += 1;
            }
            if held && (60..63).contains(&n) {
                b.pause(TICK);
            } else {
                shown = b.sample(now).unwrap();
            }
            let t = Tick {
                now,
                dt: TICK as f32,
                picture,
            };
            jumps.extend(w.tick("a", Some([(2, shown)].into()), sight, t));
        }
        jumps
    }

    #[test]
    fn a_screen_that_stood_still_makes_no_jump_of_a_run() {
        assert_eq!(stalls(false, 0.0), []);
        assert_eq!(stalls(true, 0.0), []);
        // One that is set down somewhere else is still noticed, stall or not.
        let jumps = stalls(false, 48.0);
        assert_eq!(jumps.len(), 1, "{jumps:?}");
        assert!(jumps[0].far > 48.0 && jumps[0].secs < 0.03, "{jumps:?}");
    }

    #[test]
    fn a_stall_hides_no_jump_after_it() {
        let sight = Rect::new(0.0, 0.0, 640.0, 360.0);
        // (Eight ticks made up for in one picture, and then it goes on as ever.)
        let times = [0.0, 0.017, 0.267, 0.284, 0.301, 0.317];
        for (at, seen) in [(2, 0), (3, 1), (4, 1)] {
            let mut w = Watch::default();
            let mut jumps = 0;
            for (i, now) in times.into_iter().enumerate() {
                let x = if i >= at { 148.0 } else { 100.0 };
                for k in 0..if i == 2 { 8 } else { 1 } {
                    let t = Tick {
                        now: now + f64::from(k) * 0.001,
                        dt: 1.0 / 60.0,
                        picture: i as u64,
                    };
                    let feet = Some([(2, V2::new(x, 100.0))].into());
                    jumps += w.tick("a", feet, sight, t).len();
                }
            }
            assert_eq!(jumps, seen, "48 px on picture {at}");
        }
    }

    #[test]
    fn a_world_event_goes_on_after_a_rest_elsewhere() {
        let hooks = "--world-event=vigil@rootwound:600";
        let mut l = visited("rootwound", hooks, 600, From::Fresh);
        l.put_down("rootwound", 0.0);
        let left = &mut l.left.get_mut("rootwound").unwrap().kept;
        let was = left.event.as_mut().expect("it runs");
        was.progress = 8;
        let was = *was;
        l.forget_foes();
        let kept = &l.left["rootwound"].kept;
        assert!(kept.entities.is_empty());
        let from = From::Memory {
            kept,
            empty_secs: 9.0,
        };
        let back = visited("rootwound", hooks, 609, from);
        let e = back.sim.borrow().as_ref().unwrap().event();
        assert_eq!(e, Some(was));
    }

    #[test]
    fn a_light_we_struck_out_burns_for_the_hit_that_did() {
        let d = crate::logic::kit::kit().status_by_kind(StatusKind::Limned);
        let light = d.unwrap().num;
        let l = visited("rootwound", "", 0, From::Fresh);
        let mut foes = l.sim.borrow().as_ref().unwrap().states(true);
        foes.truncate(4);
        for st in &mut foes[..3] {
            st.status_secs[usize::from(light)] = 30;
        }
        foes[2].status = 1 << light;
        foes[3].status = 0;
        let hit = |foe: usize, strikes| Hit {
            seq: 1,
            entity: foes[foe].id,
            damage: 1,
            crit: false,
            knockback: [0.0; 2],
            hold_ms: 0,
            shooter: None,
            status: None,
            limn: None,
            strikes,
        };
        let hits = [hit(0, true), hit(1, false), hit(3, true)];
        relight(&mut foes, &hits);
        let lit: Vec<bool> = foes.iter().map(|f| f.status >> light & 1 == 1).collect();
        assert_eq!(lit, [true, false, true, false]);
    }
}
