//! World events on the zone's ground (rules and schedule: [`crate::world_events`]): the zone decides when
//! one runs here, sends its creatures, counts, and says how it stands with `WorldEventState`. What each
//! player gets is their own game's business.

use super::ZoneSim;
use super::foes::SpawnInfo;
use crate::coop::scaled_max_hp;
use crate::dusk::foe_level_at;
use crate::enemy_ai::Elite;
use crate::world_events::{
    self as we, EventKind, POOL_BASE, Progress, SPAWN_EVERY, STATE_EVERY, ScheduleCfg, Scheduled,
    Site, When,
};
use coop_protocol::{EntityId, EventSnap, GameEvent, PlayerId};

/// It goes on for this long once its goal is reached, before its creatures are put away.
const GRACE: f32 = 0.75;
/// Seconds between two lines about it in the log.
const LOG_EVERY: f32 = 5.0;
/// A developer's event that is over makes way for the schedule after this long.
const DEV_REST: f32 = 3.0;
/// A developer's event may begin so many seconds ahead of the zone's clock.
const DEV_AHEAD: u64 = 30;
/// The hunt's quarry.
const QUARRY: EntityId = EntityId(POOL_BASE);

#[derive(Default)]
pub struct Events {
    site: Option<Site>,
    /// Creatures that sleep here for events.
    pool: Vec<EntityId>,
    active: Option<Active>,
    /// The schedule's event that matters now, while that holds.
    sched: Option<Scheduled>,
    dev: Option<Dev>,
    /// Start of the last event a developer began: heard again, it doesn't begin again.
    dev_last: u64,
}

/// The event that runs here.
struct Active {
    slot: u64,
    kind: EventKind,
    progress: Progress,
    /// Reached its goal, and that was a moment ago.
    finished: bool,
    finish_in: Option<f32>,
    state_t: f32,
    spawn_t: f32,
    log_t: f32,
    next_pool: usize,
    /// The quarry's leg on its round.
    leg: Option<u64>,
    /// Its health when whole.
    quarry_max: i32,
}

/// An event of the developer tools, in place of the schedule's.
struct Dev {
    cfg: ScheduleCfg,
    /// The schedule's event it interrupted.
    waits: Option<Active>,
    over_t: f32,
}

impl Active {
    fn new(ev: &Scheduled, progress: Progress) -> Self {
        Self {
            slot: ev.slot,
            kind: ev.kind,
            progress,
            finished: false,
            finish_in: None,
            // (Told at once.)
            state_t: STATE_EVERY,
            spawn_t: 0.0,
            log_t: 0.0,
            next_pool: 0,
            leg: None,
            quarry_max: 0,
        }
    }

    fn snap(&self) -> EventSnap {
        let short = |n: u32| n.min(u32::from(u16::MAX)) as u16;
        EventSnap {
            slot: self.slot,
            kind: self.kind.num(),
            progress: short(self.progress.progress),
            goal: short(self.progress.goal),
            participants: short(self.progress.participants),
            done: self.progress.done,
        }
    }

    /// `n` more of what it asks for.
    fn add(&mut self, n: u32) {
        if self.progress.add(n) {
            self.finish_in = Some(GRACE);
        }
    }
}

impl ZoneSim {
    /// The zone is made: its creatures for events sleep in it, and the event of `from` goes on if its time
    /// isn't up.
    pub(super) fn event_new(&mut self, from: Option<&EventSnap>) {
        let level = foe_level_at(&self.zone.id, self.dusk);
        let width = self.zone.pixel_size().x;
        let pool = we::pool(&self.zone);
        self.event = Events::default();
        if !pool.is_empty() {
            self.event.site = we::site(&self.zone);
        }
        for (n, (kind, home)) in (0..).zip(pool) {
            let id = EntityId(POOL_BASE + n);
            let info = SpawnInfo {
                level,
                summon_only: true,
                ..Default::default()
            };
            self.foe_add(id, kind, home, info, (16.0, width - 16.0));
            self.event.pool.push(id);
        }
        if let Some(from) = from {
            self.event_resume(from);
        }
    }

