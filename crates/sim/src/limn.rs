//! The mark a focus's hits leave on a foe, as it rides on a hit (docs/MAGIC.md).

use std::sync::OnceLock;

use serde::Deserialize;

use super::coop::HitStatus;

/// The mark a focus's hits leave (`statuses.json` `limned`: how much more the blow does).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LimnDef {
    pub secs: f32,
    /// A foe whose light was struck out can't be limned again for this long.
    pub again_secs: f32,
}

/// Its numbers (`magic.json`, which has the focuses' own besides).
pub fn limn_def() -> &'static LimnDef {
    #[derive(Deserialize)]
    struct File {
        limn: LimnDef,
    }
    static DEF: OnceLock<LimnDef> = OnceLock::new();
    DEF.get_or_init(|| {
        let text = include_str!("../../../godot/data/magic.json");
        let f: File = serde_json::from_str(text).expect("magic.json is valid");
        f.limn
    })
}

/// `GameEvent::FocusLit::how` of a light that a blow struck out.
pub const STRUCK: u8 = 5;

/// Flags in the status byte of a [`HitStatus`] inside the game, before it becomes a `Hit`: it limns the
/// foe / it strikes its light out (nobody sets that one: `Hit::strikes` says it). The low bits are the
/// status it carries itself, [`NO_STATUS`] for none.
pub const LIMNS: u8 = 0x80;
pub const STRIKES: u8 = 0x40;
pub const NO_STATUS: u8 = 0x3f;

/// (the status it carries, limns, strikes) of a hit's status byte.
pub fn split_status(b: u8) -> (Option<u8>, bool, bool) {
    let st = b & NO_STATUS;
    (
        (st != NO_STATUS).then_some(st),
        b & LIMNS != 0,
        b & STRIKES != 0,
    )
}

/// A hit without a status of its own.
pub fn no_status() -> HitStatus {
    HitStatus {
        status: NO_STATUS,
        secs: 0.0,
        power: 0,
        stacks: 0,
    }
}

/// A blow that strikes out a light worth `more` percent. (Bounded: it comes over the wire.)
pub fn brighter(damage: i32, more: i32) -> i32 {
    damage.saturating_mul(100 + more.clamp(0, 300)) / 100
}

/// A hit's status with the caster's mark on it; `more`: what the caster's relics add to the blow
/// that strikes the light out (it rides in the high half of the stacks, in tens).
pub fn limning(status: Option<HitStatus>, more: i32) -> HitStatus {
    let mut st = status.unwrap_or_else(no_status);
    st.status |= LIMNS;
    st.stacks = st.stacks.min(15) | ((more / 10).clamp(0, 15) as u8) << 4;
    st
}

/// (stacks, the caster's extra) of a hit's stacks byte.
pub fn unpack(stacks: u8, limns: bool) -> (u8, i32) {
    if limns {
        (stacks & 15, i32::from(stacks >> 4) * 10)
    } else {
        (stacks, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_bytes_keep_the_status_and_the_flags_apart() {
        for st in 0..=6 {
            assert_eq!(split_status(st), (Some(st), false, false));
            assert_eq!(split_status(st | LIMNS), (Some(st), true, false));
        }
        assert_eq!(split_status(NO_STATUS | STRIKES), (None, false, true));
    }

    #[test]
    fn a_mark_rides_beside_the_hits_own_status() {
        let own = HitStatus {
            status: 2,
            secs: 3.0,
            power: 4,
            stacks: 2,
        };
        let st = limning(Some(own), 35);
        assert_eq!(split_status(st.status), (Some(2), true, false));
        assert_eq!(unpack(st.stacks, true), (2, 30));
        assert_eq!((st.secs, st.power), (own.secs, own.power));
        assert_eq!(split_status(limning(None, 0).status), (None, true, false));
        assert_eq!(unpack(200, false), (200, 0));
        assert_eq!((brighter(100, 60), brighter(100, 9000)), (160, 400));
    }
}
