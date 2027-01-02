//! Onboarding in play and the Help pages (data: `logic/hints.rs`).
//!
//! - **Hint cards**: the first time a system becomes relevant (a skill point to spend, a
//!   resource node in reach, a relic slot, a waypoint, the mirror, the Sounding well, a world
//!   event announced, another player nearby) a small "Tip" box shows at the right edge of the
//!   view, under the zone name or the party list, away from the fight (`nodes::display` docks
//!   it), and out of the way while the player walks under it. Once per character (saved in `Character::hints`), long enough to read, gone early
//!   when the player does what it says ([`Game::hint_deeds`]). Never during a boss fight, a
//!   dialogue, a menu or a window: a card that is up then hides and its time stops. One at a
//!   time with a gap between. Settings -> Gameplay -> First-time hints turns them off. It
//!   takes no input and play never stops for it.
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
use crate::logic::hints::{self, CARD_EVERY, CARD_GAP, Duck, HINTS, Hint};
use crate::nodes::{display, glyphs, prefs, theme, ui};

/// Card width: room for four or five words a line, and at 150 % still clear of the middle.
const CARD_W: f32 = 148.0;
const FADE_IN: f32 = 0.25;
const FADE_OUT: f32 = 0.6;
/// A card stays this long even if the player does what it says at once.
const MIN_SECS: f32 = 1.5;
/// Standing still this long is stopping somewhere (hints about places).
const STAND_SECS: f32 = 0.4;
/// No new card this soon after a blow given or taken.
const CALM_SECS: f32 = 3.0;

/// Another musician this near plays with us (px).
const MUSIC_NEAR: f32 = 240.0;

/// The card on screen.
struct Card {
    hint: &'static Hint,
    root: Gd<PanelContainer>,
    body: Gd<Label>,
    /// "More in Help": the first line to go where room is short.
    more: Gd<Label>,
    /// Seconds shown, and left (neither runs while it is hidden).
    shown: f32,
    left: f32,
    /// 0 (hidden) to 1, for the fade.
    level: f32,
    duck: Duck,
    ducked: bool,
    /// [`Game::hint_deeds`] last tick; `done` once it rose.
    deeds: u32,
    done: bool,
    /// `prefs::epoch` its key names were written for.
    epoch: u32,
    /// The zone it came up in.
    zone: String,
    /// UI tour: up whatever else is on screen, until it is cleared.
    forced: bool,
}

