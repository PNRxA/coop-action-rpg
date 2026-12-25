//! The window of a host whose world is online (docs/HOST_ONLINE.md): the code for friends, who is
//! in and how they are connected, removing somebody, closing the door, and an end to it. Opened from
//! the last row of the Party window, where closing it leads back to. What it shows and does comes
//! from `game/online.rs`; here are also the news of friends for host and guests.
//!
//! Each question has the window to itself, so the focus can't leave it for what is behind.

use coop_protocol::PlayerId;
use godot::builtin::Side;
use godot::classes::control::{FocusMode, LayoutPreset, SizeFlags};
use godot::classes::scroll_container::ScrollMode;
use godot::classes::{
    Button, CenterContainer, CheckBox, ColorRect, Control, DisplayServer, HBoxContainer, Input,
    Label, PanelContainer, ScrollContainer, VBoxContainer,
};
use godot::global::{HorizontalAlignment, MouseButton, VerticalAlignment};
use godot::prelude::*;

use super::coop::hint_line;
use super::frontend::{hbox, vbox, wide_button};
use super::online::HostView;
use super::play_menu::sentence;
use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::online::{DevTools, Line, MAX_SEATS, Removal, Route, Row};
use crate::logic::online_page as words;
use crate::nodes::{audio, hands, notices, prefs, speech, theme, ui};
use crate::tunnel::PeerKey;

/// Width of the window's content.
const WIDTH: f32 = 284.0;
/// Guests in sight at once.
const ROWS: usize = 4;
const ROW_H: f32 = 20.0;
/// Seconds between two looks at how things are.
const LOOK_EVERY: f32 = 0.25;
/// How long a chosen number of friends may still be changed.
const SEATS_SECS: f32 = 1.5;
/// "NAME joined your world" and "NAME dropped in" are not both said within this long.
const SAID_SECS: f32 = 5.0;

/// How things are, as the window shows them.
#[derive(Clone)]
pub(super) struct Shown {
    pub line: Line,
    pub code: Option<String>,
    pub open: bool,
    pub rows: Vec<Row<PeerKey>>,
    pub seats: usize,
    pub code_seats: usize,
    pub kept: bool,
    pub dev: DevTools,
}

impl From<HostView> for Shown {
    fn from(v: HostView) -> Self {
        Self {
            line: v.line,
            code: v.code,
            open: v.open,
            rows: v.rows,
            seats: v.seats,
            code_seats: v.code_seats,
            kept: v.kept,
            dev: v.dev,
        }
    }
}

impl Shown {
    /// Whether the same controls do. (The pings change all the time.)
    fn like(&self, o: &Self) -> bool {
        let row = |a: &Row<PeerKey>, b: &Row<PeerKey>| {
            a.players == b.players && a.tunnel == b.tunnel && a.route == b.route
        };
        self.line == o.line
            && self.code == o.code
            && self.open == o.open
            && (self.seats, self.code_seats) == (o.seats, o.code_seats)
            && (self.kept, self.dev) == (o.kept, o.dev)
            && self.rows.len() == o.rows.len()
            && self.rows.iter().zip(&o.rows).all(|(a, b)| row(a, b))
    }

    fn names(&self) -> Vec<String> {
        self.rows.iter().map(Row::name).collect()
    }
}

#[derive(Clone)]
pub(super) enum Page {
    Main,
    /// Remove whom?
    Remove(Row<PeerKey>),
    /// Another code?
    NewCode,
    Stop,
}

/// What a question led to, with the code there was before it: the note under the buttons goes on
/// when the new one is there.
enum Done {
    Removed(Removal, String, Option<String>),
    /// Whether there is to be one.
    NewCode(bool, Option<String>),
}

pub(super) struct HostWindow {
    root: Gd<Control>,
    page: Page,
    shown: Shown,
    /// The pings of the rows.
    pings: Vec<Gd<Label>>,
    /// The controls by name, and which has the focus: found again when the window is built anew.
    keys: Vec<(String, Gd<Control>)>,
    focus: String,
    /// *Copy code* had it and is gone while a new code is on its way: what stands in for it.
    stand_in: Option<&'static str>,
    /// What the last press did.
    said: String,
    done: Option<Done>,
    /// Friends at most as chosen, and seconds until that counts: not at every press, for each
    /// step up may cost the code.
    seats: Option<(u8, f32)>,
    /// Made-up content of the UI tour.
    made_up: bool,
}

