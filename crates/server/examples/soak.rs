//! Soak test: many headless fake clients against a running relay.
//!
//! ```sh
//! cargo run --release -p coop-server -- --port 7790 &
//! cargo run --release -p coop-server --example soak -- ws://127.0.0.1:7790 100 4 30 [server-pid]
//! ```
//!
//! Arguments: server URL, clients, players per world, seconds, and optionally the server's PID
//! (then its CPU time and peak memory are read from /proc and reported). Every client sends its
//! state at 20 Hz and a chat line every few seconds; the first player of each world also sends
//! a 24-enemy snapshot at 15 Hz (like an authority), whose foes lose health all the time, so a
//! server that keeps its worlds has something to write for each of them every second. Reports messages received per client.
//! A handful of clients also misbehave (garbage frames) to make sure nobody else suffers.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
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

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let url = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "ws://127.0.0.1:7777".into());
    let clients: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(100);
    let per_world: usize = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(4);
    let secs: u64 = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(30);
    let pid: Option<u32> = args.get(5).and_then(|v| v.parse().ok());

    let received = Arc::new(AtomicU64::new(0));
    let sent = Arc::new(AtomicU64::new(0));
    let failures = Arc::new(AtomicU64::new(0));
    let before = pid.and_then(proc_stats);
    let start = Instant::now();
    let mut tasks = Vec::new();
    for i in 0..clients {
        let (url, received, sent, failures) = (
            url.clone(),
            received.clone(),
            sent.clone(),
            failures.clone(),
        );
        tasks.push(tokio::spawn(async move {
            // Stagger the joins a little, like real players.
            tokio::time::sleep(Duration::from_millis((i as u64 * 7) % 1000)).await;
            let Ok((ws, _)) = connect_async(&url).await else {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            };
            let (mut tx, mut rx) = ws.split();
            let key = PlayerKey([(i % per_world) as u8 + 1; 32]);
            let hello = ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                name: format!("Bot{i}"),
                world: format!("soak-{}", i / per_world),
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
            let authority = i % per_world == 0;
            let misbehaves = i % 37 == 5;
            let end = Instant::now() + Duration::from_secs(secs);
            let reader = {
                let received = received.clone();
                tokio::spawn(async move {
                    while let Some(Ok(m)) = rx.next().await {
                        if let Message::Binary(b) = m {
                            open.open(&b).expect("a tag that fits");
                            received.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                })
            };
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            let mut n: u64 = 0;
            while Instant::now() < end {
                tick.tick().await;
                n += 1;
                let mut out = vec![ClientMsg::State(PlayerState {
                    pos: [(n % 400) as f32, 100.0],
                    hp: 30,
                    max_hp: 30,
                    ..Default::default()
                })];
                if authority && !n.is_multiple_of(4) {
                    out.push(ClientMsg::EntityStates(
                        (0..24)
                            .map(|e| EntityState {
                                id: EntityId(e),
                                hp: 100 - (n / 15) as i32 % 90,
                                max_hp: 100,
                                pos: [e as f32 * 16.0, 200.0],
                                ..Default::default()
                            })
                            .collect(),
                    ));
                }
                if n % 60 == (i as u64 % 60) {
                    out.push(ClientMsg::Event(GameEvent::Chat {
                        text: format!("bot {i} says hi"),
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
                    sent.fetch_add(1, Ordering::Relaxed);
                }
                if misbehaves && n.is_multiple_of(20) {
                    let _ = tx
                        .send(Message::Binary(seal.seal(&[0xff, 0x00, 0x13]).into()))
                        .await;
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
    for t in tasks {
        let _ = t.await;
    }
    let elapsed = start.elapsed().as_secs_f64();
    let r = received.load(Ordering::Relaxed);
    let s = sent.load(Ordering::Relaxed);
    println!(
        "soak: {clients} clients in worlds of {per_world} for {secs}s: sent {s} ({:.0}/s), received {r} ({:.0}/s, {:.0}/s per client), failures {}",
        s as f64 / elapsed,
        r as f64 / elapsed,
        r as f64 / elapsed / clients as f64,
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
