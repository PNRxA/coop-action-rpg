//! What is drawn around the mini-bosses of the Cinderworks and the Galewell alone: steam, wind, a
//! chain, a kite's string, a planted banner, floating hands, coins.

use godot::classes::canvas_item::TextureRepeat;
use godot::classes::image::Format;
use godot::classes::line_2d::LineTextureMode;
use godot::classes::{Image, ImageTexture, Line2D, Node2D, Polygon2D, Sprite2D};
use godot::prelude::*;

use super::super::lighting::{soft_material, unshaded_material};
use super::super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite, texture};
use super::super::zone_view::z;
use super::{Extra, Frame, rel};
use crate::logic::enemy_ai::champion::own_middle as mid;
use crate::logic::enemy_ai::defs::{MoveDef, Own, Pattern, mix};
use crate::logic::enemy_ai::{EnemyBrain, Mode, champion};
use crate::logic::math::V2;

pub fn extra(own: Own, parent: &mut Gd<Node2D>) -> Option<Box<dyn Extra>> {
    Some(match own {
        Own::Pressure => Box::new(Steam::new(parent)),
        Own::Blow => Box::new(Blast::new(parent)),
        Own::Locked => Box::new(Coins::new(parent)),
        Own::Rail => Box::new(Chain::new(parent)),
        Own::String => Box::new(Kite::new(parent)),
        Own::Vane => Box::new(Pennant::new(parent)),
        Own::Banner => Box::new(Banner::new(parent)),
        Own::Hands => Box::new(Hands::new(parent)),
        _ => return None,
    })
}

/// A number 0..1 that looks random, the same for the same `i`.
fn dice(i: u32) -> f32 {
    (mix(i) % 1000) as f32 / 1000.0
}

fn points(pts: &[(f32, f32)]) -> PackedVector2Array {
    pts.iter().map(|(x, y)| Vector2::new(*x, *y)).collect()
}

fn line(parent: &mut Gd<Node2D>, width: f32, color: Color) -> Gd<Line2D> {
    let mut l = Line2D::new_alloc();
    l.set_width(width);
    l.set_default_color(color);
    l.set_material(&soft_material());
    l.set_visible(false);
    parent.add_child(&l);
    l
}

/// Its own move, while it is in `mode`.
fn own_move(b: &EnemyBrain, mode: Mode) -> Option<&'static MoveDef> {
    let m = champion::current(b).filter(|m| m.pattern == Pattern::Own)?;
    (b.alive() && b.mode == mode).then_some(m)
}

// ---------------------------------------------------------------------------------------------
// Small things that fly off
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct Mote {
    pos: V2,
    vel: V2,
    left: f32,
    life: f32,
    size: f32,
}

/// A handful of them, used again and again. They stay in the world as the foe moves on.
struct Motes {
    all: Vec<(Gd<Polygon2D>, Mote)>,
    next: usize,
    fall: f32,
    /// How much bigger they are at the end.
    grow: f32,
    alpha: f32,
}

impl Motes {
    fn new(parent: &mut Gd<Node2D>, n: usize, color: Color, fall: f32, grow: f32) -> Self {
        let shape = points(&[
            (-1.0, -0.5),
            (-0.5, -1.0),
            (0.5, -1.0),
            (1.0, -0.5),
            (1.0, 0.5),
            (0.5, 1.0),
            (-0.5, 1.0),
            (-1.0, 0.5),
        ]);
        let all = (0..n)
            .map(|_| {
                let mut p = Polygon2D::new_alloc();
                p.set_polygon(&shape);
                p.set_color(color);
                p.set_material(&soft_material());
                p.set_z_index(3);
                p.set_visible(false);
                parent.add_child(&p);
                (p, Mote::default())
            })
            .collect();
        Self {
            all,
            next: 0,
            fall,
            grow,
            alpha: color.a,
        }
    }

    fn throw(&mut self, pos: V2, vel: V2, life: f32, size: f32) {
        self.all[self.next].1 = Mote {
            pos,
            vel,
            left: life,
            life,
            size,
        };
        self.next = (self.next + 1) % self.all.len();
    }