/// What a session knows of the friends in its world.
#[derive(Default)]
pub(super) struct Friends {
    pub window: Option<HostWindow>,
    /// Until the next look at how things are, for that window and the row that leads to it.
    look_t: f32,
    /// Who was said to have joined, and when.
    said: Vec<(PlayerId, f32)>,
    /// The host's silence has been told.
    silent: bool,
}

impl HostWindow {
    pub(super) fn free(mut self) {
        self.root.queue_free();
    }

    /// Under the buttons: what the last press did.
    fn note(&self) -> String {
        let new = |old: &Option<String>| self.shown.code.is_some() && self.shown.code != *old;
        match &self.done {
            Some(Done::Removed(how, name, old)) => how.text(name, new(old)),
            Some(Done::NewCode(done, old)) => words::new_code_note(*done, new(old)).into(),
            None => self.said.clone(),
        }
    }

    fn say(&mut self, text: &str) {
        self.done = None;
        text.clone_into(&mut self.said);
        speech::say_as("status", text, speech::Priority::Normal);
    }
}

impl Game {
    // -- the window ---------------------------------------------------------------------------

    pub(super) fn host_window_open(&mut self, s: &mut Session) {
        let Some(view) = self.online_view() else {
            return;
        };
        godot_print!("[online] window opened");
        self.host_window_show(s, view.into(), Page::Main, false);
        audio::play(ev::INVENTORY_OPEN);
    }

    /// The window at the button about developer tools: they are off, and we have asked for them.
    pub(super) fn host_window_offers_dev(&mut self, s: &mut Session) {
        self.host_window_open(s);
        if let Some(w) = &mut s.coop.friends.window {
            w.focus = "dev".into();
            w.said = "They are off in your world. Here you can switch them on.".into();
            self.host_window_build(s);
        }
    }

    /// The row of the Party window that leads here. `None`: we don't host.
    pub(super) fn host_row(&self) -> Option<String> {
        let v = super::ui_tour::fake(|f| f.host.clone()).or(self.online_view().map(Shown::from))?;
        if let Some(code) = &v.code {
            notices::keep_secret(code);
        }
        let hide = prefs::get().online.hide_code;
        Some(words::party_row(&v.line, v.open, v.code.as_deref(), hide))
    }

    pub(super) fn host_window_show(
        &mut self,
        s: &mut Session,
        shown: Shown,
        page: Page,
        made_up: bool,
    ) {
        self.host_window_close(s);
        let focus = match &page {
            Page::Main if shown.code.is_some() => "copy",
            Page::Main if matches!(shown.line, Line::Failed(_)) => "retry",
            Page::Main => "close",
            _ => "cancel",
        };
        s.coop.friends.window = Some(HostWindow {
            root: Control::new_alloc(),
            page,
            shown,
            pings: Vec::new(),
            keys: Vec::new(),
            focus: focus.into(),
            stand_in: None,
            said: String::new(),
            done: None,
            seats: None,
            made_up,
        });
        self.host_window_build(s);
    }

    /// UI tour: the window as it is after somebody was removed.
    pub(super) fn host_window_tour_removed(&mut self, s: &mut Session, how: Removal, name: &str) {
        if let Some(w) = &mut s.coop.friends.window {
            w.done = Some(Done::Removed(how, name.to_owned(), None));
        }
        self.host_window_build(s);
    }

    /// UI tour: the same after asking for another code. (`old`: the one before.)
    pub(super) fn host_window_tour_code(&mut self, s: &mut Session, done: bool, old: &str) {
        if let Some(w) = &mut s.coop.friends.window {
            w.done = Some(Done::NewCode(done, Some(old.to_owned())));
        }
        self.host_window_build(s);
    }

