//! End-to-end test: real server on a random port, real WebSocket clients.

use std::time::Duration;

use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct TestClient {
    ws: Ws,
    /// Messages unpacked from a `ServerMsg::Bundle` (v13), not handed out yet.
    pending: std::collections::VecDeque<ServerMsg>,
}

impl TestClient {
    async fn join(addr: &str, name: &str, world: &str) -> (Self, Welcome) {
        let (ws, _) = connect_async(format!("ws://{addr}"))
            .await
            .expect("connect");
        let mut c = Self {
            ws,
            pending: Default::default(),
        };
        c.send(ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: name.into(),
            world: world.into(),
            appearance: Appearance::default(),
            who: Default::default(),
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

    /// The next message that isn't a zone's own word: this file is about what players say to each other
    /// (`zones.rs` is about the rest).
    async fn recv(&mut self) -> ServerMsg {
        loop {
            let m = self.recv_any().await;
            let zones = PlayerId::ZONE;
            if !matches!(m, ServerMsg::Event { from, .. } | ServerMsg::EntityStates { from, .. } if from == zones)
            {
                return m;
            }
        }
    }

    async fn recv_any(&mut self) -> ServerMsg {
        if let Some(m) = self.pending.pop_front() {
            return m;
        }
        loop {
            let frame = tokio::time::timeout(Duration::from_secs(5), self.ws.next())
                .await
                .expect("timed out waiting for server message")
                .expect("stream ended")
                .expect("ws error");
            if let Message::Binary(b) = frame {
                match decode(&b).unwrap() {
                    ServerMsg::Bundle { frames } => {
                        self.pending
                            .extend(frames.iter().map(|f| decode::<ServerMsg>(f).unwrap()));
                        if let Some(m) = self.pending.pop_front() {
                            return m;
                        }
                    }
                    m => return m,
                }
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
async fn drop_in_relay() {
    let (addr, _shutdown) = start_server().await;

    // A creates the world.
    let (mut a, wa) = TestClient::join(&addr, "Alice", "Test World").await;
    assert_eq!(wa.world, "test-world");
    assert_eq!(wa.authority, PlayerId::ZONE);
    assert!(wa.players.is_empty());

    // A reports a state before anyone else is there.
    a.send(ClientMsg::State(state_at(5.0))).await;
    // Give the server a moment to process before B joins (ordering across connections).
    tokio::time::sleep(Duration::from_millis(100)).await;

    // B drops in: the welcome has A with A's last state.
    let (mut b, wb) = TestClient::join(&addr, "Bob", "test-world").await;
    assert_eq!(wb.players.len(), 1);
    assert_eq!(wb.players[0].id, wa.your_id);
    assert_eq!(wb.players[0].name, "Alice");
    assert_eq!(wb.players[0].state, Some(state_at(5.0)));

    // A is told about B (after its own party roster from joining).
    match a
        .recv_until(|m| !matches!(m, ServerMsg::Party { .. }))
        .await
    {
        ServerMsg::PlayerJoined(info) => assert_eq!(info.id, wb.your_id),
        other => panic!("expected PlayerJoined, got {other:?}"),
    }

    // C joins a *different* world and must not see A/B traffic.
    let (mut c_other, wc_other) = TestClient::join(&addr, "Cleo", "elsewhere").await;
    assert!(wc_other.players.is_empty());
    // Its party roster lists only itself.
    match c_other
        .recv_until(|m| matches!(m, ServerMsg::Party { .. }))
        .await
    {
        ServerMsg::Party { members } => {
            assert_eq!(members.len(), 1);
            assert_eq!(members[0].id, wc_other.your_id);
        }
        _ => unreachable!(),
    }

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

    // What only a zone itself may say goes to nobody, whoever says it.
    let dead = GameEvent::EntityDied {
        entity: EntityId(1),
        pos: [0.0; 2],
        xp: 1000,
        seed: 1,
        kind: 1,
    };
    b.send(ClientMsg::EntityStates(vec![EntityState::default()]))
        .await;
    b.send(ClientMsg::Event(dead)).await;
    b.send(ClientMsg::Event(ping(1))).await;
    match d
        .recv_until(|m| matches!(m, ServerMsg::Event { .. } | ServerMsg::EntityStates { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, ping(1)),
        other => panic!("{other:?}"),
    }

    // A drops: B and D hear that they left, and nothing else changes.
    drop(a);
    for client in [&mut b, &mut d] {
        let left = client
            .recv_until(|m| matches!(m, ServerMsg::PlayerLeft { .. }))
            .await;
        assert_eq!(left, ServerMsg::PlayerLeft { id: wa.your_id });
    }

    // The other world saw none of this (only its own traffic, which is nothing).
    let quiet = tokio::time::timeout(Duration::from_millis(200), c_other.ws.next()).await;
    assert!(quiet.is_err(), "other world received traffic: {quiet:?}");
}

#[tokio::test]
async fn version_mismatch_is_rejected() {
    let (addr, _shutdown) = start_server().await;
    let (ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
    let mut c = TestClient {
        ws,
        pending: Default::default(),
    };
    c.send(ClientMsg::Hello {
        version: PROTOCOL_VERSION + 1,
        name: "x".into(),
        world: "w".into(),
        appearance: Appearance::default(),
        who: Default::default(),
    })
    .await;
    assert_eq!(
        c.recv().await,
        ServerMsg::Rejected(RejectReason::VersionMismatch {
            server: PROTOCOL_VERSION
        })
    );
}

/// The game sends more right behind its `Hello`. The connection still ends in good order, not with
/// a reset: that can take the answer along, on some systems and in a tunnel.
#[tokio::test]
async fn the_reason_arrives_though_the_client_goes_on_talking() {
    let (addr, _shutdown) = start_server().await;
    let (ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
    let mut c = TestClient {
        ws,
        pending: Default::default(),
    };
    c.send(ClientMsg::Hello {
        version: PROTOCOL_VERSION + 1,
        name: "x".into(),
        world: "w".into(),
        appearance: Appearance::default(),
        who: Default::default(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    c.send(ClientMsg::SetZone {
        zone: "hub".into(),
        visitor: Default::default(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(matches!(c.recv().await, ServerMsg::Rejected(_)));
    while let Some(m) = c.ws.next().await {
        assert!(m.is_ok(), "{m:?}");
    }
}

/// A client one or two versions behind is told the server's version and the
/// socket closes at once: its connect screen can say "update your game", it never hangs.
#[tokio::test]
async fn an_older_client_is_told_and_disconnected_not_left_hanging() {
    let (addr, _shutdown) = start_server().await;
    for older in [1, 2] {
        let (ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
        let mut c = TestClient {
            ws,
            pending: Default::default(),
        };
        c.send(ClientMsg::Hello {
            version: PROTOCOL_VERSION - older,
            name: "old".into(),
            world: "w".into(),
            appearance: Appearance::default(),
            who: Default::default(),
        })
        .await;
        assert_eq!(
            c.recv().await,
            ServerMsg::Rejected(RejectReason::VersionMismatch {
                server: PROTOCOL_VERSION
            })
        );
        // Then the relay closes the connection (a close frame or the end of the stream), soon.
        let end = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                match c.ws.next().await {
                    None | Some(Err(_)) => return true,
                    Some(Ok(m)) if m.is_close() => return true,
                    Some(Ok(_)) => continue,
                }
            }
        })
        .await;
        assert_eq!(end, Ok(true), "the refused client was left hanging");
    }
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

fn ping(kind: u8) -> GameEvent {
    GameEvent::Ping {
        pos: [0.0, 0.0],
        kind,
    }
}

async fn set_zone(c: &mut TestClient, zone: &str) -> ZoneWelcome {
    c.send(ClientMsg::SetZone {
        zone: zone.into(),
        visitor: Default::default(),
    })
    .await;
    match c
        .recv_until(|m| matches!(m, ServerMsg::ZoneWelcome(_)))
        .await
    {
        ServerMsg::ZoneWelcome(z) => z,
        _ => unreachable!(),
    }
}

/// Waits for a party roster that contains `who` in `zone`.
async fn party_zones(c: &mut TestClient, who: PlayerId, zone: &str) -> Vec<(PlayerId, String)> {
    loop {
        if let ServerMsg::Party { members } =
            c.recv_until(|m| matches!(m, ServerMsg::Party { .. })).await
            && members.iter().any(|m| m.id == who && m.zone == zone)
        {
            return members.into_iter().map(|m| (m.id, m.zone)).collect();
        }
    }
}

/// Protocol v3 zones: in-place zone changes on one connection, per-zone traffic, world-wide party roster,
/// shared prop state for newcomers.
#[tokio::test]
async fn zones_in_one_world() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "A", "realm").await;
    let za = set_zone(&mut a, "Hub").await;
    assert_eq!(za.zone, "hub", "zone ids are normalised");
    assert_eq!(za.authority, PlayerId::ZONE);
    assert!(za.players.is_empty());

    let (mut b, wb) = TestClient::join(&addr, "B", "realm").await;
    let zb = set_zone(&mut b, "hub").await;
    assert_eq!(zb.players.len(), 1);
    assert_eq!(zb.players[0].id, wa.your_id);
    a.recv_until(|m| matches!(m, ServerMsg::PlayerJoined(p) if p.id == wb.your_id))
        .await;

    // C goes to the cave: everyone's roster shows it, but A/B get no zone traffic from C.
    let (mut c, wc) = TestClient::join(&addr, "C", "realm").await;
    let zc = set_zone(&mut c, "cave").await;
    assert!(zc.players.is_empty());
    let roster = party_zones(&mut a, wc.your_id, "cave").await;
    assert_eq!(roster.len(), 3);
    assert!(roster.contains(&(wb.your_id, "hub".into())));

    // Shared prop state in the hub, remembered for later arrivals.
    a.send(ClientMsg::Event(GameEvent::PropChanged {
        id: "hub/gate0".into(),
        state: 1,
    }))
    .await;
    match b
        .recv_until(|m| {
            matches!(
                m,
                ServerMsg::Event {
                    event: GameEvent::PropChanged { .. },
                    ..
                }
            )
        })
        .await
    {
        ServerMsg::Event { from, .. } => assert_eq!(from, wa.your_id),
        _ => unreachable!(),
    }

    // A walks into the cave.
    let za2 = set_zone(&mut a, "cave").await;
    assert_eq!(za2.players.len(), 1);
    b.recv_until(|m| matches!(m, ServerMsg::PlayerLeft { id } if *id == wa.your_id))
        .await;
    // C sees A arrive in the cave.
    c.recv_until(|m| matches!(m, ServerMsg::PlayerJoined(p) if p.id == wa.your_id))
        .await;

    // Zone events stay in their zone: A only hears the cave.
    b.send(ClientMsg::Event(ping(2))).await;
    c.send(ClientMsg::Event(ping(1))).await;
    match a.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
        ServerMsg::Event { from, event } => {
            assert_eq!(from, wc.your_id, "A must not hear the hub any more");
            assert_eq!(event, ping(1));
        }
        _ => unreachable!(),
    }

    // A newcomer to the hub gets the shared gate state.
    let (mut d, _wd) = TestClient::join(&addr, "D", "realm").await;
    let zd = set_zone(&mut d, "hub").await;
    assert!(zd.props.contains(&("hub/gate0".to_owned(), 1)));

    // Chat is party-wide (all zones).
    d.send(ClientMsg::Event(GameEvent::Chat { text: "hi".into() }))
        .await;
    for client in [&mut a, &mut c] {
        client
            .recv_until(|m| {
                matches!(
                    m,
                    ServerMsg::Event {
                        event: GameEvent::Chat { .. },
                        ..
                    }
                )
            })
            .await;
    }
}

/// Protocol v5: ability casts, support pulses and heals are relayed in order within the zone, and players'
/// status masks survive the snapshot path (late joiner).
#[tokio::test]
async fn abilities_and_statuses_are_relayed() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Alice", "kit").await;
    set_zone(&mut a, "rootwound").await;
    let (mut b, _wb) = TestClient::join(&addr, "Bob", "kit").await;
    set_zone(&mut b, "rootwound").await;
    a.recv_until(|m| matches!(m, ServerMsg::PlayerJoined(_)))
        .await;

    // A casts a party heal; B heals itself and reports it.
    let cast = GameEvent::AbilityCast {
        ability: 6,
        pos: [10.0, 20.0],
        dir: [1.0, 0.0],
        windup: 0.35,
    };
    let pulse = GameEvent::SupportPulse {
        ability: 6,
        pos: [10.0, 20.0],
        radius: 112.0,
        heal_pct: 22,
        heal_bonus_pct: 5,
        status: 255,
        secs: 0.0,
        power: 0,
    };
    a.send(ClientMsg::Event(cast.clone())).await;
    a.send(ClientMsg::Event(pulse.clone())).await;
    for want in [cast, pulse] {
        let got = b.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await;
        assert_eq!(
            got,
            ServerMsg::Event {
                from: wa.your_id,
                event: want
            }
        );
    }
    let healed = GameEvent::PlayerHealed {
        amount: 7,
        hp: 21,
        by: Some(wa.your_id),
    };
    b.send(ClientMsg::Event(healed.clone())).await;
    match a.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
        ServerMsg::Event { event, .. } => assert_eq!(event, healed),
        other => panic!("{other:?}"),
    }

    // Status masks (and v7 total level / auras) ride on the snapshots and reach a late joiner.
    a.send(ClientMsg::State(PlayerState {
        status: 0b10_0000,
        total_level: 77,
        aura: 0b11,
        ..state_at(3.0)
    }))
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (mut c, _) = TestClient::join(&addr, "Cid", "kit").await;
    let zw = set_zone(&mut c, "rootwound").await;
    let alice = zw.players.iter().find(|p| p.id == wa.your_id).unwrap();
    assert_eq!(alice.state.unwrap().status, 0b10_0000);
    assert_eq!(alice.state.unwrap().total_level, 77);
    assert_eq!(alice.state.unwrap().aura, 0b11);
    // A skill level-up flourish is relayed like any event.
    a.send(ClientMsg::Event(GameEvent::SkillLevelUp {
        skill: 3,
        level: 12,
        combat: 9,
        total: 80,
    }))
    .await;
    let m = c
        .recv_until(|m| {
            matches!(
                m,
                ServerMsg::Event {
                    event: GameEvent::SkillLevelUp { .. },
                    ..
                }
            )
        })
        .await;
    assert!(matches!(
        m,
        ServerMsg::Event {
            event: GameEvent::SkillLevelUp { level: 12, .. },
            ..
        }
    ));
    // Professions (v9): gathering animation, loot pop and a camp-fire feast are relayed in the
    // zone like any event, in order.
    a.send(ClientMsg::Event(GameEvent::Gathering {
        node: "rootwound/node0".into(),
        skill: 19,
        active: true,
    }))
    .await;
    a.send(ClientMsg::Event(GameEvent::Gathered {
        node: "rootwound/node0".into(),
        item: 955,
        count: 2,
        rich: true,
    }))
    .await;
    a.send(ClientMsg::Event(GameEvent::CampFeast {
        feast: 1221,
        pos: [10.0, 20.0],
        radius: 150.0,
        secs: 300.0,
        power: 100,
    }))
    .await;
    let m = c
        .recv_until(|m| {
            matches!(
                m,
                ServerMsg::Event {
                    event: GameEvent::Gathering { .. },
                    ..
                }
            )
        })
        .await;
    assert!(matches!(
        m,
        ServerMsg::Event {
            event: GameEvent::Gathering { active: true, .. },
            ..
        }
    ));
    let m = c.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await;
    assert!(matches!(
        m,
        ServerMsg::Event {
            event: GameEvent::Gathered {
                count: 2,
                rich: true,
                ..
            },
            ..
        }
    ));
    let m = c.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await;
    assert!(matches!(
        m,
        ServerMsg::Event {
            event: GameEvent::CampFeast { feast: 1221, .. },
            ..
        }
    ));
}

async fn start_server_with(
    limits: coop_server::Limits,
) -> (String, tokio::sync::oneshot::Sender<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(coop_server::serve_with(
        listener,
        async {
            rx.await.ok();
        },
        limits,
    ));
    (addr, tx)
}

/// Robustness: garbage frames are ignored (the connection keeps working), an oversized
/// message closes only that connection, and a flood of garbage gets the sender dropped.
#[tokio::test]
async fn malformed_and_oversized_messages() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, _) = TestClient::join(&addr, "Alice", "robust").await;
    let (mut b, wb) = TestClient::join(&addr, "Bob", "robust").await;
    // A few undecodable frames, then a real message: still relayed.
    for junk in [vec![0xff; 3], vec![], vec![200, 1, 2, 3, 4, 5]] {
        a.ws.send(Message::Binary(junk.into())).await.unwrap();
    }
    a.ws.send(Message::Text("hello?".into())).await.unwrap();
    a.send(ClientMsg::Event(GameEvent::Chat {
        text: "still here".into(),
    }))
    .await;
    b.recv_until(|m| {
        matches!(m, ServerMsg::Event { event: GameEvent::Chat { text }, .. } if text == "still here")
    })
    .await;
    // An oversized message: that connection ends (A sees nothing more; B sees A leave).
    let big = vec![0u8; coop_server::MAX_MESSAGE_BYTES + 1024];
    let _ = a.ws.send(Message::Binary(big.into())).await;
    b.recv_until(|m| matches!(m, ServerMsg::PlayerLeft { .. }))
        .await;
    // A garbage flood from B ends B's connection too.
    let (mut c, _) = TestClient::join(&addr, "Cleo", "robust").await;
    for _ in 0..80 {
        if b.ws
            .send(Message::Binary(vec![0xff, 0xff].into()))
            .await
            .is_err()
        {
            break;
        }
    }
    c.recv_until(|m| matches!(m, ServerMsg::PlayerLeft { id } if *id == wb.your_id))
        .await;
}

/// Connections beyond the limit are refused; the ones already in keep working.
#[tokio::test]
async fn connection_limit() {
    let (addr, _shutdown) = start_server_with(coop_server::Limits {
        max_connections: 2,
        ..Default::default()
    })
    .await;
    let (mut a, _) = TestClient::join(&addr, "Alice", "full").await;
    let (_b, _) = TestClient::join(&addr, "Bob", "full").await;
    let third = tokio::time::timeout(
        Duration::from_secs(3),
        connect_async(format!("ws://{addr}")),
    )
    .await;
    assert!(
        !matches!(third, Ok(Ok(_))),
        "a third connection must be refused"
    );
    a.send(ClientMsg::Event(GameEvent::Chat { text: "ok".into() }))
        .await;
}

/// v14: trade steps go to their partner alone, in whichever zone they are.
#[tokio::test]
async fn trades_go_to_the_partner_in_any_zone() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Alice", "tr").await;
    set_zone(&mut a, "hub").await;
    let (mut b, wb) = TestClient::join(&addr, "Bob", "tr").await;
    set_zone(&mut b, "mines").await;
    let (mut c, _) = TestClient::join(&addr, "Cleo", "tr").await;
    set_zone(&mut c, "hub").await;
    let step = TradeStep::Sync {
        mine: 42,
        yours: 0,
        state: 1,
        reply: false,
    };
    a.send(ClientMsg::Event(GameEvent::Trade {
        to: wb.your_id,
        step: step.clone(),
    }))
    .await;
    // A ping after it, so Cleo has something to receive (and must not see the trade first).
    a.send(ClientMsg::Event(ping(0))).await;
    match b.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
        ServerMsg::Event { from, event } => {
            assert_eq!(from, wa.your_id);
            assert_eq!(
                event,
                GameEvent::Trade {
                    to: wb.your_id,
                    step
                }
            );
        }
        _ => unreachable!(),
    }
    match c.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
        ServerMsg::Event { event, .. } => assert_eq!(event, ping(0)),
        _ => unreachable!(),
    }
}

/// v30: asking for a duel and answering goes to that player alone, in any zone; what the fighters say
/// goes to everybody in their zone and nobody else.
#[tokio::test]
async fn duels_ask_one_and_tell_the_zone() {
    use coop_protocol::{DuelMsg, DuelRules};
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Alice", "duel").await;
    set_zone(&mut a, "hub").await;
    let (mut b, wb) = TestClient::join(&addr, "Bob", "duel").await;
    set_zone(&mut b, "mines").await;
    let (mut c, _) = TestClient::join(&addr, "Cleo", "duel").await;
    set_zone(&mut c, "hub").await;
    let ask = GameEvent::Duel {
        to: Some(wb.your_id),
        msg: DuelMsg::Ask {
            id: 5,
            rules: DuelRules {
                hits: true,
                best_of: 3,
                even: true,
            },
        },
    };
    let met = GameEvent::Duel {
        to: None,
        msg: DuelMsg::Met {
            id: 5,
            seq: 1,
            how: 0,
            cost: 200,
            light: 800,
        },
    };
    a.send(ClientMsg::Event(ask.clone())).await;
    a.send(ClientMsg::Event(met.clone())).await;
    a.send(ClientMsg::Event(GameEvent::Chat { text: "hi".into() }))
        .await;
    let chat = GameEvent::Chat { text: "hi".into() };
    for (who, wants) in [(&mut b, [&ask, &chat]), (&mut c, [&met, &chat])] {
        for want in wants {
            match who
                .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
                .await
            {
                ServerMsg::Event { from, event } => {
                    assert_eq!(from, wa.your_id);
                    assert_eq!(&event, want);
                }
                _ => unreachable!(),
            }
        }
    }
}

/// Lodgings (v16): a message with `to` goes to that player alone, in any zone (a knock from the
/// hub reaches the owner in their room, the answer comes back to the hub); a layout without
/// `to` stays in the sender's zone (the room).
#[tokio::test]
async fn lodging_messages_go_to_their_player_or_stay_in_the_room() {
    use coop_protocol::{LodgingLayout, LodgingMsg};
    let (addr, _shutdown) = start_server().await;
    let (mut owner, wo) = TestClient::join(&addr, "Owner", "lodge").await;
    set_zone(&mut owner, "lodge-1").await;
    let (mut guest, wg) = TestClient::join(&addr, "Guest", "lodge").await;
    set_zone(&mut guest, "hub").await;
    let (mut other, _) = TestClient::join(&addr, "Other", "lodge").await;
    set_zone(&mut other, "hub").await;
    let (mut inside, _) = TestClient::join(&addr, "Inside", "lodge").await;
    set_zone(&mut inside, "lodge-1").await;
    // The knock crosses zones to the owner alone.
    guest
        .send(ClientMsg::Event(GameEvent::Lodging {
            to: Some(wo.your_id),
            msg: LodgingMsg::Knock,
        }))
        .await;
    match owner
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { from, event } => {
            assert_eq!(from, wg.your_id);
            assert!(matches!(
                event,
                GameEvent::Lodging {
                    msg: LodgingMsg::Knock,
                    ..
                }
            ));
        }
        _ => unreachable!(),
    }
    // The answer comes back to the hub, to the guest alone.
    let layout = LodgingLayout {
        rev: 4,
        ..Default::default()
    };
    let answer = GameEvent::Lodging {
        to: Some(wg.your_id),
        msg: LodgingMsg::Layout(layout.clone()),
    };
    owner.send(ClientMsg::Event(answer.clone())).await;
    match guest
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, answer),
        _ => unreachable!(),
    }
    // A room-wide layout stays in the room: `inside` gets it; `other` (the hub) gets the next
    // thing addressed to it instead.
    let live = GameEvent::Lodging {
        to: None,
        msg: LodgingMsg::Layout(LodgingLayout {
            rev: 5,
            ..Default::default()
        }),
    };
    owner.send(ClientMsg::Event(live.clone())).await;
    match inside
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => {
            // The knock's answer went to the guest alone, so the first event here is the live one.
            assert_eq!(event, live)
        }
        _ => unreachable!(),
    }
    let marker = GameEvent::Chat {
        text: "after".into(),
    };
    owner.send(ClientMsg::Event(marker.clone())).await;
    match other
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, marker),
        _ => unreachable!(),
    }
}

