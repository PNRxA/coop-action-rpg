//! Crowd benchmark: N fake players in ONE zone of one world, with realistic traffic, to
//! measure bandwidth per client and the relay's CPU at party sizes from 2 to ~30.
//!
//! ```sh
//! cargo build --release -p coop-server --example crowd
//! target/release/coop-server --port 7791 &
//! target/release/examples/crowd ws://127.0.0.1:7791 8 20 [server-pid] [goods]
//! ```
//!
//! Arguments: server URL, players, seconds, optionally the server's PID (CPU time and peak
//! memory from /proc). Every player enters zone `rootwound` and sends its state at 20 Hz:
//! a third stand still (idle, e.g. at a station or in a menu), the rest run back and forth
//! across a 2400 px wide zone, so some are on each other's screens and some far away. They
//! swing (`AttackStarted`) about twice a second while moving. The first player is the
//! zone's authority and sends a 24-enemy snapshot at 15 Hz with realistic field values
//! (AI timers, statuses), plus `HitResolved` acknowledgements. Reports payload bytes and
//! messages received per client per second (tags counted, WebSocket framing not), server CPU, and the
//! time from sending an event to its arrival at the others (every moving player's hits bring
//! one, with the moment it was sent in it). The foes lose health all the time, so a server that
//! keeps its worlds writes the zone again and again. With `goods` every player also puts coins
//! into the world's chest once a second, and the time to the server's answer (that is: until
//! they are on its disk) is reported. Players have keys of this program's own making.
//! With `CROWD_MUTE=1` the authority never sends a snapshot, as if it had left before its first
//! one (smoke stage `elite-session`: the next authority has to make the zone up itself).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_protocol::secure::Joining;
use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

fn proc_stats(pid: u32) -> Option<(f64, u64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = stat.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks: f64 = f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?;
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let hwm = status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())?;
    Some((ticks / 100.0, hwm))
}

