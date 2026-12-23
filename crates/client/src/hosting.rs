//! What has to happen in a certain order while we host a world (docs/HOST_ONLINE.md): removing
//! somebody, stopping, quitting. It puts our server (`host.rs`) and the tunnels (`tunnel.rs`)
//! together, without Godot, so that the tests go through what the game does (`nodes/game/online.rs`).

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use coop_server::Control;

use crate::host::Hosted;
use crate::logic::online::{self, Removal, Row, Trouble};
use crate::net::Goodbye;
use crate::tunnel::{Doorkeeper, Hosting, Joining, PeerKey, Tunnels};

/// How long our goodbye to a server may hold up what comes next.
const GOODBYE: Duration = Duration::from_millis(300);
/// Between our server telling a removed guest why and the end of their tunnel.
const LAST_WORDS: Duration = Duration::from_millis(400);

/// What became of a removal, and what is still to be done.
pub struct Removed {
    pub how: Removal,
    /// Why there is no new code, if one was wanted.
    pub no_code: Option<Trouble>,
    /// Tunnels to be cut, and when ([`cut_due`]).
    pub cuts: Vec<(Instant, PeerKey)>,
}

/// Another code: from this moment on nobody comes in with the old one. Who has it may hold tunnels
/// ready, so every one without a player goes. (Friends who are just joining read that the code has
/// changed: `Trouble::on_the_way`.) Says which; an error changes nothing.
pub fn new_code(
    control: &Control,
    line: Option<&Hosting>,
    keeper: &Doorkeeper,
) -> Result<Vec<PeerKey>, Trouble> {
    let line = line.ok_or(Trouble::HostGone)?;
    line.new_code()?;
    let playing: Vec<_> = control
        .guests()
        .iter()
        .filter_map(|g| keeper.tunnel(g.from))
        .collect();
    let mut cut: Vec<_> = line.peers().iter().map(|p| p.key).collect();
    cut.retain(|k| !playing.contains(k) && line.kick(*k));
    Ok(cut)
}

/// Removes whoever is behind a row of the host's window, which may be a while old: they can have
/// left since, or be back with another connection. With `new_code` nobody comes in with the old one
/// from the first moment on.
pub fn remove(
    control: &Control,
    line: Option<&Hosting>,
    keeper: &Doorkeeper,
    row: &Row<PeerKey>,
    new_code: bool,
) -> Removed {
    // (The code before the player hears anything: they don't come back with the old one, nor by
    // another tunnel with a new key.)
    let code = new_code.then(|| self::new_code(control, line, keeper));
    let tunnels = || line.map(Hosting::peers).unwrap_or_default();
    let mut found = false;
    if let Some(Ok(cut)) = &code {
        found = cut.iter().any(|k| row.tunnel == Some(*k));
    }
    // Also those who came through that tunnel since the row was made.
    let now_there = control.guests();
    let behind = now_there
        .iter()
        .filter(|g| row.tunnel.is_some() && keeper.tunnel(g.from) == row.tunnel);
    let ids = row.players.iter().map(|p| p.0).chain(behind.map(|g| g.id));
    let (mut out, mut kept_out) = (Vec::new(), false);
    for id in ids.collect::<Vec<_>>() {
        if let Some(theirs) = control.ban(id) {
            kept_out = true;
            out.extend(theirs);
        }
    }
    let mut cuts: Vec<PeerKey> = out.iter().filter_map(|g| keeper.tunnel(g.from)).collect();
    if let Some(key) = row.tunnel
        && !cuts.contains(&key)
    {
        cuts.push(key);
    }
    let there = tunnels();
    cuts.retain(|k| there.iter().any(|p| p.key == *k));
    found |= !out.is_empty() || !cuts.is_empty();
    let wait = if out.is_empty() {
        Duration::ZERO
    } else {
        LAST_WORDS
    };
    let at = Instant::now() + wait;
    Removed {
        how: Removal::of(code.as_ref().map(Result::is_ok), found, kept_out),
        no_code: code.and_then(Result::err),
        cuts: cuts.into_iter().map(|k| (at, k)).collect(),
    }
}

/// Cuts the tunnels whose time has come.
pub fn cut_due(line: Option<&Hosting>, cuts: &mut Vec<(Instant, PeerKey)>) {
    let now = Instant::now();
    for (_, key) in cuts.extract_if(.., |c| c.0 <= now) {
        if let Some(l) = line {
            l.kick(key);
        }
    }
}

/// Stops our server on a thread that nobody waits for but the next server and [`quit`]. `leaving`:
/// our own game's connection to it, which goes first; then the guests get the server's goodbye and
/// the world is written, then the tunnels go.
pub fn close(
    leaving: Option<Goodbye>,
    hosted: Hosted,
    line: Option<Hosting>,
) -> Option<JoinHandle<()>> {
    let run = move || {
        if let Some(g) = leaving {
            g.wait(GOODBYE);
        }
        let stopping = hosted.stop();
        stopping.wait(Duration::from_secs(5));
        drop(line);
        // (A slow disk.)
        stopping.wait(Duration::from_secs(60));
    };
    // (No thread: then it was dropped with all that is in it, which stops it as well.)
    std::thread::Builder::new()
        .name("coop-host-close".into())
        .spawn(run)
        .ok()
}

/// The program ends: says goodbye everywhere, for a few seconds at most. `leaving`: our connection
/// to somebody else's server; `closing`: the end of our own ([`close`]); `way`: to a friend's world.
pub fn quit(
    leaving: Option<Goodbye>,
    closing: Option<JoinHandle<()>>,
    way: Option<Joining>,
    tunnels: &mut Tunnels,
) {
    if let Some(g) = leaving {
        g.wait(GOODBYE);
    }
    // (Also if it has stopped just now: its guests may not have heard of it.)
    let hosting = closing.is_some();
    let end = Instant::now() + online::QUIT_SERVER;
    while closing.as_ref().is_some_and(|t| !t.is_finished()) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(way);
    tunnels.shut_down(online::quit_tunnels(hosting));
}
