//! Moving about in the dev menu: which tab and row has the focus, the search, what is scrolled
//! into view and the values picked with Left / Right. Kept while the game runs, across rebuilds
//! of the rows (every command makes new ones) and while the menu is closed.

use std::collections::BTreeMap;

use super::menu::{Control, Row, TABS, filter};
use super::registry::{Section, Spec};

#[derive(Debug, Clone, Default)]
struct TabState {
    search: String,
    /// Key of the focused row.
    focus: String,
    at: usize,
    top: usize,
    /// Values picked: row key -> (the control as the game made it, as picked).
    picks: BTreeMap<String, (Control, Control)>,
}

/// What a move did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Yes,
    /// Already at the end that way.
    End,
}

#[derive(Debug, Clone, Default)]
pub struct Browser {
    tab: usize,
    tabs: [TabState; TABS.len()],
    /// The tab's rows with the picked values in place.
    all: Vec<Row>,
    /// Those matching the search.
    shown: Vec<Row>,
    /// Rows that fit the list.
    page: usize,
}

impl Browser {
    pub fn section(&self) -> Section {
        TABS[self.tab]
    }

    pub fn set_page(&mut self, rows: usize) {
        self.page = rows.max(1);
    }

    pub fn search(&self) -> &str {
        &self.tabs[self.tab].search
    }

    pub fn shown(&self) -> &[Row] {
        &self.shown
    }

    /// Index of the first row in view.
    pub fn top(&self) -> usize {
        self.tabs[self.tab].top
    }

    /// Index of the focused row (`None`: nothing to focus).
    pub fn at(&self) -> Option<usize> {
        let i = self.tabs[self.tab].at;
        self.shown.get(i).filter(|r| selectable(r)).map(|_| i)
    }

    pub fn focused(&self) -> Option<&Row> {
        self.at().map(|i| &self.shown[i])
    }

    /// Opens a tab; its rows come with the next [`Self::set_rows`].
    pub fn set_tab(&mut self, i: usize) {
        self.tab = i.min(TABS.len() - 1);
        self.all.clear();
        self.shown.clear();
    }

    pub fn turn_tab(&mut self, dir: i32) {
        self.set_tab((self.tab as i32 + dir).rem_euclid(TABS.len() as i32) as usize);
    }

    /// New rows for the open tab. The focus stays on its row (or its place, if that is gone),
    /// and picked values stay unless the game's own value changed since. Returns true if
    /// anything looks different.
    pub fn set_rows(&mut self, mut rows: Vec<Row>) -> bool {
        let t = &mut self.tabs[self.tab];
        for r in &mut rows {
            if let Some((made, picked)) = t.picks.get(&r.key) {
                if *made == r.control {
                    r.control = picked.clone();
                } else {
                    t.picks.remove(&r.key);
                }
            }
        }
        if rows == self.all {
            return false;
        }
        self.all = rows;
        self.refilter(false);
        true
    }

    /// Changes the search; the first match gets the focus.
    pub fn set_search(&mut self, text: &str) {
        text.clone_into(&mut self.tabs[self.tab].search);
        self.refilter(true);
    }

    fn refilter(&mut self, first: bool) {
        let t = &mut self.tabs[self.tab];
        self.shown = filter(&self.all, &t.search);
        let same = |r: &Row| selectable(r) && r.key == t.focus;
        let kept = self.shown.get(t.at).is_some_and(same);
        if first {
            t.at = 0;
        } else if !kept && let Some(i) = self.shown.iter().position(same) {
            t.at = i;
        }
        // The row is gone: whatever stands in its place.
        let at = t.at.min(self.shown.len().saturating_sub(1));
        t.at = (at..self.shown.len())
            .chain((0..at).rev())
            .find(|i| selectable(&self.shown[*i]))
            .unwrap_or(0);
        if first {
            t.top = 0;
        }
        self.settle();
    }

    /// Remembers the focused row and scrolls it into view (with the heading above it).
    fn settle(&mut self) {
        let page = self.page.max(1);
        let t = &mut self.tabs[self.tab];
        if let Some(r) = self.shown.get(t.at).filter(|r| selectable(r)) {
            t.focus.clone_from(&r.key);
        }
        let mut from = t.at;
        while page > 1 && from > 0 && !selectable(&self.shown[from - 1]) {
            from -= 1;
        }
        from = from.max((t.at + 1).saturating_sub(page));
        t.top = t.top.clamp((t.at + 1).saturating_sub(page), from);
        self.scroll(0);
    }

