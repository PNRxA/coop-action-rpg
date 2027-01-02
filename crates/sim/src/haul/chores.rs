//! What there is to do, for somebody who sees the whole road: the next chore of player `i` among `n`. The pilots go by it
//! (`client/src/logic/pilot/haul.rs`), and so do the hands of the tests. Nobody is told any of this in the game.

use super::road::{SpanKind, What, WorkKind};
use super::run::{Act, LYING, Load, Stage, rests};
use super::{Road, bright, planks_wanted, turners, wanted};
use crate::math::V2;
use coop_protocol::{HaulSnap, PlayerId};

/// Where to be, and what to ask for once there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chore {
    pub at: V2,
    pub act: Option<(Act, u32)>,
}

fn of(at: V2, act: Act, arg: u32) -> Chore {
    Chore {
        at,
        act: Some((act, arg)),
    }
}

/// The nearest thing of `kind` to `from` (and not far off the cart).
fn nearest(s: &HaulSnap, road: &Road, kind: Load, from: V2, skip: usize) -> Option<Chore> {
    let cart = road.cart(s.x, s.lift, s.stop);
    // (Up and down takes longer than along.)
    let far = |p: V2| {
        let (a, b) = (p - from, p - cart);
        a.x.abs() + a.y.abs() * 2.0 + b.x.abs() * 0.5 + b.y.abs()
    };
    let piles = road.spots.iter().enumerate();
    let piles = piles.filter(|(i, p)| p.load == kind && s.spots.get(*i) == Some(&0));
    let piles = piles.map(|(i, p)| of(p.at, Act::Take, i as u32));
    let lying = s.loads.iter();
    let lying = lying.filter(|l| l.kind == kind as u8 && l.by.is_none());
    let lying = lying.map(|l| of(V2::from_arr(l.at), Act::Take, LYING + u32::from(l.id)));
    let mut all: Vec<Chore> = piles.chain(lying).collect();
    all.retain(|c| (c.at.x - cart.x).abs() < 620.0);
    // (Up there nobody goes down the shaft again for it.)
    all.retain(|c| s.lift < 60.0 || c.at.y < cart.y + 40.0);
    all.sort_by(|a, b| far(a.at).total_cmp(&far(b.at)));
    let n = all.len();
    all.into_iter().nth(skip.min(n.saturating_sub(1)))
}

