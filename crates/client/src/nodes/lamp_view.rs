//! Lamps of one's own on the screen (docs/OWN_LAMPS.md): a zone's dead posts with what belongs to them, and the lamps that
//! burn there, put together from their parts. Pictures and the places on them: `assets/lamps/lamps.json`.

use std::collections::BTreeMap;

use coop_protocol::{Lamp, PlayerId};
use coop_sim::lamps::work::{KNOTS, MENDED, ROUSED};
use coop_sim::lamps::{Post, Reason};
use coop_sim::zone::Biome;
use godot::classes::{AtlasTexture, FileAccess, Line2D, Node2D, Sprite2D};
use godot::prelude::*;
use serde::Deserialize;

use super::lighting::{LightSize, Source, soft_material, unshaded_material};
use super::sheet_sprite::texture;
use super::{gv, prefs};
use crate::logic::lamps::parts;
use crate::logic::math::V2;

const DIR: &str = "res://assets/lamps/";
/// Behind everybody, before the walls.
const Z: i32 = -2;
/// Seconds a flame keeps its shape, and a thing that sways its place.
const FLAME: f32 = 0.22;
const SWAY: f32 = 0.45;
/// How much of the glass shines by itself: less than a foe's warning or a shot.
const SHINE: f32 = 0.55;
/// What stands so near the light is washed out by it: drawn darker, it has its own colours.
const NEAR: Color = Color::from_rgb(0.7, 0.68, 0.74);
/// Light on the world around: about a lit shrine's at most.
const ENERGY: f32 = 0.22;
/// Its colour on the ground and the wall behind it, behind everybody: that is what one knows a lamp by from afar.
const POOL: f32 = 0.5;

#[derive(Debug, Clone, Deserialize)]
struct Foot {
    key: String,
    /// Its socket, over the floor (px, negative).
    top: f32,
}

#[derive(Debug, Clone, Deserialize)]
struct Glass {
    key: String,
    light: [u8; 3],
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    feet: Vec<Foot>,
    heads: Vec<String>,
    /// Where each head's flame is, from its foot.
    flames: Vec<[f32; 2]>,
    glasses: Vec<Glass>,
    hung: Vec<String>,
    hooks: Vec<f32>,
    regions: Vec<String>,
    whys: Vec<String>,
}

fn manifest() -> Option<&'static Manifest> {
    static M: std::sync::OnceLock<Option<Manifest>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let text = FileAccess::get_file_as_string(&format!("{DIR}lamps.json")).to_string();
        serde_json::from_str(&text)
            .inspect_err(|e| godot_error!("[lamp] lamps.json: {e}"))
            .ok()
    })
    .as_ref()
}

/// A sheet of cells, `at` the middle of its floor line (px in a cell).
fn sheet(name: &str, cols: usize, rows: usize, at: (f32, f32)) -> Gd<Sprite2D> {
    let mut s = Sprite2D::new_alloc();
    if let Some(t) = texture(&format!("{DIR}{name}.png")) {
        s.set_texture(&t);
    }
    s.set_centered(false);
    s.set_hframes(cols as i32);
    s.set_vframes(rows as i32);
    s.set_offset(Vector2::new(-at.0, -at.1));
    s.set_material(&soft_material());
    s
}

/// The strip's little picture of a part: `row` the cell, `n` the part.
pub fn icon(row: usize, n: u8) -> Option<Gd<AtlasTexture>> {
    const SIZE: f32 = 24.0;
    let mut a = AtlasTexture::new_gd();
    a.set_atlas(&texture(&format!("{DIR}icons.png"))?);
    let at = Vector2::new(f32::from(n) * SIZE, row as f32 * SIZE);
    a.set_region(Rect2::new(at, Vector2::new(SIZE, SIZE)));
    Some(a)
}

/// A lamp put together.
struct Built {
    root: Gd<Node2D>,
    head: Gd<Sprite2D>,
    glow: Gd<Sprite2D>,
    hung: Vec<(Gd<Sprite2D>, usize)>,
    row: i32,
    glass: i32,
    /// Its flame, from the feet.
    flame: V2,
}

