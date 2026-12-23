//! What one visitor may cost the others: rates and sizes, all far above what the game sends
//! (the test at the end does the sums) and all settable by the host. Whoever goes over a rate is
//! read more slowly, never thrown out for it.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use coop_protocol::GameEvent;

/// Server limits (`serve_with`); `Limits::default()` is what `serve` uses. A rate of 0 means
/// no limit.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Open connections at once (WebSocket and plain HTTP); further ones are closed at once.
    pub max_connections: usize,
    /// Messages that must arrive (events and requests: everything but snapshots) one connection
    /// may send per second, and their bytes. For worlds of up to [`CROWD`] players; more in larger
    /// ones, since whoever simulates the foes answers everybody's blows.
    pub events_per_sec: u32,
    pub event_bytes_per_sec: u32,
    /// The same for snapshots (its own state, the foes).
    pub states_per_sec: u32,
    pub state_bytes_per_sec: u32,
    /// Worlds made within an hour, by everybody and from one public address. As many may come at
    /// once.
    pub new_worlds_per_hour: u32,
    pub new_worlds_per_address: u32,
    /// A player of whom nothing at all has been heard for this long is gone (zero: never).
    pub silence: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_connections: 1024,
            events_per_sec: 5000,
            event_bytes_per_sec: 256 * 1024,
            states_per_sec: 500,
            state_bytes_per_sec: 1024 * 1024,
            new_worlds_per_hour: 360,
            new_worlds_per_address: 20,
            silence: Duration::from_secs(60),
        }
    }
}

/// Players in a world the rates of one connection are meant for.
pub const CROWD: usize = 32;

/// How many times the rates count in a world of `players`.
pub fn crowds(players: usize) -> usize {
    players.div_ceil(CROWD).max(1)
}

/// Longest event passed on. Only these carry more than a line or two: offers of a trade
/// (8 items of 1 KB at most), a lodging (about 8 KB), a tune (under 2 KB).
pub fn max_event_bytes(event: &GameEvent) -> usize {
    match event {
        GameEvent::Trade { .. } | GameEvent::Lodging { .. } | GameEvent::Music { .. } => 64 * 1024,
        _ => 8 * 1024,
    }
}

/// So much at once, then so much a second. It may go into debt, which is waited for.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    left: f64,
    at: Instant,
}

impl Bucket {
    fn new(full: f64, now: Instant) -> Self {
        Self {
            left: full,
            at: now,
        }
    }

    fn fill(&mut self, full: f64, per_sec: f64, now: Instant) {
        let secs = now.saturating_duration_since(self.at).as_secs_f64();
        self.left = (self.left + secs * per_sec).min(full);
        self.at = now;
    }

    /// Takes `n`; how long until the debt this makes is paid.
    fn take(&mut self, n: f64, full: f64, per_sec: f64, now: Instant) -> Duration {
        self.fill(full, per_sec, now);
        self.left -= n;
        Duration::try_from_secs_f64((-self.left / per_sec).max(0.0)).unwrap_or(Duration::ZERO)
    }
}

/// What a message counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    State,
    Event,
    /// A change of zone: a few bytes that make the server write to everybody in the world.
    Zone,
}

/// Events a change of zone counts as (25 changes a second by default; nobody walks that fast).
const ZONE_EVENTS: f64 = 200.0;
/// Seconds' worth of a rate that may come at once: the requests repeated after a join
/// (16 at most, of 16 KB at the very most) and the lodging go through without a wait.
const AT_ONCE: f64 = 4.0;

/// How fast one connection is read.
pub struct Pace {
    /// Messages and bytes, of events and of states: rate and bucket.
    rates: [(f64, Bucket); 4],
}

impl Pace {
    pub fn new(l: &Limits, now: Instant) -> Self {
        let rate = |r: u32| (f64::from(r), Bucket::new(f64::from(r) * AT_ONCE, now));
        Self {
            rates: [
                rate(l.events_per_sec),
                rate(l.event_bytes_per_sec),
                rate(l.states_per_sec),
                rate(l.state_bytes_per_sec),
            ],
        }
    }

    /// A message has come. How long to wait before the next one is read.
    pub fn take(&mut self, what: Load, bytes: usize, players: usize, now: Instant) -> Duration {
        let (first, n) = match what {
            Load::Event => (0, 1.0),
            Load::Zone => (0, ZONE_EVENTS),
            Load::State => (2, 1.0),
        };
        let times = crowds(players) as f64;
        let mut wait = Duration::ZERO;
        for ((rate, bucket), n) in self.rates[first..].iter_mut().zip([n, bytes as f64]) {
            if *rate > 0.0 {
                let rate = *rate * times;
                wait = wait.max(bucket.take(n, rate * AT_ONCE, rate, now));
            }
        }
        wait
    }
}