/// Shots (`ShotLoosed`, `ShotEnded`, v18) reach the shooter's zone, in order and unchanged, and
/// nobody else. (Whether they make sense is for the receiving client: `logic/ranged.rs`.)
#[tokio::test]
async fn shots_stay_in_the_zone() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Alice", "shots").await;
    set_zone(&mut a, "cave").await;
    let (mut b, _) = TestClient::join(&addr, "Bob", "shots").await;
    set_zone(&mut b, "cave").await;
    let (mut far, _) = TestClient::join(&addr, "Far", "shots").await;
    set_zone(&mut far, "hub").await;
    let loosed = |seq: u32| GameEvent::ShotLoosed {
        seq,
        shot: 9,
        pos: [100.0, 50.0],
        vel: [430.0, -12.5],
        aim: 0b1_0001,
    };
    let ended = |seq: u32| GameEvent::ShotEnded {
        seq,
        pos: [180.0, 52.0],
        how: 2,
    };
    for ev in [loosed(1), loosed(2), ended(1)] {
        a.send(ClientMsg::Event(ev)).await;
    }
    for want in [loosed(1), loosed(2), ended(1)] {
        match b.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
            ServerMsg::Event { from, event } => assert_eq!((from, event), (wa.your_id, want)),
            _ => unreachable!(),
        }
    }
    // Far, in the cave from now on, hears only what follows.
    set_zone(&mut far, "cave").await;
    a.send(ClientMsg::Event(ended(2))).await;
    match far
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, ended(2)),
        _ => unreachable!(),
    }
}

