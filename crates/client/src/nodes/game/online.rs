//! Hosting online and joining with a code, in the running game (docs/HOST_ONLINE.md): keeps our
//! server (`crate::host`) and the tunnels (`crate::tunnel`), and ends them in the right order. The
//! way into a world is `game/joining.rs`; what is said is `logic/online.rs`.
//!
//! For the screens:
//! - before a game: [`Game::online_address`] (are the two ways offered?), [`Game::online_host`],
//!   [`Game::online_join`], and [`Game::online_failed`] with the reason in `fe.join_error`;
//! - the host: [`Game::online_view`] for the hosting window, `online_new_code`, `online_remove`,
//!   `online_set_open`, `online_set_seats`, `online_let_dev`, `online_retry`, `online_stop`;
//! - in play: [`Game::online_again`] with `online_go_again` (pause menu), `online_silence`, and
//!   `s.online` (how we got here, whose world it is, why it is over).
//!
//! Join codes and the addresses of tunnels are never logged (`Session::toast` logs).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use coop_protocol::{Binding, RejectReason};
use godot::prelude::*;

use super::play_menu::Way;
use super::{Game, Session};
use crate::host::{self, HostError, HostPlan, Hosted};
use crate::hosting;
use crate::logic::online::{
    self, Address, Again, DevTools, Line, Link, Over, Removal, Route, Row, Rows, Target, Trip,
    Trouble, Typed,
};
use crate::logic::online_page as words;
use crate::logic::world_page;
use crate::net::Goodbye;
use crate::nodes::prefs;
use crate::tunnel::{self, Doorkeeper, PeerKey, Tunnels};

/// The one hosted world of a profile. (The number leaves room for more.)
const WORLD: &str = "1";
/// How often the list of guests is made anew.
const ROWS_SECS: f32 = 0.5;
/// How long `--join-code-file` waits for the file.
const CODE_FILE_SECS: u64 = 120;

/// All of it that outlives a session.
#[derive(Default)]
pub(super) struct Online {
    tunnels: Tunnels,
    /// The world we host.
    hosting: Option<Hosting>,
    /// Our server while it starts.
    opening: Option<Opening>,
    /// A thread that ends an earlier server; the next one waits for it.
    closing: Option<JoinHandle<()>>,
    /// The way to the friend's world we play in or are getting into.
    way: Option<tunnel::Joining>,
    /// The last connection, while it says goodbye.
    leaving: Option<Goodbye>,
    /// What the last way into a world failed at.
    failed: Option<Failed>,
    /// The player goes on to the server with this key, though the code led to another one before.
    agreed: Option<(Target, Vec<u8>)>,
    /// `--join-code-file`: since when we look for it.
    code_file: Option<(PathBuf, Instant)>,
}

/// The world we host.
struct Hosting {
    hosted: Hosted,
    keeper: Doorkeeper,
    /// Online: from the host's own welcome on. `Err`: it could not even be tried.
    line: Option<Result<tunnel::Hosting, Trouble>>,
    told: Line,
    /// The code the feed told last (to tell of a new one).
    told_code: Option<String>,
    /// Our internet address is hidden: the choice this game was begun with, also for going online
    /// once more.
    hide: bool,
    seats: usize,
    /// As many as this code is good for: the tunnels' own limit, set on going online.
    code_seats: usize,
    /// Whether anybody new may come in, also after going online once more.
    open: bool,
    /// Whether anything is kept.
    kept: bool,
    makes_rows: Rows<PeerKey>,
    rows: Vec<Row<PeerKey>>,
    rows_t: f32,
    /// Tunnels to be cut.
    kicks: Vec<(Instant, PeerKey)>,
}

type Opened = Result<(Hosted, Doorkeeper), HostError>;

struct Opening {
    result: mpsc::Receiver<Opened>,
    thread: JoinHandle<()>,
    hide: bool,
    seats: usize,
    kept: bool,
}

