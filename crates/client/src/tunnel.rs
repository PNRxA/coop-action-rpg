//! The way between friends' computers: everything the game asks of the library Lilypad
//! (docs/HOST_ONLINE.md). No other file names it, and its words and types stop here.
//!
//! [`Tunnels`] is the one per program. [`Tunnels::host`] puts the guest door of our server online
//! under a code; [`Tunnels::join`] turns a code into an address on this computer that leads to a
//! friend's server. Every call returns at once ([`Tunnels::shut_down`] waits as long as it is told);
//! ask for the state about once a frame. What is dropped is closed.
//!
//! A connection that comes through a tunnel seems to come from this computer. Who it is really from
//! says the [`Doorkeeper`], which our server asks (`host.rs`).

use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use coop_protocol::{Binding, PROTOCOL_VERSION};
use lilypad::{
    Code, Config, Error, HostId, HostOptions, HostStatus, JoinOptions, JoinStatus, Lilypad, PeerId,
    PeerTable, ServerAddr,
};

use crate::logic::online::{Line, Link, Peer, Route, SPARE_TUNNELS, Trouble};

/// The game's name at the Lilypad server. Never to be changed: codes are good for one name only.
const GAME: &str = "coop-action-rpg";

/// Whether a host who hides covers the guests as well: they hear of it from the online server before
/// they connect, and go over it whatever they chose. Not with this version of Lilypad: there
/// everybody hides their own address only. (With [`Joining::host_hides`] all the code
/// there is to change. The docs that say that each hides only their own: HOST_ONLINE, PLAYING.)
pub const HOST_HIDES_ALL: bool = false;

/// Whether this can be the address of a Lilypad server (`HOST:PORT/KEY`).
pub fn is_address(s: &str) -> bool {
    s.parse::<ServerAddr>().is_ok()
}

/// A code as it is written, if it is one.
pub fn tidy_code(typed: &str) -> Option<String> {
    typed.parse::<Code>().ok().map(|c| c.to_string())
}

fn trouble(e: Error) -> Trouble {
    match e {
        Error::BadServerAddress => Trouble::BadAddress,
        Error::ServerUnreachable => Trouble::Unreachable,
        Error::ServerNotTrusted => Trouble::NotTrusted,
        Error::ServerFull => Trouble::ServerFull,
        Error::TooManyAttempts => Trouble::TooManyTries,
        Error::BadCode => Trouble::BadCode,
        Error::CodeNotFound => Trouble::NoSuchGame,
        Error::WrongGame => Trouble::OtherGame,
        Error::VersionMismatch { host } => Trouble::OtherVersion(host.parse().ok()),
        Error::HostFull => Trouble::HostFull,
        Error::HostNotOpen => Trouble::HostClosed,
        Error::Kicked => Trouble::Kicked,
        Error::NotUsed => Trouble::NotUsed,
        Error::HostGone => Trouble::HostGone,
        Error::TimedOut => Trouble::TimedOut,
        Error::ServerTooOld => Trouble::ServerTooOld,
        // (New ones too: the log has them in full.)
        e => Trouble::Here(e.to_string()),
    }
}

fn route(r: lilypad::Route) -> Route {
    match r {
        lilypad::Route::Direct => Route::Direct,
        lilypad::Route::Relayed => Route::Relayed,
    }
}

fn binding(host: HostId) -> Binding {
    Binding {
        kind: Binding::TUNNEL_HOST_KEY,
        bytes: host.as_bytes().to_vec(),
    }
}

/// One guest's tunnel. A new one at every join, so a list of them keeps nobody out.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PeerKey(PeerId);

/// All tunnels of this program, over one [`Lilypad`] that is made on first need.
#[derive(Default)]
pub struct Tunnels {
    /// With the server address it was made for.
    lily: Option<(String, Lilypad)>,
}

