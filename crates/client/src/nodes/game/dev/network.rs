//! Network test: simulated latency, reconnect, local bots, a local server.
//!
//! Bots are this same game started again without a window, as child processes; each joins our
//! server and world as a player of its own. They keep their files in `user://devbots/`, apart
//! from ours, and go with the session: we stop them (only our own children) at `bots 0`, when
//! the session ends and on quitting. If this game dies without getting to that, their standard
//! input closes and they leave by themselves (`--dev-bot`, [`BotLife`]), as they do when the
//! server is gone or after [`bots::LIFETIME`].

use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use godot::classes::{Engine, Os, ProjectSettings};
use godot::prelude::*;

use super::debug::exported;
use super::{Command, Out, Tone, say};
use crate::logic::dev::bots::{
    self, KINDS, Launch, MAX_BOTS, Plan, bot_args, bot_name, server_args, server_places, shell,
};
use crate::logic::dev::netsim::{Conditions, MAX_LOSS, MAX_MS};
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Kind, Section, Spec};
use crate::logic::online::{DevTools, Trip};
use crate::net::{NetEvent, conditions, set_conditions};
use crate::nodes::game::{DEFAULT_SERVER, Game, Session};
use crate::nodes::now_secs;

pub(super) const COMMANDS: &[Command] = &[
    Command::game(
        Spec::new("netsim", Section::Network, "Simulates a bad connection on this client, both ways")
            .args(&[
                opt("latency", Kind::Text),
                opt("jitter", Kind::Int(0, MAX_MS as i64)),
                opt("loss", Kind::Int(0, MAX_LOSS as i64)),
            ])
            .harmless()
            .anywhere()
            .more("Latency and jitter in ms each way (a round trip takes twice that), loss in %; `netsim off` ends it. Lost events are sent again and hold up the rest, lost positions are skipped.")
            .examples(&["netsim 150", "netsim 150 30 5", "netsim off"]),
        netsim,
    ),
    Command::session(
        Spec::new("disconnect", Section::Network, "Drops the connection as if it broke; the game plays on offline")
            .harmless(),
        |g, s, _| {
            online(s, "disconnect")?;
            g.dev_drop_connection(s);
            say("connection dropped: playing offline (`reconnect` joins again)")
        },
    ),
    Command::game(
        Spec::new("reconnect", Section::Network, "Drops the connection as if it broke and joins the same world again")
            .harmless(),
        reconnect,
    ),
    Command::game(
        Spec::new("bots", Section::Network, "Sets how many local bots play along in your zone (0: none)")
            .args(&[req("n", Kind::Int(0, MAX_BOTS as i64)), opt("kind", Kind::Word(&KINDS))])
            .harmless()
            .more("Each is another copy of the game without a window. fight: attacks and casts; pilot: plays like a person; monkey: random keys; wander: runs about. They need a server: solo, this prints how to start one.")
            .examples(&["bots 2", "bots 3 pilot", "bots 0"]),
        bots_cmd,
    ),
    Command::game(
        Spec::new("serve", Section::Network, "Starts a server on this computer and joins it, if the server program is there")
            .args(&[opt("port", Kind::Int(1024, 65535))])
            .harmless(),
        serve,
    ),
    Command::game(
        Spec::new("online", Section::Network, "Your world online for friends: how it stands, who is in, and what the hosting window can do")
            .args(&[opt("do", Kind::Word(ONLINE)), opt("arg", Kind::Text)])
            .harmless()
            .anywhere()
            .more("status; code: another one; remove NAME, ban NAME (and another code); close and open: for new guests; seats N; dev off|host|everyone: who may use the developer tools; retry; stop. It never prints the code.")
            .examples(&["online", "online remove Bryn", "online stop"]),
        online_cmd,
    ),
];

const ONLINE: &[&str] = &[
    "status", "code", "remove", "ban", "close", "open", "seats", "dev", "retry", "stop",
];

pub(super) fn view(g: &Game, v: &mut crate::logic::dev::menu::View) {
    let c = conditions();
    v.net = (c.latency_ms.into(), c.jitter_ms.into(), c.loss.into());
    v.bots = g.dev.net.bots.list.len() as u32;
}

/// A bot we started.
struct Bot {
    n: u32,
    child: Child,
}

