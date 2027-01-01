//! A list in a scroll box of which only the rows near the view are built, so that the page of
//! somebody who owns five thousand things opens and scrolls like that of a beginner.
//!
//! The rows are children of a `VBoxContainer` (whatever stood in it before stays above them), with a
//! spacer on either side for those that aren't there. The owner calls [`LongList::turn`] every
//! tick: it builds what comes into view, a few rows before it does, so that the engine's own focus
//! finds the next row when an arrow key asks for it.

use std::collections::VecDeque;
use std::ops::Range;

use godot::classes::control::SizeFlags;
use godot::classes::scroll_container::ScrollMode;
use godot::classes::{Control, Input, ScrollContainer, VBoxContainer};
use godot::prelude::*;

/// Rows built beyond the view on either side, and how few may be left before more are.
const MARGIN: usize = 3;
const FEW: usize = 2;
/// Taken for the height of the view before it has one.
const FIRST_VIEW: f32 = 280.0;

pub struct LongList {
    scroll: Gd<ScrollContainer>,
    list: Gd<VBoxContainer>,
    above: Gd<Control>,
    below: Gd<Control>,
    rows: usize,
    /// From one row to the next.
    pitch: f32,
    gap: f32,
    shown: Range<usize>,
    built: VecDeque<Gd<Control>>,
    /// Where to scroll to once the page has been laid out, and for how many ticks to try.
    back_to: Option<(i32, u8)>,
    /// Not laid out yet: it can't tell what is in view, and the focus is still to be given.
    fresh: bool,
    /// The row that is chosen or in focus: in view once the page is laid out, wherever it was scrolled to.
    keep: Option<usize>,
}

/// A scroll box for a list, its bar beside it.
pub fn scroller(width: f32, list: &Gd<VBoxContainer>) -> Gd<ScrollContainer> {
    let mut s = ScrollContainer::new_alloc();
    s.set_custom_minimum_size(Vector2::new(width, 0.0));
    s.set_v_size_flags(SizeFlags::EXPAND_FILL);
    s.set_horizontal_scroll_mode(ScrollMode::DISABLED);
    s.set_follow_focus(true);
    s.add_child(list);
    s
}

/// The rows to build so that `seen` are in view.
fn around(seen: Range<usize>, rows: usize) -> Range<usize> {
    seen.start.saturating_sub(MARGIN).min(rows)..(seen.end + MARGIN).min(rows)
}

/// Whether what is built does for what is seen.
fn does(built: &Range<usize>, seen: &Range<usize>, rows: usize) -> bool {
    built.start <= seen.start.saturating_sub(FEW) && built.end >= (seen.end + FEW).min(rows)
}

impl LongList {
    /// Of `rows` rows about `height` high, `gap` apart, starting near row `keep`, scrolled down to
    /// `back_to` (see [`Self::placed`]).
    pub fn new(
        scroll: &Gd<ScrollContainer>,
        list: &Gd<VBoxContainer>,
        rows: usize,
        (height, gap): (f32, f32),
        (keep, back_to): (Option<usize>, i32),
        mut build: impl FnMut(usize) -> Gd<Control>,
    ) -> Self {
        let mut l = Self {
            scroll: scroll.clone(),
            list: list.clone(),
            above: Control::new_alloc(),
            below: Control::new_alloc(),
            rows,
            pitch: height + gap,
            gap,
            shown: 0..0,
            built: VecDeque::new(),
            back_to: None,
            fresh: true,
            keep: keep.filter(|i| *i < rows),
        };
        l.list.add_child(&l.above);
        l.list.add_child(&l.below);
        let view = (FIRST_VIEW / l.pitch) as usize;
        let at = keep.unwrap_or(0).min(rows.saturating_sub(1));
        let top = (back_to.max(0) as f32 / l.pitch) as usize;
        l.shown = if (top..top + view).contains(&at) {
            around(top..top + view, rows)
        } else {
            // (Above or below what was in view: it is scrolled to from either side.)
            around(at.saturating_sub(view)..at + view, rows)
        };
        for i in l.shown.clone() {
            let row = build(i);
            l.push(row, false);
        }
        l
    }

