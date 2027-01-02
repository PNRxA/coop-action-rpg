//! `GameCamera`: follows the local player with look-ahead, a vertical dead zone and smoothing,
//! and shakes with a trauma model ([`crate::logic::feel`]). Each client shakes only its own
//! camera, so effects never touch other players.

use godot::classes::{Camera2D, ICamera2D};
use godot::prelude::*;

use super::gv;
use crate::logic::feel::{CameraFollow, Trauma, clamp_view, room_for_bar, zone_view_limits};
use crate::logic::math::V2;
use crate::logic::tuning::{CameraTuning, ShakeTuning};
use coop_sim::view::VIEW;

#[derive(GodotClass)]
#[class(base = Camera2D, init)]
pub struct GameCamera {
    base: Base<Camera2D>,
    follow: Option<CameraFollow>,
    /// Zone bounds (left, top, right, bottom) the view is kept inside.
    limits: Option<[f32; 4]>,
    /// The developer tools' free camera (`freecam`): centre and zoom; the player is not followed.
    free: Option<(V2, f32)>,
    trauma: Trauma,
    cam: CameraTuning,
    shake: ShakeTuning,
    /// Something one works on, twice as large: where the view's middle goes ([`Self::look_close`]).
    close: Option<V2>,
    /// How close it is (0: not, 1: there).
    closer: f32,
    wants_close: bool,
    want_aside: f32,
    aside: f32,
    shifted: f32,
}

#[godot_api]
impl ICamera2D for GameCamera {
    fn ready(&mut self) {
        let mut b = self.base_mut();
        b.set_position_smoothing_enabled(false);
        b.set_ignore_rotation(false);
        // The world is drawn by the display's 640x360 world view (`nodes/display.rs`).
        if let Some(sv) = super::display::world_viewport() {
            b.set_custom_viewport(&sv);
        }
        b.make_current();
    }
}

#[godot_api]
impl GameCamera {
    /// Current trauma (0..1), for tests/debug.
    #[func]
    pub fn get_trauma(&self) -> f32 {
        self.trauma.value
    }
}

impl GameCamera {
    pub fn configure(&mut self, cam: CameraTuning, shake: ShakeTuning, limits: V2) {
        self.cam = cam;
        self.shake = shake;
        self.set_zone_limits(limits.x, limits.y);
    }

    /// Per-zone bounds (zones smaller than the view are centred). The camera clamps its own
    /// position instead of using `Camera2D` limits, so shake is applied after clamping and
    /// still reads at the edges of a zone.
    pub fn set_zone_limits(&mut self, w: f32, h: f32) {
        self.limits = Some(zone_view_limits(w, h));
    }

    pub fn add_trauma(&mut self, amount: f32) {
        // Gamepad rumble follows every camera kick (Settings -> Controls -> Vibration).
        super::prefs::rumble(
            amount.clamp(0.0, 1.0),
            (amount * 0.8).clamp(0.0, 1.0),
            0.08 + 0.25 * amount.clamp(0.0, 1.0),
        );
        self.trauma.add(amount);
    }

    /// Zoom and shake back to normal (the free camera went off).
    pub fn reset_view(&mut self) {
        let mut b = self.base_mut();
        b.set_zoom(Vector2::ONE);
        b.set_offset(Vector2::ZERO);
    }

    /// Free camera on (moved right away, also while the game is paused) or off.
    pub fn set_free(&mut self, at: Option<(V2, f32)>) {
        self.free = at;
        if let Some((pos, zoom)) = at {
            let mut b = self.base_mut();
            b.set_limit_enabled(false);
            b.set_zoom(Vector2::new(zoom, zoom));
            b.set_offset(Vector2::ZERO);
            b.set_rotation(0.0);
            b.set_global_position(gv(pos));
        }
    }

    /// Look this far to the right of the player (px; eased, never past the zone's edge), so that
    /// something on the screen has room beside them.
    pub fn look_aside(&mut self, px: f32) {
        self.want_aside = px;
    }

