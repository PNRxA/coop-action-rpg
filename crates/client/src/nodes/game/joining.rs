//! Getting into a world the player asked for: on a server (the play menu, `--connect=`), a friend's
//! by its code, or our own that friends can join (`game/online.rs`). The game starts once the
//! server has welcomed us; until then a "Connecting" screen waits, with a way out. So nobody plays
//! in a world that is then taken away, and nothing can be earned there that would have to be kept
//! or lost. A server that can't be joined leads back to the page one set out from
//! (`game/play_menu.rs`): what went wrong, what was typed still filled in, and "Play solo instead".
//!
//! Once in a game it is different: a connection lost there, or a Reconnect from the pause menu that
//! fails, never takes the game away. It goes on solo with a message (`Game::handle_net`).

use std::time::{Duration, Instant};

use coop_protocol::{RejectReason, ServerMsg, normalize_world_code};
use godot::classes::control::FocusMode;
use godot::classes::{Control, Label};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::Game;
use super::frontend::{FrontScreen, backdrop, footer, modal_frame, outlined, vbox, wide_button};
use super::online::{self, Failed};
use super::play_menu::{Way, sentence};
use crate::host::HostError;
use crate::logic::online::{ANOTHER_SERVER, Link, Target, Trip, Trouble, VERDICT};
use crate::logic::online_page as words;
use crate::logic::world_page::{code_of, password_of};
use crate::net::{CONNECT_TIMEOUT, NetClient, NetEvent, code_failure, join_failure};
use crate::nodes::{speech, theme, ui};

/// How long the way to a friend's computer may take (Lilypad gives up by itself about then).
const WAY_TIMEOUT: Duration = Duration::from_secs(25);

/// An attempt to join, not welcomed yet.
pub(super) struct Joining {
    stage: Stage,
    trip: Trip,
    /// Whose world it is, once they have told.
    host: String,
    /// The code of the world, once it is known.
    world: String,
    /// The server has only this one, and has told its code.
    only: bool,
    since: Instant,
    /// The connection through a tunnel broke then, for this reason: the tunnel may know a better one.
    lost: Option<(Instant, String)>,
    left: Option<Gd<Label>>,
    /// That the host hides everybody's address, shown once that is known.
    hidden: Option<Gd<Control>>,
}

enum Stage {
    /// Our own server starts.
    Opening,
    /// The tunnel looks for the friend's computer.
    Seeking,
    /// Connected or connecting to the server.
    Asking(NetClient),
}

/// A connection the server has welcomed, and what it has said so far (the welcome included).
pub(super) struct Welcomed {
    pub net: NetClient,
    pub heard: Vec<NetEvent>,
    /// The code of the world we are in, and whose it is.
    pub world: String,
    pub host: String,
    /// It is the only one there, by what the server said (`Trip::told`).
    pub only: bool,
}

impl Game {
    /// Connects as the selected character, if the way there is open.
    pub(super) fn net_connect(&mut self, trip: &Trip) -> Option<NetClient> {
        let (url, binding) = self.online_way_in(&trip.target)?;
        let code = code_of(&trip.world);
        let greet = self.store_greeting(password_of(&trip.world), binding);
        Some(match &trip.target {
            Target::Address(_) => {
                let (hello, key) = greet(&normalize_world_code(code));
                NetClient::connect_as(url, hello, key)
            }
            Target::Own => {
                let (hello, key) = greet(&self.online_own_world()?);
                NetClient::connect_as(url, hello, key)
            }
            Target::Code(_) => {
                let named = match code.trim() {
                    "" => String::new(),
                    c => normalize_world_code(c),
                };
                NetClient::connect_by_code(url, named, greet)
            }
        })
    }

    /// Sets out for a world; the session starts with its server's welcome.
    pub(super) fn begin_join(&mut self, trip: Trip) {
        if trip.target == Target::Own && self.online_way_in(&Target::Own).is_none() {
            return self.begin_host(true, trip.hide);
        }
        self.online_note_agreed();
        self.ready_to_play();
        self.fe.join_error = None;
        self.online_note_failed(None);
        self.joining_way(&trip);
        godot_print!(
            "[net] connecting to {} world '{}'",
            trip.target.log(),
            match code_of(&trip.world).trim() {
                // (By code: whichever is there.)
                "" => String::new(),
                code => normalize_world_code(code),
            }
        );
        if let Target::Code(code) = &trip.target
            && let Err(t) = self.online_seek(code, trip.hide)
        {
            return self.trip_failed(trip, &t, "");
        }
        self.set_out(trip, Stage::Seeking);
    }

