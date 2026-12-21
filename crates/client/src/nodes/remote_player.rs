//! `RemotePlayer`: puppet for another player's character, interpolated from relayed snapshots.
//! Shows a nameplate with a health bar, a hit flash and a "DOWN" marker when downed.

use coop_protocol::{AnimState, Appearance, PlayerState};
use godot::classes::{Label, Node2D, Polygon2D, ShaderMaterial};
use godot::prelude::*;

use super::appearance_rig::AppearanceRig;
use super::fx::{flash_material, inherit_material, set_flash};
use super::{gv, rect_points};
use crate::logic::interp::InterpBuffer;
use crate::logic::math::V2;

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct RemotePlayer {
    base: Base<Node2D>,
    pub player_name: String,
    rig: Option<Gd<AppearanceRig>>,
    label: Option<Gd<Label>>,
    bar_fill: Option<Gd<Polygon2D>>,
    bar_root: Option<Gd<Node2D>>,
    interp: InterpBuffer,
    last: Option<PlayerState>,
    flash_mat: Option<Gd<ShaderMaterial>>,
    flash_t: f32,
    /// Cosmetic hit-stop: hold the displayed pose briefly when their hit lands.
    freeze_t: f32,
    /// Someone is reviving this player (shown on the nameplate).
    pub being_revived: bool,
    /// Current look (for the inspect panel).
    pub appearance: Appearance,
    /// Title under the name (`GameEvent::Profile`).
    title: Option<Gd<Label>>,
    has_title: bool,
    /// Cosmetic companion and nameplate badge (`Appearance::style`).
    companion: Option<Gd<super::companion::Companion>>,
    badge: Option<Gd<godot::classes::TextureRect>>,
    /// Displayed motion, for `--interp-log` (smoothness measurements).
    pub motion: MotionStats,
    snapped: bool,
    /// Wall clock of the last displayed position (motion stats).
    last_shown_at: Option<f64>,
}

/// How smoothly the puppet moved on screen since the last report.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MotionStats {
    pub frames: u32,
    /// Fastest displayed speed (px/s, teleports excluded).
    pub max_speed: f32,
    /// Frames faster than any real movement (a visible jump).
    pub jumps: u32,
    /// Frames the puppet stood still while its latest state said it was moving.
    pub stalls: u32,
    /// Interpolation delay at the end of the window (s).
    pub delay: f64,
}

