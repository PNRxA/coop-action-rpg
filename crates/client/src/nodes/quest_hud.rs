//! The tracked-quest widget: a compact list under the HUD's status row (top left) — the quest
//! name, the current step, and its objectives with progress (done ones dimmed and ticked).
//! Also a short centred banner for quest moments ("New quest", "Quest complete").
//!
//! HUD priority (docs/UI.md): the tracker shows in full when its quest changes, folds to the
//! quest name and the next step after [`FOLD_SECS`] (Settings -> Quest tracker: Auto), and
//! steps aside (hidden, banners still show) during boss fights, world events in the zone and
//! while a window is open (`set_suppressed`).

use godot::classes::control::MouseFilter;
use godot::classes::{CanvasLayer, Control, Label, VBoxContainer};
use godot::prelude::*;

use super::{banners, theme};
use crate::logic::banners::Place;

/// Top-left corner of the tracker (under the player frame and the status row).
const POS: Vector2 = Vector2::new(6.0, 76.0);
const WIDTH: f32 = 168.0;
/// Top of the quest banner, or lower under a tall stack of toasts.
const BANNER_Y: f32 = 116.0;
/// Seconds without a change before the tracker folds (Auto mode).
pub const FOLD_SECS: f32 = 12.0;
/// The same with the text at its largest, where it takes much of the view.
pub const FOLD_SECS_LARGEST: f32 = 6.0;

/// What the tracker shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tracked {
    pub quest: String,
    pub main: bool,
    pub step: String,
    /// (text, done, optional)
    pub lines: Vec<(String, bool, bool)>,
}

pub struct QuestHud {
    root: Gd<Control>,
    panel: Gd<godot::classes::PanelContainer>,
    list: Gd<VBoxContainer>,
    banner: Gd<Label>,
    sub: Gd<Label>,
    /// Ticks left in which the box is fitted to its new rows.
    settling: u8,
    shown: Option<Tracked>,
    /// One thing that fits while the quest leads too far up. Quiet, like the deed's line.
    meanwhile: Option<String>,
    /// The tracked deed's line. It changes often and quietly: it never unfolds the list.
    deed: Option<String>,
    visible: bool,
    /// Seconds since the tracked quest last changed.
    idle: f32,
    folded: bool,
    suppressed: bool,
    /// Something hangs in its place.
    covered: bool,
    mode: crate::logic::prefs::TrackerMode,
    /// Colour of finished lines (Settings -> Status colours) in the list as built.
    good: Color,
}

