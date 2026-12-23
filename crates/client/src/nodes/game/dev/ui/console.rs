//! The console: a scrolling log and a command line over the top of the view, with what Tab can
//! complete listed under it. The game goes on meanwhile.

use godot::builtin::Side;
use godot::classes::control::{FocusMode, MouseFilter, SizeFlags};
use godot::classes::{
    Button, Control, DisplayServer, HBoxContainer, Label, LineEdit, PanelContainer, RichTextLabel,
    StyleBoxEmpty, VBoxContainer,
};
use godot::global::VerticalAlignment;
use godot::prelude::*;

use super::super::{LOG_LINES, LogLine, Origin, Tone, find, specs};
use super::{Click, VIEW, button, fit, inside, label, line_h, px, root, row_frame};
use crate::logic::audio::ev;
use crate::logic::bindings::Device;
use crate::logic::dev::complete::{Completion, complete};
use crate::logic::dev::parse;
use crate::logic::dev::store::Recall;
use crate::nodes::dev_input::{Nav, Tool};
use crate::nodes::game::Game;
use crate::nodes::{audio, prefs, theme};

/// Over the top 55 % of the view; the options hang below it.
const HEIGHT: f32 = VIEW.y * 0.55;
/// Options listed at once, if there is room for them.
const OPTIONS: usize = 8;
const POPUP_W: f32 = VIEW.x * 0.72;
/// Of an option's width, its id gets this much, what it is called the rest.
const ID_PART: f32 = 0.46;
/// Lines Page Up / Down move the log.
const PAGE_LINES: i32 = 10;

pub(super) struct ConsoleView {
    pub root: Gd<Control>,
    pub edit: Gd<LineEdit>,
    log: Gd<RichTextLabel>,
    copy: Gd<Button>,
    popup: Gd<PanelContainer>,
    usage: Gd<Label>,
    options: Vec<(Gd<Button>, Gd<Label>, Gd<Label>)>,
    /// Options that fit under the console, and the width inside their box (0: not measured).
    fits: usize,
    width: f32,
    /// `DevState::logged` and the length of the log it shows (`None`: nothing yet).
    shown: Option<(u64, usize)>,
    /// Lines in the log control (it keeps a few more than the log).
    lines: usize,
    /// Ticks left to keep at the end after lines came (they get their height a frame late).
    settle: u8,
    rev: Option<u64>,
    /// The line the options are for.
    line: Option<String>,
    comp: Completion,
    /// The chosen option (after Tab).
    sel: Option<usize>,
    recall: Recall,
}

impl ConsoleView {
    fn set_line(&mut self, text: &str) {
        self.edit.set_text(text);
        self.edit.set_caret_column(text.chars().count() as i32);
    }

    fn scroll(&mut self, lines: i32) {
        self.settle = 0;
        if let Some(mut bar) = self.log.get_v_scroll_bar() {
            let size = self.log.get_theme_font_size("normal_font_size");
            let line = self
                .log
                .get_theme_font("normal_font")
                .map_or(0.0, |f| f.get_height_ex().font_size(size).done());
            let h = f64::from(line + px(theme::SP_XS));
            let to = bar.get_value() + h * f64::from(lines);
            bar.set_value(to);
        }
    }

    fn at_end(&mut self) -> bool {
        self.log
            .get_v_scroll_bar()
            .is_none_or(|b| b.get_value() + b.get_page() >= b.get_max() - 2.0)
    }

    fn follow_end(&mut self) {
        if let Some(mut bar) = self.log.get_v_scroll_bar() {
            let end = bar.get_max();
            bar.set_value(end);
        }
    }

    /// Index of the first option in view.
    fn top(&self) -> usize {
        self.sel.map_or(0, |s| (s + 1).saturating_sub(self.fits))
    }

    /// Adds the lines logged since; starts over if older ones went (`clear`, a full log).
    fn sync_log(&mut self, log: &[LogLine], logged: u64) {
        let fresh = match self.shown {
            Some((n, len)) => {
                let new = (logged - n) as usize;
                let grew = log.len() == (len + new).min(LOG_LINES) && new <= log.len();
                (grew && self.lines + new <= 2 * LOG_LINES).then_some(new)
            }
            None => None,
        };
        let new = fresh.unwrap_or_else(|| {
            self.log.clear();
            self.lines = 0;
            log.len()
        });
        for l in &log[log.len() - new..] {
            let (tag, color) = match l.tone {
                Tone::Input => ("> ", theme::dim()),
                Tone::Output => ("", theme::text()),
                Tone::Error => ("error: ", theme::bad()),
                Tone::Engine => ("[engine] ", theme::COL_KEY),
            };
            if self.lines > 0 {
                self.log.newline();
            }
            self.log.push_color(color);
            self.log.add_text(tag);
            self.log.add_text(&l.text);
            self.log.pop();
            self.lines += 1;
        }
        self.shown = Some((logged, log.len()));
    }

