//! Character menu -> **Companions**: everyone there is to meet, by act (met ones in the colour
//! they wear now, the others as silhouettes with a "?"), and the chosen one in detail: a live
//! portrait, its perk, how well it knows you, and what may be changed about it (out or home, its
//! name, colour, accessory). Changes go through `companion_edit` / `companion_take_out`, so the
//! companion in the world and other players' view of it follow at once. Words and numbers come
//! from `logic/companion/view.rs`.

use coop_protocol::{MAX_COMPANION_NAME, normalize_companion_name};
use godot::builtin::Side;
use godot::classes::control::{MouseFilter, SizeFlags};
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    Button, ColorRect, Control, HBoxContainer, Label, LineEdit, PanelContainer, Sprite2D,
    Texture2D, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use super::menus::{Focus, Menu, Tab};
use super::skills_menu::xp_bar;
use crate::logic::bindings::Device;
use crate::logic::companion::view::{self, Choice};
use crate::logic::companion::{Row, bond};
use crate::logic::cosmetic_catalog::{CosExtra, Extra, catalog, extra_unlocked};
use crate::nodes::companion::Companion;
use crate::nodes::{prefs, theme};

/// Side of a cell of the collection and of the colour / accessory rows.
const CELL: f32 = 36.0;
const GAP: i32 = 2;
/// Width of an act that shares its row with another.
const SHARED_W: f32 = 126.0;
/// Width of the details column's text.
const TEXT_W: f32 = 312.0;
const PORTRAIT: Vector2 = Vector2::new(76.0, 76.0);
const PORTRAIT_SCALE: f32 = 4.0;
/// An unmet companion's shape.
const SHADOW: Color = theme::COL_INK;

/// The tab's part of [`Menu`].
#[derive(Default)]
pub(super) struct CompTab {
    /// The companion in the details (0 = not chosen yet).
    num: u8,
    /// The name being typed, while it is.
    name: Option<String>,
    details: Option<Gd<VBoxContainer>>,
    portrait: Option<Portrait>,
    /// Headings of the colour and accessory rows: what is chosen, or tried on.
    said: [Option<Gd<Label>>; 2],
    /// Portrait clock, and seconds of joy left.
    t: f32,
    happy: f32,
}

impl CompTab {
    pub(super) fn renaming(&self) -> bool {
        self.name.is_some()
    }
}

/// The large animated picture.
struct Portrait {
    /// 0: only a shape, which doesn't move.
    num: u8,
    colour: u8,
    wears: u8,
    sheet: Gd<Sprite2D>,
    glow: Option<Gd<Sprite2D>>,
    worn: [Option<Gd<Sprite2D>>; 2],
}

/// Keys while a name is typed (the footer).
pub(super) fn name_hint() -> String {
    match prefs::prompt_device() {
        Device::Keyboard => "Enter keep the name  Esc cancel".into(),
        Device::Gamepad => {
            let (ok, back) = crate::nodes::prefs::menu_pad();
            format!("({}) select  ({}) cancel", ok.label(), back.label())
        }
    }
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

/// Text that wraps at `w` and follows Settings -> Text size.
fn body(text: &str, w: f32, color: Color) -> Gd<Label> {
    let mut l = label(text, "");
    theme::body_text(&mut l);
    l.add_theme_color_override("font_color", color);
    l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
    l.set_custom_minimum_size(Vector2::new(w, 0.0));
    l
}

fn button(text: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    crate::nodes::ui::add_sounds(&b);
    b
}

fn vbox(sep: i32) -> Gd<VBoxContainer> {
    let mut v = VBoxContainer::new_alloc();
    v.add_theme_constant_override("separation", sep);
    v
}

fn hbox(sep: i32) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", sep);
    h
}

