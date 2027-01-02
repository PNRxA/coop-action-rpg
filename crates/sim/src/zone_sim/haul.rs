//! The lamp cart on its road (rules: [`crate::haul`]): the journey's state is decided here alone. Players ask with `HaulAct` and
//! hear `HaulState`; the world hears `HaulNotice`. What comes out of the dark are foes that sleep in the road until they are wanted.

use std::collections::BTreeSet;

use super::{From, ZoneSim};
use crate::haul::run::{Act, Comes, Did, Now, One, Run, Stage};
use crate::haul::{HELD, HaulId, Road, is_road};
use crate::math::V2;
use coop_protocol::{EntityId, GameEvent, HaulSnap, PlayerId};

/// Its state is said this often, whatever happens, and the world hears of it this often (s).
const STATE_EVERY: f32 = 1.0;
const NOTICE_EVERY: f32 = 15.0;
const LOG_EVERY: f32 = 10.0;
/// A foe further than this from the cart is out of the journey (px).
const ASTRAY: f32 = 520.0;

pub struct Haul {
    road: Road,
    run: Run,
    down: BTreeSet<PlayerId>,
    people: Vec<One>,
    foes: Vec<V2>,
    says: bool,
    state_t: f32,
    notice_t: f32,
    log_t: f32,
    home_t: f32,
}

