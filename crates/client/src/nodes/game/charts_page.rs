//! The page for treasure charts (docs/CHARTS.md): scraps, one's own charts and those friends have unfolded, each with
//! its picture and its words, and what has come out of the ground so far. A station screen without a
//! station, from the character menu.

use godot::prelude::*;

use super::Game;
use super::coop::hint_line;
use super::station::{Act, Entry, Icon, Key};
use crate::logic::charts::gifts::{GIFTS, LETTERS};
use crate::logic::charts::{self, CHART, Chart, SCRAP, SCRAPS};
use crate::nodes::theme;

type Line = (String, Color);

fn dim(s: impl Into<String>) -> Line {
    (s.into(), theme::dim())
}

fn norm(s: impl Into<String>) -> Line {
    (s.into(), theme::text())
}

fn title(s: impl Into<String>) -> Line {
    (s.into(), theme::COL_ACCENT)
}

impl Game {
    /// Whether there is anything to see on it.
    pub(super) fn charts_has_page(&self) -> bool {
        let friends = (self.session.as_ref()).is_some_and(|s| s.charts.friends().next().is_some());
        friends
            || self.character.charts.shares > 0
            || self.character.bag.count_of(SCRAP) > 0
            || charts::in_bag(&self.character.bag).next().is_some()
    }

