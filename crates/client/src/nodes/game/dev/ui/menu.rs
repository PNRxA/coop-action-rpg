//! The dev menu: tabs of `logic::dev::menu::TABS`, a search field, a list of rows and what the
//! focused one runs. Only as many row controls exist as fit the list; scrolling and rebuilding
//! writes other text into them, so a tab of hundreds of rows costs the same as one of ten.

use godot::classes::control::{FocusMode, MouseFilter, SizeFlags};
use godot::classes::{
    Button, Control, HBoxContainer, Label, LineEdit, PanelContainer, RichTextLabel, VBoxContainer,
    VScrollBar,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use super::super::{Origin, Tone, find, specs};
use super::{Click, Clicks, VIEW, button, fit, inside, label, line_h, px, root, row_frame, text_w};
use crate::logic::audio::ev;
use crate::logic::bindings::Device;
use crate::logic::dev::browse::{Moved, command_rows};
use crate::logic::dev::menu::{self, Control as Kind, Row, TABS};
use crate::logic::dev::parse;
use crate::nodes::dev_input::{Nav, Tool};
use crate::nodes::game::Game;
use crate::nodes::{audio, prefs, theme};

/// Of the width inside the window, the list gets this much (the details get the rest), and of
/// a row's width its value.
const LIST_PART: f32 = 0.64;
const VALUE_PART: f32 = 0.315;
/// Seconds between looks at the running game for values that changed by themselves.
const REFRESH: f32 = 0.5;
/// Shift + Left / Right.
const BIG_STEP: u32 = 10;

/// The list's measures, taken from the theme.
#[derive(Debug, Clone, Copy, Default)]
struct Measures {
    row: Vector2,
    /// From the row's edges to its text and to its last button.
    left: f32,
    right: f32,
    /// The `<` and `>` buttons and the value between them.
    arrow_w: f32,
    value_w: f32,
}

impl Measures {
    /// From one row to the next.
    fn step(&self) -> f32 {
        self.row.y + px(theme::SP_XS)
    }
    fn value_x(&self) -> f32 {
        self.row.x - self.right - self.arrow_w - self.value_w
    }
}

struct Slot {
    m: Measures,
    row: Gd<Button>,
    name: Gd<Label>,
    note: Gd<Label>,
    prev: Gd<Button>,
    value: Gd<Label>,
    next: Gd<Button>,
    heading: Gd<Label>,
}

pub(super) struct MenuView {
    pub root: Gd<Control>,
    pub search: Gd<LineEdit>,
    panel: Gd<PanelContainer>,
    title: Gd<Label>,
    head: Gd<HBoxContainer>,
    find: Gd<HBoxContainer>,
    tabs: Vec<Gd<Button>>,
    list: Gd<Control>,
    /// As many as fit the list, made when its height is known.
    slots: Vec<Slot>,
    /// Width of a line of text across the window.
    width: f32,
    bar: Gd<VScrollBar>,
    empty: Gd<Label>,
    details: Gd<RichTextLabel>,
    result: Gd<Label>,
    hint: Gd<Label>,
    refresh: f32,
    /// `DevState::log_rev` the rows and the result line were made at.
    log_rev: Option<u64>,
    /// `prefs::epoch` of the hint line.
    epoch: Option<u32>,
}

fn hbox(sep: i32) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", sep);
    h
}

