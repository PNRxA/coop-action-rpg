//! A zone with players in it, and what a test asks of it.

use crate::body::Body;
use crate::content::Content;
use crate::enemy_ai::{Archetype, catalog};
use crate::math::V2;
use crate::zone::{GateTrigger, ObjKind};
use crate::zone_sim::{Clock, Foe, From, Hooks, Kept, Out, Setup, ZoneSim};
use coop_protocol::{
    AnimState, EntityId, EntityState, GameEvent, Hit, PlayerId, PlayerState, Visitor,
};

pub const DT: f32 = 1.0 / 60.0;
/// Test hooks without surprises: elites and rare foes as in every session.
pub fn plain() -> Hooks {
    Hooks {
        elite_seed: Some(0),
        no_rares: true,
        ..Default::default()
    }
}

pub fn setup<'a>(zone: &'a str, from: From<'a>, hooks: &'a Hooks) -> Setup<'a> {
    Setup {
        zone,
        dusk: 0,
        seed: 0xfeed_beef,
        from,
        clock: Clock {
            cycle: crate::testing::TODAY,
            ..Default::default()
        },
        hooks,
        first: Visitor::default(),
    }
}

pub struct Stage {
    pub z: ZoneSim,
    pub t: f64,
    pub said: Vec<Out>,
    seq: u32,
}

impl Stage {
    pub fn of(s: Setup) -> Self {
        let z = ZoneSim::new(&Content::built_in(), s).expect(s.zone);
        Self {
            z,
            t: s.clock.cycle,
            said: Vec::new(),
            seq: 0,
        }
    }

    pub fn fresh(zone: &str) -> Self {
        Self::of(setup(zone, From::Fresh, &plain()))
    }

    pub fn enters(&mut self, id: u32, at: V2) {
        self.z.enters(PlayerId(id), Visitor::default());
        self.stands(id, at);
    }

    pub fn stands(&mut self, id: u32, at: V2) {
        self.z.state(PlayerId(id), &standing(at));
    }

    pub fn down(&mut self, id: u32) {
        let at = self.z.people[&PlayerId(id)].feet;
        let st = PlayerState {
            hp: 0,
            anim: AnimState::Downed,
            ..standing(at)
        };
        self.z.state(PlayerId(id), &st);
        self.hears(id, GameEvent::PlayerDowned { bleed_out: 15.0 });
    }

    pub fn hears(&mut self, id: u32, ev: GameEvent) {
        self.z.hears(PlayerId(id), &ev);
    }

    pub fn step(&mut self) {
        self.t += f64::from(DT);
        let clock = Clock {
            cycle: self.t,
            unix: (self.t - crate::testing::TODAY).max(0.0) as u64,
        };
        self.z.tick(DT, clock);
        self.said.extend(self.z.take_out());
    }

    pub fn plays(&mut self, secs: f32) {
        for _ in 0..(secs / DT).round() as u32 {
            self.step();
        }
    }

    /// Plays until `done`, `secs` at most. Whether it came to that.
    pub fn until(&mut self, secs: f32, done: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..(secs / DT).round() as u32 {
            if done(self) {
                return true;
            }
            self.step();
        }
        done(self)
    }

    /// Forgets what was said so far.
    pub fn hush(&mut self) {
        self.said.extend(self.z.take_out());
        self.said.clear();
    }

    pub fn foe(&self, id: u32) -> &Foe {
        &self.z.foes[&EntityId(id)]
    }

    pub fn foe_mut(&mut self, id: u32) -> &mut Foe {
        self.z.foes.get_mut(&EntityId(id)).unwrap()
    }

    /// The first foe that is one.
    pub fn first(&self, is: impl Fn(&Foe) -> bool) -> u32 {
        let mut foes = self.z.foes.iter();
        foes.find(|(_, f)| is(f)).expect("such a foe").0.0
    }

    pub fn kind(&self, a: Archetype) -> u32 {
        self.first(|f| f.brain.def.archetype == a && !f.brain.summon_only)
    }

    /// A blow of `damage` on foe `id`. Its number.
    pub fn hit(&mut self, by: u32, id: u32, damage: i32) -> u32 {
        self.seq += 1;
        let h = Hit {
            damage,
            ..blow(self.seq, id)
        };
        self.hears(by, GameEvent::Hit(h));
        self.seq
    }

    /// Strikes foe `id` down, whatever it has up against blows.
    pub fn kills(&mut self, by: u32, id: u32) {
        for _ in 0..20 {
            if !self.foe(id).alive() {
                return;
            }
            self.foe_mut(id).brain.expose();
            self.hit(by, id, 1_000_000);
        }
        panic!("e={id} doesn't fall");
    }

    pub fn events(&self) -> impl Iterator<Item = &GameEvent> {
        self.said.iter().filter_map(|o| match o {
            Out::Event(e) | Out::Answer(_, e) => Some(e),
            _ => None,
        })
    }

    pub fn count(&self, is: impl Fn(&GameEvent) -> bool) -> usize {
        self.events().filter(|e| is(e)).count()
    }

    pub fn logged(&self, part: &str) -> usize {
        let has = |o: &&Out| matches!(o, Out::Log(l) if l.contains(part));
        self.said.iter().filter(has).count()
    }

    pub fn up(&self) -> usize {
        self.z.foes.values().filter(|f| f.alive()).count()
    }

    /// Put down and taken up by somebody who comes `secs` after the last one left.
    pub fn later(&self, secs: f32) -> Self {
        let kept = self.z.kept();
        self.again(From::Memory {
            kept: &kept,
            empty_secs: secs,
        })
    }

