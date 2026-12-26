//! The guests of a world hosted from inside the game: who is in, how many may be, and whom the
//! host has removed. Whoever runs the server in the same process has it in hand by a [`Control`];
//! no message from the net reaches it.

use std::collections::{HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_protocol::{PlayerId, PublicId, RejectReason, ServerMsg};
use tracing::info;

use crate::hub::DoorKind;
use crate::outbox::Outbox;
use crate::zones::{Trip, Trips};

/// Somebody who came in by an entrance for guests (`Entrance::guests`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guest {
    pub id: PlayerId,
    /// Who they are on every visit (`PublicId::NONE`: nobody in particular).
    pub who: PublicId,
    pub name: String,
    /// The other end of their connection, as the entrance saw it.
    pub from: SocketAddr,
    pub since: Instant,
}

/// What [`Control::ban`] did.
#[derive(Debug, Default)]
pub struct Banned {
    /// They had a key, which is refused now. Without one they can come back as they are.
    pub key: bool,
    /// Who was in, and isn't any more.
    pub out: Vec<Guest>,
}

/// So many visits are remembered, for [`Control::ban`].
const VISITS: usize = 10_000;

struct Seat {
    guest: Guest,
    /// Hash of their key (`None`: joined without one).
    key: Option<[u8; 32]>,
    outbox: Arc<Outbox>,
}

#[derive(Default)]
struct Inner {
    /// In the order they came.
    seats: Vec<Seat>,
    /// `None`: any number.
    max: Option<usize>,
    /// Hashes of the keys of removed players.
    removed: HashSet<[u8; 32]>,
    /// The keys (hashes) of those who came last: also of who has left, or come back since.
    came: VecDeque<(PlayerId, [u8; 32])>,
    dev: DevTools,
}

/// Who may use the developer tools (docs/DEVTOOLS.md), all of them, in the worlds of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DevTools {
    #[default]
    Off,
    /// Only whoever comes from the game the server runs in ([`Entrance::own`](crate::Entrance::own)).
    HostOnly,
    Everyone,
}

type OnDevTools = Arc<dyn Fn(&Control) + Send + Sync>;

impl Inner {
    /// Tells who sits there why, and closes their connection.
    fn throw_out(&mut self, n: usize) -> Guest {
        let seat = self.seats.remove(n);
        self.removed.extend(seat.key);
        if let Some(b) = crate::encode_server(&ServerMsg::Rejected(RejectReason::Removed)) {
            seat.outbox.push_reliable(b.into());
        }
        seat.outbox.close();
        info!(player = seat.guest.id.0, "removed by the host");
        seat.guest
    }

    fn refusal(&self, key: Option<&[u8; 32]>) -> Option<RejectReason> {
        if key.is_some_and(|k| self.removed.contains(k)) {
            return Some(RejectReason::Removed);
        }
        let back = key.is_some() && self.seats.iter().any(|s| s.key.as_ref() == key);
        let full = self.max.is_some_and(|max| self.seats.len() >= max);
        (full && !back).then_some(RejectReason::ServerFull)
    }
}

/// The host's hand on a running server (`Serving::control`). Clones are the same one. Make a new
/// one for every server.
#[derive(Clone, Default)]
pub struct Control {
    inner: Arc<Mutex<Inner>>,
    /// Tells the players when that changes.
    on_dev: Arc<Mutex<Option<OnDevTools>>>,
    trips: Arc<Trips>,
}