    pub(super) fn host_window_close(&mut self, s: &mut Session) {
        if let Some(w) = s.coop.friends.window.take() {
            w.free();
        }
    }

    /// Closed by the player: back to the Party window.
    fn host_window_back(&mut self, s: &mut Session) {
        self.host_window_seats(s, f32::INFINITY);
        self.host_window_close(s);
        godot_print!("[online] window closed");
        self.party_window_open(s);
    }

    /// The chosen number of friends counts once nobody has changed it for a moment.
    fn host_window_seats(&mut self, s: &mut Session, dt: f32) {
        let Some(w) = &mut s.coop.friends.window else {
            return;
        };
        let Some((n, t)) = &mut w.seats else { return };
        *t -= dt;
        if *t > 0.0 {
            return;
        }
        let n = *n;
        w.seats = None;
        let new_code = usize::from(n) > w.shown.code_seats && w.shown.code.is_some();
        let set = self.online_set_seats(n, s.my_id.is_some());
        godot_print!("[online] friends at most: {n} (set: {set}, new code: {new_code})");
        if let Some(w) = &mut s.coop.friends.window {
            match (set, new_code) {
                (false, _) => w.say("Not while somebody is in."),
                (true, true) => w.say("The old code lets nobody in any more: there is a new one."),
                (true, false) => {}
            }
        }
        self.host_window_look(s, true);
    }

