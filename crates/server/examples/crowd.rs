//! Crowd benchmark: N fake players in ONE zone of one world who really fight there, to measure
//! bandwidth per client and the server's CPU at party sizes from 2 to ~30.
//!
//! ```sh
//! cargo build --release -p coop-server --example crowd
//! target/release/coop-server --port 7791 &
//! target/release/examples/crowd ws://127.0.0.1:7791 8 20 [server-pid] [goods]
//! ```
//!
//! Arguments: server URL, players, seconds, optionally the server's PID (CPU time and peak
//! memory from /proc). Every player enters zone `rootwound` and sends its state at 20 Hz:
//! a third stand still (idle, e.g. at a station or in a menu), the rest walk up to its foes, each to
//! another one, and strike them twice a second. (`zone=NAME`: another zone; at `lowest_landing` they call the giant.) The server simulates the zone. Reports payload bytes and
//! messages received per client per second (tags counted, WebSocket framing not), server CPU, the
//! time from sending an event to its arrival at the others (every moving player brings one with
//! each swing, with the moment it was sent in it), and from a blow to the zone's answer. A server that
//! keeps its worlds writes the zone again and again meanwhile. With `goods` every player also puts coins
//! into the world's chest once a second, and the time to the server's answer (that is: until
//! they are on its disk) is reported. Players have keys of this program's own making.

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Bot, proc_stats, spread};
use coop_protocol::*;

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
    let goods = args.iter().any(|a| a == "goods");
    let zone = (args.iter().find_map(|a| a.strip_prefix("zone="))).unwrap_or("rootwound");
    let zone: &'static str = zone.to_owned().leak();

    let received = Arc::new(AtomicU64::new(0));
    let received_msgs = Arc::new(AtomicU64::new(0));
    let failures = Arc::new(AtomicU64::new(0));
    // Microseconds each event / each answer of the store / each answer to a blow took.
    let latency = Arc::new(Mutex::new([Vec::<u32>::new(), Vec::new(), Vec::new()]));
    // Measure only once everyone is in (the first seconds are joins and welcomes).
    let warmup = Duration::from_secs(3);
    let start = Instant::now();
    let (from, end) = (start + warmup, start + warmup + Duration::from_secs(secs));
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
            tokio::time::sleep(Duration::from_millis(i as u64 * 20)).await;
            let took = latency.clone();
            let on = move |m: &ServerMsg, bytes: usize| {
                let now = Instant::now();
                if now < from || now >= end {
                    return;
                }
                let us = (now - start).as_micros() as u64;
                match m {
                    ServerMsg::Event {
                        event: GameEvent::Chat { text },
                        ..
                    } => {
                        let sent = text.parse().unwrap_or(us);
                        took.lock().unwrap()[0].push((us - sent) as u32);
                    }
                    ServerMsg::StoreAnswer { id, .. } => {
                        // (The id is the moment it was sent, and who sent it.)
                        took.lock().unwrap()[1].push((us - (id >> 8)) as u32);
                    }
                    _ => {}
                }
                received.fetch_add(bytes as u64, Ordering::Relaxed);
                received_msgs.fetch_add(1, Ordering::Relaxed);
            };
            let Some(mut bot) = Bot::join(&url, "crowd", i, on).await else {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            };
            let mut ok = bot.enter(zone).await;
            let idle = i % 3 == 2;
            let mut tick = common::every(50);
            let mut n: u64 = 0;
            while ok && Instant::now() < end {
                tick.tick().await;
                n += 1;
                ok = bot.plays(idle).await;
                // At the giant's landing one calls it and rings the bell, as soon as all are there.
                if ok && i == 0 && zone == "lowest_landing" && (n == 20 || n == 40) {
                    let act = if n == 20 { 1 } else { 2 };
                    let pos = [0.0; 2];
                    let ask = GameEvent::GiantAct { act, arg: 0, pos };
                    ok = bot.send(&ClientMsg::Event(ask)).await;
                }
                let us = start.elapsed().as_micros() as u64;
                if ok && !idle && n % 10 == (i as u64 % 10) {
                    let text = us.to_string();
                    ok = bot.send(&ClientMsg::Event(GameEvent::Chat { text })).await;
                }
                if ok && goods && n % 20 == (i as u64 % 20) {
                    let put = ClientMsg::Store(StoreReq {
                        id: us << 8 | (i as u64 + 1),
                        give: Goods {
                            items: vec![r#"{"def":901,"count":3}"#.into()],
                            coins: 5,
                        },
                        op: StoreOp::Put {
                            to: Place::Shared(format!("chest{}", n / 20 % 8)),
                            tag: "gift".into(),
                            note: String::new(),
                        },
                    });
                    ok = bot.send(&put).await;
                }
            }
            if !ok {
                failures.fetch_add(1, Ordering::Relaxed);
                return;
            }
            latency.lock().unwrap()[2].append(&mut bot.sees.lock().unwrap().answered);
            bot.leave().await;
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
    let what = [
        "event to the others",
        "goods to the answer",
        "blow to the answer",
    ];
    for (what, v) in what.iter().zip(took.iter_mut()) {
        if !v.is_empty() {
            println!("{what}: {}", spread(v));
        }
    }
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
