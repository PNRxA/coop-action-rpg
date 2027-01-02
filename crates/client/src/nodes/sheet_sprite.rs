//! Data-driven sprite-sheet animation for props and enemies (`props.json`, `enemies.json`).
//!
//! [`SheetSprite`] wraps a `Sprite2D` whose texture is the sheet, offset so the manifest's
//! anchor sits on the node origin (feet), and picks frames from the manifest's animation table.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use godot::classes::{FileAccess, Sprite2D, Texture2D};
use godot::prelude::*;

use coop_protocol::AnimState;

use crate::logic::enemy_ai::pose::Clip;
use crate::logic::sheet::{SheetDef, SheetManifest, parse_manifest};
use crate::logic::sheet_budget::{self, Kept};

pub const PROPS_MANIFEST: &str = "res://assets/props/props.json";
pub const ENEMIES_MANIFEST: &str = "res://assets/enemies/enemies.json";
/// Where the sheets of the foes are: those we let go of again.
const FOES: &str = "res://assets/enemies/";

thread_local! {
    static MANIFESTS: RefCell<HashMap<&'static str, Rc<SheetManifest>>> =
        RefCell::new(HashMap::new());
    static TEXTURES: RefCell<HashMap<String, Held>> = RefCell::new(HashMap::new());
    /// How often a texture was asked for.
    static ASKED: Cell<u64> = const { Cell::new(0) };
}

/// A texture, and when it was last asked for.
struct Held {
    tex: Gd<Texture2D>,
    asked: u64,
}

impl Held {
    fn bytes(&self) -> u64 {
        u64::from(self.tex.get_width().unsigned_abs())
            * u64::from(self.tex.get_height().unsigned_abs())
            * 4
    }

    /// Somebody besides us holds it.
    fn shown(&self) -> bool {
        self.tex.get_reference_count() > 1
    }
}

/// Loads (once) and returns a manifest; an empty manifest if the file is missing or invalid.
pub fn manifest(path: &'static str) -> Rc<SheetManifest> {
    MANIFESTS.with(|m| {
        m.borrow_mut()
            .entry(path)
            .or_insert_with(|| {
                if !FileAccess::file_exists(path) {
                    godot_warn!("{path} not found; sprites fall back to placeholders");
                    return Rc::new(SheetManifest::new());
                }
                let text = FileAccess::get_file_as_string(path).to_string();
                match parse_manifest(&text) {
                    Ok((m, skipped)) => {
                        if !skipped.is_empty() {
                            godot_print!("[art] {path}: skipped non-sheet entries {skipped:?}");
                        }
                        Rc::new(m)
                    }
                    Err(e) => {
                        godot_warn!("{path}: {e}");
                        Rc::new(SheetManifest::new())
                    }
                }
            })
            .clone()
    })
}

/// Drops cached textures (call at exit so Godot doesn't report leaks).
pub fn release() {
    TEXTURES.with(|t| t.borrow_mut().clear());
}

/// Cached texture load.
pub fn texture(path: &str) -> Option<Gd<Texture2D>> {
    let asked = ASKED.get() + 1;
    ASKED.set(asked);
    TEXTURES.with(|t| {
        if let Some(h) = t.borrow_mut().get_mut(path) {
            h.asked = asked;
            return Some(h.tex.clone());
        }
        match godot::tools::try_load::<Texture2D>(path) {
            Ok(tex) => {
                let held = Held {
                    tex: tex.clone(),
                    asked,
                };
                t.borrow_mut().insert(path.to_owned(), held);
                Some(tex)
            }
            Err(e) => {
                godot_warn!("failed to load {path}: {e}");
                None
            }
        }
    })
}

/// Bytes of the foes' sheets we keep, and how many of those something shows.
pub fn foes_held() -> (u64, u64) {
    TEXTURES.with(|t| {
        let t = t.borrow();
        let foes = || t.iter().filter(|(p, _)| p.starts_with(FOES));
        let all = foes().map(|(_, h)| h.bytes()).sum();
        let shown = foes().filter(|(_, h)| h.shown());
        (all, shown.map(|(_, h)| h.bytes()).sum())
    })
}

