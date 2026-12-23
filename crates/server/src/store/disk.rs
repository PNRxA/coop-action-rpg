//! Files that are whole or not there at all.
//!
//! [`write`] puts a new version next to the old one, flushes it to the disk and renames it over
//! the old one, which stays as `<file>.prev`; about once an hour of use the old one also moves
//! into the ring `<file>.1` (newest) to `<file>.3`. [`read`] takes the newest version that can
//! be read. One that can't is renamed `<file>.broken-<time>` and never touched again; one a
//! newer server wrote is left where it is ([`ReadError::Newer`]).

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Rotating backups kept of a file, besides the version before the current one.
pub const BACKUPS: u32 = 3;
/// Least age of the newest rotating backup before another is made.
pub const BACKUP_EVERY: Duration = Duration::from_secs(60 * 60);

pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

fn sync_dir(dir: &Path) {
    // (Windows can't open a directory as a file; NTFS journals the rename.)
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// `create_dir_all`, with every new directory entry on the disk when it returns.
pub fn make_dir(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    for d in dir.ancestors().skip(1).take(3) {
        if !d.as_os_str().is_empty() {
            sync_dir(d);
        }
    }
    Ok(())
}

/// A new file; if `private`, one that only this user can read (where the file system has such a
/// thing: on some mounted ones every file belongs to somebody else and has one mode for all. The
/// worlds matter more, so they are kept there too, with a word in the log).
fn create(path: &Path, private: bool) -> io::Result<File> {
    let mut o = File::options();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        // (One left over from a crash would keep its own mode, and whoever has it open.)
        if fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
            let _ = fs::remove_file(path);
        }
        let f = o.mode(0o600).open(path)?;
        let _ = set_private(&f, path);
        if f.metadata()
            .map_or(true, |m| m.permissions().mode() & 0o077 != 0)
        {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| {
                tracing::warn!(
                    file = %path.display(),
                    "this file system doesn't keep files private: others on this machine may be \
                     able to read the server's keys"
                );
            });
        }
        return Ok(f);
    }
    #[cfg(not(unix))]
    let _ = private;
    o.open(path)
}

#[cfg(unix)]
fn set_private(f: &File, path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    // (Tests: a folder as on a file system that has no modes.)
    if cfg!(test) && path.to_string_lossy().contains("-no-modes-") {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    f.set_permissions(fs::Permissions::from_mode(0o600))
}

/// [`write`] for a file with a key in it: nobody else on this machine may read it. (Its backups
/// are earlier versions under other names, so the same goes for them.)
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, true)
}

/// Replaces `path` by `contents`, whole and on the disk when it returns `Ok`. On an error the
/// old version is still in place.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, false)
}

fn replace(path: &Path, contents: &[u8], private: bool) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    make_dir(dir)?;
    let tmp = with_suffix(path, ".tmp");
    let written = (|| {
        let mut f = create(&tmp, private)?;
        f.write_all(contents)?;
        f.sync_all()
    })();
    if let Err(e) = written {
        // A half-written file would only take the space that is missing.
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // The version to be replaced, under a name of its own until the new one is in place (so a
    // rename that fails again and again doesn't push the older backups out).
    let old = with_suffix(path, ".old");
    let had_one = path.exists();
    if had_one {
        link(path, &old);
    }
    fs::rename(&tmp, path)?;
    sync_dir(dir);
    // (Windows doesn't wait for the disk with a rename, but does when the file is flushed.)
    #[cfg(windows)]
    File::options().write(true).open(path)?.sync_all()?;
    if had_one {
        keep_old(path, &old);
    }
    Ok(())
}

/// `to` becomes another name of `from`, or a copy where the file system has no links. Backups
/// failing never keeps a new version from being written.
fn link(from: &Path, to: &Path) {
    let _ = fs::remove_file(to);
    if fs::hard_link(from, to).is_err() {
        let _ = fs::copy(from, to);
    }
}

/// Keeps the replaced version, `old`, as `.prev` and now and then in the ring.
fn keep_old(path: &Path, old: &Path) {
    let newest = with_suffix(path, ".1");
    let due = fs::metadata(&newest)
        .and_then(|m| m.modified())
        .map_or(true, |t| {
            // (A clock that was set back must not stop the backups for good.)
            SystemTime::now()
                .duration_since(t)
                .map_or(true, |age| age >= BACKUP_EVERY)
        });
    if due {
        for n in (1..BACKUPS).rev() {
            let _ = fs::rename(
                with_suffix(path, &format!(".{n}")),
                with_suffix(path, &format!(".{}", n + 1)),
            );
        }
        link(old, &newest);
    }
    let _ = fs::rename(old, with_suffix(path, ".prev"));
}

#[derive(Debug)]
pub enum ReadError {
    /// There is no such file (nor a backup of it).
    Missing,
    /// A newer server wrote it.
    Newer(u32),
    /// Neither the file nor any backup can be read; it was set aside.
    Broken(String),
    /// The disk refused (no permission, an I/O error): nothing is known about the contents.
    Io(io::Error),
}

/// What a parser makes of a file.
pub enum Parsed<T> {
    Ok(T),
    Newer(u32),
    Bad(String),
}

