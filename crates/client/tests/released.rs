//! Released versions and this one refuse each other so that both players read who has to update. What the
//! released ones say here are their own bytes: written down from their own code (tags `v0.2.0` and `v0.3.0`),
//! and the refusals as their server programs sent them to a client of today.

use std::time::Duration;

use coop_client::net::{NetClient, NetEvent, version_refusal};
use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, connect_async, tungstenite::Message};

struct Released {
    protocol: u16,
    /// Its `Hello`: "Ann" to the world "w", with a player key, a password and a key for the connection.
    hello: &'static str,
    /// Its `WhichWorld`, which comes first from somebody with a join code.
    which: &'static str,
    /// Its server's answer to another version.
    refusal: &'static str,
}

const RELEASED: [Released; 2] = [
    // 0.2.0
    Released {
        protocol: 29,
        hello: "001d03416e6e0177e0ac82ff070101ffffffff00000002013c3c46ff00000003013c6eaaff0000000401\
                ffffffff0000000501462d1eff0000000701c8c8d2ff0000000901ffffffff00000001000000000000\
                000001ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c090270775311\
                e15c304092879d12db66f39681c37eb4c6066e1690278097a86f8a461914000000",
        which: "131d",
        refusal: "01001d",
    },
    // 0.3.0
    Released {
        protocol: 30,
        hello: "001e03416e6e0177e0ac82ff070101ffffffff00000002013c3c46ff00000003013c6eaaff0000000401\
                ffffffff0000000501462d1eff0000000701c8c8d2ff0000000901ffffffff00000001000000000000\
                000001ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c090270777522\
                b5b60162eb354e5c382b775f4f6e4793b14949f099e534ce01a7ebb6ea74000000",
        which: "131e",
        refusal: "01001e",
    },
];

fn bytes(hex: &str) -> Vec<u8> {
    let digits = hex.as_bytes().chunks(2);
    digits
        .map(|d| u8::from_str_radix(std::str::from_utf8(d).unwrap(), 16).unwrap())
        .collect()
}

#[tokio::test]
async fn a_released_game_is_told_that_it_is_too_old() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(coop_server::serve(l, std::future::pending()));
    for old in RELEASED {
        for first in [old.hello, old.which] {
            let first = bytes(first);
            assert_eq!(hello_version(&first), Some(old.protocol));
            let (mut ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
            ws.send(Message::Binary(first.into())).await.unwrap();
            let Some(Ok(Message::Binary(b))) = ws.next().await else {
                panic!("no answer to {}", old.protocol);
            };
            // (What both read as `Rejected(VersionMismatch { server: 31 })`.)
            assert_eq!(b[..], [1, 0, PROTOCOL_VERSION as u8]);
            let end = tokio::time::timeout(Duration::from_secs(5), ws.next()).await;
            let end = end.expect("left hanging");
            assert!(!matches!(end, Some(Ok(Message::Binary(_)))), "{end:?}");
        }
    }
}

#[tokio::test]
async fn a_released_server_is_said_to_be_too_old() {
    for old in RELEASED {
        for by_code in [false, true] {
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("ws://{}", l.local_addr().unwrap());
            let server = tokio::spawn(async move {
                let mut ws = accept_async(l.accept().await.unwrap().0).await.unwrap();
                let Some(Ok(Message::Binary(first))) = ws.next().await else {
                    panic!("nothing asked");
                };
                let no = Message::Binary(bytes(old.refusal).into());
                ws.send(no).await.unwrap();
                ws.close(None).await.ok();
                first
            });
            let key = PlayerKey([1; 32]).for_world("w");
            let hello = move || ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                name: "Ann".into(),
                world: "w".into(),
                appearance: Appearance::default(),
                who: Identity {
                    key: Some(key.public()),
                    character: 1,
                    ..Default::default()
                },
            };
            let c = if by_code {
                let greet = Box::new(move |_: &str| (hello(), Some(key)));
                NetClient::connect_by_code(url, String::new(), greet)
            } else {
                NetClient::connect_as(url, hello(), Some(key))
            };
            let said = tokio::task::spawn_blocking(move || c.wait_event(Duration::from_secs(5)));
            let refusal = RejectReason::VersionMismatch {
                server: old.protocol,
            };
            assert_eq!(
                said.await.unwrap(),
                Some(NetEvent::Message(ServerMsg::Rejected(refusal)))
            );
            let text = version_refusal(old.protocol, PROTOCOL_VERSION);
            assert!(text.contains("host needs to update the server"), "{text}");
            // Those servers look for the version behind number 0 or 19, and refuse any but their own.
            let first = server.await.unwrap();
            let number = if by_code { 19 } else { 0 };
            assert_eq!(first[..2], [number, PROTOCOL_VERSION as u8]);
        }
    }
}
