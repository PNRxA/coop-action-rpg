//! End-to-end test: real server on a random port, real WebSocket clients.

use std::time::Duration;

use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct TestClient {
    ws: Ws,
}

impl TestClient {
    async fn join(addr: &str, name: &str, world: &str) -> (Self, Welcome) {
        let (ws, _) = connect_async(format!("ws://{addr}"))
            .await
            .expect("connect");
        let mut c = Self { ws };
        c.send(ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: name.into(),
            world: world.into(),
            appearance: Appearance::default(),
        })
        .await;
        match c.recv().await {
            ServerMsg::Welcome(w) => (c, w),
            other => panic!("expected welcome, got {other:?}"),
        }
    }

    async fn send(&mut self, msg: ClientMsg) {
        self.ws
            .send(Message::Binary(encode(&msg).unwrap().into()))
            .await
            .unwrap();
    }

    async fn recv(&mut self) -> ServerMsg {
        loop {
            let frame = tokio::time::timeout(Duration::from_secs(5), self.ws.next())
                .await
                .expect("timed out waiting for server message")
                .expect("stream ended")
                .expect("ws error");
            if let Message::Binary(b) = frame {
                return decode(&b).unwrap();
            }
        }
    }

    /// Receives until `pred` matches, skipping unrelated messages.
    async fn recv_until(&mut self, mut pred: impl FnMut(&ServerMsg) -> bool) -> ServerMsg {
        loop {
            let m = self.recv().await;
            if pred(&m) {
                return m;
            }
        }
    }
}

async fn start_server() -> (String, tokio::sync::oneshot::Sender<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(coop_server::serve(listener, async {
        rx.await.ok();
    }));
    (addr, tx)
}

fn state_at(x: f32) -> PlayerState {
    PlayerState {
        pos: [x, 0.0],
        facing: 1,
        hp: 10,
        max_hp: 10,
        ..Default::default()
    }
}

