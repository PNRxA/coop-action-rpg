//! Front end: title screen -> character select (save slots: create / customise / delete with
//! confirmation, level + paper-doll preview) -> play menu (solo, host or join a world by code
//! and server address, remembered in the settings) -> in game. The pause menu's "Return to
//! title" comes back here (`Game::show_menu`).
//!
//! Launch flags (`--solo`, `--connect=`, `--customise`, self-tests) skip all of this.
//! Screens are rebuilt on every change and grab focus deferred (see `menus.rs`).

use coop_protocol::{EquipSlot, normalize_player_name};
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{
    Button, ColorRect, Control, HBoxContainer, Label, LineEdit, PanelContainer, TextureRect,
    VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::{DEFAULT_SERVER, Game};
use crate::logic::prefs::random_world_code;
use crate::logic::profiles::ProfileInfo;
use crate::logic::world_page;
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::{glyphs, prefs, theme, ui};

/// The title in plain text: shown when the drawn logo is missing.
pub const GAME_TITLE: &str = "LANTERNS BELOW";
const MAX_SLOTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum FrontScreen {
    #[default]
    None,
    Title,
    Characters,
    Play,
    Creator,
    Settings,
}

/// Front-end state on `Game` (outside sessions).
#[derive(Default)]
pub(super) struct FrontState {
    pub screen: FrontScreen,
    /// Modal over the character select.
    pub modal: Option<Modal>,
    pub name_edit: Option<Gd<LineEdit>>,
    pub status: Option<Gd<Label>>,
    /// Rigs animated while a front-end screen is up.
    pub rigs: Vec<Gd<AppearanceRig>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Modal {
    NewCharacter,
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

fn outlined(text: &str, color: Color, size: i32) -> Gd<Label> {
    let mut l = label(text, "");
    l.add_theme_font_size_override("font_size", size);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_outline_color", theme::COL_INK);
    l.add_theme_constant_override("outline_size", 2);
    crate::nodes::theme::text_shadow(&mut l);
    l
}

fn wide_button(text: &str, w: f32) -> Gd<Button> {
    let mut b = ui::button(text);
    b.set_custom_minimum_size(Vector2::new(w, 18.0));
    b
}

fn vbox(sep: i32) -> Gd<VBoxContainer> {
    let mut v = VBoxContainer::new_alloc();
    v.add_theme_constant_override("separation", sep);
    v
}

fn hbox(sep: i32) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", sep);
    h
}

/// Full-screen root with the menu backdrop (dimmed by `dim`).
fn backdrop(dim: f32) -> Gd<Control> {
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

/// Footer hint: `[glyph] select  [glyph] back`.
fn footer(root: &mut Gd<Control>) {
    let mut h = hbox(10);
    h.set_position(Vector2::new(8.0, 344.0));
    h.add_child(&glyphs::ui_prompt(true, "select"));
    h.add_child(&glyphs::ui_prompt(false, "back"));
    root.add_child(&h);
}

fn rig_preview(look: &coop_protocol::Appearance, scale: f32, feet: Vector2) -> Gd<AppearanceRig> {
    let mut rig = AppearanceRig::new_alloc();
    rig.set_position(feet);
    rig.set_scale(Vector2::new(scale, scale));
    rig.bind_mut().set_appearance(look);
    rig
}

impl Game {
    fn fe_set(&mut self, screen: FrontScreen, root: Gd<Control>) {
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
            FrontScreen::Settings => self.settings_back(),
            _ => {}
        }
    }

    // -- title --------------------------------------------------------------------------------

    pub(super) fn show_title(&mut self) {
        crate::nodes::audio::music(Some(crate::logic::audio::Track::Title));
        crate::nodes::audio::ambience(false);
        crate::nodes::audio::stop_loops();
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
        let mut sub = outlined("a co-op descent", theme::COL_DIM, 8);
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
            .connect_other(&gd, |g: &mut Self| g.show_character_select());
        let settings = wide_button("Settings", 120.0);
        settings
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.show_settings());
        let quit = wide_button("Quit", 120.0);
        quit.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.quit_game());
        for b in [&play, &settings, &quit] {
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
            theme::COL_DIM,
            8,
        );
        ver.set_position(Vector2::new(640.0 - 4.0 - 160.0, 346.0));
        ver.set_size(Vector2::new(160.0, 10.0));
        ver.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        root.add_child(&ver);
        footer(&mut root);
        self.fe.modal = None;
        self.fe_set(FrontScreen::Title, root);
        let mut p = play;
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

    fn profiles(&self) -> Vec<ProfileInfo> {
        self.rpg
            .store
            .as_ref()
            .map(crate::logic::profiles::ProfileStore::list)
            .unwrap_or_default()
    }

    pub(super) fn show_character_select(&mut self) {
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
                    theme::COL_TEXT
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
            let mut dl = outlined(&detail, theme::COL_DIM, 8);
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
                g.fe.modal = Some(Modal::NewCharacter);
                g.show_character_select();
            });
        list.add_child(&new_b);
        let mut slots = outlined(
            &format!("{}/{MAX_SLOTS} slots", own.min(MAX_SLOTS)),
            theme::COL_DIM,
            8,
        );
        slots.set_horizontal_alignment(HorizontalAlignment::CENTER);
        list.add_child(&slots);
        root.add_child(&list);

        // Detail panel for the selected character.
        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(236.0, 44.0));
        panel.set_custom_minimum_size(Vector2::new(384.0, 270.0));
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
            theme::COL_TEXT,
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
            info.add_child(&outlined(&line, theme::COL_DIM, 8));
        }
        info.add_child(&outlined("Equipped", theme::COL_ACCENT, 10));
        let mut any = false;
        for slot in EquipSlot::ALL {
            if let Some(it) = c.equipment.get(&slot) {
                any = true;
                info.add_child(&outlined(
                    &it.display_name(),
                    theme::rarity_color(it.rarity),
                    8,
                ));
            }
        }
        if !any {
            info.add_child(&outlined("(nothing)", theme::COL_DIM, 8));
        }
        // The one a fresh install comes with: a new player shouldn't take it for the only choice.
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
        del.add_theme_color_override("font_color", theme::COL_BAD);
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
        match self.fe.modal.clone() {
            Some(Modal::NewCharacter) => {
                let (m, edit) = self.new_character_modal();
                root.add_child(&m);
                focus = edit.clone().upcast();
                self.fe.name_edit = Some(edit);
            }
            Some(Modal::ConfirmDelete(id)) => {
                let (m, cancel) = self.delete_modal(&id);
                root.add_child(&m);
                focus = cancel.upcast();
            }
            None => self.fe.name_edit = None,
        }
        self.fe_set(FrontScreen::Characters, root);
        focus.call_deferred("grab_focus", &[]);
    }

    fn modal_frame(title: &str) -> (Gd<Control>, Gd<VBoxContainer>) {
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
        col.add_child(&outlined(title, theme::COL_ACCENT, 10));
        panel.add_child(&col);
        center.add_child(&panel);
        shade.add_child(&center);
        (shade, col)
    }

    fn new_character_modal(&mut self) -> (Gd<Control>, Gd<LineEdit>) {
        let gd = self.to_gd();
        let (shade, mut col) = Self::modal_frame("New character");
        col.add_child(&outlined(
            "Name (you can change the look next)",
            theme::COL_DIM,
            8,
        ));
        let edit = ui::line_edit("", "name");
        let gd2 = gd.clone();
        edit.signals()
            .text_submitted()
            .connect_other(&gd2, |g: &mut Self, _t: GString| g.fe_create_confirm());
        col.add_child(&edit);
        let mut row = hbox(4);
        let create = wide_button("Create", 70.0);
        create
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_create_confirm());
        let cancel = wide_button("Cancel", 70.0);
        cancel
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.fe.modal = None;
                g.show_character_select();
            });
        row.add_child(&create);
        row.add_child(&cancel);
        col.add_child(&row);
        (shade, edit)
    }

    fn delete_modal(&mut self, id: &str) -> (Gd<Control>, Gd<Button>) {
        let gd = self.to_gd();
        let info = self.profiles().into_iter().find(|p| p.id == id);
        let what = info.map_or_else(
            || id.to_owned(),
            |p| format!("{} (Combat {})", p.name, p.level),
        );
        let (shade, mut col) = Self::modal_frame("Delete character?");
        col.add_child(&outlined(&what, theme::COL_TEXT, 10));
        col.add_child(&outlined(
            "Their level, gear and coins are lost for good.",
            theme::COL_BAD,
            8,
        ));
        let mut row = hbox(4);
        let mut del = wide_button("Delete", 70.0);
        del.add_theme_color_override("font_color", theme::COL_BAD);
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

    /// Creates the character named in the dialog and opens the look editor for it.
    pub(super) fn fe_create_confirm(&mut self) {
        let name = self
            .fe
            .name_edit
            .as_ref()
            .map(|e| e.get_text().to_string())
            .unwrap_or_default();
        let name = normalize_player_name(&name);
        self.fe.modal = None;
        if self.create_profile(&name).is_some() {
            self.fe.screen = FrontScreen::Creator;
            self.show_creator();
        } else {
            self.show_character_select();
        }
    }

    pub(super) fn fe_delete_confirm(&mut self, id: &str) {
        self.fe.modal = None;
        self.delete_profile(id);
        self.show_character_select();
    }

    // -- play menu ----------------------------------------------------------------------------

    /// A line under the play menu's buttons (a refused join says why there).
    pub(super) fn fe_status(&mut self, text: &str, bad: bool) {
        if let Some(l) = &mut self.fe.status
            && l.is_instance_valid()
        {
            l.set_text(text);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(300.0, 0.0));
            if bad {
                l.add_theme_color_override("font_color", theme::bad());
            }
        }
    }

    pub(super) fn show_play_menu(&mut self) {
        let gd = self.to_gd();
        let mut root = backdrop(0.55);
        let mut center = godot::classes::CenterContainer::new_alloc();
        center.set_size(Vector2::new(640.0, 360.0));
        let mut panel = PanelContainer::new_alloc();
        let mut col = vbox(5);
        col.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        col.add_child(&outlined(
            &format!(
                "Play as {} (Combat {})",
                self.character.name,
                crate::logic::social::shown_level(&self.character)
            ),
            theme::COL_ACCENT,
            10,
        ));
        let solo = wide_button("Solo", 300.0);
        solo.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_solo());
        col.add_child(&solo);
        col.add_child(&outlined("Online", theme::COL_ACCENT, 10));
        let address = ui::line_edit(&self.last_address, DEFAULT_SERVER);
        let mut world = ui::line_edit(&self.last_world, "world code");
        world.set_max_length(world_page::MAX_WORLD_FIELD as i32);
        col.add_child(&ui::row("Server", &address));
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
        let join = wide_button("Join world", 148.0);
        join.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_join());
        row.add_child(&host);
        row.add_child(&join);
        col.add_child(&row);
        let status = outlined(
            "Friends join with the same server and world code.",
            theme::COL_DIM,
            8,
        );
        col.add_child(&status);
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
        self.address_edit = Some(address);
        self.world_edit = Some(world);
        self.fe.status = Some(status);
        let mut s = solo;
        s.call_deferred("grab_focus", &[]);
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
        self.fe.screen = FrontScreen::None;
        self.start_session(None, String::new());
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
            self.fe_status(&format!("A password has at most {max} characters"), true);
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
        let world = self.last_world.clone();
        self.fe.screen = FrontScreen::None;
        self.start_session(Some(url), world);
    }
}
