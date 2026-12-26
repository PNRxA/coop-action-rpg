//! `RangedFx`: draws the ranged weapons' world art — every shot in the air, what it leaves where
//! it lands (stuck shafts, impacts, bounce puffs, bursts), the release at the weapon, the
//! whirling cord and the flight preview — in one canvas item (immediate-mode `_draw`), so a
//! volley costs no nodes. The game (`game/ranged.rs`) fills [`Frame`] every tick; its buffers
//! are reused.
//!
//! Angled sheets have rows from level (`a0`) to straight up (`a90`); the rest of the circle is
//! mirrored ([`angle_row`]), never rotated, so the pixels stay whole.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::gv;
use crate::logic::math::V2;
use crate::logic::ranged::angle_row;
use crate::logic::vfx::SheetDef;

/// Marks shown at once (the oldest go first).
const MAX_MARKS: usize = 96;
const FLIGHT_ROWS: [&str; 5] = ["a0", "a22", "a45", "a67", "a90"];
const LOOSE_ROWS: [&str; 3] = ["a0", "a45", "a90"];

#[derive(Debug, Clone, Copy)]
pub struct ShotView {
    pub art: &'static str,
    /// The sheet has angled rows (arrows, bolts).
    pub angled: bool,
    pub pos: V2,
    pub dir: V2,
    pub age: f32,
    /// A friend's shot is drawn a little thinner than ours.
    pub mine: bool,
}

/// A one-shot sheet left in the world.
#[derive(Debug, Clone, Copy)]
struct Mark {
    art: &'static str,
    row: &'static str,
    pos: V2,
    flip: [f32; 2],
    turn: f32,
    age: f32,
    /// A friend's.
    theirs: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    Line,
    End,
    Lock,
}

/// What moves: refilled every tick.
#[derive(Debug, Default)]
pub struct Frame {
    pub shots: Vec<ShotView>,
    /// The flight preview.
    pub dots: Vec<(V2, Dot)>,
    /// Hands whirling a sling.
    pub whirls: Vec<V2>,
}

type Sheet = Rc<(Gd<Texture2D>, SheetDef)>;

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct RangedFx {
    base: Base<Node2D>,
    pub frame: Frame,
    marks: Vec<Mark>,
    sheets: HashMap<&'static str, Option<Sheet>>,
    time: f32,
    drew: bool,
}

impl RangedFx {
    /// Ages what is lying about and redraws if there is (or just was) anything to see.
    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        let mut marks = std::mem::take(&mut self.marks);
        marks.retain_mut(|m| {
            m.age += dt;
            self.sheet(m.art).is_some_and(|s| m.age < s.1.duration())
        });
        self.marks = marks;
        let f = &self.frame;
        let any = !(f.shots.is_empty()
            && f.dots.is_empty()
            && f.whirls.is_empty()
            && self.marks.is_empty());
        if any || self.drew {
            self.base_mut().queue_redraw();
        }
        self.drew = any;
    }

    pub fn clear(&mut self) {
        self.marks.clear();
        self.frame.shots.clear();
        self.frame.dots.clear();
        self.frame.whirls.clear();
    }

    fn mark(&mut self, m: Mark) {
        if self.marks.len() >= MAX_MARKS {
            self.marks.remove(0);
        }
        self.marks.push(m);
    }

    /// The release at the weapon (`loose_*`), towards `dir`.
    pub fn loose(&mut self, art: &'static str, pos: V2, dir: V2) {
        let (row, flip) = angle_row(dir, &LOOSE_ROWS);
        self.mark(Mark {
            art,
            row,
            pos,
            flip,
            turn: 0.0,
            age: 0.0,
            theirs: super::fx::is_theirs(),
        });
    }

    /// Something drawn for a shot flying right (`shot_hit`, `shot_stuck`): mirrored for left, a
    /// quarter turn for up and down.
    pub fn impact(&mut self, art: &'static str, row: &'static str, pos: V2, dir: V2) {
        let (flip, turn) = if dir.y.abs() > dir.x.abs() {
            ([1.0, 1.0], FRAC_PI_2 * dir.y.signum())
        } else {
            ([if dir.x < 0.0 { -1.0 } else { 1.0 }, 1.0], 0.0)
        };
        self.mark(Mark {
            art,
            row,
            pos,
            flip,
            turn,
            age: 0.0,
            theirs: super::fx::is_theirs(),
        });
    }

    /// A puff that looks the same from every side.
    pub fn puff(&mut self, art: &'static str, row: &'static str, pos: V2) {
        self.impact(art, row, pos, V2::new(1.0, 0.0));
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

    fn cell(&mut self, m: &Mark, alpha: f32) {
        let Some(s) = self.sheet(m.art) else {
            return;
        };
        let (tex, def) = (&s.0, &s.1);
        let (w, h) = (def.cell[0] as f32, def.cell[1] as f32);
        let [ax, ay] = def.anchor.unwrap_or([w / 2.0, h / 2.0]);
        let src = Rect2::new(
            Vector2::new(def.frame_at(m.age) as f32 * w, def.row(m.row) as f32 * h),
            Vector2::new(w, h),
        );
        let dst = Rect2::new(Vector2::new(-ax, -ay), Vector2::new(w, h));
        let mut b = self.base_mut();
        b.draw_set_transform_ex(gv(m.pos).round())
            .rotation(m.turn)
            .scale(Vector2::new(m.flip[0], m.flip[1]))
            .done();
        b.draw_texture_rect_region_ex(tex, dst, src)
            .modulate(Color::WHITE.with_alpha(alpha))
            .done();
    }
}