    /// Scrolls the list without moving the focus.
    pub fn scroll(&mut self, by: i32) {
        let last = self.shown.len().saturating_sub(self.page.max(1));
        let t = &mut self.tabs[self.tab];
        t.top = t.top.saturating_add_signed(by as isize).min(last);
    }

    /// Focuses row `i` (a click, the pointer over it) without scrolling.
    pub fn focus(&mut self, i: usize) -> bool {
        let Some(r) = self.shown.get(i).filter(|r| selectable(r)) else {
            return false;
        };
        let t = &mut self.tabs[self.tab];
        let moved = t.at != i;
        t.at = i;
        t.focus.clone_from(&r.key);
        moved
    }

    /// Up / Down.
    pub fn step(&mut self, dir: i32) -> Moved {
        let at = self.tabs[self.tab].at;
        let next = if dir < 0 {
            (0..at.min(self.shown.len()))
                .rev()
                .find(|i| selectable(&self.shown[*i]))
        } else {
            (at + 1..self.shown.len()).find(|i| selectable(&self.shown[*i]))
        };
        match next {
            Some(i) => {
                self.tabs[self.tab].at = i;
                self.settle();
                Moved::Yes
            }
            None => {
                // The headings above the first row are worth seeing again.
                if dir < 0 {
                    self.tabs[self.tab].top = 0;
                }
                Moved::End
            }
        }
    }

    /// Page Up / Page Down; `dir` of a whole list length goes to the end.
    pub fn page_by(&mut self, dir: i32) {
        let n = (self.page as i32 - 1).max(1) * dir;
        let to = self.tabs[self.tab]
            .at
            .saturating_add_signed(n as isize)
            .min(self.shown.len().saturating_sub(1));
        self.jump(to, dir);
    }

    /// Home / End.
    pub fn to_end(&mut self, last: bool) {
        if last {
            self.jump(self.shown.len().saturating_sub(1), 1);
        } else {
            self.jump(0, -1);
        }
    }

    /// The selectable row nearest to `to`, looking on in the direction of the move first.
    fn jump(&mut self, to: usize, dir: i32) {
        let ahead = to..self.shown.len();
        let back = (0..=to.min(self.shown.len().saturating_sub(1))).rev();
        let ok = |i: &usize| self.shown.get(*i).is_some_and(selectable);
        let hit = if dir > 0 {
            ahead.clone().find(ok).or_else(|| back.clone().find(ok))
        } else {
            back.clone().find(ok).or_else(|| ahead.clone().find(ok))
        };
        if let Some(i) = hit {
            self.tabs[self.tab].at = i;
            self.settle();
            if self.shown[..i].iter().all(|r| !selectable(r)) {
                self.tabs[self.tab].top = 0;
            }
        }
    }

    /// Left / Right on the focused row, `times` steps. Returns true if its value changed.
    pub fn adjust(&mut self, dir: i32, times: u32) -> bool {
        let Some(i) = self.at() else {
            return false;
        };
        let key = self.shown[i].key.clone();
        let Some(j) = self.all.iter().position(|r| r.key == key) else {
            return false;
        };
        let before = self.all[j].control.clone();
        let mut changed = false;
        for _ in 0..times {
            changed |= self.all[j].adjust(dir);
        }
        if changed {
            let now = self.all[j].control.clone();
            self.tabs[self.tab]
                .picks
                .entry(key)
                .or_insert_with(|| (before, now.clone()))
                .1 = now.clone();
            self.shown[i].control = now;
        }
        changed
    }
}

/// May the focus stand on it?
fn selectable(r: &Row) -> bool {
    r.control != Control::Heading
}