impl Tunnels {
    fn lily(&mut self, address: &str) -> Result<&Lilypad, Trouble> {
        // (Another address in the settings: what still runs over the old one goes on.)
        if self.lily.as_ref().is_none_or(|(a, _)| a != address) {
            let config = Config {
                server: address.parse().map_err(trouble)?,
                game: GAME.into(),
                version: PROTOCOL_VERSION.to_string(),
            };
            self.lily = Some((address.to_owned(), Lilypad::new(config).map_err(trouble)?));
        }
        let (_, lily) = self.lily.as_ref().expect("just made");
        Ok(lily)
    }

    /// Gets everything ready for this address, and asks nobody yet. (From then on this library stays
    /// loaded until the program ends: Lilypad sees to it.)
    pub fn prepare(&mut self, address: &str) -> Result<(), Trouble> {
        self.lily(address).map(|_| ())
    }

    /// Puts the guest door at `door` online. `keeper`: the one the server behind it asks.
    /// `hide`: keep our internet address from the guests, and theirs from us if
    /// [`HOST_HIDES_ALL`] (slower).
    pub fn host(
        &mut self,
        address: &str,
        door: SocketAddr,
        seats: usize,
        hide: bool,
        keeper: &Doorkeeper,
    ) -> Result<Hosting, Trouble> {
        let lily = self.lily(address)?;
        let options = HostOptions {
            max_guests: seats + SPARE_TUNNELS,
            relay_only: hide,
            ..Default::default()
        };
        // (The keeper knows the new host key before anybody can have the code.)
        let hosting = Arc::new(lily.host(door, options));
        keeper.serve(&hosting, lily.peers());
        Ok(Hosting(hosting))
    }

    /// The way to the game with this code. `hide`: keep our internet address from the host (slower).
    pub fn join(&mut self, address: &str, code: &str, hide: bool) -> Result<Joining, Trouble> {
        let options = JoinOptions { relay_only: hide };
        let lily = self.lily(address)?;
        lily.join(code, options).map(Joining).map_err(trouble)
    }

    /// For the end of the program: closes everything and says goodbye, which takes no longer than
    /// this. (Without it friends wait for half a minute.) Tunnels asked for later start anew.
    pub fn shut_down(&mut self, at_most: Duration) {
        if let Some((_, lily)) = self.lily.take() {
            lily.shut_down(at_most);
        }
    }
}

/// Our world online. Dropped, it is offline; stop the server first, so that its goodbye still
/// reaches the guests.
pub struct Hosting(Arc<lilypad::Hosting>);

impl Hosting {
    pub fn line(&self) -> Line {
        match self.0.status() {
            HostStatus::Starting => Line::Starting,
            HostStatus::Online => Line::Online,
            HostStatus::Retrying(e) => Line::Retrying(trouble(e)),
            HostStatus::Failed(e) => Line::Failed(trouble(e)),
        }
    }

    /// The code for friends, once there is one. Never to be logged.
    pub fn code(&self) -> Option<String> {
        self.0.code().map(|c| c.to_string())
    }

    pub fn peers(&self) -> Vec<Peer<PeerKey>> {
        let peers = self.0.peers();
        let peer = |p: lilypad::Peer| Peer {
            key: PeerKey(p.id),
            route: route(p.route),
            ping: p.ping,
        };
        peers.into_iter().map(peer).collect()
    }

    /// Cuts this tunnel. They can come back with the code: ask for a new one before.
    pub fn kick(&self, who: PeerKey) -> bool {
        self.0.kick(who.0)
    }

    /// From now on the old code lets nobody in; who is in stays. An error changes nothing.
    pub fn new_code(&self) -> Result<(), Trouble> {
        self.0.new_code().map_err(trouble)
    }

    /// Whether anybody new gets in. Those who are in stay, but can't come back if they are lost.
    pub fn set_open(&self, open: bool) {
        self.0.set_open(open);
    }

    pub fn is_open(&self) -> bool {
        self.0.is_open()
    }
}

/// Tells our server about the connections at its guest door: whose they are, and which way in it is
/// at the moment. Until there is a [`Hosting`], and after it, nobody gets in.
#[derive(Clone, Default)]
pub struct Doorkeeper(Arc<Mutex<Option<Post>>>);

