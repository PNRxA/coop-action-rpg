//! The Eaves' daylight, drawn and stood on (`logic/daylight.rs` has the rules): one [`DaylightBody`] for a
//! zone that has any.
//!
//! - **Beams** ([`DayBeams`], behind the characters): a slanting, clear-edged light with motes turning in it.
//!   One that is shut leaves short dashes where it will fall, and a sliver grows in the middle before it opens.
//! - **Ledges** ([`DustLedges`]): thick and bright on top while a light covers them, crumbling step by step in
//!   their last [`WARN`] s, a dotted line without light. By shape, never by colour alone, and nothing flashes.
//! - **Wakelamps**: the prop, its flame and its cap.
//!
//! What is drawn as firm and what bears our player is the same [`Daylight`]: the bodies are switched from
//! the very number the look is taken from. Nothing is allocated for a zone without daylight, and what is
//! far from the player isn't drawn.

use godot::classes::{CollisionShape2D, INode2D, Node2D, StaticBody2D, Texture2D};
use godot::prelude::*;

use super::lighting::{LightSize, Source};
use super::sheet_sprite::{PROPS_MANIFEST, SheetSprite, manifest, texture};
use super::zone_view::z;
use super::{gv, layers};
use crate::logic::daylight::{Daylight, LampState, Light, WARN, Way};
use crate::logic::enemy_ai::defs::mix;
use crate::logic::math::{Rect, V2};
use crate::logic::zone::{Blows, TILE, ZoneDef};

/// Butter yellow, its hot core, and settled dust (`tools/artgen/redraw/eaves_kit.py`: DAY, DUST).
const DAY: (f32, f32, f32) = (0.973, 0.91, 0.675);
const HOT: (f32, f32, f32) = (1.0, 0.984, 0.886);
const INK: (f32, f32, f32) = (0.16, 0.13, 0.2);
/// What is further than this from the player is neither drawn nor heard.
const VIEW_X: f32 = 380.0;
const VIEW_Y: f32 = 240.0;
const HEAR: f32 = 260.0;
/// A beam leans to the right: px a px of height, and at most to either side of where it really falls.
const LEAN: f32 = 0.22;
const MOST_LEAN: f32 = 7.0;
/// Past its ends a light fades over so many px.
const FADE: f32 = 22.0;
/// How far a shaft can be seen to come from above where it falls (px).
const ABOVE: f32 = 10.0 * TILE;
/// Dust gathers over this long when a light comes. (It bears from the first moment.)
const GATHERS: f32 = 0.24;
/// A light fades in and out over this long.
const FADES: f32 = 0.3;
/// Tiles of light for each mote.
const TILES_PER_MOTE: f32 = 3.2;
const MOST_MOTES: f32 = 60.0;
/// A struck lamp wobbles for so long (s), and blows on it closer together than the second number are one.
const WOBBLES: f32 = 0.3;
const BLOW_GAP: f32 = 0.1;
/// Seconds between two warnings that a light is going.
const QUIET: f32 = 1.2;

fn tint(c: (f32, f32, f32), a: f32) -> Color {
    Color::from_rgba(c.0, c.1, c.2, a)
}

/// The looks of a cell of dust: rows of the sheet `dust_ledge`.
const LOOKS: [&str; 6] = [
    "unlit",
    "solid",
    "crumble_1",
    "crumble_2",
    "crumble_3",
    "crumble_4",
];

/// How dust looks that bears for `left` s yet and has done so for `since` (an index of [`LOOKS`]).
fn look(left: f32, since: f32) -> u8 {
    if left <= 0.0 {
        0
    } else if left < WARN {
        2 + (((WARN - left) / WARN * 4.0) as u8).min(3)
    } else if since < GATHERS {
        5 - ((since / GATHERS * 3.0) as u8).min(2)
    } else {
        1
    }
}

/// What the daylight did this tick, to be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    On,
    Going,
    Woke,
    Out,
    Capped,
    /// We struck the cap of this lamp.
    Struck(usize),
}