    /// Opens it, with all its pictures drawn.
    pub(super) fn charts_draw_all(&mut self) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        let mut all: Vec<Chart> = (charts::in_bag(&self.character.bag))
            .map(|(_, c)| c.clone())
            .collect();
        all.extend(s.charts.friends().map(|(_, c)| c.clone()));
        for c in all.iter().take(20) {
            let _ = Self::chart_picture(&mut s, c);
        }
        self.session = Some(s);
    }

    pub(super) fn charts_purse(&self) -> String {
        format!("{} followed", self.character.charts.done)
    }

    pub(super) fn charts_entries(&self, tab: usize) -> Vec<Entry> {
        if tab == 1 {
            return self.charts_buried();
        }
        let have = self.character.bag.count_of(SCRAP);
        let mut out = vec![Entry::header("Scraps")];
        let scraps = Entry::new(Key::Scraps, "Halfpace Scraps", format!("{have}/{SCRAPS}"));
        out.push(
            scraps
                .icon(Icon::Item(SCRAP))
                .color(if have >= u32::from(SCRAPS) {
                    theme::good()
                } else {
                    theme::text()
                }),
        );
        let row = |c: &Chart| {
            let s = self.session.as_ref();
            let held = s.is_some_and(|s| s.charts.is_unfolded(c.id));
            Entry::new(
                Key::Chart(c.id),
                c.name(),
                if held { "in hand" } else { "" },
            )
            .icon(Icon::Item(CHART))
            .color(theme::rarity_color(c.grade.rarity()))
            .preview(s.and_then(|s| s.charts.picture(c.id)))
        };
        out.push(Entry::header("Your charts"));
        let ours: Vec<Entry> = (charts::in_bag(&self.character.bag))
            .map(|(_, c)| row(c))
            .collect();
        if ours.is_empty() {
            out.push(Entry::header("  none yet"));
        }
        out.extend(ours);
        if let Some(s) = &self.session {
            let friends: Vec<Entry> = s.charts.friends().map(|(_, c)| row(c)).collect();
            if !friends.is_empty() {
                out.push(Entry::header("Friends' charts"));
                out.extend(friends);
            }
        }
        out
    }

    fn charts_buried(&self) -> Vec<Entry> {
        let book = &self.character.charts;
        let mut out = vec![Entry::header(format!(
            "Notes {}/{}",
            book.letters,
            LETTERS.len()
        ))];
        for (i, (name, _)) in LETTERS.iter().enumerate() {
            let read = i < usize::from(book.letters);
            let e = Entry::new(
                Key::Buried(i as u8),
                if read { name } else { "???" },
                if read { "" } else { "not found yet" },
            );
            out.push(e.color(if read { theme::text() } else { theme::dim() }));
        }
        let had = GIFTS.iter().filter(|g| book.had.contains(g.0)).count();
        out.push(Entry::header(format!("Put by {had}/{}", GIFTS.len())));
        for (i, (id, what)) in GIFTS.iter().enumerate() {
            let have = book.had.contains(*id);
            let key = Key::Buried((LETTERS.len() + i) as u8);
            let e = Entry::new(
                key,
                if have { what } else { "???" },
                if have { "yours" } else { "not found yet" },
            );
            out.push(e.color(if have { theme::good() } else { theme::dim() }));
        }
        out
    }

    pub(super) fn charts_hint(&self, tab: usize) -> Vec<Line> {
        if tab == 1 {
            return vec![dim(
                "What Halfpace put away for people, and nobody fetched.",
            )];
        }
        vec![
            dim(
                "The picture is a real place somewhere you have been. Find it, stand where the cross should be, and dig.",
            ),
            dim("A friend's help costs nothing: everybody at the dig gets a share of their own."),
            dim(hint_line(&[("confirm", "on a chart: take it in hand")])),
        ]
    }

    fn chart_by_id(&self, id: u32) -> Option<(Option<&str>, &Chart)> {
        let ours = charts::in_bag(&self.character.bag).map(|(_, c)| (None, c));
        let s = self.session.as_ref()?;
        let friends = s.charts.friends().map(|(n, c)| (Some(n), c));
        ours.chain(friends).find(|(_, c)| c.id == id)
    }

    pub(super) fn charts_details(&self, key: &Key) -> Vec<Line> {
        match key {
            Key::Scraps => {
                let have = self.character.bag.count_of(SCRAP);
                vec![
                    title("Halfpace Scraps"),
                    norm(
                        "Foes leave them, chests have them, and they turn up in rubbish. Any of them fit each other.",
                    ),
                    norm(format!("You have {have}. {SCRAPS} make a chart.")),
                ]
            }
            Key::Chart(id) => {
                let (Some((whose, c)), Some(s)) = (self.chart_by_id(*id), &self.session) else {
                    return Vec::new();
                };
                let mut out = vec![(c.name(), theme::rarity_color(c.grade.rarity()))];
                out.extend(Self::chart_lines(s, c).into_iter().map(norm));
                out.extend(Self::chart_in_words(s, c).map(dim));
                if let Some(name) = whose {
                    out.push(dim(format!(
                        "{name}'s chart. You can look for the place and dig; {name} has to be there when it opens."
                    )));
                }
                if self.character.charts.was_paid(c.id) {
                    out.push(dim("You have had your share of this one."));
                }
                out
            }
            Key::Buried(n) => {
                let (n, book) = (usize::from(*n), &self.character.charts);
                if let Some((name, text)) = LETTERS.get(n) {
                    return if n < usize::from(book.letters) {
                        vec![title(*name), norm(*text)]
                    } else {
                        vec![
                            title("???"),
                            dim(
                                "Every cache at the end of a hunt has a note, until you have read them all.",
                            ),
                        ]
                    };
                }
                match GIFTS.get(n - LETTERS.len()) {
                    Some((id, what)) if book.had.contains(*id) => vec![title(*what)],
                    _ => vec![
                        title("???"),
                        dim(
                            "Now and then there is more in a cache. The harder the chart, the more often.",
                        ),
                    ],
                }
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn charts_actions(&self, key: &Key) -> Vec<(String, Act)> {
        let held = |id: u32| (self.session.as_ref()).is_some_and(|s| s.charts.is_unfolded(id));
        let text = match key {
            Key::Scraps if self.character.bag.count_of(SCRAP) >= u32::from(SCRAPS) => {
                "Piece a chart together"
            }
            Key::Chart(id) if held(*id) => "Fold it up",
            Key::Chart(_) => "Take it in hand",
            _ => return Vec::new(),
        };
        vec![(text.to_owned(), Act::Unfold)]
    }

    pub(super) fn charts_unfold(&mut self, key: &Key) -> Result<(&'static str, String), String> {
        let Some(mut s) = self.session.take() else {
            return Err("Not now".to_owned());
        };
        let said = match key {
            Key::Scraps => self.charts_piece(&mut s),
            Key::Chart(id) => self.chart_toggle(&mut s, *id),
            _ => String::new(),
        };
        self.session = Some(s);
        self.charts_draw_all();
        Ok(("title_set", said))
    }
}