/// How a session got to its server, and how that ended.
#[derive(Default)]
pub(super) struct Here {
    /// `None`: solo.
    pub target: Option<Target>,
    /// Whose world it is, if they told.
    pub host: String,
    /// Its code came from the server ([`Trip::told`]).
    pub told: bool,
    /// Our internet address is kept from the other side ([`Trip::hide`]).
    pub hide: bool,
    /// Why we are not in it any more, once it is known.
    pub over: Option<Over>,
    /// We have been in with this connection (else it is a Reconnect that has not got there).
    been_in: bool,
    /// The connection is gone since then, and the tunnel may still say why.
    gone: Option<Instant>,
}

impl Here {
    /// The way there has closed while we set out.
    pub(super) fn lost_now(&mut self) {
        self.gone = Some(Instant::now());
    }

    /// Whether it is hosted from inside a game, ours or a friend's. (A server for many can have a
    /// join code too, and a world that was hosted once.)
    pub(super) fn hosted(&self) -> bool {
        match &self.target {
            Some(Target::Own) => true,
            Some(Target::Code(_)) => self.told,
            Some(Target::Address(_)) | None => false,
        }
    }

    /// The world's name for the player.
    pub(super) fn world_name(&self, code: &str) -> String {
        match &self.target {
            Some(t) => t.world_name(code, &self.host),
            None => code.to_owned(),
        }
    }
}

/// What a failed try leaves for the screen it goes back to.
#[derive(Clone)]
pub(super) struct Failed {
    pub trip: Trip,
    /// The server has many worlds: one has to be named.
    pub asks_world: bool,
    /// The folder takes no files: `online_host(false)` hosts without keeping the world.
    pub cant_keep: bool,
    /// The world's password was missing or wrong.
    pub password: bool,
    /// The code leads to a server with this key, and led to another one before: joining once more
    /// from here means that the player is fine with it.
    pub new_key: Option<Vec<u8>>,
    /// The world is this dark, and the player has been told so: joining once more from here means that
    /// they go in all the same.
    pub dark: Option<u8>,
}

impl Failed {
    pub(super) fn at(trip: Trip) -> Self {
        Self {
            trip,
            asks_world: false,
            cant_keep: false,
            password: false,
            new_key: None,
            dark: None,
        }
    }

    /// A server has said no. (With a code, the password goes where the world is named.)
    pub(super) fn refused(trip: Trip, password: bool) -> Self {
        Self {
            asks_world: password && matches!(trip.target, Target::Code(_)),
            password,
            ..Self::at(trip)
        }
    }
}

/// What the hosting window shows.
pub(super) struct HostView {
    pub line: Line,
    /// `None` while there is none that lets anybody in.
    pub code: Option<String>,
    /// New guests may come in.
    pub open: bool,
    pub rows: Vec<Row<PeerKey>>,
    pub seats: usize,
    /// More than this need another code.
    pub code_seats: usize,
    /// The world is kept for another day.
    pub kept: bool,
    /// Who may use the developer tools.
    pub dev: DevTools,
}

// ---- Before a game ----

impl Game {
    /// Where codes come from. The two ways are offered if `.offered()`.
    pub(super) fn online_address(&self) -> Address {
        let env = std::env::var(online::ENV).ok();
        let setting = prefs::get().online.server;
        online::server_address(env.as_deref(), &setting, online::BUILT_IN)
    }

    /// Hosts our world and goes into it; online it goes from there. `keep: false`: without
    /// keeping it, when [`Failed::cant_keep`] said that it can't be.
    pub(super) fn online_host(&mut self, keep: bool) {
        if self.session.is_some() {
            return;
        }
        self.begin_host(keep, prefs::get().online.hide_hosting);
    }

    /// Joins with a code, as typed. `world`: which one (`code#password`), when a server with many
    /// has asked for it, else empty. `Err`: what is wrong with the code, without asking anybody.
    pub(super) fn online_join(&mut self, typed: &str, world: &str) -> Result<(), String> {
        match online::read_code(typed) {
            Typed::Code(code) => {
                // (As the box on the page shows it: a host who hid everybody's address is taken at
                // their word.)
                let hide = prefs::get().online.hide_joining || self.online_known_to_hide(&code);
                self.begin_join(Trip::by_code(code, world, hide));
                Ok(())
            }
            Typed::Address(_) => Err("That is a server address.".into()),
            Typed::Nothing(why) => Err(why.into()),
        }
    }

