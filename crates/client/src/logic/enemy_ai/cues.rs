//! Sounds of what happens *after* a telegraph (a landing, a shot, a line that snaps), worked out on
//! every client from two looks at the replicated state, so nothing is sent for them. (Telegraphs
//! have theirs from `EnemyTelegraph`: `sounds.attacks`.)

use super::{Archetype, AttackId, EnemyBrain, Mode};

/// What matters of a brain's state for [`sound`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    alive: bool,
    mode: Mode,
    n: AttackId,
    tied: bool,
    phase: u8,
}

impl Look {
    pub fn of(b: &EnemyBrain) -> Self {
        Self {
            alive: b.alive(),
            mode: b.mode,
            n: b.n,
            tied: b.def.archetype == Archetype::Splicer && b.r == 1,
            phase: b.phase,
        }
    }
}

/// The sound of going from `was` to how `b` is now.
pub fn sound(was: Look, b: &EnemyBrain) -> Option<&'static str> {
    let now = Look::of(b);
    if !was.alive || was == now {
        return None;
    }
    let began = |m: Mode| now.mode == m && was.mode != m;
    Some(match b.def.archetype {
        Archetype::Splicer if was.tied && !now.tied => "splicer_snap",
        _ if !now.alive => return None,
        Archetype::Leaper if began(Mode::Recover) && was.n == AttackId::Bound => "thudkin_land",
        Archetype::Sniper if began(Mode::Attack) => "glintwing_shot",
        Archetype::Blinker if began(Mode::Attack) && now.n == AttackId::Step => {
            if b.def.ai.lamp != 0 {
                "assayer_step"
            } else {
                "lacuna_step"
            }
        }
        Archetype::Blinker if began(Mode::Attack) && now.n == AttackId::Reave => "lacuna_reave",
        Archetype::Bearer if began(Mode::Attack) => "lintelhob_butt",
        Archetype::Crusher if began(Mode::Attack) => "lodehulk_press",
        Archetype::Boss if super::scales::is(b) => {
            if now.phase == 3 && was.phase == 2 {
                "poise_line_snap"
            } else if was.mode == Mode::Attack
                && was.n == AttackId::Tip
                && matches!(now.mode, Mode::Recover | Mode::Stunned | Mode::PhaseShift)
            {
                "poise_level"
            } else {
                return None;
            }
        }
        _ => return None,
    })
}