    /// Opens our own world for friends, and goes in. (`keep`: see `Game::online_host`.)
    pub(super) fn begin_host(&mut self, keep: bool, hide: bool) {
        self.online_note_agreed();
        self.ready_to_play();
        self.fe.join_error = None;
        self.online_note_failed(None);
        let trip = Trip::to_our_own(hide);
        self.joining_way(&trip);
        if let Err(t) = self.online_open(keep, hide) {
            return self.trip_failed(trip, &t, "");
        }
        self.set_out(trip, Stage::Opening);
    }

    /// Which page of the play menu shows a failure of `trip`, with what in its fields.
    pub(super) fn joining_way(&mut self, trip: &Trip) {
        self.fe.way = Way::of(&trip.target);
        if let Target::Code(code) = &trip.target {
            crate::nodes::notices::keep_secret(code);
            self.fe.code.clone_from(code);
            // (What the server has told is nothing to type.)
            self.fe.code_world = if trip.told { "" } else { &trip.world }.to_owned();
            self.fe.code_left = Some((code.clone(), self.fe.code_world.clone()));
        }
    }

    fn set_out(&mut self, trip: Trip, stage: Stage) {
        self.fe.joining = Some(Joining {
            stage,
            world: normalize_world_code(code_of(&trip.world)),
            trip,
            host: String::new(),
            only: false,
            since: Instant::now(),
            lost: None,
            left: None,
            hidden: None,
        });
        self.joining_ask();
        // (Not if that has failed already.)
        if self.fe.joining.is_some() {
            self.show_connecting();
        }
    }

    /// From the way to the server, if it is open. (By address it always is.)
    fn joining_ask(&mut self) {
        let Some(mut j) = self.fe.joining.take() else {
            return;
        };
        if matches!(j.stage, Stage::Seeking)
            && let Some(key) = self.online_led_elsewhere(&j.trip)
        {
            // (Before anything is said to it.)
            godot_print!("[online] the code leads to another server than before");
            let failed = Failed {
                new_key: Some(key),
                ..Failed::at(j.trip)
            };
            return self.join_failed(ANOTHER_SERVER.into(), Some(failed));
        }
        if matches!(j.stage, Stage::Seeking)
            && let Some(net) = self.net_connect(&j.trip)
        {
            j.stage = Stage::Asking(net);
            j.since = Instant::now();
            if j.trip.target == Target::Own {
                j.world = self.online_own_world().unwrap_or_default();
            }
        }
        self.fe.joining = Some(j);
    }

