//! Per-connection outgoing queue with two delivery classes.
//!
//! - Reliable frames are queued in order and never dropped (a client that falls too far behind
//!   is disconnected instead).
//! - State frames are keyed (per source player, plus one slot for entity snapshots) and
//!   latest-wins: a newer snapshot replaces an undelivered older one, so slow clients skip
//!   stale positions rather than building up latency.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use coop_protocol::PlayerId;
use tokio::sync::Notify;
use tokio_tungstenite::tungstenite::Bytes;

/// Reliable backlog after which a client is considered dead and kicked.
const MAX_RELIABLE_BACKLOG: usize = 8192;
/// Same, in bytes (a slow reader of big messages is cut off before it costs much memory).
const MAX_RELIABLE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Default)]
struct Inner {
    reliable: VecDeque<Bytes>,
    reliable_bytes: usize,
    player_states: BTreeMap<PlayerId, Bytes>,
    entity_states: Option<Bytes>,
    closed: bool,
}

#[derive(Default)]
pub(crate) struct Outbox {
    inner: Mutex<Inner>,
    notify: Notify,
}

impl Outbox {
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    pub fn push_reliable(&self, bytes: Bytes) {
        let overflow = self.with(|i| {
            if i.closed {
                return false;
            }
            i.reliable_bytes += bytes.len();
            i.reliable.push_back(bytes);
            if i.reliable.len() > MAX_RELIABLE_BACKLOG || i.reliable_bytes > MAX_RELIABLE_BYTES {
                i.closed = true;
                true
            } else {
                false
            }
        });
        if overflow {
            tracing::warn!("client reliable backlog overflow; disconnecting");
        }
        self.notify.notify_one();
    }

    pub fn set_player_state(&self, from: PlayerId, bytes: Bytes) {
        self.with(|i| {
            if !i.closed {
                i.player_states.insert(from, bytes);
            }
        });
        self.notify.notify_one();
    }

    /// Drops any undelivered snapshot from `from` (used when that player leaves, so a stale
    /// state can never arrive after the `PlayerLeft`).
    pub fn forget_player(&self, from: PlayerId) {
        self.with(|i| i.player_states.remove(&from));
    }

    /// Zone change: drops every undelivered snapshot (they belong to the old zone) and queues
    /// `bytes` (the `ZoneWelcome`) in one step, so no old-zone snapshot can follow it.
    pub fn reset_states_then_push(&self, bytes: Bytes) {
        self.with(|i| {
            i.player_states.clear();
            i.entity_states = None;
        });
        self.push_reliable(bytes);
    }

    pub fn set_entity_states(&self, bytes: Bytes) {
        self.with(|i| {
            if !i.closed {
                i.entity_states = Some(bytes);
            }
        });
        self.notify.notify_one();
    }

    pub fn close(&self) {
        self.with(|i| i.closed = true);
        self.notify.notify_one();
    }

    pub fn is_closed(&self) -> bool {
        self.with(|i| i.closed)
    }

    /// Waits until something is queued (or the outbox closes), then moves everything pending into
    /// `out`: reliable frames first, then entity snapshot, then player snapshots. Two or more
    /// snapshots go out as one `ServerMsg::Bundle` frame (protocol v13).
    /// Returns `false` once the outbox is closed and fully drained.
    pub async fn drain_into(&self, out: &mut Vec<Bytes>) -> bool {
        loop {
            let (open, got) = self.with(|i| {
                out.extend(i.reliable.drain(..));
                i.reliable_bytes = 0;
                let mut states: Vec<Bytes> = i.entity_states.take().into_iter().collect();
                states.extend(std::mem::take(&mut i.player_states).into_values());
                out.extend(bundle(states));
                (!i.closed, !out.is_empty())
            });
            if got || !open {
                return open;
            }
            self.notify.notified().await;
        }
    }
}

/// Snapshot frames to send: one as is, several as a single `ServerMsg::Bundle`.
fn bundle(states: Vec<Bytes>) -> Vec<Bytes> {
    if states.len() < 2 || crate::plain_relay() {
        return states;
    }
    let msg = coop_protocol::ServerMsg::Bundle {
        frames: states.iter().map(|b| b.to_vec()).collect(),
    };
    match crate::encode_server(&msg) {
        Some(b) => vec![Bytes::from(b)],
        None => states,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn states_are_latest_wins_and_after_reliable() {
        let ob = Outbox::default();
        ob.set_player_state(PlayerId(1), Bytes::from_static(b"old"));
        ob.push_reliable(Bytes::from_static(b"r1"));
        ob.set_player_state(PlayerId(1), Bytes::from_static(b"new"));
        ob.set_player_state(PlayerId(2), Bytes::from_static(b"p2"));
        ob.push_reliable(Bytes::from_static(b"r2"));
        let mut out = Vec::new();
        assert!(ob.drain_into(&mut out).await);
        assert_eq!(&out[0][..], b"r1");
        assert_eq!(&out[1][..], b"r2");
        assert_eq!(out.len(), 3, "the two snapshots go out as one bundle");
        let coop_protocol::ServerMsg::Bundle { frames } = coop_protocol::decode(&out[2]).unwrap()
        else {
            panic!("expected a bundle");
        };
        assert_eq!(frames, vec![b"new".to_vec(), b"p2".to_vec()]);
    }

    #[tokio::test]
    async fn forget_and_close() {
        let ob = Outbox::default();
        ob.set_player_state(PlayerId(1), Bytes::from_static(b"x"));
        ob.forget_player(PlayerId(1));
        ob.push_reliable(Bytes::from_static(b"bye"));
        ob.close();
        let mut out = Vec::new();
        assert!(!ob.drain_into(&mut out).await);
        assert_eq!(out.len(), 1);
    }
}
