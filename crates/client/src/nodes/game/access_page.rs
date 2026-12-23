//! Settings -> Access and the first-launch "Accessibility" step, both drawn from
//! `logic::access` ([`OPTIONS`], [`PRESETS`], [`Group`]): an option added there is here too.
//!
//! The page: sections on the left (the focused one is open), one row for each option with
//! `<` value `>`, a preview beside them where one helps, and under them a box that says what the
//! focused or hovered row does and what its default is. Everything but the section names is body
//! text, so it grows with the text size.

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    AtlasTexture, Button, ColorRect, Control, Font, HBoxContainer, Label, Node2D, PanelContainer,
    ScrollContainer, ShaderMaterial, Sprite2D, Texture2D, TextureRect, VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::Game;
use super::frontend::FrontScreen;
use super::settings::{SettingsTab, hbox, label};
use crate::logic::access::{self, Group, Opt, PRESETS, Preset};
use crate::logic::audio::ev;
use crate::logic::bindings::{Bindings, Device, Layout};
use crate::logic::prefs::Settings;
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::sheet_sprite::{ENEMIES_MANIFEST, PROPS_MANIFEST, SheetSprite};
use crate::nodes::{audio, glyphs, prefs, theme, ui};

/// The voice until `nodes/speech.rs` is there (STUB, replace with `crate::nodes::speech`).
mod speech {
    pub fn available() -> bool {
        false
    }
    pub fn say(text: &str) {
        godot::global::godot_print!("[access] no voice yet: {text}");
    }
}

/// Inside of the settings window, and what the sections and the preview take of it.
const PAGE_W: f32 = 580.0;
/// The section names grow with the text; this is the least they take.
const SECTIONS_W: f32 = 100.0;
const PREVIEW_W: f32 = 144.0;
/// Widest a row gets.
const ROWS_MOST: f32 = 360.0;
/// Room for the scrollbar beside the rows.
const BAR_W: f32 = 10.0;
const RESET: &str = "Reset page";
const RESET_SURE: &str = "Really reset?";
/// Seconds a short message stays at 100 % (the "Messages stay" preview).
const MESSAGE_SECS: f64 = 3.0;
const SAMPLE: &str = "The lantern is lit. Rest a while.";

/// What the page remembers between rebuilds.
#[derive(Default)]
pub(super) struct AccessState {
    pub section: Group,
    /// RESET was pressed once.
    pub confirm: bool,
    /// The page was opened from the first-launch step: Back goes there.
    pub from_step: bool,
    /// The title's "Accessibility" opened the settings: Back puts the focus there.
    pub from_title: bool,
    /// The player's own bindings before a layout replaced them (keyboard, gamepad).
    pub own_binds: [Option<Bindings>; 2],
}

/// What a section is about: shown while its name has the focus.
fn about(g: Group) -> &'static str {
    match g {
        Group::Presets => {
            "Each of these turns on a few options together. Change them one by one in the other sections."
        }
        Group::Seeing => "Contrast, sizes, colours and outlines.",
        Group::Hearing => "Words and signs for what you would otherwise only hear.",
        Group::Reading => "Letters, how long messages stay, and a voice that reads them.",
        Group::Hands => "Fewer buttons to hold and to press again and again.",
        Group::Assist => {
            "Lighter blows and more time. Rewards stay the same, and nobody else is told."
        }
        Group::Motion => "Shaking, flashing and other movement of the picture.",
    }
}

fn section_key(g: Group) -> String {
    format!("sec:{g:?}")
}

fn preset_key(p: &Preset) -> String {
    format!("preset:{}", p.id)
}

/// Font and size of body text now (`BodyLabel`).
fn body_font() -> Option<(Gd<Font>, i32)> {
    let t = theme::ui_theme();
    let f = t.get_font("font", "BodyLabel")?;
    let size = t.get_font_size("font_size", "BodyLabel");
    Some((f, if size > 0 { size } else { theme::FONT }))
}

fn body_width(text: &str) -> f32 {
    body_font().map_or(text.len() as f32 * 6.0, |(f, s)| {
        f.get_string_size_ex(text).font_size(s).done().x
    })
}

/// Height of `text` wrapped at `w`.
fn body_height(text: &str, w: f32) -> f32 {
    body_font().map_or(24.0, |(f, s)| {
        f.get_multiline_string_size_ex(text)
            .width(w)
            .font_size(s)
            .done()
            .y
    })
}

