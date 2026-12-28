//! Snapshots of a character: its save, the account and the world progress, copied as they are
//! into `dev_snapshots/<name>/` with a small `meta.json`, or into one JSON file (`export`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::savefile;
use crate::logic::world::WorldProgress;

/// Automatic backups are called `auto-...`; only the newest ones of each character are kept.
pub const AUTO: &str = "auto-";
pub const KEEP_AUTOS: usize = 10;
/// Largest file `import` reads (a real one is well under 200 KB).
pub const MAX_IMPORT: u64 = 8 * 1024 * 1024;
const MAX_NAME: usize = 48;
const KIND: &str = "lanterns-below-snapshot";

/// The save files, exactly as they were on disk.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Files {
    pub character: String,
    /// `None`: the slot had none yet.
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub world: Option<String>,
}

/// What a list shows without opening the save.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// Unix seconds.
    pub when: u64,
    /// The slot (profile id) it was made of; empty: an import, or made before this was kept.
    pub slot: String,
    pub character: String,
    pub level: u16,
    pub zone: String,
    /// Character save version of the build that made it.
    pub save_version: u32,
    pub game: String,
}

impl Meta {
    pub fn line(&self) -> String {
        format!(
            "{}, level {}, {}, {}",
            self.character,
            self.level,
            if self.zone.is_empty() {
                "?"
            } else {
                &self.zone
            },
            date(self.when)
        )
    }
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    kind: String,
    name: String,
    #[serde(default)]
    meta: Meta,
    files: Files,
}

/// A name that is safe as a folder on every system, or why not.
pub fn clean_name(raw: &str) -> Result<String, String> {
    let s = raw.trim().to_ascii_lowercase().replace(' ', "-");
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    if s.is_empty() || s.len() > MAX_NAME || !s.chars().all(ok) {
        return Err(format!(
            "`{raw}` can't be a snapshot's name: expected letters, digits, - and _ (at most {MAX_NAME})"
        ));
    }
    let stem = s.trim_end_matches(|c: char| c.is_ascii_digit());
    if ["con", "prn", "aux", "nul"].contains(&s.as_str()) || ["com", "lpt"].contains(&stem) {
        return Err(format!("`{raw}` is a reserved name: pick another"));
    }
    Ok(s)
}

/// [`clean_name`] for one a person picks: `auto-...` would be cleaned up behind their back.
pub fn clean_own_name(raw: &str) -> Result<String, String> {
    let s = clean_name(raw)?;
    if s.starts_with(AUTO) {
        return Err(format!(
            "names starting with `{AUTO}` are for the automatic backups: pick another"
        ));
    }
    Ok(s)
}

/// (year, month, day, hour, minute, second), UTC.
pub(crate) fn civil(unix: u64) -> (i64, i64, i64, u64, u64, u64) {
    let t = unix % 86_400;
    // Days since 0000-03-01, in 400-year eras.
    let z = (unix / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let d = doy - (153 * mp + 2) / 5 + 1;
    (y, m, d, t / 3600, t / 60 % 60, t % 60)
}

/// `2026-12-22 05:12 UTC`.
pub fn date(unix: u64) -> String {
    let (y, m, d, h, min, _) = civil(unix);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02} UTC")
}

/// `20261222-051203`, for names.
pub fn stamp(unix: u64) -> String {
    let (y, m, d, h, min, s) = civil(unix);
    format!("{y:04}{m:02}{d:02}-{h:02}{min:02}{s:02}")
}

/// Would this build load these files? Checked before anything is replaced.
pub fn check(f: &Files) -> Result<Character, String> {
    let c = Character::from_json(&f.character).map_err(|e| format!("its character: {e}"))?;
    if c.name.chars().count() > 64 {
        return Err("its character's name is too long".into());
    }
    if let Some(a) = &f.account {
        Account::from_json(a).map_err(|e| format!("its account: {e}"))?;
    }
    if let Some(w) = &f.world {
        serde_json::from_str::<WorldProgress>(w).map_err(|e| format!("its world progress: {e}"))?;
    }
    Ok(c)
}

const CHARACTER: &str = "character.json";
const ACCOUNT: &str = "account.json";
const WORLD: &str = "world.json";
const META: &str = "meta.json";

