//! Multiple character profiles on disk: one JSON save per character in a directory, plus a
//! `last.txt` remembering the last one played. Plain `std::fs`; the game passes the globalised
//! `user://` path.

use std::path::{Path, PathBuf};

use super::character::{Character, SaveError};

/// Summary for the character select screen.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileInfo {
    /// File stem; stable id of the profile.
    pub id: String,
    pub name: String,
    /// Combat level.
    pub level: u16,
    /// Total level (sum of every skill).
    pub total: u32,
    /// Save could not be read (shown, but can only be deleted).
    pub broken: bool,
    /// ...because a newer version of the game wrote it (update the game to play it).
    pub newer: bool,
    /// Look with gear and wardrobe applied (for the select screen preview).
    pub appearance: Option<coop_protocol::Appearance>,
    pub title: Option<&'static str>,
    pub coins: u32,
}

#[derive(Debug, Clone)]
pub struct ProfileStore {
    dir: PathBuf,
}

/// This game's claim on a profile directory.
#[derive(Debug)]
pub enum Claim {
    /// Ours for as long as the file is open: the system gives it back however the game ends.
    Ours(std::fs::File),
    /// Another running game has it.
    Taken,
    /// The lock file can't be made or locked here: nobody can tell.
    Unknown,
}

const LAST_FILE: &str = "last.txt";

/// File-system-safe id from a display name.
pub fn slug(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_owned();
    let s: String = s.chars().take(24).collect();
    if s.is_empty() { "hero".to_owned() } else { s }
}

