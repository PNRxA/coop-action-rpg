//! The Dead Mile on the screen (docs/LAMP_CART.md): Patience, put together from her pieces at every frame, what stands along the road,
//! what is carried, and the dark with its edge. Pieces and the places on her: `assets/haul/haul.json`.

use std::collections::HashMap;

use coop_protocol::HaulSnap;
use coop_sim::haul::road::{self, SpanKind, What, WorkKind};
use coop_sim::haul::run::{Load, Stage};
use coop_sim::haul::{self, Lamp, Road};
use godot::classes::{
    AnimatableBody2D, CollisionShape2D, ColorRect, FileAccess, Node2D, RectangleShape2D,
    ShaderMaterial, Sprite2D,
};
use godot::prelude::*;
use serde::Deserialize;

use super::lighting::{LightSize, Source, soft_material, unshaded_material};
use super::{gv, prefs};
use crate::logic::math::V2;

const MANIFEST: &str = "res://assets/haul/haul.json";
const Z_BEHIND: i32 = -2;
const Z_CART: i32 = -1;
const Z_CARRIED: i32 = 2;
const Z_DARK: i32 = 6;
/// What is to be seen in the dark all the same.
pub const OVER_DARK: i32 = Z_DARK + 1;
/// What the shader takes.
const LIGHTS: usize = 24;
/// Wisps on either side of the light.
const WISPS: usize = 7;
/// The grille hangs so high over the road when it is down: people pass under it, the lamp doesn't. So far it goes up.
const GRILLE: f32 = 36.0;
const GRILLE_UP: f32 = 66.0;

#[derive(Debug, Clone, Deserialize)]
struct PieceDef {
    file: String,
    cell: [f32; 2],
    anchor: [f32; 2],
    frames: i32,
    cols: i32,
    names: Vec<String>,
    glow: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Points {
    big: [f32; 2],
    small: [f32; 2],
    radius: [f32; 2],
    bell: HashMap<String, [f32; 2]>,
    lamp: HashMap<String, [f32; 2]>,
    flame: [f32; 2],
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    pieces: HashMap<String, PieceDef>,
    points: Points,
}

struct Piece {
    sprite: Gd<Sprite2D>,
    glow: Option<Gd<Sprite2D>>,
    names: Vec<String>,
    /// Its offset as it is drawn, and turned round.
    offsets: [f32; 2],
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
    fn new(m: &Manifest, name: &str, z: i32, parent: &mut Gd<Node2D>) -> Option<Self> {
        let Some(d) = m.pieces.get(name) else {
            godot_error!("[haul] no piece `{name}`");
            return None;
        };
        let mut sprite = sprite_of(d, &d.file)?;
        sprite.set_material(&soft_material());
        sprite.set_z_index(z);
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
            offsets: [-d.anchor[0], d.anchor[0] - d.cell[0]],
        })
    }

    /// Shows `name` with its point at `p`.
    fn set(&mut self, name: &str, p: V2) {
        self.sprite.set_position(gv(p).round());
        let Some(i) = self.names.iter().position(|n| n == name) else {
            return;
        };
        let i = i as i32;
        if self.sprite.get_frame() != i {
            self.sprite.set_frame(i);
            if let Some(g) = &mut self.glow {
                g.set_frame(i);
            }
        }
        self.show(true);
    }

    fn show(&mut self, on: bool) {
        if self.sprite.is_visible() != on {
            self.sprite.set_visible(on);
        }
    }

    fn flip(&mut self, on: bool) {
        if self.sprite.is_flipped_h() == on {
            return;
        }
        let y = self.sprite.get_offset().y;
        let x = self.offsets[usize::from(on)];
        for s in [Some(&mut self.sprite), self.glow.as_mut()]
            .into_iter()
            .flatten()
        {
            s.set_flip_h(on);
            s.set_offset(Vector2::new(x, y));
        }
    }
}

/// Something to stand on that isn't in the level: the cage's floor, planks over a hole.
struct Floor {
    body: Gd<AnimatableBody2D>,
    shape: Gd<CollisionShape2D>,
}

