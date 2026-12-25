//! World membership, zones, snapshots, routing and authority migration.
//!
//! A **world** (keyed by join code) is split into **zones**. Every member is in exactly one zone
//! (`""` until its first `SetZone`). Zone-scoped traffic — player/entity snapshots, gameplay
//! events, joins/leaves, enemy authority, shared prop state — only flows inside a zone; the
//! party roster (who is in which zone) goes to the whole world. Each zone has its own enemy
//! authority (the first player to enter it; on leave, the oldest remaining player in the zone).
//! **Zone memory** (v7): an empty zone keeps its last enemy snapshot and when it emptied; the
//! next player in gets both and continues from them. `GameEvent::WorldRested` (world-wide)
//! makes every empty zone start fresh; the fallen of an occupied zone are marked as called back
//! (`EnemyAi::RESTED`) and its authority returns them out of the players' sight.
//!
//! **Kept worlds** (v22, docs/WORLD_STORE.md): with a [`Store`], a world is read from the disk
//! when somebody comes ([`Hub::open`]) and stays in memory until everyone has left and all of it
//! is written. The hub hands changed records to the store's writer and never waits for it; what
//! depends on a record being on the disk (answers, deliveries) waits in [`Kept::waiting`].
//!
//! A single mutex guards all worlds. Critical sections only touch in-memory maps and push
//! pre-encoded frames into outboxes (no I/O, no awaits), so this is fine for a relay. If it ever
//! shows up in profiles, shard by world.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_protocol::secure::{HostProof, Role, Transcript};
use coop_protocol::{
    Appearance, ClientMsg, DuelMsg, DuskRefusal, EnemyAi, EntityId, EntityState, GameEvent,
    LodgingLayout, MarketSale, PartyMember, Place, PlayerId, PlayerInfo, PublicId, RejectReason,
    ServerMsg, StoreInfo, StoreReq, StoreState, Welcome, WorldPage, ZoneMemo, ZoneWelcome,
    is_run_zone, normalize_zone,
};
use tokio_tungstenite::tungstenite::Bytes;
use tracing::{debug, info, warn};

use crate::guests::{Control, Guest};
use crate::interest::{self, Relayed};
use crate::limits::{Joins, Limits, NewWorlds};
use crate::outbox::{Cause, Outbox, Sender, View};
use crate::store::core::{Applied, Core, Effect, Who};
use crate::store::{self, Doc, FileId, Loaded, NotKept, RoomRecord, Store, Written, ZoneRecord};

/// Max shared prop states remembered per zone (ids are short level-defined strings).
const MAX_PROPS_PER_ZONE: usize = 1024;
const MAX_PROP_ID_LEN: usize = 64;
/// Enemies remembered per zone (a level has a few dozen; ids come from the authority).
const MAX_ENTITIES_PER_ZONE: usize = 256;
/// Memos remembered per zone.
const MAX_MEMOS_PER_ZONE: usize = 64;
/// Players named on one world page: everybody who is here, then those last here.
const MAX_PAGE_PLAYERS: usize = 512;
/// Places one member watches.
const MAX_WATCHED: usize = 8;
/// Requests to the store a member may send at once, and how many more each second.
const REQUESTS: f32 = 64.0;
const REQUESTS_PER_SEC: f32 = 16.0;
/// Without a store, an empty zone's snapshot is kept this long; after that it starts fresh.
const ZONE_MEMORY: Duration = Duration::from_secs(60 * 60);

/// Shared places and the market are shown to their watchers at most this often.
const VIEW_EVERY: Duration = Duration::from_millis(300);

struct Member {
    info: PlayerInfo,
    outbox: Arc<Outbox>,
    zone: String,
    /// Interest management (v13): the last state of each zone mate relayed to this member.
    relayed: HashMap<PlayerId, Relayed>,
    /// Enemies that were within this member's range at the last snapshot (v14): one that
    /// comes into range gets its remembered state at once, even dead / dormant ones the
    /// authority only sends in its full snapshots.
    in_range: HashSet<EntityId>,
    /// Who this is across visits (`NONE`: no key, or a stranger the world has no room for).
    who: Who,
    /// Places whose changes this member hears about (besides their own parcels).
    watching: Vec<Place>,
    watching_market: bool,
    /// Combat level and title, once told; and whether these or the look are news to the store.
    level: Option<u16>,
    title: String,
    changed: bool,
    /// Store requests left, and when that was counted.
    budget: (f32, Instant),
    /// Came in by an entrance for guests.
    guest: bool,
    /// In a fight, as they say (`ClientMsg::Fighting`).
    fighting: bool,
}

impl Member {
    fn may_ask(&mut self) -> bool {
        let now = Instant::now();
        let (left, at) = self.budget;
        let left = (left + (now - at).as_secs_f32() * REQUESTS_PER_SEC).min(REQUESTS);
        self.budget = ((left - 1.0).max(0.0), now);
        left >= 1.0
    }
}

#[derive(Default)]
struct Zone {
    authority: Option<PlayerId>,
    /// Last entity snapshot from the zone's authority (handed to newcomers / a new authority).
    /// Kept while the zone is empty (zone memory), with the time it emptied.
    entities: Vec<EntityState>,
    /// (Unix milliseconds: it counts on while the server is down.)
    emptied_at: Option<u64>,
    /// Shared prop states (`GameEvent::PropChanged`); kept for the world's lifetime.
    props: BTreeMap<String, u8>,
    /// See `ZoneWelcome::seed`.
    seed: u64,
    memos: Vec<ZoneMemo>,
    /// [`Self::essence`] of the version last given to the store, and about how large it was.
    stored: Option<u64>,
    bytes: usize,
    /// It changed while nobody is in it (they left, a rest renewed it): [`Hub::upkeep`] looks
    /// at it once more.
    unsaved: bool,
}

impl Zone {
    fn unvisited() -> Self {
        Self {
            seed: store::random_id(),
            ..Default::default()
        }
    }

    fn from_record(r: ZoneRecord) -> Self {
        let mut z = Self {
            entities: r.entities,
            emptied_at: Some(r.emptied_ms),
            props: r.props,
            seed: if r.seed == 0 {
                store::random_id()
            } else {
                r.seed
            },
            memos: r.memos,
            ..Default::default()
        };
        z.stored = Some(z.essence());
        z.bytes = z.size();
        z
    }

    fn record(&self, name: &str) -> ZoneRecord {
        let mut r = ZoneRecord {
            zone: name.to_owned(),
            seed: self.seed,
            entities: self.entities.clone(),
            props: self.props.clone(),
            memos: self.memos.clone(),
            // While somebody is in it: now, or a crash would count from their coming.
            emptied_ms: self.emptied_at.unwrap_or_else(store::now_ms),
        };
        r.settle();
        r
    }

    /// Bytes of its file, about.
    fn size(&self) -> usize {
        let props: usize = self.props.keys().map(|k| k.len() + 8).sum();
        let memos: usize = self.memos.iter().map(|m| 100 + 4 * m.value.len()).sum();
        200 + 450 * self.entities.len() + props + memos
    }

    /// A number that changes with whatever is worth writing the zone for: not with foes merely
    /// walking about.
    fn essence(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        for e in &self.entities {
            let ai = &e.ai;
            (e.id, e.kind, e.hp, e.max_hp, e.elite, e.shield, ai.phase).hash(&mut h);
            if e.hp <= 0 {
                ai.k.hash(&mut h);
            }
        }
        (&self.props, self.seed, self.emptied_at).hash(&mut h);
        for m in &self.memos {
            (&m.key, &m.value, m.until_rest).hash(&mut h);
        }
        h.finish()
    }

    /// The zone's population starts over (a rest nobody is there to see).
    fn renew(&mut self) {
        self.entities.clear();
        self.emptied_at = None;
        self.seed = store::random_id();
        self.memos.retain(|m| !m.until_rest);
        self.unsaved = true;
    }
}

/// What the server keeps of a world besides its zones.
struct Kept {
    core: Arc<Core>,
    rooms: HashMap<PublicId, LodgingLayout>,
    /// Version of `core` in memory, and the newest on the disk.
    seq: u64,
    on_disk: u64,
    /// Messages that may go out once the version they belong to is on the disk.
    waiting: VecDeque<(u64, Effect)>,
    /// Made just now: its core has never been written.
    unwritten: bool,
}

#[derive(Default)]
enum Keeping {
    /// The server keeps no worlds.
    #[default]
    Off,
    Kept(Box<Kept>),
    /// This one isn't kept, though others are.
    Not(NotKept),
}

#[derive(Default)]
struct World {
    /// Ordered by id, i.e. by join order (ids are monotonically increasing).
    members: BTreeMap<PlayerId, Member>,
    zones: HashMap<String, Zone>,
    keeping: Keeping,
    /// What its watchers haven't been shown yet, and when they last were ([`Self::send_views`]).
    stale: BTreeSet<Place>,
    stale_market: bool,
    stale_chest: bool,
    views_at: Option<Instant>,
}