fn slot(list: &mut Gd<Control>, i: usize, m: Measures, clicks: &Clicks) -> Slot {
    let y = i as f32 * m.step();
    let mut row = button("", clicks, Click::Row(i));
    row.set_position(Vector2::new(0.0, y));
    let q = clicks.clone();
    row.signals()
        .mouse_entered()
        .connect(move || q.borrow_mut().push(Click::Hover(i)));
    let small = |variation: &str, align: HorizontalAlignment| {
        let mut l = label("", variation);
        l.set_vertical_alignment(VerticalAlignment::CENTER);
        l.set_horizontal_alignment(align);
        l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        l
    };
    let name = small("", HorizontalAlignment::LEFT);
    let note = small("DimLabel", HorizontalAlignment::RIGHT);
    let value = small("", HorizontalAlignment::CENTER);
    let arrow = |text: &str, x: f32, dir: i32| {
        let mut b = button(text, clicks, Click::Adjust(i, dir));
        b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        b.set_position(Vector2::new(x, px(theme::SP_XS)));
        // The pointer going from the row to its arrow stays on the row.
        let q = clicks.clone();
        b.signals()
            .mouse_entered()
            .connect(move || q.borrow_mut().push(Click::Hover(i)));
        b
    };
    let prev = arrow("<", m.value_x() - m.arrow_w, -1);
    let next = arrow(">", m.value_x() + m.value_w, 1);
    for c in [&name, &note, &value] {
        row.add_child(c);
    }
    row.add_child(&prev);
    row.add_child(&next);
    list.add_child(&row);
    let mut heading = small("HeaderLabel", HorizontalAlignment::LEFT);
    heading.set_vertical_alignment(VerticalAlignment::BOTTOM);
    heading.set_position(Vector2::new(px(theme::SP_S), y));
    list.add_child(&heading);
    let mut s = Slot {
        m,
        row,
        name,
        note,
        prev,
        value,
        next,
        heading,
    };
    s.layout();
    s
}

impl Slot {
    /// Sizes, once in the tree (before, the pieces are as tall as the engine's own font).
    fn layout(&mut self) {
        let m = self.m;
        self.row.set_size(m.row);
        for (c, x, w) in [
            (&mut self.name, m.left, m.row.x - 2.0 * m.left),
            (&mut self.note, m.left, m.row.x - 2.0 * m.left),
            (&mut self.value, m.value_x(), m.value_w),
        ] {
            c.set_position(Vector2::new(x, 0.0));
            c.set_size(Vector2::new(w, m.row.y));
        }
        for b in [&mut self.prev, &mut self.next] {
            b.set_size(Vector2::new(m.arrow_w, m.row.y - 2.0 * px(theme::SP_XS)));
        }
        let gap = px(theme::SP_S);
        self.heading
            .set_size(Vector2::new(m.row.x - 2.0 * gap, m.row.y - gap));
    }

    fn show(&mut self, r: Option<&Row>, focused: bool) {
        let m = self.m;
        let heading = r.is_some_and(|r| r.control == Kind::Heading);
        self.heading.set_visible(heading);
        self.row.set_visible(r.is_some() && !heading);
        let Some(r) = r else { return };
        if heading {
            let t = fit(&self.heading, &r.label, m.row.x - 2.0 * px(theme::SP_S));
            self.heading.set_text(&t);
            return;
        }
        theme::set_row(&mut self.row, focused);
        let arrows = match &r.control {
            Kind::Number { .. } => true,
            Kind::Choice { options, .. } => options.len() > 1,
            _ => false,
        };
        self.prev.set_visible(arrows);
        self.next.set_visible(arrows);
        let (value, color) = value(r);
        self.value.set_visible(!value.is_empty());
        let value = fit(&self.value, &value, m.value_w);
        self.value.set_text(&value);
        self.value.add_theme_color_override("font_color", color);
        // What is left of the row: the note at its end, the name before it. Cut are first the
        // note, to half the row or what the name leaves, then the name.
        let gap = px(theme::SP_L);
        let end = if arrows {
            m.value_x() - m.arrow_w - px(theme::SP_S)
        } else if value.is_empty() {
            m.row.x - m.left
        } else {
            m.value_x() + (m.value_w - text_w(&self.value, &value)) / 2.0 - px(theme::SP_XL)
        };
        let free = end - m.left;
        let spare = free - text_w(&self.name, &r.label) - gap;
        let note = fit(&self.note, &r.note, spare.max(free * 0.5));
        self.note.set_text(&note);
        self.note.set_size(Vector2::new(free, m.row.y));
        let used = if note.is_empty() {
            0.0
        } else {
            text_w(&self.note, &note) + gap
        };
        let name = fit(&self.name, &r.label, free - used);
        self.name.set_text(&name);
        self.name.add_theme_color_override(
            "font_color",
            if focused {
                theme::COL_ACCENT
            } else {
                theme::text()
            },
        );
    }
}

