//! What is drawn around the mini-bosses of the Slackwater and the Plumbless alone: the Salt Widow's
//! statues, the water round Sluicejaw, the chains of the Figurehead and of Deadweight.

use godot::classes::{INode2D, Node2D, Polygon2D};
use godot::prelude::*;

use super::{Extra, Frame, rel};
use crate::logic::access::Outline;
use crate::logic::enemy_ai::champion::own_deep::{anchor, pivot, statues, tide};
use crate::logic::enemy_ai::defs::Own;
use crate::logic::enemy_ai::pose::Clip;
use crate::logic::enemy_ai::{AttackId, EnemyBrain, Mode};
use crate::logic::math::V2;
use crate::logic::pins::{Pins, pin};
use crate::nodes::lighting;
use crate::nodes::outline::SpriteOutline;
use crate::nodes::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};

pub fn extra(own: Own, parent: &mut Gd<Node2D>) -> Option<Box<dyn Extra>> {
    Some(match own {
        Own::Statues => Box::new(Statues::new(parent)?),
        Own::Tide => Box::new(Pool::new(parent)),
        Own::Anchor => Box::new(AnchorChain(chain(
            parent,
            Color::from_rgba8(94, 160, 138, 255),
        ))),
        Own::Pendulum => {
            let mut c = chain(parent, Color::from_rgba8(168, 164, 184, 255));
            // (Behind the rock, so that the ceiling hides where it ends.)
            c.set_z_as_relative(false);
            c.set_z_index(crate::nodes::zone_view::z::TERRAIN - 1);
            Box::new(Hung(c))
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// The Salt Widow
// ---------------------------------------------------------------------------------------------

struct Statue {
    sheet: SheetSprite,
    /// The light in its cracks.
    leak: Gd<Polygon2D>,
    /// While she is about to step out of it (Settings -> Access -> Outline: foes).
    outline: SpriteOutline,
    at: Option<V2>,
}

struct Statues([Statue; 3]);

impl Statues {
    fn new(parent: &mut Gd<Node2D>) -> Option<Self> {
        let mut one = || {
            let mut sheet = SheetSprite::new(ENEMIES_MANIFEST, "saltwidow_statue", "stand")?;
            sheet.sprite.set_visible(false);
            // (Behind her: she stands in front of what she leaves.)
            sheet.sprite.set_z_index(-1);
            parent.add_child(&sheet.sprite);
            let mut leak = Polygon2D::new_alloc();
            leak.set_polygon(&PackedVector2Array::from(
                super::circle(Vector2::ZERO, 1.0).as_slice(),
            ));
            leak.set_material(&lighting::additive_material());
            leak.set_visible(false);
            parent.add_child(&leak);
            Some(Statue {
                sheet,
                leak,
                outline: SpriteOutline::default(),
                at: None,
            })
        };
        Some(Self([one()?, one()?, one()?]))
    }
}

impl Extra for Statues {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let up = f.b.mode == Mode::Windup && f.b.n == AttackId::Own;
        for (st, now) in self.0.iter_mut().zip(statues(f.b)) {
            let sheet = &mut st.sheet;
            if let Some(p) = now {
                st.at = Some(p);
                // The one she is about to leave by: closer than its rounding.
                let cracks = up && (p - f.b.aim).length() < 4.0;
                if cracks {
                    let step = (f.urgency * 3.0).min(2.0) as u32;
                    sheet.play_clip("crack", Clip::Hold(step));
                } else {
                    sheet.play("stand");
                }
                st.leak.set_visible(cracks);
                if cracks {
                    st.leak
                        .set_position(rel(p, f.feet) + Vector2::new(0.0, -28.0));
                    let k = f.urgency;
                    st.leak
                        .set_scale(Vector2::new(10.0 + 12.0 * k, 20.0 + 16.0 * k));
                    st.leak
                        .set_color(Color::from_rgba(0.75, 1.0, 0.35, 0.06 + 0.16 * k));
                }
            } else {
                st.leak.set_visible(false);
                sheet.play("break");
                if sheet.finished() {
                    st.at = None;
                }
            }
            sheet.advance(f.dt);
            sheet.sprite.set_visible(st.at.is_some());
            if let Some(p) = st.at {
                sheet.sprite.set_position(rel(p, f.feet).round());
            }
            let want = if st.leak.is_visible() {
                crate::nodes::prefs::outline_foes()
            } else {
                Outline::Off
            };
            st.outline.follow(&sheet.sprite, want);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sluicejaw
// ---------------------------------------------------------------------------------------------

/// The water round its feet, as high as its tide.
struct Pool {
    body: Gd<Polygon2D>,
    top: Gd<godot::classes::Line2D>,
}

impl Pool {
    const HALF: f32 = 44.0;
    const DEEP: f32 = 11.0;

    fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut body = Polygon2D::new_alloc();
        body.set_color(Color::from_rgba8(54, 130, 122, 120));
        body.set_z_index(1);
        parent.add_child(&body);
        let mut top = godot::classes::Line2D::new_alloc();
        top.set_width(1.0);
        top.set_default_color(Color::from_rgba8(214, 244, 214, 200));
        top.set_z_index(1);
        parent.add_child(&top);
        Self { body, top }
    }
}

impl Extra for Pool {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let k = tide(f.b);
        let show = k > 0.04 && f.b.alive();
        self.body.set_visible(show);
        self.top.set_visible(show);
        if !show {
            return;
        }
        // Thinning out to both sides, a small swell running through it.
        let n = 16;
        let line: Vec<Vector2> = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32 * 2.0 - 1.0;
                let swell = (u * 7.0 + f.clock * 4.0).sin() * 1.2 * k;
                let h = (Self::DEEP * k + swell) * (1.0 - u * u).max(0.0).sqrt();
                Vector2::new(u * Self::HALF * (0.6 + 0.4 * k), -h.max(0.0).round())
            })
            .collect();
        self.top
            .set_points(&PackedVector2Array::from(line.as_slice()));
        let mut around = line;
        around.push(Vector2::new(Self::HALF * 0.5, 1.0));
        around.push(Vector2::new(-Self::HALF * 0.5, 1.0));
        self.body
            .set_polygon(&PackedVector2Array::from(around.as_slice()));
    }
}

// ---------------------------------------------------------------------------------------------
// Chains
// ---------------------------------------------------------------------------------------------

/// A chain between two points: links seen from the side and edge-on by turns.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct ChainLine {
    base: Base<Node2D>,
    ends: Option<[Vector2; 2]>,
    #[init(val = Color::WHITE)]
    iron: Color,
}

const LINK: f32 = 6.0;

fn chain(parent: &mut Gd<Node2D>, iron: Color) -> Gd<ChainLine> {
    let mut c = ChainLine::new_alloc();
    c.bind_mut().iron = iron;
    c.set_material(&lighting::soft_material());
    parent.add_child(&c);
    c
}

impl ChainLine {
    fn set_ends(&mut self, ends: Option<[Vector2; 2]>) {
        if ends != self.ends {
            self.ends = ends;
            self.base_mut().queue_redraw();
        }
    }
}

#[godot_api]
impl INode2D for ChainLine {
    fn draw(&mut self) {
        let Some([a, z]) = self.ends else {
            return;
        };
        let (iron, dark) = (self.iron, Color::from_rgba8(21, 15, 34, 255));
        let n = ((z - a).length() / LINK).ceil().max(1.0) as u32;
        let step = (z - a) / n as f32;
        let mut b = self.base_mut();
        for (extra, colour) in [(2.0, dark), (0.0, iron)] {
            for i in 0..n {
                let p = a + step * i as f32;
                let width = if i % 2 == 0 { 3.0 } else { 1.0 };
                let q = p + step * if i % 2 == 0 { 0.9 } else { 1.0 };
                b.draw_line_ex(p, q, colour).width(width + extra).done();
            }
        }
        // (The hole in the broad ones.)
        for i in (0..n).step_by(2) {
            let p = a + step * (i as f32 + 0.3);
            b.draw_line_ex(p, p + step * 0.35, dark).width(1.0).done();
        }
    }
}

/// From the Figurehead's fist to her anchor.
struct AnchorChain(Gd<ChainLine>);

/// Her fist in the row she throws and hauls with (px from the feet, facing right).
const FIST: Pins = &[
    ("idle", &[[29.0, -37.0]]),
    (
        "c",
        &[[29.0, -37.0], [29.0, -32.0], [33.0, -28.0], [33.0, -27.0]],
    ),
];

impl Extra for AnchorChain {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let (i, n) = body.map_or((0, 1), |s| s.drawn());
        let [x, y] = pin(FIST, "c", i, n).unwrap_or([33.0, -27.0]);
        let fist = Vector2::new(x * f32::from(f.b.facing), y);
        let ends = anchor(f.b, f.feet)
            .filter(|_| f.b.alive())
            .map(|p| [fist, rel(p, f.feet) - Vector2::new(0.0, 5.0)]);
        self.0.bind_mut().set_ends(ends);
    }
}

/// What Deadweight hangs on, up into the rock.
struct Hung(Gd<ChainLine>);

/// The ring on its collar (px over the feet), and how far up its line goes.
const RING: f32 = 55.0;
const FAR_UP: f32 = 620.0;

fn line_up(b: &EnemyBrain, feet: V2) -> Vector2 {
    let up = pivot(b).map_or(Vector2::new(0.0, -1.0), |p| {
        let d = rel(p, feet) + Vector2::new(0.0, RING);
        // (Level with what it hangs from there is no telling which way: straight up.)
        if d.y < -8.0 {
            d.normalized()
        } else {
            Vector2::new(0.0, -1.0)
        }
    });
    Vector2::new(0.0, -RING) + up * FAR_UP
}

/// Pictures of its death that still hang on the ring.
const HANGS: usize = 6;

impl Extra for Hung {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let hangs = f.b.alive() || body.is_some_and(|b| b.anim() == "death" && b.drawn().0 < HANGS);
        let ends = hangs.then(|| [Vector2::new(0.0, -RING), line_up(f.b, f.feet)]);
        self.0.bind_mut().set_ends(ends);
    }
}