fn body(text: &str, w: f32) -> Gd<Label> {
    let mut l = label(text, "");
    theme::body_text(&mut l);
    l.set_autowrap_mode(AutowrapMode::WORD_SMART);
    l.set_custom_minimum_size(Vector2::new(w, 0.0));
    l
}

/// A button in body text. The font comes with a small theme of its own, not as an override: what
/// adapts overrides to the typeface in use would change it a second time.
fn body_button(text: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    ui::add_sounds(&b);
    if let Some((f, s)) = body_font() {
        let mut t = godot::classes::Theme::new_gd();
        t.set_font("font", "Button", &f);
        t.set_font_size("font_size", "Button", s);
        b.set_theme(&t);
    }
    b
}

/// The widest value of an option.
fn widest(o: &Opt, now: &Settings) -> f32 {
    let mut s = now.clone();
    let first = (o.value)(&s);
    let mut w = body_width(&first);
    for _ in 0..16 {
        (o.step)(&mut s, 1);
        let v = (o.value)(&s);
        if v == first {
            break;
        }
        w = w.max(body_width(&v));
    }
    w
}

/// One row of the page: its key, words and value.
struct Row {
    key: String,
    label: &'static str,
    help: String,
    value: String,
}

/// The box that explains the focused or hovered row.
#[derive(Clone)]
struct HelpBox {
    text: Gd<Label>,
    default: Gd<Label>,
}

impl HelpBox {
    /// Shows `help` and `default` while `c` has the focus or the mouse is over it.
    fn explains(&self, c: &Gd<Control>, help: &str, default: &str) {
        let (h, t, d) = (self.clone(), help.to_owned(), default.to_owned());
        let show = move || h.clone().show(&t, &d);
        c.signals().focus_entered().connect(show.clone());
        c.signals().mouse_entered().connect(show);
    }

    fn show(&mut self, help: &str, default: &str) {
        if self.text.is_instance_valid() && self.default.is_instance_valid() {
            self.text.set_text(help);
            self.default.set_text(default);
        }
    }
}

