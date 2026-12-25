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

/// A wind-up as it began.
#[derive(Clone, Copy)]
struct Seen {
    attack: AttackId,
    at: f32,
    /// The length it was given (on a puppet: what was left when it was first seen).
    set: f32,
    others: usize,
}

thread_local! {
    /// `--assist-log`: wind-ups under way. `None`: not asked for.
    static WINDUPS: RefCell<Option<BTreeMap<EntityId, Seen>>> =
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
        // (On even footing in a duel the options for easier fights rest.)
        let (timing, even) = (s.timing(), s.coop.duel.even());
        let mut p = s.player.bind_mut();
        p.set_timing(timing);
        // (Asked anew every tick until the swing starts: a press during a dash or a stagger turns
        // the slash that follows, never the dash.)
        p.controller_mut().turn_to = None;
        let level = !input.up && !input.down && input.x.abs() < 0.2;
        if help != AimAssist::Strong
            || even
            || !(input.attack_pressed || p.controller().attack_waiting())
            || !level
            || p.controller().ranged
        {
            return;
        }
        let foes = boxes
            .iter()
            .filter(|(id, _)| id.0 < PROJ_ENTITY_BASE)
            .map(|(_, r)| *r);
        let reach = 32.0 * p.controller().params.attack_reach;
        let turn = assist::turn_to_foe(help, p.facing(), p.hurtbox(), reach, foes);
        p.controller_mut().turn_to = turn;
    }

    /// `--assist-log`: how long each wind-up really was on this screen (with every hit-stop in
    /// it) and how long it was set to be, authority or not.
    pub(super) fn assist_log(&self, s: &Session) {
        WINDUPS.with_borrow_mut(|open| {
            let Some(open) = open else { return };
            for (id, e) in &s.enemies {
                let e = e.bind();
                let b = e.brain();
                let now = b.winding_up().then_some(b.n);
                let was = open.get(id).copied();
                if was.map(|w| w.attack) == now {
                    continue;
                }
                if let Some(w) = was {
                    // (Cut short by a hit: not a measure.)
                    let whole = matches!(b.mode, Mode::Attack | Mode::Fall);
                    godot_print!(
                        "[assist] windup e={} k={} {} {:.2}s{} set={:.2} others={}",
                        id.0,
                        b.def.key,
                        w.attack.name(),
                        s.time - w.at,
                        if whole { "" } else { " cut" },
                        w.set,
                        w.others
                    );
                    open.remove(id);
                }
                if let Some(n) = now {
                    let seen = Seen {
                        attack: n,
                        at: s.time,
                        set: b.t,
                        others: s.remotes.len(),
                    };
                    open.insert(*id, seen);
                }
            }
        });
    }
}
