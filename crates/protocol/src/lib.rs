//! Shared wire protocol for coop-action-rpg.
//!
//! Everything that crosses the network lives here: ids, the message enums for both directions,
//! the character appearance / equipment / stat types, and a compact binary codec (postcard).
//!
//! The server simulates the zones (docs/SIMULATION.md) and passes on what is between players; of
//! that it understands just enough to route it.

pub mod appearance;
pub mod codec;
pub mod duel;
pub mod items;
pub mod lamps;
pub mod market;
pub mod messages;
pub mod secure;
pub mod store;

pub use appearance::{
    APPEARANCE_FORMAT, Appearance, MAX_COMPANION_NAME, PartRef, Rgba8, Slot, Style,
};
pub use codec::{CodecError, decode, encode, hello_version};
pub use duel::{DUEL_MAX_ROUNDS, DuelMsg, DuelRing, DuelRules, DuelSnap};
pub use items::{EquipSlot, ItemId, ItemInstance, Rarity, Stats};
pub use lamps::{
    LAMP_MAX_ASKED, LAMP_MAX_KEEPERS, LAMP_MAX_WORDS, Lamp, LampAct, LampDesign, LampKeeper,
    LampLine, LampNo,
};
pub use messages::{
    AnimState, ClientMsg, DuskRefusal, EnemyAi, EntityId, EntityState, EventSnap, GameEvent,
    GearInfo, GiantHand, GiantLantern, GiantSnap, HaulLoad, HaulSnap, Hit, HitStatus,
    LODGING_MAX_ITEMS, LODGING_MAX_NOTE, LODGING_MAX_SHOWN, LODGING_MAX_TEXT, LODGING_MAX_TROPHIES,
    Limn, LodgingItem, LodgingLayout, LodgingMsg, MUSIC_MAX_NOTES, MUSIC_MAX_TUNE, MusicMsg,
    MusicNote, MusicTune, PartyMember, PlayerId, PlayerInfo, PlayerProfile, PlayerState,
    RejectReason, ServerMsg, Shooter, ShotSnap, TradeStep, TrialSnap, Visitor, Welcome,
    ZoneWelcome, state_flags,
};

pub use market::{ChestAct, ChestLine, MarketListing, MarketNews, MarketSale, MarketView};
pub use secure::{Binding, HostKey, HostProof, HostPublic, Transcript};
pub use store::{
    Delivery, Goods, Held, Identity, KnownPlayer, Place, PlayerKey, PlayerPublic, Proof, PublicId,
    StoreAnswer, StoreInfo, StoreOp, StoreRefusal, StoreReq, StoreState, WorldPage, WorldPassword,
};

