//! Front end: title screen -> character select (save slots: create / customise / delete with
//! confirmation, level + paper-doll preview) -> play menu (solo, host or join a world by code
//! and server address, remembered in the settings) -> in game. The pause menu's "Return to
//! title" comes back here (`Game::show_menu`). Making a character: `game/creator.rs` (also what
//! Play does while there is none); joining: `game/joining.rs`.
//!
//! Launch flags (`--solo`, `--connect=`, `--customise`, self-tests) skip all of this.
//! Screens are rebuilt on every change and grab focus deferred (see `menus.rs`).

use coop_protocol::EquipSlot;
use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{
    Button, ColorRect, Control, HBoxContainer, InputEvent, Label, LineEdit, PanelContainer,
    TextureRect, VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::{DEFAULT_SERVER, Game};
use crate::logic::bindings::Device;
use crate::logic::online::Trip;
use crate::logic::prefs::random_world_code;
use crate::logic::profiles::ProfileInfo;
use crate::logic::world_page;
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::{glyphs, prefs, speech, theme, ui};

/// The title in plain text: shown when the drawn logo is missing.
pub const GAME_TITLE: &str = "LANTERNS BELOW";
const MAX_SLOTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum FrontScreen {
    #[default]
    None,
    Title,
    Characters,
    /// The name of a new character.
    NewCharacter,
    Play,
    /// Waiting for a server's answer.
    Connecting,
    Creator,
    Settings,
    /// Another running game has the same characters.
    InUse,
    /// The first-launch step (`access_page.rs`).
    Access,
}

/// Front-end state on `Game` (outside sessions).
#[derive(Default)]
pub(super) struct FrontState {
    pub screen: FrontScreen,
    /// Another running game has these characters, and the player hasn't said to go on.
    pub in_use: bool,
    /// Seconds since the last look whether that game is gone.
    claim_t: f32,
    /// Modal over the character select.
    pub modal: Option<Modal>,
    /// The character in the making.
    pub new: Option<super::creator::NewCharacter>,
    /// The server being joined.
    pub joining: Option<super::joining::Joining>,
    /// Why the last world could not be joined (what is known besides: `Game::online_failed`; the play menu says it until one leaves it).
    pub join_error: Option<String>,
    /// Rigs animated while a front-end screen is up.
    pub rigs: Vec<Gd<AppearanceRig>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Modal {
    ConfirmDelete(String),
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

pub(super) fn outlined(text: &str, color: Color, size: i32) -> Gd<Label> {
    let mut l = label(text, "");
    l.add_theme_font_size_override("font_size", size);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_outline_color", theme::COL_INK);
    l.add_theme_constant_override("outline_size", 2);
    crate::nodes::theme::text_shadow(&mut l);
    l
}

pub(super) fn wide_button(text: &str, w: f32) -> Gd<Button> {
    let mut b = ui::button(text);
    b.set_custom_minimum_size(Vector2::new(w, 18.0));
    b
}

pub(super) fn vbox(sep: i32) -> Gd<VBoxContainer> {
    let mut v = VBoxContainer::new_alloc();
    v.add_theme_constant_override("separation", sep);
    v
}

pub(super) fn hbox(sep: i32) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", sep);
    h
}

/// Full-screen root with the menu backdrop (dimmed by `dim`).
pub(super) fn backdrop(dim: f32) -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    root.set_size(Vector2::new(640.0, 360.0));
    if let Some(t) = theme::texture(theme::UI_MENU_BACKGROUND) {
        let mut bg = TextureRect::new_alloc();
        bg.set_texture(&t);
        bg.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&bg);
    } else {
        let mut bg = ColorRect::new_alloc();
        bg.set_color(theme::COL_SHADE);
        bg.set_size(Vector2::new(640.0, 360.0));
        root.add_child(&bg);
    }
    if dim > 0.0 {
        let mut d = ColorRect::new_alloc();
        d.set_color(theme::alpha(theme::COL_SHADE, dim));
        d.set_size(Vector2::new(640.0, 360.0));
        d.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&d);
    }
    root
}

/// Nothing under `root` takes the focus: the arrow keys must not leave a dialog for the buttons
/// behind it.
fn no_focus(root: &Gd<Control>) {
    for c in root.get_children().iter_shared() {
        if let Ok(mut c) = c.try_cast::<Control>() {
            c.set_focus_mode(godot::classes::control::FocusMode::NONE);
            no_focus(&c);
        }
    }
}

