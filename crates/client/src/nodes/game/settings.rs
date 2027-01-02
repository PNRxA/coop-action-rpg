//! Settings screen (title screen and pause menu): Audio (bus volumes, saved by the audio
//! director), Video (window mode, screen, size, scaling and its filter, vsync, frame cap, UI
//! scale; window changes ask "keep these settings?" and revert after 10 s), Graphics (preset,
//! lighting, particles, parallax, ambient effects, rock detail), Gameplay (feel, interface),
//! Access (`access_page.rs`) and Controls
//! (gamepad dead zone and vibration; keyboard + gamepad rebinding with conflict swapping and
//! reset to defaults). Everything but audio is saved by `nodes::prefs`
//! (`logic::prefs::Settings`); `docs/SETTINGS.md` lists every option.

use std::collections::HashMap;

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{
    Button, CenterContainer, ColorRect, Control, HBoxContainer, HSlider, Label, PanelContainer,
    ScrollContainer, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use super::frontend::{FrontScreen, types_at_once};
use super::play_menu::sentence;
use crate::logic::audio::{Bus, ev};
use crate::logic::bindings::{ACTIONS, Assigned, Device, KEY_SLOTS, PAD_SLOTS, Set, set_of};
use crate::logic::online::Address;
use crate::logic::prefs::{
    Atmosphere, FRAME_CAPS, FitFilter, Graphics, GraphicsPreset, LightingQuality, MAX_SCALE,
    ParallaxMode, PromptStyle, TrackerMode, UI_SCALES, Video, WeatherLevel, WindowMode,
};
use crate::nodes::prefs::{self, CaptureResult};
use crate::nodes::{audio, glyphs, speech, theme, ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub(super) enum SettingsTab {
    #[default]
    Audio,
    Video,
    Graphics,
    Gameplay,
    Access,
    Controls,
}

impl SettingsTab {
    pub(super) const ALL: [SettingsTab; 6] = [
        SettingsTab::Audio,
        SettingsTab::Video,
        SettingsTab::Graphics,
        SettingsTab::Gameplay,
        SettingsTab::Access,
        SettingsTab::Controls,
    ];
    fn title(self) -> &'static str {
        match self {
            SettingsTab::Audio => "Audio",
            SettingsTab::Video => "Video",
            SettingsTab::Graphics => "Graphics",
            SettingsTab::Gameplay => "Gameplay",
            SettingsTab::Access => "Access",
            SettingsTab::Controls => "Controls",
        }
    }
}

/// Seconds a window change waits for "Keep" before it is undone.
const REVERT_SECS: f64 = 10.0;

/// Game seconds (physics frames at 60 / s: the same under `--fixed-fps` tests).
fn game_secs() -> f64 {
    godot::classes::Engine::singleton().get_physics_frames() as f64 / 60.0
}

/// Settings screen state on `Game`.
#[derive(Default)]
pub(super) struct SettingsState {
    pub tab: SettingsTab,
    pub message: String,
    /// Rebinding in progress: (action, device, slot).
    pub capture: Option<(&'static str, Device, usize)>,
    pub confirm_reset: bool,
    pub(super) focus: String,
    pub(super) widgets: HashMap<String, Gd<Control>>,
    /// Where "Back" goes.
    from_title: bool,
    /// A window change waiting for "Keep": the video settings before it and when it reverts
    /// (engine seconds).
    revert: Option<(Video, f64)>,
    /// Whole seconds left shown last (the bar is rebuilt when it changes).
    revert_shown: i64,
    /// The first row's control (Down from a tab goes there).
    pub(super) first_row: Option<String>,
    /// The Access page (`access_page.rs`).
    pub(super) access: super::access_page::AccessState,
}

pub(super) fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

fn caption(text: &str, w: f32) -> Gd<Label> {
    let mut l = label(text, "");
    l.set_custom_minimum_size(Vector2::new(w, 0.0));
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l
}

pub(super) fn hbox(sep: i32) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", sep);
    h
}

impl Game {
    pub(super) fn show_settings(&mut self) {
        self.settings.from_title = self.session.is_none();
        if self.settings.focus.is_empty() {
            self.settings.focus = format!("tab:{:?}", self.settings.tab);
        }
        self.settings_rebuild();
        godot_print!("[ui] settings opened ({})", prefs::path());
    }

    /// Opens the settings screen on `tab` (UI tour).
    pub(super) fn settings_open_tab(&mut self, tab: SettingsTab) {
        self.settings.tab = tab;
        self.settings.focus = format!("tab:{tab:?}");
        self.show_settings();
    }

    /// Tab `tab` with the control `key` in view (UI tour).
    pub(super) fn settings_tour_at(&mut self, tab: SettingsTab, key: &str) {
        self.settings.tab = tab;
        self.settings_focus(key);
        self.show_settings();
    }

    pub(super) fn settings_focus(&mut self, key: impl Into<String>) {
        self.settings.focus = key.into();
    }

    pub(super) fn settings_widget(&mut self, key: String, w: Gd<Control>) {
        let gd = self.to_gd();
        let k = key.clone();
        w.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.settings.focus = k.clone());
        if self.settings.first_row.is_none() && !key.starts_with("tab:") && key != "back" {
            self.settings.first_row = Some(key.clone());
        }
        self.settings.widgets.insert(key, w);
    }

    pub(super) fn settings_rebuild(&mut self) {
        let gd = self.to_gd();
        self.settings.widgets.clear();
        self.settings.first_row = None;
        let from_title = self.settings.from_title;
        let mut root = Control::new_alloc();
        root.set_name("Settings");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_size(Vector2::new(640.0, 360.0));
        if from_title && let Some(t) = theme::texture(theme::UI_MENU_BACKGROUND) {
            let mut bg = TextureRect::new_alloc();
            bg.set_texture(&t);
            root.add_child(&bg);
        }
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(theme::COL_SHADE, 0.6));
        dim.set_size(Vector2::new(640.0, 360.0));
        dim.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&dim);

        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(20.0, 16.0));
        panel.set_custom_minimum_size(Vector2::new(600.0, 328.0));
        panel.set_size(Vector2::new(600.0, 328.0));
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 5);

        let mut header = hbox(3);
        header.add_child(&label("Settings", "TitleLabel"));
        let mut sp = Control::new_alloc();
        sp.set_h_size_flags(SizeFlags::EXPAND_FILL);
        header.add_child(&sp);
        for tab in SettingsTab::ALL {
            let mut b = ui::button(tab.title());
            theme::set_tab(&mut b, tab == self.settings.tab);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    g.settings.tab = tab;
                    g.settings.capture = None;
                    g.settings.confirm_reset = false;
                    g.settings.message.clear();
                    prefs::cancel_capture();
                    g.settings_focus(format!("tab:{tab:?}"));
                    g.settings_rebuild();
                });
            header.add_child(&b);
            self.settings_widget(format!("tab:{tab:?}"), b.upcast());
        }
        col.add_child(&header);

        let mut body = VBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 4);
        body.set_v_size_flags(SizeFlags::EXPAND_FILL);
        body.set_h_size_flags(SizeFlags::EXPAND_FILL);
        match self.settings.tab {
            SettingsTab::Audio => self.settings_audio(&mut body),
            SettingsTab::Video => self.settings_video(&mut body),
            SettingsTab::Graphics => self.settings_graphics(&mut body),
            SettingsTab::Gameplay => self.settings_gameplay(&mut body),
            SettingsTab::Access => self.settings_access(&mut body),
            SettingsTab::Controls => self.settings_controls(&mut body),
        }
        if matches!(
            self.settings.tab,
            SettingsTab::Controls | SettingsTab::Access
        ) {
            col.add_child(&body);
        } else {
            // Long tabs scroll; keyboard / gamepad focus scrolls the row into view.
            let mut scroll = ScrollContainer::new_alloc();
            scroll.set_v_size_flags(SizeFlags::EXPAND_FILL);
            scroll.set_follow_focus(true);
            scroll
                .set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
            scroll.add_child(&body);
            col.add_child(&scroll);
        }

        let mut footer = hbox(8);
        let back = ui::button("Back");
        back.signals().pressed().connect_other(&gd, |g: &mut Self| {
            audio::play(ev::UI_CANCEL);
            g.settings_back();
        });
        footer.add_child(&back);
        self.settings_widget("back".into(), back.upcast());
        let msg = if self.settings.message.is_empty() {
            "Changes are saved right away.".to_owned()
        } else {
            self.settings.message.clone()
        };
        let mut m = label(&msg, "DimLabel");
        m.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        if !self.settings.message.is_empty() {
            m.add_theme_color_override("font_color", theme::COL_ACCENT);
        }
        footer.add_child(&m);
        let mut sp = Control::new_alloc();
        sp.set_h_size_flags(SizeFlags::EXPAND_FILL);
        footer.add_child(&sp);
        footer.add_child(&glyphs::ui_prompt(false, "back"));
        col.add_child(&footer);

        panel.add_child(&col);
        root.add_child(&panel);
        self.set_ui(root);
        // Down from any tab goes to the first row (not whatever control is nearest below).
        if let Some(first) = self
            .settings
            .first_row
            .as_ref()
            .and_then(|k| self.settings.widgets.get(k))
            .cloned()
        {
            for tab in SettingsTab::ALL {
                if let Some(mut t) = self.settings.widgets.get(&format!("tab:{tab:?}")).cloned() {
                    let path = t.get_path_to(&first);
                    t.set_focus_neighbor(godot::builtin::Side::BOTTOM, &path);
                }
            }
        }
        if self.settings.tab == SettingsTab::Access {
            self.access_link();
        }
        if self.settings.from_title {
            self.fe.screen = FrontScreen::Settings;
        }
        let key = self.settings.focus.clone();
        let target = self
            .settings
            .widgets
            .get(&key)
            .or_else(|| {
                self.settings
                    .widgets
                    .get(&format!("tab:{:?}", self.settings.tab))
            })
            .cloned();
        if let Some(mut w) = target {
            w.call_deferred("grab_focus", &[]);
        }
    }

    pub(super) fn settings_back(&mut self) {
        // (What was typed for the online server.)
        prefs::save_now();
        // Leaving with a window change pending keeps it (the player could see to press Back).
        if self.settings.revert.take().is_some() {
            prefs::save_now();
            godot_print!("[settings] display change kept (left the screen)");
        }
        prefs::cancel_capture();
        self.settings.capture = None;
        self.settings.confirm_reset = false;
        self.settings.message.clear();
        self.settings.focus.clear();
        self.settings.access.confirm = false;
        if std::mem::take(&mut self.settings.access.from_step) {
            self.show_access_step("continue");
        } else if self.pause.as_ref().is_some_and(|p| p.in_settings) {
            self.pause_settings_closed();
        } else if self.session.is_none() {
            self.show_title();
        } else {
            self.clear_ui();
        }
    }

    // -- tabs -----------------------------------------------------------------------------------

    fn slider_row(
        &mut self,
        body: &mut Gd<VBoxContainer>,
        key: &str,
        text: &str,
        (min, max, step, value): (f64, f64, f64, f64),
        on_change: impl Fn(f64) + 'static,
    ) {
        let mut row = hbox(6);
        row.add_child(&caption(text, 150.0));
        let mut slider = HSlider::new_alloc();
        slider.set_min(min);
        slider.set_max(max);
        slider.set_step(step);
        slider.set_value(value);
        slider.set_custom_minimum_size(Vector2::new(200.0, 12.0));
        let mut pct = caption(&format!("{:.0}%", value * 100.0), 40.0);
        pct.add_theme_color_override("font_color", theme::dim());
        let mut pct2 = pct.clone();
        slider.signals().value_changed().connect(move |v: f64| {
            pct2.set_text(&format!("{:.0}%", v * 100.0));
            on_change(v);
        });
        theme::show_focus(&slider);
        row.add_child(&slider);
        row.add_child(&pct);
        body.add_child(&row);
        self.settings_widget(key.to_owned(), slider.upcast());
    }

    fn choice_row(
        &mut self,
        body: &mut Gd<VBoxContainer>,
        key: &str,
        text: &str,
        value: &str,
        on_press: impl Fn(&mut Self, i32) + Clone + 'static,
    ) {
        let gd = self.to_gd();
        let mut row = hbox(4);
        row.add_child(&caption(text, 150.0));
        let prev = ui::button("<");
        let mut val = Button::new_alloc();
        ui::add_sounds(&val);
        val.set_text(value);
        val.set_custom_minimum_size(Vector2::new(120.0, 0.0));
        let next = ui::button(">");
        for (b, d, k) in [(&prev, -1, "prev"), (&val, 1, "val"), (&next, 1, "next")] {
            let f = on_press.clone();
            let key2 = format!("{key}:{k}");
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    let pending = g.settings.revert.as_ref().map(|r| r.1);
                    f(g, d);
                    // A new window change asks "keep?": focus goes to Keep.
                    let asked = g.settings.revert.as_ref().map(|r| r.1);
                    if asked.is_some() && asked != pending {
                        g.settings_focus("keep");
                    } else {
                        g.settings_focus(key2.clone());
                    }
                    g.settings_rebuild();
                });
        }
        row.add_child(&prev);
        row.add_child(&val);
        row.add_child(&next);
        body.add_child(&row);
        self.settings_widget(format!("{key}:val"), val.upcast());
        self.settings_widget(format!("{key}:prev"), prev.upcast());
        self.settings_widget(format!("{key}:next"), next.upcast());
    }

    fn settings_audio(&mut self, body: &mut Gd<VBoxContainer>) {
        body.add_child(&label("Volume", "HeaderLabel"));
        let volumes = audio::volumes();
        for bus in Bus::ALL {
            self.slider_row(
                body,
                &format!("vol:{bus:?}"),
                bus.name(),
                (0.0, 1.0, 0.05, f64::from(volumes.get(bus))),
                move |v| {
                    audio::set_volume(bus, v as f32);
                    match bus {
                        Bus::Sfx => audio::play(ev::HIT),
                        Bus::Warnings => audio::play_untold(ev::PING_DANGER, None),
                        Bus::Ui | Bus::Master => audio::play(ev::UI_MOVE),
                        _ => {}
                    }
                },
            );
        }
        // Settings -> Access -> Read aloud.
        self.slider_row(
            body,
            "vol:voice",
            "Voice (read aloud)",
            (0.0, 1.0, 0.05, f64::from(prefs::access().speech_volume)),
            |v| prefs::update(|s| s.access.speech_volume = v as f32),
        );
        body.add_child(&label("Instruments", "HeaderLabel"));
        let m = prefs::get().music;
        self.choice_row(
            body,
            "others_music",
            "Others' instruments",
            Self::on_off(m.others),
            |_, _| prefs::update(|s| s.music.others = !s.music.others),
        );
        self.choice_row(
            body,
            "pulse",
            "Beat pulse",
            Self::on_off(m.pulse),
            |_, _| prefs::update(|s| s.music.pulse = !s.music.pulse),
        );
        if !m.muted.is_empty() {
            let gd = self.to_gd();
            let mut row = hbox(4);
            row.add_child(&caption(
                &format!("Muted players: {}", m.muted.len()),
                150.0,
            ));
            let b = ui::button("Unmute all");
            b.signals().pressed().connect_other(&gd, |g: &mut Self| {
                prefs::update(|s| s.music.muted.clear());
                g.settings_focus("pulse:val");
                g.settings_rebuild();
            });
            row.add_child(&b);
            body.add_child(&row);
            self.settings_widget("unmute".into(), b.upcast());
        }
    }

    fn on_off(on: bool) -> &'static str {
        if on { "On" } else { "Off" }
    }

    /// A change to the window itself (mode, screen, size, scaling): applied now, saved only
    /// once kept; reverts after [`REVERT_SECS`] without an answer.
    fn settings_window_change(&mut self, f: impl FnOnce(&mut Video)) {
        let before = prefs::get().video;
        let mut v = before.clone();
        f(&mut v);
        if v.window_part() == before.window_part() {
            return;
        }
        let keep_from = self.settings.revert.take().map_or(before, |(old, _)| old);
        prefs::update_unsaved(|s| s.video = v);
        let now = game_secs();
        self.settings.revert = Some((keep_from, now + REVERT_SECS));
        self.settings.revert_shown = -1;
        godot_print!("[settings] display change: keep or revert within {REVERT_SECS:.0} s");
        self.settings_focus("keep");
    }

    /// UI tour: the "keep these settings?" bar, for a change that changes nothing.
    pub(super) fn settings_tour_pending_change(&mut self) {
        let now = game_secs();
        self.settings.revert = Some((prefs::get().video, now + REVERT_SECS));
        self.settings_focus("keep");
        self.settings_rebuild();
    }

    fn settings_keep(&mut self, keep: bool) {
        self.settings_keep_quiet(keep, true);
    }

    /// Keep or revert a pending window change; `rebuild`: the settings screen is up.
    fn settings_keep_quiet(&mut self, keep: bool, rebuild: bool) {
        let Some((old, _)) = self.settings.revert.take() else {
            return;
        };
        if keep {
            prefs::save_now();
            self.settings.message = "Display settings kept".into();
        } else {
            prefs::update(|s| {
                s.video.mode = old.mode;
                s.video.scale = old.scale;
                s.video.pixel_perfect = old.pixel_perfect;
                s.video.monitor = old.monitor;
            });
            self.settings.message = "Display settings reverted".into();
        }
        godot_print!("[settings] {}", self.settings.message);
        if rebuild {
            self.settings_focus("mode:val");
            self.settings_rebuild();
        }
    }

    fn settings_video(&mut self, body: &mut Gd<VBoxContainer>) {
        let gd = self.to_gd();
        let v = prefs::get().video;
        if let Some((_, at)) = self.settings.revert {
            let now = game_secs();
            let left = (at - now).ceil().max(0.0) as i64;
            self.settings.revert_shown = left;
            let mut bar = hbox(6);
            let mut q = label(
                &format!("Keep these display settings? Reverting in {left} s"),
                "HeaderLabel",
            );
            q.set_h_size_flags(SizeFlags::EXPAND_FILL);
            bar.add_child(&q);
            let keep = ui::button("Keep");
            keep.signals()
                .pressed()
                .connect_other(&gd, |g: &mut Self| g.settings_keep(true));
            bar.add_child(&keep);
            self.settings_widget("keep".into(), keep.upcast());
            let revert = ui::button("Revert");
            revert
                .signals()
                .pressed()
                .connect_other(&gd, |g: &mut Self| g.settings_keep(false));
            bar.add_child(&revert);
            self.settings_widget("revert".into(), revert.upcast());
            body.add_child(&bar);
        }
        body.add_child(&label("Display", "HeaderLabel"));
        self.choice_row(body, "mode", "Window mode", v.mode.label(), |g, d| {
            g.settings_window_change(|v| {
                let i = WindowMode::ALL
                    .iter()
                    .position(|m| *m == v.mode)
                    .unwrap_or(0) as i32;
                v.mode = WindowMode::ALL[(i + d).rem_euclid(3) as usize];
            });
        });
        let screens = prefs::screen_count();
        if screens > 1 {
            let name = if v.monitor < 0 {
                "Where the window is".to_owned()
            } else {
                format!("Screen {}", v.monitor + 1)
            };
            self.choice_row(body, "monitor", "Screen", &name, move |g, d| {
                g.settings_window_change(|v| {
                    // -1 (where the window is), then each screen.
                    let n = screens + 1;
                    v.monitor = (v.monitor + 1 + d).rem_euclid(n) - 1;
                });
            });
        }
        self.choice_row(
            body,
            "scale",
            "Window size",
            &format!(
                "{}x  ({}x{})",
                v.scale,
                640 * u32::from(v.scale),
                360 * u32::from(v.scale)
            ),
            |g, d| {
                g.settings_window_change(|v| {
                    let n = i32::from(v.scale) - 1 + d;
                    v.scale = (n.rem_euclid(i32::from(MAX_SCALE)) + 1) as u8;
                });
            },
        );
        self.choice_row(
            body,
            "pixel",
            "Scaling",
            if v.pixel_perfect {
                "Whole pixels"
            } else {
                "Fit the screen"
            },
            |g, _| g.settings_window_change(|v| v.pixel_perfect = !v.pixel_perfect),
        );
        self.choice_row(
            body,
            "filter",
            "Fit filter",
            v.fit_filter.label(),
            |_, _| {
                prefs::update(|s| {
                    s.video.fit_filter = match s.video.fit_filter {
                        FitFilter::Nearest => FitFilter::SharpBilinear,
                        FitFilter::SharpBilinear => FitFilter::Nearest,
                    };
                });
            },
        );
        self.choice_row(body, "vsync", "Vsync", Self::on_off(v.vsync), |_, _| {
            prefs::update(|s| s.video.vsync = !s.video.vsync);
        });
        let cap = if v.frame_cap == 0 {
            "Uncapped".to_owned()
        } else {
            format!("{} fps", v.frame_cap)
        };
        self.choice_row(body, "cap", "Frame cap", &cap, |_, d| {
            prefs::update(|s| {
                let i = FRAME_CAPS
                    .iter()
                    .position(|c| *c == s.video.frame_cap)
                    .unwrap_or(4) as i32;
                s.video.frame_cap =
                    FRAME_CAPS[(i + d).rem_euclid(FRAME_CAPS.len() as i32) as usize];
            });
        });
        body.add_child(&label("Interface", "HeaderLabel"));
        let l = crate::nodes::display::current();
        let ui = if v.ui_scale > 100 && l.ui_scale <= 1.0 {
            format!("{}% (needs 1280x720)", v.ui_scale)
        } else {
            format!("{}%", v.ui_scale)
        };
        self.choice_row(body, "ui_scale", "UI scale", &ui, |_, d| {
            prefs::update(|s| {
                let i = UI_SCALES
                    .iter()
                    .position(|c| *c == s.video.ui_scale)
                    .unwrap_or(0) as i32;
                s.video.ui_scale = UI_SCALES[(i + d).rem_euclid(UI_SCALES.len() as i32) as usize];
            });
        });
        self.choice_row(
            body,
            "companions",
            "Other players' companions",
            if prefs::others_companions() {
                "Show"
            } else {
                "Hide"
            },
            |_, _| prefs::update(|s| s.gameplay.others_companions = !s.gameplay.others_companions),
        );
        let mut note = label(
            "Window size applies in windowed mode (limited to your screen). Fit fills the \
             screen at any size (the filter decides how pixels are smoothed); whole pixels \
             keep them crisp and frame the rest. The UI scale grows the HUD, prompts and \
             dialogs as far as the screen allows; full-screen windows keep their size.",
            "DimLabel",
        );
        note.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        note.set_custom_minimum_size(Vector2::new(540.0, 0.0));
        body.add_child(&note);
    }

    fn settings_graphics(&mut self, body: &mut Gd<VBoxContainer>) {
        let s = prefs::get();
        let g = s.graphics.clone();
        body.add_child(&label("Quality", "HeaderLabel"));
        self.choice_row(body, "preset", "Preset", g.preset.label(), |_, d| {
            prefs::update(|s| {
                let all = GraphicsPreset::PICK;
                let i = all
                    .iter()
                    .position(|p| *p == s.graphics.preset)
                    .unwrap_or(2) as i32;
                let p = all[(i + d).rem_euclid(all.len() as i32) as usize];
                s.graphics = Graphics::preset(p);
                s.video.lighting = Graphics::preset_lighting(p);
            });
        });
        // Changing one option makes the preset Custom.
        fn custom(s: &mut crate::logic::prefs::Settings) {
            s.graphics.preset = GraphicsPreset::Custom;
        }
        self.choice_row(
            body,
            "lighting",
            "Lighting",
            s.video.lighting.label(),
            |_, d| {
                prefs::update(|s| {
                    let all = LightingQuality::ALL;
                    let i = all.iter().position(|q| *q == s.video.lighting).unwrap_or(2) as i32;
                    s.video.lighting = all[(i + d).rem_euclid(all.len() as i32) as usize];
                    custom(s);
                });
            },
        );
        self.slider_row(
            body,
            "particles",
            "Particles",
            (0.0, 1.0, 0.25, f64::from(g.particles)),
            |v| {
                prefs::update(|s| {
                    s.graphics.particles = v as f32;
                    custom(s);
                });
            },
        );
        self.choice_row(body, "parallax", "Parallax", g.parallax.label(), |_, _| {
            prefs::update(|s| {
                s.graphics.parallax = match s.graphics.parallax {
                    ParallaxMode::Full => ParallaxMode::Simple,
                    ParallaxMode::Simple => ParallaxMode::Full,
                };
                custom(s);
            });
        });
        self.choice_row(
            body,
            "ambient",
            "Ambient effects",
            Self::on_off(g.ambient),
            |_, _| {
                prefs::update(|s| {
                    s.graphics.ambient = !s.graphics.ambient;
                    custom(s);
                });
            },
        );
        self.choice_row(
            body,
            "detail",
            "Rock detail",
            Self::on_off(g.detail),
            |_, _| {
                prefs::update(|s| {
                    s.graphics.detail = !s.graphics.detail;
                    custom(s);
                });
            },
        );
        // (There is none without lights.)
        let dark = s.video.lighting == LightingQuality::Off && g.atmosphere != Atmosphere::Off;
        let value = if dark {
            format!("{} (needs lighting)", g.atmosphere.label())
        } else {
            g.atmosphere.label().to_owned()
        };
        self.choice_row(body, "atmosphere", "Atmosphere", &value, |_, d| {
            prefs::update(|s| {
                let all = Atmosphere::ALL;
                let i = all
                    .iter()
                    .position(|a| *a == s.graphics.atmosphere)
                    .unwrap_or(2) as i32;
                s.set_atmosphere(all[(i + d).rem_euclid(all.len() as i32) as usize]);
            });
        });
        for k in ["prev", "val", "next"] {
            if let Some(w) = self.settings.widgets.get_mut(&format!("atmosphere:{k}")) {
                speech::explain(w, Atmosphere::HELP);
            }
        }
        let mut help = label(Atmosphere::HELP, "DimLabel");
        help.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        help.set_custom_minimum_size(Vector2::new(540.0, 0.0));
        body.add_child(&help);
        // (The same for the weather, and it needs the atmosphere.)
        let none = s.weather() == WeatherLevel::Off && g.weather != WeatherLevel::Off;
        let value = if none {
            format!("{} (needs atmosphere)", g.weather.label())
        } else {
            g.weather.label().to_owned()
        };
        self.choice_row(body, "weather", "Weather", &value, |_, d| {
            prefs::update(|s| {
                let all = WeatherLevel::ALL;
                let i = all
                    .iter()
                    .position(|w| *w == s.graphics.weather)
                    .unwrap_or(2) as i32;
                s.set_weather(all[(i + d).rem_euclid(all.len() as i32) as usize]);
            });
        });
        for k in ["prev", "val", "next"] {
            if let Some(w) = self.settings.widgets.get_mut(&format!("weather:{k}")) {
                speech::explain(w, WeatherLevel::HELP);
            }
        }
        let mut help = label(WeatherLevel::HELP, "DimLabel");
        help.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        help.set_custom_minimum_size(Vector2::new(540.0, 0.0));
        body.add_child(&help);
        let mut note = label(
            "Low: no lights or darkening, a quarter of the particles, the far backdrop only, \
             no ambient motes or flicker, plain rock, no atmosphere or weather. Lights cast no shadows and there are no \
             post effects in this game. Screen shake is on the Gameplay tab.",
            "DimLabel",
        );
        note.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        note.set_custom_minimum_size(Vector2::new(540.0, 0.0));
        body.add_child(&note);
    }

    fn settings_gameplay(&mut self, body: &mut Gd<VBoxContainer>) {
        let g = prefs::get().gameplay;
        body.add_child(&label("Feel", "HeaderLabel"));
        self.slider_row(
            body,
            "shake",
            "Screen shake",
            (0.0, 1.5, 0.25, f64::from(g.screen_shake)),
            |v| prefs::update(|s| s.gameplay.screen_shake = v as f32),
        );
        self.slider_row(
            body,
            "hitstop",
            "Hit-stop",
            (0.0, 1.0, 0.25, f64::from(g.hit_stop)),
            |v| prefs::update(|s| s.gameplay.hit_stop = v as f32),
        );
        self.slider_row(
            body,
            "flashes",
            "Flashes",
            (0.0, 1.0, 0.25, f64::from(g.flashes)),
            |v| prefs::update(|s| s.gameplay.flashes = v as f32),
        );
        self.choice_row(
            body,
            "dmg",
            "Damage numbers",
            Self::on_off(g.damage_numbers),
            |_, _| prefs::update(|s| s.gameplay.damage_numbers = !s.gameplay.damage_numbers),
        );
        body.add_child(&label("Interface", "HeaderLabel"));
        self.choice_row(
            body,
            "bubbles",
            "Chat bubbles",
            Self::on_off(g.chat_bubbles),
            |_, _| prefs::update(|s| s.gameplay.chat_bubbles = !s.gameplay.chat_bubbles),
        );
        self.choice_row(
            body,
            "requests",
            "Requests from players",
            match (g.trade_requests, g.duel_requests) {
                (true, true) => "Trades and duels",
                (true, false) => "Only trades",
                (false, true) => "Only duels",
                (false, false) => "None",
            },
            |_, d| {
                prefs::update(|s| {
                    let all = [(true, true), (true, false), (false, true), (false, false)];
                    let g = &mut s.gameplay;
                    let now = (g.trade_requests, g.duel_requests);
                    let i = all.iter().position(|x| *x == now).unwrap_or(0) as i32;
                    (g.trade_requests, g.duel_requests) = all[(i + d).rem_euclid(4) as usize];
                });
            },
        );
        self.choice_row(
            body,
            "prompts",
            "Button prompts",
            g.prompts.label(),
            |_, d| {
                prefs::update(|s| {
                    let i = PromptStyle::ALL
                        .iter()
                        .position(|m| *m == s.gameplay.prompts)
                        .unwrap_or(0) as i32;
                    s.gameplay.prompts = PromptStyle::ALL[(i + d).rem_euclid(3) as usize];
                });
            },
        );
        self.choice_row(
            body,
            "tracker",
            "Quest tracker",
            g.quest_tracker.label(),
            |_, d| {
                prefs::update(|s| {
                    let all = TrackerMode::ALL;
                    let i = all
                        .iter()
                        .position(|m| *m == s.gameplay.quest_tracker)
                        .unwrap_or(0) as i32;
                    s.gameplay.quest_tracker = all[(i + d).rem_euclid(3) as usize];
                });
            },
        );
        self.choice_row(
            body,
            "hints",
            "First-time hints",
            Self::on_off(g.hints),
            |_, _| prefs::update(|s| s.gameplay.hints = !s.gameplay.hints),
        );
        // Off: F1 and ~ do nothing and the pause menu has no entry (`game/dev/`).
        self.choice_row(
            body,
            "dev_tools",
            "Developer tools",
            Self::on_off(prefs::dev_tools()),
            |_, _| prefs::update(|s| s.dev.tools = !s.dev.tools),
        );
        let mut preview = hbox(6);
        preview.add_child(&caption("Prompt preview", 150.0));
        preview.add_child(&glyphs::prompt_row("jump", "jump", theme::text()));
        preview.add_child(&glyphs::prompt_row("attack", "slash", theme::text()));
        preview.add_child(&glyphs::prompt_row("use_potion", "tonic", theme::text()));
        body.add_child(&preview);
        self.settings_online(body);
    }

    /// Playing with friends (docs/HOST_ONLINE.md). Without an online server only its field is there.
    fn settings_online(&mut self, body: &mut Gd<VBoxContainer>) {
        let o = prefs::get().online;
        body.add_child(&label("Playing with friends", "HeaderLabel"));
        let mut hide = VBoxContainer::new_alloc();
        hide.add_theme_constant_override("separation", 4);
        self.choice_row(
            &mut hide,
            "hide_code",
            "Hide code",
            Self::on_off(o.hide_code),
            |_, _| prefs::update(|s| s.online.hide_code = !s.online.hide_code),
        );
        self.choice_row(
            body,
            "lamp_words",
            "Words on others' lamps",
            if o.hide_lamp_words { "Hidden" } else { "Shown" },
            |_, _| prefs::update(|s| s.online.hide_lamp_words = !s.online.hide_lamp_words),
        );
        if !o.hidden_keepers.is_empty() {
            let n = o.hidden_keepers.len();
            self.choice_row(
                body,
                "lamp_keepers",
                "Players hidden on lamps",
                &format!("{n}: show again"),
                |_, _| prefs::update(|s| s.online.hidden_keepers.clear()),
            );
        }
        hide.add_child(&sentence(
            "While you host, the code for friends is shown as ****-****, for pictures and streams. \
             Copying it still works.",
            theme::dim(),
            540.0,
        ));
        body.add_child(&hide);
        let mut row = hbox(4);
        row.add_child(&caption("Online server", 150.0));
        let mut e = ui::line_edit(&o.server, "empty: the game's own, if it has one");
        e.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        e.set_max_length(400);
        // (Another one is pasted over it, not put right letter by letter.)
        e.set_select_all_on_focus(true);
        types_at_once(&e);
        row.add_child(&e);
        body.add_child(&row);
        let note = sentence("", theme::dim(), 540.0);
        body.add_child(&note);
        let show = move |g: &mut Self| {
            let (mut hide, mut note) = (hide.clone(), note.clone());
            hide.set_visible(g.online_offered());
            let wrong = matches!(g.online_address(), Address::Bad(_));
            let (text, color) = if wrong {
                (
                    "This is not a valid address. It looks like HOST:PORT/KEY.",
                    theme::bad(),
                )
            } else {
                (
                    "Brings friends together by code. Empty for the game's own, \"off\" for none.",
                    theme::dim(),
                )
            };
            note.set_text(text);
            note.add_theme_color_override("font_color", color);
        };
        show(self);
        let gd = self.to_gd();
        // (On disk when the field is left, and with the page.)
        e.signals()
            .text_changed()
            .connect_other(&gd, move |g: &mut Self, t: GString| {
                prefs::update_unsaved(|s| s.online.server = t.to_string());
                show(g);
            });
        e.signals()
            .text_submitted()
            .connect(|_: GString| prefs::save_now());
        e.signals().focus_exited().connect(prefs::save_now);
        self.settings_widget("online_server".into(), e.upcast());
    }

    fn settings_controls(&mut self, body: &mut Gd<VBoxContainer>) {
        let gd = self.to_gd();
        let all = prefs::get();
        let binds = all.controls;
        let mut pad = hbox(6);
        pad.add_child(&caption("Stick dead zone", 90.0));
        let mut dz = HSlider::new_alloc();
        dz.set_min(0.05);
        dz.set_max(0.6);
        dz.set_step(0.05);
        dz.set_value(f64::from(all.input.deadzone));
        dz.set_custom_minimum_size(Vector2::new(110.0, 12.0));
        let mut dz_pct = caption(&format!("{:.0}%", all.input.deadzone * 100.0), 32.0);
        dz_pct.add_theme_color_override("font_color", theme::dim());
        let mut dz_pct2 = dz_pct.clone();
        dz.signals().value_changed().connect(move |v: f64| {
            dz_pct2.set_text(&format!("{:.0}%", v * 100.0));
            prefs::update(|s| s.input.deadzone = v as f32);
        });
        theme::show_focus(&dz);
        pad.add_child(&dz);
        pad.add_child(&dz_pct);
        self.settings_widget("deadzone".into(), dz.upcast());
        pad.add_child(&caption("Vibration", 56.0));
        let mut vib = HSlider::new_alloc();
        vib.set_min(0.0);
        vib.set_max(1.0);
        vib.set_step(0.1);
        vib.set_value(f64::from(all.input.vibration));
        vib.set_custom_minimum_size(Vector2::new(110.0, 12.0));
        let mut vib_pct = caption(&format!("{:.0}%", all.input.vibration * 100.0), 32.0);
        vib_pct.add_theme_color_override("font_color", theme::dim());
        let mut vib_pct2 = vib_pct.clone();
        vib.signals().value_changed().connect(move |v: f64| {
            vib_pct2.set_text(&format!("{:.0}%", v * 100.0));
            prefs::update(|s| s.input.vibration = v as f32);
            // A short buzz so the strength can be felt.
            prefs::rumble(0.5, 0.5, 0.2);
        });
        theme::show_focus(&vib);
        pad.add_child(&vib);
        pad.add_child(&vib_pct);
        self.settings_widget("vibration".into(), vib.upcast());
        body.add_child(&pad);
        let mut layouts = hbox(6);
        for dev in [Device::Keyboard, Device::Gamepad] {
            use super::access_page::{layout_key, layout_title, layout_value};
            layouts.add_child(&caption(layout_title(dev), 90.0));
            let mut b = ui::button(layout_value(dev));
            b.set_custom_minimum_size(Vector2::new(136.0, 0.0));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    g.settings_step_layout(dev, 1);
                    g.settings_focus(layout_key(dev));
                    g.settings_rebuild();
                });
            layouts.add_child(&b);
            self.settings_widget(layout_key(dev).into(), b.upcast());
        }
        body.add_child(&layouts);
        let mut head = hbox(4);
        head.add_child(&caption("Action", 112.0));
        for (i, t) in ["Key", "Alt key", "Alt key", "Gamepad", "Alt pad"]
            .iter()
            .enumerate()
        {
            let mut c = caption(t, 56.0);
            c.add_theme_color_override(
                "font_color",
                if i < KEY_SLOTS {
                    theme::dim()
                } else {
                    theme::COL_XP
                },
            );
            head.add_child(&c);
        }
        body.add_child(&head);

        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(0.0, 170.0));
        // (The lower rows could not be seen from the keyboard, nor after a rebuild.)
        scroll.set_follow_focus(true);
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        let mut rows = VBoxContainer::new_alloc();
        rows.add_theme_constant_override("separation", 1);
        rows.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut set = Set::Play;
        for d in ACTIONS {
            let Some(b) = binds.get(d.id) else { continue };
            if set_of(d.id) != set {
                set = set_of(d.id);
                // (After the notes come the developer tools' two keys.)
                let head = match set {
                    Set::Music => "With an instrument in hand",
                    Set::Play => "Developer tools",
                };
                rows.add_child(&label(head, "HeaderLabel"));
            }
            let mut row = hbox(4);
            let mut name = caption(d.label, 112.0);
            if d.required {
                name.add_theme_color_override("font_color", theme::text());
            }
            row.add_child(&name);
            for (dev, n) in [(Device::Keyboard, KEY_SLOTS), (Device::Gamepad, PAD_SLOTS)] {
                for slot in 0..n {
                    let bind = b.slots(dev)[slot];
                    let capturing = self.settings.capture == Some((d.id, dev, slot));
                    let mut btn = Button::new_alloc();
                    btn.set_theme_type_variation("GridButton");
                    ui::add_sounds(&btn);
                    btn.set_custom_minimum_size(Vector2::new(56.0, 16.0));
                    btn.set_clip_text(true);
                    if capturing {
                        btn.set_text("press...");
                        btn.add_theme_color_override("font_color", theme::COL_ACCENT);
                    } else if let Some(bind) = bind {
                        let mut c = CenterContainer::new_alloc();
                        c.set_anchors_preset(LayoutPreset::FULL_RECT);
                        c.set_mouse_filter(MouseFilter::IGNORE);
                        let mut gl = glyphs::glyph(bind);
                        gl.set_mouse_filter(MouseFilter::IGNORE);
                        c.add_child(&gl);
                        btn.add_child(&c);
                    } else {
                        btn.set_text("-");
                        btn.add_theme_color_override("font_color", theme::dim());
                    }
                    let id = d.id;
                    btn.signals()
                        .pressed()
                        .connect_other(&gd, move |g: &mut Self| {
                            g.settings_begin_capture(id, dev, slot);
                        });
                    row.add_child(&btn);
                    self.settings_widget(format!("bind:{}:{dev:?}:{slot}", d.id), btn.upcast());
                }
            }
            let mut reset = ui::button("Reset");
            reset.set_theme_type_variation("GridButton");
            let id = d.id;
            reset
                .signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    prefs::update(|s| s.controls.reset_action(id));
                    g.settings.message = format!(
                        "{}: defaults restored",
                        crate::logic::bindings::action_def(id).map_or(id, |d| d.label)
                    );
                    g.settings_focus(format!("reset:{id}"));
                    g.settings_rebuild();
                });
            row.add_child(&reset);
            self.settings_widget(format!("reset:{}", d.id), reset.upcast());
            rows.add_child(&row);
        }
        scroll.add_child(&rows);
        body.add_child(&scroll);

        let mut foot = hbox(6);
        let mut all = ui::button(if self.settings.confirm_reset {
            "Really reset all?"
        } else {
            "Reset all to defaults"
        });
        if self.settings.confirm_reset {
            all.add_theme_color_override("font_color", theme::bad());
        }
        all.signals().pressed().connect_other(&gd, |g: &mut Self| {
            if g.settings.confirm_reset {
                prefs::update(|s| s.controls.reset_all());
                g.settings.confirm_reset = false;
                g.settings.message = "All controls reset to defaults".into();
            } else {
                g.settings.confirm_reset = true;
            }
            g.settings_focus("reset_all");
            g.settings_rebuild();
        });
        foot.add_child(&all);
        self.settings_widget("reset_all".into(), all.upcast());
        let mut hint = label(
            "Select a slot, then press the new input. Esc cancels, Backspace clears. A taken input swaps.",
            "DimLabel",
        );
        hint.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        hint.set_h_size_flags(SizeFlags::EXPAND_FILL);
        foot.add_child(&hint);
        body.add_child(&foot);
    }

    // -- rebinding ------------------------------------------------------------------------------

    pub(super) fn settings_begin_capture(
        &mut self,
        action: &'static str,
        dev: Device,
        slot: usize,
    ) {
        self.settings.capture = Some((action, dev, slot));
        self.settings.confirm_reset = false;
        let label = crate::logic::bindings::action_def(action).map_or(action, |d| d.label);
        self.settings.message = match dev {
            Device::Keyboard => format!("Press a key for '{label}'"),
            Device::Gamepad => format!("Press a gamepad button for '{label}'"),
        };
        prefs::begin_capture(dev);
        godot_print!("[settings] rebinding {action} {dev:?} slot {slot}");
        self.settings_focus(format!("bind:{action}:{dev:?}:{slot}"));
        self.settings_rebuild();
    }

    /// Applies a finished capture (called every frame while the screen is up).
    pub(super) fn settings_poll(&mut self) {
        prefs::settle_window();
        if let Some((_, at)) = self.settings.revert {
            let open = self
                .ui_root
                .as_ref()
                .is_some_and(|r| r.is_instance_valid() && r.get_name() == "Settings");
            let now = game_secs();
            if now >= at {
                godot_print!("[settings] no answer: reverting the display change");
                self.settings_keep_quiet(false, open);
            } else if open
                && (at - now).ceil() as i64 != self.settings.revert_shown
                && self.settings.tab == SettingsTab::Video
            {
                self.settings_rebuild();
            }
        }
        let Some((action, dev, slot)) = self.settings.capture else {
            return;
        };
        let Some(r) = prefs::take_captured() else {
            return;
        };
        self.settings.capture = None;
        let label = |id: &str| crate::logic::bindings::action_def(id).map_or("?", |d| d.label);
        let mut result: Result<Option<Assigned>, crate::logic::bindings::BindError> = Ok(None);
        match r {
            CaptureResult::Cancelled => self.settings.message = "Cancelled".into(),
            CaptureResult::Cleared => {
                let mut res = Ok(());
                prefs::update(|s| res = s.controls.clear(action, dev, slot));
                result = res.map(|()| None);
            }
            CaptureResult::Bound(b) => {
                let mut res = Ok(Assigned::Plain);
                prefs::update(|s| res = s.controls.assign(action, slot, b));
                result = res.map(Some);
                if let Ok(Some(Assigned::Swapped { other, gave })) = &result {
                    self.settings.message = match gave {
                        Some(g) => format!(
                            "{} was on '{}'; it now uses {}",
                            b.label(),
                            label(other),
                            g.label()
                        ),
                        None => format!("{} moved from '{}'", b.label(), label(other)),
                    };
                } else if result.is_ok() {
                    self.settings.message = format!("'{}' -> {}", label(action), b.label());
                }
            }
        }
        match &result {
            Err(e) => self.settings.message = format!("Can't do that: {e}"),
            Ok(None) if r == CaptureResult::Cleared => {
                self.settings.message = format!("'{}' slot cleared", label(action));
            }
            _ => {}
        }
        godot_print!("[settings] {}", self.settings.message);
        self.settings_rebuild();
    }
}