impl Game {
    pub(super) fn settings_access(&mut self, page: &mut Gd<VBoxContainer>) {
        let now = prefs::get();
        let section = self.settings.access.section;
        let base = Settings::default();
        let rows: Vec<Row> = if section == Group::Presets {
            PRESETS
                .iter()
                .map(|p| Row {
                    key: preset_key(p),
                    label: p.label,
                    help: p.help.to_owned(),
                    value: if access::preset_on(p, &now) {
                        "On"
                    } else {
                        "Off"
                    }
                    .to_owned(),
                })
                .collect()
        } else {
            access::rows(section)
                .map(|o| Row {
                    key: o.id.to_owned(),
                    label: o.label,
                    help: o.help.to_owned(),
                    value: (o.value)(&now),
                })
                .collect()
        };
        let sections_w = Group::ALL
            .iter()
            .map(|g| g.title())
            .chain([RESET, RESET_SURE])
            .map(|t| body_width(t) + 18.0)
            .fold(SECTIONS_W, f32::max);
        let mut cols = hbox(6);
        cols.set_v_size_flags(SizeFlags::EXPAND_FILL);
        cols.add_child(&self.access_sections(section, sections_w));

        let mut right = VBoxContainer::new_alloc();
        right.add_theme_constant_override("separation", 4);
        right.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let right_w = PAGE_W - sections_w - 6.0;

        // The box under the rows is as high as the longest text of the page needs, so nothing
        // moves when another row has the focus.
        let help_w = right_w - 14.0;
        let mut help = HelpBox {
            text: body(about(section), help_w),
            default: body("", help_w),
        };
        let tallest = rows
            .iter()
            .map(|r| r.help.as_str())
            .chain([about(section)])
            .map(|t| body_height(t, help_w))
            .fold(0.0, f32::max);
        help.text
            .set_custom_minimum_size(Vector2::new(help_w, tallest));
        help.default
            .set_custom_minimum_size(Vector2::new(help_w, body_height("Default", help_w)));
        help.default
            .add_theme_color_override("font_color", theme::COL_DIM);

        let preview = access_preview(section, &self.character.effective_appearance(), &now);
        // (Not across the whole page: a value stands near its words.)
        let rows_w = (right_w
            - if preview.is_some() {
                PREVIEW_W + 6.0
            } else {
                0.0
            }
            - BAR_W)
            .min(ROWS_MOST);
        // The values of a page share one width; what is left is for the words.
        let value_w = if section == Group::Presets {
            body_width("Off")
        } else {
            access::rows(section)
                .map(|o| widest(o, &now))
                .fold(0.0, f32::max)
        };
        let layouts = if section == Group::Hands {
            body_width("Right half (gamepad)")
        } else {
            0.0
        };
        let value_w = (value_w.max(layouts) + 18.0).max(70.0);
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", 4);
        list.set_h_size_flags(SizeFlags::EXPAND_FILL);
        if section == Group::Hands {
            for dev in [Device::Keyboard, Device::Gamepad] {
                let row = Row {
                    key: layout_key(dev).to_owned(),
                    label: layout_title(dev),
                    help: layout_help(dev),
                    value: layout_value(dev).to_owned(),
                };
                let w = (rows_w, value_w);
                self.access_row(
                    &mut list,
                    &row,
                    w,
                    &help,
                    "Default: Standard",
                    move |g, d| {
                        g.settings_step_layout(dev, d);
                    },
                );
            }
        }
        for r in rows {
            let preset = PRESETS.iter().find(|p| preset_key(p) == r.key);
            let default = match (preset, access::option(&r.key)) {
                (None, Some(o)) => format!("Default: {}", (o.value)(&base)),
                _ => "Default: Off".to_owned(),
            };
            let key = r.key.clone();
            self.access_row(
                &mut list,
                &r,
                (rows_w, value_w),
                &help,
                &default,
                move |_, d| {
                    prefs::update(|s| match preset {
                        Some(p) => access::set_preset(p, s, !access::preset_on(p, s)),
                        None => {
                            if let Some(o) = access::option(&key) {
                                (o.step)(s, d);
                            }
                        }
                    });
                },
            );
        }
        if section == Group::Reading {
            self.access_listen_row(&mut list, &help);
        }
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_v_size_flags(SizeFlags::EXPAND_FILL);
        scroll.set_h_size_flags(SizeFlags::EXPAND_FILL);
        scroll.set_follow_focus(true);
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        scroll.add_child(&list);
        let mut top = hbox(6);
        top.set_v_size_flags(SizeFlags::EXPAND_FILL);
        top.add_child(&scroll);
        if let Some(p) = preview {
            top.add_child(&p);
        }
        right.add_child(&top);

        let mut boxed = PanelContainer::new_alloc();
        boxed.set_theme_type_variation("InsetPanel");
        let mut lines = VBoxContainer::new_alloc();
        lines.add_theme_constant_override("separation", 1);
        lines.add_child(&help.text);
        lines.add_child(&help.default);
        boxed.add_child(&lines);
        right.add_child(&boxed);
        cols.add_child(&right);
        page.add_child(&cols);
        self.settings.first_row = Some(section_key(section));
    }

    /// The names of the sections, and the button that puts the open one back to its defaults.
    fn access_sections(&mut self, open: Group, w: f32) -> Gd<VBoxContainer> {
        let gd = self.to_gd();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        col.set_custom_minimum_size(Vector2::new(w, 0.0));
        for g in Group::ALL {
            let mut b = body_button(g.title());
            theme::set_row(&mut b, g == open);
            b.set_text_alignment(HorizontalAlignment::LEFT);
            b.set_custom_minimum_size(Vector2::new(w, 18.0));
            // The focus opens a section; Enter goes on to its first row.
            b.signals()
                .focus_entered()
                .connect_other(&gd, move |s: &mut Self| s.access_open(g));
            b.signals().pressed().connect_other(&gd, |s: &mut Self| {
                if let Some(mut w) = s.access_first_row() {
                    w.call_deferred("grab_focus", &[]);
                }
            });
            col.add_child(&b);
            self.settings_widget(section_key(g), b.upcast());
        }
        let mut gap = Control::new_alloc();
        gap.set_v_size_flags(SizeFlags::EXPAND_FILL);
        col.add_child(&gap);
        let mut reset = body_button(if self.settings.access.confirm {
            RESET_SURE
        } else {
            RESET
        });
        if self.settings.access.confirm {
            reset.add_theme_color_override("font_color", theme::bad());
        }
        reset
            .signals()
            .pressed()
            .connect_other(&gd, |s: &mut Self| {
                let a = &mut s.settings.access;
                let sure = a.confirm;
                a.confirm = !sure;
                let section = a.section;
                if sure {
                    prefs::update(|p| {
                        if section == Group::Presets {
                            PRESETS.iter().for_each(|q| {
                                if access::preset_on(q, p) {
                                    access::set_preset(q, p, false);
                                }
                            });
                        }
                        access::rows(section).for_each(|o| access::reset(o, p));
                        // (Bindings of the player's own stay.)
                        for dev in [Device::Keyboard, Device::Gamepad] {
                            if section == Group::Hands
                                && Layout::current_on(&p.controls, dev).is_some()
                            {
                                Layout::Standard.apply_on(&mut p.controls, dev);
                            }
                        }
                    });
                    s.settings.message = format!("{}: defaults restored", section.title());
                    godot_print!("[access] {}", s.settings.message);
                }
                s.settings_focus("access_reset");
                s.settings_rebuild();
            });
        col.add_child(&reset);
        self.settings_widget("access_reset".into(), reset.upcast());
        col
    }

