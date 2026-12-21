//! Settings screen (title screen and pause menu): Audio (bus volumes, saved by the audio
//! director), Video (window mode, window scale, pixel-perfect scaling), Gameplay (screen shake,
//! hit-stop, damage numbers, chat bubbles, button prompts) and Controls (keyboard + gamepad
//! rebinding with conflict swapping and reset to defaults). Everything but audio is saved by
//! `nodes::prefs` (`logic::prefs::Settings`).

use std::collections::HashMap;

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{
    Button, CenterContainer, ColorRect, Control, HBoxContainer, HSlider, Label, PanelContainer,
    ScrollContainer, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use super::frontend::FrontScreen;
use crate::logic::audio::{Bus, ev};
use crate::logic::bindings::{ACTIONS, Assigned, Device, KEY_SLOTS, PAD_SLOTS};
use crate::logic::prefs::{LightingQuality, MAX_SCALE, PromptStyle, TrackerMode, WindowMode};
use crate::nodes::prefs::{self, CaptureResult};
use crate::nodes::{audio, glyphs, theme, ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub(super) enum SettingsTab {
    #[default]
    Audio,
    Video,
    Gameplay,
    Controls,
}

impl SettingsTab {
    const ALL: [SettingsTab; 4] = [
        SettingsTab::Audio,
        SettingsTab::Video,
        SettingsTab::Gameplay,
        SettingsTab::Controls,
    ];
    fn title(self) -> &'static str {
        match self {
            SettingsTab::Audio => "Audio",
            SettingsTab::Video => "Video",
            SettingsTab::Gameplay => "Gameplay",
            SettingsTab::Controls => "Controls",
        }
    }
}

/// Settings screen state on `Game`.
#[derive(Default)]
pub(super) struct SettingsState {
    pub tab: SettingsTab,
    pub message: String,
    /// Rebinding in progress: (action, device, slot).
    pub capture: Option<(&'static str, Device, usize)>,
    pub confirm_reset: bool,
    focus: String,
    widgets: HashMap<String, Gd<Control>>,
    /// Where "Back" goes.
    from_title: bool,
}

fn label(text: &str, variation: &str) -> Gd<Label> {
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

fn hbox(sep: i32) -> Gd<HBoxContainer> {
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

    fn settings_focus(&mut self, key: impl Into<String>) {
        self.settings.focus = key.into();
    }

    fn settings_widget(&mut self, key: String, w: Gd<Control>) {
        let gd = self.to_gd();
        let k = key.clone();
        w.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.settings.focus = k.clone());
        self.settings.widgets.insert(key, w);
    }

    pub(super) fn settings_rebuild(&mut self) {
        let gd = self.to_gd();
        self.settings.widgets.clear();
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
        dim.set_color(Color::from_rgba(0.02, 0.01, 0.05, 0.6));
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
        match self.settings.tab {
            SettingsTab::Audio => self.settings_audio(&mut body),
            SettingsTab::Video => self.settings_video(&mut body),
            SettingsTab::Gameplay => self.settings_gameplay(&mut body),
            SettingsTab::Controls => self.settings_controls(&mut body),
        }
        col.add_child(&body);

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
        prefs::cancel_capture();
        self.settings.capture = None;
        self.settings.confirm_reset = false;
        self.settings.message.clear();
        self.settings.focus.clear();
        if self.pause.as_ref().is_some_and(|p| p.in_settings) {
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
        pct.add_theme_color_override("font_color", theme::COL_DIM);
        let mut pct2 = pct.clone();
        slider.signals().value_changed().connect(move |v: f64| {
            pct2.set_text(&format!("{:.0}%", v * 100.0));
            on_change(v);
        });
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
                    f(g, d);
                    g.settings_focus(key2.clone());
                    g.settings_rebuild();
                });
        }
        row.add_child(&prev);
        row.add_child(&val);
        row.add_child(&next);
        body.add_child(&row);
        self.settings_widget(format!("{key}:prev"), prev.upcast());
        self.settings_widget(format!("{key}:val"), val.upcast());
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
                        Bus::Ui | Bus::Master => audio::play(ev::UI_MOVE),
                        _ => {}
                    }
                },
            );
        }
    }

    fn settings_video(&mut self, body: &mut Gd<VBoxContainer>) {
        let v = prefs::get().video;
        body.add_child(&label("Display", "HeaderLabel"));
        self.choice_row(body, "mode", "Window mode", v.mode.label(), |_, d| {
            prefs::update(|s| {
                let i = WindowMode::ALL
                    .iter()
                    .position(|m| *m == s.video.mode)
                    .unwrap_or(0) as i32;
                s.video.mode = WindowMode::ALL[(i + d).rem_euclid(3) as usize];
            });
        });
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
            |_, d| {
                prefs::update(|s| {
                    let n = i32::from(s.video.scale) - 1 + d;
                    s.video.scale = (n.rem_euclid(i32::from(MAX_SCALE)) + 1) as u8;
                });
            },
        );
        self.choice_row(
            body,
            "pixel",
            "Integer scaling",
            if v.pixel_perfect {
                "On (crisp)"
            } else {
                "Off (fill)"
            },
            |_, _| prefs::update(|s| s.video.pixel_perfect = !s.video.pixel_perfect),
        );
        self.choice_row(body, "lighting", "Lighting", v.lighting.label(), |_, d| {
            prefs::update(|s| {
                let all = LightingQuality::ALL;
                let i = all.iter().position(|q| *q == s.video.lighting).unwrap_or(2) as i32;
                s.video.lighting = all[(i + d).rem_euclid(all.len() as i32) as usize];
            });
        });
        let mut note = label(
            "Window size applies in windowed mode (limited to your screen).",
            "DimLabel",
        );
        note.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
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
            if g.damage_numbers { "On" } else { "Off" },
            |_, _| prefs::update(|s| s.gameplay.damage_numbers = !s.gameplay.damage_numbers),
        );
        body.add_child(&label("Interface", "HeaderLabel"));
        self.choice_row(
            body,
            "bubbles",
            "Chat bubbles",
            if g.chat_bubbles { "On" } else { "Off" },
            |_, _| prefs::update(|s| s.gameplay.chat_bubbles = !s.gameplay.chat_bubbles),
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
            if g.hints { "On" } else { "Off" },
            |_, _| prefs::update(|s| s.gameplay.hints = !s.gameplay.hints),
        );
        body.add_child(&label("Accessibility", "HeaderLabel"));
        self.choice_row(
            body,
            "colorblind",
            "Status colours",
            if g.colorblind {
                "Blue / orange"
            } else {
                "Green / red"
            },
            |_, _| prefs::update(|s| s.gameplay.colorblind = !s.gameplay.colorblind),
        );
        self.choice_row(
            body,
            "revive_toggle",
            "Revive",
            if g.revive_toggle {
                "Tap to toggle"
            } else {
                "Hold"
            },
            |_, _| prefs::update(|s| s.gameplay.revive_toggle = !s.gameplay.revive_toggle),
        );
        let mut preview = hbox(6);
        preview.add_child(&caption("Prompt preview", 150.0));
        preview.add_child(&glyphs::prompt_row("jump", "jump", theme::COL_TEXT));
        preview.add_child(&glyphs::prompt_row("attack", "slash", theme::COL_TEXT));
        preview.add_child(&glyphs::prompt_row("use_potion", "tonic", theme::COL_TEXT));
        body.add_child(&preview);
    }

    fn settings_controls(&mut self, body: &mut Gd<VBoxContainer>) {
        let gd = self.to_gd();
        let binds = prefs::get().controls;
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
                    theme::COL_DIM
                } else {
                    theme::COL_XP
                },
            );
            head.add_child(&c);
        }
        body.add_child(&head);

        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(0.0, 214.0));
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        let mut rows = VBoxContainer::new_alloc();
        rows.add_theme_constant_override("separation", 1);
        rows.set_h_size_flags(SizeFlags::EXPAND_FILL);
        for d in ACTIONS {
            let Some(b) = binds.get(d.id) else { continue };
            let mut row = hbox(4);
            let mut name = caption(d.label, 112.0);
            if d.required {
                name.add_theme_color_override("font_color", theme::COL_TEXT);
            }
            row.add_child(&name);
            for (dev, n) in [(Device::Keyboard, KEY_SLOTS), (Device::Gamepad, PAD_SLOTS)] {
                for slot in 0..n {
                    let bind = b.slots(dev)[slot];
                    let capturing = self.settings.capture == Some((d.id, dev, slot));
                    let mut btn = Button::new_alloc();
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
                        btn.add_theme_color_override("font_color", theme::COL_DIM);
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
            let reset = ui::button("Reset");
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
            all.add_theme_color_override("font_color", theme::COL_BAD);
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
