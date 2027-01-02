//! `RemotePlayer`: puppet for another player's character, interpolated from relayed snapshots.
//! Shows a nameplate with a health bar, a hit flash and a "DOWN" marker when downed.

use coop_protocol::{AnimState, Appearance, PlayerState};
use godot::classes::{Label, Node2D, Polygon2D, ShaderMaterial};
use godot::prelude::*;

use super::appearance_rig::AppearanceRig;
use super::display::part;
use super::fx::{flash_material, inherit_material, set_flash};
use super::{gv, rect_points};
use crate::logic::coop::weapon_from_id;
use crate::logic::interp::InterpBuffer;
use crate::logic::math::V2;
use crate::logic::moves::{ComboGuess, Trail, is_attack};
use crate::logic::nameplates::{Placed, Plate, ROW_H};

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
    /// Nameplate declutter (`logic/nameplates.rs`): shown, rows climbed, name / title widths.
    plate: Placed,
    /// In a friendly duel: the light that is left, shown in place of health; counted in hits?
    duel: Option<(u16, bool)>,
    notches: Vec<Gd<Polygon2D>>,
    name_w: f32,
    title_w: f32,
    /// Which swing of a combo each of their attacks is (`logic/moves.rs`).
    combo: ComboGuess,
    /// Their last swing's effect, until the puppet strikes: direction, weapon byte, since when.
    arc: Option<([i8; 2], u8, f64)>,
    /// Time of the last `update`.
    clock: f64,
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
        label.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        // Bitmap fonts can't draw `outline_size` outlines: the pre-outlined HUD font on a
        // translucent dark backing the width of the name, so it reads over bright backgrounds
        // (crystal, lava, sky) and over other players.
        super::theme::apply(&mut label);
        super::theme::use_outline_font(&mut label);
        super::theme::world_text_backing(&mut label);
        // Title under the name (hidden until the player's profile names one).
        let mut title = Label::new_alloc();
        title.add_theme_font_size_override("font_size", 8);
        title.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        title.add_theme_color_override("font_color", super::theme::COL_ACCENT);
        title.set_visible(false);
        super::theme::apply(&mut title);
        super::theme::use_outline_font(&mut title);
        super::theme::world_text_backing(&mut title);
        let mat = flash_material();
        rig.set_material(&mat);
        inherit_material(&rig.clone().upcast());

        // Health bar under the name: 24x3 px.
        let mut bar_root = Node2D::new_alloc();
        bar_root.set_position(Vector2::new(-12.0, -50.0));
        let mut back = Polygon2D::new_alloc();
        back.set_polygon(&rect_points([-1.0, -1.0, 26.0, 5.0]));
        back.set_color(super::theme::alpha(super::theme::COL_PIT, 0.86));
        let mut fill = Polygon2D::new_alloc();
        fill.set_polygon(&rect_points([0.0, 0.0, 24.0, 3.0]));
        fill.set_color(super::theme::COL_HP_OK);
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
        for n in [&mut label, &mut title] {
            n.set_visibility_layer(part::NAMES);
        }
        bar_root.set_visibility_layer(part::NAMES);
        self.base_mut().set_visibility_layer(part::OTHERS);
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
        self.plate = Placed {
            shown: true,
            rows: 0,
        };
        self.apply_style();
        self.measure_name();
    }

    /// Name row's y above the feet (the title, when shown, sits under it).
    fn name_y(&self) -> f32 {
        if self.has_title { -71.0 } else { -62.0 }
    }

    /// Re-measures the name after a text change (its backing is as wide as the text).
    fn measure_name(&mut self) {
        if let Some(l) = &mut self.label {
            l.reset_size();
            self.name_w = l.get_minimum_size().x.max(8.0);
        }
        self.layout_plate();
    }

    /// Places name, title and badge for the current declutter result.
    fn layout_plate(&mut self) {
        let y = self.name_y() - f32::from(self.plate.rows) * ROW_H;
        let (shown, has_title) = (self.plate.shown, self.has_title);
        let (nw, tw) = (self.name_w, self.title_w);
        if let Some(l) = &mut self.label {
            l.set_visible(shown);
            l.set_size(Vector2::new(nw, 10.0));
            l.set_position(Vector2::new((-nw / 2.0).round(), y));
        }
        if let Some(t) = &mut self.title {
            t.set_visible(shown && has_title);
            t.set_size(Vector2::new(tw, 10.0));
            t.set_position(Vector2::new((-tw / 2.0).round(), y + 10.0));
        }
        if let Some(b) = &mut self.badge {
            b.set_visible(shown);
            b.set_position(Vector2::new(super::nameplate::badge_x_w(nw), y));
        }
    }

    /// This player's nameplate for the declutter pass (`logic/nameplates.rs`).
    pub fn plate(&self, me: V2) -> Plate {
        let feet = self.feet();
        let badge = if self.badge.is_some() { 12.0 } else { 0.0 };
        Plate {
            x: feet.x - badge / 2.0,
            top: feet.y + self.name_y(),
            w: self
                .name_w
                .max(if self.has_title { self.title_w } else { 0.0 })
                + badge,
            h: if self.has_title { 20.0 } else { 10.0 },
            dist: (feet - me).length(),
            urgent: self.is_downed(),
        }
    }

    /// Applies the declutter result (shown / hidden, rows climbed).
    pub fn set_plate(&mut self, p: Placed) {
        if p != self.plate {
            self.plate = p;
            self.layout_plate();
        }
    }

    /// Companion and nameplate cosmetics from the current look.
    fn apply_style(&mut self) {
        let style = self.appearance.style.clone();
        let mut owner = self.to_gd().upcast::<godot::classes::Node>();
        super::companion::sync(&mut owner, &mut self.companion, &style);
        if let Some(c) = &mut self.companion {
            c.set_visibility_layer(part::OTHERS);
        }
        let plate = super::nameplate::plate_color(style.plate);
        if let Some(t) = &mut self.title {
            t.add_theme_color_override("font_color", plate);
        }
        let mut node = self.to_gd().upcast::<Node2D>();
        super::nameplate::sync_badge(&mut node, &mut self.badge, style.badge, -62.0);
        self.layout_plate();
    }

    /// The companion following this player, if any.
    pub fn companion(&self) -> Option<Gd<super::companion::Companion>> {
        self.companion.clone()
    }

    /// Whether this player's own name is up (their companion's goes with it).
    pub fn plate_shown(&self) -> bool {
        self.plate.shown
    }

    /// Hides the companion (it naps on its owner's companion bed meanwhile).
    pub fn set_companion_hidden(&mut self, hidden: bool) {
        if let Some(c) = &mut self.companion {
            c.bind_mut().set_napping(hidden);
        }
    }

    /// The companion's light, for the lighting pass.
    pub fn companion_light(&self) -> Option<(crate::logic::math::V2, Color, f32)> {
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
            if t.get_text() != title {
                t.set_text(title);
            }
            t.reset_size();
            self.title_w = t.get_minimum_size().x;
        }
        self.layout_plate();
    }

    /// Local y (above the feet) where bubbles sit: just above the nameplate.
    pub fn bubble_y(&self) -> f32 {
        (if self.has_title { -73.0 } else { -64.0 }) - f32::from(self.plate.rows) * ROW_H
    }

    pub fn set_appearance(&mut self, appearance: &Appearance) {
        self.appearance = appearance.clone();
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_appearance_async(appearance);
            inherit_material(&rig.clone().upcast());
        }
        self.apply_style();
    }

    /// An instrument in hand (`game/music.rs`).
    pub fn set_instrument(&mut self, inst: Option<crate::logic::music::Instrument>, step: u32) {
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_instrument(inst, step, &self.appearance);
        }
    }

    pub fn facing(&self) -> i8 {
        self.last.map_or(1, |s| s.facing)
    }

    pub fn flash(&mut self, secs: f32) {
        self.flash_t = self.flash_t.max(secs);
    }

    pub fn freeze(&mut self, secs: f32) {
        self.freeze_t = self.freeze_t.max(secs);
    }

    /// They swung (`AttackStarted`; `weapon` is its class byte). Returns whether the effect is to be
    /// drawn now: with moves of their own it waits for the blow ([`Self::take_arc`]).
    pub fn swung(&mut self, dir: [i8; 2], weapon: u8) -> bool {
        let class = weapon_from_id(weapon & 0x7f);
        (self.combo).swung(self.clock, class, weapon & 0x80 != 0);
        let waits = self.rig.as_ref().is_some_and(|r| r.bind().has_moves());
        self.arc = waits.then_some((dir, weapon, self.clock));
        !waits
    }

    /// The effect of a swing whose blow the puppet shows now: direction, weapon byte.
    pub fn take_arc(&mut self) -> Option<([i8; 2], u8, Trail)> {
        let (dir, weapon, since) = self.arc?;
        // (A swing that never showed: they were hurt, or its state was lost.)
        if self.clock > since + 0.3 {
            self.arc = None;
            return None;
        }
        let trail = self.rig.as_mut()?.bind_mut().take_trail()?;
        self.arc = None;
        Some((dir, weapon, trail))
    }

    /// Placed and shown.
    pub fn is_visible_now(&self) -> bool {
        self.last.is_some() && self.base().is_visible()
    }

    pub fn is_downed(&self) -> bool {
        self.last.is_some_and(|s| s.anim == AnimState::Downed)
    }

    /// Displayed animation (latest snapshot).
    pub fn anim(&self) -> AnimState {
        self.last.map_or(AnimState::Idle, |s| s.anim)
    }

    /// Their light in a friendly duel, for as long as it lasts.
    pub fn set_duel(&mut self, light: Option<(u16, bool)>) {
        if self.duel == light {
            return;
        }
        let was = self.duel.is_some();
        self.duel = light;
        if was != light.is_some() {
            for mut n in std::mem::take(&mut self.notches) {
                n.queue_free();
            }
            if let (Some(_), Some(root)) = (light, &mut self.bar_root) {
                // (Notched, as on the strip: it is no health.)
                // (Twelve flames are too many for a bar this small: a notch every three.)
                let n = 4;
                for i in 1..n {
                    let x = (24.0 * i as f32 / n as f32).round() - 0.5;
                    let mut p = Polygon2D::new_alloc();
                    p.set_polygon(&rect_points([x, 0.0, 1.0, 3.0]));
                    p.set_color(super::theme::COL_PIT);
                    p.set_use_parent_material(true);
                    root.add_child(&p);
                    self.notches.push(p);
                }
            }
        }
    }

    fn refresh_plate(&mut self) {
        let Some(s) = self.last else { return };
        let frac = if let Some((light, hits)) = self.duel {
            use crate::logic::duel::{FULL, HITS, hits_left};
            if hits {
                f32::from(hits_left(light)) / f32::from(HITS)
            } else {
                f32::from(light) / f32::from(FULL)
            }
        } else if s.max_hp > 0 {
            (s.hp as f32 / s.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let downed = s.anim == AnimState::Downed;
        if let Some(fill) = &mut self.bar_fill {
            fill.set_scale(Vector2::new(frac.max(0.001), 1.0));
            fill.set_color(if self.duel.is_some() {
                super::duel_hud::COL_LIGHT
            } else if super::prefs::colorblind() && !(0.25..=0.5).contains(&frac) {
                if frac > 0.5 {
                    super::theme::good()
                } else {
                    super::theme::bad()
                }
            } else if frac > 0.5 {
                super::theme::COL_HP_OK
            } else if frac > 0.25 {
                super::theme::COL_HP_LOW
            } else {
                super::theme::COL_HP_CRIT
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
        let mut changed = false;
        if let Some(l) = &mut self.label {
            if l.get_text() != text.as_str() {
                l.set_text(&text);
                changed = true;
            }
            l.set_modulate(if downed {
                super::theme::bad()
            } else {
                Color::WHITE
            });
        }
        if changed {
            self.measure_name();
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
        self.clock = now;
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
            if let Some(swing) = self.combo.due(now, is_attack(s.anim)) {
                r.swing(swing);
            }
            // (Whoever stands or walks neither rises nor falls.)
            r.set_air(s.vel[1].abs() > 12.0);
            r.set_anim(s.anim);
            r.set_aim(s.aim);
            r.set_facing(s.facing);
            r.advance(dt);
        }
        let p = self.base().get_global_position();
        if let Some(c) = &mut self.companion {
            if s.aim != 0 {
                c.bind_mut().note_fight();
            }
            c.bind_mut()
                .update(crate::logic::math::V2::new(p.x, p.y), s.facing, s.anim, dt);
        }
    }
}
