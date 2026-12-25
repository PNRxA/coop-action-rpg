//! The join handshake and the tag on every frame after it. This comment is the whole
//! specification; everything of it is in this file, `store.rs` (keys, [`Proof`]) and the three
//! fields it adds to messages.
//!
//! # What it is for
//!
//! Whoever a player connects to may be hostile, and `ws://` can be read and changed on the way.
//! 1. A server lets somebody in as player P only if P's own client is at the other end and meant
//!    this very connection. A hostile server that a player visits can't enter another one as them.
//! 2. After that nobody between the two can add, change, repeat, reorder or leave out a frame and
//!    go on: the connection ends.
//! 3. The client knows which server and which world (by key, not by name) it is talking to.
//!
//! It hides nothing: that is `wss://`'s job. Who relays everything unchanged reads everything (the
//! password in the `Hello` too), can hold frames back and can end the connection at any point.
//! Lost or late last frames are what the custody protocol (`store.rs`) is made for.
//!
//! # Keys
//!
//! | key | kind | lives |
//! | --- | --- | --- |
//! | player's, one per world code (`PlayerKey::for_world`) | Ed25519 | with the player |
//! | server's ([`HostKey`]) | Ed25519 | made from the secret in `server.json` |
//! | world's ([`HostKey`]) | Ed25519 | the world's `core.json`; first made from that secret and the world's id |
//! | `Xc`, `Xs`: one-time, one pair per connection and side ([`OneTime`]) | X25519 | memory, until step 4 |
//!
//! # Messages
//!
//! `H(label, a, b, ..)` is SHA-256 over `label`, then for each part its length (u64 LE) and its
//! bytes (`store::digest`). Every use has its own label, and none is the beginning of another.
//! A *frame* is the payload of one binary WebSocket message.
//!
//! ```text
//! 1. C -> S  Hello { version, name, world, appearance,
//!                    who: { key, character, password, session: Xc, binding } }
//! 2. S -> C  Prove { nonce: 32 random bytes, session: Xs }
//!            T = H("lanterns/session/transcript", frame 1, frame 2)      as sent, byte for byte
//! 3. C -> S  Proof: Ed25519(player's key, H("lanterns/prove/player", T))
//! 4. both    Z   = X25519(own secret, other's public); all zero -> end (RFC 7748, 6.1)
//!            Kcs = H("lanterns/session/to-server", Z, T)
//!            Ksc = H("lanterns/session/to-client", Z, T)
//! 5. S -> C  Welcome { .., proof: { server key, Ed25519(server's, H("lanterns/prove/server", T)),
//!                                   world key,  Ed25519(world's,  H("lanterns/prove/world",  T)) } }
//!            or Rejected
//!
//! server's secret key = H("lanterns/host/server-key", secret)
//! world's secret key  = H("lanterns/host/world-key", secret, world_id as u64 LE), then kept
//! ```
//!
//! From step 5 on every frame in both directions is `payload || tag`:
//! `tag = HMAC-SHA256(K, n || payload)`, its first 16 bytes; `K` is the direction's key, `n` (u64
//! LE) counts the direction's frames from 0. Frames 1 to 3 have no tag and are not counted. The
//! receiver compares in constant time and ends the connection at the first tag that is wrong. A
//! `Bundle` has one tag for all in it. Text, ping, pong and close messages carry nothing of the
//! game and no tag.
//!
//! # Rules around it
//!
//! - The server reads the version before anything else; a refusal for it, or for the binding, comes
//!   instead of step 2 and has no tag. So does whatever a client without a key gets: it joins
//!   without steps 2 to 4, without tags, as nobody in particular.
//! - Before frame 1 a client that has only a join code may ask once which world is here (`WhichWorld`,
//!   answered by `TheWorld`). Neither frame has a tag, is counted or is in T: whatever code the client
//!   then says stands in its `Hello`, and the world proves its key as always.
//! - A `key` with `session` all zero is refused (no tag: instead of step 2). A signature is checked
//!   with `verify_strict`; the refusal of a wrong one has a tag. Only for an Xc that makes Z all
//!   zero is there a refusal after step 3 without one: there is no key to make it with, and no
//!   honest client sends such an Xc.
//! - A client that sent a key takes only `Prove` or `Rejected` for frame 2, and ends the connection
//!   after a `Rejected`. Anything else ends it at once: somebody between the two could have taken
//!   the key out of the `Hello`, and all the rest would go on without tags.
//! - If a signature in the (tagged) `Welcome` is missing or wrong, the client plays there but takes the server
//!   as proving nothing ([`checked`]): nothing goes into its custody.
//! - What a password typed for one server can do at another: a `Hello` passed on unchanged reaches
//!   it as it is. So a server only compares it, or gives it to the world this very join founds.
//! - [`Binding`] says how the player reached the server. The server compares it with what the
//!   listener it came in by expects, never the other way round. It is part of frame 1, so it is in
//!   T and under all three signatures.
//!
//! # Why a relaying server gets nowhere
//!
//! Server A, which the player joins, passes the `Hello` on to server B, whose world has the same
//! code. If A changes a byte of it (its own Xc, the character, the password) or of B's `Prove`,
//! client and B have different T and B refuses the signature. If A changes nothing, it has neither
//! Xc's nor Xs's secret, so no Z and no tag: the player is in B's world, over a detour.

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::store::{digest, sign, verify};
use crate::{ClientMsg, PlayerKey, PlayerPublic, Proof, ServerMsg, decode, encode};

