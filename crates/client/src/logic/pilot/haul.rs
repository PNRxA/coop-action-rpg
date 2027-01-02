//! How the pilot goes along the Dead Mile (docs/LAMP_CART.md): one chore after the other, as `coop_sim::haul::chores` names them for
//! its place among those who are there; it fights what comes near, and lets go of what it holds for that.

use coop_protocol::{HaulSnap, PlayerId};
use coop_sim::haul::chores::{chore, on_cage};
use coop_sim::haul::road::What;
use coop_sim::haul::run::{Act, Stage, rests};
use coop_sim::haul::{Road, carried_by};

use super::{Fight, Foe, Keys, Order, View};
use crate::logic::math::V2;

/// The journey as the pilot sees it.
#[derive(Debug, Clone, Copy)]
pub struct RoadView<'a> {
    pub s: &'a HaulSnap,
    pub road: &'a Road,
    pub me: PlayerId,
    /// Our place among those here (sorted by number), and how many there are.
    pub role: usize,
    pub party: usize,
    /// Nobody pushes before so many are here.
    pub wait: usize,
    /// We hold on to the cart or a winch.
    pub holds: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Memory {
    /// What we are after, and since when.
    last: Option<(Act, u32)>,
    since: f32,
    /// A thing that can't be got at for now.
    shun: Option<((Act, u32), f32)>,
    taps: f32,
    swing: f32,
    /// How long it has been at a foe on the cage; below nothing: it winds, whatever flies about.
    brawl: f32,
    tally: Tally,
    /// What the journey was like for us, once it is over.
    pub report: Option<String>,
}

/// How much there was to do: stretches with nothing at all, and with only a shoulder to her (s).
#[derive(Debug, Clone, Default)]
struct Tally {
    all: f32,
    still: f32,
    still_now: f32,
    still_most: f32,
    push: f32,
    push_now: f32,
    push_most: f32,
    /// Her lamp at its lowest.
    oil: Option<f32>,
}

impl Tally {
    fn tick(&mut self, dt: f32, oil: f32, still: bool, pushes: bool) {
        self.all += dt;
        self.oil = Some(self.oil.map_or(oil, |o| o.min(oil)));
        let one = |on: bool, sum: &mut f32, now: &mut f32, most: &mut f32| {
            *now = if on { *now + dt } else { 0.0 };
            *sum += if on { dt } else { 0.0 };
            *most = most.max(*now);
        };
        one(
            still,
            &mut self.still,
            &mut self.still_now,
            &mut self.still_most,
        );
        one(
            pushes,
            &mut self.push,
            &mut self.push_now,
            &mut self.push_most,
        );
    }

    fn says(&self) -> String {
        let share = |v: f32| 100.0 * v / self.all.max(1.0);
        format!(
            "[haul] to do: nothing {:.0} % of the time, {:.0} s in one go; only pushed {:.0} %, {:.0} s in one go; lowest oil {:.0}",
            share(self.still),
            self.still_most,
            share(self.push),
            self.push_most,
            self.oil.unwrap_or(0.0)
        )
    }
}

/// What it does in this frame: an order for its legs, or keys of its own (on the cage, which is in no map).
pub enum Does {
    Order(Order),
    Keys(Keys),
}

/// A foe this near is fought before anything else (px).
const NEAR: f32 = 92.0;
/// Whoever is after something for so long gives it up for a while (s).
const PATIENCE: f32 = 26.0;
/// Any of them, for what is shunned.
const ALL: u32 = u32::MAX;
/// On the cage it is at the foes for so long (s), and then at the winch for so long.
const BRAWL: f32 = 3.0;
const WINDS: f32 = 6.0;

fn at_hand(f: &Foe, v: &View) -> bool {
    let d = f.center - v.feet;
    f.alive && !f.untouchable && d.x.abs() < NEAR && d.y.abs() < 74.0
}