    fn event_resume(&mut self, from: &EventSnap) {
        let now = self.clock.unix;
        let Some(kind) = EventKind::from_num(from.kind) else {
            return;
        };
        let ours = |e: &Scheduled| e.slot == from.slot && e.kind == kind;
        let mut ev = self.event_scheduled();
        if !ours(&ev) {
            // An event of the developer tools is numbered by the second it began.
            let runs = from.slot <= now && now - from.slot < kind.duration();
            if !runs || !kind.zones().contains(&self.zone.id.as_str()) {
                return;
            }
            self.event_dev_cfg(ScheduleCfg::dev(kind, &self.zone.id, from.slot));
            ev = self.event_scheduled();
        }
        if ev.zone != self.zone.id || !matches!(ev.when(now, self.event_cfg()), When::Running(_)) {
            return;
        }
        let goal = u32::from(from.goal).max(1);
        let progress = Progress {
            progress: u32::from(from.progress).min(goal),
            goal,
            participants: u32::from(from.participants).max(1),
            done: from.done,
        };
        let mut a = Active::new(&ev, progress);
        a.finished = from.done;
        a.spawn_t = SPAWN_EVERY;
        self.log(format!(
            "[event] goes on slot={} kind={} {}/{} participants={}",
            a.slot,
            kind.id(),
            progress.progress,
            progress.goal,
            progress.participants
        ));
        self.event.active = Some(a);
    }

    /// The schedule events here go by.
    fn event_cfg(&self) -> &ScheduleCfg {
        static USUAL: ScheduleCfg = ScheduleCfg::USUAL;
        let dev = self.event.dev.as_ref().map(|d| &d.cfg);
        dev.or(self.hooks.event.as_ref()).unwrap_or(&USUAL)
    }

    /// The event that matters now.
    fn event_scheduled(&self) -> Scheduled {
        we::current_or_next(self.clock.unix, self.event_cfg())
    }

    /// Gathered things somebody adds (Glowfall).
    pub(super) fn event_hears(&mut self, from: PlayerId, slot: u64, n: u16) {
        if n == 0 || !self.people.contains_key(&from) {
            return;
        }
        let Some(a) = &mut self.event.active else {
            return;
        };
        if a.slot != slot || a.finished || a.kind != EventKind::Rush {
            return;
        }
        a.add(u32::from(n));
        self.log(format!("[event] +{n} from #{}", from.0));
        if let Some(ev) = self.event_state() {
            self.out.push(super::Out::Answer(from, ev));
        }
    }

    /// A foe was felled. (Called for every one, while it is still what it was.)
    pub(super) fn event_kill(&mut self, id: EntityId) {
        if !we::is_pool(id) {
            return;
        }
        let elite = (self.foes.get(&id)).is_some_and(|f| f.brain.elite != Elite::None);
        let Some(a) = &mut self.event.active else {
            return;
        };
        let counts = match a.kind {
            EventKind::Vigil => true,
            EventKind::Hunt => elite || id == QUARRY,
            EventKind::Rush => false,
        };
        if counts && !a.finished {
            a.add(1);
            self.event_say();
        }
    }

    pub(super) fn event_enters(&mut self, _id: PlayerId) {
        self.event_say();
    }