impl World {
    /// `seq`: where the versions of its core count from.
    fn from_disk(loaded: Result<Loaded, NotKept>, seq: u64) -> Self {
        let loaded = match loaded {
            Ok(l) => l,
            Err(why) => {
                return Self {
                    keeping: Keeping::Not(why),
                    ..Default::default()
                };
            }
        };
        Self {
            stale: BTreeSet::new(),
            stale_market: false,
            stale_chest: false,
            views_at: None,
            members: BTreeMap::new(),
            zones: loaded
                .zones
                .into_iter()
                .map(|z| (z.zone.clone(), Zone::from_record(z)))
                .collect(),
            keeping: Keeping::Kept(Box::new(Kept {
                unwritten: loaded.new,
                core: Arc::new(loaded.core),
                rooms: loaded
                    .rooms
                    .into_iter()
                    .map(|r| (r.owner, r.layout))
                    .collect(),
                seq,
                on_disk: seq,
                waiting: VecDeque::new(),
            })),
        }
    }

    /// See [`Hub::may_lock`].
    fn lockable_by(&mut self, world_code: &str, id: PlayerId) -> bool {
        let who = self.members.get(&id).map(|m| m.who.player);
        let Some(k) = self.kept() else { return false };
        world_code != coop_protocol::DEFAULT_WORLD
            && k.core.password.is_none()
            && who.is_some_and(|w| !w.is_none() && w == k.core.founder)
    }

    /// How dark this world is (`Welcome::dusk`). One nobody keeps is as usual.
    fn dusk(&mut self) -> u8 {
        self.kept()
            .map_or(0, |k| k.core.dusk.min(coop_protocol::store::MAX_DUSK))
    }

    fn kept(&mut self) -> Option<&mut Kept> {
        match &mut self.keeping {
            Keeping::Kept(k) => Some(k),
            _ => None,
        }
    }

    /// Gives the store the zone as it is, if anything in it is worth that.
    fn keep_zone(&mut self, store: Option<&Store>, world_code: &str, zone: &str) {
        let (Some(store), Keeping::Kept(_)) = (store, &self.keeping) else {
            return;
        };
        if !store::is_kept_zone(zone) {
            return;
        }
        let Some(z) = self.zones.get(zone) else {
            return;
        };
        let (essence, bytes) = (z.essence(), z.size());
        if z.stored == Some(essence) {
            return;
        }
        // The game's own zones always have a place. Others (dives, and names a stranger's
        // client makes up) share what is set aside for them.
        if !coop_protocol::is_level(zone) {
            let others = self.zones.iter().filter(|(n, z)| {
                z.stored.is_some() && n.as_str() != zone && !coop_protocol::is_level(n)
            });
            let (count, total) = others.fold((0, 0), |(n, b), (_, z)| (n + 1, b + z.bytes));
            if count >= store::MAX_ZONES || total + bytes > store::MAX_ZONE_BYTES {
                return;
            }
        }
        let Some(z) = self.zones.get_mut(zone) else {
            return;
        };
        z.stored = Some(essence);
        z.bytes = bytes;
        let doc = Doc::Zone(Box::new(z.record(zone)));
        store.write(world_code, FileId::Zone(zone.to_owned()), doc, 0);
        // (A world only nameless clients have been in: it needs its own file all the same.)
        if self
            .kept()
            .is_some_and(|k| std::mem::take(&mut k.unwritten))
        {
            self.keep_core(Some(store), world_code, Vec::new());
        }
    }

    /// Before a zone nobody has been in is added: of the zones that aren't the game's own
    /// levels (rooms of dives, trials and lodgings, made anew for every run; made-up names) the
    /// one left longest ago goes, if there are many.
    fn make_room(&mut self, store: Option<&Store>, world_code: &str) {
        let extra = |n: &str| !n.is_empty() && !coop_protocol::is_level(n);
        if self.zones.keys().filter(|n| extra(n)).count() < store::MAX_ZONES {
            return;
        }
        let oldest = self
            .zones
            .iter()
            .filter(|(n, z)| z.authority.is_none() && extra(n))
            .min_by_key(|(_, z)| z.emptied_at)
            .map(|(n, _)| n.clone());
        let Some(name) = oldest else { return };
        let stored = self.zones.remove(&name).is_some_and(|z| z.stored.is_some());
        if let (true, Some(store)) = (stored, store) {
            store.write(world_code, FileId::Zone(name), Doc::Gone, 0);
        }
    }

    /// Writes down what members changed about themselves since the last look: a client that
    /// changes its look all the time costs one copy of the record a second, not one each time.
    fn take_notes(&mut self, store: Option<&Store>, world_code: &str) {
        let mut news = Vec::new();
        for m in self
            .members
            .values_mut()
            .filter(|m| !m.who.player.is_none())
        {
            if std::mem::take(&mut m.changed) {
                news.push((
                    m.who.player,
                    m.info.appearance.clone(),
                    m.level,
                    m.title.clone(),
                ));
            }
        }
        if news.is_empty() {
            return;
        }
        let Some(k) = self.kept() else { return };
        let core = Arc::make_mut(&mut k.core);
        for (who, look, level, title) in news {
            if let Some(p) = core.players.get_mut(&who) {
                p.look = Some(look);
                // (None said yet on this visit: what it was.)
                if let Some(level) = level {
                    p.level = level;
                    p.title = title;
                }
            }
        }
        self.keep_core(store, world_code, Vec::new());
    }

    /// Gives the store the changed core; `effects` go out when it is on the disk.
    fn keep_core(&mut self, store: Option<&Store>, world_code: &str, effects: Vec<Effect>) {
        let (Some(store), Some(k)) = (store, self.kept()) else {
            return;
        };
        k.seq = store.next_seq();
        k.unwritten = false;
        k.waiting.extend(effects.into_iter().map(|e| (k.seq, e)));
        let doc = Doc::Core(k.core.clone());
        store.write(world_code, FileId::Core, doc, k.seq);
    }

    /// The outcome of a request: written first if it changed anything, then told.
    fn settle(&mut self, store: Option<&Store>, world_code: &str, done: Applied) {
        if done.changed {
            self.keep_core(store, world_code, done.effects);
        } else if let Some(k) = self.kept() {
            // An answer given before: that version may still be on its way to the disk.
            k.waiting
                .extend(done.effects.into_iter().map(|e| (k.seq, e)));
        }
        self.send_waiting();
        for place in done.places {
            match place {
                // (Everything in it, to everybody who looks: soon, but not for every change.)
                Place::Shared(_) => {
                    self.stale.insert(place);
                }
                _ => self.send_shelf(&place),
            }
        }
        self.stale_market |= done.market;
        self.stale_chest |= done.chest;
        self.send_views();
        for (seller, sale) in done.sold {
            self.send_market_news(seller, Some(sale));
        }
    }

    /// Shows the watchers of shared places and the market what has changed, at most every
    /// [`VIEW_EVERY`]; what comes in between goes out with the next upkeep.
    fn send_views(&mut self) {
        let nothing = self.stale.is_empty() && !self.stale_market && !self.stale_chest;
        if nothing || self.views_at.is_some_and(|t| t.elapsed() < VIEW_EVERY) {
            return;
        }
        self.views_at = Some(Instant::now());
        for place in std::mem::take(&mut self.stale) {
            self.send_shelf(&place);
        }
        if std::mem::take(&mut self.stale_market) {
            self.send_market(None);
        }
        if std::mem::take(&mut self.stale_chest) {
            self.send_chest_log(None);
        }
    }

    /// The market as each of its watchers sees it (`only`: that member, watching or not).
    fn send_market(&mut self, only: Option<PlayerId>) {
        let Some(k) = self.kept() else { return };
        let core = k.core.clone();
        for (id, m) in &self.members {
            if only.map_or(m.watching_market, |o| o == *id)
                && let Some(b) = frame(&ServerMsg::Market(core.market.view(m.who.player)))
            {
                m.outbox.push_view(View::Market, b);
            }
        }
    }

    /// Tells a seller, if they are here, what was sold; without `sale` only if coins wait.
    fn send_market_news(&mut self, seller: PublicId, sale: Option<MarketSale>) {
        let Some(k) = self.kept() else { return };
        let news = k.core.market.news(seller, sale);
        if seller.is_none() || (news.sale.is_none() && news.coins == 0) {
            return;
        }
        let Some(b) = frame(&ServerMsg::MarketNews(news)) else {
            return;
        };
        for m in self.members.values().filter(|m| m.who.player == seller) {
            m.outbox.push_reliable(b.clone());
        }
    }

    fn send_chest_log(&mut self, only: Option<PlayerId>) {
        let Some(k) = self.kept() else { return };
        let lines = k.core.chest_log.iter().cloned().collect();
        let Some(b) = frame(&ServerMsg::ChestLog { lines }) else {
            return;
        };
        let chest = coop_protocol::market::chest();
        for (id, m) in &self.members {
            if only.map_or(m.watching.contains(&chest), |o| o == *id) {
                m.outbox.push_view(View::ChestLog, b.clone());
            }
        }
    }