    fn access_open(&mut self, g: Group) {
        if self.settings.access.section == g {
            return;
        }
        self.settings.access.section = g;
        self.settings.access.confirm = false;
        self.settings.message.clear();
        self.settings_focus(section_key(g));
        self.settings_rebuild();
    }

    fn access_first_row(&self) -> Option<Gd<Control>> {
        let section = self.settings.access.section;
        let key = if section == Group::Presets {
            preset_key(&PRESETS[0])
        } else if section == Group::Hands {
            layout_key(Device::Keyboard).to_owned()
        } else {
            access::rows(section).next()?.id.to_owned()
        };
        self.settings.widgets.get(&format!("{key}:val")).cloned()
    }

    fn access_row(
        &mut self,
        list: &mut Gd<VBoxContainer>,
        r: &Row,
        (rows_w, value_w): (f32, f32),
        help: &HelpBox,
        default: &str,
        change: impl Fn(&mut Self, i32) + Clone + 'static,
    ) {
        let gd = self.to_gd();
        let mut row = hbox(4);
        row.set_mouse_filter(MouseFilter::PASS);
        let prev = ui::button("<");
        let mut val = body_button(&r.value);
        val.set_custom_minimum_size(Vector2::new(value_w, 0.0));
        let next = ui::button(">");
        // (24: an arrow button and its gap.)
        let mut name = body(r.label, rows_w - value_w - 2.0 * 24.0);
        name.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        row.add_child(&name);
        help.explains(&row.clone().upcast(), &r.help, default);
        for (b, d, k) in [(&prev, -1, "prev"), (&val, 1, "val"), (&next, 1, "next")] {
            let f = change.clone();
            let key = format!("{}:{k}", r.key);
            let id = r.key.clone();
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    f(g, d);
                    if !id.starts_with("layout_") {
                        godot_print!("[access] {}", access_value(&id));
                    }
                    g.settings.access.confirm = false;
                    g.settings_focus(key.clone());
                    g.settings_rebuild();
                });
            help.explains(&b.clone().upcast(), &r.help, default);
            row.add_child(b);
        }
        list.add_child(&row);
        self.settings_widget(format!("{}:val", r.key), val.upcast());
        self.settings_widget(format!("{}:prev", r.key), prev.upcast());
        self.settings_widget(format!("{}:next", r.key), next.upcast());
    }

    fn access_listen_row(&mut self, list: &mut Gd<VBoxContainer>, help: &HelpBox) {
        let mut b = body_button("Listen");
        let words = if speech::available() {
            "Says one sentence with your system's voice."
        } else {
            "This computer has no voice that the game can use."
        };
        b.set_h_size_flags(SizeFlags::SHRINK_BEGIN);
        b.signals().pressed().connect(|| speech::say(SAMPLE));
        help.explains(&b.clone().upcast(), words, "");
        list.add_child(&b);
        self.settings_widget("listen".into(), b.upcast());
    }

    /// Focus between the columns: Left from a row goes to the open section, not to the one that
    /// happens to stand beside it (that would open it).
    pub(super) fn access_link(&mut self) {
        let section = self.settings.access.section;
        let Some(open) = self.settings.widgets.get(&section_key(section)).cloned() else {
            return;
        };
        let first = self.access_first_row();
        for (k, w) in &self.settings.widgets {
            let mut w = w.clone();
            if k.ends_with(":prev") || k == "listen" {
                let to = w.get_path_to(&open);
                w.set_focus_neighbor(godot::builtin::Side::LEFT, &to);
            } else if (k.starts_with("sec:") || k == "access_reset")
                && let Some(f) = &first
            {
                let to = w.get_path_to(f);
                w.set_focus_neighbor(godot::builtin::Side::RIGHT, &to);
            }
        }
        // Up from the top of either column: the tab.
        if let Some(tab) = self
            .settings
            .widgets
            .get(&format!("tab:{:?}", SettingsTab::Access))
        {
            let top = self.settings.widgets.get(&section_key(Group::ALL[0]));
            for mut w in [top.cloned(), first].into_iter().flatten() {
                let to = w.get_path_to(tab);
                w.set_focus_neighbor(godot::builtin::Side::TOP, &to);
            }
        }
    }

    /// Settings, open on the Access page (title screen, pause menu, first launch).
    pub(super) fn access_show(&mut self) {
        self.settings.tab = SettingsTab::Access;
        self.settings.access.section = Group::Presets;
        self.settings.focus = section_key(Group::Presets);
    }

    /// The UI tour: one section.
    pub(super) fn access_tour(&mut self, g: Group) {
        self.settings.access.section = g;
        self.settings_open_tab(SettingsTab::Access);
    }
}

