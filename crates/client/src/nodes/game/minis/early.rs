//! What the mini-bosses of the Mossy Ruins and the Crystal Caverns do to our player: Old Tollbar's
//! toll, Old Siphon's draught, the Snuffer's darkness.

use coop_protocol::EntityId;

use super::super::{Game, Session};
use crate::logic::enemy_ai::EnemyBrain;
use crate::logic::enemy_ai::champion::{self, own_early};
use crate::logic::loot::Drop;
use crate::logic::math::V2;
use crate::logic::wind::AirCurrent;
use crate::nodes::{audio, theme};

#[derive(Default)]
pub struct State {
    /// Whose box holds our coins (`Character::toll_held`).
    toll: Option<EntityId>,
}

/// Coins that fall out of it can be picked up after this long (s).
const PAID_DELAY: f32 = 0.35;

pub fn air(b: &EnemyBrain, feet: V2, player: V2) -> AirCurrent {
    AirCurrent {
        push: own_early::draught_pull(b, feet, player),
        lift: 0.0,
    }
}

impl Game {
    pub(super) fn minis_early_tick(&mut self, s: &mut Session, _dt: f32) {
        self.toll_tick(s);
        // Only for those in its fight: elsewhere in the zone nobody would know why, and what we last
        // heard of one far off may be long past.
        let dark = s
            .enemies
            .iter()
            .any(|(id, e)| own_early::dark_left(e.bind().brain()) > 0.0 && Self::mini_near(s, *id));
        s.zone.lighting.set_dark(dark);
    }

    /// Every client looks after its own coins: whoever strikes it down, they come back doubled. The
    /// first half goes straight back into the purse, only the gift on top lies on the ground.
    fn toll_tick(&mut self, s: &mut Session) {
        let Some(id) = s.minis.early.toll else {
            // (Left in the box when the game last stopped.)
            if self.character.toll_held > 0 {
                self.minis_early_leave(s);
            }
            return;
        };
        let how = s.enemies.get(&id).map(|e| {
            let e = e.bind();
            (e.alive(), champion::asleep(e.brain()), e.feet())
        });
        match how {
            Some((false, _, feet)) => {
                s.minis.early.toll = None;
                let n = self.character.take_toll_back();
                self.spawn_drops(s, feet, vec![Drop::Coins(n)], PAID_DELAY);
                s.rpg.hud.push(
                    &format!("The toll box bursts: your {n} coins, and {n} more"),
                    theme::COL_COIN,
                );
                godot::global::godot_print!("[mini] toll of {n} paid back doubled");
            }
            Some((true, false, _)) => {}
            // It has gone back to sleep, or is no longer there.
            _ => self.minis_early_leave(s),
        }
    }

    /// What it still holds comes back as it was.
    pub(super) fn minis_early_leave(&mut self, s: &mut Session) {
        s.minis.early.toll = None;
        let n = self.character.take_toll_back();
        if n == 0 {
            return;
        }
        s.rpg
            .hud
            .push(&format!("{n} coins of toll returned"), theme::COL_COIN);
        godot::global::godot_print!("[mini] toll of {n} returned");
    }

    pub(super) fn minis_early_hurt(&mut self, s: &mut Session, key: &str, _amount: i32) {
        if key == "tollbar" {
            self.pay_toll(s);
        }
    }

    /// Its raised bar hit us: some coins jump out of the purse and into its slot.
    fn pay_toll(&mut self, s: &mut Session) {
        let taker = s.enemies.iter().find_map(|(id, e)| {
            let e = e.bind();
            own_early::takes_toll(e.brain()).then(|| (*id, e.center()))
        });
        let level = crate::logic::balance::balance().zone_level(&s.zone.zone_id);
        let n = own_early::toll(self.character.coins, level);
        let Some((id, at)) = taker.filter(|_| n > 0) else {
            return;
        };
        self.character.pay_toll(n);
        s.minis.early.toll = Some(id);
        let from = s.player.bind().feet() - V2::new(0.0, 16.0);
        s.combat.fx.bind_mut().coins_fly(from, at);
        audio::play_at(crate::logic::audio::ev::COIN, from);
        s.rpg
            .hud
            .push(&format!("Old Tollbar takes {n} coins"), theme::bad());
        godot::global::godot_print!(
            "[mini] toll of {n} taken ({} held)",
            self.character.toll_held
        );
    }
}