    /// A press in the window: `f` with the session at hand, then the window as it is now.
    fn host_window_do(&mut self, f: impl FnOnce(&mut Self, &mut Session)) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        f(self, &mut s);
        self.host_window_look(&mut s, true);
        self.session = Some(s);
    }

    fn host_window_page(&mut self, page: Page) {
        self.host_window_do(|_, s| {
            if let Some(w) = &mut s.coop.friends.window {
                w.focus = match (&page, &w.page) {
                    (Page::Main, Page::Stop) => "stop",
                    (Page::Main, Page::NewCode) => "new_code",
                    (Page::Main, _) => "copy",
                    _ => "cancel",
                }
                .into();
                w.page = page;
            }
        });
    }

    /// Shows what has changed; `anew`: whatever has.
    fn host_window_look(&mut self, s: &mut Session, anew: bool) {
        let Some(w) = &mut s.coop.friends.window else {
            return;
        };
        let mut anew = anew;
        if !w.made_up {
            let Some(now) = self.online_view().map(Shown::from) else {
                // (Our server has stopped by itself: the feed says so.)
                return self.host_window_close(s);
            };
            anew |= !now.like(&w.shown);
            w.shown = now;
            // Whoever was to be removed has gone by themselves.
            if let Page::Remove(r) = &w.page
                && !w.shown.rows.iter().any(|x| same_guest(x, r))
            {
                w.page = Page::Main;
                w.focus = "copy".into();
                anew = true;
            }
        }
        if anew {
            speech::rebuilt();
            self.host_window_build(s);
            return;
        }
        for (l, r) in w.pings.iter_mut().zip(&w.shown.rows) {
            l.set_text(&ping_text(r));
        }
    }

    fn host_window_build(&mut self, s: &mut Session) {
        let dev_here = self.dev_wanted();
        let gd = self.to_gd();
        let Some(w) = &mut s.coop.friends.window else {
            return;
        };
        let mut root = Control::new_alloc();
        root.set_name("HostWindow");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(theme::COL_SHADE, 0.35));
        dim.set_size(Vector2::new(640.0, 360.0));
        root.add_child(&dim);
        let mut center = CenterContainer::new_alloc();
        center.set_size(Vector2::new(640.0, 360.0));
        let mut panel = PanelContainer::new_alloc();
        let mut col = vbox(4);
        col.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
        let mut b = Builder {
            gd,
            keys: Vec::new(),
            lines: Vec::new(),
            line: 0,
        };
        let mut pings = Vec::new();
        match &w.page {
            Page::Main => main_page(&mut b, &mut col, w, dev_here, &mut pings),
            Page::Remove(row) => remove_page(&mut b, &mut col, row),
            Page::NewCode => new_code_page(&mut b, &mut col),
            Page::Stop => stop_page(&mut b, &mut col, &w.shown),
        }
        panel.add_child(&col);
        center.add_child(&panel);
        root.add_child(&center);
        w.root.queue_free();
        w.root = root;
        w.pings = pings;
        w.keys = std::mem::take(&mut b.keys);
        let key = |k: &str| {
            let found = w.keys.iter().find(|(n, c)| n == k && focusable(c));
            found.map(|(_, c)| c.clone())
        };
        if w.stand_in.take().is_some_and(|k| w.focus == k) {
            w.focus = "copy".into();
        }
        let at = key(&w.focus).or_else(|| {
            let mut others = ["copy", "close", "cancel"].into_iter();
            let (name, c) = others.find_map(|k| Some((k, key(k)?)))?;
            w.stand_in = (w.focus == "copy").then_some(name);
            Some(c)
        });
        s.coop
            .window_layer_add(&s.coop.friends.window.as_ref().expect("above").root.clone());
        if let Some(w) = &s.coop.friends.window {
            link(&w.keys, &b.lines);
        }
        if let Some(mut c) = at {
            c.call_deferred("grab_focus", &[]);
        }
    }

    /// Keys while the window is open.
    pub(super) fn host_window_keys(&mut self, s: &mut Session) {
        let party = Input::singleton().is_action_just_pressed("party");
        if !hands::back() && !party {
            return;
        }
        let Some(w) = &mut s.coop.friends.window else {
            return;
        };
        if matches!(w.page, Page::Main) {
            return self.host_window_back(s);
        }
        w.focus = match w.page {
            Page::NewCode => "new_code",
            _ => "copy",
        }
        .into();
        w.page = Page::Main;
        self.host_window_build(s);
    }

    pub(super) fn friends_tick(&mut self, s: &mut Session, dt: f32) {
        // The host's computer has fallen silent (the HUD's corner says so as long as it lasts).
        let silence = Self::online_silence(s);
        if silence.is_some() != s.coop.friends.silent {
            s.coop.friends.silent = silence.is_some();
            godot_print!("[online] the host is silent: {}", silence.is_some());
            if let Some(text) = silence {
                s.rpg.hud.warning(&text);
            }
        }
        self.host_window_seats(s, dt);
        s.coop.friends.look_t -= dt;
        // (A window made anew between press and release would lose the click: it waits for that.)
        let clicking = Input::singleton().is_mouse_button_pressed(MouseButton::LEFT);
        if s.coop.friends.look_t <= 0.0 && !clicking {
            s.coop.friends.look_t = LOOK_EVERY;
            self.host_window_look(s, false);
            self.party_window_look(s);
        }
    }

    // -- news of friends ----------------------------------------------------------------------

    /// `id` has come into the world we are in, wherever they are.
    pub(super) fn friend_joined(&mut self, s: &mut Session, id: PlayerId, name: &str) {
        let (true, Some(target)) = (among_friends(s), &s.online.target) else {
            return;
        };
        let Some(text) = words::joined(name, target, &s.online.host) else {
            return;
        };
        // (They are in our zone, and that was said already.)
        if self.host_window_said(s, id) {
            return;
        }
        s.toast(text);
    }

    /// Whether it was just said that `id` is here now; from now on it was.
    pub(super) fn host_window_said(&mut self, s: &mut Session, id: PlayerId) -> bool {
        if !among_friends(s) {
            return false;
        }
        let now = s.time;
        let said = &mut s.coop.friends.said;
        said.retain(|(_, t)| now - *t < SAID_SECS);
        let was = said.iter().any(|(who, _)| *who == id);
        if !was {
            said.push((id, now));
        }
        was
    }

    /// The first time the chest or the market of somebody's world is opened: with whom the things
    /// in it are. (The screen says it once per world.)
    pub(super) fn goods_first_time(s: &Session) -> Option<String> {
        if s.my_id.is_none() || !among_friends(s) {
            return None;
        }
        let state = s.store.info.state;
        let text = words::goods_rest_with(s.online.target.as_ref()?, &s.online.host, state)?;
        let code = s.world_code.clone();
        if prefs::get().online.goods_told.contains(&code) {
            return None;
        }
        prefs::update(|p| p.online.goods_told.push(code));
        Some(text)
    }
}

