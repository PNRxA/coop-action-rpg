//! Snapshots, test saves, export and import. The files: `logic/dev/snapshot.rs`.
//!
//! Putting saves back is the delicate part: ending a session and leaving the game both save the
//! character in memory. [`Game::dev_swap_save`] is the one way in: the session ends first (its
//! saves go to the files about to be replaced), then the files change, then memory is read from
//! them again, and only then play goes on.

use std::path::PathBuf;

use super::{Command, Out, say};
use crate::logic::account::Account;
use crate::logic::character::{Character, SAVE_VERSION};
use crate::logic::dev::names::{Found, Named, find};
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::snapshot::{self as snap, Files, Meta, Slot};
use crate::logic::dev::{Args, Cheats, Domain, Kind, Names, Section, Spec, test_saves};
use crate::logic::world::WorldProgress;
use crate::nodes::game::frontend::FrontScreen;
use crate::nodes::game::{Game, travel};

const fn spec(name: &'static str, about: &'static str) -> Spec {
    // (Loading makes its own backup, once it has read what to load: see `load`.)
    Spec::new(name, Section::Save, about).harmless().anywhere()
}

pub(super) const COMMANDS: &[Command] = &[
    Command::game(
        spec("snapshot", "Keeps or brings back your character, account and map")
            .args(&[
                req("do", Kind::Word(&["save", "load", "delete", "list"])),
                opt("name", Kind::TextLike(Domain::Snapshot)),
            ])
            .more("save without a name uses the time, and writes over the name you give. load replaces this character, the account all your characters share and the map, then starts the session again where they were saved (online: reconnects).")
            .examples(&["snapshot save before-boss", "snapshot load before-boss"]),
        snapshot,
    ),
    Command::game(
        spec("testsave", "Plays a ready-made character in a slot of its own")
            .args(&[req("save", Kind::Name(Domain::TestSave))])
            .more("Your characters stay as they are; the slot starts over every time. The account (stash, unlocks) is the one you have, and what a test character earns counts on it: your own save is backed up first."),
        test_save,
    ),
    Command::game(
        spec("export", "Writes a snapshot into one file, to read on another machine")
            .args(&[
                req("name", Kind::Name(Domain::Snapshot)),
                opt("file", Kind::Rest),
            ])
            .more("Without a file: <name>.snapshot.json in the game's user folder."),
        export,
    ),
    Command::game(
        spec("import", "Reads an exported file as a snapshot (`snapshot load` plays it)")
            .args(&[req("file", Kind::Text), opt("name", Kind::Text)])
            .more("A path, or a file in the game's user folder. A file this build can't load is refused."),
        import,
    ),
];

pub(super) fn names(g: &Game, n: &mut Names) {
    let list = snap::list(&g.dev_snapshots())
        .into_iter()
        .map(|(name, m)| {
            let group = if name.starts_with(snap::AUTO) {
                "Automatic backups"
            } else {
                "Snapshots"
            };
            Named::new(name, m.line()).grouped(group)
        })
        .collect();
    n.set(Domain::Snapshot, list);
}

#[derive(Default)]
pub(in crate::nodes::game) struct DevSave {
    /// A session to start next frame: on a server's world, or alone. (Not in the frame the old
    /// one ends: its HUD is still in the tree and the new one would mount into it.)
    pub restart: Option<Option<(String, String)>>,
}

fn snapshot(g: &mut Game, a: &Args) -> Out {
    let root = g.dev_snapshots();
    let what = a.need("do");
    if what == "list" {
        let all = snap::list(&root);
        if all.is_empty() {
            return say("no snapshots yet: `snapshot save <name>`");
        }
        return Ok(all
            .into_iter()
            .map(|(n, m)| format!("{n}: {}", m.line()))
            .collect());
    }
    if what == "save" {
        let name = match a.str("name") {
            Some(n) => snap::clean_own_name(n)?,
            None => snap::free_name(&root, &format!("snap-{}", snap::stamp(now()))),
        };
        g.dev_snapshot(&name)?;
        return say(format!(
            "saved `{name}`: {}",
            snap::meta(&root, &name).line()
        ));
    }
    let Some(typed) = a.str("name") else {
        return Err(format!("snapshot {what}: which one? (`snapshot list`)"));
    };
    let names = g.dev_names();
    let name = match find(names.list(Domain::Snapshot, None), typed) {
        // (Deleting by half a name would be too easy a mistake.)
        Found::One(n) if what == "load" || n.eq_ignore_ascii_case(typed) => n,
        Found::One(n) => return Err(format!("snapshot {what}: did you mean `{n}`?")),
        Found::Many(v) => {
            return Err(format!(
                "snapshot {what}: `{typed}` could be {}",
                v.join(", ")
            ));
        }
        Found::None(_) => return Err(format!("snapshot {what}: there is no `{typed}`")),
    };
    if what == "delete" {
        snap::delete(&root, &name)?;
        g.dev.forget_names();
        return say(format!("deleted `{name}`"));
    }
    let mut files = snap::load(&root, &name)?;
    let c = snap::check(&files).map_err(|e| format!("snapshot `{name}`: {e}"))?;
    g.dev_can_swap()?;
    // Only now: the backup may clean up the very automatic one asked for.
    g.dev_backup_now()?;
    // The stash as it was then: without a log, no character's later moves are done to it again.
    if let Some(Ok(mut acct)) = files.account.as_deref().map(Account::from_json) {
        acct.ledger = Default::default();
        files.account = Some(acct.to_json());
    }
    g.dev_replace(&files)?;
    say(format!(
        "loaded `{name}`: {}, Combat {}",
        c.name,
        c.combat_level()
    ))
}