/// Writes (or replaces) snapshot `name`; `name` has been through [`clean_name`].
pub fn save(root: &Path, name: &str, f: &Files, meta: &Meta) -> std::io::Result<()> {
    // Built beside it and moved into place: a snapshot is whole or not there.
    let (dir, tmp, old) = (
        root.join(name),
        root.join(format!(".{name}.new")),
        root.join(format!(".{name}.old")),
    );
    for d in [&tmp, &old] {
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
    }
    std::fs::create_dir_all(&tmp)?;
    std::fs::write(tmp.join(CHARACTER), &f.character)?;
    if let Some(a) = &f.account {
        std::fs::write(tmp.join(ACCOUNT), a)?;
    }
    if let Some(w) = &f.world {
        std::fs::write(tmp.join(WORLD), w)?;
    }
    let meta = serde_json::to_string_pretty(meta).unwrap_or_default();
    std::fs::write(tmp.join(META), meta)?;
    if dir.exists() {
        std::fs::rename(&dir, &old)?;
    }
    std::fs::rename(&tmp, &dir)?;
    if old.exists() {
        std::fs::remove_dir_all(&old)?;
    }
    Ok(())
}

pub fn load(root: &Path, name: &str) -> Result<Files, String> {
    let dir = root.join(clean_name(name)?);
    let read = |f: &str| std::fs::read_to_string(dir.join(f));
    let opt = |f: &str| match read(f) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{f}: {e}")),
    };
    Ok(Files {
        character: read(CHARACTER).map_err(|e| format!("snapshot `{name}`: {e}"))?,
        account: opt(ACCOUNT)?,
        world: opt(WORLD)?,
    })
}

pub fn meta(root: &Path, name: &str) -> Meta {
    std::fs::read_to_string(root.join(name).join(META))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Every snapshot, newest first.
pub fn list(root: &Path) -> Vec<(String, Meta)> {
    let Ok(rd) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut v: Vec<(String, Meta)> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| clean_name(n).as_ref() == Ok(n) && root.join(n).join(CHARACTER).is_file())
        .map(|n| {
            let m = meta(root, &n);
            (n, m)
        })
        .collect();
    v.sort_by(|a, b| b.1.when.cmp(&a.1.when).then_with(|| b.0.cmp(&a.0)));
    v
}

pub fn delete(root: &Path, name: &str) -> Result<(), String> {
    let name = clean_name(name)?;
    std::fs::remove_dir_all(root.join(&name)).map_err(|e| format!("snapshot `{name}`: {e}"))
}

/// `base`, or `base-2`, `base-3`... if it is taken.
pub fn free_name(root: &Path, base: &str) -> String {
    let base: String = base.chars().take(MAX_NAME - 5).collect();
    let mut name = base.clone();
    let mut n = 2;
    while root.join(&name).exists() {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

/// Deletes all but the newest [`KEEP_AUTOS`] automatic backups of each slot; never a named
/// snapshot.
pub fn prune_autos(root: &Path) {
    let mut kept: BTreeMap<String, usize> = BTreeMap::new();
    for (name, m) in list(root) {
        if !name.starts_with(AUTO) {
            continue;
        }
        let n = kept.entry(m.slot).or_default();
        *n += 1;
        if *n > KEEP_AUTOS {
            let _ = delete(root, &name);
        }
    }
}

/// One file holding the snapshot.
pub fn export(name: &str, f: &Files, meta: &Meta) -> String {
    serde_json::to_string_pretty(&Bundle {
        kind: KIND.into(),
        name: name.into(),
        meta: meta.clone(),
        files: f.clone(),
    })
    .unwrap_or_default()
}

/// Is this text an exported snapshot (so `export` may write over it)?
pub fn is_export(text: &str) -> bool {
    serde_json::from_str::<Bundle>(text).is_ok_and(|b| b.kind == KIND)
}

/// Reads an exported snapshot: its name, files and meta. Refused unless this build would load
/// every part of it.
pub fn import(text: &str) -> Result<(String, Files, Meta), String> {
    if text.len() as u64 > MAX_IMPORT {
        return Err("too large for a snapshot".into());
    }
    let b: Bundle = serde_json::from_str(text).map_err(|e| format!("not a snapshot: {e}"))?;
    if b.kind != KIND {
        return Err("not a snapshot of this game".into());
    }
    let c = check(&b.files)?;
    let name = b.name.trim_start_matches(AUTO);
    let name = clean_own_name(name).unwrap_or_else(|_| "imported".into());
    // The file's own words about itself are only shown: take what can be checked from the save.
    let short = |s: &str| s.chars().filter(|c| !c.is_control()).take(40).collect();
    let meta = Meta {
        character: c.name.clone(),
        level: c.combat_level(),
        when: b.meta.when.min(253_402_300_799),
        slot: String::new(),
        zone: short(&b.meta.zone),
        game: short(&b.meta.game),
        ..b.meta
    };
    Ok((name, b.files, meta))
}

/// Reads a file for [`import`], within its size limit.
pub fn read_import(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let bad = |e: std::io::Error| format!("can't read {}: {e}", path.display());
    let f = std::fs::File::open(path).map_err(bad)?;
    let mut text = String::new();
    f.take(MAX_IMPORT + 1)
        .read_to_string(&mut text)
        .map_err(bad)?;
    Ok(text)
}

/// Where a slot's files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub character: PathBuf,
    pub account: PathBuf,
    pub world: PathBuf,
}

/// The slot's files as they are on disk (after everything queued is written).
pub fn read_slot(s: &Slot) -> Result<Files, String> {
    savefile::flush();
    let read = |p: &Path| std::fs::read_to_string(p);
    let opt = |p: &Path| match read(p) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", p.display())),
    };
    Ok(Files {
        character: read(&s.character).map_err(|e| format!("{}: {e}", s.character.display()))?,
        account: opt(&s.account)?,
        world: opt(&s.world)?,
    })
}

