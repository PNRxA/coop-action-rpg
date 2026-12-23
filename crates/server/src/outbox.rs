//! Per-connection outgoing queue with two delivery classes.
//!
//! - Reliable frames are queued in order and never dropped (a client that falls too far behind
//!   is disconnected instead). Each remembers whose doing it is ([`Cause`]): if somebody floods
//!   a recipient, they go, not the recipient ([`Outbox::push_from`]). Nobody goes for what
//!   others can make their game send: too many of those are left out for this recipient alone.
//!   Lists that are always sent whole ([`View`]) replace an older one that is still waiting.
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

/// What somebody's frame is, for the question who has to go when a queue is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    /// Their own doing.
    Own,
    /// An answer their game gives by itself (a blow resolved, a knock at the door), or meant for
    /// one player. Whoever asks a thousand times a second would otherwise get them thrown out:
    /// by not reading the answers, or for a third player's slow line.
    Answer,
    /// The party roster, sent because they changed zone. Only the newest counts, but in its
    /// place: whoever hears that they left the zone must know where to.
    Roster,
}

/// Who caused a frame, and whom to spare.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sender {
    pub from: PlayerId,
    pub cause: Cause,
    /// Players in the world.
    pub players: usize,
    /// Who simulates the foes where the recipient is: they have the most to say, and without it
    /// the recipient sees no fight.
    pub authority: Option<PlayerId>,
}

/// Something sent whole each time: only the newest counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum View {
    Shelf(Place),
    Market,
    ChestLog,
    WorldPage,
    /// The roster after somebody came or left the world.
    Party,
}

struct Frame {
    bytes: Bytes,
    from: Option<(PlayerId, Cause)>,
    view: Option<View>,
}

impl Frame {
    fn is_roster(&self) -> bool {
        self.view == Some(View::Party) || matches!(self.from, Some((_, Cause::Roster)))
    }
}

/// Messages and bytes.
#[derive(Debug, Default, Clone, Copy)]
struct Load {
    n: usize,
    bytes: usize,
}

impl Load {
    fn add(&mut self, bytes: usize) {
        self.n += 1;
        self.bytes += bytes;
    }

    /// More than an honest player's in `secs`.
    fn is_flood(self, secs: f64) -> bool {
        self.n as f64 > FLOOD_MESSAGES * secs || self.bytes as f64 > FLOOD_BYTES * secs
    }
}

/// What one player sent since the recipient last took something, whatever became of it.
#[derive(Debug, Default, Clone, Copy)]
struct Sent {
    own: Load,
    answers: Load,
}

#[derive(Default)]
struct Inner {
    reliable: VecDeque<Frame>,
    reliable_bytes: usize,
    /// When the recipient last took something: how long `reliable` has been filling.
    since: Option<Instant>,
    /// Who sent how much in that time.
    sent: HashMap<PlayerId, Sent>,
    /// [`Sender::players`] and [`Sender::authority`], as last heard.
    players: usize,
    authority: Option<PlayerId>,
    player_states: BTreeMap<PlayerId, Bytes>,
    entity_states: Option<Bytes>,
    closed: bool,
}

impl Inner {
    fn is_full(&self) -> bool {
        self.reliable.len() > MAX_RELIABLE_BACKLOG || self.reliable_bytes > MAX_RELIABLE_BYTES
    }

    /// Seconds the queue has been filling, times what a world of so many players allows for.
    fn secs(&self, now: Instant) -> f64 {
        let filling = self
            .since
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        filling.as_secs_f64().max(1.0) * crate::limits::crowds(self.players) as f64
    }

    /// Counts a frame of `bytes`. `false`: one answer too many, to be left out.
    fn count(&mut self, s: &Sender, bytes: usize, now: Instant) -> bool {
        self.since.get_or_insert(now);
        (self.players, self.authority) = (s.players, s.authority);
        let secs = self.secs(now);
        let sent = self.sent.entry(s.from).or_default();
        if s.cause == Cause::Answer {
            sent.answers.add(bytes);
            !sent.answers.is_flood(secs)
        } else {
            sent.own.add(bytes);
            true
        }
    }