#[tokio::test]
async fn drop_in_relay_and_authority_migration() {
    let (addr, _shutdown) = start_server().await;

    // A creates the world and becomes authority.
    let (mut a, wa) = TestClient::join(&addr, "Alice", "Test World").await;
    assert_eq!(wa.world, "test-world");
    assert_eq!(wa.authority, wa.your_id);
    assert!(wa.players.is_empty());

    // A reports a state and some entities before anyone else is there.
    a.send(ClientMsg::State(state_at(5.0))).await;
    a.send(ClientMsg::EntityStates(vec![EntityState {
        id: EntityId(1),
        kind: 0,
        hp: 9,
        ..Default::default()
    }]))
    .await;
    // Give the server a moment to process before B joins (ordering across connections).
    tokio::time::sleep(Duration::from_millis(100)).await;

    // B drops in: snapshot contains A with A's last state, and the entity snapshot.
    let (mut b, wb) = TestClient::join(&addr, "Bob", "test-world").await;
    assert_eq!(wb.authority, wa.your_id);
    assert_eq!(wb.players.len(), 1);
    assert_eq!(wb.players[0].id, wa.your_id);
    assert_eq!(wb.players[0].name, "Alice");
    assert_eq!(wb.players[0].state, Some(state_at(5.0)));
    assert_eq!(wb.entities.len(), 1);
    assert_eq!(wb.entities[0].hp, 9);

    // A is told about B.
    match a.recv().await {
        ServerMsg::PlayerJoined(info) => assert_eq!(info.id, wb.your_id),
        other => panic!("expected PlayerJoined, got {other:?}"),
    }

    // C joins a *different* world and must not see A/B traffic.
    let (mut c_other, wc_other) = TestClient::join(&addr, "Cleo", "elsewhere").await;
    assert!(wc_other.players.is_empty());
    assert_eq!(wc_other.authority, wc_other.your_id);

    // D joins the same world as A and B.
    let (mut d, wd) = TestClient::join(&addr, "Dan", "test-world").await;
    assert_eq!(wd.players.len(), 2);

    // State relay B -> A, D (latest-wins: send several, the last one must arrive).
    for x in 1..=5 {
        b.send(ClientMsg::State(state_at(x as f32))).await;
    }
    for client in [&mut a, &mut d] {
        let mut last = None;
        while last != Some(5.0) {
            if let ServerMsg::PlayerState { id, state } = client
                .recv_until(|m| matches!(m, ServerMsg::PlayerState { .. }))
                .await
            {
                assert_eq!(id, wb.your_id);
                last = Some(state.pos[0]);
            }
        }
    }

    // Reliable event relay D -> others, not echoed to sender.
    d.send(ClientMsg::Event(GameEvent::Chat {
        text: "hello".into(),
    }))
    .await;
    for client in [&mut a, &mut b] {
        match client
            .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
            .await
        {
            ServerMsg::Event { from, event } => {
                assert_eq!(from, wd.your_id);
                assert_eq!(
                    event,
                    GameEvent::Chat {
                        text: "hello".into()
                    }
                );
            }
            _ => unreachable!(),
        }
    }

    // Non-authority entity states are not relayed; authority's are.
    b.send(ClientMsg::EntityStates(vec![EntityState::default()]))
        .await;
    a.send(ClientMsg::EntityStates(vec![EntityState {
        id: EntityId(7),
        ..Default::default()
    }]))
    .await;
    match d
        .recv_until(|m| matches!(m, ServerMsg::EntityStates { .. }))
        .await
    {
        ServerMsg::EntityStates { from, states } => {
            assert_eq!(from, wa.your_id);
            assert_eq!(states[0].id, EntityId(7));
        }
        _ => unreachable!(),
    }

    // A (authority) drops: B and D get PlayerLeft, then authority migrates to B (oldest).
    drop(a);
    for client in [&mut b, &mut d] {
        let left = client
            .recv_until(|m| matches!(m, ServerMsg::PlayerLeft { .. }))
            .await;
        assert_eq!(left, ServerMsg::PlayerLeft { id: wa.your_id });
        let auth = client
            .recv_until(|m| matches!(m, ServerMsg::AuthorityChanged { .. }))
            .await;
        assert_eq!(
            auth,
            ServerMsg::AuthorityChanged {
                authority: wb.your_id
            }
        );
    }

    // New authority's entity states are now relayed.
    b.send(ClientMsg::EntityStates(vec![EntityState {
        id: EntityId(8),
        ..Default::default()
    }]))
    .await;
    match d
        .recv_until(|m| matches!(m, ServerMsg::EntityStates { .. }))
        .await
    {
        ServerMsg::EntityStates { from, .. } => assert_eq!(from, wb.your_id),
        _ => unreachable!(),
    }

    // The other world saw none of this (only its own traffic, which is nothing).
    let quiet = tokio::time::timeout(Duration::from_millis(200), c_other.ws.next()).await;
    assert!(quiet.is_err(), "other world received traffic: {quiet:?}");
}

#[tokio::test]
async fn version_mismatch_is_rejected() {
    let (addr, _shutdown) = start_server().await;
    let (ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
    let mut c = TestClient { ws };
    c.send(ClientMsg::Hello {
        version: PROTOCOL_VERSION + 1,
        name: "x".into(),
        world: "w".into(),
        appearance: Appearance::default(),
    })
    .await;
    assert_eq!(
        c.recv().await,
        ServerMsg::Rejected(RejectReason::VersionMismatch {
            server: PROTOCOL_VERSION
        })
    );
}

#[tokio::test]
async fn appearance_changes_are_broadcast_and_in_snapshots() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, _) = TestClient::join(&addr, "A", "looks").await;
    let (mut b, wb) = TestClient::join(&addr, "B", "looks").await;
    a.recv_until(|m| matches!(m, ServerMsg::PlayerJoined(_)))
        .await;

    let mut look = Appearance::default();
    look.skin = Rgba8::rgb(10, 20, 30);
    look.set(Slot::Cape, Some(PartRef::new(2, Rgba8::rgb(200, 0, 0))));
    b.send(ClientMsg::SetAppearance(look.clone())).await;
    match a
        .recv_until(|m| matches!(m, ServerMsg::AppearanceChanged { .. }))
        .await
    {
        ServerMsg::AppearanceChanged { id, appearance } => {
            assert_eq!(id, wb.your_id);
            assert_eq!(appearance, look);
        }
        _ => unreachable!(),
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let (_c, wc) = TestClient::join(&addr, "C", "looks").await;
    let b_info = wc.players.iter().find(|p| p.id == wb.your_id).unwrap();
    assert_eq!(b_info.appearance, look);
}

