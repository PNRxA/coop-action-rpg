//! `AppearanceRig`: draws a layered paper-doll character.
//!
//! For every render layer it uses the variant's sprite sheet
//! (`res://assets/characters/<layer>/<layer>_<NN>.png`, 48x48 cells, 6x11 grid, feet at (24,46))
//! when that file exists, tinted via `self_modulate`, and animates it by picking the sheet frame
//! for the current animation row. When a sheet is missing it falls back to a placeholder
//! `Polygon2D` so the pipeline works before any art exists.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use coop_protocol::{AnimState, Appearance, Slot};
use godot::classes::{FileAccess, Node2D, Polygon2D, ResourceLoader, Sprite2D, Texture2D};
use godot::prelude::*;

use super::{color, rect_points};
use crate::logic::paperdoll::{
    AnimSheet, LayerSpec, RenderLayer, placeholder_rects, placeholder_variants, render_layers,
};

/// Placeholder weapon pivot (the hand), relative to the feet anchor.
const WEAPON_HAND: Vector2 = Vector2::new(5.0, -26.0);

const MANIFEST_PATH: &str = "res://assets/characters/anim.json";

thread_local! {
    static SHEET: RefCell<Option<AnimSheet>> = const { RefCell::new(None) };
    static EXISTS: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    static LOGGED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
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

fn resource_exists(path: &str) -> bool {
    EXISTS.with(|m| {
        *m.borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| ResourceLoader::singleton().exists(path))
    })
}

/// How many variants the creator should offer for `slot`: the placeholder catalogue, extended by
/// any consecutive sheets found on disk beyond it.
pub fn variant_count(slot: Slot) -> u16 {
    let layers: Vec<RenderLayer> = RenderLayer::ALL
        .into_iter()
        .filter(|l| l.slot() == slot)
        .collect();
    let mut n = placeholder_variants(slot);
    while n < 99 && layers.iter().any(|l| resource_exists(&l.sheet_path(n + 1))) {
        n += 1;
    }
    n
}

struct LayerNode {
    spec: LayerSpec,
    node: Gd<Node2D>,
    sprite: Option<Gd<Sprite2D>>,
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AppearanceRig {
    base: Base<Node2D>,
    layers: Vec<LayerNode>,
    sheet: AnimSheet,
    anim: AnimState,
    anim_t: f32,
    #[init(val = 1)]
    facing: i8,
}

#[godot_api]
impl AppearanceRig {
    /// GDScript-facing helper for tools/tests: number of drawn layers.
    #[func]
    pub fn layer_count(&self) -> i32 {
        self.layers.len() as i32
    }

    /// GDScript-facing helper: how many layers are using real sprite sheets.
    #[func]
    pub fn sprite_layer_count(&self) -> i32 {
        self.layers.iter().filter(|l| l.sprite.is_some()).count() as i32
    }
}

impl AppearanceRig {
    /// Rebuilds all layers for `appearance`.
    pub fn set_appearance(&mut self, appearance: &Appearance) {
        self.sheet = anim_sheet();
        for l in self.layers.drain(..) {
            let mut node = l.node;
            node.queue_free();
        }
        for spec in render_layers(appearance) {
            let path = spec.layer.sheet_path(spec.variant);
            let (node, sprite) = if resource_exists(&path) {
                match godot::tools::try_load::<Texture2D>(&path) {
                    Ok(tex) => {
                        log_sheet_once(&path);
                        let mut s = Sprite2D::new_alloc();
                        s.set_texture(&tex);
                        s.set_centered(false);
                        s.set_offset(Vector2::new(-self.sheet.anchor[0], -self.sheet.anchor[1]));
                        s.set_hframes(self.sheet.columns as i32);
                        s.set_vframes(self.sheet.rows as i32);
                        s.set_self_modulate(color(spec.tint));
                        (s.clone().upcast::<Node2D>(), Some(s))
                    }
                    Err(e) => {
                        godot_warn!("failed to load {path}: {e}");
                        (placeholder(&spec), None)
                    }
                }
            } else {
                (placeholder(&spec), None)
            };
            let mut node = node;
            node.set_name(spec.layer.dir());
            self.base_mut().add_child(&node);
            self.layers.push(LayerNode { spec, node, sprite });
        }
        self.apply_frame();
    }

    pub fn set_anim(&mut self, anim: AnimState) {
        if anim != self.anim {
            self.anim = anim;
            self.anim_t = 0.0;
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
        self.apply_frame();
    }

    fn apply_frame(&mut self) {
        let frame = self.sheet.frame_index(self.anim, self.anim_t) as i32;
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
        for l in &mut self.layers {
            if let Some(s) = &mut l.sprite {
                s.set_frame(frame);
                continue;
            }
            if l.spec.layer == RenderLayer::Weapon {
                l.node.set_position(WEAPON_HAND + Vector2::new(0.0, bob));
                l.node.set_rotation(weapon_rot);
            } else {
                l.node.set_position(Vector2::new(0.0, bob));
            }
        }
        let has_sprites = self.layers.iter().any(|l| l.sprite.is_some());
        if !has_sprites {
            self.base_mut().set_rotation(dead_rot);
        }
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
