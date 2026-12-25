//! Local bots (`bots`) and the local server (`serve`): the command lines. Starting and stopping
//! the processes is `nodes/game/dev/network.rs`.

use std::path::{Path, PathBuf};

/// Most bots at once (with you: a full party).
pub const MAX_BOTS: u32 = 7;
/// What a bot can do (the first is the default).
pub const KINDS: [&str; 4] = ["fight", "pilot", "monkey", "wander"];
/// A bot leaves by itself after this long (s), whatever happened to the game that started it.
pub const LIFETIME: f32 = 2.0 * 3600.0;

/// How to start this game again.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub exe: PathBuf,
    /// The project folder when running from source (an exported game finds its own data).
    pub project: Option<PathBuf>,
}

/// Where bots go and what they do.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub url: String,
    pub world: String,
    pub zone: String,
    pub kind: String,
    /// Combat level of our character: pilots play one like it.
    pub level: u16,
}

pub fn bot_name(n: u32) -> String {
    format!("Devbot{n}")
}

/// The arguments of bot `n` (from 1); its log goes to `log`.
pub fn bot_args(l: &Launch, p: &Plan, n: u32, log: Option<&Path>) -> Vec<String> {
    let mut a = vec!["--headless".to_owned()];
    if let Some(dir) = &l.project {
        a.push("--path".into());
        a.push(dir.to_string_lossy().into_owned());
    }
    if let Some(f) = log {
        a.push("--log-file".into());
        a.push(f.to_string_lossy().into_owned());
    }
    a.push("--".into());
    a.push(format!("--connect={}", p.url));
    a.push(format!("--world={}", p.world));
    a.push(format!("--zone={}", p.zone));
    a.push(format!("--name={}", bot_name(n)));
    a.push(format!("--profile=devbot{n}"));
    // (Its dev tools stay on: as the zone's authority it runs the lines you send there.)
    a.push("--dev-bot".into());
    let more: &[String] = &match p.kind.as_str() {
        "pilot" => vec![
            "--pilot".into(),
            format!("--pilot-seed={n}"),
            format!("--pilot-level={}", p.level.max(1)),
            format!("--pilot-sweep={LIFETIME}"),
        ],
        "monkey" => vec![format!("--monkey={LIFETIME}"), format!("--monkey-seed={n}")],
        "wander" => vec!["--bot".into()],
        _ => vec!["--bot".into(), "--fight".into(), "--kit-bot".into()],
    };
    a.extend_from_slice(more);
    a
}

/// A command line to paste into a terminal.
pub fn shell(exe: &Path, args: &[String]) -> String {
    let quote = |s: &str| {
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_=./:\\,+".contains(c);
        if !s.is_empty() && s.chars().all(plain) {
            s.to_owned()
        } else {
            format!("\"{s}\"")
        }
    };
    std::iter::once(quote(&exe.to_string_lossy()))
        .chain(args.iter().map(|a| quote(a)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where the relay server's program may be: next to the game (or its folder's `server/`), or
/// built from source.
pub fn server_places(l: &Launch) -> Vec<PathBuf> {
    let file = format!("coop-server{}", std::env::consts::EXE_SUFFIX);
    let mut v = Vec::new();
    match &l.project {
        Some(p) => {
            for build in ["release", "debug"] {
                v.push(p.join("..").join("target").join(build).join(&file));
            }
        }
        None => {
            // (macOS: the app bundle's folder is three up from the program.)
            for dir in l.exe.ancestors().skip(1).take(4) {
                v.push(dir.join(&file));
                v.push(dir.join("server").join(&file));
            }
        }
    }
    v
}

/// (Whoever starts it from here has the developer tools, and is to have them there too.)
pub fn server_args(port: u16) -> Vec<String> {
    ["--allow-dev", "--bind", "127.0.0.1", "--port"]
        .into_iter()
        .map(str::to_owned)
        .chain([port.to_string()])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::options::LaunchOptions;

    fn plan(kind: &str) -> Plan {
        Plan {
            url: "ws://127.0.0.1:7777".into(),
            world: "my world".into(),
            zone: "rootwound".into(),
            kind: kind.into(),
            level: 12,
        }
    }

    fn source() -> Launch {
        Launch {
            exe: "/usr/bin/godot".into(),
            project: Some("/src/godot".into()),
        }
    }

    #[test]
    fn the_game_understands_a_bots_command_line() {
        for kind in KINDS {
            let a = bot_args(&source(), &plan(kind), 3, None);
            let user = a.iter().skip_while(|x| *x != "--").skip(1);
            let o = LaunchOptions::parse(user);
            assert_eq!(o.connect.as_deref(), Some("ws://127.0.0.1:7777"));
            assert_eq!(o.world.as_deref(), Some("my world"));
            assert_eq!(o.name.as_deref(), Some("Devbot3"));
            assert_eq!(o.save_file_name(), "character_devbot3.json");
            assert!(!o.no_dev_tools);
            assert_eq!(o.bot, matches!(kind, "fight" | "wander"), "{kind}");
            assert_eq!(o.fight, kind == "fight");
            assert_eq!(o.monkey.is_some(), kind == "monkey");
        }
        assert!(bot_args(&source(), &plan("pilot"), 1, None).contains(&"--pilot-level=12".into()));
    }

    #[test]
    fn only_a_game_from_source_names_its_project() {
        let a = bot_args(&source(), &plan("fight"), 1, Some(Path::new("/tmp/b.log")));
        assert_eq!(
            a[..5],
            [
                "--headless",
                "--path",
                "/src/godot",
                "--log-file",
                "/tmp/b.log"
            ]
        );
        let exported = Launch {
            exe: "/games/lanterns/game.x86_64".into(),
            project: None,
        };
        let b = bot_args(&exported, &plan("fight"), 1, None);
        assert_eq!(b[..2], ["--headless", "--"]);
        let places = server_places(&exported);
        assert!(
            places
                .iter()
                .any(|p| p.starts_with("/games/lanterns/server"))
        );
        assert!(server_places(&source())[0].starts_with("/src/godot/../target/release"));
    }

    #[test]
    fn command_lines_are_quoted_for_a_terminal() {
        let l = shell(
            Path::new("/a b/game"),
            &bot_args(&source(), &plan("wander"), 1, None),
        );
        assert!(
            l.starts_with("\"/a b/game\" --headless --path /src/godot -- "),
            "{l}"
        );
        assert!(l.contains("\"--world=my world\""), "{l}");
    }
}
