//! Decorating a lodging (the owner, in their own room): a cursor on the room's grid, the
//! pieces in storage along a palette, place / pick up / flip / store, with the keyboard, the
//! mouse or a gamepad. Every change goes through `logic::lodging::layout` (the same rules a
//! visitor's client checks), is saved and sent to the room (rate-limited).
//!
//! | | keyboard | gamepad | mouse |
//! | --- | --- | --- | --- |
//! | move the cursor | arrows / WASD | D-pad / stick | move |
//! | place / pick up | Space / Enter | (A) | left click |
//! | flip | J / X | (X) | right click |
//! | put back into storage | Q | (Y) | - |
//! | previous / next piece | G / Shift | LB / RB | click the palette |
//! | done | Esc | (B) / Start | the Done button |

use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::nine_patch_rect::AxisStretchMode;
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, Control, HBoxContainer, Input, Label, NinePatchRect, Node2D, PanelContainer, Sprite2D,
    VBoxContainer,
};
use godot::global::MouseButton;
use godot::prelude::*;

use super::lodging::{CELL, cell_px, px_cell, tex};
use super::{Game, Session};
use crate::logic::lodging::catalog::catalog;
use crate::logic::lodging::layout::{self, GRID_H, GRID_W, PlaceError, Placed};
use crate::logic::math::V2;
use crate::nodes::{audio, gv, theme};

/// Palette buttons shown at once.
const PAL_SHOWN: usize = 9;
/// The panel's top edge at the bottom of the screen, and at the top: it moves out of the way of
/// the cursor (low while working on the upper half of the room, high for the floor).
const PANEL_LOW: f32 = 360.0 - 92.0;
const PANEL_HIGH: f32 = 4.0;

/// What the cursor carries: a piece from storage (`from: None`) or one picked up from the room.
#[derive(Clone)]
struct Held {
    placed: Placed,
    from: Option<(u8, u8)>,
}

pub(super) struct Edit {
    cx: i32,
    cy: i32,
    held: Option<Held>,
    /// Palette selection (index into the stored pieces).
    pal: usize,
    panel: Gd<Control>,
    budget: Gd<Label>,
    info: Gd<Label>,
    pal_row: Gd<HBoxContainer>,
    cursor: Cursor,
    ghost: Gd<Sprite2D>,
    repeat: f32,
    mouse: Vector2,
    /// Frames in edit mode (the screen is logged once it has settled).
    frames: u32,
    buttons_prev: (bool, bool),
    msg: Option<(String, f32)>,
}

impl Edit {
    pub fn focus(&self) -> V2 {
        cell_px(self.cx as f32 + 0.5, self.cy as f32 + 2.0)
    }
}

/// What the cursor says, by shape first: open brackets, a closed frame with a tick, a toothed
/// frame with a cross. Status colours follow Settings -> Access.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Free,
    Fits,
    Refused,
}

/// The frame around a cell or piece (`lodgings/edit.png`, a nine-patch) and its badge.
struct Cursor {
    root: Gd<Node2D>,
    frame: Gd<NinePatchRect>,
    badge: Gd<Sprite2D>,
}

/// The frame stands this far outside the piece, so it never covers it.
const FRAME_OUT: f32 = 4.0;

impl Cursor {
    fn new() -> Self {
        let mut root = Node2D::new_alloc();
        root.set_z_index(40);
        root.set_material(&crate::nodes::lighting::unshaded_material());
        let mut frame = NinePatchRect::new_alloc();
        if let Some(t) = tex("res://assets/lodgings/edit.png") {
            frame.set_texture(&t);
        }
        for side in [Side::LEFT, Side::TOP, Side::RIGHT, Side::BOTTOM] {
            frame.set_patch_margin(side, 8);
        }
        frame.set_h_axis_stretch_mode(AxisStretchMode::TILE);
        frame.set_v_axis_stretch_mode(AxisStretchMode::TILE);
        frame.set_mouse_filter(MouseFilter::IGNORE);
        let mut badge = Sprite2D::new_alloc();
        if let Some(t) = tex("res://assets/lodgings/edit_badges.png") {
            badge.set_texture(&t);
        }
        badge.set_hframes(3);
        root.add_child(&frame);
        root.add_child(&badge);
        crate::nodes::fx::inherit_material(&root.clone().upcast());
        Self { root, frame, badge }
    }

