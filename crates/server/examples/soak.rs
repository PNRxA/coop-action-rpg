//! Soak test: many headless fake clients in many worlds against a running server.
//!
//! ```sh
//! cargo run --release -p coop-server -- --port 7790 &
//! cargo run --release -p coop-server --example soak -- ws://127.0.0.1:7790 100 4 30 [server-pid]
//! ```
//!
//! Arguments: server URL, clients, players per world, seconds, and optionally the server's PID
//! (then its CPU time and peak memory are read from /proc and reported). Every client is in its world's
//! `rootwound`, sends its state at 20 Hz, fights the foes there and says a line every few seconds; the
//! server simulates one zone for each world, and if it keeps its worlds it has something to write for each
//! of them every second. Reports messages received per client.
//! A handful of clients also misbehave (garbage frames) to make sure nobody else suffers.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::{Bot, proc_stats};
use coop_protocol::*;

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
            let world = format!("soak-{}", i / per_world);
            let on = move |_: &ServerMsg, _| {
                received.fetch_add(1, Ordering::Relaxed);
            };
            let Some(mut bot) = Bot::join(&url, &world, i, on).await else {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            };
            let mut ok = bot.enter("rootwound").await;
            let misbehaves = i % 37 == 5;
            let end = Instant::now() + Duration::from_secs(secs);
            let mut tick = common::every(50);
            let mut n: u64 = 0;
            while ok && Instant::now() < end {
                tick.tick().await;
                n += 1;
                ok = bot.plays(false).await;
                sent.fetch_add(1, Ordering::Relaxed);
                if ok && n % 60 == (i as u64 % 60) {
                    let text = format!("bot {i} says hi");
                    ok = bot.send(&ClientMsg::Event(GameEvent::Chat { text })).await;
                    sent.fetch_add(1, Ordering::Relaxed);
                }
                if misbehaves && n.is_multiple_of(20) {
                    bot.garbage().await;
                }
            }
            if !ok {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            }
            bot.leave().await;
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
    if let (Some(pid), Some((cpu0, ..))) = (pid, before)
        && let Some((cpu1, _, hwm)) = proc_stats(pid)
    {
        println!(
            "server: {:.1}% of one core on average, peak RSS {:.1} MiB",
            (cpu1 - cpu0) / elapsed * 100.0,
            hwm as f64 / 1024.0
        );
    }
    Ok(())
}
