//! Joining a dedicated server by a code (feature `lilypad`, docs/HOSTING.md). The library Lilypad
//! puts an entrance of its own online, which only this computer can reach; friends need no address
//! and the host no open port. The normal port never waits for any of it.

use std::convert::Infallible;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use anyhow::Context;
use coop_protocol::{Binding, PROTOCOL_VERSION};
use coop_server::Entrance;
use lilypad::{Config, Error, HostOptions, HostStatus, Hosting, Lilypad};
use tokio::net::TcpListener;
use tracing::{error, info, warn};

/// The game's name at the Lilypad server, as the game itself has it (the client's `tunnel.rs`).
/// Never to be changed: codes are good for one name only.
const GAME: &str = "coop-action-rpg";

/// How long the goodbye to friends in tunnels may take at the end. (Usually a few milliseconds; more than a
/// second only for a friend whose game doesn't hang up by itself.)
const GOODBYE: Duration = Duration::from_millis(1700);
/// How often we look whether we are online.
const LOOK: Duration = Duration::from_secs(1);
/// With a line that comes and goes, the log says so once in this time.
const SELDOM: Duration = Duration::from_secs(60);

pub struct Online {
    lily: Lilypad,
    hosting: Arc<Hosting>,
}

/// Goes online through `server`, and returns before it is: the log says when, and the code.
/// `key`: the file that keeps the code the same.
pub async fn open(
    server: &str,
    key: Option<PathBuf>,
    max_guests: usize,
) -> anyhow::Result<(Online, Entrance)> {
    let lily = Lilypad::new(Config {
        server: server.parse().map_err(|_: Error| {
            anyhow::anyhow!("'{server}' is not the address of a Lilypad server (HOST:PORT/KEY)")
        })?,
        game: GAME.into(),
        version: PROTOCOL_VERSION.to_string(),
    })
    .context("can't set up joining by code")?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    match &key {
        Some(key) => info!(server, key = %key.display(), "going online for joining by code"),
        None => warn!(
            server,
            "going online for joining by code, with a NEW CODE AT EVERY START: there is no data \
             folder to keep its key in. Name a file with --lilypad-identity (LILYPAD_IDENTITY)"
        ),
    }
    let options = HostOptions {
        max_guests,
        identity: key,
        ..Default::default()
    };
    let hosting = Arc::new(lily.host(listener.local_addr()?, options));
    let (peers, now) = (lily.peers(), Arc::downgrade(&hosting));
    let entrance = Entrance {
        listener,
        way: Arc::new(move || way(&now)),
        // (They all seem to come from this computer, which isn't counted. This gives each guest an
        // address of their own, and one to all whom nobody knows.)
        who: Arc::new(move |from| Some(peers.guest_ip(from))),
        // Those are for a world somebody hosts from inside the game.
        guests: false,
        own: false,
        // (A page on a friend's computer could take the friend's tunnel, or one here this port.)
        web: false,
    };
    Ok((Online { lily, hosting }, entrance))
}

/// What a login has to name here: the key of the host at the end of the tunnel, so that nobody can
/// stand in between.
fn way(hosting: &Weak<Hosting>) -> Option<Binding> {
    let host = hosting.upgrade()?.host_id()?;
    Some(Binding {
        kind: Binding::TUNNEL_HOST_KEY,
        bytes: host.as_bytes().to_vec(),
    })
}

impl Online {
    /// Stays online while `serve` runs, and says in the log what there is to know.
    pub async fn during<T>(self, serve: impl Future<Output = T>) -> T {
        let done = tokio::select! {
            done = serve => done,
            never = self.watch() => match never {},
        };
        // The server is through with its goodbyes; now they still have to get to the friends.
        drop(self.hosting);
        self.lily.shut_down(GOODBYE);
        done
    }

    async fn watch(&self) -> Infallible {
        let mut log = Log::default();
        loop {
            match log.news(self.hosting.status(), Instant::now()) {
                // (Meant to be shared, unlike the code of a world hosted from inside the game.)
                Some(HostStatus::Online) => {
                    let code = self.hosting.code().map(|c| c.to_string());
                    info!(
                        "friends can join with the code {}",
                        code.unwrap_or_default()
                    );
                }
                Some(HostStatus::Retrying(why)) => {
                    warn!("nobody new can join by code at the moment, trying again: {why}");
                }
                Some(HostStatus::Failed(why)) => {
                    error!("joining by code is off until the next start: {why}");
                }
                Some(HostStatus::Starting) | None => {}
            }
            tokio::time::sleep(LOOK).await;
        }
    }
}

/// What the log has said last.
#[derive(Default)]
struct Log {
    said: Option<HostStatus>,
    trouble: Option<Instant>,
}

impl Log {
    /// `status`, if it is worth a line: another kind than the last one said, and trouble not again
    /// and again.
    fn news(&mut self, status: HostStatus, now: Instant) -> Option<HostStatus> {
        let kind = std::mem::discriminant(&status);
        if status == HostStatus::Starting
            || self.said.as_ref().map(std::mem::discriminant) == Some(kind)
        {
            return None;
        }
        if matches!(status, HostStatus::Retrying(_)) {
            if self.trouble.is_some_and(|t| now < t + SELDOM) {
                return None;
            }
            self.trouble = Some(now);
        }
        self.said = Some(status.clone());
        Some(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_says_each_change_once_and_a_bad_line_seldom() {
        use HostStatus::*;
        let (mut log, start) = (Log::default(), Instant::now());
        let away = || Retrying(Error::ServerUnreachable);
        let mut said = |secs, status: HostStatus| {
            let now = start + Duration::from_secs(secs);
            log.news(status.clone(), now) == Some(status)
        };
        assert!(!said(0, Starting));
        assert!(said(1, away()));
        assert!(!said(2, away()));
        assert!(!said(3, Retrying(Error::ServerFull)));
        assert!(said(4, Online));
        // Comes and goes: neither is said, until it stays away.
        assert!(!said(5, away()));
        assert!(!said(6, Online));
        assert!(!said(7, away()));
        assert!(said(61, away()));
        assert!(said(62, Online));
        assert!(!said(63, Online));
        assert!(said(64, Failed(Error::ServerNotTrusted)));
        assert!(!said(65, Failed(Error::ServerNotTrusted)));
    }
}
