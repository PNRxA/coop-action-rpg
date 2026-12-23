//! The World page: whether the server keeps this world, who belongs to it and when they were
//! last here (docs/WORLD_STORE.md). Opened from the pause menu and the Party window, online
//! only. What it says is in `logic/world_page.rs`.
//!
//! The list has as many row controls as fit and writes other players into them when it scrolls
//! (a page lists up to 512 of those a world knows): arrow keys / D-pad by row, left / right and
//! Page keys by page, the wheel and the scroll bar.
//!
//! Test hooks: `--world-page[=SECS]` opens it that long after joining (then logs `[world] ...`
//! whenever it says something else), `--world-page-shots=DIR` captures it then;
//! `--world-page=sample` shows the UI tour's made-up page instead, also solo.

use coop_protocol::{
    Appearance, ClientMsg, KnownPlayer, PartyMember, PlayerId, PublicId, StoreState,
};
use godot::builtin::Side;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CenterContainer, ColorRect, Control, HBoxContainer, Input, Label, PanelContainer, Time,
    VBoxContainer, VScrollBar,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::coop::hint_line;
use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::world_page::{self as page, Row, View};
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::{audio, speech, theme, ui};

/// Width of the window's content.
const WIDTH: f32 = 400.0;
const ROW_H: f32 = 26.0;
/// Widths of a row's second line and of when somebody was here.
const DETAIL_W: f32 = 238.0;
const SEEN_W: f32 = 104.0;
/// Rows on screen at once; one less with the button to lock the world over them.
const ROWS: usize = 7;
const BAR_W: f32 = 8.0;
/// Where a row's text begins beside its portrait, and the name over the second line.
const TEXT_X: f32 = 32.0;
const NAME_Y: f32 = 2.0;
/// Seconds between two questions to the server while the page is open.
const ASK_EVERY: f32 = 10.0;
/// Seconds between two looks at who is here (the party) and the clock.
const LOOK_EVERY: f32 = 0.5;
/// A direction held this long repeats, then this often.
const REPEAT_AFTER: f32 = 0.35;
const REPEAT_EVERY: f32 = 0.06;

/// One row's controls.
struct Slot {
    root: Gd<Control>,
    rig: Gd<AppearanceRig>,
    look: Option<Appearance>,
    name_box: Gd<Control>,
    name: Gd<Label>,
    detail: Gd<Label>,
    seen: Gd<Label>,
}

pub(super) struct WorldWindow {
    root: Gd<Control>,
    title: Gd<Label>,
    about: Gd<Label>,
    notes: Gd<Label>,
    count: Gd<Label>,
    /// "Set the password you typed", in a row of its own ([`View::can_lock`]).
    lock: Gd<Button>,
    /// It had the focus at the last look: the key that led here or away scrolls nothing.
    on_lock: bool,
    close: Gd<Button>,
    list: Gd<Control>,
    slots: Vec<Slot>,
    bar: Gd<VScrollBar>,
    hint: Gd<Label>,
    view: View,
    /// First row shown.
    top: usize,
    /// Opened from the Party window: closing goes back there.
    from_party: bool,
    /// Made-up content of the UI tour: nothing is asked.
    made_up: bool,
    ask_t: f32,
    /// Who was here at the last look: when that changes, the server is asked right away.
    here: Vec<PlayerId>,
    look_t: f32,
    /// Rows to scroll while a direction is held, and seconds to the next time.
    held: Option<(i32, f32)>,
}

impl WorldWindow {
    pub(super) fn free(mut self) {
        self.root.queue_free();
    }
}

