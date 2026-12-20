//! Relay server for coop-action-rpg.
//!
//! The server knows about *worlds* (keyed by a normalised join code, created on first join and
//! dropped when the last player leaves) and the players in them. It:
//! - hands each newcomer a snapshot of the world (players + last entity states),
//! - relays player/entity snapshots latest-wins and gameplay events reliably,
//! - designates one client per world as the entity *authority* and migrates that role when the
//!   authority leaves.
//!
//! It performs no gameplay validation: each client is trusted with its own character.

mod hub;
mod outbox;

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use coop_protocol::{
    ClientMsg, PROTOCOL_VERSION, RejectReason, ServerMsg, decode, encode, normalize_player_name,
    normalize_world_code,
};
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info, warn};

pub use hub::Hub;
use outbox::Outbox;

/// How long a fresh connection may take to send its `Hello`.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// Accepts connections on `listener` until `shutdown` resolves.
pub async fn serve(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
) -> anyhow::Result<()> {
    let hub = Arc::new(Hub::default());
    info!(addr = %listener.local_addr()?, "relay listening");
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => {
                info!("shutting down");
                return Ok(());
            }
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(v) => v,
                    Err(e) => {
                        warn!("accept failed: {e}");
                        continue;
                    }
                };
                let hub = hub.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(hub, stream, peer).await {
                        debug!(%peer, "connection ended with error: {e:#}");
                    }
                });
            }
        }
    }
}

fn encode_server(msg: &ServerMsg) -> Option<Vec<u8>> {
    match encode(msg) {
        Ok(b) => Some(b),
        Err(e) => {
            warn!("failed to encode server message: {e}");
            None
        }
    }
}

async fn handle_connection(
    hub: Arc<Hub>,
    stream: TcpStream,
    peer: SocketAddr,
) -> anyhow::Result<()> {
    stream.set_nodelay(true)?;
    let ws = tokio_tungstenite::accept_async(stream).await?;
    let (mut sink, mut source) = ws.split();

    // --- Handshake -------------------------------------------------------------------------
    let hello = tokio::time::timeout(HELLO_TIMEOUT, async {
        while let Some(frame) = source.next().await {
            match frame? {
                Message::Binary(bytes) => return Ok(Some(decode::<ClientMsg>(&bytes)?)),
                Message::Close(_) => return Ok(None),
                _ => continue,
            }
        }
        Ok::<_, anyhow::Error>(None)
    })
    .await??;

    let (name, world, appearance) = match hello {
        Some(ClientMsg::Hello {
            version,
            name,
            world,
            appearance,
        }) => {
            if version != PROTOCOL_VERSION {
                let reject = RejectReason::VersionMismatch {
                    server: PROTOCOL_VERSION,
                };
                if let Some(b) = encode_server(&ServerMsg::Rejected(reject)) {
                    sink.send(Message::Binary(b.into())).await?;
                }
                sink.close().await.ok();
                info!(%peer, version, "rejected: protocol version mismatch");
                return Ok(());
            }
            (name, world, appearance)
        }
        Some(_) => {
            if let Some(b) = encode_server(&ServerMsg::Rejected(RejectReason::NotJoined)) {
                sink.send(Message::Binary(b.into())).await?;
            }
            sink.close().await.ok();
            return Ok(());
        }
        None => return Ok(()),
    };

    let mut appearance = appearance;
    appearance.sanitize();
    let outbox = Arc::new(Outbox::default());
    let world = normalize_world_code(&world);
    let name = normalize_player_name(&name);
    let id = hub.join(&world, name.clone(), appearance, outbox.clone());
    info!(%peer, player = id.0, %name, %world, "joined");

    // --- Writer task -----------------------------------------------------------------------
    let writer_outbox = outbox.clone();
    let writer = tokio::spawn(async move {
        let mut batch = Vec::new();
        loop {
            let open = writer_outbox.drain_into(&mut batch).await;
            for bytes in batch.drain(..) {
                if sink.feed(Message::Binary(bytes)).await.is_err() {
                    return;
                }
            }
            if sink.flush().await.is_err() || !open {
                break;
            }
        }
        sink.close().await.ok();
    });

    // --- Reader loop -----------------------------------------------------------------------
    let result: anyhow::Result<()> = async {
        while let Some(frame) = source.next().await {
            let bytes = match frame? {
                Message::Binary(b) => b,
                Message::Close(_) => break,
                _ => continue,
            };
            let msg = match decode::<ClientMsg>(&bytes) {
                Ok(m) => m,
                Err(e) => {
                    debug!(player = id.0, "dropping undecodable message: {e}");
                    continue;
                }
            };
            match msg {
                ClientMsg::Leave => break,
                ClientMsg::Hello { .. } => {}
                other => hub.handle(&world, id, other),
            }
            if outbox.is_closed() {
                // Too far behind on reliable traffic; hub kicked us.
                break;
            }
        }
        Ok(())
    }
    .await;

    hub.leave(&world, id);
    outbox.close();
    writer.await.ok();
    info!(player = id.0, %world, "left");
    result
}