pub fn order(r: &RoadView, v: &View, m: &mut Memory) -> Does {
    let stage = Stage::from_num(r.s.stage);
    let dt = v.dt;
    m.taps -= dt;
    m.swing -= dt;
    if stage.over() && m.tally.all > 0.0 {
        m.report = Some(std::mem::take(&mut m.tally).says());
    }
    if stage.over() || stage == Stage::Waits && r.party < r.wait {
        return Does::Order(Order {
            fight: Fight::Around(NEAR),
            ..Default::default()
        });
    }
    let stop = r.road.stops.get(usize::from(r.s.stop));
    let hoist = stop.is_some_and(|st| st.what == What::Hoist && r.s.lift > 3.0);
    let carries = carried_by(r.s, r.me).is_some();
    if stage == Stage::Rolls && !rests(r.s, r.road) {
        let threat = v.foes.iter().any(|f| at_hand(f, v));
        let job = chore(r.s, r.road, r.me, v.feet, r.role, r.party).act;
        let pushes = r.holds && matches!(job, Some((Act::Push, _)));
        let still = !r.holds && !carries && !threat && job.is_none();
        m.tally.tick(dt, r.s.oil, still, pushes && !threat);
    }
    if hoist && let Some(c) = r.road.cage(r.s) {
        let d = v.feet - c;
        if d.x.abs() < 70.0 && d.y > -40.0 && d.y < 14.0 {
            return Does::Keys(on_the_cage(r, v, m, c));
        }
    }
    if r.s.lift > 24.0
        && let (Some(c), Some(foot)) = (r.road.cage(r.s), r.road.chain())
        && v.feet.y > c.y + 18.0
    {
        // Fallen off: after her, up the chain.
        return Does::Order(Order {
            go: Some((foot, 20.0)),
            tap_up: Some(9000),
            fight: Fight::Avoid,
            no_attack: carries,
            ..Default::default()
        });
    }
    let c = chore(r.s, r.road, r.me, v.feet, r.role, r.party);
    if c.act != m.last {
        (m.last, m.since) = (c.act, 0.0);
    }
    m.since += dt;
    if let Some((_, t)) = &mut m.shun {
        *t -= dt;
    }
    let holding = r.holds && matches!(c.act, Some((Act::Push | Act::Turn, _)));
    if carries && m.since > PATIENCE {
        // No way there with this: it puts it down, and does something else.
        if m.since > PATIENCE + 2.0 {
            m.since = 0.0;
        }
        m.shun = Some(((Act::Take, ALL), 14.0));
        return Does::Order(Order {
            go: Some((v.feet, 20.0)),
            tap_up: Some(9001),
            no_attack: true,
            ..Default::default()
        });
    }
    if m.since > PATIENCE && !holding {
        m.shun = c.act.map(|a| (a, 14.0));
        m.since = 0.0;
    }
    let shunned = m.shun.is_some_and(|((a, n), t)| {
        t > 0.0 && c.act.is_some_and(|c| c.0 == a && (n == ALL || n == c.1))
    });
    let threat = v.foes.iter().any(|f| at_hand(f, v));
    // (Among friends every other one leaves the foes to the rest for a while.)
    let covered = r.party >= 3 && r.role.is_multiple_of(2);
    m.brawl += if threat || m.brawl < 0.0 {
        dt
    } else {
        -m.brawl
    };
    if m.brawl > BRAWL {
        m.brawl = if covered { -WINDS } else { 0.0 };
    }
    let threat = threat && m.brawl >= 0.0;
    let fight = if carries || m.brawl < 0.0 {
        Fight::Avoid
    } else {
        Fight::Around(NEAR)
    };
    if shunned {
        let cart = r.road.cart(r.s.x, r.s.lift, r.s.stop);
        return Does::Order(Order {
            go: Some((cart - V2::new(30.0, 0.0), 14.0)),
            fight,
            no_attack: carries,
            ..Default::default()
        });
    }
    if holding && !threat {
        // (On to the next one if it is another we are wanted at.)
        let near = (c.at - v.feet).length() < 70.0;
        if near {
            return Does::Order(Order {
                no_attack: true,
                ..Default::default()
            });
        }
    }
    let (tap, tol) = match c.act {
        Some((a, n)) => (Some(a as u32 * 1000 + n % 1000), 7.0),
        None => (None, 8.0),
    };
    let tol = if c.act.is_some_and(|a| a.0 == Act::Push) {
        14.0
    } else {
        tol
    };
    Does::Order(Order {
        go: Some((c.at, tol)),
        tap_up: tap,
        fight,
        no_attack: carries,
        ..Default::default()
    })
}

/// Up in the cage: to a winch, and back to it after every foe that comes near.
fn on_the_cage(r: &RoadView, v: &View, m: &mut Memory, cage: V2) -> Keys {
    let mut k = Keys::default();
    let foe = v
        .foes
        .iter()
        .filter(|f| f.alive && !f.untouchable)
        .filter(|f| {
            (f.center.x - cage.x).abs() < 100.0 && (f.center.y - v.feet.y + 14.0).abs() < 46.0
        })
        .min_by(|a, b| {
            let far = |f: &Foe| (f.center - v.feet).length();
            far(a).total_cmp(&far(b))
        });
    // (What keeps out of reach must not keep it from the winch for good.)
    m.brawl += if foe.is_some() || m.brawl < 0.0 {
        v.dt
    } else {
        -m.brawl
    };
    if m.brawl > BRAWL {
        m.brawl = -WINDS;
    }
    // (Among friends every other one winds, and the rest keep the foes off them.)
    if r.party >= 3 {
        m.brawl = if r.role.is_multiple_of(2) {
            -WINDS
        } else {
            0.0
        };
    }
    let foe = foe.filter(|_| m.brawl >= 0.0);
    let walk = |k: &mut Keys, to: f32| {
        k.left = to < v.feet.x - 3.0;
        k.right = to > v.feet.x + 3.0;
    };
    if let Some(f) = foe {
        let dx = f.center.x - v.feet.x;
        if dx.abs() > v.reach * 0.8 {
            // (Not off the edge for it.)
            walk(&mut k, (v.feet.x + dx).clamp(cage.x - 54.0, cage.x + 54.0));
        } else if f32::from(v.facing) * dx < 0.0 {
            walk(&mut k, v.feet.x + dx.signum() * 8.0);
        }
        if dx.abs() < v.reach + 14.0 && m.swing <= 0.0 {
            m.swing = 0.34;
            k.attack = true;
            k.up = f.center.y < v.feet.y - 34.0;
        }
        return k;
    }
    if r.holds {
        return k;
    }
    let works = (0..r.road.works.len()).filter(|w| on_cage(r.road, *w));
    let all: Vec<V2> = works.filter_map(|w| r.road.work_at(w, r.s)).collect();
    let place = if r.party >= 3 { r.role / 2 } else { r.role };
    let Some(at) = all.get(place % all.len().max(1)) else {
        return k;
    };
    if (at.x - v.feet.x).abs() > 8.0 {
        walk(&mut k, at.x);
    } else if m.taps <= 0.0 && v.prompt && v.on_floor {
        m.taps = 0.7;
        k.up = true;
    }
    k
}