    /// What the last try to get into a world failed at (its reason is `fe.join_error`).
    pub(super) fn online_failed(&self) -> Option<&Failed> {
        self.online.failed.as_ref()
    }

    pub(super) fn online_note_failed(&mut self, failed: Option<Failed>) {
        self.online.failed = failed;
    }

    /// `--host-online`, `--join-code`, `--join-code-file`: whether one of them took over.
    pub(super) fn online_launch(&mut self) -> bool {
        if self.opts.host_online {
            self.online_host(true);
        } else if let Some(code) = self.opts.join_code.clone() {
            self.online_launch_join(&code);
        } else if let Some(file) = self.opts.join_code_file.clone() {
            self.online.code_file = Some((file.into(), Instant::now()));
            self.show_menu();
        } else {
            return false;
        }
        true
    }

    fn online_launch_join(&mut self, code: &str) {
        let world = self.opts.world.clone().unwrap_or_default();
        if let Err(why) = self.online_join(code, &world) {
            self.fe.way = Way::Code;
            self.fe.code = code.trim().to_owned();
            self.join_failed(why, None);
        }
    }

    fn online_look_for_code(&mut self) {
        let Some((file, since)) = &self.online.code_file else {
            return;
        };
        let code = std::fs::read_to_string(file).unwrap_or_default();
        if !code.trim().is_empty() {
            self.online.code_file = None;
            self.online_launch_join(&code);
        } else if since.elapsed().as_secs() > CODE_FILE_SECS {
            self.online.code_file = None;
            self.join_failed(
                "There is no code in the file of --join-code-file".into(),
                None,
            );
        }
    }
}

// ---- Our server and the ways out ----

impl Game {
    /// Starts our server on a thread of its own ([`Self::online_opened`] says when it runs).
    pub(super) fn online_open(&mut self, keep: bool, hide: bool) -> Result<(), Trouble> {
        // (First of all: it says if online play is not set up, and from then on our library stays
        // loaded until the program ends, whatever still runs in it.)
        let address = self.online_address();
        self.online.tunnels.prepare(address.get()?)?;
        self.online_close();
        let folder = keep.then(|| self.online_folder());
        if let Some((dir, who)) = folder.as_ref().zip(self.opts.host_dev) {
            host::set_dev_tools_in(dir, who).ok();
        }
        let seats = usize::from(prefs::get().online.seats);
        let keeper = Doorkeeper::default();
        let plan = HostPlan {
            folder,
            host: self.character.name.clone(),
            key: self.player_key(),
            seats,
            keeper: keeper.clone(),
            flags: crate::nodes::args(),
            content: Some(super::local::zone_content()),
        };
        if plan.key.is_none() {
            // (Our own door asks for one, and nobody would be the founder.)
            return Err(Trouble::Here("no player key".into()));
        }
        let before = self.online.closing.take();
        let (tell, result) = mpsc::channel();
        let run = move || {
            // (The one before has the same folder.)
            if let Some(t) = before {
                t.join().ok();
            }
            let hosted = Hosted::start(plan).map(|h| (h, keeper));
            if let Err(mpsc::SendError(Ok((hosted, _)))) = tell.send(hosted) {
                // Cancelled meanwhile.
                hosted.stop().wait(Duration::from_secs(60));
            }
        };
        let thread = std::thread::Builder::new()
            .name("coop-host-open".into())
            .spawn(run)
            .map_err(|e| Trouble::Here(e.to_string()))?;
        self.online.opening = Some(Opening {
            result,
            thread,
            hide,
            seats,
            kept: keep,
        });
        Ok(())
    }

