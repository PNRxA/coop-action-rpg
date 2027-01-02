//! Lamps of one's own on the screen (docs/OWN_LAMPS.md): a zone's dead posts with what belongs to them, and the lamps that
//! burn there, put together from their parts. Pictures and the places on them: `assets/lamps/lamps.json`.

use std::collections::BTreeMap;

use coop_protocol::Lamp;
use coop_sim::lamps::work::{KNOTS, MENDED, ROUSED};
use coop_sim::lamps::{Post, Reason};
use coop_sim::zone::Biome;
use godot::classes::{FileAccess, Node2D, Sprite2D};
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
/// Light on the world around: about a lit shrine's at most.
const ENERGY: f32 = 0.42;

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
        let mut f = sheet("feet", m.feet.len(), 1, (18.0, 40.0));
        f.set_frame(foot as i32);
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
            root.add_child(&bar);
        }
        root.add_child(&f);
        for (key, hook) in things.iter().zip(&m.hooks) {
            let row = m.hung.iter().position(|h| h == key).unwrap_or(0);
            let mut s = sheet("hung", 4, m.hung.len(), (6.0, 0.0));
            s.set_position(Vector2::new(*hook, top + 2.0));
            root.add_child(&s);
            hung.push((s, row));
        }
        let cols = 1 + 3 * m.glasses.len();
        let mut head = sheet("heads", cols, m.heads.len(), (18.0, 36.0));
        head.set_position(Vector2::new(0.0, top + 1.0));
        let mut glow = sheet("heads_glow", cols, m.heads.len(), (18.0, 36.0));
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
            flame: V2::new(0.0, top - 14.0),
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
    built: Option<Built>,
    state: u8,
}

pub struct LampView {
    posts: Vec<PostView>,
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
            PostView {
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
        let mut v = Self { posts, t: 0.0 };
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
            if let Some(b) = &mut p.built {
                b.tick(self.t + f32::from(p.post.id) * 0.37);
            }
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

    /// What the lamps throw on the world around them.
    pub fn lights(&self, lamps: &BTreeMap<u8, Lamp>) -> Vec<Source> {
        let Some(m) = manifest() else {
            return Vec::new();
        };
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
                    .halo(0.16)
            })
            .collect()
    }
}
