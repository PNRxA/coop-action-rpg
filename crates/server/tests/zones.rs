//! The zones run in the server, end to end: a real server and real connections, players who come, fight,
//! vanish and return, and zones that break. Every promise here is one about what the others notice.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coop_protocol::market::chest;
use coop_protocol::secure::{Channel, Joining};
use coop_protocol::*;
use coop_server::store::core::Core;
use coop_server::store::{Config, Loaded, Store};
use coop_server::{
    Content, Control, DevTools, Entrance, Hooks, Limits, Serving, Trip, serve_entrances,
};
use coop_sim::enemy_ai::enemy_def;
use coop_sim::trials::{Act, RunId, TrialKind};
use coop_sim::zone::{GateTrigger, ObjKind};
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const ARENA: &str = "shardcrown_arena";
const FIELD: &str = "rootwound";

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let d = std::env::temp_dir().join(format!("coop-zones-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        Self(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Server {
    addr: String,
    control: Control,
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl Server {
    async fn start(dir: Option<&Path>, flags: &str) -> Self {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let control = Control::default();
        let serving = Serving {
            entrances: vec![Entrance::by_address(l)],
            // (Tests say more in a moment than anybody plays.)
            limits: Limits {
                events_per_sec: 0,
                event_bytes_per_sec: 0,
                ..Default::default()
            },
            store: dir.map(|d| Store::open(Config::new(d)).unwrap()),
            control: control.clone(),
            hooks: Hooks::parse(
                // (The usual world events go by the real clock, and now and then one is where a test looks.)
                std::iter::once("--world-event=vigil@assay_room:100000:60")
                    .chain(flags.split_whitespace())
                    .chain(["--elite-seed=0", "--bot"]),
            ),
            ..Default::default()
        };
        let task = tokio::spawn(serve_entrances(serving, async {
            stopped.await.ok();
        }));
        Self {
            addr,
            control,
            stop,
            task,
        }
    }

    async fn stop(self) {
        self.stop.send(()).ok();
        self.task.await.unwrap().unwrap();
    }
}

struct Player {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// `None`: joined without a key.
    channel: Option<Channel>,
    welcome: Option<Welcome>,
    waiting: VecDeque<ServerMsg>,
    id: PlayerId,
    seq: u32,
    /// The zone's foes as their screen has them, and how often it got news of them.
    foes: BTreeMap<u32, EntityState>,
    snapshots: usize,
    /// What the zone and the others in it said.
    heard: Vec<(PlayerId, GameEvent)>,
}

impl Player {
    async fn join(s: &Server, name: &str) -> Self {
        let who = Identity::default();
        let p = Self::join_as(s, "old", name, Appearance::default(), None, who).await;
        p.unwrap()
    }

    /// `key`: of the one who joins, for all worlds.
    async fn join_as(
        s: &Server,
        world: &str,
        name: &str,
        appearance: Appearance,
        key: Option<PlayerKey>,
        mut who: Identity,
    ) -> Result<Self, RejectReason> {
        let (ws, _) = connect_async(format!("ws://{}", s.addr)).await.unwrap();
        let mut p = Self {
            ws,
            channel: None,
            welcome: None,
            waiting: VecDeque::new(),
            id: PlayerId(0),
            seq: 0,
            foes: BTreeMap::new(),
            snapshots: 0,
            heard: Vec::new(),
        };
        let key = key.map(|k| k.for_world(world));
        who.key = key.map(|k| k.public());
        let hello = ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: name.into(),
            world: world.into(),
            appearance,
            who,
        };
        if let Some(key) = key {
            let joining = Joining::new(hello, key).unwrap();
            let first = Message::Binary(joining.hello().to_vec().into());
            p.ws.send(first).await.unwrap();
            let Some(Ok(Message::Binary(b))) = p.ws.next().await else {
                panic!("no answer");
            };
            if let Ok(ServerMsg::Rejected(why)) = decode(&b) {
                return Err(why);
            }
            let (proof, channel) = joining.answer(&b).unwrap();
            p.ws.send(Message::Binary(proof.into())).await.unwrap();
            p.channel = Some(channel);
        } else {
            p.send(hello).await;
        }
        match p.recv().await {
            ServerMsg::Welcome(w) => {
                p.id = w.your_id;
                p.welcome = Some(w);
                Ok(p)
            }
            ServerMsg::Rejected(why) => Err(why),
            other => panic!("{other:?}"),
        }
    }

    /// In `zone` as their first one, standing at `at`.
    async fn at(s: &Server, name: &str, zone: &str, at: [f32; 2]) -> (Self, ZoneWelcome) {
        let mut p = Self::join(s, name).await;
        let z = p.enter(zone).await;
        p.stands(at).await;
        (p, z)
    }

    async fn send(&mut self, m: ClientMsg) {
        let mut b = encode(&m).unwrap();
        if let Some(c) = &mut self.channel {
            b = c.seal.seal(&b);
        }
        self.ws.send(Message::Binary(b.into())).await.unwrap();
    }

    async fn says(&mut self, ev: GameEvent) {
        self.send(ClientMsg::Event(ev)).await;
    }

    async fn stands(&mut self, pos: [f32; 2]) {
        let st = PlayerState {
            pos,
            facing: 1,
            hp: 100,
            max_hp: 100,
            ..Default::default()
        };
        self.send(ClientMsg::State(st)).await;
    }

    /// The next message, written down.
    async fn recv(&mut self) -> ServerMsg {
        let m = loop {
            if let Some(m) = self.waiting.pop_front() {
                break m;
            }
            let f = tokio::time::timeout(Duration::from_secs(20), self.ws.next())
                .await
                .expect("nothing comes any more")
                .expect("ended")
                .unwrap();
            if let Message::Binary(b) = f {
                let b = match &mut self.channel {
                    Some(c) => c.open.open(&b).expect("a frame with a wrong tag"),
                    None => &b[..],
                };
                match decode(b).unwrap() {
                    ServerMsg::Bundle { frames } => {
                        let all = frames.iter().map(|f| decode::<ServerMsg>(f).unwrap());
                        self.waiting.extend(all);
                    }
                    m => break m,
                }
            }
        };
        match &m {
            ServerMsg::EntityStates { states } => {
                self.snapshots += 1;
                self.foes.extend(states.iter().map(|e| (e.id.0, *e)));
            }
            ServerMsg::Event { from, event } => self.heard.push((*from, event.clone())),
            ServerMsg::ZoneWelcome(z) => {
                self.foes = z.entities.iter().map(|e| (e.id.0, *e)).collect();
                self.heard.clear();
            }
            _ => {}
        }
        m
    }

    async fn enter(&mut self, zone: &str) -> ZoneWelcome {
        self.send(ClientMsg::SetZone {
            zone: zone.into(),
            visitor: Visitor::default(),
        })
        .await;
        loop {
            match self.recv().await {
                ServerMsg::ZoneWelcome(z) => {
                    assert_eq!(z.zone, zone);
                    return z;
                }
                _ => continue,
            }
        }
    }

    /// The first message `f` makes something of. (Those before it are gone.)
    async fn first<T>(&mut self, f: impl Fn(ServerMsg) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            assert!(Instant::now() < end, "it never comes");
            if let Some(v) = f(self.recv().await) {
                return v;
            }
        }
    }

    async fn asks(&mut self, id: u64, give: Goods, op: StoreOp) -> StoreAnswer {
        self.send(ClientMsg::Store(StoreReq { id, give, op })).await;
        self.first(|m| match m {
            ServerMsg::StoreAnswer { id: i, answer } if i == id => Some(answer),
            _ => None,
        })
        .await
    }

    async fn delivery(&mut self) -> Delivery {
        self.first(|m| match m {
            ServerMsg::Delivery(d) => Some(d),
            _ => None,
        })
        .await
    }

    async fn shelf(&mut self, place: Place) -> Vec<Held> {
        let look = ClientMsg::StoreLook {
            place: place.clone(),
            watch: false,
        };
        self.send(look).await;
        self.first(|m| match m {
            ServerMsg::Shelf { place: p, held } if p == place => Some(held),
            _ => None,
        })
        .await
    }

    /// Plays until `done`, `secs` at most.
    async fn until(&mut self, what: &str, secs: f32, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs_f32(secs);
        while !done(self) {
            assert!(Instant::now() < end, "never came: {what}");
            tokio::time::timeout(Duration::from_millis(50), self.recv())
                .await
                .ok();
        }
    }

    async fn plays(&mut self, secs: f32) {
        let end = Instant::now() + Duration::from_secs_f32(secs);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            tokio::time::timeout(left, self.recv()).await.ok();
        }
    }

    fn blow(&self, entity: u32, damage: i32) -> GameEvent {
        GameEvent::Hit(Hit {
            seq: self.seq,
            entity: EntityId(entity),
            damage,
            crit: false,
            knockback: [0.0; 2],
            hold_ms: 0,
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
        })
    }

    async fn hit(&mut self, entity: u32, damage: i32) -> u32 {
        self.seq += 1;
        let ev = self.blow(entity, damage);
        self.says(ev).await;
        self.seq
    }

    /// Strikes foe `id` down, whatever it has up against blows.
    async fn kills(&mut self, id: u32) {
        for _ in 0..200 {
            self.hit(id, 1_000_000).await;
            self.plays(0.05).await;
            if self.deaths(id) > 0 {
                return;
            }
        }
        panic!("e={id} doesn't fall");
    }

    fn deaths(&self, id: u32) -> usize {
        let of =
            |e: &GameEvent| matches!(e, GameEvent::EntityDied { entity, .. } if entity.0 == id);
        self.heard.iter().filter(|(_, e)| of(e)).count()
    }

    /// The answers to blow `seq` of `by`: how much life was left.
    fn answers(&self, by: PlayerId, seq: u32) -> Vec<i32> {
        let of = |(_, e): &(PlayerId, GameEvent)| match e {
            GameEvent::HitResolved {
                attacker,
                seq: s,
                hp,
                ..
            } => (*attacker == by && *s == seq).then_some(*hp),
            _ => None,
        };
        self.heard.iter().filter_map(of).collect()
    }

    /// Share of its life foe `id` has left.
    fn share(&self, id: u32) -> f32 {
        let e = &self.foes[&id];
        e.hp as f32 / e.max_hp as f32
    }

    /// Of `n` and more people talking at once: everybody's line is read.
    async fn all_play(all: &mut [Self], secs: f32) {
        futures_util::future::join_all(all.iter_mut().map(|p| p.plays(secs))).await;
    }
}

