//! The play menu: solo, or with friends (docs/HOST_ONLINE.md). A chooser with a page behind each way
//! into a world with others: hosting our own, joining with a code, joining by a server's address.
//! The first two are only there if the game knows an online server ([`Game::online_offered`]).
//!
//! Setting out and waiting is `game/joining.rs`. When it fails the player comes back to the page
//! they set out from ([`Way`]): why on top, what they typed as it was, and solo as a choice.

use godot::classes::control::SizeFlags;
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CheckBox, Control, DisplayServer, Label, LineEdit, PanelContainer, VBoxContainer,
};
use godot::prelude::*;

use super::frontend::{
    FrontScreen, backdrop, footer, hbox, outlined, types_at_once, vbox, wide_button,
};
use super::online::Failed;
use super::{DEFAULT_SERVER, Game};
use crate::logic::bindings::Device;
use crate::logic::online::{self, LIKE_THIS, Target, Trip, Typed, read_code};
use crate::logic::online_page as words;
use crate::logic::prefs::{OnlinePrefs, random_world_code};
use crate::logic::world_page;
use crate::nodes::{notices, prefs, speech, theme, ui};

/// Width of the pages' contents.
const WIDTH: f32 = 300.0;

/// The ways into a world with others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Way {
    #[default]
    Address,
    Code,
    Host,
}

impl Way {
    pub(super) fn of(target: &Target) -> Self {
        match target {
            Target::Address(_) => Way::Address,
            Target::Code(_) => Way::Code,
            Target::Own => Way::Host,
        }
    }
}

/// The controls of the page to join with a code.
pub(super) struct CodePage {
    code: Gd<LineEdit>,
    world: Option<Gd<LineEdit>>,
    note: Gd<Label>,
    /// "Go to the server address".
    to_address: Gd<Button>,
    hide: HideBox,
}

/// *Hide my IP address*, and under it who can see whose.
#[derive(Clone)]
struct HideBox {
    tick: Gd<CheckBox>,
    note: Gd<Label>,
}

impl HideBox {
    fn say(&self) {
        speech::note(&self.note.get_text().to_string());
    }
}

/// A sentence on a page, as wide as it.
pub(super) fn sentence(text: &str, color: Color, w: f32) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    theme::body_text(&mut l);
    l.add_theme_color_override("font_color", color);
    l.set_autowrap_mode(AutowrapMode::WORD_SMART);
    l.set_custom_minimum_size(Vector2::new(w, 0.0));
    l
}

/// A page in the middle of the menu's backdrop: its root and the column to fill.
fn page(title: &str) -> (Gd<Control>, Gd<VBoxContainer>) {
    let mut root = backdrop(0.55);
    let mut center = godot::classes::CenterContainer::new_alloc();
    center.set_size(Vector2::new(640.0, 360.0));
    let mut panel = PanelContainer::new_alloc();
    let mut col = vbox(5);
    col.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
    let mut head = outlined(title, theme::COL_ACCENT, 10);
    speech::title(&mut head);
    col.add_child(&head);
    panel.add_child(&col);
    center.add_child(&panel);
    root.add_child(&center);
    footer(&mut root);
    (root, col)
}

/// Goes on typing at the end of `e` (after the focus the page gives its first button).
fn write_on(e: &mut Gd<LineEdit>) {
    e.set_select_all_on_focus(false);
    let end = e.get_text().len() as i32;
    e.set_caret_column(end);
    e.call_deferred("grab_focus", &[]);
    // (Enter has ended the typing, and a field that has the focus already does not start it anew.)
    if prefs::prompt_device() == Device::Keyboard {
        e.call_deferred("edit", &[]);
    }
}

impl Game {
    /// A button of a page.
    fn page_button(
        &self,
        col: &mut Gd<VBoxContainer>,
        text: &str,
        f: impl FnMut(&mut Self) + 'static,
    ) -> Gd<Button> {
        let b = wide_button(text, WIDTH);
        let gd = self.to_gd();
        b.signals().pressed().connect_other(&gd, f);
        col.add_child(&b);
        b
    }

