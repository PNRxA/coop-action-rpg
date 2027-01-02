//! The dev menu (F1, [`menu`]), the console (~, [`console`]) and the HUD's DEV marker.
//!
//! Both are views only: rows and typed lines go to `Game::dev_submit`. While one is open the
//! game gets no input (`nodes/dev_input.rs`), and the text field always has the keyboard focus:
//! the rows, tabs and options are moved about in by what [`Nav`] says, not by Godot's focus.

mod console;
mod menu;

use std::cell::RefCell;
use std::rc::Rc;

use godot::builtin::Side;
use godot::classes::control::{FocusMode, MouseFilter};
use godot::classes::{Button, CanvasLayer, ColorRect, Control, Label, LineEdit, PanelContainer};
use godot::prelude::*;

use super::Origin;
use crate::logic::audio::ev;
use crate::logic::dev::Cheats;
use crate::logic::dev::browse::Browser;
use crate::nodes::dev_input::{DevInput, Nav, Tool};
use crate::nodes::game::Game;
use crate::nodes::{audio, prefs, theme};

/// Above every window, below the F3 overlay (128). (From 100 on a layer keeps its size at any
/// UI scale: both tools fill the view already.)
const LAYER: i32 = 110;
/// The marker is part of the HUD.
const MARKER_LAYER: i32 = 8;
const VIEW: Vector2 = Vector2::new(640.0, 360.0);
/// Widest the pieces above the quick bar get (the marker, the debug view's panel): a
/// quarter of the view, so the middle stays free.
pub(super) const SIDE_W: f32 = VIEW.x / 4.0;
/// Room under them, and beside them to the edge of the view.
pub(super) const SIDE_EDGE: f32 = VIEW.x - theme::SP_M as f32;

/// What was clicked in the open tool (handled in the next tick, so no signal ever finds the
/// game borrowed).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Click {
    /// A row of the list / an option of the console, by its place on screen.
    Row(usize),
    Hover(usize),
    Adjust(usize, i32),
    Tab(usize),
    /// The scroll bar was dragged to this row.
    Scroll(i32),
    Tool(Tool),
    Copy,
    Close,
}

type Clicks = Rc<RefCell<Vec<Click>>>;

enum View {
    Menu(menu::MenuView),
    Console(console::ConsoleView),
}

#[derive(Default)]
pub(in crate::nodes::game) struct DevUi {
    input: Option<Gd<DevInput>>,
    layer: Option<Gd<CanvasLayer>>,
    view: Option<View>,
    clicks: Clicks,
    /// Who had the keyboard focus before.
    focus_before: Option<Gd<Control>>,
    /// The menu's tab, searches, focus and picked values.
    browser: Browser,
    /// A line typed into the console and not run yet.
    draft: String,
    marker: Option<(Gd<CanvasLayer>, Gd<Label>)>,
    /// The cheats the marker shows.
    marked: Cheats,
}