#[godot_api]
impl INode2D for RangedFx {
    fn ready(&mut self) {
        self.base_mut()
            .set_material(&super::lighting::unshaded_material());
        self.base_mut().set_z_index(41);
    }

    fn draw(&mut self) {
        let frame = std::mem::take(&mut self.frame);
        let all = super::display::shows_others();
        let at = |art, row, pos, age| Mark {
            art,
            row,
            pos,
            flip: [1.0, 1.0],
            turn: 0.0,
            age,
            theirs: false,
        };
        for (pos, dot) in &frame.dots {
            let row = match dot {
                Dot::Line => "line",
                Dot::End => "end",
                Dot::Lock => "lock",
            };
            self.cell(&at("aim_dot", row, *pos, self.time), 1.0);
        }
        for pos in &frame.whirls {
            self.cell(&at("sling_whirl", "", *pos, self.time), 1.0);
        }
        for i in 0..self.marks.len() {
            let m = self.marks[i];
            if all || !m.theirs {
                self.cell(&m, 1.0);
            }
        }
        for s in &frame.shots {
            let mut m = at(s.art, "", s.pos, s.age);
            if s.angled {
                (m.row, m.flip) = angle_row(s.dir, &FLIGHT_ROWS);
            } else if s.dir.x < 0.0 {
                m.flip = [-1.0, 1.0];
            }
            self.cell(&m, if s.mine { 1.0 } else { 0.85 });
        }
        self.frame = frame;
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
        let has = |art: &str, rows: &[&str]| {
            let d = m.get(art).unwrap_or_else(|| panic!("no sheet {art}"));
            for r in rows {
                assert!(d.rows.contains_key(*r), "{art}: no row {r}");
            }
        };
        for art in [
            "shot_arrow",
            "shot_bolt",
            "shot_arrow_full",
            "shot_bolt_full",
        ] {
            has(art, &FLIGHT_ROWS);
        }
        for art in ["loose_bow", "loose_arbalest", "loose_sling"] {
            has(art, &LOOSE_ROWS);
        }
        for art in [
            "shot_stone",
            "shot_stone_hot",
            "shot_stone_full",
            "shot_shard",
            "stone_burst",
            "sling_whirl",
        ] {
            has(art, &[]);
        }
        has("shot_hit", &["flesh", "stone", "shield"]);
        has("shot_stuck", &["arrow", "bolt"]);
        has("stone_skip", &["one", "two", "three"]);
        has("aim_dot", &["line", "end", "lock"]);
        // The burst is drawn as big as it hits.
        assert!(m["stone_burst"].cell[0] >= 52);
    }
}