/// How many worlds are made.
pub struct NewWorlds {
    per_hour: f64,
    per_address: f64,
    all: Bucket,
    by_address: HashMap<IpAddr, Bucket>,
}

/// Addresses remembered before those that have waited long enough are forgotten.
const ADDRESSES: usize = 4096;

impl NewWorlds {
    pub fn new(l: &Limits, now: Instant) -> Self {
        let per_hour = f64::from(l.new_worlds_per_hour);
        Self {
            per_hour,
            per_address: f64::from(l.new_worlds_per_address),
            all: Bucket::new(per_hour, now),
            by_address: HashMap::new(),
        }
    }

    /// Whether another may be made, by somebody at `from` ([`counted_address`]). Counts it.
    pub fn may_make(&mut self, from: Option<IpAddr>, now: Instant) -> bool {
        let (each, all) = (self.per_address, self.per_hour);
        if all > 0.0 {
            self.all.fill(all, all / 3600.0, now);
            if self.all.left < 1.0 {
                return false;
            }
        }
        if let Some(from) = from
            && each > 0.0
        {
            if self.by_address.len() >= ADDRESSES {
                self.by_address.retain(|_, b| {
                    b.fill(each, each / 3600.0, now);
                    b.left < each
                });
            }
            let b = self
                .by_address
                .entry(from)
                .or_insert_with(|| Bucket::new(each, now));
            b.fill(each, each / 3600.0, now);
            if b.left < 1.0 {
                return false;
            }
            b.left -= 1.0;
        }
        self.all.left -= 1.0;
        true
    }
}

/// The address new worlds are counted for: none for this machine and private networks, where
/// many players may share one (a proxy, a VPN, a container's gateway). IPv6 by the /64 one
/// household has.
pub fn counted_address(ip: IpAddr) -> Option<IpAddr> {
    match ip.to_canonical() {
        IpAddr::V4(a) => {
            let [x, y, ..] = a.octets();
            // (100.64/10: carriers' and mesh VPNs' shared addresses.)
            let shared = x == 100 && (64..128).contains(&y);
            let private =
                a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified();
            (!shared && !private).then_some(IpAddr::V4(a))
        }
        IpAddr::V6(a) => {
            if a.is_loopback() || a.is_unspecified() || (a.segments()[0] & 0xfe00) == 0xfc00
                // (Link-local.)
                || (a.segments()[0] & 0xffc0) == 0xfe80
            {
                return None;
            }
            Some(IpAddr::V6((a.to_bits() >> 64 << 64).into()))
        }
    }
}

/// Whether a request head says a proxy passed it on: then the address is the proxy's. Nothing
/// else is made of it (anybody can write it), and a head cut short counts as if it did.
pub fn is_forwarded(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    !text.contains("\r\n\r\n")
        || text.lines().skip(1).any(|l| {
            l.split_once(':').is_some_and(|(k, _)| {
                matches!(
                    k.trim(),
                    "forwarded" | "x-forwarded-for" | "x-real-ip" | "via" | "cf-connecting-ip"
                )
            })
        })
}

/// A line in the log at most every 30 seconds, for what may happen thousands of times.
#[derive(Default)]
pub struct Rarely {
    last: Option<Instant>,
    count: u32,
}

impl Rarely {
    const EVERY: Duration = Duration::from_secs(30);

    /// It happened: `Some(how often since the last line)` if it is time for one.
    pub fn count(&mut self, now: Instant) -> Option<u32> {
        self.count += 1;
        if self.last.is_some_and(|t| now - t < Self::EVERY) {
            return None;
        }
        self.last = Some(now);
        Some(std::mem::take(&mut self.count))
    }
}

