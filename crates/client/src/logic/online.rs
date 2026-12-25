//! Host online / Join with code (docs/HOST_ONLINE.md), as far as it can be thought through without
//! a network: which server the codes come from, what was typed, how a session got to its server,
//! what a state or a failure reads like, and what the player can do about it.
//!
//! - `crate::tunnel` carries the connections, `crate::host` runs the world.
//! - `nodes/game/online.rs` puts them together.
//!
//! Join codes and the local addresses of tunnels are never logged: nothing here prints them with
//! `{:?}`, and the texts for the log are [`Target::log`].

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use coop_protocol::PlayerId;

/// The Lilypad server this build knows, if it was given one (docs/HOST_ONLINE.md, "The address of
/// the Lilypad server").
pub const BUILT_IN: Option<&str> = option_env!("LILYPAD_SERVER");
/// The variable that comes before everything else.
pub const ENV: &str = "LILYPAD_SERVER";

/// Friends at most, at first and ever.
pub const SEATS: u8 = 7;
pub const MAX_SEATS: u8 = 31;
/// Tunnels beyond the seats: a friend whose game crashed has a dead one for half a minute more, and
/// must get back into a full party. (Our server counts the seats.)
pub const SPARE_TUNNELS: usize = 4;
/// A tunnel without a player for this long is shown in the list, so that it can be removed.
pub const NAMELESS: Duration = Duration::from_secs(15);
/// The host is silent: the player is told.
pub const SILENT: Duration = Duration::from_secs(3);
/// After a lost connection: how long the tunnel may take to say why.
pub const VERDICT: Duration = Duration::from_secs(2);

/// How long quitting waits at most: for our own server,
pub const QUIT_SERVER: Duration = Duration::from_secs(2);
/// then for the tunnels to say goodbye. As the host longer: a guest who keeps the connection open
/// after the server's goodbye takes most of it, and without ours the friends would wait for half a
/// minute. (All of it only if something is wrong.)
pub fn quit_tunnels(hosting: bool) -> Duration {
    Duration::from_millis(if hosting { 1700 } else { 500 })
}

/// Where the codes come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// Nobody said: hosting online and joining with a code are not offered.
    Unset,
    /// Switched off: the same.
    Off,
    /// Somebody said something that is no address. (Offered, and then it says so.)
    Bad(String),
    Ok(String),
}

impl Address {
    /// Whether the menus show the two ways at all.
    pub fn offered(&self) -> bool {
        matches!(self, Address::Bad(_) | Address::Ok(_))
    }

    pub fn get(&self) -> Result<&str, Trouble> {
        match self {
            Address::Ok(a) => Ok(a),
            Address::Bad(_) => Err(Trouble::BadAddress),
            Address::Unset | Address::Off => Err(Trouble::NotSetUp),
        }
    }
}

/// The first of these that is not empty: the environment, the player's setting, the build's.
pub fn server_address(env: Option<&str>, setting: &str, built_in: Option<&str>) -> Address {
    let all = [env, Some(setting), built_in];
    let Some(a) = all
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|a| !a.is_empty())
    else {
        return Address::Unset;
    };
    if a.eq_ignore_ascii_case("off") {
        Address::Off
    } else if crate::tunnel::is_address(a) {
        Address::Ok(a.to_owned())
    } else {
        Address::Bad(a.to_owned())
    }
}

/// How a session reached its server. Every text, the log and Reconnect go by this, never by the
/// address of the connection: with a code that is a port of this computer, another one every time.
#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    /// The world this very game hosts.
    Own,
    /// A server somebody typed the address of (`ws://..`).
    Address(String),
    /// With a join code, as it is written (`7K3M-QX9D`).
    Code(String),
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.log())
    }
}

impl Target {
    /// For the log: without the code.
    pub fn log(&self) -> String {
        match self {
            Target::Own => "our own hosted world".into(),
            Target::Address(url) => url.clone(),
            Target::Code(_) => "a friend's world by code".into(),
        }
    }

    /// For the player, while connecting.
    pub fn shown(&self) -> String {
        match self {
            Target::Own => "your world".into(),
            Target::Address(url) => url.strip_prefix("ws://").unwrap_or(url).to_owned(),
            Target::Code(code) => code.clone(),
        }
    }

    /// While connecting in play. (Not the code: the HUD is in every picture of the game.)
    pub fn on_the_hud(&self) -> String {
        match self {
            Target::Code(_) => "your friend's world".into(),
            t => t.shown(),
        }
    }

    /// The heading of the wait, and what is waited for.
    pub fn waiting(&self) -> (&'static str, String) {
        match self {
            Target::Own => ("Opening your world...", String::new()),
            Target::Address(_) => ("Connecting...", self.shown()),
            Target::Code(code) => ("Connecting...", format!("Looking for {code}...")),
        }
    }

    /// The name a world has for its players. A hosted one has a random code that nobody needs
    /// to know (`host`: whose it is, if known).
    pub fn world_name(&self, code: &str, host: &str) -> String {
        match self {
            Target::Own => "Your world".into(),
            Target::Code(_) if is_hosted_code(code) => format!("{} world", their(host)),
            _ => code.to_owned(),
        }
    }
}

