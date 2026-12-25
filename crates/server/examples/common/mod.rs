//! Fake players for the load tests: they join like the game, walk up to the foes of their zone and strike
//! them.

// (Each of the programs uses a part of it.)
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_protocol::secure::{Joining, Seal};
use coop_protocol::*;
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};

/// CPU seconds so far, resident memory now and at its highest (KiB) of a process.
pub fn proc_stats(pid: u32) -> Option<(f64, u64, u64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = stat.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks: f64 = f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?;
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kib = |key: &str| {
        let line = status.lines().find(|l| l.starts_with(key))?;
        line.split_whitespace().nth(1)?.parse().ok()
    };
    Some((ticks / 100.0, kib("VmRSS:")?, kib("VmHWM:")?))
}

/// What a bot's reader keeps for it.
#[derive(Default)]
pub struct Sees {
    pub id: Option<PlayerId>,
    foes: BTreeMap<EntityId, EntityState>,
    /// When each blow left that has no answer yet.
    struck: BTreeMap<u32, Instant>,
    /// Microseconds from blows to their answers.
    pub answered: Vec<u32>,
}

impl Sees {
    fn hears(&mut self, m: &ServerMsg) {
        match m {
            ServerMsg::Welcome(w) => self.id = Some(w.your_id),
            ServerMsg::ZoneWelcome(z) => {
                self.foes = z.entities.iter().map(|e| (e.id, *e)).collect();
            }
            ServerMsg::EntityStates { states, .. } => {
                self.foes.extend(states.iter().map(|e| (e.id, *e)));
            }
            ServerMsg::Event {
                event:
                    GameEvent::HitResolved {
                        attacker,
                        seq,
                        entity,
                        hp,
                        ..
                    },
                ..
            } => {
                if let Some(e) = self.foes.get_mut(entity) {
                    e.hp = *hp;
                }
                if Some(*attacker) == self.id
                    && let Some(t) = self.struck.remove(seq)
                {
                    self.answered.push(t.elapsed().as_micros() as u32);
                }
            }
            ServerMsg::Bundle { frames } => {
                for f in frames {
                    if let Ok(m) = decode::<ServerMsg>(f) {
                        self.hears(&m);
                    }
                }
            }
            _ => {}
        }
    }
}

pub struct Bot {
    tx: SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>,
    seal: Seal,
    pub sees: Arc<Mutex<Sees>>,
    pub reader: tokio::task::JoinHandle<()>,
    n: usize,
    at: [f32; 2],
    seq: u32,
    ticks: u64,
}

