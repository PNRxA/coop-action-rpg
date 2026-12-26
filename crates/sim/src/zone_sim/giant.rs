//! The giant at its landing (rules: [`crate::giant`]): the fight's state is decided here alone. Players ask with
//! `GiantAct` and hear `GiantState`; the world hears `GiantNotice`. Its parts, and the ravels that sleep in its beard, are foes of
//! the zone; here they are put where it has them.

use std::collections::BTreeSet;

use super::foes::SpawnInfo;
use super::{From, ZoneSim};
use crate::dusk::foe_level_at;
use crate::enemy_ai::{kind_id, projectile_def, projectile_id};
use crate::giant::fight::{COMING, Did, Fight, Now, One};
use crate::giant::{
    Act, Ground, Part, RAVEL_BASE, RAVELS, Stage, calls, crew, is_its, is_landing, is_ravel, pose,
};
use crate::math::V2;
use crate::projectile::lob_velocity;
use coop_protocol::{EntityId, GameEvent, GiantSnap, PlayerId};

/// Its state is said this often, whatever happens, and the world hears of it this often while it is about (s).
const STATE_EVERY: f32 = 2.0;
const NOTICE_EVERY: f32 = 15.0;
const LOG_EVERY: f32 = 5.0;
/// A fight that everybody has left goes on if somebody is back within this time (s): a lost connection, a restart.
const HELD: f32 = 90.0;
/// Masonry that falls stands marked for so long, and comes from so high.
const WRECK_DELAY: f32 = 1.15;
const WRECK_GAP: f32 = 0.09;
const WRECK_HEIGHT: f32 = 230.0;

pub struct Giant {
    fight: Fight,
    /// Who lies there: a fall counts once.
    down: BTreeSet<PlayerId>,
    people: Vec<One>,
    /// Where those stand whom ravels go for.
    busy: Vec<V2>,
    /// Something has changed that everybody has to know.
    says: bool,
    state_t: f32,
    notice_t: f32,
    log_t: f32,
}

