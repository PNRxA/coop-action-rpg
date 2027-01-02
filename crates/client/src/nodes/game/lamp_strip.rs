//! Building a lamp of one's own (docs/OWN_LAMPS.md#building-it): a strip of five cells, and the lamp itself as the picture, on the
//! spot. What one chooses stands there at once, on friends' screens a moment later; closing the strip keeps it.
//!
//! | | keyboard | gamepad | mouse |
//! | --- | --- | --- | --- |
//! | another cell | Left / Right | D-pad / stick | click it |
//! | another part | Up / Down | D-pad / stick | the wheel, or click the cell again |
//! | words of one's own | Enter on *Words*, then type | ready-made ones | click *Words* |
//! | done | Esc | (B) / Start | the Done button |

use coop_protocol::LAMP_MAX_WORDS;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, Control, HBoxContainer, Input, Label, LineEdit, PanelContainer, VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::lamps::parts::{self, From, Kind, LINES};
use crate::logic::lamps::{LampSave, Mine};
use crate::logic::math::V2;
use crate::logic::speech::Priority;
use crate::nodes::{audio, speech, theme};

/// The cell of the words, behind those of the parts.
const WORDS: usize = 4;
/// Friends see a change this long after the last one (s).
const SEND: f32 = 0.5;
/// Room for the tallest lamp there is (px).
const TALL: f32 = 88.0;
const WIDE: f32 = 572.0;
/// Said right away where there are others.
const SHARE: &str = "Up to four share a lamp: friends beside you are asked. Later, Up at it: Ask somebody to share it";
/// A key that is held goes on after this, then every so often (s).
const HOLD: (f32, f32) = (0.35, 0.14);

pub(super) struct Strip {
    pub post: u8,
    pub mine: Mine,
    /// We built it. Else only what we hang on it is ours.
    first: bool,
    sel: usize,
    root: Gd<Control>,
    frame: Gd<PanelContainer>,
    cells: Vec<Gd<Button>>,
    about: Gd<Label>,
    hint: Gd<Label>,
    /// Words that are being typed.
    edit: Option<Gd<LineEdit>>,
    repeat: f32,
    frames: u32,
    unsent: Option<f32>,
}

fn just(a: &str) -> bool {
    crate::nodes::hands::just_pressed(a)
}

fn small(l: &mut Gd<Label>, dim: bool) {
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    if dim {
        l.add_theme_color_override("font_color", theme::dim());
    }
    l.set_autowrap_mode(AutowrapMode::WORD_SMART);
}

impl Mine {
    fn part(&mut self, k: Kind) -> &mut u8 {
        match k {
            Kind::Foot => &mut self.foot,
            Kind::Head => &mut self.head,
            Kind::Glass => &mut self.glass,
            Kind::Hung => &mut self.hung,
        }
    }
}

/// As much of some words as fits a cell.
fn short(words: &str) -> String {
    const MOST: usize = 10;
    match words.char_indices().nth(MOST) {
        Some((i, _)) => format!("{}..", words[..i].trim_end()),
        None => words.to_owned(),
    }
}

/// How one comes by the next part of a kind one hasn't got.
fn next_hint(c: &crate::logic::character::Character, k: Kind) -> Option<String> {
    let lamps: &LampSave = &c.lamps;
    let all = k.parts().iter().enumerate();
    let mut missing = all.filter(|(i, p)| p.from != From::Start && !parts::has(c, k, *i as u8));
    missing
        .next()
        .map(|(_, p)| format!("{}: {}", p.name, p.from.hint(lamps)))
}

