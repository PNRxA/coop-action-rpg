//! What is drawn around the mini-bosses of the Mossy Ruins and the Crystal Caverns alone.

use godot::classes::{CharacterBody2D, Line2D, Node2D, Polygon2D, Sprite2D};
use godot::prelude::*;

use super::pips::Pips;
use super::{Extra, Frame, circle, rel};
use crate::logic::enemy_ai::champion::{self, own_early as own};
use crate::logic::enemy_ai::defs::Own;
use crate::logic::enemy_ai::{AttackId, EnemyBrain, Mode};
use crate::logic::math::V2;
use crate::nodes::lighting;
use crate::nodes::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};

pub fn extra(own: Own, parent: &mut Gd<Node2D>) -> Option<Box<dyn Extra>> {
    Some(match own {
        Own::Drink => Box::new(Drink::new(parent)),
        Own::Ring => Box::new(Ring::new(parent)),
        Own::Draught => Box::new(Draught::new(parent)),
        Own::Listen => Box::new(Listen::new(parent)),
        Own::Thread => Box::new(Thread::new(parent)),
        Own::Mirrors => Box::new(Mirrors::new(parent)),
        Own::Shell => Box::new(Shell {
            pips: Pips::new(parent, own::CRACK),
        }),
        Own::Dark => Box::new(Dark {
            pips: Pips::new(parent, own::RELIGHT),
        }),
        _ => return None,
    })
}

/// A bright line that isn't darkened by the dusk.
fn line(parent: &mut Gd<Node2D>, width: f32, z: i32) -> Gd<Line2D> {
    let mut l = Line2D::new_alloc();
    l.set_width(width);
    l.set_material(&lighting::unshaded_material());
    l.set_z_index(z);
    l.set_visible(false);
    parent.add_child(&l);
    l
}

fn set_line(l: &mut Gd<Line2D>, pts: &[Vector2], color: Color) {
    l.set_visible(true);
    l.set_points(&PackedVector2Array::from(pts));
    l.set_default_color(color);
}

/// Winding up its own move, or in the middle of it.
fn own_move(b: &EnemyBrain) -> bool {
    b.attacking() && b.n == AttackId::Own
}

/// `x` going round from 0 to 1.
fn round(x: f32) -> f32 {
    x.rem_euclid(1.0)
}

// ---------------------------------------------------------------------------------------------
// Mother Tangle: light runs in through her roots; three marks to choke her
// ---------------------------------------------------------------------------------------------

struct Drink {
    roots: Vec<Gd<Line2D>>,
    pips: Pips,
}

const ROOTS: usize = 10;

impl Drink {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        Self {
            roots: (0..ROOTS).map(|_| line(parent, 2.0, 1)).collect(),
            pips: Pips::new(parent, own::CHOKE),
        }
    }
}