/// Our child processes; stopped when dropped.
#[derive(Default)]
struct Bots {
    list: Vec<Bot>,
    kind: String,
    /// Their user data and logs.
    dir: PathBuf,
}

impl Bots {
    fn stop(&mut self, keep: usize) {
        while self.list.len() > keep {
            if let Some(b) = self.list.pop() {
                end(b.child);
            }
        }
        if self.list.is_empty() && !self.dir.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.dir);
            self.dir = PathBuf::new();
        }
    }

    /// A folder for this process' bots; what crashed games left behind goes.
    fn prepare_dir(&mut self) {
        if !self.dir.as_os_str().is_empty() {
            return;
        }
        let all = PathBuf::from(
            ProjectSettings::singleton()
                .globalize_path("user://devbots")
                .to_string(),
        );
        for old in std::fs::read_dir(&all).into_iter().flatten().flatten() {
            let age = old.metadata().and_then(|m| m.modified()).ok();
            if age
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|a| a.as_secs_f32() > bots::LIFETIME + 600.0)
            {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        self.dir = all.join(std::process::id().to_string());
    }
}

impl Drop for Bots {
    fn drop(&mut self) {
        self.stop(0);
    }
}

fn end(mut c: Child) {
    let _ = c.kill();
    let _ = c.wait();
}

#[derive(Default)]
struct Server(Option<(Child, u16)>);

impl Drop for Server {
    fn drop(&mut self) {
        if let Some((c, _)) = self.0.take() {
            end(c);
        }
    }
}

/// Set in a bot (`--dev-bot`): what makes it leave.
struct BotLife {
    t: f32,
    /// Seconds without a connection.
    alone: f32,
}

#[derive(Default)]
pub(in crate::nodes::game) struct DevNet {
    bots: Bots,
    server: Server,
    check_t: f32,
    /// Looked for `--dev-bot`?
    asked: bool,
    life: Option<BotLife>,
}

impl DevNet {
    /// Every bot we started is a player in our zone.
    pub(super) fn bots_here(&self, s: &Session) -> bool {
        self.bots.list.iter().all(|b| {
            let name = bot_name(b.n);
            s.remotes.values().any(|r| {
                let r = r.bind();
                r.player_name == name && r.has_state()
            })
        })
    }
}

/// The game that started this bot is gone (its end of our standard input closed).
static ORPHAN: AtomicBool = AtomicBool::new(false);

fn online(s: &Session, what: &str) -> Result<(), String> {
    if s.net.is_some() {
        return Ok(());
    }
    Err(if s.online.target.is_some() {
        format!("{what}: the connection is already gone (`reconnect` joins again)")
    } else {
        format!("{what}: you play solo, there is no connection")
    })
}

fn netsim(g: &mut Game, a: &Args) -> Out {
    let word = match a.get("latency") {
        Some(crate::logic::dev::registry::Val::Str(w)) => w.clone(),
        _ => {
            let c = conditions();
            return say(if c.off() {
                "netsim: off".into()
            } else {
                format!("netsim: {} each way", c.describe())
            });
        }
    };
    let latency = match word.trim_end_matches("ms") {
        "off" => 0,
        w => w
            .parse::<u32>()
            .ok()
            .filter(|v| *v <= MAX_MS)
            .ok_or_else(|| {
                format!("netsim: `{word}` is not a latency: expected 0 to {MAX_MS} (ms) or off")
            })?,
    };
    let n = |k: &str| a.int(k).unwrap_or(0) as u32;
    let c = Conditions::new(latency, n("jitter"), n("loss"));
    set_conditions(c);
    g.dev.cheats.net = c;
    say(if c.off() {
        "netsim: off".into()
    } else {
        format!("netsim: {} each way, until `netsim off`", c.describe())
    })
}

fn reconnect(g: &mut Game, _: &Args) -> Out {
    let Some(mut s) = g.session.take() else {
        return Err("reconnect: needs a running game".into());
    };
    let target = s.online.target.clone();
    if s.net.is_some() {
        g.dev_drop_connection(&mut s);
    }
    g.session = Some(s);
    let Some(target) = target else {
        return Err("reconnect: you play solo, there is no server to join again".into());
    };
    g.pause_reconnect();
    say(format!("joining {} again", target.log()))
}

