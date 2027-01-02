//! The worlds this server keeps (docs/WORLD_STORE.md).
//!
//! ```text
//! <data>/server.json              the folder's own id and secret
//! <data>/lock                     held while a server uses the folder
//! <data>/worlds/w-<code>/core.json        players, goods in custody, trades (core.rs)
//! <data>/worlds/w-<code>/zones/z-<zone>.json   one zone's shared state
//! <data>/worlds/w-<code>/rooms/<player>.json   one player's lodging
//! ```
//!
//! JSON files, each replaced whole (`disk.rs`) by one writer thread; the relay only hands it
//! new versions and never waits for the disk. Of several versions of a file that pile up only
//! the newest is written. What must not be promised before it is on the disk (custody) waits
//! for [`Written`].

pub mod core;
pub mod disk;
pub mod market;
pub mod password;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::Context;
use coop_protocol::secure::{Role, Signed};
use coop_protocol::{EntityState, HostKey, LodgingLayout, PublicId, Transcript, is_run_zone};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tracing::{error, info, warn};

use self::core::Core;
use self::disk::{Parsed, ReadError};

/// What is kept in a file, and the version of it. A file of an older version is brought up to
/// date on loading ([`migrate`]); one of a newer version is left alone.
///
/// A new field with a default needs no new version, unless an older server that reads the file and
/// writes it back would lose something for good by dropping the field.
trait Record: Serialize + DeserializeOwned {
    const FORMAT: u32;
}

/// 2: the secret that all keys come from.
impl Record for ServerFile {
    const FORMAT: u32 = 2;
}
/// 2: the world's key.
impl Record for Core {
    const FORMAT: u32 = 2;
}
impl Record for ZoneRecord {
    const FORMAT: u32 = 1;
}
impl Record for RoomRecord {
    const FORMAT: u32 = 1;
}
/// Zones kept per world besides the game's own levels: rooms of dives, and whatever names a
/// stranger's client makes up. And their bytes, about.
pub const MAX_ZONES: usize = 128;
pub const MAX_ZONE_BYTES: usize = 4 * 1024 * 1024;
/// A Sounding dive's rooms are forgotten after this long empty (seconds): dives never return.
pub const RUN_ZONE_KEPT: u64 = 24 * 60 * 60;
/// Least time between two writes of one file (requests in between share the next one).
const WRITE_GAP: Duration = Duration::from_millis(50);
/// How long after a failed write it is tried again.
const RETRY: Duration = Duration::from_secs(5);

/// Unix seconds.
pub fn now() -> u64 {
    now_ms() / 1000
}

/// Unix milliseconds.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Random, never 0.
pub fn random_id() -> u64 {
    loop {
        // No source of randomness: nothing sensible can go on (ids would repeat).
        match getrandom::u64() {
            Ok(0) => {}
            Ok(n) => return n,
            Err(e) => panic!("the system has no randomness: {e}"),
        }
    }
}

/// How a host set the store up.
#[derive(Debug, Clone)]
pub struct Config {
    pub dir: PathBuf,
    /// Worlds kept at most; others are only relayed.
    pub max_worlds: usize,
    /// Delete worlds nobody visited for this many days (`None`: never).
    pub expire_days: Option<u32>,
    /// Players one world remembers, and new ones within an hour.
    pub known: core::Known,
}

impl Config {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            max_worlds: 1000,
            expire_days: None,
            known: Default::default(),
        }
    }
}

/// The shared state of one zone.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneRecord {
    pub zone: String,
    pub seed: u64,
    pub entities: Vec<EntityState>,
    pub props: BTreeMap<String, u8>,
    /// When its last player left (Unix milliseconds); while somebody is in it, when this was
    /// saved.
    pub emptied_ms: u64,
}

impl ZoneRecord {
    /// Makes the record safe to write and to come back to with nobody there: numbers JSON can't
    /// hold become 0 (they would make the whole file unreadable), and a sealed boss arena is
    /// open again (nobody is left inside to fight).
    pub fn settle(&mut self) {
        for e in &mut self.entities {
            let ai = &mut e.ai;
            for f in e
                .pos
                .iter_mut()
                .chain(&mut e.vel)
                .chain(&mut ai.aim)
                .chain([&mut ai.t, &mut ai.cd])
                .chain(ai.spot.iter_mut().flatten())
            {
                if !f.is_finite() {
                    *f = 0.0;
                }
            }
        }
        unseal(&self.zone, &mut self.props);
    }
}