fn sentence_case(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// `text` cut to `width` pixels in the font of `l`, with `...` where it was cut.
fn fit(l: &Gd<Label>, text: &str, width: f32) -> String {
    let ty = l.get_theme_type_variation().to_string();
    let Some(font) = l.get_theme_font_ex("font").theme_type(ty.as_str()).done() else {
        return text.to_owned();
    };
    let size = l
        .get_theme_font_size_ex("font_size")
        .theme_type(ty.as_str())
        .done();
    let w = |s: &str| font.get_string_size_ex(s).font_size(size).done().x;
    if w(text) <= width {
        return text.to_owned();
    }
    let mut n = text.chars().count();
    while n > 0 {
        n -= 1;
        let cut: String = text.chars().take(n).collect::<String>().trim_end().into();
        let cut = cut + "...";
        if w(&cut) <= width {
            return cut;
        }
    }
    String::new()
}

// The sizes the tools are laid out by come from the theme, whatever its frames and fonts are.
// Only once a control is in the tree does it know them.

fn text_w(l: &Gd<Label>, text: &str) -> f32 {
    let size = l.get_theme_font_size("font_size");
    l.get_theme_font("font")
        .map_or(0.0, |f| f.get_string_size_ex(text).font_size(size).done().x)
}

/// Height of a line of `l`.
fn line_h(l: &Gd<Label>) -> f32 {
    let size = l.get_theme_font_size("font_size");
    l.get_theme_font("font")
        .map_or(0.0, |f| f.get_height_ex().font_size(size).done())
}

/// What the frame of a list row takes at its (left, top, right, bottom), chosen or not.
fn row_frame() -> [f32; 4] {
    let t = theme::ui_theme();
    let mut m = [0.0f32; 4];
    for ty in ["RowButton", "RowButtonSelected"] {
        if let Some(s) = t.get_stylebox("normal", ty) {
            for (v, side) in m
                .iter_mut()
                .zip([Side::LEFT, Side::TOP, Side::RIGHT, Side::BOTTOM])
            {
                *v = v.max(s.get_margin(side));
            }
        }
    }
    m
}

/// The size inside a panel of `outer` size.
fn inside(panel: &Gd<PanelContainer>, outer: Vector2) -> Vector2 {
    let frame = panel
        .get_theme_stylebox("panel")
        .map_or(Vector2::ZERO, |s| s.get_minimum_size());
    outer - frame
}

fn px(space: i32) -> f32 {
    space as f32
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_mouse_filter(MouseFilter::IGNORE);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

/// A button for the pointer only (the keyboard focus stays in the text field).
fn button(text: &str, clicks: &Clicks, click: Click) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    b.add_theme_font_size_override("font_size", theme::FONT);
    b.set_focus_mode(FocusMode::NONE);
    let q = clicks.clone();
    b.signals()
        .pressed()
        .connect(move || q.borrow_mut().push(click));
    b
}

/// A full-view root that stops the pointer, with a dimmed view behind the tool.
fn root(name: &str, dim: f32) -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_name(name);
    root.set_size(VIEW);
    root.set_mouse_filter(MouseFilter::STOP);
    theme::apply(&mut root);
    let mut shade = ColorRect::new_alloc();
    shade.set_color(theme::COL_SHADE.with_alpha(dim));
    shade.set_size(VIEW);
    shade.set_mouse_filter(MouseFilter::IGNORE);
    root.add_child(&shade);
    root
}

impl DevUi {
    fn root(&self) -> Option<Gd<Control>> {
        Some(match self.view.as_ref()? {
            View::Menu(m) => m.root.clone(),
            View::Console(c) => c.root.clone(),
        })
    }

    fn edit(&self) -> Option<Gd<LineEdit>> {
        Some(match self.view.as_ref()? {
            View::Menu(m) => m.search.clone(),
            View::Console(c) => c.edit.clone(),
        })
    }

    fn open(&self) -> Option<Tool> {
        Some(match self.view.as_ref()? {
            View::Menu(_) => Tool::Menu,
            View::Console(_) => Tool::Console,
        })
    }
}

impl Game {
    pub(super) fn dev_ui_install(&mut self) {
        if self.dev.forced_off {
            return;
        }
        let mut input = DevInput::new_alloc();
        input.set_name("DevInput");
        self.base_mut().add_child(&input);
        self.dev.ui.input = Some(input);
    }

    /// The developer menu or console is up.
    pub(in crate::nodes::game) fn dev_ui_open(&self) -> bool {
        self.dev.ui.open().is_some()
    }

    pub(super) fn dev_menu_open(&self) -> bool {
        self.dev.ui.open() == Some(Tool::Menu)
    }

    pub(super) fn dev_ui_tick(&mut self, dt: f32) {
        self.dev_marker();
        let Some(mut input) = self.dev.ui.input.clone() else {
            return;
        };
        let events = {
            let mut i = input.bind_mut();
            i.binds = !self.dev.store.binds.is_empty();
            i.drain()
        };
        for nav in events {
            self.dev_nav(nav);
        }
        if self.dev.ui.view.is_none() {
            return;
        }
        let clicks = std::mem::take(&mut *self.dev.ui.clicks.borrow_mut());
        for c in clicks {
            self.dev_click(c);
        }
        self.dev_keep_focus();
        match &self.dev.ui.view {
            Some(View::Menu(_)) => self.dev_menu_tick(dt),
            Some(View::Console(_)) => self.dev_console_tick(),
            None => {}
        }
    }

