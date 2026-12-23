//! Making a new character: a name (this screen), then the look (the dressing room), then play. Both
//! open filled in by chance (`logic/first_look.rs`), so pressing on is enough for somebody of
//! one's own. Nothing is saved until **Done** in the dressing room: backing out leaves no trace,
//! and what was picked so far is still there one step back.
//!
//! The first Play of a fresh install starts here and ends at the play menu; "+ New character"
//! starts and ends at the character select.

use godot::classes::{ColorRect, Control, InputEvent, InputEventMouseButton, LineEdit};
use godot::global::MouseButton;
use godot::prelude::*;

use super::Game;
use super::frontend::{
    FrontScreen, backdrop, footer, hbox, modal_frame, outlined, rig_preview, types_at_once, vbox,
    wide_button,
};
use crate::logic::bindings::Device;
use crate::logic::character::Character;
use crate::logic::first_look::{self, fresh_seed};
use crate::logic::loot::Rng;
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::{prefs, speech, theme, ui};

/// A character in the making (not saved anywhere yet).
pub(super) struct NewCharacter {
    character: Character,
    /// The name offered last: what an empty field means.
    offered: String,
    /// The first Play of a fresh install: on to the play menu, back to the title.
    first: bool,
    /// The character that was selected before.
    before: Option<String>,
    rng: Rng,
    edit: Option<Gd<LineEdit>>,
    rig: Option<Gd<AppearanceRig>>,
}

impl Game {
    /// "Play" on the title: a fresh install makes its first character.
    pub(super) fn fe_play(&mut self) {
        if self.profiles().is_empty() {
            self.fe_new_character(true);
        } else {
            self.show_character_select();
        }
    }

    /// Starts a new character with a name and a look by chance.
    pub(super) fn fe_new_character(&mut self, first: bool) {
        self.fe.new = Some(NewCharacter {
            character: Character::new(""),
            offered: String::new(),
            first,
            before: None,
            rng: Rng::new(fresh_seed()),
            edit: None,
            rig: None,
        });
        self.fe_new_name();
        self.fe_new_look();
        self.show_new_character();
    }

    /// Another name (into the field, when it is on screen).
    fn fe_new_name(&mut self) {
        let taken: Vec<String> = self.profiles().into_iter().map(|p| p.name).collect();
        let Some(n) = &mut self.fe.new else { return };
        let mut taken = taken;
        taken.push(n.offered.clone());
        n.offered = first_look::name(&mut n.rng, &taken);
        n.character.name = n.offered.clone();
        if let Some(e) = &mut n.edit {
            e.set_text(&n.offered);
            speech::say_as("value", &n.offered, speech::Priority::Focus);
        }
        godot_print!("[creator] name offered: {}", n.offered);
    }

    /// Another look.
    fn fe_new_look(&mut self) {
        let Some(n) = &mut self.fe.new else { return };
        first_look::dress(&mut n.rng, &mut n.character);
        let look = n.character.effective_appearance();
        if let Some(r) = &mut n.rig {
            r.bind_mut().set_appearance(&look);
        }
    }

    /// The dressing room's "Randomise" for a character in the making: another whole look.
    pub(super) fn fe_new_reroll(&mut self, draft: &mut Character) {
        if let Some(n) = &mut self.fe.new {
            first_look::dress(&mut n.rng, draft);
        }
    }