/// Bytes a tag adds to a frame.
pub const TAG: usize = 16;
/// Longest [`Binding::bytes`].
pub const MAX_BINDING: usize = 64;

/// How a player reached the server they say `Hello` to. (`kind` is a plain number so that a
/// server can read, and refuse, one it doesn't know.)
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Binding {
    pub kind: u8,
    pub bytes: Vec<u8>,
}

impl Binding {
    /// By address; without bytes.
    pub const NONE: u8 = 0;
    /// With a join code.
    pub const JOIN_CODE: u8 = 1;
    /// Through a tunnel that ends at the host with this key.
    pub const TUNNEL_HOST_KEY: u8 = 2;
    /// From the very program the server runs in: a secret it has made for this start.
    pub const OWN_GAME: u8 = 3;

    pub fn none() -> Self {
        Self::default()
    }

    /// Whether anybody may send this at all.
    pub fn is_sound(&self) -> bool {
        self.bytes.len() <= MAX_BINDING && (self.kind != Self::NONE || self.bytes.is_empty())
    }

    /// Whether a listener that expects `self` takes a player who came by `theirs`.
    pub fn accepts(&self, theirs: &Binding) -> bool {
        let same = self.kind == theirs.kind && self.bytes.len() == theirs.bytes.len();
        // (Every byte is looked at: how long it takes says nothing about a secret one.)
        let differ = self.bytes.iter().zip(&theirs.bytes);
        let differ = differ.fold(0, |d, (a, b)| std::hint::black_box(d | (a ^ b)));
        self.is_sound() && theirs.is_sound() && same && differ == 0
    }
}

/// (Without the bytes: a join code is for its guests only.)
impl std::fmt::Debug for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Binding(kind {}, {} bytes)", self.kind, self.bytes.len())
    }
}

/// T: what both sides said, as each of them sent or got it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transcript([u8; 32]);

impl Transcript {
    pub fn of(hello: &[u8], prove: &[u8]) -> Self {
        Self(digest("lanterns/session/transcript", &[hello, prove]))
    }

    /// What `role` signs.
    fn oath(&self, role: Role) -> [u8; 32] {
        let label = match role {
            Role::Player => "lanterns/prove/player",
            Role::Server => "lanterns/prove/server",
            Role::World => "lanterns/prove/world",
        };
        digest(label, &[&self.0])
    }
}

/// Who signs a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Player,
    Server,
    World,
}

impl PlayerKey {
    /// Proves to a server that this key is ours, for this one connection.
    pub fn prove(&self, t: &Transcript) -> Proof {
        sign(&self.0, &t.oath(Role::Player)).1
    }
}

impl PlayerPublic {
    /// Whether `proof` was made with the private half, for this connection.
    pub fn proves(&self, t: &Transcript, proof: &Proof) -> bool {
        verify(&self.0, &t.oath(Role::Player), proof)
    }
}

/// The private key of a server or a world. Never sent (no `Serialize`) and never shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HostKey(pub [u8; 32]);