/// The value a row shows and its colour (never colour alone: on / off are words).
fn value(r: &Row) -> (String, Color) {
    match &r.control {
        Kind::Heading | Kind::Action => (String::new(), theme::text()),
        Kind::Toggle(true) => ("on".into(), theme::good()),
        Kind::Toggle(false) => ("off".into(), theme::dim()),
        Kind::Number { value, .. } => {
            (((value * 100.0).round() / 100.0).to_string(), theme::text())
        }
        Kind::Choice { options, at } => (
            options.get(*at).map_or_else(
                || "-".into(),
                |(id, l)| if l.is_empty() { id.clone() } else { l.clone() },
            ),
            theme::text(),
        ),
    }
}

impl Game {
    pub(super) fn dev_menu_build(&mut self) -> MenuView {
        let clicks = self.dev.ui.clicks.clone();
        let mut root = root("DevMenu", 0.5);
        let mut panel = PanelContainer::new_alloc();
        // (The view goes on behind it: a little more than the edge at the sides.)
        let edge = theme::SCREEN_MARGIN + px(theme::SP_M);
        let at = Vector2::new(edge + theme::SCREEN_MARGIN, edge);
        panel.set_position(at);
        panel.set_custom_minimum_size(VIEW - at * 2.0);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", theme::SP_M);

        let mut head = hbox(theme::SP_S);
        let mut title = label("Developer tools", "HeaderLabel");
        title.set_h_size_flags(SizeFlags::EXPAND_FILL);
        head.add_child(&title);
        let mut tabs = Vec::new();
        for (i, s) in TABS.iter().enumerate() {
            let b = button(s.name(), &clicks, Click::Tab(i));
            head.add_child(&b);
            tabs.push(b);
        }
        col.add_child(&head);

        let mut find = hbox(theme::SP_M);
        let mut search = LineEdit::new_alloc();
        search.set_placeholder("Type to search this tab and the commands");
        search.set_h_size_flags(SizeFlags::EXPAND_FILL);
        search.add_theme_font_size_override("font_size", theme::FONT);
        search.set_context_menu_enabled(false);
        find.add_child(&search);
        find.add_child(&button("Console", &clicks, Click::Tool(Tool::Console)));
        find.add_child(&button("Close", &clicks, Click::Close));
        col.add_child(&find);

        let mut body = hbox(theme::SP_L);
        let mut list = Control::new_alloc();
        list.set_mouse_filter(MouseFilter::PASS);
        let mut bar = VScrollBar::new_alloc();
        bar.set_focus_mode(FocusMode::NONE);
        bar.set_step(1.0);
        let q = clicks.clone();
        bar.signals()
            .value_changed()
            .connect(move |v: f64| q.borrow_mut().push(Click::Scroll(v as i32)));
        list.add_child(&bar);
        let empty = label("", "DimLabel");
        list.add_child(&empty);
        body.add_child(&list);
        let mut inset = PanelContainer::new_alloc();
        inset.set_theme_type_variation("InsetPanel");
        inset.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut details = theme::details_text(0.0, theme::SP_S);
        details.set_focus_mode(FocusMode::NONE);
        details.set_mouse_filter(MouseFilter::IGNORE);
        inset.add_child(&details);
        body.add_child(&inset);
        col.add_child(&body);

        let mut result = label("", "");
        result.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        col.add_child(&result);
        let hint = label("", "DimLabel");
        col.add_child(&hint);
        panel.add_child(&col);
        root.add_child(&panel);
        MenuView {
            root,
            search,
            panel,
            title,
            head,
            find,
            tabs,
            list,
            slots: Vec::new(),
            width: 0.0,
            bar,
            empty,
            details,
            result,
            hint,
            refresh: 0.0,
            log_rev: None,
            epoch: None,
        }
    }

    fn dev_menu_view(&mut self) -> Option<&mut MenuView> {
        match &mut self.dev.ui.view {
            Some(super::View::Menu(m)) => Some(m),
            _ => None,
        }
    }

