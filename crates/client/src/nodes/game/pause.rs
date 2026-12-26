//! Pause / system menu (Esc / Start in game): resume, character, settings, help, "I'm stuck"
//! (`game/stuck.rs`), return to title, quit. Solo play pauses the simulation while it is open; in co-op the world keeps running
//! (`Game::sim_paused`).

use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CenterContainer, ColorRect, Control, HBoxContainer, Label, PanelContainer,
    VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::menus::Tab;
use super::{Game, Session};
use crate::logic::world_page::code_of;
use crate::nodes::{glyphs, theme, ui};

const DEV_ENTRY: &str = "Developer tools";
const ACCESS_ENTRY: &str = "Accessibility";
const STUCK_ENTRY: &str = "I'm stuck";
const HELP_ENTRY: &str = "Help";
const PHOTO_ENTRY: &str = "Photo mode";
/// Width of the rows (and of what is written under one).
const ROW_W: f32 = 150.0;

pub(super) struct PauseMenu {
    root: Gd<Control>,
    /// "Developer tools" (hidden while they are off).
    dev: Option<Gd<Button>>,
    /// "I'm stuck", the line under it, and what that says now.
    stuck: Option<(Gd<Button>, Gd<Label>)>,
    stuck_note: Option<Result<String, &'static str>>,
    /// "Accessibility", and whether it opened the settings (Back returns to it).
    access: Option<Gd<Button>>,
    by_access: bool,
    /// Settings opened from here (the panel is hidden meanwhile).
    pub in_settings: bool,
    /// Help opened from here (`game/hints.rs`).
    pub in_help: bool,
}

impl PauseMenu {
    pub(super) fn hide_panel(&mut self, hidden: bool) {
        self.root.set_visible(!hidden);
    }
}

impl Game {
    pub(super) fn pause_is_open(&self) -> bool {
        self.pause.is_some()
    }

