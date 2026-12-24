//! What a server that keeps its worlds says and hears about them (protocol v22,
//! docs/WORLD_STORE.md): who a returning player is, and goods (items and coins) in the
//! server's custody.
//!
//! **Identity.** A player's machine makes one random [`PlayerKey`] and keeps it to itself: it
//! never leaves the machine. From it comes a key pair of its own for each world code
//! ([`PlayerKey::for_world`]). A `Hello` carries the public half; the server lets in who signs
//! this very connection (`secure.rs`: the exact bytes both sides said, one-time keys among
//! them). So what a host sees is of no use to it anywhere else, not even in a world of the same
//! code on another server. The server stores a hash of the public half; everyone else sees the
//! [`PublicId`] derived from that hash. Server and world have keys too and sign the same, so a
//! client knows a world by its key: a number like [`StoreInfo::world_id`] anybody can repeat.
//!
//! **Custody.** A [`StoreReq`] carries an id the client made up and the goods it already took
//! out of its save into a journal. The server carries out each id once, however often it
//! arrives, and answers [`StoreAnswer`] only when the outcome is on its disk. Goods for a player
//! come as a [`Delivery`], which stays on the server until the client says it has *saved* them
//! ([`crate::ClientMsg::StoreConfirm`]). So a crash of either side between any two messages
//! neither loses nor doubles anything.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::appearance::Appearance;
use crate::secure::Binding;

/// Most item stacks one request or one held parcel carries.
pub const MAX_GOODS_ITEMS: usize = 16;
/// Most coins one delivery carries: no client takes more at once. (The dearest thing at the
/// market is half a million, [`crate::market::MAX_PRICE`].)
pub const MAX_GOODS_COINS: u32 = 100_000_000;
/// Longest item (client-side item JSON), in bytes.
pub const MAX_ITEM_BYTES: usize = 1024;
/// Longest `tag` / shared container name (`[a-z0-9_/-]`), in bytes.
pub const MAX_TAG: usize = 32;
/// Longest note on a parcel, in characters.
pub const MAX_STORE_NOTE: usize = 120;
/// The darkest a world can be ([`Welcome::dusk`](crate::Welcome::dusk)); 0 is the usual one.
pub const MAX_DUSK: u8 = 3;
/// Longest key and value of a zone memo ([`ZoneMemo`]).
pub const MAX_MEMO_KEY: usize = 48;
pub const MAX_MEMO_BYTES: usize = 512;

/// A player's private key (32 random bytes, or what [`Self::for_world`] makes of them). Never
/// sent (it can't be: no `Serialize`) and never logged: `Debug` doesn't show it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PlayerKey(pub [u8; 32]);

/// The public half of a player's key in one world. It opens nothing by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPublic(pub [u8; 32]);

/// A signature (64 bytes, in halves).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof(pub [[u8; 32]; 2]);

impl std::fmt::Debug for PlayerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PlayerKey(..)")
    }
}

/// SHA-256 over what it is for, and each part with its length in front. Every use has a `domain`
/// of its own.
pub(crate) fn digest(domain: &str, parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(domain.as_bytes());
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().into()
}

/// Ed25519, for the keys of players, servers and worlds alike: what is signed says which
/// (`secure.rs`). Also returns the public half.
pub(crate) fn sign(secret: &[u8; 32], message: &[u8; 32]) -> ([u8; 32], Proof) {
    let key = SigningKey::from_bytes(secret);
    let sig = key.sign(message).to_bytes();
    let mut halves = [[0; 32]; 2];
    halves[0].copy_from_slice(&sig[..32]);
    halves[1].copy_from_slice(&sig[32..]);
    (key.verifying_key().to_bytes(), Proof(halves))
}

