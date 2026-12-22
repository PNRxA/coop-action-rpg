//! `--pilot-mini`: the pilot goes to the zone's mini-boss, strikes it and fights it until one of them
//! falls; after a fall it walks back from the shrine and tries again. How it answers the blows is in
//! `logic/pilot/mini.rs`. The log lines are read by `scripts/mini_report.py`.

use godot::prelude::*;

use super::Session;
use crate::logic::enemy_ai::champion;
use crate::logic::math::V2;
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

/// Go for the zone's mini-boss; whatever else is right on us comes first. `None`: there is none left.
pub(super) fn order(s: &Session, view: &View, perch: Option<V2>) -> Option<Order> {
    let id = s
        .enemies
        .iter()
        .find(|(_, e)| is_mini(&e.bind()) && e.bind().alive())?
        .0
        .0;
    let far = |f: &crate::logic::pilot::Foe| (f.center - view.feet).length();
    let mut near: Vec<_> = view
        .foes
        .iter()
        .filter(|f| f.id != id && f.aggro && far(f) < 70.0)
        .collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let mut ids: Vec<u32> = near.into_iter().map(|f| f.id).collect();
    ids.push(id);
    Some(Order {
        fight: Fight::Only(ids),
        perch,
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
}

impl Bout {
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