    fn update(&mut self, feet: V2, dt: f32) {
        for (p, m) in &mut self.all {
            m.left -= dt;
            p.set_visible(m.left > 0.0);
            if m.left <= 0.0 {
                continue;
            }
            m.vel.y += self.fall * dt;
            m.pos += m.vel * dt;
            let k = 1.0 - m.left / m.life;
            let r = m.size * (1.0 + k * self.grow);
            p.set_position(rel(m.pos, feet).round());
            p.set_scale(Vector2::new(r, r));
            let a = self.alpha * (1.0 - k * k);
            p.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
    }
}

/// Foreman Grist: steam from the whistle on his head, more with every blow.
struct Steam {
    motes: Motes,
    due: f32,
    n: u32,
    was_live: bool,
}

impl Steam {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let white = Color::from_rgba8(226, 226, 232, 200);
        Self {
            motes: Motes::new(parent, 40, white, -20.0, 1.6),
            due: 0.0,
            n: 0,
            was_live: false,
        }
    }
}

impl Extra for Steam {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let up = mid::pressure(f.b);
        let live = own_move(f.b, Mode::Attack).is_some();
        if live && !self.was_live {
            for i in 0..20 {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                let v = V2::new(a.cos(), a.sin()) * (150.0 + 60.0 * dice(i));
                self.motes
                    .throw(champion::middle(f.b, f.feet), v, 0.45, 3.5);
            }
        }
        self.was_live = live;
        if champion::engaged(f.b) && up > 0.0 && f.b.mode != Mode::Recover {
            self.due -= f.dt;
            if self.due <= 0.0 {
                self.due = 0.05 + 0.3 * (1.0 - up);
                self.n += 1;
                let side = dice(self.n) - 0.5;
                let at = f.feet + V2::new(side * 6.0, -58.0);
                let v = V2::new(side * 40.0, -30.0 - 50.0 * up);
                self.motes.throw(at, v, 0.5 + 0.4 * up, 1.5 + 1.5 * up);
            }
        }
        self.motes.update(f.feet, f.dt);
    }
}

/// The Strongbox: coins fly out with every blow that lands inside.
struct Coins {
    motes: Motes,
    hp: i32,
    n: u32,
}

impl Coins {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let gold = Color::from_rgba8(255, 206, 84, 255);
        Self {
            motes: Motes::new(parent, 24, gold, 520.0, 0.0),
            hp: 0,
            n: 0,
        }
    }
}

impl Extra for Coins {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let struck = f.b.hp < self.hp;
        self.hp = f.b.hp;
        if struck && (mid::door_open(f.b) || !f.b.alive()) {
            for _ in 0..if f.b.alive() { 5 } else { 20 } {
                self.n += 1;
                let (x, y) = (dice(self.n) - 0.4, dice(self.n + 7777));
                let v = V2::new(f32::from(f.b.facing) * x * 150.0, -120.0 - 90.0 * y);
                let at = champion::middle(f.b, f.feet);
                self.motes.throw(at, v, 0.75, 1.5 + y);
            }
        }
        self.motes.update(f.feet, f.dt);
    }
}

// ---------------------------------------------------------------------------------------------
// Wind
// ---------------------------------------------------------------------------------------------

/// Streaks that drift with a wind.
struct Streaks(Vec<Gd<Sprite2D>>);

impl Streaks {
    fn new(parent: &mut Gd<Node2D>, n: usize) -> Self {
        let tex = texture("res://assets/props/gust_streak.png");
        Self(
            (0..n)
                .filter_map(|_| {
                    let mut s = Sprite2D::new_alloc();
                    s.set_texture(tex.as_ref()?);
                    s.set_material(&unshaded_material());
                    s.set_z_index(3);
                    s.set_visible(false);
                    parent.add_child(&s);
                    Some(s)
                })
                .collect(),
        )
    }

    /// Across `x0..x1` (from the feet), blowing `speed` px/s; the heights lie in `y0..y1`.
    fn show(&mut self, x: [f32; 2], y: [f32; 2], speed: f32, clock: f32, alpha: f32) {
        let w = x[1] - x[0];
        for (i, s) in self.0.iter_mut().enumerate() {
            let i = i as u32;
            let go = speed * (0.8 + 0.4 * dice(i + 31)) * clock;
            let k = (dice(i) * w + go).rem_euclid(w);
            // (Fading in and out at the ends.)
            let a = alpha * (k.min(w - k) / 24.0).min(1.0);
            s.set_visible(alpha > 0.0);
            s.set_flip_h(speed < 0.0);
            let at = Vector2::new(x[0] + k, y[0] + (y[1] - y[0]) * dice(i + 97));
            s.set_position(at.round());
            s.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
    }

    fn hide(&mut self) {
        for s in &mut self.0 {
            s.set_visible(false);
        }
    }
}

/// Wheeze: the air it draws in, then the blast.
struct Blast(Streaks);

impl Blast {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        Self(Streaks::new(parent, 16))
    }
}