    /// The box to hide our address, with who can see whose under it (`note`); `keep` remembers it.
    fn hide_box(
        &self,
        col: &mut Gd<VBoxContainer>,
        on: bool,
        note: fn(bool) -> &'static str,
        keep: fn(&mut OnlinePrefs, bool),
    ) -> HideBox {
        let gd = self.to_gd();
        let b = HideBox {
            tick: ui::check(words::HIDE_ADDRESS, on),
            note: sentence(note(on), theme::dim(), WIDTH),
        };
        let said = b.clone();
        b.tick
            .signals()
            .focus_entered()
            .connect_other(&gd, move |_: &mut Self| said.say());
        let mut shown = b.clone();
        b.tick
            .signals()
            .toggled()
            .connect_other(&gd, move |g: &mut Self, on: bool| {
                godot_print!("[frontend] {:?}: hide our address: {on}", g.fe.way);
                prefs::update(|p| keep(&mut p.online, on));
                shown.note.set_text(note(on));
                shown.say();
            });
        col.add_child(&b.tick);
        col.add_child(&b.note);
        b
    }

    fn page_title(&self) -> String {
        format!(
            "Play as {} (Combat {})",
            self.character.name,
            crate::logic::social::shown_level(&self.character)
        )
    }

    /// Whether *Host online* and *Join with code* are there at all.
    pub(super) fn online_offered(&self) -> bool {
        super::ui_tour::fake(|f| f.online_server) || self.online_address().offered()
    }

    pub(super) fn show_play_menu(&mut self) {
        self.show_play_menu_at(None);
    }

    /// The chooser; `from`: with the focus on the way one comes back from.
    fn show_play_menu_at(&mut self, from: Option<Way>) {
        self.play_menu_forget();
        let (root, mut col) = page(&self.page_title());
        let solo = self.page_button(&mut col, "Solo", Self::fe_solo);
        let (mut host, mut code) = (None, None);
        col.add_child(&outlined("With friends", theme::COL_ACCENT, 10));
        if self.online_offered() {
            host = Some(self.page_button(&mut col, "Host online", |g| {
                g.play_menu_go(Way::Host);
            }));
            col.add_child(&sentence(
                "Your computer runs the world. Friends join with a code.",
                theme::dim(),
                WIDTH,
            ));
            code = Some(self.page_button(&mut col, "Join with code", |g| {
                g.play_menu_go(Way::Code);
            }));
        }
        let address = self.page_button(&mut col, "Join by server address", |g| {
            g.play_menu_go(Way::Address);
        });
        self.page_button(&mut col, "Back", Self::show_character_select);
        self.fe_set(FrontScreen::Play, root);
        let at = match from {
            None => None,
            Some(Way::Host) => host,
            Some(Way::Code) => code,
            Some(Way::Address) => Some(address),
        };
        at.unwrap_or(solo).call_deferred("grab_focus", &[]);
    }

    /// Nothing is wrong any more, and nobody needs yesterday's code.
    fn play_menu_forget(&mut self) {
        self.fe.join_error = None;
        self.online_note_failed(None);
        self.fe.code.clear();
        self.fe.code_world.clear();
        self.fe.code_left = None;
        self.fe.code_hides = None;
        self.fe.code_page = None;
        self.address_edit = None;
        self.world_edit = None;
    }

    /// Back from a page to the chooser.
    pub(super) fn play_menu_back(&mut self) {
        if self.address_edit.is_some() {
            self.read_play_fields();
        }
        self.show_play_menu_at(Some(self.fe.way));
    }

    fn play_menu_go(&mut self, way: Way) {
        self.fe.way = way;
        match way {
            Way::Address => self.show_address_page(),
            Way::Code => self.show_code_page(),
            Way::Host => self.show_host_page(),
        }
    }