/// Bumped whenever the wire format changes incompatibly. The server rejects mismatched clients.
/// v5: abilities/statuses. v6: social (emotes, profiles). v7: zone memory
/// (`ZoneWelcome::empty_secs`), `HazardTriggered`, `WorldRested`. v8: skills
/// (`PlayerState::{total_level, aura}`, `PlayerProfile::{total_level, top_skills}`,
/// `SkillLevelUp`). v9: professions (`Gathering`, `Gathered`, `CampFeast`). v10: quests
/// (`GameEvent::Talking`). v11: `EntityState::{status_secs, status_power}` (enemy status
/// durations survive an authority hand-over), `Welcome::server_time` (shared day for shop /
/// bounties). v12: cosmetics: `Slot::{Brows, Mouth, FaceAcc, Hip}`, `PartRef::{dye2, dye3,
/// pattern}`, `Appearance::{v, style}`, the cosmetic `AnimState` rows, `GameEvent::GroupPhoto`.
/// v13: co-op: `PlayerState::kindle`, `GameEvent::{Trade, WorldEventState, WorldEventPoints}`,
/// `TradeStep`, `ServerMsg::Bundle` (state frames bundled), ping kinds 3/4. v14: co-op
/// hardening: `TradeStep::{Prepared, Sync}` (journaled trade commit), `GameEvent::Trade`
/// delivered to its `to` only, world-wide. v15: Lantern Trials: `GameEvent::{TrialState,
/// TrialAct, TrialNotice}` (`TrialNotice` relayed world-wide), `TrialSnap`. v16: Lodgings:
/// `GameEvent::Lodging` (`LodgingMsg`, `LodgingLayout`; delivered to its `to` alone in any
/// zone, else in the sender's zone). v17: `GameEvent::Dev` (developer console lines, zone).
/// v18: ranged combat: `GameEvent::{ShotLoosed, ShotEnded}` (zone), `PlayerState::aim`.
/// v19: companions: `Style::{companion_colour, companion_wears, companion_bond}`,
/// `GameEvent::Companion` (zone).
/// v20: act 6 content, no message changed: the Sounding's room pool and rosters, which every
/// client builds from the room's id alone, so mixed builds would stand in different rooms.
/// v21: instruments: `GameEvent::Music` (`MusicMsg`; to its `to` alone in any zone, else the
/// sender's zone), `ClientMsg::Clock` / `ServerMsg::Clock` (the server's clock to the millisecond).
/// v22: stored worlds (`store.rs`): `Hello::who`, `Welcome::{store, who}`,
/// `ZoneWelcome::{seed, memos}`, `PartyMember::who`, `RejectReason::Password`,
/// `ClientMsg::{Store, StoreConfirm, StoreLook, ZoneMemo, KeepLodging, KnockStored, AskWorld, Proof}`,
/// `ServerMsg::{StoreAnswer, Delivery, DeliveriesDone, Shelf, StoreChanged, ZoneMemo,
/// StoredLodging, WorldPage, Prove}`.
/// v23: the market and the friends' chest (`market.rs`): `StoreOp::{MarketList, MarketBuy,
/// MarketPrice, MarketCancel, MarketCollect}`, `ClientMsg::{MarketLook, ChestLook}`,
/// `ServerMsg::{Market, MarketNews, ChestLog}`.
/// v24: magic: `PlayerState::{glow, wisp}`, `GameEvent::{FocusCast, FocusLit}` (zone).
/// v25: mini-bosses and rare foes: `EnemyAi::{w, spot}`; an entity's `kind` may change when it
/// comes back (a rare foe in place of an ordinary one), so `GameEvent::EntityDied` says its `kind`.
/// v26: a join proves both sides for this one connection, and every frame after it has a tag
/// (`secure.rs`): `Identity::{session, binding}`, `ServerMsg::Prove::session`, `Welcome::proof`;
/// `WorldPage::founder`, `ClientMsg::LockWorld`, `RejectReason::{NewWorlds, WrongWay}`.
/// v27: worlds hosted from inside the game:
/// `ClientMsg::WhichWorld`, `ServerMsg::TheWorld`, `RejectReason::{ServerFull, Removed}`.
/// v28: named gear (docs/NAMED_GEAR.md): items 1701-1729, and `GameEvent::AbilityCast` / `SupportPulse`
/// numbers 100-139 for what they do. No new message; an older client wouldn't know the items.
/// v29: darker worlds (docs/DUSK.md): `Identity::dusk`, `Welcome::dusk`, `RejectReason::Darker`,
/// `ClientMsg::{SetDusk, Fighting}`, `ServerMsg::{Dusk, DuskRefused}`; items 1730-1732, elite kinds 4 and
/// 5, projectile 68.
/// v30: deeds (docs/DEEDS.md): `GameEvent::DeedDone` (world-wide);
/// friendly duels (docs/DUELS.md): `GameEvent::Duel` (`duel.rs`; to its `to` alone in any zone,
/// else the sender's zone), `PlayerProfile::{duels, duels_won}`.
/// v31: zones are simulated by the server (docs/SIMULATION.md): `GameEvent::{Hit, Lure, Visits}` for the
/// zone alone, `PlayerId::ZONE`, `PlayerState::flags`, `EntityState::aggro`; `HitResolved` with `seq` 0
/// is harm over time. Gone, with the players' games that ran the zones: `GameEvent::{HitEntity, EntityHit,
/// EntityHitStatus, EnemyAttack}`, `ClientMsg::{EntityStates, ZoneMemo}`, `ServerMsg::{AuthorityChanged, ZoneMemo}`,
/// `ZoneWelcome::{authority, empty_secs, memos}`, `Welcome::{authority, entities}`, the sender of `EntityStates`.
/// v32: Old Fathom (docs/OLD_FATHOM.md): `GameEvent::{GiantState, GiantAct, GiantNotice}` (the last one world-wide),
/// `ZoneWelcome::giant`; items 1733 and 1734.
/// v33: act 7 content (docs/EAVES.md): a server simulates the levels compiled into it, so one of
/// before knows neither the Eaves' zones and foes nor the Great Balance's second gate, and an older game none of their items.
/// Also in v33, the Dead Mile (docs/LAMP_CART.md): `GameEvent::{HaulState, HaulAct, HaulNotice}` (the last one world-wide), `ZoneWelcome::haul`.
/// Also in v33, lamps of one's own (docs/OWN_LAMPS.md, `lamps.rs`): `GameEvent::LampWork` (for the zone, and its players), `ZoneWelcome::lamps`,
/// `ClientMsg::{Lamp, MyLamps}`, `ServerMsg::{LampNow, LampNo, MyLamps}`.
pub const PROTOCOL_VERSION: u16 = 33;

/// Default TCP port the relay server listens on.
pub const DEFAULT_PORT: u16 = 7777;

/// Maximum length of a player display name, in characters.
pub const MAX_NAME_LEN: usize = 24;

/// Maximum length of a world code, in characters.
pub const MAX_WORLD_LEN: usize = 32;

/// Maximum length of a zone id, in characters.
pub const MAX_ZONE_LEN: usize = 32;