impl Extra for Blast {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let dir = f32::from(f.b.facing);
        let from = 26.0;
        let (speed, reach, alpha) = if own_move(f.b, Mode::Attack).is_some() {
            (dir * 420.0, mid::BLOW_REACH, 0.9)
        } else if own_move(f.b, Mode::Windup).is_some() {
            (dir * -110.0, 90.0, 0.5 * f.urgency)
        } else {
            self.0.hide();
            return;
        };
        let x = if dir > 0.0 {
            [from, reach]
        } else {
            [-reach, -from]
        };
        self.0.show(x, [-50.0, -5.0], speed, f.clock, alpha);
    }
}

/// The Weathercock: a pennant over it streams with the wind, which streaks past; the iron on its
/// windward side gleams.
struct Pennant {
    streaks: Streaks,
    pole: Gd<Line2D>,
    flag: Gd<Polygon2D>,
    edge: Gd<Line2D>,
    iron: [Gd<Line2D>; 2],
}

/// The flutter before the wind turns (s).
const FLUTTER: f32 = 1.0;

impl Pennant {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let streaks = Streaks::new(parent, 9);
        let dark = Color::from_rgba8(27, 22, 40, 255);
        let mut pole = line(parent, 2.0, dark);
        pole.set_points(&points(&[(0.0, -72.0), (0.0, -92.0)]));
        let mut flag = Polygon2D::new_alloc();
        flag.set_color(Color::from_rgba8(244, 132, 150, 255));
        flag.set_material(&unshaded_material());
        flag.set_visible(false);
        parent.add_child(&flag);
        let mut edge = line(parent, 1.0, dark);
        edge.set_closed(true);
        let iron = [(4.0, dark), (2.0, Color::from_rgba8(206, 226, 240, 255))].map(|(w, c)| {
            let mut l = line(parent, w, c);
            l.set_material(&unshaded_material());
            l.set_z_index(2);
            l
        });
        Self {
            streaks,
            pole,
            flag,
            edge,
            iron,
        }
    }
}

impl Extra for Pennant {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let wind = mid::wind(f.b);
        self.pole.set_visible(wind.is_some());
        self.flag.set_visible(wind.is_some());
        self.edge.set_visible(wind.is_some());
        for l in &mut self.iron {
            l.set_visible(wind.is_some());
        }
        let Some((dir, left)) = wind else {
            self.streaks.hide();
            return;
        };
        // About to turn: it falls slack and flaps.
        let slack = (1.0 - left / FLUTTER).clamp(0.0, 1.0);
        let beat = 7.0 + 9.0 * slack;
        let at = |k: f32| {
            let wave = (f.clock * beat - k * 5.0).sin() * k * (1.5 + 3.5 * slack);
            (
                dir * 24.0 * k * (1.0 - 0.6 * slack),
                -86.0 + 12.0 * k * slack + wave,
            )
        };
        let mut top = Vec::new();
        let mut low = Vec::new();
        for i in 0..=4 {
            let k = i as f32 / 4.0;
            let (x, y) = at(k);
            top.push((x, y - 5.0 * (1.0 - k)));
            low.push((x, y + 5.0 * (1.0 - k)));
        }
        // (The tip is one point.)
        low.pop();
        top.extend(low.into_iter().rev());
        let pts = points(&top);
        self.flag.set_polygon(&pts);
        self.edge.set_points(&pts);
        let calm = 1.0 - 0.7 * slack;
        self.streaks.show(
            [-80.0, 80.0],
            [-70.0, -6.0],
            dir * 150.0,
            f.clock,
            0.55 * calm,
        );
        // A bent plate on the side blows ring off of.
        let plate: Vec<(f32, f32)> = (0..=8)
            .map(|i| {
                let k = i as f32 / 4.0 - 1.0;
                (-dir * (25.0 - 7.0 * k * k), -27.0 + 22.0 * k)
            })
            .collect();
        for l in &mut self.iron {
            l.set_points(&points(&plate));
            l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.85 * calm));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Chain and string
// ---------------------------------------------------------------------------------------------