    /// Measures the theme, once in the tree.
    fn layout(&mut self) {
        let frame = row_frame();
        let line = line_h(&self.usage);
        let h = frame[1] + frame[3] + line + px(theme::SP_S);
        let head = line + px(theme::SP_M);
        self.usage.set_custom_minimum_size(Vector2::new(0.0, head));
        let outer = Vector2::new(POPUP_W, VIEW.y - self.popup.get_position().y);
        let inner = inside(&self.popup, outer);
        let room = inner.y - head - px(theme::SP_XS);
        self.fits = ((room / (h + px(theme::SP_S))) as usize).clamp(1, OPTIONS);
        self.width = inner.x;
        let left = frame[0] + px(theme::SP_L);
        let id_w = (inner.x * ID_PART).round();
        for (b, id, about) in &mut self.options {
            b.set_custom_minimum_size(Vector2::new(0.0, h));
            id.set_position(Vector2::new(left, 0.0));
            id.set_size(Vector2::new(id_w - left - px(theme::SP_L), h));
            about.set_position(Vector2::new(id_w, 0.0));
            about.set_size(Vector2::new(inner.x - id_w - left, h));
        }
    }

    fn draw_options(&mut self) {
        if self.width == 0.0 {
            self.layout();
        }
        let any = !self.comp.options.is_empty();
        self.popup.set_visible(any || self.comp.usage.is_some());
        let line = self.line.clone().unwrap_or_default();
        let about = self
            .comp
            .usage
            .as_ref()
            .and_then(|_| parse::split_commands(&line).pop())
            .and_then(|c| parse::words(&c).first().and_then(|w| find(&w.text)))
            .map_or("", |c| c.spec.about);
        let mut head = match (&self.comp.usage, any) {
            (Some(u), _) => format!("{u}   {about}"),
            (None, _) => "Commands".to_owned(),
        };
        if self.comp.options.len() > self.fits {
            let at = self.sel.map_or(String::new(), |s| format!("{} of ", s + 1));
            head = format!("({at}{})  {head}", self.comp.options.len());
        }
        let head = fit(&self.usage, &head, self.width);
        self.usage.set_text(&head);
        let top = self.top();
        for (i, (b, id, about)) in self.options.iter_mut().enumerate() {
            let o = self.comp.options.get(top + i).filter(|_| i < self.fits);
            b.set_visible(o.is_some());
            let Some(o) = o else { continue };
            let on = self.sel == Some(top + i);
            theme::set_row(b, on);
            let name = fit(id, &o.id, id.get_size().x);
            id.set_text(&name);
            id.add_theme_color_override(
                "font_color",
                if on { theme::COL_ACCENT } else { theme::text() },
            );
            let text = if o.label.is_empty() || o.label == o.id {
                o.group.as_str()
            } else {
                o.label.as_str()
            };
            let text = fit(about, text, about.get_size().x);
            about.set_text(&text);
        }
        // Shrinks to what it holds.
        self.popup.set_size(Vector2::new(POPUP_W, 0.0));
    }
}