fn label(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    // Body text: the larger font with Settings -> Access -> Text size.
    l.set_theme_type_variation("BodyLabel");
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_outline_color", theme::COL_INK);
    l.add_theme_constant_override("outline_size", 2);
    crate::nodes::theme::text_shadow(&mut l);
    l.add_theme_constant_override("line_spacing", 1);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

impl QuestHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("QuestTracker");
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut panel = godot::classes::PanelContainer::new_alloc();
        panel.set_theme_type_variation("HudStrip");
        panel.set_position(POS);
        panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut list = VBoxContainer::new_alloc();
        list.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
        list.add_theme_constant_override("separation", 1);
        list.set_mouse_filter(MouseFilter::IGNORE);
        panel.add_child(&list);
        root.add_child(&panel);
        let mut banner = label("", theme::COL_ACCENT);
        banner.set_theme_type_variation("BannerLabel");
        banner.add_theme_font_size_override("font_size", theme::FONT);
        // Below the toast column, so a level-up and a new quest never stack.
        banner.set_position(Vector2::new(120.0, BANNER_Y));
        banner.set_size(Vector2::new(400.0, 14.0));
        banner.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        banner.set_visible(false);
        root.add_child(&banner);
        let mut sub = label("", theme::text());
        sub.set_theme_type_variation("BannerLabel");
        sub.set_position(Vector2::new(120.0, BANNER_Y + 14.0));
        sub.set_size(Vector2::new(400.0, 12.0));
        sub.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        sub.set_visible(false);
        root.add_child(&sub);
        super::display::yields(&mut panel.clone().upcast());
        for l in [&banner, &sub] {
            super::display::hang(&mut l.clone().upcast(), false);
        }
        layer.add_child(&root);
        Self {
            root,
            panel,
            list,
            banner,
            sub,
            settling: 0,
            shown: None,
            meanwhile: None,
            deed: None,
            visible: true,
            idle: 0.0,
            folded: false,
            suppressed: false,
            covered: false,
            mode: crate::logic::prefs::TrackerMode::Auto,
            good: theme::good(),
        }
    }

    /// Hides the tracker (not the banners) while something more important owns the screen.
    pub fn set_suppressed(&mut self, v: bool) {
        if v != self.suppressed {
            self.suppressed = v;
            self.update_panel_visibility();
        }
    }

    /// The tracker makes way for what hangs in its place (a treasure chart).
    pub fn set_covered(&mut self, v: bool) {
        if v != self.covered {
            self.covered = v;
            self.update_panel_visibility();
        }
    }

    /// Something more important owns the screen (the tracker, or what hangs in its place, is hidden).
    pub fn is_suppressed(&self) -> bool {
        self.suppressed
    }

    /// Keeps the banner under the toasts (their bottom edge at `toasts`).
    pub fn make_room(&mut self, toasts: Option<f32>) {
        let y = toasts.map_or(BANNER_Y, |b| BANNER_Y.max(b + 2.0));
        if self.banner.is_visible() && self.banner.get_position().y != y {
            let (a, b) = (self.banner.get_position().x, self.sub.get_position().x);
            self.banner.set_position(Vector2::new(a, y));
            self.sub.set_position(Vector2::new(b, y + 14.0));
        }
    }

    fn update_panel_visibility(&mut self) {
        let on = (self.shown.is_some() || self.deed.is_some())
            && !self.suppressed
            && !self.covered
            && self.mode != crate::logic::prefs::TrackerMode::Off;
        if on != self.panel.is_visible() {
            godot_print!("[quest-hud] tracker visible={on} (mode {:?})", self.mode);
        }
        self.panel.set_visible(on);
    }

    /// Whether the tracker is folded to the quest and its next step.
    pub fn folded(&self) -> bool {
        self.folded
    }

    /// Redraws the list when the tracked quest changes (and unfolds it).
    pub fn set(&mut self, t: Option<Tracked>) {
        if self.shown == t {
            return;
        }
        self.shown = t;
        if let Some(t) = &self.shown {
            let lines: Vec<&str> = t.lines.iter().map(|(l, _, _)| l.as_str()).collect();
            super::notices::log("tracker", &format!("{}: {}", t.quest, lines.join("; ")));
        }
        self.idle = 0.0;
        self.folded = false;
        self.rebuild();
    }

    /// The line of the deed kept in sight, under the quest.
    pub fn set_deed(&mut self, line: Option<String>) {
        if self.deed != line {
            if let Some(l) = &line {
                godot_print!("[deed] tracker: {l}");
            }
            self.deed = line;
            self.rebuild();
        }
    }

    /// What fits on the way to a quest that leads too far up (`logic/way.rs`).
    pub fn set_meanwhile(&mut self, line: Option<String>) {
        if self.meanwhile != line {
            if let Some(l) = &line {
                super::notices::log("tracker", &format!("On the way there: {l}"));
            }
            self.meanwhile = line;
            self.rebuild();
        }
    }

    fn rebuild(&mut self) {
        self.rebuild_quest();
        // (Folded in the largest letters there is no room to spare.)
        let room = !(self.folded && super::prefs::text_size() > 1);
        let way = self
            .meanwhile
            .as_ref()
            .filter(|_| room && self.shown.is_some());
        let way = way.map(|l| format!("On the way there: {l}"));
        for line in way.iter().chain(&self.deed) {
            let mut l = label(line, theme::dim());
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
            self.list.add_child(&l);
        }
    }

    fn rebuild_quest(&mut self) {
        for mut c in self.list.get_children().iter_shared() {
            // Out of the box at once: rows still in it would keep it as tall as they were.
            self.list.remove_child(&c);
            c.queue_free();
        }
        self.update_panel_visibility();
        // Shrink back to the content.
        self.panel.set_size(Vector2::ZERO);
        self.settling = 8;
        let folded = self.folded;
        if let Some(t) = &self.shown {
            let tag = if t.main { "" } else { "(side) " };
            let mut title = label(&format!("{tag}{}", t.quest), theme::COL_ACCENT);
            title.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            title.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
            self.list.add_child(&title);
            if folded {
                // Folded: the next open objective only.
                if let Some((text, _, _)) = t.lines.iter().find(|(_, done, opt)| !done && !opt) {
                    let mut l = label(&format!("- {text}"), theme::text());
                    l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
                    l.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
                    self.list.add_child(&l);
                }
                return;
            }
            let mut step = label(&t.step, theme::text());
            step.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            step.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
            self.list.add_child(&step);
            for (text, done, optional) in &t.lines {
                let mark = if *done { "+" } else { "-" };
                let color = if *done {
                    theme::good().darkened(0.2)
                } else if *optional {
                    theme::dim()
                } else {
                    theme::text()
                };
                let mut l = label(&format!("{mark} {text}"), color);
                l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
                l.set_custom_minimum_size(Vector2::new(WIDTH, 0.0));
                self.list.add_child(&l);
            }
        }
    }

    /// A centred two-line banner for a few seconds, when it is its turn.
    /// One at a time: "Quest complete" is read before "New quest" takes its place.
    pub fn banner(&mut self, title: &str, sub: &str, secs: f32) {
        banners::say(Place::Quest, title, sub, secs);
    }

    pub fn tick(&mut self, dt: f32) {
        use crate::logic::prefs::TrackerMode;
        let mode = crate::nodes::prefs::tracker_mode();
        if mode != self.mode {
            self.mode = mode;
            self.folded = false;
            self.rebuild();
        }
        if self.good != theme::good() {
            self.good = theme::good();
            self.rebuild();
        }
        // Wrapped rows know their height a frame or two after they are added; the box, made small
        // for them, doesn't always hear of it.
        if self.settling > 0 {
            self.settling -= 1;
            let want = self.panel.get_combined_minimum_size();
            if (self.panel.get_size() - want).length() > 0.5 {
                self.panel.set_size(want);
            }
        }
        // (What changed is still to be read once it is back.)
        if self.panel.get_modulate().a > 0.5 {
            self.idle += dt;
        }
        let after = if super::prefs::text_size() > 1 {
            FOLD_SECS_LARGEST
        } else {
            FOLD_SECS
        };
        let fold = mode == TrackerMode::Auto && self.idle > super::notices::secs(after);
        if fold != self.folded {
            self.folded = fold;
            self.rebuild();
        }
        // (Behind a dialogue or a menu it waits.)
        let mut both = [&mut self.banner, &mut self.sub];
        if let Some(b) = banners::tick(Place::Quest, &mut both, dt, self.visible) {
            if !b.again {
                super::notices::log("banner", &format!("{}: {}", b.title, b.sub));
            }
            self.banner.set_text(&b.title);
            self.sub.set_text(&b.sub);
            theme::fit_banner(&mut self.banner, 400.0);
            theme::fit_banner(&mut self.sub, 400.0);
            self.banner.set_visible(true);
            self.sub.set_visible(!b.sub.is_empty());
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        if v != self.visible {
            self.visible = v;
            self.root.set_visible(v);
        }
    }

    /// Whether the tracker panel is on screen (its layer shown and the panel not suppressed).
    pub fn tracker_on_screen(&self) -> bool {
        self.visible && self.panel.is_visible()
    }

    pub fn shown(&self) -> Option<&Tracked> {
        self.shown.as_ref()
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