pub(crate) fn verify(public: &[u8; 32], message: &[u8; 32], proof: &Proof) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(public) else {
        return false;
    };
    let mut sig = [0; 64];
    sig[..32].copy_from_slice(&proof.0[0]);
    sig[32..].copy_from_slice(&proof.0[1]);
    key.verify_strict(message, &Signature::from_bytes(&sig))
        .is_ok()
}

impl PlayerKey {
    /// This player's key in the world `code` (normalised), different in every world.
    pub fn for_world(&self, code: &str) -> PlayerKey {
        PlayerKey(digest("lanterns/world-key", &[&self.0, code.as_bytes()]))
    }

    pub fn public(&self) -> PlayerPublic {
        PlayerPublic(SigningKey::from_bytes(&self.0).verifying_key().to_bytes())
    }
}

impl PlayerPublic {
    /// What a server stores to know the player again.
    pub fn hash(&self) -> [u8; 32] {
        digest("lanterns/key-hash", &[&self.0])
    }
}

/// Who a player is to everybody else in a world: derived from the hash of their key, the same
/// every time they come back. 0 = nobody in particular (a client that sent no key).
/// (In JSON: 16 hex digits.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct PublicId(pub u64);

impl Serialize for PublicId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            s.collect_str(self)
        } else {
            s.serialize_u64(self.0)
        }
    }
}

impl<'de> Deserialize<'de> for PublicId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if d.is_human_readable() {
            let s = String::deserialize(d)?;
            u64::from_str_radix(&s, 16)
                .map(PublicId)
                .map_err(serde::de::Error::custom)
        } else {
            u64::deserialize(d).map(PublicId)
        }
    }
}

impl PublicId {
    pub const NONE: PublicId = PublicId(0);

    pub fn of_hash(hash: &[u8; 32]) -> Self {
        let d = digest("lanterns/public-id", &[hash]);
        let mut b = [0u8; 8];
        b.copy_from_slice(&d[..8]);
        PublicId(u64::from_le_bytes(b).max(1))
    }

    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

impl std::fmt::Display for PublicId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// The end of a `Hello`: who is joining. The default joins as nobody in particular: playing
/// works, nothing is kept for them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Identity {
    /// The public half of the player's key for this world; the server asks for a proof.
    pub key: Option<PlayerPublic>,
    /// The character played (random, made once per character and saved with it; 0 = none).
    pub character: u64,
    /// The world's password, if the player typed one (`code#password`). A world this very join
    /// founds gets it; any other only compares.
    pub password: WorldPassword,
    // ---- The handshake that binds the connection (`secure.rs`) ----
    /// This client's key for this one connection (all zero: none; then no `key` either).
    pub session: [u8; 32],
    /// How the player reached this server.
    pub binding: Binding,
    // ---- After protocol v28: darker worlds (docs/DUSK.md) ----
    /// The darkest world ([`Welcome::dusk`](crate::Welcome::dusk)) this player walks into knowingly. A
    /// darker one answers `RejectReason::Darker`, before anybody is told that they came.
    pub dusk: u8,
}

/// A world's password on its way to the server; `Debug` doesn't show it.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorldPassword(pub String);

impl std::fmt::Debug for WorldPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_empty() { "none" } else { "(set)" })
    }
}

/// What the server does with this world (`Welcome::store`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StoreInfo {
    pub state: StoreState,
    /// Names this very world for good, also after a move to another server; a world made anew
    /// under the same code has another. 0 = not stored. (A name only: what proves it is the
    /// world's key, `Welcome::proof`.)
    pub world_id: u64,
    /// Names the server's data folder.
    pub server_id: u64,
    /// When the world was made (Unix seconds).
    pub since: u64,
}