impl Built {
    fn new(m: &'static Manifest, l: &Lamp, parent: &mut Gd<Node2D>) -> Self {
        let place = |all: Vec<&str>, key: &str| all.iter().position(|k| *k == key).unwrap_or(0);
        let words = |l: &'static [String]| l.iter().map(String::as_str).collect::<Vec<_>>();
        let d = parts::known(&l.design);
        let key = |k, n| parts::get(k, n).key;
        let feet = m.feet.iter().map(|f| f.key.as_str()).collect();
        let foot = place(feet, key(parts::Kind::Foot, d.foot));
        let row = place(words(&m.heads), key(parts::Kind::Head, d.head));
        let glasses = m.glasses.iter().map(|g| g.key.as_str()).collect();
        let glass = place(glasses, key(parts::Kind::Glass, d.glass));
        let top = m.feet[foot].top;
        let mut root = Node2D::new_alloc();
        let [r, g, b] = m.glasses[glass].light;
        let [fx, fy] = m.flames[row];
        let flame = V2::new(fx, top + 1.0 + fy);
        let mut pool = sheet("pool", 1, 1, (96.0, 60.0));
        pool.set_position(Vector2::new(0.0, (flame.y / 2.0).round()));
        pool.set_modulate(Color::from_rgba8(r, g, b, 255).with_alpha(POOL));
        pool.set_material(&unshaded_material());
        pool.set_z_as_relative(false);
        pool.set_z_index(Z);
        root.add_child(&pool);
        let mut f = sheet("feet", m.feet.len(), 1, (18.0, 50.0));
        f.set_frame(foot as i32);
        f.set_modulate(NEAR);
        // (What nobody hung leaves no hook.)
        let things: Vec<&str> = (l.keepers.iter())
            .map(|k| key(parts::Kind::Hung, k.hung))
            .filter(|k| m.hung.iter().any(|h| h == k))
            .collect();
        let mut hung = Vec::new();
        if !things.is_empty() {
            let mut bar = sheet("bar", 1, 4, (33.0, 0.0));
            bar.set_frame(things.len().min(4) as i32 - 1);
            bar.set_position(Vector2::new(0.0, top - 1.0));
            bar.set_modulate(NEAR);
            root.add_child(&bar);
        }
        root.add_child(&f);
        for (key, hook) in things.iter().zip(&m.hooks) {
            let row = m.hung.iter().position(|h| h == key).unwrap_or(0);
            let mut s = sheet("hung", 4, m.hung.len(), (7.0, 0.0));
            s.set_position(Vector2::new(*hook, top + 2.0));
            s.set_modulate(NEAR);
            root.add_child(&s);
            hung.push((s, row));
        }
        let cols = 1 + 3 * m.glasses.len();
        let mut head = sheet("heads", cols, m.heads.len(), (24.0, 48.0));
        head.set_position(Vector2::new(0.0, top + 1.0));
        head.set_self_modulate(NEAR);
        let mut glow = sheet("heads_glow", cols, m.heads.len(), (24.0, 48.0));
        glow.set_material(&unshaded_material());
        glow.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, SHINE));
        head.add_child(&glow);
        root.add_child(&head);
        parent.add_child(&root);
        Self {
            root,
            head,
            glow,
            hung,
            row: (row * cols) as i32,
            glass: glass as i32,
            flame,
        }
    }

    /// `t`: the clock, or a fixed moment for the calm picture.
    fn tick(&mut self, t: f32) {
        let frame = self.row + 1 + 3 * self.glass + (t / FLAME) as i32 % 3;
        self.head.set_frame(frame);
        self.glow.set_frame(frame);
        for (i, (s, row)) in self.hung.iter_mut().enumerate() {
            let f = ((t / SWAY) as usize + i) % 4;
            s.set_frame((*row * 4 + f) as i32);
        }
    }
}

struct PostView {
    post: Post,
    at: V2,
    root: Gd<Node2D>,
    dead: Gd<Sprite2D>,
    row: i32,
    /// The can, the knots, what lies about.
    things: Vec<Gd<Sprite2D>>,
    moths: Vec<Gd<Sprite2D>>,
    /// The vine from the post to its knots, a stretch for each.
    vine: Vec<Gd<Line2D>>,
    built: Option<Built>,
    state: u8,
}

/// The vine as it runs from the post by way of its knots, behind the rock where there is some.
fn vine(p: &Post, root: &mut Gd<Node2D>) -> Vec<Gd<Line2D>> {
    let mut from = V2::new(-4.0, -3.0);
    let mut out = Vec::new();
    for i in 0..p.places.len() {
        let to = p.place(i).unwrap_or(p.feet()) - p.feet() - V2::new(0.0, 5.0);
        let n = ((to - from).length() / 9.0).ceil().max(2.0) as i32;
        let mut line = PackedVector2Array::new();
        for k in 0..=n {
            let t = k as f32 / n as f32;
            // (It sags, and winds.)
            let sag = (t * std::f32::consts::PI).sin() * 7.0;
            let wind = (k as f32 * 1.9 + i as f32).sin() * 2.5;
            let at = from + (to - from) * t + V2::new(wind, sag - wind);
            line.push(gv(at).round());
        }
        let mut l = Line2D::new_alloc();
        l.set_points(&line);
        l.set_width(2.0);
        l.set_default_color(Color::from_rgba8(0x1f, 0x4a, 0x3a, 255));
        l.set_material(&soft_material());
        // (Behind what stands there.)
        root.add_child(&l);
        root.move_child(&l, 0);
        out.push(l);
        from = to;
    }
    out
}