    /// Made again in the middle, from what everybody had seen.
    pub fn goes_on(&self) -> Self {
        let kept = self.z.kept();
        let (trial, event) = (self.z.trial(), self.z.event());
        self.again(From::Going {
            kept: &kept,
            trial: trial.as_ref(),
            event: event.as_ref(),
            scale: self.z.scale(),
        })
    }

    fn again(&self, from: From) -> Self {
        let mut s = Self::of(Setup {
            clock: self.z.clock,
            dusk: self.z.dusk,
            ..setup(&self.z.zone.id, from, &self.z.hooks)
        });
        s.said.extend(s.z.take_out());
        s.seq = self.seq;
        s
    }

    pub fn kept(&self) -> Kept {
        self.z.kept()
    }

    pub fn state(&self, id: u32) -> EntityState {
        let all = self.z.states(true);
        *all.iter().find(|s| s.id.0 == id).unwrap()
    }
}

pub fn standing(at: V2) -> PlayerState {
    PlayerState {
        pos: at.arr(),
        hp: 100,
        max_hp: 100,
        ..Default::default()
    }
}

pub fn blow(seq: u32, id: u32) -> Hit {
    Hit {
        seq,
        entity: EntityId(id),
        damage: 1,
        crit: false,
        knockback: [0.0, 0.0],
        hold_ms: 0,
        shooter: None,
        status: None,
        limn: None,
        strikes: false,
    }
}

/// Every zone there is: the levels, a room of every trial, a dive's.
pub fn every_zone() -> Vec<String> {
    use crate::sounding::RoomId;
    use crate::trials::{RunId, TrialKind};
    let levels = coop_protocol::LEVELS.iter().map(|z| (*z).to_owned());
    let trials = TrialKind::ALL.map(|k| RunId::new(k, 7, 30, 0).zone_id());
    let mut rooms = Vec::new();
    let mut r = RoomId::first(3, 1);
    for _ in 0..14 {
        rooms.push(r.zone_id());
        r = r.next(r.offers().first().copied().filter(|_| r.is_landing()));
    }
    levels.chain(trials).chain(rooms).collect()
}

/// The first level where `is` holds of a zone nobody has been in.
pub fn level_with(is: impl Fn(&Stage) -> bool) -> Stage {
    let mut all = coop_protocol::LEVELS.iter().map(|z| Stage::fresh(z));
    all.find(|s| is(s)).expect("a level like that")
}

pub fn has(a: Archetype) -> impl Fn(&Stage) -> bool {
    move |s| {
        let mut foes = s.z.foes.values();
        foes.any(|f| f.brain.def.archetype == a && !f.brain.summon_only)
    }
}

/// (id, feet) of the first gate that opens like that.
pub fn gate(s: &Stage, is: impl Fn(&GateTrigger) -> bool) -> Option<(String, V2)> {
    let mut all = s.z.zone.objects.iter();
    all.find_map(|o| match &o.kind {
        ObjKind::Gate(t) if is(t) => Some((o.id.clone(), o.feet())),
        _ => None,
    })
}

pub fn shut(s: &Stage, feet: V2) -> bool {
    let inside = feet - V2::new(0.0, 8.0);
    let gates = s.z.terrain.closed_gate_rects();
    gates.iter().any(|g| g.contains(inside))
}

pub fn kind_num(key: &str) -> u16 {
    catalog().by_name(key).expect(key).id
}

/// A player who runs about: to and fro, over what is in the way, striking at what is near.
pub struct Walker {
    pub id: u32,
    pub body: Body,
    way: f32,
    dice: u32,
    seq: u32,
}

impl Walker {
    pub fn new(id: u32, at: V2) -> Self {
        Self {
            id,
            body: Body::new(at, V2::new(12.0, 28.0)),
            way: if id.is_multiple_of(2) { 1.0 } else { -1.0 },
            dice: id * 7919,
            seq: 0,
        }
    }

    fn roll(&mut self, n: u32) -> bool {
        self.dice = crate::enemy_ai::defs::mix(self.dice.wrapping_add(0x9e37_79b9));
        self.dice.is_multiple_of(n)
    }

    pub fn step(&mut self, z: &mut ZoneSim, strikes: bool) {
        if self.body.wall != 0 && self.roll(40) || self.roll(400) {
            self.way = -self.way;
        }
        let jump = self.body.on_floor && (self.body.wall != 0 || self.roll(50));
        let fall = (self.body.vel.y + 900.0 * DT).min(400.0);
        self.body.vel = V2::new(self.way * 130.0, if jump { -330.0 } else { fall });
        self.body.slide(&z.terrain, DT);
        let (size, p) = (z.ground.size, &mut self.body.feet);
        p.x = p.x.clamp(20.0, size.x - 20.0);
        if p.y > size.y + 32.0 {
            *p = z.zone.spawn;
        }
        let st = PlayerState {
            vel: self.body.vel.arr(),
            flags: u8::from(!self.body.on_floor),
            ..standing(self.body.feet)
        };
        z.state(PlayerId(self.id), &st);
        if strikes && self.roll(20) {
            let me = self.body.feet;
            let near = |f: &&Foe| f.alive() && (f.feet() - me).length() < 60.0;
            let mut foes = z.foes.iter();
            let Some(id) = foes.find(|(_, f)| near(f)).map(|(id, _)| id.0) else {
                return;
            };
            self.seq += 1;
            let push = V2::new(self.way * 160.0, -60.0);
            let h = Hit {
                damage: 40,
                knockback: push.arr(),
                hold_ms: 50,
                status: self
                    .seq
                    .is_multiple_of(5)
                    .then_some(coop_protocol::HitStatus {
                        status: (self.seq / 5 % 4) as u8,
                        secs: 3.0,
                        power: 5,
                        stacks: 1,
                    }),
                ..blow(self.seq, id)
            };
            z.hears(PlayerId(self.id), &GameEvent::Hit(h));
        }
    }
}
