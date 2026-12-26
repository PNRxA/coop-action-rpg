//! Old Fathom on the screen (docs/OLD_FATHOM.md): a cut-out of some seventy pieces, put together anew each frame from where
//! `coop_sim::giant::pose` has its hands and its head. Which picture a hand shows while it does something, and where its wrist is in
//! it, stands in `assets/giant/giant.json` with the pieces.
//!
//! Behind the landing: the chest, the arms, the head with its beard and its street. Before it: the hands, and what one climbs
//! on. What one can stand on has a body that moves along ([`Ledges`]). What can be struck of it are foes with sheets of their own
//! (`nodes/enemy.rs`).

use std::collections::HashMap;

use coop_protocol::{GiantHand, GiantSnap};
use coop_sim::giant::{Does, Ground, Looks, Part, Stage, crew, pose};
use godot::classes::{
    AnimatableBody2D, CollisionShape2D, ColorRect, FileAccess, Line2D, Node2D, RectangleShape2D,
    ShaderMaterial, Sprite2D,
};
use godot::prelude::*;
use serde::Deserialize;

use super::fx::{flash_material, rim_material, set_rim};
use super::lighting::{LightSize, Source, giant_material, unshaded_material};
use super::sheet_sprite::{PROPS_MANIFEST, SheetSprite};
use super::{gv, prefs};
use crate::logic::math::V2;
use crate::logic::telegraph_look::{Look, Options, Tell, look};

const MANIFEST: &str = "res://assets/giant/giant.json";
/// Behind the terrain and what hangs before it; before the terrain, behind characters.
const Z_BACK: i32 = -12;
const Z_HANDS: i32 = -1;
const Z_MARKS: i32 = 3;