/// One light as it is drawn.
#[derive(Debug, Clone, Copy)]
struct Beam {
    area: Rect,
    /// How far up it can be seen to come from.
    top: f32,
    /// 0 gone .. 1 there.
    on: f32,
    /// Share of [`WARN`] gone by before it goes, or before it comes.
    going: f32,
    coming: f32,
    /// A lamp's: where its flame is.
    flame: Option<V2>,
}

/// The four corners of a light between the heights `y0` and `y1`: it leans, but never by more than
/// [`MOST_LEAN`] from where it really falls.
fn corners(a: &Rect, y0: f32, y1: f32) -> [Vector2; 4] {
    let mid = a.pos.y + a.size.y / 2.0;
    let k = LEAN.min(MOST_LEAN / (a.size.y / 2.0).max(1.0));
    let off = |y: f32| (mid - y) * k;
    let (x0, x1) = (a.pos.x, a.pos.x + a.size.x);
    [
        Vector2::new(x0 + off(y0), y0),
        Vector2::new(x1 + off(y0), y0),
        Vector2::new(x1 + off(y1), y1),
        Vector2::new(x0 + off(y1), y1),
    ]
}

/// The lights.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct DayBeams {
    base: Base<Node2D>,
    beams: Vec<Beam>,
    view: Rect,
    /// How far the motes have drifted (s).
    drift: f64,
    /// Share of the motes that is drawn.
    motes: f32,
    /// High contrast: brighter, thicker edges.
    clear: bool,
}

#[godot_api]
impl INode2D for DayBeams {
    fn draw(&mut self) {
        let beams = std::mem::take(&mut self.beams);
        let (view, drift, motes, clear) = (self.view, self.drift, self.motes, self.clear);
        let mut b = self.base_mut();
        for l in beams.iter().filter(|l| l.area.grown().intersects(&view)) {
            draw_beam(&mut b, l, drift, clear);
            if l.on > 0.3 && motes > 0.0 {
                draw_motes(&mut b, l, &view, drift, motes);
            }
        }
        drop(b);
        self.beams = beams;
    }
}

impl DayBeams {
    /// One light that no zone file knows: where it falls and how bright (`nodes/morning.rs`).
    pub(super) fn show_one(&mut self, light: Option<(Rect, f32)>, dt: f32) {
        self.beams.clear();
        if let Some((area, on)) = light {
            self.beams.push(Beam {
                area,
                top: area.pos.y,
                on,
                going: 0.0,
                coming: 0.0,
                flame: None,
            });
            self.view = area.grown();
        }
        self.drift += f64::from(dt);
        self.motes = super::prefs::particles();
        self.clear = super::prefs::high_contrast();
        self.base_mut().queue_redraw();
    }
}

/// Warm pools of light along a light that falls on `a`, `on` of it there.
pub(super) fn pools(a: &Rect, on: f32) -> impl Iterator<Item = Source> + use<> {
    let a = *a;
    let day = Color::from_rgba(DAY.0, DAY.1, DAY.2, 1.0);
    let n = (a.size.x / 150.0).ceil().max(1.0);
    let size = if a.size.x > 96.0 {
        LightSize::Large
    } else {
        LightSize::Medium
    };
    (0..n as u32).map(move |k| {
        let at = Vector2::new(
            a.pos.x + a.size.x * (k as f32 + 0.5) / n,
            a.pos.y + a.size.y * 0.72,
        );
        Source::new(at, day, 0.4 * on, size).halo(0.0)
    })
}

/// A rectangle with room for its lean and what shows above it.
trait Grown {
    fn grown(&self) -> Rect;
}

impl Grown for Rect {
    fn grown(&self) -> Rect {
        Rect::new(
            self.pos.x - 24.0,
            self.pos.y - ABOVE,
            self.size.x + 48.0 + ABOVE * LEAN,
            self.size.y + ABOVE,
        )
    }
}

fn quad(b: &mut Gd<Node2D>, c: [Vector2; 4], top: Color, foot: Color) {
    let pts = PackedVector2Array::from(c);
    let cols = PackedColorArray::from([top, top, foot, foot]);
    b.draw_polygon(&pts, &cols);
}