/// The pause after a failed accept: short for a visitor who hung up too early, up to a second
/// when the machine is out of file descriptors (each try would only fail again).
pub fn accept_pause(failures: u32) -> Duration {
    Duration::from_millis(5 << failures.min(8)).min(Duration::from_secs(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::*;

    fn len(m: &ClientMsg) -> f64 {
        encode(m).unwrap().len() as f64
    }

    /// The most an honest game sends, with every number at its widest, against the limits: at
    /// least ten times as much is let through.
    #[test]
    fn honest_traffic_is_far_below_the_limits() {
        let l = Limits::default();
        let ev = |e: GameEvent| ClientMsg::Event(e);
        // Whoever simulates the foes in a zone with 32 players answers every blow: three a
        // second each, two foes struck on average; and says every shot of the foes.
        let resolved = ev(GameEvent::HitResolved {
            attacker: PlayerId(100_000),
            seq: 100_000,
            entity: EntityId(300),
            applied: true,
            damage: 20_000,
            crit: true,
            knockback: [1.0; 2],
            hp: 1_000_000,
            max_hp: 1_000_000,
            killed: true,
            kill_no: 100,
        });
        let fired = ev(GameEvent::ProjectileFired {
            seq: 100_000,
            owner: EntityId(300),
            kind: 1,
            pos: [1.0; 2],
            vel: [1.0; 2],
            delay: 1.0,
        });
        let (blows, shots) = (CROWD as f64 * 3.0 * 2.0, 60.0);
        let bytes = blows * len(&resolved) + shots * len(&fired);
        println!("events: {} a second, {bytes} bytes", blows + shots);
        assert!((blows + shots) * 10.0 <= f64::from(l.events_per_sec));
        assert!(bytes * 10.0 <= f64::from(l.event_bytes_per_sec));
        // Its snapshots: 15 a second of 24 foes (a level has 11 at most; boss rooms, waves and
        // dives bring more), and its own state 20 times a second.
        let foe = EntityState {
            id: EntityId(300),
            kind: 300,
            hp: 1_000_000,
            max_hp: 1_000_000,
            status: 0xffff,
            status_secs: [255; 8],
            status_power: [300; 8],
            ..Default::default()
        };
        let foes = ClientMsg::EntityStates(vec![foe; 24]);
        let own = ClientMsg::State(PlayerState {
            hp: 100_000,
            max_hp: 100_000,
            level: 300,
            status: 0xffff,
            total_level: 3000,
            wisp: Some([-3000; 2]),
            ..Default::default()
        });
        let bytes = 15.0 * len(&foes) + 20.0 * len(&own);
        println!("states: 35 a second, {bytes} bytes");
        assert!(35.0 * 10.0 <= f64::from(l.states_per_sec));
        assert!(bytes * 10.0 <= f64::from(l.state_bytes_per_sec));
        // A return with every request open, each as large as it may be, and the lodging.
        let goods = Goods {
            items: vec!["x".repeat(store::MAX_ITEM_BYTES); store::MAX_GOODS_ITEMS],
            coins: u32::MAX,
        };
        let req = ClientMsg::Store(StoreReq {
            id: u64::MAX,
            give: goods,
            op: StoreOp::MarketCollect,
        });
        let layout = LodgingLayout {
            items: vec![
                LodgingItem {
                    id: 300,
                    shown: vec![60_000; LODGING_MAX_SHOWN],
                    text: "x".repeat(LODGING_MAX_TEXT),
                    ..Default::default()
                };
                LODGING_MAX_ITEMS
            ],
            trophies: vec![60_000; LODGING_MAX_TROPHIES],
            ..Default::default()
        };
        let room = len(&ClientMsg::KeepLodging(layout.clone()));
        println!("a return: {} bytes", 16.0 * len(&req) + room);
        assert!(16.0 * len(&req) + room <= f64::from(l.event_bytes_per_sec) * AT_ONCE);

        // Single events.
        let fits = |what: &str, e: GameEvent, times: usize| {
            let (is, max) = (len(&ev(e.clone())) as usize, max_event_bytes(&e));
            println!("{what}: {is} bytes of {max}");
            assert!(is * times <= max, "{what}: {is} of {max}");
        };
        let to = PlayerId(9);
        let item = "x".repeat(400);
        let offer = |item: &str| GameEvent::Trade {
            to,
            step: TradeStep::Offer {
                rev: 9,
                items: vec![item.to_owned(); 8],
                coins: 9,
            },
        };
        fits("an offer", offer(&item), 10);
        fits("the largest offer", offer(&"x".repeat(1024)), 4);
        let msg = LodgingMsg::Layout(layout);
        fits("a full lodging", GameEvent::Lodging { to: None, msg }, 5);
        let msg = MusicMsg::Give(MusicTune {
            name: "x".repeat(64),
            by: "x".repeat(24),
            instrument: 1,
            notes: vec![(60_000, 200); MUSIC_MAX_TUNE],
        });
        fits("a tune", GameEvent::Music { to: None, msg }, 10);
        let text = "x".repeat(100);
        fits("a line of chat", GameEvent::Chat { text }, 10);
        let gear = GearInfo {
            slot: EquipSlot::Weapon,
            def: 60_000,
            rarity: Rarity::Common,
            level: 300,
            name: "x".repeat(60),
        };
        let profile = PlayerProfile {
            title: "x".repeat(40),
            gear: vec![gear; 10],
            top_skills: vec![(1, 300); 5],
            ..Default::default()
        };
        fits("a profile", GameEvent::Profile(profile), 10);
        let snap = TrialSnap {
            timers: vec![60_000; 32],
            ..Default::default()
        };
        fits("a trial", GameEvent::TrialState(snap), 10);
    }

    #[test]
    fn too_much_is_read_more_slowly_and_a_crowd_gets_more() {
        let l = Limits {
            events_per_sec: 100,
            event_bytes_per_sec: 1000,
            ..Default::default()
        };
        let t = Instant::now();
        let mut p = Pace::new(&l, t);
        for _ in 0..400 {
            assert_eq!(p.take(Load::Event, 1, 2, t), Duration::ZERO);
        }
        assert!(p.take(Load::Event, 1, 2, t) >= Duration::from_millis(9));
        // Snapshots have their own.
        assert_eq!(p.take(Load::State, 1, 2, t), Duration::ZERO);
        // After a second there is room for a hundred more.
        let t = t + Duration::from_secs(1);
        assert_eq!(p.take(Load::Event, 1, 2, t), Duration::ZERO);
        // Bytes count for themselves.
        assert!(p.take(Load::Event, 5000, 2, t) > Duration::from_secs(1));
        let crowd = |players| {
            let mut p = Pace::new(&l, t);
            (0..1000)
                .map(|n| p.take(Load::Event, 1, players, t + Duration::from_millis(n)))
                .max()
                .unwrap()
        };
        assert!(crowd(2) > Duration::ZERO);
        assert_eq!(crowd(CROWD * 20), Duration::ZERO);
        let off = Limits {
            events_per_sec: 0,
            event_bytes_per_sec: 0,
            ..Default::default()
        };
        let mut p = Pace::new(&off, t);
        for _ in 0..100_000 {
            assert_eq!(p.take(Load::Event, 100_000, 1, t), Duration::ZERO);
        }
    }

    #[test]
    fn new_worlds_are_counted_by_address_and_in_all() {
        let l = Limits {
            new_worlds_per_hour: 30,
            new_worlds_per_address: 10,
            ..Default::default()
        };
        let t = Instant::now();
        let mut n = NewWorlds::new(&l, t);
        let a = |s: &str| counted_address(s.parse().unwrap());
        let made = |n: &mut NewWorlds, from, t| (0..100).filter(|_| n.may_make(from, t)).count();
        assert_eq!(made(&mut n, a("203.0.113.5"), t), 10);
        assert_eq!(made(&mut n, a("203.0.113.6"), t), 10);
        // Everybody behind a proxy: only what all may make.
        assert_eq!(made(&mut n, None, t), 10);
        assert_eq!(made(&mut n, a("203.0.113.7"), t), 0);
        // One more every six minutes from one address.
        let t = t + Duration::from_secs(13 * 60);
        assert_eq!(made(&mut n, a("203.0.113.5"), t), 2);
        let off = Limits {
            new_worlds_per_hour: 0,
            new_worlds_per_address: 0,
            ..Default::default()
        };
        assert_eq!(made(&mut NewWorlds::new(&off, t), a("203.0.113.5"), t), 100);
        // Nor without the one for all.
        let each = Limits {
            new_worlds_per_hour: 0,
            ..l
        };
        let mut n = NewWorlds::new(&each, t);
        assert_eq!(made(&mut n, a("203.0.113.5"), t), 10);
        assert_eq!(made(&mut n, None, t), 100);
    }

    #[test]
    fn shared_addresses_are_not_counted() {
        let a = |s: &str| counted_address(s.parse().unwrap()).map(|a| a.to_string());
        for s in [
            "127.0.0.1",
            "10.1.2.3",
            "172.17.0.1",
            "192.168.1.9",
            "169.254.1.1",
            "100.101.102.103",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.9",
        ] {
            assert_eq!(a(s), None, "{s}");
        }
        assert_eq!(a("::ffff:203.0.113.5").unwrap(), "203.0.113.5");
        assert_eq!(a("100.128.0.1").unwrap(), "100.128.0.1");
        assert_eq!(a("2001:db8:1:2:3:4:5:6"), a("2001:db8:1:2::9"));
        assert_ne!(a("2001:db8:1:2::9"), a("2001:db8:1:3::9"));
        let head = |h: &str| is_forwarded(format!("GET / HTTP/1.1\r\n{h}\r\n\r\n").as_bytes());
        assert!(head("Host: a\r\nX-Forwarded-For: 1.2.3.4") && head("via: 1.1 x"));
        assert!(!head("Host: via\r\nUpgrade: websocket"));
        assert!(is_forwarded(b"GET / HTTP/1.1\r\nHost: a"), "cut short");
    }

    #[test]
    fn failures_are_logged_rarely_and_waited_for() {
        let t = Instant::now();
        let mut r = Rarely::default();
        let lines: Vec<u32> = (0..65)
            .filter_map(|s| r.count(t + Duration::from_secs(s)))
            .collect();
        assert_eq!(lines, [1, 30, 30]);
        assert!(accept_pause(0) < Duration::from_millis(50));
        assert_eq!(accept_pause(1000), Duration::from_secs(1));
    }
}