/// Where something fastened to the body leaves the drawn frame (sheet px), by row and frame; a row
/// that isn't there keeps the last one listed. `None`: nothing is fastened any more.
type Tops = &'static [(&'static str, &'static [[f32; 2]])];

fn top(tops: Tops, body: &SheetSprite, facing: f32) -> Option<Vector2> {
    let cols = body.def.columns.max(1);
    let row = body.def.animations.get(body.anim()).map_or(0, |a| a.row);
    let frame = (body.sprite.get_frame() as u32).saturating_sub(row * cols) as usize;
    let (name, at) = tops
        .iter()
        .find(|(n, _)| *n == body.anim())
        .or(tops.first())?;
    let p = if *name == "death" {
        at.get(frame)?
    } else {
        at.get(frame).or(at.last())?
    };
    let [ax, ay] = body.def.anchor;
    Some(Vector2::new((p[0] - ax) * facing, p[1] - ay))
}

const GANTRY: Tops = &[
    ("idle", &[[40.0, 21.0]]),
    ("rest", &[[40.0, 22.0]]),
    ("a_windup", &[[40.0, 21.0], [40.0, 17.0], [40.0, 13.0]]),
    ("a", &[[40.0, 12.0], [40.0, 13.0], [41.0, 10.0]]),
    ("b_windup", &[[40.0, 22.0], [43.0, 22.0], [46.0, 22.0]]),
    ("b", &[[36.0, 20.0], [38.0, 20.0], [41.0, 22.0]]),
    ("c_windup", &[[36.0, 22.0], [31.0, 23.0], [28.0, 24.0]]),
    ("c", &[[46.0, 22.0]]),
    ("tired", &[[44.0, 12.0]]),
    ("hurt", &[[34.0, 21.0], [37.0, 22.0]]),
    ("death", &[[31.0, 15.0], [47.0, 12.0]]),
];

const KITE: Tops = &[
    ("idle", &[[40.0, 30.0], [40.0, 31.0], [40.0, 32.0]]),
    ("rest", &[[40.0, 3.0]]),
    ("a_windup", &[[41.0, 32.0], [39.0, 35.0], [38.0, 38.0]]),
    ("a", &[[39.0, 23.0], [41.0, 24.0], [38.0, 34.0]]),
    ("b_windup", &[[41.0, 31.0], [40.0, 33.0], [37.0, 35.0]]),
    ("b", &[[41.0, 33.0], [42.0, 33.0], [40.0, 32.0]]),
    ("c_windup", &[[42.0, 30.0], [43.0, 33.0], [40.0, 33.0]]),
    (
        "c",
        &[[40.0, 28.0], [40.0, 29.0], [40.0, 27.0], [40.0, 31.0]],
    ),
    ("tired", &[[36.0, 31.0]]),
    ("hurt", &[[41.0, 32.0], [40.0, 31.0]]),
    ("death", &[[41.0, 33.0], [38.0, 30.0]]),
];

/// Links of a chain as a texture that repeats along a line (8 px a pair: one flat, one on edge).
fn links() -> Option<Gd<ImageTexture>> {
    let mut img = Image::create(8, 4, false, Format::RGBA8)?;
    let (dark, iron) = (
        Color::from_rgba8(27, 22, 40, 255),
        Color::from_rgba8(122, 126, 148, 255),
    );
    for (y, row) in ["#oooo#..", "o####ooo", "o####ooo", "#oooo#.."]
        .iter()
        .enumerate()
    {
        for (x, c) in row.chars().enumerate() {
            let color = match c {
                'o' => iron,
                '#' => dark,
                _ => continue,
            };
            img.set_pixel(x as i32, y as i32, color);
        }
    }
    ImageTexture::create_from_image(&img)
}

/// Old Gantry's chain, up to the roof.
struct Chain(Gd<Line2D>);

impl Chain {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut l = line(parent, 4.0, Color::WHITE);
        if let Some(t) = links() {
            l.set_texture(&t);
            l.set_texture_mode(LineTextureMode::TILE);
            l.set_texture_repeat(TextureRepeat::ENABLED);
        }
        // (Behind the rock, so the roof hides where it ends.)
        l.set_z_as_relative(false);
        l.set_z_index(z::TERRAIN - 1);
        Self(l)
    }
}