/// Magic (v24): a focus's casts and what became of them reach the caster's zone, in order and
/// unchanged, and nobody else; its glow and its wisp travel with the player's state.
#[tokio::test]
async fn casts_glow_and_wisp_stay_in_the_zone() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Alice", "casts").await;
    set_zone(&mut a, "cave").await;
    let (mut b, _) = TestClient::join(&addr, "Bob", "casts").await;
    set_zone(&mut b, "cave").await;
    let (mut far, _) = TestClient::join(&addr, "Far", "casts").await;
    set_zone(&mut far, "hub").await;
    let cast = |seq: u32, cast: u8| GameEvent::FocusCast {
        seq,
        cast,
        pos: [100.0, 50.0],
        vel: [470.0, -12.5],
    };
    let lit = |seq: u32, entity: Option<EntityId>, how: u8| GameEvent::FocusLit {
        seq,
        pos: [180.0, 52.0],
        entity,
        how,
    };
    let sent = [
        cast(1, 13),
        lit(1, Some(EntityId(7)), 2),
        cast(2, 14),
        lit(2, None, 1),
        // The special (top bit).
        cast(3, 14 | 0x80),
    ];
    for ev in sent.clone() {
        a.send(ClientMsg::Event(ev)).await;
    }
    for want in sent {
        match b.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
            ServerMsg::Event { from, event } => assert_eq!((from, event), (wa.your_id, want)),
            _ => unreachable!(),
        }
    }
    // Far, in the cave from now on, hears only what follows.
    set_zone(&mut far, "cave").await;
    a.send(ClientMsg::Event(lit(2, None, 4))).await;
    match far
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, lit(2, None, 4)),
        _ => unreachable!(),
    }
    // Glow and wisp, then the wisp gone home and the focus gone out.
    for (glow, wisp) in [(72u8, Some([-120i16, 45i16])), (255, None)] {
        let st = PlayerState {
            glow,
            wisp,
            ..state_at(100.0)
        };
        a.send(ClientMsg::State(st)).await;
        let seen = |m: &ServerMsg| matches!(m, ServerMsg::PlayerState { id, state } if *id == wa.your_id && state.glow == glow);
        match b.recv_until(seen).await {
            ServerMsg::PlayerState { state, .. } => assert_eq!(state, st),
            _ => unreachable!(),
        }
    }
}

