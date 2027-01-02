//! End to end: a real server that keeps its worlds, real sockets, real files. Servers are
//! stopped politely, or dropped in the middle of everything as if the machine had lost power.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use coop_protocol::secure::{Asking, Channel, Joining, checked};
use coop_protocol::*;
use coop_server::store::{Config, Store};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let d = std::env::temp_dir().join(format!("coop-world-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        Self(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// A server on a data folder (or none).
struct Server {
    addr: String,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl Server {
    async fn start(dir: Option<&Path>) -> Self {
        Self::start_with(dir.map(|d| Store::open(Config::new(d)).unwrap())).await
    }

    async fn start_with(store: Option<Store>) -> Self {
        Self::start_bound(store, || Some(Binding::none())).await
    }

    async fn start_bound(
        store: Option<Store>,
        way: impl Fn() -> Option<Binding> + Send + Sync + 'static,
    ) -> Self {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let (stop, rx) = tokio::sync::oneshot::channel::<()>();
        let task = tokio::spawn(coop_server::serve_bound(
            l,
            async {
                rx.await.ok();
            },
            Default::default(),
            store,
            way,
        ));
        Self {
            addr,
            stop: Some(stop),
            task,
        }
    }

    async fn stop(mut self) {
        self.stop.take().unwrap().send(()).unwrap();
        self.task.await.unwrap().unwrap();
    }
}

struct Client {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    pending: std::collections::VecDeque<ServerMsg>,
    welcome: Welcome,
    /// `None`: joined without a key.
    channel: Option<Channel>,
}

/// Keys of the test's own.
fn secret(n: u8) -> PlayerKey {
    PlayerKey([n; 32]).for_world("w")
}

fn key(n: u8) -> Option<PlayerPublic> {
    Some(secret(n).public())
}

/// Whichever of [`secret`] the `Hello` names.
fn secret_of(hello: &ClientMsg) -> Option<PlayerKey> {
    let ClientMsg::Hello { who, .. } = hello else {
        panic!("not a hello");
    };
    let public = who.key?;
    (0..=255).map(secret).find(|k| k.public() == public)
}

fn hello(name: &str, world: &str, who: Identity) -> ClientMsg {
    ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: name.into(),
        world: world.into(),
        appearance: Appearance::default(),
        who,
    }
}

impl Client {
    async fn try_join(addr: &str, msg: ClientMsg) -> Result<Self, RejectReason> {
        let (ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
        let mut c = Self {
            ws,
            pending: Default::default(),
            welcome: Welcome {
                your_id: PlayerId(0),
                world: String::new(),
                players: vec![],
                server_time: 0,
                store: Default::default(),
                who: PublicId::NONE,
                proof: None,
                dusk: 0,
                dev: false,
            },
            channel: None,
        };
        if let Some(key) = secret_of(&msg) {
            let joining = Joining::new(msg, key).unwrap();
            c.send_raw(joining.hello().to_vec()).await;
            let first = c.frame(5).await;
            if let Ok(ServerMsg::Rejected(r)) = decode(&first) {
                return Err(r);
            }
            let (proof, channel) = joining.answer(&first).unwrap();
            c.send_raw(proof).await;
            c.channel = Some(channel);
        } else {
            c.send(msg).await;
        }
        let t = c.channel.as_ref().map(|c| c.transcript);
        match checked(c.recv().await, t.as_ref()) {
            ServerMsg::Welcome(w) => {
                c.welcome = w;
                Ok(c)
            }
            ServerMsg::Rejected(r) => Err(r),
            other => panic!("{other:?}"),
        }
    }

    async fn join(s: &Server, n: u8) -> Self {
        let who = Identity {
            key: key(n),
            character: u64::from(n),
            ..Default::default()
        };
        Self::try_join(&s.addr, hello(&format!("P{n}"), "w", who))
            .await
            .unwrap()
    }

    async fn send(&mut self, m: ClientMsg) {
        let mut b = encode(&m).unwrap();
        if let Some(c) = &mut self.channel {
            b = c.seal.seal(&b);
        }
        self.send_raw(b).await;
    }

    async fn send_raw(&mut self, b: Vec<u8>) {
        self.ws.send(Message::Binary(b.into())).await.unwrap();
    }

    /// The next frame as it comes.
    async fn frame(&mut self, secs: u64) -> Vec<u8> {
        loop {
            let f = tokio::time::timeout(Duration::from_secs(secs), self.ws.next())
                .await
                .expect("timed out")
                .expect("ended")
                .unwrap();
            if let Message::Binary(b) = f {
                return b.to_vec();
            }
        }
    }

    async fn recv(&mut self) -> ServerMsg {
        self.recv_in(5).await
    }

    async fn recv_in(&mut self, secs: u64) -> ServerMsg {
        loop {
            if let Some(m) = self.pending.pop_front() {
                return m;
            }
            let f = self.frame(secs).await;
            let b = match &mut self.channel {
                Some(c) => c.open.open(&f).expect("a frame with a wrong tag"),
                None => &f[..],
            };
            match decode(b).unwrap() {
                ServerMsg::Bundle { frames } => self
                    .pending
                    .extend(frames.iter().map(|f| decode::<ServerMsg>(f).unwrap())),
                m => return m,
            }
        }
    }

    /// The first message `f` makes something of.
    async fn until<T>(&mut self, mut f: impl FnMut(ServerMsg) -> Option<T>) -> T {
        loop {
            if let Some(v) = f(self.recv().await) {
                return v;
            }
        }
    }

    async fn enter(&mut self, zone: &str) -> ZoneWelcome {
        self.send(ClientMsg::SetZone {
            zone: zone.into(),
            visitor: Default::default(),
        })
        .await;
        self.until(|m| match m {
            ServerMsg::ZoneWelcome(z) if z.zone == zone => Some(z),
            _ => None,
        })
        .await
    }

    async fn answer(&mut self, id: u64) -> StoreAnswer {
        self.until(|m| match m {
            ServerMsg::StoreAnswer { id: i, answer } if i == id => Some(answer),
            _ => None,
        })
        .await
    }

    async fn delivery(&mut self) -> Delivery {
        self.until(|m| match m {
            ServerMsg::Delivery(d) => Some(d),
            _ => None,
        })
        .await
    }

    /// Everything sent so far has been worked through by the server.
    async fn settled(&mut self) {
        self.send(ClientMsg::AskWorld).await;
        self.until(|m| matches!(m, ServerMsg::WorldPage(_)).then_some(()))
            .await;
    }

    /// Everything done so far, `zone` too, is on the disk and nothing is waiting to be written.
    async fn written(&mut self, dir: &Path, zone: &str) {
        self.send(put(99, 1, Place::Shared("quiet".into()))).await;
        assert_eq!(self.answer(99).await, StoreAnswer::Done);
        let file = dir.join(format!("worlds/w-w/zones/z-{zone}.json"));
        for _ in 0..100 {
            if file.exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{} was never written", file.display());
    }

    /// What comes until the server says that it saves again (it tries every 5 s).
    async fn until_kept(&mut self) -> Vec<ServerMsg> {
        let mut heard = Vec::new();
        loop {
            match self.recv_in(12).await {
                ServerMsg::StoreChanged(i) if i.state == StoreState::Kept => return heard,
                m => heard.push(m),
            }
        }
    }

    async fn page(&mut self) -> WorldPage {
        self.send(ClientMsg::AskWorld).await;
        self.until(|m| match m {
            ServerMsg::WorldPage(p) => Some(p),
            _ => None,
        })
        .await
    }
}

/// A blow nothing ordinary survives.
fn fatal(seq: u32, id: u32) -> ClientMsg {
    ClientMsg::Event(GameEvent::Hit(Hit {
        seq,
        entity: EntityId(id),
        damage: 1_000_000,
        crit: false,
        knockback: [0.0; 2],
        hold_ms: 0,
        shooter: None,
        status: None,
        limn: None,
        strikes: false,
    }))
}

fn life(z: &ZoneWelcome, id: u32) -> (i32, i32) {
    let e = z.entities.iter().find(|e| e.id.0 == id).unwrap();
    (e.hp, e.max_hp)
}

/// An ordinary foe of the zone. (A rare one that is shut, or an elite's shield, stops any blow, and who is
/// one is drawn anew for every visit.)
fn ordinary(z: &ZoneWelcome) -> u32 {
    let plain = |e: &&EntityState| e.elite == 0 && !coop_sim::enemy_ai::enemy_def(e.kind).is_rare();
    z.entities.iter().find(plain).unwrap().id.0
}

fn prop(id: &str, state: u8) -> ClientMsg {
    ClientMsg::Event(GameEvent::PropChanged {
        id: id.into(),
        state,
    })
}

fn put(id: u64, coins: u32, to: Place) -> ClientMsg {
    ClientMsg::Store(StoreReq {
        id,
        give: Goods {
            items: vec![],
            coins,
        },
        op: StoreOp::Put {
            to,
            tag: "gift".into(),
            note: "hello".into(),
        },
    })
}

#[tokio::test]
async fn a_world_is_as_it_was_left_after_a_restart() {
    let dir = Dir::new("restart");
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    assert_eq!(a.welcome.store.state, StoreState::Kept);
    let z = a.enter("cave").await;
    assert!(z.seed != 0);
    a.send(prop("cave/lever0", 1)).await;
    a.send(prop("cave/bossgate", 2)).await;
    a.settled().await;
    let world = a.welcome.store;
    s.stop().await;

    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 2).await;
    assert_eq!(a.welcome.store, world);
    let back = a.enter("cave").await;
    assert_eq!(back.seed, z.seed);
    // The arena nobody is in any more is open again.
    assert_eq!(
        back.props,
        [
            ("cave/bossgate".to_owned(), 1),
            ("cave/lever0".to_owned(), 1)
        ]
    );
    // (Its foes: `zones.rs`.) A rest while the zone is empty: it is another one; the lever stays pulled.
    a.enter("hub").await;
    a.send(ClientMsg::Event(GameEvent::WorldRested)).await;
    a.settled().await;
    s.stop().await;
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let fresh = a.enter("cave").await;
    assert!(fresh.seed != z.seed && fresh.props.len() == 2);
    s.stop().await;
}

#[tokio::test]
async fn the_world_outlives_its_players_and_a_cut_of_the_power() {
    let dir = Dir::new("cut");
    let copy = Dir::new("cut-copy");
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let z = a.enter("rootwound").await;
    let foe = ordinary(&z);
    assert!(life(&z, foe).0 > 0);
    a.send(fatal(1, foe)).await;
    // (Zones are written about a second later, also while somebody is in them.)
    tokio::time::sleep(Duration::from_millis(2500)).await;
    a.send(put(5, 40, Place::Shared("chest".into()))).await;
    assert_eq!(a.answer(5).await, StoreAnswer::Done);
    // The disk as it is this very moment: what a crash would leave.
    copy_dir(&dir.0, &copy.0);
    let s2 = Server::start(Some(&copy.0)).await;
    let mut b = Client::join(&s2, 2).await;
    b.send(ClientMsg::StoreLook {
        place: Place::Shared("chest".into()),
        watch: false,
    })
    .await;
    let held = b
        .until(|m| match m {
            ServerMsg::Shelf {
                place: Place::Shared(_),
                held,
            } => Some(held),
            _ => None,
        })
        .await;
    assert_eq!(held[0].goods.coins, 40, "answered means on the disk");
    assert_eq!(life(&b.enter("rootwound").await, foe).0, 0);
    s2.stop().await;

    // Everybody leaves; somebody comes back later.
    a.send(ClientMsg::Leave).await;
    drop(a);
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let mut b = Client::join(&s, 2).await;
    let z = b.enter("rootwound").await;
    assert_eq!(life(&z, foe).0, 0, "the dead stay dead");
    let page = b.page().await;
    let names: Vec<_> = page
        .players
        .iter()
        .map(|p| (p.name.as_str(), p.online))
        .collect();
    assert_eq!(names, [("P2", true), ("P1", false)]);
    s.stop().await;
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let t = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

#[tokio::test]
async fn goods_wait_for_an_absent_player_until_they_are_saved() {
    let dir = Dir::new("goods");
    let s = Server::start(Some(&dir.0)).await;
    let b = Client::join(&s, 2).await;
    let bid = b.welcome.who;
    drop(b);
    let mut a = Client::join(&s, 1).await;
    a.send(put(5, 40, Place::Player(bid))).await;
    assert_eq!(a.answer(5).await, StoreAnswer::Done);
    s.stop().await;

    let s = Server::start(Some(&dir.0)).await;
    let mut b = Client::join(&s, 2).await;
    let held = b
        .until(|m| match m {
            ServerMsg::Shelf { held, .. } => Some(held),
            _ => None,
        })
        .await;
    b.send(ClientMsg::Store(StoreReq {
        id: 6,
        give: Goods::default(),
        op: StoreOp::Take {
            from: Place::Player(bid),
            held: held[0].id,
        },
    }))
    .await;
    let d = b.delivery().await;
    assert_eq!(
        (d.goods.coins, d.from_name.as_str(), d.note.as_str()),
        (40, "P1", "hello")
    );
    // It crashes before saving: the goods come again, also after a restart.
    drop(b);
    s.stop().await;
    let s = Server::start(Some(&dir.0)).await;
    let mut b = Client::join(&s, 2).await;
    assert_eq!(b.delivery().await, d);
    b.send(ClientMsg::StoreConfirm { ids: vec![d.id] }).await;
    b.until(|m| matches!(m, ServerMsg::DeliveriesDone { .. }).then_some(()))
        .await;
    drop(b);
    s.stop().await;
    let s = Server::start(Some(&dir.0)).await;
    let mut b = Client::join(&s, 2).await;
    b.send(ClientMsg::AskWorld).await;
    b.until(|m| match m {
        ServerMsg::Delivery(d) => panic!("again: {d:?}"),
        ServerMsg::WorldPage(_) => Some(()),
        _ => None,
    })
    .await;
    s.stop().await;
}

/// v23: a listing outlives its seller's visit and the server; who watches the market sees it
/// change, but nobody else's coins; the seller hears of a sale at once, or on coming back.
#[tokio::test]
async fn the_market_sells_for_a_seller_who_is_away() {
    fn view(m: ServerMsg) -> Option<MarketView> {
        match m {
            ServerMsg::Market(v) => Some(v),
            _ => None,
        }
    }
    fn news(m: ServerMsg) -> Option<MarketNews> {
        match m {
            ServerMsg::MarketNews(n) => Some(n),
            _ => None,
        }
    }
    let ask = |id, item: &str, coins, op| {
        let items = (!item.is_empty()).then(|| item.to_owned());
        let give = Goods {
            items: items.into_iter().collect(),
            coins,
        };
        ClientMsg::Store(StoreReq { id, give, op })
    };
    let dir = Dir::new("market");
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    for (id, item, price) in [(1, "ore", 80), (2, "hat", 30)] {
        a.send(ask(id, item, 0, StoreOp::MarketList { price }))
            .await;
        assert_eq!(a.answer(id).await, StoreAnswer::Done);
    }
    drop(a);
    s.stop().await;

    let s = Server::start(Some(&dir.0)).await;
    let mut b = Client::join(&s, 2).await;
    b.send(ClientMsg::MarketLook { watch: true }).await;
    let v = b.until(view).await;
    assert_eq!(v.goods.len(), 2);
    let ore = v.goods[0].id;
    b.send(ask(3, "", 80, StoreOp::MarketBuy { listing: ore }))
        .await;
    // (Seen by whoever watches.)
    let v = b.until(view).await;
    assert_eq!((v.goods.len(), v.coins, v.sales.len()), (1, 0, 0));
    let d = b.delivery().await;
    assert_eq!(
        (d.goods.items, d.tag.as_str()),
        (vec!["ore".into()], "market/bought")
    );
    // The seller comes back, hears of it, and of the next sale as it happens.
    let mut a = Client::join(&s, 1).await;
    let n = a.until(news).await;
    assert_eq!((n.sale, n.coins, n.sold), (None, 80, 1));
    let hat = v.goods[0].id;
    b.send(ask(4, "", 30, StoreOp::MarketBuy { listing: hat }))
        .await;
    let n = a.until(news).await;
    assert_eq!(
        (n.sale.unwrap().buyer_name.as_str(), n.coins, n.sold),
        ("P2", 110, 2)
    );
    a.send(ask(5, "", 0, StoreOp::MarketCollect)).await;
    assert_eq!(a.delivery().await.goods.coins, 110);
    s.stop().await;
}

/// A listing whose month is over is in its owner's letter box when they come back.
#[tokio::test]
async fn an_old_listing_goes_home() {
    let dir = Dir::new("old-listing");
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let give = Goods {
        items: vec!["ore".into()],
        coins: 0,
    };
    let op = StoreOp::MarketList { price: 5 };
    a.send(ClientMsg::Store(StoreReq { id: 1, give, op })).await;
    assert_eq!(a.answer(1).await, StoreAnswer::Done);
    drop(a);
    s.stop().await;
    // A month later.
    let mut files = vec![dir.0.clone()];
    let mut core = None;
    while let Some(f) = files.pop() {
        if f.is_dir() {
            files.extend(std::fs::read_dir(&f).unwrap().map(|e| e.unwrap().path()));
        } else if f.ends_with("core.json") {
            core = Some(f);
        }
    }
    let core = core.unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&core).unwrap()).unwrap();
    let until = &mut v["data"]["market"]["listings"][0]["until"];
    assert!(until.is_u64());
    *until = 1000.into();
    std::fs::write(&core, v.to_string()).unwrap();
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let held = a
        .until(|m| match m {
            ServerMsg::Shelf { held, .. } if !held.is_empty() => Some(held),
            _ => None,
        })
        .await;
    assert_eq!(
        (held[0].tag.as_str(), held[0].goods.items.len()),
        ("market/expired", 1)
    );
    s.stop().await;
}

#[tokio::test]
async fn a_full_disk_is_told_and_nothing_is_promised() {
    let dir = Dir::new("full");
    let store = Store::open(Config::new(&dir.0)).unwrap();
    let breaker = store.breaker();
    let s = Server::start_with(Some(store)).await;
    let mut a = Client::join(&s, 1).await;
    let mut b = Client::join(&s, 2).await;
    a.enter("cave").await;
    b.enter("cave").await;
    // (Else what entering left to write may be the first to fail, and a request that comes after
    // that isn't taken: the next test.)
    a.written(&dir.0, "cave").await;
    breaker(true);
    a.send(put(5, 40, Place::Shared("chest".into()))).await;
    a.until(|m| {
        matches!(m, ServerMsg::StoreChanged(i) if i.state == StoreState::Trouble).then_some(())
    })
    .await;
    // Playing on works.
    a.send(ClientMsg::Event(GameEvent::Emote { id: 3 })).await;
    b.until(|m| {
        matches!(
            m,
            ServerMsg::Event {
                event: GameEvent::Emote { id: 3 },
                ..
            }
        )
        .then_some(())
    })
    .await;
    a.send(ClientMsg::AskWorld).await;
    a.until(|m| match m {
        ServerMsg::StoreAnswer { .. } => panic!("promised without a disk"),
        ServerMsg::WorldPage(p) => {
            assert_eq!(p.store.state, StoreState::Trouble);
            Some(())
        }
        _ => None,
    })
    .await;
    breaker(false);
    let answer = tokio::time::timeout(Duration::from_secs(12), async {
        loop {
            if let Some(Ok(Message::Binary(b))) = a.ws.next().await
                && let Ok(ServerMsg::StoreAnswer { id: 5, answer }) = decode(&b)
            {
                return answer;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(answer, StoreAnswer::Done);
    s.stop().await;
}

/// Requests that come while the disk refuses get no answer at all. Asked again when the server
/// says that it saves (what the client does), each is carried out, once; one that was taken
/// before the trouble showed is answered without that.
#[tokio::test]
async fn what_was_asked_during_disk_trouble_is_done_when_asked_again() {
    let ask = |id, item: &str, coins, op| {
        let items = (!item.is_empty()).then(|| item.to_owned());
        let give = Goods {
            items: items.into_iter().collect(),
            coins,
        };
        ClientMsg::Store(StoreReq { id, give, op })
    };
    let money = |coins| Goods {
        items: vec![],
        coins,
    };
    let trouble =
        |m| matches!(m, ServerMsg::StoreChanged(i) if i.state == StoreState::Trouble).then_some(());
    let chest = Place::Shared("chest".into());
    let dir = Dir::new("asked-again");
    let store = Store::open(Config::new(&dir.0)).unwrap();
    let breaker = store.breaker();
    let s = Server::start_with(Some(store)).await;
    let mut a = Client::join(&s, 1).await;
    let mut b = Client::join(&s, 2).await;
    let (aid, bid) = (a.welcome.who, b.welcome.who);
    a.enter("cave").await;
    b.enter("cave").await;
    // A listing to buy and a delivery to confirm.
    a.send(ask(1, "hat", 0, StoreOp::MarketList { price: 30 }))
        .await;
    assert_eq!(a.answer(1).await, StoreAnswer::Done);
    a.send(ClientMsg::MarketLook { watch: false }).await;
    let hat = a
        .until(|m| match m {
            ServerMsg::Market(v) => Some(v.goods[0].id),
            _ => None,
        })
        .await;
    b.send(put(2, 5, Place::Player(aid))).await;
    let held = a
        .until(|m| match m {
            ServerMsg::Shelf { held, .. } if !held.is_empty() => Some(held[0].id),
            _ => None,
        })
        .await;
    let from = Place::Player(aid);
    a.send(ask(3, "", 0, StoreOp::Take { from, held })).await;
    let parcel = a.delivery().await.id;
    a.written(&dir.0, "cave").await;

    breaker(true);
    a.send(put(10, 40, chest.clone())).await;
    a.until(trouble).await;
    b.until(trouble).await;
    let trade = |peer, want| StoreOp::Trade {
        trade: 77,
        peer,
        want: money(want),
    };
    let of_a = [
        put(11, 41, chest.clone()),
        ask(12, "ore", 0, StoreOp::MarketList { price: 80 }),
        ask(13, "", 3, trade(bid, 7)),
        ClientMsg::StoreConfirm { ids: vec![parcel] },
    ];
    let of_b = [
        ask(14, "", 7, trade(aid, 3)),
        ask(15, "", 30, StoreOp::MarketBuy { listing: hat }),
    ];
    let quiet = |m| match m {
        ServerMsg::StoreAnswer { .. }
        | ServerMsg::Delivery(_)
        | ServerMsg::DeliveriesDone { .. } => panic!("promised without a disk: {m:?}"),
        ServerMsg::WorldPage(_) => Some(()),
        _ => None,
    };
    for (c, msgs) in [(&mut a, &of_a[..]), (&mut b, &of_b[..])] {
        for m in msgs {
            c.send(m.clone()).await;
        }
        c.send(ClientMsg::AskWorld).await;
        c.until(quiet).await;
    }
    breaker(false);
    let answers = |heard: Vec<ServerMsg>| -> Vec<(u64, StoreAnswer)> {
        heard
            .into_iter()
            .filter_map(|m| match m {
                ServerMsg::StoreAnswer { id, answer } => Some((id, answer)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(answers(a.until_kept().await), [(10, StoreAnswer::Done)]);
    assert_eq!(answers(b.until_kept().await), []);
    // (Twice: the second time changes nothing.)
    for _ in 0..2 {
        for (c, msgs) in [(&mut a, &of_a[..]), (&mut b, &of_b[..])] {
            for m in msgs {
                c.send(m.clone()).await;
            }
        }
    }
    // What each hears, until there is nothing it still waits for.
    async fn hears(c: &mut Client, mut ids: Vec<u64>, mut tags: Vec<&str>, mut confirmed: bool) {
        while !(ids.is_empty() && tags.is_empty() && confirmed) {
            match c.recv().await {
                ServerMsg::StoreAnswer { id, answer } => {
                    assert_eq!(answer, StoreAnswer::Done, "{id}");
                    ids.retain(|i| *i != id);
                }
                ServerMsg::Delivery(d) => tags.retain(|t| *t != d.tag),
                ServerMsg::DeliveriesDone { .. } => confirmed = true,
                _ => {}
            }
        }
    }
    hears(&mut a, vec![11, 12, 13], vec!["trade"], false).await;
    hears(&mut b, vec![14, 15], vec!["trade", "market/bought"], true).await;
    a.send(ClientMsg::StoreLook {
        place: chest.clone(),
        watch: false,
    })
    .await;
    let held = a
        .until(|m| match m {
            ServerMsg::Shelf { place, held } if place == chest => Some(held),
            _ => None,
        })
        .await;
    let coins: Vec<_> = held.iter().map(|h| h.goods.coins).collect();
    assert_eq!(coins, [40, 41], "each once");
    a.send(ClientMsg::MarketLook { watch: false }).await;
    let market = a
        .until(|m| match m {
            ServerMsg::Market(v) => Some(v),
            _ => None,
        })
        .await;
    assert_eq!((market.goods.len(), market.coins), (1, 30), "each once");
    s.stop().await;
}

#[tokio::test]
async fn a_returning_character_replaces_its_ghost() {
    let dir = Dir::new("ghost");
    let s = Server::start(Some(&dir.0)).await;
    let mut b = Client::join(&s, 2).await;
    let mut old = Client::join(&s, 1).await;
    let new = Client::join(&s, 1).await;
    assert_eq!(new.welcome.who, old.welcome.who);
    let gone = old.welcome.your_id;
    b.until(|m| matches!(m, ServerMsg::PlayerLeft { id } if id == gone).then_some(()))
        .await;
    // The old connection is closed.
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(f)) = old.ws.next().await {
            if matches!(f, Message::Close(_)) {
                break;
            }
        }
    })
    .await;
    assert!(closed.is_ok());
    assert_eq!(b.page().await.players.len(), 2);
    s.stop().await;
}

#[tokio::test]
async fn a_password_keeps_strangers_out() {
    let dir = Dir::new("password");
    let s = Server::start(Some(&dir.0)).await;
    let who = |n: u8, pw: &str| Identity {
        key: key(n),
        character: 1,
        password: WorldPassword(pw.into()),
        ..Default::default()
    };
    let join = |n, pw| {
        let msg = hello("X", "w", who(n, pw));
        let addr = s.addr.clone();
        async move { Client::try_join(&addr, msg).await }
    };
    // The one who makes the world gives it its password.
    let mut a = join(1, "sesame").await.ok().unwrap();
    assert!(a.page().await.locked);
    let refused = |r: Result<Client, RejectReason>| r.err().unwrap();
    assert_eq!(
        refused(join(2, "").await),
        RejectReason::Password { given: false }
    );
    assert_eq!(
        refused(join(2, "Sesame").await),
        RejectReason::Password { given: true }
    );
    join(2, "sesame").await.ok().unwrap();
    s.stop().await;
    let s = Server::start(Some(&dir.0)).await;
    let r = Client::try_join(&s.addr, hello("X", "w", who(1, ""))).await;
    assert_eq!(refused(r), RejectReason::Password { given: false });
    s.stop().await;
    // The world of those who name none can't be locked.
    let s = Server::start(Some(&dir.0)).await;
    let public = |pw| hello("X", "", who(1, pw));
    Client::try_join(&s.addr, public("mine"))
        .await
        .ok()
        .unwrap();
    Client::try_join(&s.addr, public("")).await.ok().unwrap();
    s.stop().await;
    // In a world that is there already, typing one sets none.
    let s = Server::start(Some(&dir.0)).await;
    for pw in ["", "late"] {
        let mut a = Client::try_join(&s.addr, hello("X", "open", who(1, pw)))
            .await
            .ok()
            .unwrap();
        let page = a.page().await;
        assert_eq!((page.locked, page.founder), (false, true));
        // `public` is nobody's to lock, not even by who came first.
        let mut a = Client::try_join(&s.addr, public("")).await.ok().unwrap();
        a.send(ClientMsg::LockWorld {
            password: WorldPassword("mine".into()),
        })
        .await;
        // (Nor is it offered to them.)
        for _ in 0..2 {
            let page = a.page().await;
            assert_eq!((page.locked, page.founder), (false, false));
        }
    }
    s.stop().await;
    // Nothing on the disk tells a key or the password.
    let mut text = String::new();
    read_all(&dir.0, &mut text);
    let shown: String = secret(1).0.iter().map(|b| format!("{b:02x}")).collect();
    assert!(text.contains("key_hash") && !text.contains("sesame") && !text.contains(&shown));
}

/// Darker worlds (docs/DUSK.md): only the founder, not while anybody fights, kept over a restart, foes start
/// over, and whoever hasn't said that they know stays outside.
#[tokio::test]
async fn the_founder_makes_the_world_darker() {
    let dir = Dir::new("dusk");
    let who = |n: u8, dusk: u8| Identity {
        key: Some(secret(n).public()),
        character: u64::from(n),
        dusk,
        ..Default::default()
    };
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let mut b = Client::join(&s, 2).await;
    assert_eq!(a.welcome.dusk, 0);
    let (left, stays) = ("mossgate_walk", "rootwound");
    let mut was = vec![];
    for (seq, zone) in [(1, left), (2, stays)] {
        let z = a.enter(zone).await;
        let foe = ordinary(&z);
        was.push((foe, life(&z, foe).1));
        a.send(fatal(seq, foe)).await;
    }
    let news = |m: ServerMsg| match m {
        ServerMsg::Dusk { step, .. } => Some(Ok(step)),
        ServerMsg::DuskRefused(why) => Some(Err(why)),
        _ => None,
    };
    b.send(ClientMsg::SetDusk { step: 2 }).await;
    assert_eq!(b.until(news).await, Err(DuskRefusal::NotYours));
    b.send(ClientMsg::Fighting(true)).await;
    // (In order for one connection only: until the server has heard it.)
    b.page().await;
    a.send(ClientMsg::SetDusk { step: 2 }).await;
    let no = DuskRefusal::Fight { name: "P2".into() };
    assert_eq!(a.until(news).await, Err(no));
    b.send(ClientMsg::Fighting(false)).await;
    b.page().await;
    // (Nonsense is as dark as it gets.)
    a.send(ClientMsg::SetDusk { step: 200 }).await;
    assert_eq!(a.until(news).await, Ok(3));
    assert_eq!(b.until(news).await, Ok(3));
    a.send(ClientMsg::SetDusk { step: 2 }).await;
    assert_eq!(a.until(news).await, Ok(2));
    assert_eq!(b.until(news).await, Ok(2));
    // Every foe stands again, and is stronger: where nobody was, and where somebody is.
    for (zone, (foe, was)) in [left, stays].into_iter().zip(was) {
        let (hp, max) = life(&b.enter(zone).await, foe);
        assert!(hp == max && max > was, "{zone}: {hp}/{max}, {was} before");
    }
    s.stop().await;
    let s = Server::start(Some(&dir.0)).await;
    for dares in [0, 1] {
        let r = Client::try_join(&s.addr, hello("X", "w", who(3, dares))).await;
        assert_eq!(r.err(), Some(RejectReason::Darker { step: 2 }));
    }
    let c = Client::try_join(&s.addr, hello("X", "w", who(3, 2)))
        .await
        .ok()
        .unwrap();
    assert_eq!(c.welcome.dusk, 2);
    // And back.
    let mut a = Client::try_join(&s.addr, hello("P1", "w", who(1, 3)))
        .await
        .ok()
        .unwrap();
    a.send(ClientMsg::SetDusk { step: 0 }).await;
    assert_eq!(a.until(news).await, Ok(0));
    assert_eq!(Client::join(&s, 4).await.welcome.dusk, 0);
    s.stop().await;
}

fn read_all(dir: &Path, out: &mut String) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            read_all(&e.path(), out);
        } else {
            out.push_str(&String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()));
        }
    }
}

#[tokio::test]
async fn a_lodging_opens_to_visitors_while_its_owner_is_away() {
    let dir = Dir::new("lodge");
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let mut friend = Client::join(&s, 2).await;
    let aid = a.welcome.who;
    a.enter("cave").await;
    friend.enter("cave").await;
    let room = |door| LodgingLayout {
        rev: 3,
        door,
        ..Default::default()
    };
    a.send(ClientMsg::KeepLodging(room(1))).await;
    a.settled().await;
    drop(a);
    friend.settled().await;
    s.stop().await;

    let s = Server::start(Some(&dir.0)).await;
    let knock = async |c: &mut Client| {
        c.send(ClientMsg::KnockStored { owner: aid }).await;
        c.until(|m| match m {
            ServerMsg::StoredLodging { layout, reason, .. } => Some((layout, reason)),
            _ => None,
        })
        .await
    };
    let mut friend = Client::join(&s, 2).await;
    let mut stranger = Client::join(&s, 3).await;
    assert_eq!(knock(&mut friend).await, (Some(room(1)), 0));
    assert_eq!(knock(&mut stranger).await, (None, 1), "party only");
    let page = friend.page().await;
    let ann = page.players.iter().find(|p| p.who == aid).unwrap();
    assert!(ann.lodging && !ann.online);
    // A closed door: the reason is the one an owner's own client gives. Someone without a room.
    let mut a = Client::join(&s, 1).await;
    a.send(ClientMsg::KeepLodging(room(2))).await;
    a.settled().await;
    assert_eq!(knock(&mut friend).await, (None, 0), "closed");
    let owner = stranger.welcome.who;
    friend.send(ClientMsg::KnockStored { owner }).await;
    let none = friend
        .until(|m| match m {
            ServerMsg::StoredLodging { layout, reason, .. } => Some((layout, reason)),
            _ => None,
        })
        .await;
    assert_eq!(none, (None, 255), "no room");
    s.stop().await;
}

#[tokio::test]
async fn without_a_store_it_is_the_plain_relay() {
    let s = Server::start(None).await;
    let mut a = Client::join(&s, 1).await;
    assert_eq!(a.welcome.store, StoreInfo::default());
    assert_eq!(a.welcome.proof, None);
    a.send(put(5, 1, Place::Shared("chest".into()))).await;
    a.enter("cave").await;
    a.send(prop("cave/lever0", 1)).await;
    a.send(ClientMsg::AskWorld).await;
    let page = a
        .until(|m| match m {
            ServerMsg::StoreAnswer { .. } => panic!("no store, no answer"),
            ServerMsg::WorldPage(p) => Some(p),
            _ => None,
        })
        .await;
    assert_eq!(page, WorldPage::default());
    drop(a);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut b = Client::join(&s, 2).await;
    assert!(b.enter("cave").await.props.is_empty());
    s.stop().await;
}

/// What the server says last to somebody who sends these two frames after another.
async fn turned_away(s: &Server, first: Vec<u8>, second: impl FnOnce(&[u8]) -> Vec<u8>) {
    let (mut ws, _) = connect_async(format!("ws://{}", s.addr)).await.unwrap();
    ws.send(Message::Binary(first.clone().into()))
        .await
        .unwrap();
    let Some(Ok(Message::Binary(prove))) = ws.next().await else {
        panic!("no answer");
    };
    if decode::<ServerMsg>(&prove).unwrap() == ServerMsg::Rejected(RejectReason::NotJoined) {
        return;
    }
    ws.send(Message::Binary(second(&prove).into()))
        .await
        .unwrap();
    // The refusal: with a tag this side has no key for.
    let refusal = encode(&ServerMsg::Rejected(RejectReason::NotJoined)).unwrap();
    let Some(Ok(Message::Binary(b))) = ws.next().await else {
        panic!("no answer");
    };
    assert_eq!(b[..], [&refusal[..], &b[refusal.len()..]].concat());
    assert_eq!(b.len(), refusal.len() + secure::TAG);
    assert!(!matches!(ws.next().await, Some(Ok(Message::Binary(_)))));
}

/// Whoever knows only the public half of a key (any host its player ever visited) is not let in
/// as that player.
#[tokio::test]
async fn a_key_heard_elsewhere_opens_nothing() {
    let dir = Dir::new("thief");
    let s = Server::start(Some(&dir.0)).await;
    let who = Identity {
        key: key(1),
        character: 1,
        ..Default::default()
    };
    let hello = hello("Thief", "w", who);
    // Without a key for the connection there is not even a question.
    turned_away(&s, encode(&hello).unwrap(), |_| unreachable!()).await;
    // Signed with another key; signed for another connection; not signed at all.
    let j = Joining::new(hello.clone(), secret(2)).unwrap();
    turned_away(&s, j.hello().to_vec(), |p| j.answer(p).unwrap().0).await;
    let j = Joining::new(hello.clone(), secret(1)).unwrap();
    turned_away(&s, j.hello().to_vec(), |_| {
        j.answer(Asking::new().unwrap().prove()).unwrap().0
    })
    .await;
    let j = Joining::new(hello, secret(1)).unwrap();
    turned_away(&s, j.hello().to_vec(), |_| {
        encode(&ClientMsg::SetZone {
            zone: "hub".into(),
            visitor: Default::default(),
        })
        .unwrap()
    })
    .await;
    let mut a = Client::join(&s, 2).await;
    assert_eq!(a.page().await.players.len(), 1);
    s.stop().await;
}

/// The way a player came must be the one the listener is for.
#[tokio::test]
async fn a_listener_takes_only_those_who_came_its_way() {
    let host_key = |n: u8| Binding {
        kind: Binding::TUNNEL_HOST_KEY,
        bytes: vec![n; 32],
    };
    let by = |keyed: bool, binding: Binding| Identity {
        key: key(1).filter(|_| keyed),
        character: 1,
        binding,
        ..Default::default()
    };
    let expected = Arc::new(Mutex::new(Some(host_key(7))));
    let now = expected.clone();
    let tunnel = Server::start_bound(None, move || now.lock().unwrap().clone()).await;
    let plain = Server::start(None).await;
    let unknown = Binding {
        kind: 200,
        bytes: vec![7; 32],
    };
    let none_with_bytes = Binding {
        kind: Binding::NONE,
        bytes: vec![1],
    };
    let long = Binding {
        kind: Binding::JOIN_CODE,
        bytes: vec![1; secure::MAX_BINDING + 1],
    };
    let join = async |s: &Server, keyed, b: &Binding| {
        Client::try_join(&s.addr, hello("A", "w", by(keyed, b.clone())))
            .await
            .map(|_| ())
    };
    for keyed in [true, false] {
        assert_eq!(join(&tunnel, keyed, &host_key(7)).await, Ok(()));
        for wrong in [Binding::none(), host_key(8), unknown.clone(), long.clone()] {
            let r = join(&tunnel, keyed, &wrong).await;
            assert_eq!(r, Err(RejectReason::WrongWay), "{wrong:?}");
        }
        assert_eq!(join(&plain, keyed, &Binding::none()).await, Ok(()));
        for wrong in [host_key(7), unknown.clone(), none_with_bytes.clone()] {
            let r = join(&plain, keyed, &wrong).await;
            assert_eq!(r, Err(RejectReason::WrongWay), "{wrong:?}");
        }
    }
    // Another way, or none at all, from one moment to the next. Who is in stays in.
    let mut inside = Client::try_join(&tunnel.addr, hello("A", "w", by(true, host_key(7))))
        .await
        .ok()
        .unwrap();
    *expected.lock().unwrap() = Some(host_key(8));
    let no = Err(RejectReason::WrongWay);
    assert_eq!(join(&tunnel, true, &host_key(7)).await, no);
    assert_eq!(join(&tunnel, false, &host_key(8)).await, Ok(()));
    *expected.lock().unwrap() = None;
    for b in [Binding::none(), host_key(7), host_key(8)] {
        assert_eq!(join(&tunnel, true, &b).await, no);
    }
    inside.enter("hub").await;
    tunnel.stop().await;
    plain.stop().await;
}

/// The keys server and world proved.
fn keys(c: &Client) -> (HostPublic, Option<HostPublic>) {
    let p = c.welcome.proof.as_deref().expect("a proof that holds");
    (p.server.key, p.world.map(|w| w.key))
}

/// A world is the same one wherever its folder is, and after a backup is put back; the server's
/// own key stays with the data folder. Players and goods come along.
#[tokio::test]
async fn a_world_keeps_its_key_wherever_its_folder_goes() {
    let (dir, backup, elsewhere) = (Dir::new("key"), Dir::new("key-b"), Dir::new("key-c"));
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    let friend = Client::join(&s, 2).await;
    let (server, world) = keys(&a);
    assert_eq!(keys(&friend), (server, world));
    assert!(world.is_some() && Some(server) != world);
    a.send(put(5, 50, Place::Player(friend.welcome.who))).await;
    assert_eq!(a.answer(5).await, StoreAnswer::Done);
    let other = hello(
        "A",
        "other",
        Identity {
            key: key(1),
            ..Default::default()
        },
    );
    let other = Client::try_join(&s.addr, other).await.ok().unwrap();
    assert!(
        keys(&other).0 == server && keys(&other).1 != world,
        "each its own"
    );
    s.stop().await;
    copy_dir(&dir.0, &backup.0);
    for f in ["server.json", "worlds/w-w/core.json"] {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.0.join(f)).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o600, "{f}");
        }
        assert!(dir.0.join(f).exists());
    }

    // The game goes on; then the backup is put back.
    let s = Server::start(Some(&dir.0)).await;
    let mut a = Client::join(&s, 1).await;
    a.send(put(6, 1, Place::Shared("chest".into()))).await;
    a.answer(6).await;
    s.stop().await;
    std::fs::remove_dir_all(dir.0.join("worlds")).unwrap();
    copy_dir(&backup.0.join("worlds"), &dir.0.join("worlds"));
    let s = Server::start(Some(&dir.0)).await;
    assert_eq!(keys(&Client::join(&s, 1).await), (server, world));
    s.stop().await;

    // Another machine, which has kept other worlds before: only the world's folder moves.
    let s = Server::start(Some(&elsewhere.0)).await;
    s.stop().await;
    copy_dir(
        &backup.0.join("worlds/w-w"),
        &elsewhere.0.join("worlds/w-w"),
    );
    let s = Server::start(Some(&elsewhere.0)).await;
    let mut b = Client::join(&s, 2).await;
    assert_eq!(keys(&b).1, world);
    assert_ne!(keys(&b).0, server);
    assert_eq!(b.welcome.who, friend.welcome.who);
    assert_eq!(b.page().await.players.len(), 2);
    let mine = Place::Player(b.welcome.who);
    b.send(ClientMsg::StoreLook {
        place: mine.clone(),
        watch: false,
    })
    .await;
    let held = b
        .until(|m| match m {
            ServerMsg::Shelf { place, held } if place == mine => Some(held),
            _ => None,
        })
        .await;
    assert_eq!((held.len(), held[0].goods.coins), (1, 50));
    s.stop().await;
}