/// Shared-combat traffic (protocol v2): hits reach every client (the authority applies them),
/// the authority's verdicts reach everyone, and — what lossless migration relies on — a leaving
/// authority's last verdicts are delivered before `PlayerLeft`/`AuthorityChanged`.
#[tokio::test]
async fn combat_events_and_migration_ordering() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "A", "arena").await;
    let (mut b, wb) = TestClient::join(&addr, "B", "arena").await;
    let (mut c, wc) = TestClient::join(&addr, "C", "arena").await;
    assert_eq!(wc.authority, wa.your_id);
    a.recv_until(|m| matches!(m, ServerMsg::PlayerJoined(p) if p.id == wc.your_id))
        .await;
    b.recv_until(|m| matches!(m, ServerMsg::PlayerJoined(p) if p.id == wc.your_id))
        .await;

    // C swings and hits entity 2: both A (authority) and B see it, from C.
    c.send(ClientMsg::Event(GameEvent::AttackStarted {
        dir: [1, 0],
        weapon: 2,
    }))
    .await;
    let hit = GameEvent::EntityHit {
        seq: 1,
        entity: EntityId(2),
        damage: 7,
        crit: false,
        knockback: [150.0, -90.0],
    };
    c.send(ClientMsg::Event(hit.clone())).await;
    for client in [&mut a, &mut b] {
        let m = client
            .recv_until(|m| {
                matches!(
                    m,
                    ServerMsg::Event {
                        event: GameEvent::EntityHit { .. },
                        ..
                    }
                )
            })
            .await;
        assert_eq!(
            m,
            ServerMsg::Event {
                from: wc.your_id,
                event: hit.clone()
            }
        );
    }

    // The authority resolves it, announces scaling, then leaves immediately.
    let resolved = GameEvent::HitResolved {
        attacker: wc.your_id,
        seq: 1,
        entity: EntityId(2),
        applied: true,
        damage: 7,
        crit: false,
        knockback: [150.0, -90.0],
        hp: 0,
        max_hp: 53,
        killed: true,
        kill_no: 1,
    };
    a.send(ClientMsg::Event(GameEvent::EnemyScale { players: 3 }))
        .await;
    a.send(ClientMsg::Event(resolved.clone())).await;
    a.send(ClientMsg::Leave).await;

    for client in [&mut b, &mut c] {
        // Order: scale, verdict, PlayerLeft, AuthorityChanged (to B, the oldest remaining).
        let m = client
            .recv_until(|m| {
                matches!(
                    m,
                    ServerMsg::Event {
                        event: GameEvent::EnemyScale { .. },
                        ..
                    }
                )
            })
            .await;
        assert_eq!(
            m,
            ServerMsg::Event {
                from: wa.your_id,
                event: GameEvent::EnemyScale { players: 3 }
            }
        );
        let mut seen_verdict = false;
        loop {
            match client.recv().await {
                ServerMsg::Event { event, .. } if event == resolved => seen_verdict = true,
                ServerMsg::PlayerLeft { id } => {
                    assert_eq!(id, wa.your_id);
                    assert!(
                        seen_verdict,
                        "verdict must arrive before the authority leaves"
                    );
                }
                ServerMsg::AuthorityChanged { authority } => {
                    assert!(seen_verdict);
                    assert_eq!(authority, wb.your_id);
                    break;
                }
                _ => {}
            }
        }
    }

    // Victim-authoritative player events and revive requests are relayed as-is.
    c.send(ClientMsg::Event(GameEvent::PlayerDowned {
        bleed_out: 15.0,
    }))
    .await;
    b.send(ClientMsg::Event(GameEvent::ReviveRequest {
        target: wc.your_id,
    }))
    .await;
    let m = b
        .recv_until(|m| {
            matches!(
                m,
                ServerMsg::Event {
                    event: GameEvent::PlayerDowned { .. },
                    ..
                }
            )
        })
        .await;
    assert!(matches!(m, ServerMsg::Event { from, .. } if from == wc.your_id));
    let m = c
        .recv_until(|m| {
            matches!(
                m,
                ServerMsg::Event {
                    event: GameEvent::ReviveRequest { .. },
                    ..
                }
            )
        })
        .await;
    assert_eq!(
        m,
        ServerMsg::Event {
            from: wb.your_id,
            event: GameEvent::ReviveRequest { target: wc.your_id }
        }
    );
}