    /// The first page: name, a first sight of the look, other ones.
    pub(super) fn show_new_character(&mut self) {
        let gd = self.to_gd();
        let Some(n) = &self.fe.new else {
            return self.show_title();
        };
        let (name, look, first) = (
            n.character.name.clone(),
            n.character.effective_appearance(),
            n.first,
        );
        let mut root = backdrop(0.55);
        let (mut shade, mut col) = modal_frame(if first {
            "Your first character"
        } else {
            "New character"
        });
        let mut body = hbox(8);
        let mut stage = Control::new_alloc();
        stage.set_custom_minimum_size(Vector2::new(110.0, 124.0));
        let mut floor = ColorRect::new_alloc();
        floor.set_color(theme::alpha(theme::COL_SHADE, 0.35));
        floor.set_position(Vector2::new(25.0, 114.0));
        floor.set_size(Vector2::new(60.0, 4.0));
        stage.add_child(&floor);
        let rig = rig_preview(&look, 3.0, Vector2::new(55.0, 116.0));
        stage.add_child(&rig);
        body.add_child(&stage);

        let mut right = vbox(5);
        right.add_child(&outlined("Name", theme::COL_TEXT, 10));
        let mut edit = ui::line_edit(&name, "name");
        edit.set_max_length(coop_protocol::MAX_NAME_LEN as i32);
        types_at_once(&edit);
        // Whatever way the field gets the focus, the first letter typed replaces the name.
        edit.set_select_all_on_focus(true);
        edit.signals()
            .text_submitted()
            .connect_other(&gd, |g: &mut Self, _t: GString| g.fe_create_confirm());
        // It opens focused, and a click into a focused field would only place the cursor.
        let mut whole = true;
        let field = edit.clone();
        edit.signals()
            .gui_input()
            .connect(move |ev: Gd<InputEvent>| {
                let click = ev.try_cast::<InputEventMouseButton>();
                if click.is_ok_and(|c| c.get_button_index() == MouseButton::LEFT && !c.is_pressed())
                    && std::mem::take(&mut whole)
                {
                    field.clone().call_deferred("select_all", &[]);
                }
            });
        right.add_child(&edit);
        let mut rolls = hbox(4);
        for (text, f) in [
            ("Another name", Self::fe_new_name as fn(&mut Self)),
            ("Another look", Self::fe_new_look),
        ] {
            let b = wide_button(text, 98.0);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| f(g));
            rolls.add_child(&b);
        }
        right.add_child(&rolls);
        right.add_child(&outlined(
            "Type a name of your own, or keep this one.",
            theme::COL_DIM,
            8,
        ));
        right.add_child(&outlined(
            "Next: hair, face and colours.",
            theme::COL_DIM,
            8,
        ));
        let mut row = hbox(4);
        let mut next = wide_button("Next", 98.0);
        next.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_create_confirm());
        let back = wide_button("Back", 98.0);
        back.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.fe_new_cancel());
        row.add_child(&next);
        row.add_child(&back);
        right.add_child(&row);
        body.add_child(&right);
        col.add_child(&body);
        root.add_child(&shade);
        shade.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        footer(&mut root);
        self.fe.modal = None;
        self.fe.rigs = vec![rig.clone()];
        self.fe_set(FrontScreen::NewCharacter, root);
        // (A gamepad has no letters: its A goes on.)
        if prefs::prompt_device() == Device::Gamepad {
            next.call_deferred("grab_focus", &[]);
            // (The field with the name is not the one in focus.)
            speech::say_as("name", &format!("Name: {name}"), speech::Priority::Normal);
        } else {
            edit.call_deferred("grab_focus", &[]);
        }
        if let Some(n) = &mut self.fe.new {
            n.edit = Some(edit);
            n.rig = Some(rig);
        }
    }

    /// Test hook: `text` typed over the name.
    pub(super) fn fe_new_type_name(&mut self, text: &str) {
        if let Some(e) = self.fe.new.as_mut().and_then(|n| n.edit.as_mut()) {
            e.set_text(text);
        }
    }

    /// The name in the field becomes the new character's (left empty: the one offered).
    pub(super) fn fe_new_read_name(&mut self) {
        let Some(n) = &mut self.fe.new else { return };
        let Some(e) = n.edit.take().filter(|e| e.is_instance_valid()) else {
            return;
        };
        let typed = e.get_text().to_string();
        n.character.name = if typed.chars().all(|c| c.is_whitespace() || c.is_control()) {
            n.offered.clone()
        } else {
            coop_protocol::normalize_player_name(&typed)
        };
    }

    /// On to the look: the character in the making is the one the dressing room edits.
    pub(super) fn fe_create_confirm(&mut self) {
        self.fe_new_read_name();
        self.save_character();
        let Some(n) = &mut self.fe.new else { return };
        n.rig = None;
        n.before = self.rpg.profile_id.take();
        self.character = n.character.clone();
        // No file yet: nothing between here and Done can save it.
        self.save_path = std::path::PathBuf::new();
        self.fe.screen = FrontScreen::Creator;
        self.show_creator();
    }

    /// Out of the first page: as if nothing had been begun.
    pub(super) fn fe_new_cancel(&mut self) {
        let first = self.fe.new.take().is_some_and(|n| n.first);
        godot_print!("[creator] left: nothing saved");
        if first {
            self.show_title();
        } else {
            self.show_character_select();
        }
    }

    /// Back from the look to the name, with the look as it is now.
    pub(super) fn fe_new_back(&mut self, draft: Character) {
        let Some(n) = &mut self.fe.new else { return };
        n.character = draft;
        let before = n.before.take();
        self.fe_unmade(before);
        self.show_new_character();
    }

    /// The character in the making is not the one selected any more.
    fn fe_unmade(&mut self, before: Option<String>) {
        self.character = Character::default();
        match before {
            Some(id) => self.select_profile(&id),
            None => self.save_path = std::path::PathBuf::new(),
        }
    }

    /// Done: the new character is saved, selected and ready to play.
    pub(super) fn fe_new_done(&mut self) {
        let Some(n) = self.fe.new.take() else { return };
        let made = std::mem::take(&mut self.character);
        if self.add_profile(&made).is_none() {
            self.fe_unmade(n.before);
            return self.show_character_select();
        }
        if n.first {
            self.show_play_menu();
        } else {
            self.show_character_select();
        }
    }
}