fn test_save(g: &mut Game, a: &Args) -> Out {
    let id = a.need("save");
    let t = test_saves::TESTS
        .iter()
        .find(|t| t.id == id)
        .ok_or("testsave: unknown test save")?;
    let (c, world) = test_saves::build(t)?;
    let store = g.rpg.store.clone().ok_or("testsave: no profile folder")?;
    let path = store.path_of(t.slot);
    let slot = Slot {
        world: travel::progress_path(&path),
        account: g.account_file(),
        character: path,
    };
    let files = Files {
        character: c.to_json(),
        account: None,
        world: Some(world.to_json()),
    };
    g.dev_can_swap()?;
    // The test character shares the account and may claim what counts once on it.
    let own = (g.rpg.profile_id.as_deref()).is_some_and(|id| !test_saves::is_test_slot(id));
    if own {
        g.dev_backup_now()?;
    }
    g.dev_swap_save(t.slot, |_| snap::write_slot(&slot, &files))?;
    if g.dev.save.restart.is_none() {
        g.dev_start_solo();
    }
    say(format!("playing {}, Combat {}", c.name, c.combat_level()))
}

fn export(g: &mut Game, a: &Args) -> Out {
    let (root, name) = (g.dev_snapshots(), a.need("name"));
    let files = snap::load(&root, name)?;
    let path = match a.str("file") {
        Some(f) => g.dev_user_path(f),
        None => g.dev_user_path(&format!("{name}.snapshot.json")),
    };
    // Never over something that isn't an export.
    if path.exists() && !snap::read_import(&path).is_ok_and(|t| snap::is_export(&t)) {
        return Err(format!(
            "export: {} is something else already: pick another file",
            path.display()
        ));
    }
    let text = snap::export(name, &files, &snap::meta(&root, name));
    std::fs::write(&path, text).map_err(|e| format!("export: {}: {e}", path.display()))?;
    say(format!("exported `{name}` to {}", path.display()))
}