impl Floor {
    fn new(half: f32, parent: &mut Gd<Node2D>) -> Self {
        let mut body = AnimatableBody2D::new_alloc();
        body.set_collision_layer(super::layers::WORLD);
        body.set_collision_mask(0);
        body.set_sync_to_physics(true);
        let mut shape = CollisionShape2D::new_alloc();
        let mut r = RectangleShape2D::new_gd();
        r.set_size(Vector2::new(half * 2.0, 6.0));
        shape.set_shape(&r);
        shape.set_position(Vector2::new(0.0, 3.0));
        shape.set_one_way_collision(true);
        shape.set_disabled(true);
        body.add_child(&shape);
        parent.add_child(&body);
        Self { body, shape }
    }

    fn set(&mut self, at: Option<V2>) {
        if let Some(p) = at {
            self.body.set_position(gv(p).round());
        }
        if self.shape.is_disabled() != at.is_none() {
            self.shape.set_disabled(at.is_none());
        }
    }
}

/// Somebody who carries something, as they are on this screen.
#[derive(Debug, Clone, Copy)]
pub struct Bearer {
    pub load: u8,
    pub feet: V2,
    pub facing: f32,
}

/// How full our own wick is, and where we are (`None`: nothing to show).
pub type Wick = Option<(f32, V2)>;

pub struct HaulView {
    m: Manifest,
    cart: [Option<Piece>; 5],
    lamp: Option<Piece>,
    bell: Option<Piece>,
    cage: Option<Piece>,
    chains: Vec<Piece>,
    spots: Vec<(Option<Piece>, Load)>,
    works: Vec<(Option<Piece>, WorkKind)>,
    lamps: Vec<Option<Piece>>,
    /// By stop: a grille and its jambs, planks, a door of dark.
    grilles: Vec<(usize, Option<Piece>, [Option<Piece>; 2])>,
    planks: Vec<(usize, Vec<Piece>, Floor)>,
    doors: Vec<(usize, Option<Piece>, f32)>,
    end: Option<Piece>,
    loads: Vec<(Option<Piece>, Option<Piece>)>,
    wisps: Vec<Piece>,
    eyes: Vec<Piece>,
    cage_floor: Floor,
    dark: Gd<ColorRect>,
    dark_mat: Gd<ShaderMaterial>,
    wick: [Gd<ColorRect>; 3],
    clock: f32,
    ring_t: f32,
    lift_was: f32,
    power: f32,
    /// The light as it is shown: it grows and shrinks over a moment.
    reach: f32,
}

fn manifest() -> Option<Manifest> {
    let text = FileAccess::get_file_as_string(MANIFEST).to_string();
    serde_json::from_str(&text)
        .inspect_err(|e| godot_error!("[haul] {MANIFEST}: {e}"))
        .ok()
}

fn rect(parent: &mut Gd<Node2D>, z: i32, c: Color) -> Gd<ColorRect> {
    let mut r = ColorRect::new_alloc();
    r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    r.set_material(&unshaded_material());
    r.set_color(c);
    r.set_z_index(z);
    r.set_visible(false);
    parent.add_child(&r);
    r
}

