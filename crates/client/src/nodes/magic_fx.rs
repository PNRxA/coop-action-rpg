//! `MagicFx`: draws the focuses' world art — wisps, needles, coals, burning ground, knots and
//! the threads between them, the marks on limned foes and everything that flashes once — in one
//! canvas item (immediate-mode `_draw`), like `RangedFx`. The game (`game/magic.rs`) fills
//! [`View`] every tick; its buffers are reused.

use std::collections::HashMap;
use std::rc::Rc;

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::gv;
use crate::logic::math::V2;
use crate::logic::ranged::angle_row;
use crate::logic::vfx::SheetDef;

/// Flashes shown at once (the oldest go first).
const MAX_FLASHES: usize = 64;
const NEEDLE_ROWS: [&str; 5] = ["a0", "a22", "a45", "a67", "a90"];
/// Seconds a plucked thread shivers.
const PLUCK_SECS: f32 = 0.25;
const THREAD: Color = Color::from_rgb(0.93, 0.47, 0.6);
const THREAD_BRIGHT: Color = Color::from_rgb(1.0, 0.8, 0.55);

/// Something looping at a place.
#[derive(Debug, Clone, Copy)]
pub struct Ornament {
    pub art: &'static str,
    pub row: &'static str,
    pub pos: V2,
    /// Flying this way (sheets with angled rows).
    pub dir: Option<V2>,
    /// A friend's is drawn a little thinner than ours.
    pub mine: bool,
}

impl Ornament {
    pub fn new(art: &'static str, row: &'static str, pos: V2, mine: bool) -> Self {
        Self {
            art,
            row,
            pos,
            dir: None,
            mine,
        }
    }
}

/// One spindle's thread: from the hand through every knotted foe (with its knots).
#[derive(Debug, Clone)]
pub struct Tied {
    pub from: V2,
    pub foes: Vec<(V2, u8)>,
    pub bright: bool,
    pub mine: bool,
}

#[derive(Debug, Default)]
pub struct View {
    pub things: Vec<Ornament>,
    pub tied: Vec<Tied>,
}

#[derive(Debug, Clone, Copy)]
struct Flash {
    art: &'static str,
    row: &'static str,
    pos: V2,
    flip: f32,
    age: f32,
    /// A friend's.
    theirs: bool,
}

type Sheet = Rc<(Gd<Texture2D>, SheetDef)>;

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct MagicFx {
    base: Base<Node2D>,
    pub view: View,
    flashes: Vec<Flash>,
    /// Threads a needle just plucked: ends, seconds since.
    plucks: Vec<(V2, V2, f32)>,
    sheets: HashMap<&'static str, Option<Sheet>>,
    time: f32,
    trail_t: f32,
    drew: bool,
}

impl MagicFx {
    /// Ages what flashes and redraws if there is (or just was) anything to see.
    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        self.trail_t -= dt;
        if self.trail_t <= 0.0 {
            self.trail_t = 0.06;
            let wisps: Vec<(V2, bool)> = self
                .view
                .things
                .iter()
                .filter(|o| o.art == "wisp")
                .map(|o| (o.pos, o.mine))
                .collect();
            for (p, mine) in wisps {
                let _by = super::fx::by_other(!mine);
                self.once("wisp_trail", "", p);
            }
        }
        let mut flashes = std::mem::take(&mut self.flashes);
        flashes.retain_mut(|f| {
            f.age += dt;
            self.sheet(f.art).is_some_and(|s| f.age < s.1.duration())
        });
        self.flashes = flashes;
        self.plucks.retain_mut(|p| {
            p.2 += dt;
            p.2 < PLUCK_SECS
        });
        let any = !(self.view.things.is_empty()
            && self.view.tied.is_empty()
            && self.flashes.is_empty()
            && self.plucks.is_empty());
        if any || self.drew {
            self.base_mut().queue_redraw();
        }
        self.drew = any;
    }

    pub fn clear(&mut self) {
        self.flashes.clear();
        self.plucks.clear();
        self.view.things.clear();
        self.view.tied.clear();
    }

    /// Plays a sheet once at `pos`.
    pub fn once(&mut self, art: &'static str, row: &'static str, pos: V2) {
        self.towards(art, row, pos, V2::new(1.0, 0.0));
    }

    /// The same, mirrored when it goes left.
    pub fn towards(&mut self, art: &'static str, row: &'static str, pos: V2, dir: V2) {
        if self.flashes.len() >= MAX_FLASHES {
            self.flashes.remove(0);
        }
        self.flashes.push(Flash {
            art,
            row,
            pos,
            flip: if dir.x < 0.0 { -1.0 } else { 1.0 },
            age: 0.0,
            theirs: super::fx::is_theirs(),
        });
    }

    /// The thread between two foes shivers.
    pub fn pluck(&mut self, a: V2, b: V2) {
        if self.plucks.len() < 16 {
            self.plucks.push((a, b, 0.0));
        }
    }

    fn sheet(&mut self, key: &'static str) -> Option<Sheet> {
        self.sheets
            .entry(key)
            .or_insert_with(|| {
                let def = super::fx::sheet(key)?;
                Some(Rc::new((super::fx::sheet_texture(key, &def)?, def)))
            })
            .clone()
    }

    fn cell(&mut self, f: &Flash, flip_y: f32, alpha: f32) {
        let Some(s) = self.sheet(f.art) else {
            return;
        };
        let (tex, def) = (&s.0, &s.1);
        let (w, h) = (def.cell[0] as f32, def.cell[1] as f32);
        let [ax, ay] = def.anchor.unwrap_or([w / 2.0, h / 2.0]);
        let src = Rect2::new(
            Vector2::new(def.frame_at(f.age) as f32 * w, def.row(f.row) as f32 * h),
            Vector2::new(w, h),
        );
        let dst = Rect2::new(Vector2::new(-ax, -ay), Vector2::new(w, h));
        let mut b = self.base_mut();
        b.draw_set_transform_ex(gv(f.pos).round())
            .scale(Vector2::new(f.flip, flip_y))
            .done();
        b.draw_texture_rect_region_ex(tex, dst, src)
            .modulate(Color::WHITE.with_alpha(alpha))
            .done();
    }

    /// A slack thread; `shiver` px to either side.
    fn thread(&mut self, a: V2, b: V2, color: Color, shiver: f32) {
        let shiver = super::prefs::still(shiver, 0.0);
        let n = ((b - a).length() / 9.0).clamp(3.0, 28.0) as i32;
        let sag = ((b - a).length() * 0.06).min(9.0);
        let side = {
            let d = (b - a).normalized();
            V2::new(-d.y, d.x)
        };
        let t = self.time;
        let mut pts = PackedVector2Array::new();
        for i in 0..=n {
            let k = i as f32 / n as f32;
            let belly = 4.0 * k * (1.0 - k);
            let wave = (k * 9.0 + t * 40.0).sin() * shiver * belly;
            let p = a.lerp(b, k) + V2::new(0.0, sag * belly) + side * wave;
            pts.push(gv(p).round());
        }
        let mut base = self.base_mut();
        base.draw_set_transform(Vector2::ZERO);
        base.draw_polyline(&pts, color);
    }
}