    /// Whether the server that was being opened runs. `None`: not yet.
    pub(super) fn online_opened(&mut self) -> Option<Result<(), HostError>> {
        let o = self.online.opening.as_ref()?;
        let opened = match o.result.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err(HostError::Other("the server did not start".into()))
            }
        };
        let o = self.online.opening.take()?;
        Some(opened.map(|(hosted, keeper)| {
            godot_print!("[online] our server runs (kept: {})", o.kept);
            self.online.hosting = Some(Hosting {
                hosted,
                keeper,
                line: None,
                told: Line::Starting,
                told_code: None,
                hide: o.hide,
                seats: o.seats,
                code_seats: o.seats,
                open: true,
                kept: o.kept,
                makes_rows: Rows::default(),
                rows: Vec::new(),
                rows_t: 0.0,
                kicks: Vec::new(),
            });
        }))
    }

    /// Stops our server, if there is one, on a thread that nobody waits for but the next one and
    /// quitting: the guests get its goodbye and the world is written, then the tunnels go.
    pub(super) fn online_close(&mut self) {
        if let Some(o) = self.online.opening.take() {
            // (Its thread sees that nobody wants the server any more.)
            drop(o.result);
            self.online.closing = Some(o.thread);
        }
        let Some(h) = self.online.hosting.take() else {
            return;
        };
        godot_print!("[online] our server stops");
        let leaving = self.online.leaving.take();
        self.online.closing = hosting::close(leaving, h.hosted, h.line.and_then(Result::ok));
    }

    /// Asks for the way to a friend's game.
    pub(super) fn online_seek(&mut self, code: &str, hide: bool) -> Result<(), Trouble> {
        let address = self.online_address();
        godot_print!("[online] our address is hidden from the host: {hide}");
        // (The old way first: dropped, it is closed.)
        self.online.way = None;
        let way = self.online.tunnels.join(address.get()?, code, hide)?;
        self.online.way = Some(way);
        Ok(())
    }

    /// Whether the host of the world we are getting into hides everybody's address, once known.
    pub(super) fn online_host_hides(&self) -> Option<bool> {
        self.online.way.as_ref()?.host_hides()
    }

    /// Whether the last try with this code has heard so.
    pub(super) fn online_known_to_hide(&self, code: &str) -> bool {
        self.fe.code_hides.as_deref() == Some(code)
    }

    /// How it goes with that way.
    pub(super) fn online_link(&self) -> Option<Link> {
        self.online.way.as_ref().map(tunnel::Joining::link)
    }

    /// Where to connect to for `target`, and what to sign there. `None`: that way is not open, or
    /// the host has proven nothing: then nothing is said to anybody.
    pub(super) fn online_way_in(&self, target: &Target) -> Option<(String, Binding)> {
        match target {
            Target::Address(url) => Some((url.clone(), self.online_bot_way(url))),
            Target::Own => {
                let h = self.online.hosting.as_ref()?;
                let up = h.hosted.ended().is_none();
                up.then(|| (h.hosted.own_url(), h.hosted.own_way()))
            }
            Target::Code(_) => self.online.way.as_ref()?.way_in(),
        }
    }

    /// What to sign at `url`: only a bot (`bots`) in a world hosted by the game that started it has
    /// anything to say there.
    fn online_bot_way(&self, url: &str) -> Binding {
        let started_for_it = self.opts.connect.as_deref() == Some(url);
        let said = std::env::var(host::OWN_DOOR_ENV).ok();
        said.filter(|_| started_for_it)
            .and_then(|s| host::own_way_from_env(&s))
            .unwrap_or_default()
    }

    /// The key at the end of the tunnel for `trip`, if its code led to a server with another one
    /// before and the player has not agreed to that.
    pub(super) fn online_led_elsewhere(&self, trip: &Trip) -> Option<Vec<u8>> {
        let Target::Code(code) = &trip.target else {
            return None;
        };
        let key = self.online.way.as_ref()?.way_in()?.1.bytes;
        let agreed = matches!(&self.online.agreed, Some((t, k)) if *t == trip.target && *k == key);
        let known = &prefs::get().online.servers;
        (!agreed && online::leads_elsewhere(known, code, &key)).then_some(key)
    }

    /// The player sets out once more from a page that has just said so ([`Failed::new_key`]). It
    /// holds until they leave that page for good: the server may ask for a world or a password next.
    pub(super) fn online_note_agreed(&mut self) {
        self.dusk_agreed = self.online.failed.as_ref().and_then(|f| f.dark);
        let before = self.online.agreed.take();
        self.online.agreed = self.online.failed.as_ref().and_then(|f| match &f.new_key {
            Some(key) => Some((f.trip.target.clone(), key.clone())),
            None => before.filter(|(t, _)| *t == f.trip.target),
        });
    }

    /// The code of the world we host.
    pub(super) fn online_own_world(&self) -> Option<String> {
        let h = self.online.hosting.as_ref()?;
        Some(h.hosted.world().to_owned())
    }

    /// Nobody plays in a world by code any more, ours or a friend's: before the menu, and when a
    /// way in is given up.
    pub(super) fn online_leave(&mut self) {
        self.online_close();
        self.online.way = None;
    }

    /// A session's connection has been let go of; who ends our server next waits for its goodbye.
    pub(super) fn online_let_go(&mut self, net: Option<crate::net::NetClient>) {
        self.online.leaving = net.map(crate::net::NetClient::goodbye);
    }

    /// The program ends (everything is saved): says goodbye everywhere, for a few seconds at most.
    pub(super) fn online_quit(&mut self) {
        let net = self.session.as_mut().and_then(|s| s.net.take());
        if net.is_some() {
            self.online_let_go(net);
        }
        // (Our own server takes `leaving` with it, if there is one.)
        self.online_close();
        let o = &mut self.online;
        let (leaving, closing, way) = (o.leaving.take(), o.closing.take(), o.way.take());
        hosting::quit(leaving, closing, way, &mut o.tunnels);
    }
}