    pub(super) fn dev_menu_opened(&mut self) {
        let text = self.dev.ui.browser.search().to_owned();
        if let Some(m) = self.dev_menu_view() {
            m.search.set_text(&text);
            m.search.set_caret_column(text.chars().count() as i32);
        }
        self.dev_menu_layout();
        self.dev_menu_rows();
        self.dev_menu_draw();
        self.dev_menu_tick(0.0);
    }

    /// Measures the theme and makes the rows, once the window is in the tree.
    fn dev_menu_layout(&mut self) {
        let clicks = self.dev.ui.clicks.clone();
        let Some(m) = self.dev_menu_view() else {
            return;
        };
        if !m.slots.is_empty() {
            return;
        }
        let inner = inside(&m.panel, m.panel.get_custom_minimum_size());
        // The title has what the tabs leave it (they would widen the window).
        let tabs: f32 = m
            .tabs
            .iter()
            .map(|t| t.get_combined_minimum_size().x + px(theme::SP_S))
            .sum();
        let title = fit(&m.title, &m.title.get_text().to_string(), inner.x - tabs);
        m.title.set_text(&title);
        let small = line_h(&m.result);
        let gap = px(theme::SP_M);
        // The lines around the list, and what they leave it.
        // (The pixel font draws a little below its line: room for the last one.)
        let mut h = inner.y - gap;
        for c in [&m.head, &m.find] {
            h -= c.get_combined_minimum_size().y + gap;
        }
        for l in [&m.result, &m.hint] {
            h -= line_h(l) + gap;
        }
        let bar_w = m.bar.get_combined_minimum_size().x.max(px(theme::SP_L));
        let list_w = ((inner.x - px(theme::SP_L)) * LIST_PART).round();
        let frame = row_frame();
        // An arrow button as it comes: its frame and one letter.
        let mut arrow = button("<", &clicks, Click::Close);
        arrow.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        m.list.add_child(&arrow);
        let min = arrow.get_combined_minimum_size();
        arrow.queue_free();
        arrow.set_visible(false);
        let room = px(theme::SP_M + theme::SP_XS);
        let row = Vector2::new(
            list_w - bar_w - px(theme::SP_S),
            (frame[1] + frame[3] + small + room).max(min.y + 2.0 * px(theme::SP_XS)),
        );
        let sizes = Measures {
            row,
            left: frame[0] + px(theme::SP_L),
            right: frame[2] + px(theme::SP_S),
            arrow_w: min.x + px(theme::SP_S + theme::SP_XS),
            value_w: (row.x * VALUE_PART).round(),
        };
        let rows = ((h / sizes.step()) as usize).max(1);
        let list_h = rows as f32 * sizes.step();
        m.list.set_custom_minimum_size(Vector2::new(list_w, list_h));
        m.slots = (0..rows)
            .map(|i| slot(&mut m.list, i, sizes, &clicks))
            .collect();
        m.bar.set_position(Vector2::new(list_w - bar_w, 0.0));
        m.bar.set_size(Vector2::new(bar_w, list_h));
        m.empty
            .set_position(Vector2::new(sizes.left, px(theme::SP_L)));
        m.width = inner.x;
        self.dev.ui.browser.set_page(rows);
    }

    pub(super) fn dev_menu_goto(&mut self, tab: usize, search: &str) {
        self.dev.ui.browser.set_tab(tab);
        self.dev_menu_search(search);
        self.dev_menu_opened();
    }

    fn dev_menu_search(&mut self, text: &str) {
        // (Commands are found by the new words, so they are in place before the filter runs.)
        let rows = self.dev_menu_make(text);
        let b = &mut self.dev.ui.browser;
        b.set_rows(rows);
        b.set_search(text);
    }

    fn dev_menu_make(&self, search: &str) -> Vec<Row> {
        let mut rows = menu::rows(
            self.dev.ui.browser.section(),
            &self.dev_names(),
            &self.dev_view(),
        );
        rows.extend(command_rows(&specs(), search));
        rows
    }

    /// Makes the tab's rows again; true if they changed.
    fn dev_menu_rows(&mut self) -> bool {
        let search = self.dev.ui.browser.search().to_owned();
        let rows = self.dev_menu_make(&search);
        self.dev.ui.browser.set_rows(rows)
    }