/// Puts files into a slot. A part the snapshot doesn't have is left alone.
pub fn write_slot(s: &Slot, f: &Files) -> Result<(), String> {
    let write = |p: &Path, t: &str| {
        savefile::write_atomic(p, t).map_err(|e| format!("{}: {e}", p.display()))
    };
    // (The account first: if the disk is full, the character is still the old one.)
    if let Some(a) = &f.account {
        write(&s.account, a)?;
    }
    if let Some(w) = &f.world {
        write(&s.world, w)?;
    }
    write(&s.character, &f.character)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Dir {
        fn new(tag: &str) -> Self {
            let d = std::env::temp_dir().join(format!("coop-snap-{tag}-{}", std::process::id()));
            std::fs::remove_dir_all(&d).ok();
            std::fs::create_dir_all(&d).unwrap();
            Self(d)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn files(coins: u32) -> Files {
        let mut c = Character::new("Ada");
        c.coins = coins;
        Files {
            character: c.to_json(),
            account: Some(Account::default().to_json()),
            world: Some(WorldProgress::default().to_json()),
        }
    }

    fn at(when: u64) -> Meta {
        Meta {
            when,
            character: "Ada".into(),
            level: 1,
            zone: "hub".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_snapshot_brings_every_byte_back() {
        let d = Dir::new("round");
        let root = d.0.join("dev_snapshots");
        let slot = Slot {
            character: d.0.join("characters/ada.json"),
            account: d.0.join("characters.account.json"),
            world: d.0.join("world_progress/ada.json"),
        };
        let mut f = files(5);
        f.character.push_str("\n\n  "); // Not how we would write it: kept anyway.
        write_slot(&slot, &f).unwrap();
        // A save still on its way to the disk is part of it.
        let world = f.world.clone().unwrap() + " ";
        savefile::write_atomic_soon(&slot.world, move || world);
        let read = read_slot(&slot).unwrap();
        assert_eq!(read.character, f.character);
        assert!(read.world.as_ref().unwrap().ends_with(' '));
        save(&root, "one", &read, &at(10)).unwrap();
        write_slot(&slot, &files(999)).unwrap();
        write_slot(&slot, &load(&root, "one").unwrap()).unwrap();
        assert_eq!(read_slot(&slot).unwrap(), read);
        assert_eq!(meta(&root, "one"), at(10));
        // Saving over a name replaces it whole.
        let mut less = files(7);
        less.world = None;
        save(&root, "one", &less, &at(11)).unwrap();
        assert_eq!(load(&root, "one").unwrap(), less);
        assert_eq!(list(&root).len(), 1, "no half-written ones left");
        delete(&root, "one").unwrap();
        assert!(delete(&root, "one").is_err() && load(&root, "one").is_err());
    }

    #[test]
    fn names_never_leave_the_folder() {
        for bad in [
            "", " ", "..", "../x", "a/b", "a\\b", "/etc", "c:x", ".hidden", "a.b", "nul", "COM1",
            "é", "a\0b",
        ] {
            assert!(clean_name(bad).is_err(), "{bad:?}");
            assert!(load(Path::new("/tmp"), bad).is_err(), "{bad:?}");
            assert!(delete(Path::new("/tmp"), bad).is_err(), "{bad:?}");
        }
        assert!(clean_name(&"x".repeat(MAX_NAME + 1)).is_err());
        assert_eq!(clean_name(" Before Boss_2 ").unwrap(), "before-boss_2");
        assert!(clean_own_name("auto-x").is_err());
        assert!(clean_own_name("combat").is_ok());
    }

    #[test]
    fn only_old_automatic_backups_are_cleaned_up() {
        let d = Dir::new("prune");
        save(&d.0, "mine", &files(1), &at(1)).unwrap();
        for i in 0..14 {
            save(&d.0, &format!("auto-{i:02}"), &files(1), &at(100 + i)).unwrap();
        }
        prune_autos(&d.0);
        let names: Vec<String> = list(&d.0).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names.len(), KEEP_AUTOS + 1);
        assert_eq!(names[0], "auto-13");
        assert_eq!(names[KEEP_AUTOS - 1], "auto-04");
        assert_eq!(names[KEEP_AUTOS], "mine");
        assert_eq!(free_name(&d.0, "mine"), "mine-2");
        assert_eq!(free_name(&d.0, "new"), "new");
    }

    #[test]
    fn one_characters_backups_never_push_out_anothers() {
        let d = Dir::new("slots");
        let of = |slot: &str, when: u64| Meta {
            slot: slot.into(),
            ..at(when)
        };
        // Oldest of all: the real character's, and ones from before slots were noted.
        for (i, slot) in ["ada", ""].into_iter().enumerate() {
            for k in 0..2 {
                let when = 10 * i as u64 + k;
                save(
                    &d.0,
                    &format!("auto-a{when:02}"),
                    &files(1),
                    &of(slot, when),
                )
                .unwrap();
            }
        }
        for i in 0..14 {
            let m = of("dev_mid", 100 + i);
            save(&d.0, &format!("auto-t{i:02}"), &files(1), &m).unwrap();
        }
        prune_autos(&d.0);
        let left = list(&d.0);
        let count = |slot: &str| left.iter().filter(|(_, m)| m.slot == slot).count();
        assert_eq!((count("ada"), count("")), (2, 2));
        assert_eq!(count("dev_mid"), KEEP_AUTOS);
        assert!(left.iter().all(|(n, _)| n != "auto-t03"));
        // A meta file without the slot still loads.
        let old: Meta = serde_json::from_str(r#"{"when":5,"character":"Ada"}"#).unwrap();
        assert_eq!((old.when, old.slot.as_str()), (5, ""));
    }

    #[test]
    fn an_export_comes_back_the_same_and_garbage_is_refused() {
        let f = files(42);
        let text = export("auto-x", &f, &at(77));
        assert!(is_export(&text) && !is_export("{}"));
        let (name, back, meta) = import(&text).unwrap();
        assert_eq!((name.as_str(), &back), ("x", &f));
        assert_eq!((meta.when, meta.character.as_str()), (77, "Ada"));
        let with = |c: &str, a: Option<&str>, w: Option<&str>| {
            export(
                "x",
                &Files {
                    character: c.into(),
                    account: a.map(str::to_owned),
                    world: w.map(str::to_owned),
                },
                &Meta::default(),
            )
        };
        let good = f.character.as_str();
        for bad in [
            String::new(),
            "junk".into(),
            "{}".into(),
            "[]".into(),
            text.replace(KIND, "something-else"),
            text[..text.len() / 2].to_owned(),
            with("", None, None),
            with("{}", None, None),
            with(r#"{"version":99,"character":{}}"#, None, None),
            with(good, Some("not json"), None),
            with(good, Some(r#"{"version":99}"#), None),
            with(good, None, Some("[1]")),
            "[".repeat(100_000),
        ] {
            let short: String = bad.chars().take(60).collect();
            assert!(import(&bad).is_err(), "{short}");
        }
        // A bad name inside is replaced, never used as a path.
        let (name, ..) = import(&export("../../x", &f, &at(1))).unwrap();
        assert_eq!(name, "imported");
    }

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(stamp(951_782_400), "20000229-000000");
        assert_eq!(date(1_798_002_720), "2026-12-23 05:12 UTC");
    }
}