/// Whether we are in a world hosted from inside a game, ours or a friend's.
fn among_friends(s: &Session) -> bool {
    s.online.hosted()
}

fn focusable(c: &Gd<Control>) -> bool {
    let off = c
        .clone()
        .try_cast::<Button>()
        .is_ok_and(|b| b.is_disabled());
    !off && c.get_focus_mode() != FocusMode::NONE
}

fn same_guest(a: &Row<PeerKey>, b: &Row<PeerKey>) -> bool {
    a.tunnel.is_some() && a.tunnel == b.tunnel
        || a.players
            .iter()
            .any(|(id, _)| b.players.iter().any(|(i, _)| i == id))
}

fn ping_text(r: &Row<PeerKey>) -> String {
    match r.route {
        Some(_) => format!("{} ms", r.ping.as_millis()),
        None => String::new(),
    }
}

struct Builder {
    gd: Gd<Game>,
    keys: Vec<(String, Gd<Control>)>,
    /// The line each of them stands in, from the top.
    lines: Vec<usize>,
    line: usize,
}

/// Up and down go line by line, left and right stay in one: by themselves they would go to
/// whatever is nearest, past the buttons at the right edge.
fn link(keys: &[(String, Gd<Control>)], lines: &[usize]) {
    let all: Vec<(usize, Gd<Control>)> = keys
        .iter()
        .zip(lines)
        .filter(|((_, c), _)| focusable(c))
        .map(|((_, c), l)| (*l, c.clone()))
        .collect();
    for (i, (line, c)) in all.iter().enumerate() {
        let place = all[..i].iter().filter(|(l, _)| l == line).count();
        let in_line = |l: usize, n: usize| {
            let there: Vec<_> = all.iter().filter(|(x, _)| *x == l).collect();
            there.get(n).or(there.last()).map(|(_, c)| c.clone())
        };
        let up = all.iter().rev().map(|(l, _)| *l).find(|l| l < line);
        let down = all.iter().map(|(l, _)| *l).find(|l| l > line);
        let beside = |n: Option<usize>| n.and_then(|n| in_line(*line, n)).filter(|x| x != c);
        for (side, to) in [
            (Side::TOP, up.and_then(|l| in_line(l, place))),
            (Side::BOTTOM, down.and_then(|l| in_line(l, place))),
            (Side::LEFT, beside(place.checked_sub(1))),
            (Side::RIGHT, beside(Some(place + 1))),
        ] {
            let path = to.map_or(".".into(), |t| c.get_path_to(&t));
            c.clone().set_focus_neighbor(side, &path);
        }
    }
}

impl Builder {
    fn next_line(&mut self) {
        self.line += 1;
    }

    /// `c` is known as `key`: the focus finds it again.
    fn keep(&mut self, key: &str, c: Gd<Control>) {
        let k = key.to_owned();
        c.signals()
            .focus_entered()
            .connect_other(&self.gd, move |g: &mut Game| {
                let w = g.session.as_mut().map(|s| &mut s.coop.friends.window);
                if let Some(Some(w)) = w {
                    w.focus.clone_from(&k);
                }
            });
        self.keys.push((key.to_owned(), c));
        self.lines.push(self.line);
    }

    fn button(
        &mut self,
        key: &str,
        text: &str,
        w: f32,
        f: impl FnMut(&mut Game) + 'static,
    ) -> Gd<Button> {
        let b = wide_button(text, w);
        b.signals().pressed().connect_other(&self.gd, f);
        self.keep(key, b.clone().upcast());
        b
    }

    fn check(
        &mut self,
        key: &str,
        text: &str,
        on: bool,
        mut f: impl FnMut(&mut Game, bool) + 'static,
    ) -> Gd<CheckBox> {
        // (Ticked before the signal: only a press is to do something.)
        let c = ui::check(text, on);
        c.signals()
            .toggled()
            .connect_other(&self.gd, move |g: &mut Game, on: bool| f(g, on));
        self.keep(key, c.clone().upcast());
        c
    }
}