impl HaulView {
    pub fn new(root: &mut Gd<Node2D>, road: &Road) -> Option<Self> {
        let m = manifest()?;
        let mut stands = |name: &str, z: i32| Piece::new(&m, name, z, root);
        // (From the back to the front.)
        let chains = (0..36)
            .filter_map(|_| stands("chain", Z_BEHIND))
            .collect::<Vec<_>>();
        let grilles = (road.stops.iter().enumerate())
            .filter(|s| s.1.what == What::Gate)
            .map(|(i, _)| {
                let jambs = [stands("jamb", Z_BEHIND), stands("jamb", Z_BEHIND)];
                (i, stands("grille", Z_BEHIND), jambs)
            })
            .collect();
        let works = (road.works.iter())
            .map(|w| {
                let name = match w.kind {
                    WorkKind::Shutter => "shutter",
                    _ => "winch",
                };
                (stands(name, Z_BEHIND), w.kind)
            })
            .collect();
        let lamps = road.lamps.iter().map(|_| stands("waylamp", Z_BEHIND));
        let lamps = lamps.collect();
        let end = stands("end_lamp", Z_BEHIND);
        let spots = (road.spots.iter())
            .map(|s| {
                let name = if s.load == Load::Can { "cask" } else { "pile" };
                (stands(name, Z_BEHIND), s.load)
            })
            .collect();
        let cage = stands("cage", Z_CART);
        let cart = [
            stands("wheel_far", Z_CART),
            stands("wheel_far", Z_CART),
            None,
            None,
            None,
        ];
        let lamp = stands("lamp", Z_CART);
        let [far_a, far_b, ..] = cart;
        let cart = [
            far_a,
            far_b,
            stands("body", Z_CART),
            stands("wheel_big", Z_CART),
            stands("wheel_small", Z_CART),
        ];
        let bell = stands("bell", Z_CART);
        let doors = (road.stops.iter().enumerate())
            .filter(|s| s.1.what == What::Lamps)
            .map(|(i, _)| (i, stands("door", Z_CARRIED), 1.0))
            .collect();
        let wisps = (0..WISPS * 2)
            .filter_map(|_| stands("wisp", Z_DARK + 1))
            .collect();
        let eyes = (0..3).filter_map(|_| stands("eyes", Z_DARK + 1)).collect();
        let planks = (road.stops.iter().enumerate())
            .filter(|s| s.1.what == What::Planks)
            .map(|(i, _)| {
                let all = (0..3).filter_map(|_| Piece::new(&m, "laid", Z_BEHIND, root));
                let all = all.collect();
                (i, all, Floor::new(46.0, root))
            })
            .collect();
        // (Two rails over every hole that she crosses: nobody can stand on them.)
        for x in &road.rails {
            if let Some(mut p) = Piece::new(&m, "laid", Z_BEHIND, root) {
                p.set("0", V2::new(*x, road.height(*x)));
            }
        }
        let cage_floor = Floor::new(road::CAGE, root);
        let mut dark = rect(root, Z_DARK, Color::WHITE);
        let dark_mat = super::fx::shader_material("res://shaders/haul_dark.gdshader");
        dark.set_material(&dark_mat);
        let ink = Color::from_rgb(0.08, 0.06, 0.13);
        let wick = [
            rect(root, Z_DARK + 2, ink),
            rect(root, Z_DARK + 2, Color::from_rgb(0.24, 0.17, 0.3)),
            rect(root, Z_DARK + 2, Color::from_rgb(0.99, 0.78, 0.35)),
        ];
        Some(Self {
            m,
            cart,
            lamp,
            bell,
            cage,
            chains,
            spots,
            works,
            lamps,
            grilles,
            planks,
            doors,
            end,
            loads: Vec::new(),
            wisps,
            eyes,
            cage_floor,
            dark,
            dark_mat,
            wick,
            clock: 0.0,
            ring_t: 0.0,
            lift_was: 0.0,
            power: 0.0,
            reach: 0.0,
        })
    }

    /// Her bell swings.
    pub fn rings(&mut self) {
        self.ring_t = 1.6;
    }