fn label(size: i32, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.add_theme_font_size_override("font_size", size);
    l.add_theme_color_override("font_color", color);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

/// A label of a row in a box of its own: names are a stranger's text, and letters our font
/// hasn't come from the system's, larger; whatever they are, they stay in the box.
fn cell(size: i32, at: Vector2, w: f32) -> (Gd<Control>, Gd<Label>) {
    let area = Vector2::new(w, size as f32 + 3.0);
    let mut l = label(size, theme::COL_TEXT);
    l.set_clip_text(true);
    l.set_size(area);
    let mut clip = Control::new_alloc();
    clip.set_position(at);
    clip.set_size(area);
    clip.set_clip_contents(true);
    clip.set_mouse_filter(MouseFilter::IGNORE);
    clip.add_child(&l);
    (clip, l)
}

fn slot(i: usize) -> Slot {
    let mut root = Control::new_alloc();
    root.set_position(Vector2::new(0.0, i as f32 * ROW_H));
    root.set_size(Vector2::new(WIDTH - BAR_W - 14.0, ROW_H));
    root.set_mouse_filter(MouseFilter::IGNORE);
    root.set_clip_contents(true);
    let mut clip = Control::new_alloc();
    clip.set_size(Vector2::new(26.0, 25.0));
    clip.set_clip_contents(true);
    clip.set_mouse_filter(MouseFilter::IGNORE);
    let mut rig = AppearanceRig::new_alloc();
    rig.set_position(Vector2::new(13.0, 39.0));
    clip.add_child(&rig);
    root.add_child(&clip);
    let (name_box, name) = cell(theme::FONT, Vector2::new(TEXT_X, NAME_Y), 226.0);
    let (detail_box, mut detail) = cell(theme::FONT_SMALL, Vector2::new(TEXT_X, 14.0), DETAIL_W);
    detail.add_theme_color_override("font_color", theme::COL_DIM);
    let (seen_box, mut seen) = cell(theme::FONT_SMALL, Vector2::new(272.0, 8.0), SEEN_W);
    seen.set_horizontal_alignment(HorizontalAlignment::RIGHT);
    for b in [&name_box, &detail_box, &seen_box] {
        root.add_child(b);
    }
    // A thin line between the rows.
    if i > 0 {
        let mut line = ColorRect::new_alloc();
        line.set_color(theme::alpha(theme::COL_IRON_DARK, 0.6));
        line.set_position(Vector2::new(2.0, 0.0));
        line.set_size(Vector2::new(WIDTH - BAR_W - 18.0, 1.0));
        line.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&line);
    }
    Slot {
        root,
        rig,
        look: None,
        name_box,
        name,
        detail,
        seen,
    }
}

/// Seconds our local time is east of UTC.
fn time_zone() -> i64 {
    Time::singleton()
        .get_time_zone_from_system()
        .get("bias")
        .and_then(|b| b.try_to::<i64>().ok())
        .unwrap_or(0)
        * 60
}

fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

fn arg(name: &str) -> Option<String> {
    godot::classes::Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .find_map(|a| {
            let a = a.to_string();
            let rest = a.strip_prefix(name)?;
            (rest.is_empty() || rest.starts_with('='))
                .then(|| rest.trim_start_matches('=').to_owned())
        })
}

/// `--world-page`: seconds left until the page opens by itself, and to its picture.
#[derive(Default)]
pub(super) struct WorldTest {
    open_in: Option<f32>,
    sample: bool,
    shot_in: Option<f32>,
}

impl WorldTest {
    pub(super) fn from_args() -> Self {
        Self {
            open_in: arg("--world-page").map(|v| v.parse().unwrap_or(1.0)),
            sample: arg("--world-page").as_deref() == Some("sample"),
            shot_in: None,
        }
    }
}

impl Game {
    /// Whether this session has a server to ask (or the UI tour shows it as if).
    pub(super) fn world_page_offered(s: &Session) -> bool {
        s.net.is_some() || super::ui_tour::fake(|f| f.online)
    }

    /// Opens the page and asks the server who belongs to the world.
    pub(super) fn world_page_open(&mut self, s: &mut Session, from_party: bool) {
        let view = self.world_view(s);
        self.world_window(s, view, from_party, false);
        s.send(ClientMsg::AskWorld);
        godot_print!("[world] page opened");
        world_log(s);
    }

    fn world_view(&self, s: &Session) -> View {
        let mut view = page::view(&page::Known {
            code: &s.world_code,
            info: s.store.info,
            page: s.store.page.as_ref(),
            party: s.zone.party.values().collect(),
            me: s.store.who,
            my_id: s.my_id,
            my_name: &self.character.name,
            typed_password: page::password_of(&s.world_typed)
                .is_some_and(|p| p.len() <= page::MAX_PASSWORD),
            now: super::econ::server_now(),
            tz: time_zone(),
        });
        let name = s.online.world_name(&s.world_code);
        if name != s.world_code {
            // (A hosted world: nobody needs to know its code.)
            view.title = name;
        }
        if crate::logic::dusk::now() > 0 {
            let dark = crate::logic::dusk::step(crate::logic::dusk::now()).name;
            let gap = if view.notes.is_empty() { "" } else { "  -  " };
            view.notes.push_str(&format!("{gap}Dark: {dark}"));
        }
        if s.online.hosted() {
            view.about = page::about_hosted(view.state);
        }
        view
    }

