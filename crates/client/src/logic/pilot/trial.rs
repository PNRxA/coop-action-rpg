//! How the pilot plays the Lantern Trials (docs/TRIALS.md): one [`Order`] a frame from what a
//! player can see of the run. Two styles, to measure what cooperation is worth:
//!
//! - **coordinated** (the default): roles by player order. The lantern's bearer waits while the
//!   others clear the way and the defenders stay in its light; each player takes its own plates;
//!   each takes its own member of a tether, the endangered tether first.
//! - **uncoordinated** (`--pilot-solo-minded`): everyone plays as if alone. Defenders charge
//!   whatever is nearest (out of the light), the bearer never waits, everyone runs to the
//!   nearest plate, everyone hits the nearest foe.

use super::super::math::V2;
use super::super::trials::{LANTERN_REACH, Phase, TrialKind};
use super::{AROUND, Fight, Foe, Order};

/// The run as the pilot sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrialView {
    pub kind: TrialKind,
    pub phase: Phase,
    /// My place among the players in the zone (sorted ids), and how many there are.
    pub role: usize,
    pub party: usize,
    pub coordinated: bool,
    /// Ring the bell once this many are here.
    pub ring_at: usize,
    pub bell: V2,
    pub feet: V2,
    // Lantern.
    pub carrying: bool,
    pub carried: bool,
    pub item: V2,
    pub altar: V2,
    pub bearer: Option<V2>,
    pub light_r: f32,
    // Plates: (lock, where, latch left); locks open (bit = lock).
    pub plates: Vec<(u8, V2, f32)>,
    pub open: u32,
    // Tethers of this wave: members and window left; cleared tethers (bit = index).
    pub tethers: Vec<(Vec<u32>, f32)>,
    pub hall_mid: V2,
    pub foes: Vec<Foe>,
}

/// What the trial strategy remembers between frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Memory {
    /// Solo lantern: set down to fight (the clear-out in progress).
    pub set_down: bool,
    /// Uncoordinated plates: the plate I am going for and since when.
    pub plate: Option<(usize, f32)>,
    pub t: f32,
}

/// Interaction keys (`Order::tap_up`).
pub const TAP_BELL: u32 = 1;
pub const TAP_TAKE: u32 = 2;
pub const TAP_DROP: u32 = 3;
pub const TAP_DELIVER: u32 = 4;

/// This frame's order.
pub fn order(v: &TrialView, m: &mut Memory, dt: f32) -> Order {
    m.t += dt;
    match v.phase {
        Phase::Lobby => {
            if v.role == 0 && v.party >= v.ring_at {
                Order {
                    go: Some((v.bell, 8.0)),
                    tap_up: Some(TAP_BELL),
                    menu: Some("Begin the trial"),
                    ..Default::default()
                }
            } else {
                Order {
                    go: Some((v.bell + V2::new(12.0 + 10.0 * v.role as f32, 0.0), 10.0)),
                    ..Default::default()
                }
            }
        }
        Phase::Countdown | Phase::Done => Order::default(),
        Phase::Running => match v.kind {
            TrialKind::Lantern => lantern(v, m),
            TrialKind::Plates | TrialKind::Light => plates(v, m),
            TrialKind::Linked => tethers(v),
        },
    }
}

fn toward_altar(v: &TrialView) -> f32 {
    if v.altar.x >= v.feet.x { 1.0 } else { -1.0 }
}

/// Foes in the way of a bearer at `at` walking `dir`.
fn ahead(v: &TrialView, at: V2, dir: f32, dist: f32) -> bool {
    v.foes.iter().any(|f| {
        let dx = (f.feet.x - at.x) * dir;
        dx > -20.0 && dx < dist && (f.feet.y - at.y).abs() < 70.0 && (f.aggro || dx < dist * 0.6)
    })
}