// ---- In play ----

impl Game {
    /// What a session that sets out for `trip` knows of its world, and the world as it is typed:
    /// with its real code, once that has been told, so that a Reconnect names it.
    pub(super) fn online_here(
        &self,
        trip: Option<&Trip>,
        made: Option<&super::joining::Welcomed>,
    ) -> (Here, String) {
        let Some(trip) = trip else {
            return Default::default();
        };
        let told = match (&trip.target, made) {
            (Target::Address(_), _) => None,
            (_, Some(m)) => Some(m.world.clone()),
            (Target::Own, None) => self.online_own_world(),
            (Target::Code(_), None) => None,
        };
        let world = match told {
            None => trip.world.clone(),
            Some(code) => match world_page::password_for(&trip.world, &code) {
                None => code,
                Some(p) => format!("{code}#{p}"),
            },
        };
        let here = Here {
            target: Some(trip.target.clone()),
            host: made.map(|m| m.host.clone()).unwrap_or_default(),
            told: made.map_or(trip.told, |m| m.only),
            hide: trip.hide,
            ..Default::default()
        };
        (here, world)
    }

    /// Once more to a world whose session has just ended: at once if the way there still stands,
    /// else from the start.
    pub(super) fn travel_again(&mut self, trip: Trip) {
        match &trip.target {
            Target::Own => self.online.way = None,
            Target::Code(_) => self.online_close(),
            Target::Address(_) => self.online_leave(),
        }
        if self.online_way_in(&trip.target).is_some() {
            self.start_session(Some(trip));
        } else {
            self.begin_join(trip);
        }
    }

    /// The server has let us in.
    pub(super) fn online_on_welcome(&mut self, s: &mut Session) {
        s.online.over = None;
        s.online.gone = None;
        if !s.online.been_in
            && matches!(s.online.target, Some(Target::Code(_)))
            && self.online_host_hides() == Some(true)
        {
            // (The wait, where the box said so, may have been over in a blink.)
            s.toast(words::HOST_HIDES);
        }
        s.online.been_in = true;
        if let Some(Target::Code(code)) = &s.online.target
            && !s.online.told
            && let Some((_, way)) = self.online.way.as_ref().and_then(tunnel::Joining::way_in)
        {
            let mut servers = prefs::get().online.servers;
            if online::note_server(&mut servers, code, &way.bytes) {
                prefs::update(|p| p.online.servers = servers);
            }
        }
        if s.online.target == Some(Target::Own) {
            // The world is made and we are its founder: now friends may come.
            self.online_go_online();
        }
    }