    /// One frame. `bearers`: who carries what, as they are here. `view`: the middle of the screen; `wide`: its size in the world.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        s: &HaulSnap,
        road: &Road,
        bearers: &[Bearer],
        people: &[V2],
        wick: Wick,
        view: Vector2,
        wide: Vector2,
        dt: f32,
    ) {
        self.clock += dt;
        self.ring_t = (self.ring_t - dt).max(0.0);
        let cart = road.cart(s.x, s.lift, s.stop);
        self.patience(s, road, cart);
        self.hoist(s, road);
        self.along(s, road);
        self.carried(s, bearers);
        self.darkness(s, road, cart, people, view, wide, dt);
        self.wicks(wick);
    }

    fn patience(&mut self, s: &HaulSnap, road: &Road, cart: V2) {
        let p = &self.m.points;
        let rolls = s.v.abs() > 1.0;
        let slope = road.in_span(s.x, SpanKind::Slope);
        let stuck = !rolls && !s.push.is_empty() && Stage::from_num(s.stage) == Stage::Rolls;
        let pose = if slope && rolls {
            "nod"
        } else if stuck || (rolls && !s.push.is_empty()) {
            "strain"
        } else {
            "rest"
        };
        // (Over every joint of the road she gives a little.)
        let bob = if rolls && (s.x / 26.0).fract() < 0.18 {
            1.0
        } else {
            0.0
        };
        let at = |o: [f32; 2]| cart + V2::new(o[0], o[1]);
        let turn = |r: f32| {
            let k = (s.x / r).to_degrees() / 11.25;
            (k.floor() as i64).rem_euclid(4).to_string()
        };
        let (big, small) = (turn(p.radius[0]), turn(p.radius[1]));
        let up = V2::new(0.0, bob);
        let places = [
            (big.as_str(), at(p.big) + V2::new(7.0, -2.0)),
            (small.as_str(), at(p.small) + V2::new(4.0, -3.0)),
            (pose, cart + up),
            (big.as_str(), at(p.big)),
            (small.as_str(), at(p.small)),
        ];
        for (piece, (name, at)) in self.cart.iter_mut().zip(places) {
            if let Some(piece) = piece {
                piece.set(name, at);
            }
        }
        let strength = match Lamp::of(s.oil) {
            Lamp::Out => "out",
            Lamp::Low => "low",
            Lamp::Good => "good",
            Lamp::Bright => "bright",
        };
        let flick = if prefs::calm() {
            0
        } else {
            (self.clock * 7.0) as i32 % 3
        };
        if let Some(l) = &mut self.lamp {
            let o = p.lamp.get(pose).copied().unwrap_or_default();
            l.set(&format!("{strength}_{flick}"), at(o) + up);
        }
        if let Some(b) = &mut self.bell {
            let o = p.bell.get(pose).copied().unwrap_or_default();
            let k = (self.ring_t * 9.0) as i32 % 4;
            let name = if self.ring_t > 0.0 {
                format!("ring_{k}")
            } else {
                "still".to_owned()
            };
            b.set(&name, at(o) + up);
        }
    }

    fn hoist(&mut self, s: &HaulSnap, road: &Road) {
        let at = road.cage(s);
        self.cage_floor.set(at);
        let Some(at) = at else {
            return;
        };
        if let Some(c) = &mut self.cage {
            c.set("cage", at);
        }
        let n = self.chains.len() / 2;
        for (i, c) in self.chains.iter_mut().enumerate() {
            let side = if i < n { -1.0 } else { 1.0 };
            // (They run with the cage.)
            let y = at.y + 8.0 - (i % n) as f32 * 16.0;
            c.set("chain", V2::new(at.x + side * (road::CAGE + 3.0), y - 16.0));
        }
        self.lift_was = s.lift;
    }

    fn along(&mut self, s: &HaulSnap, road: &Road) {
        let quick = (self.clock * 6.0) as i32;
        for (i, (p, load)) in self.spots.iter_mut().enumerate() {
            let Some(p) = p else {
                continue;
            };
            let full = s.spots.get(i).is_none_or(|t| *t == 0);
            let at = road.spots[i].at;
            match (load, full) {
                (Load::Can, true) => p.set(&format!("full_{}", quick % 3), at),
                (Load::Can, false) => p.set(&format!("empty_{}", quick / 2 % 3), at),
                (Load::Plank, true) => p.set("full", at),
                (Load::Plank, false) => p.set("empty", at),
            }
        }
        for (i, (p, kind)) in self.works.iter_mut().enumerate() {
            let (Some(p), Some(at)) = (p, road.work_at(i, s)) else {
                continue;
            };
            let turns = haul::turners(s, i).next().is_some();
            let done = s.works.get(i).copied().unwrap_or(0);
            let f = (self.clock * 9.0) as i32 % 4;
            match kind {
                WorkKind::Shutter if done > 30 && !turns => p.set("shut", at),
                WorkKind::Shutter if done > 0 || turns => p.set(&format!("half_{}", f % 3), at),
                WorkKind::Shutter => p.set(&format!("open_{f}"), at),
                WorkKind::Winch if done >= 100 => p.set("home", at),
                _ if turns => p.set(&format!("turn_{f}"), at),
                _ => p.set("idle", at),
            }
        }
        for (i, p) in self.lamps.iter_mut().enumerate() {
            let Some(p) = p else {
                continue;
            };
            let lit = s.lamps & 1 << i != 0 || Stage::from_num(s.stage) == Stage::There;
            let name = if lit {
                format!("lit_{}", quick % 3)
            } else {
                "dead".to_owned()
            };
            p.set(&name, road.lamps[i]);
        }
        let passed = |i: usize| usize::from(s.stop) > i;
        for (i, g, jambs) in &mut self.grilles {
            let st = &road.stops[*i];
            let all: Vec<f32> = (road.works_of(st.piece))
                .map(|w| f32::from(s.works.get(w).copied().unwrap_or(0)) / 100.0)
                .collect();
            let k = if passed(*i) {
                1.0
            } else {
                // (As far as the winches that are wanted have brought it.)
                let want = haul::wanted(s.party.into()).min(2).min(all.len().max(1));
                (all.iter().sum::<f32>() / want as f32).min(0.96)
            };
            let base = V2::new(st.over, road.height(st.x));
            if let Some(g) = g {
                g.set("grille", base - V2::new(0.0, GRILLE + GRILLE_UP * k));
            }
            for (side, j) in [-26.0, 26.0].into_iter().zip(jambs) {
                if let Some(j) = j {
                    j.set("jamb", base + V2::new(side, 0.0));
                }
            }
        }
        for (i, all, floor) in &mut self.planks {
            let st = &road.stops[*i];
            let base = V2::new(st.over, road.height(st.x));
            let n = if passed(*i) {
                3
            } else if usize::from(s.stop) == *i {
                usize::from(s.count)
            } else {
                0
            };
            for (k, p) in all.iter_mut().enumerate() {
                if k < n {
                    p.set(&k.to_string(), base + V2::new(0.0, k as f32 * 2.0));
                } else {
                    p.show(false);
                }
            }
            floor.set(passed(*i).then_some(base));
        }
        for (i, d, left) in &mut self.doors {
            let Some(d) = d else {
                continue;
            };
            let st = &road.stops[*i];
            let (lit, all) = road.lamps_of(st.piece).fold((0, 0), |(l, n), k| {
                (l + usize::from(s.lamps & 1 << k != 0), n + 1)
            });
            let want = haul::wanted(s.party.into()).min(all).max(1);
            let k = if passed(*i) {
                1.0
            } else {
                lit as f32 / want as f32
            };
            *left += ((1.0 - k) - *left) * 0.05;
            if *left < 0.06 {
                d.show(false);
                continue;
            }
            let torn = if *left > 0.8 {
                0
            } else if *left > 0.4 {
                1
            } else {
                2
            };
            let f = (self.clock * 4.0) as i32 % 4;
            d.set(
                &format!("{torn}_{f}"),
                V2::new(st.over, road.height(st.over)),
            );
        }
        if let (Some(e), Some(st)) = (&mut self.end, road.stops.last()) {
            let lit = Stage::from_num(s.stage) == Stage::There;
            let name = if lit {
                format!("lit_{}", quick % 3)
            } else {
                "dead".to_owned()
            };
            e.set(&name, V2::new(st.over, road.height(st.over)));
        }
    }

    fn carried(&mut self, s: &HaulSnap, bearers: &[Bearer]) {
        let (m, mut root) = (&self.m, self.dark.get_parent());
        while self.loads.len() < s.loads.len() {
            let Some(mut r) = root.take().and_then(|p| p.try_cast::<Node2D>().ok()) else {
                break;
            };
            let can = Piece::new(m, "can", Z_CARRIED, &mut r);
            let plank = Piece::new(m, "plank", Z_CARRIED, &mut r);
            self.loads.push((can, plank));
            root = Some(r.upcast());
        }
        for (i, (can, plank)) in self.loads.iter_mut().enumerate() {
            let l = s.loads.get(i);
            let (mut is_can, mut at) = (None, V2::ZERO);
            if let Some(l) = l {
                is_can = Some(l.kind == Load::Can as u8);
                at = V2::from_arr(l.at);
                if l.by.is_some() {
                    let b = bearers.iter().find(|b| b.load == l.id);
                    let (feet, facing) = b.map_or((at, 1.0), |b| (b.feet, b.facing));
                    // (A can hangs in the hand, a plank lies on the shoulder.)
                    at = feet
                        + match is_can {
                            Some(true) => V2::new(9.0 * facing, -5.0),
                            _ => V2::new(0.0, -22.0),
                        };
                }
            }
            let f = (self.clock * 7.0) as i32 % 3;
            for (p, on, name) in [
                (can, is_can == Some(true), f.to_string()),
                (plank, is_can == Some(false), "plank".to_owned()),
            ] {
                if let Some(p) = p {
                    if on {
                        p.set(&name, at);
                    } else {
                        p.show(false);
                    }
                }
            }
        }
    }

    /// The dark over everything, as the rule has it, and what it is made of.
    #[allow(clippy::too_many_arguments)]
    fn darkness(
        &mut self,
        s: &HaulSnap,
        road: &Road,
        cart: V2,
        people: &[V2],
        view: Vector2,
        wide: Vector2,
        dt: f32,
    ) {
        let stage = Stage::from_num(s.stage);
        let want = match stage {
            Stage::There => 0.0,
            // (At Hob's fire it is only to be seen further on.)
            _ => 1.0,
        };
        let step = if stage == Stage::There { 0.45 } else { 1.5 } * dt;
        self.power += (want - self.power).clamp(-step, step);
        let on = self.power > 0.01;
        self.dark.set_visible(on);
        let calm = prefs::calm();
        // The cart's light first: it changes smoothly, and never shows more than there is.
        let mut all: Vec<(V2, f32)> = Vec::new();
        haul::lights(s, road, |at, r| all.push((at, r)));
        if let Some(first) = all.first_mut() {
            let k = (dt * 3.0).min(1.0);
            self.reach += (first.1 - self.reach) * k;
            first.1 = self.reach;
        }
        let here = V2::new(view.x, view.y);
        let near = |l: &(V2, f32)| {
            (l.0.x - here.x).abs() < wide.x * 0.5 + l.1
                && (l.0.y - here.y).abs() < wide.y * 0.5 + l.1
        };
        let mut lights = PackedVector3Array::new();
        for (at, r) in all.iter().filter(|l| near(l) && l.1 > 0.0).take(LIGHTS) {
            lights.push(Vector3::new(at.x, at.y, *r));
        }
        let count = lights.len() as i32;
        // What can be made out in it all the same: people, and what the place the cart is at wants done. (No light to stand in.)
        let mut sights = PackedVector3Array::new();
        let mut dim: Vec<(V2, f32)> = people
            .iter()
            .map(|p| (*p - V2::new(0.0, 12.0), 30.0))
            .collect();
        if let Some((at, _)) = road.piece_at(s.x) {
            let near = |p: usize| p == at || p == at + 1;
            let works = (road.works.iter()).filter(|w| near(w.piece) && w.kind != WorkKind::Cage);
            dim.extend(works.map(|w| (w.at - V2::new(0.0, 20.0), 34.0)));
            let lamps = road.lamps.iter().zip(&road.lamp_piece);
            dim.extend(
                lamps
                    .filter(|l| near(*l.1))
                    .map(|l| (*l.0 - V2::new(0.0, 34.0), 34.0)),
            );
            let piles = road
                .spots
                .iter()
                .filter(|p| near(p.piece) && p.load == Load::Plank);
            dim.extend(piles.map(|p| (p.at - V2::new(0.0, 8.0), 30.0)));
        }
        for (at, r) in dim.iter().filter(|l| near(l)).take(LIGHTS) {
            sights.push(Vector3::new(at.x, at.y, *r));
        }
        let seen = sights.len() as i32;
        while sights.len() < LIGHTS {
            sights.push(Vector3::ZERO);
        }
        while lights.len() < LIGHTS {
            lights.push(Vector3::ZERO);
        }
        if on {
            let size = wide + Vector2::new(64.0, 64.0);
            self.dark.set_size(size);
            self.dark.set_position((view - size * 0.5).floor());
            let m = &mut self.dark_mat;
            m.set_shader_parameter("lights", &lights.to_variant());
            m.set_shader_parameter("count", &count.to_variant());
            m.set_shader_parameter("sights", &sights.to_variant());
            m.set_shader_parameter("seen", &seen.to_variant());
            m.set_shader_parameter("power", &self.power.to_variant());
            let breath = if calm { 0.0 } else { self.clock };
            m.set_shader_parameter("breath", &breath.to_variant());
            let homes: PackedVector2Array = road
                .homes()
                .into_iter()
                .map(|h| Vector2::new(h[0], h[1]))
                .collect();
            m.set_shader_parameter("homes", &homes.to_variant());
        }
        // Its hands, where the cart's light ends: the colder it is, the nearer they come.
        let lamp = cart - V2::new(0.0, haul::LAMP_UP);
        let cold = s.cold / 100.0;
        let homely = road.is_homely(s.x) || !on;
        for (i, w) in self.wisps.iter_mut().enumerate() {
            let left = i < WISPS;
            let k = (i % WISPS) as f32 / (WISPS - 1) as f32 * 2.0 - 1.0;
            let sway = if calm {
                0.0
            } else {
                (self.clock * 0.9 + i as f32 * 1.7).sin()
            };
            let r = (self.reach + 40.0 + 7.0 * sway - 56.0 * cold).max(22.0);
            let up = (k * 64.0).to_radians();
            let dir = if left { -1.0 } else { 1.0 };
            let at = lamp + V2::new(dir * r * up.cos(), r * up.sin());
            if homely || road.is_homely(at.x) {
                w.show(false);
                continue;
            }
            w.flip(!left);
            let f = ((self.clock * 3.0 + i as f32 * 0.7) as i32).rem_euclid(4);
            // (Its root lies in the dark.)
            w.set(
                &format!("{}_{f}", i % 3),
                at + V2::new(dir * (22.0 - 10.0 * cold), 0.0),
            );
        }
        // Now and then somebody looks.
        for (i, e) in self.eyes.iter_mut().enumerate() {
            let t = self.clock * 0.21 + i as f32 * 0.37;
            let (n, k) = (t.floor(), t.fract());
            let roll = ((n * 12.9898 + i as f32 * 78.233).sin() * 43758.547)
                .fract()
                .abs();
            let low = Lamp::of(s.oil) <= Lamp::Low;
            let seen = k < if low { 0.5 } else { 0.22 };
            if homely || !seen {
                e.show(false);
                continue;
            }
            let dir = if roll > 0.5 { 1.0 } else { -1.0 };
            let at = lamp + V2::new(dir * (self.reach + 46.0 + roll * 50.0), (roll - 0.4) * 90.0);
            let blink = k < 0.02 || (k * 9.0).fract() < 0.06;
            e.set(if blink { "2" } else { "0" }, at);
        }
    }

    fn wicks(&mut self, wick: Wick) {
        let Some((left, feet)) = wick else {
            self.wick.iter_mut().for_each(|r| r.set_visible(false));
            return;
        };
        let top = gv(feet).round() + Vector2::new(-10.0, -46.0);
        let w = (18.0 * left.clamp(0.0, 1.0)).ceil();
        let parts = [
            (top, Vector2::new(20.0, 5.0)),
            (top + Vector2::new(1.0, 1.0), Vector2::new(18.0, 3.0)),
            (top + Vector2::new(1.0, 1.0), Vector2::new(w, 3.0)),
        ];
        for (r, (at, size)) in self.wick.iter_mut().zip(parts) {
            r.set_position(at);
            r.set_size(size);
            r.set_visible(true);
        }
        let c = if left < 0.35 {
            Color::from_rgb(0.95, 0.35, 0.25)
        } else {
            Color::from_rgb(0.99, 0.78, 0.35)
        };
        self.wick[2].set_color(c);
    }

    /// What shines on the rock and on people.
    pub fn lights(&self, s: &HaulSnap, road: &Road) -> Vec<Source> {
        let warm = Color::from_rgb(1.0, 0.8, 0.48);
        let mut out = Vec::new();
        let cart = road.cart(s.x, s.lift, s.stop);
        if s.oil > 0.0 {
            let at = gv(cart) + Vector2::new(self.m.points.flame[0], self.m.points.flame[1]);
            let k = 0.35 + s.oil / 130.0;
            out.push(
                Source::new(at, warm, k, LightSize::Large)
                    .flicker(0.05)
                    .tier(0)
                    .halo(0.25),
            );
        }
        let there = Stage::from_num(s.stage) == Stage::There;
        for (i, l) in road.lamps.iter().enumerate() {
            if there || s.lamps & 1 << i != 0 {
                let at = gv(*l) + Vector2::new(0.0, -46.0);
                out.push(
                    Source::new(at, warm, 0.8, LightSize::Medium)
                        .flicker(0.05)
                        .tier(1)
                        .halo(0.25),
                );
            }
        }
        let small = |at: V2| {
            Source::new(
                gv(at) + Vector2::new(6.0, -12.0),
                warm,
                0.5,
                LightSize::Small,
            )
            .flicker(0.08)
            .tier(2)
            .halo(0.2)
        };
        for (i, p) in road.spots.iter().enumerate() {
            if p.load == Load::Can && s.spots.get(i).is_none_or(|t| *t == 0) {
                out.push(small(p.at));
            }
        }
        for l in s.loads.iter().filter(|l| l.kind == Load::Can as u8) {
            out.push(small(V2::from_arr(l.at)));
        }
        if let (true, Some(st)) = (there, road.stops.last()) {
            let at = V2::new(st.over, road.height(st.over) - 106.0);
            out.push(
                Source::new(gv(at), warm, 1.5, LightSize::Large)
                    .flicker(0.04)
                    .tier(0)
                    .halo(0.5),
            );
        }
        out
    }
}