    pub(super) fn event_tick(&mut self, dt: f32) {
        self.event_dev_tick(dt);
        let now = self.clock.unix;
        let holds = |e: &Scheduled| self.event_cfg().holds(e, now);
        if !self.event.sched.as_ref().is_some_and(holds) {
            self.event.sched = Some(self.event_scheduled());
        }
        let Some(ev) = self.event.sched.take() else {
            return;
        };
        let running = matches!(ev.when(now, self.event_cfg()), When::Running(_));
        self.event_schedule(&ev, running);
        self.event.sched = Some(ev);
        let runs = self.event.active.as_ref().is_some_and(|a| !a.finished);
        if runs && !self.people.is_empty() {
            self.event_run(dt);
        }
        let Some(a) = self.event.active.as_ref().filter(|a| !a.finished) else {
            // No event wants its creatures any more.
            for id in &self.event.pool {
                if let Some(f) = self.foes.get_mut(id).filter(|f| f.alive()) {
                    f.despawn();
                }
            }
            return;
        };
        if a.log_t >= LOG_EVERY {
            let p = a.progress;
            let line = format!(
                "[event] status slot={} {}/{} participants={} auth=zone",
                a.slot, p.progress, p.goal, p.participants
            );
            self.log(line);
            if let Some(a) = &mut self.event.active {
                a.log_t = 0.0;
            }
        }
    }

    /// Begins and ends what runs here as the schedule has it.
    fn event_schedule(&mut self, ev: &Scheduled, running: bool) {
        let over = |a: &Active| a.slot != ev.slot || !running;
        if self.event.active.as_ref().is_some_and(over) {
            if self.event.active.as_ref().is_some_and(|a| !a.finished) {
                self.event_over("time");
                self.event_say();
            }
            self.event.active = None;
        }
        let ground = ev.kind == EventKind::Rush || !self.event.pool.is_empty();
        if self.event.active.is_some() || !running || !ground || ev.zone != self.zone.id {
            return;
        }
        // None begins around those who are to be left alone.
        if self.people.values().all(|p| p.visitor.spared) {
            return;
        }
        let players = self.players();
        self.log(format!(
            "[event] runs slot={} kind={} zone={} players={players} t+{}s",
            ev.slot,
            ev.kind.id(),
            ev.zone,
            ev.elapsed(self.clock.unix)
        ));
        self.event.active = Some(Active::new(ev, Progress::new(ev.kind, players)));
    }

    /// One step of the event: how big it is, who comes, where they go.
    fn event_run(&mut self, dt: f32) {
        let players = self.players();
        let Some(mut a) = self.event.active.take() else {
            return;
        };
        a.log_t += dt;
        let before = a.progress;
        a.progress.grow(a.kind, players);
        if let Some(t) = &mut a.finish_in {
            *t -= dt;
            a.finished = *t <= 0.0;
        }
        if a.kind != EventKind::Rush {
            self.event_spawn(&mut a, dt);
            self.event_steer(&mut a);
        }
        if a.kind == EventKind::Hunt {
            self.event_quarry(&mut a);
        }
        a.state_t += dt;
        let say = a.state_t >= STATE_EVERY || a.progress != before;
        let finished = a.finished;
        self.event.active = Some(a);
        if finished {
            self.event_over("goal");
        }
        if say || finished {
            self.event_say();
        }
    }

    /// Sends the next creature in, if there is room for one.
    fn event_spawn(&mut self, a: &mut Active, dt: f32) {
        let pool = &self.event.pool;
        let up = |id: &EntityId| self.foes.get(id).is_some_and(|f| f.alive());
        let alive = pool.iter().filter(|id| up(id)).count() as u32;
        let left = a.progress.goal.saturating_sub(a.progress.progress);
        a.spawn_t -= dt;
        // (A vigil sends no more than are still needed, unless nothing has fallen for a while: one stuck
        // out of reach must not stall it.)
        let room = alive < a.kind.concurrent(a.progress.participants)
            && a.spawn_t <= 0.0
            && (a.kind == EventKind::Hunt || alive < left || a.spawn_t <= -15.0);
        if !room || pool.is_empty() || a.finished {
            return;
        }
        a.spawn_t = SPAWN_EVERY;
        let hunt = a.kind == EventKind::Hunt;
        // The hunt begins with its quarry; then the next that sleeps, round robin.
        let next = if hunt && a.progress.progress == 0 && !up(&QUARRY) {
            Some(QUARRY)
        } else {
            (0..pool.len())
                .map(|k| pool[(a.next_pool + k) % pool.len()])
                .find(|id| !(hunt && *id == QUARRY) && !up(id))
        };
        let Some(id) = next else {
            return;
        };
        a.next_pool = ((id.0 - POOL_BASE) as usize + 1) % pool.len();
        let Some(f) = self.foes.get_mut(&id) else {
            return;
        };
        // At the ends of the event's ground, so they walk in.
        let at = self.event.site.as_ref().map(|s| {
            if hunt && id == QUARRY {
                s.beacon
            } else {
                s.spawns[a.next_pool % s.spawns.len()]
            }
        });
        let is = f.brain.def.archetype;
        f.activate(at.map_or(f.brain.home, |p| we::over_floor(is, p)));
        self.log(format!("[event] spawned e={}", id.0));
    }