    /// Puts our world online, unless it is.
    fn online_go_online(&mut self) {
        let address = self.online_address();
        let Some(h) = &mut self.online.hosting else {
            return;
        };
        if matches!(h.line, Some(Ok(_))) {
            return;
        }
        let door = h.hosted.guest_door();
        let tunnels = &mut self.online.tunnels;
        let line = address
            .get()
            .map(str::to_owned)
            .and_then(|a| tunnels.host(&a, door, h.seats, h.hide, &h.keeper));
        if let (false, Ok(l)) = (h.open, &line) {
            l.set_open(false);
        }
        h.code_seats = h.seats;
        godot_print!("[online] going online (our address is hidden: {})", h.hide);
        h.told = Line::Starting;
        h.told_code = None;
        h.line = Some(line);
    }

    /// Every frame, also without a session.
    pub(super) fn online_tick(&mut self, dt: f32) {
        self.online_look_for_code();
        let mut news = None;
        let mut stopped = None;
        if let Some(h) = &mut self.online.hosting {
            news = h.tick(dt, self.opts.host_code_file.as_deref().map(Path::new));
            stopped = h.hosted.ended();
        }
        if let Some(why) = stopped {
            // By itself: nobody told it to.
            godot_warn!("[online] our server has ended: {why}");
            self.online_close();
        }
        let Some(mut s) = self.session.take() else {
            return;
        };
        if let Some((line, code)) = news {
            let text = |code: &str| line.news(Some(code)).unwrap_or_default();
            let hidden = text(online::HIDDEN_CODE);
            let shown = match prefs::get().online.hide_code {
                true => hidden.clone(),
                false => text(&code),
            };
            s.rpg.hud.private_message(&shown, &hidden);
        }
        self.online_verdict(&mut s);
        self.session = Some(s);
    }

    /// The connection is gone, and with it the world. (By address it is said at once.)
    pub(super) fn online_on_lost(&mut self, s: &mut Session, removed: bool) {
        s.online.gone = Some(Instant::now());
        if removed {
            s.online.over = Some(Over::Removed);
        }
        self.online_verdict(s);
    }

    /// Says why the world is gone as soon as that is known.
    fn online_verdict(&mut self, s: &mut Session) {
        let Some(gone) = s.online.gone else { return };
        let removed = s.online.over == Some(Over::Removed);
        let over = match &s.online.target {
            Some(Target::Own) if self.online.hosting.is_none() => Some(Over::OwnStopped),
            Some(Target::Own) => {
                online::verdict(removed, None, gone.elapsed()).map(Over::of_our_own)
            }
            Some(Target::Code(_)) => {
                online::verdict(removed, self.online_link().as_ref(), gone.elapsed())
            }
            _ => None,
        };
        let Some(mut over) = over else { return };
        if !removed && !s.online.been_in {
            over = over.on_the_way();
        }
        s.online.gone = None;
        godot_print!("[online] over: {over:?}");
        let mut text = over.text(&s.online.host);
        if let Some(a) = over.again() {
            let menu = prefs::key_label("menu");
            text.push_str(&format!(" {menu} -> {}", a.label()));
        } else {
            // (They need not look at our computer any longer.)
            self.online.way = None;
        }
        s.toast(text);
        s.online.over = Some(over);
    }

    /// What the pause menu offers to somebody whose server is gone.
    pub(super) fn online_again(s: &Session) -> Option<Again> {
        if s.net.is_some() {
            return None;
        }
        match s.online.target.as_ref()? {
            Target::Address(_) => Some(Again::Reconnect),
            Target::Own | Target::Code(_) => s.online.over.as_ref()?.again(),
        }
    }

    /// "No answer from Ada's computer...", while that is so.
    pub(super) fn online_silence(s: &Session) -> Option<String> {
        s.my_id?;
        online::silence(&s.online.host, s.net.as_ref()?.unheard()?)
    }

    /// How the packets travel to the friend whose world we are in.
    pub(super) fn online_route(&self) -> Option<(Route, Duration)> {
        match self.online_link()? {
            Link::Up { route, ping } => Some((route, ping)),
            _ => None,
        }
    }

    /// Where a program on this computer reaches the session's server (developer tools).
    pub(super) fn online_url_for_bots(&self, target: &Target) -> Option<String> {
        match target {
            // (A friend's world is none of our testing grounds.)
            Target::Code(_) => None,
            t => self.online_way_in(t).map(|(url, _)| url),
        }
    }
}