impl Game {
    /// The next or previous one-handed layout of a device. Bindings of the player's own are kept
    /// among the choices for as long as the game runs.
    pub(super) fn settings_step_layout(&mut self, dev: Device, d: i32) {
        let now = prefs::get().controls;
        let cur = Layout::current_on(&now, dev);
        let own = &mut self.settings.access.own_binds[usize::from(dev == Device::Gamepad)];
        if cur.is_none() {
            *own = Some(now);
        }
        let mut all: Vec<Option<Layout>> = Layout::ALL
            .into_iter()
            .filter(|l| l.device().is_none_or(|x| x == dev))
            .map(Some)
            .collect();
        if own.is_some() {
            all.push(None);
        }
        let i = all.iter().position(|l| *l == cur).unwrap_or(0) as i32;
        let next = all[(i + d).rem_euclid(all.len() as i32) as usize];
        let own = own.clone();
        prefs::update(|s| match (next, own) {
            (Some(l), _) => {
                l.apply_on(&mut s.controls, dev);
                l.settings(s);
            }
            (None, Some(b)) => s.controls.take_device(&b, dev),
            (None, None) => {}
        });
        godot_print!("[access] {}={}", layout_key(dev), layout_value(dev));
    }
}

/// Widget key of a device's layout row.
pub(super) fn layout_key(dev: Device) -> &'static str {
    match dev {
        Device::Keyboard => "layout_keys",
        Device::Gamepad => "layout_pad",
    }
}

pub(super) fn layout_title(dev: Device) -> &'static str {
    match dev {
        Device::Keyboard => "Layout of the keys",
        Device::Gamepad => "Layout of the pad",
    }
}

pub(super) fn layout_value(dev: Device) -> &'static str {
    Layout::current_on(&prefs::get().controls, dev).map_or("Your own", Layout::label)
}

fn layout_help(dev: Device) -> String {
    match Layout::current_on(&prefs::get().controls, dev) {
        Some(Layout::Standard) => {
            "For one hand. Sets every button of the device (see Controls) and turns on what is below."
        }
        Some(l) => l.help(),
        None => "The bindings you made in Controls. They stay among the choices until you quit.",
    }
    .to_owned()
}

/// `id=value` of an option or a preset.
fn access_value(key: &str) -> String {
    let s = prefs::get();
    if let Some(o) = access::option(key) {
        return format!("{key}={}", (o.value)(&s));
    }
    let on = PRESETS
        .iter()
        .find(|p| preset_key(p) == key)
        .is_some_and(|p| access::preset_on(p, &s));
    format!("{key}={}", if on { "On" } else { "Off" })
}

// -- previews ---------------------------------------------------------------------------------

