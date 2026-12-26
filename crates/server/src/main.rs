#[cfg(feature = "lilypad")]
mod by_code;

use std::net::IpAddr;
use std::path::PathBuf;

use clap::Parser;
use coop_server::store::core::Known;
use coop_server::store::{Config, Store};
use coop_server::{Control, DevTools, Entrance, Hooks, Limits, Serving, serve_entrances};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

/// Server for coop-action-rpg: runs the worlds and passes on what players do.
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
    /// The same from one public address (0 = any number).
    #[arg(long, env = "COOP_CONNECTIONS_PER_ADDRESS", value_name = "COUNT", default_value_t = Limits::default().connections_per_address)]
    connections_per_address: usize,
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
    /// Players one world remembers; beyond that somebody who only looked in is forgotten.
    #[arg(long, env = "COOP_MAX_KNOWN_PLAYERS", value_name = "COUNT", default_value_t = Known::default().max)]
    max_known_players: usize,
    /// New players one world remembers within an hour (0 = any number).
    #[arg(long, env = "COOP_NEW_PLAYERS_PER_HOUR", value_name = "COUNT", default_value_t = Known::default().new_per_hour)]
    new_players_per_hour: usize,
    /// New worlds made within an hour (0 = any number).
    #[arg(long, env = "COOP_NEW_WORLDS_PER_HOUR", value_name = "COUNT", default_value_t = Limits::default().new_worlds_per_hour)]
    new_worlds_per_hour: u32,
    /// The same from one public address (0 = any number).
    #[arg(long, env = "COOP_NEW_WORLDS_PER_ADDRESS", value_name = "COUNT", default_value_t = Limits::default().new_worlds_per_address)]
    new_worlds_per_address: u32,
    /// Joins within a minute from one public address; further ones wait (0 = any number).
    #[arg(long, env = "COOP_JOINS_PER_ADDRESS", value_name = "COUNT", default_value_t = Limits::default().joins_per_address)]
    joins_per_address: u32,
    /// Events and requests read from one connection each second; more are read later (0 = any
    /// number). Every further 32 players in its world allow as many again.
    #[arg(long, env = "COOP_EVENTS_PER_SEC", value_name = "COUNT", default_value_t = Limits::default().events_per_sec)]
    events_per_sec: u32,
    /// The same in KB.
    #[arg(long, env = "COOP_EVENT_KB_PER_SEC", value_name = "KB", default_value_t = Limits::default().event_bytes_per_sec / 1024)]
    event_kb_per_sec: u32,
    /// Snapshots of the player read from one connection each second, likewise.
    #[arg(long, env = "COOP_STATES_PER_SEC", value_name = "COUNT", default_value_t = Limits::default().states_per_sec)]
    states_per_sec: u32,
    /// The same in KB.
    #[arg(long, env = "COOP_STATE_KB_PER_SEC", value_name = "KB", default_value_t = Limits::default().state_bytes_per_sec / 1024)]
    state_kb_per_sec: u32,
    /// Drop a player whose machine has not even answered a ping for this long (0 = never).
    #[arg(long, env = "COOP_SILENCE_SECS", value_name = "SECONDS", default_value_t = Limits::default().silence.as_secs())]
    silence_secs: u64,
    /// Lilypad server (`HOST:PORT/KEY`) through which friends can also join by a code, without any
    /// port forwarded; the log says the code. Empty or `off`: only by address.
    #[cfg(feature = "lilypad")]
    #[arg(long, env = "LILYPAD_SERVER", value_name = "ADDRESS")]
    lilypad_server: Option<String>,
    /// The key file that keeps the code the same, made if it is missing [default: `lilypad.key`
    /// in the worlds' folder]. Never for two servers at once.
    #[cfg(feature = "lilypad")]
    #[arg(long, env = "LILYPAD_IDENTITY", value_name = "FILE")]
    lilypad_identity: Option<std::ffi::OsString>,
    /// Let everybody in every world use the developer tools (spawn enemies, items, god mode...). Without
    /// this nobody can.
    #[arg(long, env = "COOP_ALLOW_DEV")]
    allow_dev: bool,
    /// For tests only: options of the simulation, as the game's own flags (`"--enemies=slime --all-elite"`).
    #[arg(
        long,
        env = "COOP_SIM_FLAGS",
        value_name = "FLAGS",
        default_value = "",
        hide_default_value = true,
        allow_hyphen_values = true
    )]
    sim_flags: String,
    /// Test hook: answer the handshake as a relay of this network version.
    #[arg(long, hide = true)]
    test_protocol_version: Option<u16>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // (The network library under Lilypad says much that is of no use to a host.)
    let usual = if cfg!(feature = "lilypad") {
        "info,iroh=error"
    } else {
        "info"
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(usual)),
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
    let limits = Limits {
        max_connections: args.max_connections,
        connections_per_address: args.connections_per_address,
        events_per_sec: args.events_per_sec,
        event_bytes_per_sec: args.event_kb_per_sec.saturating_mul(1024),
        states_per_sec: args.states_per_sec,
        state_bytes_per_sec: args.state_kb_per_sec.saturating_mul(1024),
        new_worlds_per_hour: args.new_worlds_per_hour,
        new_worlds_per_address: args.new_worlds_per_address,
        joins_per_address: args.joins_per_address,
        silence: std::time::Duration::from_secs(args.silence_secs),
    };
    #[cfg_attr(not(feature = "lilypad"), expect(unused_mut))]
    let mut entrances = vec![Entrance::by_address(listener)];
    // (After the folder is locked and the port ours: a second server started by mistake must not
    // go online with the key of the first.)
    #[cfg(feature = "lilypad")]
    let by_code = match tunnel_server(args.lilypad_server.as_deref()) {
        Some(server) => {
            let named = args.lilypad_identity.as_ref().filter(|p| !p.is_empty());
            let key = named
                .map(PathBuf::from)
                .or_else(|| Some(store.as_ref()?.dir().join("lilypad.key")));
            let (online, entrance) = by_code::open(server, key, args.max_connections).await?;
            entrances.push(entrance);
            Some(online)
        }
        None => None,
    };
    #[cfg(not(feature = "lilypad"))]
    if tunnel_server(std::env::var("LILYPAD_SERVER").ok().as_deref()).is_some() {
        warn!(
            "LILYPAD_SERVER is set, but this build can't be joined by a code: it lacks the \
             feature `lilypad` (docs/HOSTING.md)"
        );
    }
    let control = dev_tools(args.allow_dev);
    control.trip_by_flags(&args.sim_flags);
    let serving = Serving {
        entrances,
        limits,
        store,
        control,
        hooks: sim_flags(&args.sim_flags),
        ..Default::default()
    };
    let serve = serve_entrances(serving, shutdown_signal());
    #[cfg(feature = "lilypad")]
    if let Some(online) = by_code {
        return online.during(serve).await;
    }
    serve.await
}

fn dev_tools(allowed: bool) -> Control {
    let control = Control::default();
    if allowed {
        warn!("--allow-dev: everybody may use the developer tools in every world here");
        control.set_dev_tools(DevTools::Everyone);
    }
    control
}

fn sim_flags(flags: &str) -> Hooks {
    let hooks = Hooks::parse(flags.split_whitespace());
    if !flags.trim().is_empty() {
        warn!("--sim-flags, for tests only: {hooks:?}");
    }
    hooks
}

/// The Lilypad server asked for, if any.
fn tunnel_server(said: Option<&str>) -> Option<&str> {
    let said = said?.trim();
    (!said.is_empty() && !said.eq_ignore_ascii_case("off")).then_some(said)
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
        known: Known {
            max: args.max_known_players,
            new_per_hour: args.new_players_per_hour,
        },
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