fn draw_beam(b: &mut Gd<Node2D>, l: &Beam, drift: f64, clear: bool) {
    let a = &l.area;
    let (y0, y1) = (a.pos.y, a.pos.y + a.size.y);
    let [tl, tr, br, bl] = corners(a, y0, y1);
    let thick = if clear { 2.0 } else { 1.0 };
    if l.on > 0.01 {
        // (Going, it pales and its edges break into dashes.)
        let k = l.on * (1.0 - 0.45 * l.going);
        if let Some(f) = l.flame {
            // From the flame to where it falls.
            let inside = f.x > a.pos.x && f.x < a.pos.x + a.size.x;
            if !inside {
                let (n0, n1) = if f.x <= a.pos.x { (tl, bl) } else { (tr, br) };
                let pts = PackedVector2Array::from([gv(f), n0, n1]);
                let cols = PackedColorArray::from([
                    tint(HOT, 0.34 * k),
                    tint(DAY, 0.16 * k),
                    tint(DAY, 0.16 * k),
                ]);
                b.draw_polygon(&pts, &cols);
            }
        } else if l.top < y0 {
            // What of it is seen above: it comes from a slit up there.
            let up = corners(a, l.top, y0);
            quad(b, up, tint(DAY, 0.0), tint(DAY, 0.17 * k));
        }
        quad(
            b,
            [tl, tr, br, bl],
            tint(DAY, 0.24 * k),
            tint(DAY, 0.38 * k),
        );
        // It doesn't stop in the air as if cut off: below, and over a lamp's, it fades.
        let foot = corners(a, y1, y1 + FADE);
        quad(b, foot, tint(DAY, 0.3 * k), tint(DAY, 0.0));
        if l.flame.is_some() {
            let head = corners(a, y0 - FADE, y0);
            quad(b, head, tint(DAY, 0.0), tint(DAY, 0.24 * k));
        }
        // Brighter stripes in it, as the slit has splinters.
        let wide = a.size.x;
        for i in 0..((wide / 40.0).ceil() as u32).clamp(2, 14) {
            let h = |n: u32| f32::from((mix(i * 7 + n + a.size.y as u32) & 0xff) as u8) / 255.0;
            let sway = ((drift * 0.12 + f64::from(h(3)) * 6.0).sin() * 0.02) as f32;
            let w = 0.02 + 0.05 * h(1);
            let x = (h(2) + sway).clamp(0.0, 1.0 - w);
            let at = |u: f32, p: Vector2, q: Vector2| p + (q - p) * u;
            let c = [
                at(x, tl, tr),
                at(x + w, tl, tr),
                at(x + w, bl, br),
                at(x, bl, br),
            ];
            quad(b, c, tint(HOT, 0.05 * k), tint(HOT, 0.16 * k));
        }
        let edge = tint(HOT, if clear { 1.0 } else { 0.85 } * l.on);
        let rim = tint(INK, if clear { 0.9 } else { 0.3 } * l.on);
        for (p, q, out) in [(tl, bl, -1.0), (tr, br, 1.0)] {
            // (A thin dark line outside it: up here the air itself is bright.)
            let off = Vector2::new(out * thick, 0.0);
            b.draw_line_ex(p + off, q + off, rim).width(thick).done();
            if l.going > 0.0 {
                dashes(
                    b,
                    p,
                    q,
                    5.0 - 2.0 * l.going,
                    3.0 + 6.0 * l.going,
                    edge,
                    thick,
                );
            } else {
                b.draw_line_ex(p, q, edge).width(thick).done();
            }
        }
        return;
    }
    if l.flame.is_some() {
        return;
    }
    // Shut: a few dashes where it will fall; before it opens a sliver of it grows in the middle.
    let faint = tint(DAY, if clear { 0.7 } else { 0.34 });
    for (p, q) in [(tl, bl), (tr, br)] {
        dashes(b, p, q, 3.0, 9.0, faint, thick);
    }
    if l.coming > 0.0 {
        let half = 0.02 + 0.2 * l.coming;
        let at = |u: f32, p: Vector2, q: Vector2| p + (q - p) * u;
        let c = [
            at(0.5 - half, tl, tr),
            at(0.5 + half, tl, tr),
            at(0.5 + half, bl, br),
            at(0.5 - half, bl, br),
        ];
        let k = 0.1 + 0.14 * l.coming;
        quad(b, c, tint(DAY, k * 0.6), tint(DAY, k));
    }
}

