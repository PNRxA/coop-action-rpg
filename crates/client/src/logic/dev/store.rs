//! What the console remembers between runs (`user://dev_console.json`): history, aliases, key
//! binds. Tolerant like every save: missing fields default, a broken file starts empty.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Lines of history kept.
pub const HISTORY: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConsoleStore {
    /// Oldest first.
    pub history: Vec<String>,
    pub aliases: BTreeMap<String, String>,
    /// Key name (`F5`) -> command line.
    pub binds: BTreeMap<String, String>,
}

impl ConsoleStore {
    pub fn from_json(s: &str) -> Self {
        let mut c: Self = serde_json::from_str(s).unwrap_or_default();
        let cut = c.history.len().saturating_sub(HISTORY);
        c.history.drain(..cut);
        c
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Remembers a line (once if repeated).
    pub fn push(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() || self.history.last().is_some_and(|l| l == line) {
            return;
        }
        self.history.push(line.to_owned());
        if self.history.len() > HISTORY {
            self.history.remove(0);
        }
    }
}

/// Walking the history with Up / Down: keeps the line being typed at the bottom, and only offers
/// lines starting like it.
#[derive(Debug, Clone, Default)]
pub struct Recall {
    at: Option<usize>,
    typed: String,
}

impl Recall {
    /// The next older (`back`) or newer line for a prompt now showing `line`.
    pub fn step(&mut self, history: &[String], line: &str, back: bool) -> String {
        if self.at.is_none() {
            self.typed = line.to_owned();
        }
        let fits = |i: &usize| history[*i].starts_with(&self.typed);
        let from = self.at.unwrap_or(history.len()).min(history.len());
        self.at = if back {
            (0..from).rev().find(fits).or(self.at)
        } else {
            (from + 1..history.len()).find(fits)
        };
        self.at
            .and_then(|i| history.get(i).cloned())
            .unwrap_or_else(|| self.typed.clone())
    }

    /// The line was edited or run.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_capped_and_survives_a_file() {
        let mut s = ConsoleStore::default();
        s.push("a");
        s.push("a");
        s.push("  ");
        assert_eq!(s.history, ["a"]);
        for i in 0..300 {
            s.push(&format!("x{i}"));
        }
        assert_eq!(s.history.len(), HISTORY);
        s.aliases.insert("go".into(), "tp hub".into());
        assert_eq!(ConsoleStore::from_json(&s.to_json()), s);
        assert_eq!(ConsoleStore::from_json("{broken"), ConsoleStore::default());
        assert_eq!(ConsoleStore::from_json("{}"), ConsoleStore::default());
    }

    #[test]
    fn recall_walks_lines_that_start_alike() {
        let h: Vec<String> = ["tp hub", "god", "tp rootwound"].map(String::from).into();
        let mut r = Recall::default();
        assert_eq!(r.step(&h, "tp", true), "tp rootwound");
        assert_eq!(r.step(&h, "tp rootwound", true), "tp hub");
        assert_eq!(r.step(&h, "tp hub", true), "tp hub");
        assert_eq!(r.step(&h, "tp hub", false), "tp rootwound");
        assert_eq!(r.step(&h, "tp rootwound", false), "tp");
        r.reset();
        assert_eq!(r.step(&h, "", true), "tp rootwound");
    }
}
