//! `--pilot-mini`: the pilot goes to the zone's mini-boss, strikes it and fights it until one of them
//! falls; after a fall it walks back from the shrine and tries again. How it answers the blows is in
//! `logic/pilot/mini.rs`. With `--pilot-mini-near` it is set down beside it each time instead. The log lines are read by `scripts/mini_report.py`.

use godot::prelude::*;

use super::Session;
use crate::logic::enemy_ai::champion;
use crate::logic::math::V2;
use crate::logic::pilot::nav::Nav;
use crate::logic::pilot::{Fight, Order, View};
use crate::nodes::enemy::EnemyNode;

/// The two who are ordinary spawners of their own secret rooms.
const HOSTS: [&str; 2] = ["ferrymaster", "assayer"];

fn is_mini(e: &EnemyNode) -> bool {
    e.brain().def.is_mini() || HOSTS.contains(&e.kind_key())
}

/// Awake and in a fight.
fn engaged(e: &EnemyNode) -> bool {
    champion::engaged(e.brain()) || !e.brain().def.is_mini() && e.alive() && e.aggro()
}

/// Go for the zone's mini-boss; whatever else is on us comes first. `None`: there is none left.
pub(super) fn order(s: &Session, view: &View, perch: Option<V2>) -> Option<Order> {
    let mut all = s.enemies.iter();
    let (id, e) = all.find(|(_, e)| is_mini(&e.bind()) && e.bind().alive())?;
    let id = id.0;
    // (On the way there, whoever has seen us is dealt with first, or it comes along.)
    let close = if engaged(&e.bind()) { 70.0 } else { 130.0 };
    let far = |f: &crate::logic::pilot::Foe| (f.center - view.feet).length();
    let mut near: Vec<_> = view
        .foes
        .iter()
        .filter(|f| f.id != id && f.aggro && far(f) < close)
        .collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let mut ids: Vec<u32> = near.into_iter().map(|f| f.id).collect();
    ids.push(id);
    Some(Order {
        fight: Fight::Only(ids),
        perch,
        floor_of: engaged(&e.bind())
            .then(|| s.zone.zone().miniboss.as_ref().map(|m| m.1))
            .flatten(),
        ..Default::default()
    })
}

/// The bout so far.
#[derive(Default)]
pub(super) struct Bout {
    /// Since when it is awake (sweep time), and the least HP it had (percent).
    since: Option<f32>,
    low: i32,
    bouts: u32,
    beaten: bool,
    /// How near it has come to the sleeper (px), and when.
    near: Option<(f32, f32)>,
}

/// On the way there without getting any nearer for this long, it is stuck.
const LOST: f32 = 40.0;

impl Bout {
    /// Stuck on the way there (a pit it can't jump out of, say): time for the pause menu's "I'm stuck".
    pub fn stuck(&mut self, s: &Session, t: f32) -> bool {
        let me = s.player.bind().feet();
        let at = s.enemies.values().find(|e| is_mini(&e.bind()));
        let Some(far) = at.map(|e| (e.bind().feet() - me).length()) else {
            return false;
        };
        let (best, since) = self.near.unwrap_or((f32::MAX, t));
        if self.since.is_some() || self.beaten || far < best - 12.0 {
            self.near = Some((far, t));
        } else if t - since > LOST {
            self.near = None;
            godot_print!("[mini] stuck at=({:.0},{:.0})", me.x, me.y);
            return true;
        } else {
            self.near = Some((best, since));
        }
        false
    }

    /// `--pilot-mini-near`: where to be put beside the sleeper, for a run that measures the fight and
    /// not the way there: on its floor, a few steps off.
    pub fn beside(s: &Session, nav: &Nav) -> Option<V2> {
        let e = s.enemies.values().find(|e| is_mini(&e.bind()))?;
        let e = e.bind();
        let me = s.player.bind().feet();
        if !e.alive() || engaged(&e) || (e.feet() - me).length() < 200.0 {
            return None;
        }
        let at = e.feet();
        let floor = (0..160).map(|d| at.y + d as f32);
        let mut floor = floor.filter(|y| nav.standing(V2::new(at.x, *y)));
        let y = floor.next()?;
        let steps = [112.0, -112.0, 96.0, -96.0, 80.0, -80.0, 64.0, -64.0];
        let mut spots = steps.map(|dx| V2::new(at.x + dx, y)).into_iter();
        let eyes = V2::new(0.0, 13.0);
        spots.find(|p| nav.standing(*p) && nav.clear(*p - eyes, V2::new(at.x, y) - eyes))
    }

    /// The time is up: how an unfinished fight stands.
    pub fn time_up(&self, t: f32) {
        if let (Some(since), false) = (self.since, self.beaten) {
            let secs = t - since;
            godot_print!("[mini] unfinished secs={secs:.1} left={}", self.low);
        }
    }

    /// Logs what became of the fight; `true` once it is won.
    pub fn watch(&mut self, s: &Session, t: f32, falls: u32) -> bool {
        let Some(e) = s.enemies.values().find(|e| is_mini(&e.bind())) else {
            return false;
        };
        let e = e.bind();
        let key = e.kind_key();
        let secs = self.since.map_or(0.0, |since| t - since);
        if !e.alive() {
            if !self.beaten && self.since.is_some() {
                self.beaten = true;
                // (falls: of this player.)
                godot_print!(
                    "[mini] beaten key={key} secs={secs:.1} falls={falls} bouts={} at={t:.1}",
                    self.bouts
                );
            }
            return self.beaten;
        }
        if engaged(&e) {
            if self.since.is_none() {
                self.since = Some(t);
                self.low = 100;
                self.bouts += 1;
                godot_print!("[mini] engaged key={key} at={t:.1} hp={}", e.max_hp());
            }
            self.low = self.low.min(e.hp() * 100 / e.max_hp().max(1));
        } else if self.since.take().is_some() {
            let low = self.low;
            godot_print!("[mini] reset key={key} secs={secs:.1} left={low} falls={falls}");
        }
        false
    }
}