    pub(super) fn dev_menu_tick(&mut self, dt: f32) {
        let rev = self.dev.log_rev;
        let Some(m) = self.dev_menu_view() else {
            return;
        };
        let text = m.search.get_text().to_string();
        m.refresh += dt;
        let logged = m.log_rev != Some(rev);
        let look = logged || m.refresh >= REFRESH;
        if look {
            m.refresh = 0.0;
            m.log_rev = Some(rev);
        }
        if text != self.dev.ui.browser.search() {
            self.dev_menu_search(&text);
            self.dev_menu_draw();
        } else if look && self.dev_menu_rows() {
            self.dev_menu_draw();
        }
        if logged {
            self.dev_menu_result();
        }
        let epoch = prefs::epoch();
        if let Some(m) = self.dev_menu_view()
            && m.epoch != Some(epoch)
        {
            m.epoch = Some(epoch);
            let hint = match prefs::prompt_device() {
                Device::Keyboard => {
                    "Enter run  Left/Right change (Shift x10)  Tab section  PgUp/PgDn page  Esc close"
                }
                Device::Gamepad => {
                    "(A) run  D-pad change  (LB)/(RB) section  (LT)/(RT) page  (Y) console  (B) close"
                }
            };
            let hint = fit(&m.hint, hint, m.width);
            m.hint.set_text(&hint);
        }
    }

    /// What the last command said.
    fn dev_menu_result(&mut self) {
        let last = self
            .dev
            .log
            .iter()
            .rfind(|l| l.tone != Tone::Engine)
            .cloned();
        let Some(m) = self.dev_menu_view() else {
            return;
        };
        let (text, color) = match last {
            None => ("Nothing ran yet.".to_owned(), theme::dim()),
            Some(l) => match l.tone {
                Tone::Error => (format!("error: {}", l.text), theme::bad()),
                Tone::Input => (format!("> {}", l.text), theme::dim()),
                _ => (l.text.trim().to_owned(), theme::text()),
            },
        };
        let text = fit(&m.result, &text, m.width);
        m.result.set_text(&text);
        m.result.add_theme_color_override("font_color", color);
    }

    /// Writes the rows in view and the focused one's details.
    fn dev_menu_draw(&mut self) {
        let playing = self.session.is_some();
        let ui = &mut self.dev.ui;
        let Some(super::View::Menu(m)) = &mut ui.view else {
            return;
        };
        let b = &ui.browser;
        for (tab, s) in m.tabs.iter_mut().zip(TABS) {
            theme::set_tab(tab, s == b.section());
        }
        let (shown, top, at) = (b.shown(), b.top(), b.at());
        for (i, s) in m.slots.iter_mut().enumerate() {
            s.show(shown.get(top + i), at == Some(top + i));
        }
        let rows = m.slots.len();
        let width = m.slots.first().map_or(0.0, |s| s.m.row.x - 2.0 * s.m.left);
        m.bar.set_visible(shown.len() > rows);
        m.bar.set_max(shown.len() as f64);
        m.bar.set_page(rows as f64);
        m.bar.set_value_no_signal(top as f64);
        m.empty.set_visible(shown.is_empty());
        if shown.is_empty() {
            let text = if b.search().is_empty() {
                "Nothing here right now.".to_owned()
            } else {
                fit(
                    &m.empty,
                    &format!("Nothing matches \"{}\".", b.search()),
                    width,
                )
            };
            m.empty.set_text(&text);
        }
        details(&mut m.details, b.focused(), playing);
    }