fn dashes(b: &mut Gd<Node2D>, p: Vector2, q: Vector2, on: f32, off: f32, c: Color, w: f32) {
    let long = (q - p).length();
    let step = (q - p) / long.max(1.0);
    let mut at = 0.0;
    while at < long {
        let end = (at + on).min(long);
        b.draw_line_ex(p + step * at, p + step * end, c)
            .width(w)
            .done();
        at += on + off;
    }
}

/// Dust turning in a light: slow, each with its own little circle, bright when it faces us.
fn draw_motes(b: &mut Gd<Node2D>, l: &Beam, view: &Rect, drift: f64, share: f32) {
    let a = &l.area;
    let many = (a.size.x * a.size.y / (TILE * TILE) / TILES_PER_MOTE).clamp(5.0, MOST_MOTES);
    let k = LEAN.min(MOST_LEAN / (a.size.y / 2.0).max(1.0));
    for i in 0..(many * share).round() as u32 {
        let h = |n: u32| (mix(i * 13 + n) & 0xffff) as f32 / 65_536.0;
        let t = drift * f64::from(0.5 + 0.8 * h(1)) + f64::from(h(2)) * 40.0;
        let (sin, cos) = t.sin_cos();
        // (They sink through it as slowly as dust does.)
        let v = (f64::from(h(3)) + drift * f64::from(0.012 + 0.012 * h(4))).rem_euclid(1.0) as f32;
        let y = a.pos.y + v * a.size.y + sin as f32 * 4.0;
        let lean = (a.pos.y + a.size.y / 2.0 - y) * k;
        let x = a.pos.x + 3.0 + h(5) * (a.size.x - 6.0) + cos as f32 * 5.0;
        let x = x.clamp(a.pos.x + 1.0, a.pos.x + a.size.x - 2.0) + lean;
        let p = V2::new(x.round(), y.round());
        if !view.contains(p) || y < a.pos.y || y > a.pos.y + a.size.y - 2.0 {
            continue;
        }
        let ends = (v.min(1.0 - v) * 8.0).min(1.0);
        let turned = 0.45 + 0.55 * (t * 0.7).sin().abs() as f32;
        let size = if h(6) > 0.72 { 2.0 } else { 1.0 };
        let c = tint(HOT, turned * ends * l.on);
        b.draw_rect(Rect2::new(gv(p), Vector2::new(size, size)), c);
    }
}

/// One cell of ledge as it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    x: i32,
    y: i32,
    look: u8,
    /// Which part of a ledge: left end, middle, right end, single.
    part: u8,
}

/// The dust.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct DustLedges {
    base: Base<Node2D>,
    cells: Vec<Cell>,
    sheet: Option<Gd<Texture2D>>,
    /// Row of the sheet for each of [`LOOKS`].
    rows: [i32; 6],
    clear: bool,
}

#[godot_api]
impl INode2D for DustLedges {
    fn draw(&mut self) {
        let cells = std::mem::take(&mut self.cells);
        let (sheet, rows, clear) = (self.sheet.clone(), self.rows, self.clear);
        let mut b = self.base_mut();
        let one = Vector2::new(TILE, TILE);
        for c in &cells {
            let at = Vector2::new(c.x as f32 * TILE, c.y as f32 * TILE);
            if let Some(tex) = &sheet {
                let from = Vector2::new(f32::from(c.part), rows[usize::from(c.look)] as f32);
                let from = Rect2::new(from * TILE, one);
                b.draw_texture_rect_region(tex, Rect2::new(at, one), from);
            } else {
                // (No sheet: a slab, a slab with gaps, dots.)
                let wide = match c.look {
                    0 => 2.0,
                    1 => 16.0,
                    n => 14.0 - 2.0 * f32::from(n),
                };
                let deep = if c.look == 0 { 1.0 } else { 5.0 };
                let r = Rect2::new(at, Vector2::new(wide, deep));
                b.draw_rect(r, tint(HOT, 0.9));
            }
            if clear {
                // High contrast: a dark line under what bears, a firm dot where nothing does.
                let (r, k) = if c.look == 0 {
                    (
                        Rect2::new(at + Vector2::new(6.0, 0.0), Vector2::new(4.0, 2.0)),
                        HOT,
                    )
                } else {
                    (
                        Rect2::new(at + Vector2::new(0.0, -1.0), Vector2::new(TILE, 1.0)),
                        INK,
                    )
                };
                b.draw_rect(r, tint(k, 1.0));
            }
        }
        drop(b);
        self.cells = cells;
    }
}