    fn fe_host_online(&mut self, keep: bool) {
        self.save_character();
        self.online_host(keep);
    }

    /// The page one set out from: why there is no game is on it, if that is known.
    pub(super) fn show_way_page(&mut self) {
        match self.fe.way {
            Way::Address => self.show_address_page(),
            Way::Code => self.show_code_page(),
            Way::Host if self.fe.join_error.is_some() => self.show_host_failed(),
            Way::Host => self.show_host_page(),
        }
    }

    // -- with a code --------------------------------------------------------------------------

    pub(super) fn show_code_page(&mut self) {
        let gd = self.to_gd();
        let failed = self.fe.join_error.clone();
        let (asks_world, password) = self
            .online_failed()
            .map_or((false, false), |f| (f.asks_world, f.password));
        let (root, mut col) = page("Join with code");
        if let Some(text) = &failed {
            col.add_child(&sentence(text, theme::bad(), WIDTH));
        }
        let mut code = ui::line_edit(&self.fe.code, "7K3M-QX9D");
        code.set_h_size_flags(SizeFlags::EXPAND_FILL);
        code.set_custom_minimum_size(Vector2::new(100.0, 0.0));
        // (Pasted with dashes and spaces; and an address is to be recognised.)
        code.set_max_length(80);
        let paste = ui::button("Paste");
        paste
            .signals()
            .pressed()
            .connect_other(&gd, Self::fe_paste_code);
        let mut row = ui::row("Code", &code);
        row.add_child(&paste);
        col.add_child(&row);
        let note = sentence(LIKE_THIS, theme::dim(), WIDTH);
        col.add_child(&note);
        let to_address = self.page_button(&mut col, "Join by this server address", |g| {
            if let Typed::Address(a) = read_code(&g.fe_read_code()) {
                g.last_address = a;
                g.fe.join_error = None;
                g.online_note_failed(None);
                g.fe.way = Way::Address;
                g.show_address_page();
            }
        });
        let mut world = None;
        if asks_world || !self.fe.code_world.is_empty() {
            let mut e = ui::line_edit(&self.fe.code_world, "world code");
            e.set_max_length(world_page::MAX_WORLD_FIELD as i32);
            speech::has_password(&mut e);
            col.add_child(&ui::row("World code", &e));
            col.add_child(&sentence(
                "If it has a password, add #password.",
                theme::dim(),
                WIDTH,
            ));
            world = Some(e);
        }
        for e in [Some(&code), world.as_ref()].into_iter().flatten() {
            types_at_once(e);
            e.clone().set_select_all_on_focus(failed.is_none());
            let field = e.clone();
            e.signals()
                .text_submitted()
                .connect_other(&gd, move |g: &mut Self, _t: GString| {
                    // (Done on the on-screen keyboard: the button is next.)
                    if crate::nodes::osk::outcome(&field).is_none() {
                        g.fe_join_code();
                    }
                });
        }
        code.signals()
            .text_changed()
            .connect_other(&gd, |g: &mut Self, _t: GString| g.fe_code_note(false));
        let hide = self.hide_box(
            &mut col,
            prefs::get().online.hide_joining,
            |on| words::guest_address_note(on, false),
            |p, on| p.hide_joining = on,
        );
        let mut join = self.page_button(&mut col, "Join", Self::fe_join_code);
        if failed.is_some() {
            self.page_button(&mut col, "Play solo instead", Self::fe_solo);
        }
        self.page_button(&mut col, "Back", Self::play_menu_back);
        self.fe_set(FrontScreen::Code, root);
        match &mut world {
            Some(w) if asks_world || password => write_on(w),
            _ if failed.is_some() && prefs::prompt_device() == Device::Gamepad => {
                join.call_deferred("grab_focus", &[]);
            }
            _ if failed.is_some() => write_on(&mut code),
            _ => {
                code.call_deferred("grab_focus", &[]);
            }
        }
        self.fe.code_page = Some(CodePage {
            code,
            world,
            note,
            to_address,
            hide: hide.clone(),
        });
        self.fe_code_note(false);
        // (Enter in the field joins: whoever can't see the box has heard of it.)
        hide.say();
    }