impl StoreInfo {
    /// Requests can be sent: the world is kept and its disk works.
    pub fn works(&self) -> bool {
        self.state == StoreState::Kept
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StoreState {
    /// A plain relay: the world is gone when the last player leaves.
    #[default]
    Off,
    /// Kept on the server.
    Kept,
    /// Meant to be kept, but the disk doesn't take it at the moment (full, read-only); the
    /// server keeps trying and plays on from memory.
    Trouble,
    /// This server keeps worlds, but not this one: it has as many as its host allows.
    Full,
    /// This world's files can't be used (from a newer version, or unreadable); they were left
    /// alone and this session isn't kept.
    Unreadable,
}

/// Items (client-side item JSON, never looked into) and coins.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Goods {
    pub items: Vec<String>,
    pub coins: u32,
}

impl Goods {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.coins == 0
    }

    /// Within the limits a server accepts. (No JSON has bare control characters in it; written
    /// into the server's file each would take six bytes.)
    pub fn fits(&self) -> bool {
        self.items.len() <= MAX_GOODS_ITEMS
            && self
                .items
                .iter()
                .all(|i| !i.is_empty() && i.len() <= MAX_ITEM_BYTES && !i.bytes().any(|b| b < 32))
    }
}

/// Where goods lie on the server.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Place {
    /// Waiting for that player: anyone may add, only they take.
    Player(PublicId),
    /// A container of the whole world, by name (`chest`): anyone may add and take.
    Shared(String),
}

/// Goods lying in a [`Place`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    /// Unique in the world.
    pub id: u64,
    pub goods: Goods,
    /// What it is for (client-side: `gift`, `lodge/note`...).
    pub tag: String,
    /// A line of text for whoever finds it.
    pub note: String,
    /// Who put it there, and their name then.
    pub from: PublicId,
    pub from_name: String,
    /// When (Unix seconds).
    pub at: u64,
}

/// One request (`ClientMsg::Store`). The client has moved `give` out of its character into its
/// saved journal *before* sending, and sends the same request again after every join until it
/// has an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreReq {
    /// Random, never 0, never used twice.
    pub id: u64,
    /// What the sender hands over with it.
    pub give: Goods,
    pub op: StoreOp,
}

/// Append only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoreOp {
    /// Lays `give` down at `to`.
    Put {
        to: Place,
        tag: String,
        note: String,
    },
    /// Takes the parcel `held` whole; it comes as a [`Delivery`].
    Take { from: Place, held: u64 },
    /// Moves a parcel the sender could take to another place without it passing through a save.
    Move { from: Place, held: u64, to: Place },
    /// One side of a trade both players agreed on: `give` against `want`; `trade` is the same
    /// on both sides. Answered once it is settled: `Done` when both sides are in and match
    /// (each gets the other's goods as a [`Delivery`]), `Refused` when the other side doesn't
    /// come in time, doesn't match or calls it off. Nobody has to be online for that.
    Trade {
        trade: u64,
        peer: PublicId,
        want: Goods,
    },
    /// Calls the sender's side of a trade off, unless it has happened.
    TradeCancel { trade: u64 },
    // ---- The market (protocol v23, `market.rs`) ----
    /// Puts `give` (one stack) up for `price` coins. It stays with the server until it is
    /// bought, taken back or its time is up.
    MarketList { price: u32 },
    /// Buys a listing: `give` is its price in coins. The item comes as a [`Delivery`]
    /// (`market/bought`), the coins wait for the seller. `Gone` if it is not there for exactly
    /// that price.
    MarketBuy { listing: u64 },
    /// Another price for one's own listing.
    MarketPrice { listing: u64, price: u32 },
    /// Takes one's own listing back (`market/back`).
    MarketCancel { listing: u64 },
    /// Collects the coins of what was sold (`market/coins`).
    MarketCollect,
}

/// The final answer to a request: never changes, however often the request is repeated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoreAnswer {
    /// Carried out: `give` is the server's now. (Goods for the sender come as a `Delivery`.)
    Done,
    /// Not carried out, and never will be: `give` is the sender's again.
    Refused(StoreRefusal),
}