// ---- The host ----

impl Hosting {
    fn up(&self) -> Option<&tunnel::Hosting> {
        self.line.as_ref()?.as_ref().ok()
    }

    fn state(&self) -> Line {
        match &self.line {
            None => Line::Starting,
            Some(Ok(l)) => l.line(),
            Some(Err(t)) => Line::Failed(t.clone()),
        }
    }

    /// What the feed has to tell now, and the code it may need (never to be logged).
    fn tick(&mut self, dt: f32, code_file: Option<&Path>) -> Option<(Line, String)> {
        let now = Instant::now();
        let mut kicks = std::mem::take(&mut self.kicks);
        hosting::cut_due(self.up(), &mut kicks);
        self.kicks = kicks;
        self.rows_t -= dt;
        if self.rows_t <= 0.0 {
            self.rows_t = ROWS_SECS;
            self.make_rows(now);
        }
        let state = self.state();
        // (That the online server can't hide everybody is news also after other trouble.)
        let kind = |l: &Line| {
            let cant_hide = *l == Line::Retrying(Trouble::CantHide);
            (std::mem::discriminant(l), cant_hide)
        };
        let same = kind(&state) == kind(&self.told);
        let code = self.up().and_then(tunnel::Hosting::code);
        let new_code = state == Line::Online && code != self.told_code;
        if same && !new_code {
            return None;
        }
        // (Trouble has nothing in it that nobody may see.)
        godot_print!("[online] {state:?}");
        self.told = state;
        if new_code {
            self.told_code = code;
            if let (Some(file), Some(code)) = (code_file, &self.told_code) {
                // (Whole or not at all: the other game looks every frame.)
                if let Err(e) = crate::logic::savefile::write_atomic(file, code) {
                    godot_warn!("[online] --host-code-file: {e}");
                }
            }
        }
        self.told.news(Some(""))?;
        let code = self.told_code.clone().unwrap_or_default();
        Some((self.told.clone(), code))
    }

    fn make_rows(&mut self, now: Instant) {
        let guests = self.hosted.control().guests();
        let players: Vec<_> = guests
            .into_iter()
            .map(|g| (g.id, g.name, self.keeper.tunnel(g.from)))
            .collect();
        let peers = self.up().map(tunnel::Hosting::peers).unwrap_or_default();
        self.rows = self.makes_rows.update(&players, &peers, now);
    }
}

impl Game {
    /// For the hosting window; `None`: we don't host.
    pub(super) fn online_view(&self) -> Option<HostView> {
        let h = self.online.hosting.as_ref()?;
        Some(HostView {
            line: h.state(),
            code: h.up().and_then(tunnel::Hosting::code),
            open: h.open,
            rows: h.rows.clone(),
            seats: h.seats,
            code_seats: h.code_seats,
            kept: h.kept,
            dev: h.hosted.dev_tools(),
        })
    }

    /// Asks for another code: from now on the old one lets nobody in, and who is in plays on.
    pub(super) fn online_new_code(&mut self) -> Result<(), Trouble> {
        let h = self.online.hosting.as_mut().ok_or(Trouble::HostGone)?;
        let cut = hosting::new_code(h.hosted.control(), h.up(), &h.keeper);
        godot_print!("[online] new code: {:?}", cut.as_ref().map(Vec::len));
        h.rows_t = 0.0;
        cut.map(|_| ())
    }

    /// Removes who is behind a row of the window; with `new_code` they can't come back either.
    /// Our server tells them, then their tunnel is cut.
    pub(super) fn online_remove(&mut self, row: &Row<PeerKey>, new_code: bool) -> Option<Removal> {
        let h = self.online.hosting.as_mut()?;
        let control = h.hosted.control().clone();
        let done = hosting::remove(&control, h.up(), &h.keeper, row, new_code);
        if let Some(t) = &done.no_code {
            godot_print!("[online] no new code: {t:?}");
        }
        godot_print!(
            "[online] removed {:?}: {:?}, {} tunnels to cut",
            row.players.iter().map(|p| p.0).collect::<Vec<_>>(),
            done.how,
            done.cuts.len()
        );
        h.kicks.extend(done.cuts);
        h.rows_t = 0.0;
        Some(done.how)
    }

