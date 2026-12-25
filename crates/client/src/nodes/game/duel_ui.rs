//! What a duel looks like off the ground: the menu of two who stand face to face (trade, or a duel
//! and its rules), the card of a challenge at the right edge, and what the strip on the HUD says.

use coop_protocol::{DuelRules, PlayerId};
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{Button, Control, HBoxContainer, Input, Label, PanelContainer, VBoxContainer};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::coop::hint_line;
use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::duel::{self, OUTSIDE_SECS, Phase};
use crate::logic::trade;
use crate::nodes::duel_hud::{Side, View};
use crate::nodes::{audio, hands, speech, theme};

/// Where the menu and the card stand: at the right edge, under the party list.
const X: f32 = 640.0 - 190.0 - theme::SCREEN_MARGIN;
const Y: f32 = 128.0;
const W: f32 = 190.0;
/// Standing still this long before the card takes keys.
const ARM_SECS: f32 = 0.35;
const STILL_SPEED: f32 = 5.0;

/// A row of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Row {
    Trade,
    Duel,
    GiveUp,
    Goal,
    Rounds,
    Even,
    Ask,
}

pub(super) struct Menu {
    pub(super) who: PlayerId,
    name: String,
    root: Gd<Control>,
    rows: Vec<(Row, Gd<Button>)>,
    sel: usize,
    /// The page with the rules, and its line that explains them.
    pub(super) rules: bool,
    about: Option<Gd<Label>>,
}

impl Menu {
    pub(super) fn free(mut self) {
        self.root.queue_free();
    }
}

fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

fn wrapped(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    theme::body_text(&mut l);
    l.set_text(text);
    l.add_theme_color_override("font_color", color);
    l.set_autowrap_mode(AutowrapMode::WORD_SMART);
    l.set_custom_minimum_size(Vector2::new(W - 16.0, 0.0));
    l
}

fn frame() -> (Gd<Control>, Gd<PanelContainer>, Gd<VBoxContainer>) {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    root.set_mouse_filter(MouseFilter::IGNORE);
    theme::apply(&mut root);
    let mut panel = PanelContainer::new_alloc();
    panel.set_position(Vector2::new(X, Y));
    panel.set_custom_minimum_size(Vector2::new(W, 0.0));
    let mut col = VBoxContainer::new_alloc();
    col.add_theme_constant_override("separation", 3);
    panel.add_child(&col);
    root.add_child(&panel);
    (root, panel, col)
}

/// What a row of the rules says now.
fn rule(r: DuelRules, row: Row) -> (&'static str, &'static str) {
    match row {
        Row::Goal if r.hits => ("Until", "12 hits"),
        Row::Goal => ("Until", "the last light"),
        Row::Rounds if r.best_of >= 3 => ("Rounds", "best of 3"),
        Row::Rounds => ("Rounds", "one"),
        Row::Even if r.even => ("Even footing", "on"),
        _ => ("Even footing", "off"),
    }
}

