//! `--frontend-test`: scripted walk through the front end and the in-game system menus, driven
//! through the same handlers the buttons use (and the real input map for Esc):
//! title -> character select -> new character (named, customised) -> play menu -> solo ->
//! HUD -> Esc opens the pause menu (solo: the simulation stops) -> settings: rebind a key with
//! a conflict (swap), a gamepad button, reset, toggle a gameplay option (saved to disk) ->
//! back -> return to title -> character select -> delete the test character (confirmed).
//! Prints `frontend self-test ok` and quits. With `--shots=<dir>` (not headless) every screen
//! is saved as a PNG.

use std::path::PathBuf;

use coop_protocol::Slot;
use godot::classes::{DisplayServer, Input, InputEventKey};
use godot::global::Key;
use godot::prelude::*;

use super::Game;
use super::frontend::{FrontScreen, Modal};
use super::settings::SettingsTab;
use crate::logic::bindings::{Bind, Device, keys, pad};
use crate::nodes::prefs::{self, CaptureResult};

const NAME: &str = "Smoke Hero";

pub(super) struct FrontTest {
    step: u32,
    wait: f32,
    shots: Option<PathBuf>,
    failures: Vec<String>,
    profiles_before: usize,
    new_id: Option<String>,
    paused_at: f32,
}

impl FrontTest {
    pub fn new() -> Self {
        let shots = godot::classes::Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .find_map(|a| a.to_string().strip_prefix("--shots=").map(PathBuf::from));
        Self {
            step: 0,
            wait: 1.0,
            shots,
            failures: Vec::new(),
            profiles_before: 0,
            new_id: None,
            paused_at: 0.0,
        }
    }
}

impl Game {
    fn fe_check(t: &mut FrontTest, ok: bool, what: &str) {
        if ok {
            godot_print!("[fe-test] ok: {what}");
        } else {
            godot_print!("[fe-test] FAILED: {what}");
            t.failures.push(what.to_owned());
        }
    }