/// Lets go of sheets of foes that nobody has needed for the longest (`logic/sheet_budget.rs`). `near`: the sheet
/// keys of the foes here and next door. Returns how many went, and their bytes.
pub fn let_go(near: &HashSet<&str>, budget: u64) -> (usize, u64) {
    TEXTURES.with(|t| {
        let mut t = t.borrow_mut();
        // (Body, glow map and effects of a kind: `<key>.png`, `<key>_glow.png`, `<key>_orb.png`.)
        let is_near = |path: &str| {
            let name = path[FOES.len()..].trim_end_matches(".png");
            near.contains(name)
                || name
                    .match_indices('_')
                    .any(|(i, _)| near.contains(&name[..i]))
        };
        let (paths, kept): (Vec<String>, Vec<Kept>) = t
            .iter()
            .filter(|(p, _)| p.starts_with(FOES))
            .map(|(p, h)| {
                let kept = Kept {
                    bytes: h.bytes(),
                    asked: h.asked,
                    shown: h.shown(),
                    near: is_near(p),
                };
                (p.clone(), kept)
            })
            .unzip();
        let gone = sheet_budget::let_go(&kept, budget);
        for &i in &gone {
            t.remove(&paths[i]);
        }
        (gone.len(), gone.iter().map(|&i| kept[i].bytes).sum())
    })
}

pub struct SheetSprite {
    pub sprite: Gd<Sprite2D>,
    pub def: Rc<SheetDef>,
    anim: String,
    clip: Clip,
    t: f32,
    /// Where the cell's top left corner is drawn, from the node.
    corner: Vector2,
    /// The frame of the sheet that is shown.
    frame: u32,
}

/// Shows frame `frame` of a sheet on a sprite of its own, its cell's corner at `corner`.
///
/// A glow map keeps only what is lit (`SheetDef::cut`). It is drawn on the whole cell nevertheless, and
/// `glow_map.gdshader` leaves out what belongs to other frames: a smaller picture would have corners of its own,
/// which snap to pixels of their own as soon as the foe is scaled, and its eyes would not sit in its head.
pub fn show_frame(sprite: &mut Gd<Sprite2D>, def: &SheetDef, frame: u32, corner: Vector2) {
    sprite.set_offset(corner);
    if def.cut.is_empty() {
        sprite.set_hframes(def.columns as i32);
        sprite.set_vframes(def.rows() as i32);
        sprite.set_frame(frame as i32);
        return;
    }
    // (Past the end: the corner of the file, where nothing is.)
    let ([x, y, w, h], [dx, dy]) = def
        .cut
        .get(frame as usize)
        .map_or(([0, 0, 1, 1], [0, 0]), |p| (p.kept, p.at));
    let [x, y, w, h, dx, dy] = [x, y, w, h, dx, dy].map(f32::from);
    let cell = Vector2::new(def.cell[0] as f32, def.cell[1] as f32);
    sprite.set_region_enabled(true);
    sprite.set_region_rect(Rect2::new(Vector2::new(x - dx, y - dy), cell));
    sprite.set_instance_shader_parameter("piece", &Vector4::new(x, y, w, h).to_variant());
}

impl SheetSprite {
    /// Creates the sprite for `key` in the manifest at `path`, starting on `anim`.
    pub fn new(path: &'static str, key: &str, anim: &str) -> Option<Self> {
        let m = manifest(path);
        let def = Rc::new(m.get(key)?.clone());
        let tex = texture(&def.sheet)?;
        let mut sprite = Sprite2D::new_alloc();
        sprite.set_texture(&tex);
        sprite.set_centered(false);
        let corner = Vector2::new(-def.anchor[0], -def.anchor[1]);
        show_frame(&mut sprite, &def, 0, corner);
        // Lit world art; callers with their own look (emissive, flashing) replace this.
        if def.cut.is_empty() {
            sprite.set_material(&super::lighting::soft_material());
        } else {
            sprite.set_material(&super::lighting::glow_map_material());
        }
        let mut s = Self {
            sprite,
            def,
            anim: anim.to_owned(),
            clip: Clip::Row,
            t: 0.0,
            corner,
            frame: 0,
        };
        s.apply();
        Some(s)
    }