fn title(col: &mut Gd<VBoxContainer>, text: &str) {
    let mut l = ui::label(text, theme::FONT);
    l.add_theme_color_override("font_color", theme::COL_ACCENT);
    speech::title(&mut l);
    col.add_child(&l);
}

fn main_page(
    b: &mut Builder,
    col: &mut Gd<VBoxContainer>,
    w: &HostWindow,
    dev_here: bool,
    pings: &mut Vec<Gd<Label>>,
) {
    let v = &w.shown;
    let hide = prefs::get().online.hide_code;
    title(col, "Hosting online");
    if let Some(code) = &v.code {
        notices::keep_secret(code);
        let mut l = ui::label(words::code_shown(code, hide), theme::FONT_TITLE);
        l.set_horizontal_alignment(HorizontalAlignment::CENTER);
        // (Greyed while it lets nobody in; the line under it says so too.)
        let good = v.open && v.line == Line::Online;
        let color = if good { theme::text() } else { theme::dim() };
        l.add_theme_color_override("font_color", color);
        col.add_child(&l);
    }
    let bad = matches!(v.line, Line::Retrying(_) | Line::Failed(_));
    let color = if bad { theme::bad() } else { theme::dim() };
    let mut state = v.line.text(v.open);
    if !v.open && v.line == Line::Online {
        state.push_str(" Whoever loses the connection can't come back in.");
    }
    let mut line = sentence(&state, color, WIDTH);
    line.set_horizontal_alignment(HorizontalAlignment::CENTER);
    col.add_child(&line);
    if let Some(code) = v.code.clone() {
        let mut row = hbox(4);
        let third = (WIDTH - 8.0) / 3.0;
        let mut copy = b.button("copy", "Copy code", third, move |g| {
            DisplayServer::singleton().clipboard_set(&code);
            g.host_window_do(|_, s| {
                if let Some(w) = &mut s.coop.friends.window {
                    w.say("Code copied to the clipboard.");
                }
            });
        });
        if let (Some(code), false) = (&v.code, hide) {
            speech::value(&mut copy, code);
        }
        let text = if hide { "Show code" } else { "Hide code" };
        let show = b.button("hide", text, third, move |g| {
            prefs::update(|p| p.online.hide_code = !hide);
            g.host_window_do(|_, _| {});
        });
        let new = b.button("new_code", "New code", third, |g| {
            g.host_window_page(Page::NewCode);
        });
        row.add_child(&copy);
        row.add_child(&show);
        row.add_child(&new);
        col.add_child(&row);
    }
    b.next_line();
    if matches!(v.line, Line::Failed(_)) {
        let again = b.button("retry", "Try again", WIDTH, |g| {
            g.online_retry();
            g.host_window_do(|_, _| {});
        });
        col.add_child(&again);
    }
    let note = w.note();
    // (Room for what the note says, in the largest text too, and more if much is said above.)
    let in_sight = match (note.is_empty(), bad || !v.open) {
        (true, _) => ROWS,
        (false, false) => ROWS - 1,
        (false, true) => ROWS - 2,
    };
    guests(b, col, v, in_sight, pings);
    b.next_line();
    if !matches!(v.line, Line::Starting | Line::Failed(_)) {
        let closed = b.check("closed", "Close to new guests", !v.open, |g, on| {
            g.online_set_open(!on);
            g.host_window_do(|_, _| {});
        });
        col.add_child(&closed);
    }
    b.next_line();
    if dev_here {
        let now = v.dev;
        let dev = b.button("dev", &words::dev_button(now), WIDTH, move |g| {
            g.online_let_dev(now.next());
            g.host_window_do(|_, _| {});
        });
        col.add_child(&dev);
    }
    b.next_line();
    seats(b, col, v, w.seats.map_or(v.seats, |(n, _)| usize::from(n)));
    b.next_line();
    if !note.is_empty() {
        col.add_child(&sentence(&note, theme::COL_ACCENT, WIDTH));
    }
    let mut foot = hbox(4);
    let half = (WIDTH - 4.0) / 2.0;
    let stop = b.button("stop", "Stop hosting", half, |g| {
        g.host_window_page(Page::Stop);
    });
    let close = b.button("close", "Close", half, |g| {
        if let Some(mut s) = g.session.take() {
            g.host_window_back(&mut s);
            g.session = Some(s);
        }
    });
    foot.add_child(&stop);
    foot.add_child(&close);
    col.add_child(&foot);
    let mut hint = ui::label(&hint_line(&[("back", "back")]), theme::FONT_SMALL);
    hint.add_theme_color_override("font_color", theme::dim());
    col.add_child(&hint);
}

