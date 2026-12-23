//! Character profiles: which save the `Game` is playing, select/create/delete.

use std::path::PathBuf;

use coop_protocol::normalize_player_name;
use godot::prelude::*;

use super::Game;
use crate::logic::character::Character;
use crate::logic::profiles::{Claim, ProfileStore};

impl Game {
    /// Opens the profile directory for this launch, imports a legacy single save, and selects
    /// the last-played character. With none there, a launch that skips the menus (or names its
    /// character) gets a ready-made one; else the first Play makes it (`game/creator.rs`).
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
        self.rpg.legacy_save = user_dir.join(self.opts.save_file_name());
        self.rpg.store = Some(store.clone());
        match store.claim() {
            Claim::Ours(lock) => self.rpg.claim = Some(lock),
            Claim::Taken => {
                godot_print!("[game] another running game has these characters");
                if self.opts.into_menus() {
                    // Nothing is read or written before the player has said to go on.
                    self.fe.in_use = true;
                    return;
                }
            }
            Claim::Unknown => godot_print!("[game] can't tell whether another game is running"),
        }
        self.open_profiles();
    }

    /// Went on beside another game: once that one is gone, the characters are this one's, and
    /// a further window hears of it.
    pub(super) fn claim_when_free(&mut self) {
        if self.rpg.claim.is_none()
            && let Some(Claim::Ours(lock)) = self.rpg.store.as_ref().map(ProfileStore::claim)
        {
            godot_print!("[game] the other game is gone");
            self.rpg.claim = Some(lock);
        }
    }

    /// Imports a legacy save and selects the character (the second half of [`Self::init_profiles`]).
    pub(super) fn open_profiles(&mut self) {
        let Some(store) = self.rpg.store.clone() else {
            return;
        };
        let legacy = self.rpg.legacy_save.clone();
        if store.list().is_empty()
            && legacy.exists()
            && let Some(id) = store.import_legacy(&legacy)
        {
            godot_print!("[game] imported legacy save as profile '{id}'");
        }
        let pick = store
            .last_used()
            .or_else(|| store.list().into_iter().find(|p| !p.broken).map(|p| p.id));
        match pick {
            Some(id) => self.select_profile(&id),
            None if self.opts.ready_made() => self.ensure_profile(),
            None => {}
        }
    }

    /// A session needs a character: a ready-made one if none is selected (launch flags, the
    /// developer tools; the menus lead through the creator).
    pub(super) fn ensure_profile(&mut self) {
        if self.rpg.profile_id.is_none() {
            let name = self.opts.name.clone().unwrap_or_else(|| "Wanderer".into());
            self.create_profile(&name);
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
        let old_version = std::fs::read_to_string(store.path_of(id))
            .ok()
            .and_then(|t| Character::save_version_of(&t))
            // (5 brought the skills, which is what there is to tell.)
            .filter(|v| *v < 5);
        match store.load(id) {
            Ok(c) => {
                if let Some(v) = old_version {
                    let top: Vec<String> = c
                        .skills
                        .top(5)
                        .iter()
                        .filter_map(|(n, l)| {
                            crate::logic::skills::skills()
                                .skill_by_num(*n)
                                .map(|d| format!("{} {l}", d.id))
                        })
                        .collect();
                    godot_print!(
                        "[save] migrated v{v} save '{}': combat {} total {} unspent {} wall_jump={} double_jump={} skills=[{}]",
                        c.name,
                        c.combat_level(),
                        c.total_level(),
                        c.skills.unspent_total(),
                        c.has_wall_jump(),
                        c.has_double_jump(),
                        top.join(", ")
                    );
                }
                godot_print!(
                    "[game] character '{}' (combat {} total {}) from profile '{id}'",
                    c.name,
                    c.combat_level(),
                    c.total_level()
                );
                self.character = c;
                self.save_path = store.path_of(id);
                self.rpg.profile_id = Some(id.to_owned());
                store.set_last_used(id);
                self.stash_settle();
            }
            Err(e) => godot_warn!("could not load profile '{id}': {e}"),
        }
    }

    /// Creates and selects a new character.
    pub(super) fn create_profile(&mut self, name: &str) -> Option<String> {
        self.add_profile(&Character::new(normalize_player_name(name)))
    }

    /// Saves `c` as a new character and selects it.
    pub(super) fn add_profile(&mut self, c: &Character) -> Option<String> {
        let store = self.rpg.store.clone()?;
        match store.create(c) {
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

    /// Deletes a profile; if it was the active one, switches to another, if there is one.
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
            self.character = Character::default();
            if let Some(p) = store.list().into_iter().find(|p| !p.broken) {
                self.select_profile(&p.id);
            }
        }
    }
}