impl Game {
    pub(super) fn strip_open(&mut self, s: &mut Session, post: u8, mine: Mine, first: bool) {
        self.strip_close(s, false);
        let gd = self.to_gd();
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut frame = PanelContainer::new_alloc();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        let mut top = HBoxContainer::new_alloc();
        let mut title = Label::new_alloc();
        title.set_text(if first {
            "Your lamp"
        } else {
            "What you hang on it"
        });
        title.add_theme_color_override("font_color", theme::COL_ACCENT);
        title.set_h_size_flags(SizeFlags::EXPAND_FILL);
        top.add_child(&title);
        let mut done = crate::nodes::ui::button("Done");
        done.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        done.set_focus_mode(FocusMode::NONE);
        (done.signals().pressed()).connect_other(&gd, |g: &mut Self| g.strip_clicked(None));
        top.add_child(&done);
        col.add_child(&top);
        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 3);
        let mut cells = Vec::new();
        for i in 0..=WORDS {
            let mut b = crate::nodes::ui::button("");
            b.set_focus_mode(FocusMode::NONE);
            b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            b.set_custom_minimum_size(Vector2::new(112.0, 28.0));
            b.set_text_alignment(HorizontalAlignment::LEFT);
            b.set_h_size_flags(SizeFlags::EXPAND_FILL);
            b.set_clip_text(true);
            b.set_visible(first || i == 3);
            (b.signals().pressed())
                .connect_other(&gd, move |g: &mut Self| g.strip_clicked(Some(i)));
            row.add_child(&b);
            cells.push(b);
        }
        col.add_child(&row);
        let mut about = Label::new_alloc();
        small(&mut about, false);
        about.set_custom_minimum_size(Vector2::new(WIDE, 20.0));
        col.add_child(&about);
        let mut hint = Label::new_alloc();
        small(&mut hint, true);
        hint.set_custom_minimum_size(Vector2::new(WIDE, 0.0));
        col.add_child(&hint);
        if first && s.net.is_some() {
            let mut l = Label::new_alloc();
            small(&mut l, true);
            l.set_custom_minimum_size(Vector2::new(WIDE, 0.0));
            l.set_text(SHARE);
            col.add_child(&l);
        }
        frame.add_child(&col);
        root.add_child(&frame);
        s.lodging.layer.add_child(&root);
        let _ = crate::nodes::prefs::take_wheel();
        audio::play(ev::INVENTORY_OPEN);
        s.lodging.lent = true;
        s.lamps.strip = Some(Strip {
            post,
            mine,
            first,
            sel: if first { 0 } else { 3 },
            root,
            frame,
            cells,
            about,
            hint,
            edit: None,
            repeat: 0.0,
            frames: 0,
            unsent: None,
        });
        godot_print!("[lamp] building at post {post}");
        self.strip_refresh(s, true);
    }

    /// The strip with the longest there is to say on it (`--ui-tour`).
    pub(super) fn strip_tour(&mut self, s: &mut Session, sel: usize) {
        let longest = |k: Kind| {
            let all = k.parts().iter().enumerate();
            all.max_by_key(|(_, p)| p.name.len())
                .map_or(0, |(i, _)| i as u8)
        };
        let mine = Mine {
            foot: longest(Kind::Foot),
            head: longest(Kind::Head),
            glass: longest(Kind::Glass),
            hung: longest(Kind::Hung),
            words: "Mind the third plank. It minds you, too!".to_owned(),
            ..Default::default()
        };
        self.strip_open(s, 1, mine, true);
        self.strip_select(s, sel);
    }

    /// `done`: what was chosen is kept (else the zone is gone, or the lamp).
    pub(super) fn strip_close(&mut self, s: &mut Session, done: bool) {
        let Some(mut t) = s.lamps.strip.take() else {
            return;
        };
        t.root.queue_free();
        s.lodging.lent = false;
        s.combat.camera.bind_mut().look_close(None);
        if let Some(v) = &mut s.lamps.view {
            v.front(None);
        }
        if done {
            audio::play(ev::INVENTORY_CLOSE);
            self.lamp_dressed(s, t.post, &t.mine, t.first);
        }
        // (The press that closed it is not one at the lamp.)
        s.lamps.wait(0.4);
    }

    fn strip_clicked(&mut self, cell: Option<usize>) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        match cell {
            None => self.strip_close(&mut s, true),
            Some(i) => {
                let again = s.lamps.strip.as_ref().is_some_and(|t| t.sel == i);
                if let Some(t) = &mut s.lamps.strip {
                    t.sel = i;
                }
                if i == WORDS {
                    self.strip_type(&mut s);
                } else if again {
                    self.strip_step(&mut s, 1);
                }
                self.strip_refresh(&mut s, true);
            }
        }
        self.session = Some(s);
    }

    /// The next part, or the next ready-made line.
    pub(super) fn strip_step(&mut self, s: &mut Session, by: i32) {
        let Some(t) = &mut s.lamps.strip else {
            return;
        };
        match Kind::ALL.get(t.sel) {
            Some(k) => {
                let part = t.mine.part(*k);
                *part = parts::step(&self.character, *k, *part, by);
            }
            None => {
                let n = LINES.len() as i32 + 1;
                let at = LINES.iter().position(|l| *l == t.mine.words);
                let at = at.map_or(0, |i| i as i32 + 1);
                let to = (at + by).rem_euclid(n);
                t.mine.words = match to {
                    0 => String::new(),
                    i => LINES[i as usize - 1].to_owned(),
                };
            }
        }
        t.unsent = Some(SEND);
        audio::play(ev::UI_MOVE);
        self.strip_refresh(s, true);
        self.lamps_show(s);
    }

    pub(super) fn strip_select(&mut self, s: &mut Session, sel: usize) {
        if let Some(t) = s.lamps.strip.as_mut().filter(|t| t.first) {
            t.sel = sel.min(WORDS);
            audio::play(ev::UI_MOVE);
        }
        self.strip_refresh(s, true);
    }

    /// A line to type one's own words into.
    fn strip_type(&mut self, s: &mut Session) {
        let gd = self.to_gd();
        let Some(t) = s.lamps.strip.as_mut().filter(|t| t.edit.is_none()) else {
            return;
        };
        let mut e = LineEdit::new_alloc();
        (e.signals().text_submitted()).connect_other(&gd, |g: &mut Self, _| {
            if let Some(mut s) = g.session.take() {
                g.strip_typed(&mut s, true);
                g.session = Some(s);
            }
        });
        e.set_text(&t.mine.words);
        e.set_placeholder("A few words (Enter: keep them)");
        e.set_max_length(LAMP_MAX_WORDS as i32);
        e.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        if let Some(mut col) = t.frame.get_child(0) {
            col.add_child(&e);
        }
        e.grab_focus();
        e.set_caret_column(t.mine.words.len() as i32);
        t.edit = Some(e);
        speech::say_as(
            "field",
            "Type a few words, Enter keeps them",
            Priority::Talk,
        );
    }

    fn strip_typed(&mut self, s: &mut Session, keep: bool) {
        let Some(t) = &mut s.lamps.strip else {
            return;
        };
        let Some(mut e) = t.edit.take() else {
            return;
        };
        if keep {
            t.mine.words = coop_sim::lamps::book::clean_words(&e.get_text().to_string());
            t.unsent = Some(SEND);
        }
        e.queue_free();
        t.frames = 0;
        self.strip_refresh(s, true);
    }

    fn strip_refresh(&mut self, s: &mut Session, say: bool) {
        let Some(t) = &mut s.lamps.strip else {
            return;
        };
        let c = &self.character;
        let mut spoken = String::new();
        for (i, b) in t.cells.iter_mut().enumerate() {
            let (word, name) = match Kind::ALL.get(i) {
                Some(k) => (k.word(), parts::get(*k, *t.mine.part(*k)).name.to_owned()),
                None if t.mine.words.is_empty() => ("Words", "none".to_owned()),
                // (All of them: on the lamp, and under the cells.)
                None => ("Words", short(&t.mine.words)),
            };
            b.set_text(&format!("{word}\n{name}"));
            let n = Kind::ALL.get(i).map_or(0, |k| *t.mine.part(*k));
            if let Some(pic) = crate::nodes::lamp_view::icon(i, n) {
                b.set_button_icon(&pic);
            }
            b.set_tooltip_text(&name);
            theme::set_row(b, i == t.sel);
            if i == t.sel {
                spoken = format!("{word}: {name}.");
            }
        }
        let text = match Kind::ALL.get(t.sel) {
            Some(k) => {
                let n = *t.mine.part(*k);
                let all = k.parts().len();
                let have = (0..all as u8).filter(|n| parts::has(c, *k, *n)).count();
                let more = next_hint(c, *k).map_or(String::new(), |h| format!("  Next: {h}"));
                let about = parts::get(*k, n).about;
                spoken.push_str(&format!(" {about}"));
                format!("{about}  ({have} of {all}){more}")
            }
            None if t.mine.words.is_empty() => {
                "Whoever comes by can read them. Up and down: ready-made lines".to_owned()
            }
            None => {
                spoken = format!("Words: {}", t.mine.words);
                format!("\"{}\"", t.mine.words)
            }
        };
        t.about.set_text(&text);
        let keys: &[(&str, &str)] = match t.sel {
            _ if !t.first => &[("updown", "another"), ("back", "done")],
            WORDS => &[
                ("leftright", "part"),
                ("updown", "ready-made"),
                ("confirm", "type"),
                ("back", "done"),
            ],
            _ => &[
                ("leftright", "part"),
                ("updown", "another"),
                ("back", "done"),
            ],
        };
        t.hint.set_text(&super::coop::hint_line(keys));
        if say {
            speech::choice(&spoken);
        }
    }

    pub(super) fn strip_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(t) = &mut s.lamps.strip else {
            return;
        };
        t.frames += 1;
        // A blow ends it, and keeps all there is: nobody is beaten while they choose a ribbon.
        let (alive, hp) = {
            let p = s.player.bind();
            (p.alive(), p.hp)
        };
        if t.frames > 1 && (!alive || hp < s.lamps.hp) {
            godot_print!("[lamp] a blow closes the strip");
            self.strip_typed(s, true);
            self.strip_close(s, true);
            let line = "Something wants you. Your lamp stays as it is: Up at it, and go on";
            s.rpg.hud.push(line, theme::COL_ACCENT);
            return;
        }
        // Out of the lamp's way: over it, or under it where there is no room.
        let size = t.frame.get_size();
        let post = s.lamps.view.as_ref().and_then(|v| v.place(t.post));
        let high = match (post, &s.zone.root) {
            (Some(at), Some(r)) => {
                // The camera comes up to it, so far down that the strip has room above.
                let mid = V2::new(at.x, at.y - TALL / 2.0 - (size.y + 6.0) / 4.0);
                s.combat.camera.bind_mut().look_close(Some(mid));
                let on = r.get_global_transform_with_canvas();
                (on * crate::nodes::gv(at - V2::new(0.0, TALL))).y > size.y
            }
            _ => true,
        };
        let y = if high { 6.0 } else { 360.0 - size.y - 6.0 };
        t.frame
            .set_position(Vector2::new(((640.0 - size.x) / 2.0).round(), y.round()));
        if let Some(left) = &mut t.unsent {
            *left -= dt;
            if *left <= 0.0 {
                t.unsent = None;
                let (post, mine, first) = (t.post, t.mine.clone(), t.first);
                self.lamp_dressed(s, post, &mine, first);
            }
        }
        let Some(t) = &mut s.lamps.strip else {
            return;
        };
        // (The press that opened it is still "just pressed" at first.)
        if t.frames <= 2 || crate::nodes::prefs::input_blanked() {
            return;
        }
        let i = Input::singleton();
        if t.edit.is_some() {
            // (Enter: the line's own signal.)
            if just("menu") || i.is_action_just_pressed("ui_cancel") {
                self.strip_typed(s, false);
            }
            return;
        }
        if just("menu") || i.is_action_just_pressed("ui_cancel") || crate::nodes::hands::back() {
            self.strip_close(s, true);
            return;
        }
        if t.sel == WORDS && i.is_action_just_pressed("ui_accept") {
            self.strip_type(s);
            return;
        }
        let dirs = ["move_left", "move_right", "move_up", "move_down"];
        let mut go = dirs.iter().position(|a| just(a));
        if go.is_some() {
            t.repeat = HOLD.0;
        } else if let Some(d) = dirs.iter().position(|a| i.is_action_pressed(*a)) {
            t.repeat -= dt;
            if t.repeat <= 0.0 {
                t.repeat = HOLD.1;
                go = Some(d);
            }
        }
        let wheel = crate::nodes::prefs::take_wheel();
        let sel = t.sel;
        match go {
            Some(0) => self.strip_select(s, (sel + WORDS) % (WORDS + 1)),
            Some(1) => self.strip_select(s, (sel + 1) % (WORDS + 1)),
            Some(2) => self.strip_step(s, -1),
            Some(_) => self.strip_step(s, 1),
            None => (0..wheel.abs().min(8)).for_each(|_| self.strip_step(s, wheel)),
        }
    }
}
