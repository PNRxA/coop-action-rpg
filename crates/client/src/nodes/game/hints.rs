//! Onboarding in play and the Help pages (data: `logic/hints.rs`).
//!
//! - **Hint cards**: the first time a system becomes relevant (a skill point to spend, a
//!   resource node in reach, a relic slot, a waypoint, the mirror, the Sounding well, a world
//!   event announced, another player nearby) a small card shows above the interaction prompt
//!   for a few seconds, once per character (saved in `Character::hints`). Never during a boss
//!   fight, a dialogue, a menu or a window; one at a time with a gap between. Settings ->
//!   Gameplay -> First-time hints turns them off. No modal: play never stops for a hint.
//! - **Help** (pause menu): every hint by topic, plus a controls reference built from the
//!   current bindings for the device in use.

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{
    Button, ColorRect, Control, HBoxContainer, Label, PanelContainer, RichTextLabel,
    ScrollContainer, VBoxContainer,
};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::bindings::{ACTIONS, Device};
use crate::logic::hints::{self, CARD_GAP, CARD_SECS, HINTS, Hint};
use crate::nodes::{glyphs, prefs, theme, ui};

/// Card width and where its bottom edge sits (just above the interaction prompt).
const CARD_W: f32 = 300.0;
const CARD_BOTTOM: f32 = 292.0;

/// Hint card state on `Game`.
#[derive(Default)]
pub(super) struct HintState {
    card: Option<Gd<Control>>,
    /// Seconds the card has left; then the gap before the next.
    left: f32,
    gap: f32,
    /// The Help screen is open (from the pause menu).
    pub help_open: bool,
    help_topic: usize,
}

/// `{action}` -> the binding for the device in use ("[G]", "[LB]").
pub(super) fn render(text: &str) -> String {
    hints::render(text, |a| {
        ACTIONS
            .iter()
            .any(|d| d.id == a)
            .then(|| prefs::key_label(a))
    })
}

/// `rrggbb` for BBCode colours.
fn hex(c: Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b))
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