fn finite(p: V2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

impl ZoneSim {
    /// The zone is made: if it is the landing, the giant is as `from` has it.
    pub(super) fn giant_new(&mut self, from: &From) {
        if !is_landing(&self.zone.id) {
            return;
        }
        let Some(g) = Ground::of(&self.zone) else {
            self.log("[giant] this landing lacks its lamp, its bell or a winch");
            return;
        };
        let seed = self.hits.dice();
        let snap = match from {
            From::Fresh => None,
            // (A rest while nobody was here has made the zone anew.)
            From::Memory { kept, empty_secs } => {
                let none = kept.entities.is_empty();
                kept.giant.as_ref().map(|s| kept_for(s, *empty_secs, none))
            }
            From::Going { kept, .. } => kept.giant.clone(),
        };
        let fight = Fight::from(snap.unwrap_or_default(), g, seed);
        let level = foe_level_at(&self.zone.id, self.dusk);
        let info = SpawnInfo {
            level,
            summon_only: true,
            ..Default::default()
        };
        let bounds = self.foe_bounds();
        let parts = Part::ALL.map(|p| (p.id(), p.kind()));
        let ravels = (0..RAVELS).map(|n| (EntityId(RAVEL_BASE + n), "ravel"));
        for (id, kind) in parts.into_iter().chain(ravels) {
            if let Some(kind) = kind_id(kind) {
                self.foe_add(id, kind, g.lamp(), info, bounds);
            }
        }
        self.log(format!(
            "[giant] the landing: {:?}, fight {}, level {level}",
            fight.stage(),
            fight.s.fight
        ));
        self.giant = Some(Giant {
            fight,
            down: BTreeSet::new(),
            people: Vec::new(),
            busy: Vec::new(),
            says: false,
            state_t: 0.0,
            notice_t: 0.0,
            log_t: 0.0,
        });
    }

    /// The world is darker or lighter now: whatever it has here is made anew by that. (Nobody changes it in a fight. Should it
    /// happen all the same, the fight goes on as it was.)
    pub(super) fn giant_darker(&mut self) {
        if self
            .giant
            .as_ref()
            .is_some_and(|g| !g.fight.stage().fights())
        {
            let kept = self.kept();
            self.giant_new(&From::Going {
                kept: &kept,
                trial: None,
                event: None,
                scale: 1,
            });
        }
    }

    /// Everything else of the zone is taken up: nothing is left of a fight that isn't held on to.
    pub(super) fn giant_begins(&mut self) {
        if self
            .giant
            .as_ref()
            .is_some_and(|g| !g.fight.stage().fights())
        {
            let its = |(id, f): (EntityId, &mut super::Foe)| {
                if is_its(id) && f.alive() {
                    f.despawn();
                }
            };
            self.foes.iter_mut().map(|(id, f)| (*id, f)).for_each(its);
        }
    }

    /// Where those stand who turn a winch or carry a lantern.
    pub(super) fn giant_busy(&self) -> impl Iterator<Item = V2> + '_ {
        self.giant.iter().flat_map(|g| g.busy.iter().copied())
    }

    pub(super) fn giant_enters(&mut self, _id: PlayerId) {
        self.giant_say();
    }

    pub(super) fn giant_leaves(&mut self, id: PlayerId, feet: V2) {
        if let Some(g) = &mut self.giant {
            g.down.remove(&id);
            let mut did = Vec::new();
            g.fight.left(id, feet, &mut did);
            self.giant_does(did);
        }
    }

    pub(super) fn giant_hears(&mut self, from: PlayerId, ev: &GameEvent) {
        let (Some(g), Some(p)) = (&mut self.giant, self.people.get(&from)) else {
            return;
        };
        let feet = p.feet;
        let seen = p.st.is_some() && finite(feet);
        let mut did = Vec::new();
        match *ev {
            GameEvent::PlayerDowned { .. } | GameEvent::PlayerDied => {
                if seen && g.down.insert(from) {
                    g.fight.fell(from, feet, &mut did);
                }
            }
            GameEvent::PlayerRevived { .. } | GameEvent::PlayerRespawned => {
                g.down.remove(&from);
            }
            GameEvent::GiantAct { act, arg, .. } if seen => {
                let one = One {
                    id: from,
                    feet,
                    stands: p.stands(),
                };
                match Act::from_num(act) {
                    Some(Act::Call) => {
                        self.giant_called(Some(from));
                        return;
                    }
                    Some(act) => {
                        g.fight.act(one, act, arg, &mut did);
                    }
                    None => {}
                }
            }
            _ => {}
        }
        self.giant_does(did);
    }

    /// It is called, by somebody who stands here or by the clock.
    fn giant_called(&mut self, by: Option<PlayerId>) {
        let unix = self.clock.unix;
        let hurry = self.hooks.giant_in;
        let Some(g) = &mut self.giant else {
            return;
        };
        let mut did = Vec::new();
        if g.fight.call(unix, by, &mut did) {
            if let Some(secs) = hurry {
                g.fight.s.t = secs.min(COMING);
            }
            g.down.clear();
            (g.state_t, g.notice_t) = (0.0, 0.0);
        }
        self.giant_does(did);
    }

    pub(super) fn giant_tick(&mut self, dt: f32) {
        if self.giant.is_none() || self.people.is_empty() {
            return;
        }
        // By the clock, if somebody is here.
        let every = self.hooks.giant_every.unwrap_or(calls::EVERY);
        let (slot, when) = calls::at(self.clock.unix, every);
        if let Some(g) = &mut self.giant
            && matches!(when, calls::When::Here(_))
            && g.fight.stage() == Stage::Calm
            && g.fight.s.slot != slot
        {
            g.fight.s.slot = slot;
            self.giant_called(None);
        }
        let windups = self.windups();
        let Some(mut g) = self.giant.take() else {
            return;
        };
        g.fight.windups = windups.clamp(1.0, 2.0);
        g.fight.light = 1.0 / self.hooks.giant_hold.unwrap_or(1.0).clamp(0.05, 1.0);
        g.people.clear();
        let here = self.people.iter();
        let here = here.filter(|(_, p)| p.st.is_some() && finite(p.feet));
        g.people.extend(here.map(|(id, p)| One {
            id: *id,
            feet: p.feet,
            stands: p.stands(),
        }));
        let left = Part::ALL.map(|p| {
            let f = self.foes.get(&p.id());
            f.map_or(0.0, |f| f.brain.hp as f32 / f.brain.max_hp.max(1) as f32)
        });
        let ravels = self.foes.range(EntityId(RAVEL_BASE)..);
        let ravels = ravels.take_while(|(id, _)| is_ravel(**id));
        let now = Now {
            people: &g.people,
            left,
            ravels: ravels.filter(|(_, f)| f.alive()).count(),
        };
        let mut did = Vec::new();
        g.fight.tick(dt, &now, &mut did);
        g.busy.clear();
        let busy = g.people.iter().filter(|p| p.stands && g.fight.busy(p.id));
        g.busy.extend(busy.map(|p| p.feet));
        (g.state_t, g.notice_t, g.log_t) = (g.state_t + dt, g.notice_t + dt, g.log_t + dt);
        let busy = g.fight.stage().busy();
        if busy && g.state_t >= STATE_EVERY && !did.contains(&Did::Say) {
            did.push(Did::Say);
        }
        if busy && g.notice_t >= NOTICE_EVERY && !did.contains(&Did::Tell) {
            did.push(Did::Tell);
        }
        if g.fight.stage().fights() && g.fight.s.t > 0.5 && g.log_t >= LOG_EVERY {
            g.log_t = 0.0;
            let s = &g.fight.s;
            let hold = crate::giant::hold(s, |p| left[p as usize]);
            did.push(Did::Log(format!(
                "[giant] status {:?} t={:.0} secs={:.0} hold={:.0}% crew={:.1} flame={} fed={}/{} \
                 winch={:?} lanterns={} ravels={}",
                g.fight.stage(),
                s.t,
                s.secs,
                hold * 100.0,
                g.fight.crew(),
                s.flame,
                s.fed,
                s.need,
                s.winch,
                s.lanterns.len(),
                now.ravels,
            )));
        }
        self.giant = Some(g);
        self.giant_does(did);
        self.giant_places();
        if self.giant.as_ref().is_some_and(|g| g.says) {
            self.giant_say();
        }
    }

    /// Its parts go where it has them, as strong as it is for so many.
    fn giant_places(&mut self) {
        let Some(g) = &self.giant else {
            return;
        };
        let (s, ground) = (&g.fight.s, &g.fight.g);
        let over = g.fight.stage() == Stage::Over;
        let mul = crew::health(g.fight.crew()) * self.hooks.giant_hold.unwrap_or(1.0);
        for p in Part::ALL {
            let Some(f) = self.foes.get_mut(&p.id()) else {
                continue;
            };
            if !f.alive() {
                continue;
            }
            let n = p as usize;
            f.brain.w = g.fight.gives[n].round().clamp(1.0, 255.0) as u8;
            match pose::part(s, ground, p) {
                Some(r) => {
                    f.brain.k = 0;
                    f.brain.bulk = Some(r.size);
                    f.body.size = r.size;
                    f.body.feet = V2::new(r.center().x, r.pos.y + r.size.y);
                }
                None => f.brain.k = 1,
            }
            let max = (f.brain.base_max_hp() as f32 * mul * crew::share(p, over)).round() as i32;
            if max != f.brain.max_hp {
                f.rescale(max);
            }
        }
    }

    fn giant_does(&mut self, did: Vec<Did>) {
        for d in did {
            match d {
                Did::Up(p) => {
                    if let Some(f) = self.foes.get_mut(&p.id()) {
                        f.activate(f.feet());
                        f.statuses.clear();
                    }
                    self.giant_places();
                    self.urgent = true;
                }
                Did::Gone(p) => self.giant_away(p.id()),
                Did::Ravels(at) => self.giant_ravels(&at),
                Did::RavelsGone => {
                    for n in 0..RAVELS {
                        self.giant_away(EntityId(RAVEL_BASE + n));
                    }
                }
                Did::Flicked { side, from, at } => {
                    let kind = projectile_id("fathom_stone");
                    let gravity = projectile_def(kind).map_or(300.0, |d| d.gravity);
                    let vel = lob_velocity(from, at, gravity, 190.0, 0.7, 1.7);
                    self.fire(Part::knot(side).id(), kind, from, vel, 0.0);
                }
                Did::Shed(spots) => {
                    let kind = projectile_id("fathom_wreck");
                    for (n, p) in spots.into_iter().enumerate() {
                        let from = p - V2::new(0.0, WRECK_HEIGHT);
                        let delay = WRECK_DELAY * self.windups() + n as f32 * WRECK_GAP;
                        self.fire(Part::Line.id(), kind, from, V2::ZERO, delay);
                    }
                }
                // (Once a step, whatever happened in it: players can ask for a lot.)
                Did::Say => {
                    if let Some(g) = &mut self.giant {
                        g.says = true;
                    }
                }
                Did::Tell => self.giant_tell(),
                Did::Log(line) => self.log(line),
            }
        }
    }

    fn giant_away(&mut self, id: EntityId) {
        if let Some(f) = self.foes.get_mut(&id).filter(|f| f.alive()) {
            f.despawn();
            self.urgent = true;
        }
    }

    /// Ravels climb out of its beard.
    fn giant_ravels(&mut self, at: &[V2]) {
        let mut n = 0;
        for id in (0..RAVELS).map(|n| EntityId(RAVEL_BASE + n)) {
            let Some(p) = at.get(n) else {
                break;
            };
            // (One that has just fallen lies there yet.)
            let free = |f: &&mut super::Foe| !f.alive() && (f.dead_t > 1.5 || !f.seen);
            if let Some(f) = self.foes.get_mut(&id).filter(free) {
                f.activate(*p);
                f.brain.rouse();
                n += 1;
            }
        }
        if n > 0 {
            self.log(format!("[giant] {n} ravel(s) climb out"));
        }
    }

    fn giant_say(&mut self) {
        if let Some(g) = &mut self.giant {
            (g.state_t, g.says) = (0.0, false);
            let s = g.fight.s.clone();
            self.say(GameEvent::GiantState(Box::new(s)));
        }
    }

    fn giant_tell(&mut self) {
        let players = self.players().min(255) as u8;
        if let Some(g) = &mut self.giant {
            g.notice_t = 0.0;
            let s = &g.fight.s;
            let secs = if s.stage == Stage::Coming.num() {
                s.t
            } else {
                s.secs
            };
            let ev = GameEvent::GiantNotice {
                stage: s.stage,
                secs: secs as u16,
                players,
                slot: s.slot,
            };
            self.world_say(ev);
        }
    }

    /// How it stands. (`None`: this isn't its landing.)
    pub fn giant(&self) -> Option<GiantSnap> {
        self.giant.as_ref().map(|g| g.fight.s.clone())
    }

    /// Developer tools: `giant call`, `giant now`, `giant next` (what holds in this part comes undone), `giant flare`, `giant out`.
    pub(super) fn giant_dev(&mut self, args: &[&str]) -> Result<String, String> {
        if self.giant.is_none() {
            return Err("giant: this isn't the Lowest Landing".to_owned());
        }
        match args.first().copied() {
            Some("call") => {
                self.giant_called(Some(PlayerId::ZONE));
                Ok("it is on its way".to_owned())
            }
            Some("now") => {
                self.giant_called(Some(PlayerId::ZONE));
                if let Some(g) = &mut self.giant {
                    g.fight.hurry();
                }
                Ok("it is here".to_owned())
            }
            Some(how @ ("next" | "flare" | "out")) => {
                let Some(g) = self.giant.as_mut().filter(|g| g.fight.stage().fights()) else {
                    return Err("giant: there is no fight".to_owned());
                };
                let mut did = Vec::new();
                match how {
                    "next" => {
                        g.fight.next();
                        for p in Part::ALL {
                            if p.stage() == g.fight.stage() {
                                did.push(Did::Gone(p));
                            }
                        }
                    }
                    "flare" => g.fight.flares(&mut did),
                    _ => g.fight.lamp_out(),
                }
                self.giant_does(did);
                Ok(format!("giant: {how}"))
            }
            _ => Err("giant: expected call, now, next, flare or out".to_owned()),
        }
    }
}

/// The giant as it stands after nobody was here for `empty` seconds. `none`: its zone has no foes any more.
fn kept_for(s: &GiantSnap, empty: f32, none: bool) -> GiantSnap {
    if s.stage == Stage::Coming.num() {
        // It goes on coming meanwhile, and waits a little for whoever wanted to be back by then.
        if empty < s.t + HELD {
            let t = (s.t - empty).max(3.0);
            return GiantSnap { t, ..s.clone() };
        }
        // (Nobody has seen it: by the clock it may come yet, as long as it waits.)
        let again = u64::from(s.by.is_none());
        return calm(s.slot.saturating_sub(again));
    }
    if empty < HELD && !none {
        s.clone()
    } else {
        calm(s.slot)
    }
}

/// Nobody has called it since.
fn calm(slot: u64) -> GiantSnap {
    GiantSnap {
        slot,
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "giant_tests.rs"]
mod tests;
