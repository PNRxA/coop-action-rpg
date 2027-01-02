//! A Lantern Trial in its room (rules: [`crate::trials`]): the run's state is decided here alone. Players
//! ask with `TrialAct` and hear `TrialState`; the world hears `TrialNotice`.

use std::collections::BTreeSet;

use super::ZoneSim;
use crate::math::V2;
use crate::trials::{
    self as tr, Act, LanternEvent, NOTICE_EVERY, Phase, Plate, Run, RunId, STATE_EVERY, TrialKind,
};
use crate::zone::{GateTrigger, ObjKind};
use coop_protocol::{EntityId, GameEvent, PlayerId, TrialSnap};

/// Seconds between two lines about it in the log.
const LOG_EVERY: f32 = 5.0;
/// Somebody who asks for something can't be further than this (px) from where they were last seen.
const ASTRAY: f32 = 160.0;

pub struct Trial {
    room: RunId,
    run: Run,
    plates: Vec<Plate>,
    /// Tether foes by quarter of the hall ([`tr::link_slots`]).
    slots: Vec<Vec<u32>>,
    altar: V2,
    /// Its gates: which bit opens each, and its id.
    doors: Vec<(u32, String)>,
    /// Gates open in the zone, by bit.
    gates: u32,
    /// Who was seen here at all, and who of them is down: a fall counts once.
    met: BTreeSet<PlayerId>,
    down: BTreeSet<PlayerId>,
    state_t: f32,
    notice_t: f32,
    notice_phase: Option<Phase>,
    log_t: f32,
    /// Developer tools: it goes by the rules for so many players, however many are here, and who wants that.
    rules: Option<(PlayerId, u32)>,
    feet: Vec<V2>,
    pressed: Vec<bool>,
}