/// Faster than a character ever moves (run, dash, falls): a displayed jump.
pub const JUMP_SPEED: f32 = 700.0;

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
        self.appearance = appearance.clone();
        let mut rig = AppearanceRig::new_alloc();
        // Composed in the background: many players arriving at once never stall a frame.
        rig.bind_mut().set_appearance_async(appearance);
        let mut label = Label::new_alloc();
        label.set_text(name);
        label.add_theme_font_size_override("font_size", 8);
        label.set_position(Vector2::new(-60.0, -62.0));
        label.set_size(Vector2::new(120.0, 10.0));
        label.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        // Bitmap fonts can't draw `outline_size` outlines: use the pre-outlined HUD font so
        // the name stays readable over bright backgrounds (crystal, lava, sky).
        super::theme::apply(&mut label);
        super::theme::use_outline_font(&mut label);
        // Title under the name (hidden until the player's profile names one).
        let mut title = Label::new_alloc();
        title.add_theme_font_size_override("font_size", 8);
        title.set_position(Vector2::new(-60.0, -61.0));
        title.set_size(Vector2::new(120.0, 10.0));
        title.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        title.add_theme_color_override("font_color", super::theme::COL_ACCENT);
        title.set_visible(false);
        super::theme::apply(&mut title);
        super::theme::use_outline_font(&mut title);
        let mat = flash_material();
        rig.set_material(&mat);
        inherit_material(&rig.clone().upcast());

        // Health bar under the name: 24x3 px.
        let mut bar_root = Node2D::new_alloc();
        bar_root.set_position(Vector2::new(-12.0, -50.0));
        let mut back = Polygon2D::new_alloc();
        back.set_polygon(&rect_points([-1.0, -1.0, 26.0, 5.0]));
        back.set_color(Color::from_rgba8(15, 10, 20, 220));
        let mut fill = Polygon2D::new_alloc();
        fill.set_polygon(&rect_points([0.0, 0.0, 24.0, 3.0]));
        fill.set_color(Color::from_rgba8(90, 220, 110, 255));
        bar_root.add_child(&back);
        bar_root.add_child(&fill);

        // The nameplate, title and health bar are UI over the world: the lighting's ambient
        // darkening must not dim them (children of the bar inherit the material).
        let ui = super::lighting::unshaded_material();
        label.set_material(&ui);
        title.set_material(&ui);
        bar_root.set_material(&ui);
        back.set_use_parent_material(true);
        fill.set_use_parent_material(true);
        // Hidden until the first snapshot places the puppet.
        self.base_mut().set_visible(false);
        self.base_mut().add_child(&rig);
        self.base_mut().add_child(&label);
        self.base_mut().add_child(&title);
        self.base_mut().add_child(&bar_root);
        self.rig = Some(rig);
        self.label = Some(label);
        self.title = Some(title);
        self.bar_fill = Some(fill);
        self.bar_root = Some(bar_root);
        self.flash_mat = Some(mat);
        self.apply_style();
    }

    /// Companion and nameplate cosmetics from the current look.
    fn apply_style(&mut self) {
        let style = self.appearance.style.clone();
        let mut owner = self.to_gd().upcast::<godot::classes::Node>();
        super::companion::sync(
            &mut owner,
            &mut self.companion,
            style.companion,
            &style.companion_name,
        );
        let plate = super::nameplate::plate_color(style.plate);
        if let Some(t) = &mut self.title {
            t.add_theme_color_override("font_color", plate);
        }
        let mut node = self.to_gd().upcast::<Node2D>();
        super::nameplate::sync_badge(&mut node, &mut self.badge, style.badge, -62.0);
    }

    /// The companion's light, for the lighting pass.
    pub fn companion_light(&self) -> Option<(crate::logic::math::V2, Color)> {
        self.companion.as_ref().and_then(|c| c.bind().light())
    }

    /// Species of the companion following this player (0 = none).
    pub fn companion_species(&self) -> u8 {
        self.companion
            .as_ref()
            .map_or(0, |c| c.bind().species() as u8)
    }

    /// Shows `title` under the name (`""` hides it); the name moves up to make room.
    pub fn set_title(&mut self, title: &str) {
        self.has_title = !title.is_empty();
        if let Some(t) = &mut self.title {
            t.set_text(title);
            t.set_visible(self.has_title);
        }
        if let Some(l) = &mut self.label {
            l.set_position(Vector2::new(
                -60.0,
                if self.has_title { -71.0 } else { -62.0 },
            ));
        }
        let y = if self.has_title { -71.0 } else { -62.0 };
        if let Some(b) = &mut self.badge {
            let x = b.get_position().x;
            b.set_position(Vector2::new(x, y));
        }
    }

    /// Local y (above the feet) where bubbles sit: just above the nameplate.
    pub fn bubble_y(&self) -> f32 {
        if self.has_title { -73.0 } else { -64.0 }
    }

    pub fn set_appearance(&mut self, appearance: &Appearance) {
        self.appearance = appearance.clone();
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_appearance_async(appearance);
            inherit_material(&rig.clone().upcast());
        }
        self.apply_style();
    }

    pub fn flash(&mut self, secs: f32) {
        self.flash_t = self.flash_t.max(secs);
    }

    pub fn freeze(&mut self, secs: f32) {
        self.freeze_t = self.freeze_t.max(secs);
    }

    pub fn is_downed(&self) -> bool {
        self.last.is_some_and(|s| s.anim == AnimState::Downed)
    }

    /// Displayed animation (latest snapshot).
    pub fn anim(&self) -> AnimState {
        self.last.map_or(AnimState::Idle, |s| s.anim)
    }

    fn refresh_plate(&mut self) {
        let Some(s) = self.last else { return };
        let frac = if s.max_hp > 0 {
            (s.hp as f32 / s.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let downed = s.anim == AnimState::Downed;
        if let Some(fill) = &mut self.bar_fill {
            fill.set_scale(Vector2::new(frac.max(0.001), 1.0));
            fill.set_color(if frac > 0.5 {
                Color::from_rgba8(90, 220, 110, 255)
            } else if frac > 0.25 {
                Color::from_rgba8(240, 200, 70, 255)
            } else {
                Color::from_rgba8(235, 70, 70, 255)
            });
        }
        let text = if downed && self.being_revived {
            format!("{} (reviving)", self.player_name)
        } else if downed {
            format!("{} DOWN", self.player_name)
        } else if s.anim == AnimState::Dead {
            format!("{} (dead)", self.player_name)
        } else {
            format!("{} (Combat {})", self.player_name, s.level)
        };
        if let Some(l) = &mut self.label {
            if l.get_text() != text.as_str() {
                l.set_text(&text);
                if let Some(b) = &mut self.badge {
                    let y = b.get_position().y;
                    b.set_position(Vector2::new(super::nameplate::badge_x(text.len()), y));
                }
            }
            l.set_modulate(if downed {
                Color::from_rgba8(255, 120, 120, 255)
            } else {
                Color::WHITE
            });
        }
    }

    pub fn push_state(&mut self, now: f64, s: PlayerState) {
        let pos = V2::from_arr(s.pos);
        // Large jumps (respawn/teleport) snap instead of sliding across the map.
        let teleport = self
            .last
            .is_some_and(|l| (V2::from_arr(l.pos) - pos).length() > 200.0);
        if self.last.is_none() {
            // Far players arrive at 5 Hz, near ones at 20 Hz (v13 interest management).
            self.interp = InterpBuffer::adaptive();
        }
        if self.last.is_none() || teleport {
            self.snapped = true;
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
        self.flash_t = (self.flash_t - dt).max(0.0);
        let flash = if self.flash_t > 0.0 { 0.85 } else { 0.0 };
        if let Some(m) = &mut self.flash_mat {
            set_flash(m, flash, Color::WHITE);
        }
        self.refresh_plate();
        if self.freeze_t > 0.0 {
            self.freeze_t -= dt;
            // Hit-stop pauses the puppet's clock too: afterwards it carries on from where it
            // stopped (the adaptive delay eases back) instead of snapping ahead.
            self.interp.pause(f64::from(dt));
            return;
        }
        if let Some(p) = self.interp.sample(now) {
            let before = self.base().get_global_position();
            let shown = self.base().is_visible();
            self.base_mut().set_global_position(gv(p));
            self.base_mut().set_visible(true);
            // Screen speed over the wall time since the last displayed frame: under load the
            // observer's own frames come late (the clock moved on further than one physics
            // step), and dividing by the step's `dt` counted every such hitch of the watching
            // client as a jump of the remote player (smoke `coop-eight` under machine load).
            let since = self.last_shown_at.map_or(f64::from(dt), |t| now - t);
            self.last_shown_at = Some(now);
            if shown && !self.snapped && dt > 0.0 {
                let step = (gv(p) - before).length();
                let speed = step / (since.max(f64::from(dt)) as f32);
                let m = &mut self.motion;
                m.frames += 1;
                m.max_speed = m.max_speed.max(speed);
                if speed > JUMP_SPEED {
                    m.jumps += 1;
                    if std::env::var_os("COOP_INTERP_DEBUG").is_some() {
                        godot_print!(
                            "[interp] jump {} step={step:.1} dt={dt:.4} anim={:?} vel=({:.0},{:.0}) delay={:.3} last_t={:.3} now={now:.3}",
                            self.player_name,
                            s.anim,
                            s.vel[0],
                            s.vel[1],
                            self.interp.delay,
                            self.interp.newest_t()
                        );
                        godot_print!(
                            "[interp]   from ({:.0},{:.0}) to ({:.0},{:.0}) samples {}",
                            before.x,
                            before.y,
                            p.x,
                            p.y,
                            self.interp.debug_samples()
                        );
                    }
                }
                if step < 0.01 && V2::from_arr(s.vel).length() > 60.0 {
                    m.stalls += 1;
                }
            }
            self.snapped = false;
            self.motion.delay = self.interp.delay;
        }
        if let Some(rig) = &mut self.rig {
            let mut r = rig.bind_mut();
            r.set_anim(s.anim);
            r.set_facing(s.facing);
            r.advance(dt);
        }
        let p = self.base().get_global_position();
        if let Some(c) = &mut self.companion {
            c.bind_mut()
                .update(crate::logic::math::V2::new(p.x, p.y), s.facing, dt);
        }
    }
}