/// Reads `path`, or the newest backup that can be read if it can't. The flag says that a backup
/// was used.
pub fn read<T>(path: &Path, parse: impl Fn(&[u8]) -> Parsed<T>) -> Result<(T, bool), ReadError> {
    let mut trouble = None;
    match fs::read(path) {
        Ok(bytes) => match parse(&bytes) {
            Parsed::Ok(v) => return Ok((v, false)),
            Parsed::Newer(v) => return Err(ReadError::Newer(v)),
            Parsed::Bad(why) => {
                set_aside(path);
                trouble = Some(why);
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(ReadError::Io(e)),
    }
    let mut suffixes = vec![".prev".to_owned()];
    suffixes.extend((1..=BACKUPS).map(|n| format!(".{n}")));
    for s in suffixes {
        let p = with_suffix(path, &s);
        match fs::read(&p) {
            Ok(bytes) => match parse(&bytes) {
                Parsed::Ok(v) => {
                    tracing::warn!(
                        file = %path.display(),
                        backup = %p.display(),
                        "unreadable or missing; using a backup"
                    );
                    return Ok((v, true));
                }
                Parsed::Newer(v) => return Err(ReadError::Newer(v)),
                Parsed::Bad(why) => {
                    set_aside(&p);
                    trouble.get_or_insert(why);
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(ReadError::Io(e)),
        }
    }
    Err(trouble.map_or(ReadError::Missing, ReadError::Broken))
}

/// Renames an unreadable file out of the way, under a name nothing uses.
fn set_aside(path: &Path) {
    let secs = super::now();
    for n in 0..100 {
        let to = with_suffix(path, &format!(".broken-{secs}-{n}"));
        if to.exists() {
            continue;
        }
        match fs::rename(path, &to) {
            Ok(()) => tracing::error!(kept = %to.display(), "unreadable file set aside"),
            Err(e) => tracing::error!(file = %path.display(), "unreadable, can't set aside: {e}"),
        }
        return;
    }
}

/// Whether an unreadable version of `path` was set aside.
pub fn was_set_aside(path: &Path) -> io::Result<bool> {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return Ok(false);
    };
    let broken = format!("{name}.");
    let entries = match fs::read_dir(path.parent().unwrap_or(Path::new("."))) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        entries => entries?,
    };
    for e in entries {
        let name = e?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&broken) && name.contains(".broken-") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Deletes `path` and its backups (not what was set aside).
pub fn remove(path: &Path) -> io::Result<()> {
    for s in [".prev", ".1", ".2", ".3", ".tmp", ".old"] {
        let _ = fs::remove_file(with_suffix(path, s));
    }
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(b: &[u8]) -> Parsed<String> {
        match std::str::from_utf8(b) {
            Ok(s) if s.starts_with("new") => Parsed::Newer(9),
            Ok(s) if s.starts_with("ok") => Parsed::Ok(s.to_owned()),
            _ => Parsed::Bad("not ok".into()),
        }
    }

    #[test]
    fn a_torn_file_falls_back_and_is_kept_aside() {
        let d = crate::store::test_dir("torn");
        let p = d.join("a.json");
        assert!(matches!(read(&p, parse), Err(ReadError::Missing)));
        write(&p, b"ok 1").unwrap();
        write(&p, b"ok 2").unwrap();
        assert_eq!(read(&p, parse).unwrap(), ("ok 2".into(), false));
        fs::write(&p, b"garbage").unwrap();
        assert_eq!(read(&p, parse).unwrap(), ("ok 1".into(), true));
        let aside: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".broken-"))
            .collect();
        assert_eq!(aside.len(), 1);
        assert_eq!(fs::read(aside[0].path()).unwrap(), b"garbage");
        // The next write doesn't touch what was set aside.
        write(&p, b"ok 3").unwrap();
        assert_eq!(fs::read(aside[0].path()).unwrap(), b"garbage");
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_newer_file_is_left_alone() {
        let d = crate::store::test_dir("newer");
        let p = d.join("a.json");
        write(&p, b"ok 1").unwrap();
        fs::write(&p, b"new stuff").unwrap();
        assert!(matches!(read(&p, parse), Err(ReadError::Newer(9))));
        assert_eq!(fs::read(&p).unwrap(), b"new stuff");
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn backups_rotate_by_age() {
        let d = crate::store::test_dir("rotate");
        let p = d.join("a.json");
        let old = SystemTime::now() - BACKUP_EVERY * 2;
        for n in 0..6 {
            write(&p, format!("ok {n}").as_bytes()).unwrap();
            // (Every version looks two hours old.)
            for s in ["", ".1"] {
                if let Ok(f) = File::options().write(true).open(with_suffix(&p, s)) {
                    f.set_modified(old).unwrap();
                }
            }
        }
        let text = |s: &str| fs::read_to_string(with_suffix(&p, s)).unwrap();
        assert_eq!(
            [text(""), text(".prev"), text(".1"), text(".2"), text(".3")],
            ["ok 5", "ok 4", "ok 4", "ok 3", "ok 2"]
        );
        // A young backup stays.
        File::options()
            .write(true)
            .open(with_suffix(&p, ".1"))
            .unwrap()
            .set_modified(SystemTime::now())
            .unwrap();
        write(&p, b"ok 6").unwrap();
        assert_eq!(text(".1"), "ok 4");
        fs::remove_dir_all(&d).ok();
    }
}
