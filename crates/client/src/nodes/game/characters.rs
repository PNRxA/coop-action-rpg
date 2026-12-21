//! Character profiles: which save the `Game` is playing, select/create/delete.

use std::path::PathBuf;

use coop_protocol::normalize_player_name;
use godot::prelude::*;

use super::Game;
use crate::logic::character::Character;
use crate::logic::profiles::ProfileStore;

impl Game {
    /// Opens the profile directory for this launch, imports a legacy single save, and selects
    /// the last-played character (creating one if there is none).
    pub(super) fn init_profiles(&mut self, user_dir: PathBuf) {
        let dir = match &self.opts.profile {
            Some(_) => {
                let file = self.opts.save_file_name();
                let stem = file
                    .trim_end_matches(".json")
                    .replace("character_", "characters_");
                user_dir.join(stem)
            }
            None => user_dir.join("characters"),
        };
        let store = ProfileStore::new(dir);
        let legacy = user_dir.join(self.opts.save_file_name());
        if store.list().is_empty()
            && legacy.exists()
            && let Some(id) = store.import_legacy(&legacy)
        {
            godot_print!("[game] imported legacy save as profile '{id}'");
        }
        let pick = store
            .last_used()
            .or_else(|| store.list().into_iter().find(|p| !p.broken).map(|p| p.id));
        self.rpg.store = Some(store);
        match pick {
            Some(id) => self.select_profile(&id),
            None => {
                let name = self.opts.name.clone().unwrap_or_else(|| "Wanderer".into());
                self.create_profile(&name);
            }
        }
    }

    /// Switches to profile `id` (saving the current one first).
    pub(super) fn select_profile(&mut self, id: &str) {
        let Some(store) = self.rpg.store.clone() else {
            return;
        };
        if self.rpg.profile_id.as_deref() != Some(id) && self.rpg.profile_id.is_some() {
            self.save_character();
        }
        match store.load(id) {
            Ok(c) => {
                godot_print!(
                    "[game] character '{}' (Lv{}) from profile '{id}'",
                    c.name,
                    c.level
                );
                self.character = c;
                self.save_path = store.path_of(id);
                self.rpg.profile_id = Some(id.to_owned());
                store.set_last_used(id);
            }
            Err(e) => godot_warn!("could not load profile '{id}': {e}"),
        }
    }

    /// Creates and selects a new character.
    pub(super) fn create_profile(&mut self, name: &str) -> Option<String> {
        let store = self.rpg.store.clone()?;
        let c = Character::new(normalize_player_name(name));
        match store.create(&c) {
            Ok(id) => {
                godot_print!("[game] created character '{}' as profile '{id}'", c.name);
                self.select_profile(&id);
                Some(id)
            }
            Err(e) => {
                godot_warn!("could not create character: {e}");
                None
            }
        }
    }

    /// Deletes a profile; if it was the active one, switches to another (or a fresh one).
    pub(super) fn delete_profile(&mut self, id: &str) {
        let Some(store) = self.rpg.store.clone() else {
            return;
        };
        if let Err(e) = store.delete(id) {
            godot_warn!("could not delete profile '{id}': {e}");
            return;
        }
        godot_print!("[game] deleted profile '{id}'");
        if self.rpg.profile_id.as_deref() == Some(id) {
            self.rpg.profile_id = None;
            self.save_path = PathBuf::new();
            match store.list().into_iter().find(|p| !p.broken) {
                Some(p) => self.select_profile(&p.id),
                None => {
                    self.create_profile("Wanderer");
                }
            }
        }
    }
}
