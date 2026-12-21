//! `AppearanceRig`: draws a layered paper-doll character.
//!
//! Every look is composed on the CPU into **one** sheet (`logic/compose.rs`: each layer's
//! greyscale / own-colour sheet, dyed through its `_dye.png` mask channels, stacked back to
//! front) plus an emissive glow sheet, uploaded as two textures and shared by every character
//! wearing the same look (`COMPOSED` cache, keyed by the resolved layers). A dressed character
//! therefore costs two sprites (one draw call each, the glow only when something glows) instead
//! of one per layer, which keeps a crowd of 16+ players cheap.
//!
//! Layer sheets are imported as Godot `Image` resources (no GPU round trip; works headless and
//! in exported builds). When no art exists at all it falls back to placeholder `Polygon2D`s so
//! the pipeline works before any art.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use coop_protocol::{AnimState, Appearance, Slot};
use godot::classes::image::Format;
use godot::classes::{
    FileAccess, Image, ImageTexture, Node2D, Polygon2D, ResourceLoader, Sprite2D,
};
use godot::prelude::*;

use super::{color, rect_points};
use crate::logic::compose::{LayerIn, compose};
use crate::logic::paperdoll::{
    AnimSheet, LayerSpec, RenderLayer, placeholder_rects, render_layers, stance_row,
};

/// Placeholder weapon pivot (the hand), relative to the feet anchor.
const WEAPON_HAND: Vector2 = Vector2::new(5.0, -26.0);

const MANIFEST_PATH: &str = "res://assets/characters/anim.json";
/// Decoded layer sheets kept in memory (each ~1.2 MB).
const SHEET_CACHE: usize = 48;
/// Composed looks kept alive for reuse.
const LOOK_CACHE: usize = 40;

static LAYERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--layered-rig`: draw one sprite per layer like the old renderer (performance comparisons).
pub fn set_layered(on: bool) {
    LAYERED.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn layered() -> bool {
    LAYERED.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    static LAYER_TEX: RefCell<HashMap<String, Gd<ImageTexture>>> = RefCell::new(HashMap::new());
}

/// One texture per layer sheet (the `--layered-rig` comparison path).
fn layer_texture(path: &str) -> Option<Gd<ImageTexture>> {
    if let Some(t) = LAYER_TEX.with(|m| m.borrow().get(path).cloned()) {
        return Some(t);
    }
    let (bytes, w, h) = image_bytes(path)?;
    let img = Image::create_from_data(
        w as i32,
        h as i32,
        false,
        Format::RGBA8,
        &PackedByteArray::from(bytes.as_slice()),
    )?;
    let tex = ImageTexture::create_from_image(&img)?;
    LAYER_TEX.with(|m| m.borrow_mut().insert(path.to_owned(), tex.clone()));
    Some(tex)
}

/// A composed look: the sheet and (if anything glows) the glow sheet.
#[derive(Clone)]
pub struct ComposedLook {
    pub sheet: Gd<ImageTexture>,
    pub glow: Option<Gd<ImageTexture>>,
    /// Layers that had art.
    pub art_layers: usize,
}

/// Decoded RGBA8 bytes, width, height and the tick it was last used.
type CachedImage = (Rc<Vec<u8>>, u32, u32, u64);

thread_local! {
    static SHEET: RefCell<Option<AnimSheet>> = const { RefCell::new(None) };
    static EXISTS: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    static LOGGED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// path -> (RGBA8 bytes, width, height), with a use counter for eviction.
    static IMAGES: RefCell<HashMap<String, CachedImage>> = RefCell::new(HashMap::new());
    static COMPOSED: RefCell<HashMap<u64, (ComposedLook, u64)>> = RefCell::new(HashMap::new());
    static TICK: RefCell<u64> = const { RefCell::new(0) };
    static STATS: RefCell<(u64, u64)> = const { RefCell::new((0, 0)) };
}

fn tick() -> u64 {
    TICK.with(|t| {
        *t.borrow_mut() += 1;
        *t.borrow()
    })
}

/// Composition cache statistics: (looks composed, cache hits).
pub fn compose_stats() -> (u64, u64) {
    STATS.with(|s| *s.borrow())
}

/// Frees cached images and textures (on exit).
pub fn release() {
    IMAGES.with(|m| m.borrow_mut().clear());
    COMPOSED.with(|m| m.borrow_mut().clear());
    LAYER_TEX.with(|m| m.borrow_mut().clear());
}

/// Animation manifest, loaded once from `anim.json` if present (spec defaults otherwise).
pub fn anim_sheet() -> AnimSheet {
    SHEET.with(|s| {
        s.borrow_mut()
            .get_or_insert_with(|| {
                if !FileAccess::file_exists(MANIFEST_PATH) {
                    return AnimSheet::default();
                }
                let text = FileAccess::get_file_as_string(MANIFEST_PATH).to_string();
                AnimSheet::from_json(&text).unwrap_or_else(|e| {
                    godot_warn!("{MANIFEST_PATH}: {e}; using default layout");
                    AnimSheet::default()
                })
            })
            .clone()
    })
}

fn log_sheet_once(path: &str) {
    LOGGED.with(|l| {
        if l.borrow_mut().insert(path.to_owned()) {
            godot_print!("[art] using sprite sheet {path}");
        }
    });
}

pub fn resource_exists(path: &str) -> bool {
    EXISTS.with(|m| {
        *m.borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| ResourceLoader::singleton().exists(path))
    })
}

/// RGBA8 bytes of an image resource (cached), or `None` if it does not exist.
fn image_bytes(path: &str) -> Option<(Rc<Vec<u8>>, u32, u32)> {
    if !resource_exists(path) {
        return None;
    }
    let now = tick();
    if let Some(hit) = IMAGES.with(|m| {
        m.borrow_mut().get_mut(path).map(|e| {
            e.3 = now;
            (e.0.clone(), e.1, e.2)
        })
    }) {
        return Some(hit);
    }
    let mut img = match godot::tools::try_load::<Image>(path) {
        Ok(i) => i,
        Err(e) => {
            godot_warn!("failed to load {path} as an Image: {e}");
            return None;
        }
    };
    if img.get_format() != Format::RGBA8 {
        img.convert(Format::RGBA8);
    }
    let (w, h) = (img.get_width() as u32, img.get_height() as u32);
    let bytes = Rc::new(img.get_data().to_vec());
    IMAGES.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= SHEET_CACHE
            && let Some(old) = m.iter().min_by_key(|(_, v)| v.3).map(|(k, _)| k.clone())
        {
            m.remove(&old);
        }
        m.insert(path.to_owned(), (bytes.clone(), w, h, now));
    });
    Some((bytes, w, h))
}

fn look_key(specs: &[LayerSpec]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    specs.hash(&mut h);
    h.finish()
}

/// The composed textures of `specs` (cached by look; `None` if no layer has art).
pub fn composed(specs: &[LayerSpec]) -> Option<ComposedLook> {
    let key = look_key(specs);
    let now = tick();
    if let Some(hit) = COMPOSED.with(|m| {
        m.borrow_mut().get_mut(&key).map(|e| {
            e.1 = now;
            e.0.clone()
        })
    }) {
        STATS.with(|s| s.borrow_mut().1 += 1);
        return Some(hit);
    }
    let t0 = std::time::Instant::now();
    let mut loaded = Vec::new();
    let mut size = None;
    for spec in specs {
        let path = spec.layer.sheet_path(spec.variant);
        let Some((sheet, w, h)) = image_bytes(&path) else {
            continue;
        };
        if *size.get_or_insert((w, h)) != (w, h) {
            godot_warn!("{path}: size {w}x{h} differs from the other layers; skipped");
            continue;
        }
        log_sheet_once(&path);
        let mask = image_bytes(&spec.layer.mask_path(spec.variant))
            .filter(|(_, mw, mh)| (*mw, *mh) == (w, h))
            .map(|(m, _, _)| m);
        loaded.push((sheet, mask, spec));
    }
    let (w, h) = size?;
    let layers: Vec<LayerIn<'_>> = loaded
        .iter()
        .map(|(sheet, mask, spec)| LayerIn {
            sheet: sheet.as_slice(),
            mask: mask.as_ref().map(|m| m.as_slice()),
            dyes: spec.dyes,
            pattern: spec.pattern,
        })
        .collect();
    let out = compose(&layers, (w * h * 4) as usize);
    let tex = |bytes: &[u8]| {
        let img = Image::create_from_data(
            w as i32,
            h as i32,
            false,
            Format::RGBA8,
            &PackedByteArray::from(bytes),
        )?;
        ImageTexture::create_from_image(&img)
    };
    let sheet = tex(&out.rgba)?;
    let glow = if out.has_glow { tex(&out.glow) } else { None };
    let look = ComposedLook {
        sheet,
        glow,
        art_layers: loaded.len(),
    };
    STATS.with(|s| s.borrow_mut().0 += 1);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    crate::logic::perf::event(crate::logic::perf::Sys::Compose, ms);
    crate::logic::perf::add(crate::logic::perf::Sys::Compose, (ms * 1e6) as u64);
    COMPOSED.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= LOOK_CACHE
            && let Some(old) = m.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| *k)
        {
            m.remove(&old);
        }
        m.insert(key, (look.clone(), now));
    });
    Some(look)
}

/// How many variants the wardrobe offers for `slot` (the cosmetics catalogue).
pub fn variant_count(slot: Slot) -> u16 {
    crate::logic::cosmetic_catalog::catalog()
        .variants(slot)
        .max(crate::logic::paperdoll::placeholder_variants(slot))
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AppearanceRig {
    base: Base<Node2D>,
    specs: Vec<LayerSpec>,
    /// Composite sprite + glow overlay (art path).
    sprite: Option<Gd<Sprite2D>>,
    glow: Option<Gd<Sprite2D>>,
    art_layers: usize,
    /// Placeholder nodes (no art at all).
    placeholders: Vec<(LayerSpec, Gd<Node2D>)>,
    sheet: AnimSheet,
    anim: AnimState,
    anim_t: f32,
    stance: u8,
    /// Overrides the animation row (dressing-room previews of poses).
    forced_row: Option<String>,
    #[init(val = 1)]
    facing: i8,
}

#[godot_api]
impl AppearanceRig {
    /// GDScript-facing helper for tools/tests: number of layers in the look.
    #[func]
    pub fn layer_count(&self) -> i32 {
        self.specs.len() as i32
    }

    /// GDScript-facing helper: how many layers are drawn from real sprite sheets.
    #[func]
    pub fn sprite_layer_count(&self) -> i32 {
        self.art_layers as i32
    }
}

impl AppearanceRig {
    /// Rebuilds the drawing for `appearance` (cheap when the look is cached).
    pub fn set_appearance(&mut self, appearance: &Appearance) {
        self.sheet = anim_sheet();
        self.stance = appearance.style.stance;
        let specs = render_layers(appearance);
        if specs == self.specs && (self.sprite.is_some() || !self.placeholders.is_empty()) {
            return;
        }
        self.specs = specs;
        for (_, mut n) in self.placeholders.drain(..) {
            n.queue_free();
        }
        if layered() {
            // The old way: one tinted sprite per layer (kept for performance comparisons).
            if let Some(mut s) = self.sprite.take() {
                s.queue_free();
            }
            let anchor = Vector2::new(-self.sheet.anchor[0], -self.sheet.anchor[1]);
            let (cols, rows) = (self.sheet.columns as i32, self.sheet.rows as i32);
            self.art_layers = 0;
            for spec in self.specs.clone() {
                let Some(tex) = layer_texture(&spec.layer.sheet_path(spec.variant)) else {
                    continue;
                };
                let mut sp = Sprite2D::new_alloc();
                sp.set_texture(&tex);
                sp.set_centered(false);
                sp.set_offset(anchor);
                sp.set_hframes(cols);
                sp.set_vframes(rows);
                sp.set_self_modulate(color(spec.tint));
                self.base_mut().add_child(&sp);
                self.art_layers += 1;
                self.placeholders.push((spec, sp.upcast()));
            }
            self.apply_frame();
            return;
        }
        match composed(&self.specs) {
            Some(look) => {
                self.art_layers = look.art_layers;
                let anchor = Vector2::new(-self.sheet.anchor[0], -self.sheet.anchor[1]);
                let (cols, rows) = (self.sheet.columns as i32, self.sheet.rows as i32);
                if self.sprite.is_none() {
                    let mut s = Sprite2D::new_alloc();
                    s.set_name("look");
                    s.set_centered(false);
                    self.base_mut().add_child(&s);
                    self.sprite = Some(s);
                }
                if let Some(s) = &mut self.sprite {
                    s.set_texture(&look.sheet);
                    s.set_offset(anchor);
                    s.set_hframes(cols);
                    s.set_vframes(rows);
                }
                match (&look.glow, &mut self.glow) {
                    (Some(tex), None) => {
                        let mut g = Sprite2D::new_alloc();
                        g.set_name("glow");
                        g.set_centered(false);
                        g.set_texture(tex);
                        g.set_offset(anchor);
                        g.set_hframes(cols);
                        g.set_vframes(rows);
                        g.set_material(&super::lighting::unshaded_material());
                        self.base_mut().add_child(&g);
                        self.glow = Some(g);
                    }
                    (Some(tex), Some(g)) => {
                        g.set_texture(tex);
                        g.set_visible(true);
                    }
                    (None, Some(g)) => g.set_visible(false),
                    (None, None) => {}
                }
            }
            None => {
                self.art_layers = 0;
                if let Some(mut s) = self.sprite.take() {
                    s.queue_free();
                }
                if let Some(mut g) = self.glow.take() {
                    g.queue_free();
                }
                for spec in self.specs.clone() {
                    let mut node = placeholder(&spec);
                    node.set_name(spec.layer.dir());
                    self.base_mut().add_child(&node);
                    self.placeholders.push((spec, node));
                }
            }
        }
        self.apply_frame();
    }

    pub fn set_anim(&mut self, anim: AnimState) {
        if anim != self.anim {
            self.anim = anim;
            self.anim_t = 0.0;
        }
    }

    /// Plays the named row regardless of the state (`None` = follow the state).
    pub fn force_row(&mut self, row: Option<&str>) {
        let row = row.map(str::to_owned);
        if row != self.forced_row {
            self.forced_row = row;
            self.anim_t = 0.0;
            self.apply_frame();
        }
    }

    pub fn set_facing(&mut self, facing: i8) {
        if facing != 0 && facing != self.facing {
            self.facing = facing;
            self.base_mut()
                .set_scale(Vector2::new(f32::from(facing), 1.0));
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.anim_t += dt;
        // `inherit_material` (hit flash) is applied to every child by the owner; the glow
        // overlay must stay unshaded.
        if let Some(g) = &mut self.glow
            && g.get_use_parent_material()
        {
            g.set_use_parent_material(false);
        }
        self.apply_frame();
    }

    fn row_name(&self) -> &str {
        if let Some(r) = &self.forced_row {
            return r;
        }
        if self.anim == AnimState::Idle {
            stance_row(self.stance)
        } else {
            crate::logic::paperdoll::anim_name(self.anim)
        }
    }

    fn apply_frame(&mut self) {
        let frame = self.sheet.frame_index_named(self.row_name(), self.anim_t) as i32;
        if layered() && self.art_layers > 0 {
            for (_, n) in &mut self.placeholders {
                if let Ok(mut sp) = n.clone().try_cast::<Sprite2D>() {
                    sp.set_frame(frame);
                }
            }
            return;
        }
        if let Some(s) = &mut self.sprite {
            s.set_frame(frame);
            if let Some(g) = &mut self.glow {
                g.set_frame(frame);
            }
            return;
        }
        // Placeholder motion so the doll reads as animated without art.
        let bob = match self.anim {
            AnimState::Run => ((self.anim_t * 12.0).sin() * 1.0).round(),
            AnimState::Idle => ((self.anim_t * 3.0).sin() * 0.5).round(),
            _ => 0.0,
        };
        let weapon_rot = match self.anim {
            AnimState::AttackSide => -0.4 + (self.anim_t * 10.0).min(1.2),
            AnimState::AttackUp => -1.4,
            AnimState::AttackDown => 1.4,
            _ => 0.3,
        };
        let dead_rot = if matches!(self.anim, AnimState::Dead | AnimState::Downed) {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        };
        for (spec, node) in &mut self.placeholders {
            if spec.layer == RenderLayer::Weapon {
                node.set_position(WEAPON_HAND + Vector2::new(0.0, bob));
                node.set_rotation(weapon_rot);
            } else {
                node.set_position(Vector2::new(0.0, bob));
            }
        }
        if !self.placeholders.is_empty() {
            self.base_mut().set_rotation(dead_rot);
        }
    }

    /// The composed sheet texture (thumbnails, previews), if the look has art.
    pub fn sheet_texture(&self) -> Option<Gd<godot::classes::Texture2D>> {
        self.sprite.as_ref().and_then(|s| s.get_texture())
    }
}

fn placeholder(spec: &LayerSpec) -> Gd<Node2D> {
    let mut root = Node2D::new_alloc();
    for r in placeholder_rects(spec.layer, spec.variant) {
        let mut p = Polygon2D::new_alloc();
        p.set_polygon(&rect_points(r));
        p.set_color(color(spec.tint));
        root.add_child(&p);
    }
    if spec.layer == RenderLayer::Weapon {
        // Wrap in a pivot at the hand so the placeholder blade can swing.
        let mut pivot = Node2D::new_alloc();
        pivot.set_position(WEAPON_HAND);
        root.set_position(-WEAPON_HAND);
        pivot.add_child(&root);
        return pivot;
    }
    root
}