/// `h-` and this many of a-z and 0-9: the code of a world hosted from inside the game.
pub const HOSTED_RANDOM: usize = 20;

pub fn is_hosted_code(code: &str) -> bool {
    code.strip_prefix("h-").is_some_and(|r| {
        r.len() == HOSTED_RANDOM
            && r.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// A session to begin, or to begin again.
#[derive(Clone, PartialEq, Eq)]
pub struct Trip {
    pub target: Target,
    /// The world as typed, with its password if it has one. Empty: whatever world is there.
    pub world: String,
    /// Its code is not the player's: the server said that this is the only world it has, which is
    /// how a world hosted from inside a game is known. (By their names alone they can't be told
    /// from one that has moved to a server for many.)
    pub told: bool,
    /// Our internet address is kept from those at the other end of the tunnels, as chosen when this
    /// game was begun: going there again keeps to it. (By address there is nothing to hide behind.)
    pub hide: bool,
}

/// (Without the password.)
impl std::fmt::Debug for Trip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.target.fmt(f)
    }
}

impl Trip {
    pub fn to_address(url: String, world: String) -> Self {
        Self {
            target: Target::Address(url),
            world,
            told: false,
            hide: false,
        }
    }

    /// Into the world we host ourselves.
    pub fn to_our_own(hide: bool) -> Self {
        Self {
            target: Target::Own,
            world: String::new(),
            told: false,
            hide,
        }
    }

    /// With a friend's code, to the world as typed.
    pub fn by_code(code: String, world: &str, hide: bool) -> Self {
        Self {
            target: Target::Code(code),
            world: world.trim().to_owned(),
            told: false,
            hide,
        }
    }
}

/// What somebody typed (or pasted) where a code belongs.
#[derive(Clone, PartialEq, Eq)]
pub enum Typed {
    /// As it is written: `7K3M-QX9D`.
    Code(String),
    /// Belongs into the other field.
    Address(String),
    /// Neither, and why.
    Nothing(&'static str),
}

impl std::fmt::Debug for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Typed::Code(_) => f.write_str("Code(..)"),
            Typed::Address(a) => write!(f, "Address({a:?})"),
            Typed::Nothing(why) => write!(f, "Nothing({why:?})"),
        }
    }
}

/// The world to ask for with a code. What a failed try has left in that field (`left`: its code and
/// world, untouched since) was typed for whoever answers to that code, maybe with a password, and is
/// not for another one's eyes: they ask for a world themselves, if they have several.
pub fn world_with_code<'a>(code: &str, world: &'a str, left: Option<&(String, String)>) -> &'a str {
    match left {
        Some((c, w)) if w == world && read_code(c) != read_code(code) => "",
        _ => world,
    }
}

/// What a code looks like, for the empty field.
pub const LIKE_THIS: &str = "Codes look like 7K3M-QX9D";
const CODE_LEN: usize = 8;

pub fn read_code(typed: &str) -> Typed {
    let t = typed.trim();
    if t.is_empty() {
        return Typed::Nothing(LIKE_THIS);
    }
    // (First: `play.example` would do as a code otherwise.)
    if t.contains(['.', ':', '/']) {
        return Typed::Address(t.to_owned());
    }
    if let Some(code) = crate::tunnel::tidy_code(t) {
        return Typed::Code(code);
    }
    let letters = |c: &char| !c.is_whitespace() && !"-_".contains(*c) && !is_dash(*c);
    if t.chars()
        .filter(letters)
        .any(|c| !c.is_ascii_alphanumeric())
    {
        return Typed::Nothing("A code has only letters and digits. It looks like 7K3M-QX9D");
    }
    match t.chars().filter(letters).count().cmp(&CODE_LEN) {
        std::cmp::Ordering::Less => {
            Typed::Nothing("That is too short for a code. Codes look like 7K3M-QX9D")
        }
        std::cmp::Ordering::Greater => {
            Typed::Nothing("That is too long for a code. Codes look like 7K3M-QX9D")
        }
        std::cmp::Ordering::Equal => Typed::Nothing(LIKE_THIS),
    }
}

/// Dashes that a chat program makes of `-`.
fn is_dash(c: char) -> bool {
    ('\u{2010}'..='\u{2015}').contains(&c)
}

/// In place of a code where it is not to be seen.
pub const HIDDEN_CODE: &str = "****-****";

/// A server with worlds of its own that was joined by a code. It keeps its code, unlike a world
/// hosted from inside the game, and so it can be known again.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KnownServer {
    pub code: String,
    /// The key at the other end of the tunnel, in hex.
    pub key: String,
}

/// So many are remembered.
const KNOWN_SERVERS: usize = 50;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `code` led to a server with another key before.
pub fn leads_elsewhere(known: &[KnownServer], code: &str, key: &[u8]) -> bool {
    known.iter().any(|k| k.code == code && k.key != hex(key))
}