    fn fe_shot(&self, t: &FrontTest, name: &str) {
        let Some(dir) = &t.shots else { return };
        if DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|tex| tex.get_image())
        else {
            return;
        };
        std::fs::create_dir_all(dir).ok();
        let path = dir.join(format!("{name}.png"));
        img.save_png(path.to_string_lossy().as_ref());
        godot_print!("[fe-test] screenshot {}", path.display());
    }

    fn profile_names(&self) -> Vec<(String, String, u16)> {
        self.rpg
            .store
            .as_ref()
            .map(|s| {
                s.list()
                    .into_iter()
                    .map(|p| (p.id, p.name, p.level))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn frontend_test_tick(&mut self, dt: f32) {
        let Some(mut t) = self.fe_test.take() else {
            return;
        };
        t.wait -= dt;
        if t.wait <= 0.0 {
            t.wait = 0.6;
            self.frontend_test_step(&mut t);
            t.step += 1;
        }
        self.fe_test = Some(t);
    }

    fn frontend_test_step(&mut self, t: &mut FrontTest) {
        let mut input = Input::singleton();
        match t.step {
            0 => {
                Self::fe_check(
                    t,
                    self.fe.screen == FrontScreen::Title,
                    "boots to the title screen",
                );
                self.fe_shot(t, "01_title");
                self.show_character_select();
            }
            1 => {
                Self::fe_check(
                    t,
                    self.fe.screen == FrontScreen::Characters,
                    "character select",
                );
                t.profiles_before = self.profile_names().len();
                self.fe_shot(t, "02_characters");
                self.fe_new_character(false);
            }
            2 => {
                self.fe_shot(t, "03_new_character");
                self.fe_new_type_name(NAME);
                self.fe_create_confirm();
                Self::fe_check(
                    t,
                    self.fe.screen == FrontScreen::Creator && self.character.name == NAME,
                    "new character opens the look editor",
                );
                self.cycle_part(Slot::Hair, 1);
                self.cycle_dye(Slot::Hair);
                self.cycle_skin(1);
                Self::fe_check(
                    t,
                    self.profile_names().len() == t.profiles_before,
                    "nothing is saved before the look is done",
                );
            }
            3 => {
                self.fe_shot(t, "04_creator");
                self.on_creator_done();
                t.new_id = self.rpg.profile_id.clone();
                let names = self.profile_names();
                Self::fe_check(
                    t,
                    self.fe.screen == FrontScreen::Characters
                        && names.len() == t.profiles_before + 1
                        && names.iter().any(|(_, n, _)| n == NAME),
                    "new character saved and listed",
                );
            }
            4 => {
                self.fe_shot(t, "05_characters_new");
                self.show_play_menu();
                Self::fe_check(t, self.fe.screen == FrontScreen::Play, "play menu");
            }
            5 => {
                self.fe_shot(t, "06_play_menu");
                self.fe_solo();
                Self::fe_check(
                    t,
                    self.session.as_ref().is_some_and(|s| s.net.is_none()),
                    "solo session started from the play menu",
                );
                t.wait = 0.8;
            }
            6 => {
                // The zone banner is still up: the character menu must cover it.
                self.open_menu(super::menus::Tab::Character);
            }
            7 => {
                self.fe_shot(t, "07a_menu_over_zone_banner");
                self.close_menu();
                if let Some(mut s) = self.session.take() {
                    Self::social_open_wheel(&mut s);
                    self.session = Some(s);
                }
            }
            8 => {
                self.fe_shot(t, "07b_emote_wheel");
                if let Some(mut s) = self.session.take() {
                    s.social.close_wheel_now();
                    self.send_emote(&mut s, 3);
                    self.send_chat(&mut s, "Testing the chat bubble over my head!");
                    self.session = Some(s);
                }
            }
            9 => {
                // Chat through the real inputs: the chat action opens the line, Enter sends.
                input.action_press("chat");
            }
            10 => {
                input.action_release("chat");
                let open = self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.social.chat_is_open());
                Self::fe_check(t, open, "the chat key opens the chat line");
                if let Some(s) = &mut self.session {
                    s.social.set_chat_text("typed for real");
                }
                key_event(Key::ENTER, true);
            }
            11 => {
                key_event(Key::ENTER, false);
                let sent = self.session.as_ref().is_some_and(|s| {
                    !s.social.chat_is_open()
                        && s.rpg
                            .hud
                            .feed_texts()
                            .iter()
                            .any(|l| l.contains("typed for real"))
                });
                Self::fe_check(t, sent, "Enter sends the chat line");
                input.action_press("emote");
            }
            12 => {
                input.action_release("emote");
                let open = self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.social.wheel_is_open());
                Self::fe_check(t, open, "the emote key opens the wheel");
                key_event(Key::KEY_2, true);
            }
            13 => {
                key_event(Key::KEY_2, false);
                let sent = self
                    .session
                    .as_ref()
                    .is_some_and(|s| !s.social.wheel_is_open() && s.social.last_emote == Some(1));
                Self::fe_check(t, sent, "number key 2 on the wheel sends the second emote");
            }
            14 => {
                self.fe_shot(t, "07_hud");
                // Real input path: the `menu` action (Esc / Start).
                input.action_press("menu");
            }
            15 => {
                input.action_release("menu");
                Self::fe_check(t, self.pause_is_open(), "Esc opens the pause menu");
                t.paused_at = self.session.as_ref().map_or(0.0, |s| s.time);
            }
            16 => {
                let now = self.session.as_ref().map_or(-1.0, |s| s.time);
                Self::fe_check(
                    t,
                    (now - t.paused_at).abs() < 1e-4,
                    "solo pause stops the world",
                );
                self.fe_shot(t, "08_pause");
                self.pause_settings();
                Self::fe_check(
                    t,
                    self.pause.as_ref().is_some_and(|p| p.in_settings),
                    "settings from the pause menu",
                );
                self.settings.tab = SettingsTab::Controls;
                self.settings_rebuild();
            }
            17 => {
                self.fe_shot(t, "09_settings_controls");
                // Q (tonic) -> G, which is the ping key: they swap.
                self.settings_begin_capture("use_potion", Device::Keyboard, 0);
                prefs::inject_capture(CaptureResult::Bound(Bind::key(keys::ch('G'))));
            }
            18 => {
                let c = prefs::get().controls;
                Self::fe_check(
                    t,
                    c.get("use_potion").and_then(|b| b.keys[0]) == Some(Bind::key(keys::ch('G')))
                        && c.get("ping").and_then(|b| b.keys[0]) == Some(Bind::key(keys::ch('Q'))),
                    "rebinding onto a taken key swaps the two",
                );
                let mut map = godot::classes::InputMap::singleton();
                let events = map.action_get_events("use_potion");
                let has_g = events.iter_shared().any(|e| {
                    e.try_cast::<godot::classes::InputEventKey>()
                        .is_ok_and(|k| k.get_physical_keycode() == godot::global::Key::G)
                });
                Self::fe_check(t, has_g, "input map follows the new binding");
                self.fe_shot(t, "10_settings_rebound");
                self.settings_begin_capture("jump", Device::Gamepad, 0);
                prefs::inject_capture(CaptureResult::Bound(Bind::button(pad::Y)));
            }
            19 => {
                let c = prefs::get().controls;
                Self::fe_check(
                    t,
                    c.get("jump").and_then(|b| b.pad[0]) == Some(Bind::button(pad::Y))
                        && c.get("use_potion").and_then(|b| b.pad[0]) == Some(Bind::button(pad::A)),
                    "gamepad rebinding swaps too",
                );
                // The pause menu can't lose its last binding.
                self.settings_begin_capture("menu", Device::Keyboard, 0);
                prefs::inject_capture(CaptureResult::Cleared);
            }
            20 => {
                let c = prefs::get().controls;
                Self::fe_check(
                    t,
                    c.get("menu").and_then(|b| b.keys[0]) == Some(Bind::key(keys::ESCAPE)),
                    "required action keeps its binding",
                );
                prefs::update(|s| s.controls.reset_all());
                Self::fe_check(
                    t,
                    prefs::get().controls == crate::logic::bindings::Bindings::default(),
                    "reset all restores defaults",
                );
                prefs::force_device(Device::Gamepad);
                self.settings.tab = SettingsTab::Gameplay;
                self.settings_rebuild();
            }
            21 => {
                self.fe_shot(t, "11_settings_gameplay_pad");
                prefs::force_device(Device::Keyboard);
                prefs::update(|s| s.gameplay.damage_numbers = false);
                let text = std::fs::read_to_string(prefs::path()).unwrap_or_default();
                Self::fe_check(
                    t,
                    text.contains("\"damage_numbers\": false"),
                    "settings are written to disk",
                );
                prefs::update(|s| s.gameplay.damage_numbers = true);
                self.settings.tab = SettingsTab::Video;
                self.settings_rebuild();
            }
            22 => {
                self.fe_shot(t, "12_settings_video");
                self.settings_back();
                Self::fe_check(
                    t,
                    self.pause.as_ref().is_some_and(|p| !p.in_settings),
                    "back from settings returns to the pause menu",
                );
                self.return_to_title();
                t.wait = 1.5;
            }
            23 => {
                Self::fe_check(
                    t,
                    self.session.is_none() && self.fe.screen == FrontScreen::Title,
                    "return to title ends the session",
                );
                self.show_character_select();
                let found = self.profile_names().into_iter().find(|(_, n, _)| n == NAME);
                Self::fe_check(t, found.is_some(), "the new character is still there");
                if let Some((id, _, _)) = found {
                    self.fe.modal = Some(Modal::ConfirmDelete(id));
                    self.show_character_select();
                }
            }
            24 => {
                self.fe_shot(t, "13_delete_confirm");
                let id = t.new_id.clone().unwrap_or_default();
                self.fe_delete_confirm(&id);
                let names = self.profile_names();
                Self::fe_check(
                    t,
                    names.len() == t.profiles_before && !names.iter().any(|(_, n, _)| n == NAME),
                    "delete with confirmation removes the character",
                );
            }
            25 => {
                if t.failures.is_empty() {
                    godot_print!("[fe-test] frontend self-test ok");
                } else {
                    godot_print!("[fe-test] frontend self-test FAILED: {:?}", t.failures);
                }
                self.base().get_tree().quit();
            }
            _ => {}
        }
    }
}

/// Feeds a physical key press/release through the input pipeline (as a real keyboard would).
fn key_event(key: Key, pressed: bool) {
    let mut ev = InputEventKey::new_gd();
    ev.set_keycode(key);
    ev.set_physical_keycode(key);
    ev.set_pressed(pressed);
    Input::singleton().parse_input_event(&ev);
}
