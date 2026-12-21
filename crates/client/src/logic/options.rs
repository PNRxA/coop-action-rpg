//! Launch options from Godot user command-line args (everything after `--`).
//!
//! ```text
//! godot --path godot -- --connect=ws://127.0.0.1:7777 --world=test --name=Ada --bot
//! godot --path godot -- --solo
//! godot --path godot -- --customise
//! godot --path godot -- --solo --rpg-selftest --shots=/tmp/shots
//! ```

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchOptions {
    /// Connect immediately to this server URL (skips the menu).
    pub connect: Option<String>,
    pub world: Option<String>,
    pub name: Option<String>,
    /// Start solo immediately (skips the menu).
    pub solo: bool,
    /// Drive the local player with a scripted input pattern (for headless smoke tests).
    pub bot: bool,
    /// Open the character creator directly.
    pub customise: bool,
    /// Save-profile suffix, so several local instances don't share a save file.
    pub profile: Option<String>,
    /// Run the scripted RPG-layer self-test (see `nodes/game/selftest.rs`).
    pub rpg_selftest: bool,
    /// Directory to save self-test screenshots into (needs a non-headless renderer).
    pub shots: Option<String>,
}

impl LaunchOptions {
    pub fn parse<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut o = Self::default();
        for a in args {
            let a = a.as_ref();
            let (key, val) = match a.split_once('=') {
                Some((k, v)) => (k, Some(v.to_owned())),
                None => (a, None),
            };
            match key {
                "--connect" => o.connect = val.filter(|v| !v.is_empty()),
                "--world" => o.world = val,
                "--name" => o.name = val,
                "--profile" => o.profile = val.filter(|v| !v.is_empty()),
                "--solo" => o.solo = true,
                "--bot" => o.bot = true,
                "--customise" => o.customise = true,
                "--rpg-selftest" => o.rpg_selftest = true,
                "--shots" => o.shots = val.filter(|v| !v.is_empty()),
                _ => {}
            }
        }
        o
    }

    /// File name of the character save for this profile.
    pub fn save_file_name(&self) -> String {
        match &self.profile {
            Some(p) => {
                let p: String = p
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .take(32)
                    .collect();
                format!("character_{p}.json")
            }
            None => "character.json".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_args() {
        let o = LaunchOptions::parse([
            "--connect=ws://h:1",
            "--world=w",
            "--name=Ada",
            "--bot",
            "--profile=a/../b",
            "--unknown",
            "--rpg-selftest",
            "--shots=/tmp/x",
        ]);
        assert!(o.rpg_selftest);
        assert_eq!(o.shots.as_deref(), Some("/tmp/x"));
        assert_eq!(o.connect.as_deref(), Some("ws://h:1"));
        assert_eq!(o.world.as_deref(), Some("w"));
        assert_eq!(o.name.as_deref(), Some("Ada"));
        assert!(o.bot && !o.solo);
        assert_eq!(o.save_file_name(), "character_ab.json");
        assert_eq!(
            LaunchOptions::parse(["--solo"]).save_file_name(),
            "character.json"
        );
    }
}