fn lantern(v: &TrialView, m: &mut Memory) -> Order {
    let solo = v.party <= 1;
    let bearer_role = v.role == 0;
    let dir = toward_altar(v);
    if v.carrying {
        if (v.feet - v.altar).length() <= LANTERN_REACH * 2.0 {
            return Order {
                go: Some((v.altar, 6.0)),
                tap_up: Some(TAP_DELIVER),
                no_attack: true,
                ..Default::default()
            };
        }
        let threat = ahead(v, v.feet, dir, if solo { 110.0 } else { 70.0 });
        // With friends, a foe already on the bearer (one that got past the guard or came from
        // behind) is fought too: set down, as alone (defect 18: waiting with the lantern held
        // took ~25 contact hits a run and always ended at the floor of 10).
        let on_me = !solo
            && v.coordinated
            && v.foes
                .iter()
                .any(|f| f.aggro && (f.feet - v.feet).length() < 56.0);
        if (threat || on_me) && (solo || v.coordinated) {
            if solo || on_me {
                // Set it down and fight in its light.
                m.set_down = true;
                return Order {
                    go: Some((v.feet, 40.0)),
                    tap_up: Some(TAP_DROP),
                    no_attack: true,
                    ..Default::default()
                };
            }
            // With friends: wait for them to clear the way (step back from anything close).
            let close = v.foes.iter().any(|f| (f.feet - v.feet).length() < 40.0);
            return Order {
                go: close.then_some((v.feet - V2::new(dir * 30.0, 0.0), 6.0)),
                no_attack: true,
                ..Default::default()
            };
        }
        return Order {
            go: Some((v.altar, 6.0)),
            no_attack: true,
            ..Default::default()
        };
    }
    if !v.carried {
        // It lies somewhere: clear around it, then the bearer takes it.
        let r = v.light_r + 30.0;
        let busy = v.foes.iter().any(|f| {
            (f.feet - v.item).length() < r && (f.aggro || (f.feet - v.item).length() < r * 0.7)
        });
        let fight = Fight::Near(v.item, r);
        let leash = (solo || v.coordinated).then_some((v.item, v.light_r));
        if (solo || bearer_role) && !busy {
            m.set_down = false;
            return Order {
                go: Some((v.item, 8.0)),
                tap_up: Some(TAP_TAKE),
                fight,
                leash,
                ..Default::default()
            };
        }
        return Order {
            go: Some((v.item + V2::new(dir * 24.0, 0.0), 16.0)),
            fight,
            leash,
            ..Default::default()
        };
    }
    // Someone else carries it: guard them.
    let b = v.bearer.unwrap_or(v.item);
    if v.coordinated {
        Order {
            go: Some((b + V2::new(dir * (26.0 + 12.0 * v.role as f32), 0.0), 14.0)),
            fight: Fight::Near(b, v.light_r + 50.0),
            leash: Some((b, v.light_r + 10.0)),
            ..Default::default()
        }
    } else {
        Order {
            go: Some((v.altar, 10.0)),
            fight: Fight::Around(AROUND * 1.5),
            ..Default::default()
        }
    }
}