/// How a zone's props stand once nobody is in it: sealed boss arenas open (prop state 2; in the rooms of a
/// dive a state is a vote instead), and no wakelamp burns.
pub fn unseal(zone: &str, props: &mut BTreeMap<String, u8>) {
    coop_sim::zone_sim::daylight::without_lamps(props);
    if !is_run_zone(zone) {
        // (A half-mended lamp post stays as it is.)
        let gates = |p: &(&String, &mut u8)| coop_sim::lamps::post_of_prop(p.0).is_none();
        for (_, state) in props.iter_mut().filter(gates).filter(|p| *p.1 == 2) {
            *state = 1;
        }
    }
}

/// Whether a zone's state is kept at all: not a lodging (what is in it is its owner's, `rooms/`)
/// nor a trial run or a journey along the Dead Mile (over when everyone has left), nor the giant's landing (nothing stays there but a fight).
pub fn is_kept_zone(zone: &str) -> bool {
    !zone.is_empty()
        && !zone.starts_with("lodge-")
        && !zone.starts_with("trial-")
        && !coop_sim::haul::is_road(zone)
        && !coop_sim::giant::is_landing(zone)
}

/// One player's lodging.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomRecord {
    pub owner: PublicId,
    pub layout: LodgingLayout,
}

/// A world as read from the disk.
#[derive(Debug, Default)]
pub struct Loaded {
    pub core: Core,
    pub zones: Vec<ZoneRecord>,
    pub rooms: Vec<RoomRecord>,
    /// There was none: it was made just now.
    pub new: bool,
}

/// Why a world isn't kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotKept {
    /// The server has as many worlds as it may.
    Full,
    /// Its files are from a newer version or can't be read.
    Unreadable,
}

/// One file of a world.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FileId {
    Core,
    Zone(String),
    Room(PublicId),
}

impl FileId {
    fn path(&self, world: &Path) -> PathBuf {
        match self {
            FileId::Core => world.join("core.json"),
            FileId::Zone(z) => world.join("zones").join(format!("z-{z}.json")),
            FileId::Room(p) => world.join("rooms").join(format!("{p}.json")),
        }
    }
}

/// A new version of a file.
#[derive(Debug, Clone)]
pub enum Doc {
    Core(Arc<Core>),
    Zone(Box<ZoneRecord>),
    Room(Box<RoomRecord>),
    /// The file goes.
    Gone,
}

/// Something the writer reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    /// Version `seq` (and all before) of this file is on the disk.
    Done {
        world: String,
        file: FileId,
        seq: u64,
    },
    /// The disk began (`true`) or stopped refusing writes.
    Trouble(bool),
}

struct Job {
    doc: Doc,
    seq: u64,
    /// Not before this moment.
    due: Instant,
}

#[derive(Default)]
struct Queue {
    jobs: HashMap<(String, FileId), Job>,
    /// The file being written.
    busy: Option<(String, FileId)>,
    last: HashMap<(String, FileId), Instant>,
    /// Files whose last write failed.
    failing: HashSet<(String, FileId)>,
    closing: bool,
}

type Report = Box<dyn Fn(Written) + Send + Sync>;

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    report: Mutex<Option<Report>>,
    /// Test hook: every write fails, as on a full disk.
    broken: std::sync::atomic::AtomicBool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn report(&self, w: Written) {
        let r = self.report.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(r) = &*r {
            r(w);
        }
    }
}

pub struct Store {
    cfg: Config,
    pub server_id: u64,
    /// Never sent, never logged. The server's key and those of its worlds come from it.
    secret: [u8; 32],
    shared: Arc<Shared>,
    writer: Mutex<Option<std::thread::JoinHandle<()>>>,
    /// Codes of the worlds that have a folder (or are about to).
    worlds: Mutex<HashSet<String>>,
    seq: std::sync::atomic::AtomicU64,
    /// Held as long as the store lives, so no second server uses the folder.
    _lock: std::fs::File,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ServerFile {
    server_id: u64,
    /// 64 hex digits; empty in a file from before there were keys.
    secret: String,
}

/// Every file is an object with its version first.
#[derive(Serialize)]
struct Envelope<'a, T> {
    format: u32,
    data: &'a T,
}