impl Extra for Drink {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let on = own_move(f.b);
        self.pips.show(on.then_some(f.b.meter));
        let live = own::drinking(f.b);
        for (i, l) in self.roots.iter_mut().enumerate() {
            if !on {
                l.set_visible(false);
                continue;
            }
            // Drops of light along the floor, from both sides into her, faster while she drinks.
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let lane = (i / 2) as f32;
            let pace = if live { 1.3 } else { 0.6 };
            let k = round(f.clock * pace + lane / (ROOTS / 2) as f32);
            let x = |k: f32| side * (118.0 - 100.0 * k);
            let y = -2.0 - 2.0 * (lane % 3.0);
            let at = |k: f32| Vector2::new(x(k), y - 9.0 * (k * k));
            let a = (k * 4.0).min(1.0) * if live { 0.95 } else { 0.55 };
            let c = Color::from_rgba(0.75, 1.0, 0.45, a);
            set_line(l, &[at(k), at((k + 0.13).min(1.0))], c);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Cracked Bell: a mark over the crown while it can be rung, rings of sound when it was
// ---------------------------------------------------------------------------------------------

struct Ring {
    crown: Gd<Line2D>,
    waves: [Gd<Line2D>; 2],
}

impl Ring {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        Self {
            crown: line(parent, 2.0, 5),
            waves: std::array::from_fn(|_| line(parent, 1.0, 5)),
        }
    }
}

impl Extra for Ring {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let b = f.b;
        let top = -b.size().y - 5.0;
        self.crown.set_visible(false);
        let settled = matches!(b.mode, Mode::Chase | Mode::Recover);
        if champion::engaged(b) && own::crown_ready(b) && settled {
            // An arrow head that points down at it.
            let y = top + (f.clock * 3.0).sin().round();
            let pts = [(-5.0, -6.0), (0.0, -1.0), (5.0, -6.0)];
            let pts = pts.map(|(x, dy)| Vector2::new(x, y + dy));
            set_line(&mut self.crown, &pts, Color::from_rgb(1.0, 0.85, 0.4));
        }
        for (i, l) in self.waves.iter_mut().enumerate() {
            if !(b.alive() && b.mode == Mode::Stunned) {
                l.set_visible(false);
                continue;
            }
            let k = round(f.clock * 0.9 + i as f32 * 0.5);
            let c = Color::from_rgba(1.0, 0.85, 0.4, 0.7 * (1.0 - k));
            l.set_closed(true);
            let mid = rel(champion::middle(b, f.feet), f.feet);
            set_line(l, &circle(mid, 16.0 + 26.0 * k), c);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Old Siphon: streaks of air into its mouth
// ---------------------------------------------------------------------------------------------

struct Draught {
    streaks: Vec<Gd<Line2D>>,
}

const STREAKS: usize = 14;
/// Its mouth, facing right.
const MOUTH: V2 = V2::new(20.0, -18.0);

impl Draught {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        Self {
            streaks: (0..STREAKS).map(|_| line(parent, 1.0, 4)).collect(),
        }
    }
}

impl Extra for Draught {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let dir = f32::from(f.b.facing);
        for (i, l) in self.streaks.iter_mut().enumerate() {
            if !own::drawing(f.b) {
                l.set_visible(false);
                continue;
            }
            let i = i as f32;
            let k = round(f.clock * 0.95 + i * 0.619);
            // Spread over the height of a body far off, together at the mouth.
            let from = (i / (STREAKS - 1) as f32 - 0.5) * 52.0;
            let at = |k: f32| {
                let reach = own::DRAUGHT_REACH * 0.95 * (1.0 - k);
                Vector2::new(
                    dir * (MOUTH.x + reach),
                    MOUTH.y + from * (1.0 - k).sqrt() * 0.8,
                )
            };
            let c = Color::from_rgba(0.8, 0.95, 0.9, 0.2 + 0.6 * k);
            set_line(l, &[at(k), at((k + 0.09).min(1.0))], c);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Eavesdropper: where it believes the last sound was
// ---------------------------------------------------------------------------------------------

struct Listen {
    heard: [Gd<Line2D>; 2],
    ears: [Gd<Line2D>; 3],
}

impl Listen {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        Self {
            heard: std::array::from_fn(|_| line(parent, 1.0, 3)),
            ears: std::array::from_fn(|_| line(parent, 1.0, 5)),
        }
    }
}

impl Extra for Listen {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let b = f.b;
        let spot = b.spot.filter(|_| champion::engaged(b));
        for (i, l) in self.heard.iter_mut().enumerate() {
            let Some(p) = spot else {
                l.set_visible(false);
                continue;
            };
            // Ripples on the floor there.
            let k = round(f.clock * 0.8 + i as f32 * 0.5);
            let c = rel(p, f.feet) - Vector2::new(0.0, 2.0);
            let pts: Vec<Vector2> = circle(Vector2::ZERO, 5.0 + 13.0 * k)
                .iter()
                .map(|v| c + Vector2::new(v.x, v.y * 0.3))
                .collect();
            l.set_closed(true);
            let color = Color::from_rgba(0.8, 0.75, 1.0, 0.75 * (1.0 - k));
            set_line(l, &pts, color);
        }
        let listening = own::listening(b);
        for (i, l) in self.ears.iter_mut().enumerate() {
            if !listening {
                l.set_visible(false);
                continue;
            }
            // Arcs that close in on its ears.
            let k = round(f.clock * 0.7 + i as f32 / 3.0);
            let r = 40.0 - 26.0 * k;
            let head = Vector2::new(0.0, -b.size().y + 6.0);
            let pts: Vec<Vector2> = (0..9)
                .map(|j| {
                    let a = (j as f32 / 8.0 - 0.5) * 1.5;
                    let way = f32::from(b.facing);
                    head + Vector2::new(a.cos() * r * way, a.sin() * r)
                })
                .collect();
            set_line(l, &pts, Color::from_rgba(1.0, 0.85, 0.4, 0.3 + 0.5 * k));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Wickweaver: the thread it hangs from
// ---------------------------------------------------------------------------------------------

struct Thread {
    /// Dark edge and the thread itself, behind the rock: the ceiling hides where it ends.
    lines: [Gd<Line2D>; 2],
    pips: Pips,
}

/// So far up it goes at most (px): more than any hall it hangs in is high.
const THREAD: f32 = 360.0;

impl Thread {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let lines = [(3.0, [30, 20, 30]), (1.0, [255, 214, 150])].map(|(w, [r, g, b])| {
            let mut l = line(parent, w, crate::nodes::zone_view::z::TERRAIN - 1);
            l.set_z_as_relative(false);
            l.set_default_color(Color::from_rgba8(r, g, b, 255));
            l
        });
        Self {
            lines,
            pips: Pips::new(parent, own::CUTS),
        }
    }
}

/// Where the thread leaves each drawn frame (sheet pixel; its feet are at 32,40).
fn spinneret(row: &str, frame: u32) -> [f32; 2] {
    let at: &[[f32; 2]] = match row {
        "a" => &[[32.0, 3.0], [32.0, 3.0], [32.0, 5.0]],
        "b_windup" => &[[29.0, 4.0], [27.0, 4.0], [24.0, 5.0]],
        "b" => &[[37.0, 5.0], [36.0, 4.0], [33.0, 4.0]],
        "c_windup" => &[[33.0, 4.0], [34.0, 5.0], [38.0, 7.0]],
        "c" => &[[36.0, 5.0], [32.0, 3.0], [28.0, 5.0], [32.0, 3.0]],
        "hurt" => &[[28.0, 5.0], [30.0, 4.0]],
        _ => &[[32.0, 3.0]],
    };
    at[(frame as usize).min(at.len() - 1)]
}

impl Extra for Thread {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let b = f.b;
        self.pips
            .show(own::hangs_low(b).then_some(b.meter.min(own::CUTS)));
        let hangs = b.alive() && b.mode != Mode::Stunned;
        let [x, y] = body.map_or([32.0, 3.0], |s| {
            let frame = s.sprite.get_frame() as u32 % s.def.columns.max(1);
            spinneret(s.anim(), frame)
        });
        let from = Vector2::new((x - 32.0) * f32::from(b.facing), y - 39.0);
        // It swings about one point of the ceiling; else it hangs straight.
        let top = if own_move(b) && b.mode == Mode::Attack {
            b.aim.x - f.feet.x
        } else {
            from.x
        };
        for l in &mut self.lines {
            l.set_visible(hangs);
            if hangs {
                let to = Vector2::new(top, from.y - THREAD);
                l.set_points(&PackedVector2Array::from([to, from]));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sevenfold: two false images; a shadow under the true one
// ---------------------------------------------------------------------------------------------

struct Mirrors {
    parent: Gd<Node2D>,
    /// Body and its glow, for each image.
    images: [[Gd<Sprite2D>; 2]; 2],
    shadow: Gd<Polygon2D>,
}

impl Mirrors {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut body = crate::nodes::fx::flash_material();
        // (As the true one is lit, `nodes/enemy.rs`.)
        body.set_shader_parameter("self_lit", &0.3f32.to_variant());
        let glow = lighting::unshaded_material();
        let images = std::array::from_fn(|_| {
            let mut node = |glowing: bool| {
                let mut s = Sprite2D::new_alloc();
                s.set_centered(false);
                s.set_visible(false);
                if glowing {
                    s.set_material(&glow);
                    s.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.6));
                } else {
                    s.set_material(&body);
                }
                parent.add_child(&s);
                s
            };
            [node(false), node(true)]
        });
        let mut shadow = Polygon2D::new_alloc();
        let flat: Vec<Vector2> = circle(Vector2::ZERO, 17.0)
            .iter()
            .map(|v| Vector2::new(v.x, v.y * 0.24))
            .collect();
        shadow.set_polygon(&PackedVector2Array::from(flat.as_slice()));
        shadow.set_color(Color::from_rgba(0.02, 0.02, 0.06, 0.75));
        shadow.set_position(Vector2::new(0.0, 1.0));
        shadow.set_z_index(1);
        shadow.set_visible(false);
        parent.add_child(&shadow);
        Self {
            parent: parent.clone(),
            images,
            shadow,
        }
    }

