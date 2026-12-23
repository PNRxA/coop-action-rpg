//! Operational behaviour: the plain-HTTP health check and graceful shutdown.

use std::time::Duration;

use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{connect_async, tungstenite::Message};

async fn start_server() -> (
    String,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<anyhow::Result<()>>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let handle = tokio::spawn(coop_server::serve(listener, async {
        rx.await.ok();
    }));
    (addr, tx, handle)
}

async fn http_get(addr: &str, path: &str) -> String {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nUser-Agent: test\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut out = String::new();
    tokio::time::timeout(Duration::from_secs(5), s.read_to_string(&mut out))
        .await
        .expect("http reply in time")
        .unwrap();
    out
}

#[tokio::test]
async fn health_check_and_plain_http() {
    let (addr, _stop, _h) = start_server().await;
    let health = http_get(&addr, "/health").await;
    assert!(health.starts_with("HTTP/1.1 200 OK"), "{health}");
    assert!(health.ends_with("ok\nplayers 0\n"), "{health}");
    let other = http_get(&addr, "/").await;
    assert!(other.starts_with("HTTP/1.1 426"), "{other}");

    // WebSocket clients still connect on the same port afterwards.
    let (mut ws, _) = connect_async(format!("ws://{addr}")).await.expect("ws");
    let hello = ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: "Ada".into(),
        world: "w".into(),
        appearance: Appearance::default(),
        who: Default::default(),
    };
    ws.send(Message::Binary(encode(&hello).unwrap().into()))
        .await
        .unwrap();
    let first = ws.next().await.unwrap().unwrap();
    let Message::Binary(b) = first else {
        panic!("expected binary, got {first:?}")
    };
    assert!(matches!(
        decode::<ServerMsg>(&b).unwrap(),
        ServerMsg::Welcome(_)
    ));
    let health = http_get(&addr, "/healthz").await;
    assert!(health.ends_with("players 1\n"), "{health}");
}

#[tokio::test]
async fn shutdown_closes_open_connections() {
    let (addr, stop, handle) = start_server().await;
    let (mut ws, _) = connect_async(format!("ws://{addr}")).await.expect("ws");
    let hello = ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: "Ada".into(),
        world: "w".into(),
        appearance: Appearance::default(),
        who: Default::default(),
    };
    ws.send(Message::Binary(encode(&hello).unwrap().into()))
        .await
        .unwrap();
    // Welcome (and party roster) arrive first.
    ws.next().await.unwrap().unwrap();

    stop.send(()).unwrap();
    // The client sees a close frame (or the end of the stream), well within the grace period.
    let closed = tokio::time::timeout(Duration::from_secs(3), async {
        while let Some(frame) = ws.next().await {
            match frame {
                Ok(Message::Close(_)) | Err(_) => return,
                Ok(_) => continue,
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "client was not disconnected on shutdown");
    tokio::time::timeout(Duration::from_secs(6), handle)
        .await
        .expect("serve returns after shutdown")
        .unwrap()
        .unwrap();
    // The port no longer accepts connections.
    assert!(TcpStream::connect(&addr).await.is_err());
}