    /// Sends what is on the disk by now to those it is for (gone players hear it on their
    /// return: requests are repeated, deliveries stay in the record).
    fn send_waiting(&mut self) {
        let mut out = Vec::new();
        if let Some(k) = self.kept() {
            while k.waiting.front().is_some_and(|(seq, _)| *seq <= k.on_disk) {
                out.extend(k.waiting.pop_front().map(|(_, e)| e));
            }
        }
        for effect in out {
            let (who, msg) = match effect {
                Effect::Answer(who, id, answer) => (who, ServerMsg::StoreAnswer { id, answer }),
                Effect::Deliver(who, d) => (who, ServerMsg::Delivery(d)),
                Effect::Confirmed(who, ids) => (who, ServerMsg::DeliveriesDone { ids }),
            };
            if let Some(m) = self.members.values().find(|m| m.who == who)
                && let Some(b) = frame(&msg)
            {
                m.outbox.push_reliable(b);
            }
        }
    }

    /// Shows a place to everyone who watches it.
    fn send_shelf(&mut self, place: &Place) {
        let Some(k) = self.kept() else { return };
        let held = k.core.shelf(place);
        let Some(b) = frame(&ServerMsg::Shelf {
            place: place.clone(),
            held,
        }) else {
            return;
        };
        for m in self.members.values() {
            let own = matches!(place, Place::Player(p) if *p == m.who.player);
            if own || m.watching.contains(place) {
                m.outbox.push_view(View::Shelf(place.clone()), b.clone());
            }
        }
    }

    fn in_zone<'a>(&'a self, zone: &'a str) -> impl Iterator<Item = (&'a PlayerId, &'a Member)> {
        self.members.iter().filter(move |(_, m)| m.zone == zone)
    }

    fn broadcast_zone(&self, zone: &str, except: Option<PlayerId>, bytes: &Bytes) {
        for (id, m) in self.in_zone(zone) {
            if Some(*id) != except {
                m.outbox.push_reliable(bytes.clone());
            }
        }
    }

    /// Passes on what `from` said. Whoever floods somebody with it has to go.
    fn pass_on(&self, from: PlayerId, cause: Cause, to: &Member, bytes: Bytes) {
        let sender = Sender {
            from,
            cause,
            players: self.members.len(),
            authority: self.zones.get(&to.zone).and_then(|z| z.authority),
        };
        self.kick(to.outbox.push_from(sender, bytes));
    }

    /// [`Self::pass_on`] to everybody else in `zone`.
    fn pass_on_in(&self, zone: &str, from: PlayerId, cause: Cause, bytes: &Bytes) {
        for (_, m) in self.in_zone(zone).filter(|(id, _)| **id != from) {
            self.pass_on(from, cause, m, bytes.clone());
        }
    }

    /// Closes the connections of flooders ([`Outbox::push_from`]); they leave like anybody
    /// whose connection ends.
    fn kick(&self, flooders: Vec<PlayerId>) {
        for id in flooders {
            // (Gone already: another recipient's queue still had some of theirs.)
            if let Some(m) = self.members.get(&id).filter(|m| !m.outbox.is_closed()) {
                warn!(player = id.0, name = %m.info.name, "floods the others; disconnecting");
                m.outbox.close();
            }
        }
    }

    /// Something of the server's own, to the whole world.
    fn broadcast_all(&self, bytes: &Bytes) {
        for m in self.members.values() {
            m.outbox.push_reliable(bytes.clone());
        }
    }

    /// Sends the party roster (everyone's zone) to the whole world. `mover`: who changed zone, if
    /// that is why.
    fn send_party(&self, mover: Option<PlayerId>) {
        let members = self
            .members
            .values()
            .map(|m| PartyMember {
                id: m.info.id,
                name: m.info.name.clone(),
                zone: m.zone.clone(),
                who: m.who.player,
            })
            .collect();
        let Some(b) = frame(&ServerMsg::Party { members }) else {
            return;
        };
        match mover {
            Some(id) => {
                for m in self.members.values() {
                    self.pass_on(id, Cause::Roster, m, b.clone());
                }
            }
            // (However often somebody comes and goes, a slow line has one of these to take.)
            None => {
                for m in self.members.values() {
                    m.outbox.push_view(View::Party, b.clone());
                }
            }
        }
    }

    /// `id` (already removed from the zone's member set, or moved elsewhere) left `zone`: tell
    /// the zone, purge its pending snapshots, and migrate the zone's authority if it was `id`.
    fn left_zone(&mut self, world_code: &str, zone: &str, id: PlayerId) {
        for m in self.members.values_mut().filter(|m| m.zone == zone) {
            m.outbox.forget_player(id);
            m.relayed.remove(&id);
        }
        if let Some(b) = frame(&ServerMsg::PlayerLeft { id }) {
            self.broadcast_zone(zone, None, &b);
        }
        let next = self.in_zone(zone).map(|(id, _)| *id).next();
        let Some(z) = self.zones.get_mut(zone) else {
            return;
        };
        match next {
            None => {
                // Nobody left to simulate it: keep its last snapshot (zone memory) and when it
                // emptied; the next authority continues from it. Prop state stays too.
                z.authority = None;
                z.emptied_at = Some(store::now_ms());
                z.unsaved = true;
                // Nobody is left in there to fight: a sealed arena opens.
                store::unseal(zone, &mut z.props);
            }
            Some(next) if z.authority == Some(id) || z.authority.is_none() => {
                z.authority = Some(next);
                // The new authority continues from what it displays, and interest management
                // (v13) only sent it the enemies near it: first the whole remembered zone
                // (reliable, so it is applied before the hand-over below), or far enemies
                // would come back with stale HP / positions, dead ones alive.
                if !z.entities.is_empty()
                    && let Some(m) = self.members.get(&next)
                    && let Some(b) = frame(&ServerMsg::EntityStates {
                        from: id,
                        states: z.entities.clone(),
                    })
                {
                    m.outbox.push_reliable(b);
                }
                info!(
                    world = world_code,
                    zone,
                    authority = next.0,
                    "zone authority migrated"
                );
                if let Some(b) = frame(&ServerMsg::AuthorityChanged { authority: next }) {
                    self.broadcast_zone(zone, None, &b);
                }
            }
            Some(_) => {}
        }
    }

    /// Puts `id` into `zone` (it must already be a member with `zone` set) and returns the
    /// zone's authority. Announces it to the zone's other members.
    fn entered_zone(&mut self, zone: &str, id: PlayerId) -> PlayerId {
        let authority = *self
            .zones
            .entry(zone.to_owned())
            .or_insert_with(Zone::unvisited)
            .authority
            .get_or_insert(id);
        if let Some(m) = self.members.get(&id)
            && let Some(b) = frame(&ServerMsg::PlayerJoined(m.info.clone()))
        {
            self.broadcast_zone(zone, Some(id), &b);
        }
        authority
    }

    fn others_in_zone(&self, zone: &str, me: PlayerId) -> Vec<PlayerInfo> {
        self.in_zone(zone)
            .filter(|(id, _)| **id != me)
            .map(|(_, m)| m.info.clone())
            .collect()
    }
}

/// Replaces the stored state of every entity in `states` (by id) and appends new ones.
fn merge_entities(stored: &mut Vec<EntityState>, mut states: Vec<EntityState>) {
    if stored.is_empty() {
        states.truncate(MAX_ENTITIES_PER_ZONE);
        *stored = states;
        return;
    }
    for st in states {
        match stored.iter_mut().find(|e| e.id == st.id) {
            Some(e) => *e = st,
            None => {
                if stored.len() < MAX_ENTITIES_PER_ZONE {
                    stored.push(st);
                }
            }
        }
    }
}

/// Whether others can make somebody's game send this, as often as they like. (What is sent to one
/// player alone counts as an answer too, whatever it is.)
fn cause_of(event: &GameEvent) -> Cause {
    match event {
        // A blow, a healing pulse, a foe's shot, a request to who runs a trial or an event.
        GameEvent::HitResolved { .. }
        | GameEvent::PlayerHealed { .. }
        | GameEvent::ProjectileGone { .. }
        | GameEvent::TrialState(_)
        | GameEvent::WorldEventState { .. } => Cause::Answer,
        // What became of the other fighter's blow, and how a duel stands after it.
        GameEvent::Duel {
            msg: DuelMsg::Met { .. } | DuelMsg::State(_),
            ..
        } => Cause::Answer,
        _ => Cause::Own,
    }
}

/// All worlds on this server.
pub struct Hub {
    worlds: Mutex<HashMap<String, World>>,
    next_id: AtomicU32,
    store: Option<Arc<Store>>,
    /// The store's disk refuses writes.
    trouble: AtomicBool,
    /// One world is read from the disk at a time (so none is read twice).
    loading: tokio::sync::Mutex<()>,
    new_worlds: Mutex<NewWorlds>,
    joins: Mutex<Joins>,
    only: Option<OnlyWorld>,
    control: Control,
}