/// What a lamp shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flame {
    Cold,
    Lit,
    Gutters,
    Capped,
}

fn flame(s: LampState) -> Flame {
    match s {
        LampState::Cold => Flame::Cold,
        LampState::Burning { left, held } if !held && left < WARN => Flame::Gutters,
        LampState::Burning { .. } => Flame::Lit,
        LampState::Capped { .. } => Flame::Capped,
    }
}

struct LampNode {
    sprite: Option<SheetSprite>,
    node: Gd<Node2D>,
    shows: Flame,
    /// A blow is in it (it counts once).
    struck: bool,
    /// It wobbles from a blow (s).
    wobble: f32,
}

/// The daylight of a zone in play.
pub struct DaylightBody {
    pub day: Daylight,
    beams: Gd<DayBeams>,
    ledges: Gd<DustLedges>,
    /// Per cell of dust: what bears on it, and whether it does; for how long (s).
    shapes: Vec<(Gd<CollisionShape2D>, bool)>,
    since: Vec<f32>,
    cells: Vec<Cell>,
    lamps: Vec<LampNode>,
    /// Per light: 0..1 there, whether it was open, whether its going was told.
    lights: Vec<(f32, bool, bool)>,
    tops: Vec<f32>,
    drift: f64,
    quiet: f32,
    /// The dust under our player was going.
    under: bool,
    begun: bool,
}

/// Seconds until light `l` opens (clocked ones that are shut).
fn opens_in(l: &Light, clock: f64) -> f32 {
    match l.way {
        Way::Clocked { period, phase, .. } => (period - (clock + phase).rem_euclid(period)) as f32,
        _ => f32::INFINITY,
    }
}

