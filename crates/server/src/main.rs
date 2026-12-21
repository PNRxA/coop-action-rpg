use std::net::IpAddr;

use clap::Parser;
use tracing::info;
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
    let listener = tokio::net::TcpListener::bind((args.bind, args.port)).await?;
    let limits = coop_server::Limits {
        max_connections: args.max_connections,
    };
    coop_server::serve_with(listener, shutdown_signal(), limits).await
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