    /// What was typed, kept for when the page is shown again.
    fn fe_read_code(&mut self) -> String {
        if let Some(p) = &self.fe.code_page {
            self.fe.code = p.code.get_text().to_string().trim().to_owned();
            if let Some(w) = &p.world {
                self.fe.code_world = w.get_text().to_string().trim().to_owned();
            }
        }
        if let Typed::Code(c) = read_code(&self.fe.code) {
            notices::keep_secret(&self.fe.code);
            notices::keep_secret(&c);
        }
        self.fe.code.clone()
    }

    /// Whether what stands in the field can be a code (`done`: is one), said under it.
    fn fe_code_note(&mut self, done: bool) {
        let note = words::code_note(&self.fe_read_code(), done);
        let Some(p) = &mut self.fe.code_page else {
            return;
        };
        if done && note.wrong {
            speech::say_as("status", &note.text, speech::Priority::Important);
        }
        let color = if note.wrong {
            theme::bad()
        } else {
            theme::dim()
        };
        p.note.set_text(&note.text);
        p.note.add_theme_color_override("font_color", color);
        p.to_address.set_visible(note.address.is_some());
        self.fe_code_hide();
    }

    /// The box as it is for the code in the field: the player's own choice, or, if its host is
    /// known to hide everybody's address, ticked and locked. (Their choice stays what it was.)
    fn fe_code_hide(&mut self) {
        let locked = match read_code(&self.fe.code) {
            Typed::Code(c) => self.online_known_to_hide(&c),
            _ => false,
        };
        let on = locked || prefs::get().online.hide_joining;
        if let Some(CodePage { hide, .. }) = &mut self.fe.code_page {
            hide.tick.set_pressed_no_signal(on);
            let news = hide.tick.is_disabled() != locked;
            hide.tick.set_disabled(locked);
            hide.note.set_text(words::guest_address_note(on, locked));
            if news {
                hide.say();
            }
        }
    }

    fn fe_paste_code(&mut self) {
        let text = DisplayServer::singleton().clipboard_get().to_string();
        let line = text.lines().find(|l| !l.trim().is_empty());
        let Some(p) = &mut self.fe.code_page else {
            return;
        };
        let Some(line) = line else {
            p.note.set_text("There is no text to paste.");
            p.note.add_theme_color_override("font_color", theme::dim());
            speech::say_as(
                "status",
                "There is no text to paste",
                speech::Priority::Normal,
            );
            return;
        };
        p.code
            .set_text(&line.trim().chars().take(80).collect::<String>());
        // (Setting it tells nobody.)
        self.fe_code_note(false);
    }

    fn fe_join_code(&mut self) {
        let typed = self.fe_read_code();
        if !matches!(read_code(&typed), Typed::Code(_)) {
            self.fe_code_note(true);
            if let Some(p) = &mut self.fe.code_page {
                write_on(&mut p.code);
            }
            return;
        }
        let world = &self.fe.code_world;
        let world = online::world_with_code(&typed, world, self.fe.code_left.as_ref()).to_owned();
        self.save_character();
        if let Err(why) = self.online_join(&typed, &world) {
            self.join_failed(why, None);
        }
    }

    // -- our own world ------------------------------------------------------------------------

    /// Before hosting: whether to hide our address, and the start.
    pub(super) fn show_host_page(&mut self) {
        let (root, mut col) = page("Host online");
        let hide = self.hide_box(
            &mut col,
            prefs::get().online.hide_hosting,
            words::host_address_note,
            |p, on| p.hide_hosting = on,
        );
        if self.dev_wanted() {
            let who = self.online_dev_then();
            let mut dev = self.page_button(&mut col, &words::dev_button(who), move |g| {
                g.online_let_dev(who.next());
                g.show_host_page();
                if let Some(mut b) = g.fe.dev_button.take() {
                    b.call_deferred("grab_focus", &[]);
                }
            });
            speech::value(&mut dev, words::dev_note(who));
            self.fe.dev_button = Some(dev);
            col.add_child(&sentence(words::dev_note(who), theme::dim(), WIDTH));
        }
        let mut start = self.page_button(&mut col, "Start hosting", |g| g.fe_host_online(true));
        self.page_button(&mut col, "Back", Self::play_menu_back);
        self.fe_set(FrontScreen::Host, root);
        hide.say();
        start.call_deferred("grab_focus", &[]);
    }