/// Remembers the server behind `code`. `false`: it was known already.
pub fn note_server(known: &mut Vec<KnownServer>, code: &str, key: &[u8]) -> bool {
    let new = KnownServer {
        code: code.to_owned(),
        key: hex(key),
    };
    if known.contains(&new) {
        return false;
    }
    known.retain(|k| k.code != code);
    known.push(new);
    known.drain(..known.len().saturating_sub(KNOWN_SERVERS));
    true
}

/// What the player reads then, with the page to join on.
pub const ANOTHER_SERVER: &str = "This code led to another server before. If its owner has told you \
     that it is a new one, join once more. If not, don't: whoever runs it would read your password.";

/// What went wrong with the tunnel, on either side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// This build knows no Lilypad server.
    NotSetUp,
    BadAddress,
    Unreachable,
    NotTrusted,
    ServerFull,
    TooManyTries,
    BadCode,
    NoSuchGame,
    OtherGame,
    /// The host's version, if it is a number at all (it came over the wire).
    OtherVersion(Option<u16>),
    HostFull,
    /// The host lets nobody new in.
    HostClosed,
    /// The host has removed us.
    Kicked,
    /// Our tunnel stood unused for so long that it had to make room (Lilypad 0.1.4).
    NotUsed,
    /// The host has stopped, or was lost.
    HostGone,
    /// The host does not answer.
    TimedOut,
    /// The host has changed the code while we were on our way in.
    CodeChanged,
    /// The Lilypad server can't give out a new code.
    ServerTooOld,
    /// It can't tell guests that we hide everybody's address, so it is not told of our world.
    CantHide,
    /// Something on this computer. The text is technical: for the log.
    Here(String),
}

/// "Ada's", or "your friend's".
pub fn whose(host: &str) -> String {
    if host.is_empty() {
        "your friend's".into()
    } else {
        format!("{host}'s")
    }
}

/// "Ada", or "Your friend" at the beginning of a sentence.
pub fn who(host: &str) -> &str {
    if host.is_empty() { "Your friend" } else { host }
}

/// [`whose`] at the beginning of a sentence.
pub fn their(host: &str) -> String {
    format!("{}'s", who(host))
}

impl Trouble {
    /// The same for somebody who has not been in the world yet. The host has not removed them: with
    /// a new code everybody goes who is not in at that moment (`crate::hosting::remove`).
    pub fn on_the_way(self) -> Self {
        match self {
            Trouble::Kicked => Trouble::CodeChanged,
            t => t,
        }
    }

    /// What the player reads. `host`: whose world it is, if known by now.
    pub fn text(&self, host: &str) -> String {
        let their = their(host);
        match self {
            Trouble::NotSetUp => "Online play is not set up in this build.".into(),
            Trouble::BadAddress => "The online server address in the settings is not valid.".into(),
            Trouble::Unreachable => {
                "The online server can't be reached. Check your internet connection and try again."
                    .into()
            }
            Trouble::NotTrusted => "The online server is not the one this game expects. Update \
                                    the game or check the server address."
                .into(),
            Trouble::ServerFull => "The online server is full right now. Try again later.".into(),
            Trouble::TooManyTries => "Too many attempts. Wait a minute and try again.".into(),
            Trouble::BadCode => "That is not a valid code. Codes look like 7K3M-QX9D.".into(),
            Trouble::NoSuchGame => "No game with that code is online. Check the code, and that \
                                    your friend's game is still open."
                .into(),
            Trouble::OtherGame => "That code belongs to a different game.".into(),
            Trouble::OtherVersion(theirs) => {
                friend_version(*theirs, coop_protocol::PROTOCOL_VERSION)
            }
            Trouble::HostFull => format!("{their} world is full."),
            Trouble::HostClosed => {
                format!("{their} world is not letting anybody new in at the moment.")
            }
            Trouble::Kicked => format!("{} has removed you from this world.", who(host)),
            Trouble::NotUsed => {
                "The connection was closed because it had not been used for a while. Join again."
                    .into()
            }
            Trouble::HostGone => format!("{} has closed the world.", who(host)),
            Trouble::CodeChanged => format!(
                "{} has changed the code just now, before you were in. Ask for the new one.",
                who(host)
            ),
            Trouble::TimedOut => {
                format!("{their} computer does not answer. Try again in a moment.")
            }
            Trouble::ServerTooOld => "The online server can't give out a new code yet.".into(),
            Trouble::CantHide => {
                "The online server needs an update before it can hide everyone's IP address, so \
                 nobody new can join."
                    .into()
            }
            Trouble::Here(_) => {
                "Online play has a problem on this computer. Try again, or restart the game.".into()
            }
        }
    }
}

/// `crate::net::version_refusal` for a friend's game.
pub fn friend_version(theirs: Option<u16>, ours: u16) -> String {
    let both = |t: u16| format!("(network v{t}, yours v{ours})");
    match theirs {
        Some(t) if t > ours => format!(
            "Your friend has a newer version of the game {}. Update your game to play together.",
            both(t)
        ),
        Some(t) if t < ours => format!(
            "Your friend has an older version of the game {}. They need to update theirs.",
            both(t)
        ),
        _ => "Your friend has another version of the game. Update the game on both sides to play \
              together."
            .into(),
    }
}

