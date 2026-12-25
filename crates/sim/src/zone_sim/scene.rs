//! For tests: a zone with people in it, set up, played on and made again.

use super::{Clock, From, Hooks, Out, Person, Setup, ZoneSim};
use crate::content::Content;
use crate::enemy_ai::{Rules, kind_id};
use crate::math::V2;
use crate::terrain::Terrain;
use crate::world_events::ScheduleCfg;
use coop_protocol::{AnimState, EntityId, GameEvent, PlayerId, PlayerState, TrialSnap, Visitor};

pub const DT: f32 = 1.0 / 60.0;

/// A zone put down from `s`. (`From` gives foes what their states say, as far as these tests need it.)
fn make(s: Setup) -> ZoneSim {
    let content = Content::built_in();
    let zone = content.zone(s.zone).expect(s.zone);
    let (kept, trial, event) = match s.from {
        From::Fresh => (None, None, None),
        From::Memory { kept, .. } => (Some(kept), None, None),
        From::Going {
            kept, trial, event, ..
        } => (Some(kept), trial, event),
    };
    let mut z = ZoneSim {
        terrain: Terrain::new(&zone),
        content,
        hooks: s.hooks.clone(),
        dusk: s.dusk,
        seed: s.seed,
        clock: s.clock,
        rules: Rules::of_dusk(s.dusk),
        people: Default::default(),
        foes: Default::default(),
        props: kept.map(|k| k.props.clone()).unwrap_or_default(),
        scale: 0,
        urgent: false,
        stale: false,
        out: Vec::new(),
        hits: Default::default(),
        shots: Default::default(),
        gates: Default::default(),
        spots: Default::default(),
        rests: Default::default(),
        dark: Default::default(),
        trial: None,
        event: Default::default(),
        zone: zone.clone(),
    };
    for (i, (spawn, home)) in (0..).zip(zone.enemy_spawners()) {
        let info = super::foes::SpawnInfo {
            level: 10,
            summon_only: spawn.summon,
            ..Default::default()
        };
        let kind = kind_id(&spawn.kind).expect("a known kind");
        z.foe_add(EntityId(i), kind, home, info, (0.0, 1e6));
    }
    z.event_new(event);
    for st in kept.iter().flat_map(|k| &k.entities) {
        let f = z.foes.get_mut(&st.id).expect("the same foes");
        f.stand_at(V2::from_arr(st.pos));
        f.brain.elite = crate::enemy_ai::Elite::from_u8(st.elite);
        (f.brain.hp, f.brain.max_hp) = (st.hp, st.max_hp);
    }
    z.trial_new(trial);
    z
}

fn kept(z: &ZoneSim) -> super::Kept {
    let state = |(id, f): (&EntityId, &super::Foe)| coop_protocol::EntityState {
        id: *id,
        pos: f.feet().arr(),
        hp: f.brain.hp,
        max_hp: f.brain.max_hp,
        elite: f.brain.elite as u8,
        ..Default::default()
    };
    super::Kept {
        entities: z.foes.iter().map(state).collect(),
        props: z.props.clone(),
        seed: z.seed,
    }
}

/// A zone nobody has been in.
pub fn fresh(zone: &str, dusk: u8, unix: u64, event: Option<ScheduleCfg>) -> ZoneSim {
    make(Setup {
        zone,
        dusk,
        seed: 1,
        from: From::Fresh,
        clock: Clock { cycle: 0.0, unix },
        hooks: &Hooks {
            event,
            ..Default::default()
        },
        first: Visitor::default(),
    })
}

/// `z` put down and taken up again in the middle, nobody in it yet.
pub fn going(z: &ZoneSim) -> ZoneSim {
    let (trial, event) = (z.trial(), z.event());
    going_with(z, trial.as_ref(), event.as_ref())
}

pub fn going_with(
    z: &ZoneSim,
    trial: Option<&TrialSnap>,
    event: Option<&coop_protocol::EventSnap>,
) -> ZoneSim {
    make(Setup {
        zone: &z.zone.id,
        dusk: z.dusk,
        seed: z.seed,
        from: From::Going {
            kept: &kept(z),
            trial,
            event,
            scale: z.scale,
        },
        clock: z.clock,
        hooks: &z.hooks,
        first: Visitor::default(),
    })
}

/// `z` as somebody finds it who comes after everybody had left.
pub fn left(z: &ZoneSim) -> ZoneSim {
    make(Setup {
        zone: &z.zone.id,
        dusk: z.dusk,
        seed: z.seed,
        from: From::Memory {
            kept: &kept(z),
            empty_secs: 60.0,
        },
        clock: z.clock,
        hooks: &z.hooks,
        first: Visitor::default(),
    })
}

pub fn enters(z: &mut ZoneSim, id: u32, visitor: Visitor) {
    let p = Person {
        visitor,
        ..Default::default()
    };
    z.people.insert(PlayerId(id), p);
    z.trial_enters(PlayerId(id));
    z.event_enters(PlayerId(id));
}

pub fn leaves(z: &mut ZoneSim, id: u32) {
    let was = z.people.remove(&PlayerId(id)).expect("somebody here");
    z.trial_leaves(PlayerId(id), was.st.map(|_| was.feet));
}

pub fn stands(z: &mut ZoneSim, id: u32, at: V2) {
    let st = PlayerState {
        pos: at.arr(),
        hp: 100,
        max_hp: 100,
        ..Default::default()
    };
    z.state(PlayerId(id), &st);
}

/// They go down where they stand.
pub fn falls(z: &mut ZoneSim, id: u32) {
    let was = z.people[&PlayerId(id)].st.expect("a state");
    let st = PlayerState {
        hp: 0,
        anim: AnimState::Downed,
        ..was
    };
    z.state(PlayerId(id), &st);
    z.trial_hears(PlayerId(id), &GameEvent::PlayerDowned { bleed_out: 30.0 });
}

/// Everybody of `ids` comes in and stands at the zone's start.
pub fn party(z: &mut ZoneSim, n: u32) {
    let at = z.zone.spawn;
    for id in 1..=n {
        enters(z, id, Visitor::default());
        stands(z, id, at);
    }
}

pub fn fell(z: &mut ZoneSim, id: u32) {
    let f = z.foes.get_mut(&EntityId(id)).expect("a foe");
    assert!(f.alive(), "e={id} is down already");
    f.brain.mark_dead();
    z.event_kill(EntityId(id));
}

/// `secs` go by. What the zone said meanwhile, and before.
pub fn plays(z: &mut ZoneSim, secs: f32) -> Vec<Out> {
    let start = z.clock;
    let whole = |t: f64| (t + 1e-3) as u64;
    for i in 1..=(secs / DT).round() as u32 {
        let cycle = start.cycle + f64::from(i) * f64::from(DT);
        let unix = start.unix + whole(cycle) - whole(start.cycle);
        let clock = Clock { cycle, unix };
        z.tick(DT, clock);
    }
    z.take_out()
}

/// What everybody in the zone hears of `out`.
pub fn heard(out: &[Out]) -> impl Iterator<Item = &GameEvent> {
    out.iter().filter_map(|o| match o {
        Out::Event(ev) | Out::Answer(_, ev) => Some(ev),
        _ => None,
    })
}

pub fn logged(out: &[Out], part: &str) -> usize {
    out.iter()
        .filter(|o| matches!(o, Out::Log(l) if l.contains(part)))
        .count()
}
