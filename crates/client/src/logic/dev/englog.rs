//! The engine's own warnings and errors for the console, read from the engine's log file.
//!
//! Why the file: Godot's `Logger` class calls back on whichever thread logs, and a Rust class
//! may only be entered on the main thread (that takes gdext's `experimental-threads`). The log
//! file is written on every desktop build, exported or not, and flushed after each warning and
//! error, so reading what was added twice a second is enough and can't interfere.
//!
//! Only lines the engine starts with a severity count, so what the console prints itself
//! (`[dev] ...`) never comes back.

const HEADS: [&str; 7] = [
    "ERROR: ",
    "WARNING: ",
    "SCRIPT ERROR: ",
    "SHADER ERROR: ",
    "USER ERROR: ",
    "USER WARNING: ",
    "USER SCRIPT ERROR: ",
];

/// Turns log text, in pieces of any size, into one line per warning / error:
/// `WARNING: message (file.rs:12)`.
#[derive(Debug, Default)]
pub struct Reader {
    /// Text after the last line break.
    rest: Vec<u8>,
    /// A warning whose `at:` line may still come.
    open: Option<String>,
}

impl Reader {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        self.rest.extend_from_slice(bytes);
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else {
            return Vec::new();
        };
        let tail = self.rest.split_off(end + 1);
        let text = std::mem::replace(&mut self.rest, tail);
        let mut out = Vec::new();
        for line in String::from_utf8_lossy(&text).lines() {
            self.line(line, &mut out);
        }
        out
    }

    fn line(&mut self, line: &str, out: &mut Vec<String>) {
        if HEADS.iter().any(|h| line.starts_with(h)) {
            out.extend(self.open.take());
            self.open = Some(line.trim_end().to_owned());
        } else if let Some(at) = line.trim_start().strip_prefix("at: ")
            && line.starts_with(' ')
        {
            if let Some(o) = self.open.take() {
                out.push(match place(at) {
                    Some(p) => format!("{o} ({p})"),
                    None => o,
                });
            }
        } else if !line.trim().is_empty() {
            // (More of the message, or something else: its first line says enough.)
            out.extend(self.open.take());
        }
    }

    /// Nothing more came: a warning still waiting for its place goes without.
    pub fn flush(&mut self) -> Option<String> {
        self.open.take()
    }
}

/// `fn (path/to/file.cpp:372)` -> `file.cpp:372`.
fn place(at: &str) -> Option<&str> {
    let inner = at.trim_end().strip_suffix(')')?.rsplit_once('(')?.1;
    let file = inner.rsplit(['/', '\\']).next()?;
    (!file.is_empty()).then_some(file)
}

/// The shown line `shown` once `new` came again: `text (x2)`, `text (x3)`... (None: it is
/// another line).
pub fn repeat(shown: &str, new: &str) -> Option<String> {
    let rest = shown.strip_prefix(new)?;
    if rest.is_empty() {
        return Some(format!("{new} (x2)"));
    }
    let n: u32 = rest.strip_prefix(" (x")?.strip_suffix(')')?.parse().ok()?;
    Some(format!("{new} (x{})", n.saturating_add(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "Godot Engine v4.7\n\
        WARNING: Could not set V-Sync mode.\n   at: set_use_vsync (platform/x11/gl_x11.cpp:372)\n\
        [game] hello\n\
        ERROR: Condition \"x\" is true.\n   at: open (drivers\\audio.cpp:97)\n\
        [dev] WARNING: printed by the console\n\
        [dev] error: tp: unknown zone\n\
        SCRIPT ERROR: first line\nsecond line\n   at: f (res://a.gd:3)\n";

    #[test]
    fn warnings_and_errors_become_one_line_each() {
        let mut r = Reader::default();
        assert_eq!(
            r.feed(LOG.as_bytes()),
            [
                "WARNING: Could not set V-Sync mode. (gl_x11.cpp:372)",
                "ERROR: Condition \"x\" is true. (audio.cpp:97)",
                "SCRIPT ERROR: first line",
            ]
        );
        assert_eq!(r.flush(), None);
    }

    #[test]
    fn pieces_of_any_size_read_the_same() {
        let mut whole = Reader::default();
        let want = whole.feed(LOG.as_bytes());
        for n in [1, 7, 64] {
            let mut r = Reader::default();
            let got: Vec<String> = LOG.as_bytes().chunks(n).flat_map(|c| r.feed(c)).collect();
            assert_eq!(got, want, "in pieces of {n}");
        }
    }

    #[test]
    fn a_warning_without_a_place_comes_with_the_flush() {
        let mut r = Reader::default();
        assert!(r.feed(b"WARNING: a\n").is_empty());
        assert_eq!(r.flush().as_deref(), Some("WARNING: a"));
        assert!(r.feed(b"\xff broken utf-8\n").is_empty());
    }

    #[test]
    fn repeats_count_up() {
        let a = "ERROR: x (f:1)";
        let b = repeat(a, a).unwrap();
        assert_eq!(b, "ERROR: x (f:1) (x2)");
        assert_eq!(repeat(&b, a).unwrap(), "ERROR: x (f:1) (x3)");
        assert_eq!(repeat(a, "ERROR: x"), None);
        assert_eq!(repeat("ERROR: y", a), None);
    }
}