fn online_cmd(g: &mut Game, a: &Args) -> Out {
    let what = a.str("do").unwrap_or("status").to_owned();
    let arg = a.str("arg").unwrap_or_default().to_owned();
    let Some(view) = g.online_view() else {
        let s = g.session.as_ref();
        let mut out = vec!["online: you host nothing".to_owned()];
        if let Some((route, ping)) = g.online_route() {
            out.push(format!(
                "friend: {}, {} ms",
                route.label(),
                ping.as_millis()
            ));
        }
        out.extend(s.and_then(Game::online_silence));
        out.extend(g.online_failed().map(|f| {
            format!(
                "last: {:?} (asks for a world: {}, can't keep: {})",
                f.trip, f.asks_world, f.cant_keep
            )
        }));
        return Ok(out);
    };
    let row = |name: &str| {
        let r = view.rows.iter().find(|r| r.name() == name).cloned();
        r.ok_or_else(|| format!("online: nobody here is called `{name}`"))
    };
    match what.as_str() {
        "code" => match g.online_new_code() {
            Ok(()) => say("online: another code is on its way"),
            Err(t) => Err(format!("online: {}", t.text(""))),
        },
        "remove" | "ban" => {
            let row = row(&arg)?;
            let done = g.online_remove(&row, what == "ban");
            say(done.map_or_else(String::new, |d| d.text(&arg, false)))
        }
        "close" | "open" => {
            g.online_set_open(what == "open");
            say(format!("online: {what} for new guests"))
        }
        "seats" => {
            let n = arg.parse().map_err(|_| "online: how many seats?")?;
            let in_play = g.session.as_ref().is_some_and(|s| s.my_id.is_some());
            if g.online_set_seats(n, in_play) {
                say(format!("online: {n} seats"))
            } else {
                Err("online: not while somebody is in".into())
            }
        }
        "dev" => {
            let who = DevTools::from_key(&arg).ok_or("online: dev off, host or everyone?")?;
            g.online_let_dev(who);
            say(format!("online: developer tools: {}", who.label()))
        }
        "retry" => {
            g.online_retry();
            say("online: trying again")
        }
        "stop" => {
            g.online_stop();
            say("online: your world is closed")
        }
        _ => {
            let mut out = vec![format!(
                "online: {} code: {}, {} seats, kept: {}, developer tools: {}",
                view.line.text(view.open),
                if view.code.is_some() { "there" } else { "none" },
                view.seats,
                view.kept,
                view.dev.label()
            )];
            for r in &view.rows {
                let route = r.route.map_or("-", |r| r.label());
                out.push(format!("{}: {route}, {} ms", r.name(), r.ping.as_millis()));
            }
            Ok(out)
        }
    }
}

/// How to start this game once more.
fn launch() -> Launch {
    let project = PathBuf::from(
        ProjectSettings::singleton()
            .globalize_path("res://")
            .to_string(),
    );
    // (An exported game's data is in its pack: there is no such folder.)
    let project = (!exported() && project.join("project.godot").is_file()).then_some(project);
    Launch {
        exe: PathBuf::from(Os::singleton().get_executable_path().to_string()),
        project,
    }
}

fn solo_help(l: &Launch, plan: &Plan, n: u32) -> Vec<String> {
    let server = server_places(l).into_iter().find(|p| p.is_file());
    let mut out = vec!["bots join over a server, and you play solo.".to_owned()];
    match &server {
        Some(_) => {
            out.push("`serve` starts one here and joins it; then `bots` again. By hand:".into())
        }
        None => out
            .push("Start one, join it (Play -> Join a server), then `bots` again. By hand:".into()),
    }
    let exe = server.unwrap_or_else(|| PathBuf::from("coop-server"));
    out.push(format!(
        "server: {}",
        shell(&exe, &server_args(coop_protocol::DEFAULT_PORT))
    ));
    for i in 1..=n.max(1) {
        // (Started by hand it has no game to follow.)
        let args: Vec<String> = bot_args(l, plan, i, None)
            .into_iter()
            .filter(|a| a != "--dev-bot")
            .collect();
        out.push(format!("bot {i}: {}", shell(&l.exe, &args)));
    }
    out
}