/// A text field among buttons. By itself the engine's waits for Enter before it takes letters when
/// reached with the arrow keys (a gamepad passing through needs that), and lets nobody out with
/// them once it does: here one types at once, and Up and Down always lead on.
pub(super) fn types_at_once(edit: &Gd<LineEdit>) {
    let e = edit.clone();
    edit.signals().focus_entered().connect(move || {
        if prefs::prompt_device() != Device::Keyboard {
            return;
        }
        let mut e = e.clone();
        Callable::from_fn("types_at_once", move |_| {
            // (`edit` takes the focus: two fields that both still want it, one of a screen being
            // replaced, would pass it to and fro without end.)
            if e.is_instance_valid() && e.has_focus() {
                e.edit();
                if e.is_select_all_on_focus() {
                    e.select_all();
                }
            }
        })
        .call_deferred(&[]);
    });
    let e = edit.clone();
    edit.signals()
        .gui_input()
        .connect(move |ev: Gd<InputEvent>| {
            for (action, side) in [("ui_up", Side::TOP), ("ui_down", Side::BOTTOM)] {
                if ev.is_action_pressed(action)
                    && let Some(mut to) = e.find_valid_focus_neighbor(side)
                {
                    to.grab_focus();
                    e.clone().accept_event();
                }
            }
        });
}

/// Footer hint: `[glyph] select  [glyph] back`.
pub(super) fn footer(root: &mut Gd<Control>) {
    let mut h = hbox(10);
    h.set_position(Vector2::new(8.0, 344.0));
    h.add_child(&glyphs::ui_prompt(true, "select"));
    h.add_child(&glyphs::ui_prompt(false, "back"));
    root.add_child(&h);
}

pub(super) fn rig_preview(
    look: &coop_protocol::Appearance,
    scale: f32,
    feet: Vector2,
) -> Gd<AppearanceRig> {
    let mut rig = AppearanceRig::new_alloc();
    rig.set_position(feet);
    rig.set_scale(Vector2::new(scale, scale));
    rig.bind_mut().set_appearance(look);
    rig
}

/// A dialog over the whole screen: (its root, the column to fill).
pub(super) fn modal_frame(title: &str) -> (Gd<Control>, Gd<VBoxContainer>) {
    let mut shade = Control::new_alloc();
    shade.set_anchors_preset(LayoutPreset::FULL_RECT);
    shade.set_size(Vector2::new(640.0, 360.0));
    let mut dim = ColorRect::new_alloc();
    dim.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.6));
    dim.set_size(Vector2::new(640.0, 360.0));
    shade.add_child(&dim);
    let mut center = godot::classes::CenterContainer::new_alloc();
    center.set_size(Vector2::new(640.0, 360.0));
    let mut panel = PanelContainer::new_alloc();
    let mut col = vbox(6);
    col.set_custom_minimum_size(Vector2::new(240.0, 0.0));
    let mut head = outlined(title, theme::COL_ACCENT, 10);
    speech::title(&mut head);
    col.add_child(&head);
    panel.add_child(&col);
    center.add_child(&panel);
    shade.add_child(&center);
    (shade, col)
}

impl Game {
    pub(super) fn fe_set(&mut self, screen: FrontScreen, root: Gd<Control>) {
        self.set_ui(root);
        self.fe.screen = screen;
        godot_print!("[frontend] screen {screen:?}");
    }

    /// Animates front-end previews (called every physics frame outside sessions).
    pub(super) fn frontend_tick(&mut self, dt: f32) {
        self.fe.rigs.retain(|r| r.is_instance_valid());
        for r in &mut self.fe.rigs {
            r.bind_mut().advance(dt);
        }
        self.fe.claim_t += dt;
        if self.fe.claim_t > 5.0 {
            self.fe.claim_t = 0.0;
            if !self.fe.in_use {
                self.claim_when_free();
            }
        }
        if self.session.is_some() || self.opts.bot {
            return;
        }
        // Esc / B backs out of the front-end screens.
        let i = godot::classes::Input::singleton();
        let back = i.is_action_just_pressed("ui_cancel") || i.is_action_just_pressed("menu");
        if !back || prefs::capture_guard() {
            return;
        }
        match self.fe.screen {
            FrontScreen::Characters if self.fe.modal.is_some() => {
                self.fe.modal = None;
                self.show_character_select();
            }
            FrontScreen::Characters => self.show_title(),
            FrontScreen::Play => self.show_character_select(),
            FrontScreen::NewCharacter => self.fe_new_cancel(),
            FrontScreen::Connecting => self.cancel_join(),
            FrontScreen::Settings => self.settings_back(),
            FrontScreen::InUse => self.quit_game(),
            FrontScreen::Access => self.access_step_done(),
            _ => {}
        }
    }