/// The boss of the arena, its gate, and a place beside it.
fn boss() -> (u32, String, [f32; 2]) {
    let z = Content::built_in().zone(ARENA).unwrap();
    let foes = z.enemy_spawners();
    let is = |k: &str| coop_sim::enemy_ai::kind_id(k).is_some_and(|k| enemy_def(k).is_boss());
    let n = foes.iter().position(|(s, _)| is(&s.kind)).unwrap();
    let gate = z.objects.iter();
    let gate = gate.filter(|o| matches!(o.kind, ObjKind::Gate(GateTrigger::Boss)));
    let at = foes[n].1;
    let id = gate.map(|o| o.id.clone()).next().unwrap();
    (n as u32, id, [at.x + 60.0, at.y])
}

/// Whoever leaves a boss fight, by the door or by a cut line, whoever was there first: for the others the same
/// boss fights on without a gap, a jump or a healed wound, and dies once.
#[tokio::test(flavor = "multi_thread")]
async fn a_fight_goes_on_whoever_quits_or_vanishes() {
    let (id, _, at) = boss();
    for (who, vanishes) in [(0, true), (0, false), (1, true)] {
        let s = Server::start(None, "").await;
        let mut all = Vec::new();
        for name in ["A", "B", "C"] {
            all.push(Player::at(&s, name, ARENA, at).await.0);
        }
        for p in &mut all {
            p.hit(id, 900).await;
        }
        Player::all_play(&mut all, 2.0).await;
        assert!(all[2].foes[&id].ai.phase > 0, "it fights");
        let mut gone = all.remove(who);
        if vanishes {
            drop(gone);
        } else {
            gone.send(ClientMsg::Leave).await;
        }
        let last = &mut all[1];
        let (mut was, mut share) = (last.foes[&id], last.share(id));
        let (mut pause, mut at_once) = (Duration::ZERO, Instant::now());
        let end = Instant::now() + Duration::from_secs(3);
        let mut left = false;
        while Instant::now() < end {
            match last.recv().await {
                ServerMsg::PlayerLeft { .. } => left = true,
                ServerMsg::EntityStates { states } if states.iter().any(|e| e.id.0 == id) => {
                    pause = pause.max(at_once.elapsed());
                    at_once = Instant::now();
                    let now = last.foes[&id];
                    let moved = (now.pos[0] - was.pos[0]).hypot(now.pos[1] - was.pos[1]);
                    assert!(moved < 120.0, "it jumped {moved} px: {was:?} {now:?}");
                    assert!(last.share(id) <= share + 0.001, "it healed");
                    assert!(now.ai.phase >= was.ai.phase, "the fight began again");
                    (was, share) = (now, last.share(id));
                }
                _ => {}
            }
        }
        assert!(left && pause < Duration::from_millis(700), "{pause:?}");
        // One death for one kill, for everybody who is there.
        all[0].kills(id).await;
        Player::all_play(&mut all, 0.5).await;
        for p in &all {
            assert_eq!(p.deaths(id), 1);
        }
        s.stop().await;
    }
}