    fn show_connecting(&mut self) {
        let gd = self.to_gd();
        let Some(j) = &self.fe.joining else { return };
        let (title, what) = j.trip.target.waiting();
        let mut lines = vec![(what, theme::COL_TEXT, 10)];
        if matches!(j.trip.target, Target::Address(_)) {
            lines.push((format!("World code: {}", j.world), theme::COL_DIM, 8));
        }
        lines.retain(|(text, ..)| !text.is_empty());
        let mut root = backdrop(0.55);
        let (shade, mut col) = modal_frame(title);
        // (The seconds that count down are not read.)
        let said: Vec<&str> = lines.iter().map(|(text, ..)| text.as_str()).collect();
        speech::say_as(
            "status",
            &format!("{title} {}. Waiting for an answer", said.join(". ")),
            speech::Priority::Normal,
        );
        for (text, color, size) in lines {
            // (An address can be longer than the dialog.)
            let mut l = outlined(&text, color, size);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::ARBITRARY);
            l.set_custom_minimum_size(Vector2::new(240.0, 0.0));
            col.add_child(&l);
        }
        let mut left = outlined("", theme::COL_DIM, 8);
        left.set_horizontal_alignment(HorizontalAlignment::LEFT);
        col.add_child(&left);
        let mut hidden = vbox(2);
        let mut locked = ui::check(words::HIDE_ADDRESS, true);
        locked.set_disabled(true);
        locked.set_focus_mode(FocusMode::NONE);
        hidden.add_child(&locked);
        hidden.add_child(&sentence(words::HOST_HIDES, theme::dim(), 240.0));
        hidden.set_visible(false);
        col.add_child(&hidden);
        let mut cancel = wide_button("Cancel", 240.0);
        cancel
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.cancel_join());
        col.add_child(&cancel);
        root.add_child(&shade);
        footer(&mut root);
        self.fe_set(FrontScreen::Connecting, root);
        cancel.call_deferred("grab_focus", &[]);
        if let Some(j) = &mut self.fe.joining {
            j.left = Some(left);
            j.hidden = Some(hidden.upcast());
        }
        self.joining_note();
        self.joining_hidden();
    }

    /// The host hides everybody's address: said, and from here on it is our choice too, also for
    /// joining again (never for another game: the box on the page keeps what the player chose).
    fn joining_hidden(&mut self) {
        let news = self.online_host_hides();
        let Some(j) = &mut self.fe.joining else {
            return;
        };
        let Target::Code(code) = &j.trip.target else {
            return;
        };
        match news {
            Some(true) => {
                j.trip.hide = true;
                self.fe.code_hides = Some(code.clone());
            }
            // (A code that a host has kept who hid everybody before.)
            Some(false) => self.fe.code_hides = None,
            None => {}
        }
        if self.fe.code_hides.as_ref() == Some(code)
            && let Some(mut c) = j.hidden.take()
            && c.is_instance_valid()
        {
            c.set_visible(true);
            speech::note(words::HOST_HIDES);
        }
    }

    /// UI tour: the wait for a host who hides everybody's address, whom nobody asks for.
    pub(super) fn joining_tour_hidden(&mut self, code: &str) {
        self.fe.code_hides = Some(code.to_owned());
        self.set_out(Trip::by_code(code.into(), "", false), Stage::Opening);
    }

    /// How long the wait can still take.
    fn joining_note(&mut self) {
        if let Some(j) = &mut self.fe.joining
            && let Some(l) = &mut j.left
            && l.is_instance_valid()
        {
            let most = match j.stage {
                Stage::Seeking => WAY_TIMEOUT,
                Stage::Opening | Stage::Asking(_) => CONNECT_TIMEOUT,
            };
            let left = most.saturating_sub(j.since.elapsed()).as_secs() + 1;
            let text = format!("Waiting for an answer ({left} s)");
            if l.get_text() != text.as_str() {
                l.set_text(&text);
            }
        }
    }

    /// Every frame: is the way open, has the server answered?
    pub(super) fn joining_tick(&mut self) {
        self.joining_hidden();
        let Some(j) = &self.fe.joining else { return };
        // (Cheap: once a frame while the player waits.)
        let trip = j.trip.clone();
        match (&j.stage, &trip.target) {
            (Stage::Opening, _) => match self.online_opened() {
                None => return self.joining_note(),
                Some(Ok(())) => {
                    if let Some(j) = &mut self.fe.joining {
                        j.stage = Stage::Seeking;
                    }
                }
                Some(Err(e)) => {
                    godot_print!("[online] our server did not start: {e:?}");
                    let failed = Failed {
                        cant_keep: matches!(e, HostError::CantWrite(_)),
                        ..Failed::at(trip)
                    };
                    return self.join_failed(e.text(), Some(failed));
                }
            },
            (Stage::Seeking, Target::Code(_)) => match self.online_link() {
                Some(Link::Up { .. }) => {}
                Some(Link::Connecting) => return self.joining_note(),
                ended => {
                    let host = j.host.clone();
                    let t = match ended {
                        Some(Link::Ended(t)) => t,
                        _ => Trouble::HostGone,
                    };
                    return self.trip_failed(trip, &t, &host);
                }
            },
            _ => {}
        }
        let seeking = |g: &Self| {
            let j = g.fe.joining.as_ref();
            j.is_some_and(|j| matches!(j.stage, Stage::Seeking))
        };
        if seeking(self) {
            self.joining_ask();
            if seeking(self) {
                // The way is open, but nobody has proven to be at its end.
                let t = Trouble::Here("no key of the host".into());
                return self.trip_failed(trip, &t, "");
            }
        }
        self.joining_listen();
        self.joining_verdict();
    }

    /// The connection through the tunnel is gone. If the host has closed it with the tunnel, that
    /// one says why, in a moment.
    fn joining_verdict(&mut self) {
        let Some(j) = &self.fe.joining else { return };
        let Some((when, raw)) = &j.lost else { return };
        let (trip, host) = (j.trip.clone(), j.host.clone());
        if let Some(Link::Ended(t)) = self.online_link() {
            self.trip_failed(trip, &t, &host);
        } else if when.elapsed() >= VERDICT {
            let text = code_failure(raw, &host);
            self.join_failed(text, Some(Failed::at(trip)));
        }
    }

    fn joining_listen(&mut self) {
        let Some(j) = &mut self.fe.joining else {
            return;
        };
        let Stage::Asking(net) = &j.stage else { return };
        let mut events = net.poll().into_iter();
        let mut welcomed = None;
        for ev in events.by_ref() {
            match ev {
                NetEvent::Message(ServerMsg::Welcome(_)) => {
                    welcomed = Some(ev);
                    break;
                }
                NetEvent::Message(ServerMsg::Rejected(reason)) => {
                    godot_print!("[net] rejected: {reason:?}");
                    let password = matches!(reason, RejectReason::Password { .. });
                    let refused = online::refusal(reason, &j.trip.target, &j.host);
                    let failed = Failed::refused(j.trip.clone(), password);
                    let dark = self.dusk_refusal(&reason);
                    let failed = Failed {
                        dark: dark.as_ref().map(|(step, _)| *step),
                        ..failed
                    };
                    let text = dark.map_or(refused, |(_, text)| text);
                    return self.join_failed(text, Some(failed));
                }
                NetEvent::TheWorld { code, host, .. } if code.is_empty() => {
                    let failed = Failed {
                        asks_world: true,
                        ..Failed::at(j.trip.clone())
                    };
                    godot_print!("[net] a world has to be named (server of '{host}')");
                    let text = "This server has many worlds. Which one?".into();
                    return self.join_failed(text, Some(failed));
                }
                NetEvent::TheWorld { code, host, only } => {
                    (j.world, j.host, j.only) = (code, host, only);
                }
                NetEvent::Disconnected(raw) => {
                    godot_print!("[net] could not join: {raw}");
                    let trip = j.trip.clone();
                    let text = match &trip.target {
                        Target::Address(url) => join_failure(&raw, url),
                        Target::Own => HostError::Other("it does not answer".into()).text(),
                        // (`joining_verdict` goes on.)
                        Target::Code(_) => {
                            j.lost = Some((Instant::now(), raw));
                            return;
                        }
                    };
                    return self.join_failed(text, Some(Failed::at(trip)));
                }
                NetEvent::Message(_) | NetEvent::Clock { .. } => {}
            }
        }
        let Some(first) = welcomed else {
            return self.joining_note();
        };
        let Some(j) = self.fe.joining.take() else {
            return;
        };
        let Stage::Asking(net) = j.stage else { return };
        let made = Welcomed {
            net,
            heard: std::iter::once(first).chain(events).collect(),
            world: j.world,
            host: j.host,
            only: j.only,
        };
        self.fe.screen = FrontScreen::None;
        self.start_session_on(Some(j.trip), Some(made));
    }

    pub(super) fn cancel_join(&mut self) {
        // (Dropped, the network thread hangs up without having joined.)
        if self.fe.joining.take().is_some() {
            godot_print!("[net] joining cancelled");
        }
        self.online_leave();
        self.show_way_page();
    }

    /// There is no way to the world of `trip`.
    fn trip_failed(&mut self, trip: Trip, why: &Trouble, host: &str) {
        let why = why.clone().on_the_way();
        godot_print!("[online] no way there: {why:?}");
        self.join_failed(why.text(host), Some(Failed::at(trip)));
    }

    /// Back to the page one set out from, with `text`: why there is no game.
    pub(super) fn join_failed(&mut self, text: String, failed: Option<Failed>) {
        self.fe.joining = None;
        self.online_leave();
        if let Some(f) = &failed {
            self.joining_way(&f.trip);
        }
        self.online_note_failed(failed);
        godot_print!("[ui] connect screen: {text}");
        speech::say_as("status", &text, speech::Priority::Important);
        self.fe.join_error = Some(text);
        // (Launched with `--connect=`, or thrown out of a session: no title music yet.)
        crate::nodes::audio::music(Some(crate::logic::audio::Track::Title));
        self.show_way_page();
    }
}