    /// An image `x` px to the side would stand on a floor and not in a wall.
    fn stands(&self, x: f32) -> bool {
        let Ok(mut body) = self.parent.clone().try_cast::<CharacterBody2D>() else {
            return true;
        };
        let mut at = body.get_global_transform();
        at.origin += Vector2::new(x, -3.0);
        !body.test_move(at, Vector2::ZERO) && body.test_move(at, Vector2::new(0.0, 12.0))
    }
}

impl Extra for Mirrors {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let places = own::images(f.b);
        self.shadow.set_visible(places.is_some());
        let glow = crate::nodes::sheet_sprite::manifest(ENEMIES_MANIFEST)
            .get("sevenfold_glow")
            .and_then(|d| crate::nodes::sheet_sprite::texture(&d.sheet));
        for i in 0..2 {
            let x = places
                .zip(body.as_deref())
                .map(|(p, _)| p[i])
                .filter(|x| self.stands(*x));
            let (Some(x), Some(s)) = (x, body.as_deref()) else {
                for n in &mut self.images[i] {
                    n.set_visible(false);
                }
                continue;
            };
            let textures = [s.sprite.get_texture(), glow.clone()];
            for (n, t) in self.images[i].iter_mut().zip(textures) {
                n.set_visible(t.is_some());
                let Some(t) = t else {
                    continue;
                };
                n.set_texture(&t);
                n.set_hframes(s.sprite.get_hframes());
                n.set_vframes(s.sprite.get_vframes());
                n.set_frame(s.sprite.get_frame());
                n.set_offset(s.sprite.get_offset());
                n.set_scale(Vector2::new(f32::from(f.b.facing), 1.0));
                n.set_position(Vector2::new(x, 0.0));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Clutchstone, the Snuffer: how many blows are left
// ---------------------------------------------------------------------------------------------

struct Shell {
    pips: Pips,
}

impl Extra for Shell {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let shut = champion::engaged(f.b) && f.b.mode != Mode::Stunned;
        self.pips.show(shut.then_some(f.b.meter));
    }
}

struct Dark {
    pips: Pips,
}

impl Extra for Dark {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let dark = own::dark_left(f.b) > 0.0;
        self.pips.show(dark.then(|| own::dark_blows(f.b)));
    }
}