/// Everybody goes in the middle of it: wounds, the dead and what was opened are as they were left, also for
/// somebody else, and after a restart of the server.
#[tokio::test(flavor = "multi_thread")]
async fn a_zone_everybody_left_is_as_they_left_it() {
    let dir = Dir::new("left");
    let s = Server::start(Some(&dir.0), "").await;
    let (mut a, first) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let (mut b, _) = Player::at(&s, "B", FIELD, [104.0, 368.0]).await;
    let lever = GameEvent::PropChanged {
        id: "rootwound/lever9".into(),
        state: 1,
    };
    a.says(lever).await;
    b.kills(1).await;
    let seq = b.hit(4, 20).await;
    let by = b.id;
    a.until("the answer", 5.0, |a| !a.answers(by, seq).is_empty())
        .await;
    // The last blow, and out in the same breath: it counts.
    let share = a.share(4);
    a.hit(4, 100).await;
    drop(b);
    a.enter("hub").await;
    let check = |z: &ZoneWelcome| {
        let of = |id: u32| z.entities.iter().find(|e| e.id.0 == id).unwrap();
        assert!(of(1).hp <= 0, "the dead stay dead");
        let now = of(4).hp as f32 / of(4).max_hp as f32;
        assert!(now < share - 0.05, "{now} of {share}");
        assert_eq!(z.seed, first.seed);
        assert!(z.props.contains(&("rootwound/lever9".into(), 1)));
        now
    };
    let was = check(&a.enter(FIELD).await);
    a.stands([104.0, 368.0]).await;
    a.plays(1.5).await;
    // In the middle of the next fight the server stops.
    a.hit(3, 30).await;
    a.plays(0.3).await;
    let wounded = a.share(3);
    assert!(wounded < 1.0);
    s.stop().await;
    let s = Server::start(Some(&dir.0), "").await;
    let (c, z) = Player::at(&s, "C", FIELD, [104.0, 368.0]).await;
    assert!((check(&z) - was).abs() < 0.02);
    assert!((c.share(3) - wounded).abs() < 0.02);
    // A rest with nobody there: all of them again, the lever as it was.
    let (mut a, _) = Player::at(&s, "A", "hub", [0.0; 2]).await;
    drop(c);
    tokio::time::sleep(Duration::from_millis(300)).await;
    a.says(GameEvent::WorldRested).await;
    let z = a.enter(FIELD).await;
    assert!(z.seed != first.seed && z.props.contains(&("rootwound/lever9".into(), 1)));
    let up = |z: &ZoneWelcome| z.entities.iter().filter(|e| e.id.0 < 7 && e.hp > 0).count();
    assert_eq!(up(&z), 7);
    s.stop().await;
}

/// Somebody rests while others are in the zone: what fell there comes back as long as nobody sees it, and it
/// comes back only once.
#[tokio::test(flavor = "multi_thread")]
async fn a_rest_elsewhere_reaches_a_zone_that_runs() {
    let s = Server::start(None, "").await;
    let (mut a, _) = Player::at(&s, "A", FIELD, [500.0, 368.0]).await;
    let (mut b, _) = Player::at(&s, "B", "hub", [0.0; 2]).await;
    a.kills(6).await;
    a.until("its body", 3.0, |a| a.foes[&6].hp <= 0).await;
    a.stands([104.0, 368.0]).await;
    a.plays(1.5).await;
    assert!(a.foes[&6].hp <= 0);
    b.says(GameEvent::WorldRested).await;
    // (Far out of their range: they are told once, all the same.)
    a.until("its return", 5.0, |a| a.foes[&6].hp > 0).await;
    s.stop().await;
}

/// A late joiner has all of the fight in their welcome, and what they aren't told there they hear after it.
#[tokio::test(flavor = "multi_thread")]
async fn a_welcome_has_everything_for_the_first_frame() {
    let (id, gate, at) = boss();
    let s = Server::start(None, "").await;
    let (mut a, z) = Player::at(&s, "A", ARENA, at).await;
    assert_eq!((z.scale, z.shots.len(), z.stale), (1, 0, false));
    assert!(z.trial.is_none() && z.event.is_none());
    assert_eq!(z.entities.iter().filter(|e| e.hp > 0).count(), 1);
    let (mut b, z) = Player::at(&s, "B", ARENA, at).await;
    assert_eq!((z.scale, z.players.len()), (2, 1));
    a.hit(id, 1000).await;
    let before = z.props.contains(&(gate.clone(), 2));
    let shut = |p: &Player| {
        before
            || p.heard
                .iter()
                .any(|(_, e)| matches!(e, GameEvent::PropChanged { id, state: 2 } if *id == gate))
    };
    b.until("the gate shuts", 10.0, shut).await;
    // (A boss at one's feet only strikes; from a distance it throws.)
    for p in [&mut a, &mut b] {
        p.stands([at[0] + 200.0, at[1]]).await;
    }
    let mut attacks = 0;
    let mut shots = 0;
    for n in 0..40 {
        let fired = |p: &Player| {
            let is =
                |(_, e): &(PlayerId, GameEvent)| matches!(e, GameEvent::ProjectileFired { .. });
            p.heard.iter().any(is)
        };
        b.heard.clear();
        b.until("a shot", 30.0, fired).await;
        let known: Vec<u32> = seqs(&b);
        let mut c = Player::join(&s, &format!("C{n}")).await;
        let z = c.enter(ARENA).await;
        assert!(z.props.contains(&(gate.clone(), 2)));
        assert_eq!(z.scale, 3);
        let foe = z.entities.iter().find(|e| e.id.0 == id).unwrap();
        assert!(foe.ai.phase > 0 && foe.hp < foe.max_hp && foe.aggro);
        attacks += usize::from(foe.ai.t > 0.0 && foe.ai.mode > 1);
        shots += z.shots.len();
        for shot in &z.shots {
            assert!(shot.age >= 0.0 && shot.age < 10.0);
        }
        // Every shot fired is in the welcome or comes after it, and not twice.
        c.plays(0.3).await;
        b.plays(0.1).await;
        let later = seqs(&c);
        let there: Vec<u32> = z.shots.iter().map(|s| s.seq).collect();
        assert!(
            later.iter().all(|s| !there.contains(s)),
            "{there:?} {later:?}"
        );
        let newest = there.iter().chain(&known).max().copied().unwrap_or(0);
        for s in seqs(&b).into_iter().filter(|s| *s > newest) {
            let last = later.iter().max().copied().unwrap_or(0);
            assert!(s > last || later.contains(&s), "shot {s} was never said");
        }
        drop(c);
        b.until("they are gone", 5.0, |b| {
            let scaled = b.heard.iter().rev().find_map(|(_, e)| match e {
                GameEvent::EnemyScale { players } => Some(*players),
                _ => None,
            });
            scaled == Some(2)
        })
        .await;
        if attacks > 0 && shots > 0 && n >= 2 {
            s.stop().await;
            return;
        }
    }
    panic!("{attacks} attacks, {shots} shots seen in forty welcomes");
}

fn seqs(p: &Player) -> Vec<u32> {
    let of = |(_, e): &(PlayerId, GameEvent)| match e {
        GameEvent::ProjectileFired { seq, .. } => Some(*seq),
        _ => None,
    };
    p.heard.iter().filter_map(of).collect()
}

/// Everybody leaves in the middle of a world event, somebody rests, and they come back: it goes on where it
/// was. (Also in a zone with nothing in it that could be opened.)
#[tokio::test(flavor = "multi_thread")]
async fn a_world_event_goes_on_after_a_rest() {
    for zone in ["echo_pools", FIELD] {
        let s = Server::start(None, &format!("--world-event=vigil@{zone}:3000:2990")).await;
        let (mut a, _) = Player::at(&s, "A", zone, [104.0, 368.0]).await;
        let sent = |a: &Player| {
            let mut up = a.foes.iter().filter(|(id, e)| **id >= 900 && e.hp > 0);
            up.next().map(|(id, _)| *id)
        };
        a.until("its creatures", 15.0, |a| sent(a).is_some()).await;
        let one = sent(&a).unwrap();
        a.kills(one).await;
        a.enter("hub").await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        a.says(GameEvent::WorldRested).await;
        let now = a.enter(zone).await.event.expect("it runs");
        assert_eq!(now.progress, 1, "{zone}");
        s.stop().await;
    }
}