    /// Whether anybody new gets in. (While it is closed, who loses the connection can't come back.)
    pub(super) fn online_set_open(&mut self, open: bool) {
        if let Some(h) = &mut self.online.hosting {
            h.open = open;
            if let Some(l) = h.up() {
                l.set_open(open);
            }
        }
    }

    /// Friends at once, for this world and the next ones. Not while somebody is in (`false`).
    /// `in_play`: we are in our world.
    pub(super) fn online_set_seats(&mut self, seats: u8, in_play: bool) -> bool {
        let seats = seats.clamp(1, online::MAX_SEATS);
        if let Some(h) = &mut self.online.hosting {
            if !h.hosted.control().guests().is_empty() {
                return false;
            }
            let n = usize::from(seats);
            if n > h.code_seats && h.line.is_some() {
                // (The tunnels have a limit of their own, set when we went online: once more,
                // with a new code.)
                h.line = None;
            }
            h.seats = n;
            h.hosted.control().set_seats(n);
        }
        prefs::update(|p| p.online.seats = seats);
        if self
            .online
            .hosting
            .as_ref()
            .is_some_and(|h| h.line.is_none())
            && in_play
        {
            self.online_go_online();
        }
        true
    }

    /// Who may use the developer tools in our world: from now on, and the next time too.
    pub(super) fn online_let_dev(&mut self, who: DevTools) {
        godot_print!("[online] developer tools: {}", who.key());
        if let Some(h) = &mut self.online.hosting {
            h.hosted.set_dev_tools(who);
        } else if let Err(e) = host::set_dev_tools_in(&self.online_folder(), who) {
            godot_warn!("[online] can't be remembered: {e}");
        }
    }

    /// The same as it will be when our world is opened next.
    pub(super) fn online_dev_then(&self) -> DevTools {
        host::dev_tools_in(&self.online_folder())
    }

    /// Where the world we host is kept.
    fn online_folder(&self) -> PathBuf {
        let user = godot::classes::ProjectSettings::singleton()
            .globalize_path("user://")
            .to_string();
        let worlds = PathBuf::from(user).join(self.opts.hosted_worlds());
        worlds.join(WORLD)
    }

    /// *Try again*, once the line has failed.
    pub(super) fn online_retry(&mut self) {
        if let Some(h) = &mut self.online.hosting
            && matches!(h.state(), Line::Failed(_))
        {
            h.line = None;
            self.online_go_online();
        }
    }

    /// *Stop hosting*: we play on alone, where we are.
    pub(super) fn online_stop(&mut self) {
        let Some(mut s) = self.session.take() else {
            return self.online_leave();
        };
        if s.online.target == Some(Target::Own) {
            self.save_character();
            let net = s.net.take();
            self.online_let_go(net);
            self.go_offline(&mut s);
            s.online = Here::default();
            s.toast("Your world is closed. You play on alone");
        }
        self.session = Some(s);
        self.online_leave();
    }
}

/// What the player reads when a server refused them, who came by `target` to a world of `host`.
pub(super) fn refusal(reason: RejectReason, target: &Target, host: &str) -> String {
    if !matches!(target, Target::Code(_)) {
        return super::refusal(reason);
    }
    match reason {
        RejectReason::VersionMismatch { server } => {
            online::friend_version(Some(server), coop_protocol::PROTOCOL_VERSION)
        }
        RejectReason::ServerFull => Trouble::HostFull.text(host),
        // (Two codes stand on that page.)
        RejectReason::Password { given: false } => {
            "This world has a password. Type it after the world code: world#password".into()
        }
        RejectReason::Password { given: true } => {
            "That isn't this world's password. It goes after the world code: world#password".into()
        }
        RejectReason::Removed => Trouble::Kicked.text(host),
        // The key at the other end of the tunnel is not the one of the game that answered.
        RejectReason::WrongWay => format!(
            "You were not let in: this may not be the way to {} world. Ask for the code again.",
            online::whose(host)
        ),
        RejectReason::NotJoined => format!("{} game refused the join.", online::their(host)),
        r => super::refusal(r),
    }
}
