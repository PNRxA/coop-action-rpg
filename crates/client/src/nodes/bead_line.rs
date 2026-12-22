//! `BeadLine`: a tether between foes (Linked trials): beads of light strung along a line, drawn
//! upright on whole pixels. Calm it is round and pale; when its window runs it turns into
//! jagged ember links, so the change is not colour alone.

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use crate::logic::vfx::SheetDef;

const SHEET: &str = "tether_bead";
/// Pixels between two beads.
const STEP: f32 = 8.0;

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct BeadLine {
    base: Base<Node2D>,
    points: Vec<Vector2>,
    urgent: bool,
    t: f32,
    sheet: Option<(Gd<Texture2D>, SheetDef)>,
}

impl BeadLine {
    pub fn set_line(&mut self, points: Vec<Vector2>, urgent: bool, dt: f32) {
        let show = points.len() >= 2;
        self.points = points;
        self.urgent = urgent;
        // (Calm: the glint stands still.)
        if !super::prefs::calm() {
            self.t += dt;
        }
        let mut b = self.base_mut();
        b.set_visible(show);
        if show {
            b.queue_redraw();
        }
    }
}

#[godot_api]
impl INode2D for BeadLine {
    fn ready(&mut self) {
        self.sheet = super::fx::sheet(SHEET)
            .and_then(|d| super::fx::sheet_texture(SHEET, &d).map(|t| (t, d)));
        self.base_mut()
            .set_material(&super::lighting::unshaded_material());
    }

    fn draw(&mut self) {
        let Some((tex, def)) = self.sheet.clone() else {
            return;
        };
        let cell = Vector2::new(def.cell[0] as f32, def.cell[1] as f32);
        let row = def.row(if self.urgent { "urgent" } else { "calm" }) as f32;
        let points = std::mem::take(&mut self.points);
        let step = def.frame_at(self.t);
        let mut n = 0;
        let mut b = self.base_mut();
        for w in points.windows(2) {
            let (a, d) = (w[0], w[1] - w[0]);
            let count = (d.length() / STEP).floor().max(1.0);
            for k in 0..=count as u32 {
                // The glint runs along the string.
                let f = (step + def.frames - n % def.frames) % def.frames;
                n += 1;
                let at = (a + d * (k as f32 / count)).round() - (cell / 2.0).floor();
                b.draw_texture_rect_region(
                    &tex,
                    Rect2::new(at, cell),
                    Rect2::new(Vector2::new(f as f32 * cell.x, row * cell.y), cell),
                );
            }
        }
    }
}