fn enemy(e: u32, n: u64) -> EntityState {
    let t = n as f32 / 15.0;
    let x = 100.0 + e as f32 * 95.0 + (t + e as f32).sin() * 40.0;
    let alive = !e.is_multiple_of(6);
    EntityState {
        id: EntityId(e),
        kind: (e % 9) as u16,
        pos: [x, 300.0 + (e % 3) as f32 * 40.0],
        vel: if alive {
            [(t + e as f32).cos() * 40.0, 0.0]
        } else {
            [0.0, 0.0]
        },
        facing: if (t + e as f32).cos() > 0.0 { 1 } else { -1 },
        // (A blow every now and then.)
        hp: if alive {
            180 - (n / 15 + u64::from(e)) as i32 % 150
        } else {
            0
        },
        anim: AnimState::Run,
        max_hp: 260,
        ai: EnemyAi {
            mode: (e % 5) as u8,
            t: 0.4 + (t * 0.7).fract(),
            cd: (t * 0.3).fract() * 2.0,
            aim: [x + 30.0, 310.0],
            n: (e % 3) as u8,
            k: 1,
            r: 2,
            phase: 0,
            meter: 0,
            ..Default::default()
        },
        elite: u8::from(e % 11 == 3),
        shield: 0,
        status: if e % 4 == 1 { 0b10 } else { 0 },
        status_secs: if e % 4 == 1 {
            [0, 34, 0, 0, 0, 0, 0, 0]
        } else {
            [0; 8]
        },
        status_power: if e % 4 == 1 {
            [0, 6, 0, 0, 0, 0, 0, 0]
        } else {
            [0; 8]
        },
        aggro: false,
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let url = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "ws://127.0.0.1:7777".into());
    let players: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(8);
    let secs: u64 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(20);
    let pid: Option<u32> = args.get(4).and_then(|v| v.parse().ok());
    let mute = std::env::var_os("CROWD_MUTE").is_some();

    let goods = args.iter().any(|a| a == "goods");

    let received = Arc::new(AtomicU64::new(0));
    // Microseconds each event / each answer took.
    let latency = Arc::new(Mutex::new((Vec::<u32>::new(), Vec::<u32>::new())));
    let received_msgs = Arc::new(AtomicU64::new(0));
    let failures = Arc::new(AtomicU64::new(0));
    // Measure only once everyone is in (the first seconds are joins and welcomes).
    let warmup = Duration::from_secs(3);
    let start = Instant::now();
    let mut tasks = Vec::new();
    for i in 0..players {
        let (url, received, received_msgs, failures) = (
            url.clone(),
            received.clone(),
            received_msgs.clone(),
            failures.clone(),
        );
        let latency = latency.clone();
        tasks.push(tokio::spawn(async move {
            // The authority (player 0) joins first.
            tokio::time::sleep(Duration::from_millis(if i == 0 {
                0
            } else {
                300 + i as u64 * 20
            }))
            .await;
            let Ok((ws, _)) = connect_async(&url).await else {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            };
            let (mut tx, mut rx) = ws.split();
            let key = PlayerKey([i as u8 + 1; 32]).for_world("crowd");
            let hello = ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                name: format!("Crowd{i}"),
                world: "crowd".into(),
                appearance: Appearance::default(),
                who: Identity {
                    key: Some(key.public()),
                    character: i as u64 + 1,
                    ..Default::default()
                },
            };
            let zone = ClientMsg::SetZone {
                zone: "rootwound".into(),
                visitor: Default::default(),
            };
            // The hello, the proof the server asks for, the zone.
            let joining = Joining::new(hello, key).unwrap();
            let greeted = tx
                .send(Message::Binary(joining.hello().to_vec().into()))
                .await;
            let Some(Ok(Message::Binary(b))) = rx.next().await else {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            };
            let (Ok(()), Ok((proof, channel))) = (greeted, joining.answer(&b)) else {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            };
            let (mut seal, mut open) = (channel.seal, channel.open);
            for m in [proof, seal.seal(&encode(&zone).unwrap())] {
                if tx.send(Message::Binary(m.into())).await.is_err() {
                    failures.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
            let measure_from = start + warmup;
            let end = start + warmup + Duration::from_secs(secs);
            let reader = {
                let (received, received_msgs) = (received.clone(), received_msgs.clone());
                tokio::spawn(async move {
                    while let Some(Ok(m)) = rx.next().await {
                        let Message::Binary(b) = m else {
                            continue;
                        };
                        let payload = open.open(&b).expect("a tag that fits");
                        if Instant::now() >= measure_from && Instant::now() < end {
                            let now = start.elapsed().as_micros() as u64;
                            let mut took = latency.lock().unwrap();
                            match decode::<ServerMsg>(payload) {
                                Ok(ServerMsg::Event {
                                    event: GameEvent::Chat { text },
                                    ..
                                }) => {
                                    let sent = text.parse().unwrap_or(now);
                                    took.0.push((now - sent) as u32);
                                }
                                Ok(ServerMsg::StoreAnswer { id, .. }) => {
                                    // (The id is the moment it was sent, and who sent it.)
                                    took.1.push((now - (id >> 8)) as u32);
                                }
                                _ => {}
                            }
                            drop(took);
                            received.fetch_add(b.len() as u64, Ordering::Relaxed);
                            received_msgs.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                })
            };
            let authority = i == 0;
            let idle = i % 3 == 2;
            let home = 200.0 + (i as f32 * 211.0) % 2000.0;
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            let mut n: u64 = 0;
            let mut seq = 0u32;
            while Instant::now() < end {
                tick.tick().await;
                n += 1;
                let t = n as f32 / 20.0;
                let (x, vx) = if idle {
                    (home, 0.0)
                } else {
                    let phase = t * 0.25 + i as f32;
                    (home + phase.sin() * 600.0, phase.cos() * 150.0)
                };
                let mut out = vec![ClientMsg::State(PlayerState {
                    pos: [x.clamp(16.0, 2384.0), 320.0],
                    vel: [vx, 0.0],
                    facing: if vx >= 0.0 { 1 } else { -1 },
                    anim: if idle {
                        AnimState::Idle
                    } else {
                        AnimState::Run
                    },
                    hp: 120,
                    max_hp: 140,
                    level: 12,
                    status: 0,
                    total_level: 160,
                    aura: 0,
                    ..Default::default()
                })];
                if authority && !mute && !n.is_multiple_of(4) {
                    out.push(ClientMsg::EntityStates(
                        (0..24).map(|e| enemy(e, n)).collect(),
                    ));
                }
                if !idle && n % 10 == (i as u64 % 10) {
                    out.push(ClientMsg::Event(GameEvent::AttackStarted {
                        dir: [1, 0],
                        weapon: 1,
                    }));
                    out.push(ClientMsg::Event(GameEvent::Chat {
                        text: start.elapsed().as_micros().to_string(),
                    }));
                    seq += 1;
                    out.push(ClientMsg::Event(GameEvent::EntityHit {
                        seq,
                        entity: EntityId(seq % 24),
                        damage: 14,
                        crit: false,
                        knockback: [120.0, -40.0],
                    }));
                }
                if goods && n % 20 == (i as u64 % 20) {
                    let now = start.elapsed().as_micros() as u64;
                    out.push(ClientMsg::Store(StoreReq {
                        id: now << 8 | (i as u64 + 1),
                        give: Goods {
                            items: vec![r#"{"def":901,"count":3}"#.into()],
                            coins: 5,
                        },
                        op: StoreOp::Put {
                            to: Place::Shared(format!("chest{}", n / 20 % 8)),
                            tag: "gift".into(),
                            note: String::new(),
                        },
                    }));
                }
                for m in out {
                    if tx
                        .send(Message::Binary(seal.seal(&encode(&m).unwrap()).into()))
                        .await
                        .is_err()
                    {
                        failures.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                }
            }
            let _ = tx
                .send(Message::Binary(
                    seal.seal(&encode(&ClientMsg::Leave).unwrap()).into(),
                ))
                .await;
            reader.abort();
        }));
    }
    // CPU over the measured window only.
    tokio::time::sleep(warmup).await;
    let before = pid.and_then(proc_stats);
    let t0 = Instant::now();
    for t in tasks {
        let _ = t.await;
    }
    let elapsed = t0.elapsed().as_secs_f64().min(secs as f64).max(1.0);
    let r = received.load(Ordering::Relaxed) as f64;
    let m = received_msgs.load(Ordering::Relaxed) as f64;
    println!(
        "crowd: {players} players in one zone for {secs}s: {:.0} B/s and {:.0} msgs/s received per client (payload), failures {}",
        r / secs as f64 / players as f64,
        m / secs as f64 / players as f64,
        failures.load(Ordering::Relaxed)
    );
    let mut took = latency.lock().unwrap();
    let (events, answers) = &mut *took;
    for (what, v) in [
        ("event to the others", events),
        ("goods to the answer", answers),
    ] {
        v.sort_unstable();
        let at = |q: f64| f64::from(v[((v.len() - 1) as f64 * q) as usize]) / 1000.0;
        if !v.is_empty() {
            println!(
                "{what}: p50 {:.2} ms, p99 {:.2} ms, p99.9 {:.2} ms, worst {:.2} ms ({} measured)",
                at(0.5),
                at(0.99),
                at(0.999),
                at(1.0),
                v.len()
            );
        }
    }
    if let (Some(pid), Some((cpu0, _))) = (pid, before)
        && let Some((cpu1, hwm)) = proc_stats(pid)
    {
        println!(
            "server: {:.1}% of one core on average, peak RSS {:.1} MiB",
            (cpu1 - cpu0) / elapsed * 100.0,
            hwm as f64 / 1024.0
        );
    }
    Ok(())
}