/// How the packets travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Direct,
    Relayed,
}

impl Route {
    pub fn label(self) -> &'static str {
        match self {
            Route::Direct => "direct",
            Route::Relayed => "relayed",
        }
    }
}

/// How it goes with putting our world online.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// Also while a new code is on its way.
    Starting,
    Online,
    /// Nobody new gets in at the moment; it goes on trying by itself. Who is in plays on.
    Retrying(Trouble),
    /// Given up.
    Failed(Trouble),
}

impl Line {
    /// The state in the hosting window. (The code stands there by itself.)
    pub fn text(&self, open: bool) -> String {
        match self {
            Line::Starting => "Going online...".into(),
            Line::Online if !open => "Nobody new comes in.".into(),
            Line::Online => "Friends can join with this code.".into(),
            Line::Retrying(Trouble::Unreachable) => "The online server can't be reached. Trying \
                                                     again... Friends who are in play on."
                .into(),
            // (The host can do something about it.)
            Line::Retrying(t @ Trouble::CantHide) => format!(
                "{} Trying again... To host now, return to the title and untick \"Hide my IP address\" \
                 before you host again.",
                t.text("")
            ),
            Line::Retrying(t) => {
                format!("{} Trying again... Friends who are in play on.", t.text(""))
            }
            Line::Failed(t) => t.text(""),
        }
    }

    /// What the feed says once when it comes to this. Not for the log: the code is in it.
    pub fn news(&self, code: Option<&str>) -> Option<String> {
        match self {
            Line::Starting => None,
            Line::Online => code.map(|c| format!("Friends can join with {c}")),
            Line::Retrying(Trouble::CantHide) => Some(
                "Friends can't join: the online server can't hide everyone's IP address yet".into(),
            ),
            Line::Retrying(_) => Some("New friends can't join at the moment".into()),
            Line::Failed(t) => Some(t.text("")),
        }
    }
}

/// How it goes with a friend's world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Connecting,
    Up {
        route: Route,
        ping: Duration,
    },
    /// It did not work, or it is over.
    Ended(Trouble),
}

/// Why a player who was in a world is not any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Over {
    /// The host took us out.
    Removed,
    /// The host has closed the world, or their program is gone.
    Closed,
    /// The connection broke, and the way there still stands.
    Lost,
    /// The same to our own world, whose server still runs.
    OwnLost,
    /// The tunnel has ended for another reason.
    Tunnel(Trouble),
    /// Our own server has stopped by itself. (Why: for the log.)
    OwnStopped,
}

/// What became of a connection to a friend's world that has ended. `None`: not known yet, ask again.
/// `removed`: the server said so. `link`: what the tunnel says now.
pub fn verdict(removed: bool, link: Option<&Link>, waited: Duration) -> Option<Over> {
    if removed {
        return Some(Over::Removed);
    }
    match link {
        Some(Link::Ended(Trouble::Kicked)) => Some(Over::Removed),
        Some(Link::Ended(Trouble::HostGone)) => Some(Over::Closed),
        Some(Link::Ended(t)) => Some(Over::Tunnel(t.clone())),
        _ if waited < VERDICT => None,
        _ => Some(Over::Lost),
    }
}

/// What the pause menu offers a player whose world is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Again {
    /// To the same server, the same way.
    Reconnect,
    /// The old way is gone: from the start, with the same code.
    Join,
    /// Our own world: start its server again.
    Host,
}

impl Again {
    pub fn label(self) -> &'static str {
        match self {
            Again::Reconnect => "Reconnect",
            Again::Join => "Join again",
            Again::Host => "Host again",
        }
    }
}

impl Over {
    /// The same, for the host in their own world.
    pub fn of_our_own(self) -> Self {
        match self {
            Over::Lost => Over::OwnLost,
            o => o,
        }
    }

    /// The same for a Reconnect that had not got into the world yet ([`Trouble::on_the_way`]).
    pub fn on_the_way(self) -> Self {
        match self {
            Over::Removed => Over::Tunnel(Trouble::Kicked.on_the_way()),
            o => o,
        }
    }

    /// What the player reads, `host` being whose world it was.
    pub fn text(&self, host: &str) -> String {
        const ALONE: &str = "You play on alone.";
        match self {
            Over::Removed => format!("{} {ALONE}", Trouble::Kicked.text(host)),
            Over::Closed => format!("{} {ALONE}", Trouble::HostGone.text(host)),
            Over::Lost => format!("The connection to {} world was lost. {ALONE}", whose(host)),
            // (Not that friends are still in: there may be none.)
            Over::OwnLost => format!("The connection to your own world was lost. {ALONE}"),
            Over::Tunnel(t) => format!("{} {ALONE}", t.text(host)),
            Over::OwnStopped => format!("Your world has stopped by itself. {ALONE}"),
        }
    }