    fn dev_nav(&mut self, nav: Nav) {
        match nav {
            Nav::Bound(key) => {
                if let Some(line) = self.dev.store.binds.get(&key).cloned() {
                    self.dev_submit(&line, Origin::Bind);
                }
            }
            Nav::Toggle(t) if self.dev.ui.open() == Some(t) => self.dev_close(),
            Nav::Toggle(t) => self.dev_open(t),
            Nav::Other => match self.dev.ui.open() {
                Some(Tool::Menu) => self.dev_open(Tool::Console),
                Some(Tool::Console) => self.dev_open(Tool::Menu),
                None => {}
            },
            nav => match &self.dev.ui.view {
                Some(View::Menu(_)) => self.dev_menu_nav(nav),
                Some(View::Console(_)) => self.dev_console_nav(nav),
                None => {}
            },
        }
    }

    fn dev_click(&mut self, c: Click) {
        match (c, &self.dev.ui.view) {
            (Click::Close, _) => self.dev_close(),
            (Click::Tool(t), _) => {
                audio::play(ev::UI_CONFIRM);
                self.dev_open(t);
            }
            (c, Some(View::Menu(_))) => self.dev_menu_click(c),
            (c, Some(View::Console(_))) => self.dev_console_click(c),
            (_, None) => {}
        }
    }

    /// Somebody asks for the tools in a world that has them off: whose world it is gets the switch, a guest
    /// is told.
    fn dev_refused(&mut self) {
        let (ours, why) = (self.dev_ours_to_let(), self.dev_why_off());
        let Some(mut s) = self.session.take() else {
            return;
        };
        godot_print!("[dev] refused: {why}");
        if ours && !self.menu_is_open() && !self.pause_is_open() {
            self.host_window_offers_dev(&mut s);
        } else {
            s.toast(sentence_case(why));
        }
        self.session = Some(s);
    }

    /// Opens a tool (closing the other one).
    pub(in crate::nodes::game) fn dev_open(&mut self, tool: Tool) {
        let Some(mut input) = self.dev.ui.input.clone() else {
            return;
        };
        if !self.dev_enabled() {
            input.bind_mut().closed();
            if self.dev_wanted() {
                self.dev_refused();
            }
            return;
        }
        if self.dev.ui.view.is_none() {
            self.dev.ui.focus_before = self.dev_focus_owner();
            audio::play(ev::INVENTORY_OPEN);
        }
        self.dev_free_view();
        let view = match tool {
            Tool::Menu => View::Menu(self.dev_menu_build()),
            Tool::Console => View::Console(self.dev_console_build()),
        };
        self.dev.ui.view = Some(view);
        if self.dev.ui.layer.is_none() {
            let mut l = CanvasLayer::new_alloc();
            l.set_name("DevTools");
            l.set_layer(LAYER);
            self.base_mut().add_child(&l);
            self.dev.ui.layer = Some(l);
        }
        let root = self.dev.ui.root();
        if let (Some(l), Some(r)) = (&mut self.dev.ui.layer, root) {
            l.add_child(&r);
        }
        if let Some(e) = self.dev.ui.edit() {
            input.bind_mut().opened(tool, e);
        }
        self.dev_keep_focus();
        match tool {
            Tool::Menu => self.dev_menu_opened(),
            Tool::Console => self.dev_console_tick(),
        }
        godot_print!(
            "[ui] {} opened",
            match tool {
                Tool::Menu => "dev menu",
                Tool::Console => "console",
            }
        );
    }

    pub(in crate::nodes::game) fn dev_close(&mut self) {
        let Some(tool) = self.dev.ui.open() else {
            return;
        };
        self.dev_free_view();
        if let Some(i) = &mut self.dev.ui.input {
            i.bind_mut().closed();
        }
        // The screen under the tools goes on where it was.
        if let Some(mut c) = self.dev.ui.focus_before.take()
            && c.is_instance_valid()
            && c.is_inside_tree()
            && c.is_visible_in_tree()
        {
            // (Deferred: the screens' focus handlers borrow the game.)
            c.call_deferred("grab_focus", &[]);
        }
        audio::play(ev::INVENTORY_CLOSE);
        godot_print!(
            "[ui] {} closed",
            match tool {
                Tool::Menu => "dev menu",
                Tool::Console => "console",
            }
        );
    }