    /// A vigil's creatures make for the beacon; the quarry walks its round, its escort with it.
    fn event_steer(&mut self, a: &mut Active) {
        let Some(site) = &self.event.site else {
            return;
        };
        let now = self.clock.unix;
        let hunt = a.kind == EventKind::Hunt;
        let quarry = self.foes.get(&QUARRY).filter(|f| hunt && f.alive());
        let quarry = quarry.map(|f| f.feet());
        let round = we::roam_target(site, now);
        for id in &self.event.pool {
            let Some(f) = self.foes.get_mut(id).filter(|f| f.alive()) else {
                continue;
            };
            let to = if hunt && *id == QUARRY {
                round
            } else {
                quarry.unwrap_or(site.beacon)
            };
            f.set_home(we::over_floor(f.brain.def.archetype, to));
        }
        let leg = now / we::ROAM_SECS;
        if quarry.is_some() && a.leg != Some(leg) {
            a.leg = Some(leg);
            self.log(format!(
                "[event] quarry roams leg={leg} to x={:.0}",
                round.x
            ));
        }
    }

    /// The hunt's quarry is a shielded elite with more life than any other, however many players come.
    fn event_quarry(&mut self, a: &mut Active) {
        let players = u32::from(self.scale).max(1);
        let Some(f) = self.foes.get_mut(&QUARRY).filter(|f| f.alive()) else {
            return;
        };
        if f.brain.elite == Elite::None {
            f.set_elite(Elite::Shielded);
        }
        let max = scaled_max_hp(f.brain.base_max_hp(), players, &self.content.tuning.coop);
        let max = (max as f32 * a.kind.elite_hp_mul()) as i32;
        if f.brain.max_hp != max {
            f.rescale(max);
        }
        if a.quarry_max != max {
            a.quarry_max = max;
            self.log(format!("[event] hunt quarry e={} hp={max}", QUARRY.0));
        }
    }

    fn event_over(&mut self, why: &str) {
        if let Some(a) = &self.event.active {
            let p = a.progress;
            let line = format!(
                "[event] over slot={} kind={} why={why} done={} {}/{} participants={}",
                a.slot,
                a.kind.id(),
                p.done,
                p.progress,
                p.goal,
                p.participants
            );
            self.log(line);
        }
    }

    /// Its state for everybody here, said now.
    fn event_state(&mut self) -> Option<GameEvent> {
        let a = self.event.active.as_mut()?;
        a.state_t = 0.0;
        let s = a.snap();
        Some(GameEvent::WorldEventState {
            slot: s.slot,
            kind: s.kind,
            progress: s.progress,
            goal: s.goal,
            participants: s.participants,
            done: s.done,
        })
    }

    fn event_say(&mut self) {
        if let Some(ev) = self.event_state() {
            self.say(ev);
        }
    }

    /// How the event here stands (one that reached its goal too, until its time is up).
    pub fn event(&self) -> Option<EventSnap> {
        self.event.active.as_ref().map(Active::snap)
    }

    // -----------------------------------------------------------------------------------------
    // Developer tools
    // -----------------------------------------------------------------------------------------