/// Hint card state on `Game`.
#[derive(Default)]
pub(super) struct HintState {
    card: Option<Card>,
    /// Seconds until the next card may come.
    gap: f32,
    /// Seconds the player has been standing still.
    stood: f32,
    /// Seconds since the last card came up.
    since: f32,
    /// Another player held an instrument close by while we held ours (the card about the beat waits
    /// for a moment when cards may show).
    duet: bool,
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

/// The hint's text for the device in use.
fn text(h: &Hint) -> &'static str {
    let pad = prefs::prompt_device() == Device::Gamepad;
    h.text_for(pad, prefs::prompt_how("aim"), prefs::pad_is_half())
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
        let quests = &self.character.quests;
        // The quest that wants more of them stands still until somebody rests.
        if !s.quests.dry.is_empty() {
            due.push("fallen");
        }
        if self.weapon_class().is_some_and(|c| c.is_ranged()) {
            due.push("ranged");
        }
        if self.weapon_class().is_some_and(|c| c.is_magic()) {
            due.push("magic");
        }
        // The first one, just met (or brought along from another character).
        if s.player.bind().companion().is_some() {
            due.push("companion_met");
        }
        // (The first two quests lead to the Skills page themselves; who has spent one knows.)
        let to_skills = ["first_light", "moss_and_teeth"]
            .iter()
            .any(|q| quests.is_active(q));
        let knows = self.character.skills.spent_any();
        if self.character.skills.unspent_total() > 0 && !to_skills && !knows {
            due.push("skill_point");
        }
        let feet = s.player.bind().feet();
        if s.remotes
            .values()
            .any(|r| (r.bind().feet() - feet).length() < 96.0)
        {
            due.push("player_near");
        }
        due.extend(self.charts_hints(s));
        due.extend(self.lamps_hint(s));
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
        match s.zone.felt.pull {
            -1 => due.push("hollow_light"),
            1 => due.push("hollow_heavy"),
            _ => {}
        }
        // (After a try that was lost: in a boss fight no card comes up.)
        if s.enc.sheet_met && !self.character.bosses_defeated.contains("caretaker") {
            due.push("great_sheet");
        }
        if let Some(d) = s.zone.props.as_ref().and_then(|p| p.daylight()) {
            let feet = s.player.bind().feet();
            let near = |at: crate::logic::math::V2| (at - feet).length() < 80.0;
            if d.day.lamps().iter().any(|l| l.capped() && near(l.at)) {
                due.push("lamp_capped");
            }
            if d.day.lamps().iter().any(|l| l.wakes(feet)) {
                due.push("wakelamp");
            } else if d.dust_near(feet) {
                due.push("dust_light");
            }
        }
        if Self::mini_sleeps_near(s) {
            due.push("mini_asleep");
        }
        // Places tell about themselves to whoever stops there, not in passing.
        let prompt = if self.hint.stood > STAND_SECS {
            s.zone.prompt.unwrap_or_default()
        } else {
            ""
        };
        if self.hint.stood > STAND_SECS && s.interact.of(Source::Node).is_some() {
            due.push("profession_node");
        }
        if prompt.contains("waypoint") {
            due.push("waypoint");
        }
        // Several foes down here: what brings them back (and what doesn't).
        let fallen = s.enemies.values().filter(|e| {
            let e = e.bind();
            !e.stands() && !e.brain().summon_only && !e.is_boss()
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
        if prompt.contains("the Low Line") || s.giant.here() && prompt.contains("the bell") {
            due.push("giant");
        }
        if prompt.contains("to the Low Lamp") {
            due.push("giant_light");
        }
        if prompt.contains("turn the winch") {
            due.push("giant_winch");
        }
        if prompt.contains("lodging door") || prompt.contains("furnishing cart") {
            due.push("lodging");
        }
        if s.lodging.in_own() {
            due.push("decorating");
        }
        if s.coop.wev.announced() {
            due.push("world_event");
        }
        if self.hint.duet && self.character.music.at_hand().is_some() {
            due.push("music_beat");
        }
        // They have opened: else the first one paid says "glints" to somebody who never heard of them.
        let ch = &self.character.challenges;
        if !quests.onboarding(crate::logic::quests::quests())
            && !(ch.daily.is_empty() && ch.weekly.is_empty())
        {
            due.push("challenges");
        }
        // Last: it waits until there is nothing else to say.
        if self.character.music.at_hand().is_some() && s.music.playing().is_none() {
            due.push("instrument");
        }
        due
    }

    /// Counts what the player did of the things hint `id` tells about: when it rises, the
    /// card has done its job. (0 for hints without such a thing: deep water, the tide bell, hollows, light.)
    fn hint_deeds(&self, s: &Session, id: &str) -> u32 {
        let any = |on: &[bool]| u32::from(on.iter().any(|b| *b));
        let pressed = crate::nodes::hands::pressed;
        match id {
            // Falls with every point earned, rises with every point spent.
            "skill_point" => u32::MAX - self.character.skills.unspent_total(),
            "companion_met" => s.companions.pets,
            "chart_scrap" => self.character.charts.done + u32::from(s.charts.in_hand()),
            "chart_hand" => s.charts.probes,
            "chart_friend" => any(&[s.charts.in_hand()]),
            "dead_lamp" => self.character.lamps.mended.len() as u32,
            "relic_slot" => self.character.kit.relics.len() as u32,
            "profession_node" => any(&[s.prof.busy()]),
            // A quiver or so: long enough to read the card between shots.
            "ranged" => s.ranged.loosed() / 6,
            "magic" => s.magic.casts() / 6,
            "waypoint" => {
                s.zone.progress.waypoints.len() as u32 + any(&[s.zone.waypoint_menu_open()])
            }
            "fallen" => any(&[s.zone.resting.is_some()]),
            "mirror" => any(&[self.dressing_is_open()]),
            "sounding" => any(&[s.zone.titled_menu_open()]),
            "trials" => any(&[s.zone.titled_menu_open(), s.trials.room.is_some()]),
            "giant" => any(&[s.zone.titled_menu_open(), s.giant.fights()]),
            "giant_light" => any(&[s.giant.carried_by(s.me()).is_some()]),
            "giant_winch" => any(&[s.giant.turning.is_some()]),
            "trial_lantern" => any(&[s.trials.carrying(s.my_id)]),
            "world_event" => any(&[s.coop.wev.running_here(), s.coop.window.is_some()]),
            "player_near" => any(&[
                s.coop.window_on_screen(),
                s.social.inspect_open(),
                s.social.wheel_is_open(),
                pressed("ping"),
            ]),
            "lodging" => any(&[s.lodging.here.is_some(), s.lodging.window_kind().is_some()]),
            "decorating" => any(&[s.lodging.edit.is_some()]),
            "challenges" => self.challenges_pages_opened(),
            "instrument" => any(&[s.music.playing().is_some()]),
            "music_beat" => any(&[s.music.beat_now().is_some()]),
            _ => 0,
        }
    }

    /// Every physics tick of a session (after the HUD visibility is decided).
    pub(super) fn hints_tick(&mut self, s: &mut Session, busy: bool, dt: f32) {
        self.hint.since += dt;
        self.hint.stood = if s.player.bind().velocity().x.abs() < 5.0 {
            self.hint.stood + dt
        } else {
            0.0
        };
        if s.music.playing().is_some() && !self.hint.duet {
            let feet = s.player.bind().feet();
            self.hint.duet = s.music.band.others.keys().any(|id| {
                s.remotes
                    .get(id)
                    .is_some_and(|r| (r.bind().feet() - feet).length() < MUSIC_NEAR)
            });
        }
        if let Some(mut c) = self.hint.card.take() {
            // The other player has gone on: nothing to say about them now.
            if c.hint.id == "player_near" && s.remotes.is_empty() && !c.forced {
                c.done = true;
            }
            if c.zone.is_empty() {
                c.zone.clone_from(&s.zone.zone_id);
            }
            if c.zone != s.zone.zone_id && hints::of_a_place(c.hint.id) && !c.forced {
                godot_print!("[hint] left behind: {}", c.hint.id);
                let (shown, total) = (c.shown, c.shown + c.left);
                self.character.hints.cut_short(c.hint.id, shown, total);
                self.hint.card = Some(c);
                self.hints_clear();
                self.hint.gap = CARD_GAP;
                return;
            }
            let deeds = self.hint_deeds(s, c.hint.id);
            if deeds > c.deeds && !c.done && !c.forced {
                c.done = true;
                godot_print!("[hint] done {}", c.hint.id);
            }
            c.deeds = deeds;
            // Hidden, its time standing still, while something more important is up or the
            // player is where it sits (it stays laid out then, to know when they left).
            c.root.set_visible(!busy || c.forced);
            c.more.set_visible(display::tip_squeeze() < 2);
            let body = s.player.bind().hurtbox();
            // (Its place and size are right from the third tick on.)
            let ducked = c.shown > 0.03
                && !c.forced
                && display::tip_and(body).is_some_and(|[card, body]| c.duck.tick(&body, &card, dt));
            if ducked != c.ducked {
                c.ducked = ducked;
                godot_print!(
                    "[hint] {} the player",
                    if ducked { "off" } else { "clear of" }
                );
            }
            if busy && !c.forced || display::tip_settling() {
                c.level = 0.0;
            } else if ducked {
                c.level = (c.level - dt / FADE_IN).max(0.0);
            } else {
                c.level = (c.level + dt / FADE_IN).min(1.0);
                c.shown += dt;
                c.left -= dt;
                if c.done && c.shown >= MIN_SECS {
                    c.left = c.left.min(FADE_OUT);
                }
            }
            if c.done && c.level <= 0.0 {
                c.left = 0.0;
            }
            if c.epoch != prefs::epoch() {
                // A key was changed, or the player took up the gamepad / the keyboard.
                c.epoch = prefs::epoch();
                c.body.set_text(&render(text(c.hint)));
            }
            let a = c.level.min(c.left / FADE_OUT).clamp(0.0, 1.0);
            c.root.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            let over = c.left <= 0.0 || !prefs::hints_on();
            self.hint.card = Some(c);
            if over {
                self.hints_clear();
                self.hint.gap = CARD_GAP.max(CARD_EVERY - self.hint.since);
            }
            return;
        }
        self.hint.gap -= dt;
        if busy || self.hint.gap > 0.0 || !prefs::hints_on() || self.opts.bot || self.tour.is_some()
        {
            return;
        }
        // A level-up is announced first: its banner reaches into the card's column at 150 %, and
        // "a skill point!" comes with every one.
        if !s.skills.toasts.texts().is_empty() {
            return;
        }
        let mut due = self.hints_due(s);
        // In a fight nobody reads (but for what the water is about to do).
        if s.time - s.combat.last_fight_t < CALM_SECS {
            due.retain(|h| {
                matches!(
                    *h,
                    "tide" | "tide_bell" | "hollow_light" | "hollow_heavy" | "wakelamp"
                )
            });
        }
        let Some(h) = hints::next_card(&self.character.hints, due.iter().copied()) else {
            return;
        };
        self.character.hints.mark(h.id);
        self.save_character_soon();
        godot_print!("[hint] {}", h.id);
        let deeds = self.hint_deeds(s, h.id);
        self.hint.since = 0.0;
        self.hint_card(h, deeds, false);
    }

    fn hint_card(&mut self, hint: &'static Hint, deeds: u32, forced: bool) {
        self.hints_clear();
        let said = format!("{}: {}", hint.title, render(text(hint)));
        crate::nodes::notices::log("tip", &said);
        let mut root = PanelContainer::new_alloc();
        root.set_name("HintCard");
        root.set_theme_type_variation("HintPanel");
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        // (Faded in by the tick; placed by `nodes::display`.)
        root.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.0));
        root.set_custom_minimum_size(Vector2::new(CARD_W, 0.0));
        let mut col = VBoxContainer::new_alloc();
        col.set_mouse_filter(MouseFilter::IGNORE);
        col.add_theme_constant_override("separation", theme::SP_S);
        let line = |text: &str, variation: &str| {
            let mut l = label(text, variation);
            l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_mouse_filter(MouseFilter::IGNORE);
            l
        };
        col.add_child(&line(&format!("Tip: {}", hint.title), "HintLabel"));
        let mut body = line(&render(text(hint)), "");
        theme::tip_text(&mut body);
        col.add_child(&body);
        let more = line("More in Help (pause menu)", "DimLabel");
        col.add_child(&more);
        root.add_child(&col);
        if let Some(layer) = &mut self.ui_layer {
            layer.add_child(&root);
        }
        display::set_tip(Some(root.clone().upcast()));
        crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
        self.hint.card = Some(Card {
            hint,
            root,
            body,
            more,
            shown: 0.0,
            left: crate::nodes::notices::secs(hints::card_secs(hint.text)),
            level: 0.0,
            duck: Duck::default(),
            ducked: false,
            deeds,
            done: false,
            epoch: prefs::epoch(),
            zone: String::new(),
            forced,
        });
    }

    /// Drops the card (session ended).
    pub(super) fn hints_clear(&mut self) {
        if let Some(mut c) = self.hint.card.take() {
            c.root.queue_free();
            display::set_tip(None);
        }
    }

    /// Shows the card for `id` now, without marking it seen (the console's `hint`). `forced`
    /// (UI tour): whatever else is on screen.
    pub(super) fn hints_show(&mut self, id: &str, forced: bool) {
        if let Some(h) = hints::hint(id) {
            // (`deeds` is right from the first tick on.)
            self.hint_card(h, u32::MAX, forced);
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
                self.help_topics().get(i).copied().unwrap_or("?")
            );
            self.help_rebuild();
        }
    }

    /// Topics: the hint topics, then Controls.
    fn help_topics(&self) -> Vec<&'static str> {
        let mut t = hints::topics();
        if !self.online_offered() {
            t.retain(|t| *t != hints::WITH_FRIENDS);
        }
        t.push("Controls");
        t
    }

    fn help_text(topic: &str) -> String {
        if topic == "Controls" {
            let dev = prefs::prompt_device();
            let mut out = format!(
                "[color=#{}]Current bindings ({}). Change them in Settings -> Controls.[/color]\n",
                hex(theme::dim()),
                match dev {
                    Device::Keyboard => "keyboard",
                    Device::Gamepad => "gamepad",
                }
            );
            // (The note keys are drawn on the instrument's own strip.)
            for a in ACTIONS.iter().filter(|a| !a.id.starts_with("note_")) {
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
                render(text(h))
            ));
        }
        out
    }

    fn help_rebuild(&mut self) {
        let gd = self.to_gd();
        let topics = self.help_topics();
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