fn about(r: DuelRules) -> &'static str {
    if r.even && r.hits {
        "A hard blow counts up to two. Gear, levels, skills and assists don't count."
    } else if r.hits {
        "A hard blow counts up to two. Speed, reach and moves from gear count too."
    } else if r.even {
        "Gear, levels, skills and assists don't count. Nobody loses or gains anything."
    } else {
        "Better gear counts, within reason. Nobody loses or gains anything."
    }
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Face to face
    // -----------------------------------------------------------------------------------------

    /// Up next to a player, or their row in the Party window. (`rules`: straight to the rules.)
    pub(super) fn duel_menu_open(&mut self, s: &mut Session, who: PlayerId, rules: bool) {
        s.coop.duel.close_menu();
        if !s.remotes.contains_key(&who) {
            return;
        }
        let name = s.remote_name(who);
        let (root, _panel, mut col) = frame();
        let mut title = Label::new_alloc();
        title.set_text(&if rules {
            format!("A duel with {name}")
        } else {
            name.clone()
        });
        title.set_theme_type_variation("HeaderLabel");
        title.set_clip_text(true);
        title.set_custom_minimum_size(Vector2::new(W - 16.0, 14.0));
        speech::title(&mut title);
        col.add_child(&title);
        let r = s.coop.duel.rules;
        let rows: Vec<(Row, String)> = if rules {
            [Row::Goal, Row::Rounds, Row::Even]
                .into_iter()
                .map(|row| {
                    let (what, now) = rule(r, row);
                    (row, format!("{what}: {now}"))
                })
                .chain([(Row::Ask, "Ask for a duel".to_owned())])
                .collect()
        } else if s.coop.duel.live().is_some_and(|d| d.them == who) {
            vec![(Row::GiveUp, "Give up the duel".to_owned())]
        } else {
            vec![
                (Row::Trade, "Trade".to_owned()),
                (Row::Duel, "Friendly duel...".to_owned()),
            ]
        };
        let gd = self.to_gd();
        let mut buttons = Vec::new();
        for (i, (row, text)) in rows.into_iter().enumerate() {
            let mut b = crate::nodes::ui::button(&text);
            b.set_text_alignment(HorizontalAlignment::LEFT);
            b.set_custom_minimum_size(Vector2::new(W - 16.0, 18.0));
            if matches!(row, Row::Goal | Row::Rounds | Row::Even) {
                speech::value(&mut b, rule(r, row).1);
            }
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.duel_menu_pressed(row, 1));
            b.signals()
                .focus_entered()
                .connect_other(&gd, move |g: &mut Self| g.duel_menu_focused(i));
            b.signals()
                .mouse_entered()
                .connect_other(&gd, move |g: &mut Self| g.duel_menu_hovered(i));
            col.add_child(&b);
            buttons.push((row, b));
        }
        let about = rules.then(|| wrapped(about(r), theme::dim()));
        if let Some(l) = &about {
            col.add_child(l);
        }
        let hint = if rules {
            hint_line(&[
                ("leftright", "change"),
                ("confirm", "pick"),
                ("back", "back"),
            ])
        } else {
            hint_line(&[("confirm", "pick"), ("back", "leave")])
        };
        let mut hint = wrapped(&hint, theme::dim());
        hint.set_theme_type_variation("DimLabel");
        col.add_child(&hint);
        s.coop.duel.layer.add_child(&root);
        // (Trade as ever at one more press; the rules as they were last time, ready to ask.)
        let sel = if rules { buttons.len() - 1 } else { 0 };
        buttons[sel].1.call_deferred("grab_focus", &[]);
        s.coop.duel.menu = Some(Menu {
            who,
            name: name.clone(),
            root,
            rows: buttons,
            sel,
            rules,
            about,
        });
        audio::play(ev::UI_CONFIRM);
        godot_print!(
            "[duel] menu: {} {name}",
            if rules { "rules for" } else { "facing" }
        );
    }

    fn duel_menu_focused(&mut self, i: usize) {
        if let Some(s) = &mut self.session
            && let Some(m) = &mut s.coop.duel.menu
            && m.sel != i
        {
            m.sel = i;
            audio::play(ev::UI_MOVE);
        }
    }

    fn duel_menu_hovered(&mut self, i: usize) {
        if let Some(s) = &self.session
            && let Some(m) = &s.coop.duel.menu
            && let Some((_, b)) = m.rows.get(i)
        {
            b.clone().call_deferred("grab_focus", &[]);
        }
    }

    /// Row `row` was picked, or changed by `_by` (every rule has two values).
    fn duel_menu_pressed(&mut self, row: Row, _by: i32) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        if let Some(who) = s.coop.duel.menu.as_ref().map(|m| m.who) {
            match row {
                Row::Trade => {
                    s.coop.duel.close_menu();
                    self.trade_request(&mut s, who);
                }
                Row::Duel => match self.duel_not_now(&s) {
                    Some(why) => s.toast(why),
                    None => self.duel_menu_open(&mut s, who, true),
                },
                Row::GiveUp => {
                    s.coop.duel.close_menu();
                    self.duel_give_up(&mut s, "asked to");
                }
                Row::Ask => {
                    s.coop.duel.close_menu();
                    self.duel_ask(&mut s, who);
                }
                Row::Goal | Row::Rounds | Row::Even => Self::duel_rule_change(&mut s, row),
            }
        }
        self.session = Some(s);
    }

    fn duel_rule_change(s: &mut Session, row: Row) {
        let r = &mut s.coop.duel.rules;
        match row {
            Row::Goal => r.hits = !r.hits,
            Row::Rounds => r.best_of = if r.best_of >= 3 { 1 } else { 3 },
            Row::Even => r.even = !r.even,
            _ => return,
        }
        let r = *r;
        audio::play(ev::UI_MOVE);
        godot_print!("[duel] rules: {}", duel::rules_text(r));
        let Some(m) = &mut s.coop.duel.menu else {
            return;
        };
        // Written in place: the focus stays where it is.
        for (x, b) in &mut m.rows {
            if *x == row {
                let (what, now) = rule(r, row);
                b.set_text(&format!("{what}: {now}"));
                speech::value(b, now);
            }
        }
        if let Some(l) = &mut m.about {
            l.set_text(about(r));
        }
    }

    /// The menu against the world around it, and its keys.
    pub(super) fn duel_menu_tick(&mut self, s: &mut Session) {
        let Some(m) = &s.coop.duel.menu else { return };
        let (who, rules, name) = (m.who, m.rules, m.name.clone());
        let feet = s.player.bind().feet();
        let near = s
            .remotes
            .get(&who)
            .is_some_and(|r| (r.bind().feet() - feet).length() <= trade::RANGE * 1.5);
        let dueling = s.coop.duel.on();
        if (!near && !dueling && !super::ui_tour::fake(|f| f.duel_menu))
            || !s.combat.vitals.is_alive()
            || self.menu_is_open()
        {
            godot_print!("[duel] menu closed: {name} is out of reach, or we are busy");
            s.coop.duel.close_menu();
            return;
        }
        if hands::back() {
            audio::play(ev::UI_CANCEL);
            if rules && !dueling {
                self.duel_menu_open(s, who, false);
            } else {
                s.coop.duel.close_menu();
            }
            return;
        }
        let Some(m) = &s.coop.duel.menu else { return };
        let Some((row, b)) = m.rows.get(m.sel) else {
            return;
        };
        let (row, b) = (*row, b.clone());
        // Jump / Slash confirm too (Enter / A press the focused button themselves).
        if (just("jump") || just("attack")) && !just("ui_accept") {
            b.clone()
                .call_deferred("emit_signal", &["pressed".to_variant()]);
            return;
        }
        let side = just("ui_left") || just("ui_right") || just("move_left") || just("move_right");
        if rules && side && row != Row::Ask {
            Self::duel_rule_change(s, row);
            return;
        }
        // (Every way to move with a gamepad works menus by itself; W and S don't.)
        if crate::nodes::prefs::prompt_device() == crate::logic::bindings::Device::Gamepad {
            return;
        }
        for (key, engine, side) in [
            ("move_up", "ui_up", godot::builtin::Side::TOP),
            ("move_down", "ui_down", godot::builtin::Side::BOTTOM),
        ] {
            if just(key)
                && !just(engine)
                && let Some(mut next) = b.find_valid_focus_neighbor(side)
            {
                next.call_deferred("grab_focus", &[]);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The card
    // -----------------------------------------------------------------------------------------

    /// Like a trade's: it waits while we are busy, and takes keys only once we stand still with
    /// nothing pressed.
    pub(super) fn duel_card_tick(&mut self, s: &mut Session, dt: f32) {
        // (First of all: the press that answers is itself one that ends the standing still.)
        if s.coop.duel.captures_input() && s.coop.duel.menu.is_none() {
            let ok = just("ui_accept");
            if (hands::back() || hands::just_pressed("dash")) && !ok {
                self.duel_answer(s, false);
                return;
            } else if hands::just_pressed("jump") || ok {
                self.duel_answer(s, true);
                return;
            }
        }
        let hidden = self.duel_busy(s);
        let i = Input::singleton();
        let pressed = [
            "move_left",
            "move_right",
            "move_up",
            "move_down",
            "jump",
            "attack",
            "dash",
        ]
        .iter()
        .any(|a| i.is_action_pressed(*a));
        let pressed = pressed || s.ranged.aiming() || s.magic.aiming();
        let (vx, floor) = {
            let p = s.player.bind();
            (p.velocity().x, p.on_floor())
        };
        let ui = &mut s.coop.duel;
        if hidden || pressed || vx.abs() > STILL_SPEED || !floor {
            ui.still = 0.0;
        } else {
            ui.still += dt;
        }
        let armed = ui.still >= ARM_SECS;
        if hidden != ui.hidden || armed != ui.armed || std::mem::take(&mut ui.dirty) {
            (ui.hidden, ui.armed) = (hidden, armed);
            self.duel_card(s);
        }
    }

    pub(super) fn duel_card(&mut self, s: &mut Session) {
        if let Some(mut c) = s.coop.duel.card.take() {
            c.queue_free();
        }
        let ui = &mut s.coop.duel;
        let Some(r) = ui.asking.invited().copied().filter(|_| !ui.hidden) else {
            return;
        };
        let (root, _panel, mut col) = frame();
        let title = format!("{} asks you to a duel", ui.with);
        let rules = format!("{}.", capital(&duel::rules_text(r.rules)));
        let hint = if ui.armed {
            hint_line(&[("jump", "accept"), ("dash", "no")])
        } else {
            "Stand still to answer".to_owned()
        };
        col.add_child(&wrapped(&title, theme::COL_ACCENT));
        col.add_child(&wrapped(&rules, theme::text()));
        col.add_child(&wrapped(&hint, theme::dim()));
        if !ui.card_said.contains(&hint) {
            let first = ui.card_said.is_empty();
            let all = format!("{title}: {rules} ");
            let text = format!("{}{hint}", if first { all.as_str() } else { "" });
            speech::say_as("duel", &text, speech::Priority::Normal);
            ui.card_said.push_str(&hint);
        }
        let mut btns = HBoxContainer::new_alloc();
        btns.add_theme_constant_override("separation", 4);
        let gd = self.to_gd();
        for (text, yes) in [("Accept", true), ("No", false)] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            // (As on a trade's card: with the focus here, Space would press it in mid-jump.)
            b.set_focus_mode(FocusMode::NONE);
            b.set_h_size_flags(SizeFlags::EXPAND_FILL);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    if let Some(mut s) = g.session.take() {
                        g.duel_answer(&mut s, yes);
                        g.session = Some(s);
                    }
                });
            btns.add_child(&b);
        }
        col.add_child(&btns);
        s.coop.duel.layer.add_child(&root);
        s.coop.duel.card = Some(root);
        godot_print!("[duel] card up (keys={})", s.coop.duel.armed);
    }

    // -----------------------------------------------------------------------------------------
    // The strip
    // -----------------------------------------------------------------------------------------

    pub(super) fn duel_hud(&mut self, s: &mut Session) {
        let under = s.coop.wev.tracker_bottom().or(s.trials.tracker_bottom());
        if let Some(v) = super::ui_tour::fake(|f| f.duel.clone()) {
            s.coop.duel.hud.set(Some(v), under);
            return;
        }
        let covered = !s.rpg.hud.is_visible() || s.quests.dialogue_open();
        let v = Self::duel_in_view(s)
            .filter(|_| !covered)
            .and_then(|who| self.duel_strip(s, who));
        s.coop.duel.hud.set(v, under);
    }

    fn duel_strip(&self, s: &Session, who: PlayerId) -> Option<View> {
        let ui = &s.coop.duel;
        let me = s.me();
        let a = ui.board.of(who)?;
        let b = ui.board.of(a.foe).filter(|b| b.id == a.id);
        let name = |id: PlayerId| {
            if id == me {
                "You".to_owned()
            } else {
                s.remote_name(id)
            }
        };
        let (x, y) = ui.board.score_of(who);
        let line = match (&ui.shout, ui.live()) {
            (Some((text, _)), _) => (text.clone(), false),
            (None, Some(d)) => {
                let secs = d.left().ceil();
                match d.phase {
                    Phase::Places { ready: false } => ("Go to your place".to_owned(), false),
                    Phase::Places { ready: true } | Phase::Word => ("...".to_owned(), false),
                    Phase::Count => (format!("{secs:.0}"), false),
                    Phase::Rest => (format!("Next round in {secs:.0}"), false),
                    Phase::Fight if d.outside > 0.05 => {
                        let left = (OUTSIDE_SECS - d.outside).max(0.0).ceil();
                        (format!("Back into the ring! {left:.0}"), true)
                    }
                    Phase::Fight => (format!("Round {}   {secs:.0} s", d.round() + 1), false),
                    Phase::Over(_) => (String::new(), false),
                }
            }
            _ => {
                let secs = a.left.ceil();
                let text = match a.phase {
                    duel::COUNTING => format!("{secs:.0}"),
                    duel::FIGHTING => format!("Round {}", a.ends.len() + 1),
                    duel::RESTING => "Between two rounds".to_owned(),
                    duel::DONE => "It is over".to_owned(),
                    _ => "They take their places".to_owned(),
                };
                (text, false)
            }
        };
        Some(View {
            left: Side {
                name: name(who),
                light: a.light,
            },
            right: Side {
                name: name(a.foe),
                light: b.map_or(duel::FULL, |b| b.light),
            },
            hits: a.rules.hits,
            score: format!("{x}-{y}"),
            line: line.0,
            warn: line.1,
        })
    }
}

