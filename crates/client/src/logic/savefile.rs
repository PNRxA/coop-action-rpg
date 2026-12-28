//! Crash-safe save files: every save (character, account, world progress, settings) is written
//! to a temporary file, flushed to disk, then renamed over the old one, which is first kept as
//! `<file>.bak`. Loading falls back to the backup when the main file is missing its contents or
//! is unreadable (e.g. a crash or a full disk during an older, non-atomic write).
//!
//! Frequent saves (a kill, a pickup) can go through [`write_atomic_soon`]: the same write, on a
//! background thread, so the game never waits for the disk. Writes keep their order: one
//! queue, one writer; a queued write is only replaced by a newer write of the same file queued
//! right behind it (so what is on disk is always a state the synchronous sequence would have
//! passed through). [`write_atomic`] and every read first wait for the queue ([`flush`]), so a
//! synchronous save (a trade step, quitting) is on disk, after everything before it, when it
//! returns.

use std::io::Write;
use std::path::{Path, PathBuf};

/// `<path>.bak` (e.g. `ann.json.bak`).
pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".bak");
    PathBuf::from(s)
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

/// Writes `contents` to `path` atomically, keeping the previous version as `<path>.bak`.
/// Waits for queued background writes first (they come before this one).
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    flush();
    write_now(path, contents)
}

fn write_now(path: &Path, contents: &str) -> std::io::Result<()> {
    let t0 = std::time::Instant::now();
    let r = write_atomic_inner(path, contents);
    super::perf::event(super::perf::Sys::Save, t0.elapsed().as_secs_f64() * 1000.0);
    r
}