/// The same for a trial that has begun and an event under way. The rest of the world hears of the trial, in
/// the name of somebody in it.
#[tokio::test(flavor = "multi_thread")]
async fn trials_and_events_are_in_the_welcome() {
    let s = Server::start(None, "--world-event=hunt@rootwound:3000:2990").await;
    let zone = RunId::new(TrialKind::ALL[0], 7, 20, 0).zone_id();
    let mut far = Player::join(&s, "Far").await;
    far.enter("hub").await;
    let (mut a, z) = Player::at(&s, "A", &zone, [100.0, 100.0]).await;
    assert_eq!(z.trial.as_ref().map(|t| t.phase), Some(0));
    let ring = GameEvent::TrialAct {
        act: Act::Begin.num(),
        arg: 0,
        pos: [100.0, 100.0],
    };
    a.says(ring.clone()).await;
    a.until("the bell", 5.0, |a| {
        let is =
            |(_, e): &(PlayerId, GameEvent)| matches!(e, GameEvent::TrialState(t) if t.phase == 1);
        a.heard.iter().any(is)
    })
    .await;
    let (b, z) = Player::at(&s, "B", &zone, [100.0, 100.0]).await;
    assert_eq!(z.trial.map(|t| t.phase), Some(1));
    // (What they ask of the zone is nobody else's to hear.)
    assert!(b.heard.iter().all(|(_, e)| *e != ring));
    let by = a.id;
    far.until("the notice", 5.0, |f| {
        let is = |(from, e): &(PlayerId, GameEvent)| {
            *from == by
                && matches!(e, GameEvent::TrialNotice { zone: z, phase: 1, .. } if *z == zone)
        };
        f.heard.iter().any(is)
    })
    .await;
    let (mut a, _) = Player::at(&s, "E", FIELD, [104.0, 368.0]).await;
    let runs = |a: &Player| {
        let is = |(_, e): &(PlayerId, GameEvent)| matches!(e, GameEvent::WorldEventState { .. });
        a.heard.iter().any(is)
    };
    a.until("the event", 15.0, runs).await;
    let (_, z) = Player::at(&s, "F", FIELD, [104.0, 368.0]).await;
    assert!(z.event.is_some_and(|e| !e.done && e.goal > 0));
    s.stop().await;
}

/// A trial that has begun and can't be taken up again, whether its zone starts afresh or isn't simulated any
/// more: whoever is in it is told so, by the welcome that tells whoever comes later.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_is_in_a_trial_hears_that_it_is_over() {
    let s = Server::start(None, "").await;
    for (run, panics) in [(1, 4), (2, 5)] {
        let zone = RunId::new(TrialKind::Lantern, run, 20, 0).zone_id();
        let (mut a, _) = Player::at(&s, "A", &zone, [100.0, 100.0]).await;
        let (mut b, z) = Player::at(&s, "B", &zone, [100.0, 100.0]).await;
        assert!(!z.stale);
        let ring = GameEvent::TrialAct {
            act: Act::Begin.num(),
            arg: 0,
            pos: [100.0, 100.0],
        };
        a.says(ring).await;
        let runs =
            |(_, e): &(PlayerId, GameEvent)| matches!(e, GameEvent::TrialState(t) if t.phase == 2);
        b.until("the start", 15.0, |b| b.heard.iter().any(runs))
            .await;
        s.control.trip_zone(&zone, Trip::Panic(panics));
        for p in [&mut a, &mut b] {
            let again = p.first(|m| match m {
                ServerMsg::ZoneWelcome(z) => Some(z),
                _ => None,
            });
            let z = again.await;
            assert!(z.zone == zone && z.stale && z.trial.is_none() && z.players.len() == 1);
        }
        s.control.trip_zone(&zone, Trip::Panic(0));
        let (_c, z) = Player::at(&s, "C", &zone, [100.0, 100.0]).await;
        assert!(z.stale);
        // (Once is enough.)
        let end = Instant::now() + Duration::from_millis(500);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            let m = tokio::time::timeout(left, a.recv()).await;
            assert!(!matches!(m, Ok(ServerMsg::ZoneWelcome(_))));
        }
    }
    s.stop().await;
}

/// Eight in one zone and eight in another, all of them fighting: everybody's blow counts once and everybody
/// there hears of it; the other zone's fight is none of theirs.
#[tokio::test(flavor = "multi_thread")]
async fn two_full_zones_fight_at_once() {
    let (id, _, at) = boss();
    let s = Server::start(None, "").await;
    let (mut one, mut two) = (Vec::new(), Vec::new());
    for n in 0..8 {
        one.push(Player::at(&s, &format!("A{n}"), ARENA, at).await.0);
        two.push(
            Player::at(&s, &format!("B{n}"), FIELD, [104.0, 368.0])
                .await
                .0,
        );
    }
    for _ in 0..20 {
        for p in &mut one {
            p.hit(id, 7).await;
        }
        for p in &mut two {
            p.hit(4, 1).await;
        }
        let (a, b) = (
            Player::all_play(&mut one, 0.05),
            Player::all_play(&mut two, 0.05),
        );
        tokio::join!(a, b);
    }
    let (a, b) = (
        Player::all_play(&mut one, 0.5),
        Player::all_play(&mut two, 0.5),
    );
    tokio::join!(a, b);
    for all in [&one, &two] {
        let ids: Vec<PlayerId> = all.iter().map(|p| p.id).collect();
        for p in all {
            for by in &ids {
                for seq in 1..=20 {
                    assert_eq!(p.answers(*by, seq).len(), 1, "{by:?} {seq}");
                }
            }
            let of = |(_, e): &(PlayerId, GameEvent)| match e {
                GameEvent::HitResolved { attacker, .. } => ids.contains(attacker),
                _ => true,
            };
            assert!(p.heard.iter().all(of));
        }
    }
    s.stop().await;
}

/// A blow sent twice (a line that hiccups) counts once, and everybody hears one answer.
#[tokio::test(flavor = "multi_thread")]
async fn a_blow_counts_once() {
    let s = Server::start(None, "").await;
    let (mut a, _) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let (mut b, _) = Player::at(&s, "B", FIELD, [104.0, 368.0]).await;
    let full = b.foes[&4].hp;
    let seq = a.hit(4, 10).await;
    let again = a.blow(4, 10);
    for _ in 0..5 {
        a.says(again.clone()).await;
        a.plays(0.05).await;
    }
    b.plays(0.5).await;
    let by = a.id;
    for p in [&a, &b] {
        assert_eq!(p.answers(by, seq).len(), 1);
    }
    assert_eq!(b.answers(by, seq)[0], b.foes[&4].hp);
    assert!(b.foes[&4].hp > full - 40);
    // What only the zone may say, said by a player, reaches nobody.
    let died = GameEvent::EntityDied {
        entity: EntityId(4),
        pos: [0.0; 2],
        xp: 1000,
        seed: 1,
        kind: 4,
    };
    a.says(died).await;
    a.says(GameEvent::Ping {
        pos: [0.0; 2],
        kind: 1,
    })
    .await;
    b.until("the ping", 5.0, |b| {
        b.heard
            .iter()
            .any(|(_, e)| matches!(e, GameEvent::Ping { .. }))
    })
    .await;
    assert_eq!(b.deaths(4), 0);
    s.stop().await;
}

