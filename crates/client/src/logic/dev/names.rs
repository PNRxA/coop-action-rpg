//! The names commands accept (zones, items, enemies, quests...), collected from the game's data
//! and the running session, for checking arguments, completion and the dev menu's lists.

use std::collections::BTreeMap;

use super::registry::Domain;

/// One name: the id commands use, the label players know, and a heading to group it under.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Named {
    pub id: String,
    pub label: String,
    pub group: String,
    /// Dim text beside it in the dev menu (a level).
    pub note: String,
}

impl Named {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }
    pub fn grouped(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }
    pub fn noted(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct Names {
    lists: BTreeMap<Domain, Vec<Named>>,
    /// Zone id -> its entry points.
    entries: BTreeMap<String, Vec<Named>>,
    /// `companion` action -> what may follow it.
    companion: BTreeMap<String, Vec<Named>>,
}

/// How a typed name was understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    One(String),
    /// Several names start like this.
    Many(Vec<String>),
    /// None does; the closest ones.
    None(Vec<String>),
}

/// Lower case, with spaces, `-` and apostrophes as in ids.
fn norm(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| *c != '\'')
        .map(|c| match c {
            ' ' | '-' => '_',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Edits to turn `a` into `b` (for "did you mean").
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            let next = (prev + cost).min(row[j] + 1).min(row[j + 1] + 1);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// Finds `typed` in `list`: an exact id or label, else the only one that starts like it, else
/// the only one containing it.
pub fn find(list: &[Named], typed: &str) -> Found {
    let t = norm(typed);
    if let Some(n) = list
        .iter()
        .find(|n| norm(&n.id) == t)
        .or_else(|| list.iter().find(|n| norm(&n.label) == t))
    {
        return Found::One(n.id.clone());
    }
    if !t.is_empty() {
        for test in [str::starts_with, |a: &str, b: &str| a.contains(b)] {
            let hits: Vec<String> = list
                .iter()
                .filter(|n| test(&norm(&n.id), &t) || test(&norm(&n.label), &t))
                .map(|n| n.id.clone())
                .collect();
            match hits.len() {
                0 => {}
                1 => return Found::One(hits[0].clone()),
                _ => return Found::Many(hits),
            }
        }
    }
    let mut near: Vec<(usize, &str)> = list
        .iter()
        .map(|n| (distance(&norm(&n.id), &t), n.id.as_str()))
        .filter(|(d, id)| *d <= 2.max(id.len() / 3))
        .collect();
    near.sort();
    Found::None(
        near.iter()
            .take(3)
            .map(|(_, id)| (*id).to_owned())
            .collect(),
    )
}

impl Names {
    pub fn set(&mut self, d: Domain, list: Vec<Named>) {
        self.lists.insert(d, list);
    }

    pub fn set_entries(&mut self, zone: impl Into<String>, list: Vec<Named>) {
        self.entries.insert(zone.into(), list);
    }

    pub fn set_companion_words(&mut self, action: impl Into<String>, list: Vec<Named>) {
        self.companion.insert(action.into(), list);
    }

    /// The names of `d`; `before` is the argument typed before it (an entry point's zone, a
    /// `companion` action).
    pub fn list(&self, d: Domain, before: Option<&str>) -> &[Named] {
        let l = match d {
            Domain::Entry => before.and_then(|z| self.entries.get(z)),
            Domain::Companion => before.and_then(|a| self.companion.get(a)),
            d => self.lists.get(&d),
        };
        l.map_or(&[], Vec::as_slice)
    }

    /// The label of an id (the id itself if it has none).
    pub fn label<'a>(&'a self, d: Domain, id: &'a str) -> &'a str {
        self.list(d, None)
            .iter()
            .find(|n| n.id == id)
            .map_or(id, |n| n.label.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zones() -> Vec<Named> {
        vec![
            Named::new("hub", "Lanternrest"),
            Named::new("glimmer_hall", "Glimmerdeep Hall"),
            Named::new("glimmer_pools", "Echoing Pools"),
        ]
    }

    #[test]
    fn names_are_found_by_id_label_and_start() {
        let z = zones();
        assert_eq!(find(&z, "HUB"), Found::One("hub".into()));
        assert_eq!(
            find(&z, "Echoing pools"),
            Found::One("glimmer_pools".into())
        );
        assert_eq!(find(&z, "lantern"), Found::One("hub".into()));
        assert_eq!(find(&z, "deep"), Found::One("glimmer_hall".into()));
        assert!(matches!(find(&z, "glim"), Found::Many(v) if v.len() == 2));
        assert_eq!(find(&z, "hbu"), Found::None(vec!["hub".into()]));
        assert_eq!(find(&z, "zzzzzzz"), Found::None(vec![]));
    }

    #[test]
    fn entries_belong_to_their_zone() {
        let mut n = Names::default();
        n.set_entries("hub", vec![Named::new("spawn", "Spawn")]);
        assert_eq!(n.list(Domain::Entry, Some("hub")).len(), 1);
        assert!(n.list(Domain::Entry, Some("cave")).is_empty());
        assert!(n.list(Domain::Entry, None).is_empty());
    }
}
