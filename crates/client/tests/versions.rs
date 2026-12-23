//! Client and server of different network versions, with the handshake as each of them has it.
//! (A process of its own: the test hook is one for all servers of a process.)

use std::time::Duration;

use coop_client::net::{NetClient, NetEvent, version_refusal};
use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

fn hello(key: &PlayerKey) -> ClientMsg {
    ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: "Ann".into(),
        world: "w".into(),
        appearance: Appearance::default(),
        who: Identity {
            key: Some(key.public()),
            character: 1,
            ..Default::default()
        },
    }
}

#[tokio::test]
async fn either_side_being_older_is_said_plainly() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(coop_server::serve(l, std::future::pending()));
    let key = PlayerKey([1; 32]).for_world("w");
    for server in [PROTOCOL_VERSION - 1, PROTOCOL_VERSION + 1] {
        coop_server::set_announced_version(server);
        // This client, with a key: refused instead of being asked for the proof.
        let c = NetClient::connect_as(addr.clone(), hello(&key), Some(key));
        let ev = tokio::task::spawn_blocking(move || c.wait_event(Duration::from_secs(5)));
        let refusal = RejectReason::VersionMismatch { server };
        assert_eq!(
            ev.await.unwrap(),
            Some(NetEvent::Message(ServerMsg::Rejected(refusal)))
        );
        let text = version_refusal(server, PROTOCOL_VERSION);
        let who = if server > PROTOCOL_VERSION {
            "Update your game"
        } else {
            "host needs to update the server"
        };
        assert!(text.contains(who), "{text}");

        // A client whose `Hello` ends before the keys for the connection and the binding.
        let mut old = encode(&hello(&key)).unwrap();
        old.truncate(old.len() - 34);
        assert!(decode::<ClientMsg>(&old).is_err());
        let (mut ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
        ws.send(Message::Binary(old.into())).await.unwrap();
        let Some(Ok(Message::Binary(b))) = ws.next().await else {
            panic!("no answer");
        };
        // Byte for byte what every version since v14 reads.
        assert_eq!(b[..], [1, 0, server as u8]);
    }
}
