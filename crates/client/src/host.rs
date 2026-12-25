//! Our own server, hosting a world for friends inside the game's process (docs/HOST_ONLINE.md). It
//! runs on one thread with a tokio runtime of its own, and never touches Godot.
//!
//! It has two doors, both on ports only this computer can reach: the host's own client uses one,
//! and friends come through the tunnel (`tunnel.rs`) to the other, where a guest's rules hold.
//! There is one world, in a data folder of its own like that of any server
//! (docs/WORLD_STORE.md), with a random code that no player ever sees or types.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use coop_protocol::{Binding, PlayerKey};
use coop_server::store::{self, InUse, Store};
use coop_server::{Content, Control, Entrance, Hooks, OnlyWorld, Serving, serve_entrances};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::logic::online::{DevTools, HOSTED_RANDOM, is_hosted_code};
use crate::logic::savefile;
use crate::tunnel::Doorkeeper;

/// Beside the server's own files in the folder: which world is hosted there.
const FILE: &str = "hosted.json";
/// How long the runtime may take to end once the server has.
const RUNTIME: Duration = Duration::from_secs(1);

/// What to host, and for whom.
pub struct HostPlan {
    /// The data folder; made if it isn't there. `None`: nothing is kept.
    pub folder: Option<PathBuf>,
    /// The host's name, for the guests.
    pub host: String,
    /// The host's key: it makes them the founder of the world, whoever comes first.
    pub key: Option<PlayerKey>,
    /// Friends at once.
    pub seats: usize,
    /// Knows whose the connections at the guest door are.
    pub keeper: Doorkeeper,
    /// The flags of this game: the test hooks for the zones are among them.
    pub flags: Vec<String>,
    /// The levels and numbers it plays with. `None`: those it was built with.
    pub content: Option<Arc<Content>>,
}

/// Why there is no server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    /// Another game (or server) has the folder open.
    InUse,
    /// The folder doesn't take files: what the system says. Hosting without keeping the world
    /// would still work.
    CantWrite(String),
    Other(String),
}

impl HostError {
    pub fn text(&self) -> String {
        match self {
            HostError::InUse => "This world is already open in another window.".into(),
            HostError::CantWrite(why) => format!("Your world can't be saved: {why}."),
            HostError::Other(why) => format!("Your world can't be opened: {why}."),
        }
    }
}

impl From<anyhow::Error> for HostError {
    fn from(e: anyhow::Error) -> Self {
        if e.is::<InUse>() {
            return HostError::InUse;
        }
        match e.chain().find_map(|c| c.downcast_ref::<std::io::Error>()) {
            Some(io) => HostError::CantWrite(io.to_string()),
            None => HostError::Other(e.to_string()),
        }
    }
}

/// A bot of the developer tools (`bots`) finds here how to get in at our own door: 64 hex digits.
/// (Not on its command line, which every program can read.)
pub const OWN_DOOR_ENV: &str = "COOP_OWN_DOOR";

