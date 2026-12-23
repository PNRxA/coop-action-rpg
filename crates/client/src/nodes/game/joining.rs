//! Joining a server the player asked for (the play menu, `--connect=`). The game starts once the
//! server has welcomed us; until then a "Connecting" screen waits, with a way out. So nobody plays
//! in a world that is then taken away, and nothing can be earned there that would have to be kept
//! or lost. A server that can't be joined leads back to the connect screen: what went wrong, the
//! address and the world code still filled in, and "Play solo instead".
//!
//! Once in a game it is different: a connection lost there, or a Reconnect from the pause menu that
//! fails, never takes the game away. It goes on solo with a message (`Game::handle_net`).

use std::time::Instant;

use coop_protocol::{ClientMsg, PROTOCOL_VERSION, RejectReason, ServerMsg, normalize_world_code};
use godot::classes::Label;
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::Game;
use super::frontend::{FrontScreen, backdrop, footer, modal_frame, outlined, wide_button};
use crate::logic::world_page::code_of;
use crate::net::{CONNECT_TIMEOUT, NetClient, NetEvent, join_failure};
use crate::nodes::{speech, theme};

/// An attempt to join, not welcomed yet.
pub(super) struct Joining {
    net: NetClient,
    url: String,
    world: String,
    since: Instant,
    left: Option<Gd<Label>>,
}

/// A connection the server has welcomed, and what it has said so far (the welcome included).
pub(super) type Welcomed = (NetClient, Vec<NetEvent>);

impl Game {
    /// Connects as the selected character. `world`: as typed, with its password if it has one.
    pub(super) fn net_connect(&mut self, url: &str, world: &str) -> NetClient {
        let (code, who) = self.store_identity(world);
        let key = self.player_key.map(|k| k.for_world(&code));
        let hello = ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: self.character.name.clone(),
            world: code,
            appearance: self.character.effective_appearance(),
            who,
        };
        NetClient::connect_as(url.to_owned(), hello, key)
    }

    /// Asks the server at `url` for world `world`; the session starts with its welcome.
    pub(super) fn begin_join(&mut self, url: String, world: String) {
        self.ready_to_play();
        self.fe.join_error = None;
        godot_print!(
            "[net] connecting to {url} world '{}'",
            normalize_world_code(code_of(&world))
        );
        let net = self.net_connect(&url, &world);
        self.fe.joining = Some(Joining {
            net,
            url,
            world,
            since: Instant::now(),
            left: None,
        });
        self.show_connecting();
    }

    fn show_connecting(&mut self) {
        let gd = self.to_gd();
        let Some(j) = &self.fe.joining else { return };
        let shown = j.url.strip_prefix("ws://").unwrap_or(&j.url).to_owned();
        let world = normalize_world_code(code_of(&j.world));
        let mut root = backdrop(0.55);
        let (shade, mut col) = modal_frame("Connecting...");
        // (The seconds that count down are not read.)
        speech::say_as(
            "status",
            &format!("Connecting to {shown}. World code: {world}. Waiting for an answer"),
            speech::Priority::Normal,
        );
        for (text, color, size) in [
            (shown, theme::COL_TEXT, 10),
            (format!("World code: {world}"), theme::COL_DIM, 8),
        ] {
            // (An address can be longer than the dialog.)
            let mut l = outlined(&text, color, size);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::ARBITRARY);
            l.set_custom_minimum_size(Vector2::new(240.0, 0.0));
            col.add_child(&l);
        }
        let mut left = outlined("", theme::COL_DIM, 8);
        left.set_horizontal_alignment(HorizontalAlignment::LEFT);
        col.add_child(&left);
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
        }
        self.joining_note();
    }

    /// How long the wait can still take.
    fn joining_note(&mut self) {
        if let Some(j) = &mut self.fe.joining
            && let Some(l) = &mut j.left
            && l.is_instance_valid()
        {
            let left = CONNECT_TIMEOUT.saturating_sub(j.since.elapsed()).as_secs() + 1;
            let text = format!("Waiting for an answer ({left} s)");
            if l.get_text() != text.as_str() {
                l.set_text(&text);
            }
        }
    }

    /// Every frame: has the server answered?
    pub(super) fn joining_tick(&mut self) {
        let Some(j) = &self.fe.joining else { return };
        let mut events = j.net.poll().into_iter();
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
                    self.join_failed(super::refusal(reason));
                    if password {
                        self.fe_focus_world();
                    }
                    return;
                }
                NetEvent::Disconnected(raw) => {
                    godot_print!("[net] could not join: {raw}");
                    let text = join_failure(&raw, &j.url);
                    return self.join_failed(text);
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
        let heard = std::iter::once(first).chain(events).collect();
        self.fe.screen = FrontScreen::None;
        self.start_session_on(Some(j.url), j.world, Some((j.net, heard)));
    }

    pub(super) fn cancel_join(&mut self) {
        // (Dropped, the network thread hangs up without having joined.)
        if self.fe.joining.take().is_some() {
            godot_print!("[net] joining cancelled");
        }
        self.show_play_menu();
    }

    /// The connect screen with `text`: why there is no game.
    pub(super) fn join_failed(&mut self, text: String) {
        self.fe.joining = None;
        godot_print!("[ui] connect screen: {text}");
        speech::say_as("status", &text, speech::Priority::Important);
        self.fe.join_error = Some(text);
        // (Launched with `--connect=`, or thrown out of a session: no title music yet.)
        crate::nodes::audio::music(Some(crate::logic::audio::Track::Title));
        self.show_play_menu();
    }
}