fn access_preview(
    g: Group,
    look: &coop_protocol::Appearance,
    now: &Settings,
) -> Option<Gd<VBoxContainer>> {
    let mut col = VBoxContainer::new_alloc();
    col.set_name("AccessPreview");
    col.add_theme_constant_override("separation", 4);
    col.set_custom_minimum_size(Vector2::new(PREVIEW_W, 0.0));
    match g {
        Group::Seeing => {
            col.add_child(&Scene::new(look).root);
            for (word, c) in [("Better +3", theme::good()), ("Worse -2", theme::bad())] {
                let mut l = body(word, PREVIEW_W);
                l.add_theme_color_override("font_color", c);
                col.add_child(&l);
            }
            col.add_child(&body(SAMPLE, PREVIEW_W));
        }
        Group::Hearing => {
            let mut l = body(
                if now.access.captions {
                    "[The trial bell rings] >"
                } else {
                    "(no captions)"
                },
                PREVIEW_W,
            );
            l.set_theme_type_variation("FeedLabel");
            l.set_horizontal_alignment(HorizontalAlignment::CENTER);
            col.add_child(&l);
        }
        Group::Reading => {
            let mut p = PanelContainer::new_alloc();
            p.set_theme_type_variation("ToastPanel");
            p.set_custom_minimum_size(Vector2::new(PREVIEW_W, 0.0));
            p.add_child(&body(SAMPLE, PREVIEW_W - 16.0));
            col.add_child(&p);
            let secs = MESSAGE_SECS * f64::from(now.access.notice_time) / 100.0;
            // Its time runs out along a line, then it comes again.
            let mut line = ColorRect::new_alloc();
            line.set_color(theme::COL_ACCENT);
            line.set_custom_minimum_size(Vector2::new(PREVIEW_W, 2.0));
            col.add_child(&line);
            col.add_child(&body(&format!("Stays {secs:.1} s"), PREVIEW_W));
            let (p, line) = (p, line);
            col.signals().ready().connect(move || {
                let mut t = p.clone().create_tween();
                t.set_loops();
                t.tween_property(&line, "scale", &Vector2::new(0.0, 1.0).to_variant(), secs);
                t.tween_property(&p, "modulate:a", &0.0.to_variant(), 0.3);
                t.tween_interval(0.7);
                t.tween_property(&p, "modulate:a", &1.0.to_variant(), 0.0);
                t.tween_property(&line, "scale", &Vector2::ONE.to_variant(), 0.0);
            });
        }
        Group::Presets | Group::Hands | Group::Assist | Group::Motion => {
            col.free();
            return None;
        }
    }
    Some(col)
}

/// A small piece of the game for the outlines, the marker and the dimming. Its nodes are named
/// (`Scenery`, `Dim`, `Ground`, `Hazard`, `Foe`, `Player`, `Marker`), so that the look in play can
/// be put on them.
struct Scene {
    root: Gd<Control>,
}