    /// Makes room in a full queue. Returns whose own frames came faster than any honest
    /// player's: they have to go.
    fn relieve(&mut self, now: Instant) -> Vec<PlayerId> {
        let secs = self.secs(now);
        let flooders: Vec<PlayerId> = self
            .sent
            .iter()
            .filter(|(_, sent)| sent.own.is_flood(secs))
            .map(|(id, _)| *id)
            .collect();
        self.drop_from(&flooders);
        if !self.is_full() {
            return flooders;
        }
        // Several who each stay below that, but together don't: a slow line can't help it. The
        // largest senders' frames go (they themselves don't: one of them may be a friend), down
        // to half, so that this isn't done again for the next frame. If it isn't more than one
        // honest player might send, the line is dead, and the recipient goes.
        let mut all = Load::default();
        for (_, sent) in self.sent.iter().filter(|(id, _)| !flooders.contains(id)) {
            all.n += sent.own.n + sent.answers.n;
            all.bytes += sent.own.bytes + sent.answers.bytes;
        }
        if all.is_flood(secs) {
            let mut waiting: HashMap<PlayerId, Load> = HashMap::new();
            for f in &self.reliable {
                if let Some((from, _)) = f.from.filter(|(p, _)| Some(*p) != self.authority) {
                    waiting.entry(from).or_default().add(f.bytes.len());
                }
            }
            let share = |l: &Load| {
                l.n as f64 / MAX_RELIABLE_BACKLOG as f64
                    + l.bytes as f64 / MAX_RELIABLE_BYTES as f64
            };
            let mut largest: Vec<(PlayerId, Load)> = waiting.into_iter().collect();
            largest.sort_by(|a, b| share(&b.1).total_cmp(&share(&a.1)));
            let (mut n, mut bytes) = (self.reliable.len(), self.reliable_bytes);
            let mut out = Vec::new();
            for (id, load) in largest {
                if n <= MAX_RELIABLE_BACKLOG / 2 && bytes <= MAX_RELIABLE_BYTES / 2 {
                    break;
                }
                n -= load.n;
                bytes -= load.bytes;
                out.push(id);
            }
            self.drop_from(&out);
        }
        flooders
    }

    /// Drops everything waiting from `who`, but for the newest roster.
    fn drop_from(&mut self, who: &[PlayerId]) {
        if who.is_empty() {
            return;
        }
        let newest = self.reliable.iter().rposition(Frame::is_roster);
        let mut n = 0;
        self.reliable.retain(|f| {
            n += 1;
            Some(n - 1) == newest || f.from.is_none_or(|(p, _)| !who.contains(&p))
        });
        self.reliable_bytes = self.reliable.iter().map(|f| f.bytes.len()).sum();
    }

    fn push(&mut self, f: Frame, now: Instant) {
        self.since.get_or_insert(now);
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
        self.push(None, None, bytes, Instant::now());
    }

    /// Queues a list that is always sent whole, in place of an older one still waiting.
    pub fn push_view(&self, view: View, bytes: Bytes) {
        self.push(None, Some(view), bytes, Instant::now());
    }

    /// Queues something a player caused. Returns who has to go because they flooded this
    /// recipient (nobody, normally); their frames are dropped.
    #[must_use]
    pub fn push_from(&self, sender: Sender, bytes: Bytes) -> Vec<PlayerId> {
        self.push(Some(sender), None, bytes, Instant::now())
    }