/// The commands themselves as rows, for a search: whatever the tab holds, any command can be
/// found from any tab. A command that needs arguments has them in its label and an open end
/// (a trailing space) in its line: the menu types it into the console instead of running it.
pub fn command_rows(specs: &[Spec], search: &str) -> Vec<Row> {
    let want: Vec<String> = search
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    if want.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for s in specs {
        let text = format!("{} {}", s.name, s.about).to_ascii_lowercase();
        if !want.iter().all(|w| text.contains(w)) {
            continue;
        }
        let open = s.args.iter().any(|a| !a.optional);
        let line = if open {
            format!("{} ", s.name)
        } else {
            s.name.to_owned()
        };
        let mut r = Row::action(s.usage(), line);
        r.key = format!("cmd {}", s.name);
        if out.is_empty() {
            out.push(Row::heading("Commands"));
        }
        out.push(r);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::registry::{Kind, opt, req};
    use super::*;

    fn rows(n: usize) -> Vec<Row> {
        let mut v = Vec::new();
        for i in 0..n {
            if i % 10 == 0 {
                v.push(Row::heading(format!("Group {}", i / 10)));
            }
            v.push(Row::action(format!("Zone {i}"), format!("tp z{i}")));
        }
        v
    }

    fn browser(n: usize, page: usize) -> Browser {
        let mut b = Browser::default();
        b.set_page(page);
        b.set_rows(rows(n));
        b
    }

    fn label(b: &Browser) -> &str {
        b.focused().map_or("-", |r| r.label.as_str())
    }

    #[test]
    fn the_focus_skips_headings_and_stays_in_view() {
        let mut b = browser(300, 12);
        assert_eq!((label(&b), b.top()), ("Zone 0", 0));
        assert_eq!(b.step(-1), Moved::End);
        for _ in 0..10 {
            b.step(1);
        }
        assert_eq!(label(&b), "Zone 10");
        let at = b.at().unwrap();
        assert!(b.top() <= at && at < b.top() + 12);
        // Going up to a group's first row shows its heading.
        b.page_by(5);
        b.page_by(-1);
        while !label(&b).ends_with('0') {
            b.step(-1);
        }
        assert!(b.top() < b.at().unwrap());
        b.to_end(true);
        assert_eq!(label(&b), "Zone 299");
        assert_eq!(b.top(), b.shown().len() - 12);
        assert_eq!(b.step(1), Moved::End);
        b.to_end(false);
        assert_eq!((label(&b), b.top()), ("Zone 0", 0));
    }

    #[test]
    fn scrolling_leaves_the_focus_and_stops_at_the_ends() {
        let mut b = browser(50, 10);
        b.scroll(20);
        assert_eq!((label(&b), b.top()), ("Zone 0", 20));
        b.scroll(1000);
        assert_eq!(b.top(), b.shown().len() - 10);
        b.scroll(-1000);
        assert_eq!(b.top(), 0);
        // The next move brings the focus back into view.
        b.scroll(30);
        b.step(1);
        assert_eq!((label(&b), b.top()), ("Zone 1", 2));
    }

    #[test]
    fn focus_and_picked_values_survive_new_rows() {
        let list = |level: f32, extra: bool| {
            let mut v = vec![Row::action("Heal", "heal")];
            if extra {
                v.insert(0, Row::action("New", "new"));
            }
            v.push(Row::number("Level", "level {}", level, (1.0, 60.0, 1.0)));
            v
        };
        let mut b = Browser::default();
        b.set_page(10);
        b.set_rows(list(5.0, false));
        b.step(1);
        assert!(b.adjust(1, 10));
        assert_eq!(b.focused().unwrap().command(), "level 15");
        // The same rows again: nothing to redraw, the pick stays.
        assert!(!b.set_rows(list(5.0, false)));
        assert!(b.set_rows(list(5.0, true)));
        assert_eq!(b.focused().unwrap().command(), "level 15");
        // It ran: the game's own value counts again, and so does a later change of it.
        assert!(!b.set_rows(list(15.0, true)));
        b.set_rows(list(20.0, true));
        assert_eq!(b.focused().unwrap().command(), "level 20");
        // The row is gone: the focus stays at its place.
        b.set_rows(vec![Row::heading("x"), Row::action("Heal", "heal")]);
        assert_eq!(label(&b), "Heal");
        b.set_rows(Vec::new());
        assert_eq!(b.at(), None);
        assert_eq!(b.step(1), Moved::End);
        assert!(!b.adjust(1, 1));
        b.page_by(1);
        b.to_end(true);
    }

    #[test]
    fn every_tab_keeps_its_search_and_place() {
        let mut b = browser(40, 10);
        b.set_search("zone 3");
        assert_eq!(label(&b), "Zone 3");
        b.step(1);
        assert_eq!(label(&b), "Zone 13");
        b.turn_tab(1);
        assert_eq!((b.section(), b.search()), (TABS[1], ""));
        b.set_rows(Vec::new());
        b.turn_tab(-1);
        b.set_rows(rows(40));
        assert_eq!((label(&b), b.search()), ("Zone 13", "zone 3"));
        b.turn_tab(-1);
        assert_eq!(b.section(), *TABS.last().unwrap());
    }

    #[test]
    fn a_search_finds_commands_too() {
        const S: &[Spec] = &[
            Spec::new("alias", Section::Console, "Names a line").args(&[opt("name", Kind::Text)]),
            Spec::new("exec", Section::Console, "Runs a file").args(&[req("file", Kind::Rest)]),
        ];
        assert!(command_rows(S, " ").is_empty());
        let v = command_rows(S, "FILE");
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].label, "exec <file>");
        assert_eq!(v[1].command(), "exec ");
        assert_eq!(command_rows(S, "alias")[1].command(), "alias");
    }
}