    /// What can be done about it. (Whoever was removed is not invited to try again.)
    pub fn again(&self) -> Option<Again> {
        match self {
            // (Nor anybody whose code is void.)
            Over::Removed | Over::Tunnel(Trouble::CodeChanged) => None,
            Over::Closed | Over::Tunnel(_) => Some(Again::Join),
            Over::Lost | Over::OwnLost => Some(Again::Reconnect),
            Over::OwnStopped => Some(Again::Host),
        }
    }
}

/// "No answer from Ada's computer...", while it is so.
pub fn silence(host: &str, unheard: Duration) -> Option<String> {
    (unheard >= SILENT).then(|| format!("No answer from {} computer...", whose(host)))
}

/// Where goods are that wait in a world we are not in now.
pub fn goods_wait(target: &Target, host: &str) -> String {
    match target {
        Target::Own => "It waits in your hosted world until you host it again.".into(),
        Target::Address(_) => "Nothing in it is lost: reconnect from the pause menu.".into(),
        Target::Code(_) => format!(
            "Nothing in it is lost: it waits in {} world until it is open again.",
            whose(host)
        ),
    }
}

/// Who may use the developer tools in the world we host: all of them, also what touches only their own
/// character. (docs/DEVTOOLS.md)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DevTools {
    #[default]
    Off,
    Host,
    Everyone,
}

impl DevTools {
    pub const ALL: [Self; 3] = [Self::Off, Self::Host, Self::Everyone];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Host => "Only me",
            Self::Everyone => "Everyone",
        }
    }

    /// What one more press makes of it.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Host,
            Self::Host => Self::Everyone,
            Self::Everyone => Self::Off,
        }
    }

    /// As it is written down, and typed.
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Host => "host",
            Self::Everyone => "everyone",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }
}

/// Someone at the guest door, as the list of the hosting window shows them. `K`: their tunnel.
#[derive(Debug, Clone, PartialEq)]
pub struct Row<K> {
    /// The players behind it: none if a place is held without playing.
    pub players: Vec<(PlayerId, String)>,
    /// `None`: a connection that is just going.
    pub tunnel: Option<K>,
    pub route: Option<Route>,
    pub ping: Duration,
}

impl<K> Row<K> {
    pub fn name(&self) -> String {
        if self.players.is_empty() {
            return "Somebody without a name".into();
        }
        let names: Vec<&str> = self.players.iter().map(|(_, n)| n.as_str()).collect();
        names.join(", ")
    }
}

/// A tunnel that is up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peer<K> {
    pub key: K,
    pub route: Route,
    pub ping: Duration,
}

/// Puts players and tunnels together.
pub struct Rows<K> {
    /// Since when a tunnel has had no player.
    nameless: HashMap<K, Instant>,
}