    fn push(
        &self,
        sender: Option<Sender>,
        view: Option<View>,
        bytes: Bytes,
        now: Instant,
    ) -> Vec<PlayerId> {
        let (overflow, flooders) = self.with(|i| {
            if i.closed || sender.is_some_and(|s| !i.count(&s, bytes.len(), now)) {
                return (false, Vec::new());
            }
            if view.is_some()
                && let Some(n) = i.reliable.iter().position(|f| f.view == view)
                && let Some(old) = i.reliable.remove(n)
            {
                i.reliable_bytes -= old.bytes.len();
            }
            let from = sender.map(|s| (s.from, s.cause));
            i.push(Frame { bytes, from, view }, now);
            if !i.is_full() {
                return (false, Vec::new());
            }
            let flooders = i.relieve(now);
            // (Of a frame of the server's own nobody hears who has to go: it is said again when
            // they next fill the queue.)
            if sender.is_some() {
                i.sent.retain(|id, _| !flooders.contains(id));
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
                i.sent.clear();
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
        ob.with(|i| {
            let of = |f: &&Frame| f.from.map(|(p, _)| p) == from;
            i.reliable.iter().filter(of).count()
        })
    }

    fn by(from: PlayerId, cause: Cause, players: usize) -> Sender {
        Sender {
            from,
            cause,
            players,
            authority: Some(AUTHORITY),
        }
    }

    const AUTHORITY: PlayerId = PlayerId(1);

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
                        gone.extend(ob.push(Some(by(w, Cause::Own, 8)), None, bytes.clone(), now));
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

    /// Somebody sends at an even pace: so many messages a second of so many bytes.
    #[derive(Clone, Copy)]
    struct Talks {
        who: u32,
        cause: Cause,
        per_sec: usize,
        size: usize,
    }

    const fn talks(who: u32, cause: Cause, per_sec: usize, size: usize) -> Talks {
        Talks {
            who,
            cause,
            per_sec,
            size,
        }
    }

    /// `secs` seconds in a world of `players`, whose recipient has a line of `line` bytes a
    /// second. Returns who had to go, and how many frames of each arrived.
    fn play(
        ob: &Outbox,
        all: &[Talks],
        players: usize,
        line: f64,
        secs: u32,
    ) -> (Vec<u32>, HashMap<Option<u32>, usize>) {
        let start = Instant::now();
        let (mut gone, mut got) = (Vec::new(), HashMap::new());
        // Bytes the line still has to take before the writer comes back for more.
        let mut busy = 0.0;
        for step in 0..secs * 100 {
            let now = start + Duration::from_millis(10) * step;
            for t in all {
                let sent = |step: u32| step as usize * t.per_sec / 100;
                for _ in sent(step)..sent(step + 1) {
                    if !gone.contains(&t.who) {
                        let bytes = Bytes::from(vec![0; t.size]);
                        let sender = by(PlayerId(t.who), t.cause, players);
                        let out = ob.push(Some(sender), None, bytes, now);
                        gone.extend(out.iter().map(|p| p.0));
                    }
                }
            }
            busy -= line / 100.0;
            if busy <= 0.0 && line > 0.0 {
                ob.with(|i| {
                    for f in i.reliable.drain(..) {
                        busy += f.bytes.len() as f64;
                        *got.entry(f.from.map(|(p, _)| p.0)).or_default() += 1;
                    }
                    i.reliable_bytes = 0;
                    i.since = None;
                    i.sent.clear();
                });
                busy = f64::max(busy, 0.0);
            }
        }
        (gone, got)
    }

    /// Who doesn't read (or has a slow line) gets answers to thousands of questions: whoever
    /// gave them stays. Whoever asked goes, if the questions went to a third player too.
    #[test]
    fn nobody_goes_for_their_answers() {
        use Cause::{Answer, Own};
        // Blows resolved for somebody who doesn't read, and layouts of 8 KB for knocks.
        for answers in [talks(1, Answer, 4500, 60), talks(2, Answer, 400, 8000)] {
            let ob = Outbox::default();
            let (gone, _) = play(&ob, &[answers], 3, 0.0, 120);
            assert_eq!(gone, [0; 0]);
        }
        // A third friend with a slow line, in the same zone, who hears both.
        let all = [talks(1, Answer, 4500, 60), talks(7, Own, 4500, 45)];
        for line in [0.0, 125_000.0] {
            let ob = Outbox::default();
            let (gone, _) = play(&ob, &all, 3, line, 30);
            assert!(!gone.contains(&1), "{gone:?}");
            assert!(!ob.is_closed());
        }
        // A line that takes less than the answers alone isn't behind by more than the rate.
        let ob = Outbox::default();
        let flood = [talks(7, Answer, 4500, 60), talks(3, Own, 5, 60)];
        let (gone, got) = play(&ob, &flood, 3, 125_000.0, 60);
        assert_eq!(gone, [0; 0]);
        assert!(got[&Some(3)] > 250, "{got:?}");
        ob.with(|i| assert!(i.reliable_bytes < 512 * 1024, "{}", i.reliable_bytes));
    }

    /// What friends see of all this: nothing. A hundred in one zone, its authority answering
    /// every blow, for a fast line, one of 1 Mbit/s, and a dead one.
    #[test]
    fn a_hundred_friends_lose_nothing() {
        let mut all = vec![
            talks(1, Cause::Answer, 600, 60),
            talks(1, Cause::Own, 60, 45),
        ];
        // (Swings, blows, shots.)
        all.extend((2..100).map(|n| talks(n, Cause::Own, 9, 45)));
        for line in [10e6, 125_000.0] {
            let ob = Outbox::default();
            let (gone, got) = play(&ob, &all, 100, line, 60);
            assert_eq!(gone, [0; 0]);
            assert!(!ob.is_closed());
            let waiting = ob.with(|i| i.reliable.len());
            let said: usize = all.iter().map(|t| t.per_sec * 60).sum();
            assert_eq!(got.values().sum::<usize>() + waiting, said, "{line}");
        }
        let ob = Outbox::default();
        let (gone, _) = play(&ob, &all, 100, 0.0, 15);
        assert!(gone.is_empty() && !ob.is_closed(), "a while is borne");
        let ob = Outbox::default();
        let (gone, _) = play(&ob, &all, 100, 0.0, 60);
        assert!(gone.is_empty() && ob.is_closed(), "then it is given up");
    }

    /// Many connections of one visitor, each below the rate: the slow line they fill keeps
    /// what the friends and the authority say, and nobody is blamed.
    #[test]
    fn many_small_floods_cost_nobody_the_connection() {
        let evil = (10..43).map(|n| talks(n, Cause::Own, 14, 8000));
        let friends = [
            talks(1, Cause::Own, 60, 45),
            talks(2, Cause::Own, 10, 45),
            talks(3, Cause::Answer, 10, 60),
        ];
        let all: Vec<Talks> = evil.chain(friends).collect();
        let ob = Outbox::default();
        let (gone, got) = play(&ob, &all, 37, 2_500_000.0, 60);
        assert_eq!(gone, [0; 0]);
        assert!(!ob.is_closed());
        for t in friends {
            let waiting = count(&ob, Some(PlayerId(t.who)));
            assert_eq!(got[&Some(t.who)] + waiting, t.per_sec * 60, "{}", t.who);
        }
        // The same if it is the server's own word that is one too many.
        let ob = Outbox::default();
        let now = Instant::now();
        while !ob.with(|i| i.reliable_bytes + 8000 > MAX_RELIABLE_BYTES) {
            for t in &all {
                let sender = by(PlayerId(t.who), t.cause, 37);
                let bytes = Bytes::from(vec![0; t.size]);
                if ob.with(|i| i.reliable_bytes + t.size <= MAX_RELIABLE_BYTES) {
                    assert_eq!(ob.push(Some(sender), None, bytes, now), []);
                }
            }
        }
        ob.push_reliable(Bytes::from(vec![0; 8000]));
        assert!(!ob.is_closed());
        assert!(count(&ob, None) == 1 && count(&ob, Some(AUTHORITY)) > 10);
    }

    /// Of the rosters somebody caused who has to go, or whose frames are left out, the newest
    /// stays: nobody may be shown in a zone they left.
    #[test]
    fn the_newest_roster_stays() {
        let ob = Outbox::default();
        let now = Instant::now();
        let mut n = 0u32;
        while ob
            .push(
                Some(by(PlayerId(7), Cause::Roster, 8)),
                None,
                Bytes::from([&n.to_le_bytes()[..], &[0; 9000]].concat()),
                now,
            )
            .is_empty()
        {
            n += 1;
        }
        assert!(!ob.is_closed());
        ob.with(|i| {
            assert_eq!(i.reliable.len(), 1);
            assert_eq!(i.reliable[0].bytes[..4], n.to_le_bytes());
        });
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