/// A server for one world. Every other code is refused, always in the same way, and nothing is
/// made or looked up for it.
#[derive(Debug, Clone)]
pub struct OnlyWorld {
    pub code: String,
    /// `PlayerPublic::hash()` of the host's key in this world: they are its founder from the moment it
    /// is made, whoever comes first.
    pub owner: [u8; 32],
    /// The host's name, for `ServerMsg::TheWorld`.
    pub host: String,
}

impl Default for Hub {
    fn default() -> Self {
        Self::new(None)
    }
}

/// Who wants in.
pub(crate) struct Newcomer {
    pub name: String,
    pub appearance: Appearance,
    /// Hash of the player's key, if they sent one.
    pub key_hash: Option<[u8; 32]>,
    pub character: u64,
    /// The connection their key was proven for: server and world sign it too.
    pub transcript: Option<Transcript>,
    /// Came in by an entrance for guests, from there.
    pub guest: Option<SocketAddr>,
    /// See `Identity::dusk`.
    pub dusk: u8,
}

/// Why a join didn't happen.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum JoinError {
    /// The world isn't in memory (any more): [`Hub::open`] it (again).
    NotOpen,
    /// Its password isn't the one that was checked.
    Password,
    /// Not as a guest: no place left, or removed.
    Guest(RejectReason),
    /// The world is this dark, and they haven't said that they know.
    Darker(u8),
}

fn frame(msg: &ServerMsg) -> Option<Bytes> {
    crate::encode_server(msg).map(Bytes::from)
}