impl Control {
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        f(&mut self.inner.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Who is in, in the order they came.
    pub fn guests(&self) -> Vec<Guest> {
        self.with(|i| i.seats.iter().map(|s| s.guest.clone()).collect())
    }

    /// Tells a guest that they were removed, closes their connection and refuses their key until the
    /// server ends. `false`: no such guest. (Somebody without a key, or with a new one, can come
    /// back: only a new join code keeps them out.)
    pub fn remove(&self, id: PlayerId) -> bool {
        self.with(|i| {
            let Some(n) = i.seats.iter().position(|s| s.guest.id == id) else {
                return false;
            };
            i.throw_out(n);
            true
        })
    }

    /// [`Self::remove`] for whoever came as `id`, also if they have left or come back since: their
    /// key is refused from now on, and whoever is in with it is removed.
    pub fn ban(&self, id: PlayerId) -> Banned {
        self.with(|i| {
            let key = i.came.iter().rev().find(|c| c.0 == id).map(|c| c.1);
            i.removed.extend(key);
            let theirs = |s: &Seat| s.guest.id == id || (key.is_some() && s.key == key);
            let mut out = Vec::new();
            while let Some(n) = i.seats.iter().position(theirs) {
                out.push(i.throw_out(n));
            }
            Banned {
                key: key.is_some(),
                out,
            }
        })
    }

    /// Guests at once (any number until this is called). Each key counts once, everybody without
    /// one for themselves. Whoever is in stays, also when it gets less.
    pub fn set_seats(&self, n: usize) {
        self.with(|i| i.max = Some(n));
    }

    /// Who may use the developer tools: at first nobody. May change at any time; whom it concerns is told
    /// at once.
    pub fn set_dev_tools(&self, who: DevTools) {
        if self.with(|i| std::mem::replace(&mut i.dev, who)) == who {
            return;
        }
        info!(?who, "developer tools");
        let tell = {
            let hook = self.on_dev.lock().unwrap_or_else(|e| e.into_inner());
            hook.clone()
        };
        if let Some(tell) = tell {
            tell(self);
        }
    }

    pub fn dev_tools(&self) -> DevTools {
        self.with(|i| i.dev)
    }

    pub(crate) fn may_use_dev(&self, door: DoorKind) -> bool {
        match self.dev_tools() {
            DevTools::Off => false,
            DevTools::HostOnly => door == DoorKind::Own,
            DevTools::Everyone => true,
        }
    }

    /// `tell` is called whenever [`Self::set_dev_tools`] changed something.
    pub(crate) fn on_dev_tools(&self, tell: impl Fn(&Control) + Send + Sync + 'static) {
        *self.on_dev.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(tell));
    }

    /// For tests: breaks zone `zone` (of every world). Whoever runs the server does this, in its process; no
    /// message leads here.
    #[doc(hidden)]
    pub fn trip_zone(&self, zone: &str, trip: Trip) {
        self.trips.set(zone, trip, Duration::ZERO);
    }

    /// The same for a server in a process of its own: `flags` may hold `--trip=<zone>:<secs>:<panics>`. The
    /// zone (or the first whose name begins so, with a `*`) panics that often once it has run for so long.
    #[doc(hidden)]
    pub fn trip_by_flags(&self, flags: &str) {
        let asked = flags.split_whitespace();
        for t in asked.filter_map(|f| f.strip_prefix("--trip=")) {
            let parts: Vec<&str> = t.split(':').collect();
            if let [zone, secs, panics] = parts[..]
                && let (Ok(secs), Ok(panics)) = (secs.parse(), panics.parse())
            {
                let after = Duration::from_secs(secs);
                self.trips.set(zone, Trip::Panic(panics), after);
            }
        }
    }

    pub(crate) fn trips(&self) -> Arc<Trips> {
        self.trips.clone()
    }

    /// Why a guest with this key can't come in right now.
    pub(crate) fn refusal(&self, key: Option<&[u8; 32]>) -> Option<RejectReason> {
        self.with(|i| i.refusal(key))
    }

    /// Gives a guest a place, or says why not. Their older connections are closed; which those were
    /// is returned. (Looks and takes in one step: two who come at once don't get the same place.)
    pub(crate) fn sit(
        &self,
        guest: Guest,
        key: Option<[u8; 32]>,
        outbox: Arc<Outbox>,
    ) -> Result<Vec<PlayerId>, RejectReason> {
        self.with(|i| {
            if let Some(why) = i.refusal(key.as_ref()) {
                return Err(why);
            }
            let mut old = Vec::new();
            i.seats.retain(|s| {
                let same = key.is_some() && s.key == key;
                if same {
                    s.outbox.close();
                    old.push(s.guest.id);
                }
                !same
            });
            if let Some(key) = key {
                i.came.push_back((guest.id, key));
                if i.came.len() > VISITS {
                    i.came.pop_front();
                }
            }
            i.seats.push(Seat { guest, key, outbox });
            Ok(old)
        })
    }