    fn push(&mut self, row: Gd<Control>, front: bool) {
        let first = self.above.get_index() + 1;
        self.list.add_child(&row);
        if front {
            self.list.move_child(&row, first);
            self.built.push_front(row);
        } else {
            self.list.move_child(&row, first + self.built.len() as i32);
            self.built.push_back(row);
        }
    }

    fn spaces(&mut self) {
        let h = |n: usize| Vector2::new(0.0, n as f32 * self.pitch);
        let (above, below) = (h(self.shown.start), h(self.rows - self.shown.end));
        self.above.set_custom_minimum_size(above);
        self.below.set_custom_minimum_size(below);
    }

    /// Once the page is in the tree (only there its letters have their size). `back_to`: where the
    /// list was scrolled to before the page was built anew.
    pub fn placed(&mut self, back_to: i32) {
        self.measure();
        self.spaces();
        self.back_to = Some((back_to, 3));
        self.scroll
            .call_deferred("set_v_scroll", &[back_to.to_variant()]);
    }

    fn measure(&mut self) -> bool {
        let Some(row) = self.built.front() else {
            return false;
        };
        let pitch = row.get_combined_minimum_size().y + self.gap;
        let other = (pitch - self.pitch).abs() > 0.01;
        self.pitch = pitch;
        other
    }

    fn height(&self) -> f32 {
        let h = self.scroll.get_size().y;
        if h > 0.0 { h } else { FIRST_VIEW }
    }

    /// Where row 0 begins in the list.
    fn head(&self) -> f32 {
        self.above.get_position().y + self.gap
    }

    /// The rows in view, those at the edges too.
    fn seen(&self) -> Range<usize> {
        let v = self.scroll.get_v_scroll() as f32 - self.head();
        let last = ((v + self.height()) / self.pitch).ceil().max(0.0) as usize;
        let last = last.min(self.rows);
        ((v / self.pitch).max(0.0) as usize).min(last)..last
    }

    /// Test hook: as the wheel does.
    pub fn scroll_by(&mut self, by: i32) {
        let to = self.scroll.get_v_scroll() + by;
        self.scroll.set_v_scroll(to);
    }

    /// How far down it is.
    pub fn scrolled(&self) -> i32 {
        // (Built anew twice within a tick: not laid out yet.)
        self.back_to
            .map_or_else(|| self.scroll.get_v_scroll(), |(to, _)| to)
    }

    /// How many rows a page step goes.
    pub fn page(&self) -> usize {
        ((self.height() / self.pitch) as usize)
            .saturating_sub(1)
            .max(1)
    }

    /// Whether there is more than the view shows.
    pub fn scrolls(&self) -> bool {
        self.rows as f32 * self.pitch > self.height()
    }

    /// The row nearest to `i` that is wholly in view.
    pub fn nearest(&self, i: usize) -> usize {
        let v = self.scroll.get_v_scroll() as f32 - self.head();
        let first = (v / self.pitch).ceil().max(0.0) as usize;
        let last = ((v + self.height()) / self.pitch).floor().max(1.0) as usize - 1;
        i.clamp(first, last.max(first))
            .min(self.rows.saturating_sub(1))
    }

    /// Scrolls until row `i` is in view. ([`Self::turn`] builds it.)
    pub fn show(&mut self, i: usize) {
        let y = self.head() + i as f32 * self.pitch;
        let v = self.scroll.get_v_scroll() as f32;
        let to = v.min(y).max(y + self.pitch - self.height());
        self.back_to = None;
        self.scroll.set_v_scroll(to.round() as i32);
    }