/// [`OWN_DOOR_ENV`] for `way`, which is [`Hosted::own_way`].
pub fn own_way_to_env(way: &Binding) -> Option<String> {
    let own = way.kind == Binding::OWN_GAME;
    own.then(|| way.bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn own_way_from_env(said: &str) -> Option<Binding> {
    let digits = said.len() == 64 && said.bytes().all(|b| b.is_ascii_hexdigit());
    let byte = |i: usize| u8::from_str_radix(&said[2 * i..2 * i + 2], 16).ok();
    let bytes = digits.then(|| (0..32).map(byte).collect::<Option<Vec<u8>>>())??;
    Some(Binding {
        kind: Binding::OWN_GAME,
        bytes,
    })
}

/// What the server's thread says once both doors listen.
struct Ready {
    /// Opens our own door, for this start only.
    secret: [u8; 32],
    own: SocketAddr,
    guests: SocketAddr,
    dev: DevTools,
}

/// A running server. Dropped, it stops too, but nobody waits for it: use [`Self::stop`].
pub struct Hosted {
    ready: Ready,
    world: String,
    folder: Option<PathBuf>,
    control: Control,
    stop: oneshot::Sender<()>,
    /// Why it has ended; `Some` as soon as it has.
    ended: Arc<Mutex<Option<String>>>,
    /// Closed when the thread is through.
    done: mpsc::Receiver<()>,
}

impl Hosted {
    /// Opens the folder, reads the world's code or makes one, and serves. Returns when both doors
    /// listen, or with what is in the way. It asks the disk: not for a frame of the game.
    pub fn start(plan: HostPlan) -> Result<Hosted, HostError> {
        let (tell, told) = mpsc::channel();
        let (stop, stopped) = oneshot::channel();
        let (done_tx, done) = mpsc::channel();
        let ended = Arc::new(Mutex::new(None));
        let control = Control::default();
        control.set_seats(plan.seats);
        let folder = plan.folder.clone();
        let (why, ctl) = (ended.clone(), control.clone());
        let run = move || {
            // (Dropped last, also after a panic: whoever waits for us goes on.)
            let _done: mpsc::Sender<()> = done_tx;
            let mut end = Ending(why, "the server stopped working".into());
            end.1 = match run(plan, ctl, &tell, stopped) {
                Ok(()) => "stopped".into(),
                Err(e) => {
                    let why = format!("{e:?}");
                    tell.send(Err(e)).ok();
                    why
                }
            };
        };
        std::thread::Builder::new()
            .name("coop-host".into())
            .spawn(run)
            .map_err(|e| HostError::Other(e.to_string()))?;
        let gone = || HostError::Other("the server did not start".into());
        let (ready, world) = told.recv().map_err(|_| gone())??;
        Ok(Hosted {
            ready,
            world,
            folder,
            control,
            stop,
            ended,
            done,
        })
    }

    /// Where the host's own game connects. (Of this computer and this session: never to be saved.)
    pub fn own_url(&self) -> String {
        format!("ws://{}", self.ready.own)
    }

    /// What the host's own game says there, or it is not let in: any program on this computer can
    /// find the port. (Never to be saved, shown or logged.)
    pub fn own_way(&self) -> Binding {
        Binding {
            kind: Binding::OWN_GAME,
            bytes: self.ready.secret.to_vec(),
        }
    }

    /// The door for friends: for the tunnel only.
    pub fn guest_door(&self) -> SocketAddr {
        self.ready.guests
    }

    /// The code of the world. Players never see it.
    pub fn world(&self) -> &str {
        &self.world
    }

    /// Who may use the developer tools, as it was with this world the last time.
    pub fn dev_tools(&self) -> DevTools {
        self.ready.dev
    }

    /// From now on that is so, and the next time this world is opened.
    pub fn set_dev_tools(&mut self, who: DevTools) {
        self.ready.dev = who;
        let_use(&self.control, who);
        if let Some(dir) = &self.folder {
            // (Not kept: the next time it is as it was before.)
            write_file(dir, &self.world, who).ok();
        }
    }

    pub fn control(&self) -> &Control {
        &self.control
    }

    /// Why the server has ended, if it has: by itself, as nobody has told it to yet.
    pub fn ended(&self) -> Option<String> {
        let e = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        e.clone()
    }

    /// Tells it to stop: the guests hear a goodbye, and the world is written.
    pub fn stop(self) -> Stopping {
        self.stop.send(()).ok();
        Stopping { done: self.done }
    }
}

/// A server that has been told to stop.
pub struct Stopping {
    done: mpsc::Receiver<()>,
}

impl Stopping {
    /// Whether it has, by the end of this time at most. May be asked again.
    pub fn wait(&self, at_most: Duration) -> bool {
        self.done.recv_timeout(at_most) == Err(RecvTimeoutError::Disconnected)
    }
}

/// Says why the thread has ended, whatever ended it.
struct Ending(Arc<Mutex<Option<String>>>, String);

impl Drop for Ending {
    fn drop(&mut self) {
        let why = std::mem::take(&mut self.1);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
    }
}

/// Tells the server who may use the developer tools.
fn let_use(control: &Control, who: DevTools) {
    control.set_dev_tools(match who {
        DevTools::Off => coop_server::DevTools::Off,
        DevTools::Host => coop_server::DevTools::HostOnly,
        DevTools::Everyone => coop_server::DevTools::Everyone,
    });
}

/// Who may use the developer tools in the world of this folder, the next time it is opened.
pub fn dev_tools_in(dir: &Path) -> DevTools {
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let key = v["dev_tools"].as_str().and_then(DevTools::from_key);
    key.unwrap_or_default()
}

/// That is to be `who`. (The folder is made if it isn't there.)
pub fn set_dev_tools_in(dir: &Path, who: DevTools) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    write_file(dir, &world_code(dir)?, who)
}

fn write_file(dir: &Path, world: &str, dev: DevTools) -> std::io::Result<()> {
    let dev = match dev {
        DevTools::Off => String::new(),
        on => format!(",\n  \"dev_tools\": \"{}\"", on.key()),
    };
    let text = format!("{{\n  \"version\": 1,\n  \"world\": \"{world}\"{dev}\n}}\n");
    savefile::write_atomic(&dir.join(FILE), &text)
}

type Tell = mpsc::Sender<Result<(Ready, String), HostError>>;

fn run(
    plan: HostPlan,
    control: Control,
    tell: &Tell,
    stopped: oneshot::Receiver<()>,
) -> Result<(), HostError> {
    // (The folder is ours before anything in it is read.)
    let (store, world) = match &plan.folder {
        Some(dir) => {
            let store = Store::open(store::Config::new(dir))?;
            let world = world_code(dir).map_err(|e| HostError::CantWrite(e.to_string()))?;
            (Some(store), world)
        }
        None => (
            None,
            new_code().map_err(|e| HostError::Other(e.to_string()))?,
        ),
    };
    let dev = plan.folder.as_deref().map_or(DevTools::Off, dev_tools_in);
    let_use(&control, dev);
    let other = |e: std::io::Error| HostError::Other(e.to_string());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(other)?;
    let served = rt.block_on(async {
        let own = TcpListener::bind("127.0.0.1:0").await.map_err(other)?;
        let guests = TcpListener::bind("127.0.0.1:0").await.map_err(other)?;
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(|e| HostError::Other(e.to_string()))?;
        let ready = Ready {
            secret,
            own: own.local_addr().map_err(other)?,
            guests: guests.local_addr().map_err(other)?,
            dev,
        };
        let (way, who) = (plan.keeper.clone(), plan.keeper);
        let guests = Entrance {
            listener: guests,
            way: Arc::new(move || way.way()),
            who: Arc::new(move |from| Some(who.who(from))),
            guests: true,
            own: false,
            web: false,
        };
        // (Without a key nobody is the founder: nobody could prove to be.)
        let owner = plan.key.map(|k| k.for_world(&world).public().hash());
        let serving = Serving {
            entrances: vec![Entrance::own(own, secret), guests],
            limits: Default::default(),
            store,
            only: Some(OnlyWorld {
                code: world.clone(),
                owner: owner.unwrap_or_default(),
                host: plan.host,
            }),
            control,
            content: plan.content,
            hooks: Hooks::parse(plan.flags.iter().map(String::as_str)),
        };
        tell.send(Ok((ready, world))).ok();
        let stop = async {
            // (An error: whoever had us is gone. The same.)
            stopped.await.ok();
        };
        serve_entrances(serving, stop)
            .await
            .map_err(|e| HostError::Other(format!("{e:#}")))
    });
    rt.shutdown_timeout(RUNTIME);
    served
}

/// The code of the world in this folder, made now if there is none.
fn world_code(dir: &Path) -> std::io::Result<String> {
    let path = dir.join(FILE);
    let parse = |text: &str| {
        let v: serde_json::Value = serde_json::from_str(text)?;
        let code = v["world"].as_str().unwrap_or_default();
        if is_hosted_code(code) {
            Ok(code.to_owned())
        } else {
            Err(std::io::Error::other("no world in it"))
        }
    };
    let found = savefile::read_with_backup(&path, parse, |e: &std::io::Error| {
        e.kind() == std::io::ErrorKind::PermissionDenied
    });
    match found {
        Ok((code, false)) => return Ok(code),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Err(e),
        _ => {}
    }
    // The file is lost, but the world may be there: another code would hide it, with all that
    // friends have in its chest.
    let code = match (found, the_world_in(dir)) {
        (Ok((code, _)), _) | (Err(_), Some(code)) => code,
        (Err(_), None) => new_code()?,
    };
    write_file(dir, &code, DevTools::Off)?;
    Ok(code)
}

/// The hosted world whose files are in this folder, if it is one alone.
fn the_world_in(dir: &Path) -> Option<String> {
    let all = std::fs::read_dir(dir.join("worlds")).ok()?;
    let mut codes = all.flatten().filter_map(|e| {
        let code = e.file_name().to_str()?.strip_prefix("w-")?.to_owned();
        is_hosted_code(&code).then_some(code)
    });
    let code = codes.next()?;
    codes.next().is_none().then_some(code)
}

/// A code nobody can guess: friends would see the same key of a player in two worlds of one name.
fn new_code() -> std::io::Result<String> {
    const LETTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut code = String::from("h-");
    while code.len() < 2 + HOSTED_RANDOM {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(std::io::Error::other)?;
        // (252 = 7 * 36: the last few would make some letters more likely.)
        let left = 2 + HOSTED_RANDOM - code.len();
        let usable = b.iter().filter(|b| **b < 252).take(left);
        code.extend(usable.map(|b| char::from(LETTERS[usize::from(*b) % 36])));
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    struct Dir(PathBuf);

    impl Dir {
        fn new(tag: &str) -> Self {
            let name = format!("coop-hosted-{tag}-{}", std::process::id());
            let d = std::env::temp_dir().join(name);
            std::fs::remove_dir_all(&d).ok();
            Self(d)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn plan(folder: Option<PathBuf>) -> HostPlan {
        HostPlan {
            folder,
            host: "Ada".into(),
            key: Some(PlayerKey([1; 32])),
            seats: 7,
            keeper: Doorkeeper::default(),
            flags: Vec::new(),
            content: None,
        }
    }

    #[test]
    fn a_world_remembers_who_may_use_the_developer_tools() {
        let dir = std::env::temp_dir().join(format!("coop-dev-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(dev_tools_in(&dir), DevTools::Off, "no world yet");
        set_dev_tools_in(&dir, DevTools::Host).unwrap();
        let code = world_code(&dir).unwrap();
        assert_eq!(dev_tools_in(&dir), DevTools::Host);
        let mut hosted = Hosted::start(plan(Some(dir.clone()))).unwrap();
        assert_eq!(
            (hosted.dev_tools(), hosted.world()),
            (DevTools::Host, &*code)
        );
        hosted.set_dev_tools(DevTools::Everyone);
        assert!(hosted.stop().wait(Duration::from_secs(10)));
        assert_eq!(dev_tools_in(&dir), DevTools::Everyone);
        assert_eq!(world_code(&dir).unwrap(), code, "the same world");
        set_dev_tools_in(&dir, DevTools::Off).unwrap();
        assert_eq!(dev_tools_in(&dir), DevTools::Off);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn codes_are_random_and_look_like_hosted_ones() {
        let (a, b) = (new_code().unwrap(), new_code().unwrap());
        assert!(is_hosted_code(&a) && is_hosted_code(&b) && a != b);
        assert_eq!(coop_protocol::normalize_world_code(&a), a);
    }

    #[test]
    fn the_same_folder_is_the_same_world() {
        let dir = Dir::new("same");
        let first = Hosted::start(plan(Some(dir.0.clone()))).unwrap();
        let world = first.world().to_owned();
        assert!(first.own_url().starts_with("ws://127.0.0.1:"));
        assert!(first.guest_door().ip().is_loopback());
        assert_eq!(first.ended(), None);
        // A second game of the same profile.
        let second = Hosted::start(plan(Some(dir.0.clone()))).err();
        assert_eq!(second, Some(HostError::InUse));
        let t = Instant::now();
        let stopping = first.stop();
        assert!(stopping.wait(Duration::from_secs(5)));
        assert!(stopping.wait(Duration::ZERO), "asked again");
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        let again = Hosted::start(plan(Some(dir.0.clone()))).unwrap();
        assert_eq!(again.world(), world);
    }

    #[test]
    fn every_start_has_a_secret_of_its_own() {
        let ways = [(); 2].map(|()| Hosted::start(plan(None)).unwrap().own_way());
        assert_ne!(ways[0], ways[1]);
        assert_eq!((ways[0].kind, ways[0].bytes.len()), (Binding::OWN_GAME, 32));
        // As a bot gets it.
        let said = own_way_to_env(&ways[0]).unwrap();
        assert_eq!(own_way_from_env(&said), Some(ways[0].clone()));
        assert_eq!(own_way_to_env(&Binding::none()), None);
        for bad in ["", "ab", &"é".repeat(32), &"g".repeat(64)] {
            assert_eq!(own_way_from_env(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_lost_file_does_not_lose_the_world() {
        let dir = Dir::new("lost");
        std::fs::create_dir_all(&dir.0).unwrap();
        let code = world_code(&dir.0).unwrap();
        assert_eq!(world_code(&dir.0).unwrap(), code);
        std::fs::create_dir_all(dir.0.join("worlds").join(format!("w-{code}"))).unwrap();
        std::fs::create_dir_all(dir.0.join("worlds/w-home")).unwrap();
        std::fs::write(dir.0.join(FILE), "").unwrap();
        assert_eq!(world_code(&dir.0).unwrap(), code);
        std::fs::remove_file(dir.0.join(FILE)).unwrap();
        std::fs::remove_file(savefile::backup_path(&dir.0.join(FILE))).ok();
        assert_eq!(world_code(&dir.0).unwrap(), code);
    }

    #[test]
    fn a_folder_that_takes_nothing_is_said_so() {
        let dir = Dir::new("file");
        std::fs::write(&dir.0, "in the way").unwrap();
        let e = Hosted::start(plan(Some(dir.0.clone()))).err().unwrap();
        assert!(matches!(e, HostError::CantWrite(_)), "{e:?}");
        assert!(e.text().starts_with("Your world can't be saved: "));
        std::fs::remove_file(&dir.0).unwrap();
        // Without keeping it, it works, with another world every time.
        let (a, b) = (Hosted::start(plan(None)), Hosted::start(plan(None)));
        assert_ne!(a.unwrap().world(), b.unwrap().world());
    }
}