    /// Goes up to `at` until everything is twice as large, and back again with `None`. It never shows what is past the zone's edge.
    pub fn look_close(&mut self, at: Option<V2>) {
        if at.is_some() {
            self.close = at;
        }
        self.wants_close = at.is_some();
    }

    /// How far it does look aside now.
    pub fn shifted(&self) -> f32 {
        self.shifted
    }

    pub fn snap(&mut self, target: V2) {
        match &mut self.follow {
            Some(f) => f.snap(target, &self.cam),
            None => self.follow = Some(CameraFollow::new(target, &self.cam)),
        }
        if let Some(f) = self.follow {
            let low = room_for_bar(super::display::ui_scale());
            let pos = match self.limits {
                Some([l, t, r, b]) => clamp_view(f.pos, [l, t, r, b + low]),
                None => f.pos,
            };
            self.base_mut().set_global_position(gv(pos));
            self.base_mut().reset_smoothing();
        }
    }

    /// Advances follow + shake. Returns the camera centre (the audio listener position).
    pub fn update(&mut self, dt: f32, target: V2, vel: V2, facing: i8, on_floor: bool) -> V2 {
        if let Some((at, _)) = self.free {
            return at;
        }
        let cam = self.cam.clone();
        let follow = self
            .follow
            .get_or_insert_with(|| CameraFollow::new(target, &cam));
        let pos = follow.update(dt, target, vel, facing, on_floor, &cam);
        let low = room_for_bar(super::display::ui_scale());
        let within = |pos| match self.limits {
            Some([l, t, r, b]) => clamp_view(pos, [l, t, r, b + low]),
            None => pos,
        };
        let plain = within(pos);
        self.aside += (self.want_aside - self.aside) * (dt * 5.0).min(1.0);
        let pos = if self.aside.abs() < 0.5 {
            plain
        } else {
            within(V2::new(plain.x + self.aside.round(), plain.y))
        };
        self.shifted = pos.x - plain.x;
        // (It comes to rest at twice the size exactly, on a whole pixel.)
        let step = if super::prefs::calm() { 1.0 } else { dt * 4.0 };
        let to = f32::from(u8::from(self.wants_close));
        self.closer += (to - self.closer).clamp(-step, step);
        let (pos, zoom) = match self.close {
            Some(at) if self.closer > 0.0 => {
                let k = self.closer * self.closer * (3.0 - 2.0 * self.closer);
                let zoom = 1.0 + k;
                let c = pos + (at - pos) * k;
                // (Half a view from the edges there are, and no more than it was.)
                let (hw, hh) = (VIEW.x / 2.0, VIEW.y / 2.0);
                let slack = V2::new(hw - hw / zoom, hh - hh / zoom);
                let [l, t, r, b] = self.limits.unwrap_or([c.x, c.y, c.x, c.y]);
                let c = match self.limits {
                    Some(_) => V2::new(
                        c.x.clamp(l + hw - slack.x, (r - hw + slack.x).max(l + hw - slack.x)),
                        c.y.clamp(
                            t + hh - slack.y,
                            (b + low - hh + slack.y).max(t + hh - slack.y),
                        ),
                    ),
                    None => c,
                };
                (
                    if k < 1.0 {
                        c
                    } else {
                        V2::new(c.x.round(), c.y.round())
                    },
                    zoom,
                )
            }
            _ => (pos, 1.0),
        };
        self.trauma.tick(dt, self.shake.decay);
        let (offset, roll) = self.trauma.offset(&self.shake);
        // Player setting: screen shake intensity (0 = off).
        let k = super::prefs::shake_scale();
        let (offset, roll) = (offset * k, roll * k);
        let mut b = self.base_mut();
        b.set_limit_enabled(false);
        b.set_zoom(Vector2::new(zoom, zoom));
        b.set_global_position(gv(pos));
        b.set_offset(Vector2::new(offset.x.round(), offset.y.round()));
        b.set_rotation(roll);
        pos
    }
}
