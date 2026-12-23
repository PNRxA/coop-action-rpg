//! Per-connection outgoing queue with two delivery classes.
//!
//! - Reliable frames are queued in order and never dropped (a client that falls too far behind
//!   is disconnected instead). Each remembers whose doing it is: if somebody floods a
//!   recipient, they go, not the recipient ([`Outbox::push_from`]). Lists that are always sent
//!   whole ([`View`]) replace an older one that is still waiting.
//! - State frames are keyed (per source player, plus one slot for entity snapshots) and
//!   latest-wins: a newer snapshot replaces an undelivered older one, so slow clients skip
//!   stale positions rather than building up latency.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use coop_protocol::{Place, PlayerId};
use tokio::sync::{Notify, Semaphore};
use tokio_tungstenite::tungstenite::Bytes;

/// Reliable backlog after which a client is considered dead and kicked: what a zone full of
/// fighting players makes in the minute after which a silent one is given up anyway.
const MAX_RELIABLE_BACKLOG: usize = 32 * 1024;
/// Same, in bytes (a slow reader of big messages is cut off before it costs much memory).
const MAX_RELIABLE_BYTES: usize = 8 * 1024 * 1024;

/// Messages and bytes a second from one player, on average since the recipient last took
/// something, above which a full queue is that player's doing and not the recipient's. An
/// honest one stays well below (`limits.rs`), so whoever only has a slow or dead line never
/// costs a friend the connection. For worlds of `limits::CROWD` players; more in larger ones.
const FLOOD_MESSAGES: f64 = 1000.0;
const FLOOD_BYTES: f64 = 64.0 * 1024.0;

/// Something sent whole each time: only the newest counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum View {
    Shelf(Place),
    Market,
    ChestLog,
    WorldPage,
}

struct Frame {
    bytes: Bytes,
    from: Option<PlayerId>,
    view: Option<View>,
}

#[derive(Default)]
struct Inner {
    reliable: VecDeque<Frame>,
    reliable_bytes: usize,
    /// When the recipient last took something: how long `reliable` has been filling.
    since: Option<Instant>,
    player_states: BTreeMap<PlayerId, Bytes>,
    entity_states: Option<Bytes>,
    closed: bool,
}

impl Inner {
    fn is_full(&self) -> bool {
        self.reliable.len() > MAX_RELIABLE_BACKLOG || self.reliable_bytes > MAX_RELIABLE_BYTES
    }

    /// Whose frames came faster than any honest player's, in a world of `players`.
    fn flooders(&self, players: usize, now: Instant) -> Vec<PlayerId> {
        let mut by: HashMap<PlayerId, (usize, usize)> = HashMap::new();
        for f in &self.reliable {
            if let Some(from) = f.from {
                let (n, bytes) = by.entry(from).or_default();
                *n += 1;
                *bytes += f.bytes.len();
            }
        }
        let filling = self.since.map_or(Duration::ZERO, |t| now - t);
        let secs = filling.as_secs_f64().max(1.0) * crate::limits::crowds(players) as f64;
        by.into_iter()
            .filter(|(_, (n, bytes))| {
                *n as f64 > FLOOD_MESSAGES * secs || *bytes as f64 > FLOOD_BYTES * secs
            })
            .map(|(id, _)| id)
            .collect()
    }

    fn push(&mut self, f: Frame) {
        self.since.get_or_insert_with(Instant::now);
        self.reliable_bytes += f.bytes.len();
        self.reliable.push_back(f);
    }
}

pub(crate) struct Outbox {
    inner: Mutex<Inner>,
    notify: Notify,
    /// Closed with the outbox ([`Self::closed`]).
    open: Semaphore,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            inner: Mutex::default(),
            notify: Notify::new(),
            open: Semaphore::new(0),
        }
    }
}

impl Outbox {
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Queues what the server itself has to say.
    pub fn push_reliable(&self, bytes: Bytes) {
        self.push(None, None, bytes, 1, Instant::now());
    }

    /// Queues a list that is always sent whole, in place of an older one still waiting.
    pub fn push_view(&self, view: View, bytes: Bytes) {
        self.push(None, Some(view), bytes, 1, Instant::now());
    }

    /// Queues something `from` caused, in a world of `players`. Returns who has to go because
    /// they flooded this recipient (nobody, normally); their frames are dropped.
    #[must_use]
    pub fn push_from(&self, from: PlayerId, players: usize, bytes: Bytes) -> Vec<PlayerId> {
        self.push(Some(from), None, bytes, players, Instant::now())
    }

    fn push(
        &self,
        from: Option<PlayerId>,
        view: Option<View>,
        bytes: Bytes,
        players: usize,
        now: Instant,
    ) -> Vec<PlayerId> {
        let (overflow, flooders) = self.with(|i| {
            if i.closed {
                return (false, Vec::new());
            }
            if view.is_some()
                && let Some(n) = i.reliable.iter().position(|f| f.view == view)
                && let Some(old) = i.reliable.remove(n)
            {
                i.reliable_bytes -= old.bytes.len();
            }
            i.push(Frame { bytes, from, view });
            if !i.is_full() {
                return (false, Vec::new());
            }
            let flooders = i.flooders(players, now);
            if !flooders.is_empty() {
                i.reliable
                    .retain(|f| f.from.is_none_or(|p| !flooders.contains(&p)));
                i.reliable_bytes = i.reliable.iter().map(|f| f.bytes.len()).sum();
            }
            i.closed = i.is_full();
            (i.closed, flooders)
        });
        if overflow {
            tracing::warn!("client reliable backlog overflow; disconnecting");
            self.open.close();
        }
        self.notify.notify_one();
        flooders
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
        self.open.close();
        self.notify.notify_one();
    }