impl Game {
    pub(super) fn dev_console_build(&mut self) -> ConsoleView {
        let clicks = self.dev.ui.clicks.clone();
        let mut root = root("DevConsole", 0.3);
        let mut panel = PanelContainer::new_alloc();
        panel.set_custom_minimum_size(Vector2::new(VIEW.x, HEIGHT));
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", theme::SP_M);

        let mut inset = PanelContainer::new_alloc();
        inset.set_theme_type_variation("InsetPanel");
        inset.set_v_size_flags(SizeFlags::EXPAND_FILL);
        let mut log = theme::details_text(0.0, theme::SP_XS);
        log.set_scroll_follow(true);
        log.set_selection_enabled(true);
        // (After that: text that can be selected asks for the focus.)
        log.set_focus_mode(FocusMode::NONE);
        // The pixel font draws a little below its line: room for the last one.
        let mut room = StyleBoxEmpty::new_gd();
        room.set_content_margin(Side::BOTTOM, px(theme::SP_M));
        log.add_theme_stylebox_override("normal", &room);
        inset.add_child(&log);
        col.add_child(&inset);

        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", theme::SP_M);
        let mut prompt = label(">", "HeaderLabel");
        prompt.set_vertical_alignment(VerticalAlignment::CENTER);
        row.add_child(&prompt);
        let mut edit = LineEdit::new_alloc();
        edit.set_h_size_flags(SizeFlags::EXPAND_FILL);
        edit.add_theme_font_size_override("font_size", theme::FONT);
        edit.set_context_menu_enabled(false);
        edit.set_placeholder(match prefs::prompt_device() {
            Device::Keyboard => "A command: Tab completes, Up / Down recall, help lists them",
            Device::Gamepad => "(A) run  D-pad recall  (X) complete  (LB)/(RB) scroll  (Y) menu",
        });
        row.add_child(&edit);
        let copy = button("Copy", &clicks, Click::Copy);
        row.add_child(&copy);
        row.add_child(&button("Menu", &clicks, Click::Tool(Tool::Menu)));
        row.add_child(&button("Close", &clicks, Click::Close));
        col.add_child(&row);
        panel.add_child(&col);
        root.add_child(&panel);

        let mut popup = PanelContainer::new_alloc();
        popup.set_position(Vector2::new(
            theme::SCREEN_MARGIN + px(theme::SP_M),
            HEIGHT - px(theme::SP_S),
        ));
        popup.set_custom_minimum_size(Vector2::new(POPUP_W, 0.0));
        popup.set_visible(false);
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", theme::SP_S);
        let mut usage = label("", "");
        usage.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        usage.add_theme_color_override("font_color", theme::COL_KEY);
        list.add_child(&usage);
        let mut options = Vec::new();
        for i in 0..OPTIONS {
            let mut b = button("", &clicks, Click::Row(i));
            let mut put = |variation: &str| {
                let mut l = label("", variation);
                l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
                l.set_vertical_alignment(VerticalAlignment::CENTER);
                b.add_child(&l);
                l
            };
            let id = put("");
            let about = put("DimLabel");
            list.add_child(&b);
            options.push((b, id, about));
        }
        popup.add_child(&list);
        popup.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&popup);
        let mut view = ConsoleView {
            root,
            edit,
            log,
            copy,
            popup,
            usage,
            options,
            fits: OPTIONS,
            width: 0.0,
            shown: None,
            lines: 0,
            settle: 0,
            rev: None,
            line: None,
            comp: Completion::default(),
            sel: None,
            recall: Recall::default(),
        };
        view.set_line(&std::mem::take(&mut self.dev.ui.draft));
        view
    }

    fn dev_console_view(&mut self) -> Option<&mut ConsoleView> {
        match &mut self.dev.ui.view {
            Some(super::View::Console(c)) => Some(c),
            _ => None,
        }
    }

    pub(super) fn dev_console_tick(&mut self) {
        let dev = &mut self.dev;
        let Some(super::View::Console(c)) = &mut dev.ui.view else {
            return;
        };
        if c.rev != Some(dev.log_rev) {
            c.rev = Some(dev.log_rev);
            if c.at_end() {
                c.settle = 3;
            }
            c.sync_log(&dev.log, dev.logged);
        }
        if c.settle > 0 {
            c.settle -= 1;
            c.follow_end();
        }
        let text = c.edit.get_text().to_string();
        if c.line.as_deref() != Some(text.as_str()) {
            // Typed (what recall and completion write sets `line` itself).
            c.recall.reset();
            self.dev_console_complete(&text, false);
        }
    }

    /// Lists what could stand at the end of `text`. An empty line lists nothing until Tab asks
    /// (`all`).
    fn dev_console_complete(&mut self, text: &str, all: bool) {
        let comp = if text.trim().is_empty() && !all {
            Completion::default()
        } else {
            let aliases: Vec<String> = self.dev.store.aliases.keys().cloned().collect();
            complete(text, &specs(), &self.dev_names(), &aliases)
        };
        let Some(c) = self.dev_console_view() else {
            return;
        };
        c.line = Some(text.to_owned());
        c.comp = comp;
        c.sel = None;
        c.draw_options();
    }

    /// UI tour: `text` in the field, its options listed and the second one chosen.
    pub(super) fn dev_console_type(&mut self, text: &str) {
        if let Some(c) = self.dev_console_view() {
            c.set_line(text);
        }
        self.dev_console_complete(text, false);
        if !text.is_empty() {
            self.dev_console_choose(2);
        }
    }

    pub(super) fn dev_console_nav(&mut self, nav: Nav) {
        let Some(c) = self.dev_console_view() else {
            return;
        };
        match nav {
            Nav::Close if c.sel.is_some() => {
                c.sel = None;
                c.draw_options();
            }
            Nav::Close => self.dev_close(),
            Nav::Accept => match c.sel {
                Some(i) => self.dev_console_apply(i),
                None => self.dev_console_submit(),
            },
            Nav::Step(d) if c.sel.is_some() => self.dev_console_choose(d),
            Nav::Step(d) => {
                let dev = &mut self.dev;
                let Some(super::View::Console(c)) = &mut dev.ui.view else {
                    return;
                };
                let line = c.edit.get_text().to_string();
                let next = c.recall.step(&dev.store.history, &line, d < 0);
                if next != line {
                    audio::play(ev::UI_MOVE);
                    c.set_line(&next);
                    // (No options for a recalled line: Up / Down are walking the history.)
                    c.line = Some(next);
                    c.comp = Completion::default();
                    c.draw_options();
                }
            }
            Nav::Tab(d) => self.dev_console_tab(d),
            Nav::Page(d) | Nav::Section(d) => c.scroll(d * PAGE_LINES),
            Nav::Wheel(d) => c.scroll(d),
            Nav::Copy => self.dev_console_copy(),
            Nav::Adjust(..) | Nav::End(_) | Nav::Toggle(_) | Nav::Other | Nav::Bound(_) => {}
        }
    }

    pub(super) fn dev_console_click(&mut self, k: Click) {
        let Some(c) = self.dev_console_view() else {
            return;
        };
        match k {
            Click::Row(i) => {
                let i = c.top() + i;
                self.dev_console_apply(i);
            }
            Click::Copy => self.dev_console_copy(),
            _ => {}
        }
    }

    /// Moves the choice among the options, around the ends.
    fn dev_console_choose(&mut self, d: i32) {
        let Some(c) = self.dev_console_view() else {
            return;
        };
        let n = c.comp.options.len() as i32;
        if n == 0 {
            return;
        }
        let from = c.sel.map_or(if d > 0 { -1 } else { n }, |s| s as i32);
        c.sel = Some((from + d).rem_euclid(n) as usize);
        c.draw_options();
        audio::play(ev::UI_MOVE);
    }

    /// Tab: types what all options share; with nothing to add, walks through them.
    fn dev_console_tab(&mut self, d: i32) {
        let Some(c) = self.dev_console_view() else {
            return;
        };
        let line = c.edit.get_text().to_string();
        if c.comp.options.is_empty() {
            self.dev_console_complete(&line, true);
            return;
        }
        if c.comp.options.len() == 1 {
            self.dev_console_apply(0);
            return;
        }
        let typed = &line[c.comp.start.min(line.len())..];
        let common = c.comp.common();
        if c.sel.is_none()
            && common.len() > typed.len()
            && common
                .to_ascii_lowercase()
                .starts_with(&typed.to_ascii_lowercase())
        {
            let next = format!("{}{common}", &line[..c.comp.start]);
            c.set_line(&next);
            self.dev_console_complete(&next, true);
            return;
        }
        self.dev_console_choose(d);
    }

    fn dev_console_apply(&mut self, i: usize) {
        let Some(c) = self.dev_console_view() else {
            return;
        };
        let line = c.edit.get_text().to_string();
        let next = c.comp.apply(&line, i);
        c.set_line(&next);
        audio::play(ev::UI_CONFIRM);
        self.dev_console_complete(&next, false);
    }

    fn dev_console_submit(&mut self) {
        let Some(c) = self.dev_console_view() else {
            return;
        };
        let line = c.edit.get_text().to_string();
        c.set_line("");
        c.recall.reset();
        c.settle = 3;
        if line.trim().is_empty() {
            return;
        }
        self.dev.store.push(&line);
        self.dev.save_store();
        self.dev_submit(&line, Origin::Console);
    }

    /// What is selected in the log, or all of it.
    fn dev_console_copy(&mut self) {
        let dev = &mut self.dev;
        let Some(super::View::Console(c)) = &mut dev.ui.view else {
            return;
        };
        let mut text = c.log.get_selected_text().to_string();
        if text.is_empty() {
            text = dev
                .log
                .iter()
                .map(|l| match l.tone {
                    Tone::Input => format!("> {}\n", l.text),
                    Tone::Error => format!("error: {}\n", l.text),
                    Tone::Engine => format!("[engine] {}\n", l.text),
                    Tone::Output => format!("{}\n", l.text),
                })
                .collect();
        }
        DisplayServer::singleton().clipboard_set(text.as_str());
        c.copy.set_text("Copied");
        audio::play(ev::UI_CONFIRM);
        godot_print!("[ui] console: {} characters copied", text.len());
    }
}
