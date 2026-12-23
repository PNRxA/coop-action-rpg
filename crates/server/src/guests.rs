//! The guests of a world hosted from inside the game: who is in, how many may be, and whom the
//! host has removed. Whoever runs the server in the same process has it in hand by a [`Control`];
//! no message from the net reaches it.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use coop_protocol::{PlayerId, PublicId, RejectReason, ServerMsg};
use tracing::info;

use crate::outbox::Outbox;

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
    dev: bool,
}

impl Inner {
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
pub struct Control(Arc<Mutex<Inner>>);

impl Control {
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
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
            let seat = i.seats.remove(n);
            i.removed.extend(seat.key);
            if let Some(b) = crate::encode_server(&ServerMsg::Rejected(RejectReason::Removed)) {
                seat.outbox.push_reliable(b.into());
            }
            seat.outbox.close();
            info!(player = id.0, "removed by the host");
            true
        })
    }

    /// Guests at once (any number until this is called). Each key counts once, everybody without
    /// one for themselves. Whoever is in stays, also when it gets less.
    pub fn set_seats(&self, n: usize) {
        self.with(|i| i.max = Some(n));
    }

    /// Whether developer lines (`GameEvent::Dev`) of guests are passed on; at first they aren't.
    pub fn allow_dev(&self, on: bool) {
        self.with(|i| i.dev = on);
    }

    pub(crate) fn dev_allowed(&self) -> bool {
        self.with(|i| i.dev)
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
}
