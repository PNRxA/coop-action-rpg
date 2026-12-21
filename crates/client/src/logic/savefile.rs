//! Crash-safe save files: every save (character, account, world progress, settings) is written
//! to a temporary file, flushed to disk, then renamed over the old one, which is first kept as
//! `<file>.bak`. Loading falls back to the backup when the main file is missing its contents or
//! is unreadable (e.g. a crash or a full disk during an older, non-atomic write).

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
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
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
    if path.exists() {
        // The previous good save; a copy (not a rename) so `path` never goes missing.
        let _ = std::fs::copy(path, backup_path(path));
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
        // Without a usable backup the main file's error comes back.
        std::fs::write(backup_path(&p), "junk").unwrap();
        assert!(read_with_backup(&p, parse, |_| false).is_err());
        // Errors the caller wants to keep (a newer version) never use the backup.
        std::fs::write(&p, "x").unwrap();
        write_atomic(&backup_path(&p), "5").unwrap();
        assert!(read_with_backup(&p, parse, |_| true).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