    fn world_window(&mut self, s: &mut Session, view: View, from_party: bool, made_up: bool) {
        self.world_page_close(s);
        let gd = self.to_gd();
        let mut root = Control::new_alloc();
        root.set_name("WorldPage");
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
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 4);
        col.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));

        let title = label(theme::FONT, theme::COL_ACCENT);
        col.add_child(&title);
        let mut about = label(theme::FONT_SMALL, theme::COL_TEXT);
        about.remove_theme_font_size_override("font_size");
        theme::body_text(&mut about);
        about.set_autowrap_mode(AutowrapMode::WORD_SMART);
        about.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
        col.add_child(&about);
        let notes = label(theme::FONT_SMALL, theme::COL_DIM);
        col.add_child(&notes);
        let mut lock: Gd<Button> = ui::button(page::LOCK);
        lock.set_h_size_flags(SizeFlags::SHRINK_BEGIN);
        lock.set_visible(false);
        lock.signals().pressed().connect_other(&gd, |g: &mut Self| {
            if let Some(mut s) = g.session.take() {
                g.world_page_lock(&mut s);
                g.session = Some(s);
            }
        });
        col.add_child(&lock);
        let count = label(theme::FONT_SMALL, theme::COL_ACCENT);
        col.add_child(&count);

        let mut inset = PanelContainer::new_alloc();
        inset.set_theme_type_variation("InsetPanel");
        let mut list = Control::new_alloc();
        list.set_mouse_filter(MouseFilter::IGNORE);
        let slots: Vec<Slot> = (0..ROWS).map(slot).collect();
        for x in &slots {
            list.add_child(&x.root);
        }
        let mut bar = VScrollBar::new_alloc();
        bar.set_focus_mode(FocusMode::NONE);
        bar.set_step(1.0);
        bar.signals()
            .value_changed()
            .connect_other(&gd, |g: &mut Self, v: f64| {
                if let Some(w) = g.session.as_mut().and_then(|s| s.coop.world.as_mut()) {
                    w.scroll_to(v.max(0.0) as usize);
                    godot_print!("[world] scroll bar: from row {}", w.top + 1);
                }
            });
        list.add_child(&bar);
        inset.add_child(&list);
        col.add_child(&inset);

        let mut foot = HBoxContainer::new_alloc();
        let mut hint = label(theme::FONT_SMALL, theme::COL_DIM);
        hint.set_h_size_flags(SizeFlags::EXPAND_FILL);
        foot.add_child(&hint);
        let mut close: Gd<Button> = ui::button("Close");
        close.set_custom_minimum_size(Vector2::new(60.0, 18.0));
        close
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                if let Some(mut s) = g.session.take() {
                    g.world_page_back(&mut s);
                    g.session = Some(s);
                }
            });
        foot.add_child(&close);
        col.add_child(&foot);
        panel.add_child(&col);
        center.add_child(&panel);
        root.add_child(&center);
        s.coop.window_layer_add(&root);
        // Up and down lead between the two buttons; the list has no focus of its own.
        for (b, side, to) in [
            (&mut lock.clone(), Side::BOTTOM, &close),
            (&mut close.clone(), Side::TOP, &lock),
        ] {
            for own in [Side::LEFT, Side::RIGHT, Side::TOP, Side::BOTTOM] {
                b.set_focus_neighbor(own, ".");
            }
            b.set_focus_neighbor(side, &to.get_path());
        }
        close.call_deferred("grab_focus", &[]);
        let _ = crate::nodes::prefs::take_wheel();
        let mut w = WorldWindow {
            root,
            title,
            about,
            notes,
            count,
            lock,
            on_lock: false,
            close,
            list,
            slots,
            bar,
            hint,
            view: View::default(),
            top: 0,
            from_party,
            made_up,
            ask_t: ASK_EVERY,
            here: s.zone.party.keys().copied().collect(),
            look_t: LOOK_EVERY,
            held: None,
        };
        w.show(view);
        s.coop.world = Some(w);
        audio::play(ev::INVENTORY_OPEN);
    }

    pub(super) fn world_page_close(&mut self, s: &mut Session) {
        if let Some(w) = s.coop.world.take() {
            w.free();
        }
    }

    /// Closed by the player: back to the Party window if it came from there.
    fn world_page_back(&mut self, s: &mut Session) {
        let Some(w) = s.coop.world.take() else {
            return;
        };
        let from_party = w.from_party;
        w.free();
        godot_print!("[world] page closed");
        if from_party {
            self.party_window_open(s);
        } else {
            audio::play(ev::INVENTORY_CLOSE);
        }
    }

    /// The founder gives the world the password they typed on joining. The server answers with a
    /// new page.
    fn world_page_lock(&mut self, s: &mut Session) {
        let Some(w) = &mut s.coop.world else { return };
        let typed = page::password_of(&s.world_typed);
        if let (false, true, Some(p)) = (w.made_up, w.view.can_lock, typed) {
            // (Never the password itself.)
            godot_print!("[world] asked to set the password");
            let password = coop_protocol::WorldPassword(p.to_owned());
            s.send(ClientMsg::LockWorld { password });
        }
    }

    /// Something the page shows may have changed (an answer from the server, who is here).
    pub(super) fn world_page_refresh(&mut self, s: &mut Session) {
        if s.coop.world.as_ref().is_none_or(|w| w.made_up) {
            return;
        }
        if s.net.is_none() {
            // Playing on alone: there is no server world any more.
            self.world_page_close(s);
            return;
        }
        let view = self.world_view(s);
        if let Some(w) = &mut s.coop.world
            && w.view != view
        {
            w.show(view);
            world_log(s);
        }
    }

    pub(super) fn world_page_tick(&mut self, s: &mut Session, dt: f32) {
        self.world_page_test(s, dt);
        let Some(w) = &mut s.coop.world else { return };
        for x in &mut w.slots {
            x.face(dt);
        }
        w.look_t -= dt;
        w.ask_t -= dt;
        let (ask, look) = (w.ask_t <= 0.0, w.look_t <= 0.0);
        if ask {
            w.ask_t = ASK_EVERY;
        }
        if look {
            w.look_t = LOOK_EVERY;
            if !s.zone.party.keys().eq(w.here.iter()) {
                w.here = s.zone.party.keys().copied().collect();
                w.ask_t = w.ask_t.min(LOOK_EVERY);
            }
        }
        let made_up = w.made_up;
        if ask && !made_up {
            s.send(ClientMsg::AskWorld);
        }
        if look {
            self.world_page_refresh(s);
        }
    }

    /// Keys while the page is open.
    pub(super) fn world_page_keys(&mut self, s: &mut Session, dt: f32) {
        let Some(w) = &mut s.coop.world else { return };
        if ["menu", "ui_cancel", "dash", "party"].into_iter().any(just) {
            self.world_page_back(s);
            return;
        }
        let page = w.fit() as i32;
        let i = Input::singleton();
        let held = [
            ("ui_up", -1),
            ("ui_down", 1),
            ("ui_left", -page),
            ("ui_right", page),
            ("ui_page_up", -page),
            ("ui_page_down", page),
            ("ui_home", i32::MIN),
            ("ui_end", i32::MAX),
        ]
        .into_iter()
        .find(|(a, _)| i.is_action_pressed(*a))
        .map(|(_, by)| by);
        let mut by = crate::nodes::prefs::take_wheel();
        let on_lock = w.lock.has_focus();
        if std::mem::replace(&mut w.on_lock, on_lock) || on_lock {
            // Up and down are the way to the button and back.
            w.held = held.map(|d| (d, REPEAT_AFTER));
        }
        match (held, &mut w.held) {
            (None, h) => *h = None,
            (Some(d), Some((was, t))) if d == *was => {
                *t -= dt;
                if *t <= 0.0 {
                    *t = REPEAT_EVERY;
                    by = by.saturating_add(d);
                }
            }
            (Some(d), h) => {
                *h = Some((d, REPEAT_AFTER));
                by = by.saturating_add(d);
            }
        }
        if by != 0 {
            let was = w.top;
            w.scroll_to((w.top as i32).saturating_add(by).max(0) as usize);
            if w.top != was {
                audio::play(ev::UI_MOVE);
                w.link();
                if speech::on() {
                    speech::choice(&w.rows_said());
                }
                godot_print!("[world] from row {} of {}", w.top + 1, w.view.rows.len());
            }
        }
    }

    fn world_page_test(&mut self, s: &mut Session, dt: f32) {
        let up = |t: &mut Option<f32>| -> bool {
            let due = t.as_mut().is_some_and(|t| {
                *t -= dt;
                *t <= 0.0
            });
            if due {
                *t = None;
            }
            due
        };
        if s.coop.world_test.sample {
            if up(&mut s.coop.world_test.open_in) {
                self.world_page_tour(s, StoreState::Kept, false, false);
                godot_print!("[world] sample opened");
            }
        } else if s.my_id.is_some()
            && !s.zone.awaiting_welcome
            && up(&mut s.coop.world_test.open_in)
        {
            self.world_page_open(s, false);
            // (The answer and the portraits take a moment.)
            s.coop.world_test.shot_in = Some(2.0);
        }
        if up(&mut s.coop.world_test.shot_in)
            && let Some(dir) = arg("--world-page-shots")
        {
            self.combat_screenshot(&dir, "world_page");
        }
    }

    /// The page with made-up content, for the UI tour: many players with the longest names there
    /// can be, or few in a world that isn't kept.
    /// `open`: our own world, without the password we typed.
    pub(super) fn world_page_tour(
        &mut self,
        s: &mut Session,
        state: StoreState,
        last: bool,
        open: bool,
    ) {
        const NAMES: [&str; 6] = [
            "Bramblewick",
            "WWWWWWWWWWWWWWWWWWWWWWWW",
            "Tamsin-the-Bold-of-Hollo",
            "Odessa",
            "Jérôme (二)",
            "Pip",
        ];
        let kept = matches!(state, StoreState::Kept | StoreState::Trouble);
        let now = super::econ::server_now();
        let title = "W".repeat(28);
        let players: Vec<KnownPlayer> = (1..=if kept { 60u64 } else { 0 })
            .map(|i| KnownPlayer {
                who: PublicId(i),
                name: NAMES[(i - 1) as usize % NAMES.len()].into(),
                last_seen: now.saturating_sub(i * i * 21_600),
                level: (i * 7 % 100) as u16,
                title: match i % 3 {
                    0 => String::new(),
                    1 => "Lampwright".into(),
                    _ => title.clone(),
                },
                look: Some(super::cosmetics_test::random_look(i % 9)),
                ..Default::default()
            })
            .collect();
        let party: Vec<PartyMember> = (1..=3u32)
            .map(|i| PartyMember {
                id: PlayerId(i),
                name: NAMES[i as usize - 1].into(),
                zone: "hub".into(),
                who: PublicId(u64::from(i)),
            })
            .collect();
        let info = coop_protocol::StoreInfo {
            state,
            since: 1_772_496_000,
            ..Default::default()
        };
        let known = coop_protocol::WorldPage {
            store: info,
            players,
            locked: kept && !open,
            founder: open,
        };
        let mut view = page::view(&page::Known {
            code: "sunken-lantern-of-the-hollow-042",
            info,
            page: Some(&known),
            party: party.iter().collect(),
            me: PublicId(1),
            my_id: Some(PlayerId(1)),
            my_name: "Bramblewick",
            typed_password: true,
            now,
            tz: 0,
        });
        if super::ui_tour::fake(|f| f.hosted) {
            view.title = "Tamsin-the-Bold-of-Hollo's world".into();
            view.about = page::about_hosted(view.state);
        }
        self.world_window(s, view, false, true);
        if last && let Some(w) = &mut s.coop.world {
            w.scroll_to(usize::MAX);
        }
    }
}