fn import(g: &mut Game, a: &Args) -> Out {
    let path = g.dev_user_path(a.need("file"));
    let text = snap::read_import(&path)?;
    let (own, files, meta) =
        snap::import(&text).map_err(|e| format!("import: {}: {e}", path.display()))?;
    let root = g.dev_snapshots();
    let name = match a.str("name") {
        Some(n) => {
            let n = snap::clean_own_name(n)?;
            if root.join(&n).exists() {
                return Err(format!("import: there is a snapshot `{n}` already"));
            }
            n
        }
        None => snap::free_name(&root, &own),
    };
    snap::save(&root, &name, &files, &meta).map_err(|e| format!("import: {e}"))?;
    g.dev.forget_names();
    say(format!(
        "imported `{name}`: {} (`snapshot load {name}` plays it)",
        meta.line()
    ))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Game {
    fn dev_user_dir(&self) -> PathBuf {
        self.dev
            .store_path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_default()
    }

    /// A path as typed: absolute, or in the user folder.
    fn dev_user_path(&self, file: &str) -> PathBuf {
        self.dev_user_dir().join(file)
    }

    fn dev_snapshots(&self) -> PathBuf {
        self.dev_user_dir().join("dev_snapshots")
    }

    /// Where the character being played is saved.
    fn dev_slot(&self) -> Slot {
        Slot {
            character: self.save_path.clone(),
            account: self.account_file(),
            world: travel::progress_path(&self.save_path),
        }
    }

    /// Writes the automatic backup; its snapshot name.
    pub(super) fn dev_backup(&mut self) -> Result<String, String> {
        let root = self.dev_snapshots();
        let name = snap::free_name(&root, &format!("{}{}", snap::AUTO, snap::stamp(now())));
        self.dev_snapshot(&name)?;
        snap::prune_autos(&root);
        self.dev.forget_names();
        Ok(name)
    }

    /// Saves everything as it is now and copies it to snapshot `name`.
    fn dev_snapshot(&mut self, name: &str) -> Result<(), String> {
        if self.save_path.as_os_str().is_empty() {
            return Err("there is no character to save".into());
        }
        self.character
            .save_to(&self.save_path)
            .map_err(|e| format!("{}: {e}", self.save_path.display()))?;
        if let Some(s) = &self.session {
            s.zone.save_progress();
        }
        self.account();
        self.econ_save();
        let mut files = snap::read_slot(&self.dev_slot())?;
        // Never played yet: loading it later has to bring that back too.
        let world = files
            .world
            .get_or_insert_with(|| WorldProgress::default().to_json());
        let zone = match &self.session {
            Some(s) => s.zone.zone_id.clone(),
            None => WorldProgress::from_json(world)
                .last_zone
                .unwrap_or_default(),
        };
        let meta = Meta {
            when: now(),
            slot: self.rpg.profile_id.clone().unwrap_or_default(),
            character: self.character.name.clone(),
            level: self.character.combat_level(),
            zone,
            save_version: SAVE_VERSION,
            game: env!("CARGO_PKG_VERSION").into(),
        };
        snap::save(&self.dev_snapshots(), name, &files, &meta)
            .map_err(|e| format!("snapshot `{name}`: {e}"))?;
        self.dev.forget_names();
        Ok(())
    }

    /// Puts `files` into the slot being played and plays them.
    fn dev_replace(&mut self, files: &Files) -> Result<(), String> {
        let id = self
            .rpg
            .profile_id
            .clone()
            .ok_or("there is no character to replace")?;
        let slot = self.dev_slot();
        self.dev_swap_save(&id, |_| snap::write_slot(&slot, files))
    }

    /// Plays `c` with `world` in the slot being played, after a backup; the account stays.
    pub(super) fn dev_replace_character(
        &mut self,
        c: &Character,
        world: &WorldProgress,
    ) -> Result<(), String> {
        self.dev_can_swap()?;
        self.dev_backup_now()?;
        self.dev_replace(&Files {
            character: c.to_json(),
            account: None,
            world: Some(world.to_json()),
        })
    }

    /// Is there anything in the way of [`Self::dev_swap_save`]? (Asked before the backup too.)
    fn dev_can_swap(&self) -> Result<(), String> {
        if self.dressing_is_open() && self.session.is_none() {
            return Err("finish the character you are creating first".into());
        }
        Ok(())
    }

    /// A solo game with the selected character, next frame.
    pub(super) fn dev_start_solo(&mut self) {
        self.fe.screen = FrontScreen::None;
        self.dev.save.restart = Some(None);
    }

    /// A solo game with the selected character, now.
    pub(super) fn dev_play_solo(&mut self) {
        self.fe.screen = FrontScreen::None;
        self.start_session(None, String::new());
    }

    /// Ends the session, lets `change` write saves, reads character `id` and the account from
    /// disk again, and starts the session anew (solo in place, online by connecting again).
    /// Nothing that was in memory can reach the changed files afterwards.
    fn dev_swap_save(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.dev_can_swap()?;
        if self.dressing_is_open() {
            self.close_dressing(false);
        }
        let cheats = self.dev.cheats.clone();
        let playing = self.session.take().map(|s| {
            // (A session that lost its server goes on alone, as it was.)
            let to = s
                .server_url
                .clone()
                .filter(|_| s.net.is_some())
                .map(|u| (u, s.world_typed.clone()));
            self.end_session(s);
            to
        });
        self.reconnect = None;
        self.rpg.quit_requested = false;
        // The account changes since its last save are still only in memory.
        self.econ_save();
        let changed = change(self);
        self.reload_account();
        self.select_profile(id);
        if playing_cheats(&cheats) != Cheats::default() {
            self.dev.cheats = playing_cheats(&cheats);
        }
        if playing.is_none() {
            self.show_menu();
        }
        self.dev.save.restart = playing;
        changed
    }

    /// Starts the session a command left to start.
    pub(super) fn dev_restart_tick(&mut self) {
        match self.dev.save.restart.take() {
            Some(Some((url, world))) => self.start_session(Some(url), world),
            Some(None) => self.start_session(None, String::new()),
            None => {}
        }
    }
}

/// The cheats on the player; the ones on the world (time, AI) ended with it.
fn playing_cheats(c: &Cheats) -> Cheats {
    Cheats {
        freeze_ai: false,
        time: 1.0,
        paused: false,
        ..c.clone()
    }
}