    fn dev_free_view(&mut self) {
        if let Some(View::Console(c)) = &self.dev.ui.view {
            self.dev.ui.draft = c.edit.get_text().to_string();
        }
        if let Some(mut r) = self.dev.ui.root() {
            r.set_visible(false);
            r.queue_free();
        }
        self.dev.ui.view = None;
        self.dev.ui.clicks.borrow_mut().clear();
    }

    fn dev_focus_owner(&self) -> Option<Gd<Control>> {
        self.base().get_viewport()?.gui_get_focus_owner()
    }

    /// The text field has the focus while a tool is open, whatever screens a command opened
    /// under it asked for (they get it when the tool closes).
    fn dev_keep_focus(&mut self) {
        let Some(mut e) = self.dev.ui.edit() else {
            return;
        };
        if !e.has_focus() {
            if let Some(c) = self.dev_focus_owner() {
                self.dev.ui.focus_before = Some(c);
            }
            e.grab_focus();
        }
        if !e.is_editing() {
            e.edit();
        }
    }

    /// The HUD's DEV marker (every frame: does nothing until a cheat changes).
    fn dev_marker(&mut self) {
        if self.dev.ui.marked == self.dev.cheats {
            return;
        }
        let bottom = self.dev_side_bottom();
        let ui = &mut self.dev.ui;
        ui.marked = self.dev.cheats.clone();
        let text = ui.marked.marker();
        if ui.marker.is_none() {
            let mut l = label("", "FeedLabel");
            l.set_name("DevMarker");
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
            l.add_theme_color_override("font_color", theme::COL_HINT);
            theme::apply(&mut l);
            let mut layer = CanvasLayer::new_alloc();
            layer.set_name("DevMarkerLayer");
            layer.set_layer(MARKER_LAYER);
            layer.add_child(&l);
            self.base_mut().add_child(&layer);
            self.dev.ui.marker = Some((layer, l));
        }
        let Some((layer, l)) = &mut self.dev.ui.marker else {
            return;
        };
        layer.set_visible(text.is_some());
        let Some(text) = text else {
            return;
        };
        // Over the quick bar, growing up from it.
        // (Lines broken here: a wrapping label learns its height a frame late.)
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(", ") {
            match lines.last_mut() {
                Some(l0) if fit(l, &format!("{l0}, {word},"), SIDE_W).ends_with(',') => {
                    l0.push_str(", ");
                    l0.push_str(word);
                }
                Some(l0) => {
                    l0.push(',');
                    lines.push(word.to_owned());
                }
                None => lines.push(word.to_owned()),
            }
        }
        l.set_text(&lines.join("\n"));
        l.set_size(Vector2::ZERO);
        let size = l.get_combined_minimum_size();
        l.set_position(Vector2::new(SIDE_EDGE, bottom) - size);
    }

    /// Top edge of the marker while it shows (the debug view's panel goes above it).
    pub(super) fn dev_marker_top(&self) -> Option<f32> {
        let (layer, l) = self.dev.ui.marker.as_ref()?;
        layer.is_visible().then(|| l.get_position().y)
    }

    /// Where the pieces above the quick bar end.
    fn dev_side_bottom(&self) -> f32 {
        let top = self
            .session
            .as_ref()
            .map_or(VIEW.y, |s| s.rpg.hud.quickbar_top());
        top - theme::SCREEN_MARGIN
    }