/// A world from before there were keys gets one, the same again when an old copy of it is put
/// back later, or when what stands there for a key is garbage.
#[tokio::test]
async fn a_world_without_a_key_gets_the_same_one_every_time() {
    let dir = Dir::new("keyless");
    let s = Server::start(Some(&dir.0)).await;
    let first = keys(&Client::join(&s, 1).await);
    s.stop().await;
    let core = dir.0.join("worlds/w-w/core.json");
    let mut old: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&core).unwrap()).unwrap();
    for key in [None, Some("nonsense")] {
        let data = old["data"].as_object_mut().unwrap();
        data.remove("key").expect("written");
        if let Some(k) = key {
            data.insert("key".into(), k.into());
        }
        std::fs::write(&core, old.to_string()).unwrap();
        let s = Server::start(Some(&dir.0)).await;
        // (Nobody the server knows is here: written all the same.)
        let nobody = Client::try_join(&s.addr, hello("X", "w", Identity::default())).await;
        assert!(nobody.ok().unwrap().welcome.proof.is_none());
        s.stop().await;
        old = serde_json::from_slice(&std::fs::read(&core).unwrap()).unwrap();
        assert_eq!(old["data"]["key"].as_str().map(str::len), Some(64));
        let s = Server::start(Some(&dir.0)).await;
        assert_eq!(keys(&Client::join(&s, 1).await), first);
        s.stop().await;
    }
}

