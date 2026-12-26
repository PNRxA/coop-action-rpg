//! The page of photo mode (`photo.rs`): a list of rows at the right edge, a strip with the keys and the
//! last photo's fate at the bottom, and the picture itself, which can be dragged. The list has a
//! cursor of its own and never takes the engine's focus, so that no key of the camera moves it.

use std::cell::Cell;
use std::rc::Rc;

use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, HFlowContainer, Input, InputEvent,
    InputEventMouseButton, InputEventMouseMotion, Label, PanelContainer, ScrollContainer,
    VBoxContainer,
};
use godot::global::{HorizontalAlignment, MouseButton};
use godot::prelude::*;

use super::Game;
use crate::logic::bindings::{Bind, Device};
use crate::logic::math::V2;
use crate::logic::photo::Row;
use crate::logic::photo::keys::Keys;
use crate::nodes::{display, glyphs, notices, prefs, theme};

/// Over everything else of the game, under the on-screen keyboard.
const LAYER: i32 = 55;
/// Room to the edge of the view.
const EDGE: f32 = 4.0;
/// How long the keys stay on the screen without the page, and what became of a photo.
const HINT_SECS: f32 = 4.0;
const NOTE_SECS: f32 = 12.0;
/// A press that moved less than this is a click (px).
const CLICK: f32 = 3.0;
/// The widest values there are.
const WIDEST: [&str; 5] = [
    "Lantern corners",
    "Punched ticket",
    "Drifting spores",
    "Still and clear",
    "Strong draught",
];

/// What the mouse did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Click {
    /// On the name of a row.
    Row(Row),
    /// On an arrow beside its value.
    Step(Row, i32),
    /// On the value.
    Value(Row),
    Drag(V2),
    /// 1: closer.
    Wheel(i32),
    /// On the picture, without dragging it.
    Picture,
    /// The right button.
    Page,
}

struct Line {
    row: Row,
    name: Gd<Button>,
    value: Option<Gd<Button>>,
}

/// What the page was built for.
#[derive(PartialEq, Clone)]
struct Made {
    rows: Vec<Row>,
    device: Device,
    epoch: u32,
    up: bool,
    scale: f32,
}

pub(super) struct Page {
    layer: Gd<CanvasLayer>,
    blink: Gd<ColorRect>,
    panel: Gd<PanelContainer>,
    head: Gd<Control>,
    /// "The world keeps running!"
    warning: Gd<Label>,
    scroll: Gd<ScrollContainer>,
    list: Gd<VBoxContainer>,
    strip: Gd<PanelContainer>,
    note: Gd<Label>,
    hints: Gd<HFlowContainer>,
    lines: Vec<Line>,
    made: Option<Made>,
    chosen: Option<Row>,
    said: String,
    /// Seconds left of the keys and of the note.
    hint_t: f32,
    note_t: f32,
    clicks: Vec<Click>,
    game: Gd<Game>,
}

fn small(b: &mut Gd<Button>) {
    b.set_focus_mode(FocusMode::NONE);
    b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
}

/// Keys that belong together on one cap: `WASD`, `arrows`, a stick.
fn together(dirs: &[Vec<Bind>; 4]) -> Option<Gd<Control>> {
    use crate::logic::bindings::{keys, pad};
    let first: Vec<Bind> = [2, 0, 3, 1]
        .into_iter()
        .filter_map(|i| dirs[i].first().copied())
        .collect();
    if first.len() < 4 {
        return None;
    }
    Some(match first[0] {
        b @ Bind::Axis { .. } => glyphs::glyph(b),
        Bind::Button { index: pad::DUP } => glyphs::keycap("D-pad"),
        Bind::Key { code: keys::UP } => glyphs::keycap("Arrows"),
        _ => {
            let names: Vec<String> = first.into_iter().map(Bind::label).collect();
            let short = names.iter().all(|n| n.len() == 1);
            glyphs::keycap(&names.join(if short { "" } else { " " }))
        }
    })
}

impl Page {
    pub(super) const LAYER_NAME: &str = "PhotoPage";