    /// A player has left (a guest or not).
    pub(crate) fn left(&self, id: PlayerId) {
        self.with(|i| i.seats.retain(|s| s.guest.id != id));
    }

    /// The server has ended.
    pub(crate) fn ended(&self) {
        self.with(|i| {
            i.seats.clear();
            i.removed.clear();
            i.came.clear();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sit(c: &Control, id: u32, key: Option<u8>) -> Result<Vec<PlayerId>, RejectReason> {
        let guest = Guest {
            id: PlayerId(id),
            who: PublicId::NONE,
            name: "P".into(),
            from: ([127, 0, 0, 1], 5).into(),
            since: Instant::now(),
        };
        c.sit(guest, key.map(|k| [k; 32]), Arc::default())
    }

    #[test]
    fn a_key_has_one_seat_and_gets_it_back() {
        let c = Control::default();
        c.set_seats(2);
        assert_eq!(sit(&c, 1, Some(1)), Ok(vec![]));
        assert_eq!(sit(&c, 2, None), Ok(vec![]));
        assert_eq!(sit(&c, 3, None), Err(RejectReason::ServerFull));
        assert_eq!(sit(&c, 3, Some(3)), Err(RejectReason::ServerFull));
        assert_eq!(sit(&c, 4, Some(1)), Ok(vec![PlayerId(1)]));
        // The older connection ends a little later: the seat is the new one's.
        c.left(PlayerId(1));
        assert_eq!(c.guests().len(), 2);
        // Fewer seats throw nobody out, and who drops out still gets back in.
        c.set_seats(1);
        assert_eq!(sit(&c, 5, Some(1)), Ok(vec![PlayerId(4)]));
        c.left(PlayerId(2));
        assert_eq!(sit(&c, 6, None), Err(RejectReason::ServerFull));
    }

    #[test]
    fn a_removed_key_stays_out_until_the_end() {
        let c = Control::default();
        sit(&c, 1, Some(1)).unwrap();
        assert!(c.remove(PlayerId(1)) && !c.remove(PlayerId(1)));
        assert!(c.guests().is_empty());
        assert_eq!(sit(&c, 2, Some(1)), Err(RejectReason::Removed));
        assert_eq!(c.refusal(Some(&[1; 32])), Some(RejectReason::Removed));
        c.ended();
        assert_eq!(c.refusal(Some(&[1; 32])), None);
    }

    #[test]
    fn a_ban_finds_who_has_come_back_or_left() {
        let c = Control::default();
        for (id, key) in [(1, Some(1)), (2, Some(2)), (3, Some(1)), (4, None)] {
            sit(&c, id, key).unwrap();
        }
        // Back since, as somebody else to look at.
        let one = c.ban(PlayerId(1));
        assert!(one.key);
        let out = one.out;
        assert_eq!(out.iter().map(|g| g.id.0).collect::<Vec<_>>(), [3]);
        assert_eq!(sit(&c, 5, Some(1)), Err(RejectReason::Removed));
        // Gone at that moment.
        c.left(PlayerId(2));
        let two = c.ban(PlayerId(2));
        assert!(two.key && two.out.is_empty());
        assert_eq!(sit(&c, 6, Some(2)), Err(RejectReason::Removed));
        // Without a key there is only the connection.
        let four = c.ban(PlayerId(4));
        assert!(!four.key && four.out.len() == 1);
        for id in [4, 9] {
            let nobody = c.ban(PlayerId(id));
            assert!(!nobody.key && nobody.out.is_empty());
        }
        assert!(sit(&c, 7, Some(3)).is_ok());
    }
}