impl Game {
    /// Which hints' moments have come (priority order).
    fn hints_due(&self, s: &Session) -> Vec<&'static str> {
        use crate::logic::interact::Source;
        let mut due = Vec::new();
        if s.coop.wev.announced() {
            due.push("world_event");
        }
        let feet = s.player.bind().feet();
        if s.remotes
            .values()
            .any(|r| (r.bind().feet() - feet).length() < 96.0)
        {
            due.push("player_near");
        }
        if self.character.skills.unspent_total() > 0 {
            due.push("skill_point");
        }
        if s.interact.of(Source::Node).is_some() {
            due.push("profession_node");
        }
        // A relic in the bag and a slot to wear it in.
        if self.character.relic_slots() > 0
            && self.character.bag.iter().any(|(_, it)| {
                it.def()
                    .is_some_and(|d| matches!(d.kind, crate::logic::items::ItemKind::Relic(_)))
            })
        {
            due.push("relic_slot");
        }
        if s.zone.wet.swimming {
            due.push("tide");
        }
        if s.zone.wet.bell_at.is_some_and(|t| s.time - t < 4.0) {
            due.push("tide_bell");
        }
        let prompt = s.zone.prompt.unwrap_or_default();
        if prompt.contains("waypoint") {
            due.push("waypoint");
        }
        // Several foes down here: what brings them back (and what doesn't).
        let fallen = s.enemies.values().filter(|e| {
            let e = e.bind();
            !e.alive() && !e.brain().summon_only && !e.is_boss()
        });
        if s.sounding.room.is_none() && s.trials.room.is_none() && fallen.count() >= 4 {
            due.push("fallen");
        }
        if prompt.contains("mirror") {
            due.push("mirror");
        }
        if prompt.contains("Sounding") {
            due.push("sounding");
        }
        if prompt.contains("Trial Gate") || prompt.contains("trial bell") {
            due.push("trials");
        }
        if s.interact.of(Source::Trial).is_some() {
            due.push("trial_lantern");
        }
        if prompt.contains("lodging door") || prompt.contains("furnishing cart") {
            due.push("lodging");
        }
        if s.lodging.in_own() {
            due.push("decorating");
        }
        due
    }

    /// Every physics tick of a session (after the HUD visibility is decided).
    pub(super) fn hints_tick(&mut self, s: &mut Session, busy: bool, dt: f32) {
        let st = &mut self.hint;
        if let Some(card) = &mut st.card {
            st.left -= dt;
            // Fades over its last second; hidden while something more important is up.
            let a = st.left.clamp(0.0, 1.0);
            card.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, if busy { 0.0 } else { a }));
            if st.left <= 0.0 || !prefs::hints_on() {
                card.queue_free();
                st.card = None;
                st.gap = CARD_GAP;
            }
            return;
        }
        st.gap -= dt;
        if busy || st.gap > 0.0 || !prefs::hints_on() || self.opts.bot || self.tour.is_some() {
            return;
        }
        let due = self.hints_due(s);
        let Some(h) = hints::next_card(&self.character.hints, due.iter().copied()) else {
            return;
        };
        self.character.hints.mark(h.id);
        self.save_character();
        godot_print!("[hint] {}", h.id);
        let card = self.hint_card(h);
        self.hint.card = Some(card);
        self.hint.left = CARD_SECS;
    }

    fn hint_card(&mut self, h: &Hint) -> Gd<Control> {
        let mut root = Control::new_alloc();
        root.set_name("HintCard");
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("HintPanel");
        panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", theme::SP_S);
        let mut title = label(h.title, "HintLabel");
        title.set_mouse_filter(MouseFilter::IGNORE);
        col.add_child(&title);
        let mut body = label(&render(h.text), "");
        body.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        body.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        body.set_custom_minimum_size(Vector2::new(CARD_W - 12.0, 0.0));
        body.set_mouse_filter(MouseFilter::IGNORE);
        col.add_child(&body);
        let mut more = label("More in Help (pause menu)", "DimLabel");
        more.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
        more.set_mouse_filter(MouseFilter::IGNORE);
        col.add_child(&more);
        panel.add_child(&col);
        root.add_child(&panel);
        if let Some(layer) = &mut self.ui_layer {
            layer.add_child(&root);
        }
        panel.reset_size();
        let size = panel.get_combined_minimum_size();
        panel.set_position(Vector2::new(
            ((640.0 - CARD_W) / 2.0).round(),
            (CARD_BOTTOM - size.y).round(),
        ));
        panel.set_size(Vector2::new(CARD_W, size.y));
        crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
        root
    }

    /// Drops the card (session ended).
    pub(super) fn hints_clear(&mut self) {
        if let Some(mut c) = self.hint.card.take() {
            c.queue_free();
        }
        self.hint.left = 0.0;
    }

    /// Test hook (UI tour): shows the card for `id` now, without marking it seen.
    pub(super) fn hints_show(&mut self, id: &str) {
        self.hints_clear();
        if let Some(h) = hints::hint(id) {
            let card = self.hint_card(h);
            self.hint.card = Some(card);
            self.hint.left = CARD_SECS;
        }
    }

    // -- Help ---------------------------------------------------------------------------------

    /// Opens Help from the pause menu (the pause panel hides meanwhile, like Settings).
    pub(super) fn open_help(&mut self) {
        if let Some(p) = &mut self.pause {
            p.in_help = true;
            p.hide_panel(true);
        }
        self.hint.help_open = true;
        self.help_rebuild();
        godot_print!("[ui] help opened");
    }

    pub(super) fn help_back(&mut self) {
        self.hint.help_open = false;
        self.clear_ui();
        if let Some(p) = &mut self.pause {
            p.in_help = false;
        }
        self.pause_settings_closed();
        godot_print!("[ui] help closed");
    }

    pub(super) fn help_set_topic(&mut self, i: usize) {
        if self.hint.help_topic != i {
            self.hint.help_topic = i;
            godot_print!(
                "[ui] help topic {}",
                Self::help_topics().get(i).copied().unwrap_or("?")
            );
            self.help_rebuild();
        }
    }

    /// Topics: the hint topics, then Controls.
    fn help_topics() -> Vec<&'static str> {
        let mut t = hints::topics();
        t.push("Controls");
        t
    }

    fn help_text(topic: &str) -> String {
        if topic == "Controls" {
            let dev = prefs::prompt_device();
            let mut out = format!(
                "[color=#{}]Current bindings ({}). Change them in Settings -> Controls.[/color]\n",
                hex(theme::COL_DIM),
                match dev {
                    Device::Keyboard => "keyboard",
                    Device::Gamepad => "gamepad",
                }
            );
            for a in ACTIONS {
                out.push_str(&format!(
                    "{}  [color=#{}]{}[/color]\n",
                    a.label,
                    hex(theme::COL_KEY),
                    prefs::key_label(a.id)
                ));
            }
            return out;
        }
        let mut out = String::new();
        for h in HINTS.iter().filter(|h| h.topic == topic) {
            out.push_str(&format!(
                "[color=#{}]{}[/color]\n{}\n\n",
                hex(theme::COL_HINT),
                h.title,
                render(h.text)
            ));
        }
        out
    }

    fn help_rebuild(&mut self) {
        let gd = self.to_gd();
        let topics = Self::help_topics();
        let sel = self.hint.help_topic.min(topics.len() - 1);
        let mut root = Control::new_alloc();
        root.set_name("Help");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_size(Vector2::new(640.0, 360.0));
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
        col.add_theme_constant_override("separation", theme::SP_M);
        col.add_child(&label("Help - How to play", "TitleLabel"));
        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", theme::SP_L);
        body.set_v_size_flags(SizeFlags::EXPAND_FILL);
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", theme::SP_XS);
        list.set_custom_minimum_size(Vector2::new(120.0, 0.0));
        let mut buttons: Vec<Gd<Button>> = Vec::new();
        for (i, t) in topics.iter().enumerate() {
            let mut b = ui::button(t);
            theme::set_row(&mut b, i == sel);
            b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
            b.set_custom_minimum_size(Vector2::new(120.0, 16.0));
            b.signals()
                .focus_entered()
                .connect_other(&gd, move |g: &mut Self| g.help_set_topic(i));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.help_set_topic(i));
            list.add_child(&b);
            buttons.push(b);
        }
        let back = ui::button("Back");
        back.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.help_back());
        list.add_child(&back);
        body.add_child(&list);
        let mut side = PanelContainer::new_alloc();
        side.set_theme_type_variation("InsetPanel");
        side.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        let mut rt = RichTextLabel::new_alloc();
        rt.set_use_bbcode(true);
        rt.set_fit_content(true);
        rt.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        rt.set_h_size_flags(SizeFlags::EXPAND_FILL);
        rt.set_custom_minimum_size(Vector2::new(430.0, 0.0));
        rt.add_theme_font_size_override("normal_font_size", theme::FONT_SMALL);
        rt.add_theme_constant_override("line_separation", 2);
        rt.set_text(&Self::help_text(topics[sel]));
        scroll.add_child(&rt);
        side.add_child(&scroll);
        body.add_child(&side);
        col.add_child(&body);
        let mut footer = HBoxContainer::new_alloc();
        footer.add_child(&glyphs::ui_prompt(false, "back"));
        let mut note = label(
            "  Hints show once per character the first time something new comes up.",
            "DimLabel",
        );
        note.set_h_size_flags(SizeFlags::EXPAND_FILL);
        footer.add_child(&note);
        col.add_child(&footer);
        panel.add_child(&col);
        root.add_child(&panel);
        self.set_ui(root);
        if let Some(mut b) = buttons.get(sel).cloned() {
            b.call_deferred("grab_focus", &[]);
        }
    }
}