/// The game's levels (`godot/levels/*.zone`; a test of the client compares them). A server keeps
/// these for good, whatever other zone names a stranger's client makes up.
pub const LEVELS: &[&str] = &[
    "assay_room",
    "banner_bridges",
    "bell_deeps",
    "bellows_shaft",
    "breathing_hall",
    "chime_spires",
    "cinder_gate",
    "cinder_lift",
    "clock_case",
    "covered_rooms",
    "crucible_hall",
    "echo_pools",
    "ember_vault",
    "false_harbour",
    "gale_stair",
    "geode_hollow",
    "glimmer_hall",
    "great_balance",
    "hollow_drop",
    "hollow_reliquary",
    "hub",
    "ivy_cistern",
    "lantern_quay",
    "last_shutter",
    "long_plumb",
    "long_rope",
    "loose_stair",
    "lumber_room",
    "mossgate_walk",
    "pearl_cellar",
    "prism_chimney",
    "rafter_walk",
    "riggers_rest",
    "rootwound",
    "shardcrown_arena",
    "slack_lines",
    "slag_galleries",
    "sough_arena",
    "sunken_belfry",
    "the_landing",
    "tidelocks",
    "upside_row",
    "weeping_steps",
    "whisper_nook",
    "windbreak_gallery",
    "wraith_arena",
    "wreckers_row",
];

pub fn is_level(zone: &str) -> bool {
    LEVELS.binary_search(&zone).is_ok()
}

/// Zones of one Sounding dive, Lantern Trial run or journey along the Dead Mile (instances with their own rules: the fallen
/// there don't answer a rest).
pub fn is_run_zone(zone: &str) -> bool {
    ["trial-", "sounding-", "haul-"]
        .iter()
        .any(|p| zone.starts_with(p))
}

/// Normalises a zone id like a world code (`[a-z0-9_-]`, truncated), but an empty id stays
/// empty (the default zone a client is in before its first `SetZone`).
pub fn normalize_zone(raw: &str) -> String {
    if raw.trim().is_empty() {
        return String::new();
    }
    let mut z = normalize_world_code(raw);
    z.truncate(MAX_ZONE_LEN);
    z
}

/// World joined when the client leaves the world code empty.
pub const DEFAULT_WORLD: &str = "public";

/// Normalises a user-entered world code: trimmed, lowercased, limited to
/// `[a-z0-9_-]`, truncated to [`MAX_WORLD_LEN`]. Empty input maps to [`DEFAULT_WORLD`].
pub fn normalize_world_code(raw: &str) -> String {
    let code: String = raw
        .trim()
        .chars()
        .filter_map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else if c == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .take(MAX_WORLD_LEN)
        .collect();
    if code.is_empty() {
        DEFAULT_WORLD.to_owned()
    } else {
        code
    }
}

/// What a display name keeps: trimmed, no control characters, at most `max` characters.
fn clean_name(raw: &str, max: usize) -> String {
    let cut: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect();
    cut.trim_end().to_owned()
}

/// Normalises a player display name: trimmed, control characters removed, truncated.
/// Empty input maps to `"Wanderer"`.
pub fn normalize_player_name(raw: &str) -> String {
    let name = clean_name(raw, MAX_NAME_LEN);
    if name.is_empty() {
        "Wanderer".to_owned()
    } else {
        name
    }
}

/// Normalises a companion's name like a player's ([`MAX_COMPANION_NAME`] characters). Empty stays
/// empty: it goes by its species.
pub fn normalize_companion_name(raw: &str) -> String {
    clean_name(raw, MAX_COMPANION_NAME)
}

/// Whether [`normalize_companion_name`] would leave `name` as it is (no allocation).
pub(crate) fn is_companion_name(name: &str) -> bool {
    name.trim().len() == name.len()
        && !name.chars().any(char::is_control)
        && name.chars().count() <= MAX_COMPANION_NAME
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_codes_are_normalised() {
        assert_eq!(normalize_world_code("  My World! "), "my-world");
        assert_eq!(normalize_world_code(""), DEFAULT_WORLD);
        assert_eq!(normalize_world_code("!!!"), DEFAULT_WORLD);
        assert_eq!(normalize_world_code(&"a".repeat(100)).len(), MAX_WORLD_LEN);
    }

    #[test]
    fn zones_are_normalised() {
        assert_eq!(normalize_zone(""), "");
        assert_eq!(normalize_zone("  "), "");
        assert_eq!(normalize_zone("Glimmer Hall"), "glimmer-hall");
        assert_eq!(normalize_zone("mossgate_walk"), "mossgate_walk");
    }

    #[test]
    fn names_are_normalised() {
        assert_eq!(normalize_player_name("  Ada\n"), "Ada");
        assert_eq!(normalize_player_name(""), "Wanderer");
        assert_eq!(
            normalize_player_name(&"x".repeat(100)).chars().count(),
            MAX_NAME_LEN
        );
    }
}