// ---- The manifest ------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct PieceDef {
    file: String,
    cell: [i32; 2],
    anchor: [f32; 2],
    frames: i32,
    cols: i32,
    names: Vec<String>,
    glow: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct StrandDef {
    root: [f32; 2],
    length: f32,
    sheet: String,
    row: i32,
    layer: String,
    thing: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Side {
    wrist: [f32; 2],
    fore: f32,
    knot: [f32; 2],
    rope: String,
}

#[derive(Debug, Clone, Deserialize)]
struct HandDef {
    piece: String,
    frame: i32,
    left: Side,
    right: Side,
}

#[derive(Debug, Clone, Deserialize)]
struct Angle {
    angle: f32,
    piece: String,
    frame: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct StepDef {
    piece: String,
    at: [f32; 2],
}

#[derive(Debug, Clone, Deserialize)]
struct ArmDef {
    fore_length: f32,
    upper_length: f32,
    fore_left: Vec<Angle>,
    fore_right: Vec<Angle>,
    upper: Vec<Angle>,
    steps: Vec<StepDef>,
}

#[derive(Debug, Clone, Deserialize)]
struct Points {
    eyes: [[f32; 2]; 2],
    look_max: [f32; 2],
    crown: [f32; 2],
    snags: [[f32; 2]; 2],
    strands: Vec<StrandDef>,
    drift: Vec<f32>,
    hands: HashMap<String, HandDef>,
    haul_line: f32,
    give: [f32; 2],
    arm: ArmDef,
}

#[derive(Debug, Clone, Deserialize)]
struct Tap {
    each: f32,
    frames: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Moves {
    by: String,
    #[serde(default)]
    each: f32,
    frames: Vec<Frame>,
    #[serde(default)]
    now_and_then: Option<Tap>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Frame {
    Until(f32, String),
    Next(String),
}

#[derive(Debug, Clone, Deserialize)]
struct Face {
    head: String,
    moustache: Vec<String>,
    brow: String,
    each: f32,
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    pieces: HashMap<String, PieceDef>,
    points: Points,
    does: HashMap<String, Moves>,
    looks: HashMap<String, Face>,
}

impl Moves {
    /// The picture `t` seconds into a move that is `k` over. `every`: how often something is done now and then (s).
    fn at(&self, t: f32, k: f32, every: f32) -> &str {
        if let Some(tap) = &self.now_and_then {
            let i = ((t % every) / tap.each) as usize;
            if t > every
                && let Some(n) = tap.frames.get(i)
            {
                return n;
            }
        }
        let past = if self.by == "k" { k } else { t };
        let i = if self.by == "loop" {
            (t / self.each.max(0.02)) as usize % self.frames.len().max(1)
        } else {
            let until = |f: &Frame| matches!(f, Frame::Until(at, _) if past <= *at);
            (self.frames.iter().position(until)).unwrap_or(self.frames.len().saturating_sub(1))
        };
        match self.frames.get(i) {
            Some(Frame::Until(_, n) | Frame::Next(n)) => n,
            None => "grip_0",
        }
    }
}

// ---- Pieces --------------------------------------------------------------------------------------------------

/// One piece: a sprite that shows one of its frames at a place.
struct Piece {
    sprite: Gd<Sprite2D>,
    glow: Option<Gd<Sprite2D>>,
    names: Vec<String>,
}

fn sprite_of(d: &PieceDef, file: &str) -> Option<Gd<Sprite2D>> {
    let tex = super::sheet_sprite::texture(file)?;
    let mut s = Sprite2D::new_alloc();
    s.set_texture(&tex);
    s.set_centered(false);
    s.set_offset(Vector2::new(-d.anchor[0], -d.anchor[1]));
    s.set_hframes(d.cols.max(1));
    s.set_vframes((d.frames + d.cols - 1) / d.cols.max(1));
    Some(s)
}

impl Piece {
    fn new(m: &Manifest, name: &str, parent: &mut Gd<Node2D>) -> Option<Self> {
        let Some(d) = m.pieces.get(name) else {
            godot_error!("[giant] no piece `{name}`");
            return None;
        };
        let mut sprite = sprite_of(d, &d.file)?;
        sprite.set_material(&giant_material());
        parent.add_child(&sprite);
        let glow = d.glow.as_deref().and_then(|f| sprite_of(d, f));
        let glow = glow.map(|mut g| {
            g.set_material(&unshaded_material());
            sprite.add_child(&g);
            g
        });
        Some(Self {
            sprite,
            glow,
            names: d.names.clone(),
        })
    }

    fn at(&mut self, p: V2) {
        self.sprite.set_position(gv(p).round());
    }

    fn frame(&mut self, n: i32) {
        if self.sprite.get_frame() != n {
            self.sprite.set_frame(n);
            if let Some(g) = &mut self.glow {
                g.set_frame(n);
            }
        }
    }

    fn named(&mut self, name: &str) {
        if let Some(i) = self.names.iter().position(|n| n == name) {
            self.frame(i as i32);
        }
    }

    fn show(&mut self, on: bool) {
        if self.sprite.is_visible() != on {
            self.sprite.set_visible(on);
        }
    }
}

/// A mooring line under tension: dark, with a light middle.
struct Rope([Gd<Line2D>; 2]);

impl Rope {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        Self([(4.0, 0x3a2a3c), (2.0, 0xb08e62)].map(|(w, c)| {
            let mut l = Line2D::new_alloc();
            l.set_width(w);
            l.set_default_color(Color::from_rgb(
                ((c >> 16) & 255) as f32 / 255.0,
                ((c >> 8) & 255) as f32 / 255.0,
                (c & 255) as f32 / 255.0,
            ));
            l.set_material(&giant_material());
            l.set_visible(false);
            parent.add_child(&l);
            l
        }))
    }

    fn set(&mut self, pts: Option<&[Vector2]>) {
        for l in &mut self.0 {
            l.set_visible(pts.is_some());
            if let Some(p) = pts {
                l.set_points(&PackedVector2Array::from(p));
            }
        }
    }
}

// ---- What one can stand on -----------------------------------------------------------------------------------

struct Ledges {
    bodies: Vec<(Gd<AnimatableBody2D>, Gd<CollisionShape2D>, f32)>,
}

impl Ledges {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let bodies = (0..pose::LEDGES).map(|_| {
            let mut b = AnimatableBody2D::new_alloc();
            b.set_collision_layer(super::layers::WORLD);
            b.set_collision_mask(0);
            b.set_sync_to_physics(true);
            let mut c = CollisionShape2D::new_alloc();
            let mut r = RectangleShape2D::new_gd();
            r.set_size(Vector2::new(32.0, 6.0));
            c.set_shape(&r);
            c.set_position(Vector2::new(0.0, 3.0));
            c.set_one_way_collision(true);
            c.set_disabled(true);
            b.add_child(&c);
            parent.add_child(&b);
            (b, c, 16.0)
        });
        Self {
            bodies: bodies.collect(),
        }
    }

    fn set(&mut self, s: &GiantSnap, g: &Ground) {
        let mut there = [None; pose::LEDGES];
        pose::ledges(s, g, |l| {
            if let Some(t) = there.get_mut(usize::from(l.id)) {
                *t = Some(l);
            }
        });
        for ((body, shape, half), l) in self.bodies.iter_mut().zip(there) {
            if let Some(l) = l {
                body.set_position(gv(l.at).round());
                if *half != l.half {
                    *half = l.half;
                    if let Some(mut r) = shape
                        .get_shape()
                        .and_then(|s| s.try_cast::<RectangleShape2D>().ok())
                    {
                        r.set_size(Vector2::new(l.half * 2.0, 6.0));
                    }
                }
            }
            if shape.is_disabled() != l.is_none() {
                shape.set_disabled(l.is_none());
            }
        }
    }
}

// ---- Marks on the floor --------------------------------------------------------------------------------------

/// Where a blow falls: a shade on the floor that fills up towards the blow, between two hooks.
struct Mark {
    root: Gd<Node2D>,
    shade: Gd<ColorRect>,
    fill: Gd<ColorRect>,
    hooks: [Gd<ColorRect>; 4],
}

impl Mark {
    fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_z_index(Z_MARKS);
        root.set_visible(false);
        root.set_material(&unshaded_material());
        parent.add_child(&root);
        let mut rect = || {
            let mut r = ColorRect::new_alloc();
            r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
            r.set_use_parent_material(true);
            root.add_child(&r);
            r
        };
        let (shade, fill) = (rect(), rect());
        let hooks = std::array::from_fn(|_| rect());
        Self {
            root,
            shade,
            fill,
            hooks,
        }
    }

    /// From `x0` to `x1` on the floor, `k` of the way to the blow.
    fn set(&mut self, at: Option<(f32, f32, f32)>, floor: f32) {
        self.root.set_visible(at.is_some());
        let Some((x0, x1, k)) = at else {
            return;
        };
        let options = Options {
            flashes: prefs::flash_scale(),
            colorblind: prefs::colorblind(),
            high_contrast: prefs::high_contrast(),
        };
        let l = look(Tell::Windup(k), k, options);
        let c = match prefs::outline_hazards().rgb() {
            Some(hex) => super::outline::rgb(hex),
            None => Color::from_rgb(l.color[0], l.color[1], l.color[2]),
        };
        let strong = if options.high_contrast {
            1.0
        } else {
            0.55 + 0.45 * k
        };
        let w = (x1 - x0).round();
        self.root
            .set_position(Vector2::new(x0.round(), floor.round()));
        self.shade.set_position(Vector2::new(0.0, -2.0));
        self.shade.set_size(Vector2::new(w, 6.0));
        self.shade
            .set_color(Color::from_rgba(0.08, 0.02, 0.1, 0.35 + 0.25 * k));
        let half = (w / 2.0 * k).round();
        self.fill
            .set_position(Vector2::new((w / 2.0).round() - half, -2.0));
        self.fill.set_size(Vector2::new(half * 2.0, 3.0));
        let solid = options.high_contrast;
        self.fill
            .set_color(c.with_alpha(if solid { 1.0 } else { 0.75 * strong }));
        if solid {
            self.shade.set_color(Color::from_rgb(0.05, 0.01, 0.07));
            self.fill.set_size(Vector2::new(half * 2.0, 5.0));
        }
        let t = if options.high_contrast { 3.0 } else { 2.0 };
        let hook = c.with_alpha(strong);
        for (i, h) in self.hooks.iter_mut().enumerate() {
            let left = i < 2;
            let (size, x) = if i % 2 == 0 {
                (Vector2::new(t, 12.0), if left { 0.0 } else { w - t })
            } else {
                (Vector2::new(10.0, t), if left { 0.0 } else { w - 10.0 })
            };
            let y = if i % 2 == 0 { -12.0 } else { -t };
            h.set_position(Vector2::new(x, y));
            h.set_size(size);
            h.set_color(hook);
        }
    }
}

// ---- The whole -----------------------------------------------------------------------------------------------

struct Strand {
    piece: Piece,
    thing: Option<Piece>,
    drift: f32,
}

struct Arm {
    upper: Option<Piece>,
    shoulder: Option<Piece>,
    elbow: Option<Piece>,
    fore: HashMap<String, Piece>,
    hand: HashMap<String, Piece>,
    rope: Option<Piece>,
    loose: Option<Piece>,
    steps: Vec<Piece>,
    line: Rope,
    /// The direction of its forearm (degrees): it turns to where the hand's picture wants it.
    turn: f32,
    /// The hand again, only its rim drawn, while a blow is on its way.
    rim: Gd<Sprite2D>,
    rim_mat: Gd<ShaderMaterial>,
}

/// How much is left of what holds, by the foes on this screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct Left(pub [f32; 6]);

impl Left {
    fn of(&self, p: Part) -> f32 {
        self.0[p as usize]
    }
}

pub struct GiantView {
    m: std::rc::Rc<Manifest>,
    back: Gd<Node2D>,
    over: Gd<Node2D>,
    far: Option<Piece>,
    chest: Option<Piece>,
    head: Option<Piece>,
    eyeballs: Vec<Piece>,
    pupils: Vec<Piece>,
    brows: Vec<Piece>,
    moustache: Option<Piece>,
    /// The head and its street again, only their rims drawn, while something is on its way that comes from there.
    rims: [(Gd<Sprite2D>, Gd<ShaderMaterial>); 2],
    street: Option<Piece>,
    old_line: Option<Piece>,
    snags: Vec<Piece>,
    strands: Vec<Strand>,
    arms: [Arm; 2],
    ledges: Ledges,
    marks: Vec<Mark>,
    pub lamp: Option<SheetSprite>,
    lamp_rim: (Gd<Sprite2D>, Gd<ShaderMaterial>),
    winches: Vec<SheetSprite>,
    lanterns: Vec<(u8, SheetSprite, f32)>,
    mist: Vec<Gd<ColorRect>>,
    gust: Vec<Gd<ColorRect>>,
    clock: f32,
    look: V2,
    swing: f32,
    head_was: V2,
}

thread_local! {
    static READ: std::cell::RefCell<Option<std::rc::Rc<Manifest>>> = const { std::cell::RefCell::new(None) };
}

fn manifest() -> Option<std::rc::Rc<Manifest>> {
    READ.with(|r| {
        if r.borrow().is_none() {
            let text = FileAccess::get_file_as_string(MANIFEST).to_string();
            match serde_json::from_str::<Manifest>(&text) {
                Ok(m) => *r.borrow_mut() = Some(std::rc::Rc::new(m)),
                Err(e) => godot_error!("[giant] {MANIFEST}: {e}"),
            }
        }
        r.borrow().clone()
    })
}

/// A sprite that will show the rim of another.
fn rim_of(parent: &mut Gd<Node2D>) -> (Gd<Sprite2D>, Gd<ShaderMaterial>) {
    let mut rim = Sprite2D::new_alloc();
    rim.set_centered(false);
    rim.set_visible(false);
    let mat = rim_material();
    rim.set_material(&mat);
    parent.add_child(&rim);
    (rim, mat)
}

/// Draws the rim of `of` (whose cells are `cell` large) as of something that strikes in a moment: `k` of the way there.
fn draw_rim(
    (rim, mat): (&mut Gd<Sprite2D>, &mut Gd<ShaderMaterial>),
    of: &Gd<Sprite2D>,
    cell: Option<[i32; 2]>,
    k: f32,
    t: f32,
) {
    lay_rim(rim, mat, of, cell);
    let o = Options {
        flashes: prefs::flash_scale(),
        colorblind: prefs::colorblind(),
        high_contrast: prefs::high_contrast(),
    };
    set_rim(mat, &look(Tell::Windup(k), t, o));
}

/// Puts a rim onto the frame that `of` shows.
fn lay_rim(
    rim: &mut Gd<Sprite2D>,
    mat: &mut Gd<ShaderMaterial>,
    of: &Gd<Sprite2D>,
    cell: Option<[i32; 2]>,
) {
    if let Some(tex) = of.get_texture() {
        rim.set_texture(&tex);
    }
    rim.set_hframes(of.get_hframes());
    rim.set_vframes(of.get_vframes());
    rim.set_frame(of.get_frame());
    rim.set_offset(of.get_offset());
    rim.set_position(of.get_position());
    if let Some([w, h]) = cell {
        let c = Vector2::new(w as f32, h as f32);
        mat.set_shader_parameter("cell", &c.to_variant());
    }
}

/// A cell of the Low Lamp's sheet.
const LAMP_CELL: [i32; 2] = [32, 48];

/// The Low Lamp's own: steady, so that it is found at once among the lanterns of the net.
const LAMP_RIM: Look = Look {
    color: [1.0, 0.8, 0.36],
    stripe: [1.0, 0.8, 0.36],
    strength: 1.0,
    inner: 0.0,
    ring_px: 1.0,
    edge: 1.0,
    dash: 0.0,
    march: 0.0,
    tint: 0.0,
};

fn dir(deg: f32) -> V2 {
    let a = deg.to_radians();
    V2::new(a.cos(), a.sin())
}

/// How far apart two directions are (degrees).
fn apart(a: f32, b: f32) -> f32 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}

