use std::net::IpAddr;
use std::path::PathBuf;

use clap::Parser;
use coop_server::store::{Config, Store};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

/// WebSocket relay server for coop-action-rpg.
///
/// Players connect with `ws://HOST:PORT` (or `wss://HOST` through a TLS reverse proxy).
/// `GET /health` on the same port answers `200 ok` for health checks.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Address to bind (`0.0.0.0` = all IPv4 interfaces, `::` = all interfaces).
    #[arg(long, env = "COOP_BIND", default_value = "0.0.0.0")]
    bind: IpAddr,
    /// TCP port to listen on.
    #[arg(long, short, env = "COOP_PORT", default_value_t = coop_protocol::DEFAULT_PORT)]
    port: u16,
    /// Instead of serving, ask the server on this machine's `--port` for `GET /health` and exit
    /// 0 if it answers 200 (for container health checks; the image has no curl).
    #[arg(long)]
    healthcheck: bool,
    /// Most connections served at once; more are refused.
    #[arg(long, env = "COOP_MAX_CONNECTIONS", default_value_t = 1024)]
    max_connections: usize,
    /// Relay every snapshot to everyone in the zone at full rate, unbundled (turns off the
    /// interest management; for bandwidth comparisons).
    #[arg(long, env = "COOP_PLAIN_RELAY")]
    plain_relay: bool,
    /// Folder the worlds are kept in [default: this user's data folder, see docs/HOSTING.md].
    /// The server doesn't start if it can't write there.
    #[arg(long, env = "COOP_DATA", value_name = "FOLDER")]
    data: Option<std::ffi::OsString>,
    /// Keep nothing on disk: a world is gone when its last player leaves.
    #[arg(long, env = "COOP_NO_STORE")]
    no_store: bool,
    /// Most worlds kept; further ones are played but not kept.
    #[arg(long, env = "COOP_MAX_WORLDS", default_value_t = 1000)]
    max_worlds: usize,
    /// Delete worlds nobody has visited for this many days (default: never).
    #[arg(long, env = "COOP_EXPIRE_DAYS", value_name = "DAYS")]
    expire_days: Option<u32>,
    /// Test hook: answer the handshake as a relay of this network version.
    #[arg(long, hide = true)]
    test_protocol_version: Option<u16>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let args = Args::parse();
    if args.healthcheck {
        return healthcheck(args.bind, args.port);
    }
    info!(
        version = env!("CARGO_PKG_VERSION"),
        protocol = coop_protocol::PROTOCOL_VERSION,
        "coop-server starting"
    );
    coop_server::set_plain_relay(args.plain_relay);
    if let Some(v) = args.test_protocol_version {
        coop_server::set_announced_version(v);
    }
    let store = open_store(&args)?;
    let listener = tokio::net::TcpListener::bind((args.bind, args.port)).await?;
    let limits = coop_server::Limits {
        max_connections: args.max_connections,
    };
    coop_server::serve_stored(listener, shutdown_signal(), limits, store).await
}

/// The store the settings ask for. A folder the host named must work; the default one need not:
/// a server that ran before without any still starts, and says what it lacks.
fn open_store(args: &Args) -> anyhow::Result<Option<Store>> {
    if args.no_store {
        info!("--no-store: worlds are not kept");
        return Ok(None);
    }
    let named = args
        .data
        .clone()
        .filter(|d| !d.is_empty())
        .map(PathBuf::from);
    let config = |dir: PathBuf| Config {
        max_worlds: args.max_worlds,
        expire_days: args.expire_days,
        ..Config::new(dir)
    };
    if let Some(dir) = named {
        return Store::open(config(dir)).map(Some);
    }
    let why = match default_data_dir() {
        Some(dir) => match Store::open(config(dir)) {
            Ok(s) => return Ok(Some(s)),
            Err(e) => format!("{e:#}"),
        },
        None => "this user has no data folder".to_owned(),
    };
    warn!(
        "WORLDS ARE NOT KEPT: {why}. Name a folder with --data (COOP_DATA), or say --no-store \
         if that is meant (docs/HOSTING.md)."
    );
    Ok(None)
}

/// Where worlds go when the host says nothing: `COOP_DATA_DEFAULT` (the Docker image sets it),
/// systemd's `StateDirectory`, else the user's data folder.
fn default_data_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if let Some(d) = var("COOP_DATA_DEFAULT") {
        return Some(d);
    }
    // (systemd separates several with colons; ours is one.)
    if let Some(d) = var("STATE_DIRECTORY") {
        return Some(d);
    }
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(base.join("coop-server"))
}

/// One blocking `GET /health` against the local server.
fn healthcheck(bind: IpAddr, port: u16) -> anyhow::Result<()> {
    use std::io::{Read, Write};
    use std::time::Duration;
    let host: IpAddr = match bind {
        IpAddr::V4(a) if a.is_unspecified() => [127, 0, 0, 1].into(),
        IpAddr::V6(a) if a.is_unspecified() => std::net::Ipv6Addr::LOCALHOST.into(),
        other => other,
    };
    let addr = std::net::SocketAddr::new(host, port);
    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    s.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut reply = String::new();
    s.read_to_string(&mut reply)?;
    if reply.starts_with("HTTP/1.1 200") {
        println!(
            "{}",
            reply
                .lines()
                .skip_while(|l| !l.is_empty())
                .skip(1)
                .collect::<Vec<_>>()
                .join(" ")
        );
        Ok(())
    } else {
        anyhow::bail!("unhealthy: {}", reply.lines().next().unwrap_or("no reply"))
    }
}

/// Resolves on Ctrl+C, or on SIGTERM (what `docker stop` and systemd send) on Unix.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => info!("Ctrl+C received"),
                    _ = term.recv() => info!("SIGTERM received"),
                }
            }
            Err(_) => {
                tokio::signal::ctrl_c().await.ok();
            }
        }
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await.ok();
        info!("Ctrl+C received");
    }
}
