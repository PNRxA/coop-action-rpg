//! `RemotePlayer`: puppet for another player's character, interpolated from relayed snapshots.

use coop_protocol::{Appearance, PlayerState};
use godot::classes::{Label, Node2D};
use godot::prelude::*;

use super::appearance_rig::AppearanceRig;
use super::gv;
use crate::logic::interp::InterpBuffer;
use crate::logic::math::V2;

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct RemotePlayer {
    base: Base<Node2D>,
    pub player_name: String,
    rig: Option<Gd<AppearanceRig>>,
    label: Option<Gd<Label>>,
    interp: InterpBuffer,
    last: Option<PlayerState>,
}

#[godot_api]
impl RemotePlayer {
    #[func]
    pub fn has_state(&self) -> bool {
        self.last.is_some()
    }
}

impl RemotePlayer {
    pub fn setup(&mut self, name: &str, appearance: &Appearance) {
        self.player_name = name.to_owned();
        let mut rig = AppearanceRig::new_alloc();
        rig.bind_mut().set_appearance(appearance);
        let mut label = Label::new_alloc();
        label.set_text(name);
        label.add_theme_font_size_override("font_size", 8);
        label.set_position(Vector2::new(-30.0, -62.0));
        label.set_size(Vector2::new(60.0, 10.0));
        label.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        // Hidden until the first snapshot places the puppet.
        self.base_mut().set_visible(false);
        self.base_mut().add_child(&rig);
        self.base_mut().add_child(&label);
        self.rig = Some(rig);
        self.label = Some(label);
    }

    pub fn set_appearance(&mut self, appearance: &Appearance) {
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_appearance(appearance);
        }
    }

    pub fn push_state(&mut self, now: f64, s: PlayerState) {
        let pos = V2::from_arr(s.pos);
        // Large jumps (respawn/teleport) snap instead of sliding across the map.
        let teleport = self
            .last
            .is_some_and(|l| (V2::from_arr(l.pos) - pos).length() > 200.0);
        if self.last.is_none() || teleport {
            self.interp.reset(now, pos);
        } else {
            self.interp.push(now, pos, V2::from_arr(s.vel));
        }
        self.last = Some(s);
    }

    pub fn last_state(&self) -> Option<PlayerState> {
        self.last
    }

    /// Current displayed feet position.
    pub fn feet(&self) -> V2 {
        let p = self.base().get_global_position();
        V2::new(p.x, p.y)
    }

    pub fn update(&mut self, now: f64, dt: f32) {
        let Some(s) = self.last else { return };
        if let Some(p) = self.interp.sample(now) {
            self.base_mut().set_global_position(gv(p));
            self.base_mut().set_visible(true);
        }
        if let Some(rig) = &mut self.rig {
            let mut r = rig.bind_mut();
            r.set_anim(s.anim);
            r.set_facing(s.facing);
            r.advance(dt);
        }
    }
}