/// A cell of the collection or a choice; `chosen` keeps it lit without the focus.
fn cell(chosen: bool) -> Gd<Button> {
    let mut b = button("");
    b.set_theme_type_variation("GridSlot");
    b.set_custom_minimum_size(Vector2::new(CELL, CELL));
    let normal = if chosen { "cell_hover" } else { "cell" };
    b.add_theme_stylebox_override("normal", &theme::piece_style(normal));
    b.add_theme_stylebox_override("hover", &theme::piece_style("cell_hover"));
    b
}

/// Puts a pixel picture, `scale` times as large, in the middle of a cell.
fn picture(b: &mut Gd<Button>, tex: &Gd<Texture2D>, scale: f32, modulate: Color) {
    let size = tex.get_size() * scale;
    let mut t = TextureRect::new_alloc();
    t.set_texture(tex);
    t.set_expand_mode(ExpandMode::IGNORE_SIZE);
    t.set_stretch_mode(StretchMode::SCALE);
    t.set_position(((Vector2::new(CELL, CELL) - size) / 2.0).floor());
    t.set_size(size);
    t.set_modulate(modulate);
    t.set_mouse_filter(MouseFilter::IGNORE);
    b.add_child(&t);
}

/// A small word or sign drawn over a cell, centred at height `y`.
fn sign(b: &mut Gd<Button>, text: &str, y: f32, color: Color) {
    let mut l = crate::nodes::hud::outlined(text, color);
    let w = theme::text_width(&l, text);
    l.set_position(Vector2::new(((CELL - w) / 2.0).floor(), y));
    l.set_mouse_filter(MouseFilter::IGNORE);
    b.add_child(&l);
}

fn sprite(tex: &Gd<Texture2D>, frames: Vector2i) -> Gd<Sprite2D> {
    let mut s = Sprite2D::new_alloc();
    s.set_texture(tex);
    s.set_centered(false);
    s.set_hframes(frames.x);
    s.set_vframes(frames.y);
    s
}

impl Portrait {
    /// Builds it into `holder` ([`PORTRAIT`] large).
    fn new(holder: &mut Gd<Control>, e: &CosExtra, met: bool) -> Option<Self> {
        let rows = Companion::sheet_rows();
        let scale = Vector2::new(PORTRAIT_SCALE, PORTRAIT_SCALE);
        // (The feet a little above the floor of the frame, room for a hat above.)
        let at = Vector2::new((PORTRAIT.x - 16.0 * PORTRAIT_SCALE) / 2.0, 8.0);
        let mut add = |tex: Gd<Texture2D>, frames| {
            let mut s = sprite(&tex, frames);
            s.set_scale(scale);
            s.set_position(at);
            holder.add_child(&s);
            s
        };
        let sheet_frames = Vector2i::new(4, rows);
        if !met {
            let mut sheet = add(Companion::shape_icon(e.num)?.upcast(), Vector2i::ONE);
            sheet.set_modulate(SHADOW);
            return Some(Self {
                num: 0,
                colour: 0,
                wears: 0,
                sheet,
                glow: None,
                worn: [None, None],
            });
        }
        let sheet = add(theme::texture(e.sheet.as_deref()?)?, sheet_frames);
        let glow = e.glow_path().and_then(theme::texture);
        let glow = glow.map(|t| add(t, sheet_frames));
        let worn = Companion::wear_sheets().map(|t| {
            let (tex, rows) = t?;
            let mut s = add(tex, Vector2i::new(4, rows));
            s.set_visible(false);
            Some(s)
        });
        Some(Self {
            num: e.num,
            colour: 0,
            wears: 0,
            sheet,
            glow,
            worn,
        })
    }

    fn show(&mut self, row: Row, col: i32) {
        if self.num == 0 {
            return;
        }
        let frame = (i32::from(self.colour) * Row::COUNT + row as i32) * 4 + col;
        self.sheet.set_frame(frame);
        if let Some(g) = &mut self.glow {
            g.set_frame(frame);
        }
        let worn = Companion::wear_frame(self.num, self.wears, row, col);
        for s in self.worn.iter_mut().flatten() {
            s.set_visible(worn.is_some());
            if let Some((frame, offset)) = worn {
                s.set_frame(frame);
                s.set_offset(offset);
            }
        }
    }
}

