//! What the zones cost: a server of its own with so many zones that have so many players each, all of them
//! fighting.
//!
//! ```sh
//! cargo build --release -p coop-server --bin coop-server --example load
//! target/release/examples/load target/release/coop-server [ZONES PLAYERS]... [SECONDS]
//! ```
//!
//! Without numbers: 8 zones of 2, 4 of 8, 42 of 1, for 30 seconds each. (Under a minute of every run is
//! waiting.) All in one world: every level once, then rooms of dives. Reports CPU for each zone, milliseconds for
//! each step of one, memory for each, bytes for each player, and how long a blow waits for its answer. How long
//! steps take the server says itself (`RUST_LOG=zones=debug`).

mod common;

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::{Bot, proc_stats, spread};
use coop_protocol::LEVELS;
use coop_sim::sounding::RoomId;

/// The zone number `n` of a run.
fn zone(n: usize) -> String {
    match LEVELS.get(n) {
        Some(z) => (*z).to_owned(),
        None => RoomId::first(n as u32, 1).zone_id(),
    }
}

/// Stops the server, whatever happens.
struct Server(std::process::Child);

impl Drop for Server {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

async fn run(server: &str, zones: usize, players: usize, secs: u64) -> anyhow::Result<()> {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0")?;
        l.local_addr()?.port()
    };
    let log = std::env::temp_dir().join(format!("coop-load-{}.log", std::process::id()));
    let server = Command::new(server)
        .args(["--bind", "127.0.0.1", "--no-store", "--port"])
        .arg(port.to_string())
        .env("RUST_LOG", "warn,zones=debug")
        .env("NO_COLOR", "1")
        .stdout(std::fs::File::create(&log)?)
        .stderr(Stdio::null())
        .spawn()?;
    let server = Server(server);
    let pid = server.0.id();
    let url = format!("ws://127.0.0.1:{port}");
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            break;
        }
    }
    let (bytes, measuring) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let mut bots = Vec::new();
    for n in 0..zones * players {
        let (bytes, measuring) = (bytes.clone(), measuring.clone());
        let on = move |_: &_, len: usize| {
            if measuring.load(Ordering::Relaxed) {
                bytes.fetch_add(len as u64, Ordering::Relaxed);
            }
        };
        let bot = Bot::join(&url, "load", n, on).await;
        bots.push(bot.ok_or_else(|| anyhow::anyhow!("bot {n} can't join"))?);
    }
    // (Everybody is connected, and no zone runs yet.)
    tokio::time::sleep(Duration::from_secs(1)).await;
    let idle = proc_stats(pid);
    let warmup = Duration::from_secs(5);
    let end = Instant::now() + warmup + Duration::from_secs(secs);
    let mut tasks = Vec::new();
    for (n, mut bot) in bots.into_iter().enumerate() {
        tasks.push(tokio::spawn(async move {
            let mut ok = bot.enter(&zone(n / players)).await;
            // (Not all in the same instant.)
            tokio::time::sleep(Duration::from_millis(n as u64 * 7 % 50)).await;
            let mut tick = common::every(50);
            while ok && Instant::now() < end {
                tick.tick().await;
                ok = bot.plays(false).await;
            }
            let took = std::mem::take(&mut bot.sees.lock().unwrap().answered);
            bot.leave().await;
            (ok, took)
        }));
    }
    tokio::time::sleep(warmup).await;
    let logged = std::fs::read_to_string(&log)?.len();
    let (before, t) = (proc_stats(pid), Instant::now());
    measuring.store(true, Ordering::Relaxed);
    tokio::time::sleep(Duration::from_secs(secs).saturating_sub(Duration::from_millis(200))).await;
    measuring.store(false, Ordering::Relaxed);
    let (after, wall) = (proc_stats(pid), t.elapsed().as_secs_f64());
    let mut took = Vec::new();
    let mut lost = 0;
    for t in tasks {
        let (ok, mut t) = t.await?;
        lost += usize::from(!ok);
        took.append(&mut t);
    }
    println!("{zones} zones x {players} players, {secs} s, connections lost: {lost}");
    if let (Some(idle), Some(a), Some(b)) = (idle, before, after) {
        let cpu = (b.0 - a.0) / wall * 100.0;
        println!(
            "  cpu: {cpu:.1}% of one core, {:.2}% for each zone",
            cpu / zones as f64
        );
        println!(
            "  memory: {:.1} MiB with everybody connected, {:.1} MiB with the zones: {:.0} KiB for each",
            idle.1 as f64 / 1024.0,
            b.1 as f64 / 1024.0,
            (b.1 as f64 - idle.1 as f64) / zones as f64
        );
    }
    println!(
        "  received: {:.0} B/s for each player",
        bytes.load(Ordering::Relaxed) as f64 / wall / (zones * players) as f64
    );
    println!("  blow to its answer: {}", spread(&mut took));
    let log_text = std::fs::read_to_string(&log)?;
    for line in log_text[logged..].lines() {
        println!("  {}", line.split_once("zones: ").map_or(line, |l| l.1));
    }
    std::fs::remove_file(&log).ok();
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let server = args
        .first()
        .cloned()
        .unwrap_or_else(|| "target/release/coop-server".into());
    let n: Vec<usize> = args.iter().skip(1).filter_map(|v| v.parse().ok()).collect();
    let secs = if n.len() % 2 == 1 { n[n.len() - 1] } else { 30 };
    let mut runs: Vec<(usize, usize)> = n.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
    if runs.is_empty() {
        runs = vec![(8, 2), (4, 8), (42, 1)];
    }
    for (zones, players) in runs {
        run(&server, zones, players, secs as u64).await?;
    }
    Ok(())
}