fn to_json<T: Record>(data: &T) -> Result<Vec<u8>, serde_json::Error> {
    let mut b = serde_json::to_vec(&Envelope {
        format: T::FORMAT,
        data,
    })?;
    b.push(b'\n');
    Ok(b)
}

/// Brings the contents of a file of version `from` up to `T`'s, step by step.
fn migrate<T: Record>(from: u32, data: serde_json::Value) -> Result<serde_json::Value, String> {
    for step in from..T::FORMAT {
        match step {
            // To 2 (`server.json`, `core.json`): nothing to change. What is missing, the secret
            // and the key, is made by whoever reads the file.
            1 => {}
            other => return Err(format!("unknown format {other}")),
        }
    }
    Ok(data)
}

fn from_json<T: Record>(bytes: &[u8]) -> Parsed<T> {
    #[derive(Deserialize)]
    struct Raw {
        format: u32,
        data: serde_json::Value,
    }
    // The version alone first: a newer file may look different otherwise.
    #[derive(Deserialize)]
    struct Version {
        format: u32,
    }
    match serde_json::from_slice::<Version>(bytes) {
        Ok(v) if v.format > T::FORMAT => return Parsed::Newer(v.format),
        Ok(_) => {}
        Err(e) => return Parsed::Bad(e.to_string()),
    }
    let raw: Raw = match serde_json::from_slice(bytes) {
        Ok(r) => r,
        Err(e) => return Parsed::Bad(e.to_string()),
    };
    match migrate::<T>(raw.format, raw.data).map(serde_json::from_value) {
        Ok(Ok(v)) => Parsed::Ok(v),
        Ok(Err(e)) => Parsed::Bad(e.to_string()),
        Err(e) => Parsed::Bad(e),
    }
}

/// [`Store::open`] failed because another server has this folder open. (In the error it returns:
/// `e.downcast_ref::<InUse>()`.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse(pub PathBuf);

impl std::fmt::Display for InUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let dir = self.0.display();
        write!(f, "another server is using the data folder {dir}")
    }
}

impl std::error::Error for InUse {}