    pub fn is_closed(&self) -> bool {
        self.with(|i| i.closed)
    }

    /// Resolves once the outbox is closed.
    pub async fn closed(&self) {
        // (No permit is ever given: this ends only by the closing.)
        self.open.acquire().await.ok();
    }

    /// Waits until something is queued (or the outbox closes), then moves everything pending into
    /// `out`: reliable frames first, then entity snapshot, then player snapshots. Two or more
    /// snapshots go out as one `ServerMsg::Bundle` frame (protocol v13).
    /// Returns `false` once the outbox is closed and fully drained.
    pub async fn drain_into(&self, out: &mut Vec<Bytes>) -> bool {
        loop {
            let (open, got) = self.with(|i| {
                out.extend(i.reliable.drain(..).map(|f| f.bytes));
                i.since = None;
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

    fn count(ob: &Outbox, from: Option<PlayerId>) -> usize {
        ob.with(|i| i.reliable.iter().filter(|f| f.from == from).count())
    }

    /// Fills `ob` for `secs` seconds with `per_sec` messages of `size` bytes from each of `who`.
    /// Returns who had to go.
    fn fill(ob: &Outbox, who: &[u32], per_sec: usize, size: usize, secs: u64) -> Vec<PlayerId> {
        let start = Instant::now();
        let bytes = Bytes::from(vec![0; size]);
        let mut gone = Vec::new();
        for s in 0..secs {
            for _ in 0..per_sec {
                for w in who.iter().map(|w| PlayerId(*w)) {
                    if !gone.contains(&w) {
                        let now = start + Duration::from_secs(s);
                        gone.extend(ob.push(Some(w), None, bytes.clone(), 8, now));
                    }
                }
            }
        }
        gone
    }

    #[test]
    fn a_flooder_goes_and_not_whom_it_floods() {
        // Few large messages, many small ones, and several who share the work.
        for (who, per_sec, size) in [
            (&[7][..], 200, 8000),
            (&[7], 5000, 10),
            (&[7, 8, 9], 80, 8000),
        ] {
            let ob = Outbox::default();
            assert_eq!(fill(&ob, &[1], 5, 40, 1), []);
            ob.push_reliable(Bytes::from_static(b"mine"));
            let mut gone = fill(&ob, who, per_sec, size, 60);
            gone.sort();
            assert_eq!(gone.iter().map(|p| p.0).collect::<Vec<_>>(), who);
            assert!(!ob.is_closed());
            assert_eq!(count(&ob, Some(PlayerId(1))), 5, "a friend's words stay");
            assert_eq!(count(&ob, None), 1);
            assert_eq!(count(&ob, Some(PlayerId(7))), 0);
        }
    }

    /// The other side of it: somebody whose line is dead while friends fight on (one of them
    /// makes nearly all of the queue) costs nobody else the connection.
    #[test]
    fn a_dead_line_is_its_owners_trouble() {
        let ob = Outbox::default();
        assert_eq!(fill(&ob, &[1], 500, 40, 60), [], "a minute is borne");
        assert!(!ob.is_closed());
        let ob = Outbox::default();
        assert_eq!(fill(&ob, &[1], 500, 40, 100), []);
        assert!(ob.is_closed());
    }

    #[tokio::test]
    async fn only_the_newest_of_a_list_waits() {
        let ob = Outbox::default();
        let shelf = |n: &str| View::Shelf(Place::Shared(n.into()));
        ob.push_view(shelf("a"), Bytes::from_static(b"a1"));
        ob.push_view(shelf("b"), Bytes::from_static(b"b1"));
        ob.push_reliable(Bytes::from_static(b"r"));
        ob.push_view(shelf("a"), Bytes::from_static(b"a2"));
        ob.push_view(View::Market, Bytes::from_static(b"m"));
        let mut out = Vec::new();
        assert!(ob.drain_into(&mut out).await);
        assert_eq!(out, ["b1", "r", "a2", "m"]);
        // A slow reader of a busy chest never falls behind.
        for _ in 0..1000 {
            ob.push_view(shelf("a"), Bytes::from(vec![0; 256 * 1024]));
        }
        assert!(!ob.is_closed());
    }

    #[tokio::test]
    async fn closing_is_heard() {
        let ob = std::sync::Arc::new(Outbox::default());
        let waits = tokio::spawn({
            let ob = ob.clone();
            async move { ob.closed().await }
        });
        tokio::task::yield_now().await;
        assert!(!waits.is_finished());
        ob.close();
        waits.await.unwrap();
        ob.closed().await;
    }
}