/// Who is in: name, way, ping, *Remove*.
fn guests(
    b: &mut Builder,
    col: &mut Gd<VBoxContainer>,
    v: &Shown,
    in_sight: usize,
    pings: &mut Vec<Gd<Label>>,
) {
    if v.rows.is_empty() {
        col.add_child(&sentence("Nobody else is in yet.", theme::dim(), WIDTH));
        return;
    }
    let mut list = vbox(2);
    list.set_h_size_flags(SizeFlags::EXPAND_FILL);
    for (i, r) in v.rows.iter().enumerate() {
        let mut row: Gd<HBoxContainer> = hbox(4);
        let mut name = ui::label(&r.name(), theme::FONT);
        // (A stranger's text, as long as they like.)
        name.set_clip_text(true);
        name.set_vertical_alignment(VerticalAlignment::CENTER);
        name.set_h_size_flags(SizeFlags::EXPAND_FILL);
        name.set_custom_minimum_size(Vector2::new(0.0, ROW_H - 4.0));
        row.add_child(&name);
        let small = |text: &str, w: f32| {
            let mut l = ui::label(text, theme::FONT_SMALL);
            l.set_custom_minimum_size(Vector2::new(w, 0.0));
            l.set_horizontal_alignment(HorizontalAlignment::RIGHT);
            l.add_theme_color_override("font_color", theme::dim());
            l
        };
        row.add_child(&small(r.route.map_or("leaving", Route::label), 40.0));
        let ping = small(&ping_text(r), 40.0);
        row.add_child(&ping);
        pings.push(ping);
        let who = r.clone();
        b.next_line();
        let mut remove = b.button(&format!("remove:{i}"), "Remove", 56.0, move |g| {
            g.host_window_page(Page::Remove(who.clone()));
        });
        speech::name(&mut remove, &format!("Remove {}", r.name()));
        row.add_child(&remove);
        list.add_child(&row);
    }
    if v.rows.len() <= in_sight {
        return col.add_child(&list);
    }
    let mut scroll = ScrollContainer::new_alloc();
    scroll.set_horizontal_scroll_mode(ScrollMode::DISABLED);
    scroll.set_follow_focus(true);
    scroll.set_custom_minimum_size(Vector2::new(WIDTH, in_sight as f32 * (ROW_H + 2.0)));
    scroll.add_child(&list);
    let count = format!("{} friends are in", v.rows.len());
    let mut l = ui::label(&count, theme::FONT_SMALL);
    l.add_theme_color_override("font_color", theme::COL_ACCENT);
    col.add_child(&l);
    col.add_child(&scroll);
}

/// Friends at most: only while nobody is in. `n`: as chosen, before it counts.
fn seats(b: &mut Builder, col: &mut Gd<VBoxContainer>, v: &Shown, n: usize) {
    let text = format!("Friends at most: {n}");
    if !v.rows.is_empty() {
        let friends = if n == 1 { "friend" } else { "friends" };
        let text = format!("Up to {n} {friends}. You can change this while nobody is in.");
        return col.add_child(&sentence(&text, theme::dim(), WIDTH));
    }
    let mut row = hbox(4);
    let mut l = ui::label(&text, theme::FONT);
    l.set_h_size_flags(SizeFlags::EXPAND_FILL);
    row.add_child(&l);
    for (key, sign, to, name) in [
        ("fewer", "-", n.saturating_sub(1), "Fewer friends"),
        ("more", "+", n + 1, "More friends"),
    ] {
        let mut x = b.button(key, sign, 24.0, move |g| {
            g.host_window_do(|_, s| {
                if let Some(w) = &mut s.coop.friends.window {
                    w.seats = Some((to as u8, SEATS_SECS));
                }
            });
        });
        x.set_disabled(to == 0 || to > usize::from(MAX_SEATS));
        speech::name(&mut x, name);
        speech::value(&mut x, &n.to_string());
        row.add_child(&x);
    }
    col.add_child(&row);
    if v.code.is_some() && v.code_seats < usize::from(MAX_SEATS) {
        let text = format!("More than {} needs a new code.", v.code_seats);
        col.add_child(&sentence(&text, theme::dim(), WIDTH));
    }
}