impl Hub {
    fn with_worlds<R>(&self, f: impl FnOnce(&mut HashMap<String, World>) -> R) -> R {
        let mut guard = self.worlds.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// A hub that keeps its worlds in `store`, if given.
    pub fn new(store: Option<Arc<Store>>) -> Self {
        Self::limited(store, &Limits::default(), None, Control::default())
    }

    pub(crate) fn limited(
        store: Option<Arc<Store>>,
        limits: &Limits,
        only: Option<OnlyWorld>,
        control: Control,
    ) -> Self {
        Self {
            // (As a code and a name from a `Hello` would be.)
            only: only.map(|o| OnlyWorld {
                code: coop_protocol::normalize_world_code(&o.code),
                host: match o.host.trim() {
                    "" => String::new(),
                    name => coop_protocol::normalize_player_name(name),
                },
                ..o
            }),
            control,
            worlds: Mutex::new(HashMap::new()),
            next_id: AtomicU32::new(1),
            store,
            trouble: false.into(),
            loading: Default::default(),
            new_worlds: Mutex::new(NewWorlds::new(limits, Instant::now())),
            joins: Mutex::new(Joins::new(limits)),
        }
    }

    /// Whether this server has nothing to do with `world`, whatever it is.
    pub(crate) fn is_elsewhere(&self, world_code: &str) -> bool {
        self.only.as_ref().is_some_and(|o| o.code != world_code)
    }

    /// What `ClientMsg::WhichWorld` hears.
    pub(crate) fn the_world(&self) -> ServerMsg {
        let (code, host) = match &self.only {
            Some(o) => (o.code.clone(), o.host.clone()),
            None => Default::default(),
        };
        ServerMsg::TheWorld { code, host }
    }

    pub(crate) fn control(&self) -> &Control {
        &self.control
    }

    /// Whether somebody may go to `world`: always, if it exists; if it would have to be made, not
    /// when too many were lately. `from`: the address it counts for, if any.
    pub(crate) fn may_make(&self, world_code: &str, from: Option<IpAddr>) -> bool {
        self.only.is_some()
            || self.with_worlds(|w| w.contains_key(world_code))
            || self.store().is_some_and(|s| s.has(world_code))
            || self
                .new_worlds
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .may_make(from, Instant::now())
    }

    /// How long somebody at `from` has to wait before they are let in ([`Joins::wait`]).
    pub(crate) fn join_wait(&self, from: Option<IpAddr>) -> Option<Duration> {
        let mut joins = self.joins.lock().unwrap_or_else(|e| e.into_inner());
        joins.wait(from, Instant::now())
    }

    /// Whether this server keeps worlds.
    pub(crate) fn keeps(&self) -> bool {
        self.store.is_some()
    }

    fn store(&self) -> Option<&Store> {
        self.store.as_deref()
    }

    /// Makes sure `world` is in memory, reading it from the disk if it is kept. Returns its
    /// password, if it has one.
    pub(crate) async fn open(
        self: &Arc<Self>,
        world_code: &str,
    ) -> Option<store::password::Stored> {
        self.store.as_ref()?;
        // (A task of its own: whoever asked may hang up half way, and what was read must still
        // arrive in memory, or the next one would read it at the same time.)
        let (hub, code) = (self.clone(), world_code.to_owned());
        tokio::spawn(async move { hub.read(&code).await })
            .await
            .ok()?
    }

    async fn read(&self, world_code: &str) -> Option<store::password::Stored> {
        let Some(store) = &self.store else {
            return None;
        };
        let password = |w: &mut World| w.kept().and_then(|k| k.core.password.clone());
        let _one_at_a_time = self.loading.lock().await;
        if let Some(p) = self.with_worlds(|w| w.get_mut(world_code).map(password)) {
            return p;
        }
        let (store, code) = (store.clone(), world_code.to_owned());
        let loaded = tokio::task::spawn_blocking(move || store.load(&code))
            .await
            .unwrap_or(Err(NotKept::Unreadable));
        let mut world = World::from_disk(loaded, self.store().map_or(0, Store::next_seq));
        // The host may be away when the first guest comes: it is theirs all the same.
        if let Some(only) = &self.only
            && let Some(k) = world.kept()
            && k.core.founder.is_none()
        {
            Arc::make_mut(&mut k.core).founder = PublicId::of_hash(&only.owner);
        }
        let p = password(&mut world);
        self.with_worlds(|w| w.insert(world_code.to_owned(), world));
        p
    }

    fn store_info(&self, world: &mut World) -> StoreInfo {
        let state = match &world.keeping {
            Keeping::Off => StoreState::Off,
            Keeping::Kept(_) if self.trouble.load(Ordering::Relaxed) => StoreState::Trouble,
            Keeping::Kept(_) => StoreState::Kept,
            Keeping::Not(NotKept::Full) => StoreState::Full,
            Keeping::Not(NotKept::Unreadable) => StoreState::Unreadable,
        };
        let server_id = self.store().map_or(0, |s| s.server_id);
        match world.kept() {
            Some(k) => StoreInfo {
                state,
                world_id: k.core.world_id,
                server_id,
                since: k.core.since,
            },
            None => StoreInfo {
                state,
                server_id,
                ..Default::default()
            },
        }
    }

    /// What tells a player's client which server and world it is in.
    fn host_proof(&self, world: &mut World, t: Option<&Transcript>) -> Option<Box<HostProof>> {
        let (store, t) = (self.store()?, t?);
        Some(Box::new(HostProof {
            server: store.sign(t),
            world: world
                .kept()
                .and_then(|k| k.core.key)
                .map(|k| k.sign(Role::World, t)),
        }))
    }

    /// Adds a player to `world` in the default zone `""`, queues the `Welcome` snapshot of that
    /// zone on their outbox, announces them, and sends the party roster. `checked` is the
    /// password (as stored) they were found to know; `new_password` the one they'd give a world
    /// of theirs that has none.
    pub(crate) fn join(
        &self,
        world_code: &str,
        who: Newcomer,
        outbox: Arc<Outbox>,
        checked: Option<&store::password::Stored>,
        new_password: Option<store::password::Stored>,
    ) -> Result<PlayerId, JoinError> {
        self.with_worlds(|worlds| {
            let world = match worlds.entry(world_code.to_owned()) {
                std::collections::hash_map::Entry::Occupied(w) => w.into_mut(),
                std::collections::hash_map::Entry::Vacant(v) if self.store.is_none() => {
                    v.insert(World::default())
                }
                std::collections::hash_map::Entry::Vacant(_) => return Err(JoinError::NotOpen),
            };
            if let Some(k) = world.kept()
                && k.core.password.is_some()
                && k.core.password.as_ref() != checked
            {
                return Err(JoinError::Password);
            }
            let dusk = world.dusk();
            if dusk > who.dusk {
                return Err(JoinError::Darker(dusk));
            }
            let id = PlayerId(self.next_id.fetch_add(1, Ordering::Relaxed));
            let me = Who {
                player: who
                    .key_hash
                    .as_ref()
                    .map_or(PublicId::NONE, PublicId::of_hash),
                character: who.character,
            };
            let mut ghosts = Vec::new();
            if let Some(from) = who.guest {
                let guest = Guest {
                    id,
                    who: me.player,
                    name: who.name.clone(),
                    from,
                    since: Instant::now(),
                };
                let sat = self.control.sit(guest, who.key_hash, outbox.clone());
                ghosts = sat.map_err(JoinError::Guest)?;
            }
            // The same character again: the older connection is a ghost of a dropped one (or a
            // second copy of the game; goods must not go to both).
            if !me.player.is_none() && me.character != 0 && world.kept().is_some() {
                let same = world.members.iter().filter(|(_, m)| m.who == me);
                ghosts.extend(same.map(|(id, _)| *id));
            }
            for ghost in ghosts {
                info!(
                    world = world_code,
                    player = ghost.0,
                    "replaced by a newer connection"
                );
                if let Some(m) = world.members.remove(&ghost) {
                    m.outbox.close();
                    world.send_party(None);
                    world.left_zone(world_code, &m.zone, ghost);
                }
            }
            let mut who_here = me;
            let online: HashSet<PublicId> = world.members.values().map(|m| m.who.player).collect();
            if let Some(k) = world.kept()
                && let Some(hash) = &who.key_hash
            {
                let core = Arc::make_mut(&mut k.core);
                let now = store::now();
                let nobodys = core.founder.is_none();
                let known =
                    core.player_joins(me.player, hash, &who.name, &who.appearance, now, |p| {
                        online.contains(&p)
                    });
                if !known {
                    who_here = Who::default();
                } else if core.password.is_none()
                    // (Only now that it is founded. Later the same `Hello` may have been meant for
                    // another server that passes it on, and lock the founder's friends out:
                    // `ClientMsg::LockWorld` is the way then.)
                    && nobodys
                    && core.founder == me.player
                    // (Where everybody lands who names no world: nobody's to lock.)
                    && world_code != coop_protocol::DEFAULT_WORLD
                {
                    core.password = new_password;
                }
                // Rooms of players the world had to forget go with them.
                let gone: Vec<PublicId> = k
                    .rooms
                    .keys()
                    .filter(|p| !k.core.players.contains_key(p))
                    .copied()
                    .collect();
                for p in gone {
                    k.rooms.remove(&p);
                    if let Some(store) = self.store() {
                        store.write(world_code, FileId::Room(p), Doc::Gone, 0);
                    }
                }
                world.keep_core(self.store(), world_code, Vec::new());
            }
            let info = PlayerInfo {
                id,
                name: who.name,
                appearance: who.appearance,
                state: None,
            };
            let players = world.others_in_zone("", id);
            world.members.insert(
                id,
                Member {
                    info,
                    outbox: outbox.clone(),
                    zone: String::new(),
                    relayed: HashMap::new(),
                    in_range: HashSet::new(),
                    who: who_here,
                    watching: Vec::new(),
                    watching_market: false,
                    budget: (REQUESTS, Instant::now()),
                    guest: who.guest.is_some(),
                    fighting: false,
                    level: None,
                    title: String::new(),
                    changed: false,
                },
            );
            let proof = self.host_proof(world, who.transcript.as_ref());
            let authority = *world
                .zones
                .entry(String::new())
                .or_insert_with(Zone::unvisited)
                .authority
                .get_or_insert(id);
            let welcome = ServerMsg::Welcome(Welcome {
                your_id: id,
                world: world_code.to_owned(),
                authority,
                players,
                entities: world.zones[""].entities.clone(),
                server_time: store::now(),
                store: self.store_info(world),
                who: who_here.player,
                proof,
                dusk,
                dev: false,
            });
            if let Some(b) = frame(&welcome) {
                outbox.push_reliable(b);
            }
            world.entered_zone("", id);
            world.send_party(None);
            // What waits for them: goods on their way (again), and their parcels. (Deliveries
            // whose version isn't on the disk yet follow when it is.)
            if let Some(k) = world.kept()
                && !who_here.player.is_none()
            {
                let not_yet: HashSet<u64> = k
                    .waiting
                    .iter()
                    .filter_map(|(_, e)| match e {
                        Effect::Deliver(_, d) => Some(d.id),
                        _ => None,
                    })
                    .collect();
                for d in k.core.undelivered(who_here) {
                    if !not_yet.contains(&d.id)
                        && let Some(b) = frame(&ServerMsg::Delivery(d))
                    {
                        outbox.push_reliable(b);
                    }
                }
                let place = Place::Player(who_here.player);
                let held = k.core.shelf(&place);
                if let Some(b) = frame(&ServerMsg::Shelf { place, held }) {
                    outbox.push_reliable(b);
                }
                world.send_market_news(who_here.player, None);
            }
            Ok(id)
        })
    }

    /// Moves `id` to `zone` within its world (in place, same connection).
    fn set_zone(&self, world: &mut World, world_code: &str, id: PlayerId, zone: &str) {
        let Some(m) = world.members.get_mut(&id) else {
            return;
        };
        let old = std::mem::replace(&mut m.zone, zone.to_owned());
        // A position from the old zone means nothing in the new one.
        m.info.state = None;
        m.relayed.clear();
        m.in_range.clear();
        let outbox = m.outbox.clone();
        // Party first: when the old zone hears `PlayerLeft`, the roster already says where they
        // went (so clients can tell "moved on" from "left the world").
        world.send_party(Some(id));
        world.left_zone(world_code, &old, id);
        if !world.zones.contains_key(zone) {
            world.make_room(self.store(), world_code);
        }
        let kept = matches!(world.keeping, Keeping::Kept(_));
        let empty_secs = world.zones.get_mut(zone).map_or(0.0, |z| {
            let secs = z.emptied_at.take().map_or(0.0, |t| {
                store::now_ms().saturating_sub(t).max(1) as f32 / 1000.0
            });
            if !kept && secs > ZONE_MEMORY.as_secs_f32() {
                z.entities.clear();
                0.0
            } else {
                secs
            }
        });
        let authority = world.entered_zone(zone, id);
        let z = &world.zones[zone];
        let welcome = ServerMsg::ZoneWelcome(ZoneWelcome {
            zone: zone.to_owned(),
            authority,
            players: world.others_in_zone(zone, id),
            entities: z.entities.clone(),
            props: z.props.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            empty_secs,
            seed: z.seed,
            memos: z.memos.clone(),
            scale: 1,
            shots: vec![],
            trial: None,
            event: None,
            stale: false,
        });
        if let Some(b) = frame(&welcome) {
            outbox.reset_states_then_push(b);
        }
        self.note_company(world, world_code, id, zone);
        info!(world = world_code, player = id.0, from = %old, to = zone, "zone change");
    }

    /// Remembers who shared a zone with whom (a lodging's "party only" door). Not in the
    /// default zone, where everyone starts.
    fn note_company(&self, world: &mut World, world_code: &str, id: PlayerId, zone: &str) {
        let Some(me) = world.members.get(&id).map(|m| m.who.player) else {
            return;
        };
        if me.is_none() || zone.is_empty() {
            return;
        }
        let others: Vec<PublicId> = world
            .in_zone(zone)
            .map(|(_, m)| m.who.player)
            .filter(|p| !p.is_none() && *p != me)
            .collect();
        let Some(k) = world.kept() else { return };
        // (Looked at first: `make_mut` copies the record while the writer still has it.)
        let knows =
            |a: &PublicId, b: &PublicId| k.core.players.get(a).is_none_or(|p| p.met.contains(b));
        if others.iter().all(|o| knows(&me, o) && knows(o, &me)) {
            return;
        }
        let core = Arc::make_mut(&mut k.core);
        for o in others {
            core.met(me, o);
        }
        world.keep_core(self.store(), world_code, Vec::new());
    }

    /// Routes one message from `from`. Returns how many players the world has.
    pub(crate) fn handle(&self, world_code: &str, from: PlayerId, msg: ClientMsg) -> usize {
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
                return 1;
            };
            self.route(world, world_code, from, msg);
            world.members.len()
        })
    }

    fn route(&self, world: &mut World, world_code: &str, from: PlayerId, msg: ClientMsg) {
        let Some(zone) = world.members.get(&from).map(|m| m.zone.clone()) else {
            return;
        };
        match msg {
            ClientMsg::State(state) => {
                if let Some(m) = world.members.get_mut(&from) {
                    m.info.state = Some(state);
                }
                let Some(b) = frame(&ServerMsg::PlayerState { id: from, state }) else {
                    return;
                };
                // Interest management: full rate nearby, less for far / idle players.
                let now = Instant::now();
                for (id, m) in world.members.iter_mut() {
                    if *id == from || m.zone != zone {
                        continue;
                    }
                    let viewer = m.info.state.map(|s| s.pos);
                    if crate::plain_relay()
                        || interest::relay_player(&state, viewer, m.relayed.get(&from), now)
                    {
                        m.relayed.insert(from, Relayed { at: now, state });
                        m.outbox.set_player_state(from, b.clone());
                    }
                }
            }
            ClientMsg::EntityStates(states) => {
                // Routing, not validation: only the zone authority's view is relayed, so a
                // client that just lost authority cannot fight the new one.
                let Some(z) = world.zones.get_mut(&zone) else {
                    return;
                };
                if z.authority != Some(from) {
                    return;
                }
                // Merged by id (v13): snapshots between full ones leave out the dead /
                // dormant, whose last state stays remembered.
                let risen = interest::returned(&z.entities, &states);
                merge_entities(&mut z.entities, states.clone());
                let players = world.members.len();
                let mut flooders = Vec::new();
                let World { members, zones, .. } = world;
                let stored = &zones[&zone].entities;
                // Each recipient gets the enemies near it (v13), plus the remembered state
                // of any that just came into its range (v14); the stored snapshot (zone
                // memory, newcomers) stays complete.
                let mut full = None;
                for (id, m) in members.iter_mut() {
                    if *id == from || m.zone != zone {
                        continue;
                    }
                    let viewer = m.info.state.map(|s| s.pos);
                    // A foe that came back to life out of their range: said once, and not
                    // dropped for a newer snapshot (which doesn't have it).
                    let far = interest::out_of_range(&risen, viewer);
                    if !far.is_empty()
                        && !crate::plain_relay()
                        && let Some(b) = frame(&ServerMsg::EntityStates { from, states: far })
                    {
                        // (What a rest asks of them: an answer.)
                        let sender = Sender {
                            from,
                            cause: Cause::Answer,
                            players,
                            authority: Some(from),
                        };
                        flooders.extend(m.outbox.push_from(sender, b));
                    }
                    let near = if crate::plain_relay() {
                        None
                    } else {
                        interest::entities_for_member(&states, stored, viewer, &mut m.in_range)
                    };
                    let b = match near {
                        None => full
                            .get_or_insert_with(|| {
                                frame(&ServerMsg::EntityStates {
                                    from,
                                    states: states.clone(),
                                })
                            })
                            .clone(),
                        Some(near) if near.is_empty() => continue,
                        Some(near) => frame(&ServerMsg::EntityStates { from, states: near }),
                    };
                    if let Some(b) = b {
                        m.outbox.set_entity_states(b);
                    }
                }
                world.kick(flooders);
            }
            ClientMsg::Event(event) => {
                if matches!(event, GameEvent::Dev { .. })
                    && world.members.get(&from).is_some_and(|m| m.guest)
                    && !self.control.dev_allowed()
                {
                    return;
                }
                // (For whoever simulates the zone, and nobody else.)
                if matches!(
                    event,
                    GameEvent::Hit(_) | GameEvent::Lure { .. } | GameEvent::Visits(_)
                ) {
                    return;
                }
                if let GameEvent::PropChanged { id, state } = &event {
                    // Remembered for newcomers (bounded; ids are level-defined).
                    let z = world
                        .zones
                        .entry(zone.clone())
                        .or_insert_with(Zone::unvisited);
                    if id.len() <= MAX_PROP_ID_LEN
                        && (z.props.len() < MAX_PROPS_PER_ZONE || z.props.contains_key(id))
                    {
                        z.props.insert(id.clone(), *state);
                    }
                }
                if let GameEvent::Profile(p) = &event {
                    Self::note_profile(world, from, p);
                }
                if matches!(event, GameEvent::WorldRested) {
                    // Every empty zone starts fresh; in occupied ones the authority brings
                    // the fallen back out of the players' sight when it hears this. The
                    // remembered snapshot is marked too, so the rest isn't lost if that
                    // authority drops out before it does.
                    let occupied: std::collections::HashSet<String> =
                        world.members.values().map(|m| m.zone.clone()).collect();
                    for (name, z) in &mut world.zones {
                        // (A dive's or a trial's fallen don't answer a rest.)
                        if is_run_zone(name) {
                            continue;
                        }
                        if !occupied.contains(name) {
                            z.renew();
                        } else {
                            for e in z.entities.iter_mut().filter(|e| e.hp <= 0) {
                                e.ai.k = EnemyAi::RESTED;
                            }
                        }
                    }
                }
                let cause = cause_of(&event);
                // Trades (v14) go to their partner alone, in any zone (a trade left
                // half-done by a dropped connection is resolved wherever they meet).
                // Lodging messages with a `to` (v16: knocks, answers, notes) likewise.
                let direct = match &event {
                    GameEvent::Trade { to, .. } => Some(*to),
                    GameEvent::Lodging { to: Some(to), .. } => Some(*to),
                    GameEvent::Music { to: Some(to), .. } => Some(*to),
                    GameEvent::Duel { to: Some(to), .. } => Some(*to),
                    _ => None,
                };
                if let Some(to) = direct {
                    if to != from
                        && let Some(m) = world.members.get(&to)
                        && let Some(b) = frame(&ServerMsg::Event { from, event })
                    {
                        world.pass_on(from, Cause::Answer, m, b);
                    }
                    return;
                }
                // Chat, rests, trial notices (v15) and deeds (v30) are party-wide; everything
                // else stays in the zone.
                let world_wide = matches!(
                    event,
                    GameEvent::Chat { .. }
                        | GameEvent::WorldRested
                        | GameEvent::TrialNotice { .. }
                        | GameEvent::DeedDone { .. }
                );
                if let Some(b) = frame(&ServerMsg::Event { from, event }) {
                    if world_wide {
                        for (id, m) in &world.members {
                            if *id != from {
                                world.pass_on(from, cause, m, b.clone());
                            }
                        }
                    } else {
                        world.pass_on_in(&zone, from, cause, &b);
                    }
                }
            }
            ClientMsg::SetAppearance(mut appearance) => {
                appearance.sanitize();
                if let Some(m) = world.members.get_mut(&from) {
                    m.info.appearance = appearance.clone();
                    m.changed = true;
                }
                if let Some(b) = frame(&ServerMsg::AppearanceChanged {
                    id: from,
                    appearance,
                }) {
                    world.pass_on_in(&zone, from, Cause::Own, &b);
                }
            }
            ClientMsg::SetZone {
                zone: to,
                visitor: _,
            } => {
                let to = normalize_zone(&to);
                self.set_zone(world, world_code, from, &to);
            }
            ClientMsg::Clock { sent } => {
                let answer = ServerMsg::Clock {
                    sent,
                    server_ms: store::now_ms(),
                };
                if let (Some(m), Some(b)) = (world.members.get(&from), frame(&answer)) {
                    m.outbox.push_reliable(b);
                }
            }
            ClientMsg::Store(req) => self.store_request(world, world_code, from, req),
            ClientMsg::StoreConfirm { ids } => self.store_confirm(world, world_code, from, ids),
            ClientMsg::StoreLook { place, watch } => Self::look(world, from, place, watch),
            ClientMsg::DevUsed => {}
            ClientMsg::ZoneMemo(memo) => Self::memo(world, from, &zone, memo),
            ClientMsg::KeepLodging(layout) => self.keep_lodging(world, world_code, from, layout),
            ClientMsg::KnockStored { owner } => Self::knock_stored(world, from, owner),
            ClientMsg::AskWorld => self.world_page(world, world_code, from),
            ClientMsg::MarketLook { watch } => {
                if let Some(m) = world.members.get_mut(&from)
                    && m.may_ask()
                {
                    m.watching_market = watch;
                    world.send_market(Some(from));
                }
            }
            ClientMsg::ChestLook => {
                if world.members.get_mut(&from).is_some_and(Member::may_ask) {
                    world.send_chest_log(Some(from));
                }
            }
            // (`lock_world`: the password has to be hashed first, away from this lock.)
            ClientMsg::LockWorld { .. } => {}
            ClientMsg::SetDusk { step } => self.set_dusk(world, world_code, from, step),
            ClientMsg::Fighting(on) => {
                if let Some(m) = world.members.get_mut(&from) {
                    m.fighting = on;
                }
            }
            ClientMsg::Hello { .. }
            | ClientMsg::WhichWorld { .. }
            | ClientMsg::Proof(_)
            | ClientMsg::Leave => {}
        }
    }

    fn store_request(&self, world: &mut World, code: &str, from: PlayerId, req: StoreReq) {
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        // No answer while nothing can be promised: the client asks again (on
        // `StoreChanged`, on its next join, now and then).
        if m.who.player.is_none()
            || m.who.character == 0
            || !m.may_ask()
            || self.trouble.load(Ordering::Relaxed)
        {
            return;
        }
        let (who, name) = (m.who, m.info.name.clone());
        let Some(k) = world.kept() else { return };
        let done = Arc::make_mut(&mut k.core).request(who, &name, req, store::now());
        world.settle(self.store(), code, done);
    }

    fn store_confirm(&self, world: &mut World, code: &str, from: PlayerId, ids: Vec<u64>) {
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        // (Like a request: the client confirms again until it hears.)
        if m.who.player.is_none()
            || ids.len() > store::core::MAX_CONFIRMED
            || !m.may_ask()
            || self.trouble.load(Ordering::Relaxed)
        {
            return;
        }
        let who = m.who;
        let Some(k) = world.kept() else { return };
        let waiting = k.core.undelivered(who);
        let changed = waiting.iter().any(|d| ids.contains(&d.id))
            && Arc::make_mut(&mut k.core).confirm(who, &ids);
        // (Also when they were confirmed before: the client may not have heard.)
        let done = Applied {
            changed,
            effects: vec![Effect::Confirmed(who, ids)],
            ..Default::default()
        };
        world.settle(self.store(), code, done);
    }

    fn look(world: &mut World, from: PlayerId, place: Place, watch: bool) {
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        // Other players' parcels are theirs to look at.
        if matches!(&place, Place::Player(p) if *p != m.who.player) || !m.may_ask() {
            return;
        }
        m.watching.retain(|p| *p != place);
        if watch && m.watching.len() < MAX_WATCHED {
            m.watching.push(place.clone());
        }
        let outbox = m.outbox.clone();
        let Some(k) = world.kept() else { return };
        let held = k.core.shelf(&place);
        let view = View::Shelf(place.clone());
        if let Some(b) = frame(&ServerMsg::Shelf { place, held }) {
            outbox.push_view(view, b);
        }
    }

    fn memo(world: &mut World, from: PlayerId, zone: &str, memo: ZoneMemo) {
        use coop_protocol::store::{MAX_MEMO_BYTES, MAX_MEMO_KEY, is_store_name};
        let Some(z) = world.zones.get_mut(zone) else {
            return;
        };
        if z.authority != Some(from)
            || !is_store_name(&memo.key, MAX_MEMO_KEY)
            || memo.value.len() > MAX_MEMO_BYTES
        {
            return;
        }
        z.memos.retain(|m| m.key != memo.key);
        if !memo.value.is_empty() {
            if z.memos.len() >= MAX_MEMOS_PER_ZONE {
                return;
            }
            z.memos.push(memo.clone());
        }
        if let Some(b) = frame(&ServerMsg::ZoneMemo(memo)) {
            world.pass_on_in(zone, from, Cause::Own, &b);
        }
    }

    fn note_profile(world: &mut World, from: PlayerId, profile: &coop_protocol::PlayerProfile) {
        let title: String = profile.title.chars().take(40).collect();
        if let Some(m) = world.members.get_mut(&from)
            && (m.level != Some(profile.level) || m.title != title)
        {
            m.level = Some(profile.level);
            m.title = title;
            m.changed = true;
        }
    }

    fn keep_lodging(
        &self,
        world: &mut World,
        code: &str,
        from: PlayerId,
        mut layout: LodgingLayout,
    ) {
        use coop_protocol::{
            LODGING_MAX_ITEMS, LODGING_MAX_SHOWN, LODGING_MAX_TEXT, LODGING_MAX_TROPHIES,
        };
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        if m.who.player.is_none() || !m.may_ask() {
            return;
        }
        let owner = m.who.player;
        layout.items.truncate(LODGING_MAX_ITEMS);
        layout.trophies.truncate(LODGING_MAX_TROPHIES);
        for i in &mut layout.items {
            i.shown.truncate(LODGING_MAX_SHOWN);
            if i.text.len() > LODGING_MAX_TEXT || i.text.chars().any(char::is_control) {
                i.text.clear();
            }
        }
        let Some(k) = world.kept() else { return };
        if k.rooms.get(&owner) == Some(&layout) {
            return;
        }
        k.rooms.insert(owner, layout.clone());
        if let Some(store) = self.store() {
            let doc = Doc::Room(Box::new(RoomRecord { owner, layout }));
            store.write(code, FileId::Room(owner), doc, 0);
        }
    }

    fn knock_stored(world: &mut World, from: PlayerId, owner: PublicId) {
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        if !m.may_ask() {
            return;
        }
        let (me, outbox) = (m.who.player, m.outbox.clone());
        let Some(k) = world.kept() else { return };
        let known = k.core.players.get(&owner);
        let layout = k.rooms.get(&owner);
        // The door's own rule (`LodgingLayout::door`): 0 open, 1 for those who have shared a
        // zone with the owner, 2 closed. The reasons are those of `LodgingMsg::Refused`: 0
        // closed, 1 party only.
        let (layout, reason) = match (known, layout) {
            (Some(p), Some(l)) => match l.door {
                0 => (Some(l.clone()), 0),
                1 if p.met.contains(&me) || owner == me => (Some(l.clone()), 0),
                1 => (None, 1),
                _ => (None, 0),
            },
            _ => (None, 255),
        };
        let msg = ServerMsg::StoredLodging {
            owner,
            name: known.map_or_else(String::new, |p| p.name.clone()),
            layout,
            reason,
        };
        if let Some(b) = frame(&msg) {
            outbox.push_reliable(b);
        }
    }

    /// Whether `id` may give the world a password now: they founded it, and it has none.
    /// (Where everybody lands who names no world: nobody's to lock.)
    pub(crate) fn may_lock(&self, world_code: &str, id: PlayerId) -> bool {
        self.with_worlds(|worlds| {
            worlds
                .get_mut(world_code)
                .is_some_and(|w| w.lockable_by(world_code, id))
        })
    }

    /// The world's founder gives it a password. Whether or not that happened, they get a new page.
    pub(crate) fn lock_world(
        &self,
        world_code: &str,
        id: PlayerId,
        password: Option<store::password::Stored>,
    ) {
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
                return;
            };
            if password.is_some()
                && world.lockable_by(world_code, id)
                && let Some(k) = world.kept()
            {
                Arc::make_mut(&mut k.core).password = password;
                world.keep_core(self.store(), world_code, Vec::new());
                info!(world = world_code, player = id.0, "locked by its founder");
            }
            self.world_page(world, world_code, id);
        });
    }

    /// The world's founder makes it darker, or lighter again (docs/DUSK.md). Not while anybody fights:
    /// every foe outside the dives and trials starts over.
    fn set_dusk(&self, world: &mut World, world_code: &str, from: PlayerId, step: u8) {
        let step = step.min(coop_protocol::store::MAX_DUSK);
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        if !m.may_ask() {
            return;
        }
        let (me, by, outbox) = (m.who.player, m.info.name.clone(), m.outbox.clone());
        let fighting = world.members.values().find(|m| m.fighting);
        let fighting = fighting.map(|m| m.info.name.clone());
        let trouble = self.trouble.load(Ordering::Relaxed);
        let no = match world.kept() {
            None => Some(DuskRefusal::NotKept),
            Some(k)
                if world_code == coop_protocol::DEFAULT_WORLD
                    || me.is_none()
                    || k.core.founder != me =>
            {
                Some(DuskRefusal::NotYours)
            }
            Some(_) if trouble => Some(DuskRefusal::NotKept),
            Some(_) => fighting.map(|name| DuskRefusal::Fight { name }),
        };
        if let Some(why) = no {
            if let Some(b) = frame(&ServerMsg::DuskRefused(why)) {
                outbox.push_reliable(b);
            }
            return;
        }
        if world.dusk() != step
            && let Some(k) = world.kept()
        {
            Arc::make_mut(&mut k.core).dusk = step;
            world.keep_core(self.store(), world_code, Vec::new());
            let occupied: HashSet<String> =
                world.members.values().map(|m| m.zone.clone()).collect();
            for (name, z) in &mut world.zones {
                if is_run_zone(name) {
                    continue;
                }
                if occupied.contains(name) {
                    // (Its authority sends the new ones. The rest of the zone is as it was.)
                    z.entities.clear();
                } else {
                    z.renew();
                }
            }
            info!(world = world_code, player = from.0, step, "dusk");
        }
        if let Some(b) = frame(&ServerMsg::Dusk { step, by }) {
            for m in world.members.values() {
                m.outbox.push_reliable(b.clone());
            }
        }
    }

    fn world_page(&self, world: &mut World, world_code: &str, from: PlayerId) {
        let online: HashSet<PublicId> = world.members.values().map(|m| m.who.player).collect();
        let store = self.store_info(world);
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        if !m.may_ask() {
            return;
        }
        let (outbox, me) = (m.outbox.clone(), m.who.player);
        let (mut players, locked, founder) = match world.kept() {
            Some(k) => (
                k.core.known(),
                k.core.password.is_some(),
                // (Where everybody lands who names no world: nobody's to lock.)
                world_code != coop_protocol::DEFAULT_WORLD && !me.is_none() && k.core.founder == me,
            ),
            None => Default::default(),
        };
        for p in &mut players {
            p.online = online.contains(&p.who);
            p.lodging = world.kept().is_some_and(|k| k.rooms.contains_key(&p.who));
        }
        if players.len() > MAX_PAGE_PLAYERS {
            let (here, away): (Vec<_>, Vec<_>) = players.into_iter().partition(|p| p.online);
            players = here;
            players.extend(away);
            players.truncate(MAX_PAGE_PLAYERS);
            players.sort_by_key(|p| std::cmp::Reverse(p.last_seen));
        }
        let page = WorldPage {
            store,
            players,
            locked,
            founder,
        };
        if let Some(b) = frame(&ServerMsg::WorldPage(page)) {
            outbox.push_view(View::WorldPage, b);
        }
    }

    /// The writer's news.
    pub(crate) fn written(&self, w: Written) {
        match w {
            Written::Done {
                world,
                file: FileId::Core,
                seq,
            } => self.with_worlds(|worlds| {
                let Some(world) = worlds.get_mut(&world) else {
                    return;
                };
                if let Some(k) = world.kept() {
                    k.on_disk = k.on_disk.max(seq);
                }
                world.send_waiting();
            }),
            Written::Done { .. } => {}
            Written::Trouble(on) => {
                self.trouble.store(on, Ordering::Relaxed);
                self.with_worlds(|worlds| {
                    for world in worlds.values_mut() {
                        if world.kept().is_none() {
                            continue;
                        }
                        let info = self.store_info(world);
                        if let Some(b) = frame(&ServerMsg::StoreChanged(info)) {
                            world.broadcast_all(&b);
                        }
                    }
                });
            }
        }
    }

    /// Every second (the only place zones are written from: whatever a client sends in between
    /// costs nothing extra): writes zones that changed, settles overdue trades, and lets go of
    /// worlds nobody is in.
    pub(crate) fn upkeep(&self) {
        let Some(store) = self.store() else { return };
        self.with_worlds(|worlds| {
            worlds.retain(|code, world| {
                world.take_notes(Some(store), code);
                let zones: Vec<String> = world
                    .zones
                    .iter()
                    .filter(|(_, z)| z.authority.is_some() || z.unsaved)
                    .map(|(name, _)| name.clone())
                    .collect();
                for z in zones {
                    world.keep_zone(Some(store), code, &z);
                    if let Some(z) = world.zones.get_mut(&z) {
                        z.unsaved = false;
                    }
                }
                world.send_views();
                let now = store::now();
                if let Some(k) = world.kept()
                    && k.core
                        .trades
                        .iter()
                        .any(|t| now.abs_diff(t.at) >= store::core::TRADE_WAIT)
                {
                    let done = Arc::make_mut(&mut k.core).trades_overdue(now);
                    world.settle(Some(store), code, done);
                }
                if let Some(k) = world.kept()
                    && k.core.market.listings.iter().any(|l| l.until <= now)
                {
                    let done = Arc::make_mut(&mut k.core).market_overdue(now);
                    world.settle(Some(store), code, done);
                }
                let done = world.members.is_empty() && !store.is_writing(code);
                if done {
                    debug!(world = %code, "world empty; put away");
                    store.forget(code);
                }
                !done
            });
        });
    }

    /// Deletes worlds nobody has visited for as long as the host allows (none by default).
    pub(crate) async fn expire(self: Arc<Self>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        // (Nobody can open one meanwhile.)
        let _none_opened = self.loading.lock().await;
        let hub = self.clone();
        tokio::task::spawn_blocking(move || {
            store.expire(|code| hub.with_worlds(|w| w.contains_key(code)));
        })
        .await
        .ok();
    }

    /// Removes a player, tells their zone and the world, and migrates the zone's authority.
    pub(crate) fn leave(&self, world_code: &str, id: PlayerId) {
        self.control.left(id);
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
                return;
            };
            world.take_notes(self.store(), world_code);
            let Some(m) = world.members.remove(&id) else {
                return;
            };
            if world.members.is_empty() && !matches!(world.keeping, Keeping::Kept(_)) {
                worlds.remove(world_code);
                info!(world = world_code, "world empty; removed");
                return;
            }
            world.send_party(None);
            world.left_zone(world_code, &m.zone, id);
            if let Some(k) = world.kept()
                && k.core.players.contains_key(&m.who.player)
            {
                if let Some(p) = Arc::make_mut(&mut k.core).players.get_mut(&m.who.player) {
                    p.last_seen = store::now();
                }
                world.keep_core(self.store(), world_code, Vec::new());
            }
        });
    }

    /// Number of players across all worlds (diagnostics / tests).
    pub fn player_count(&self) -> usize {
        self.with_worlds(|w| w.values().map(|w| w.members.len()).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::EntityId;

    #[test]
    fn dives_and_made_up_zones_never_crowd_out_the_world() {
        let root = store::test_dir("crowded");
        let store = Store::open(store::Config::new(&root)).unwrap();
        let mut w = World::from_disk(store.load("w"), 0);
        let add = |w: &mut World, name: &str, at: u64| {
            if !w.zones.contains_key(name) {
                w.make_room(Some(&store), "w");
            }
            let mut z = Zone::unvisited();
            z.props.insert("lever".into(), 1);
            z.emptied_at = Some(at);
            w.zones.insert(name.into(), z);
            w.keep_zone(Some(&store), "w", name);
            w.zones[name].stored.is_some()
        };
        assert!(add(&mut w, "mossgate_walk", 1));
        // Weeks of dives in a world that never empties.
        for n in 0..1000 {
            assert!(add(&mut w, &format!("sounding-{n}"), 2 + n));
        }
        assert!(!w.zones.contains_key("sounding-0"));
        // A client that makes up names pushes out only such.
        for n in 0..2000 {
            add(&mut w, &format!("junk{n}"), 9000 + n);
        }
        // Zones of the game first seen after all that are kept like any other.
        assert!(add(&mut w, "rootwound", 1) && add(&mut w, "hub", 1));
        assert!(w.zones["mossgate_walk"].stored.is_some());
        assert!(w.zones.len() <= store::MAX_ZONES + 3);
        store.close();
        let files = std::fs::read_dir(root.join("worlds/w-w/zones"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .count();
        assert!(files <= store::MAX_ZONES + 3, "{files}");
        drop(store);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_world_of_huge_zones_stops_growing_on_the_disk() {
        let root = store::test_dir("huge");
        let store = Store::open(store::Config::new(&root)).unwrap();
        let mut w = World::from_disk(store.load("w"), 0);
        for n in 0..200 {
            let name = format!("z{n}");
            let mut z = Zone::unvisited();
            let foes = (0..MAX_ENTITIES_PER_ZONE as u32 * 2).map(|id| EntityState {
                id: EntityId(id),
                ..Default::default()
            });
            merge_entities(&mut z.entities, foes.collect());
            assert_eq!(z.entities.len(), MAX_ENTITIES_PER_ZONE);
            w.zones.insert(name.clone(), z);
            w.keep_zone(Some(&store), "w", &name);
        }
        let kept = w.zones.values().filter(|z| z.stored.is_some());
        let bytes: usize = kept.map(|z| z.bytes).sum();
        assert!(bytes > store::MAX_ZONE_BYTES / 2 && bytes <= store::MAX_ZONE_BYTES);
        store.close();
        let real: u64 = std::fs::read_dir(root.join("worlds/w-w/zones"))
            .unwrap()
            .flatten()
            .map(|e| e.metadata().unwrap().len())
            .sum();
        assert!(real as usize <= store::MAX_ZONE_BYTES, "{real} for {bytes}");
        drop(store);
        std::fs::remove_dir_all(&root).ok();
    }

    /// Somebody comes and goes without end in a large world: a friend elsewhere in it who
    /// doesn't read for a while has one roster of that waiting, the newest. Of somebody who
    /// changes zone they hear where to before they hear that they left.
    #[tokio::test]
    async fn coming_and_going_fills_nobodys_queue() {
        let hub = Hub::new(None);
        let join = || {
            let who = Newcomer {
                name: "P".into(),
                appearance: Appearance::default(),
                key_hash: None,
                character: 0,
                transcript: None,
                guest: None,
                dusk: 0,
            };
            let outbox = Arc::new(Outbox::default());
            let id = hub.join("w", who, outbox.clone(), None, None).unwrap();
            (id, outbox)
        };
        let go = |id, zone: &str| {
            let zone = zone.to_owned();
            hub.handle(
                "w",
                id,
                ClientMsg::SetZone {
                    zone,
                    visitor: Default::default(),
                },
            );
        };
        let (friend, outbox) = join();
        go(friend, "hub");
        let crowd: Vec<_> = (0..40).map(|_| join()).collect();
        for _ in 0..500 {
            let (id, _) = join();
            hub.leave("w", id);
        }
        go(crowd[0].0, "hub");
        go(crowd[0].0, "cave");
        hub.leave("w", crowd[1].0);
        assert!(!outbox.is_closed());
        let mut out = Vec::new();
        outbox.drain_into(&mut out).await;
        let mut zones = Vec::new();
        for b in &out {
            match coop_protocol::decode(b).unwrap() {
                ServerMsg::Party { members } => {
                    let mover = members.iter().find(|m| m.id == crowd[0].0);
                    zones.push((mover.map_or("?".into(), |m| m.zone.clone()), members.len()));
                }
                ServerMsg::PlayerLeft { .. } => zones.push(("left".into(), 0)),
                _ => {}
            }
        }
        let zones: Vec<_> = zones.iter().map(|(z, n)| (z.as_str(), *n)).collect();
        let want = [("hub", 41), ("cave", 41), ("left", 0), ("cave", 40)];
        assert_eq!(zones[zones.len() - 4..], want);
        assert!(zones.len() <= 6, "{zones:?}");
    }

    #[test]
    fn partial_snapshots_merge_into_the_zone_memory() {
        let e = |id: u32, hp: i32| EntityState {
            id: EntityId(id),
            hp,
            ..Default::default()
        };
        let mut stored = Vec::new();
        merge_entities(&mut stored, vec![e(0, 5), e(1, 0), e(2, 7)]);
        // A partial snapshot (only the living) keeps the dead one's last state.
        merge_entities(&mut stored, vec![e(0, 3), e(2, 7)]);
        assert_eq!(stored, vec![e(0, 3), e(1, 0), e(2, 7)]);
        merge_entities(&mut stored, vec![e(9, 1)]);
        assert_eq!(stored.len(), 4);
    }
}