    fn put(&mut self, area: Rect2, mark: Mark) {
        let (cell, tint) = match mark {
            Mark::Free => (0, Color::WHITE),
            Mark::Fits => (1, theme::good()),
            Mark::Refused => (2, theme::bad()),
        };
        self.frame.set_region_rect(Rect2::new(
            Vector2::new(24.0 * cell as f32, 0.0),
            Vector2::new(24.0, 24.0),
        ));
        let out = Vector2::new(FRAME_OUT, FRAME_OUT);
        self.frame.set_position(area.position - out);
        self.frame.set_size(area.size + out * 2.0);
        self.frame.set_modulate(tint);
        self.badge.set_frame(cell);
        self.badge.set_modulate(tint);
        self.badge
            .set_position(area.position + Vector2::new(area.size.x + 4.0, -4.0));
    }
}

fn just(a: &str) -> bool {
    crate::nodes::hands::just_pressed(a)
}

impl Game {
    pub(super) fn lodging_open_edit(&mut self, s: &mut Session) {
        if !s.lodging.in_own() || s.lodging.edit.is_some() {
            return;
        }
        let mut panel = Control::new_alloc();
        panel.set_anchors_preset(LayoutPreset::FULL_RECT);
        panel.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut panel);
        let mut frame = PanelContainer::new_alloc();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        let mut top = HBoxContainer::new_alloc();
        let mut title = Label::new_alloc();
        title.set_text("Decorating");
        title.add_theme_color_override("font_color", theme::COL_ACCENT);
        top.add_child(&title);
        let mut budget = Label::new_alloc();
        budget.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        budget.add_theme_color_override("font_color", theme::COL_DIM);
        budget.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        budget.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
        top.add_child(&budget);
        let gd = self.to_gd();
        let mut done = crate::nodes::ui::button("Done");
        done.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        done.set_focus_mode(godot::classes::control::FocusMode::NONE);
        done.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.lodging_edit_done_clicked());
        top.add_child(&done);
        col.add_child(&top);
        let mut pal_row = HBoxContainer::new_alloc();
        pal_row.add_theme_constant_override("separation", 2);
        pal_row.set_custom_minimum_size(Vector2::new(0.0, 30.0));
        col.add_child(&pal_row);
        let mut info = Label::new_alloc();
        info.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        info.set_autowrap_mode(AutowrapMode::WORD_SMART);
        info.set_custom_minimum_size(Vector2::new(600.0, 10.0));
        col.add_child(&info);
        let mut hint = Label::new_alloc();
        hint.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        hint.add_theme_color_override("font_color", theme::COL_DIM);
        hint.set_autowrap_mode(AutowrapMode::WORD_SMART);
        hint.set_custom_minimum_size(Vector2::new(600.0, 0.0));
        hint.set_text(&super::coop::hint_line(&[
            ("leftright", ""),
            ("updown", "move"),
            ("jump", "place / pick up"),
            ("attack", "flip"),
            ("use_potion", "store"),
            ("ping", "prev"),
            ("dash", "next piece"),
            ("back", "done"),
        ]));
        col.add_child(&hint);
        frame.add_child(&col);
        frame.set_position(Vector2::new(theme::SCREEN_MARGIN, PANEL_LOW));
        frame.set_custom_minimum_size(Vector2::new(640.0 - 2.0 * theme::SCREEN_MARGIN, 0.0));
        panel.add_child(&frame);
        s.lodging.layer.add_child(&panel);
        let cursor = Cursor::new();
        let mut ghost = Sprite2D::new_alloc();
        ghost.set_centered(false);
        ghost.set_z_index(39);
        ghost.set_material(&crate::nodes::lighting::unshaded_material());
        if let Some(t) = tex("res://assets/lodgings/furnishings.png") {
            ghost.set_texture(&t);
        }
        ghost.set_region_enabled(true);
        ghost.set_visible(false);
        if let Some(r) = &mut s.zone.root {
            r.add_child(&cursor.root);
            r.add_child(&ghost);
        }
        let feet = s.player.bind().feet();
        let (cx, _) = px_cell(feet);
        s.lodging.edit = Some(Edit {
            cx: cx.clamp(0, i32::from(GRID_W) - 1),
            cy: 0,
            held: None,
            pal: 0,
            panel,
            budget,
            info,
            pal_row,
            cursor,
            ghost,
            repeat: 0.0,
            // (Where the mouse rests now: the cursor starts at the player, not under it.)
            mouse: s
                .zone
                .root
                .as_ref()
                .and_then(|r| r.get_viewport())
                .map_or(Vector2::ZERO, |v| v.get_mouse_position()),
            buttons_prev: (true, true),
            frames: 0,
            msg: None,
        });
        audio::play(crate::logic::audio::ev::INVENTORY_OPEN);
        // (Wheel steps from before edit mode don't turn the palette.)
        let _ = crate::nodes::prefs::take_wheel();
        godot_print!("[lodge] edit mode on");
        self.lodging_edit_refresh(s);
    }

    /// Leaves edit mode (a held piece goes back where it was, or into storage).
    pub(super) fn lodging_close_edit(&mut self, s: &mut Session, sound: bool) {
        let Some(mut e) = s.lodging.edit.take() else {
            return;
        };
        if let Some(h) = e.held.take()
            && let Some((x, y)) = h.from
        {
            let cat = catalog();
            let mut p = h.placed;
            p.x = x;
            p.y = y;
            if cat.get(&p.key).is_some() {
                self.character.lodging.room.items.push(p);
                self.lodging_changed(s);
            }
        }
        e.panel.queue_free();
        e.cursor.root.queue_free();
        e.ghost.queue_free();
        if sound {
            audio::play(crate::logic::audio::ev::INVENTORY_CLOSE);
        }
        godot_print!(
            "[lodge] edit mode off: {} pieces, {} points, hash={:08x}",
            self.character.lodging.room.items.len(),
            self.character.lodging.room.budget_used(catalog()),
            s.lodging.hash
        );
    }

    fn lodging_edit_done_clicked(&mut self) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        self.lodging_close_edit(&mut s, true);
        self.session = Some(s);
    }

    fn lodging_edit_palette_clicked(&mut self, i: usize) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        if let Some(e) = &mut s.lodging.edit {
            e.pal = i;
        }
        self.lodging_edit_take_selected(&mut s);
        self.session = Some(s);
    }

    /// Pieces in storage, in catalogue order.
    fn lodging_stored(&self) -> Vec<(String, usize)> {
        self.character.lodging.stored(catalog())
    }

    /// Rebuilds the palette and the labels.
    pub(super) fn lodging_edit_refresh(&mut self, s: &mut Session) {
        let cat = catalog();
        let stored = self.lodging_stored();
        let room = &self.character.lodging.room;
        let gd = self.to_gd();
        let Some(e) = &mut s.lodging.edit else { return };
        if !stored.is_empty() {
            e.pal = e.pal.min(stored.len() - 1);
        }
        e.budget.set_text(&format!(
            "budget {}/{}  pieces {}/{}  lights {}/{}",
            room.budget_used(cat),
            layout::BUDGET,
            room.items.len(),
            layout::MAX_PIECES,
            room.lights(cat),
            layout::MAX_LIGHTS
        ));
        for mut c in e.pal_row.get_children().iter_shared() {
            c.queue_free();
        }
        let start = e.pal.saturating_sub(PAL_SHOWN / 2);
        let start = start.min(stored.len().saturating_sub(PAL_SHOWN));
        for (i, (key, n)) in stored.iter().enumerate().skip(start).take(PAL_SHOWN) {
            let mut b = Button::new_alloc();
            b.set_custom_minimum_size(Vector2::new(56.0, 28.0));
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            if let Some(icon) = super::lodging::piece_icon(key) {
                b.set_button_icon(&icon);
                b.set_expand_icon(true);
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            }
            b.set_text(&format!("x{n}"));
            b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            if i == e.pal {
                theme::set_row(&mut b, true);
            }
            b.set_tooltip_text(&cat.get(key).map_or(key.clone(), |d| d.name.clone()));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.lodging_edit_palette_clicked(i));
            e.pal_row.add_child(&b);
        }
        if stored.is_empty() {
            let mut l = Label::new_alloc();
            l.set_text("Storage is empty: buy pieces at Bram's cart, craft them, or earn them");
            l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            l.add_theme_color_override("font_color", theme::COL_DIM);
            e.pal_row.add_child(&l);
        }
    }

    fn lodging_edit_msg(s: &mut Session, msg: String) {
        if let Some(e) = &mut s.lodging.edit {
            e.msg = Some((msg, 2.5));
        }
    }

    /// Takes the selected palette piece onto the cursor.
    fn lodging_edit_take_selected(&mut self, s: &mut Session) {
        let stored = self.lodging_stored();
        let Some(e) = &mut s.lodging.edit else { return };
        let Some((key, _)) = stored.get(e.pal) else {
            return;
        };
        if let Some(h) = &e.held
            && h.from.is_some()
        {
            return;
        }
        e.held = Some(Held {
            placed: Placed::new(key, 0, 0),
            from: None,
        });
        audio::play(crate::logic::audio::ev::UI_MOVE);
        self.lodging_edit_refresh(s);
    }

    /// Where the held piece would go (snapped), and whether it may.
    fn lodging_edit_target(&self, e: &Edit) -> Option<(u8, u8, Result<(), PlaceError>)> {
        let cat = catalog();
        let h = e.held.as_ref()?;
        let d = cat.get(&h.placed.key)?;
        let room = &self.character.lodging.room;
        let x = (e.cx - i32::from(d.w) / 2).clamp(0, i32::from(GRID_W - d.w.min(GRID_W))) as u8;
        let y = e.cy.clamp(0, i32::from(GRID_H) - 1) as u8;
        let (x, y) = room.snap(cat, d, x, y, None);
        let owned = self.character.lodging.owned_count(cat, &d.key);
        let ok = if h.from.is_none() && room.count_of(&d.key) >= owned {
            Err(PlaceError::NotOwned)
        } else {
            room.check(cat, d, x, y, None)
        };
        Some((x, y, ok))
    }

    pub(super) fn lodging_edit_tick(&mut self, s: &mut Session, dt: f32) {
        if s.lodging.edit.is_none() {
            return;
        }
        if !s.lodging.in_own() {
            self.lodging_close_edit(s, false);
            return;
        }
        if let Some(e) = &mut s.lodging.edit {
            e.frames += 1;
            if e.frames == 3 {
                // What covers the room while decorating (nothing should: docs/LODGINGS.md).
                godot_print!(
                    "[lodge] edit view: hud={} quest_tracker={} skill_toasts={}",
                    s.rpg.hud.is_visible(),
                    s.quests.hud.tracker_on_screen(),
                    s.skills.toasts.is_visible()
                );
            }
        }
        // The developer tools have the input. The mouse is read directly, so blanking the input
        // map doesn't cover it: no click, and no jump of the cursor when they close.
        if crate::nodes::prefs::input_blanked() {
            if let (Some(e), Some(r)) = (&mut s.lodging.edit, &s.zone.root) {
                e.buttons_prev = (true, true);
                e.mouse = r
                    .get_viewport()
                    .map_or(Vector2::ZERO, |v| v.get_mouse_position());
            }
            self.lodging_edit_draw(s, dt);
            return;
        }
        // (The press that chose Decorate in the ledger's menu is still "just pressed" on the
        // first frame: it must not also take a piece or leave at once.)
        if s.lodging.edit.as_ref().is_some_and(|e| e.frames <= 1) {
            return;
        }
        let input = Input::singleton();
        // Done / cancel.
        if just("menu") || just("ui_cancel") {
            let holding = s.lodging.edit.as_ref().is_some_and(|e| e.held.is_some());
            if holding {
                self.lodging_edit_drop_held(s);
            } else {
                self.lodging_close_edit(s, true);
                return;
            }
        }
        // Cursor: keys (with repeat) and the mouse.
        {
            let Some(e) = &mut s.lodging.edit else { return };
            let dirs = [
                ("move_left", -1, 0),
                ("move_right", 1, 0),
                ("move_up", 0, 1),
                ("move_down", 0, -1),
            ];
            let held_any = dirs.iter().any(|(a, _, _)| input.is_action_pressed(*a));
            let mut step = false;
            if dirs.iter().any(|(a, _, _)| just(a)) {
                step = true;
                e.repeat = 0.3;
            } else if held_any {
                e.repeat -= dt;
                if e.repeat <= 0.0 {
                    step = true;
                    e.repeat = 0.05;
                }
            }
            if step {
                for (a, dx, dy) in dirs {
                    if input.is_action_pressed(a) {
                        e.cx += dx;
                        e.cy += dy;
                    }
                }
            }
            if let Some(r) = &s.zone.root {
                let m = r.get_global_mouse_position();
                let screen = r
                    .get_viewport()
                    .map_or(Vector2::ZERO, |v| v.get_mouse_position());
                let over_panel = e
                    .panel
                    .get_child(0)
                    .and_then(|c| c.try_cast::<Control>().ok())
                    .is_some_and(|f| f.get_global_rect().contains_point(screen));
                // (Only when the mouse itself moved: the camera follows the cursor, so the
                // world point under a resting mouse changes as the room scrolls, and the
                // keyboard / pad cursor used to jump back to it.)
                if (screen - e.mouse).length() > 0.5 && !over_panel {
                    let (cx, cy) = px_cell(V2::new(m.x, m.y));
                    e.cx = cx;
                    e.cy = cy;
                }
                e.mouse = screen;
            }
            e.cx = e.cx.clamp(0, i32::from(GRID_W) - 1);
            e.cy = e.cy.clamp(0, i32::from(GRID_H) - 1);
            let y = if e.cy < i32::from(GRID_H) / 2 {
                PANEL_HIGH
            } else {
                PANEL_LOW
            };
            if let Some(mut f) = e
                .panel
                .get_child(0)
                .and_then(|c| c.try_cast::<Control>().ok())
                && (f.get_position().y - y).abs() > 0.5
            {
                f.set_position(Vector2::new(theme::SCREEN_MARGIN, y));
            }
        }
        // Mouse buttons (edges), over the room only.
        let (left, right) = (
            input.is_mouse_button_pressed(MouseButton::LEFT),
            input.is_mouse_button_pressed(MouseButton::RIGHT),
        );
        let over_room = match (&s.zone.root, &s.lodging.edit) {
            (Some(r), Some(e)) => {
                let screen = r
                    .get_viewport()
                    .map_or(Vector2::ZERO, |v| v.get_mouse_position());
                !e.panel
                    .get_child(0)
                    .and_then(|c| c.try_cast::<Control>().ok())
                    .is_some_and(|f| f.get_global_rect().contains_point(screen))
            }
            _ => false,
        };
        let (click_l, click_r) = {
            let e = s.lodging.edit.as_mut().expect("edit");
            let c = (
                left && !e.buttons_prev.0 && over_room,
                right && !e.buttons_prev.1 && over_room,
            );
            e.buttons_prev = (left, right);
            c
        };
        // The mouse wheel turns the palette too (down / right: next).
        let wheel = crate::nodes::prefs::take_wheel();
        if just("ping") || just("dash") || wheel != 0 {
            let n = self.lodging_stored().len().max(1);
            let step = if just("ping") {
                -1
            } else if just("dash") {
                1
            } else {
                wheel
            };
            if let Some(e) = &mut s.lodging.edit {
                e.pal = (e.pal as i64 + i64::from(step)).rem_euclid(n as i64) as usize;
                godot_print!("[lodge] palette {} of {n} ({step:+})", e.pal + 1);
                if e.held.as_ref().is_some_and(|h| h.from.is_none()) {
                    e.held = None;
                }
            }
            self.lodging_edit_refresh(s);
            self.lodging_edit_take_selected(s);
        }
        if just("jump") || (just("ui_accept") && !just("ping")) || click_l {
            self.lodging_edit_primary(s);
        }
        if just("attack") || click_r {
            self.lodging_edit_flip(s);
        }
        if just("use_potion") {
            self.lodging_edit_store(s);
        }
        self.lodging_edit_draw(s, dt);
    }

    /// Place what is held, or pick up what is under the cursor, or take the selected piece.
    fn lodging_edit_primary(&mut self, s: &mut Session) {
        let cat = catalog();
        let Some(e) = &s.lodging.edit else { return };
        if e.held.is_some() {
            let Some((x, y, ok)) = self.lodging_edit_target(e) else {
                return;
            };
            if let Err(err) = ok {
                audio::play(crate::logic::audio::ev::UI_CANCEL);
                Self::lodging_edit_msg(s, format!("Can't place it: {err}"));
                return;
            }
            let h = s
                .lodging
                .edit
                .as_mut()
                .and_then(|e| e.held.take())
                .expect("held");
            let mut p = h.placed;
            p.x = x;
            p.y = y;
            // Supports first: a small piece on a surface goes after it (it already is: last).
            self.character.lodging.room.items.push(p.clone());
            godot_print!(
                "[lodge] placed {} at {x},{y}{}",
                p.key,
                if h.from.is_some() { " (moved)" } else { "" }
            );
            audio::play(crate::logic::audio::ev::LODGE_PLACE);
            s.quests.push(crate::logic::quests::QuestEvent::Action(
                crate::logic::quests::data::Action::PlaceFurnishing,
            ));
            self.lodging_changed(s);
            self.lodging_edit_refresh(s);
            return;
        }
        let (cx, cy) = (e.cx, e.cy);
        let room = &self.character.lodging.room;
        if let Some(i) = room.at(cat, cx as u8, cy as u8) {
            match self.character.lodging.room.remove(cat, i) {
                Ok(p) => {
                    let from = Some((p.x, p.y));
                    godot_print!("[lodge] picked up {}", p.key);
                    if let Some(e) = &mut s.lodging.edit {
                        e.held = Some(Held { placed: p, from });
                    }
                    audio::play(crate::logic::audio::ev::LODGE_PICKUP);
                    self.lodging_changed(s);
                    self.lodging_edit_refresh(s);
                }
                Err(err) => {
                    audio::play(crate::logic::audio::ev::UI_CANCEL);
                    Self::lodging_edit_msg(s, format!("Can't pick it up: {err}"));
                }
            }
        } else {
            self.lodging_edit_take_selected(s);
        }
    }

    fn lodging_edit_flip(&mut self, s: &mut Session) {
        let cat = catalog();
        let Some(e) = &mut s.lodging.edit else { return };
        if let Some(h) = &mut e.held {
            h.placed.flags ^= 1;
            audio::play(crate::logic::audio::ev::LODGE_FLIP);
            return;
        }
        let (cx, cy) = (e.cx as u8, e.cy as u8);
        if let Some(i) = self.character.lodging.room.at(cat, cx, cy) {
            self.character.lodging.room.flip(i);
            godot_print!(
                "[lodge] flipped {}",
                self.character.lodging.room.items[i].key
            );
            audio::play(crate::logic::audio::ev::UI_MOVE);
            self.lodging_changed(s);
        }
    }

    /// Back into storage: what is held, else what is under the cursor.
    fn lodging_edit_store(&mut self, s: &mut Session) {
        let cat = catalog();
        let Some(e) = &mut s.lodging.edit else { return };
        if let Some(h) = e.held.take() {
            godot_print!("[lodge] stored {}", h.placed.key);
            audio::play(crate::logic::audio::ev::LODGE_STORE);
            self.lodging_edit_refresh(s);
            return;
        }
        let (cx, cy) = (e.cx as u8, e.cy as u8);
        if let Some(i) = self.character.lodging.room.at(cat, cx, cy) {
            match self.character.lodging.room.remove(cat, i) {
                Ok(p) => {
                    godot_print!("[lodge] stored {}", p.key);
                    audio::play(crate::logic::audio::ev::LODGE_STORE);
                    self.lodging_changed(s);
                    self.lodging_edit_refresh(s);
                }
                Err(err) => Self::lodging_edit_msg(s, format!("Can't store it: {err}")),
            }
        }
    }

    /// Esc while holding: a moved piece goes back where it was; a new one back to storage.
    fn lodging_edit_drop_held(&mut self, s: &mut Session) {
        let Some(e) = &mut s.lodging.edit else { return };
        let Some(h) = e.held.take() else { return };
        if let Some((x, y)) = h.from {
            let mut p = h.placed;
            p.x = x;
            p.y = y;
            self.character.lodging.room.items.push(p);
            self.lodging_changed(s);
        }
        self.lodging_edit_refresh(s);
    }

    fn lodging_edit_draw(&mut self, s: &mut Session, dt: f32) {
        let cat = catalog();
        let target = s
            .lodging
            .edit
            .as_ref()
            .and_then(|e| self.lodging_edit_target(e));
        let room = self.character.lodging.room.clone();
        let Some(e) = &mut s.lodging.edit else { return };
        // The cursor: the held piece's outline, else the piece under it, else its cell.
        let (x0, y0, w, h) = match (&e.held, target) {
            (Some(hd), Some((x, y, _))) => {
                let d = cat.get(&hd.placed.key);
                (
                    f32::from(x),
                    f32::from(y),
                    d.map_or(1.0, |d| f32::from(d.w)),
                    d.map_or(1.0, |d| f32::from(d.h)),
                )
            }
            _ => match room
                .at(cat, e.cx as u8, e.cy as u8)
                .and_then(|i| room.rect(cat, i))
            {
                Some(r) => (
                    f32::from(r.x0),
                    f32::from(r.y0),
                    f32::from(r.x1 - r.x0),
                    f32::from(r.y1 - r.y0),
                ),
                None => (e.cx as f32, e.cy as f32, 1.0, 1.0),
            },
        };
        let bl = cell_px(x0, y0);
        let (pw, ph) = (w * CELL, h * CELL);
        let area = Rect2::new(Vector2::new(bl.x, bl.y - ph), Vector2::new(pw, ph));
        e.cursor.put(area, Mark::Free);
        let mut text = String::new();
        match (&e.held, target) {
            (Some(hd), Some((_, _, ok))) => {
                if let Some(d) = cat.get(&hd.placed.key) {
                    let [ax, ay, aw, ah] = d.atlas;
                    e.ghost.set_region_rect(Rect2::new(
                        Vector2::new(f32::from(ax), f32::from(ay)),
                        Vector2::new(f32::from(aw), f32::from(ah)),
                    ));
                    e.ghost.set_flip_h(hd.placed.flipped());
                    e.ghost.set_position(Vector2::new(bl.x, bl.y - ph));
                    e.ghost.set_visible(true);
                    let good = ok.is_ok();
                    // Status colours follow Settings -> Access (colour-blind: blue / orange);
                    // the line under the cursor says OK / NO either way.
                    let tint = if good {
                        crate::nodes::theme::good()
                    } else {
                        crate::nodes::theme::bad()
                    };
                    e.ghost.set_modulate(if good {
                        tint.lerp(Color::WHITE, 0.55).with_alpha(0.85)
                    } else {
                        tint.lerp(Color::WHITE, 0.25).with_alpha(0.7)
                    });
                    let mark = if good { Mark::Fits } else { Mark::Refused };
                    e.cursor.put(area, mark);
                    text = match ok {
                        Ok(()) => format!("{}: OK to place here", d.name),
                        Err(err) => format!("{}: NO, {err}", d.name),
                    };
                }
            }
            _ => {
                e.ghost.set_visible(false);
                text = match room.at(cat, e.cx as u8, e.cy as u8) {
                    Some(i) => {
                        let k = &room.items[i].key;
                        format!(
                            "{}: pick up to move, flip, or store",
                            cat.get(k).map_or(k.as_str(), |d| d.name.as_str())
                        )
                    }
                    None => {
                        let stored = self.character.lodging.stored(cat);
                        match stored.get(e.pal) {
                            Some((k, n)) => format!(
                                "Selected: {} ({n} in storage). Place picks it up.",
                                cat.get(k).map_or(k.as_str(), |d| d.name.as_str())
                            ),
                            None => "Nothing in storage".to_owned(),
                        }
                    }
                };
            }
        }
        if let Some((m, t)) = &mut e.msg {
            *t -= dt;
            if *t > 0.0 {
                text = m.clone();
            } else {
                e.msg = None;
            }
        }
        if e.info.get_text().to_string() != text {
            e.info.set_text(&text);
        }
        let _ = gv(V2::ZERO);
    }

    /// Test hooks: place a piece through the same rules as the cursor (None when refused).
    pub(super) fn lodging_edit_place(
        &mut self,
        s: &mut Session,
        key: &str,
        x: u8,
        y: u8,
        flags: u8,
    ) -> Result<usize, PlaceError> {
        let cat = catalog();
        let owned = self.character.lodging.owned_count(cat, key);
        let r = self
            .character
            .lodging
            .room
            .place(cat, key, x, y, flags, owned);
        if r.is_ok() {
            godot_print!("[lodge] placed {key} at {x},{y}");
            s.quests.push(crate::logic::quests::QuestEvent::Action(
                crate::logic::quests::data::Action::PlaceFurnishing,
            ));
            self.lodging_changed(s);
            self.lodging_edit_refresh(s);
        }
        r
    }
}
