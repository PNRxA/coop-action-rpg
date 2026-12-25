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
    // The port no longer accepts connections. (A program that another test starts at this very
    // moment holds a copy of it until it runs, or gets the same number.)
    for _ in 0..100 {
        if TcpStream::connect(&addr).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("still open");
}

/// Old worlds under a server.json without a secret (an old copy put back, or the first start
/// after an update): the log says what that means. Once.
#[tokio::test]
async fn a_new_key_for_old_worlds_is_said() {
    let dir = std::env::temp_dir().join(format!("coop-ops-key-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("worlds/w-home")).unwrap();
    std::fs::write(
        dir.join("server.json"),
        r#"{"format":1,"data":{"server_id":77}}"#,
    )
    .unwrap();
    for said in [true, false] {
        let log = dir.join("log");
        let mut server = std::process::Command::new(env!("CARGO_BIN_EXE_coop-server"))
            .args(["--bind", "127.0.0.1", "--port", "0", "--data"])
            .arg(&dir)
            .stdout(std::fs::File::create(&log).unwrap())
            .env("RUST_LOG", "info")
            // (Built with the feature `lilypad`, it would go online at the address of the shell.)
            .env("LILYPAD_SERVER", "off")
            .spawn()
            .unwrap();
        let mut text = String::new();
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            text = std::fs::read_to_string(&log).unwrap();
            if text.contains("relay listening") {
                break;
            }
        }
        server.kill().unwrap();
        server.wait().unwrap();
        assert!(text.contains("relay listening"), "{text}");
        assert_eq!(text.contains("had no secret"), said, "{text}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The packaged server can't be joined by a code, and says so to somebody who asks for it.
#[cfg(not(feature = "lilypad"))]
#[tokio::test]
async fn a_build_without_codes_says_so() {
    let log = std::env::temp_dir().join(format!("coop-ops-code-{}", std::process::id()));
    for (address, said) in [("lily.test:5459", true), ("", false), ("off", false)] {
        let mut server = std::process::Command::new(env!("CARGO_BIN_EXE_coop-server"))
            .args(["--bind", "127.0.0.1", "--port", "0", "--no-store"])
            .stdout(std::fs::File::create(&log).unwrap())
            .env("RUST_LOG", "info")
            .env("LILYPAD_SERVER", address)
            .spawn()
            .unwrap();
        let mut text = String::new();
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            text = std::fs::read_to_string(&log).unwrap();
            if text.contains("relay listening") {
                break;
            }
        }
        server.kill().unwrap();
        server.wait().unwrap();
        assert!(text.contains("relay listening"), "{text}");
        assert_eq!(text.matches("LILYPAD_SERVER").count(), said as usize);
    }
    std::fs::remove_file(&log).ok();
}

/// Whoever reads the log sees whether the developer tools are on, and what a test asked for.
#[tokio::test]
async fn the_log_says_who_may_use_the_developer_tools() {
    let log = std::env::temp_dir().join(format!("coop-ops-dev-{}", std::process::id()));
    for (args, env, said) in [
        (&[][..], "false", 0),
        (&["--allow-dev"], "false", 1),
        (
            &["--sim-flags", "--all-elite --enemies=shellgrub"],
            "true",
            1,
        ),
    ] {
        let mut server = std::process::Command::new(env!("CARGO_BIN_EXE_coop-server"))
            .args(["--bind", "127.0.0.1", "--port", "0", "--no-store"])
            .args(args)
            .stdout(std::fs::File::create(&log).unwrap())
            .env("RUST_LOG", "info")
            .env("LILYPAD_SERVER", "off")
            .env("COOP_ALLOW_DEV", env)
            .spawn()
            .unwrap();
        let mut text = String::new();
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            text = std::fs::read_to_string(&log).unwrap();
            if text.contains("relay listening") {
                break;
            }
        }
        server.kill().unwrap();
        server.wait().unwrap();
        assert!(text.contains("relay listening"), "{text}");
        assert_eq!(text.matches("--allow-dev").count(), said, "{text}");
        let asked = args.contains(&"--sim-flags");
        assert_eq!(text.contains("all_elite: true"), asked, "{text}");
    }
    std::fs::remove_file(&log).ok();
}