fn plates(v: &TrialView, m: &mut Memory) -> Order {
    let Some(next) = v
        .plates
        .iter()
        .map(|p| p.0)
        .filter(|l| v.open & (1 << l) == 0)
        .min()
    else {
        return Order::default();
    };
    let mut lock: Vec<(usize, V2, f32)> = v
        .plates
        .iter()
        .enumerate()
        .filter(|(_, p)| p.0 == next)
        .map(|(i, p)| (i, p.1, p.2))
        .collect();
    // Upper plates first (a stable order for roles).
    lock.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    let fight = Fight::Around(70.0);
    let stand = |p: V2| Order {
        go: Some((p, 3.0)),
        fight: fight.clone(),
        ..Default::default()
    };
    let dist = |p: V2| (p.x - v.feet.x).abs() + (p.y - v.feet.y).abs() * 2.0;
    if !v.coordinated && v.party > 1 {
        // Run to the nearest plate, give up after a few seconds and try another.
        let pick = match m.plate {
            Some((i, since)) if lock.iter().any(|p| p.0 == i) && m.t - since < 5.0 => i,
            _ => {
                let i = lock
                    .iter()
                    .min_by(|a, b| dist(a.1).total_cmp(&dist(b.1)))
                    .map_or(0, |p| p.0);
                let i = match m.plate {
                    Some((old, _)) if old == i && lock.len() > 1 => {
                        lock.iter().find(|p| p.0 != old).map_or(i, |p| p.0)
                    }
                    _ => i,
                };
                m.plate = Some((i, m.t));
                i
            }
        };
        let at = lock.iter().find(|p| p.0 == pick).map_or(v.feet, |p| p.1);
        return stand(at);
    }
    // Mine: every party-th plate from my role (all of them alone).
    let n = v.party.max(1);
    let mine: Vec<&(usize, V2, f32)> = if n >= lock.len() {
        lock.iter().skip(v.role % lock.len()).take(1).collect()
    } else {
        lock.iter()
            .enumerate()
            .filter(|(i, _)| i % n == v.role % n)
            .map(|(_, p)| p)
            .collect()
    };
    // Stand on one that isn't held yet (the nearest); when all of mine hold, stay on the
    // one held the shortest (it runs out first).
    let on = mine
        .iter()
        .find(|p| (p.1.x - v.feet.x).abs() <= 12.0 && (p.1.y - v.feet.y).abs() <= 6.0);
    let free: Vec<&&(usize, V2, f32)> = mine.iter().filter(|p| p.2 <= 0.0).collect();
    // With none of mine holding yet, start with the highest plate: climbing takes long and
    // dropping is quick, so the latch then only has to last the way down (a player learns this
    // after a miss or two). Then the nearest.
    let none_held = mine.iter().all(|p| p.2 <= 0.0);
    let pick = if none_held && mine.len() > 1 {
        free.iter().min_by(|a, b| {
            a.1.y
                .total_cmp(&b.1.y)
                .then(dist(a.1).total_cmp(&dist(b.1)))
        })
    } else {
        free.iter()
            .filter(|p| on.is_none_or(|o| o.0 != p.0))
            .min_by(|a, b| dist(a.1).total_cmp(&dist(b.1)))
    };
    if let Some(p) = pick {
        // (Held by standing on it: the latch is full while we are there; go on to the next.)
        if on.is_none_or(|o| o.2 > 0.0) {
            return stand(p.1);
        }
    }
    if let Some(o) = on {
        return stand(o.1);
    }
    match mine.iter().min_by(|a, b| a.2.total_cmp(&b.2)) {
        Some(p) => stand(p.1),
        None => Order::default(),
    }
}

/// A tether member this low is "softened": leave it until its partners are low too.
const SOFT: f32 = 0.35;

fn tethers(v: &TrialView) -> Order {
    let foe = |id: &u32| v.foes.iter().find(|f| f.id == *id);
    let frac = |f: &Foe| f.hp as f32 / f.max_hp.max(1) as f32;
    let dist = |f: &Foe| (f.feet.x - v.feet.x).abs() + (f.feet.y - v.feet.y).abs();
    let mut prefs: Vec<u32> = Vec::new();
    if v.coordinated {
        // The endangered tether first (all of it); then wear every member of a tether down
        // before felling any (they rise again unless all fall within the window), my own
        // member first.
        let mut order: Vec<&(Vec<u32>, f32)> = v.tethers.iter().collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (members, window) in order {
            let mut alive: Vec<&Foe> = members.iter().filter_map(foe).collect();
            if alive.is_empty() {
                continue;
            }
            if *window > 0.0 {
                alive.sort_by(|a, b| dist(a).total_cmp(&dist(b)));
                prefs.extend(alive.iter().map(|f| f.id));
                continue;
            }
            let mine = alive[v.role % alive.len()].id;
            let all_soft = alive.iter().all(|f| frac(f) < SOFT);
            let mut cands: Vec<&Foe> = if all_soft {
                alive.clone()
            } else {
                alive.iter().copied().filter(|f| frac(f) >= SOFT).collect()
            };
            cands.sort_by(|a, b| {
                (b.id == mine)
                    .cmp(&(a.id == mine))
                    .then(dist(a).total_cmp(&dist(b)))
            });
            prefs.extend(cands.iter().map(|f| f.id));
        }
    }
    if prefs.is_empty() {
        let fight = if v.coordinated {
            Fight::Around(AROUND * 2.0)
        } else {
            Fight::Around(AROUND * 3.0)
        };
        return Order {
            go: Some((v.hall_mid, 24.0)),
            fight,
            ..Default::default()
        };
    }
    Order {
        go: Some((v.hall_mid, 24.0)),
        fight: Fight::Only(prefs),
        ..Default::default()
    }
}