    // -- title --------------------------------------------------------------------------------

    /// The game is open twice on the same characters: quit, or go on all the same.
    pub(super) fn show_in_use(&mut self) {
        let gd = self.to_gd();
        let mut root = backdrop(0.0);
        let (mut shade, mut col) = modal_frame("The game is already running");
        let text = "Another window is open with these characters. If you play in both, what you do in one can be lost.";
        let mut l = label(text, "");
        theme::body_text(&mut l);
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        l.set_custom_minimum_size(Vector2::new(260.0, 0.0));
        col.add_child(&l);
        speech::say_as("dialog", text, speech::Priority::Normal);
        let quit = wide_button("Quit", 110.0);
        quit.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.quit_game());
        let play = wide_button("Play anyway", 110.0);
        play.signals().pressed().connect_other(&gd, |g: &mut Self| {
            godot_print!("[frontend] plays anyway");
            g.fe.in_use = false;
            g.claim_when_free();
            g.open_profiles();
            g.show_title();
        });
        let mut row = hbox(4);
        row.add_child(&quit);
        row.add_child(&play);
        col.add_child(&row);
        footer(&mut shade);
        root.add_child(&shade);
        self.fe_set(FrontScreen::InUse, root);
        quit.clone().call_deferred("grab_focus", &[]);
    }

    pub(super) fn show_title(&mut self) {
        crate::nodes::audio::music(Some(crate::logic::audio::Track::Title));
        crate::nodes::audio::ambience(false);
        crate::nodes::audio::stop_loops();
        if self.fe.in_use {
            return self.show_in_use();
        }
        let gd = self.to_gd();
        let mut root = backdrop(0.0);
        // The backdrop is painted dark behind the menu column. Over it: lantern glow, daylight
        // and motes (`nodes/title_fx.rs`).
        let glow = crate::nodes::title_fx::TitleGlow::new_alloc();
        root.add_child(&glow);
        let mut col = vbox(6);
        col.set_position(Vector2::new(21.0, 34.0));
        col.set_custom_minimum_size(Vector2::new(236.0, 0.0));
        col.set_alignment(godot::classes::box_container::AlignmentMode::BEGIN);
        if let Some(t) = theme::texture(theme::UI_TITLE_LOGO) {
            let mut e = TextureRect::new_alloc();
            e.set_texture(&t);
            e.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_CENTERED);
            col.add_child(&e);
        } else {
            let mut title = outlined(GAME_TITLE, theme::COL_ACCENT, 16);
            title.set_horizontal_alignment(HorizontalAlignment::CENTER);
            col.add_child(&title);
        }
        let mut sub = outlined("a co-op descent", theme::dim(), 8);
        sub.set_horizontal_alignment(HorizontalAlignment::CENTER);
        col.add_child(&sub);

        let mut buttons = vbox(4);
        buttons.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        let mut spacer = Control::new_alloc();
        spacer.set_custom_minimum_size(Vector2::new(0.0, 22.0));
        buttons.add_child(&spacer);
        let play = wide_button("Play", 120.0);
        play.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_play());
        let settings = wide_button("Settings", 120.0);
        settings
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.show_settings());
        let access = wide_button("Accessibility", 120.0);
        access
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.settings.access.from_title = true;
                g.access_show();
                g.show_settings();
            });
        let quit = wide_button("Quit", 120.0);
        quit.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.quit_game());
        for b in [&play, &settings, &access, &quit] {
            let mut c = godot::classes::CenterContainer::new_alloc();
            c.add_child(b);
            buttons.add_child(&c);
        }
        col.add_child(&buttons);
        root.add_child(&col);

        let mut ver = outlined(
            &format!(
                "{}  -  protocol v{}",
                env!("CARGO_PKG_VERSION"),
                coop_protocol::PROTOCOL_VERSION
            ),
            theme::dim(),
            8,
        );
        ver.set_position(Vector2::new(640.0 - 4.0 - 160.0, 346.0));
        ver.set_size(Vector2::new(160.0, 10.0));
        ver.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        root.add_child(&ver);
        footer(&mut root);
        self.fe.modal = None;
        self.fe.new = None;
        self.fe.joining = None;
        self.fe_set(FrontScreen::Title, root);
        // Back from the Accessibility page: on its button.
        let mut p = if std::mem::take(&mut self.settings.access.from_title) {
            access
        } else {
            play
        };
        p.call_deferred("grab_focus", &[]);
    }

    pub(super) fn quit_game(&mut self) {
        if self.monkey_quit_instead() {
            return;
        }
        self.save_character();
        godot_print!("[frontend] quit");
        self.base().get_tree().quit();
    }

    // -- character select ---------------------------------------------------------------------

    pub(super) fn profiles(&self) -> Vec<ProfileInfo> {
        self.rpg
            .store
            .as_ref()
            .map(crate::logic::profiles::ProfileStore::list)
            .unwrap_or_default()
    }

    pub(super) fn show_character_select(&mut self) {
        self.fe.join_error = None;
        let gd = self.to_gd();
        let mut root = backdrop(0.55);
        let mut head = outlined("Choose your character", theme::COL_ACCENT, 16);
        head.set_position(Vector2::new(0.0, 12.0));
        head.set_size(Vector2::new(640.0, 20.0));
        head.set_horizontal_alignment(HorizontalAlignment::CENTER);
        root.add_child(&head);

        // Test characters (`testsave`) only get the rows the player's own leave free.
        let (mut profiles, tests): (Vec<_>, Vec<_>) = self
            .profiles()
            .into_iter()
            .partition(|p| !crate::logic::dev::test_saves::is_test_slot(&p.id));
        let own = profiles.len();
        profiles.extend(tests);
        let current = self.rpg.profile_id.clone();
        let mut list = vbox(3);
        list.set_position(Vector2::new(20.0, 44.0));
        list.set_custom_minimum_size(Vector2::new(200.0, 0.0));
        let mut first: Option<Gd<Button>> = None;
        let mut cur_btn: Option<Gd<Button>> = None;
        for p in profiles.iter().take(MAX_SLOTS) {
            let selected = current.as_deref() == Some(p.id.as_str());
            let mut b = Button::new_alloc();
            ui::add_sounds(&b);
            b.set_custom_minimum_size(Vector2::new(200.0, 30.0));
            let normal = theme::piece_style(if selected { "card_selected" } else { "card" });
            b.add_theme_stylebox_override("normal", &normal);
            b.add_theme_stylebox_override("hover", &theme::piece_style("card_selected"));
            b.add_theme_stylebox_override("pressed", &theme::piece_style("card_selected"));
            let mut inner = vbox(0);
            inner.set_position(Vector2::new(8.0, 5.0));
            inner.set_mouse_filter(MouseFilter::IGNORE);
            let mut name = outlined(
                &p.name,
                if selected {
                    theme::COL_ACCENT
                } else {
                    theme::text()
                },
                10,
            );
            name.set_mouse_filter(MouseFilter::IGNORE);
            inner.add_child(&name);
            let detail = if p.newer {
                // Not "unreadable": the player must not be nudged into deleting it.
                "made by a newer game version: update to play".to_owned()
            } else if p.broken {
                "unreadable save (delete only)".to_owned()
            } else {
                let mut d = format!("Combat {}  Total {}", p.level, p.total);
                if let Some(t) = p.title {
                    d.push_str(&format!("  -  {t}"));
                }
                d
            };
            let mut dl = outlined(&detail, theme::dim(), 8);
            dl.set_mouse_filter(MouseFilter::IGNORE);
            inner.add_child(&dl);
            b.add_child(&inner);
            if let Some(look) = &p.appearance {
                let mut clip = Control::new_alloc();
                clip.set_position(Vector2::new(170.0, 2.0));
                clip.set_size(Vector2::new(26.0, 26.0));
                clip.set_clip_contents(true);
                clip.set_mouse_filter(MouseFilter::IGNORE);
                clip.add_child(&rig_preview(look, 1.0, Vector2::new(13.0, 40.0)));
                b.add_child(&clip);
            }
            let id = p.id.clone();
            let broken = p.broken;
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    if broken {
                        g.fe.modal = Some(Modal::ConfirmDelete(id.clone()));
                    } else if g.rpg.profile_id.as_deref() == Some(id.as_str()) {
                        g.show_play_menu();
                        return;
                    } else {
                        g.select_profile(&id);
                    }
                    g.show_character_select();
                });
            list.add_child(&b);
            if selected {
                cur_btn = Some(b.clone());
            }
            if first.is_none() {
                first = Some(b);
            }
        }
        let mut new_b = wide_button("+ New character", 200.0);
        new_b.set_disabled(own >= MAX_SLOTS);
        new_b
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.fe_new_character(false);
            });
        list.add_child(&new_b);
        let mut slots = outlined(
            &format!("{}/{MAX_SLOTS} slots", own.min(MAX_SLOTS)),
            theme::dim(),
            8,
        );
        slots.set_horizontal_alignment(HorizontalAlignment::CENTER);
        list.add_child(&slots);
        root.add_child(&list);

        // Detail panel for the selected character.
        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(236.0, 44.0));
        panel.set_custom_minimum_size(Vector2::new(384.0, 270.0));
        panel.set_visible(current.is_some());
        let mut body = hbox(8);
        let mut stage = Control::new_alloc();
        stage.set_custom_minimum_size(Vector2::new(150.0, 250.0));
        let mut floor = ColorRect::new_alloc();
        floor.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.35));
        floor.set_position(Vector2::new(45.0, 198.0));
        floor.set_size(Vector2::new(60.0, 4.0));
        stage.add_child(&floor);
        let c = &self.character;
        let rig = rig_preview(&c.effective_appearance(), 3.0, Vector2::new(75.0, 200.0));
        stage.add_child(&rig);
        self.fe.rigs = vec![rig];
        body.add_child(&stage);
        let mut info = vbox(3);
        info.set_custom_minimum_size(Vector2::new(210.0, 0.0));
        info.add_child(&outlined(&c.name, theme::COL_ACCENT, 16));
        info.add_child(&outlined(
            &format!(
                "Combat {}  Total {}{}",
                crate::logic::social::shown_level(c),
                c.total_level(),
                c.title_text()
                    .map(|t| format!("  \"{t}\""))
                    .unwrap_or_default()
            ),
            theme::text(),
            10,
        ));
        let p = c.combat();
        for line in [
            format!(
                "HP {}   Attack {}   Defence {}",
                p.max_hp, p.attack, p.defence
            ),
            format!("Coins {}   Bag {}/{}", c.coins, c.bag.used(), c.bag.len()),
            format!("Bosses defeated: {}", c.bosses_defeated.len()),
        ] {
            info.add_child(&outlined(&line, theme::dim(), 8));
        }
        info.add_child(&outlined("Equipped", theme::COL_ACCENT, 10));
        let mut any = false;
        for slot in EquipSlot::ALL {
            if let Some(it) = c.equipment.get(&slot) {
                any = true;
                // (The grade in words too, not by its colour alone.)
                let grade = crate::logic::items::rarity_name(it.rarity);
                info.add_child(&outlined(
                    &format!("{} ({grade})", it.display_name()),
                    theme::rarity_color(it.rarity),
                    8,
                ));
            }
        }
        if !any {
            info.add_child(&outlined("(nothing)", theme::dim(), 8));
        }
        // The one older versions gave a fresh install: a new player shouldn't take it for the only
        // choice.
        if !c.quests.started && c.name == "Wanderer" {
            let mut l = outlined(
                "Ready to play as they are. To pick a name and a look, make your own with \
                 + New character.",
                theme::COL_HINT,
                8,
            );
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(200.0, 0.0));
            info.add_child(&l);
        }
        let mut spacer = Control::new_alloc();
        spacer.set_v_size_flags(SizeFlags::EXPAND_FILL);
        info.add_child(&spacer);
        let mut actions = hbox(4);
        let play = wide_button("Play", 60.0);
        play.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.show_play_menu());
        let custom = wide_button("Customise", 70.0);
        custom
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.fe.screen = FrontScreen::Creator;
                g.show_creator();
            });
        let mut del = wide_button("Delete", 56.0);
        del.add_theme_color_override("font_color", theme::bad());
        let id = self.rpg.profile_id.clone().unwrap_or_default();
        del.signals()
            .pressed()
            .connect_other(&gd, move |g: &mut Self| {
                g.fe.modal = Some(Modal::ConfirmDelete(id.clone()));
                g.show_character_select();
            });
        actions.add_child(&play);
        actions.add_child(&custom);
        actions.add_child(&del);
        info.add_child(&actions);
        body.add_child(&info);
        panel.add_child(&body);
        root.add_child(&panel);
        if current.is_none() {
            // The last one was deleted, or none of them can be read.
            let mut l = outlined("No character to play yet: make one.", theme::COL_DIM, 10);
            l.set_position(Vector2::new(240.0, 54.0));
            root.add_child(&l);
        }

        let back = wide_button("Back", 60.0);
        back.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.show_title());
        let mut back_c = back.clone();
        back_c.set_position(Vector2::new(20.0, 322.0));
        root.add_child(&back);
        footer(&mut root);

        // Modal on top.
        let mut focus: Gd<Control> = cur_btn
            .or(first)
            .map_or_else(|| new_b.clone().upcast(), Gd::upcast);
        if self.fe.modal.is_some() {
            no_focus(&root);
        }
        match self.fe.modal.clone() {
            Some(Modal::ConfirmDelete(id)) => {
                let (m, cancel) = self.delete_modal(&id);
                root.add_child(&m);
                focus = cancel.upcast();
            }
            None => {}
        }
        self.fe_set(FrontScreen::Characters, root);
        focus.call_deferred("grab_focus", &[]);
    }

    fn delete_modal(&mut self, id: &str) -> (Gd<Control>, Gd<Button>) {
        let gd = self.to_gd();
        let info = self.profiles().into_iter().find(|p| p.id == id);
        let what = info.map_or_else(
            || id.to_owned(),
            |p| format!("{} (Combat {})", p.name, p.level),
        );
        let (shade, mut col) = modal_frame("Delete character?");
        col.add_child(&outlined(&what, theme::text(), 10));
        col.add_child(&outlined(
            "Their level, gear and coins are lost for good.",
            theme::bad(),
            8,
        ));
        let mut row = hbox(4);
        let mut del = wide_button("Delete", 70.0);
        del.add_theme_color_override("font_color", theme::bad());
        let id = id.to_owned();
        del.signals()
            .pressed()
            .connect_other(&gd, move |g: &mut Self| g.fe_delete_confirm(&id));
        let cancel = wide_button("Keep", 70.0);
        cancel
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.fe.modal = None;
                g.show_character_select();
            });
        row.add_child(&cancel);
        row.add_child(&del);
        col.add_child(&row);
        (shade, cancel)
    }

    pub(super) fn fe_delete_confirm(&mut self, id: &str) {
        self.fe.modal = None;
        self.delete_profile(id);
        self.show_character_select();
    }

    // -- play menu ----------------------------------------------------------------------------

    /// Solo, host or join. After a server that could not be joined, this is where the player ends up:
    /// what went wrong, the address and code as they were, and solo as a choice of its own.
    pub(super) fn show_play_menu(&mut self) {
        let gd = self.to_gd();
        let failed = self.fe.join_error.clone();
        let mut root = backdrop(0.55);
        let mut center = godot::classes::CenterContainer::new_alloc();
        center.set_size(Vector2::new(640.0, 360.0));
        let mut panel = PanelContainer::new_alloc();
        let mut col = vbox(5);
        col.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        let mut head = outlined(
            &format!(
                "Play as {} (Combat {})",
                self.character.name,
                crate::logic::social::shown_level(&self.character)
            ),
            theme::COL_ACCENT,
            10,
        );
        speech::title(&mut head);
        col.add_child(&head);
        let solo_text = if failed.is_some() {
            "Play solo instead"
        } else {
            "Solo"
        };
        let mut solo = wide_button(solo_text, 300.0);
        solo.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_solo());
        if let Some(text) = &failed {
            let mut l = outlined(text, theme::bad(), 10);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(300.0, 0.0));
            col.add_child(&l);
        } else {
            col.add_child(&solo);
            col.add_child(&outlined("Online", theme::COL_ACCENT, 10));
        }
        let mut address = ui::line_edit(&self.last_address, DEFAULT_SERVER);
        let mut world = ui::line_edit(&self.last_world, "world code");
        world.set_max_length(world_page::MAX_WORLD_FIELD as i32);
        for e in [&mut address, &mut world] {
            types_at_once(e);
            // Typing replaces what is there; after a failure it is to be put right instead.
            e.set_select_all_on_focus(failed.is_none());
            let end = e.get_text().len() as i32;
            e.set_caret_column(end);
        }
        col.add_child(&ui::row("Server", &address));
        for e in [&address, &world] {
            let field = e.clone();
            e.signals()
                .text_submitted()
                .connect_other(&gd, move |g: &mut Self, _t: GString| {
                    // (Done on the on-screen keyboard: there may be the other field to fill in.)
                    if crate::nodes::osk::outcome(&field).is_none() {
                        g.fe_join();
                    }
                });
        }
        let mut wrow = ui::row("World code", &world);
        let random = ui::button("New code");
        random
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.fe_new_code(random_world_code(crate::nodes::now_secs().to_bits()));
            });
        wrow.add_child(&random);
        col.add_child(&wrow);
        let mut lock = hbox(4);
        let mut indent = Control::new_alloc();
        indent.set_custom_minimum_size(Vector2::new(70.0, 0.0));
        lock.add_child(&indent);
        lock.add_child(&outlined(
            "Add #password to lock a world of your own.",
            theme::COL_DIM,
            8,
        ));
        col.add_child(&lock);
        let mut row = hbox(4);
        let host = wide_button("Host new world", 148.0);
        host.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_host());
        let mut join = wide_button("Join world", 148.0);
        join.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_join());
        row.add_child(&host);
        row.add_child(&join);
        col.add_child(&row);
        col.add_child(&outlined(
            "Friends join with the same server and world code.",
            theme::dim(),
            8,
        ));
        if failed.is_some() {
            col.add_child(&solo);
        }
        let back = wide_button("Back", 300.0);
        back.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.show_character_select());
        col.add_child(&back);
        panel.add_child(&col);
        center.add_child(&panel);
        root.add_child(&center);
        footer(&mut root);
        self.fe_set(FrontScreen::Play, root);
        if failed.is_none() {
            solo.call_deferred("grab_focus", &[]);
        } else if prefs::prompt_device() == Device::Gamepad {
            join.call_deferred("grab_focus", &[]);
        } else {
            // Most likely the address is wrong: the cursor stands behind it, Enter tries again.
            address.call_deferred("grab_focus", &[]);
        }
        self.address_edit = Some(address);
        speech::has_password(&mut world);
        self.world_edit = Some(world);
    }

    pub(super) fn read_play_fields(&mut self) {
        if let Some(e) = &self.address_edit {
            self.last_address = e.get_text().to_string().trim().to_owned();
        }
        if let Some(e) = &self.world_edit {
            self.last_world = e.get_text().to_string().trim().to_owned();
        }
        let (a, w) = (self.last_address.clone(), self.last_world.clone());
        prefs::update(|s| {
            s.play.address = a;
            s.play.world = w;
        });
    }

    pub(super) fn fe_solo(&mut self) {
        self.read_play_fields();
        self.save_character();
        self.fe.join_error = None;
        self.fe.screen = FrontScreen::None;
        self.start_session(None);
    }

    fn fe_host(&mut self) {
        let code =
            random_world_code(crate::nodes::now_secs().to_bits() ^ u64::from(std::process::id()));
        self.fe_new_code(code);
        self.fe_join();
    }

    /// Puts a new code into the world field; a password typed for it stays.
    fn fe_new_code(&mut self, code: String) {
        if let Some(e) = &mut self.world_edit {
            let typed = e.get_text().to_string();
            e.set_text(&world_page::with_new_code(&typed, &self.last_world, &code));
            speech::say_as("value", &code, speech::Priority::Focus);
        }
    }

    /// Goes on typing at the end of the world field (its password was missing or wrong).
    pub(super) fn fe_focus_world(&mut self) {
        if let Some(e) = &mut self.world_edit {
            let end = e.get_text().len() as i32;
            e.set_caret_column(end);
            // (After the focus the play menu gives its first button.)
            e.call_deferred("grab_focus", &[]);
        }
    }

    fn fe_join(&mut self) {
        self.read_play_fields();
        if world_page::password_of(&self.last_world)
            .is_some_and(|p| p.len() > world_page::MAX_PASSWORD)
        {
            let max = world_page::MAX_PASSWORD;
            self.join_failed(format!("A password has at most {max} characters"));
            return;
        }
        self.save_character();
        let url = if self.last_address.trim().is_empty() {
            DEFAULT_SERVER.to_owned()
        } else {
            // host:port -> ws://, https:// -> wss:// (same rules as the connector).
            crate::net::server_url(&self.last_address)
        };
        // (As typed: `store_identity` takes the password off the code.)
        self.begin_join(Trip::to_address(url, self.last_world.clone()));
    }
}
