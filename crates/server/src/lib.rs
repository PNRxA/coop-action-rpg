//! Relay server for coop-action-rpg.
//!
//! The server knows about *worlds* (keyed by a normalised join code, created on first join and
//! kept in a [`store`], or dropped when the last player leaves) and the players in them. It:
//! - hands each newcomer a snapshot of the world (players + last entity states),
//! - relays player/entity snapshots latest-wins and gameplay events reliably,
//! - designates one client per world as the entity *authority* and migrates that role when the
//!   authority leaves.
//!
//! It performs no gameplay validation: each client is trusted with its own character.

mod hub;
mod interest;
mod outbox;
pub mod store;

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use coop_protocol::secure::{self, Seal};
use coop_protocol::{
    Binding, ClientMsg, PROTOCOL_VERSION, RejectReason, ServerMsg, decode, encode, hello_version,
    normalize_player_name, normalize_world_code,
};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info, warn};

pub use hub::Hub;
use outbox::Outbox;

static PLAIN_RELAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns interest management and snapshot bundling off (`--plain-relay`): every snapshot to
/// everyone in the zone, one message each, as before protocol v13. For measurements.
pub fn set_plain_relay(on: bool) {
    PLAIN_RELAY.store(on, std::sync::atomic::Ordering::Relaxed);
}

static ANNOUNCED_VERSION: std::sync::atomic::AtomicU16 =
    std::sync::atomic::AtomicU16::new(PROTOCOL_VERSION);

/// Test hook (`--test-protocol-version`, hidden): behave as a relay of another network version
/// in the handshake, so a client's "update your game / the server" message can be tested
/// end to end without an old build.
pub fn set_announced_version(v: u16) {
    ANNOUNCED_VERSION.store(v, std::sync::atomic::Ordering::Relaxed);
}

fn announced_version() -> u16 {
    ANNOUNCED_VERSION.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn plain_relay() -> bool {
    PLAIN_RELAY.load(std::sync::atomic::Ordering::Relaxed)
}

/// How long a fresh connection may take to send its `Hello`.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// How long shutdown waits for open connections to close cleanly before giving up on them.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// Largest WebSocket message (and frame) a client may send. The biggest legitimate one is an
/// authority's entity snapshot (a few KB); tungstenite's default (64 MiB) let one client make
/// the server buffer that much.
pub const MAX_MESSAGE_BYTES: usize = 256 * 1024;

/// Undecodable messages a connection may send before it is dropped (a wrong or broken client;
/// a few stray frames are tolerated).
const MAX_BAD_MESSAGES: u32 = 64;

/// Server limits (`serve_with`); `Limits::default()` is what `serve` uses.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Open connections at once (WebSocket and plain HTTP); further ones are closed at once.
    pub max_connections: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_connections: 1024,
        }
    }
}

/// Accepts connections on `listener` until `shutdown` resolves, then closes every open
/// connection (WebSocket close frame, so clients see "server closed the connection") and waits
/// up to [`SHUTDOWN_GRACE`] for them to finish.
///
/// Besides WebSocket upgrades, a plain `GET /health` (or `/healthz`) answers `200 ok` for
/// load balancers and container health checks; any other plain HTTP request gets a short
/// `426 Upgrade Required` text explaining what this port is.
pub async fn serve(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
) -> anyhow::Result<()> {
    serve_with(listener, shutdown, Limits::default()).await
}

/// [`serve`] with explicit [`Limits`].
pub async fn serve_with(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
    limits: Limits,
) -> anyhow::Result<()> {
    serve_stored(listener, shutdown, limits, None).await
}

/// How often changed zones are written and empty worlds put away.
const UPKEEP: Duration = Duration::from_secs(1);
/// How often worlds are checked for expiry (`store::Config::expire_days`).
const EXPIRY: Duration = Duration::from_secs(6 * 60 * 60);

/// [`serve_with`], keeping the worlds in `store` (`None`: a plain relay). Everything is on the
/// disk when it returns.
pub async fn serve_stored(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
    limits: Limits,
    store: Option<store::Store>,
) -> anyhow::Result<()> {
    serve_bound(listener, shutdown, limits, store, Binding::none()).await
}