#[godot_api]
impl INode2D for MagicFx {
    fn ready(&mut self) {
        self.base_mut()
            .set_material(&super::lighting::unshaded_material());
        self.base_mut().set_z_index(41);
    }

    fn draw(&mut self) {
        let view = std::mem::take(&mut self.view);
        let all = super::display::shows_others();
        let at = |art, row, pos, age| Flash {
            art,
            row,
            pos,
            flip: 1.0,
            age,
            theirs: false,
        };
        for t in &view.tied {
            let c = if t.bright { THREAD_BRIGHT } else { THREAD };
            let c = c.with_alpha(if t.mine { 0.9 } else { 0.55 });
            let mut from = t.from;
            for (p, _) in &t.foes {
                self.thread(from, *p, c, 0.6);
                from = *p;
            }
            let row = if t.bright { "bright" } else { "calm" };
            for (p, n) in &t.foes {
                let n = (*n).min(6);
                for i in 0..n {
                    let off = f32::from(i) - f32::from(n - 1) / 2.0;
                    let q = *p + V2::new(off * 7.0, off.abs() * 1.5);
                    let age = self.time + off;
                    self.cell(
                        &at("knot", row, q, age),
                        1.0,
                        if t.mine { 1.0 } else { 0.7 },
                    );
                }
            }
        }
        for i in 0..self.plucks.len() {
            let (a, b, age) = self.plucks[i];
            let k = 1.0 - age / PLUCK_SECS;
            self.thread(a, b, Color::WHITE.with_alpha(k), 5.0 * k);
        }
        for o in &view.things {
            let mut f = at(o.art, o.row, o.pos, self.time);
            let mut flip_y = 1.0;
            if let Some(d) = o.dir {
                let (row, flip) = angle_row(d, &NEEDLE_ROWS);
                f.row = row;
                f.flip = flip[0];
                flip_y = flip[1];
            }
            self.cell(&f, flip_y, if o.mine { 1.0 } else { 0.8 });
        }
        for i in 0..self.flashes.len() {
            let f = self.flashes[i];
            if all || !f.theirs {
                self.cell(&f, 1.0, 1.0);
            }
        }
        self.view = view;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::vfx::parse_manifest;

    #[test]
    fn every_sheet_has_the_rows_it_is_drawn_with() {
        let src = include_str!("../../../../godot/assets/vfx/vfx.json");
        let (m, _) = parse_manifest(src).unwrap();
        let two: &[&str] = &["calm", "bright"];
        for (art, rows) in [
            ("wisp", two),
            ("wisp_trail", &[]),
            ("wisp_burst", &[]),
            ("wisp_out", &[]),
            ("needle", &NEEDLE_ROWS),
            ("knot", two),
            ("knot_snap", &[]),
            ("coal", &[]),
            ("smoulder", &["fresh", "low"]),
            ("smoulder_light", &[]),
            ("smoulder_out", &[]),
            ("smoulder_flare", &[]),
            ("cast_focus", &["wisplamp", "spindle", "censer"]),
            ("glow_gutter", &[]),
            ("glow_bright", &[]),
            ("limn_mark", &[]),
            ("limn_strike", &[]),
        ] {
            let d = m.get(art).unwrap_or_else(|| panic!("no sheet {art}"));
            for r in rows {
                assert!(d.rows.contains_key(*r), "{art}: no row {r}");
            }
        }
        // Bursts are drawn as big as they hit.
        assert!(m["wisp_burst"].cell[0] >= 80 && m["smoulder_flare"].cell[0] >= 72);
    }
}