    pub(super) fn dev_menu_nav(&mut self, nav: Nav) {
        let b = &mut self.dev.ui.browser;
        let moved = match nav {
            Nav::Close => return self.dev_close(),
            Nav::Accept => return self.dev_menu_run(),
            Nav::Tab(d) | Nav::Section(d) => return self.dev_menu_turn(None, d),
            Nav::Step(d) => b.step(d) == Moved::Yes,
            Nav::Page(d) => {
                b.page_by(d);
                true
            }
            Nav::End(last) => {
                b.to_end(last);
                true
            }
            Nav::Adjust(d, big) => b.adjust(d, if big { BIG_STEP } else { 1 }),
            Nav::Wheel(d) => {
                b.scroll(d);
                false
            }
            // The command line of the row, to change or reuse.
            Nav::Copy => {
                if let Some(r) = b.focused() {
                    let line = r.command();
                    godot::classes::DisplayServer::singleton().clipboard_set(line.as_str());
                }
                return;
            }
            Nav::Toggle(_) | Nav::Other | Nav::Bound(_) => return,
        };
        if moved {
            audio::play(ev::UI_MOVE);
        }
        self.dev_menu_draw();
    }

    pub(super) fn dev_menu_click(&mut self, c: Click) {
        let b = &mut self.dev.ui.browser;
        let top = b.top();
        match c {
            Click::Row(i) => {
                b.focus(top + i);
                self.dev_menu_draw();
                self.dev_menu_run();
                return;
            }
            Click::Hover(i) => {
                if !b.focus(top + i) {
                    return;
                }
            }
            Click::Adjust(i, d) => {
                b.focus(top + i);
                b.adjust(d, 1);
                audio::play(ev::UI_MOVE);
            }
            Click::Scroll(v) => b.scroll(v - top as i32),
            Click::Tab(i) => {
                self.dev_menu_turn(Some(i), 0);
                return;
            }
            Click::Tool(_) | Click::Copy | Click::Close => return,
        }
        self.dev_menu_draw();
    }

    fn dev_menu_turn(&mut self, to: Option<usize>, by: i32) {
        audio::play(ev::UI_TAB);
        match to {
            Some(i) => self.dev.ui.browser.set_tab(i),
            None => self.dev.ui.browser.turn_tab(by),
        }
        self.dev_menu_opened();
    }

    /// Runs the focused row's line.
    fn dev_menu_run(&mut self) {
        let Some(r) = self.dev.ui.browser.focused() else {
            return;
        };
        let (line, closes) = (r.command(), r.closes);
        audio::play(ev::UI_CONFIRM);
        // A command that needs arguments: typed into the console, to finish there.
        if line.ends_with(' ') {
            self.dev.ui.draft = line;
            self.dev_open(Tool::Console);
            return;
        }
        self.dev_submit(&line, Origin::Menu);
        if closes {
            self.dev_close();
        }
    }
}

/// The details box: the exact line, what its command does and how the value changes.
fn details(rt: &mut Gd<RichTextLabel>, r: Option<&Row>, playing: bool) {
    rt.clear();
    let Some(r) = r else { return };
    let mut put = |text: &str, color: Color| {
        rt.push_color(color);
        rt.add_text(text);
        rt.pop();
        rt.newline();
    };
    put(&r.label, theme::COL_ACCENT);
    if !r.note.is_empty() {
        put(&r.note, theme::dim());
    }
    let line = r.command();
    if line.ends_with(' ') {
        put("Opens the console with", theme::dim());
    } else {
        put("Runs", theme::dim());
    }
    put(line.trim_end(), theme::COL_KEY);
    match &r.control {
        Kind::Number { min, max, .. } => {
            put(&format!("Left / Right: {min} to {max}"), theme::dim());
        }
        Kind::Choice { options, at } if options.len() > 1 => {
            put(
                &format!("Left / Right: {} of {}", at + 1, options.len()),
                theme::dim(),
            );
        }
        _ => {}
    }
    // The commands of the line (an arena row may hold several).
    let mut seen: Vec<&str> = Vec::new();
    for cmd in parse::split_commands(&line) {
        let words = parse::words(&cmd);
        let Some(c) = words.first().and_then(|w| find(&w.text)) else {
            put("There is no such command.", theme::bad());
            continue;
        };
        if seen.contains(&c.spec.name) {
            continue;
        }
        seen.push(c.spec.name);
        put("", theme::dim());
        put(c.spec.about, theme::text());
        put(&c.spec.usage(), theme::dim());
        put(&format!("Co-op: {}", c.spec.scope.describe()), theme::dim());
        if c.spec.session && !playing {
            put("Needs a running game.", theme::bad());
        }
    }
}