    /// It could not be opened: why, and what one can do.
    pub(super) fn show_host_failed(&mut self) {
        let cant_keep = self.online_failed().is_some_and(|f| f.cant_keep);
        let text = self.fe.join_error.clone().unwrap_or_default();
        let (root, mut col) = page("Host online");
        col.add_child(&sentence(&text, theme::bad(), WIDTH));
        if cant_keep {
            col.add_child(&sentence(words::NOT_KEPT, theme::text(), WIDTH));
        }
        let mut again = self.page_button(&mut col, "Try again", |g| g.fe_host_online(true));
        if cant_keep {
            self.page_button(&mut col, "Host without keeping it", |g| {
                g.fe_host_online(false);
            });
        }
        self.page_button(&mut col, "Play solo instead", Self::fe_solo);
        self.page_button(&mut col, "Back", Self::play_menu_back);
        self.fe_set(FrontScreen::HostFailed, root);
        again.call_deferred("grab_focus", &[]);
    }

    // -- by address ---------------------------------------------------------------------------

    /// A server's address and a world's code. After a server that could not be joined: what went
    /// wrong, both as they were, and solo as a choice.
    pub(super) fn show_address_page(&mut self) {
        let gd = self.to_gd();
        let failed = self.fe.join_error.clone();
        let password = self.online_failed().is_some_and(|f| f.password);
        let (root, mut col) = page("Join by server address");
        if let Some(text) = &failed {
            col.add_child(&sentence(text, theme::bad(), WIDTH));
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
        let new = wide_button("New world here", 148.0);
        new.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_new_world());
        let mut join = wide_button("Join world", 148.0);
        join.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_join());
        row.add_child(&new);
        row.add_child(&join);
        col.add_child(&row);
        col.add_child(&outlined(
            "Friends join with the same server and world code.",
            theme::dim(),
            8,
        ));
        if failed.is_some() {
            self.page_button(&mut col, "Play solo instead", Self::fe_solo);
        }
        self.page_button(&mut col, "Back", Self::play_menu_back);
        self.fe_set(FrontScreen::Address, root);
        if password {
            // (It was missing or wrong.)
            write_on(&mut world);
        } else if prefs::prompt_device() == Device::Gamepad {
            join.call_deferred("grab_focus", &[]);
        } else {
            // After a failure the address is most likely wrong: the cursor stands behind it, Enter
            // tries again.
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
        self.play_menu_forget();
        self.fe.way = Way::default();
        self.fe.screen = FrontScreen::None;
        self.start_session(None);
    }

    fn fe_new_world(&mut self) {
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

    fn fe_join(&mut self) {
        self.read_play_fields();
        let url = if self.last_address.trim().is_empty() {
            DEFAULT_SERVER.to_owned()
        } else {
            // host:port -> ws://, https:// -> wss:// (same rules as the connector).
            crate::net::server_url(&self.last_address)
        };
        // (As typed: `store_greeting` takes the password off the code.)
        let trip = Trip::to_address(url, self.last_world.clone());
        if world_page::password_of(&self.last_world)
            .is_some_and(|p| p.len() > world_page::MAX_PASSWORD)
        {
            let max = world_page::MAX_PASSWORD;
            let text = format!("A password has at most {max} characters");
            return self.join_failed(text, Some(Failed::at(trip)));
        }
        self.save_character();
        self.begin_join(trip);
    }
}