/// Companions (v19): how one looks is part of its owner's appearance, so whoever joins or walks in
/// later has its name, colour, accessory and bond, also after a change; what it does
/// (`GameEvent::Companion`) stays in the zone.
#[tokio::test]
async fn companions_are_known_to_late_joiners_and_act_in_their_zone() {
    let (addr, _shutdown) = start_server().await;
    let look = |name: &str, colour: u8, wears: u8, bond: u8| {
        let mut a = Appearance::default();
        a.style.companion = 13;
        a.style.companion_name = name.into();
        a.style.companion_colour = colour;
        a.style.companion_wears = wears;
        a.style.companion_bond = bond;
        a
    };
    let (mut a, wa) = TestClient::join(&addr, "Alice", "pets").await;
    set_zone(&mut a, "cave").await;
    a.send(ClientMsg::SetAppearance(look("Pip", 1, 2, 7))).await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Bob starts in Alice's zone's neighbour and walks in.
    let (mut b, _) = TestClient::join(&addr, "Bob", "pets").await;
    set_zone(&mut b, "hub").await;
    let seen = set_zone(&mut b, "cave").await;
    let alice = |players: &[PlayerInfo]| -> Style {
        let p = players.iter().find(|p| p.id == wa.your_id);
        p.expect("Alice is there").appearance.style.clone()
    };
    assert_eq!(alice(&seen.players), look("Pip", 1, 2, 7).style);

    // Renamed, dressed and closer: Bob hears it, and a later joiner starts with it.
    let now = look("Moss", 3, 6, 10);
    a.send(ClientMsg::SetAppearance(now.clone())).await;
    match b
        .recv_until(|m| matches!(m, ServerMsg::AppearanceChanged { .. }))
        .await
    {
        ServerMsg::AppearanceChanged { id, appearance } => {
            assert_eq!((id, appearance.style), (wa.your_id, now.style.clone()));
        }
        _ => unreachable!(),
    }
    let (mut far, _) = TestClient::join(&addr, "Far", "pets").await;
    set_zone(&mut far, "hub").await;
    let (mut c, _) = TestClient::join(&addr, "Cleo", "pets").await;
    let seen = set_zone(&mut c, "cave").await;
    assert_eq!(alice(&seen.players), now.style);

    // A petting is seen in the cave, by nobody elsewhere.
    let act = |act: u8| GameEvent::Companion { act };
    a.send(ClientMsg::Event(act(1))).await;
    for c in [&mut b, &mut c] {
        match c.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
            ServerMsg::Event { from, event } => assert_eq!((from, event), (wa.your_id, act(1))),
            _ => unreachable!(),
        }
    }
    set_zone(&mut far, "cave").await;
    a.send(ClientMsg::Event(act(2))).await;
    match far
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, act(2), "the first one Far hears"),
        _ => unreachable!(),
    }
}