struct Post {
    hosting: Weak<lilypad::Hosting>,
    peers: PeerTable,
}

impl Doorkeeper {
    fn serve(&self, hosting: &Arc<lilypad::Hosting>, peers: PeerTable) {
        let hosting = Arc::downgrade(hosting);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Post { hosting, peers });
    }

    fn ask<T>(&self, f: impl FnOnce(&Post) -> Option<T>) -> Option<T> {
        let post = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        post.as_ref().and_then(f)
    }

    /// What a guest's login has to name: the key of the host at the end of the tunnel. Asked anew
    /// for each of them, since it is another one every time we go online.
    pub fn way(&self) -> Option<Binding> {
        let hosting = self.ask(|p| p.hosting.upgrade())?;
        hosting.host_id().map(binding)
    }

    /// The address to count a connection by: one of its own for every guest, and one for all that
    /// nobody knows. Never one of this computer's, which would have rights.
    pub fn who(&self, from: SocketAddr) -> IpAddr {
        const NOBODY: IpAddr = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2));
        self.ask(|p| Some(p.peers.guest_ip(from))).unwrap_or(NOBODY)
    }

    /// The tunnel a connection comes from.
    pub fn tunnel(&self, from: SocketAddr) -> Option<PeerKey> {
        self.ask(|p| p.peers.get(from)).map(|p| PeerKey(p.id))
    }
}

/// The way to a friend's world. Keep it while playing: dropped, the connection is gone.
pub struct Joining(lilypad::Joining);

impl Joining {
    /// Whether the host hides everybody's address, once that is known: then this goes over the
    /// online server, whatever we asked for. (See [`HOST_HIDES_ALL`].)
    pub fn host_hides(&self) -> bool {
        false
    }

    pub fn link(&self) -> Link {
        match self.0.status() {
            JoinStatus::Connecting => Link::Connecting,
            JoinStatus::Connected { route: r, ping, .. } => Link::Up {
                route: route(r),
                ping,
            },
            JoinStatus::Ended(e) => Link::Ended(trouble(e)),
        }
    }

    /// Where to connect to, and what to sign there. `None` while there is no way, and if the host
    /// did not prove a key: then nothing may be said to them. The address is never to be saved,
    /// shown or logged.
    pub fn way_in(&self) -> Option<(String, Binding)> {
        Some((self.0.url()?, binding(self.0.host_id()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_gets_in_before_the_world_is_online() {
        let k = Doorkeeper::default();
        assert_eq!(k.way(), None);
        let from: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        assert!(!k.who(from).is_loopback());
        assert_eq!(k.tunnel(from), None);
    }

    #[test]
    fn what_a_code_and_an_address_are() {
        assert_eq!(tidy_code("7k3m qx9d").as_deref(), Some("7K3M-QX9D"));
        assert_eq!(tidy_code("7K3M"), None);
        assert!(is_address("lily.test:5459") && !is_address("") && !is_address("a b"));
        assert!(!is_address("lily.test:5459/short"));
    }

    #[test]
    fn a_wrong_code_or_address_asks_nobody() {
        let mut t = Tunnels::default();
        let bad = t.join("no address/x", "7K3M-QX9D", false).err();
        assert_eq!(bad, Some(Trouble::BadAddress));
        assert!(t.lily.is_none());
        let bad = t.join("127.0.0.1:1", "7K3M", false).err();
        assert_eq!(bad, Some(Trouble::BadCode));
        t.shut_down(Duration::from_secs(5));
        assert!(t.lily.is_none(), "used up");
    }

    #[test]
    fn the_hosts_version_is_a_number_or_nothing() {
        let of = |v: &str| trouble(Error::VersionMismatch { host: v.into() });
        assert_eq!(of("27"), Trouble::OtherVersion(Some(27)));
        assert_eq!(of("[b]come here[/b]"), Trouble::OtherVersion(None));
    }
}