/// [`serve_stored`] for a listener that players reach in a way of its own (a tunnel): only a
/// client that names exactly `binding` as its way gets in. The others take only those who came by
/// address ([`Binding::none`]).
pub async fn serve_bound(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
    limits: Limits,
    store: Option<store::Store>,
    binding: Binding,
) -> anyhow::Result<()> {
    let binding = Arc::new(binding);
    let store = store.map(Arc::new);
    let hub = Arc::new(Hub::new(store.clone()));
    if let Some(store) = &store {
        let weak = Arc::downgrade(&hub);
        store.on_written(move |w| {
            if let Some(hub) = weak.upgrade() {
                hub.written(w);
            }
        });
    }
    let slots = Arc::new(tokio::sync::Semaphore::new(limits.max_connections.max(1)));
    let (stop_tx, stop_rx) = watch::channel(false);
    let mut tasks = JoinSet::new();
    let mut upkeep = tokio::time::interval(UPKEEP);
    upkeep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut expiry = tokio::time::interval(EXPIRY);
    info!(addr = %listener.local_addr()?, "relay listening");
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(v) => v,
                    Err(e) => {
                        warn!("accept failed: {e}");
                        continue;
                    }
                };
                let Ok(slot) = slots.clone().try_acquire_owned() else {
                    warn!(%peer, max = limits.max_connections, "connection limit reached; refusing");
                    drop(stream);
                    continue;
                };
                let hub = hub.clone();
                let stop = stop_rx.clone();
                let binding = binding.clone();
                tasks.spawn(async move {
                    let _slot = slot;
                    if let Err(e) = handle_connection(hub, stream, peer, stop, &binding).await {
                        debug!(%peer, "connection ended with error: {e:#}");
                    }
                });
            }
            _ = upkeep.tick(), if store.is_some() => hub.upkeep(),
            _ = expiry.tick(), if store.is_some() => {
                let hub = hub.clone();
                tokio::spawn(async move { hub.expire().await });
            }
            // Reap finished connection tasks so the set does not grow forever.
            Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
        }
    }
    drop(listener);
    let open = tasks.len();
    info!(open, players = hub.player_count(), "shutting down");
    stop_tx.send(true).ok();
    let drained = tokio::time::timeout(SHUTDOWN_GRACE, async {
        while tasks.join_next().await.is_some() {}
    })
    .await;
    if drained.is_err() {
        warn!(
            left = tasks.len(),
            "connections still open after the grace period; dropping them"
        );
        tasks.shutdown().await;
    }
    if let Some(store) = store {
        hub.upkeep();
        tokio::task::spawn_blocking(move || store.close()).await?;
    }
    info!("shut down");
    Ok(())
}

/// What a fresh TCP connection turned out to be, from a peek at its request head.
#[derive(Debug, PartialEq, Eq)]
enum Probe {
    /// A WebSocket upgrade (or something we let tungstenite judge).
    WebSocket,
    /// A plain HTTP request for the health check path.
    Health,
    /// Some other plain HTTP request (a browser, a scanner...).
    OtherHttp,
}

/// Classifies a request head (bytes up to the blank line, possibly truncated).
fn classify_request(head: &[u8]) -> Probe {
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let mut lines = text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let (Some(method), Some(path)) = (parts.next(), parts.next()) else {
        return Probe::WebSocket;
    };
    let upgrade = lines.any(|l| {
        l.split_once(':')
            .is_some_and(|(k, v)| k.trim() == "upgrade" && v.contains("websocket"))
    });
    if upgrade || !matches!(method, "get" | "head") {
        return Probe::WebSocket;
    }
    let path = path.split('?').next().unwrap_or_default();
    if path == "/health" || path == "/healthz" {
        Probe::Health
    } else {
        Probe::OtherHttp
    }
}