impl std::fmt::Debug for HostKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostKey(..)")
    }
}

impl HostKey {
    /// The key of the server whose secret (`server.json`) this is.
    pub fn of_server(secret: &[u8; 32]) -> HostKey {
        HostKey(digest("lanterns/host/server-key", &[secret]))
    }

    /// The key of the world `world_id`, for a server whose secret this is. Always the same, so a
    /// backup from before the world had a key gets the one it has had since.
    pub fn of_world(secret: &[u8; 32], world_id: u64) -> HostKey {
        HostKey(digest(
            "lanterns/host/world-key",
            &[secret, &world_id.to_le_bytes()],
        ))
    }

    pub fn sign(&self, role: Role, t: &Transcript) -> Signed {
        let (key, proof) = sign(&self.0, &t.oath(role));
        Signed {
            key: HostPublic(key),
            proof,
        }
    }
}

/// The public half: which server, which world. (In JSON: 64 hex digits.)
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HostPublic(pub [u8; 32]);

impl std::fmt::Display for HostPublic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&to_hex(&self.0))
    }
}

impl std::fmt::Debug for HostPublic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HostPublic({self})")
    }
}

impl Serialize for HostPublic {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            s.collect_str(self)
        } else {
            self.0.serialize(s)
        }
    }
}

impl<'de> Deserialize<'de> for HostPublic {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if d.is_human_readable() {
            let s = String::deserialize(d)?;
            from_hex(&s)
                .map(HostPublic)
                .ok_or_else(|| serde::de::Error::custom("not a key"))
        } else {
            <[u8; 32]>::deserialize(d).map(HostPublic)
        }
    }
}

pub fn to_hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn from_hex(s: &str) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// A key and its signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed {
    pub key: HostPublic,
    pub proof: Proof,
}

impl Signed {
    fn holds(&self, role: Role, t: &Transcript) -> bool {
        verify(&self.key.0, &t.oath(role), &self.proof)
    }
}

/// Which server and which world this is (`Welcome::proof`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostProof {
    pub server: Signed,
    /// `None`: this world isn't kept.
    pub world: Option<Signed>,
}

impl HostProof {
    pub fn holds(&self, t: &Transcript) -> bool {
        self.server.holds(Role::Server, t) && self.world.is_none_or(|w| w.holds(Role::World, t))
    }
}

/// What a client may believe of a message: a `Welcome` keeps its proof only if it holds for this
/// connection (`None`: we joined without a key, so there is nothing it could hold for).
pub fn checked(mut msg: ServerMsg, t: Option<&Transcript>) -> ServerMsg {
    if let ServerMsg::Welcome(w) = &mut msg {
        w.proof = (w.proof.take()).filter(|p| t.is_some_and(|t| p.holds(t)));
    }
    msg
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HandshakeError {
    #[error("the system has no randomness")]
    NoRandomness,
    #[error("the handshake went wrong")]
    Broken,
}

fn random() -> Result<[u8; 32], HandshakeError> {
    let mut b = [0; 32];
    getrandom::fill(&mut b).map_err(|_| HandshakeError::NoRandomness)?;
    Ok(b)
}

/// One side's key pair for one connection. (Used up by [`Self::agree`], wiped on drop.)
struct OneTime(StaticSecret);

impl OneTime {
    fn new() -> Result<Self, HandshakeError> {
        random().map(|b| Self(b.into()))
    }

    fn public(&self) -> [u8; 32] {
        PublicKey::from(&self.0).to_bytes()
    }

    /// Step 4. `None` if the other side's key makes a secret everybody knows.
    fn agree(self, theirs: &[u8; 32], t: Transcript, client: bool) -> Option<Channel> {
        let z = self.0.diffie_hellman(&PublicKey::from(*theirs));
        if !z.was_contributory() {
            return None;
        }
        let key = |label| digest(label, &[z.as_bytes(), &t.0]);
        let to_server = key("lanterns/session/to-server");
        let to_client = key("lanterns/session/to-client");
        let (out, back) = if client {
            (to_server, to_client)
        } else {
            (to_client, to_server)
        };
        Some(Channel {
            transcript: t,
            seal: Seal(Counted::new(&out)),
            open: Open(Some(Counted::new(&back))),
        })
    }
}

/// What the handshake leaves each side with.
pub struct Channel {
    pub transcript: Transcript,
    pub seal: Seal,
    pub open: Open,
}

/// One direction's key and frame count.
struct Counted {
    mac: Hmac<Sha256>,
    n: u64,
}

impl Counted {
    fn new(key: &[u8; 32]) -> Self {
        let mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes any key");
        Self { mac, n: 0 }
    }

    fn next(&mut self, payload: &[u8]) -> Hmac<Sha256> {
        let mut m = self.mac.clone();
        m.update(&self.n.to_le_bytes());
        m.update(payload);
        self.n += 1;
        m
    }
}

/// Tags what we send.
pub struct Seal(Counted);

impl Seal {
    /// The next frame.
    pub fn seal(&mut self, payload: &[u8]) -> Vec<u8> {
        let tag = self.0.next(payload).finalize().into_bytes();
        let mut out = Vec::with_capacity(payload.len() + TAG);
        out.extend_from_slice(payload);
        out.extend_from_slice(&tag[..TAG]);
        out
    }
}

/// Checks what we get. (`None` after the first wrong one: nothing is believed any more.)
pub struct Open(Option<Counted>);

impl Open {
    /// The payload of the next frame; `None`: end the connection.
    pub fn open<'a>(&mut self, frame: &'a [u8]) -> Option<&'a [u8]> {
        let mut c = self.0.take()?;
        let (payload, tag) = frame.split_last_chunk::<TAG>()?;
        c.next(payload).verify_truncated_left(tag).ok()?;
        self.0 = Some(c);
        Some(payload)
    }
}