impl Store {
    /// Opens (or makes) the data folder and starts the writer. Fails when the folder can't be
    /// written to or another server is using it ([`InUse`]).
    pub fn open(cfg: Config) -> anyhow::Result<Self> {
        let dir = &cfg.dir;
        disk::make_dir(&dir.join("worlds"))
            .with_context(|| format!("can't make the data folder {}", dir.display()))?;
        let lock = std::fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("lock"))
            .with_context(|| format!("can't write to the data folder {}", dir.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                anyhow::bail!(InUse(dir.clone()))
            }
            // (Some network file systems have no locks.)
            Err(std::fs::TryLockError::Error(e)) => warn!("can't lock the data folder: {e}"),
        }
        let path = dir.join("server.json");
        let mut file = match disk::read(&path, from_json::<ServerFile>) {
            Ok((f, _)) => f,
            Err(ReadError::Io(e)) => {
                return Err(e).with_context(|| format!("can't read {}", path.display()));
            }
            Err(ReadError::Newer(v)) => {
                anyhow::bail!(
                    "the data folder {} was written by a newer server (format {v}, this one knows {})",
                    dir.display(),
                    ServerFile::FORMAT
                )
            }
            Err(ReadError::Missing | ReadError::Broken(_)) => ServerFile::default(),
        };
        if file.server_id == 0 {
            file.server_id = random_id();
        }
        let server_id = file.server_id;
        let mut new_secret = false;
        let secret = match coop_protocol::secure::from_hex(&file.secret) {
            Some(s) => s,
            None => {
                new_secret = true;
                let mut s = [0; 32];
                getrandom::fill(&mut s)?;
                file.secret = coop_protocol::secure::to_hex(&s);
                s
            }
        };
        // (Written every time: it tells at once whether the folder takes files.)
        disk::write_private(&path, &to_json(&file)?)
            .with_context(|| format!("can't write to the data folder {}", dir.display()))?;
        let mut worlds = HashSet::new();
        for e in std::fs::read_dir(dir.join("worlds"))?.flatten() {
            if let Some(code) = e.file_name().to_str().and_then(|n| n.strip_prefix("w-")) {
                worlds.insert(code.to_owned());
            }
        }
        info!(dir = %dir.display(), worlds = worlds.len(), "keeping worlds");
        if new_secret && !worlds.is_empty() {
            warn!(
                "server.json had no secret, so the server has a new key, and so have worlds without \
                 one of their own. That is as it should be at the first start after an update. If you \
                 have just put back an old copy: stop the server and put back the server.json that \
                 was here before, or players' games take these worlds for others (docs/HOSTING.md). \
                 Make a fresh backup now."
            );
        }
        let shared = Arc::new(Shared {
            queue: Mutex::default(),
            wake: Condvar::new(),
            report: Mutex::new(None),
            broken: false.into(),
        });
        let writer = std::thread::Builder::new().name("store".into()).spawn({
            let (shared, dir) = (shared.clone(), dir.join("worlds"));
            move || write_all(&shared, &dir)
        })?;
        Ok(Self {
            server_id,
            secret,
            shared,
            writer: Mutex::new(Some(writer)),
            worlds: Mutex::new(worlds),
            seq: 1.into(),
            _lock: lock,
            cfg,
        })
    }

    /// Proves to whoever is at the other end of a connection which server this is.
    pub fn sign(&self, t: &Transcript) -> Signed {
        HostKey::of_server(&self.secret).sign(Role::Server, t)
    }

    /// Who hears about finished writes (from the writer's thread).
    pub fn on_written(&self, f: impl Fn(Written) + Send + Sync + 'static) {
        *self.shared.report.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
    }

    /// The data folder.
    pub fn dir(&self) -> &Path {
        &self.cfg.dir
    }

    fn world_dir(&self, code: &str) -> PathBuf {
        self.cfg.dir.join("worlds").join(folder(code))
    }

    /// Reads a world, or makes a new one if there is none and there is room. Slow (disk): never
    /// under the hub's lock.
    pub fn load(&self, code: &str) -> Result<Loaded, NotKept> {
        let dir = self.world_dir(code);
        let mut new = false;
        let mut core = match disk::read(&FileId::Core.path(&dir), from_json::<Core>) {
            Ok((mut core, _)) => {
                if core.code != code {
                    warn!(world = code, was = %core.code, "world was renamed: its players are strangers to it");
                    core.code = code.to_owned();
                }
                core
            }
            // (Also when the folder can't be looked into: then nothing is known.)
            Err(ReadError::Missing)
                if disk::was_set_aside(&FileId::Core.path(&dir)).unwrap_or(true) =>
            {
                // Its people and their goods may be saved yet: the host decides.
                error!(
                    world = code,
                    dir = %dir.display(),
                    "not kept: core.json can't be read and was set aside. Put a good copy in its \
                     place, or move the whole folder away to begin anew."
                );
                return Err(NotKept::Unreadable);
            }
            Err(ReadError::Missing) => {
                let mut worlds = self.worlds.lock().unwrap_or_else(|e| e.into_inner());
                if !worlds.contains(code) && worlds.len() >= self.cfg.max_worlds {
                    warn!(
                        world = code,
                        max = self.cfg.max_worlds,
                        "not kept: too many worlds"
                    );
                    return Err(NotKept::Full);
                }
                worlds.insert(code.to_owned());
                new = true;
                Core {
                    code: code.to_owned(),
                    world_id: random_id(),
                    since: now(),
                    ..Default::default()
                }
            }
            Err(e) => {
                error!(world = code, "not kept, its files are left alone: {e:?}");
                return Err(NotKept::Unreadable);
            }
        };
        core.known = self.cfg.known;
        let old_without_key = core.key.is_none() && !new;
        core.key
            .get_or_insert_with(|| HostKey::of_world(&self.secret, core.world_id));
        let mut out = Loaded {
            core,
            new,
            ..Default::default()
        };
        let list = |what: &str| {
            files_in(&dir.join(what)).map_err(|e| {
                error!(world = code, "world not kept: can't list its {what}: {e}");
                NotKept::Unreadable
            })
        };
        for path in list("zones")? {
            // (A zone that can't be read starts fresh; the file is set aside.)
            match disk::read(&path, from_json::<ZoneRecord>) {
                Ok((mut z, _)) => {
                    if FileId::Zone(z.zone.clone()).path(&dir) != path || !is_kept_zone(&z.zone) {
                        warn!(file = %path.display(), "not a zone of this name; ignored");
                        continue;
                    }
                    if is_run_zone(&z.zone) && z.emptied_ms / 1000 + RUN_ZONE_KEPT < now() {
                        disk::remove(&path).ok();
                        continue;
                    }
                    z.settle();
                    if is_run_zone(&z.zone) {
                        // A dive's votes are cast by connections of a server that is gone.
                        // (Its gates open again by themselves: the fallen stay down.)
                        z.props.clear();
                    }
                    out.zones.push(z);
                }
                Err(e @ (ReadError::Newer(_) | ReadError::Io(_))) => {
                    error!(file = %path.display(), "world not kept: {e:?}");
                    return Err(NotKept::Unreadable);
                }
                Err(e) => error!(file = %path.display(), "zone starts fresh: {e:?}"),
            }
        }
        for path in list("rooms")? {
            match disk::read(&path, from_json::<RoomRecord>) {
                Ok((r, _)) if FileId::Room(r.owner).path(&dir) == path => out.rooms.push(r),
                Ok(_) => warn!(file = %path.display(), "not a room of this name; ignored"),
                Err(e @ (ReadError::Newer(_) | ReadError::Io(_))) => {
                    error!(file = %path.display(), "world not kept: {e:?}");
                    return Err(NotKept::Unreadable);
                }
                Err(e) => error!(file = %path.display(), "room unreadable: {e:?}"),
            }
        }
        if old_without_key {
            info!(world = code, "this world has a key now");
            let doc = Doc::Core(Arc::new(out.core.clone()));
            self.write(code, FileId::Core, doc, self.next_seq());
        }
        Ok(out)
    }

    /// A version number for a file, higher than all before, also those of a world's earlier
    /// stays in memory (news of an old write must not pass for news of a later one).
    pub fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// Queues version `seq` of a file. Returns at once.
    pub fn write(&self, world: &str, file: FileId, doc: Doc, seq: u64) {
        let key = (world.to_owned(), file);
        let mut q = self.shared.lock();
        let now = Instant::now();
        let due = q.last.get(&key).map_or(now, |t| (*t + WRITE_GAP).max(now));
        // While the disk refuses, a newer version waits for the next try like the old one.
        let due = match q.jobs.get(&key) {
            Some(j) if q.failing.contains(&key) => j.due,
            _ => due,
        };
        q.jobs.insert(key, Job { doc, seq, due });
        self.shared.wake.notify_all();
    }

    /// Whether there is such a world already.
    pub fn has(&self, world: &str) -> bool {
        self.worlds
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(world)
    }

    /// Whether anything of this world is still to be written.
    pub fn is_writing(&self, world: &str) -> bool {
        let q = self.shared.lock();
        q.busy.as_ref().is_some_and(|(w, _)| w == world) || q.jobs.keys().any(|(w, _)| w == world)
    }

    /// Forgets a world that never reached the disk.
    pub fn forget(&self, world: &str) {
        if !self.world_dir(world).exists() {
            self.worlds
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(world);
        }
    }

    /// Deletes worlds nobody visited for as long as the host allows; `in_use` are left alone.
    /// Slow (disk).
    pub fn expire(&self, in_use: impl Fn(&str) -> bool) {
        let Some(days) = self.cfg.expire_days else {
            return;
        };
        let codes: Vec<String> = {
            let w = self.worlds.lock().unwrap_or_else(|e| e.into_inner());
            w.iter().cloned().collect()
        };
        for code in codes.into_iter().filter(|c| !in_use(c)) {
            let dir = self.world_dir(&code);
            let Ok((core, _)) = disk::read(&FileId::Core.path(&dir), from_json::<Core>) else {
                continue;
            };
            let seen = core.last_seen();
            if seen + u64::from(days) * 86_400 >= now() {
                continue;
            }
            match std::fs::remove_dir_all(&dir) {
                Ok(()) => {
                    info!(world = %code, days, "deleted: nobody was here for so long");
                    self.worlds
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .remove(&code);
                }
                Err(e) => warn!(world = %code, "can't delete: {e}"),
            }
        }
    }

    /// Test hook: a switch that makes every write fail, as on a full disk.
    #[doc(hidden)]
    pub fn breaker(&self) -> impl Fn(bool) + Send + Sync + 'static {
        let shared = self.shared.clone();
        move |on| {
            shared
                .broken
                .store(on, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Writes what is queued (each file is tried once more) and stops the writer.
    pub fn close(&self) {
        self.shared.lock().closing = true;
        self.shared.wake.notify_all();
        let w = self.writer.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(w) = w {
            let _ = w.join();
        }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.close();
    }
}

/// A world's folder. Codes are `[a-z0-9_-]`, at most 32 long (`normalize_world_code`), so they
/// can't leave the folder; the prefix keeps clear of names Windows reserves (`con`, `aux`).
fn folder(code: &str) -> String {
    debug_assert_eq!(coop_protocol::normalize_world_code(code), code);
    format!("w-{code}")
}

/// The current files in a folder; one of which only a backup is left counts too.
fn files_in(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut out = Vec::new();
    for e in entries {
        let Ok(name) = e?.file_name().into_string() else {
            continue;
        };
        let stem = name.strip_suffix(".json");
        if let Some(stem) = stem.or_else(|| name.strip_suffix(".json.prev")) {
            out.push(dir.join(format!("{stem}.json")));
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The writer's thread.
fn write_all(shared: &Shared, dir: &Path) {
    loop {
        let (key, job) = {
            let mut q = shared.lock();
            loop {
                let now = Instant::now();
                let next = q
                    .jobs
                    .iter()
                    .min_by_key(|(_, j)| j.due)
                    .map(|(k, j)| (k.clone(), j.due));
                match next {
                    Some((key, due)) if due <= now || q.closing => {
                        if let Some(job) = q.jobs.remove(&key) {
                            q.busy = Some(key.clone());
                            break (key, job);
                        }
                    }
                    Some((_, due)) => {
                        q = shared
                            .wake
                            .wait_timeout(q, due - now)
                            .unwrap_or_else(|e| e.into_inner())
                            .0;
                    }
                    None if q.closing => return,
                    None => {
                        // (Nothing to do: no need to remember when what was written.)
                        q.last.clear();
                        q = shared.wake.wait(q).unwrap_or_else(|e| e.into_inner());
                    }
                }
            }
        };
        let path = key.1.path(&dir.join(folder(&key.0)));
        let result = if shared.broken.load(std::sync::atomic::Ordering::Relaxed) {
            Err(std::io::Error::other("test: the disk is full"))
        } else {
            match &job.doc {
                Doc::Core(c) => to_json(&**c)
                    .map_err(Into::into)
                    .and_then(|b| disk::write_private(&path, &b)),
                Doc::Zone(z) => to_json(&**z)
                    .map_err(Into::into)
                    .and_then(|b| disk::write(&path, &b)),
                Doc::Room(r) => to_json(&**r)
                    .map_err(Into::into)
                    .and_then(|b| disk::write(&path, &b)),
                Doc::Gone => disk::remove(&path),
            }
        };
        let mut trouble = None;
        let mut done = None;
        {
            let mut q = shared.lock();
            q.busy = None;
            match result {
                Ok(()) => {
                    q.last.insert(key.clone(), Instant::now());
                    if q.failing.remove(&key) && q.failing.is_empty() {
                        info!("the disk takes writes again");
                        trouble = Some(false);
                    }
                    done = Some(Written::Done {
                        world: key.0,
                        file: key.1,
                        seq: job.seq,
                    });
                }
                Err(e) => {
                    if q.failing.is_empty() {
                        error!(file = %path.display(), "can't save: {e}; trying again every {RETRY:?}");
                        trouble = Some(true);
                    }
                    q.failing.insert(key.clone());
                    if q.closing {
                        error!(file = %path.display(), "not saved: {e}");
                    } else {
                        let due = Instant::now() + RETRY;
                        // A newer version that came meanwhile takes its place.
                        q.jobs
                            .entry(key)
                            .and_modify(|j| j.due = due)
                            .or_insert(Job { due, ..job });
                    }
                }
            }
        }
        if let Some(d) = done {
            shared.report(d);
        }
        if let Some(on) = trouble {
            shared.report(Written::Trouble(on));
        }
    }
}

#[cfg(test)]
pub(crate) fn test_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "coop-store-{tag}-{}-{:x}",
        std::process::id(),
        random_id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests;