    /// Builds the rows that come into view and drops those far from it (`gone` hears of each before
    /// that). True if anything changed.
    pub fn turn(
        &mut self,
        mut build: impl FnMut(usize) -> Gd<Control>,
        mut gone: impl FnMut(usize),
    ) -> bool {
        if std::mem::take(&mut self.fresh) {
            return false;
        }
        if let Some((to, tries)) = self.back_to.take()
            && self.scroll.get_v_scroll() != to
            && tries > 0
        {
            self.scroll.set_v_scroll(to);
            self.back_to = Some((to, tries - 1));
        }
        if self.measure() {
            self.spaces();
        }
        if self.back_to.is_none()
            && let Some(i) = self.keep.take()
            && self.nearest(i) != i
        {
            self.show(i);
        }
        let seen = self.seen();
        if does(&self.shown, &seen, self.rows) {
            return false;
        }
        let want = around(seen, self.rows);
        let far = want.start >= self.shown.end || want.end <= self.shown.start;
        while !self.shown.is_empty() && (far || self.shown.start < want.start) {
            gone(self.shown.start);
            self.drop_row(true);
            self.shown.start += 1;
        }
        while !self.shown.is_empty() && self.shown.end > want.end {
            self.shown.end -= 1;
            gone(self.shown.end);
            self.drop_row(false);
        }
        if self.shown.is_empty() {
            self.shown = want.start..want.start;
        }
        while self.shown.start > want.start {
            self.shown.start -= 1;
            let row = build(self.shown.start);
            self.push(row, true);
        }
        while self.shown.end < want.end {
            let row = build(self.shown.end);
            self.push(row, false);
            self.shown.end += 1;
        }
        self.spaces();
        true
    }

    fn drop_row(&mut self, front: bool) {
        let row = if front {
            self.built.pop_front()
        } else {
            self.built.pop_back()
        };
        if let Some(mut row) = row {
            self.list.remove_child(&row);
            row.queue_free();
        }
    }
}

/// Whether a button that goes to its next choice shall go back instead.
pub fn backwards() -> bool {
    let i = Input::singleton();
    i.is_action_pressed("ability_mod") || i.is_key_pressed(godot::global::Key::CTRL)
}

/// A step through a list that is more than one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    /// A page up (-1) or down.
    Page(i32),
    /// To the first (-1) or the last row.
    End(i32),
}

impl Jump {
    /// The one asked for in this tick: Ctrl or the ability modifier with Up / Down, Home / End.
    pub fn pressed() -> Option<Self> {
        let i = Input::singleton();
        let just = |a: &str| i.is_action_just_pressed(a);
        let far = backwards();
        [
            (far && just("ui_up"), Jump::Page(-1)),
            (far && just("ui_down"), Jump::Page(1)),
            (just("ui_home"), Jump::End(-1)),
            (just("ui_end"), Jump::End(1)),
        ]
        .into_iter()
        .find_map(|(on, j)| on.then_some(j))
    }

    /// From `at` in a list of `n`, with pages of `page`.
    pub fn from(self, at: usize, n: usize, page: usize) -> usize {
        let last = n.saturating_sub(1);
        match self {
            Jump::Page(d) if d < 0 => at.saturating_sub(page),
            Jump::Page(_) => (at + page).min(last),
            Jump::End(d) if d < 0 => 0,
            Jump::End(_) => last,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_built_follows_the_view_and_stays_small() {
        for rows in [0, 1, 9, 40, 5000] {
            let mut built = around(0..12, rows);
            for top in (0..rows).chain((0..rows).rev().step_by(7)) {
                let seen = top..(top + 12).min(rows);
                if !does(&built, &seen, rows) {
                    built = around(seen.clone(), rows);
                }
                assert!(does(&built, &seen, rows));
                assert!(built.start <= seen.start && built.end >= seen.end);
                assert!(built.len() <= 12 + 2 * MARGIN && built.end <= rows);
            }
        }
    }

    #[test]
    fn jumps_stay_in_the_list() {
        assert_eq!(Jump::Page(1).from(3, 100, 10), 13);
        assert_eq!(Jump::Page(1).from(95, 100, 10), 99);
        assert_eq!(Jump::Page(-1).from(3, 100, 10), 0);
        assert_eq!(Jump::End(1).from(3, 100, 10), 99);
        assert_eq!(Jump::End(-1).from(3, 100, 10), 0);
        assert_eq!(Jump::Page(1).from(0, 0, 10), 0);
    }
}
