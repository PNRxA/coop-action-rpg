//! Churn soak: players joining and leaving a running relay over and over (clean leaves and
//! abrupt drops), to catch memory or CPU that grows with every connection.
//!
//! ```sh
//! cargo build --release -p coop-server --example churn
//! target/release/coop-server --port 7792 &
//! target/release/examples/churn ws://127.0.0.1:7792 600 24 <server-pid>
//! ```
//!
//! Arguments: server URL, connection cycles, cycles running at once, optionally the server's
//! PID (its RSS and CPU are sampled from /proc). Each cycle joins one of a few worlds, enters
//! a zone, sends states, a chat line, an enemy snapshot when it is the authority and a few
//! zone hops, then leaves: one in three closes cleanly with `Leave`, one in three drops the
//! TCP connection without a word, one in three disappears mid-frame (a truncated frame). Three
//! long-lived players stay in the world the whole time, so worlds, zones and authority hand-over
//! stay busy. Reports server RSS at the start, the peak, after all cycles and after a quiet
//! settle, and fails (exit 1) if the settled RSS is more than `CHURN_MAX_GROWTH_MB` (default
//! 8) above the start.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// (CPU seconds, current RSS KiB) of a process.
fn proc_stats(pid: u32) -> Option<(f64, u64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = stat.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks: f64 = f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?;
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let rss = status
        .lines()
        .find(|l| l.starts_with("VmRSS:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())?;
    Some((ticks / 100.0, rss))
}

fn bin(m: &ClientMsg) -> Message {
    Message::Binary(encode(m).unwrap_or_default().into())
}

const ZONES: [&str; 4] = ["hub", "rootwound", "mossgate_walk", "glimmer_hall"];

/// One player: join, play a little, leave in style `how` (0 clean, 1 drop, 2 torn frame).
async fn cycle(url: &str, i: u64, how: u64, linger: Duration, fails: &AtomicU64) {
    let Ok((ws, _)) = connect_async(url).await else {
        fails.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let (mut tx, mut rx) = ws.split();
    let hello = ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: format!("Churn{i}"),
        world: format!("churn-{}", i % 3),
        appearance: Appearance::default(),
        who: Default::default(),
    };
    if tx.send(bin(&hello)).await.is_err() {
        fails.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let reader = tokio::spawn(async move { while let Some(Ok(_)) = rx.next().await {} });
    let end = Instant::now() + linger;
    let mut n = 0u64;
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    while Instant::now() < end {
        tick.tick().await;
        let mut out = Vec::new();
        if n.is_multiple_of(20) {
            let z = ZONES[((i + n / 20) % ZONES.len() as u64) as usize];
            out.push(ClientMsg::SetZone {
                zone: z.into(),
                visitor: Default::default(),
            });
        }
        out.push(ClientMsg::State(PlayerState {
            pos: [(n % 300) as f32, 100.0],
            hp: 30,
            max_hp: 30,
            ..Default::default()
        }));
        if n % 7 == 3 {
            out.push(ClientMsg::EntityStates(
                (0..12)
                    .map(|e| EntityState {
                        id: EntityId(e),
                        hp: 100,
                        max_hp: 100,
                        pos: [e as f32 * 20.0, 200.0],
                        ..Default::default()
                    })
                    .collect(),
            ));
        }
        if n == 5 {
            out.push(ClientMsg::Event(GameEvent::Chat {
                text: format!("churn {i}"),
            }));
        }
        for m in out {
            if tx.send(bin(&m)).await.is_err() {
                reader.abort();
                return;
            }
        }
        n += 1;
    }
    match how {
        0 => {
            let _ = tx.send(bin(&ClientMsg::Leave)).await;
            let _ = tx.close().await;
        }
        2 => {
            // Half a WebSocket frame, then gone.
            let _ = tx.send(Message::Binary(vec![0x82, 0x7e].into())).await;
        }
        _ => {}
    }
    reader.abort();
    drop(tx);
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let url = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "ws://127.0.0.1:7777".into());
    let cycles: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(600);
    let parallel: u64 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(24);
    let pid: Option<u32> = args.get(4).and_then(|v| v.parse().ok());
    let max_growth_mb: f64 = std::env::var("CHURN_MAX_GROWTH_MB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8.0);
    let fails = Arc::new(AtomicU64::new(0));

    // Long-lived residents keep each world alive and its zones busy.
    let mut residents = Vec::new();
    for r in 0..3u64 {
        let (url, fails) = (url.clone(), fails.clone());
        residents.push(tokio::spawn(async move {
            cycle(&url, 1_000_000 + r, 0, Duration::from_secs(3600), &fails).await;
        }));
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let start = pid.and_then(proc_stats);
    let t0 = Instant::now();
    let mut peak = start.map_or(0, |s| s.1);
    let next = Arc::new(AtomicU64::new(0));
    let mut workers = Vec::new();
    for _ in 0..parallel {
        let (url, fails, next) = (url.clone(), fails.clone(), next.clone());
        workers.push(tokio::spawn(async move {
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= cycles {
                    return;
                }
                let linger = Duration::from_millis(300 + (i * 37) % 1500);
                cycle(&url, i, i % 3, linger, &fails).await;
            }
        }));
    }
    let mut last_report = Instant::now();
    while workers.iter().any(|w| !w.is_finished()) {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if let Some((_, rss)) = pid.and_then(proc_stats) {
            peak = peak.max(rss);
            if last_report.elapsed() > Duration::from_secs(10) {
                last_report = Instant::now();
                println!(
                    "churn: {} cycles done, server RSS {:.1} MiB",
                    next.load(Ordering::Relaxed).min(cycles),
                    rss as f64 / 1024.0
                );
            }
        }
    }
    let after = pid.and_then(proc_stats);
    for r in residents {
        r.abort();
    }
    // Let the relay notice the residents are gone and drop the worlds.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let settled = pid.and_then(proc_stats);
    let secs = t0.elapsed().as_secs_f64();
    println!(
        "churn: {cycles} join/leave cycles ({parallel} at once) in {secs:.1}s, failures {}",
        fails.load(Ordering::Relaxed)
    );
    if let (Some((cpu0, rss0)), Some((cpu1, rss1)), Some((_, rss2))) = (start, after, settled) {
        println!(
            "server: RSS start {:.1} MiB, peak {:.1} MiB, after {:.1} MiB, settled {:.1} MiB; CPU {:.1}% of one core",
            rss0 as f64 / 1024.0,
            peak as f64 / 1024.0,
            rss1 as f64 / 1024.0,
            rss2 as f64 / 1024.0,
            (cpu1 - cpu0) / secs * 100.0
        );
        let growth = (rss2 as f64 - rss0 as f64) / 1024.0;
        if growth > max_growth_mb {
            println!("churn: FAIL server memory grew {growth:.1} MiB");
            std::process::exit(1);
        }
    }
    Ok(())
}