impl Extra for Chain {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let facing = f32::from(f.b.facing);
        let shown = f.b.alive() || body.as_ref().is_some_and(|b| b.anim() == "death");
        let at = body.and_then(|b| top(GANTRY, b, facing)).filter(|_| shown);
        self.0.set_visible(at.is_some());
        if let Some(p) = at {
            // From the roof down, so the links stay put as it drops on them.
            let roof = p + Vector2::new(0.0, -480.0);
            self.0.set_points(&PackedVector2Array::from([roof, p]));
        }
    }
}

/// The Kite-Abbot's string and the peg it is tied to.
struct Kite {
    peg: [Gd<Polygon2D>; 2],
    string: [Gd<Line2D>; 2],
}

impl Kite {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let string = [
            (3.0, Color::from_rgba8(33, 24, 44, 255)),
            (1.0, Color::from_rgba8(240, 224, 196, 255)),
        ]
        .map(|(w, c)| {
            let mut l = line(parent, w, c);
            l.set_z_index(1);
            l
        });
        let peg = [
            (5.0, Color::from_rgba8(33, 24, 44, 255)),
            (3.0, Color::from_rgba8(190, 138, 84, 255)),
        ]
        .map(|(r, c)| {
            let mut p = Polygon2D::new_alloc();
            p.set_polygon(&points(&[
                (-r, -r * 0.6),
                (-r * 0.6, -r),
                (r * 0.6, -r),
                (r, -r * 0.6),
                (r, r * 0.6),
                (r * 0.6, r),
                (-r * 0.6, r),
                (-r, r * 0.6),
            ]));
            p.set_color(c);
            p.set_material(&soft_material());
            parent.add_child(&p);
            p
        });
        Self { peg, string }
    }
}

impl Extra for Kite {
    fn update(&mut self, f: &Frame, body: Option<&mut SheetSprite>) {
        let facing = f32::from(f.b.facing);
        let peg = rel(mid::peg(f.b), f.feet);
        for p in &mut self.peg {
            p.set_visible(true);
            p.set_position(peg.round());
        }
        let shown = f.b.alive() || body.as_ref().is_some_and(|b| b.anim() == "death");
        let at = body.and_then(|b| top(KITE, b, facing)).filter(|_| shown);
        for l in &mut self.string {
            l.set_visible(at.is_some());
        }
        let Some(p) = at else {
            return;
        };
        // The slack hangs; at its end it is a straight line that trembles.
        let long = (f.feet - mid::peg(f.b)).length();
        let slack = ((mid::STRING - long) / mid::STRING).clamp(0.0, 1.0);
        let taut = 1.0 - (slack * 8.0).min(1.0);
        let pts: PackedVector2Array = (0..=14)
            .map(|i| {
                let k = i as f32 / 14.0;
                let bow = 4.0 * k * (1.0 - k);
                let y = 46.0 * slack * bow
                    + taut * bow * crate::nodes::prefs::still((f.clock * 50.0).sin(), 0.0) * 1.5;
                peg + (p - peg) * k + Vector2::new(0.0, y)
            })
            .collect();
        for l in &mut self.string {
            l.set_points(&pts);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Banner and hands
// ---------------------------------------------------------------------------------------------

/// The Last Standard's planted banner, and the ground it holds.
struct Banner {
    flag: Option<SheetSprite>,
    ground: Gd<Line2D>,
    ends: [Gd<Line2D>; 2],
}

impl Banner {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let rose = Color::from_rgba8(255, 150, 172, 255);
        let flag = SheetSprite::new(ENEMIES_MANIFEST, "standard_banner", "stand");
        if let Some(s) = &flag {
            let mut sp = s.sprite.clone();
            sp.set_z_index(-1);
            sp.set_visible(false);
            parent.add_child(&sp);
        }
        let glow = |parent: &mut Gd<Node2D>| {
            let mut l = line(parent, 2.0, rose);
            l.set_material(&unshaded_material());
            l.set_z_index(2);
            l
        };
        Self {
            flag,
            ground: glow(parent),
            ends: [glow(parent), glow(parent)],
        }
    }
}

impl Extra for Banner {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let planted = mid::planted(f.b).filter(|_| f.b.alive());
        if let Some(s) = &mut self.flag {
            s.sprite.set_visible(planted.is_some());
            s.advance(f.dt);
        }
        self.ground.set_visible(planted.is_some());
        for e in &mut self.ends {
            e.set_visible(planted.is_some());
        }
        let Some((foot, loose)) = planted else {
            return;
        };
        let at = rel(foot, f.feet);
        if let Some(s) = &mut self.flag {
            s.sprite.set_position(at.round());
            // Every blow by it works it a little looser.
            let sway = (f.clock * 9.0).sin() * 0.05 * loose;
            s.sprite.set_rotation(0.16 * loose + sway);
        }
        // Bright while it stands on its ground, faint once it is lured off.
        let a = if mid::by_banner(f.b) { 0.75 } else { 0.25 };
        let color = Color::from_rgba(1.0, 1.0, 1.0, a);
        let edge = |x: f32, y: f32| at + Vector2::new(x, y);
        self.ground.set_modulate(color);
        self.ground.set_points(&PackedVector2Array::from([
            edge(-mid::WARD, -1.0),
            edge(mid::WARD, -1.0),
        ]));
        for (l, side) in self.ends.iter_mut().zip([-1.0, 1.0]) {
            let x = side * mid::WARD;
            l.set_modulate(color);
            l.set_points(&PackedVector2Array::from([
                edge(x - side * 5.0, -12.0),
                edge(x, -7.0),
                edge(x, -1.0),
            ]));
        }
    }
}

/// Saint Nobody's hands, one after the other round it.
struct Hands {
    hands: Vec<SheetSprite>,
    gold: Motes,
    was: u8,
    n: u32,
    /// The middle they go round (px over the feet), gliding as it kneels and rises.
    up: f32,
}

impl Hands {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let hands = (0..mid::HANDS)
            .filter_map(|_| SheetSprite::new(ENEMIES_MANIFEST, "saintnobody_hand", "orbit"))
            .collect::<Vec<_>>();
        for h in &hands {
            parent.add_child(&h.sprite);
        }
        Self {
            hands,
            gold: Motes::new(
                parent,
                12,
                Color::from_rgba8(255, 220, 120, 255),
                200.0,
                0.0,
            ),
            was: 0,
            n: 0,
            up: 40.0,
        }
    }