    /// Input scripts (`state`): where the player is, how often they swung and what is open, to
    /// check what an input did or didn't do.
    pub(crate) fn input_state_line(&self) -> String {
        let (pos, swings, facing) = self.session.as_ref().map_or_else(
            || ("-".to_owned(), 0, 0),
            |s| {
                let p = s.player.bind();
                let f = p.feet();
                (format!("{:.0},{:.0}", f.x, f.y), p.swings(), p.facing())
            },
        );
        let screen = if self.pause_is_open() {
            "pause"
        } else if self.menu_is_open() {
            "menu"
        } else if self.session.as_ref().is_some_and(|s| {
            s.zone.overlay_open()
                || s.quests.dialogue_open()
                || s.social.captures_input()
                || s.coop.captures_input()
                || s.lodging.captures_input()
        }) {
            "overlay"
        } else {
            "none"
        };
        let tool = match self.dev.ui.open() {
            None => "none",
            Some(Tool::Menu) => "menu",
            Some(Tool::Console) => "console",
        };
        let music = self
            .session
            .as_ref()
            .map_or(String::new(), Self::music_line);
        format!(
            "pos={pos} facing={facing} swings={swings} screen={screen} tool={tool} blank={} music: {music} photo: {} {}",
            prefs::input_blanked(),
            self.photo_input_state(),
            self.in_view_line()
        )
    }

    /// The player's HP, whether they stand, and the living foes in the picture (`!`: one winds up), for a
    /// script outside that steers by what can be seen.
    fn in_view_line(&self) -> String {
        let Some(s) = self.session.as_ref() else {
            return String::new();
        };
        let p = s.player.bind();
        let xf = crate::nodes::display::world_viewport().map(|v| v.get_canvas_transform());
        let view = Rect2::new(Vector2::ZERO, Vector2::new(VIEW.x, VIEW.y));
        let mut foes = Vec::new();
        for e in s.enemies.values() {
            let e = e.bind();
            let at = e.feet();
            let seen = xf.is_some_and(|t| view.contains_point(t * Vector2::new(at.x, at.y)));
            if e.alive() && seen {
                let sign = if e.winding_up() { "!" } else { "" };
                let (kind, hp) = (e.kind_key(), e.bar_hp());
                foes.push(format!("{kind}:{:.0},{:.0}:{hp}{sign}", at.x, at.y));
            }
        }
        // (Spikes stay where they are: the picture shows them.)
        let mut moves = Vec::new();
        if let Some(props) = s.zone.props.as_ref() {
            props.debug_boxes(crate::nodes::game::econ::cycle_clock(), |r, what, live| {
                let (at, end) = (r.pos, r.pos + r.size);
                let seen = xf.is_some_and(|t| {
                    let (a, b) = (t * Vector2::new(at.x, at.y), t * Vector2::new(end.x, end.y));
                    view.intersects(Rect2::from_position_end(a, b))
                });
                if seen && what != "spikes" {
                    let on = if live { "on" } else { "off" };
                    let size = (r.size.x, r.size.y);
                    moves.push(format!(
                        "{what}:{:.0},{:.0}:{:.0},{:.0}:{on}",
                        at.x, at.y, size.0, size.1
                    ));
                }
            });
        }
        let stands = p.on_floor();
        let now = crate::nodes::notices::clock();
        format!(
            "t={now:.2} hp={}/{} stands={stands} foes=[{}] moves=[{}]",
            p.hp,
            p.max_hp,
            foes.join(" "),
            moves.join(" ")
        )
    }

    // -- UI tour ------------------------------------------------------------------------------

    pub(in crate::nodes::game) fn dev_tour_menu(&mut self, tab: usize, search: &str) {
        if !self.dev_menu_open() {
            self.dev_open(Tool::Menu);
        }
        self.dev_menu_goto(tab, search);
    }

    /// The console with `run` run and `typed` in the field.
    pub(in crate::nodes::game) fn dev_tour_console(&mut self, run: &str, typed: &str) {
        self.dev_open(Tool::Console);
        self.dev_submit(run, Origin::Console);
        self.dev_console_type(typed);
    }

    /// Every cheat on / off again, for the marker at its longest.
    pub(in crate::nodes::game) fn dev_tour_marker(&mut self, on: bool) {
        self.dev.cheats = if on {
            Cheats {
                god: true,
                infinite: true,
                one_hit: true,
                no_cooldown: true,
                noclip: false,
                speed: 1.5,
                freeze_ai: true,
                time: 0.5,
                paused: false,
                net: crate::logic::dev::netsim::Conditions::new(150, 30, 5),
            }
        } else {
            Cheats::default()
        };
    }
}
