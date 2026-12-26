//! Which zones are lodgings, and whose (`lodge-<owner>`). Everything else about them is the game's.

use coop_protocol::{PlayerId, PublicId};

/// Zone id prefix of a lodging.
pub const PREFIX: &str = "lodge-";
/// The hand-made room every lodging is built from.
pub const BASE_ZONE: &str = "lodge";

/// Whose room it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    /// A player the world knows across visits: `lodge-p<16 hex>`. The same room every time,
    /// with or without them.
    Known(PublicId),
    /// Somebody without an identity, by connection: `lodge-<hex>` (solo: `lodge-0`).
    Conn(u32),
}

impl Owner {
    /// The player on connection `id` who is `who` to the world.
    pub fn new(id: PlayerId, who: PublicId) -> Self {
        if who.is_none() {
            Owner::Conn(id.0)
        } else {
            Owner::Known(who)
        }
    }

    pub fn zone_id(self) -> String {
        match self {
            Owner::Known(who) => format!("{PREFIX}p{who}"),
            Owner::Conn(id) => format!("{PREFIX}{id:x}"),
        }
    }
}

/// The owner of a lodging zone id.
pub fn owner_of(zone: &str) -> Option<Owner> {
    let id = zone.strip_prefix(PREFIX)?;
    let owner = match id.strip_prefix('p') {
        Some(hex) => Owner::Known(PublicId(u64::from_str_radix(hex, 16).ok()?)),
        None => Owner::Conn(u32::from_str_radix(id, 16).ok()?),
    };
    // One spelling each (no sign, no leading zeros, no capitals).
    (owner != Owner::Known(PublicId::NONE) && owner.zone_id() == zone).then_some(owner)
}

pub fn is_lodge(zone: &str) -> bool {
    owner_of(zone).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_ids_round_trip_and_reject_lookalikes() {
        let conns = [0u32, 1, 9, 0x2a, 0xffff_ffff].map(Owner::Conn);
        let known = [1u64, 0xab, u64::MAX].map(|w| Owner::Known(PublicId(w)));
        for o in conns.into_iter().chain(known) {
            let zone = o.zone_id();
            assert_eq!(owner_of(&zone), Some(o));
            assert!(zone.len() <= coop_protocol::MAX_ZONE_LEN);
            assert_eq!(coop_protocol::normalize_zone(&zone), zone);
        }
        assert_eq!(Owner::Conn(0).zone_id(), "lodge-0");
        assert_eq!(
            Owner::Known(PublicId(0xab)).zone_id(),
            "lodge-p00000000000000ab"
        );
        for bad in [
            "lodge-",
            "lodge-x",
            "lodge-01",
            "lodge-123456789",
            "lodge-+1",
            "lodgex-1",
            "hub",
            "lodge--1",
            "lodge-A",
            "lodge-p",
            "lodge-pab",
            "lodge-p0000000000000000",
            "lodge-p+0000000000000ab",
            "lodge-p00000000000000AB",
            "lodge-p000000000000000ab",
        ] {
            assert_eq!(owner_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_known_player_has_the_same_room_on_every_connection() {
        let who = PublicId(7);
        assert_eq!(Owner::new(PlayerId(3), who), Owner::new(PlayerId(9), who));
        assert_ne!(
            Owner::new(PlayerId(3), PublicId::NONE),
            Owner::new(PlayerId(9), PublicId::NONE)
        );
    }
}