fn nearest(all: &[Angle], deg: f32) -> Option<&Angle> {
    let by = |a: &&Angle, b: &&Angle| apart(a.angle, deg).total_cmp(&apart(b.angle, deg));
    all.iter().min_by(by)
}

/// The middle between its eyes, from its middle over the floor.
fn eyes(s: &GiantSnap, g: &Ground) -> V2 {
    V2::new(g.mid, g.floor - pose::chin(s) - pose::EYES)
}

impl GiantView {
    /// `None` if its art can't be read: the fight goes on without a picture.
    pub fn new(root: &mut Gd<Node2D>, g: &Ground) -> Option<Self> {
        let m = manifest()?;
        let mut back = Node2D::new_alloc();
        back.set_name("Fathom");
        back.set_z_index(Z_BACK);
        root.add_child(&back);
        let mut front = Node2D::new_alloc();
        front.set_name("FathomHands");
        front.set_z_index(Z_HANDS);
        root.add_child(&front);
        let b = &mut back;
        let far = Piece::new(&m, "far_figure", b);
        let one = |b: &mut Gd<Node2D>, name: &str| [0, 1].map(|_| Piece::new(&m, name, b));
        let (uppers, shoulders) = (one(b, "upper"), one(b, "shoulder"));
        let chest = Piece::new(&m, "chest", b);
        let elbows = one(b, "elbow");
        let strand = |b: &mut Gd<Node2D>, layer: &str| -> Vec<(usize, Strand)> {
            let of = m.points.strands.iter().enumerate();
            of.filter(|(_, d)| d.layer == layer)
                .filter_map(|(i, d)| {
                    let piece = Piece::new(&m, &d.sheet, b)?;
                    let thing = Piece::new(&m, &d.thing, b);
                    Some((
                        i,
                        Strand {
                            piece,
                            thing,
                            drift: 0.0,
                        },
                    ))
                })
                .collect()
        };
        let mut strands = strand(b, "back");
        let two = |b: &mut Gd<Node2D>, names: [&str; 2]| -> Vec<Piece> {
            names
                .into_iter()
                .filter_map(|n| Piece::new(&m, n, b))
                .collect()
        };
        let eyeballs = two(b, ["eyeball", "eyeball"]);
        let pupils = two(b, ["pupil", "pupil"]);
        let head = Piece::new(&m, "head", b);
        let brows = two(b, ["brow_left", "brow_right"]);
        let old_line = Piece::new(&m, "old_line", b);
        let street = Piece::new(&m, "street", b);
        // (These hang over the landing's edge once it has come far enough up.)
        let mut over = Node2D::new_alloc();
        root.add_child(&over);
        root.move_child(&over, front.get_index());
        let o = &mut over;
        let snags = two(o, ["snag_left", "snag_right"]);
        strands.extend(strand(o, "mid"));
        strands.extend(strand(o, "front"));
        let moustache = Piece::new(&m, "moustache", o);
        let rims = [0, 1].map(|_| rim_of(o));
        strands.sort_by_key(|s| s.0);
        // What lies under the landing goes into the evening, step by step.
        let mist = (0..10)
            .map(|i| {
                let mut r = ColorRect::new_alloc();
                r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
                r.set_position(Vector2::new(g.left - 64.0, g.floor + 50.0 + 9.0 * i as f32));
                r.set_size(Vector2::new(
                    g.right - g.left + 192.0,
                    if i == 9 { 260.0 } else { 9.0 },
                ));
                r.set_color(Color::from_rgba(0.42, 0.25, 0.39, 0.08 * (i + 1) as f32));
                b.add_child(&r);
                r
            })
            .collect();
        let f = &mut front;
        let mut upper_arms = uppers.into_iter().zip(shoulders).zip(elbows);
        let arms = [0usize, 1].map(|side| {
            let ((upper, shoulder), elbow) = upper_arms.next().unwrap_or(((None, None), None));
            let which = ["left", "right"][side];
            let line = Rope::new(f);
            let mut hand = HashMap::new();
            for h in m.points.hands.values() {
                if !hand.contains_key(&h.piece)
                    && let Some(p) = Piece::new(&m, &format!("hand_{which}_{}", h.piece), f)
                {
                    hand.insert(h.piece.clone(), p);
                }
            }
            // (The wrist goes into its cuff.)
            let list = if side == 0 {
                &m.points.arm.fore_left
            } else {
                &m.points.arm.fore_right
            };
            let mut fore = HashMap::new();
            for a in list {
                if !fore.contains_key(&a.piece)
                    && let Some(p) = Piece::new(&m, &a.piece, f)
                {
                    fore.insert(a.piece.clone(), p);
                }
            }
            let steps = m.points.arm.steps.iter();
            let steps = steps.filter_map(|d| Piece::new(&m, &d.piece, f)).collect();
            let loose = Piece::new(&m, "loose_line", f);
            let rope = Piece::new(&m, "wrist_rope", f);
            let (rim, rim_mat) = rim_of(f);
            Arm {
                upper,
                shoulder,
                elbow,
                fore,
                hand,
                rope,
                loose,
                steps,
                line,
                turn: [55.0, 125.0][side],
                rim,
                rim_mat,
            }
        });
        let ledges = Ledges::new(root);
        let marks = (0..8).map(|_| Mark::new(root)).collect();
        let prop = |f: &mut Gd<Node2D>, key: &str, row: &str, at: V2| {
            let mut s = SheetSprite::new(PROPS_MANIFEST, key, row)?;
            s.sprite.set_position(gv(at));
            f.add_child(&s.sprite);
            s.advance(0.0);
            Some(s)
        };
        // (Before the net that hangs at it, behind whoever stands there.)
        // (Drawn like a character, in its own colours: it would vanish in its light.)
        let mut lamp = prop(root, "low_lamp", "burning", g.lamp());
        if let Some(l) = &mut lamp {
            l.sprite.set_material(&flash_material());
        }
        let mut lamp_rim = rim_of(root);
        set_rim(&mut lamp_rim.1, &LAMP_RIM);
        let mut winches = Vec::new();
        for w in g.winches {
            if let Some(mut p) = prop(&mut back, "landing_winch", "idle", w) {
                p.sprite.set_z_index(Z_HANDS - 1 - Z_BACK);
                winches.push(p);
            }
        }
        let gust = (0..14)
            .map(|_| {
                let mut r = ColorRect::new_alloc();
                r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
                r.set_material(&unshaded_material());
                r.set_visible(false);
                r.set_z_index(Z_MARKS);
                root.add_child(&r);
                r
            })
            .collect();
        Some(Self {
            back,
            over,
            far,
            chest,
            head,
            eyeballs,
            pupils,
            brows,
            moustache,
            rims,
            street,
            old_line,
            snags,
            strands: strands.into_iter().map(|s| s.1).collect(),
            arms,
            ledges,
            marks,
            lamp,
            lamp_rim,
            winches,
            lanterns: Vec::new(),
            mist,
            gust,
            clock: 0.0,
            look: V2::ZERO,
            swing: 0.0,
            head_was: V2::ZERO,
            m,
        })
    }

