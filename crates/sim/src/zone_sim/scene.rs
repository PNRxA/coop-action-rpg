//! For tests: a zone with people in it, set up, played on and made again.

use super::{Clock, From, Hooks, Out, Setup, ZoneSim};
use crate::content::Content;
use crate::math::V2;
use crate::world_events::ScheduleCfg;
use coop_protocol::{AnimState, EntityId, GameEvent, PlayerId, PlayerState, TrialSnap, Visitor};

pub const DT: f32 = 1.0 / 60.0;

/// (Without rare foes and with the same elites every time.)
fn hooks(event: Option<ScheduleCfg>) -> Hooks {
    Hooks {
        event,
        elite_seed: Some(0),
        no_rares: true,
        ..Default::default()
    }
}

fn make(s: Setup) -> ZoneSim {
    ZoneSim::new(&Content::built_in(), s).expect(s.zone)
}

/// A zone nobody has been in.
pub fn fresh(zone: &str, dusk: u8, unix: u64, event: Option<ScheduleCfg>) -> ZoneSim {
    make(Setup {
        zone,
        dusk,
        seed: 1,
        from: From::Fresh,
        clock: Clock {
            cycle: crate::testing::TODAY,
            unix,
        },
        hooks: &hooks(event),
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
            kept: &z.kept(),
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
            kept: &z.kept(),
            empty_secs: 60.0,
        },
        clock: z.clock,
        hooks: &z.hooks,
        first: Visitor::default(),
    })
}

pub fn enters(z: &mut ZoneSim, id: u32, visitor: Visitor) {
    z.enters(PlayerId(id), visitor);
}

pub fn leaves(z: &mut ZoneSim, id: u32) {
    z.leaves(PlayerId(id));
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
    z.hears(PlayerId(id), &GameEvent::PlayerDowned { bleed_out: 30.0 });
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