impl ProfileStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Claims the directory with a lock on `<dir>.lock` beside it.
    pub fn claim(&self) -> Claim {
        let Some(name) = self.dir.file_name() else {
            return Claim::Unknown;
        };
        let path = self
            .dir
            .with_file_name(format!("{}.lock", name.to_string_lossy()));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let mut how = std::fs::File::options();
        // (`read`: Windows locks no file that is only open for appending.)
        let Ok(f) = how.read(true).append(true).create(true).open(path) else {
            return Claim::Unknown;
        };
        match f.try_lock() {
            Ok(()) => Claim::Ours(f),
            Err(std::fs::TryLockError::WouldBlock) => Claim::Taken,
            Err(std::fs::TryLockError::Error(_)) => Claim::Unknown,
        }
    }

    pub fn path_of(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// All profiles, sorted by name.
    pub fn list(&self) -> Vec<ProfileInfo> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<ProfileInfo> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("json") {
                    return None;
                }
                let id = p.file_stem()?.to_str()?.to_owned();
                Some(match Character::load_from(&p) {
                    Ok(c) => ProfileInfo {
                        id,
                        appearance: Some(c.effective_appearance()),
                        title: c.title_text(),
                        coins: c.coins,
                        name: c.name.clone(),
                        level: super::social::shown_level(&c),
                        total: c.total_level(),
                        broken: false,
                        newer: false,
                    },
                    Err(e) => ProfileInfo {
                        newer: matches!(e, SaveError::TooNew(_)),
                        name: id.clone(),
                        id,
                        level: 0,
                        total: 0,
                        broken: true,
                        appearance: None,
                        title: None,
                        coins: 0,
                    },
                })
            })
            .collect();
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        out
    }

    pub fn load(&self, id: &str) -> Result<Character, SaveError> {
        Character::load_from(&self.path_of(id))
    }

    /// Every character that can be read, but for `active`: id and save.
    pub fn others(&self, active: Option<&str>) -> Vec<(String, Character)> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()))
            .filter(|id| active != Some(id))
            .collect();
        ids.sort();
        ids.into_iter()
            .filter_map(|id| self.load(&id).ok().map(|c| (id, c)))
            .collect()
    }

    pub fn save(&self, id: &str, c: &Character) -> Result<(), SaveError> {
        c.save_to(&self.path_of(id))
    }

    /// Creates a new character file; returns its id (unique even for duplicate names).
    pub fn create(&self, c: &Character) -> Result<String, SaveError> {
        let base = slug(&c.name);
        let mut id = base.clone();
        let mut n = 2;
        while self.path_of(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.save(&id, c)?;
        Ok(id)
    }

    pub fn delete(&self, id: &str) -> Result<(), SaveError> {
        std::fs::remove_file(self.path_of(id))?;
        // A deliberate (confirmed) delete: the backup goes too.
        std::fs::remove_file(super::savefile::backup_path(&self.path_of(id))).ok();
        if self.last_used().as_deref() == Some(id) {
            std::fs::remove_file(self.dir.join(LAST_FILE)).ok();
        }
        Ok(())
    }

    pub fn last_used(&self) -> Option<String> {
        let id = std::fs::read_to_string(self.dir.join(LAST_FILE)).ok()?;
        let id = id.trim().to_owned();
        self.path_of(&id).exists().then_some(id)
    }

    pub fn set_last_used(&self, id: &str) {
        std::fs::create_dir_all(&self.dir).ok();
        std::fs::write(self.dir.join(LAST_FILE), id).ok();
    }

    /// One-time import of a pre-profiles single save file (`character.json`). The old file is
    /// renamed to `*.imported` so it is not imported twice.
    pub fn import_legacy(&self, legacy: &Path) -> Option<String> {
        let c = Character::load_from(legacy).ok()?;
        let id = self.create(&c).ok()?;
        std::fs::rename(legacy, legacy.with_extension("json.imported")).ok();
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> ProfileStore {
        let dir = std::env::temp_dir().join(format!("coop-profiles-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        ProfileStore::new(dir)
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("  Ada Lovelace! "), "ada-lovelace");
        assert_eq!(slug("???"), "hero");
    }

    #[test]
    fn create_list_load_delete() {
        let store = temp_store("crud");
        assert!(store.list().is_empty());
        let a = store.create(&Character::new("Ada")).unwrap();
        let b = store.create(&Character::new("Ada")).unwrap();
        assert_ne!(a, b);
        let mut c = Character::new("Bea");
        c.add_skill_xp("thornblade", 5_000);
        let cid = store.create(&c).unwrap();
        let list = store.list();
        assert_eq!(list.len(), 3);
        assert_eq!(list[2].name, "Bea");
        assert!(list[2].level > 1);
        assert_eq!(store.load(&cid).unwrap(), c);
        store.set_last_used(&cid);
        assert_eq!(store.last_used().as_deref(), Some(cid.as_str()));
        store.delete(&cid).unwrap();
        assert!(store.last_used().is_none());
        assert_eq!(store.list().len(), 2);
        // Broken files are listed as broken, not hidden.
        std::fs::write(store.path_of("junk"), "{not json").unwrap();
        assert!(store.list().iter().any(|p| p.broken && p.id == "junk"));
        std::fs::remove_dir_all(store.dir()).ok();
    }

    #[test]
    fn a_directory_is_claimed_once_and_free_again() {
        let store = temp_store("claim");
        let first = store.claim();
        assert!(matches!(first, Claim::Ours(_)));
        assert!(matches!(store.claim(), Claim::Taken));
        assert!(store.list().is_empty(), "the lock is no character");
        drop(first);
        assert!(matches!(store.claim(), Claim::Ours(_)));
        // Where no file can be made nobody is warned.
        let file = store.dir().with_extension("lock");
        let nowhere = ProfileStore::new(file.join("characters"));
        assert!(matches!(nowhere.claim(), Claim::Unknown));
        std::fs::remove_file(file).ok();
    }

    #[test]
    fn imports_legacy_save_once() {
        let store = temp_store("legacy");
        std::fs::create_dir_all(store.dir()).unwrap();
        let legacy = store
            .dir()
            .join("..")
            .join(format!("coop-legacy-{}.json", std::process::id()));
        Character::new("Oldie").save_to(&legacy).unwrap();
        let id = store.import_legacy(&legacy).unwrap();
        assert_eq!(store.load(&id).unwrap().name, "Oldie");
        assert!(!legacy.exists());
        assert!(store.import_legacy(&legacy).is_none());
        std::fs::remove_file(legacy.with_extension("json.imported")).ok();
        std::fs::remove_dir_all(store.dir()).ok();
    }
}
