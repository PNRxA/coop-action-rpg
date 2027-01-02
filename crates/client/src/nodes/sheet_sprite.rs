//! Data-driven sprite-sheet animation for props and enemies (`props.json`, `enemies.json`).
//!
//! [`SheetSprite`] wraps a `Sprite2D` whose texture is the sheet, offset so the manifest's
//! anchor sits on the node origin (feet), and picks frames from the manifest's animation table.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use godot::classes::{FileAccess, Sprite2D, Texture2D};
use godot::prelude::*;

use coop_protocol::AnimState;

use crate::logic::enemy_ai::pose::Clip;
use crate::logic::sheet::{SheetDef, SheetManifest, parse_manifest};

pub const PROPS_MANIFEST: &str = "res://assets/props/props.json";
pub const ENEMIES_MANIFEST: &str = "res://assets/enemies/enemies.json";

thread_local! {
    static MANIFESTS: RefCell<HashMap<&'static str, Rc<SheetManifest>>> =
        RefCell::new(HashMap::new());
    static TEXTURES: RefCell<HashMap<String, Gd<Texture2D>>> = RefCell::new(HashMap::new());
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
    TEXTURES.with(|t| {
        if let Some(tex) = t.borrow().get(path) {
            return Some(tex.clone());
        }
        match godot::tools::try_load::<Texture2D>(path) {
            Ok(tex) => {
                t.borrow_mut().insert(path.to_owned(), tex.clone());
                Some(tex)
            }
            Err(e) => {
                godot_warn!("failed to load {path}: {e}");
                None
            }
        }
    })
}

pub struct SheetSprite {
    pub sprite: Gd<Sprite2D>,
    pub def: Rc<SheetDef>,
    anim: String,
    clip: Clip,
    t: f32,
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
        sprite.set_offset(Vector2::new(-def.anchor[0], -def.anchor[1]));
        sprite.set_hframes(def.columns as i32);
        sprite.set_vframes(def.rows() as i32);
        // Lit world art; callers with their own look (emissive, flashing) replace this.
        sprite.set_material(&super::lighting::soft_material());
        let mut s = Self {
            sprite,
            def,
            anim: anim.to_owned(),
            clip: Clip::Row,
            t: 0.0,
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
        let at = (self.sprite.get_frame() as u32).saturating_sub(first);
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
        } as i32;
        if self.sprite.get_frame() != f {
            self.sprite.set_frame(f);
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