fn bots_cmd(g: &mut Game, a: &Args) -> Out {
    let n = a.int("n").unwrap_or(0) as u32;
    let target = g.session.as_ref().and_then(|s| s.online.target.as_ref());
    let way = target.map(|t| g.online_url_for_bots(t));
    // (Into our own hosted world only with this.)
    let own_way = target
        .and_then(|t| g.online_way_in(t))
        .and_then(|(_, way)| crate::host::own_way_to_env(&way));
    let b = &mut g.dev.net.bots;
    if n == 0 {
        let had = b.list.len();
        b.stop(0);
        return say(format!("bots: {had} stopped, none left"));
    }
    let kind = a.str("kind").map_or_else(
        || {
            if b.list.is_empty() {
                KINDS[0].to_owned()
            } else {
                b.kind.clone()
            }
        },
        str::to_owned,
    );
    let Some(s) = &g.session else {
        return Err("bots: needs a running game".into());
    };
    let l = launch();
    let url = match way {
        None => DEFAULT_SERVER.to_owned(),
        Some(Some(url)) => url,
        Some(None) => {
            return Err("bots: not into a friend's world, nor into one that is gone".into());
        }
    };
    let plan = Plan {
        url,
        world: if s.online.target.is_some() {
            // (With its password: the bots need it too.)
            s.world_typed.clone()
        } else {
            // (Solo this is only printed.)
            crate::logic::world_page::code_of(&g.last_world).to_owned()
        },
        zone: s.zone.zone_id.clone(),
        kind: kind.clone(),
        level: g.character.combat_level(),
    };
    if s.net.is_none() {
        if s.online.target.is_some() {
            return Err("bots: the connection is gone, `reconnect` first".into());
        }
        return Ok(solo_help(&l, &plan, n));
    }
    if kind != b.kind {
        b.stop(0);
    }
    b.stop(n as usize);
    b.kind = kind;
    b.prepare_dir();
    let mut out = Vec::new();
    while b.list.len() < n as usize {
        let i = (1..=MAX_BOTS)
            .find(|i| b.list.iter().all(|x| x.n != *i))
            .unwrap_or(MAX_BOTS);
        let child = start_bot(&l, &plan, i, &b.dir, own_way.as_deref())
            .map_err(|e| format!("bots: could not start: {e}"))?;
        out.push(format!(
            "{} starts (process {}, {}) and joins in {}",
            bot_name(i),
            child.id(),
            b.kind,
            plan.zone
        ));
        b.list.push(Bot { n: i, child });
    }
    if out.is_empty() {
        out.push(format!("bots: {n}"));
    }
    Ok(out)
}

fn start_bot(
    l: &Launch,
    plan: &Plan,
    n: u32,
    dir: &Path,
    own_way: Option<&str>,
) -> std::io::Result<Child> {
    let home = dir.join(format!("bot{n}"));
    std::fs::create_dir_all(&home)?;
    let log = dir.join(format!("bot{n}.log"));
    let mut c = std::process::Command::new(&l.exe);
    c.args(bot_args(l, plan, n, Some(&log)))
        // Their own user folder (settings, account, saves): ours is never written by a bot.
        .env("XDG_DATA_HOME", &home)
        .env("APPDATA", &home)
        // Kept open: it closes with this process, whatever ends it.
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if cfg!(target_os = "macos") {
        c.env("HOME", &home);
    }
    if let Some(way) = own_way {
        c.env(crate::host::OWN_DOOR_ENV, way);
    }
    c.spawn()
}

fn answers(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &([127, 0, 0, 1], port).into(),
        std::time::Duration::from_millis(200),
    )
    .is_ok()
}