impl Game {
    fn comp_met(&self, e: &CosExtra) -> bool {
        extra_unlocked(self.acct(), Extra::Companion, e)
    }

    fn comp_def(num: u8) -> Option<&'static CosExtra> {
        catalog().extra(Extra::Companion, num)
    }

    pub(super) fn comp_renaming(&self) -> bool {
        self.rpg.menu.as_ref().is_some_and(|m| m.comp.renaming())
    }

    // -- building -------------------------------------------------------------------------------

    pub(super) fn build_companions_tab(&self, m: &mut Menu, row: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let out = self.character.appearance.style.companion;
        if m.comp.num == 0 {
            // Who is out, or the first one met, or the first there is.
            let all = &catalog().companions;
            m.comp.num = bond::owned(self.acct(), out)
                .or_else(|| all.iter().find(|e| self.comp_met(e)))
                .or(all.first())
                .map_or(0, |e| e.num);
        }

        let mut left = vbox(5);
        left.add_child(&label(
            &format!(
                "Met {} of {}",
                bond::met(self.acct()),
                catalog().companions.len()
            ),
            "HeaderLabel",
        ));
        for acts in view::act_rows() {
            let mut line = hbox(0);
            let shared = acts.len() > 1;
            for (act, list) in acts {
                let title = list.first().map_or(String::new(), |e| view::home(act, e));
                let mut group = vbox(1);
                if shared {
                    group.set_custom_minimum_size(Vector2::new(SHARED_W, 0.0));
                }
                group.add_child(&label(&title, "DimLabel"));
                let mut cells = hbox(GAP);
                for e in list {
                    let num = e.num;
                    let mut b = cell(num == m.comp.num);
                    let met = self.comp_met(e);
                    let said = if !met {
                        format!("Not met yet: {title}")
                    } else if num == out {
                        format!("{}, out with you", e.name)
                    } else {
                        e.name.clone()
                    };
                    crate::nodes::speech::name(&mut b, &said);
                    let colour = bond::record(self.acct(), num).colour;
                    let tex: Option<Gd<Texture2D>> = if met {
                        Companion::frame_icon(num, colour, Row::Idle, 0).map(|t| t.upcast())
                    } else {
                        Companion::shape_icon(num).map(|t| t.upcast())
                    };
                    if let Some(tex) = tex {
                        let tint = if met { Color::WHITE } else { SHADOW };
                        picture(&mut b, &tex, 2.0, tint);
                    }
                    if !met {
                        sign(&mut b, "?", 13.0, theme::dim());
                    } else if num == out {
                        sign(&mut b, "out", CELL - 12.0, theme::COL_ACCENT);
                    }
                    b.signals()
                        .focus_entered()
                        .connect_other(&gd, move |g: &mut Self| g.comp_choose(num));
                    b.signals()
                        .pressed()
                        .connect_other(&gd, move |g: &mut Self| g.comp_enter(num));
                    cells.add_child(&b);
                    m.widgets.insert(Focus::Comp(num), b.upcast());
                }
                group.add_child(&cells);
                line.add_child(&group);
            }
            left.add_child(&line);
        }
        row.add_child(&left);

        let mut right = vbox(7);
        right.set_h_size_flags(SizeFlags::EXPAND_FILL);
        self.comp_details(m, &mut right);
        row.add_child(&right);
        m.comp.details = Some(right);
    }

    /// Fills the right half for the chosen companion.
    fn comp_details(&self, m: &mut Menu, right: &mut Gd<VBoxContainer>) {
        for mut c in right.get_children().iter_shared() {
            // (Not taken out of the tree here: a cell under the mouse would report the mouse
            // leaving at once, back into the game we are in the middle of.)
            c.call_deferred("hide", &[]);
            c.queue_free();
        }
        m.widgets.retain(|f, _| {
            !matches!(
                f,
                Focus::CompAct(_) | Focus::CompColour(_) | Focus::CompWear(_) | Focus::CompEdit(_)
            )
        });
        m.comp.portrait = None;
        m.comp.said = [None, None];
        let Some(e) = Self::comp_def(m.comp.num) else {
            return;
        };
        let met = self.comp_met(e);
        let b = bond::record(self.acct(), e.num);
        let level = b.level();

        // Portrait beside who it is and how well it knows you.
        let mut top = hbox(8);
        let mut frame = PanelContainer::new_alloc();
        // (The pale cell: a dark one like the Ink Bat was lost on the inset's black.)
        frame.add_theme_stylebox_override("panel", &theme::piece_style("cell"));
        frame.set_v_size_flags(SizeFlags::SHRINK_BEGIN);
        let mut holder = Control::new_alloc();
        holder.set_custom_minimum_size(PORTRAIT);
        holder.set_clip_contents(true);
        m.comp.portrait = Portrait::new(&mut holder, e, met);
        if !met {
            let mut l = crate::nodes::hud::outlined("?", theme::text());
            l.set_position(Vector2::new(PORTRAIT.x / 2.0 - 3.0, 38.0));
            holder.add_child(&l);
        }
        frame.add_child(&holder);
        top.add_child(&frame);
        let mut who = vbox(2);
        who.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let info_w = TEXT_W - PORTRAIT.x - 24.0;
        let name = if met {
            view::title(&b.name, &e.name)
        } else {
            view::UNKNOWN.to_owned()
        };
        who.add_child(&label(&name, "HeaderLabel"));
        who.add_child(&label(&view::home(e.act, e), "DimLabel"));
        if met {
            let (full, numbers) = view::progress(&b);
            let mut line = hbox(6);
            line.add_child(&label(&format!("Bond {level} of {}", bond::MAX_LEVEL), ""));
            let mut bar = xp_bar(full, 60.0, 5.0);
            bar.set_v_size_flags(SizeFlags::SHRINK_CENTER);
            line.add_child(&bar);
            line.add_child(&label(&numbers, "DimLabel"));
            who.add_child(&line);
            who.add_child(&body(&view::next(e, level), info_w, theme::dim()));
        } else {
            who.add_child(&label("Not met yet", ""));
        }
        top.add_child(&who);
        right.add_child(&top);

        if !met {
            right.add_child(&label("Where to look", "HeaderLabel"));
            right.add_child(&body(&format!("{}.", e.hint), TEXT_W, theme::text()));
            return;
        }
        right.add_child(&body(&e.blurb, TEXT_W, theme::dim()));
        if let Some(p) = e.perk {
            let mut perk = vbox(1);
            let (works, state) = view::perk_state(level);
            let mut line = hbox(6);
            line.add_child(&label(p.name(), "HeaderLabel"));
            let mut l = label(&format!("({state})"), "DimLabel");
            if works {
                l.add_theme_color_override("font_color", theme::good());
            }
            line.add_child(&l);
            perk.add_child(&line);
            perk.add_child(&body(p.text(), TEXT_W, theme::text()));
            right.add_child(&perk);
        }
        self.comp_actions(m, right, e, &b);

        let mut rows = hbox(10);
        for (k, list, on) in [
            (0usize, view::colours(e, level), b.colour),
            (1, view::wears(e, level), b.wears),
        ] {
            rows.add_child(&self.comp_choices(m, e, k, list, on));
        }
        right.add_child(&rows);
        // What rare foes left behind: a row of its own (all six would not fit beside the colours).
        let found = view::wears_found(self.acct());
        if !found.is_empty() {
            // (The word beside the cells: at the largest text there is no line to spare.)
            let mut row = hbox(6);
            row.add_child(&label("Found", ""));
            row.add_child(&self.comp_cells(m, e, 1, found, b.wears));
            right.add_child(&row);
        }
        Self::comp_try(m, None, b.colour, b.wears);
    }

    /// Out / home and the name; while the name is edited, its field.
    fn comp_actions(
        &self,
        m: &mut Menu,
        right: &mut Gd<VBoxContainer>,
        e: &'static CosExtra,
        b: &bond::Bond,
    ) {
        let gd = self.to_gd();
        let mut row = hbox(4);
        if let Some(name) = &m.comp.name {
            let mut edit = LineEdit::new_alloc();
            edit.set_text(name);
            edit.set_placeholder(&e.name);
            edit.set_max_length(MAX_COMPANION_NAME as i32);
            edit.set_custom_minimum_size(Vector2::new(116.0, 0.0));
            edit.set_caret_column(name.chars().count() as i32);
            edit.set_select_all_on_focus(false);
            edit.signals()
                .text_changed()
                .connect_other(&gd, |g: &mut Self, t: GString| {
                    if let Some(m) = &mut g.rpg.menu {
                        m.comp.name = Some(t.to_string());
                    }
                });
            edit.signals()
                .text_submitted()
                .connect_other(&gd, |g: &mut Self, _: GString| g.act_comp_name(true));
            self.comp_keep_focus(&edit.clone().upcast(), Focus::CompEdit(0));
            row.add_child(&edit);
            m.widgets.insert(Focus::CompEdit(0), edit.upcast());
            for (k, text) in [(1u8, "Keep"), (2, "Suggest"), (3, "Cancel")] {
                let btn = button(text);
                btn.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| match k {
                        1 => g.act_comp_name(true),
                        2 => g.comp_suggest(),
                        _ => g.act_comp_name(false),
                    });
                self.comp_keep_focus(&btn.clone().upcast(), Focus::CompEdit(k));
                row.add_child(&btn);
                m.widgets.insert(Focus::CompEdit(k), btn.upcast());
            }
        } else {
            let out = self.character.appearance.style.companion == e.num;
            let act = button(if out { "Send home" } else { "Take out" });
            act.signals()
                .pressed()
                .connect_other(&gd, |g: &mut Self| g.act_comp_out());
            let rename = button(if b.name.is_empty() {
                "Give it a name"
            } else {
                "Rename"
            });
            rename
                .signals()
                .pressed()
                .connect_other(&gd, |g: &mut Self| g.act_comp_rename());
            for (k, btn) in [(0u8, act), (1, rename)] {
                self.comp_keep_focus(&btn.clone().upcast(), Focus::CompAct(k));
                row.add_child(&btn);
                m.widgets.insert(Focus::CompAct(k), btn.upcast());
            }
        }
        right.add_child(&row);
    }

    /// The colours (`k` = 0) or accessories (1): a cell each, what a locked one needs under it.
    fn comp_choices(
        &self,
        m: &mut Menu,
        e: &'static CosExtra,
        k: usize,
        list: Vec<Choice>,
        on: u8,
    ) -> Gd<VBoxContainer> {
        let mut col = vbox(1);
        let head = label("", "");
        col.add_child(&head);
        m.comp.said[k] = Some(head);
        col.add_child(&self.comp_cells(m, e, k, list, on));
        col
    }

    fn comp_cells(
        &self,
        m: &mut Menu,
        e: &'static CosExtra,
        k: usize,
        list: Vec<Choice>,
        on: u8,
    ) -> Gd<HBoxContainer> {
        let gd = self.to_gd();
        let mut cells = hbox(GAP);
        for c in list {
            let chosen = c.num == on;
            let mut one = vbox(1);
            let mut b = cell(chosen);
            let what = if k == 0 { "Colour" } else { "Wears" };
            let state = match c.needs {
                Some(l) => format!(", needs bond {l}"),
                None if chosen => ", on".to_owned(),
                None => String::new(),
            };
            crate::nodes::speech::name(&mut b, &format!("{what}: {}{state}", c.name));
            let tint = if c.needs.is_some() {
                theme::FADED
            } else {
                Color::WHITE
            };
            let tex: Option<Gd<Texture2D>> = if k == 0 {
                Companion::frame_icon(e.num, c.num, Row::Idle, 0).map(|t| t.upcast())
            } else {
                Companion::wear_icon(c.num).map(|t| t.upcast())
            };
            match tex {
                Some(t) => picture(&mut b, &t, if k == 0 { 2.0 } else { 3.0 }, tint),
                None if c.num == 0 => sign(&mut b, "none", 13.0, theme::dim()),
                None => {}
            }
            let f = if k == 0 {
                Focus::CompColour(c.num)
            } else {
                Focus::CompWear(c.num)
            };
            self.comp_keep_focus(&b.clone().upcast(), f);
            b.signals()
                .mouse_entered()
                .connect_other(&gd, move |g: &mut Self| g.comp_try_on(Some(f)));
            b.signals()
                .mouse_exited()
                .connect_other(&gd, |g: &mut Self| g.comp_try_on(None));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.act_comp_pick(f));
            one.add_child(&b);
            m.widgets.insert(f, b.upcast());
            // A bar and a word for the one it has, the level for one it hasn't earned.
            let mut under = label(
                &match c.needs {
                    Some(l) => format!("Bond {l}"),
                    None if chosen => "on".into(),
                    None => String::new(),
                },
                "DimLabel",
            );
            under.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            if chosen {
                under.add_theme_color_override("font_color", theme::COL_ACCENT);
                let mut bar = ColorRect::new_alloc();
                bar.set_color(theme::COL_ACCENT);
                bar.set_position(Vector2::new(5.0, CELL - 4.0));
                bar.set_size(Vector2::new(CELL - 10.0, 2.0));
                bar.set_mouse_filter(MouseFilter::IGNORE);
                if let Some(w) = m.widgets.get_mut(&f) {
                    w.add_child(&bar);
                }
            }
            one.add_child(&under);
            cells.add_child(&one);
        }
        cells
    }

    /// Remembers that `f` has the focus (it survives rebuilds) and shows what it would look like.
    fn comp_keep_focus(&self, c: &Gd<Control>, f: Focus) {
        let gd = self.to_gd();
        c.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| {
                if let Some(m) = &mut g.rpg.menu
                    && m.widgets.get(&f).is_some_and(|c| c.has_focus())
                {
                    m.focus = f;
                }
                g.comp_try_on(None);
            });
    }

    /// Where the arrows go when the nearest control isn't the obvious one: from the tab to the
    /// chosen companion, from the end of a row to the details, and back.
    pub(super) fn comp_link(m: &mut Menu) {
        let w = &m.widgets;
        let Some(tab) = w.get(&Focus::Tab(Tab::Companions)).cloned() else {
            return;
        };
        let Some(chosen) = w.get(&Focus::Comp(m.comp.num)).cloned() else {
            return;
        };
        let link = |from: &Gd<Control>, side: Side, to: &Gd<Control>| {
            let path = from.get_path_to(to);
            from.clone().set_focus_neighbor(side, &path);
        };
        link(&tab, Side::BOTTOM, &chosen);
        let first = [Focus::CompEdit(0), Focus::CompAct(0)];
        let first = first.iter().find_map(|f| w.get(f)).cloned();
        for (i, row) in view::act_rows().iter().enumerate() {
            let cells: Vec<_> = row
                .iter()
                .flat_map(|(_, list)| list)
                .filter_map(|e| w.get(&Focus::Comp(e.num)))
                .collect();
            if i == 0 {
                for c in &cells {
                    link(c, Side::TOP, &tab);
                }
            }
            if let Some(last) = cells.last() {
                link(last, Side::RIGHT, first.as_ref().unwrap_or(last));
            }
        }
        for f in [Focus::CompAct(0), Focus::CompEdit(0), Focus::CompColour(0)] {
            if let Some(c) = w.get(&f) {
                link(c, Side::LEFT, &chosen);
            }
        }
    }

    // -- what the player does -------------------------------------------------------------------

    /// The focus came to companion `num`: its details.
    fn comp_choose(&mut self, num: u8) {
        let Some(mut m) = self.rpg.menu.take() else {
            return;
        };
        // (The focus may still come to a cell of the screen a rebuild just replaced.)
        let real = m.widgets.get(&Focus::Comp(num));
        if !real.is_some_and(|c| c.has_focus()) {
            self.rpg.menu = Some(m);
            return;
        }
        m.focus = Focus::Comp(num);
        // (Leaving for another one drops a name half typed.)
        let was = std::mem::replace(&mut m.comp.num, num);
        let dropped = m.comp.name.take().is_some();
        if was != num || dropped {
            for (n, style) in [(was, "cell"), (num, "cell_hover")] {
                if let Some(c) = m.widgets.get_mut(&Focus::Comp(n)) {
                    c.add_theme_stylebox_override("normal", &theme::piece_style(style));
                }
            }
            m.comp.happy = 0.0;
            if let Some(mut right) = m.comp.details.clone() {
                self.comp_details(&mut m, &mut right);
            }
            Self::comp_link(&mut m);
        }
        self.rpg.menu = Some(m);
    }

    /// Enter / a click on a companion: on to what can be done with it.
    fn comp_enter(&mut self, num: u8) {
        self.comp_choose(num);
        if let Some(w) = self
            .rpg
            .menu
            .as_mut()
            .and_then(|m| m.widgets.get_mut(&Focus::CompAct(0)))
        {
            w.call_deferred("grab_focus", &[]);
        }
    }

    /// Shows the look of the focused choice (or `over`, under the mouse), locked ones too.
    fn comp_try_on(&mut self, over: Option<Focus>) {
        let Some(num) = self.rpg.menu.as_ref().map(|m| m.comp.num) else {
            return;
        };
        let b = bond::record(self.acct(), num);
        if let Some(m) = &mut self.rpg.menu {
            let f = over.or(Some(m.focus));
            Self::comp_try(m, f, b.colour, b.wears);
        }
    }

    fn comp_try(m: &mut Menu, f: Option<Focus>, colour: u8, wears: u8) {
        let Some(e) = Self::comp_def(m.comp.num) else {
            return;
        };
        let (colour, wears) = match f {
            Some(Focus::CompColour(c)) => (c, wears),
            Some(Focus::CompWear(w)) => (colour, w),
            _ => (colour, wears),
        };
        if let Some(p) = &mut m.comp.portrait {
            (p.colour, p.wears) = (colour, wears);
        }
        let texts = [
            e.colours
                .get(usize::from(colour))
                .map(|c| format!("Colour: {}", c.name)),
            Some(format!(
                "Wears: {}",
                catalog()
                    .accessory(wears)
                    .map_or("nothing", |a| a.name.as_str())
            )),
        ];
        for (l, t) in m.comp.said.iter_mut().zip(texts) {
            if let (Some(l), Some(t)) = (l, t) {
                l.set_text(&t);
            }
        }
    }

    /// Takes the chosen one out, or sends it home.
    pub(super) fn act_comp_out(&mut self) {
        let Some(num) = self.rpg.menu.as_ref().map(|m| m.comp.num) else {
            return;
        };
        let out = self.character.appearance.style.companion == num;
        if !self.companion_take_out(if out { 0 } else { num }) {
            return;
        }
        let who = self.comp_who(num);
        self.menu_message(if out {
            format!("{who} went home")
        } else {
            format!("{who} comes along")
        });
        self.comp_done(Focus::CompAct(0), !out);
    }

    /// Opens the name field.
    pub(super) fn act_comp_rename(&mut self) {
        let Some(num) = self.rpg.menu.as_ref().map(|m| m.comp.num) else {
            return;
        };
        let name = bond::record(self.acct(), num).name;
        if let Some(m) = &mut self.rpg.menu {
            m.comp.name = Some(name);
            m.message_clear();
            // (Without a keyboard: names to pick from.)
            m.focus = Focus::CompEdit(match prefs::prompt_device() {
                Device::Keyboard => 0,
                Device::Gamepad => 2,
            });
        }
        self.menu_rebuild();
    }

    /// Ends the edit: keeps the name (empty: it goes by its species again) or not.
    pub(super) fn act_comp_name(&mut self, keep: bool) {
        let Some(m) = &mut self.rpg.menu else { return };
        let (num, Some(name)) = (m.comp.num, m.comp.name.take()) else {
            return;
        };
        if keep {
            let name = normalize_companion_name(&name);
            self.companion_edit(num, |b| b.name = name);
            let text = match bond::record(self.acct(), num).name {
                n if n.is_empty() => "It goes by its species".to_owned(),
                n => format!("Its name is {n}"),
            };
            self.menu_message(text);
        }
        self.comp_done(Focus::CompAct(1), keep);
    }

    fn comp_suggest(&mut self) {
        let Some(m) = &mut self.rpg.menu else { return };
        if let Some(name) = &m.comp.name {
            let next = view::suggest(name, usize::from(m.comp.num) * 5);
            m.comp.name = Some(next.to_owned());
        }
        m.focus = Focus::CompEdit(2);
        self.menu_rebuild();
    }

    /// Puts on a colour or an accessory, if it may have it yet.
    pub(super) fn act_comp_pick(&mut self, f: Focus) {
        let Some(num) = self.rpg.menu.as_ref().map(|m| m.comp.num) else {
            return;
        };
        let Some(e) = Self::comp_def(num) else { return };
        let level = bond::record(self.acct(), num).level();
        let (list, n) = match f {
            Focus::CompColour(n) => (view::colours(e, level), n),
            Focus::CompWear(n) => (view::wears_of(self.acct(), e, level), n),
            _ => return,
        };
        let Some(c) = list.into_iter().find(|c| c.num == n) else {
            return;
        };
        if let Some(l) = c.needs {
            self.menu_message(format!("{}: from bond {l}", c.name));
            self.comp_done(f, false);
            return;
        }
        self.companion_edit(num, |b| match f {
            Focus::CompColour(_) => b.colour = n,
            _ => b.wears = n,
        });
        self.comp_done(f, true);
    }

    fn comp_who(&self, num: u8) -> String {
        let name = bond::record(self.acct(), num).name;
        if name.is_empty() {
            Self::comp_def(num).map_or_else(String::new, |e| format!("The {}", e.name))
        } else {
            name
        }
    }

    fn comp_done(&mut self, focus: Focus, happy: bool) {
        if let Some(m) = &mut self.rpg.menu {
            m.focus = focus;
            if happy {
                m.comp.happy = 1.4;
            }
        }
        self.menu_rebuild();
    }

    /// Moves the portrait (every frame, also while the game is paused).
    pub(super) fn companions_tab_tick(&mut self, dt: f32) {
        let Some(c) = self.rpg.menu.as_mut().map(|m| &mut m.comp) else {
            return;
        };
        c.t += dt;
        c.happy = (c.happy - dt).max(0.0);
        let (t, happy) = (c.t, c.happy);
        if let Some(p) = &mut c.portrait
            && p.sheet.is_instance_valid()
        {
            let (row, col) = view::portrait(t, happy);
            p.show(row, col);
        }
    }

    // -- the UI tour ----------------------------------------------------------------------------

    /// Opens the tab on companion `id` with the focus on `f` (its own cell if `None`).
    pub(super) fn comp_tour(&mut self, id: &str, f: Option<Focus>) {
        self.open_menu(Tab::Companions);
        let num = catalog()
            .companions
            .iter()
            .find(|e| e.id == id)
            .map_or(0, |e| e.num);
        if let Some(m) = &mut self.rpg.menu {
            m.comp.num = num;
        }
        self.menu_focus(f.unwrap_or(Focus::Comp(num)));
    }
}
