//! The quiver of a ranged weapon on the HUD: one pip per shot, the next one filling up. A small
//! piece of its own between the player frame's status row and the quest tracker, shown only
//! while such a weapon is wielded.

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{CanvasLayer, Control, FileAccess, IControl, Texture2D};
use godot::prelude::*;

use super::theme;

// (Two pixels clear of the coins above, two of the tracker below.)
const POS: Vector2 = Vector2::new(6.0, 62.0);
const UI_MANIFEST: &str = "res://assets/ui/ui.json";
const CELL: Vector2 = Vector2::new(8.0, 12.0);

/// What it shows.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct QuiverView {
    /// Row of the sheet (`arrow`, `bolt`, `stone`).
    pub row: &'static str,
    pub cur: u8,
    pub cap: u8,
    /// Its last shot is the finisher (drawn gold).
    pub armed: bool,
    /// 0..1 of the next shot coming back.
    pub progress: f32,
}

/// Where the cells are (`ui.json` entry `hud_quiver`).
#[derive(Debug, Clone, serde::Deserialize)]
struct Sheet {
    path: String,
    rows: std::collections::HashMap<String, u32>,
    columns: std::collections::HashMap<String, u32>,
}

fn sheet(text: &str) -> Option<Sheet> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::from_value(v.get("hud_quiver")?.clone()).ok()
}

#[derive(GodotClass)]
#[class(base = Control, init)]
pub struct QuiverPips {
    base: Base<Control>,
    view: QuiverView,
    art: Option<(Gd<Texture2D>, Sheet)>,
}

#[godot_api]
impl IControl for QuiverPips {
    fn ready(&mut self) {
        if FileAccess::file_exists(UI_MANIFEST) {
            let text = FileAccess::get_file_as_string(UI_MANIFEST).to_string();
            self.art = sheet(&text).and_then(|s| Some((theme::texture(&s.path)?, s)));
        }
    }

    fn draw(&mut self) {
        let Some((tex, s)) = self.art.clone() else {
            return;
        };
        let v = self.view;
        let row = s.rows.get(v.row).copied().unwrap_or(0) as f32;
        let col = |k: &str| s.columns.get(k).copied().unwrap_or(0) as f32;
        let mut b = self.base_mut();
        let mut cell = |i: u8, column: &str, from: f32| {
            let size = Vector2::new(CELL.x, CELL.y - from);
            let src = Vector2::new(col(column) * CELL.x, row * CELL.y + from);
            let dst = Vector2::new(f32::from(i) * CELL.x, from);
            b.draw_texture_rect_region(&tex, Rect2::new(dst, size), Rect2::new(src, size));
        };
        for i in 0..v.cap {
            if i >= v.cur {
                cell(i, "empty", 0.0);
                if i == v.cur && v.progress > 0.0 {
                    cell(i, "filling", ((1.0 - v.progress) * CELL.y).round());
                }
            } else if v.cur == 1 && v.cap > 1 && v.armed {
                cell(i, "last", 0.0);
            } else {
                cell(i, "full", 0.0);
            }
        }
    }
}

pub struct QuiverHud {
    root: Gd<Control>,
    pips: Gd<QuiverPips>,
}

impl QuiverHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        // A full-view holder, so the piece grows with the UI scale about its own corner.
        let mut root = Control::new_alloc();
        root.set_name("QuiverHud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_visible(false);
        let mut pips = QuiverPips::new_alloc();
        pips.set_position(POS);
        pips.set_mouse_filter(MouseFilter::IGNORE);
        super::display::hang(&mut pips.clone().upcast(), true);
        root.add_child(&pips);
        layer.add_child(&root);
        Self { root, pips }
    }

    /// `None` hides it.
    pub fn set(&mut self, v: Option<QuiverView>) {
        let shown = self.root.is_visible();
        let Some(mut v) = v else {
            if shown {
                self.root.set_visible(false);
            }
            return;
        };
        // (Whole pixels: a redraw only when one changes.)
        v.progress = (v.progress * CELL.y).ceil() / CELL.y;
        if self.pips.bind().view != v {
            let size = Vector2::new(f32::from(v.cap) * CELL.x, CELL.y);
            self.pips.bind_mut().view = v;
            self.pips.set_size(size);
            self.pips.queue_redraw();
        }
        if !shown {
            self.root.set_visible(true);
        }
    }

    pub fn free(&mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_manifest_names_every_cell() {
        let s = super::sheet(include_str!("../../../../godot/assets/ui/ui.json")).unwrap();
        for r in ["arrow", "bolt", "stone"] {
            assert!(s.rows.contains_key(r), "{r}");
        }
        for c in ["full", "empty", "last", "filling"] {
            assert!(s.columns.contains_key(c), "{c}");
        }
    }
}
