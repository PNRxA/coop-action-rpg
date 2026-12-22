//! Game glue for the assist options (`logic/assist.rs`): the player's factors as set now, the
//! timing windows and the turn of a slash before the player's tick, and `--assist-log`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use coop_protocol::EntityId;
use godot::classes::Os;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::access::AimAssist;
use crate::logic::assist::{self, Shares};
use crate::logic::enemy_ai::{AttackId, Mode};
use crate::logic::math::Rect;
use crate::logic::movement::MoveInput;
use crate::nodes::prefs;
use crate::nodes::projectiles::PROJ_ENTITY_BASE;

/// What of blows and hazards our character feels.
pub(super) fn shares() -> Shares {
    Shares {
        blows: prefs::damage_taken(),
        hazards: prefs::hazards(),
    }
}

thread_local! {
    /// `--assist-log`: wind-ups under way (attack, when it began). `None`: not asked for.
    static WINDUPS: RefCell<Option<BTreeMap<EntityId, (AttackId, f32)>>> =
        RefCell::new(asked("--assist-log").then(BTreeMap::new));
}

fn asked(flag: &str) -> bool {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .any(|a| *a == flag)
}

impl Game {
    /// Right before the local player's tick.
    pub(super) fn assist_before_player(
        &self,
        s: &mut Session,
        input: &MoveInput,
        boxes: &[(EntityId, Rect)],
    ) {
        let help = prefs::aim_assist();
        let mut p = s.player.bind_mut();
        p.set_timing(prefs::timing());
        let level = !input.up && !input.down && input.x.abs() < 0.2;
        if help != AimAssist::Strong
            || !input.attack_pressed
            || !level
            || p.swing_age().is_some()
            || p.controller().ranged
        {
            return;
        }
        let foes = boxes
            .iter()
            .filter(|(id, _)| id.0 < PROJ_ENTITY_BASE)
            .map(|(_, r)| *r);
        let reach = 32.0 * p.controller().params.attack_reach;
        if let Some(f) = assist::turn_to_foe(help, p.facing(), p.hurtbox(), reach, foes) {
            p.controller_mut().facing = f;
        }
    }

    /// `--assist-log`: how long each wind-up really was on this screen, authority or not.
    pub(super) fn assist_log(&self, s: &Session) {
        WINDUPS.with_borrow_mut(|w| {
            let Some(open) = w else { return };
            for (id, e) in &s.enemies {
                let e = e.bind();
                let b = e.brain();
                let now = b.winding_up().then_some(b.n);
                let was = open.get(id).copied();
                if was.map(|(n, _)| n) == now {
                    continue;
                }
                if let Some((n, t)) = was {
                    // (Cut short by a hit: not a measure.)
                    let whole = matches!(b.mode, Mode::Attack | Mode::Fall);
                    godot_print!(
                        "[assist] windup e={} k={} {} {:.2}s{} others={}",
                        id.0,
                        b.def.key,
                        n.name(),
                        s.time - t,
                        if whole { "" } else { " cut" },
                        s.remotes.len()
                    );
                    open.remove(id);
                }
                if let Some(n) = now {
                    open.insert(*id, (n, s.time));
                }
            }
        });
    }
}