fn write_atomic_inner(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = tmp_path(path);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(contents.as_bytes())?;
        // On disk before the rename, so a crash leaves either the old or the new file whole.
        f.sync_all()?;
    }
    // The previous good save; a copy (not a rename) so `path` never goes missing. An empty file (a
    // crash) is none: the game is playing the backup then, and it stays until this one is in place.
    if let Ok(old) = std::fs::read(path)
        && old.iter().any(|b| *b != 0)
    {
        let _ = std::fs::write(backup_path(path), old);
    }
    std::fs::rename(&tmp, path)?;
    #[cfg(unix)]
    if let Some(dir) = path.parent()
        && let Ok(d) = std::fs::File::open(if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        })
    {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Reads `path`; parses with `parse`; if that fails (or the file is empty / missing while a
/// backup exists) tries `<path>.bak`. Returns the value and whether the backup was used. The
/// error is the main file's when both fail. `keep_error` errors (e.g. "made by a newer
/// version") are returned at once: the backup must not silently replace such a file.
pub fn read_with_backup<T, E>(
    path: &Path,
    parse: impl Fn(&str) -> Result<T, E>,
    keep_error: impl Fn(&E) -> bool,
) -> Result<(T, bool), E>
where
    E: From<std::io::Error>,
{
    flush();
    let main = std::fs::read_to_string(path)
        .map_err(E::from)
        .and_then(|s| parse(&s));
    match main {
        Ok(v) => Ok((v, false)),
        Err(e) if keep_error(&e) => Err(e),
        Err(e) => match std::fs::read_to_string(backup_path(path)) {
            Ok(s) => match parse(&s) {
                Ok(v) => Ok((v, true)),
                Err(_) => Err(e),
            },
            Err(_) => Err(e),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Background writes
// ---------------------------------------------------------------------------------------------

/// What makes the text of a queued file: on the writer's thread, since that takes the longer the more
/// somebody owns.
type Contents = Box<dyn FnOnce() -> String + Send>;

#[derive(Default)]
struct Queue {
    items: std::collections::VecDeque<(PathBuf, Contents)>,
    /// A write is in progress on the writer thread.
    busy: bool,
    started: bool,
}

static QUEUE: std::sync::Mutex<Queue> = std::sync::Mutex::new(Queue {
    items: std::collections::VecDeque::new(),
    busy: false,
    started: false,
});
static WAKE: std::sync::Condvar = std::sync::Condvar::new();

/// Queues an atomic write of `path` for the background writer and returns at once. A write
/// that fails is reported on stderr (`[save] ...`); the next save of the file retries.
pub fn write_atomic_soon(path: &Path, contents: impl FnOnce() -> String + Send + 'static) {
    let Ok(mut q) = QUEUE.lock() else {
        let _ = write_now(path, &contents());
        return;
    };
    if !q.started {
        let spawned = std::thread::Builder::new()
            .name("save-writer".into())
            .spawn(writer)
            .is_ok();
        if !spawned {
            drop(q);
            let _ = write_now(path, &contents());
            return;
        }
        q.started = true;
    }
    // Only the newest version of a file queued right behind itself survives.
    match q.items.back_mut() {
        Some((p, c)) if p == path => *c = Box::new(contents),
        _ => q.items.push_back((path.to_owned(), Box::new(contents))),
    }
    WAKE.notify_all();
}

/// Waits until every queued background write is on disk.
pub fn flush() {
    let Ok(mut q) = QUEUE.lock() else {
        return;
    };
    while q.busy || !q.items.is_empty() {
        q = match WAKE.wait(q) {
            Ok(q) => q,
            Err(_) => return,
        };
    }
}

fn writer() {
    loop {
        let (path, contents) = {
            let Ok(mut q) = QUEUE.lock() else {
                return;
            };
            loop {
                if let Some(item) = q.items.pop_front() {
                    q.busy = true;
                    break item;
                }
                q = match WAKE.wait(q) {
                    Ok(q) => q,
                    Err(_) => return,
                };
            }
        };
        if let Err(e) = write_now(&path, &contents()) {
            eprintln!("[save] failed to save {}: {e}", path.display());
        }
        if let Ok(mut q) = QUEUE.lock() {
            q.busy = false;
        }
        WAKE.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("savefile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn parse(s: &str) -> Result<u32, std::io::Error> {
        s.trim().parse().map_err(|_| std::io::Error::other("bad"))
    }

    #[test]
    fn writes_atomically_and_keeps_a_backup() {
        let d = dir("a");
        let p = d.join("x.json");
        write_atomic(&p, "1").unwrap();
        assert!(!backup_path(&p).exists());
        write_atomic(&p, "2").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "2");
        assert_eq!(std::fs::read_to_string(backup_path(&p)).unwrap(), "1");
        assert!(!tmp_path(&p).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_corrupt_save_falls_back_to_the_backup() {
        let d = dir("b");
        let p = d.join("x.json");
        write_atomic(&p, "7").unwrap();
        write_atomic(&p, "8").unwrap();
        // A torn write / zero-length file from a crash.
        std::fs::write(&p, "").unwrap();
        assert_eq!(read_with_backup(&p, parse, |_| false).unwrap(), (7, true));
        // The next save doesn't put the torn file in the backup's place.
        write_atomic(&p, "9").unwrap();
        assert_eq!(std::fs::read_to_string(backup_path(&p)).unwrap(), "7");
        std::fs::write(&p, "").unwrap();
        // Without a usable backup the main file's error comes back.
        std::fs::write(backup_path(&p), "junk").unwrap();
        assert!(read_with_backup(&p, parse, |_| false).is_err());
        // Errors the caller wants to keep (a newer version) never use the backup.
        std::fs::write(&p, "x").unwrap();
        write_atomic(&backup_path(&p), "5").unwrap();
        assert!(read_with_backup(&p, parse, |_| true).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn background_writes_land_in_order_and_sync_writes_wait_for_them() {
        let d = dir("c");
        let (a, b) = (d.join("a.json"), d.join("b.json"));
        for i in 0..50 {
            write_atomic_soon(&a, move || format!("{i}"));
        }
        write_atomic_soon(&b, || "b1".into());
        write_atomic_soon(&a, || "last".into());
        // A synchronous write (and any read) comes after everything queued before it.
        write_atomic(&b, "b2").unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "last");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b2");
        assert_eq!(std::fs::read_to_string(backup_path(&b)).unwrap(), "b1");
        write_atomic_soon(&a, || "7".into());
        assert_eq!(read_with_backup(&a, parse, |_| false).unwrap(), (7, false));
        let _ = std::fs::remove_dir_all(&d);
    }
}