    /// Where the `i`-th floats (from the feet), and whether it passes in front.
    fn place(&self, i: usize, clock: f32) -> (Vector2, bool) {
        let a = clock * 1.1 + i as f32 / f32::from(mid::HANDS) * std::f32::consts::TAU;
        let bob = (clock * 2.3 + i as f32 * 1.7).sin() * 2.0;
        let at = Vector2::new(a.cos() * 31.0, -self.up + a.sin() * 15.0 + bob);
        (at, a.sin() > 0.0)
    }
}

/// Its hands come back in the last moments it kneels.
const GATHER: f32 = 0.8;

impl Extra for Hands {
    fn update(&mut self, f: &Frame, _body: Option<&mut SheetSprite>) {
        let b = f.b;
        let alive = b.alive();
        let kneels = b.mode == Mode::Stunned;
        let to = match (b.phase, kneels) {
            (0, _) => 21.0,
            (_, true) => 15.0,
            _ => 40.0,
        };
        self.up += (to - self.up) * (f.dt * 6.0).min(1.0);
        let shown = if alive { mid::hands_shown(b) } else { 0 };
        for i in shown..self.was.min(mid::HANDS) {
            // One let go: a few flakes of gilt where it was.
            let (p, _) = self.place(usize::from(i), f.clock);
            let at = f.feet + V2::new(p.x, p.y);
            for _ in 0..4 {
                self.n += 1;
                let v = V2::new(dice(self.n) - 0.5, dice(self.n + 99) - 0.8) * 120.0;
                self.gold.throw(at, v, 0.4, 1.2);
            }
        }
        self.was = shown;
        // Rising out of the ground as it gets up again.
        let back = alive && kneels && b.t < GATHER;
        let k = if back { 1.0 - b.t / GATHER } else { 1.0 };
        let n = if back { mid::hands_there(b) } else { shown };
        for i in 0..self.hands.len() {
            let (mut p, front) = self.place(i, f.clock);
            p.y += (1.0 - k) * 14.0;
            let h = &mut self.hands[i];
            h.sprite.set_visible(i < usize::from(n));
            h.advance(f.dt);
            h.sprite.set_position(p.round());
            h.sprite.set_flip_h(p.x < 0.0);
            h.sprite.set_z_index(if front { 1 } else { -1 });
            h.sprite.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, k));
        }
        self.gold.update(f.feet, f.dt);
    }
}
