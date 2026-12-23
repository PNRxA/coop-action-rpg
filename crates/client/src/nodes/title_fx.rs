//! `TitleGlow`: light and atmosphere over the title screen backdrop: the lanterns' warm glow, the
//! light at the bottom of the shaft, daylight from above and drifting motes. Purely visual:
//! additive sprites (the same banded light textures as the in-game lights) with a subtle flicker,
//! and one particle emitter. Lives inside the title screen's UI root and goes with it. The
//! positions belong to the painted lanterns (`tools/artgen/redraw/ui_title.py`).

use godot::classes::cpu_particles_2d::{EmissionShape, Parameter};
use godot::classes::{CpuParticles2D, Gradient, INode2D, Node2D, Sprite2D};
use godot::prelude::*;

use super::lighting::{additive_material, unshaded_material};
use super::sheet_sprite::texture;

/// (texture, position, colour, base strength, flicker)
type Glow = (&'static str, [f32; 2], [f32; 3], f32, f32);

const GLOWS: [Glow; 7] = [
    // the lantern in the logo's O
    ("light_m", [152.0, 97.0], [1.0, 0.7, 0.38], 0.2, 0.08),
    // the chain down the middle of the shaft, near to far
    ("light_m", [424.0, 131.0], [1.0, 0.72, 0.4], 0.22, 0.08),
    ("light_glint", [424.0, 131.0], [1.0, 0.85, 0.55], 0.4, 0.1),
    ("light_s", [424.0, 199.0], [1.0, 0.7, 0.4], 0.16, 0.08),
    // the lamplighter on the gangway
    ("light_s", [509.0, 224.0], [1.0, 0.72, 0.4], 0.3, 0.12),
    // the lanterns below
    ("light_m", [424.0, 296.0], [1.0, 0.55, 0.32], 0.11, 0.04),
    ("light_glint", [424.0, 294.0], [1.0, 0.8, 0.5], 0.35, 0.06),
];

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct TitleGlow {
    base: Base<Node2D>,
    glows: Vec<(Gd<Sprite2D>, Color, f32, f32, f32)>,
    shafts: Vec<(Gd<Sprite2D>, f32)>,
    motes: Option<Gd<CpuParticles2D>>,
    t: f32,
}

#[godot_api]
impl INode2D for TitleGlow {
    fn ready(&mut self) {
        for (i, (tex, pos, col, strength, flicker)) in GLOWS.into_iter().enumerate() {
            let Some(t) = texture(&format!("res://assets/lights/{tex}.png")) else {
                continue;
            };
            let mut s = Sprite2D::new_alloc();
            s.set_texture(&t);
            s.set_position(Vector2::new(pos[0], pos[1]));
            s.set_material(&additive_material());
            self.base_mut().add_child(&s);
            let c = Color::from_rgba(col[0], col[1], col[2], 1.0);
            self.glows.push((s, c, strength, flicker, i as f32 * 2.3));
        }
        if let Some(t) = texture("res://assets/lights/shaft.png") {
            for (k, x) in [400.0f32, 455.0, 515.0].into_iter().enumerate() {
                let mut s = Sprite2D::new_alloc();
                s.set_texture(&t);
                s.set_centered(false);
                s.set_position(Vector2::new(x, -10.0));
                s.set_scale(Vector2::new(1.0, 1.4));
                s.set_material(&additive_material());
                self.base_mut().add_child(&s);
                self.shafts.push((s, k as f32 * 1.7));
            }
        }
        // Motes drifting up through the light.
        let mut p = CpuParticles2D::new_alloc();
        // Settings -> Graphics -> Particles.
        let n = (40.0 * super::prefs::particles()).round() as i32;
        p.set_amount(n.max(1));
        p.set_lifetime(9.0);
        p.set_pre_process_time(9.0);
        p.set_emission_shape(EmissionShape::RECTANGLE);
        p.set_emission_rect_extents(Vector2::new(190.0, 190.0));
        p.set_position(Vector2::new(430.0, 180.0));
        p.set_direction(Vector2::new(0.2, -1.0));
        p.set_spread(60.0);
        p.set_gravity(Vector2::new(0.0, -2.0));
        p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 2.0);
        p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 8.0);
        let mut g = Gradient::new_gd();
        let c = Color::from_rgba(1.0, 0.9, 0.65, 0.9);
        let e = Color::from_rgba(1.0, 0.9, 0.65, 0.0);
        g.set_offsets(&PackedFloat32Array::from(&[0.0, 0.3, 0.7, 1.0][..]));
        g.set_colors(&PackedColorArray::from(&[e, c, c, e][..]));
        p.set_color_ramp(&g);
        p.set_material(&unshaded_material());
        self.base_mut().add_child(&p);
        self.motes = Some(p);
        self.animate();
    }

    fn process(&mut self, delta: f64) {
        self.t += delta as f32;
        self.animate();
    }
}

impl TitleGlow {
    fn animate(&mut self) {
        // Calm picture: the lamps burn evenly.
        let t = super::prefs::steady(self.t, 0.0);
        let motes = super::prefs::particles() > 0.0 && !super::prefs::calm();
        if let Some(p) = &mut self.motes
            && p.is_visible() != motes
        {
            p.set_visible(motes);
        }
        for (s, c, strength, flicker, seed) in &mut self.glows {
            let w = (t * 6.1 + *seed).sin() * 0.6 + (t * 10.7 + *seed * 1.3).sin() * 0.4;
            let k = *strength * (1.0 + *flicker * w);
            s.set_modulate(Color::from_rgba(c.r * k, c.g * k, c.b * k, 1.0));
        }
        for (s, seed) in &mut self.shafts {
            // Slow breathing, out of phase per shaft.
            let k = 0.16 + 0.06 * (t * 0.5 + *seed).sin();
            s.set_modulate(Color::from_rgba(0.55 * k, 0.5 * k, 0.75 * k, 1.0));
        }
    }
}