/// The client's side of steps 1 to 4.
pub struct Joining {
    key: PlayerKey,
    one_time: OneTime,
    hello: Vec<u8>,
}

impl Joining {
    /// `hello` as it will be sent, with a one-time key. `key`: the private half of `who.key`.
    pub fn new(mut hello: ClientMsg, key: PlayerKey) -> Result<Self, HandshakeError> {
        let one_time = OneTime::new()?;
        let ClientMsg::Hello { who, .. } = &mut hello else {
            return Err(HandshakeError::Broken);
        };
        who.session = one_time.public();
        Ok(Self {
            key,
            one_time,
            hello: encode(&hello).map_err(|_| HandshakeError::Broken)?,
        })
    }

    /// Frame 1.
    pub fn hello(&self) -> &[u8] {
        &self.hello
    }

    /// Frame 3, for the server's frame 2, which must be a `Prove`.
    pub fn answer(self, prove: &[u8]) -> Result<(Vec<u8>, Channel), HandshakeError> {
        let Ok(ServerMsg::Prove { session, .. }) = decode(prove) else {
            return Err(HandshakeError::Broken);
        };
        let t = Transcript::of(&self.hello, prove);
        let proof = encode(&ClientMsg::Proof(self.key.prove(&t)));
        let channel = self.one_time.agree(&session, t, true);
        match (proof, channel) {
            (Ok(p), Some(c)) => Ok((p, c)),
            _ => Err(HandshakeError::Broken),
        }
    }
}

/// The server's side of steps 2 to 4, for a `Hello` with a key.
pub struct Asking {
    one_time: OneTime,
    prove: Vec<u8>,
}

impl Asking {
    pub fn new() -> Result<Self, HandshakeError> {
        let one_time = OneTime::new()?;
        let prove = encode(&ServerMsg::Prove {
            nonce: random()?,
            session: one_time.public(),
        })
        .map_err(|_| HandshakeError::Broken)?;
        Ok(Self { one_time, prove })
    }

    /// Frame 2.
    pub fn prove(&self) -> &[u8] {
        &self.prove
    }

