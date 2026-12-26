//! What playing looks like: the instrument in a character's hands (sprites over an existing row of
//! the paper doll, `assets/instruments/instruments.json`) and the notes that float up from it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use godot::classes::{Node2D, Sprite2D, Texture2D};
use godot::prelude::*;
use serde::Deserialize;

use super::display::part;
use super::gv;
use crate::logic::math::V2;
use crate::logic::music::Instrument;
use crate::logic::music::scale::octave;

const ART: &str = "res://assets/instruments/";
const JSON: &str = include_str!("../../../../godot/assets/instruments/instruments.json");

#[derive(Debug, Deserialize)]
struct Art {
    anchor: [f32; 2],
    cell: [f32; 2],
    columns: u32,
    instruments: BTreeMap<String, Poses>,
}

#[derive(Debug, Deserialize)]
struct Poses {
    row: u32,
    rest: Pose,
    play: Vec<Pose>,
    note_at: [f32; 2],
}

#[derive(Debug, Deserialize)]
struct Pose {
    anim: String,
    frame: u32,
    cell: u32,
}

fn art() -> &'static Art {
    static A: OnceLock<Art> = OnceLock::new();
    A.get_or_init(|| serde_json::from_str(JSON).expect("instruments.json"))
}

impl Poses {
    fn at(&self, step: u32) -> &Pose {
        if step == 0 || self.play.is_empty() {
            &self.rest
        } else {
            &self.play[(step as usize - 1) % self.play.len()]
        }
    }
}

pub fn texture(name: &str) -> Option<Gd<Texture2D>> {
    super::theme::texture(&format!("{ART}{name}.png"))
}

/// An instrument in hand: its sprites on the character's rig.
pub struct Held {
    inst: Instrument,
    step: u32,
    /// (node, drawn in the skin's colour).
    layers: Vec<(Gd<Sprite2D>, bool)>,
}

impl Held {
    /// Row and frame the body shows.
    pub fn pose(&self) -> (&'static str, u32) {
        let p = poses(self.inst).at(self.step);
        (&p.anim, p.frame)
    }

    /// Shown, or out of sight while the body does something else.
    pub fn set_shown(&mut self, on: bool) {
        for (s, _) in &mut self.layers {
            s.set_visible(on);
        }
    }

    /// Another look: over the body again, hands in its skin, the glow unlit.
    pub fn refresh(&mut self, skin: Color) {
        self.show(skin);
        if let Some((g, _)) = self.layers.last_mut() {
            g.set_use_parent_material(false);
        }
    }

    fn show(&mut self, skin: Color) {
        let a = art();
        let p = poses(self.inst);
        let frame = (p.row * a.columns + p.at(self.step).cell) as i32;
        for (s, hands) in &mut self.layers {
            s.set_frame(frame);
            if *hands {
                s.set_self_modulate(skin);
            }
        }
    }
}

fn poses(i: Instrument) -> &'static Poses {
    &art().instruments[i.key()]
}

/// Brings what a rig holds to `inst` at `step`. True if anything changed.
pub fn hold(
    rig: &Gd<Node2D>,
    held: &mut Option<Held>,
    inst: Option<Instrument>,
    step: u32,
    skin: Color,
) -> bool {
    let Some(inst) = inst else {
        let Some(old) = held.take() else {
            return false;
        };
        for (mut s, _) in old.layers {
            s.queue_free();
        }
        return true;
    };
    if let Some(h) = held {
        if h.inst == inst && h.step == step {
            return false;
        }
        (h.inst, h.step) = (inst, step);
        h.show(skin);
        return true;
    }
    let a = art();
    let mut rig = rig.clone();
    let mut layers = Vec::new();
    for (name, behind, hands, glow) in [
        ("held_back", true, false, false),
        ("held", false, false, false),
        ("hands", false, true, false),
        ("held_glow", false, false, true),
    ] {
        let Some(tex) = texture(name) else { continue };
        let mut s = Sprite2D::new_alloc();
        s.set_texture(&tex);
        s.set_centered(false);
        s.set_offset(Vector2::new(-a.anchor[0], -a.anchor[1]));
        s.set_hframes(a.columns as i32);
        s.set_vframes((tex.get_height() as f32 / a.cell[1]) as i32);
        s.set_draw_behind_parent(behind);
        if behind {
            s.set_z_index(-1);
        }
        if glow {
            s.set_material(&super::lighting::unshaded_material());
        }
        rig.add_child(&s);
        layers.push((s, hands));
    }
    let mut h = Held { inst, step, layers };
    h.show(skin);
    *held = Some(h);
    true
}