/// A server from before there were keys would drop them when it writes, and every world would
/// turn into another one. It reads the number first, and leaves alone what is newer than itself.
#[tokio::test]
async fn an_older_server_leaves_the_keys_alone() {
    let dir = Dir::new("rollback");
    let s = Server::start(Some(&dir.0)).await;
    Client::join(&s, 1).await.enter("cave").await;
    s.stop().await;
    let format = |f: &str| {
        let text = std::fs::read(dir.0.join(f)).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&text).unwrap();
        v["format"].as_u64().unwrap()
    };
    // (Those servers know 1.)
    assert_eq!(format("server.json"), 2);
    assert_eq!(format("worlds/w-w/core.json"), 2);
    // The same rule in this one: a number it doesn't know, and it neither starts nor writes.
    let path = dir.0.join("server.json");
    let newer = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\"format\":2", "\"format\":3");
    std::fs::write(&path, &newer).unwrap();
    assert!(Store::open(Config::new(&dir.0)).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
}

/// A client of another version may end its `Hello` earlier or later than ours: it is told all
/// the same.
#[tokio::test]
async fn a_hello_of_another_shape_still_gets_an_answer() {
    let s = Server::start(None).await;
    let (mut ws, _) = connect_async(format!("ws://{}", s.addr)).await.unwrap();
    let mut old = encode(&hello("Old", "w", Identity::default())).unwrap();
    // (It ends where v22 did, or earlier, and has an old number as its version.)
    old.truncate(old.len() - 37);
    old[1] = 20;
    ws.send(Message::Binary(old.into())).await.unwrap();
    let Some(Ok(Message::Binary(b))) = ws.next().await else {
        panic!("no answer");
    };
    assert_eq!(
        decode::<ServerMsg>(&b).unwrap(),
        ServerMsg::Rejected(RejectReason::VersionMismatch {
            server: PROTOCOL_VERSION
        })
    );
    s.stop().await;
}

