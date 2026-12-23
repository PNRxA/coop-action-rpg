//! The glow of a wielded focus on the HUD: a meter with its gold band, and a pip for every light
//! that is up. It sits where the quiver does (a character wields one or the other).

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{CanvasLayer, Control, FileAccess, IControl, Texture2D};
use godot::prelude::*;

use super::theme;

const POS: Vector2 = Vector2::new(6.0, 62.0);
const UI_MANIFEST: &str = "res://assets/ui/ui.json";
const GAP: f32 = 2.0;
/// The tick at the gold band's beginning reaches this far to either side.
const TICK: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlowView {
    /// 0..1.
    pub glow: f32,
    /// Where the gold band begins.
    pub from: f32,
    pub bright: bool,
    pub out: bool,
    /// Row of the pips (`wisp`, `knot`, `coal`).
    pub row: &'static str,
    pub lights: u8,
    pub cap: u8,
}

/// Where the pieces are (`ui.json` entry `hud_glow`): [x, y, w, h] in the sheet.
#[derive(Debug, Clone, serde::Deserialize)]
struct Sheet {
    path: String,
    /// The meter's own cells: `frame`, `fill`, `fill_bright`, `fill_out`.
    rects: std::collections::HashMap<String, [f32; 4]>,
    /// The part of a cell that fills up.
    inner: [f32; 4],
    /// Where the gold band is drawn, 0..1 of the inner part.
    gold_band: [f32; 2],
    lights: Lights,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct Lights {
    rects: std::collections::HashMap<String, Pip>,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
struct Pip {
    on: [f32; 4],
    off: [f32; 4],
}

fn sheet(text: &str) -> Option<Sheet> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::from_value(v.get("hud_glow")?.clone()).ok()
}

#[derive(GodotClass)]
#[class(base = Control, init)]
pub struct GlowMeter {
    base: Base<Control>,
    view: GlowView,
    art: Option<(Gd<Texture2D>, Sheet)>,
}

#[godot_api]
impl IControl for GlowMeter {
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
        let mut b = self.base_mut();
        let mut piece = |r: [f32; 4], x: f32, y: f32, w: f32| {
            let size = Vector2::new(w.min(r[2]), r[3]);
            b.draw_texture_rect_region(
                &tex,
                Rect2::new(Vector2::new(x, y), size),
                Rect2::new(Vector2::new(r[0], r[1]), size),
            );
        };
        let Some(frame) = s.rects.get("frame").copied() else {
            return;
        };
        // The gold band is drawn from 60 % on; for someone who is bright sooner its beginning (the
        // tick) moves left and the gold behind it is drawn on.
        let gold = |k: f32| s.inner[0] + (k * s.inner[2]).round();
        let (drawn, from) = (gold(s.gold_band[0]) - TICK, gold(v.from) - TICK);
        let part = |x: f32, w: f32| [frame[0] + x, frame[1], w, frame[3]];
        let shift = (drawn - from).clamp(0.0, drawn - 4.0);
        if shift > 0.0 {
            let after = drawn + 2.0 * TICK + 2.0;
            piece(part(0.0, drawn - shift), 0.0, 0.0, frame[2]);
            piece(part(drawn, after - drawn), drawn - shift, 0.0, frame[2]);
            for i in 0..shift as u8 {
                piece(part(after, 1.0), after - shift + f32::from(i), 0.0, 1.0);
            }
            piece(part(after, frame[2] - after), after, 0.0, frame[2]);
        } else {
            piece(frame, 0.0, 0.0, frame[2]);
        }
        let fill = match (v.out, v.bright) {
            (true, _) => "fill_out",
            (_, true) => "fill_bright",
            _ => "fill",
        };
        if let Some(r) = s.rects.get(fill) {
            let [x, y, w, h] = s.inner;
            let w = (v.glow.clamp(0.0, 1.0) * w).round();
            piece([r[0] + x, r[1] + y, w, h], x, y, w);
        }
        if let Some(Pip { on, off }) = s.lights.rects.get(v.row) {
            for i in 0..v.cap {
                let r = if i < v.lights { *on } else { *off };
                let x = frame[2] + GAP + f32::from(i) * r[2];
                piece(r, x, (frame[3] - r[3]) / 2.0, r[2]);
            }
        }
    }
}

pub struct GlowHud {
    root: Gd<Control>,
    meter: Gd<GlowMeter>,
}

impl GlowHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("GlowHud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_visible(false);
        let mut meter = GlowMeter::new_alloc();
        meter.set_position(POS);
        meter.set_mouse_filter(MouseFilter::IGNORE);
        super::display::hang(&mut meter.clone().upcast(), true);
        root.add_child(&meter);
        layer.add_child(&root);
        Self { root, meter }
    }

    /// `None` hides it.
    pub fn set(&mut self, v: Option<GlowView>) {
        let shown = self.root.is_visible();
        let Some(mut v) = v else {
            if shown {
                self.root.set_visible(false);
            }
            return;
        };
        // (Whole pixels: a redraw only when one changes.)
        v.glow = (v.glow * 50.0).ceil() / 50.0;
        if self.meter.bind().view != v {
            let size = Vector2::new(56.0 + GAP + f32::from(v.cap) * 8.0, 10.0);
            self.meter.bind_mut().view = v;
            self.meter.set_size(size);
            self.meter.queue_redraw();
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
    fn the_manifest_names_every_piece() {
        let s = super::sheet(include_str!("../../../../godot/assets/ui/ui.json")).unwrap();
        for r in ["frame", "fill", "fill_bright", "fill_out"] {
            assert!(s.rects.contains_key(r), "{r}");
        }
        for r in ["wisp", "knot", "coal"] {
            assert!(s.lights.rects.contains_key(r), "{r}");
        }
        assert_eq!(s.inner[2], 50.0);
    }
}