    pub fn anim(&self) -> &str {
        &self.anim
    }

    /// Which picture of its row it shows, and how many there are.
    pub fn drawn(&self) -> (usize, usize) {
        let Some(a) = self.def.animations.get(&self.anim) else {
            return (0, 1);
        };
        let first = a.row * self.def.columns + a.col;
        let at = self.frame.saturating_sub(first);
        (at as usize, a.frames.max(1) as usize)
    }

    pub fn has_anim(&self, anim: &str) -> bool {
        self.def.animations.contains_key(anim)
    }

    /// Switches animation (restarting it) if different.
    pub fn play(&mut self, anim: &str) {
        self.play_clip(anim, Clip::Row);
    }

    /// Like [`Self::play`], for a part of the row (see [`Clip`]).
    pub fn play_clip(&mut self, anim: &str, clip: Clip) {
        if self.anim != anim || self.clip != clip {
            self.anim = anim.to_owned();
            self.clip = clip;
            self.t = 0.0;
            self.apply();
        }
    }

    /// One frame of a row, for whoever keeps the time itself (`enemy_ai/life.rs`).
    pub fn show(&mut self, anim: &str, frame: u32) {
        self.play_clip(anim, Clip::Hold(frame));
    }

    pub fn advance(&mut self, dt: f32) {
        self.t += dt;
        self.apply();
    }

    /// Non-looping animation reached its end.
    pub fn finished(&self) -> bool {
        self.def.finished(&self.anim, self.t)
    }

    fn apply(&mut self) {
        let f = match self.def.animations.get(&self.anim) {
            Some(a) => a.row * self.def.columns + a.col + self.clip.frame(a, self.t),
            None => 0,
        };
        if self.frame != f {
            self.frame = f;
            self.redraw();
        }
    }

    /// Where the cell's top left corner is drawn, from the node (else the sheet's anchor lies on it).
    pub fn set_corner(&mut self, corner: Vector2) {
        if self.corner != corner {
            self.corner = corner;
            self.redraw();
        }
    }

    /// The frame of the sheet it shows, and where its cell's corner is.
    pub fn placed(&self) -> (u32, Vector2) {
        (self.frame, self.corner)
    }

    fn redraw(&mut self) {
        if self.def.cut.is_empty() {
            self.sprite.set_frame(self.frame as i32);
            self.sprite.set_offset(self.corner);
        } else {
            show_frame(&mut self.sprite, &self.def, self.frame, self.corner);
        }
    }
}

/// Kind key (`godot/data/enemies.json` `key`, also its loot/bounty/compendium id) of an enemy
/// kind id.
pub fn enemy_sheet_key(kind: u16) -> Option<&'static str> {
    crate::logic::enemy_ai::catalog()
        .kind(kind)
        .map(|d| d.key.as_str())
}

/// Spawner kind name in level files (key or alias) -> enemy kind id.
pub fn enemy_kind_id(name: &str) -> Option<u16> {
    crate::logic::enemy_ai::kind_id(name)
}

/// Animation name in an enemy sheet for a replicated animation state.
pub fn enemy_anim(a: AnimState) -> &'static str {
    match a {
        AnimState::Run | AnimState::Dash => "walk",
        AnimState::Hurt => "hurt",
        AnimState::Dead => "death",
        AnimState::AttackSide | AnimState::AttackUp | AnimState::AttackDown => "attack",
        _ => "idle",
    }
}