/// Lamps of one's own (docs/OWN_LAMPS.md): everybody in the zone sees one lit, whoever comes later finds it, and a restart leaves it.
#[tokio::test]
async fn lamps_burn_through_a_restart_and_whoever_comes_finds_them() {
    fn ask(post: u8, act: LampAct) -> ClientMsg {
        ClientMsg::Lamp { post, act }
    }
    fn now(m: ServerMsg) -> Option<Option<Lamp>> {
        match m {
            ServerMsg::LampNow { lamp, .. } => Some(lamp),
            _ => None,
        }
    }
    fn no(m: ServerMsg) -> Option<LampNo> {
        match m {
            ServerMsg::LampNo { why, .. } => Some(why),
            _ => None,
        }
    }
    const ZONE: &str = "mossgate_walk";
    let post = coop_sim::lamps::posts_in(ZONE)[0].id;
    let dir = Dir::new("lamps");
    let s = Server::start(Some(&dir.0)).await;
    let (mut ann, mut ben) = (Client::join(&s, 1).await, Client::join(&s, 2).await);
    assert!(ann.enter(ZONE).await.lamps.is_empty());
    ben.enter(ZONE).await;
    let bens = ben.welcome.who;
    let design = LampDesign {
        foot: 1,
        head: 2,
        glass: 200,
        words: "Nearly\u{202e} there.\n".into(),
    };
    let with = vec![bens, PublicId(77)];
    let light = LampAct::Light {
        design: design.clone(),
        hung: 1,
        with,
    };
    ann.send(ask(post, light.clone())).await;
    for c in [&mut ann, &mut ben] {
        let l = c.until(now).await.unwrap();
        assert_eq!(
            (l.design.words.as_str(), l.design.glass),
            ("Nearly there.", 0)
        );
        // (Nobody is asked who isn't there.)
        assert_eq!((l.asked, l.keepers.len()), (vec![bens], 1));
    }
    // Nobody builds over it, changes it or takes it down; who was asked shares it.
    ben.send(ask(post, light)).await;
    assert_eq!(ben.until(no).await, LampNo::Taken);
    ben.send(ask(post, LampAct::TakeDown)).await;
    assert_eq!(ben.until(no).await, LampNo::NotYours);
    ben.send(ask(post, LampAct::Hang(2))).await;
    assert_eq!(ann.until(now).await.unwrap().keepers.len(), 2);
    ann.settled().await;
    s.stop().await;

    let s = Server::start(Some(&dir.0)).await;
    let mut cat = Client::join(&s, 3).await;
    let found = cat.enter(ZONE).await.lamps;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].keepers.len(), 2);
    cat.send(ask(post, LampAct::Warm)).await;
    assert_eq!(cat.until(now).await.unwrap().warmed, 1);
    cat.send(ask(post, LampAct::Warm)).await;
    assert_eq!(cat.until(no).await, LampNo::Again);
    let mut ann = Client::join(&s, 1).await;
    ann.send(ClientMsg::MyLamps).await;
    let mine = ann
        .until(|m| match m {
            ServerMsg::MyLamps { lamps } => Some(lamps),
            _ => None,
        })
        .await;
    assert_eq!(mine.len(), 1);
    assert_eq!((mine[0].zone.as_str(), mine[0].warmed), (ZONE, 1));
    ann.enter(ZONE).await;
    ann.send(ask(post, LampAct::TakeDown)).await;
    assert_eq!(ann.until(now).await, None);
    assert!(cat.enter(ZONE).await.lamps.is_empty());
    s.stop().await;

    // A server that keeps nothing keeps no lamps.
    let s = Server::start(None).await;
    let mut ann = Client::join(&s, 1).await;
    ann.enter(ZONE).await;
    ann.send(ask(post, LampAct::Warm)).await;
    assert_eq!(ann.until(no).await, LampNo::Nobody);
    s.stop().await;
}