impl Scene {
    fn new(look: &coop_protocol::Appearance) -> Self {
        const H: f32 = 80.0;
        const FLOOR: f32 = 64.0;
        let mut root = Control::new_alloc();
        root.set_name("AccessScene");
        root.set_clip_contents(true);
        root.set_custom_minimum_size(Vector2::new(PREVIEW_W, H));
        root.set_mouse_filter(MouseFilter::IGNORE);
        for (i, layer) in ["far", "mid"].into_iter().enumerate() {
            let path = format!("res://assets/backgrounds/ruins_bg_{layer}.png");
            if let Some(t) = theme::texture(&path) {
                let mut bg = TextureRect::new_alloc();
                bg.set_name(&format!("Scenery{i}"));
                bg.set_texture(&t);
                bg.set_position(Vector2::new(-200.0, H - 20.0 - t.get_height() as f32 * 0.8));
                bg.set_mouse_filter(MouseFilter::IGNORE);
                root.add_child(&bg);
            }
        }
        let mut dim = ColorRect::new_alloc();
        dim.set_name("Dim");
        dim.set_color(theme::alpha(theme::COL_SHADE, prefs::dim_background()));
        dim.set_size(Vector2::new(PREVIEW_W, H));
        dim.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&dim);
        if let Some(tiles) = theme::texture("res://assets/tiles/ruins_tiles.png") {
            for i in 0..=(PREVIEW_W / 16.0) as i32 {
                let mut at = AtlasTexture::new_gd();
                at.set_atlas(&tiles);
                at.set_region(Rect2::new(
                    Vector2::new(16.0, 0.0),
                    Vector2::new(16.0, 16.0),
                ));
                let mut t = TextureRect::new_alloc();
                t.set_texture(&at.upcast::<Texture2D>());
                t.set_position(Vector2::new(i as f32 * 16.0, FLOOR));
                t.set_mouse_filter(MouseFilter::IGNORE);
                root.add_child(&t);
            }
        }
        let mut place = |name: &str, mut n: Gd<Node2D>, x: f32, outline: access::Outline| {
            n.set_name(name);
            n.set_position(Vector2::new(x, FLOOR));
            root.add_child(&n);
            // (Once it is on screen: the line is a sprite beside the one it follows.)
            root.signals()
                .ready()
                .connect(move || outlined(&n, outline));
        };
        let mut rig = AppearanceRig::new_alloc();
        rig.bind_mut().set_appearance(look);
        place("Player", rig.upcast(), 30.0, prefs::outline_me());
        for (name, sheet, key, anim, x, c) in [
            (
                "Foe",
                ENEMIES_MANIFEST,
                "shellgrub",
                "idle",
                76.0,
                prefs::outline_foes(),
            ),
            (
                "Hazard",
                PROPS_MANIFEST,
                "spikes",
                "static",
                108.0,
                prefs::outline_hazards(),
            ),
            (
                "Hazard2",
                PROPS_MANIFEST,
                "spikes",
                "static",
                124.0,
                prefs::outline_hazards(),
            ),
        ] {
            if let Some(s) = SheetSprite::new(sheet, key, anim) {
                place(name, s.sprite.upcast(), x, c);
            }
        }
        if prefs::marker() {
            let mut m = godot::classes::Polygon2D::new_alloc();
            m.set_name("Marker");
            let points: PackedVector2Array = [(-5.0, 0.0), (5.0, 0.0), (0.0, 6.0)]
                .into_iter()
                .map(|(x, y)| Vector2::new(x, y))
                .collect();
            m.set_polygon(&points);
            m.set_color(theme::COL_ACCENT);
            m.set_position(Vector2::new(30.0, 12.0));
            root.add_child(&m);
        }
        Self { root }
    }
}

/// A one-pixel line around every sprite under `n` (the preview only; STUB until the outline of
/// the play world can be used here).
fn outlined(n: &Gd<Node2D>, want: access::Outline) {
    let Some(rgb) = want.rgb() else {
        return;
    };
    let mut shader = godot::classes::Shader::new_gd();
    shader.set_code(
        "shader_type canvas_item;\n\
         uniform vec4 line : source_color;\n\
         void fragment() {\n\
         vec2 p = TEXTURE_PIXEL_SIZE;\n\
         float a = max(max(texture(TEXTURE, UV + vec2(p.x, 0.0)).a, texture(TEXTURE, UV - vec2(p.x, 0.0)).a),\n\
         max(texture(TEXTURE, UV + vec2(0.0, p.y)).a, texture(TEXTURE, UV - vec2(0.0, p.y)).a));\n\
         vec4 c = texture(TEXTURE, UV);\n\
         COLOR = c.a > 0.5 ? c : vec4(line.rgb, step(0.5, a));\n\
         }",
    );
    let mut m = ShaderMaterial::new_gd();
    m.set_shader(&shader);
    m.set_shader_parameter(
        "line",
        &Color::from_rgb(
            (rgb >> 16) as f32 / 255.0,
            (rgb >> 8 & 0xff) as f32 / 255.0,
            (rgb & 0xff) as f32 / 255.0,
        )
        .to_variant(),
    );
    let mut stack: Vec<Gd<godot::classes::Node>> = vec![n.clone().upcast()];
    while let Some(n) = stack.pop() {
        stack.extend(n.get_children().iter_shared());
        if let Ok(mut s) = n.try_cast::<Sprite2D>() {
            s.set_material(&m);
        }
    }
}

// -- first launch -----------------------------------------------------------------------------

/// Height of a row of the first-launch step.
const STEP_ROW: f32 = 24.0;

/// Large letters whatever the settings say: nobody has chosen a size yet.
fn step_text(text: &str, w: f32) -> Gd<Label> {
    let mut l = body(text, w);
    if prefs::text_size() == 0
        && !prefs::plain_font()
        && let Some(f) = theme::font_file(theme::FONT_LARGE)
    {
        l.add_theme_font_override("font", &f);
    }
    l
}