/// `me`: who asks, `feet`: where they are, `i` of `n`: their place among those here.
pub fn chore(s: &HaulSnap, road: &Road, me: PlayerId, feet: V2, i: usize, n: usize) -> Chore {
    let cart = road.cart(s.x, s.lift, s.stop);
    let stop = road.stops.get(usize::from(s.stop));
    let hands = super::carried_by(s, me).and_then(|l| Load::from_num(l.kind));
    let dark = |piece: usize| {
        let all = road.lamps_of(piece).filter(|l| s.lamps & 1 << l == 0);
        all.min_by(|a, b| {
            let far = |l: &usize| (road.lamps[*l] - feet).length();
            far(a).total_cmp(&far(b))
        })
    };
    // (Whoever keeps an eye on the dark behind her lights the lamps by the road while it is calm.)
    let guards = n >= 4 && i % 4 == 3;
    let spare = || {
        let near = |l: &usize| (road.lamps[*l].x - cart.x).abs() < 420.0;
        let all = (0..road.lamps.len()).filter(|l| s.lamps & 1 << l == 0);
        let all = all.filter(near).filter(|l| {
            let by = s.loads.iter().filter(|o| o.by.is_some_and(|b| b != me));
            by.filter(|o| o.kind == Load::Can as u8)
                .all(|o| (V2::from_arr(o.at) - road.lamps[*l]).length() > 60.0)
        });
        all.min_by(|a, b| {
            let far = |l: &usize| (road.lamps[*l] - feet).length();
            far(a).total_cmp(&far(b))
        })
    };
    match hands {
        Some(Load::Can) => {
            if guards
                && s.oil > 45.0
                && let Some(l) = spare()
            {
                return of(road.lamps[l], Act::Light, l as u32);
            }
            let wants = stop.filter(|st| st.what == What::Lamps && s.oil > 30.0);
            if let Some(l) = wants.and_then(|st| dark(st.piece)) {
                return of(road.lamps[l], Act::Light, l as u32);
            }
            // (Plenty in the lamp already: light one by the road.)
            if s.oil > 86.0
                && let Some((p, _)) = road.piece_at(feet.x)
                && let Some(l) = dark(p)
            {
                return of(road.lamps[l], Act::Light, l as u32);
            }
            return Chore {
                at: cart,
                act: None,
            };
        }
        Some(Load::Plank) => {
            let st = stop.filter(|st| st.what == What::Planks);
            let at = st.map_or(cart, |st| {
                let side = if feet.x < st.over { -1.0 } else { 1.0 };
                V2::new(st.over + side * 52.0, road.height(st.x))
            });
            return Chore { at, act: None };
        }
        None => {}
    }
    if rests(s, road) {
        // (Her lamp fills by itself there.)
        if s.oil < 98.0 {
            return Chore {
                at: cart - V2::new(26.0, 0.0),
                act: None,
            };
        }
        return of(cart - V2::new(26.0, 0.0), Act::Ring, 0);
    }
    let hoist = stop.is_some_and(|st| st.what == What::Hoist && s.x >= st.x - 1.0);
    let thick = road.pieces.iter().enumerate().any(|(p, piece)| {
        let near = piece.x1 > s.x && piece.x0 < s.x + 260.0;
        let here = |sp: &super::road::Span| sp.piece == p && sp.kind == SpanKind::Thick;
        near && road.spans.iter().any(here)
    });
    let low: f32 = match (n, i % 3) {
        (1, _) => 52.0,
        (_, 0) => 72.0,
        (_, 1) => 34.0,
        _ => 26.0,
    };
    let low = if thick {
        low.max(bright(n) + 12.0)
    } else {
        low
    };
    // (Nobody has a hand free for oil on the way up.)
    let up = stop.is_some_and(|st| st.what == What::Hoist && s.x > st.x - 160.0);
    let low = if up { low.max(84.0) } else { low };
    let pours = stop.is_some_and(|st| st.what == What::Pour);
    let brought = s
        .loads
        .iter()
        .filter(|l| l.by.is_some() && l.kind == Load::Can as u8);
    let due = s.oil + 30.0 * brought.count() as f32;
    let high = hoist && s.lift > 8.0;
    let brings = due > s.oil || nearest(s, road, Load::Can, feet, 0).is_some();
    if (due < low || pours && i == 0 && due < 90.0)
        && !high
        && let Some(c) = nearest(s, road, Load::Can, feet, 0)
    {
        return c;
    }
    if let Some(st) = stop {
        let here = s.x > st.x - 280.0;
        match st.what {
            What::Gate if here && (n < 3 || i % 3 != 2) => {
                let home = road.works_of(st.piece).filter(|w| s.works[*w] >= 100);
                let want = wanted(n).min(2).min(road.works_of(st.piece).count());
                if home.count() < want {
                    let left = road.works_of(st.piece).filter(|w| s.works[*w] < 100);
                    // (Each to one of their own, the nearer one alone.)
                    let mut left: Vec<usize> = left.collect();
                    left.sort_by(|a, b| {
                        let far = |w: &usize| (road.works[*w].at - feet).length();
                        far(a).total_cmp(&far(b))
                    });
                    let mine = |w: &&usize| turners(s, **w).all(|p| p == me);
                    if let Some(w) = left.iter().find(mine).or(left.first()) {
                        return of(road.works[*w].at, Act::Turn, *w as u32);
                    }
                }
            }
            What::Planks if here => {
                let on = s.loads.iter();
                let on = on.filter(|l| l.by.is_some() && l.kind == Load::Plank as u8);
                if usize::from(s.count) + on.count() < planks_wanted(n)
                    && let Some(c) = nearest(s, road, Load::Plank, feet, i / 2)
                {
                    return c;
                }
            }
            What::Lamps if here && (n < 3 || i % 3 != 2) => {
                let lit = road.lamps_of(st.piece).filter(|l| s.lamps & 1 << l != 0);
                if lit.count() < wanted(n).min(road.lamps_of(st.piece).count())
                    && let Some(c) = nearest(s, road, Load::Can, feet, i / 2)
                {
                    return c;
                }
            }
            // (First her lamp: nobody has a hand free for it on the way.)
            What::Hoist if hoist && !high && s.oil < 75.0 && brings => {
                return Chore {
                    at: cart,
                    act: None,
                };
            }
            What::Hoist if hoist => {
                let works: Vec<usize> = road.works_of(st.piece).collect();
                let w = works[i % works.len()];
                if let Some(at) = road.work_at(w, s) {
                    return of(at, Act::Turn, w as u32);
                }
            }
            _ => {}
        }
    }
    let wind = |x: f32| road.span(x, SpanKind::Draught);
    if let Some(sp) = wind(s.x + 70.0).or(wind(s.x))
        && (n < 3 || i % 3 != 2)
    {
        let shut = |w: usize| s.works[w];
        let all = road.works_of(sp.piece).count();
        let done = road.works_of(sp.piece).filter(|w| shut(*w) > 60).count();
        if done < wanted(n).min(all)
            && let Some(w) = road
                .works_of(sp.piece)
                .filter(|w| shut(*w) <= 60 || turners(s, *w).any(|p| p == me))
                .min_by_key(|w| (road.works[*w].at - feet).length() as i32)
        {
            return of(road.works[w].at, Act::Turn, w as u32);
        }
    }
    // (Somebody always keeps an eye on the dark behind her.)
    if guards
        && !hoist
        && s.oil > 55.0
        && spare().is_some()
        && let Some(c) = nearest(s, road, Load::Can, feet, 0)
    {
        return c;
    }
    if guards && !hoist {
        return Chore {
            at: cart + V2::new(64.0, 0.0),
            act: None,
        };
    }
    if Stage::from_num(s.stage).over() {
        return Chore {
            at: cart,
            act: None,
        };
    }
    of(cart - V2::new(40.0, 0.0), Act::Push, 0)
}

/// The cage's winches are works like any other, but they move.
pub fn on_cage(road: &Road, work: usize) -> bool {
    let w = road.works.get(work);
    w.is_some_and(|w| w.kind == WorkKind::Cage)
}
