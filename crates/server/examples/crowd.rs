//! Crowd benchmark: N fake players in ONE zone of one world, with realistic traffic, to
//! measure bandwidth per client and the relay's CPU at party sizes from 2 to ~30.
//!
//! ```sh
//! cargo build --release -p coop-server --example crowd
//! target/release/coop-server --port 7791 &
//! target/release/examples/crowd ws://127.0.0.1:7791 8 20 [server-pid]
//! ```
//!
//! Arguments: server URL, players, seconds, optionally the server's PID (CPU time and peak
//! memory from /proc). Every player enters zone `rootwound` and sends its state at 20 Hz:
//! a third stand still (idle, e.g. at a station or in a menu), the rest run back and forth
//! across a 2400 px wide zone, so some are on each other's screens and some far away. They
//! swing (`AttackStarted`) about twice a second while moving. The first player is the
//! zone's authority and sends a 24-enemy snapshot at 15 Hz with realistic field values
//! (AI timers, statuses), plus `HitResolved` acknowledgements. Reports payload bytes and
//! messages received per client per second (WebSocket framing not counted), and server CPU.
//! With `CROWD_MUTE=1` the authority never sends a snapshot, as if it had left before its first
//! one (smoke stage `elite-session`: the next authority has to make the zone up itself).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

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
        hp: if alive { 180 + e as i32 } else { 0 },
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

    let received = Arc::new(AtomicU64::new(0));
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
            let hello = ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                name: format!("Crowd{i}"),
                world: "crowd".into(),
                appearance: Appearance::default(),
            };
            let zone = ClientMsg::SetZone {
                zone: "rootwound".into(),
            };
            for m in [hello, zone] {
                if tx
                    .send(Message::Binary(encode(&m).unwrap().into()))
                    .await
                    .is_err()
                {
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
                        if let Message::Binary(b) = m
                            && Instant::now() >= measure_from
                            && Instant::now() < end
                        {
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
                    seq += 1;
                    out.push(ClientMsg::Event(GameEvent::EntityHit {
                        seq,
                        entity: EntityId(seq % 24),
                        damage: 14,
                        crit: false,
                        knockback: [120.0, -40.0],
                    }));
                }
                for m in out {
                    if tx
                        .send(Message::Binary(encode(&m).unwrap().into()))
                        .await
                        .is_err()
                    {
                        failures.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                }
            }
            let _ = tx
                .send(Message::Binary(encode(&ClientMsg::Leave).unwrap().into()))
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