fn world_log(s: &Session) {
    let Some(w) = &s.coop.world else { return };
    let v = &w.view;
    godot_print!("[world] {:?}: {} | {}", v.state, v.count, v.notes);
    if v.can_lock {
        godot_print!("[world] offered: {}", page::LOCK);
    }
    for r in v.rows.iter().take(8) {
        godot_print!("[world] row '{}': {} | {}", r.name, r.seen, r.detail);
    }
}

impl WorldWindow {
    /// Rows that fit.
    fn fit(&self) -> usize {
        ROWS - usize::from(self.view.can_lock)
    }

    /// Up from Close leads to the button to lock the world, if it is there and the list isn't to
    /// be scrolled up first.
    fn link(&mut self) {
        let to = if self.view.can_lock && self.top == 0 {
            self.lock.get_path()
        } else {
            ".".into()
        };
        self.close.set_focus_neighbor(Side::TOP, &to);
    }

    /// Shows `view`, at the same place of the list if it still has one.
    fn show(&mut self, view: View) {
        let news = self.view.title != view.title
            || self.view.about != view.about
            || self.view.notes != view.notes
            || self.view.can_lock != view.can_lock;
        if self.view.can_lock && !view.can_lock && self.lock.has_focus() {
            self.close.grab_focus();
        }
        self.lock.set_visible(view.can_lock);
        self.title.set_text(&view.title);
        self.about.set_text(view.about);
        let col = match view.state {
            StoreState::Kept | StoreState::Off => theme::text(),
            _ => theme::bad(),
        };
        self.about.add_theme_color_override("font_color", col);
        self.notes.set_text(&view.notes);
        self.notes.set_visible(!view.notes.is_empty());
        self.count.set_text(&view.count);
        self.view = view;
        let n = self.view.rows.len();
        let fit = self.fit();
        let shown = n.clamp(1, fit);
        self.list
            .set_custom_minimum_size(Vector2::new(WIDTH - 10.0, shown as f32 * ROW_H));
        let more = n > fit;
        self.bar.set_visible(more);
        if more {
            self.bar
                .set_position(Vector2::new(WIDTH - 10.0 - BAR_W, 0.0));
            self.bar.set_size(Vector2::new(BAR_W, fit as f32 * ROW_H));
            self.bar.set_max(n as f64);
            self.bar.set_page(fit as f64);
        }
        self.hint.set_text(&if more {
            hint_line(&[
                ("updown", "scroll"),
                ("leftright", "page"),
                ("back", "close"),
            ])
        } else {
            hint_line(&[("back", "close")])
        });
        self.scroll_to(self.top);
        self.link();
        if news {
            let v = &self.view;
            let button = if v.can_lock {
                "Up from Close: Set the password you typed"
            } else {
                ""
            };
            let all = [&v.title, v.about, &v.notes, button, &v.count];
            let all: Vec<&str> = all.into_iter().filter(|t| !t.is_empty()).collect();
            speech::say_as(
                "world",
                &format!("{}. {}", all.join(". "), self.rows_said()),
                speech::Priority::Normal,
            );
        }
    }

