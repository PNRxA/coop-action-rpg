//! "I'm stuck" in the pause menu (rules: `logic::stuck`): what the row says, and the way out.

use godot::prelude::*;

use super::travel::Arrival;
use super::{Game, Session};
use crate::logic::math::V2;
use crate::logic::stuck::{Place, Situation, Way, way_out};

impl Game {
    fn stuck_way(&self, s: &Session) -> Result<Way, &'static str> {
        let zone = s.zone.zone_id.as_str();
        way_out(&Situation {
            zone,
            feet: s.player.bind().feet(),
            rest_point: (s.zone.progress.checkpoint.as_ref())
                .filter(|(z, _)| s.zone.world.zone(z).is_some())
                .map(|(z, p)| (z.as_str(), V2::from_arr(*p))),
            place: if Self::trials_is_room(zone) {
                Place::Trial
            } else if crate::logic::sounding::is_room(zone) {
                Place::Sounding
            } else if crate::logic::lodging::is_lodge(zone) {
                Place::Lodging
            } else if s.haul.here() && Self::haul_at_cart(s) {
                Place::Cart
            } else if s.haul.here() {
                Place::Road
            } else {
                Place::World
            },
            down: !s.combat.vitals.is_alive() || !s.player.bind().alive(),
            travelling: s.zone.fade_active() || s.coop.travelling(),
            trading: s.coop.trade.captures_input(),
            boss_fight: s.enc.boss_active,
            racing: (self.character.quests.active.values()).any(|q| q.race_left.is_some()),
            since_combat: s.time - s.combat.last_fight_t,
        })
    }

    /// The line under the row: where it leads, or why not now.
    pub(super) fn stuck_note(&self) -> Result<String, &'static str> {
        let Some(s) = &self.session else {
            return Err("");
        };
        let name = |z: &str| super::travel::zone_label(s, z);
        Ok(match self.stuck_way(s)? {
            Way::RestPoint(z, _) => format!("Back to your last rest point: {}", name(&z)),
            Way::Home => format!("Back home: {}", name(&s.zone.world.start)),
            Way::LeaveTrial => format!("Leaves the trial, to {}", name(&s.zone.world.start)),
            Way::ClimbOut => "Climbs out of the Sounding".to_owned(),
            Way::ToCart => "Back to the lamp cart".to_owned(),
            Way::LeaveRoad => format!("Leaves the journey, back to {}", Self::haul_leads_to(s)),
        })
    }

    /// The row was picked.
    pub(super) fn stuck_go(&mut self) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        match self.stuck_way(&s) {
            Err(why) => {
                // (It came to this between the menu's last look and the press.)
                s.toast(why);
                crate::nodes::audio::play(crate::logic::audio::ev::UI_LOCKED);
            }
            Ok(way) => {
                godot_print!("[stuck] {way:?}");
                crate::nodes::audio::play(crate::logic::audio::ev::WAYPOINT_TRAVEL);
                match way {
                    Way::RestPoint(z, at) => self.start_return(&mut s, &z, Arrival::Pos(at)),
                    Way::Home => {
                        let home = s.zone.world.start.clone();
                        // (Else picking it again leads back: a free trip to town and out.)
                        let spawn = s.zone.world.zone(&home).map(|z| z.spawn.arr());
                        s.zone.progress.checkpoint = spawn.map(|p| (home.clone(), p));
                        s.zone.save_progress();
                        self.start_return(&mut s, &home, Arrival::Spawn);
                    }
                    Way::LeaveTrial => self.trials_leave(&mut s),
                    Way::ClimbOut => self.sounding_leave(&mut s),
                    Way::ToCart => self.haul_to_cart(&mut s),
                    Way::LeaveRoad => self.haul_go_back(&mut s),
                }
            }
        }
        self.session = Some(s);
        self.close_pause();
    }
}