/// Somebody sends blows without end: another one's are answered as fast as ever, and nobody has to go.
#[tokio::test(flavor = "multi_thread")]
async fn a_flood_of_blows_delays_nobody_elses() {
    let s = Server::start(None, "").await;
    let (mut evil, _) = Player::at(&s, "Evil", FIELD, [104.0, 368.0]).await;
    let (mut a, _) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let stop = Instant::now() + Duration::from_secs(4);
    let flood = tokio::spawn(async move {
        let mut n = 0;
        while Instant::now() < stop {
            evil.hit(4, 0).await;
            n += 1;
        }
        (evil, n)
    });
    a.plays(0.5).await;
    let by = a.id;
    let mut worst = Duration::ZERO;
    for _ in 0..20 {
        let t = Instant::now();
        let seq = a.hit(6, 1).await;
        a.until("the answer", 5.0, |a| !a.answers(by, seq).is_empty())
            .await;
        worst = worst.max(t.elapsed());
        a.plays(0.1).await;
    }
    let (evil, n) = flood.await.unwrap();
    println!("{n} blows, worst answer {worst:?}");
    assert!(
        n > 5000 && worst < Duration::from_millis(500),
        "{n} {worst:?}"
    );
    a.send(ClientMsg::AskWorld).await;
    loop {
        match a.recv().await {
            ServerMsg::PlayerLeft { .. } => panic!("somebody had to go"),
            ServerMsg::WorldPage(_) => break,
            _ => {}
        }
    }
    drop(evil);
    s.stop().await;
}

/// A zone that panics is made again where it was; the others in the server notice nothing. Again and again, and
/// its foes start over; and if even that fails, players are still passed on to each other there.
#[tokio::test(flavor = "multi_thread")]
async fn a_zone_that_panics_falls_alone() {
    let (id, gate, at) = boss();
    let s = Server::start(None, "").await;
    let (mut a, _) = Player::at(&s, "A", ARENA, at).await;
    let (mut b, _) = Player::at(&s, "B", ARENA, at).await;
    let (mut c, _) = Player::at(&s, "C", FIELD, [104.0, 368.0]).await;
    a.hit(id, 5000).await;
    a.plays(1.5).await;
    let share = a.share(id);
    assert!(share < 1.0 && a.foes[&id].ai.phase > 0);
    // Once.
    s.control.trip_zone(ARENA, Trip::Panic(1));
    b.plays(1.0).await;
    let now = b.foes[&id];
    assert!(
        now.ai.phase > 0 && (b.share(id) - share).abs() < 0.01,
        "{now:?}"
    );
    let (by, seq) = (b.id, b.hit(id, 100).await);
    a.until("an answer", 5.0, |a| !a.answers(by, seq).is_empty())
        .await;
    let (d, z) = Player::at(&s, "D", ARENA, at).await;
    assert!(z.players.len() == 2 && z.props.contains(&(gate.clone(), 2)));
    drop(d);
    // Four times in a row: whole and at home, and the gate is open for whoever was locked in.
    c.snapshots = 0;
    s.control.trip_zone(ARENA, Trip::Panic(3));
    b.heard.clear();
    b.until("a new beginning", 5.0, |b| b.share(id) > 0.999)
        .await;
    let open = |(from, e): &(PlayerId, GameEvent)| {
        *from == PlayerId::ZONE
            && matches!(e, GameEvent::PropChanged { id, state: 1 } if *id == gate)
    };
    assert!(b.heard.iter().any(open));
    let (by, seq) = (b.id, b.hit(id, 100).await);
    a.until("an answer", 5.0, |a| !a.answers(by, seq).is_empty())
        .await;
    // Not even so. The boss had shut them in again: nobody is left who could let them out later.
    let shut = |(_, e): &(PlayerId, GameEvent)| matches!(e, GameEvent::PropChanged { id, state: 2 } if *id == gate);
    b.until("the gate shuts", 10.0, |b| b.heard.iter().any(shut))
        .await;
    b.heard.clear();
    s.control.trip_zone(ARENA, Trip::Panic(5));
    b.until("the gate opens", 5.0, |b| b.heard.iter().any(open))
        .await;
    let ping = GameEvent::Ping {
        pos: [0.0; 2],
        kind: 2,
    };
    a.says(ping.clone()).await;
    b.until("the ping", 5.0, |b| b.heard.iter().any(|(_, e)| *e == ping))
        .await;
    let (e, z) = Player::at(&s, "E", ARENA, at).await;
    assert_eq!(z.players.len(), 2);
    assert!(z.props.contains(&(gate.clone(), 1)));
    // The zone next door ran all the while.
    c.plays(0.5).await;
    let seq = c.hit(4, 5).await;
    let by = c.id;
    c.until("an answer", 5.0, |c| !c.answers(by, seq).is_empty())
        .await;
    assert!(c.snapshots > 15, "{}", c.snapshots);
    // When all have left and somebody comes back, it runs again.
    drop((a, b, e));
    s.control.trip_zone(ARENA, Trip::Panic(0));
    tokio::time::sleep(Duration::from_millis(300)).await;
    c.enter(ARENA).await;
    c.stands(at).await;
    let seq = c.hit(id, 5).await;
    c.until("an answer", 5.0, |c| !c.answers(by, seq).is_empty())
        .await;
    s.stop().await;
}

/// A zone that hangs, or takes ten times as long as it may, holds one thread: the others go on, people come and
/// go, and what hung begins anew.
#[tokio::test(flavor = "multi_thread")]
async fn a_zone_that_hangs_holds_nobody_else() {
    let (id, _, at) = boss();
    let s = Server::start(None, "").await;
    let (mut a, _) = Player::at(&s, "A", ARENA, at).await;
    let (mut c, _) = Player::at(&s, "C", FIELD, [104.0, 368.0]).await;
    a.hit(id, 5000).await;
    a.plays(0.5).await;
    s.control
        .trip_zone(ARENA, Trip::Hang(Duration::from_secs(12)));
    c.plays(0.3).await;
    let by = c.id;
    let answered = async |c: &mut Player| {
        let mut worst = Duration::ZERO;
        for _ in 0..10 {
            let t = Instant::now();
            let seq = c.hit(4, 1).await;
            c.until("the answer", 5.0, |c| !c.answers(by, seq).is_empty())
                .await;
            worst = worst.max(t.elapsed());
        }
        worst
    };
    let worst = answered(&mut c).await;
    assert!(worst < Duration::from_millis(300), "{worst:?}");
    // Somebody walks into the zone that hangs: they get in when it runs again, on another thread.
    let t = Instant::now();
    let (mut b, z) = Player::at(&s, "B", ARENA, at).await;
    assert!(t.elapsed() < Duration::from_secs(8), "{:?}", t.elapsed());
    assert_eq!(z.players.len(), 1);
    let (by_b, seq) = (b.id, b.hit(id, 100).await);
    a.until("an answer", 5.0, |a| !a.answers(by_b, seq).is_empty())
        .await;
    // A slow one loses time; whoever is next door doesn't.
    s.control
        .trip_zone(ARENA, Trip::Slow(Duration::from_millis(150)));
    b.plays(0.5).await;
    let worst = answered(&mut c).await;
    assert!(worst < Duration::from_millis(300), "{worst:?}");
    let seq = b.hit(id, 100).await;
    a.until("a late answer", 5.0, |a| !a.answers(by_b, seq).is_empty())
        .await;
    let t = Instant::now();
    s.stop().await;
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
}