fn finite(p: V2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

impl ZoneSim {
    /// The zone is made: if it is a road, its journey begins or goes on from `from`.
    pub(super) fn haul_new(&mut self, from: &From) {
        if !is_road(&self.zone.id) {
            return;
        }
        let Some(id) = HaulId::parse(&self.zone.id) else {
            return;
        };
        let road = Road::build(&id);
        let (snap, over) = match from {
            From::Fresh => (None, false),
            // (Roads are never used again: one that was left too long ago, or of which nothing is known any more, is given up.)
            From::Memory { kept, empty_secs } => match &kept.haul {
                Some(s) if *empty_secs < HELD => (Some(s.clone()), false),
                s => (None, s.is_some() || !kept.entities.is_empty()),
            },
            From::Going { kept, .. } => (kept.haul.clone(), kept.haul.is_none()),
        };
        self.stale = over;
        let seed = self.hits.dice();
        let run = match snap {
            Some(s) => Run::from(s, &road, seed),
            None => Run::new(&road, seed),
        };
        let pieces: Vec<String> = (road.pieces.iter())
            .map(|p| format!("{:?} {}", p.kind, p.shape))
            .collect();
        self.log(format!(
            "[haul] road {} (level {}, {} tiles): {}{}",
            self.zone.id,
            id.level,
            road.zone.width,
            pieces.join(", "),
            if over { "; given up" } else { "" }
        ));
        self.haul = Some(Haul {
            road,
            run,
            down: BTreeSet::new(),
            people: Vec::new(),
            foes: Vec::new(),
            says: true,
            state_t: 0.0,
            notice_t: NOTICE_EVERY,
            log_t: 0.0,
            home_t: 0.0,
        });
        let hurry = self.hooks.haul_hurry.unwrap_or(1.0);
        let skip = self.hooks.haul_stop;
        if let Some(h) = &mut self.haul {
            h.run.hurry = hurry;
            if let Some(i) = skip.filter(|_| h.run.stage() == Stage::Waits) {
                h.run.jump(i, &h.road);
            }
        }
    }

    /// Who is in the world has changed: it hears again of a journey that is under way here.
    pub(super) fn haul_roster(&mut self) {
        if let Some(h) = &mut self.haul {
            h.notice_t = NOTICE_EVERY;
        }
    }

    pub(super) fn haul_enters(&mut self, _id: PlayerId) {
        if let Some(h) = &mut self.haul {
            h.notice_t = NOTICE_EVERY;
        }
        self.haul_say();
    }

    pub(super) fn haul_leaves(&mut self, id: PlayerId, feet: V2) {
        let Some(h) = &mut self.haul else {
            return;
        };
        h.down.remove(&id);
        h.notice_t = NOTICE_EVERY;
        let mut did = Vec::new();
        h.run.left(id, h.road.lands(feet), &mut did);
        self.haul_does(did);
    }

    pub(super) fn haul_hears(&mut self, from: PlayerId, ev: &GameEvent) {
        if self.stale {
            return;
        }
        let (Some(h), Some(p)) = (&mut self.haul, self.people.get(&from)) else {
            return;
        };
        let feet = p.feet;
        let seen = p.st.is_some() && finite(feet);
        let mut did = Vec::new();
        match *ev {
            GameEvent::PlayerDowned { .. } | GameEvent::PlayerDied => {
                if seen && h.down.insert(from) {
                    h.run.fell(from, h.road.lands(feet), &mut did);
                }
            }
            GameEvent::PlayerRevived { .. } | GameEvent::PlayerRespawned => {
                h.down.remove(&from);
            }
            GameEvent::HaulAct { act, arg, .. } if seen => {
                let one = One {
                    id: from,
                    feet,
                    stands: p.stands(),
                    walks: p.walks(),
                };
                if let Some(act) = Act::from_num(act) {
                    h.run.act(one, act, arg, &h.road, &mut did);
                }
            }
            _ => {}
        }
        self.haul_does(did);
    }

    /// One of the foes that sleep in the road.
    fn haul_sleeper(&self, id: EntityId) -> bool {
        (id.0 as usize) < self.ground.spawners.len()
    }

    pub(super) fn haul_tick(&mut self, dt: f32) {
        // (A journey waits while nobody is there.)
        if self.stale || self.people.is_empty() {
            return;
        }
        let Some(mut h) = self.haul.take() else {
            return;
        };
        h.people.clear();
        let here = self.people.iter();
        let here = here.filter(|(_, p)| p.st.is_some() && finite(p.feet));
        h.people.extend(here.map(|(id, p)| One {
            id: *id,
            feet: p.feet,
            stands: p.stands(),
            walks: p.walks(),
        }));
        h.foes.clear();
        let s = &h.run.s;
        let cart = h.road.cart(s.x, s.lift, s.stop);
        h.home_t += dt;
        let homes = h.home_t > 0.5;
        if homes {
            h.home_t = 0.0;
        }
        let n = self.ground.spawners.len();
        for f in self.foes.range_mut(..EntityId(n as u32)).map(|(_, f)| f) {
            if !f.alive() {
                continue;
            }
            let at = f.feet();
            if (at - cart).length() > ASTRAY {
                // Left behind by the light: the dark has it back.
                f.despawn();
                self.urgent = true;
                continue;
            }
            if homes {
                let y = if f.brain.def.flies() {
                    cart.y - 60.0
                } else {
                    at.y
                };
                f.set_home(V2::new(cart.x, y));
            }
            h.foes.push(f.center());
        }
        let was = h.run.stage();
        let mut did = Vec::new();
        let now = Now {
            people: &h.people,
            foes: &h.foes,
        };
        // (A swing, not a blow that lands: thorns strike back for somebody who isn't there, and so does a companion.)
        for (id, _) in self.people.iter().filter(|(_, p)| p.strikes()) {
            h.run.stirs(*id);
        }
        h.run.lasts = self.windups();
        h.run.tick(dt, &now, &h.road, &mut did);
        (h.state_t, h.notice_t, h.log_t) = (h.state_t + dt, h.notice_t + dt, h.log_t + dt);
        let s = &h.run.s;
        if h.state_t >= STATE_EVERY && !did.contains(&Did::Say) && !h.run.stage().over() {
            did.push(Did::Say);
        }
        if h.notice_t >= NOTICE_EVERY && !did.contains(&Did::Tell) {
            did.push(Did::Tell);
        }
        if was == Stage::Rolls && h.log_t >= LOG_EVERY {
            h.log_t = 0.0;
            let at = h.road.piece_at(s.x).map(|(_, p)| p.kind);
            did.push(Did::Log(format!(
                "[haul] status {:?} t={:.0} x={:.0} way={:.0}% in {at:?} v={:.0} lift={:.0} oil={:.0} cold={:.0} stop={} \
                 count={} push={} turn={} hang={} foes={} loads={} lamps={} falls={} here={}",
                h.run.stage(),
                s.secs,
                s.x,
                h.road.way(s.x) * 100.0,
                s.v,
                s.lift,
                s.oil,
                s.cold,
                s.stop,
                s.count,
                s.push.len(),
                s.turn.len(),
                s.hang,
                h.foes.len(),
                s.loads.len(),
                s.lamps.count_ones(),
                s.falls,
                h.people.len()
            )));
        }
        self.haul = Some(h);
        self.haul_does(did);
        if self.haul.as_ref().is_some_and(|h| h.says) {
            self.haul_say();
        }
    }

    fn haul_does(&mut self, did: Vec<Did>) {
        for d in did {
            match d {
                // (Once a step, whatever happened in it.)
                Did::Say => {
                    if let Some(h) = &mut self.haul {
                        h.says = true;
                    }
                }
                Did::Tell => self.haul_tell(),
                Did::Foes(all) => self.haul_foes(&all),
                Did::Calm => {
                    for id in 0..self.ground.spawners.len() as u32 {
                        if let Some(f) = self.foes.get_mut(&EntityId(id)).filter(|f| f.alive()) {
                            f.despawn();
                            self.urgent = true;
                        }
                    }
                }
                Did::Log(line) => self.log(line),
            }
        }
    }

    fn haul_foes(&mut self, all: &[Comes]) {
        for c in all {
            // (One that has just fallen lies there yet.)
            let free = self.foes.iter().find(|(id, f)| {
                self.haul_sleeper(**id)
                    && !f.alive()
                    && (f.dead_t > 1.5 || !f.seen)
                    && f.brain.def.flies() == c.flies
            });
            let Some(id) = free.map(|(id, _)| *id) else {
                continue;
            };
            if let Some(f) = self.foes.get_mut(&id) {
                f.activate(c.at);
                f.set_home(c.at);
                f.statuses.clear();
                f.brain.rouse();
                self.urgent = true;
            }
            self.foe_for_party(id);
        }
    }

    fn haul_say(&mut self) {
        if self.stale {
            return;
        }
        if let Some(h) = &mut self.haul {
            (h.state_t, h.says) = (0.0, false);
            let s = h.run.s.clone();
            self.say(GameEvent::HaulState(Box::new(s)));
        }
    }

    fn haul_tell(&mut self) {
        let players = self.players().min(255) as u8;
        if let Some(h) = &mut self.haul {
            h.notice_t = 0.0;
            let s = &h.run.s;
            let ev = GameEvent::HaulNotice {
                zone: self.zone.id.clone(),
                stage: s.stage,
                way: (h.road.way(s.x) * 100.0) as u8,
                players,
            };
            self.world_say(ev);
        }
    }

    /// How it stands. (`None`: this is no road.)
    pub fn haul(&self) -> Option<HaulSnap> {
        self.haul.as_ref().map(|h| h.run.s.clone())
    }

    /// Developer tools: `haul <stop>` (on to that stop), `haul oil <n>`, `haul hurry <x>`.
    pub(super) fn haul_dev(&mut self, args: &[&str]) -> Result<String, String> {
        let Some(h) = &mut self.haul else {
            return Err("haul: this isn't the Dead Mile".to_owned());
        };
        let num = |i: usize| args.get(i).and_then(|v| v.parse::<f32>().ok());
        let num = |i: usize| num(i).filter(|v| v.is_finite());
        match (args.first().copied(), num(0), num(1)) {
            (_, Some(i), _) => {
                h.run.jump(i.max(0.0) as usize, &h.road);
                h.says = true;
                Ok(format!("haul: on to stop {}", h.run.s.stop))
            }
            (Some("oil"), _, Some(v)) => {
                h.run.s.oil = v.clamp(0.0, 100.0);
                h.says = true;
                Ok(format!("haul: oil {:.0}", h.run.s.oil))
            }
            (Some("hurry"), _, Some(v)) => {
                h.run.hurry = v.clamp(0.1, 20.0);
                Ok(format!("haul: {} times as fast", h.run.hurry))
            }
            _ => Err("haul: expected <stop>, oil <n> or hurry <x>".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Clock, Hooks, Kept, Out, Setup};
    use super::*;
    use crate::content::Content;
    use crate::haul::run::LYING;
    use crate::haul::{Lamp, carried_by};
    use coop_protocol::{PlayerState, Visitor};

    fn sim(from: From, hooks: &Hooks) -> ZoneSim {
        let zone = HaulId::new(77, 30).zone_id();
        ZoneSim::new(
            &Content::built_in(),
            Setup {
                zone: &zone,
                dusk: 0,
                seed: 5,
                from,
                clock: Clock::default(),
                hooks,
                first: Visitor::default(),
            },
        )
        .expect("a road")
    }

    fn stands(z: &mut ZoneSim, id: u32, at: V2) {
        let st = PlayerState {
            pos: at.arr(),
            hp: 50,
            max_hp: 50,
            ..Default::default()
        };
        z.state(PlayerId(id), &st);
    }

    fn act(z: &mut ZoneSim, id: u32, act: Act, arg: u32) {
        let (act, pos) = (act as u8, [0.0; 2]);
        z.hears(PlayerId(id), &GameEvent::HaulAct { act, arg, pos });
    }

    fn runs(z: &mut ZoneSim, secs: f32) {
        for _ in 0..(secs * 60.0) as u32 {
            z.tick(1.0 / 60.0, Clock::default());
        }
    }

    fn cart(z: &ZoneSim) -> V2 {
        let h = z.haul.as_ref().unwrap();
        h.road.cart(h.run.s.x, h.run.s.lift, h.run.s.stop)
    }

    #[test]
    fn a_journey_begins_goes_on_and_is_given_up() {
        let hooks = Hooks::default();
        let mut z = sim(From::Fresh, &hooks);
        z.enters(PlayerId(1), Visitor::default());
        z.enters(PlayerId(2), Visitor::default());
        let at = cart(&z);
        stands(&mut z, 1, at);
        let cask = z.haul.as_ref().unwrap().road.spots[0].at;
        stands(&mut z, 2, cask);
        runs(&mut z, 2.0);
        assert_eq!(z.haul().unwrap().stage, 0);
        // (From too far away nobody pushes.)
        act(&mut z, 2, Act::Push, 0);
        act(&mut z, 2, Act::Take, 0);
        act(&mut z, 1, Act::Push, 0);
        runs(&mut z, 1.0);
        let s = z.haul().unwrap();
        assert_eq!((s.stage, s.push.len(), s.loads.len()), (1, 1, 1));
        assert!(s.x > at.x);
        // Whoever goes with a can in hand leaves it there.
        z.leaves(PlayerId(2));
        let s = z.haul().unwrap();
        assert!(carried_by(&s, PlayerId(2)).is_none());
        let id = u32::from(s.loads[0].id);
        stands(&mut z, 1, cask);
        act(&mut z, 1, Act::Take, LYING + id);
        assert!(carried_by(&z.haul().unwrap(), PlayerId(1)).is_some());
        let told = z.take_out();
        assert!(
            told.iter()
                .any(|o| matches!(o, Out::World(_, GameEvent::HaulNotice { stage: 1, .. })))
        );
        // Everybody goes: for a while it waits for them, then it is given up.
        let kept: Kept = z.kept();
        let back = |secs| From::Memory {
            kept: &kept,
            empty_secs: secs,
        };
        let soon = sim(back(60.0), &hooks);
        assert!(!soon.stale() && soon.haul().unwrap().stage == 1);
        assert!(sim(back(200.0), &hooks).stale());
    }

    #[test]
    fn thorns_make_no_hand_of_somebody_who_is_away() {
        use coop_protocol::AnimState;
        let hooks = Hooks {
            haul_stop: Some(3),
            ..Default::default()
        };
        let mut z = sim(From::Fresh, &hooks);
        for id in 1..=3 {
            z.enters(PlayerId(id), Visitor::default());
        }
        for i in 0..40 {
            let at = cart(&z);
            for id in 1..=3 {
                // 1 swings at the air, 2 is thrown to and fro and strikes back by thorns, 3 stands there.
                let back = if id == 2 && i % 2 == 0 { 40.0 } else { 0.0 };
                let st = PlayerState {
                    pos: (at - V2::new(back, 0.0)).arr(),
                    hp: 50,
                    max_hp: 50,
                    anim: if id == 1 {
                        AnimState::AttackSide
                    } else {
                        AnimState::Hurt
                    },
                    ..Default::default()
                };
                z.state(PlayerId(id), &st);
            }
            let back = super::super::tests::stage::blow(i + 1, i % 20);
            z.hears(PlayerId(2), &GameEvent::Hit(back));
            runs(&mut z, 1.0);
        }
        assert_eq!(z.haul().unwrap().hands, 1);
    }

    #[test]
    fn what_is_let_go_of_in_the_air_falls_and_can_be_had_again() {
        let hooks = Hooks::default();
        let mut z = sim(From::Fresh, &hooks);
        z.enters(PlayerId(1), Visitor::default());
        let cask = z.haul.as_ref().unwrap().road.spots[0].at;
        stands(&mut z, 1, cask);
        act(&mut z, 1, Act::Take, 0);
        // (One press, and both hands are free.)
        stands(&mut z, 1, cask + V2::new(-90.0, -60.0));
        act(&mut z, 1, Act::Drop, 0);
        let l = z.haul().unwrap().loads[0];
        assert!(l.by.is_none() && l.at[1] > cask.y - 50.0);
        let road = &z.haul.as_ref().unwrap().road;
        // From everywhere over the road, its holes too.
        for x in (0..road.zone.width * 16).step_by(8) {
            let at = road.lands(V2::new(x as f32, 40.0));
            let under = road.zone.cell((at.x / 16.0) as i32, (at.y / 16.0) as i32);
            assert!(under != crate::zone::Cell::Air, "{x}: {at:?}");
        }
    }

    #[test]
    fn whoever_is_alone_and_wants_more_time_has_it_for_her_oil_too() {
        let burnt = |windups: f32, n: u32| {
            let hooks = Hooks {
                haul_stop: Some(3),
                ..Default::default()
            };
            let mut z = sim(From::Fresh, &hooks);
            for id in 1..=n {
                let v = Visitor {
                    windups,
                    ..Default::default()
                };
                z.enters(PlayerId(id), v);
                let at = cart(&z);
                stands(&mut z, id, at);
            }
            let was = z.haul().unwrap().oil;
            runs(&mut z, 5.0);
            was - z.haul().unwrap().oil
        };
        let (usual, eased) = (burnt(1.0, 1), burnt(1.5, 1));
        assert!(
            usual > 1.0 && (usual / eased - 1.5).abs() < 0.1,
            "{usual} {eased}"
        );
        assert!((burnt(1.0, 2) - burnt(1.5, 2)).abs() < 0.01);
    }

    #[test]
    fn what_comes_out_of_the_dark_comes_for_the_cart() {
        let hooks = Hooks {
            haul_stop: Some(3),
            ..Default::default()
        };
        let mut z = sim(From::Fresh, &hooks);
        z.enters(PlayerId(1), Visitor::default());
        let at = cart(&z);
        stands(&mut z, 1, at);
        let up = |z: &ZoneSim| z.foes.values().filter(|f| f.alive()).count();
        assert_eq!(up(&z), 0);
        runs(&mut z, 22.0);
        assert!(up(&z) > 0);
        // Nobody brings oil: the lamp goes out, and then she is lost. The dark has its own back.
        runs(&mut z, 420.0);
        let s = z.haul().unwrap();
        assert_eq!((s.stage, Lamp::of(s.oil)), (3, Lamp::Out));
        assert_eq!(up(&z), 0);
    }
}