fn serve(g: &mut Game, a: &Args) -> Out {
    let port = a
        .int("port")
        .map_or(coop_protocol::DEFAULT_PORT, |p| p as u16);
    if g.session.as_ref().is_some_and(|s| s.net.is_some()) {
        return Err("serve: you are on a server already".into());
    }
    let url = format!("ws://127.0.0.1:{port}");
    let mut out = Vec::new();
    if answers(port) {
        out.push(format!("a server already runs on port {port}"));
    } else {
        let l = launch();
        let places = server_places(&l);
        let Some(exe) = places.iter().find(|p| p.is_file()) else {
            return Err(format!(
                "serve: no server program here (looked for {})",
                places
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        };
        let child = std::process::Command::new(exe)
            .args(server_args(port))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("serve: could not start {}: {e}", exe.display()))?;
        out.push(format!(
            "{} (process {}); it stops when you quit",
            shell(exe, &server_args(port)),
            child.id()
        ));
        g.dev.net.server = Server(Some((child, port)));
        // It opens its port within milliseconds; joining needs it open.
        let t0 = std::time::Instant::now();
        while !answers(port) {
            if t0.elapsed().as_secs_f32() > 3.0 {
                g.dev.net.server = Server::default();
                return Err(format!("serve: the server did not open port {port}"));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    out.push(format!("joining {url}"));
    // As the pause menu's Reconnect does: end this session (saved), start the next.
    g.close_pause();
    g.reconnect = Some(Trip::to_address(url, g.last_world.clone()));
    g.rpg.quit_requested = true;
    Ok(out)
}

impl Game {
    /// What the network thread's `Disconnected` does, on request.
    fn dev_drop_connection(&mut self, s: &mut Session) {
        let why = "connection closed by the developer tools".to_owned();
        self.handle_net(s, NetEvent::Disconnected(why), now_secs());
    }

    pub(super) fn dev_net_tick(&mut self, dt: f32) {
        if !self.dev.net.asked {
            self.dev.net.asked = true;
            self.dev_bot_install();
        }
        if self.dev.net.life.is_some() {
            self.dev_bot_tick(dt);
        }
        if self.dev.net.bots.list.is_empty() {
            return;
        }
        self.dev.net.check_t += dt;
        if self.dev.net.check_t < 1.0 {
            return;
        }
        self.dev.net.check_t = 0.0;
        let list = std::mem::take(&mut self.dev.net.bots.list);
        for mut b in list {
            match b.child.try_wait() {
                Ok(Some(status)) => {
                    let log = self.dev.net.bots.dir.join(format!("bot{}.log", b.n));
                    self.dev.print(
                        Tone::Output,
                        format!(
                            "{} left ({status}); its log: {}",
                            bot_name(b.n),
                            log.display()
                        ),
                    );
                }
                _ => self.dev.net.bots.list.push(b),
            }
        }
    }

    /// The tools were switched off: a clean connection, no bots.
    pub(super) fn dev_net_off(&mut self) {
        set_conditions(Conditions::default());
        self.dev.net.bots.stop(0);
    }

    pub(super) fn dev_net_ended(&mut self) {
        // The simulated connection outlives a session: the next one has it too.
        self.dev.cheats.net = conditions();
        if self.reconnect.is_none() {
            self.dev.net.bots.stop(0);
        }
    }

    /// `--dev-bot`: this process is somebody's bot.
    fn dev_bot_install(&mut self) {
        let args = Os::singleton().get_cmdline_user_args();
        if !args.as_slice().iter().any(|a| *a == "--dev-bot") {
            return;
        }
        // Without a window nothing else holds the frame rate back.
        Engine::singleton().set_max_fps(60);
        self.dev.net.life = Some(BotLife { t: 0.0, alone: 0.0 });
        let watch = std::thread::Builder::new()
            .name("dev-parent".into())
            .spawn(|| {
                use std::io::Read;
                let mut buf = [0u8; 64];
                while matches!(std::io::stdin().read(&mut buf), Ok(n) if n > 0) {}
                ORPHAN.store(true, Ordering::Relaxed);
            });
        godot_print!(
            "[dev-bot] on; leaves with the game that started it (watching: {})",
            watch.is_ok()
        );
    }

    fn dev_bot_tick(&mut self, dt: f32) {
        let connected = self.session.as_ref().is_some_and(|s| s.net.is_some());
        let Some(l) = &mut self.dev.net.life else {
            return;
        };
        l.t += dt;
        l.alone = if connected { 0.0 } else { l.alone + dt };
        let why = if ORPHAN.load(Ordering::Relaxed) {
            "the game that started it is gone"
        } else if l.alone > 5.0 {
            "no connection"
        } else if l.t > bots::LIFETIME {
            "its time is up"
        } else {
            return;
        };
        self.dev.net.life = None;
        godot_print!("[dev-bot] leaving: {why}");
        self.base().get_tree().quit();
    }
}