    /// `<kind> start [zone] [unix second]`, `<kind> advance`, `<kind> end`: what the command `event` does
    /// here. An empty answer: heard before.
    pub(super) fn event_dev(&mut self, _by: PlayerId, args: &[&str]) -> Result<String, String> {
        let kind = args.first().and_then(|k| EventKind::from_id(k));
        let kind = kind.ok_or("event: expected a world event")?;
        match args.get(1).copied() {
            Some("start") => self.event_dev_start(kind, args.get(2).copied(), args.get(3).copied()),
            Some("advance") => {
                let a = (self.event.active.as_mut()).filter(|a| !a.finished);
                let a = a.ok_or("event: none runs in this zone (`event <id> start`)")?;
                if a.kind != kind {
                    return Err(format!("event: the one running is {}", a.kind.id()));
                }
                a.add(a.progress.goal.div_ceil(4).max(1));
                let p = a.progress;
                self.event_say();
                Ok(format!("{}: {} of {}", kind.name(), p.progress, p.goal))
            }
            Some("end") => {
                let now = self.clock.unix;
                let none = "event: none started with `event` is running";
                let cfg = &mut self.event.dev.as_mut().ok_or(none)?.cfg;
                if let Some(k) = cfg.forced_kind.filter(|k| *k != kind) {
                    return Err(format!("event: the one running is {}", k.id()));
                }
                let ran = now.saturating_sub(cfg.once.unwrap_or(now)).max(1);
                cfg.duration = Some(ran);
                self.event.sched = None;
                Ok(format!("{}: time is up", kind.name()))
            }
            _ => Err("event: expected start, advance or end".to_owned()),
        }
    }

    fn event_dev_start(
        &mut self,
        kind: EventKind,
        zone: Option<&str>,
        at: Option<&str>,
    ) -> Result<String, String> {
        let here = self.zone.id.clone();
        if !kind.zones().contains(&here.as_str()) {
            return Err(format!(
                "event: {} can't run in {here}: expected one of {}",
                kind.name(),
                kind.zones().join(", ")
            ));
        }
        if zone.is_some_and(|z| z != here) {
            return Err(format!("event: this is {here}"));
        }
        let now = self.clock.unix;
        let at = match at {
            Some(t) => t.parse().map_err(|_| "event: expected a unix second")?,
            None => now.max(self.event.dev_last.saturating_add(1)),
        };
        if at > now.saturating_add(DEV_AHEAD) || at.saturating_add(kind.duration()) <= now {
            return Err("event: that one is over".to_owned());
        }
        if at <= self.event.dev_last {
            return Ok(String::new());
        }
        self.event_dev_cfg(ScheduleCfg::dev(kind, &here, at));
        self.log(format!(
            "[event] dev event slot={at} kind={} zone={here}",
            kind.id()
        ));
        Ok(format!("{} starts in {}", kind.name(), self.zone.name))
    }

    /// `cfg`, one event, runs in place of the schedule, whose own waits.
    fn event_dev_cfg(&mut self, cfg: ScheduleCfg) {
        let runs = self.event.active.take();
        let waits = match self.event.dev.take() {
            Some(d) => d.waits,
            None => runs,
        };
        self.event.dev_last = cfg.once.unwrap_or(0);
        self.event.sched = None;
        self.event.dev = Some(Dev {
            cfg,
            waits,
            over_t: 0.0,
        });
    }

    /// Once a developer's event is over, the schedule comes back a moment later.
    fn event_dev_tick(&mut self, dt: f32) {
        let now = self.clock.unix;
        let Some(d) = &mut self.event.dev else {
            return;
        };
        let end = (d.cfg.once.zip(d.cfg.forced_kind)).map(|(at, k)| at + d.cfg.duration(k));
        let won = self.event.active.as_ref().is_some_and(|a| a.finished);
        if won || end.is_none_or(|t| now >= t) {
            d.over_t += dt;
        }
        if d.over_t >= DEV_REST {
            self.event.active = d.waits.take();
            self.event.dev = None;
            self.event.sched = None;
            self.log("[event] dev event over: the schedule is back");
        }
    }
}