/// How many notes float at once, how long and how far up.
const FLOATING: usize = 32;
const FLOAT_SECS: f32 = 1.3;
const FLOAT_UP: f32 = 30.0;

struct Floating {
    node: Gd<Sprite2D>,
    from: V2,
    sway: f32,
    t: f32,
}

/// The notes in the air of a session.
pub struct NotesInAir {
    root: Gd<Node2D>,
    notes: Vec<Floating>,
    count: u32,
}

impl NotesInAir {
    pub fn new(world: &mut Gd<Node2D>) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("NotesInAir");
        root.set_z_index(25);
        world.add_child(&root);
        Self {
            root,
            notes: Vec::new(),
            count: 0,
        }
    }

    /// A note rises from the instrument of somebody standing at `feet`. Low notes are amber, high
    /// ones pale blue.
    /// (`theirs`: another player's.)
    pub fn rise(&mut self, inst: Instrument, note: u8, feet: V2, facing: i8, theirs: bool) {
        if super::prefs::particles() <= 0.0 {
            return;
        }
        let Some(tex) = texture("notes") else { return };
        self.count += 1;
        let a = art();
        let at = poses(inst).note_at;
        let from = V2::new(
            feet.x + (at[0] - a.anchor[0]) * f32::from(facing.signum()),
            feet.y + at[1] - a.anchor[1],
        );
        let id = if self.notes.len() < FLOATING {
            let mut s = Sprite2D::new_alloc();
            s.set_texture(&tex);
            s.set_hframes((tex.get_width() / 8).max(1));
            s.set_material(&super::lighting::unshaded_material());
            self.root.add_child(&s);
            self.notes.push(Floating {
                node: s,
                from,
                sway: 0.0,
                t: 0.0,
            });
            self.notes.len() - 1
        } else {
            self.count as usize % FLOATING
        };
        let f = &mut self.notes[id];
        f.from = from;
        f.t = 0.0;
        f.sway = if self.count.is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let kinds = f.node.get_hframes().max(1);
        f.node.set_frame((self.count as i32).rem_euclid(kinds));
        let c = match (inst, octave(note)) {
            (Instrument::Drum, _) => Color::from_rgba8(240, 170, 120, 255),
            (_, 0) => Color::from_rgba8(255, 196, 96, 255),
            (_, 1) => Color::from_rgba8(255, 236, 170, 255),
            (_, 2) => Color::from_rgba8(180, 238, 214, 255),
            _ => Color::from_rgba8(176, 212, 255, 255),
        };
        f.node.set_self_modulate(c);
        let layer = if theirs { part::OTHERS } else { 1 };
        f.node.set_visibility_layer(layer);
        f.node.set_visible(true);
        f.node.set_position(gv(from));
    }

    pub fn tick(&mut self, dt: f32) {
        for f in self.notes.iter_mut().filter(|f| f.t < FLOAT_SECS) {
            f.t += dt;
            let k = (f.t / FLOAT_SECS).min(1.0);
            let sway = super::prefs::still((f.t * 5.0).sin() * 4.0, 0.0);
            let x = sway * f.sway + 6.0 * f.sway * k;
            let y = -FLOAT_UP * (1.0 - (1.0 - k) * (1.0 - k));
            f.node.set_position(gv(f.from + V2::new(x, y)).round());
            let fade = ((1.0 - k) * 3.0).min(1.0);
            f.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, fade));
            f.node.set_visible(k < 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_instrument_has_its_poses() {
        let sheet: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../godot/assets/characters/anim.json"
        ))
        .unwrap();
        let rows = &sheet["animations"];
        let a = art();
        for i in Instrument::ALL {
            let p = &a.instruments[i.key()];
            assert!(!p.play.is_empty(), "{}", i.key());
            for q in p.play.iter().chain([&p.rest]) {
                let frames = rows[q.anim.as_str()]["frames"].as_u64();
                assert!(u64::from(q.frame) < frames.unwrap() && q.cell < a.columns);
            }
            assert!(p.at(0).cell == p.rest.cell && p.at(1).cell == p.play[0].cell);
        }
    }
}