    pub(super) fn new(parent: &mut Gd<Node>, game: &Gd<Game>, online: bool) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name(Self::LAYER_NAME);
        layer.set_layer(LAYER);
        let full = Vector2::new(640.0, 360.0);
        // --- The picture, for the mouse ---
        let mut catcher = Control::new_alloc();
        catcher.set_name("Picture");
        catcher.set_anchors_preset(LayoutPreset::TOP_LEFT);
        catcher.set_size(full);
        catcher.set_mouse_filter(MouseFilter::STOP);
        let moved = Rc::new(Cell::new(None::<f32>));
        catcher.signals().gui_input().connect_other(
            game,
            move |g: &mut Game, ev: Gd<InputEvent>| {
                if let Some(c) = mouse(&ev, &moved) {
                    g.photo_clicked(c);
                }
            },
        );
        layer.add_child(&catcher);
        let mut blink = ColorRect::new_alloc();
        blink.set_name("Shutter");
        blink.set_size(full);
        blink.set_mouse_filter(MouseFilter::IGNORE);
        blink.set_visible(false);
        layer.add_child(&blink);
        // --- The list ---
        let mut panel = PanelContainer::new_alloc();
        panel.set_name("PhotoList");
        theme::apply(&mut panel);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        let mut head = VBoxContainer::new_alloc();
        head.add_theme_constant_override("separation", 0);
        let mut title = Label::new_alloc();
        title.set_text("Photo mode");
        title.set_theme_type_variation("HeaderLabel");
        title.set_horizontal_alignment(HorizontalAlignment::CENTER);
        head.add_child(&title);
        let mut warning = Label::new_alloc();
        warning.set_text("The world keeps running!");
        warning.set_theme_type_variation("DimLabel");
        warning.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        warning.add_theme_color_override("font_color", theme::bad());
        warning.set_horizontal_alignment(HorizontalAlignment::CENTER);
        warning.set_visible(online);
        head.add_child(&warning);
        col.add_child(&head);
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        scroll.set_focus_mode(FocusMode::NONE);
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", 0);
        list.set_h_size_flags(SizeFlags::EXPAND_FILL);
        scroll.add_child(&list);
        col.add_child(&scroll);
        panel.add_child(&col);
        layer.add_child(&panel);
        // --- The strip ---
        let mut strip = PanelContainer::new_alloc();
        strip.set_name("PhotoKeys");
        theme::apply(&mut strip);
        strip.set_theme_type_variation("HudPanel");
        strip.set_mouse_filter(MouseFilter::IGNORE);
        let mut rows = VBoxContainer::new_alloc();
        rows.add_theme_constant_override("separation", 2);
        rows.set_mouse_filter(MouseFilter::IGNORE);
        let mut note = Label::new_alloc();
        theme::body_text(&mut note);
        note.set_autowrap_mode(AutowrapMode::WORD_SMART);
        note.set_mouse_filter(MouseFilter::IGNORE);
        note.set_visible(false);
        rows.add_child(&note);
        let mut hints = HFlowContainer::new_alloc();
        hints.add_theme_constant_override("h_separation", 8);
        hints.add_theme_constant_override("v_separation", 1);
        hints.set_mouse_filter(MouseFilter::IGNORE);
        rows.add_child(&hints);
        strip.add_child(&rows);
        layer.add_child(&strip);
        parent.add_child(&layer);
        Self {
            layer,
            blink,
            panel,
            head: head.upcast(),
            warning,
            scroll,
            list,
            strip,
            note,
            hints,
            lines: Vec::new(),
            made: None,
            chosen: None,
            said: String::new(),
            hint_t: HINT_SECS,
            note_t: 0.0,
            clicks: Vec::new(),
            game: game.clone(),
        }
    }

    pub(super) fn clicked(&mut self, c: Click) {
        self.clicks.push(c);
    }

    pub(super) fn take_clicks(&mut self) -> Vec<Click> {
        std::mem::take(&mut self.clicks)
    }

    /// UI tour: as in a shared world.
    pub(super) fn warn(&mut self) {
        self.warning.set_visible(true);
    }

    pub(super) fn free(&mut self) {
        if !self.layer.is_instance_valid() {
            return;
        }
        // (Out of the tree at once: its name is free for the next one.)
        if let Some(mut p) = self.layer.get_parent() {
            p.remove_child(&self.layer);
        }
        self.layer.queue_free();
    }

    fn build_rows(&mut self, rows: &[Row]) {
        for l in self.lines.drain(..) {
            if let Some(mut p) = l.name.get_parent() {
                p.queue_free();
            }
        }
        for mut c in self.list.get_children().iter_shared() {
            self.list.remove_child(&c);
            c.queue_free();
        }
        let wide = WIDEST
            .iter()
            .map(|t| theme::small_text_width(t))
            .fold(0.0, f32::max)
            .ceil();
        for &row in rows {
            let mut h = HBoxContainer::new_alloc();
            h.add_theme_constant_override("separation", 0);
            h.set_mouse_filter(MouseFilter::IGNORE);
            let button = |text: &str, c: Click| {
                let mut b = Button::new_alloc();
                b.set_text(text);
                small(&mut b);
                theme::set_row(&mut b, false);
                b.signals()
                    .pressed()
                    .connect_other(&self.game, move |g: &mut Game| g.photo_clicked(c));
                b
            };
            let mut name = button(row.label(), Click::Row(row));
            name.set_text_alignment(HorizontalAlignment::LEFT);
            name.set_h_size_flags(SizeFlags::EXPAND_FILL);
            h.add_child(&name);
            let mut value = None;
            if !row.is_button() {
                let less = button("<", Click::Step(row, -1));
                let mut v = button("", Click::Value(row));
                v.set_text_alignment(HorizontalAlignment::CENTER);
                v.set_custom_minimum_size(Vector2::new(wide + 12.0, 0.0));
                let more = button(">", Click::Step(row, 1));
                for b in [&less, &v, &more] {
                    h.add_child(b);
                }
                value = Some(v);
            }
            self.list.add_child(&h);
            self.lines.push(Line { row, name, value });
        }
        self.chosen = None;
    }

    fn build_hints(&mut self, keys: &Keys, up: bool, dev: Device) {
        for mut c in self.hints.get_children().iter_shared() {
            self.hints.remove_child(&c);
            c.queue_free();
        }
        let mut all: Vec<(Vec<Gd<Control>>, &str)> = Vec::new();
        let one = |b: Option<Bind>| b.map(glyphs::glyph).into_iter().collect::<Vec<_>>();
        if up {
            all.push((together(&keys.rows).into_iter().collect(), "choose"));
        }
        let moves = if keys.shared() {
            &keys.rows
        } else {
            &keys.camera
        };
        if !(up && keys.shared()) {
            all.push((together(moves).into_iter().collect(), "camera"));
        }
        let zoom = [&keys.zoom_out, &keys.zoom_in];
        let zoom = zoom.into_iter().filter_map(|l| l.first().copied());
        all.push((zoom.map(glyphs::glyph).collect(), "zoom"));
        all.push((one(keys.shoot), "photo"));
        let page = match (up, keys.shared()) {
            (true, true) => "hide the page, move the camera",
            (true, false) => "hide the page",
            _ => "show the page",
        };
        all.push((one(keys.page), page));
        all.push((one(keys.home), "back to me"));
        all.push((one(keys.leave.first().copied()), "leave"));
        let mut add = |caps: Vec<Gd<Control>>, text: &str| {
            let mut h = HBoxContainer::new_alloc();
            h.add_theme_constant_override("separation", 3);
            h.set_mouse_filter(MouseFilter::IGNORE);
            for mut c in caps {
                c.set_v_size_flags(SizeFlags::SHRINK_CENTER);
                c.set_mouse_filter(MouseFilter::IGNORE);
                h.add_child(&c);
            }
            let mut l = Label::new_alloc();
            l.set_text(text);
            l.set_theme_type_variation("DimLabel");
            l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            l.add_theme_color_override("font_color", theme::text());
            h.add_child(&l);
            self.hints.add_child(&h);
        };
        for (caps, text) in all {
            if !caps.is_empty() {
                add(caps, text);
            }
        }
        if dev == Device::Keyboard {
            add(Vec::new(), "Mouse: drag, wheel, right click");
        }
    }

    /// Everything as it is now. `lines`: the rows and their values.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        lines: &[(Row, String)],
        row: Row,
        up: bool,
        note: &str,
        blink: f32,
        keys: &Keys,
        dt: f32,
    ) {
        self.blink.set_visible(blink > 0.0);
        self.blink
            .set_color(Color::from_rgba(1.0, 0.98, 0.92, blink));
        let made = Made {
            rows: lines.iter().map(|l| l.0).collect(),
            device: prefs::prompt_device(),
            epoch: prefs::epoch(),
            up,
            scale: display::ui_scale(),
        };
        let fresh = self.made.as_ref() != Some(&made);
        if fresh {
            if self.made.as_ref().map(|m| (&m.rows, m.epoch)) != Some((&made.rows, made.epoch)) {
                self.build_rows(&made.rows);
            }
            self.build_hints(keys, up, made.device);
            self.hint_t = notices::secs(HINT_SECS);
            self.made = Some(made);
        }
        for (l, (_, v)) in self.lines.iter_mut().zip(lines) {
            if let Some(b) = &mut l.value
                && b.get_text() != v.as_str()
            {
                b.set_text(v);
            }
        }
        if self.chosen != Some(row) {
            self.chosen = Some(row);
            for l in &mut self.lines {
                theme::set_row(&mut l.name, l.row == row);
            }
        }
        if self.said != note {
            self.said = note.to_owned();
            self.note.set_text(note);
            self.note_t = notices::secs(NOTE_SECS);
        }
        self.note_t = (self.note_t - dt).max(0.0);
        self.hint_t = (self.hint_t - dt).max(0.0);
        self.note
            .set_visible(!self.said.is_empty() && self.note_t > 0.0);
        // Without the page the keys go after a while: the whole picture is to be seen.
        self.hints.set_visible(up || self.hint_t > 0.0);
        self.panel.set_visible(up);
        self.strip
            .set_visible(self.note.is_visible() || self.hints.is_visible());
        self.place(up);
        if up && let Some(l) = self.lines.iter().find(|l| l.row == row) {
            let c = l.name.clone();
            self.scroll.ensure_control_visible(&c);
        }
    }

    /// The list at the right edge, as high as the view lets it be at the UI scale; the strip in the
    /// room beside it.
    fn place(&mut self, up: bool) {
        let k = display::ui_scale().max(1.0);
        let (vw, vh) = (640.0 / k, 360.0 / k);
        let edge = EDGE / k;
        let mut list_w = 0.0;
        if up {
            let want = self.list.get_combined_minimum_size();
            let own =
                self.panel.get_combined_minimum_size().y - self.scroll.get_custom_minimum_size().y;
            let own = own.max(self.head.get_combined_minimum_size().y);
            let room = (vh - 2.0 * edge - own).floor();
            let h = want.y.min(room);
            // (Room for the scroll bar when there is one.)
            let bar = if h < want.y { 10.0 } else { 0.0 };
            self.scroll
                .set_custom_minimum_size(Vector2::new(want.x + bar, h));
            self.panel.reset_size();
            let size = self.panel.get_size();
            list_w = size.x;
            self.panel
                .set_position(Vector2::new(640.0 - EDGE - size.x, EDGE));
        }
        // (In the middle a pixel to either side is for the rounding.)
        let room = (vw - 2.0 * edge - if up { list_w + edge } else { 2.0 }).floor();
        // (As wide as its words, at most as wide as there is room.)
        let mut words: f32 = 0.0;
        if self.hints.is_visible() {
            let all = self.hints.get_children();
            let all = all
                .iter_shared()
                .filter_map(|c| c.try_cast::<Control>().ok());
            words = all.map(|c| c.get_combined_minimum_size().x + 8.0).sum();
        }
        if self.note.is_visible() {
            words = words.max(theme::text_width(&self.note, &self.said));
        }
        let pad = self.strip.get_theme_stylebox("panel");
        let pad = pad.map_or(8.0, |s| s.get_minimum_size().x);
        let wide = Vector2::new((words + 2.0).min(room - pad).floor(), 0.0);
        // (Either can be there without the other.)
        self.hints.set_custom_minimum_size(wide);
        self.note.set_custom_minimum_size(wide);
        self.strip.reset_size();
        let size = self.strip.get_size();
        // (Alone it is wide, and grows from the middle.)
        let x = if up {
            EDGE
        } else {
            ((640.0 - size.x) / 2.0).round()
        };
        self.strip
            .set_position(Vector2::new(x, 360.0 - EDGE - size.y));
    }
}

/// An event over the picture. `moved`: how far it was dragged since the button went down.
fn mouse(ev: &Gd<InputEvent>, moved: &Cell<Option<f32>>) -> Option<Click> {
    if let Ok(b) = ev.clone().try_cast::<InputEventMouseButton>() {
        return match (b.get_button_index(), b.is_pressed()) {
            (MouseButton::LEFT, true) => {
                moved.set(Some(0.0));
                None
            }
            (MouseButton::LEFT, false) => {
                let far = moved.take()?;
                (far < CLICK).then_some(Click::Picture)
            }
            (MouseButton::RIGHT, true) => Some(Click::Page),
            (MouseButton::WHEEL_UP, true) => Some(Click::Wheel(1)),
            (MouseButton::WHEEL_DOWN, true) => Some(Click::Wheel(-1)),
            _ => None,
        };
    }
    let m = ev.clone().try_cast::<InputEventMouseMotion>().ok()?;
    let far = moved.get()?;
    if !Input::singleton().is_mouse_button_pressed(MouseButton::LEFT) {
        moved.set(None);
        return None;
    }
    let by = m.get_relative();
    moved.set(Some(far + by.length()));
    Some(Click::Drag(V2::new(by.x, by.y)))
}
