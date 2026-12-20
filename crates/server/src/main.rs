use std::net::IpAddr;

use clap::Parser;
use tracing_subscriber::EnvFilter;

/// WebSocket relay server for coop-action-rpg.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Address to bind.
    #[arg(long, env = "COOP_BIND", default_value = "0.0.0.0")]
    bind: IpAddr,
    /// TCP port to listen on.
    #[arg(long, short, env = "COOP_PORT", default_value_t = coop_protocol::DEFAULT_PORT)]
    port: u16,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let args = Args::parse();
    let listener = tokio::net::TcpListener::bind((args.bind, args.port)).await?;
    coop_server::serve(listener, async {
        tokio::signal::ctrl_c().await.ok();
    })
    .await
}