    /// One frame. `bearers`: lanterns that are carried, and the feet of who does. `feet`: our player. `view`: the middle of the
    /// screen.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        s: &GiantSnap,
        g: &Ground,
        left: &Left,
        bearers: &[(u8, V2)],
        feet: V2,
        view: Vector2,
        dt: f32,
    ) {
        // Settings -> Access -> Calm: nothing sways by itself.
        let sway = if prefs::calm() { 0.0 } else { 1.0 };
        self.clock += dt;
        let stage = Stage::from_num(s.stage);
        let up = !matches!(stage, Stage::Calm | Stage::Coming);
        self.ledges.set(s, g);
        let over = if pose::chin(s) >= -40.0 {
            Z_HANDS
        } else {
            Z_BACK
        };
        if self.over.get_z_index() != over {
            self.over.set_z_index(over);
        }
        self.back_shows(s, g, stage, up, view);
        self.face(s, g, left, up, feet, sway, dt);
        self.beard(s, g, left, up, sway, dt);
        for side in 0..2 {
            self.arm(s, g, left, side, up, dt);
        }
        self.warns(s, g, up);
        self.ground_things(s, bearers, dt);
        self.breath(s, g);
    }

    fn back_shows(&mut self, s: &GiantSnap, g: &Ground, stage: Stage, up: bool, view: Vector2) {
        if let Some(c) = &mut self.chest {
            c.show(up);
            // (Further back than the landing's edge: it lags behind a little.)
            let lag = (view.x - g.mid) * 0.04;
            // (It comes up with the head, and goes down with it.)
            let sinks = (-72.0 - pose::chin(s)).max(0.0);
            c.at(V2::new(g.mid + lag, g.floor + 4.0 + sinks));
        }
        for m in &mut self.mist {
            m.set_visible(up);
        }
        if let Some(f) = &mut self.far {
            // Long after it has let go one sees it far down in the evening, waving.
            let k = ((s.t - 11.0) / 2.0).clamp(0.0, 1.0);
            let on = stage == Stage::LetsGo && k > 0.0;
            f.show(on);
            if on {
                // (Beyond the landing, small, and moving with the evening.)
                let x = view.x + 70.0 + (g.mid - view.x) * 0.3;
                f.at(V2::new(x, g.floor + 34.0 - 14.0 * k));
                let n = [0, 1, 2, 3, 2, 1][(self.clock / 0.26) as usize % 6];
                f.frame(n);
                f.sprite.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, k));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn face(
        &mut self,
        s: &GiantSnap,
        g: &Ground,
        left: &Left,
        up: bool,
        feet: V2,
        sway: f32,
        dt: f32,
    ) {
        let looks = Looks::from_num(s.head.does);
        let mut e = eyes(s, g);
        if looks == Looks::Shake && sway > 0.0 {
            e.x += (s.head.t * 21.0).sin() * 7.0;
        }
        let v = (e - self.head_was) * (1.0 / dt.max(0.001));
        self.head_was = e;
        // Its beard hangs behind when it moves.
        let push = (v.x * 0.06 + v.y * 0.04).clamp(-9.0, 9.0);
        self.swing += (push - self.swing) * (dt * 3.0).min(1.0);
        let key = format!("{looks:?}");
        let Some(face) = self.m.looks.get(&key).cloned() else {
            return;
        };
        let calm = looks == Looks::Calm;
        // It looks at whoever plays here, now and then at the lamp; at the end only at the lamp.
        let lamp = s.stage == Stage::LetsGo.num() || (self.clock * 0.11).sin() > 0.75;
        let at = if lamp {
            g.lamp() - V2::new(0.0, 24.0)
        } else {
            feet - V2::new(0.0, 16.0)
        };
        let max = self.m.points.look_max;
        let to = at - e;
        let far = to.length().max(1.0);
        let want = V2::new(
            to.x / far * max[0] * (far / 90.0).min(1.0),
            to.y / far * max[1] * (far / 90.0).min(1.0),
        );
        self.look = self.look + (want - self.look) * (dt * 5.0).min(1.0);
        // A blink now and then.
        let blink = calm && (self.clock % 4.7) < 0.13;
        let brow = if blink { "shut" } else { face.brow.as_str() };
        for i in 0..2 {
            let p = V2::from_arr(self.m.points.eyes[i]) + e;
            if let Some(b) = self.eyeballs.get_mut(i) {
                b.show(up);
                b.at(p);
            }
            if let Some(b) = self.pupils.get_mut(i) {
                b.show(up);
                b.at(p + self.look);
            }
            if let Some(b) = self.brows.get_mut(i) {
                b.show(up);
                b.at(p);
                b.named(brow);
            }
        }
        if let Some(h) = &mut self.head {
            h.show(up);
            h.at(e);
            h.named(&face.head);
        }
        if let Some(m) = &mut self.moustache {
            m.show(up);
            m.at(e);
            let i = if sway == 0.0 {
                0
            } else {
                (self.clock / face.each.max(0.05)) as usize % face.moustache.len().max(1)
            };
            if let Some(n) = face.moustache.get(i) {
                m.named(n);
            }
        }
        let crown = e + V2::from_arr(self.m.points.crown);
        let trembles = looks == Looks::Tremble;
        let rattle = if trembles && sway > 0.0 {
            ((s.head.t * 34.0).sin() * 1.4).round()
        } else {
            0.0
        };
        if let Some(p) = &mut self.street {
            p.show(up);
            p.at(crown + V2::new(rattle, 0.0));
            p.frame(i32::from(looks == Looks::Shake || trembles));
        }
        // (Its whole head before it blows or hums, its roofs before it shakes them.)
        let k = (s.head.t / s.head.len.max(0.05)).clamp(0.0, 1.0);
        let whole = matches!(looks, Looks::Breath | Looks::Swell);
        for (i, on) in [whole, trembles].into_iter().enumerate() {
            let (rim, mat) = &mut self.rims[i];
            let (name, of) = [("head", &self.head), ("street", &self.street)][i];
            let on = up && on;
            rim.set_visible(on);
            if let (true, Some(p)) = (on, of) {
                let cell = self.m.pieces.get(name).map(|c| c.cell);
                draw_rim((rim, mat), &p.sprite, cell, k, s.head.t);
            }
        }
        let stage = Stage::from_num(s.stage);
        let line = left.of(Part::Line);
        if let Some(p) = &mut self.old_line {
            p.show(up);
            p.at(crown);
            p.named(
                if stage >= Stage::LetsGo || (stage == Stage::Over && line <= 0.0) {
                    "loose"
                } else if stage == Stage::Over && line < 0.67 {
                    "slack"
                } else {
                    "whole"
                },
            );
        }
        for (i, p) in self.snags.iter_mut().enumerate() {
            // (While it holds it is a foe with a sheet of its own.)
            let loose = left.of(Part::snag(i)) <= 0.0 && stage >= Stage::Hands;
            p.show(up && loose);
            p.at(e + V2::from_arr(self.m.points.snags[i]));
        }
    }

    fn beard(&mut self, s: &GiantSnap, g: &Ground, left: &Left, up: bool, sway: f32, dt: f32) {
        let e = eyes(s, g);
        let hold = coop_sim::giant::hold(s, |p| left.of(p));
        // What it has given back is gone from its beard.
        let n = self.strands.len().max(1);
        let keeps = (hold * n as f32).ceil() as usize;
        let blows = match Looks::from_num(s.head.does) {
            Looks::Sigh => 9.0 * (self.clock * 14.0).sin(),
            Looks::Breath => -5.0,
            Looks::Shake => 9.0 * (s.head.t * 21.0).sin(),
            _ => 0.0,
        };
        let blows = blows * sway;
        for (i, st) in self.strands.iter_mut().enumerate() {
            let d = &self.m.points.strands[i];
            let own = (self.clock * (0.55 + 0.05 * (i % 5) as f32) + i as f32 * 1.7).sin() * 4.4;
            let want = own * sway + self.swing + blows;
            st.drift += (want - st.drift) * (dt * 6.0).min(1.0);
            let steps = &self.m.points.drift;
            let by = |a: &(usize, &f32), b: &(usize, &f32)| {
                (a.1 - st.drift).abs().total_cmp(&(b.1 - st.drift).abs())
            };
            let (k, px) = (steps.iter().enumerate())
                .min_by(by)
                .map_or((2, 0.0), |(k, v)| (k, *v));
            let root = e + V2::from_arr(d.root);
            st.piece.show(up);
            st.piece.at(root);
            st.piece.frame(d.row * steps.len() as i32 + k as i32);
            if let Some(t) = &mut st.thing {
                // (In no order one could see.)
                t.show(up && (i * 7 + 3) % n < keeps);
                t.at(root + V2::new(px, d.length));
            }
        }
    }

    fn arm(&mut self, s: &GiantSnap, g: &Ground, left: &Left, side: usize, up: bool, dt: f32) {
        let m = self.m.clone();
        let a = &mut self.arms[side];
        let h: &GiantHand = &s.hands[side];
        let now = pose::hand(side, h);
        let sunk = now.does == Does::Sink && now.k >= 1.0;
        let there = up && !sunk && !matches!(now.does, Does::Away | Does::Wave);
        let key = format!("{:?}", now.does);
        let every = [5.3, 7.1][side];
        let name = (m.does.get(&key)).map_or("grip_0", |d| d.at(h.t, now.k, every));
        let def = m.points.hands.get(name);
        for (n, p) in &mut a.hand {
            p.show(there && def.is_some_and(|d| d.piece == *n));
        }
        let (Some(def), true) = (def, there) else {
            for p in [
                &mut a.upper,
                &mut a.shoulder,
                &mut a.elbow,
                &mut a.rope,
                &mut a.loose,
            ]
            .into_iter()
            .flatten()
            .chain(a.fore.values_mut())
            .chain(a.steps.iter_mut())
            {
                p.show(false);
            }
            a.rim.set_visible(false);
            a.line.set(None);
            return;
        };
        let at = now.at(g);
        let way = if side == 0 { &def.left } else { &def.right };
        if let Some(p) = a.hand.get_mut(&def.piece) {
            p.at(at);
            p.frame(def.frame);
            // Its rim while a blow is on its way.
            // (Before it pulls at the lines, the hand on that side.)
            let pulls = pose::pull_warns(s) == Some(pose::sign(side));
            let warns = now.does.warns() || pulls;
            a.rim.set_visible(warns);
            if warns {
                let name = format!("hand_{}_{}", ["left", "right"][side], def.piece);
                let cell = m.pieces.get(&name).map(|c| c.cell);
                let k = if pulls { 0.6 } else { now.k };
                draw_rim((&mut a.rim, &mut a.rim_mat), &p.sprite, cell, k, h.t);
            }
        }
        // The arm, backwards from the wrist.
        let wrist = at + V2::from_arr(way.wrist);
        let list = if side == 0 {
            &m.points.arm.fore_left
        } else {
            &m.points.arm.fore_right
        };
        // (The short way round, fast.)
        let off = (way.fore - a.turn + 540.0).rem_euclid(360.0) - 180.0;
        let most = 900.0 * dt;
        a.turn = (a.turn + (off * (16.0 * dt).min(1.0)).clamp(-most, most)).rem_euclid(360.0);
        let fore = nearest(list, a.turn);
        let elbow = wrist - dir(fore.map_or(a.turn, |f| f.angle)) * m.points.arm.fore_length;
        let elbow = V2::new(elbow.x.round(), elbow.y.round());
        for (n, p) in &mut a.fore {
            let on = fore.is_some_and(|f| f.piece == *n);
            p.show(on);
            if let (true, Some(f)) = (on, fore) {
                p.at(elbow);
                p.frame(f.frame);
            }
        }
        if let Some(p) = &mut a.elbow {
            p.show(true);
            p.at(elbow);
        }
        let lean = (((elbow.x - g.mid).abs() - 230.0) * 0.11).clamp(-7.5, 22.5);
        let deg = 270.0 + pose::sign(side) * lean;
        if let Some(u) = nearest(&m.points.arm.upper, deg) {
            let shoulder = elbow - dir(u.angle) * m.points.arm.upper_length;
            if let Some(p) = &mut a.upper {
                p.show(true);
                p.at(shoulder);
                p.frame(u.frame);
            }
            if let Some(p) = &mut a.shoulder {
                p.show(true);
                p.at(shoulder);
                p.frame(side as i32);
            }
        }
        // Its knot: a foe while it can be struck, else the rope here.
        let tight = left.of(Part::knot(side));
        let held = tight > 0.0 || s.stage < Stage::Hands.num();
        let foe = pose::part(s, g, Part::knot(side)).is_some() && s.stage == Stage::Hands.num();
        if let Some(p) = &mut a.rope {
            p.show(held && !foe && s.stage <= Stage::Hands.num());
            p.at(at + V2::from_arr(way.knot));
            let n =
                crew::tight(Part::knot(side), if tight > 0.0 { tight } else { 1.0 }).clamp(1, 3);
            p.named(&format!("{}_{n}", way.rope));
        }
        if let Some(p) = &mut a.loose {
            p.show(!held && now.does == Does::Open && s.stage == Stage::Hands.num());
            p.at(at);
            p.frame(side as i32);
        }
        // The way up its sleeve.
        let sgn = pose::sign(side);
        for (p, d) in a.steps.iter_mut().zip(&m.points.arm.steps) {
            let x = at.x + sgn * d.at[0];
            p.show(now.rests() && x > g.left + 8.0 && x < g.right - 8.0);
            p.at(V2::new(x, at.y - d.at[1]));
        }
        // The line it hauls at: from the winch up over its fist, and down.
        let line = now.does == Does::Haul;
        if line {
            let w = g.winches[side];
            let y = at.y + m.points.haul_line;
            let pts = [
                gv(V2::new(w.x, w.y - 44.0)),
                gv(V2::new(at.x + sgn * 30.0, y)),
                gv(V2::new(at.x - sgn * 30.0, y)),
                gv(V2::new(at.x - sgn * 90.0, g.floor + 170.0)),
            ];
            a.line.set(Some(&pts));
        } else {
            a.line.set(None);
        }
    }

    /// Marks on the floor for whatever comes down there.
    fn warns(&mut self, s: &GiantSnap, g: &Ground, up: bool) {
        let mut all: Vec<(f32, f32, f32)> = Vec::new();
        if up {
            for (side, h) in s.hands.iter().enumerate() {
                let k = (h.t / h.len.max(0.05)).clamp(0.0, 1.0);
                let k = if Does::from_num(h.does) == Does::Drum {
                    1.0
                } else {
                    k
                };
                pose::marks(g, side, h, |a, b| all.push((a, b, k)));
            }
            // (Its hum: rings from the middle both ways.)
            if Looks::from_num(s.head.does) == Looks::Swell {
                let k = (s.head.t / s.head.len.max(0.05)).clamp(0.0, 1.0);
                all.push((g.mid - 46.0, g.mid + 46.0, k));
            }
        }
        for (i, m) in self.marks.iter_mut().enumerate() {
            m.set(all.get(i).copied(), g.floor);
        }
    }

    /// The lamp, the winches, the lost lanterns.
    fn ground_things(&mut self, s: &GiantSnap, bearers: &[(u8, V2)], dt: f32) {
        let stage = Stage::from_num(s.stage);
        if let Some(l) = &mut self.lamp {
            l.play(if stage == Stage::Goes {
                "out"
            } else if s.flare > 0 || stage == Stage::LetsGo {
                "flare"
            } else if stage.fights() && s.flame <= 25 {
                "low"
            } else {
                "burning"
            });
            l.advance(dt);
            let (rim, mat) = &mut self.lamp_rim;
            rim.set_visible(stage.fights());
            rim.set_z_index(l.sprite.get_z_index());
            lay_rim(rim, mat, &l.sprite, Some(LAMP_CELL));
        }
        for (side, w) in self.winches.iter_mut().enumerate() {
            let home = s.winch[side] >= 100 || stage > Stage::Haul;
            w.play(if home && stage.fights() {
                "home"
            } else if s.turning[side] > 0 {
                "turn"
            } else {
                "idle"
            });
            w.advance(dt);
        }
        self.lanterns.retain_mut(|(id, sp, _)| {
            let there = s.lanterns.iter().any(|l| l.id == *id);
            if !there {
                sp.sprite.queue_free();
            }
            there
        });
        for l in &s.lanterns {
            if !self.lanterns.iter().any(|(id, ..)| *id == l.id)
                && let Some(sp) = SheetSprite::new(PROPS_MANIFEST, "lost_lantern", "lit")
            {
                let mut sprite = sp.sprite.clone();
                sprite.set_z_index(4 - Z_BACK);
                self.back.add_child(&sprite);
                self.lanterns.push((l.id, sp, 0.0));
            }
            let Some((_, sp, age)) = self.lanterns.iter_mut().find(|(id, ..)| *id == l.id) else {
                continue;
            };
            *age += dt;
            let carried = bearers.iter().find(|(id, _)| *id == l.id);
            let p = match carried {
                // (Held up beside the head.)
                Some((_, feet)) => *feet + V2::new(8.0, -16.0),
                None => {
                    // It drops out of the beard.
                    let k = (*age / 0.55).min(1.0);
                    V2::from_arr(l.at) - V2::new(0.0, 190.0 * (1.0 - k * k))
                }
            };
            sp.play(if carried.is_some() { "held" } else { "lit" });
            sp.sprite.set_position(gv(p).round());
            sp.advance(dt);
        }
    }

    /// Its sigh, as streaks over the floor.
    fn breath(&mut self, s: &GiantSnap, g: &Ground) {
        let looks = Looks::from_num(s.head.does);
        let k = match looks {
            Looks::Breath => -(s.head.t / s.head.len.max(0.1)),
            Looks::Sigh => 1.0,
            _ => 0.0,
        };
        let n = self.gust.len() as f32;
        for (i, r) in self.gust.iter_mut().enumerate() {
            r.set_visible(k != 0.0);
            if k == 0.0 {
                continue;
            }
            let way = if i % 2 == 0 { -1.0 } else { 1.0 };
            // (Calm: they show the way, and stand.)
            let speed = if prefs::calm() {
                0.0
            } else if k > 0.0 {
                1.9
            } else {
                -0.8
            };
            let u = (i as f32 / n + self.clock * speed).rem_euclid(1.0);
            let x = g.mid + way * (40.0 + 420.0 * u);
            let y = g.floor - 8.0 - ((i * 37) % 60) as f32;
            r.set_position(Vector2::new(x.round(), y));
            r.set_size(Vector2::new(18.0 + 20.0 * k.abs(), 1.0));
            let a = 0.5 * (1.0 - (2.0 * u - 1.0).abs()) * k.abs();
            r.set_color(Color::from_rgba(0.92, 0.88, 1.0, a));
        }
    }

    pub fn lights(&self, s: &GiantSnap, g: &Ground) -> Vec<Source> {
        let mut out = Vec::new();
        let warm = Color::from_rgb(0.95, 0.86, 0.58);
        let stage = Stage::from_num(s.stage);
        let burns = match stage {
            Stage::Goes => 0.0,
            _ if stage.fights() => 0.25 + f32::from(s.flame) / 330.0,
            _ => 0.55,
        };
        let lamp = gv(g.lamp()) + Vector2::new(0.0, -24.0);
        let flare = s.flare > 0;
        out.push(
            Source::new(
                lamp,
                warm,
                burns * if flare { 1.2 } else { 1.0 },
                LightSize::Large,
            )
            .flicker(0.05)
            .tier(0)
            .halo(if flare { 0.22 } else { 0.2 }),
        );
        // What it puts down shines for a moment.
        let right = &s.hands[1];
        if Does::from_num(right.does) == Does::Give {
            let at = pose::hand(1, right).at(g) + V2::from_arr(self.m.points.give);
            let k = (right.t / right.len.max(0.1) * 2.0).min(1.0);
            out.push(
                Source::new(gv(at), warm, 1.2 * k, LightSize::Medium)
                    .tier(0)
                    .halo(0.6 * k),
            );
        }
        for (_, sp, _) in &self.lanterns {
            let p = sp.sprite.get_position() + Vector2::new(0.0, -10.0);
            out.push(
                Source::new(p, warm, 0.7, LightSize::Small)
                    .flicker(0.06)
                    .tier(1)
                    .halo(0.3),
            );
        }
        if !matches!(stage, Stage::Calm | Stage::Coming) {
            let e = eyes(s, g);
            for p in self.m.points.eyes {
                let at = gv(e + V2::from_arr(p));
                let pale = Color::from_rgb(0.85, 0.86, 1.0);
                out.push(
                    Source::new(at, pale, 0.18, LightSize::Medium)
                        .tier(1)
                        .halo(0.12),
                );
            }
            for st in &self.strands {
                if let Some(t) = &st.thing
                    && t.glow.is_some()
                    && t.sprite.is_visible()
                {
                    let at = t.sprite.get_position() + Vector2::new(0.0, 16.0);
                    out.push(Source::new(at, warm, 0.4, LightSize::Small).halo(0.16));
                }
            }
        }
        out
    }
}