    /// The channel to whoever sent `hello` (the frame) with the one-time key `session`. It is the
    /// player's only if their key [`PlayerPublic::proves`] its transcript. `None`: no usable key.
    pub fn agree(self, hello: &[u8], session: &[u8; 32]) -> Option<Channel> {
        let t = Transcript::of(hello, &self.prove);
        self.one_time.agree(session, t, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Identity, StoreInfo, Welcome};

    fn key() -> PlayerKey {
        PlayerKey([7; 32]).for_world("w")
    }

    fn hello(binding: Binding) -> ClientMsg {
        ClientMsg::Hello {
            version: 1,
            name: "Ann".into(),
            world: "w".into(),
            appearance: Appearance::default(),
            who: Identity {
                key: Some(key().public()),
                character: 5,
                binding,
                ..Default::default()
            },
        }
    }

    fn session_of(hello: &[u8]) -> [u8; 32] {
        match decode(hello).unwrap() {
            ClientMsg::Hello { who, .. } => who.session,
            other => panic!("{other:?}"),
        }
    }

    fn proof_of(frame: &[u8]) -> Proof {
        match decode(frame).unwrap() {
            ClientMsg::Proof(p) => p,
            other => panic!("{other:?}"),
        }
    }

    /// Client, server and the proof the server got.
    fn joined() -> (Channel, Channel, Proof) {
        let c = Joining::new(hello(Binding::none()), key()).unwrap();
        let s = Asking::new().unwrap();
        let hello = c.hello().to_vec();
        let (proof, cc) = c.answer(s.prove()).unwrap();
        let sc = s.agree(&hello, &session_of(&hello)).unwrap();
        (cc, sc, proof_of(&proof))
    }

    #[test]
    fn both_sides_agree_and_talk() {
        let (mut c, mut s, proof) = joined();
        assert_eq!(c.transcript, s.transcript);
        assert!(key().public().proves(&s.transcript, &proof));
        for m in [&b"one"[..], b"", b"two", b"two"] {
            assert_eq!(s.open.open(&c.seal.seal(m)), Some(m));
            assert_eq!(c.open.open(&s.seal.seal(m)), Some(m));
        }
        // Another connection of the same two has other keys.
        let (mut c2, _, _) = joined();
        assert_eq!(s.open.open(&c2.seal.seal(b"x")), None);
    }

    #[test]
    fn any_byte_changed_in_the_handshake_is_noticed() {
        let c = Joining::new(hello(Binding::none()), key()).unwrap();
        let s = Asking::new().unwrap();
        let (hello, prove) = (c.hello().to_vec(), s.prove().to_vec());
        let t = Transcript::of(&hello, &prove);
        let proof = key().prove(&t);
        let public = key().public();
        assert!(public.proves(&t, &proof));
        for i in 0..hello.len() {
            let mut h = hello.clone();
            h[i] ^= 1;
            assert!(!public.proves(&Transcript::of(&h, &prove), &proof));
        }
        for i in 0..prove.len() {
            let mut p = prove.clone();
            p[i] ^= 1;
            assert!(!public.proves(&Transcript::of(&hello, &p), &proof));
        }
        // A byte that moves from one frame to the other.
        let (mut h, mut p) = (hello.clone(), prove.clone());
        p.insert(0, h.pop().unwrap());
        assert!(!public.proves(&Transcript::of(&h, &p), &proof));
    }

    #[test]
    fn frames_altered_repeated_reordered_or_missing_end_it() {
        type Tamper = fn(Vec<Vec<u8>>) -> Vec<Vec<u8>>;
        let cases: [(&str, usize, Tamper); 7] = [
            ("altered", 1, |mut f| {
                f[1][0] ^= 1;
                f
            }),
            ("tag altered", 1, |mut f| {
                *f[1].last_mut().unwrap() ^= 1;
                f
            }),
            ("repeated", 2, |mut f| {
                f.insert(2, f[1].clone());
                f
            }),
            ("reordered", 1, |mut f| {
                f.swap(1, 2);
                f
            }),
            ("left out", 1, |mut f| {
                f.remove(1);
                f
            }),
            ("cut short", 1, |mut f| {
                f[1].truncate(TAG - 1);
                f
            }),
            ("injected", 1, |mut f| {
                f.insert(1, vec![0; 40]);
                f
            }),
        ];
        for (what, good, tamper) in cases {
            let (mut c, mut s, _) = joined();
            let sent: Vec<_> = (0..4u8).map(|n| c.seal.seal(&[n; 20])).collect();
            let got = tamper(sent);
            let opened: Vec<bool> = got.iter().map(|f| s.open.open(f).is_some()).collect();
            let want: Vec<bool> = (0..got.len()).map(|i| i < good).collect();
            assert_eq!(opened, want, "{what}: nothing after it is believed either");
        }
        // Sent back to where it came from.
        let (mut c, _, _) = joined();
        let own = c.seal.seal(b"x");
        assert_eq!(c.open.open(&own), None);
    }

    /// Public keys that give the same secret with every private one (RFC 7748, 6.1).
    #[test]
    fn a_key_of_small_order_is_refused() {
        let mut one = [0; 32];
        one[0] = 1;
        for bad in [[0; 32], one] {
            let s = Asking::new().unwrap();
            assert!(s.agree(b"hello", &bad).is_none());
            let c = Joining::new(hello(Binding::none()), key()).unwrap();
            let prove = encode(&ServerMsg::Prove {
                nonce: [1; 32],
                session: bad,
            });
            assert!(c.answer(&prove.unwrap()).is_err());
        }
    }

    fn welcome(proof: Option<HostProof>) -> ServerMsg {
        ServerMsg::Welcome(Welcome {
            your_id: crate::PlayerId(1),
            world: "w".into(),
            authority: crate::PlayerId(1),
            players: vec![],
            entities: vec![],
            server_time: 0,
            store: StoreInfo::default(),
            who: Default::default(),
            proof: proof.map(Box::new),
            dusk: 0,
            dev: false,
        })
    }

    #[test]
    fn a_host_is_believed_for_its_own_connection_only() {
        let (server, world) = (HostKey([1; 32]), HostKey([2; 32]));
        let t = Transcript::of(b"a", b"b");
        let other = Transcript::of(b"a", b"c");
        let good = HostProof {
            server: server.sign(Role::Server, &t),
            world: Some(world.sign(Role::World, &t)),
        };
        assert_eq!(
            checked(welcome(Some(good)), Some(&t)),
            welcome(Some(good)),
            "a good one stays"
        );
        let none = welcome(None);
        assert_eq!(checked(welcome(Some(good)), Some(&other)), none);
        assert_eq!(checked(welcome(Some(good)), None), none, "never asked");
        // One signature in the other's place; another's key beside one's own signature.
        let mut swapped = good;
        swapped.world = Some(world.sign(Role::Server, &t));
        assert_eq!(checked(welcome(Some(swapped)), Some(&t)), none);
        let mut claimed = good;
        claimed.world = Some(Signed {
            key: good.world.unwrap().key,
            ..HostKey([3; 32]).sign(Role::World, &t)
        });
        assert_eq!(checked(welcome(Some(claimed)), Some(&t)), none);
        // A player's proof is no host's, even from the same key.
        let p = PlayerKey(server.0).prove(&t);
        assert!(!verify(&good.server.key.0, &t.oath(Role::Server), &p));
    }

    /// The way the player came is under every signature: another kind or byte breaks them all.
    #[test]
    fn the_binding_is_signed_by_all_three() {
        let mine = Binding {
            kind: Binding::TUNNEL_HOST_KEY,
            bytes: vec![9; 32],
        };
        let c = Joining::new(hello(mine.clone()), key()).unwrap();
        let s = Asking::new().unwrap();
        let t = Transcript::of(c.hello(), s.prove());
        let proof = key().prove(&t);
        let host = HostProof {
            server: HostKey([1; 32]).sign(Role::Server, &t),
            world: Some(HostKey([2; 32]).sign(Role::World, &t)),
        };
        assert!(key().public().proves(&t, &proof) && host.holds(&t));
        let ClientMsg::Hello {
            version,
            name,
            world,
            appearance,
            who,
        } = decode(c.hello()).unwrap()
        else {
            panic!("not a hello");
        };
        assert_eq!(who.binding, mine);
        let mut byte = mine.clone();
        byte.bytes[31] ^= 1;
        let kind = Binding {
            kind: Binding::JOIN_CODE,
            ..mine.clone()
        };
        for changed in [byte, kind, Binding::none()] {
            let altered = encode(&ClientMsg::Hello {
                version,
                name: name.clone(),
                world: world.clone(),
                appearance: appearance.clone(),
                who: Identity {
                    binding: changed,
                    ..who.clone()
                },
            });
            let t = Transcript::of(&altered.unwrap(), s.prove());
            assert!(!key().public().proves(&t, &proof));
            assert!(!host.server.holds(Role::Server, &t));
            assert!(!host.world.unwrap().holds(Role::World, &t));
        }
    }

    #[test]
    fn a_listener_takes_only_what_it_expects() {
        let b = |kind, n: usize| Binding {
            kind,
            bytes: vec![5; n],
        };
        assert!(Binding::none().accepts(&Binding::none()));
        assert!(!Binding::none().accepts(&b(0, 1)), "none has no bytes");
        assert!(!Binding::none().accepts(&b(2, 32)));
        assert!(b(2, 32).accepts(&b(2, 32)));
        for other in [b(0, 0), b(1, 32), b(2, 31), b(200, 32)] {
            assert!(!b(2, 32).accepts(&other), "{other:?}");
        }
        for at in [0, 31] {
            let mut near = b(2, 32);
            near.bytes[at] ^= 1;
            assert!(!b(2, 32).accepts(&near), "byte {at}");
        }
        assert!(b(1, MAX_BINDING).accepts(&b(1, MAX_BINDING)));
        assert!(!b(1, MAX_BINDING + 1).accepts(&b(1, MAX_BINDING + 1)));
        assert!(!format!("{:?}", b(1, 3)).contains('5'));
        // An unknown kind can be read.
        let far: Binding = decode(&encode(&b(200, 3)).unwrap()).unwrap();
        assert_eq!(far.kind, 200);
    }

    /// Worked out once more with another implementation (Python's `hashlib`, `hmac` and
    /// `cryptography`: `tools/handshake_vector.py`): what is written above is what happens.
    #[test]
    fn the_bytes_are_the_ones_described() {
        let secret = |n: u8| OneTime([n; 32].into());
        let (xc, xs) = (secret(0x11).public(), secret(0x22).public());
        let t = Transcript::of(b"hello frame", b"prove frame");
        let mut c = secret(0x11).agree(&xs, t, true).unwrap();
        let mut s = secret(0x22).agree(&xc, t, false).unwrap();
        let tag = |f: Vec<u8>| -> String {
            let tag = &f[f.len() - TAG..];
            tag.iter().map(|b| format!("{b:02x}")).collect()
        };
        let mut lines = vec![to_hex(&t.0)];
        lines.push(tag(c.seal.seal(b"payload")));
        lines.push(tag(c.seal.seal(b"payload")));
        lines.push(tag(s.seal.seal(b"payload")));
        for (role, k) in [(Role::Server, 0x33), (Role::World, 0x44)] {
            let p = HostKey([k; 32]).sign(role, &t).proof;
            lines.push(to_hex(&p.0[0]));
        }
        lines.push(to_hex(&PlayerKey([0x55; 32]).prove(&t).0[0]));
        lines.push(to_hex(&HostKey::of_world(&[0x66; 32], 7).0));
        lines.push(to_hex(&HostKey::of_server(&[0x66; 32]).0));
        assert_eq!(lines, VECTOR);
    }
    const VECTOR: [&str; 9] = [
        "ab4e0bfa24f21299aa1be3befdeb64954c6757451110a78bfd6a914780979e01",
        "87e2c7aee06a3978de79c13415627687",
        "4fb7eb65c4cdafa8279197481db9f9b5",
        "3b78790becd7a9d8902801b9fa6f6068",
        "8b7411f72973f4be60bd86398d6c5f18b890efb8d9c3887e0752048c001af8b6",
        "4043dce9a4e2362716b8f9ffa297872866292be973c6e4db9d198e1147c2f6d7",
        "819676400554d57587e998a3fb76d41c57b851e62f0f17ffdc1e8f5201182e34",
        "b5bcb6e4c67dda3939c1126195288c1d28282a78a88aa549a4159648e4f4042b",
        "6e4aa769392e542afd1a9a9c5eaaf9b8a9fd75aac2fb05515e90eec0aa81cd56",
    ];

    #[test]
    fn keys_are_not_shown() {
        assert_eq!(format!("{:?}", HostKey([7; 32])), "HostKey(..)");
        let p = HostPublic([0xab; 32]);
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, format!("\"{}\"", "ab".repeat(32)));
        assert_eq!(serde_json::from_str::<HostPublic>(&json).unwrap(), p);
        assert!(serde_json::from_str::<HostPublic>("\"é\"").is_err());
        assert_eq!(encode(&p).unwrap().len(), 32);
    }
}