impl DaylightBody {
    /// `None`: the zone has no daylight.
    pub fn new(zone: &ZoneDef, parent: &mut Gd<Node2D>) -> Option<Self> {
        let day = Daylight::new(zone);
        if day.is_empty() {
            return None;
        }
        let mut beams = DayBeams::new_alloc();
        beams.set_name("DayBeams");
        beams.set_z_index(z::DECOR + 1);
        beams.set_material(&super::lighting::unshaded_material());
        parent.add_child(&beams);
        let mut ledges = DustLedges::new_alloc();
        ledges.set_name("DustLedges");
        ledges.set_z_index(z::PROPS);
        ledges.set_material(&super::lighting::unshaded_material());
        if let Some(d) = manifest(PROPS_MANIFEST).get("dust_ledge") {
            let mut l = ledges.bind_mut();
            l.sheet = texture(&d.sheet);
            l.rows = LOOKS.map(|n| d.animations.get(n).map_or(0, |a| a.row as i32));
        }
        parent.add_child(&ledges);
        let mut shapes = Vec::new();
        for c in day.dust() {
            let mut shape = super::props::rect_shape([0.0, 0.0, 16.0, 6.0], [8.0, 0.0]);
            shape.set_one_way_collision(true);
            shape.set_disabled(true);
            let mut body = StaticBody2D::new_alloc();
            // (Only players stand on it: nothing else looks for this layer.)
            body.set_collision_layer(layers::DUST);
            body.set_collision_mask(0);
            body.set_position(Vector2::new(
                (c.cell.0 as f32 + 0.5) * TILE,
                c.cell.1 as f32 * TILE,
            ));
            body.add_child(&shape);
            ledges.add_child(&body);
            shapes.push((shape, false));
        }
        let lamps = day.lamps().iter().map(|l| {
            let mut node = Node2D::new_alloc();
            node.set_name(&l.id.replace('/', "_"));
            node.set_z_index(z::PROPS);
            node.set_position(gv(l.at));
            let sprite = SheetSprite::new(PROPS_MANIFEST, "wakelamp", "cold");
            if let Some(s) = &sprite {
                // (Its own flame would bleach it.)
                node.set_material(&super::lighting::unshaded_material());
                s.sprite.clone().set_use_parent_material(true);
                node.add_child(&s.sprite);
            }
            parent.add_child(&node);
            LampNode {
                sprite,
                node,
                shows: Flame::Cold,
                struck: false,
                wobble: 0.0,
            }
        });
        let lamps = lamps.collect();
        // How far up each shaft is seen: to the first rock over its middle.
        let tops = day.lights().iter().map(|l| {
            let a = &l.area;
            let x = ((a.pos.x + a.size.x / 2.0) / TILE).floor() as i32;
            let y = (a.pos.y / TILE).round() as i32;
            let free = (1..=(ABOVE / TILE) as i32).take_while(|d| !zone.looks_solid(x, y - d));
            a.pos.y - free.count() as f32 * TILE
        });
        let tops = tops.collect();
        let n = day.lights().len();
        Some(Self {
            since: vec![0.0; day.dust().len()],
            cells: Vec::with_capacity(day.dust().len()),
            lights: vec![(0.0, false, false); n],
            tops,
            shapes,
            lamps,
            beams,
            ledges,
            day,
            drift: 0.0,
            quiet: 0.0,
            under: false,
            begun: false,
        })
    }

    /// Follows the clock, our own player and the zone's word. `each` hears what happens near the player.
    pub fn tick(
        &mut self,
        dt: f32,
        clock: f64,
        feet: V2,
        blows: &Blows,
        wide: bool,
        mut each: impl FnMut(Turn, V2),
    ) {
        // (We wake a lamp at once; that somebody else is at one the zone tells.)
        self.day.tick(dt, clock, |l| l.wakes(feet));
        self.quiet = (self.quiet - dt).max(0.0);
        let first = !std::mem::replace(&mut self.begun, true);
        self.stand(dt, first);
        self.tick_lamps(dt, feet, blows, first, &mut each);
        self.tick_lights(dt, clock, feet, first, &mut each);
        // What we stand on ourselves.
        let left = self.day.bears(feet);
        let going = left.is_some_and(|l| l < WARN);
        if going && !std::mem::replace(&mut self.under, going) && self.quiet <= 0.0 {
            self.quiet = QUIET;
            each(Turn::Going, feet);
        }
        self.under = going;
        self.show(dt, clock, feet, wide);
    }

