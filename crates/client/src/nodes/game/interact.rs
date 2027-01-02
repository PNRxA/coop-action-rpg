//! Game glue for the interaction arbiter (`logic::interact`): once per tick, before the NPC,
//! zone and professions ticks, every system lists what the player is in reach of, one target
//! is chosen, and the Up press (if gameplay input is free) is routed to it alone.

use coop_sim::haul::run::Stage;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::interact::{self, Candidate, UpKeys, Verdict};
use crate::nodes::hands;

impl Game {
    pub(super) fn interact_tick(&mut self, s: &mut Session) {
        let (feet, facing, alive) = {
            let p = s.player.bind();
            (p.feet(), f32::from(p.facing()), p.alive())
        };
        let free = alive
            && !self.menu_is_open()
            // (Flying, Up is a direction.)
            && !self.dev.cheats.noclip
            && !s.zone.overlay_open()
            && !s.zone.fade_active()
            && !s.quests.dialogue_open()
            && !s.social.captures_input()
            && !s.lodging.captures_input()
            // (Up in the trade window talked to the townsperson behind it.)
            && !s.coop.captures_input()
            && !self.prof_busy(s)
            && !s.charts.busy()
            // (Up is a slash's direction, and nothing else.)
            && !s.coop.duel.on();
        if std::mem::take(&mut s.zone.up_spent) || !free {
            s.interact = Verdict::default();
            s.interact_up.drop_press();
            return;
        }
        let mut cands: Vec<Candidate> = Vec::new();
        self.quests_candidates(s, feet, &mut cands);
        self.prof_candidates(s, feet, &mut cands);
        self.charts_candidates(s, feet, &mut cands);
        self.trials_candidates(s, feet, &mut cands);
        self.giant_candidates(s, feet, &mut cands);
        self.haul_candidates(s, feet, &mut cands);
        self.lamps_candidates(s, feet, &mut cands);
        self.afterlight_candidates(s, &mut cands);
        self.lodging_candidates(s, feet, &mut cands);
        if let Some(props) = &s.zone.props {
            props.interact_candidates(feet, &mut cands);
        }
        // Other players (Up: face them, to trade or for a duel), only when nothing else is in reach (`logic::interact`).
        // Not during a Lantern Trial's countdown or run (there Up is the lantern and the bell),
        // a boss encounter or a fight: a trade window would stop a player mid-fight.
        // (Nor beside the lamp cart while she rolls: there everybody stands together, and Up is for her.)
        let hauls = s.haul.stage() == Stage::Rolls && !Self::haul_rests(s);
        if s.net.is_some() && s.trade_wait().is_none() && !hauls {
            for (i, r) in s.remotes.values().enumerate() {
                let r = r.bind();
                if r.has_state() && !r.is_downed() {
                    cands.push(
                        Candidate::new(
                            interact::Source::Player,
                            i,
                            r.feet(),
                            crate::logic::trade::RANGE * 0.5,
                        )
                        .vertical(20.0, 20.0),
                    );
                }
            }
        }
        self.companion_candidates(s, &mut cands);
        let target = interact::pick(feet, facing, &cands);
        // Up is also the up-slash's and the shot's aim: `UpPress` tells which one this is.
        let keys = UpKeys {
            pressed: hands::just_pressed("move_up") && !self.opts.bot,
            held: hands::pressed("move_up"),
            attacking: hands::pressed("attack")
                || s.player.bind().swing_age().is_some()
                || s.ranged.aiming()
                || s.magic.aiming(),
            ranged: s.ranged.wielded() || s.magic.wielded(),
            timing: crate::nodes::prefs::timing(),
        };
        let used = s.interact_up.step(s.time, keys, target);
        if let Some(t) = used {
            godot_print!("[interact] {:?} #{}", t.source, t.index);
        }
        s.interact = Verdict {
            target: used.or(target),
            pressed: used.is_some(),
        };
    }
}
