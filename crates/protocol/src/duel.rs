//! Friendly duels (`GameEvent::Duel`, protocol v30, docs/DUELS.md). The relay looks at nothing but
//! `to`; what the numbers mean is in `coop_client::logic::duel`.

use serde::{Deserialize, Serialize};

use crate::PlayerId;

/// Most finished rounds a [`DuelSnap`] tells of (best of three, and one played again).
pub const DUEL_MAX_ROUNDS: usize = 4;

/// What the two agreed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelRules {
    /// Blows are counted (twelve put a light out), instead of putting the other's light out.
    pub hits: bool,
    /// Rounds: best of this many (1 or 3).
    pub best_of: u8,
    /// Neither gear, level, skills nor assist options count.
    pub even: bool,
}

/// The ground of a duel (px): from `x0` to `x1`, around the floor at `y`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DuelRing {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
}

/// How a duel stands, as one of the two sees it. Both say it to their zone on every change, once a
/// second and when somebody comes in: watchers and late joiners need nothing else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DuelSnap {
    pub id: u32,
    /// The other fighter.
    pub foe: PlayerId,
    pub rules: DuelRules,
    pub ring: DuelRing,
    /// Client-side number: taking places, counting down, fighting...
    pub phase: u8,
    /// Seconds the phase still lasts.
    pub left: f32,
    /// What is left of the sender's light (of 1000).
    pub light: u16,
    /// The sender's light at the end of each round that is over for them, in order. When both have
    /// told theirs, both know who won it.
    pub ends: Vec<u16>,
    /// The sender gave the whole duel up.
    pub gave_up: bool,
    /// How strong the sender's character is, for a duel in which gear counts.
    pub might: u32,
}

/// Append only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DuelMsg {
    // ---- To the other one alone ----
    /// `id` names the duel if it comes to one.
    Ask {
        id: u32,
        rules: DuelRules,
    },
    Accept {
        id: u32,
        ring: DuelRing,
    },
    /// `why`: client-side number (declined, doesn't take duels, busy, no room).
    Decline {
        id: u32,
        why: u8,
    },
    /// The sender asks no longer.
    Withdraw {
        id: u32,
    },
    // ---- To the zone ----
    State(DuelSnap),
    /// The duel ends without a result (`why`: client-side number).
    Off {
        id: u32,
        why: u8,
    },
    /// The sender's blow `seq` meets the other fighter as the sender sees them. What becomes of it
    /// is theirs to say ([`DuelMsg::Met`]).
    Blow {
        id: u32,
        round: u8,
        seq: u32,
        /// Client-side number: swung, shot, cast...
        kind: u8,
        /// Share of a whole light (of 1000).
        weight: u16,
        /// Where it comes from.
        from: [f32; 2],
        /// Knock-back, percent of the usual.
        knock: u16,
    },
    /// What became of the other fighter's blow `seq`: client-side number (taken, dodged,
    /// deflected), what it cost and the light that is left.
    Met {
        id: u32,
        seq: u32,
        how: u8,
        cost: u16,
        light: u16,
    },
}