    /// Which dust bears, and how it looks.
    fn stand(&mut self, dt: f32, first: bool) {
        self.cells.clear();
        for (i, c) in self.day.dust().iter().enumerate() {
            let left = self.day.left(c);
            let firm = left > 0.0;
            let (shape, was) = &mut self.shapes[i];
            if *was != firm {
                *was = firm;
                self.since[i] = if first { 1.0 } else { 0.0 };
                shape.set_deferred("disabled", &(!firm).to_variant());
            } else {
                self.since[i] += dt;
            }
            self.cells.push(Cell {
                x: c.cell.0,
                y: c.cell.1,
                look: look(left, self.since[i]),
                part: 0,
            });
        }
        // (By row, then column: neighbours are neighbours.)
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            let joins = |o: Option<&Cell>, dx: i32| {
                o.is_some_and(|o| (o.x, o.y) == (c.x + dx, c.y) && (o.look == 0) == (c.look == 0))
            };
            let l = joins(i.checked_sub(1).and_then(|i| self.cells.get(i)), -1);
            let r = joins(self.cells.get(i + 1), 1);
            self.cells[i].part = match (l, r) {
                (false, true) => 0,
                (true, true) => 1,
                (true, false) => 2,
                (false, false) => 3,
            };
        }
    }

    fn tick_lamps(
        &mut self,
        dt: f32,
        feet: V2,
        blows: &Blows,
        first: bool,
        each: &mut impl FnMut(Turn, V2),
    ) {
        for (i, n) in self.lamps.iter_mut().enumerate() {
            let l = &self.day.lamps()[i];
            let hears = |p: V2| (p.x - feet.x).abs() < HEAR && (p.y - feet.y).abs() < HEAR;
            let now = flame(l.state());
            let was = std::mem::replace(&mut n.shows, now);
            if now != was {
                let turn = match (was, now) {
                    (_, Flame::Capped) => Some(Turn::Capped),
                    (Flame::Cold | Flame::Capped, Flame::Lit) => Some(Turn::Woke),
                    (Flame::Lit | Flame::Gutters, Flame::Cold) => Some(Turn::Out),
                    // (Whoever stands on its dust is told by that.)
                    (Flame::Lit, Flame::Gutters) if self.quiet <= 0.0 => {
                        self.quiet = QUIET;
                        Some(Turn::Going)
                    }
                    _ => None,
                };
                if let Some(t) = turn.filter(|_| !first && hears(l.at)) {
                    each(t, l.at - V2::new(0.0, 26.0));
                }
            }
            let hit = l.capped() && blows.breaks(&l.head());
            if hit && !n.struck && n.wobble <= WOBBLES - BLOW_GAP {
                n.wobble = WOBBLES;
                each(Turn::Struck(i), l.at - V2::new(0.0, 26.0));
            }
            n.struck = hit;
            if let Some(s) = &mut n.sprite {
                s.play(match now {
                    Flame::Cold => "cold",
                    Flame::Lit => "lit",
                    Flame::Gutters => "gutter",
                    Flame::Capped => "capped",
                });
                // (Without ambient motion the flame stands still.)
                if super::prefs::ambient() {
                    s.advance(dt);
                }
            }
            if n.wobble > 0.0 {
                n.wobble = (n.wobble - dt).max(0.0);
                let lean = super::prefs::still((n.wobble * 40.0).sin() * n.wobble * 0.5, 0.0);
                n.node.set_rotation(lean);
            }
        }
    }

    fn tick_lights(
        &mut self,
        dt: f32,
        clock: f64,
        feet: V2,
        first: bool,
        each: &mut impl FnMut(Turn, V2),
    ) {
        for (i, l) in self.day.lights().iter().enumerate() {
            let left = self.day.light_left(i);
            let (on, was, told) = &mut self.lights[i];
            let open = left > 0.0;
            let to = f32::from(u8::from(open));
            *on = if first {
                to
            } else {
                *on + (to - *on).clamp(-dt / FADES, dt / FADES)
            };
            let changed = std::mem::replace(was, open) != open;
            if !matches!(l.way, Way::Clocked { .. }) {
                continue;
            }
            let at = l.area_at(clock).nearest(feet);
            let near = (at.x - feet.x).abs() < HEAR && (at.y - feet.y).abs() < HEAR && !first;
            if changed && open && near {
                each(Turn::On, at);
            }
            let going = open && left < WARN;
            if going && !std::mem::replace(told, going) && near && self.quiet <= 0.0 {
                self.quiet = QUIET;
                each(Turn::Going, at);
            }
            *told = going;
        }
    }

    fn show(&mut self, dt: f32, clock: f64, feet: V2, wide: bool) {
        let clear = super::prefs::high_contrast();
        {
            let mut l = self.ledges.bind_mut();
            if l.cells != self.cells || l.clear != clear {
                l.cells.clone_from(&self.cells);
                l.clear = clear;
                l.base_mut().queue_redraw();
            }
        }
        let view = if wide {
            Rect::new(-1e5, -1e5, 2e5, 2e5)
        } else {
            Rect::new(feet.x - VIEW_X, feet.y - VIEW_Y, VIEW_X * 2.0, VIEW_Y * 2.0)
        };
        let ambient = super::prefs::ambient();
        if ambient {
            self.drift += f64::from(dt);
        }
        let mut b = self.beams.bind_mut();
        b.beams.clear();
        for (i, l) in self.day.lights().iter().enumerate() {
            let area = l.area_at(clock);
            if !area.grown().intersects(&view) {
                continue;
            }
            let left = self.day.light_left(i);
            let (coming, going) = if left > 0.0 {
                (0.0, (1.0 - left / WARN).clamp(0.0, 1.0))
            } else {
                ((1.0 - opens_in(l, clock) / WARN).clamp(0.0, 1.0), 1.0)
            };
            b.beams.push(Beam {
                area,
                top: self.tops[i],
                on: self.lights[i].0,
                going,
                coming,
                flame: match l.way {
                    Way::Lamp(n) => Some(self.day.lamps()[n].at - V2::new(0.0, 26.0)),
                    _ => None,
                },
            });
        }
        b.view = view;
        b.drift = self.drift;
        b.motes = super::prefs::particles();
        b.clear = clear;
        b.base_mut().queue_redraw();
    }

    /// The zone said how lamp `id` stands. `false`: there is none.
    pub fn hears(&mut self, id: &str, word: u8) -> bool {
        let Some(i) = self.day.lamp(id) else {
            return false;
        };
        self.day.lamps_mut()[i].hears(word);
        true
    }

    /// Dust that bears just now, a few steps from `feet`.
    pub fn dust_near(&self, feet: V2) -> bool {
        self.cells.iter().filter(|c| c.look > 0).any(|c| {
            let at = V2::new((c.x as f32 + 0.5) * TILE, c.y as f32 * TILE);
            (at.x - feet.x).abs() < 90.0 && (at.y - feet.y).abs() < 70.0
        })
    }

    /// The lights that are there, for the zone's own light: warm pools along each.
    pub fn sources(&self) -> impl Iterator<Item = Source> + '_ {
        let clock = self.day.clock();
        let all = self.day.lights().iter().zip(&self.lights).enumerate();
        let lit = all.filter(|(_, (_, l))| l.0 > 0.05);
        let day = Color::from_rgba(DAY.0, DAY.1, DAY.2, 1.0);
        let pools = lit.flat_map(move |(_, (l, (on, ..)))| pools(&l.area_at(clock), *on));
        let flames = self
            .lamps
            .iter()
            .zip(self.day.lamps())
            .filter_map(move |(n, l)| {
                let energy = match n.shows {
                    Flame::Lit => 0.95,
                    Flame::Gutters => 0.45,
                    _ => return None,
                };
                let at = gv(l.at - V2::new(0.0, 26.0));
                Some(Source::new(at, day, energy, LightSize::Medium).flicker(0.05))
            });
        pools.chain(flames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dust_shows_whether_it_bears() {
        assert_eq!((look(0.0, 9.0), look(9.0, 9.0)), (0, 1));
        assert_eq!(look(f32::INFINITY, 0.3), 1);
        // The last of it in four steps, and gathering the other way round.
        let going: Vec<u8> = (1..=16)
            .rev()
            .map(|t| look(t as f32 / 10.0 - 0.05, 9.0))
            .collect();
        assert!(
            going.is_sorted() && going[0] == 2 && going[15] == 5,
            "{going:?}"
        );
        let coming: Vec<u8> = (0..12).map(|t| look(9.0, t as f32 * 0.02)).collect();
        assert!(
            coming.iter().rev().is_sorted() && coming[0] == 5,
            "{coming:?}"
        );
        // Whatever bears looks like something.
        assert!((1..400).all(|t| look(t as f32 / 100.0, 1.0) > 0));
    }

    #[test]
    fn a_beam_leans_but_stays_where_it_falls() {
        for h in [32.0, 96.0, 320.0] {
            let a = Rect::new(100.0, 50.0, 64.0, h);
            let c = corners(&a, 50.0, 50.0 + h);
            assert!(c[0].x > c[3].x + 3.0, "it leans to the right");
            for (p, x) in [(c[0], 100.0), (c[1], 164.0), (c[2], 164.0), (c[3], 100.0)] {
                assert!((p.x - x).abs() <= MOST_LEAN + 0.01, "{p:?}");
            }
        }
    }
}