/// Peeks (without consuming) at the start of the stream until the HTTP request head is
/// complete, the buffer is full or the peer stops sending.
async fn peek_head(stream: &TcpStream) -> std::io::Result<Vec<u8>> {
    let mut buf = vec![0u8; 2048];
    let mut last = 0;
    loop {
        let n = stream.peek(&mut buf).await?;
        let complete = buf[..n].windows(4).any(|w| w == b"\r\n\r\n");
        if n == 0 || complete || n == buf.len() {
            buf.truncate(n);
            return Ok(buf);
        }
        if n == last {
            // `peek` returns at once while data is buffered; wait a little for the rest.
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        last = n;
    }
}

async fn answer_http(mut stream: TcpStream, status: &str, body: &str) -> anyhow::Result<()> {
    // Read (and discard) the request so closing does not reset the connection under the reply.
    let mut scratch = [0u8; 2048];
    let _ = tokio::time::timeout(Duration::from_millis(50), stream.read(&mut scratch)).await;
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(reply.as_bytes()).await?;
    stream.shutdown().await.ok();
    Ok(())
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

/// Says why, and closes. (`seal`: once the handshake is through, this has a tag too.)
async fn reject(
    sink: &mut (impl futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin),
    seal: Option<&mut Seal>,
    why: RejectReason,
) -> anyhow::Result<()> {
    if let Some(b) = encode_server(&ServerMsg::Rejected(why)) {
        let b = match seal {
            Some(s) => s.seal(&b),
            None => b,
        };
        sink.send(Message::Binary(b.into())).await?;
    }
    sink.close().await.ok();
    Ok(())
}

async fn handle_connection(
    hub: Arc<Hub>,
    stream: TcpStream,
    peer: SocketAddr,
    mut stop: watch::Receiver<bool>,
    binding: &Binding,
) -> anyhow::Result<()> {
    stream.set_nodelay(true)?;
    let head = tokio::time::timeout(HELLO_TIMEOUT, peek_head(&stream)).await??;
    match classify_request(&head) {
        Probe::WebSocket => {}
        Probe::Health => {
            let body = format!("ok\nplayers {}\n", hub.player_count());
            return answer_http(stream, "200 OK", &body).await;
        }
        Probe::OtherHttp => {
            let body = "This is a coop-action-rpg relay server. Enter this address in the game \
                        (ws://host:port, or wss://host behind a TLS proxy) to play.\n";
            return answer_http(stream, "426 Upgrade Required", body).await;
        }
    }
    let config = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES))
        // The 128 KiB default is allocated per connection up front; frames are small.
        .read_buffer_size(16 * 1024)
        .write_buffer_size(16 * 1024);
    let ws = tokio::time::timeout(
        HELLO_TIMEOUT,
        tokio_tungstenite::accept_async_with_config(stream, Some(config)),
    )
    .await??;
    let (mut sink, mut source) = ws.split();

    // --- Handshake -------------------------------------------------------------------------
    let hello = tokio::time::timeout(HELLO_TIMEOUT, async {
        while let Some(frame) = source.next().await {
            match frame? {
                // The version first: another version's `Hello` may not decode as a whole, and its
                // player should read that, not "connection lost".
                Message::Binary(bytes) => match hello_version(&bytes) {
                    Some(v) if v != announced_version() => return Ok(Some(Err(v))),
                    _ => return Ok(Some(Ok((decode::<ClientMsg>(&bytes)?, bytes)))),
                },
                Message::Close(_) => return Ok(None),
                _ => continue,
            }
        }
        Ok::<_, anyhow::Error>(None)
    })
    .await??;

    let (hello, hello_frame) = match hello {
        Some(Ok(m)) => m,
        Some(Err(version)) => {
            info!(%peer, version, "rejected: protocol version mismatch");
            let server = announced_version();
            return reject(&mut sink, None, RejectReason::VersionMismatch { server }).await;
        }
        None => return Ok(()),
    };
    let ClientMsg::Hello {
        name,
        world,
        mut appearance,
        who,
        ..
    } = hello
    else {
        return reject(&mut sink, None, RejectReason::NotJoined).await;
    };
    if !binding.accepts(&who.binding) {
        info!(%peer, theirs = ?who.binding, "rejected: not the way into this server");
        return reject(&mut sink, None, RejectReason::WrongWay).await;
    }
    // (From here on `coop_protocol::secure` says what happens and why.)
    let mut channel = None;
    if let Some(key) = &who.key {
        // Is it theirs? (A key alone could be another's, heard at another server.)
        if who.session == [0; 32] {
            info!(%peer, "rejected: a key without one for the connection");
            return reject(&mut sink, None, RejectReason::NotJoined).await;
        }
        let asking = secure::Asking::new()?;
        sink.send(Message::Binary(asking.prove().to_vec().into()))
            .await?;
        let answer = tokio::time::timeout(HELLO_TIMEOUT, async {
            while let Some(frame) = source.next().await {
                if let Message::Binary(b) = frame? {
                    return Ok(decode::<ClientMsg>(&b).ok());
                }
            }
            Ok::<_, anyhow::Error>(None)
        })
        .await??;
        let Some(mut ch) = asking.agree(&hello_frame, &who.session) else {
            info!(%peer, "rejected: no usable key for the connection");
            return reject(&mut sink, None, RejectReason::NotJoined).await;
        };
        if !matches!(answer, Some(ClientMsg::Proof(p)) if key.proves(&ch.transcript, &p)) {
            info!(%peer, "rejected: no proof of the key");
            return reject(&mut sink, Some(&mut ch.seal), RejectReason::NotJoined).await;
        }
        channel = Some(ch);
    }
    drop(hello_frame);
    let transcript = channel.as_ref().map(|c| c.transcript);
    let (mut seal, mut open) = channel.map(|c| (c.seal, c.open)).unzip();
    appearance.sanitize();
    let outbox = Arc::new(Outbox::default());
    let world = normalize_world_code(&world);
    let name = normalize_player_name(&name);
    let password = Some(who.password.0).filter(|p| !p.is_empty());
    let key_hash = who.key.map(|k| k.hash());
    let mut tries = 0;
    let id = loop {
        let wanted = hub.open(&world).await;
        // (Hashing a password takes a while on purpose; one at a time, so that a stranger who
        // tries many can't keep the machine from relaying.)
        let (checked, new_password) = if wanted.is_none() && password.is_none() {
            (Ok(None), None)
        } else {
            static HASHING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
            let _one_at_a_time = HASHING.acquire().await;
            let password = password.clone().filter(|_| hub.keeps());
            tokio::task::spawn_blocking(move || match (wanted, password) {
                (Some(w), Some(p)) if w.matches(&p) => (Ok(Some(w)), None),
                (Some(_), p) => (Err(p.is_some()), None),
                (None, Some(p)) if p.len() <= store::password::MAX_LEN => {
                    (Ok(None), Some(store::password::Stored::new(&p)))
                }
                (None, _) => (Ok(None), None),
            })
            .await?
        };
        let checked = match checked {
            Ok(c) => c,
            Err(given) => {
                info!(%peer, %world, given, "rejected: password");
                return reject(&mut sink, seal.as_mut(), RejectReason::Password { given }).await;
            }
        };
        let newcomer = hub::Newcomer {
            name: name.clone(),
            appearance: appearance.clone(),
            key_hash,
            character: who.character,
            transcript,
        };
        match hub.join(
            &world,
            newcomer,
            outbox.clone(),
            checked.as_ref(),
            new_password,
        ) {
            Ok(id) => break id,
            // Put away, or given a password, since it was opened: once more.
            Err(e) if tries < 10 => {
                debug!(%world, "join again: {e:?}");
                tries += 1;
            }
            Err(e) => anyhow::bail!("can't join {world}: {e:?}"),
        }
    };
    info!(%peer, player = id.0, %name, %world, "joined");

    // --- Writer task -----------------------------------------------------------------------
    let writer_outbox = outbox.clone();
    let writer = tokio::spawn(async move {
        let mut batch = Vec::new();
        loop {
            let open = writer_outbox.drain_into(&mut batch).await;
            for bytes in batch.drain(..) {
                // (Here and not earlier: one frame goes to many, each with keys of their own.)
                let bytes = match &mut seal {
                    Some(s) => s.seal(&bytes).into(),
                    None => bytes,
                };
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
        let mut bad = 0u32;
        loop {
            let frame = tokio::select! {
                frame = source.next() => frame,
                _ = stop.wait_for(|s| *s) => break,
            };
            let Some(frame) = frame else { break };
            let bytes = match frame? {
                Message::Binary(b) => b,
                Message::Close(_) => break,
                _ => continue,
            };
            let bytes = match &mut open {
                Some(o) => {
                    let Some(b) = o.open(&bytes) else {
                        warn!(
                            player = id.0,
                            "a frame that isn't the player's; disconnecting"
                        );
                        break;
                    };
                    b
                }
                None => &bytes[..],
            };
            let msg = match decode::<ClientMsg>(bytes) {
                Ok(m) => m,
                Err(e) => {
                    bad += 1;
                    debug!(player = id.0, bad, "dropping undecodable message: {e}");
                    if bad > MAX_BAD_MESSAGES {
                        warn!(
                            player = id.0,
                            "too many undecodable messages; disconnecting"
                        );
                        break;
                    }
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

#[cfg(test)]
mod tests {
    use super::{Probe, classify_request};

    #[test]
    fn classifies_request_heads() {
        let ws = b"GET / HTTP/1.1\r\nHost: a\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n";
        assert_eq!(classify_request(ws), Probe::WebSocket);
        let ws_health = b"GET /health HTTP/1.1\r\nUPGRADE: WebSocket\r\n\r\n";
        assert_eq!(classify_request(ws_health), Probe::WebSocket);
        assert_eq!(
            classify_request(b"GET /health HTTP/1.1\r\nHost: a\r\n\r\n"),
            Probe::Health
        );
        assert_eq!(
            classify_request(b"HEAD /healthz?x=1 HTTP/1.1\r\n\r\n"),
            Probe::Health
        );
        assert_eq!(
            classify_request(b"GET /index.html HTTP/1.1\r\n\r\n"),
            Probe::OtherHttp
        );
        // Garbage or non-GET requests are left to the WebSocket handshake to reject.
        assert_eq!(classify_request(b""), Probe::WebSocket);
        assert_eq!(classify_request(b"\x16\x03\x01"), Probe::WebSocket);
        assert_eq!(
            classify_request(b"POST / HTTP/1.1\r\n\r\n"),
            Probe::WebSocket
        );
    }
}