/// The first `Welcome` puts a newcomer beside whoever is in the starting zone: their companions
/// are in it, too.
#[tokio::test]
async fn a_welcome_carries_companions() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, _) = TestClient::join(&addr, "Alice", "pets2").await;
    let mut look = Appearance::default();
    look.style.companion = 2;
    look.style.companion_name = "Tub".into();
    look.style.companion_colour = 2;
    look.style.companion_wears = 2;
    look.style.companion_bond = 8;
    a.send(ClientMsg::SetAppearance(look.clone())).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (_b, wb) = TestClient::join(&addr, "Bob", "pets2").await;
    assert_eq!(wb.players.len(), 1);
    assert_eq!(wb.players[0].appearance.style, look.style);
}

/// Notes stay in the sender's zone, in order; a tune given goes to its player alone, wherever they
/// are; the clock is answered to whoever asks.
#[tokio::test]
async fn music_stays_in_the_zone_and_the_clock_is_answered() {
    use coop_protocol::{MusicMsg, MusicNote, MusicTune};
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Ann", "band").await;
    let (mut b, _) = TestClient::join(&addr, "Bob", "band").await;
    let (mut far, wf) = TestClient::join(&addr, "Far", "band").await;
    set_zone(&mut a, "hub").await;
    set_zone(&mut b, "hub").await;
    set_zone(&mut far, "cave").await;
    let zone = |msg| GameEvent::Music { to: None, msg };
    let batch = |i: u32| {
        zone(MusicMsg::Notes {
            at: 1000 + i,
            beat: 0,
            notes: vec![MusicNote {
                ago: 3,
                key: i as u8,
            }],
        })
    };
    a.send(ClientMsg::Event(zone(MusicMsg::Hold { instrument: 1 })))
        .await;
    for i in 0..20 {
        a.send(ClientMsg::Event(batch(i))).await;
    }
    let give = GameEvent::Music {
        to: Some(wf.your_id),
        msg: MusicMsg::Give(MusicTune {
            name: "Slow Drip".into(),
            ..Default::default()
        }),
    };
    a.send(ClientMsg::Event(give.clone())).await;
    a.send(ClientMsg::Event(zone(MusicMsg::Hold { instrument: 0 })))
        .await;
    let mut heard = Vec::new();
    while heard.len() < 22 {
        match b.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
            ServerMsg::Event { from, event } => {
                assert_eq!(from, wa.your_id);
                heard.push(event);
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(heard[0], zone(MusicMsg::Hold { instrument: 1 }));
    assert_eq!(heard[21], zone(MusicMsg::Hold { instrument: 0 }));
    assert!((0..20).all(|i| heard[i as usize + 1] == batch(i)));
    // The first thing Far hears is the tune.
    match far
        .recv_until(|m| matches!(m, ServerMsg::Event { .. }))
        .await
    {
        ServerMsg::Event { event, .. } => assert_eq!(event, give),
        _ => unreachable!(),
    }
    let unix = || {
        let now = std::time::SystemTime::now();
        now.duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    };
    let before = unix();
    far.send(ClientMsg::Clock { sent: 12.5 }).await;
    match far
        .recv_until(|m| matches!(m, ServerMsg::Clock { .. }))
        .await
    {
        ServerMsg::Clock { sent, server_ms } => {
            assert!(sent.to_bits() == 12.5f64.to_bits());
            assert!((before..=unix()).contains(&server_ms));
        }
        _ => unreachable!(),
    }
}

/// v30: a big deed is told to the whole world, as it is; the relay knows no list of them.
#[tokio::test]
async fn deeds_are_told_in_every_zone() {
    let (addr, _shutdown) = start_server().await;
    let (mut a, wa) = TestClient::join(&addr, "Ada", "deeds").await;
    set_zone(&mut a, "hub").await;
    let (mut b, _) = TestClient::join(&addr, "Bo", "deeds").await;
    set_zone(&mut b, "bell_deeps").await;
    let (mut c, _) = TestClient::join(&addr, "Cleo", "elsewhere").await;
    set_zone(&mut c, "hub").await;
    let deed = GameEvent::DeedDone {
        deed: 65_000,
        step: 7,
    };
    a.send(ClientMsg::Event(ping(3))).await;
    a.send(ClientMsg::Event(deed.clone())).await;
    // Bo, in another zone, hears of the deed and not of the ping before it.
    match b.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
        ServerMsg::Event { from, event } => assert_eq!((from, event), (wa.your_id, deed)),
        _ => unreachable!(),
    }
    // Another world hears nothing: the next thing Cleo gets is a friend's own.
    let (mut d, wd) = TestClient::join(&addr, "Dov", "elsewhere").await;
    set_zone(&mut d, "hub").await;
    d.send(ClientMsg::Event(ping(4))).await;
    match c.recv_until(|m| matches!(m, ServerMsg::Event { .. })).await {
        ServerMsg::Event { from, event } => assert_eq!((from, event), (wd.your_id, ping(4))),
        _ => unreachable!(),
    }
}