/// Moths round a dead post: so the eye finds it.
const MOTHS: usize = 3;

pub struct LampView {
    root: Gd<Node2D>,
    posts: Vec<PostView>,
    /// Cans in people's hands.
    bearers: BTreeMap<PlayerId, Gd<Sprite2D>>,
    t: f32,
}

impl LampView {
    pub fn new(parent: &mut Gd<Node2D>, posts: &[Post], biome: Biome) -> Option<Self> {
        let m = manifest().filter(|_| !posts.is_empty())?;
        let region = m.regions.iter().position(|r| r == biome.id()).unwrap_or(0);
        let make = |p: &Post| {
            let mut root = Node2D::new_alloc();
            root.set_name(&format!("Post{}", p.id));
            root.set_z_index(Z);
            root.set_position(gv(p.feet()));
            let dead = sheet("dead", m.whys.len() + 1, m.regions.len(), (26.0, 71.0));
            root.add_child(&dead);
            let things = (p.places.iter().enumerate())
                .map(|(i, _)| {
                    let mut s = match p.why {
                        Reason::Choked => sheet("knot", 1, 1, (10.0, 20.0)),
                        Reason::Dry => {
                            let mut s = Sprite2D::new_alloc();
                            if let Some(t) = texture("res://assets/haul/can.png") {
                                s.set_offset(Vector2::new(0.0, -t.get_height() as f32 / 2.0));
                                s.set_texture(&t);
                            }
                            s.set_material(&soft_material());
                            s
                        }
                        _ => {
                            let mut s = sheet("left", 3, 1, (10.0, 15.0));
                            s.set_frame(i as i32 % 3);
                            s
                        }
                    };
                    s.set_position(gv(p.place(i).unwrap_or(p.feet()) - p.feet()));
                    root.add_child(&s);
                    s
                })
                .collect();
            parent.add_child(&root);
            let moths = (0..MOTHS)
                .map(|_| {
                    let mut m = sheet("moth", 2, 1, (3.0, 3.0));
                    m.set_material(&unshaded_material());
                    m.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.8));
                    root.add_child(&m);
                    m
                })
                .collect();
            let vine = if p.why == Reason::Choked {
                vine(p, &mut root)
            } else {
                Vec::new()
            };
            PostView {
                vine,
                moths,
                post: p.clone(),
                at: p.feet(),
                root,
                dead,
                row: (region * (m.whys.len() + 1)) as i32,
                things,
                built: None,
                state: 0,
            }
        };
        let posts = posts.iter().map(make).collect();
        let mut v = Self {
            root: parent.clone(),
            posts,
            bearers: BTreeMap::new(),
            t: 0.0,
        };
        v.show(&BTreeMap::new(), |_| 0);
        Some(v)
    }

    /// What stands at each post now: a lamp, or the post as far as it is mended (`state`).
    pub fn show(&mut self, lamps: &BTreeMap<u8, Lamp>, state: impl Fn(u8) -> u8) {
        let Some(m) = manifest() else {
            return;
        };
        for p in &mut self.posts {
            p.state = state(p.post.id);
            if let Some(b) = p.built.take() {
                b.root.free();
            }
            let lamp = lamps.get(&p.post.id);
            p.dead.set_visible(lamp.is_none());
            let why = Reason::ALL
                .iter()
                .position(|r| *r == p.post.why)
                .unwrap_or(0);
            let gone = p.state == ROUSED && p.post.why == Reason::Nested;
            let col = if p.state >= MENDED || gone {
                m.whys.len()
            } else {
                why
            };
            p.dead.set_frame(p.row + col as i32);
            for (i, t) in p.things.iter_mut().enumerate() {
                let cut = p.post.why == Reason::Choked && p.state & 1 << i.min(KNOTS as usize) != 0;
                t.set_visible(lamp.is_none() && p.state < MENDED && !cut);
            }
            for (i, v) in p.vine.iter_mut().enumerate() {
                v.set_visible(p.things.get(i).is_some_and(|t| t.is_visible()));
            }
            if let Some(l) = lamp {
                p.built = Some(Built::new(m, l, &mut p.root));
            }
        }
        self.tick(0.0);
    }

    pub fn tick(&mut self, dt: f32) {
        if !prefs::calm() {
            self.t = (self.t + dt) % 3600.0;
        }
        for p in &mut self.posts {
            let t = self.t + f32::from(p.post.id) * 0.37;
            if let Some(b) = &mut p.built {
                b.tick(t);
            }
            // (Round a lamp that burns one is enough.)
            let some = if p.built.is_some() { 1 } else { MOTHS };
            for (i, m) in p.moths.iter_mut().enumerate() {
                m.set_visible(i < some);
                let a = t * (1.1 + 0.3 * i as f32) + i as f32 * 2.1;
                let at = Vector2::new(
                    a.cos() * (13.0 + 3.0 * (t * 0.7 + i as f32).sin()),
                    -48.0 + (a * 1.7).sin() * 9.0,
                );
                m.set_position(at.round());
                m.set_frame((t * 7.0 + i as f32) as i32 % 2);
            }
        }
    }

    /// The one that is being built stands before its builder.
    pub fn front(&mut self, post: Option<u8>) {
        for p in &mut self.posts {
            p.root
                .set_z_index(if post == Some(p.post.id) { 3 } else { Z });
        }
    }

    /// The feet of a post.
    pub fn place(&self, post: u8) -> Option<V2> {
        self.posts.iter().find(|p| p.post.id == post).map(|p| p.at)
    }

    /// A can that somebody took, or put back.
    pub fn can(&mut self, post: u8, at: Option<V2>) {
        for p in self.posts.iter_mut().filter(|p| p.post.id == post) {
            if let Some(c) = p.things.first_mut() {
                c.set_visible(at.is_some() && p.state < MENDED && p.built.is_none());
                if let Some(at) = at {
                    c.set_position(gv(at - p.at));
                }
            }
        }
    }

    /// The can in somebody's hands (`None`: no more).
    pub fn bears(&mut self, who: PlayerId, at: Option<(V2, i8)>) {
        let Some((feet, facing)) = at else {
            if let Some(mut s) = self.bearers.remove(&who) {
                s.queue_free();
            }
            return;
        };
        if !self.bearers.contains_key(&who) {
            let mut s = Sprite2D::new_alloc();
            if let Some(t) = texture("res://assets/haul/can.png") {
                s.set_offset(Vector2::new(0.0, -t.get_height() as f32 / 2.0));
                s.set_texture(&t);
            }
            s.set_material(&soft_material());
            s.set_z_index(2);
            self.root.add_child(&s);
            self.bearers.insert(who, s);
        }
        if let Some(s) = self.bearers.get_mut(&who) {
            s.set_position(gv(feet + V2::new(f32::from(facing) * 9.0, -4.0)).round());
        }
    }

    pub fn bearers(&self) -> Vec<PlayerId> {
        self.bearers.keys().copied().collect()
    }

    /// What the lamps throw on the world around them.
    pub fn lights(&self, lamps: &BTreeMap<u8, Lamp>) -> Vec<Source> {
        let Some(m) = manifest() else {
            return Vec::new();
        };
        // (A shy one warms up with the company it has.)
        let shy = |p: &&PostView| {
            p.post.why == Reason::Shy && p.built.is_none() && (1..MENDED).contains(&p.state)
        };
        let warm = self.posts.iter().filter(shy).map(|p| {
            let k = coop_sim::lamps::work::share(p.post.why, p.state);
            let at = gv(p.at) + Vector2::new(0.0, -48.0);
            let c = Color::from_rgb(1.0, 0.78, 0.47);
            Source::new(at, c, ENERGY * (0.2 + 0.7 * k), LightSize::Small)
                .flicker(0.05)
                .tier(2)
                .halo(0.03 + 0.04 * k)
        });
        let lit = self
            .posts
            .iter()
            .filter_map(|p| Some((p, p.built.as_ref()?)));
        lit.filter(|(p, _)| lamps.contains_key(&p.post.id))
            .map(|(p, b)| {
                let [r, g, bl] = m.glasses[b.glass as usize].light;
                let c = Color::from_rgba8(r, g, bl, 255);
                Source::new(gv(p.at + b.flame), c, ENERGY, LightSize::Medium)
                    .flicker(0.05)
                    .tier(2)
                    .halo(0.04)
            })
            .chain(warm)
            .collect()
    }
}