    /// The rows in view for the voice (the list has no cursor).
    fn rows_said(&self) -> String {
        (self.view.rows.iter().skip(self.top).take(self.fit()))
            .map(|r| format!("{}, {}, {}", r.name, r.detail, r.seen))
            .collect::<Vec<_>>()
            .join(". ")
    }

    fn scroll_to(&mut self, top: usize) {
        self.top = top.min(self.view.rows.len().saturating_sub(self.fit()));
        // (Without its signal: the game is busy when this comes from its own tick.)
        self.bar.set_value_no_signal(self.top as f64);
        // (Where nothing is kept, nobody has a portrait: no empty column then.)
        let looks = self.view.rows.iter().any(|r| r.look.is_some());
        let fit = self.fit();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let row = self.view.rows.get(self.top + i).filter(|_| i < fit);
            slot.show(row, looks);
        }
    }
}

impl Slot {
    /// Looks are composed in the background: until one is ready the frame stays empty, not with
    /// the face of whoever was in this row before.
    fn face(&mut self, dt: f32) {
        self.rig.bind_mut().advance(dt);
        let ready = self.look.is_some() && !self.rig.bind().look_pending();
        self.rig.set_visible(ready);
    }

    fn show(&mut self, row: Option<&Row>, looks: bool) {
        self.root.set_visible(row.is_some());
        let Some(r) = row else { return };
        self.name.set_text(&r.name);
        self.detail.set_text(&r.detail);
        self.seen.set_text(&r.seen);
        for (l, room) in [(&mut self.detail, DETAIL_W), (&mut self.seen, SEEN_W)] {
            theme::fit_width(l, theme::FONT_SMALL, room);
        }
        let x = if looks { TEXT_X } else { 4.0 };
        // (Alone, the name stands in the middle of its row.)
        // Letters from another font make a taller line: higher up, it clears the second one.
        let y = if r.detail.is_empty() {
            7.0
        } else if r.name.is_ascii() {
            NAME_Y
        } else {
            NAME_Y - 2.0
        };
        self.name_box.set_position(Vector2::new(x, y));
        let col = if r.here { theme::good() } else { theme::dim() };
        self.seen.add_theme_color_override("font_color", col);
        if self.look != r.look {
            self.look.clone_from(&r.look);
            if let Some(look) = &r.look {
                let mut look = look.clone();
                look.sanitize();
                self.rig.bind_mut().set_appearance_async(&look);
            }
        }
        self.face(0.0);
    }
}