    pub(super) fn open_pause(&mut self) {
        if self.session.is_none() || self.pause.is_some() {
            return;
        }
        self.close_menu();
        let gd = self.to_gd();
        let solo = !self.session.as_ref().is_some_and(Self::world_page_offered);

        let mut root = Control::new_alloc();
        root.set_name("PauseMenu");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(
            theme::COL_SHADE,
            if solo { 0.6 } else { 0.35 },
        ));
        dim.set_size(Vector2::new(640.0, 360.0));
        dim.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&dim);
        let mut center = CenterContainer::new_alloc();
        center.set_size(Vector2::new(640.0, 360.0));
        let mut panel = PanelContainer::new_alloc();
        let mut col = VBoxContainer::new_alloc();
        // (Online there are more rows: they stand closer.)
        col.add_theme_constant_override("separation", if solo { 4 } else { 2 });
        col.set_custom_minimum_size(Vector2::new(ROW_W, 0.0));
        let mut title = Label::new_alloc();
        title.set_text(if solo { "Paused" } else { "Menu" });
        title.set_theme_type_variation("TitleLabel");
        title.set_horizontal_alignment(HorizontalAlignment::CENTER);
        col.add_child(&title);
        if !solo {
            let mut note = Label::new_alloc();
            note.set_text("The world keeps running!");
            note.set_theme_type_variation("DimLabel");
            note.add_theme_color_override("font_color", theme::bad());
            note.set_horizontal_alignment(HorizontalAlignment::CENTER);
            col.add_child(&note);
        }
        let mut first: Option<Gd<Button>> = None;
        type Item = (&'static str, fn(&mut Game));
        // Lost the connection to a server (and not rejected by it): offer to join again.
        let again = self.session.as_ref().and_then(Self::online_again);
        let dropped = again.is_some();
        let mut items: Vec<Item> = vec![("Resume", |g| g.close_pause())];
        if self.session.as_ref().is_some_and(|s| s.coop.duel.on()) {
            items.push(("Give up the duel", |g| {
                g.close_pause();
                if let Some(mut s) = g.session.take() {
                    g.duel_give_up(&mut s, "asked to");
                    g.session = Some(s);
                }
            }));
        }
        if let Some(a) = again {
            items.push((a.label(), |g| g.pause_reconnect()));
        }
        if !solo {
            items.push(("Party", |g| {
                g.close_pause();
                if let Some(mut s) = g.session.take() {
                    g.party_window_open(&mut s);
                    g.session = Some(s);
                }
            }));
            items.push(("World", |g| {
                g.close_pause();
                if let Some(mut s) = g.session.take() {
                    g.world_page_open(&mut s, false);
                    g.session = Some(s);
                }
            }));
            // (A gamepad has no button left for it.)
            items.push(("Chat", |g| {
                g.close_pause();
                if let Some(s) = &mut g.session {
                    Self::open_chat(s);
                }
            }));
        }
        if !dropped && self.dusk_offered() {
            items.push(("Darker worlds", |g| {
                g.close_pause();
                g.dusk_page_open();
            }));
        }
        // (One half of a gamepad has no button left for it either. With "Reconnect" there is no
        // room for another row.)
        if !dropped
            && self.character.music.at_hand().is_some()
            && matches!(
                crate::nodes::prefs::prompt_how("instrument"),
                crate::logic::bindings::Prompt::ViaPause(_)
            )
        {
            items.push(("Instrument", |g| {
                g.close_pause();
                if let Some(s) = &mut g.session {
                    s.music.ask = true;
                }
            }));
        }
        items.extend::<[Item; 8]>([
            ("Character", |g| {
                g.close_pause();
                g.open_menu(Tab::Character);
            }),
            ("Settings", |g| g.pause_settings()),
            (ACCESS_ENTRY, |g| {
                g.access_show();
                g.pause_settings();
                if let Some(p) = &mut g.pause {
                    p.by_access = true;
                }
            }),
            (HELP_ENTRY, |g| g.open_help()),
            (STUCK_ENTRY, |g| g.stuck_go()),
            (DEV_ENTRY, |g| {
                g.close_pause();
                g.dev_open(crate::nodes::dev_input::Tool::Menu);
            }),
            ("Return to title", |g| g.return_to_title()),
            ("Quit game", |g| g.quit_game()),
        ]);
        let mut dev = None;
        let mut access = None;
        let mut stuck = None;
        let mut help: Option<Gd<Button>> = None;
        for (text, f) in items {
            let mut b = ui::button(text);
            b.set_custom_minimum_size(Vector2::new(ROW_W, 18.0));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| f(g));
            if text == HELP_ENTRY {
                // (Side by side: online there is no room for one row more.)
                let half = Vector2::new((ROW_W - 4.0) / 2.0, 18.0);
                let mut photo = ui::button(PHOTO_ENTRY);
                photo
                    .signals()
                    .pressed()
                    .connect_other(&gd, |g: &mut Self| {
                        g.close_pause();
                        g.photo_open();
                    });
                let mut both = HBoxContainer::new_alloc();
                both.add_theme_constant_override("separation", 4);
                for h in [&mut b, &mut photo] {
                    h.set_custom_minimum_size(half);
                    h.set_h_size_flags(SizeFlags::EXPAND_FILL);
                    both.add_child(&*h);
                }
                col.add_child(&both);
                help = Some(b.clone());
            } else {
                col.add_child(&b);
            }
            if text == DEV_ENTRY {
                b.set_visible(self.dev_enabled());
                dev = Some(b.clone());
            }
            if text == ACCESS_ENTRY {
                access = Some(b.clone());
            }
            if text == STUCK_ENTRY {
                // Where it leads, or why not now: always room for two lines.
                let mut note = Label::new_alloc();
                note.set_theme_type_variation("DimLabel");
                note.set_horizontal_alignment(HorizontalAlignment::CENTER);
                note.set_autowrap_mode(AutowrapMode::WORD_SMART);
                note.set_custom_minimum_size(Vector2::new(ROW_W, 20.0));
                col.add_child(&note);
                stuck = Some((b.clone(), note));
            }
            if first.is_none() {
                first = Some(b);
            }
        }
        let mut hint = glyphs::prompt_row("menu", "resume", theme::dim());
        hint.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        col.add_child(&hint);
        panel.add_child(&col);
        center.add_child(&panel);
        root.add_child(&center);
        if let Some(layer) = &mut self.ui_layer {
            layer.add_child(&root);
        }
        // (Up and down go by Help, the photo mode is beside it.)
        if let (Some(h), Some(above), Some((below, _))) = (&help, &mut access, &mut stuck) {
            let (down, up) = (above.get_path_to(h), below.get_path_to(h));
            above.set_focus_neighbor(Side::BOTTOM, &down);
            below.set_focus_neighbor(Side::TOP, &up);
        }
        if let Some(mut b) = first {
            b.call_deferred("grab_focus", &[]);
        }
        crate::nodes::audio::play(crate::logic::audio::ev::INVENTORY_OPEN);
        godot_print!("[ui] pause menu opened (solo={solo})");
        self.pause = Some(PauseMenu {
            root,
            dev,
            access,
            by_access: false,
            stuck,
            stuck_note: None,
            in_settings: false,
            in_help: false,
        });
        self.pause_stuck_refresh();
    }

    /// Keeps the "I'm stuck" row up to date (in co-op the world runs on behind the menu).
    fn pause_stuck_refresh(&mut self) {
        let note = self.stuck_note();
        let Some(p) = &mut self.pause else { return };
        if p.stuck_note.as_ref() == Some(&note) {
            return;
        }
        if let Some((b, l)) = &mut p.stuck {
            b.set_disabled(note.is_err());
            match &note {
                Ok(to) => {
                    l.set_text(to);
                    l.remove_theme_color_override("font_color");
                }
                Err(why) => {
                    l.set_text(*why);
                    l.add_theme_color_override("font_color", theme::bad());
                }
            }
            godot_print!("[stuck] row: {note:?}");
        }
        p.stuck_note = Some(note);
    }

    pub(super) fn close_pause(&mut self) {
        if let Some(mut p) = self.pause.take() {
            p.root.queue_free();
            if p.in_settings || p.in_help {
                self.hint.help_open = false;
                self.clear_ui();
            }
            crate::nodes::audio::play(crate::logic::audio::ev::INVENTORY_CLOSE);
            godot_print!("[ui] pause menu closed");
        }
    }

    pub(super) fn pause_settings(&mut self) {
        if let Some(p) = &mut self.pause {
            p.in_settings = true;
            p.root.set_visible(false);
        }
        self.show_settings();
    }

    /// Back from the settings screen opened in the pause menu.
    pub(super) fn pause_settings_closed(&mut self) {
        self.clear_ui();
        let dev = self.dev_enabled();
        if let Some(p) = &mut self.pause {
            if let Some(b) = &mut p.dev {
                b.set_visible(dev);
            }
            p.in_settings = false;
            p.root.set_visible(true);
            // Focus the button we came from, or the first one.
            if std::mem::take(&mut p.by_access)
                && let Some(b) = &mut p.access
            {
                b.call_deferred("grab_focus", &[]);
            } else if let Some(mut b) = p
                .root
                .find_child_ex("*Button*")
                .recursive(true)
                .owned(false)
                .done()
                .and_then(|n| n.try_cast::<Button>().ok())
            {
                b.call_deferred("grab_focus", &[]);
            }
        }
        self.refresh_feel();
    }

    /// Ends the offline session and joins the same server and world again (the character
    /// is saved in between, like returning to the title and joining).
    pub(super) fn pause_reconnect(&mut self) {
        let Some(trip) = self.session.as_ref().and_then(Session::trip) else {
            return;
        };
        godot_print!(
            "[ui] reconnect to {trip:?} world '{}'",
            code_of(&trip.world)
        );
        self.close_pause();
        self.reconnect = Some(trip);
        self.rpg.quit_requested = true;
    }

    pub(super) fn return_to_title(&mut self) {
        godot_print!("[ui] return to title");
        self.close_pause();
        self.rpg.quit_requested = true;
    }

    /// Esc / Start while the pause menu is open. Returns true if it handled the frame.
    pub(super) fn pause_hotkeys(&mut self) -> bool {
        let Some(p) = &self.pause else {
            return false;
        };
        let i = godot::classes::Input::singleton();
        let back = i.is_action_just_pressed("menu") || i.is_action_just_pressed("ui_cancel");
        if p.in_help {
            if back {
                self.help_back();
            }
        } else if p.in_settings {
            if back && !crate::nodes::prefs::capture_guard() {
                self.settings_back();
            }
        } else if back {
            self.close_pause();
        } else {
            self.pause_stuck_refresh();
        }
        true
    }

    /// Re-reads feel settings into the running session (hit-stop scale).
    pub(super) fn refresh_feel(&mut self) {
        if let Some(s) = &mut self.session {
            s.combat.tuning.hitstop = super::combat::load_tuning().hitstop;
        }
    }
}