fn remove_page(b: &mut Builder, col: &mut Gd<VBoxContainer>, row: &Row<PeerKey>) {
    let name = row.name();
    title(col, &format!("Remove {name}?"));
    let text = words::remove_question(&name);
    col.add_child(&sentence(&text, theme::text(), WIDTH));
    speech::say_as("dialog", &text, speech::Priority::Normal);
    let cancel = b.button("cancel", "Cancel", WIDTH, |g| {
        g.host_window_page(Page::Main)
    });
    col.add_child(&cancel);
    for (key, text, new_code) in [
        ("remove_code", "Remove and change the code", true),
        ("remove", "Remove", false),
    ] {
        let row = row.clone();
        b.next_line();
        let x = b.button(key, text, WIDTH, move |g| {
            let old = g.online_view().and_then(|v| v.code);
            let done = g.online_remove(&row, new_code);
            let name = row.name();
            g.host_window_do(|_, s| {
                if let Some(w) = &mut s.coop.friends.window {
                    w.page = Page::Main;
                    w.focus = match done {
                        // (That is what the note asks for.)
                        Some(Removal::CodeStays) => "closed",
                        _ => "copy",
                    }
                    .into();
                    w.done = done.map(|d| Done::Removed(d, name, old));
                    let note = w.note();
                    speech::say_as("status", &note, speech::Priority::Normal);
                }
            });
        });
        col.add_child(&x);
    }
}

fn new_code_page(b: &mut Builder, col: &mut Gd<VBoxContainer>) {
    title(col, "New code?");
    let text = words::NEW_CODE_QUESTION;
    col.add_child(&sentence(text, theme::text(), WIDTH));
    speech::say_as("dialog", text, speech::Priority::Normal);
    let cancel = b.button("cancel", "Cancel", WIDTH, |g| {
        g.host_window_page(Page::Main)
    });
    col.add_child(&cancel);
    b.next_line();
    let new = b.button("new_code_now", "New code", WIDTH, |g| {
        let old = g.online_view().and_then(|v| v.code);
        let done = g.online_new_code().is_ok();
        g.host_window_do(|_, s| {
            if let Some(w) = &mut s.coop.friends.window {
                w.page = Page::Main;
                // (Closing is what the note offers without one.)
                w.focus = if done { "copy" } else { "closed" }.into();
                w.done = Some(Done::NewCode(done, old));
                speech::say_as("status", &w.note(), speech::Priority::Normal);
            }
        });
    });
    col.add_child(&new);
}

fn stop_page(b: &mut Builder, col: &mut Gd<VBoxContainer>, v: &Shown) {
    title(col, "Stop hosting?");
    let text = words::stop_question(&v.names(), v.kept);
    col.add_child(&sentence(&text, theme::text(), WIDTH));
    speech::say_as("dialog", &text, speech::Priority::Normal);
    let cancel = b.button("cancel", "Cancel", WIDTH, |g| {
        g.host_window_page(Page::Main)
    });
    col.add_child(&cancel);
    b.next_line();
    let stop = b.button("stop_now", "Stop hosting", WIDTH, |g| {
        if let Some(s) = &mut g.session
            && let Some(w) = s.coop.friends.window.take()
        {
            w.free();
        }
        g.online_stop();
    });
    col.add_child(&stop);
}