impl<K> Default for Rows<K> {
    fn default() -> Self {
        Self {
            nameless: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> Rows<K> {
    /// `players` with the tunnel each came by, in the order they came. To be called about every
    /// second, seen or not, or nobody has been nameless for long.
    pub fn update(
        &mut self,
        players: &[(PlayerId, String, Option<K>)],
        peers: &[Peer<K>],
        now: Instant,
    ) -> Vec<Row<K>> {
        let mut rows: Vec<Row<K>> = Vec::new();
        for (id, name, key) in players {
            let known = rows.iter_mut().find(|r| key.is_some() && r.tunnel == *key);
            if let Some(r) = known {
                r.players.push((*id, name.clone()));
                continue;
            }
            let peer = peers.iter().find(|p| Some(p.key) == *key);
            rows.push(Row {
                players: vec![(*id, name.clone())],
                tunnel: *key,
                route: peer.map(|p| p.route),
                ping: peer.map_or(Duration::ZERO, |p| p.ping),
            });
        }
        let alone = |k: &K| !players.iter().any(|(.., key)| *key == Some(*k));
        self.nameless
            .retain(|k, _| alone(k) && peers.iter().any(|p| p.key == *k));
        for p in peers.iter().filter(|p| alone(&p.key)) {
            let since = *self.nameless.entry(p.key).or_insert(now);
            if now.saturating_duration_since(since) >= NAMELESS {
                rows.push(Row {
                    players: Vec::new(),
                    tunnel: Some(p.key),
                    route: Some(p.route),
                    ping: p.ping,
                });
            }
        }
        rows
    }
}

/// How removing somebody went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// With the old code: there was no key to refuse.
    CanComeBack,
    /// Their key is refused, but the code is the old one.
    LockedOut,
    /// The old code is void, and a new one is there or on its way.
    NewCode,
    /// A new one was wanted, but the Lilypad server is too old: close the world, or they can
    /// come back.
    CodeStays,
    /// They had left by themselves. Their key is refused all the same.
    KeptOut,
    /// There is nobody to remove any more, and nothing to know them by.
    Nobody,
    /// The same, but the code is new.
    NobodyNewCode,
}

impl Removal {
    /// `new_code`: whether there is one, if one was wanted. `found`: a player or a tunnel was there
    /// to be cut. `kept_out`: their key is refused from now on.
    pub fn of(new_code: Option<bool>, found: bool, kept_out: bool) -> Self {
        match (new_code, found) {
            (Some(false), _) => Removal::CodeStays,
            (Some(true), true) => Removal::NewCode,
            (Some(true), false) => Removal::NobodyNewCode,
            (None, true) if kept_out => Removal::LockedOut,
            (None, true) => Removal::CanComeBack,
            (None, false) if kept_out => Removal::KeptOut,
            (None, false) => Removal::Nobody,
        }
    }

    pub fn text(self, name: &str, code_there: bool) -> String {
        match self {
            Removal::CanComeBack => {
                format!("{name} was removed. They can come back with the code.")
            }
            Removal::LockedOut => format!(
                "{name} was removed, and can't come back as the same player while you host. \
                 Change the code to keep them out for good."
            ),
            Removal::NewCode if code_there => {
                format!("{name} was removed. The code is new: tell the others.")
            }
            Removal::NewCode => {
                format!("{name} was removed. The old code lets nobody in; waiting for a new code.")
            }
            Removal::KeptOut => format!(
                "{name} had left already, and can't come back as the same player. Change the code \
                 to keep them out for good."
            ),
            Removal::Nobody => {
                format!("{name} had left already. They can come back with the code.")
            }
            Removal::NobodyNewCode if code_there => {
                format!("{name} had left already. The code is new: tell the others.")
            }
            Removal::NobodyNewCode => format!(
                "{name} had left already. The old code lets nobody in; waiting for a new code."
            ),
            Removal::CodeStays => format!(
                "The online server can't give out a new code yet. Close your world to new guests, \
                 or {name} can come back."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn who_may_use_the_developer_tools_goes_round_and_is_written_down() {
        let mut d = DevTools::default();
        assert_eq!(d, DevTools::Off);
        for want in [DevTools::Host, DevTools::Everyone, DevTools::Off] {
            d = d.next();
            assert_eq!(d, want);
            assert_eq!(DevTools::from_key(d.key()), Some(d));
        }
        assert_eq!(DevTools::from_key("on"), None);
    }

    #[test]
    fn the_first_address_that_is_not_empty_counts() {
        let a = |h: &str| format!("{h}:5459/{KEY}");
        let (env, set, built) = (a("env.test"), a("set.test"), a("built.test"));
        let ok = |s: &String| Address::Ok(s.clone());
        assert_eq!(server_address(Some(&env), &set, Some(&built)), ok(&env));
        assert_eq!(server_address(None, &set, Some(&built)), ok(&set));
        assert_eq!(server_address(Some("  "), " ", Some(&built)), ok(&built));
        assert_eq!(server_address(None, "", Some("")), Address::Unset);
        assert_eq!(server_address(None, "", None), Address::Unset);
        assert_eq!(
            server_address(Some("off"), &set, Some(&built)),
            Address::Off
        );
        assert_eq!(server_address(None, " OFF ", Some(&built)), Address::Off);
        // Nonsense is not skipped for the next one.
        let bad = server_address(None, "what is this", Some(&built));
        assert_eq!(bad, Address::Bad("what is this".into()));
        assert_eq!(bad.get(), Err(Trouble::BadAddress));
        assert!(bad.offered() && !Address::Off.offered() && !Address::Unset.offered());
        assert_eq!(
            server_address(Some(&format!(" {env}\n")), "", None),
            ok(&env)
        );
    }

    /// No test may ever ask the real server.
    #[test]
    fn tests_know_only_servers_on_this_computer() {
        let env = std::env::var(ENV).ok();
        match server_address(env.as_deref(), "", BUILT_IN) {
            Address::Unset | Address::Off => {}
            Address::Ok(a) => {
                let local = ["127.0.0.1:", "[::1]:", "localhost:"];
                assert!(local.iter().any(|l| a.starts_with(l)), "{a}");
            }
            Address::Bad(a) => panic!("{a}"),
        }
    }

    #[test]
    fn codes_are_read_as_people_type_them() {
        let code = Typed::Code("7K3M-QX9D".into());
        for t in ["7K3M-QX9D", " 7k3m qx9d\n", "7k3mqx9d", "7K3M\u{2013}QX9D"] {
            assert_eq!(read_code(t), code, "{t}");
        }
        for t in [
            "play.example.org",
            "10.0.0.5:7777",
            "wss://x",
            "localhost:7777",
        ] {
            assert_eq!(read_code(t), Typed::Address(t.into()));
        }
        let why = |t: &str| match read_code(t) {
            Typed::Nothing(why) => why,
            other => panic!("{t}: {other:?}"),
        };
        assert_eq!(why("  "), LIKE_THIS);
        assert!(why("7K3M").contains("short"));
        assert!(why("7K3M-QX9D-A").contains("long"));
        assert!(why("7K3M-QX9!").contains("only letters"));
        assert!(!format!("{:?}", read_code("7K3M-QX9D")).contains("7K3M"));
    }

    #[test]
    fn neither_codes_nor_passwords_are_printed() {
        let t = Trip {
            target: Target::Code("7K3M-QX9D".into()),
            world: "home#hush".into(),
            told: false,
            hide: false,
        };
        let all = format!("{t:?} {:?} {}", t.target, t.target.log());
        assert!(!all.contains("7K3M") && !all.contains("hush"), "{all}");
        assert_eq!(t.target.shown(), "7K3M-QX9D");
        let a = Target::Address("ws://h:1".into());
        assert_eq!((a.log().as_str(), a.shown().as_str()), ("ws://h:1", "h:1"));
    }

    #[test]
    fn a_server_is_known_again_by_its_key() {
        let (code, mut known) = ("7K3M-QX9D", Vec::new());
        assert!(!leads_elsewhere(&known, code, &[1; 32]), "the first time");
        assert!(note_server(&mut known, code, &[1; 32]));
        assert!(!note_server(&mut known, code, &[1; 32]));
        assert!(!leads_elsewhere(&known, code, &[1; 32]));
        assert!(leads_elsewhere(&known, code, &[2; 32]));
        assert!(!leads_elsewhere(&known, "AAAA-AAAA", &[2; 32]));
        // Told that it is right.
        assert!(note_server(&mut known, code, &[2; 32]));
        assert!(!leads_elsewhere(&known, code, &[2; 32]));
        for n in 0..60 {
            note_server(&mut known, &n.to_string(), &[3; 32]);
        }
        assert_eq!((known.len(), known[0].code.as_str()), (KNOWN_SERVERS, "10"));
    }

    #[test]
    fn who_is_not_in_yet_was_not_removed() {
        let t = Trouble::Kicked.on_the_way();
        assert!(t.text("Ada").starts_with("Ada has changed the code"));
        assert_eq!(Trouble::HostFull.on_the_way(), Trouble::HostFull);
        let over = Over::Removed.on_the_way();
        assert!(over.text("Ada").contains("changed the code"));
        assert_eq!(over.again(), None, "the code is void");
        assert_eq!(Over::Closed.on_the_way(), Over::Closed);
    }

    #[test]
    fn a_removal_says_whether_anybody_was_there() {
        let text = |r: Removal| r.text("Bryn", true);
        assert_eq!(Removal::of(None, true, false), Removal::CanComeBack);
        // (Their key is refused: with the right code they would read that they were removed.)
        let locked = Removal::of(None, true, true);
        assert_eq!(locked, Removal::LockedOut);
        assert!(text(locked).contains("was removed, and can't come back as the same player"));
        assert_eq!(Removal::of(Some(false), false, false), Removal::CodeStays);
        for (of, says) in [
            ((None, false, true), "can't come back as the same player"),
            ((None, false, false), "They can come back"),
            ((Some(true), false, true), "The code is new"),
        ] {
            let t = text(Removal::of(of.0, of.1, of.2));
            assert!(t.contains("left already") && t.contains(says), "{t}");
        }
        assert!(text(Removal::of(Some(true), true, true)).contains("was removed"));
    }

    #[test]
    fn a_leftover_world_goes_only_to_its_own_code() {
        let left = ("7K3M-QX9D".to_owned(), "amber-moth#hush".to_owned());
        let ask = |code: &str, world| world_with_code(code, world, Some(&left)).to_owned();
        assert_eq!(ask("ABCD-2345", "amber-moth#hush"), "");
        // The same friend again, the same world typed otherwise, or nothing left over.
        assert_eq!(ask("7k3m qx9d", "amber-moth#hush"), "amber-moth#hush");
        assert_eq!(ask("ABCD-2345", "amber-moth"), "amber-moth");
        assert_eq!(world_with_code("ABCD-2345", "home#x", None), "home#x");
    }

    #[test]
    fn a_hosted_world_goes_by_its_host() {
        let code = "h-0123456789abcdefghij";
        assert!(is_hosted_code(code));
        for no in ["home", "h-short", "h-0123456789ABCDEFGHIJ"] {
            assert!(!is_hosted_code(no));
        }
        let by_code = Target::Code("7K3M-QX9D".into());
        assert_eq!(by_code.world_name(code, "Ada"), "Ada's world");
        assert_eq!(by_code.world_name(code, ""), "Your friend's world");
        // (A dedicated server with many worlds.)
        assert_eq!(by_code.world_name("home", ""), "home");
        assert_eq!(Target::Own.world_name(code, ""), "Your world");
        let a = Target::Address("ws://h:1".into());
        assert_eq!(a.world_name(code, ""), code);
    }

    #[test]
    fn a_lost_connection_waits_for_the_tunnel_to_say_why() {
        let up = Link::Up {
            route: Route::Direct,
            ping: Duration::ZERO,
        };
        let ended = |t| Link::Ended(t);
        let soon = Duration::from_millis(100);
        assert_eq!(verdict(false, Some(&up), soon), None);
        assert_eq!(verdict(false, Some(&up), VERDICT), Some(Over::Lost));
        assert_eq!(verdict(true, Some(&up), soon), Some(Over::Removed));
        let kicked = verdict(false, Some(&ended(Trouble::Kicked)), soon).unwrap();
        assert_eq!((kicked.again(), &kicked), (None, &Over::Removed));
        let closed = verdict(false, Some(&ended(Trouble::HostGone)), soon).unwrap();
        assert_eq!(closed.again(), Some(Again::Join));
        assert_eq!(
            closed.text("Ada"),
            "Ada has closed the world. You play on alone."
        );
        assert_eq!(
            kicked.text("Ada"),
            "Ada has removed you from this world. You play on alone."
        );
        assert_eq!(
            verdict(false, Some(&ended(Trouble::TimedOut)), soon),
            Some(Over::Tunnel(Trouble::TimedOut))
        );
        assert_eq!(Over::Lost.again(), Some(Again::Reconnect));
        assert_eq!(Over::OwnStopped.again(), Some(Again::Host));
        // Our own world is not "your friend's".
        let own = verdict(false, None, VERDICT).unwrap().of_our_own();
        assert_eq!(
            own.text(""),
            "The connection to your own world was lost. You play on alone."
        );
        assert_eq!(own.again(), Some(Again::Reconnect));
    }

    #[test]
    fn every_trouble_has_a_sentence_and_hides_what_is_technical() {
        use Trouble::*;
        let all = [
            NotSetUp,
            BadAddress,
            Unreachable,
            NotTrusted,
            ServerFull,
            TooManyTries,
            BadCode,
            NoSuchGame,
            OtherGame,
            OtherVersion(None),
            OtherVersion(Some(1)),
            OtherVersion(Some(u16::MAX)),
            HostFull,
            HostClosed,
            Kicked,
            NotUsed,
            HostGone,
            TimedOut,
            ServerTooOld,
            CantHide,
            Here("os error 5".into()),
        ];
        for t in all {
            for host in ["", "Ada"] {
                let text = t.text(host);
                assert!(text.ends_with('.') && text.len() < 160, "{text}");
                assert!(text.starts_with(char::is_uppercase), "{text}");
                assert!(!text.contains("127.0.0.1") && !text.contains("os error"));
            }
        }
        assert_eq!(HostFull.text("Ada"), "Ada's world is full.");
        assert!(friend_version(Some(27), 26).contains("Update your game"));
        assert!(friend_version(Some(25), 26).contains("They need to update"));
    }

    #[test]
    fn hosting_says_how_it_goes() {
        let retry = Line::Retrying(Trouble::Unreachable);
        assert!(retry.text(true).contains("Trying again"));
        assert!(retry.news(None).is_some());
        assert_eq!(Line::Starting.news(None), None);
        let news = Line::Online.news(Some("7K3M-QX9D")).unwrap();
        assert_eq!(news, "Friends can join with 7K3M-QX9D");
        assert!(Line::Online.text(false).contains("Nobody new"));
        assert!(
            Removal::CodeStays
                .text("Bryn", true)
                .contains("Close your world")
        );
        assert!(Removal::NewCode.text("Bryn", false).contains("waiting"));
    }

    #[test]
    fn a_silent_host_is_noticed() {
        assert_eq!(silence("Ada", Duration::from_secs(2)), None);
        assert_eq!(
            silence("Ada", SILENT).unwrap(),
            "No answer from Ada's computer..."
        );
    }

    #[test]
    fn players_stand_with_their_tunnels() {
        let now = Instant::now();
        let peer = |key: u8, route| Peer {
            key,
            route,
            ping: Duration::from_millis(u64::from(key)),
        };
        let peers = [
            peer(1, Route::Direct),
            peer(2, Route::Relayed),
            peer(3, Route::Direct),
        ];
        let p = |id: u32, name: &str, key| (PlayerId(id), name.to_owned(), key);
        let players = [
            p(5, "Bryn", Some(1)),
            p(6, "Cass", Some(2)),
            p(7, "Dee", Some(1)),
            p(8, "Eli", None),
        ];
        let mut rows = Rows::default();
        let r = rows.update(&players, &peers, now);
        let names: Vec<_> = r.iter().map(Row::name).collect();
        assert_eq!(names, ["Bryn, Dee", "Cass", "Eli"]);
        assert_eq!((r[1].route, r[1].tunnel), (Some(Route::Relayed), Some(2)));
        assert_eq!((r[2].route, r[2].tunnel), (None, None));
        // The third holds a place without playing.
        let r = rows.update(&players, &peers, now + NAMELESS);
        assert_eq!((r.len(), r[3].tunnel), (4, Some(3)));
        assert_eq!(r[3].name(), "Somebody without a name");
        // Whoever has just left the game gets the same time.
        let r = rows.update(&players[1..2], &peers[..2], now + NAMELESS);
        assert_eq!(r.len(), 1);
        let r = rows.update(&players[1..2], &peers[..2], now + NAMELESS * 2);
        assert_eq!((r.len(), r[1].tunnel), (2, Some(1)));
    }
}