impl Game {
    /// The UI tour's made-up duel: 0 the menu, 1 the rules, 2 the card, 3 and 4 the strip, 5 the rules of a duel to hits,
    /// 9 nothing.
    pub(super) fn duel_tour(&mut self, s: &mut Session, step: u8) {
        const WHO: PlayerId = PlayerId(9002);
        let name = "Bartholomew-the-Brave";
        s.coop.duel.close_menu();
        s.coop.duel.close_card();
        s.coop.duel.asking.now = None;
        let strip = |hits, line: &str, warn| View {
            left: Side {
                name: "You".into(),
                light: 640,
            },
            right: Side {
                name: name.into(),
                light: 380,
            },
            hits,
            score: "1-1".into(),
            line: line.into(),
            warn,
        };
        let shown = match step {
            3 => Some(strip(false, "Round 3   74 s", false)),
            4 => Some(strip(true, "Back into the ring! 3", true)),
            _ => None,
        };
        super::ui_tour::fake(|f| (f.duel, f.duel_menu) = (shown, step < 9));
        if step == 9 {
            if let Some(mut r) = s.remotes.remove(&WHO) {
                r.queue_free();
            }
            return;
        }
        let at = s.player.bind().feet() + crate::logic::math::V2::new(24.0, 0.0);
        let info = coop_protocol::PlayerInfo {
            id: WHO,
            name: name.into(),
            appearance: s.sent_appearance.clone(),
            state: Some(coop_protocol::PlayerState {
                pos: at.arr(),
                facing: -1,
                hp: 74,
                max_hp: 90,
                level: 31,
                ..Default::default()
            }),
        };
        self.spawn_remote(s, info, crate::nodes::now_secs());
        match step {
            0 | 1 => self.duel_menu_open(s, WHO, step == 1),
            5 => {
                let was = s.coop.duel.rules;
                s.coop.duel.rules.hits = true;
                self.duel_menu_open(s, WHO, true);
                s.coop.duel.rules = was;
            }
            2 => {
                s.coop.duel.with = name.into();
                let rules = duel::default_rules();
                s.coop
                    .duel
                    .asking
                    .came(PlayerId(1), WHO, 7, rules, true, false);
                s.coop.duel.dirty = true;
            }
            _ => {}
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}