impl Bot {
    /// Joins `world` as its player `n` (from 0). `on` sees every message and how long it was.
    pub async fn join(
        url: &str,
        world: &str,
        n: usize,
        mut on: impl FnMut(&ServerMsg, usize) + Send + 'static,
    ) -> Option<Self> {
        // (Without waiting to fill packets, like the game: that would be most of what is measured.)
        let ws = connect_async_with_config(url, None, true).await;
        let (ws, _) = ws.ok()?;
        let (mut tx, mut rx) = ws.split();
        let mut key = [7; 32];
        key[..8].copy_from_slice(&(n as u64 + 1).to_le_bytes());
        let key = PlayerKey(key).for_world(world);
        let hello = ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: format!("Bot{n}"),
            world: world.into(),
            appearance: Appearance::default(),
            who: Identity {
                key: Some(key.public()),
                character: n as u64 + 1,
                ..Default::default()
            },
        };
        // The hello, and the proof the server asks for.
        let joining = Joining::new(hello, key).ok()?;
        let hello = joining.hello().to_vec();
        tx.send(Message::Binary(hello.into())).await.ok()?;
        let Some(Ok(Message::Binary(b))) = rx.next().await else {
            return None;
        };
        let (proof, channel) = joining.answer(&b).ok()?;
        tx.send(Message::Binary(proof.into())).await.ok()?;
        let sees = Arc::new(Mutex::new(Sees::default()));
        let (mut open, seen) = (channel.open, sees.clone());
        let reader = tokio::spawn(async move {
            while let Some(Ok(m)) = rx.next().await {
                let Message::Binary(b) = m else {
                    continue;
                };
                let Ok(m) = decode::<ServerMsg>(open.open(&b).expect("a tag that fits")) else {
                    continue;
                };
                seen.lock().unwrap().hears(&m);
                on(&m, b.len());
            }
        });
        Some(Self {
            tx,
            seal: channel.seal,
            sees,
            reader,
            n,
            at: [200.0 + (n * 211 % 1000) as f32, 320.0],
            seq: 0,
            ticks: 0,
        })
    }

    pub async fn send(&mut self, m: &ClientMsg) -> bool {
        let b = self.seal.seal(&encode(m).unwrap());
        self.tx.send(Message::Binary(b.into())).await.is_ok()
    }

    /// Something no server understands.
    pub async fn garbage(&mut self) {
        let b = self.seal.seal(&[0xff, 0x00, 0x13]);
        self.tx.send(Message::Binary(b.into())).await.ok();
    }

    pub async fn enter(&mut self, zone: &str) -> bool {
        let visitor = Visitor::default();
        self.send(&ClientMsg::SetZone {
            zone: zone.into(),
            visitor,
        })
        .await
    }

    pub async fn leave(mut self) {
        self.send(&ClientMsg::Leave).await;
        self.reader.abort();
    }

    /// One of the living, each bot another one; it moves on when that one falls.
    fn target(&self) -> Option<EntityState> {
        let sees = self.sees.lock().unwrap();
        let up: Vec<&EntityState> = sees.foes.values().filter(|e| e.hp > 0).collect();
        up.get(self.n % up.len().max(1)).map(|e| **e)
    }

    /// A twentieth of a second of play: where it stands, and, twice a second, a blow. Whether the line holds.
    pub async fn plays(&mut self, idle: bool) -> bool {
        self.ticks += 1;
        let target = self.target().filter(|_| !idle);
        // (To within an arm's length of it, no faster than a player runs.)
        let side = if self.n.is_multiple_of(2) {
            24.0
        } else {
            -24.0
        };
        let to = target.map_or(self.at, |e| [e.pos[0] + side, e.pos[1]]);
        let step = |from: f32, to: f32| (to - from).clamp(-9.0, 9.0);
        let by = [step(self.at[0], to[0]), step(self.at[1], to[1])];
        self.at = [self.at[0] + by[0], self.at[1] + by[1]];
        let state = PlayerState {
            pos: self.at,
            vel: [by[0] * 20.0, by[1] * 20.0],
            facing: if by[0] < 0.0 { -1 } else { 1 },
            anim: if idle {
                AnimState::Idle
            } else {
                AnimState::Run
            },
            hp: 120,
            max_hp: 140,
            level: 12,
            total_level: 160,
            ..Default::default()
        };
        if !self.send(&ClientMsg::State(state)).await {
            return false;
        }
        if idle || !(self.ticks + self.n as u64).is_multiple_of(10) {
            return true;
        }
        let swing = GameEvent::AttackStarted {
            dir: [1, 0],
            weapon: 1,
        };
        if !self.send(&ClientMsg::Event(swing)).await {
            return false;
        }
        let near = |e: &EntityState| (e.pos[0] - self.at[0]).abs() < 60.0;
        let Some(e) = target.filter(near) else {
            return true;
        };
        self.seq += 1;
        let seq = self.seq;
        let sent = Instant::now();
        self.sees.lock().unwrap().struck.insert(seq, sent);
        // (Small blows: the fight lasts as long as the test.)
        let hit = Hit {
            seq,
            entity: e.id,
            damage: 5,
            crit: false,
            knockback: [120.0, -40.0],
            hold_ms: 50,
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
        };
        self.send(&ClientMsg::Event(GameEvent::Hit(hit))).await
    }
}

/// "p50 .. ms, p99 .." of so many microseconds.
pub fn spread(v: &mut [u32]) -> String {
    v.sort_unstable();
    let at = |q: f64| match v.len() {
        0 => 0.0,
        n => f64::from(v[((n - 1) as f64 * q) as usize]) / 1000.0,
    };
    format!(
        "p50 {:.2} ms, p99 {:.2} ms, p99.9 {:.2} ms, worst {:.2} ms ({} measured)",
        at(0.5),
        at(0.99),
        at(0.999),
        at(1.0),
        v.len()
    )
}

pub fn every(ms: u64) -> tokio::time::Interval {
    tokio::time::interval(Duration::from_millis(ms))
}