/// Two who walk through every zone there is get the right welcome each time, however fast they go.
#[tokio::test(flavor = "multi_thread")]
async fn players_run_through_many_zones() {
    let s = Server::start(None, "").await;
    let mut a = Player::join(&s, "A").await;
    let mut b = Player::join(&s, "B").await;
    // Through every level, a dive's rooms and names somebody made up: each welcome is the right one.
    let mut zones: Vec<String> = LEVELS.iter().map(|z| (*z).to_owned()).collect();
    zones.extend((0..5).map(|n| coop_sim::sounding::RoomId::first(n, 1).zone_id()));
    zones.extend(["lodge-1".to_owned(), "nowhere".to_owned()]);
    for zone in &zones {
        let (x, y) = tokio::join!(a.enter(zone), b.enter(zone));
        assert!(!x.players.is_empty() || !y.players.is_empty(), "{zone}");
        let foes = coop_server::Content::built_in().zone(zone);
        let foes = foes.map_or(0, |z| z.enemy_spawners().len());
        assert!(x.entities.len() >= foes, "{zone}");
    }
    // In and out faster than anything is built: the last word counts.
    for n in 0..60 {
        a.send(ClientMsg::SetZone {
            zone: LEVELS[n % LEVELS.len()].into(),
            visitor: Visitor::default(),
        })
        .await;
    }
    a.send(ClientMsg::SetZone {
        zone: FIELD.into(),
        visitor: Visitor::default(),
    })
    .await;
    loop {
        if let ServerMsg::ZoneWelcome(z) = a.recv().await
            && z.zone == FIELD
        {
            break;
        }
    }
    // (Nobody waits for them.)
    let t = Instant::now();
    b.enter(ARENA).await;
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    s.stop().await;
}

/// On a server that is nobody's game: nobody may use the developer tools unless it was started so.
#[tokio::test(flavor = "multi_thread")]
async fn a_dedicated_server_refuses_developer_commands() {
    let s = Server::start(None, "").await;
    let (mut a, _) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let told = |a: &Player| {
        let of = |(from, e): &(PlayerId, GameEvent)| match e {
            GameEvent::Dev { line } if *from == PlayerId::ZONE => Some(line.clone()),
            _ => None,
        };
        a.heard.iter().rev().find_map(of)
    };
    let kill = GameEvent::Dev {
        line: "kill".into(),
    };
    // Alone in the zone, and in the world: all the same.
    a.says(kill.clone()).await;
    a.until("a refusal", 5.0, |a| told(a).is_some()).await;
    assert!(told(&a).unwrap().contains("off in this world"));
    a.plays(0.3).await;
    assert!(a.foes.values().any(|e| e.id.0 < 7 && e.hp > 0));
    s.control.set_dev_tools(DevTools::HostOnly);
    a.says(kill.clone()).await;
    a.plays(0.3).await;
    assert!(told(&a).unwrap().contains("off in this world"));
    s.control.set_dev_tools(DevTools::Everyone);
    a.says(kill).await;
    a.until("a massacre", 5.0, |a| {
        told(a).is_some_and(|l| l.ends_with(" hit"))
    })
    .await;
    s.stop().await;
}

/// Foes that a developer command holds move again when whoever gave it leaves, and when the tools are switched
/// off: nobody who is there could end it then.
#[tokio::test(flavor = "multi_thread")]
async fn foes_dont_stand_still_for_somebody_who_is_gone() {
    let s = Server::start(None, "").await;
    s.control.set_dev_tools(DevTools::Everyone);
    let (mut a, _) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let freeze = GameEvent::Dev {
        line: "freeze on".into(),
    };
    let moved = async |p: &mut Player| {
        let was = p.foes.clone();
        p.plays(1.5).await;
        p.foes.iter().any(|(id, e)| was[id].pos != e.pos)
    };
    for quits in [true, false] {
        let (mut b, _) = Player::at(&s, "B", FIELD, [104.0, 368.0]).await;
        b.says(freeze.clone()).await;
        let told = |(_, e): &(PlayerId, GameEvent)| matches!(e, GameEvent::Dev { .. });
        b.until("an answer", 5.0, |b| b.heard.iter().any(told))
            .await;
        a.plays(0.5).await;
        assert!(!moved(&mut a).await);
        if quits {
            drop(b);
        } else {
            s.control.set_dev_tools(DevTools::Off);
        }
        a.plays(0.5).await;
        assert!(moved(&mut a).await, "quits: {quits}");
    }
    s.stop().await;
}

// ---- Worlds of the released versions ------------------------------------------------------------------

/// The versions whose worlds are in `fixtures/worlds/`, made there by their own servers.
const RELEASED: [&str; 2] = ["v0.2.0", "v0.3.0"];
/// The two worlds of each, and the players in them.
const OLD: &str = "old";
const DARK: &str = "dark";
const ADA: u8 = 7;
const BEN: u8 = 8;
/// (The world had to forget her: her things wait.)
const CLEO: u8 = 9;

fn public(n: u8, world: &str) -> PublicId {
    PublicId::of_hash(&PlayerKey([n; 32]).for_world(world).public().hash())
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

/// As it is in a file. (By way of the text: numbers there are as short as they can be.)
fn as_json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    json(&serde_json::to_string(v).unwrap())
}

/// Every field of `old` is in `new` too, and says the same. (New ones may stand beside them.)
fn all_there(at: &str, old: &serde_json::Value, new: &serde_json::Value) {
    use serde_json::Value::{Array, Object};
    match (old, new) {
        (Object(o), Object(n)) => {
            for (k, v) in o {
                let new = n.get(k).unwrap_or_else(|| panic!("{at}/{k} is lost"));
                all_there(&format!("{at}/{k}"), v, new);
            }
        }
        (Array(o), Array(n)) => {
            assert_eq!(o.len(), n.len(), "{at}");
            for (i, (o, n)) in o.iter().zip(n).enumerate() {
                all_there(&format!("{at}/{i}"), o, n);
            }
        }
        _ => assert_eq!(old, new, "{at}"),
    }
}

/// The contents of the file `name` of world `world` as they are on the disk.
fn on_disk(dir: &Path, world: &str, name: &str) -> serde_json::Value {
    let file = dir.join(format!("worlds/w-{world}/{name}.json"));
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file:?}: {e}"));
    json(&text)["data"].take()
}