fn step_button(text: &str, w: f32) -> Gd<Button> {
    let mut b = ui::button(text);
    b.add_theme_font_size_override("font_size", theme::FONT_TITLE);
    b.set_custom_minimum_size(Vector2::new(w, STEP_ROW));
    b
}

impl Game {
    /// The first launch asks once, before the title.
    pub(super) fn access_step_due(&self) -> bool {
        !prefs::access().asked
            && !self.opts.skips_access_step()
            && self.tour.is_none()
            && self.pilot.is_none()
    }

    /// The first-launch step, with the focus on `focus` (a preset, or "continue").
    pub(super) fn show_access_step(&mut self, focus: &str) {
        let gd = self.to_gd();
        let now = prefs::get();
        let mut root = super::frontend::backdrop(0.72);
        root.set_name("AccessStep");
        let mut head = label("Accessibility", "TitleLabel");
        head.set_position(Vector2::new(24.0, 14.0));
        root.add_child(&head);
        let mut hello = step_text(
            "Welcome! Turn on what helps you. You can change all of it later in Settings.",
            592.0,
        );
        hello.set_position(Vector2::new(24.0, 36.0));
        hello.set_size(Vector2::new(592.0, 0.0));
        root.add_child(&hello);

        let mut help = step_text("", 236.0);
        help.set_position(Vector2::new(384.0, 84.0));
        help.set_size(Vector2::new(236.0, 150.0));
        root.add_child(&help);
        let says = HelpBox {
            text: help,
            default: Label::new_alloc(),
        };
        root.add_child(&says.default);
        let mut target: Option<Gd<Button>> = None;
        for (i, p) in PRESETS.iter().enumerate() {
            let on = access::preset_on(p, &now);
            let mut b = step_button(p.label, 336.0);
            b.set_text_alignment(HorizontalAlignment::LEFT);
            b.set_position(Vector2::new(24.0, 76.0 + i as f32 * (STEP_ROW + 5.0)));
            // The state in words, at the right end.
            let mut state = label(if on { "On" } else { "Off" }, "");
            state.add_theme_font_size_override("font_size", theme::FONT_TITLE);
            state.set_anchors_preset(LayoutPreset::FULL_RECT);
            state.set_horizontal_alignment(HorizontalAlignment::RIGHT);
            state.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
            state.set_offset(godot::builtin::Side::RIGHT, -10.0);
            state.set_mouse_filter(MouseFilter::IGNORE);
            state.add_theme_color_override(
                "font_color",
                if on {
                    theme::COL_ACCENT
                } else {
                    theme::COL_DIM
                },
            );
            b.add_child(&state);
            says.explains(&b.clone().upcast(), p.help, "");
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    prefs::update(|s| access::set_preset(p, s, !access::preset_on(p, s)));
                    godot_print!("[access] {}", access_value(&preset_key(p)));
                    g.show_access_step(p.id);
                });
            root.add_child(&b);
            if focus == p.id {
                target = Some(b);
            }
        }
        let y = 76.0 + PRESETS.len() as f32 * (STEP_ROW + 5.0) + 8.0;
        let mut go = step_button("Continue", 160.0);
        go.set_position(Vector2::new(24.0, y));
        go.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.access_step_done());
        root.add_child(&go);
        let mut more = step_button("More options", 164.0);
        more.set_position(Vector2::new(196.0, y));
        more.signals().pressed().connect_other(&gd, |g: &mut Self| {
            g.access_show();
            g.show_settings();
            g.settings.access.from_step = true;
        });
        root.add_child(&more);
        says.explains(&go.clone().upcast(), "On to the game.", "");
        says.explains(
            &more.clone().upcast(),
            "Every option one by one, in Settings.",
            "",
        );
        let mut keys: Gd<HBoxContainer> = hbox(10);
        keys.set_position(Vector2::new(384.0, y + 6.0));
        keys.add_child(&glyphs::ui_prompt(true, "select"));
        keys.add_child(&glyphs::ui_prompt(false, "continue"));
        root.add_child(&keys);
        self.fe_set(FrontScreen::Access, root);
        let mut to = target.unwrap_or(go);
        to.call_deferred("grab_focus", &[]);
    }

    /// Asked once: on to the title.
    pub(super) fn access_step_done(&mut self) {
        audio::play(ev::UI_CONFIRM);
        prefs::update(|s| s.access.asked = true);
        godot_print!("[access] first launch step done");
        self.show_title();
    }
}
