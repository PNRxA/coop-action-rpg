//! This player's private key (docs/WORLD_STORE.md#who-is-who): 32 random bytes made once on this
//! machine, kept in `player_key.json` beside the saves. Servers that keep their worlds know a
//! returning player by it. It is never logged and never shown to other players, and a world
//! only ever sees `PlayerKey::for_world`.

use std::path::Path;

use coop_protocol::PlayerKey;

/// What [`load_or_make`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// The key made earlier.
    Kept,
    /// There was none: a new player.
    Made,
    /// There was one, but it can't be read (nor its backup): it was set aside and a new one
    /// made, so servers take this player for somebody new.
    Lost,
}

fn parse(text: &str) -> Result<PlayerKey, std::io::Error> {
    let bad = || std::io::Error::other("not a player key");
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
    let hex = v["key"]
        .as_str()
        .filter(|h| h.len() == 64)
        .ok_or_else(bad)?;
    let mut key = [0u8; 32];
    for (b, pair) in key.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let pair = std::str::from_utf8(pair).map_err(|_| bad())?;
        *b = u8::from_str_radix(pair, 16).map_err(|_| bad())?;
    }
    Ok(PlayerKey(key))
}

/// The key in `path`, made now if there is none. `Err`: the disk doesn't take it; then join
/// without one (a key that is gone tomorrow would leave goods behind on servers).
pub fn load_or_make(path: &Path) -> std::io::Result<(PlayerKey, Found)> {
    use super::savefile;
    let there = path.exists() || savefile::backup_path(path).exists();
    match savefile::read_with_backup(path, parse, |_| false) {
        Ok((k, _)) => return Ok((k, Found::Kept)),
        Err(e) if there && e.kind() == std::io::ErrorKind::PermissionDenied => return Err(e),
        Err(_) => {}
    }
    if path.exists() {
        std::fs::rename(path, path.with_extension("json.broken"))?;
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(std::io::Error::other)?;
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let text = format!(
        "{{\n  \"version\": 1,\n  \"key\": \"{hex}\",\n  \"note\": \"Private. Whoever has this file is you on every server. Copy it along with your saves; give it to nobody.\"\n}}\n"
    );
    savefile::write_atomic(path, &text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).ok();
    }
    Ok((
        PlayerKey(key),
        if there { Found::Lost } else { Found::Made },
    ))
}

/// A random id that is never 0 (characters, store requests, trades).
pub fn random_id() -> u64 {
    loop {
        match getrandom::u64() {
            Ok(0) => {}
            Ok(n) => return n,
            Err(_) => {
                // No randomness from the system: the clock and an address will do for an id
                // (not for a key).
                let t = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |d| d.as_nanos() as u64);
                let here = &raw const t as u64;
                return (t ^ here.rotate_left(32)).max(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_a_lost_one_is_said() {
        let d = std::env::temp_dir().join(format!("coop-key-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let p = d.join("player_key.json");
        let (k, f) = load_or_make(&p).unwrap();
        assert_eq!(f, Found::Made);
        assert_eq!(load_or_make(&p).unwrap(), (k, Found::Kept));
        std::fs::write(&p, "{ torn").unwrap();
        let (other, f) = load_or_make(&p).unwrap();
        assert_eq!(f, Found::Lost);
        assert_ne!(other, k);
        assert_eq!(
            std::fs::read_to_string(d.join("player_key.json.broken")).unwrap(),
            "{ torn"
        );
        assert_eq!(load_or_make(&p).unwrap(), (other, Found::Kept));
        std::fs::remove_dir_all(&d).ok();
    }
}
