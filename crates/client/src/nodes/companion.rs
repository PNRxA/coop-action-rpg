//! `Companion`: a cosmetic pet following a player (local or remote). Its species and name come
//! from the owner's `Appearance::style`, so other players see it too. Top-level so it moves in
//! world space independently of its owner node; the glow pixels of its sheet are drawn again
//! unshaded, and glowing species add a small light (`light()`, read by the lighting pass).

use godot::classes::{AtlasTexture, Label, Node, Node2D, Sprite2D, Texture2D};
use godot::prelude::*;

use super::gv;
use crate::logic::companion::{Follow, flies};
use crate::logic::cosmetic_catalog::{CosExtra, Extra, catalog};
use crate::logic::math::V2;

const CELL: f32 = 16.0;
const ANCHOR: Vector2 = Vector2::new(8.0, 15.0);

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct Companion {
    base: Base<Node2D>,
    num: u8,
    id: String,
    sprite: Option<Gd<Sprite2D>>,
    glow: Option<Gd<Sprite2D>>,
    label: Option<Gd<Label>>,
    follow: Follow,
    moving: bool,
    light: Option<Color>,
    /// Seconds until the next idle chirp (only while it stands still).
    chirp_t: f32,
}

#[godot_api]
impl Companion {
    /// Species number (tests).
    #[func]
    pub fn species(&self) -> i32 {
        i32::from(self.num)
    }
}

fn def(num: u8) -> Option<&'static CosExtra> {
    catalog().extra(Extra::Companion, num)
}

impl Companion {
    /// Sets species and name; returns false if the species is unknown (caller removes it).
    pub fn configure(&mut self, num: u8, name: &str) -> bool {
        let Some(d) = def(num) else {
            return false;
        };
        let shown = if name.trim().is_empty() {
            d.name.clone()
        } else {
            name.trim().to_owned()
        };
        if num != self.num {
            self.num = num;
            self.id = d.id.clone();
            self.light = d.light.map(|[r, g, b]| Color::from_rgba8(r, g, b, 255));
            for n in [self.sprite.take(), self.glow.take()].into_iter().flatten() {
                let mut n = n;
                n.queue_free();
            }
            let tex = d
                .sheet
                .as_deref()
                .and_then(|p| godot::tools::try_load::<Texture2D>(p).ok());
            if let Some(tex) = tex {
                let mut s = Sprite2D::new_alloc();
                s.set_texture(&tex);
                s.set_centered(false);
                s.set_offset(-ANCHOR);
                s.set_material(&super::lighting::soft_material());
                s.set_hframes(4);
                s.set_vframes(2);
                self.base_mut().add_child(&s);
                self.sprite = Some(s);
            }
            if let Some(gtex) = d
                .glow_path()
                .and_then(|p| godot::tools::try_load::<Texture2D>(p).ok())
            {
                let mut g = Sprite2D::new_alloc();
                g.set_texture(&gtex);
                g.set_centered(false);
                g.set_offset(-ANCHOR);
                g.set_hframes(4);
                g.set_vframes(2);
                g.set_material(&super::lighting::unshaded_material());
                self.base_mut().add_child(&g);
                self.glow = Some(g);
            }
        }
        if self.label.is_none() {
            let mut l = Label::new_alloc();
            l.add_theme_font_size_override("font_size", 8);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_size(Vector2::new(80.0, 10.0));
            l.set_position(Vector2::new(-40.0, -CELL - 12.0));
            l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.75));
            super::theme::apply(&mut l);
            super::theme::use_outline_font(&mut l);
            l.set_material(&super::lighting::unshaded_material());
            self.base_mut().add_child(&l);
            self.label = Some(l);
        }
        // Only a name its owner gave it is shown (species names would crowd the screen).
        let named = !name.trim().is_empty();
        if let Some(l) = &mut self.label {
            l.set_text(&shown);
            l.set_visible(named);
        }
        let name = format!("Companion_{}", self.id);
        self.base_mut().set_name(&name);
        true
    }

    /// Follows the owner at `feet` (world px) facing `facing`.
    pub fn update(&mut self, feet: V2, facing: i8, dt: f32) {
        let flying = flies(&self.id);
        self.moving = self.follow.step(feet, facing, flying, dt);
        let pos = self.follow.pos;
        let face = self.follow.facing;
        // Now and then a soft chirp while it stands still (positional, culled by distance).
        self.chirp_t -= dt;
        if self.chirp_t <= 0.0 {
            let jitter = (self.follow.t * 13.7).fract() * 6.0;
            self.chirp_t = 9.0 + jitter;
            if !self.moving && self.follow.t > 3.0 {
                crate::nodes::audio::play_at(crate::logic::audio::ev::COMPANION_IDLE, pos);
            }
        }
        let row = i32::from(self.moving);
        let fps = if self.moving { 10.0 } else { 6.0 };
        let frame = row * 4 + ((self.follow.t * fps) as i32).rem_euclid(4);
        let mut base = self.base_mut();
        base.set_as_top_level(true);
        base.set_global_position(gv(pos));
        drop(base);
        for s in [&mut self.sprite, &mut self.glow].into_iter().flatten() {
            s.set_frame(frame);
            s.set_flip_h(face < 0);
        }
        if let Some(g) = &mut self.glow
            && g.get_use_parent_material()
        {
            g.set_use_parent_material(false);
        }
    }

    /// World position and colour of its light, for glowing species.
    pub fn light(&self) -> Option<(V2, Color)> {
        self.light
            .map(|c| (self.follow.pos + V2::new(0.0, -6.0), c))
    }

    pub fn feet(&self) -> V2 {
        self.follow.pos
    }

    /// A frame of the species' sheet, for menus (dressing room, inspect).
    pub fn icon(num: u8) -> Option<Gd<AtlasTexture>> {
        let d = def(num)?;
        let tex = godot::tools::try_load::<Texture2D>(d.sheet.as_deref()?).ok()?;
        let mut a = AtlasTexture::new_gd();
        a.set_atlas(&tex);
        a.set_region(Rect2::new(Vector2::ZERO, Vector2::new(CELL, CELL)));
        Some(a)
    }
}

/// Keeps `slot` in sync with `style` (creating, reconfiguring or removing the companion) as a
/// child of `owner`.
pub fn sync(owner: &mut Gd<Node>, slot: &mut Option<Gd<Companion>>, num: u8, name: &str) {
    if num == 0 {
        if let Some(mut c) = slot.take() {
            c.queue_free();
        }
        return;
    }
    let mut c = slot.take().unwrap_or_else(|| {
        let c = Companion::new_alloc();
        owner.add_child(&c);
        c
    });
    if c.bind_mut().configure(num, name) {
        *slot = Some(c);
    } else {
        c.queue_free();
    }
}
