//! Settings -> Access -> Outlines and "Show where I am": a crisp line around a sprite in a colour
//! of the player's choice, and the arrow over their own character.
//!
//! An outline is a second sprite with the rim shader (`shaders/enemy_rim.gdshader`) that shows
//! nothing but one pixel of colour around the pose and one dark pixel around that, so it reads on
//! bright ground too. It is unshaded: the same in the dark and with lighting off. The sprites are
//! made the first time an outline is asked for; with the options off they cost nothing.

use godot::classes::{INode2D, Node, Node2D, ShaderMaterial, Sprite2D};
use godot::prelude::*;

use super::fx::rim_material;
use super::{gv, prefs};
use crate::logic::access::Outline;
use crate::logic::marker::{self, Point};
use crate::logic::math::V2;

thread_local! {
    static SAID: std::cell::RefCell<std::collections::BTreeSet<u32>> = const {
        std::cell::RefCell::new(std::collections::BTreeSet::new())
    };
}

/// `0xRRGGBB`, opaque.
pub fn rgb(hex: u32) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

/// The outline of one sprite, drawn right behind it.
#[derive(Default)]
pub struct SpriteOutline {
    made: Option<(Gd<Sprite2D>, Gd<ShaderMaterial>)>,
    on: bool,
    color: Option<u32>,
    wide: bool,
}

impl SpriteOutline {
    /// Follows `src` (texture, frame, place): call every frame. `want` off, or `src` hidden:
    /// nothing is drawn.
    pub fn follow(&mut self, src: &Gd<Sprite2D>, want: Outline) {
        let Some(hex) = want.rgb().filter(|_| src.is_visible()) else {
            if self.on {
                self.on = false;
                if let Some((s, _)) = &mut self.made {
                    s.set_visible(false);
                }
            }
            return;
        };
        if self.made.is_none() {
            let Some(mut parent) = src.get_parent() else {
                return;
            };
            let mut s = Sprite2D::new_alloc();
            s.set_name("outline");
            let mut m = rim_material();
            for (name, v) in [("strength", 1.0f32), ("inner", 0.0), ("edge", 1.0)] {
                m.set_shader_parameter(name, &v.to_variant());
            }
            s.set_material(&m);
            s.set_z_index(src.get_z_index());
            parent.add_child(&s);
            parent.move_child(&s, src.get_index());
            // (The first of each colour: a pit of spikes would fill the log.)
            if parent.is_inside_tree() && SAID.with(|s| s.borrow_mut().insert(hex)) {
                let around = parent.get_path();
                godot_print!("[look] outline {hex:06x} around {around}");
            }
            self.made = Some((s, m));
        }
        let Some((s, m)) = &mut self.made else {
            return;
        };
        if !self.on {
            self.on = true;
            s.set_visible(true);
        }
        let wide = prefs::high_contrast();
        if self.color != Some(hex) || self.wide != wide {
            self.color = Some(hex);
            self.wide = wide;
            m.set_shader_parameter("rim_color", &rgb(hex).to_variant());
            let px: f32 = if wide { 2.0 } else { 1.0 };
            m.set_shader_parameter("ring_px", &px.to_variant());
        }
        // (The owner of a flash material hands it to every child.)
        if s.get_use_parent_material() {
            s.set_use_parent_material(false);
        }
        let tex = src.get_texture();
        if s.get_texture() != tex {
            let (h, v) = (src.get_hframes(), src.get_vframes());
            if let Some(t) = &tex {
                s.set_texture(t);
                let cell = t.get_size() / Vector2::new(h as f32, v as f32);
                m.set_shader_parameter("cell", &cell.to_variant());
            }
            s.set_hframes(h);
            s.set_vframes(v);
            s.set_centered(src.is_centered());
        }
        s.set_frame(src.get_frame());
        s.set_offset(src.get_offset());
        s.set_transform(src.get_transform());
    }
}

/// The arrow over the local player's head: on top of the whole world, never outside the view.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct PlayerMarker {
    base: Base<Node2D>,
    /// What is drawn: the colour, and whether the arrow points up (from below the feet).
    drawn: Option<(u32, bool)>,
    t: f32,
}

impl PlayerMarker {
    pub fn add_to(world: &mut Gd<Node2D>) -> Gd<Self> {
        let mut m = Self::new_alloc();
        m.set_name("PlayerMarker");
        m.set_z_index(3000);
        m.set_z_as_relative(false);
        m.set_material(&super::lighting::unshaded_material());
        m.set_visible(false);
        m.set_visibility_layer(super::display::part::NAMES);
        world.add_child(&m.clone().upcast::<Node>());
        m
    }

    /// One that stays where it is put (the picture on the Access page).
    pub fn preview() -> Gd<Self> {
        let mut m = Self::new_alloc();
        m.bind_mut().drawn = Some((prefs::outline_me().rgb().unwrap_or(0xffffff), false));
        m
    }

    /// Per frame. `view` is the middle of the picture.
    pub fn update(&mut self, feet: V2, view: V2, dt: f32) {
        let on = prefs::marker();
        if self.base().is_visible() != on {
            self.base_mut().set_visible(on);
            godot_print!("[look] marker {}", if on { "on" } else { "off" });
        }
        if !on {
            return;
        }
        self.t += dt;
        let (at, up) = marker::place(feet, view);
        // A slow nod of one pixel; still with the calm picture.
        let nod = prefs::steady(marker::nod(self.t), 0.0);
        let to = gv(V2::new(at.x, at.y + nod)).round();
        self.base_mut().set_global_position(to);
        let look = (prefs::outline_me().rgb().unwrap_or(0xffffff), up);
        if self.drawn != Some(look) {
            self.drawn = Some(look);
            self.base_mut().queue_redraw();
        }
    }
}

#[godot_api]
impl INode2D for PlayerMarker {
    fn draw(&mut self) {
        let Some((hex, up)) = self.drawn else {
            return;
        };
        let fill = rgb(hex);
        let shade = fill.darkened(0.25);
        let ink = super::theme::COL_INK;
        let mut b = self.base_mut();
        for (y, row) in marker::ART.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let col = match Point::of(c) {
                    Point::None => continue,
                    Point::Ink => ink,
                    Point::Fill => fill,
                    Point::Shade => shade,
                };
                let h = marker::ART.len() as f32;
                let py = if up { y as f32 } else { -1.0 - y as f32 };
                let px = x as f32 - (row.len() / 2) as f32;
                debug_assert!(py.abs() <= h);
                b.draw_rect(
                    Rect2::new(Vector2::new(px, py), Vector2::new(1.0, 1.0)),
                    col,
                );
            }
        }
    }
}