/// Append only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoreRefusal {
    /// Somebody else was faster, or it never was there.
    Gone,
    /// That place, or the world, holds as much as it may.
    Full,
    /// Too large, badly named, or not for the sender.
    Invalid,
    /// The other side of the trade called it off or never came.
    TradeOff,
}

/// Goods on their way into the receiver's save (`ServerMsg::Delivery`). Sent again after every
/// join until confirmed: a client that already saved `id` only confirms again.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Delivery {
    /// Unique in the world (the id of the parcel it was).
    pub id: u64,
    pub goods: Goods,
    pub tag: String,
    pub note: String,
    pub from: PublicId,
    pub from_name: String,
    pub at: u64,
}

/// Something about a zone the server keeps for whoever simulates it next
/// (`ClientMsg::ZoneMemo`, `ZoneWelcome::memos`): a rare foe that is out, a seed. The server
/// doesn't look into it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneMemo {
    /// `[a-z0-9_/-]`; the newest value of a key counts.
    pub key: String,
    /// Empty = forget the key.
    pub value: Vec<u8>,
    /// Gone when someone rests and nobody is in the zone (like its fallen foes).
    pub until_rest: bool,
}

/// A player this world knows (`ServerMsg::WorldPage`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KnownPlayer {
    pub who: PublicId,
    pub name: String,
    pub online: bool,
    /// First and last seen (Unix seconds).
    pub first_seen: u64,
    pub last_seen: u64,
    /// Combat level and title at the last visit.
    pub level: u16,
    pub title: String,
    /// They have a room that can be visited while they are away.
    pub lodging: bool,
    /// Their look at the last visit.
    pub look: Option<Appearance>,
}

/// Who belongs to this world (answer to `ClientMsg::AskWorld`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WorldPage {
    pub store: StoreInfo,
    /// Last seen first.
    pub players: Vec<KnownPlayer>,
    /// The world has a password.
    pub locked: bool,
    /// Whoever asked founded it and may give it one (`ClientMsg::LockWorld`).
    pub founder: bool,
}

/// Whether `s` is usable as a tag, a shared container's or a memo's name.
pub fn is_store_name(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_never_shown_and_differs_per_world() {
        let k = PlayerKey([7; 32]);
        assert_eq!(format!("{k:?}"), "PlayerKey(..)");
        assert_ne!(k.for_world("a"), k.for_world("b"));
        assert_ne!(k.for_world("a"), k);
        assert_eq!(k.for_world("a"), k.for_world("a"));
        let id = Identity {
            key: Some(k.public()),
            character: 5,
            password: WorldPassword("hush".into()),
            ..Default::default()
        };
        let shown = format!("{id:?}");
        assert!(
            !shown.contains("hush") && !shown.contains("7, 7"),
            "{shown}"
        );
    }

    /// Stored worlds know their players by these: they must never change.
    #[test]
    fn hashes_are_pinned() {
        let k = PlayerKey([1; 32]).for_world("public").public();
        let hex: String = k.hash().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, PINNED_HASH);
        assert_eq!(PublicId::of_hash(&k.hash()).to_string(), PINNED_ID);
    }
    const PINNED_HASH: &str = "b6dee790921ecc832cc894ebd5078993025ccf23dbc025555bbc499ad526ca22";
    const PINNED_ID: &str = "f4d45752dc1720a9";

    #[test]
    fn public_ids_are_hex_in_json_and_small_on_the_wire() {
        let id = PublicId(0xAB);
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"00000000000000ab\"");
        assert_eq!(serde_json::from_str::<PublicId>("\"ab\"").unwrap(), id);
        assert_eq!(crate::encode(&id).unwrap().len(), 2);
    }

    #[test]
    fn names() {
        assert!(is_store_name("chest", MAX_TAG));
        assert!(is_store_name("lodge/note-2", MAX_TAG));
        for bad in ["", "../x", "A", "a b", "a.b", "é"] {
            assert!(!is_store_name(bad, MAX_TAG), "{bad}");
        }
    }
}
