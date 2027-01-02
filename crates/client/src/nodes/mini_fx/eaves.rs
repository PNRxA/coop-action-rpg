//! What is drawn around the mini-bosses of the Eaves alone: Old Bellpull's rope, Half-Past's rod, the
//! Good Chair's wings round somebody, the Lodger's nest.

use godot::classes::{Line2D, Node2D};
use godot::prelude::*;

use super::{Extra, Frame, rel};
use crate::logic::enemy_ai::EnemyBrain;
use crate::logic::enemy_ai::champion::own_eaves::{NEST, holds, nest, nesting, rod};
use crate::logic::enemy_ai::defs::Own;
use crate::logic::math::V2;
use crate::nodes::lighting;
use crate::nodes::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};

pub fn extra(own: Own, parent: &mut Gd<Node2D>) -> Option<Box<dyn Extra>> {
    Some(match own {
        // (Undyed cord; tarnished brass.)
        Own::Pull => Box::new(Hung::new(parent, 53.0, [0x8d7f8e, 0x352b44])),
        Own::Halves => Box::new(Hung::new(parent, 49.0, [0xb98f66, 0x2e1a30])),
        Own::Scoop => Box::new(Wings),
        Own::Nest => Box::new(NestFx::new(parent)?),
        _ => return None,
    })
}

/// What one of them hangs on, up into the roof.
struct Hung {
    dark: Gd<Line2D>,
    light: Gd<Line2D>,
    /// Where it is fastened (px over the feet).
    at: f32,
}

const FAR_UP: f32 = 620.0;

/// Pictures of their deaths in which it still holds them.
const HANGS: usize = 6;

impl Hung {
    fn new(parent: &mut Gd<Node2D>, at: f32, colours: [u32; 2]) -> Self {
        let mut line = |rgb: u32, width: f32| {
            let mut l = Line2D::new_alloc();
            l.set_width(width);
            let [_, r, g, b] = rgb.to_be_bytes();
            l.set_default_color(Color::from_rgba8(r, g, b, 255));
            l.set_material(&lighting::soft_material());
            // (Behind the rock, so that the roof hides where it ends.)
            l.set_z_as_relative(false);
            l.set_z_index(crate::nodes::zone_view::z::TERRAIN - 1);
            parent.add_child(&l);
            l
        };
        let dark = line(colours[1], 4.0);
        let light = line(colours[0], 2.0);
        Self { dark, light, at }
    }
}

/// The way up from where it is fastened.
fn way_up(b: &EnemyBrain, feet: V2, at: f32) -> Vector2 {
    let up = rod(b).map(|p| rel(p, feet) + Vector2::new(0.0, at));
    // (Level with what it hangs from there is no telling which way.)
    up.filter(|d| d.y < -8.0)
        .map_or(Vector2::new(0.0, -1.0), |d| d.normalized())
}

impl Extra for Hung {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let show = f.b.alive() || body.is_some_and(|b| b.anim() == "death" && b.drawn().0 < HANGS);
        let from = Vector2::new(0.0, -self.at);
        let ends = [from, from + way_up(f.b, f.feet, self.at) * FAR_UP];
        for l in [&mut self.dark, &mut self.light] {
            l.set_visible(show);
            if show {
                l.set_points(&PackedVector2Array::from(ends));
            }
        }
    }
}

/// Shut round somebody the Good Chair is drawn in front of them.
struct Wings;

impl Extra for Wings {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        if let Some(b) = body {
            let z = if holds(f.b).is_some() { 4 } else { 0 };
            if b.sprite.get_z_index() != z {
                b.sprite.set_z_index(z);
            }
        }
    }
}

struct NestFx {
    sheet: SheetSprite,
    at: Option<V2>,
    left: u8,
    /// Until it stands still again after a blow.
    shakes: f32,
}

const SHAKES: f32 = 0.25;

impl NestFx {
    fn new(parent: &mut Gd<Node2D>) -> Option<Self> {
        let mut sheet = SheetSprite::new(ENEMIES_MANIFEST, NEST, "stand")?;
        sheet.sprite.set_visible(false);
        // (In front of it: it sits in there up to its wings.)
        sheet.sprite.set_z_index(1);
        parent.add_child(&sheet.sprite);
        Some(Self {
            sheet,
            at: None,
            left: 0,
            shakes: 0.0,
        })
    }
}

impl Extra for NestFx {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let sits = nesting(f.b);
        self.shakes -= f.dt;
        if let Some((p, left)) = nest(f.b) {
            if self.at.is_some() && left < self.left {
                self.shakes = SHAKES;
            }
            self.at = Some(p);
            self.left = left;
            self.sheet.play(if self.shakes > 0.0 {
                "hit"
            } else if sits {
                "mend"
            } else {
                "stand"
            });
        } else {
            self.sheet.play("break");
            if self.sheet.finished() {
                self.at = None;
            }
        }
        self.sheet.advance(f.dt);
        self.sheet.sprite.set_visible(self.at.is_some());
        if let Some(p) = self.at {
            self.sheet.sprite.set_position(rel(p, f.feet).round());
        }
    }
}