fn finite(p: V2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

/// A player in the log. (Nobody online has the number 0: it is who plays alone.)
fn who(id: PlayerId) -> String {
    match id.0 {
        0 => "me".to_owned(),
        n => format!("#{n}"),
    }
}

impl ZoneSim {
    /// The zone is made: if it is a trial's room, its run waits in the lobby or goes on from `from`.
    pub(super) fn trial_new(&mut self, from: Option<&TrialSnap>) {
        let Some(room) = RunId::parse(&self.zone.id) else {
            return;
        };
        let z = &self.zone;
        let item = tr::lantern_start(z).unwrap_or(z.spawn);
        let heard = from
            .and_then(Run::from_snap)
            .filter(|r| r.kind == room.kind);
        // Run ids are never used again: a room whose gates were opened or whose foes were woken or felled,
        // and no run to go on with, is one everybody gave up.
        self.stale = heard.is_none()
            && (self
                .props
                .iter()
                .any(|(id, v)| *v != 0 && !crate::daylight::is_lamp(id))
                || (self.foes.values()).any(|f| f.alive() == f.brain.summon_only));
        let mut run = heard.unwrap_or_else(|| Run::new(room.kind, item));
        if !finite(run.item) {
            run.item = item;
        }
        let doors = (z.objects.iter())
            .filter_map(|o| match o.kind {
                ObjKind::Gate(GateTrigger::Trial(n)) => {
                    Some((1 << u32::from(n).min(31), o.id.clone()))
                }
                _ => None,
            })
            .collect();
        let t = Trial {
            room,
            run,
            plates: tr::plates(z),
            slots: tr::link_slots(z),
            altar: tr::altar(z).unwrap_or(z.spawn),
            doors,
            gates: 0,
            met: BTreeSet::new(),
            down: BTreeSet::new(),
            state_t: 0.0,
            notice_t: 0.0,
            notice_phase: None,
            log_t: 0.0,
            rules: None,
            feet: Vec::new(),
            pressed: Vec::new(),
        };
        self.log(format!(
            "[trial] room {} ({}, level {}, plates {}, tether slots {}): {}",
            room.zone_id(),
            room.title(),
            room.level,
            t.plates.len(),
            t.slots.iter().map(Vec::len).sum::<usize>(),
            if self.stale {
                "everybody gave it up".to_owned()
            } else {
                format!("{:?}", t.run.phase)
            }
        ));
        self.trial = Some(t);
        self.trial_gates();
    }

    /// Somebody asks for something, or falls or gets up.
    pub(super) fn trial_hears(&mut self, from: PlayerId, ev: &GameEvent) {
        if self.stale {
            return;
        }
        let Some(p) = self.people.get(&from) else {
            return;
        };
        let (seen, stands) = (p.st.map(|_| p.feet), p.stands());
        let Some(t) = &mut self.trial else {
            return;
        };
        match *ev {
            GameEvent::TrialAct { act, arg, pos } => {
                if let Some(act) = Act::from_num(act) {
                    self.trial_act(from, act, arg, V2::from_arr(pos));
                }
            }
            GameEvent::PlayerDowned { .. } | GameEvent::PlayerDied => {
                t.meet(from, seen.is_some(), stands);
                if !t.down.insert(from) {
                    return;
                }
                if t.run.phase == Phase::Running {
                    t.run.falls = t.run.falls.saturating_add(1);
                    let line = format!("[trial] {} fell (falls {})", who(from), t.run.falls);
                    self.log(line);
                }
                // (Their game asks for the same. Whichever is heard first counts.)
                if let Some(at) = seen {
                    self.trial_act(from, Act::Drop, 1, at);
                }
            }
            GameEvent::PlayerRevived { .. } | GameEvent::PlayerRespawned => {
                t.down.remove(&from);
            }
            _ => {}
        }
    }

    fn trial_act(&mut self, from: PlayerId, act: Act, arg: u32, pos: V2) {
        let seen = self.people.get(&from).filter(|p| p.st.is_some());
        let seen = seen.map(|p| p.feet).filter(|p| finite(*p));
        let Some(t) = &mut self.trial else {
            return;
        };
        let name = who(from);
        let line = if act == Act::Begin {
            if !t.run.begin() {
                return;
            }
            format!("[trial] bell rung by {name}: countdown")
        } else {
            // Where they say they stand, if that can be: nobody carries the lantern anywhere by saying so.
            let Some(seen) = seen else {
                return;
            };
            let near = finite(pos) && (pos - seen).length() <= ASTRAY;
            let pos = if near { pos } else { seen };
            match t.run.lantern_act(from, act, arg, pos, t.altar) {
                LanternEvent::Taken(_) => format!("[trial] lantern taken by {name}"),
                LanternEvent::Dropped => format!(
                    "[trial] lantern set down by {name} at ({:.0},{:.0}) flame {}",
                    pos.x, pos.y, t.run.flame
                ),
                LanternEvent::Dimmed(f) => format!("[trial] the bearer was hit: flame {f}"),
                LanternEvent::Delivered => format!("[trial] lantern delivered by {name}"),
                LanternEvent::Refused => return,
            }
        };
        self.log(line);
        let done = (self.trial.as_ref()).is_some_and(|t| t.run.phase == Phase::Done);
        if done {
            self.trial_finished();
        }
        if let Some(ev) = self.trial_state() {
            self.out.push(super::Out::Answer(from, ev));
        }
    }

    /// They hear at once how the run stands, and the world that one more is here.
    pub(super) fn trial_enters(&mut self, _id: PlayerId) {
        self.trial_say();
        self.trial_roster();
    }

    /// `last`: where they were last seen.
    pub(super) fn trial_leaves(&mut self, id: PlayerId, last: Option<V2>) {
        let Some(t) = &mut self.trial else {
            return;
        };
        t.met.remove(&id);
        t.down.remove(&id);
        if t.run.carrier == Some(id) {
            let at = last.filter(|p| finite(*p)).unwrap_or(t.run.item);
            self.trial_bearer_gone(id, at);
        }
        self.trial_roster();
    }

    /// Who is in the world has changed: it hears again (with the next tick) of a run that is open here.
    pub fn trial_roster(&mut self) {
        if let Some(t) = &mut self.trial {
            t.notice_t = NOTICE_EVERY;
        }
        self.haul_roster();
    }

    fn trial_bearer_gone(&mut self, id: PlayerId, at: V2) {
        if let Some(t) = &mut self.trial
            && t.run.bearer_gone(at)
        {
            self.log(format!(
                "[trial] the bearer #{} left: lantern dropped at ({:.0},{:.0})",
                id.0, at.x, at.y
            ));
            self.trial_say();
        }
    }

    pub(super) fn trial_tick(&mut self, dt: f32) {
        // (A run waits while nobody is here.)
        if self.stale || self.people.is_empty() {
            return;
        }
        let bearer = self.trial.as_ref().and_then(|t| t.run.carrier);
        match bearer.map(|c| (c, self.people.get(&c))) {
            // The light goes where they go: so a run that goes on elsewhere has it there.
            Some((_, Some(p))) if p.st.is_some() && finite(p.feet) => {
                let at = p.feet;
                if let Some(t) = &mut self.trial {
                    t.run.item = at;
                }
            }
            Some((_, Some(_))) => {}
            // (A run that goes on without its bearer.)
            Some((c, None)) => {
                let at = self.trial.as_ref().map_or(V2::ZERO, |t| t.run.item);
                self.trial_bearer_gone(c, at);
            }
            None => {}
        }
        let here = self.players();
        let Some(mut t) = self.trial.take() else {
            return;
        };
        for (id, p) in &self.people {
            t.meet(*id, p.st.is_some(), p.stands());
        }
        let players = t.rules.map_or(here, |r| r.1);
        let was = t.run.phase;
        t.run.see_players(players);
        let started = t.run.tick(dt);
        if started {
            let title = t.room.title();
            self.log(format!("[trial] started: {title} with {players} player(s)"));
        }
        let changed = match t.room.kind {
            TrialKind::Lantern => false,
            TrialKind::Plates | TrialKind::Light => self.trial_plates(&mut t, players, dt),
            TrialKind::Linked => self.trial_tethers(&mut t, players, dt),
        };
        let phase = t.run.phase;
        t.state_t += dt;
        t.notice_t += dt;
        t.log_t += dt;
        let say = started || changed || phase != was || t.state_t >= STATE_EVERY;
        let notice = t.notice_phase != Some(phase) || t.notice_t >= NOTICE_EVERY;
        if t.log_t >= LOG_EVERY && phase != Phase::Done {
            t.log_t = 0.0;
            let r = &t.run;
            self.log(format!(
                "[trial] status {:?} t={:.1} party={} carrier={:?} flame={} open={:#x} stage={} misses={} \
                 falls={} auth=zone",
                r.phase,
                r.secs,
                r.party,
                r.carrier.map(|p| p.0),
                r.flame,
                r.open,
                r.stage,
                r.misses,
                r.falls,
            ));
        }
        self.trial = Some(t);
        if phase == Phase::Done && was != phase {
            self.trial_finished();
        }
        self.trial_gates();
        if say {
            self.trial_say();
        }
        if notice {
            self.trial_notice();
        }
    }

    /// The Twinlock Vault, from who stands where. True if anything changed.
    fn trial_plates(&mut self, t: &mut Trial, players: u32, dt: f32) -> bool {
        let up = self.people.values().filter(|p| p.stands());
        t.feet.clear();
        t.feet.extend(up.map(|p| p.feet));
        let (plates, feet) = (&t.plates, &t.feet);
        t.pressed.clear();
        (t.pressed).extend((plates.iter()).map(|p| feet.iter().any(|f| tr::on_plate(p.pos, *f))));
        let latch = |lock: u8| {
            tr::plate_latch_for(players, plates.iter().filter(|p| p.lock == lock).count())
        };
        let did = t.run.plates_tick_with(plates, &t.pressed, &latch, dt);
        for lock in &did.opened {
            self.log(format!("[trial] lock {lock} opened ({players} player(s))"));
        }
        if did.missed > 0 {
            let misses = t.run.misses;
            self.log(format!("[trial] a plate's hold ran out (misses {misses})"));
        }
        did.changed
    }

    /// The Tethered Hall: wakes a wave, raises who fell alone. True if anything changed.
    fn trial_tethers(&mut self, t: &mut Trial, players: u32, dt: f32) -> bool {
        let foes = &self.foes;
        let alive = |e: u32| foes.get(&EntityId(e)).is_some_and(|f| f.alive());
        let wave = t.run.stage;
        let did = t.run.link_tick(&t.slots, &alive, players, dt);
        let run = &t.run;
        for e in &did.summon {
            if let Some(f) = self.foes.get_mut(&EntityId(*e)) {
                f.activate(f.brain.home);
            }
        }
        for e in &did.rise {
            if let Some(f) = self.foes.get_mut(&EntityId(*e)) {
                f.activate(f.feet());
            }
        }
        if !did.summon.is_empty() {
            let size = u32::from(run.size);
            self.log(format!(
                "[trial] wave {}: {} tether(s) of {} ({} foes)",
                run.stage,
                tr::link_groups(run.stage, size),
                tr::link_size(size),
                did.summon.len()
            ));
        }
        if !did.rise.is_empty() {
            self.log(format!(
                "[trial] a tether's window ran out: {} rose (misses {})",
                did.rise.len(),
                run.misses
            ));
        }
        for g in &did.cleared {
            self.log(format!("[trial] tether {g} felled (wave {wave})"));
        }
        did.changed
    }

    /// The room's gates follow the run.
    fn trial_gates(&mut self) {
        let Some(t) = &mut self.trial else {
            return;
        };
        let mask = t.run.gates();
        if mask == t.gates {
            return;
        }
        t.gates = mask;
        // (In what is kept of the zone they tell that a run began here.)
        let mut shut = 0;
        for (bit, id) in &t.doors {
            if mask & bit != 0 {
                self.props.insert(id.clone(), 1);
            } else {
                shut += 1;
            }
        }
        self.set_trial_gates(mask);
        self.log(format!("[trial] gates open {mask:#x}, {shut} shut"));
    }

    fn trial_finished(&mut self) {
        if let Some(t) = &self.trial {
            let r = &t.run;
            let line = format!(
                "[trial] finished: {} in {:.1}s falls={} bonus={} party={}",
                t.room.title(),
                r.secs,
                r.falls,
                r.bonus(),
                r.party
            );
            self.log(line);
        }
    }

    /// The run's state for everybody here, said now.
    fn trial_state(&mut self) -> Option<GameEvent> {
        let t = self.trial.as_mut().filter(|_| !self.stale)?;
        t.state_t = 0.0;
        Some(GameEvent::TrialState(t.run.to_snap()))
    }

    fn trial_say(&mut self) {
        if let Some(ev) = self.trial_state() {
            self.say(ev);
        }
    }

    fn trial_notice(&mut self) {
        let players = self.players().min(255) as u8;
        let Some(t) = &mut self.trial else {
            return;
        };
        t.notice_t = 0.0;
        t.notice_phase = Some(t.run.phase);
        let ev = GameEvent::TrialNotice {
            zone: self.zone.id.clone(),
            kind: t.room.kind.num(),
            phase: t.run.phase.num(),
            players,
        };
        self.world_say(ev);
    }

    /// Developer tools: the run goes by the rules for one player (`solo`), for two (`party`), or for as
    /// many as are here (`none`).
    pub(super) fn trial_dev(&mut self, by: PlayerId, args: &[&str]) -> Result<String, String> {
        let t = (self.trial.as_mut()).ok_or("trial_rules: this is no trial")?;
        let (rules, what) = match args.first().copied() {
            Some("solo") => (Some(1), "for one player"),
            Some("party") => (Some(2), "for two players"),
            Some("none") => (None, "for as many as are here"),
            _ => return Err("trial_rules: expected solo, party or none".to_owned()),
        };
        t.rules = rules.map(|n| (by, n));
        Ok(format!("the rules {what}"))
    }

    /// Whoever wanted those rules has left, or may not use the developer tools any more.
    pub(super) fn trial_dev_ends(&mut self, by: PlayerId) {
        let wanted = |t: &&mut Trial| t.rules.is_some_and(|r| r.0 == by);
        if let Some(t) = self.trial.as_mut().filter(wanted) {
            t.rules = None;
            self.log("[dev] the trial's rules are for as many as are here again");
        }
    }

    /// Developer tools: the running trial's clock reads `to` (seconds).
    pub(super) fn trial_time(&mut self, to: f32) -> Result<String, String> {
        let run = self.trial.as_mut().map(|t| &mut t.run);
        let run = run
            .filter(|r| r.phase == Phase::Running)
            .ok_or("trialtime: no trial is running")?;
        // (The next wave is due at a run time: it keeps its distance.)
        run.stage_at += to - run.secs;
        run.secs = to;
        Ok(format!("the trial's clock reads {}", tr::clock(to)))
    }

    /// How the trial stands. (`None` too for one that was given up.)
    pub fn trial(&self) -> Option<TrialSnap> {
        let t = self.trial.as_ref().filter(|_| !self.stale)?;
        Some(t.run.to_snap())
    }
}

impl Trial {
    /// Somebody's first state here: whoever is down already fell before, and that was counted.
    fn meet(&mut self, id: PlayerId, seen: bool, stands: bool) {
        if seen && self.met.insert(id) && !stands {
            self.down.insert(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::scene::*;
    use super::*;
    use crate::trials::{COUNTDOWN, FLAME_FALL, FLAME_HIT};
    use crate::zone_sim::Out;

    fn room(kind: TrialKind, players: u32) -> ZoneSim {
        let mut z = fresh(&RunId::new(kind, 7, 20, 0).zone_id(), 0, 0, None);
        party(&mut z, players);
        z
    }

    fn act(z: &mut ZoneSim, id: u32, act: Act, pos: V2) {
        let act = act.num();
        let pos = pos.arr();
        z.trial_hears(PlayerId(id), &GameEvent::TrialAct { act, arg: 0, pos });
    }

    fn run(z: &ZoneSim) -> &Run {
        &z.trial.as_ref().expect("a trial").run
    }

    fn begun(kind: TrialKind, players: u32) -> ZoneSim {
        let mut z = room(kind, players);
        act(&mut z, 1, Act::Begin, V2::ZERO);
        assert_eq!(run(&z).phase, Phase::Countdown);
        let out = plays(&mut z, COUNTDOWN + 0.1);
        assert_eq!(run(&z).phase, Phase::Running);
        let line = format!("with {players} player(s)");
        assert_eq!(logged(&out, &line), 1);
        z
    }

    fn states(out: &[Out]) -> Vec<TrialSnap> {
        heard(out)
            .filter_map(|e| match e {
                GameEvent::TrialState(s) => Some(s.clone()),
                _ => None,
            })
            .collect()
    }

    /// Player `id` takes the lantern where it lies.
    fn takes(z: &mut ZoneSim, id: u32) {
        let at = run(z).item;
        stands(z, id, at);
        act(z, id, Act::Take, at);
        assert_eq!(run(z).carrier, Some(PlayerId(id)));
    }

    fn altar(z: &ZoneSim) -> V2 {
        z.trial.as_ref().unwrap().altar
    }

    #[test]
    fn a_lantern_is_carried_to_its_altar() {
        for n in [1, 2, 4] {
            let mut z = begun(TrialKind::Lantern, n);
            assert_eq!(z.trial.as_ref().unwrap().gates, 1);
            takes(&mut z, n);
            let start = run(&z).item;
            // Not from afar, whatever they say, and not by who doesn't carry it.
            let (at, there) = (start + V2::new(40.0, 0.0), altar(&z));
            stands(&mut z, n, at);
            act(&mut z, n, Act::Deliver, there);
            if n > 1 {
                stands(&mut z, 1, there);
                act(&mut z, 1, Act::Deliver, there);
            }
            assert_eq!(run(&z).phase, Phase::Running);
            act(&mut z, n, Act::BearerHit, at);
            stands(&mut z, n, there);
            z.take_out();
            act(&mut z, n, Act::Deliver, there);
            let out = plays(&mut z, 0.1);
            assert_eq!(logged(&out, "[trial] finished: "), 1);
            let last = states(&out).pop().expect("the state");
            assert_eq!(last.phase, Phase::Done.num());
            assert_eq!((last.party, last.meter), (n as u8, 100 - FLAME_HIT));
            let told = |o: &Out| {
                matches!(o, Out::World(PlayerId(1), GameEvent::TrialNotice { phase: 3, players, .. })
                    if u32::from(*players) == n)
            };
            assert_eq!(out.iter().filter(|o| told(o)).count(), 1);
            // Done stays done, and its clock stands.
            let secs = run(&z).secs;
            assert_eq!(logged(&plays(&mut z, 5.0), "[trial] finished"), 0);
            assert_eq!(run(&z).secs, secs);
        }
    }

    #[test]
    fn a_bearer_who_falls_or_leaves_drops_the_lantern() {
        let mut z = begun(TrialKind::Lantern, 2);
        takes(&mut z, 1);
        let at = run(&z).item + V2::new(200.0, 0.0);
        stands(&mut z, 1, at);
        falls(&mut z, 1);
        assert_eq!((run(&z).carrier, run(&z).item), (None, at));
        assert_eq!((run(&z).falls, run(&z).flame), (1, 100 - FLAME_FALL));
        // Their own game asks for that too, and they bleed out: one fall.
        let drop = GameEvent::TrialAct {
            act: Act::Drop.num(),
            arg: 1,
            pos: at.arr(),
        };
        z.trial_hears(PlayerId(1), &drop);
        z.trial_hears(PlayerId(1), &GameEvent::PlayerDied);
        assert_eq!((run(&z).falls, run(&z).flame), (1, 100 - FLAME_FALL));
        z.trial_hears(PlayerId(1), &GameEvent::PlayerRespawned);
        falls(&mut z, 1);
        assert_eq!(run(&z).falls, 2);

        takes(&mut z, 2);
        let at = at + V2::new(100.0, -20.0);
        stands(&mut z, 2, at);
        z.take_out();
        leaves(&mut z, 2);
        assert_eq!((run(&z).carrier, run(&z).item), (None, at));
        let out = z.take_out();
        assert_eq!(logged(&out, "the bearer #2 left: lantern dropped at"), 1);
        assert_eq!(states(&out).len(), 1);
    }

    /// Players stand on every plate of a lock, or run from one to the next.
    fn opens(z: &mut ZoneSim, lock: u8, players: u32) {
        let t = z.trial.as_ref().unwrap();
        let of: Vec<V2> = (t.plates.iter())
            .filter(|p| p.lock == lock)
            .map(|p| p.pos)
            .collect();
        for at in of.chunks(players as usize) {
            for (id, at) in (1..).zip(at) {
                stands(z, id, *at);
            }
            plays(z, 1.0);
        }
    }

    #[test]
    fn the_vault_opens_lock_by_lock() {
        for n in [1, 2, 4] {
            let mut z = begun(TrialKind::Plates, n);
            let last = z.trial.as_ref().unwrap().plates.iter().map(|p| p.lock);
            let last = last.max().unwrap();
            for lock in 1..=last {
                assert_eq!(run(&z).phase, Phase::Running);
                opens(&mut z, lock, n);
                assert_ne!(run(&z).open & (1 << lock), 0, "lock {lock} with {n}");
                assert_eq!(z.trial.as_ref().unwrap().gates, run(&z).gates());
            }
            assert_eq!(run(&z).phase, Phase::Done);
            assert_eq!(run(&z).misses, 0);
        }
    }

    #[test]
    fn a_plate_holds_a_moment_and_then_lets_go() {
        let mut z = begun(TrialKind::Plates, 2);
        let (one, away) = (z.trial.as_ref().unwrap().plates[0].pos, z.zone.spawn);
        stands(&mut z, 1, one);
        plays(&mut z, 0.5);
        stands(&mut z, 1, away);
        plays(&mut z, tr::plate_latch(2) - 0.2);
        assert!(run(&z).timers[0] > 0.0);
        let out = plays(&mut z, 0.4);
        assert_eq!((run(&z).timers[0], run(&z).misses), (0.0, 1));
        assert_eq!(logged(&out, "a plate's hold ran out (misses 1)"), 1);
        // Nobody holds a plate lying down.
        stands(&mut z, 1, one);
        falls(&mut z, 1);
        plays(&mut z, 0.5);
        assert_eq!(run(&z).timers[0], 0.0);
        // Alone one has the time to run, whatever number is there: a developer's rules.
        z.trial_dev(PlayerId(2), &["solo"]).unwrap();
        stands(&mut z, 2, one);
        plays(&mut z, 0.1);
        assert_eq!(run(&z).timers[0], tr::plate_latch(1));
        // They end with whoever asked for them, and with nobody else.
        let rules = |z: &ZoneSim| z.trial.as_ref().unwrap().rules;
        z.dev_ends(PlayerId(1));
        assert_eq!(rules(&z), Some((PlayerId(2), 1)));
        z.dev_ends(PlayerId(2));
        assert_eq!(rules(&z), None);
        z.trial_dev(PlayerId(2), &["party"]).unwrap();
        leaves(&mut z, 2);
        assert_eq!(rules(&z), None);
    }

    fn wave(z: &ZoneSim) -> Vec<Vec<u32>> {
        let t = z.trial.as_ref().unwrap();
        tr::wave_tethers(&t.slots, t.run.stage, t.run.size.into())
    }

    #[test]
    fn tethers_are_felled_wave_by_wave() {
        for n in [1, 2, 4] {
            let mut z = begun(TrialKind::Linked, n);
            let waves = tr::link_waves(n as u8);
            for w in 1..=waves {
                assert_eq!((run(&z).phase, run(&z).stage), (Phase::Running, w));
                let out = plays(&mut z, tr::WAVE_GAP + 0.1);
                assert_eq!(logged(&out, &format!("[trial] wave {w}: ")), 1);
                let all: BTreeSet<u32> = wave(&z).concat().into_iter().collect();
                let up = z.foes.values().filter(|f| f.alive()).count();
                assert_eq!(up, all.len(), "wave {w} with {n}");
                for e in all {
                    fell(&mut z, e);
                }
                plays(&mut z, 0.1);
            }
            assert_eq!(run(&z).phase, Phase::Done);
            assert_eq!(run(&z).misses, 0);
        }
    }

    #[test]
    fn who_falls_alone_of_a_tether_rises_again() {
        let mut z = begun(TrialKind::Linked, 2);
        plays(&mut z, 1.1);
        let one = wave(&z)[0][0];
        fell(&mut z, one);
        plays(&mut z, tr::link_window(2) - 0.1);
        let foe = |z: &ZoneSim| z.foes[&EntityId(one)].alive();
        assert!(!foe(&z));
        let out = plays(&mut z, 0.3);
        assert!(foe(&z));
        assert_eq!(run(&z).misses, 1);
        assert_eq!(logged(&out, "a tether's window ran out: 1 rose"), 1);
    }

    #[test]
    fn a_run_goes_on_from_any_phase() {
        // The lobby and the countdown.
        let mut z = room(TrialKind::Lantern, 1);
        let mut z2 = going(&z);
        assert!(!z2.stale() && run(&z2).phase == Phase::Lobby);
        assert_eq!(logged(&plays(&mut z2, 1.0), "[trial]"), 1, "nobody is here");
        act(&mut z, 1, Act::Begin, V2::ZERO);
        plays(&mut z, 1.0);
        let mut z = going(&z);
        party(&mut z, 1);
        plays(&mut z, COUNTDOWN - 1.1);
        assert_eq!(run(&z).phase, Phase::Countdown);
        plays(&mut z, 0.2);
        assert_eq!(run(&z).phase, Phase::Running);

        // The lantern carried by somebody who doesn't come back lies where they were.
        takes(&mut z, 1);
        let at = run(&z).item + V2::new(300.0, -40.0);
        stands(&mut z, 1, at);
        falls(&mut z, 1);
        z.trial_hears(PlayerId(1), &GameEvent::PlayerRespawned);
        takes(&mut z, 1);
        plays(&mut z, 0.1);
        let was = run(&z).clone();
        let mut same = going(&z);
        party(&mut same, 1);
        assert_eq!(same.trial.as_ref().unwrap().gates, 1);
        assert_eq!(run(&same), &was);
        let mut z = going(&z);
        enters(&mut z, 9, Default::default());
        let out = plays(&mut z, DT);
        assert_eq!(logged(&out, "[trial] started"), 0);
        assert_eq!((run(&z).carrier, run(&z).item), (None, at));
        assert_eq!((run(&z).falls, run(&z).flame), (was.falls, was.flame));

        // Who lay there already doesn't fall again.
        let mut z = going(&z);
        enters(&mut z, 9, Default::default());
        let st = coop_protocol::PlayerState {
            anim: coop_protocol::AnimState::Downed,
            ..Default::default()
        };
        z.state(PlayerId(9), &st);
        plays(&mut z, 0.1);
        z.trial_hears(PlayerId(9), &GameEvent::PlayerDied);
        assert_eq!(run(&z).falls, was.falls);

        // Done: nobody finishes it twice.
        takes(&mut z, 9);
        let there = altar(&z);
        stands(&mut z, 9, there);
        act(&mut z, 9, Act::Deliver, there);
        let secs = run(&z).secs;
        let mut z = going(&z);
        party(&mut z, 1);
        assert_eq!(logged(&plays(&mut z, 3.0), "[trial] finished"), 0);
        assert_eq!((run(&z).phase, run(&z).secs), (Phase::Done, secs));
    }

    #[test]
    fn locks_and_waves_go_on_where_they_were() {
        let mut z = begun(TrialKind::Plates, 1);
        opens(&mut z, 1, 1);
        let two = z.trial.as_ref().unwrap().plates.clone();
        let two: Vec<V2> = two.iter().filter(|p| p.lock == 2).map(|p| p.pos).collect();
        stands(&mut z, 1, two[0]);
        plays(&mut z, 0.1);
        let mut z = going(&z);
        assert_eq!(z.trial.as_ref().unwrap().gates, 0b11);
        party(&mut z, 1);
        stands(&mut z, 1, two[1]);
        let out = plays(&mut z, 0.1);
        assert_eq!((run(&z).open, run(&z).misses), (0b110, 0));
        assert_eq!(logged(&out, "[trial] lock"), 1);

        let mut z = begun(TrialKind::Linked, 2);
        plays(&mut z, 1.1);
        let first = wave(&z);
        fell(&mut z, first[0][0]);
        plays(&mut z, 1.0);
        let left = run(&z).timers[0];
        let mut z = going(&z);
        party(&mut z, 2);
        let out = plays(&mut z, 0.1);
        assert_eq!(logged(&out, "[trial] wave"), 0, "it is not woken again");
        assert!((left - run(&z).timers[0] - 0.1).abs() < 0.02);
        fell(&mut z, first[0][1]);
        plays(&mut z, 0.1);
        assert_eq!((run(&z).stage, run(&z).misses), (2, 0));
    }

    #[test]
    fn a_run_everybody_left_cant_go_on() {
        for kind in TrialKind::ALL {
            // One that waits in its lobby can, and a new one.
            let z = room(kind, 1);
            assert!(!z.stale() && !left(&z).stale(), "{kind:?}");
            let mut z = left(&begun(kind, 1));
            assert!(z.stale() && z.trial().is_none(), "{kind:?}");
            party(&mut z, 1);
            act(&mut z, 1, Act::Begin, V2::ZERO);
            falls(&mut z, 1);
            let out = plays(&mut z, 20.0);
            assert!(states(&out).is_empty());
            assert!(!out.iter().any(|o| matches!(o, Out::World(..))));
            assert_eq!(run(&z).phase, Phase::Lobby);
            // Nor by way of a zone made again.
            assert!(going(&z).stale());
        }
        // A foe felled in the lobby is enough.
        let mut z = room(TrialKind::Lantern, 1);
        fell(&mut z, 0);
        assert!(left(&z).stale());
    }

    #[test]
    fn states_and_notices_keep_their_rhythm() {
        let mut z = room(TrialKind::Lantern, 2);
        assert_eq!(states(&z.take_out()).len(), 2, "to everyone who comes");
        let notices = |out: &[Out]| out.iter().filter(|o| matches!(o, Out::World(..))).count();
        let out = plays(&mut z, 10.1);
        assert_eq!((states(&out).len(), notices(&out)), (5, 1));
        assert_eq!(notices(&plays(&mut z, 10.0)), 1);
        z.trial_roster();
        assert_eq!(notices(&plays(&mut z, 0.1)), 1);
        act(&mut z, 2, Act::Begin, V2::ZERO);
        let out = z.take_out();
        assert!(
            out.iter()
                .any(|o| matches!(o, Out::Answer(PlayerId(2), GameEvent::TrialState(_))))
        );
        // Rung twice: once.
        act(&mut z, 1, Act::Begin, V2::ZERO);
        assert!(z.take_out().is_empty());
        assert_eq!(notices(&plays(&mut z, 0.1)), 1);
    }

    #[test]
    fn nonsense_changes_nothing() {
        let mut z = begun(TrialKind::Lantern, 2);
        takes(&mut z, 1);
        let was = run(&z).clone();
        let there = altar(&z);
        z.take_out();
        // Somebody who isn't here, and one who was never seen.
        enters(&mut z, 5, Default::default());
        z.take_out();
        for id in [2, 5, 77, u32::MAX] {
            for a in 0..=u8::MAX {
                for pos in [there.arr(), [f32::NAN, 0.0], [f32::INFINITY, f32::MIN]] {
                    let ev = GameEvent::TrialAct {
                        act: a,
                        arg: u32::MAX,
                        pos,
                    };
                    z.trial_hears(PlayerId(id), &ev);
                }
            }
        }
        z.trial_hears(PlayerId(77), &GameEvent::PlayerDied);
        assert!(z.take_out().is_empty());
        assert_eq!(run(&z), &was);
        // The bearer, from nowhere: they are where they were seen.
        act(&mut z, 1, Act::Deliver, V2::new(f32::NAN, f32::NAN));
        assert_eq!(run(&z).phase, Phase::Running);
        act(&mut z, 1, Act::Drop, V2::new(f32::NAN, f32::NAN));
        assert_eq!(run(&z).item, was.item);
        takes(&mut z, 1);
        stands(&mut z, 1, V2::new(f32::NAN, f32::INFINITY));
        plays(&mut z, 0.1);
        leaves(&mut z, 1);
        assert_eq!(run(&z).item, was.item);

        // A snapshot of another trial, and one that makes no sense.
        let mut snap = begun(TrialKind::Linked, 1).trial().unwrap();
        assert!(
            going_with(&room(TrialKind::Lantern, 1), Some(&snap), None)
                .trial()
                .is_some()
        );
        snap.item = [f32::NAN; 2];
        snap.secs = f32::NAN;
        snap.stage_at = f32::INFINITY;
        (snap.stage, snap.size, snap.open) = (255, 255, u32::MAX);
        snap.timers = vec![u16::MAX; 300];
        let mut z = going_with(&room(TrialKind::Linked, 1), Some(&snap), None);
        party(&mut z, 1);
        plays(&mut z, 1.0);
        assert!(finite(run(&z).item));
    }
}