fn names_in(dir: &Path) -> Vec<String> {
    let names = std::fs::read_dir(dir).unwrap().flatten();
    let mut names: Vec<String> = names
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn load(dir: &Path, world: &str) -> Loaded {
    let store = Store::open(Config::new(dir)).unwrap();
    let l = store.load(world).unwrap();
    assert!(!l.new, "{world}");
    l
}

/// Everything in custody: the items, sorted, and all coins.
fn custody(c: &Core) -> (Vec<String>, u64) {
    let here = c.players.values().flat_map(|p| &p.deliveries);
    let gone = c.left.values().flat_map(|l| &l.deliveries);
    let mut all: Vec<&Goods> = here.chain(gone).map(|o| &o.delivery.goods).collect();
    all.extend(c.places.values().flatten().map(|h| &h.goods));
    all.extend(c.trades.iter().map(|t| &t.give));
    let coins = all.iter().map(|g| u64::from(g.coins)).sum::<u64>();
    let tills = c.market.tills.values().map(|t| u64::from(t.coins));
    let items = all.iter().flat_map(|g| g.items.clone());
    let mut items: Vec<String> = items
        .chain(c.market.listings.iter().map(|l| l.item.clone()))
        .collect();
    items.sort();
    (items, coins + tills.sum::<u64>())
}

/// Worlds as the released versions wrote them, each with the same story (`fixtures/worlds/make_fixture.rs.txt`):
/// nothing in the files is lost on loading, everybody finds what is theirs, the zones are as they were left; and
/// what this version makes of them, it reads again.
#[tokio::test(flavor = "multi_thread")]
async fn a_world_of_the_last_version_loads() {
    for version in RELEASED {
        println!("{version}");
        let dir = Dir::new(version);
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/worlds");
        copy_dir(&from.join(version), &dir.0);
        nothing_is_lost_on_loading(&dir.0);
        let before = load(&dir.0, OLD).core;
        everybody_finds_what_is_theirs(&dir.0, &before).await;
        the_zones_are_as_they_were_left(&dir.0).await;
        what_we_wrote_we_read(&dir.0, &before).await;
    }
}

fn nothing_is_lost_on_loading(dir: &Path) {
    for world in [OLD, DARK] {
        let l = load(dir, world);
        all_there(world, &on_disk(dir, world, "core"), &as_json(&l.core));
        let at = dir.join("worlds").join(format!("w-{world}"));
        let mut zones = Vec::new();
        for z in &l.zones {
            let name = format!("z-{}", z.zone);
            let mut old = on_disk(dir, world, &format!("zones/{name}"));
            // The one field that goes on purpose: from when players' games ran the zones. No released game ever
            // put anything into it.
            old.as_object_mut().unwrap().remove("memos");
            all_there(&name, &old, &as_json(z));
            zones.push(name + ".json");
        }
        zones.sort();
        let rooms: Vec<String> = l
            .rooms
            .iter()
            .map(|r| format!("{}.json", r.owner))
            .collect();
        for r in &l.rooms {
            let old = on_disk(dir, world, &format!("rooms/{}", r.owner));
            all_there("room", &old, &as_json(r));
        }
        if world == OLD {
            assert_eq!(zones, names_in(&at.join("zones")));
            assert_eq!(rooms, names_in(&at.join("rooms")));
            assert!(zones.len() == 4 && rooms.len() == 1);
        }
    }
    // What the fixture is about is in it.
    let l = load(dir, OLD);
    let c = &l.core;
    let [ada, ben, cleo] = [ADA, BEN, CLEO].map(|n| public(n, OLD));
    assert_eq!(c.founder, ada);
    let who = |p: PublicId| {
        let p = &c.players[&p];
        let pet = p.look.as_ref().unwrap().style.companion_name.clone();
        (p.name.clone(), p.level, p.title.clone(), pet, p.met.clone())
    };
    let is = |name: &str, level, title: &str, met| {
        let pet = format!("{name}'s");
        (name.to_owned(), level, title.to_owned(), pet, vec![met])
    };
    assert_eq!(c.players.len(), 2);
    assert_eq!(who(ada), is("Ada", 31, "Lamplighter", ben));
    assert_eq!(who(ben), is("Ben", 12, "", ada));
    let answered = |p: PublicId| -> Vec<u64> {
        let a = c.players[&p].answers.values();
        a.flat_map(|a| a.list.iter().map(|(id, _)| *id)).collect()
    };
    assert_eq!(answered(ada), [101, 102, 103, 104, 105, 106]);
    assert_eq!(answered(ben), [201, 202, 203]);
    assert_eq!(c.left[&cleo].deliveries.len(), 1);
    assert_eq!(c.places[&Place::Player(cleo)][0].note, "For the road");
    assert_eq!(c.places[&chest()].len(), 2);
    assert_eq!((c.trades.len(), c.market.listings.len()), (1, 1));
    assert_eq!(c.market.tills[&ada].coins, 250);
    assert!(!c.chest_log.is_empty());
    let dark = load(dir, DARK).core;
    assert!(dark.password.is_some() && dark.dusk == 2);
}

/// Player `n` as they come back, looking as they did.
async fn back(s: &Server, core: &Core, n: u8) -> Player {
    let (id, name) = (public(n, OLD), ["Ada", "Ben", "Cleo"][usize::from(n - ADA)]);
    let look = core.players.get(&id).and_then(|p| p.look.clone());
    let who = Identity {
        character: u64::from(n),
        ..Default::default()
    };
    let key = Some(PlayerKey([n; 32]));
    let p = Player::join_as(s, OLD, name, look.unwrap_or_default(), key, who).await;
    let p = p.unwrap();
    let w = p.welcome.as_ref().unwrap();
    assert_eq!((w.who, w.store.state), (id, StoreState::Kept));
    assert_eq!(w.store.world_id, core.world_id);
    p
}

async fn everybody_finds_what_is_theirs(dir: &Path, was: &Core) {
    let s = Server::start(Some(dir), "").await;
    let [ada, ben, cleo] = [ADA, BEN, CLEO].map(|n| public(n, OLD));
    let done = StoreAnswer::Done;

    let mut b = back(&s, was, BEN).await;
    // What he bought and never said he has saved comes again; his gift lies there.
    let bought = &was.players[&ben].deliveries[0].delivery;
    assert_eq!(
        (b.delivery().await, bought.tag.as_str()),
        (bought.clone(), "market/bought")
    );
    let gifts = b.shelf(Place::Player(ben)).await;
    assert_eq!(gifts, was.places[&Place::Player(ben)]);
    assert_eq!(gifts[0].note, "Mind the \"nets\", é!");
    b.send(ClientMsg::StoreConfirm {
        ids: vec![bought.id],
    })
    .await;
    assert_eq!(b.shelf(chest()).await, was.places[&chest()]);
    // Ada isn't here. Her door is open to those she has met, and her room is as she left it.
    b.send(ClientMsg::KnockStored { owner: ada }).await;
    let room = b.first(|m| match m {
        ServerMsg::StoredLodging { layout, .. } => Some(layout),
        _ => None,
    });
    let room = room.await.expect("the door is shut");
    all_there(
        "room",
        &on_disk(dir, OLD, &format!("rooms/{ada}"))["layout"],
        &as_json(&room),
    );
    b.send(ClientMsg::AskWorld).await;
    let page = b.first(|m| match m {
        ServerMsg::WorldPage(p) => Some(p),
        _ => None,
    });
    let page = page.await;
    let hers = page.players.iter().find(|p| p.who == ada).unwrap();
    let old = &was.players[&ada];
    assert_eq!(
        (hers.name.as_str(), hers.level, hers.title.as_str()),
        ("Ada", 31, "Lamplighter")
    );
    assert_eq!(
        (hers.first_seen, &hers.look, hers.lodging),
        (old.first_seen, &old.look, true)
    );

    let mut a = back(&s, was, ADA).await;
    // Her game asks again for what it has had an answer to, and for what it hasn't: the trade is off, what she
    // gave is hers again.
    let gift = StoreOp::Put {
        to: Place::Player(cleo),
        tag: "gift".into(),
        note: "For the road".into(),
    };
    let coins = |coins| Goods {
        coins,
        ..Default::default()
    };
    assert_eq!(a.asks(101, coins(75), gift).await, done);
    let trade = StoreOp::Trade {
        trade: 77,
        peer: ben,
        want: coins(30),
    };
    let give = was.trades[0].give.clone();
    let off = StoreAnswer::Refused(StoreRefusal::TradeOff);
    // (Within a second of the world being there.)
    a.plays(2.0).await;
    assert_eq!(a.asks(107, give, trade).await, off);
    // What she earned. (It comes before the answer.)
    let collect = StoreReq {
        id: 110,
        give: Goods::default(),
        op: StoreOp::MarketCollect,
    };
    a.send(ClientMsg::Store(collect)).await;
    let earned = a.delivery().await;
    assert_eq!(earned.goods, coins(250));
    a.send(ClientMsg::StoreConfirm {
        ids: vec![earned.id],
    })
    .await;

    // The world knows Cleo again.
    let mut c = back(&s, was, CLEO).await;
    let hers = &was.left[&cleo].deliveries[0].delivery;
    assert_eq!(c.delivery().await, *hers);
    assert_eq!(
        c.shelf(Place::Player(cleo)).await,
        was.places[&Place::Player(cleo)]
    );
    c.send(ClientMsg::StoreConfirm { ids: vec![hers.id] }).await;
    c.shelf(chest()).await;

    // The dark world: not without its password, nor for those who don't know how dark it is.
    let who = |word: &str, dusk| Identity {
        character: 7,
        password: WorldPassword(word.into()),
        dusk,
        ..Default::default()
    };
    for (word, dusk, answer) in [
        ("", 3, Err(RejectReason::Password { given: false })),
        ("hash", 3, Err(RejectReason::Password { given: true })),
        ("hush", 0, Err(RejectReason::Darker { step: 2 })),
        ("hush", 3, Ok(2)),
    ] {
        let key = Some(PlayerKey([ADA; 32]));
        let look = Appearance::default();
        let p = Player::join_as(&s, DARK, "Ada", look, key, who(word, dusk)).await;
        assert_eq!(p.map(|p| p.welcome.unwrap().dusk), answer, "{word} {dusk}");
    }
    s.stop().await;
}

async fn the_zones_are_as_they_were_left(dir: &Path) {
    let old = on_disk(dir, OLD, &format!("zones/z-{FIELD}"));
    let s = Server::start(Some(dir), "").await;
    let (mut a, z) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let of = |id: u32| z.entities.iter().find(|e| e.id.0 == id).unwrap();
    assert_eq!((of(1).kind, of(1).hp), (1, 50));
    assert!(of(5).hp <= 0 && of(3).kind == 80);
    let foes = old["entities"].as_array().unwrap();
    // Nobody else is another one, and nobody else has fallen or got up.
    for was in foes {
        let is = of(was["id"].as_u64().unwrap() as u32);
        assert_eq!(was["kind"], is.kind, "{is:?}");
        assert_eq!(was["elite"], is.elite, "{is:?}");
        assert_eq!(was["shield"], is.shield, "{is:?}");
        if enemy_def(is.kind).is_rare() {
            // (Calm again, and whole: nobody was there to fight it.)
            assert!(
                is.hp > 0 && was["hp"].as_i64() < Some(is.hp.into()),
                "{is:?}"
            );
        } else {
            assert_eq!(was["hp"], is.hp, "{is:?}");
        }
        assert_eq!(was["max_hp"], is.max_hp, "{is:?}");
    }
    assert_eq!(z.entities.len(), foes.len());
    assert_eq!(z.props, [("rootwound/gate0".to_owned(), 1)]);
    assert_eq!(old["seed"], z.seed);
    // The boss they had left in the middle of it has long gone back; its gate is open.
    let (id, gate, _) = boss();
    let z = a.enter(ARENA).await;
    assert!(z.props.contains(&(gate, 1)));
    let b = z.entities.iter().find(|e| e.id.0 == id).unwrap();
    assert!(b.hp == b.max_hp && b.ai.phase == 0, "{b:?}");
    // A lever somebody pulled, and its gate.
    let z = a.enter("mossgate_walk").await;
    let open = |id: &str| (format!("mossgate_walk/{id}"), 1);
    assert_eq!(z.props, [open("gate0"), open("lever0")]);
    // (No level of the game.)
    let z = a.enter("old_hall").await;
    assert_eq!(z.props, [("old_hall/door".to_owned(), 1)]);
    a.enter(FIELD).await;
    a.stands([104.0, 368.0]).await;
    a.kills(3).await;
    s.stop().await;
}

/// `was`: before this version had it.
async fn what_we_wrote_we_read(dir: &Path, was: &Core) {
    let l = load(dir, OLD);
    let [ada, ben, cleo] = [ADA, BEN, CLEO].map(|n| public(n, OLD));
    // The players are who they were, but for this visit and what they have got since.
    for id in [ada, ben] {
        let (old, new) = (&was.players[&id], &l.core.players[&id]);
        let mut same = old.clone();
        assert!(new.last_seen > old.last_seen && new.deliveries.is_empty());
        same.last_seen = new.last_seen;
        same.deliveries.clear();
        same.answers = new.answers.clone();
        same.met = new.met.clone();
        assert_eq!(*new, same);
        assert!(old.met.iter().all(|m| new.met.contains(m)));
        for (character, a) in &old.answers {
            let now = &new.answers[character].list;
            assert!(a.list.iter().all(|x| now.contains(x)), "{now:?}");
        }
    }
    let c = &l.core.players[&cleo];
    assert_eq!(
        (c.first_seen, &c.key_hash),
        (was.left[&cleo].first_seen, &was.left[&cleo].key_hash)
    );
    assert_eq!(
        (l.core.world_id, l.core.since, l.core.founder),
        (was.world_id, was.since, ada)
    );
    assert_eq!(l.core.key.map(|k| k.0), was.key.map(|k| k.0));
    // Goods: what was taken or given back is gone from here, the rest is here once.
    let (mut items, coins) = custody(was);
    let taken = [
        &was.players[&ben].deliveries[0].delivery.goods,
        &was.left[&cleo].deliveries[0].delivery.goods,
        &was.trades[0].give,
    ];
    for item in taken.iter().flat_map(|g| &g.items) {
        items.remove(items.iter().position(|i| i == item).unwrap());
    }
    assert_eq!(custody(&l.core), (items, coins - 250));
    assert_eq!(l.rooms.len(), 1);
    let dark = load(dir, DARK).core;
    assert!(dark.password.is_some() && dark.dusk == 2);

    let s = Server::start(Some(dir), "").await;
    let (_, z) = Player::at(&s, "A", FIELD, [104.0, 368.0]).await;
    let of = |id: u32| z.entities.iter().find(|e| e.id.0 == id).unwrap();
    assert!(of(5).hp <= 0);
    assert!(of(3).kind == 80 && of(3).hp <= 0);
    assert_eq!(z.props, [("rootwound/gate0".to_owned(), 1)]);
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

/// Players come and go in every zone at once while it all runs: no thread is lost, nobody waits long.
#[tokio::test(flavor = "multi_thread")]
async fn every_level_runs_at_once() {
    let s = Server::start(None, "").await;
    let mut all = Vec::new();
    for zone in LEVELS {
        let mut p = Player::join(&s, zone).await;
        p.enter(zone).await;
        all.push(p);
    }
    Player::all_play(&mut all, 2.0).await;
    let content = Content::built_in();
    for (p, zone) in all.iter().zip(LEVELS) {
        let foes = content.zone(zone).unwrap().enemy_spawners();
        if foes.iter().any(|(s, _)| !s.summon) {
            assert!(p.snapshots >= 10, "{zone}: {}", p.snapshots);
        }
    }
    s.stop().await;
}
