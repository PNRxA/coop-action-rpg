//! `KitFx`: draws everything the ability layer puts in the world — projectiles, areas, cast and
//! pulse rings, lure decoys, Hearthmend channels, shells and status marks over players and
//! enemies — from a plain [`KitFrame`] the game fills every tick (immediate-mode `_draw`).
//!
//! Every effect is a sheet of `assets/vfx/vfx.json`, drawn at its own size on whole pixels: its
//! bright edge is the edge of the hit area. Two nodes share a frame: areas, rings, shells and
//! channels are drawn **behind** the characters (a party's effects never cover a wind-up pose or a
//! player), shots and marks in front.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::gv;
use crate::logic::kit::data::StatusKind;
use crate::logic::kit::status::mask_statuses;
use crate::logic::math::V2;
use crate::logic::vfx::SheetDef;

#[derive(Debug, Clone, Copy)]
pub struct FxShot {
    pub pos: V2,
    /// Flight direction (velocity): mirrored for left, turned by a quarter for up and down.
    pub dir: V2,
    pub age: f32,
    pub art: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct FxArea {
    pub center: V2,
    /// Which way it was cast (box-shaped specials).
    pub facing: f32,
    /// 0..1 through its life.
    pub frac: f32,
    /// Seconds since it started (effect sheet frames).
    pub age: f32,
    /// Sheets from the bottom up (a rim at the edge of the area, then its core).
    pub art: &'static [&'static str],
    /// Cast by us (a friend's lingering effects are drawn thinner).
    pub mine: bool,
}

/// A wave or a gathering cast around a point: `frac` picks the frame.
#[derive(Debug, Clone, Copy)]
pub struct FxRing {
    pub pos: V2,
    pub frac: f32,
    pub color: Color,
    pub art: &'static str,
}

/// The effect sheets of each ability, class special and relic wave (areas: from the bottom up).
const ART: [(&str, &[&str]); 29] = [
    ("cinder_bolt", &["ability_cinder_bolt"]),
    ("rootquake", &["ability_rootquake"]),
    ("gyre_cut", &["ability_gyre_cut"]),
    ("lantern_pulse", &["ability_lantern_pulse"]),
    ("moonhook", &["ability_moonhook"]),
    ("glare_lure", &["ability_glare_burst"]),
    ("quickening_chime", &["ability_quickening_chime"]),
    ("rime_thistle", &["ability_rime_thistle"]),
    ("spore_veil", &["ability_spore_veil"]),
    ("gale_lance", &["ability_gale_lance"]),
    (
        "sough_vortex",
        &["ability_sough_rim", "ability_sough_vortex"],
    ),
    (
        "updraft_whirl",
        &["ability_updraft_rim", "ability_updraft_whirl"],
    ),
    ("Short blade", &["special_riposte_flurry"]),
    ("Long blade", &["special_crescent_wave"]),
    ("Hammer", &["special_earthsplitter"]),
    ("Spear", &["special_lunge"]),
    ("Axe", &["special_cleaving_whirl"]),
    ("Staff", &["special_ember_burst"]),
    ("wave", &["brim_wave"]),
    ("cast", &["cast_gather"]),
    // Named gear (`logic/named/fight.rs`, `sign`).
    ("named_shade_cut", &["named_shade_cut"]),
    ("named_quake", &["named_quake"]),
    ("named_axe", &["named_axe"]),
    ("named_knock", &["named_knock"]),
    ("named_shell_burst", &["named_shell_burst"]),
    ("named_feathers", &["named_feathers"]),
    ("named_glint", &["named_glint"]),
    ("named_echo", &["named_echo"]),
    ("shot_arrow", &["shot_arrow"]),
];

/// The sheets of ability `id`, of a weapon class's special (by its name), of the relic wave
/// (`wave`) or of any cast's wind-up (`cast`). Empty for abilities that only touch the caster.
pub fn art_of(id: &str) -> &'static [&'static str] {
    ART.iter().find(|a| a.0 == id).map_or(&[], |a| a.1)
}

/// Seconds an area's art plays on after its last hit (a burst finishes its follow-through).
pub fn art_secs(art: &[&str]) -> f32 {
    art.iter()
        .filter_map(|k| super::fx::sheet(k))
        .filter(|d| !d.looping)
        .map(|d| d.duration())
        .fold(0.0, f32::max)
}

/// One cell of any effect sheet, put down as it is (named gear).
#[derive(Debug, Clone, Copy)]
pub struct Loose {
    pub key: &'static str,
    pub at: V2,
    pub left: bool,
    pub age: f32,
    /// This frame, instead of the one by its age.
    pub frame: Option<u32>,
    pub alpha: f32,
    /// Behind the characters.
    pub back: bool,
}

/// Everything to draw this frame.
#[derive(Debug, Clone, Default)]
pub struct KitFrame {
    pub shots: Vec<FxShot>,
    pub areas: Vec<FxArea>,
    pub rings: Vec<FxRing>,
    /// Decoy position, seconds left, pull radius.
    pub decoys: Vec<(V2, f32, f32)>,
    /// Above-head anchor and status mask (players and enemies).
    pub statuses: Vec<(V2, u16)>,
    /// Hearthmend channels: feet and progress.
    pub channels: Vec<(V2, f32)>,
    /// Players wrapped in a shell (Shielded): chest position.
    pub shells: Vec<V2>,
    /// The quarry of an elite hunt: above its head.
    pub quarry: Option<V2>,
    pub loose: Vec<Loose>,
    pub time: f32,
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct KitFx {
    base: Base<Node2D>,
    frame: Rc<KitFrame>,
    /// The half drawn behind the characters.
    #[init(val = false)]
    pub back: bool,
    sheets: HashMap<&'static str, Option<(Gd<Texture2D>, SheetDef)>>,
}

/// How a cell is put down: mirrored, turned (quarters only), tinted.
#[derive(Clone, Copy)]
struct Put {
    flip: bool,
    turn: f32,
    tint: Color,
}

impl Default for Put {
    fn default() -> Self {
        Self {
            flip: false,
            turn: 0.0,
            tint: Color::WHITE,
        }
    }
}

fn alpha(a: f32) -> Put {
    Put {
        tint: Color::WHITE.with_alpha(a),
        ..Put::default()
    }
}

impl KitFx {
    pub fn set_frame(&mut self, f: Rc<KitFrame>) {
        self.frame = f;
        self.base_mut().queue_redraw();
    }

    fn sheet(&mut self, key: &'static str) -> Option<(Gd<Texture2D>, SheetDef)> {
        self.sheets
            .entry(key)
            .or_insert_with(|| {
                let def = super::fx::sheet(key)?;
                Some((super::fx::sheet_texture(key, &def)?, def))
            })
            .clone()
    }

    /// One frame of a sheet with its anchor on `at`. `frame` gets the sheet's definition.
    fn cell(
        &mut self,
        key: &'static str,
        row: &str,
        at: V2,
        put: Put,
        frame: impl Fn(&SheetDef) -> u32,
    ) {
        let Some((tex, def)) = self.sheet(key) else {
            return;
        };
        let (w, h) = (def.cell[0] as f32, def.cell[1] as f32);
        let [ax, ay] = def.anchor.unwrap_or([w / 2.0, h / 2.0]);
        let col = frame(&def).min(def.frames.saturating_sub(1)) as f32;
        let src = Rect2::new(
            Vector2::new(col * w, def.row(row) as f32 * h),
            Vector2::new(w, h),
        );
        let dst = Rect2::new(Vector2::new(-ax, -ay), Vector2::new(w, h));
        let mut b = self.base_mut();
        b.draw_set_transform_ex(gv(at).round())
            .rotation(put.turn)
            .scale(Vector2::new(if put.flip { -1.0 } else { 1.0 }, 1.0))
            .done();
        b.draw_texture_rect_region_ex(&tex, dst, src)
            .modulate(put.tint)
            .done();
    }

    fn draw_loose(&mut self, f: &KitFrame, back: bool) {
        for l in f.loose.iter().filter(|l| l.back == back) {
            let put = Put {
                flip: l.left,
                ..alpha(l.alpha)
            };
            self.cell(l.key, "", l.at, put, |d| {
                l.frame.unwrap_or_else(|| d.frame_at(l.age))
            });
        }
    }

    fn draw_back(&mut self, f: &KitFrame) {
        self.draw_loose(f, true);
        for r in &f.rings {
            let put = Put {
                tint: r.color,
                ..Put::default()
            };
            self.cell(r.art, "", r.pos, put, |d| (r.frac * d.frames as f32) as u32);
        }
        for a in &f.areas {
            // The last moments of a lingering area thin out; bursts end by their own frames.
            let mut a0 = if a.mine { 1.0 } else { 0.75 };
            if let Some(k) = a.art.first() {
                // (One cast after another of the same kind is one light.)
                let share = super::fx::burst_alpha(super::fx::flash_share_held(k.as_ptr() as i64));
                let mut stays =
                    |key: &&'static str| self.sheet(key).is_some_and(|(_, d)| d.looping);
                a0 *= if share < 1.0 && a.art.iter().any(&mut stays) {
                    crate::logic::flash::come_up(share, a.age)
                } else {
                    share
                };
            }
            for key in a.art {
                let put = Put {
                    flip: a.facing < 0.0,
                    ..alpha(a0)
                };
                let end = a.frac > 0.88 && self.sheet(key).is_some_and(|(_, d)| d.looping);
                let put = if end {
                    Put {
                        tint: put.tint.with_alpha(a0 * 0.5),
                        ..put
                    }
                } else {
                    put
                };
                self.cell(key, "", a.center, put, |d| d.frame_at(a.age));
            }
        }
        for (pos, secs, radius) in &f.decoys {
            // How far it calls: a ring of short dashes creeping towards the lantern.
            let gold = Color::from_rgba8(252, 198, 88, 90);
            let mut b = self.base_mut();
            b.draw_set_transform(Vector2::ZERO);
            for k in 0..48 {
                let ang =
                    (k as f32 + super::prefs::steady((f.time * 1.5).fract(), 0.0)) / 48.0 * TAU;
                let p = gv(*pos + V2::new(ang.cos(), ang.sin()) * *radius).round();
                b.draw_rect(Rect2::new(p, Vector2::new(2.0, 1.0)), gold);
            }
            drop(b);
            let row = if *secs < 1.0 { "gutter" } else { "burn" };
            self.cell("ability_glare_lure", row, *pos, Put::default(), |d| {
                d.frame_at(f.time)
            });
        }
        for p in &f.shells {
            self.cell("barkward_shell", "", *p, Put::default(), |d| {
                d.frame_at(f.time)
            });
        }
        for (feet, frac) in &f.channels {
            let row = if super::prefs::calm() || ((f.time * 8.0) as u32).is_multiple_of(2) {
                "a"
            } else {
                "b"
            };
            self.cell("mend_channel", row, *feet, Put::default(), |d| {
                (frac * d.frames as f32) as u32
            });
        }
    }

    fn draw_front(&mut self, f: &KitFrame) {
        self.draw_loose(f, false);
        for s in &f.shots {
            let put = if s.dir.y.abs() > s.dir.x.abs() {
                Put {
                    turn: FRAC_PI_2 * s.dir.y.signum(),
                    ..Put::default()
                }
            } else {
                Put {
                    flip: s.dir.x < 0.0,
                    ..Put::default()
                }
            };
            self.cell(s.art, "", s.pos, put, |d| d.frame_at(s.age));
        }
        for (pos, mask) in &f.statuses {
            let defs: Vec<_> = mask_statuses(*mask).collect();
            let n = defs.len() as f32;
            for (i, d) in defs.into_iter().enumerate() {
                let x = pos.x + (i as f32 - (n - 1.0) / 2.0) * 12.0;
                // (A focus's light has a sheet of its own.)
                let limned = d.kind == StatusKind::Limned;
                self.cell(
                    if limned { "limn_mark" } else { "status_marks" },
                    if limned { "" } else { &d.id },
                    V2::new(x, pos.y),
                    Put::default(),
                    |s| s.frame_at(f.time),
                );
            }
        }
        if let Some(at) = f.quarry {
            self.cell("hunt_mark", "", at, Put::default(), |d| d.frame_at(f.time));
        }
    }
}

#[godot_api]
impl INode2D for KitFx {
    fn ready(&mut self) {
        // Ability effects and status marks are emissive under the lighting model.
        self.base_mut()
            .set_material(&super::lighting::unshaded_material());
        let z = if self.back {
            super::zone_view::z::PROPS
        } else {
            40
        };
        self.base_mut().set_z_index(z);
    }

    fn draw(&mut self) {
        let f = self.frame.clone();
        if self.back {
            self.draw_back(&f);
        } else {
            self.draw_front(&f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ART, art_of};
    use crate::logic::kit::data::AbilityKind;
    use crate::logic::kit::kit;
    use crate::logic::stats::WeaponClass;
    use crate::logic::vfx::parse_manifest;

    /// Every sheet the kit draws exists, and everything that hits something has one.
    #[test]
    fn every_ability_and_special_has_its_sheets() {
        let src = include_str!("../../../../godot/assets/vfx/vfx.json");
        let (m, _) = parse_manifest(src).unwrap();
        for (id, sheets) in ART {
            for s in sheets {
                assert!(m.contains_key(*s), "{id}: no sheet {s}");
            }
        }
        for s in [
            "ability_glare_lure",
            "mend_channel",
            "barkward_shell",
            "ability_wisp_step",
            "hunt_mark",
        ] {
            assert!(m.contains_key(s), "no sheet {s}");
        }
        for a in &kit().abilities {
            let own = matches!(a.kind, AbilityKind::Guard | AbilityKind::Blink);
            assert_eq!(art_of(&a.id).is_empty(), own, "{}", a.id);
        }
        for d in &kit().statuses {
            if d.kind == crate::logic::kit::data::StatusKind::Limned {
                assert!(m.contains_key("limn_mark"));
                continue;
            }
            assert!(m["status_marks"].rows.contains_key(&d.id), "{}", d.id);
        }
        for c in WeaponClass::ALL {
            let none = matches!(c, WeaponClass::Dagger | WeaponClass::Scythe) || c.is_far();
            assert_eq!(art_of(c.name()).is_empty(), none, "{}", c.name());
        }
    }

    /// The art of an area is as big as what it hits: its cell holds the circle, with little to
    /// spare.
    #[test]
    fn area_sheets_fit_their_hit_circles() {
        let src = include_str!("../../../../godot/assets/vfx/vfx.json");
        let (m, _) = parse_manifest(src).unwrap();
        for a in &kit().abilities {
            let area = matches!(
                a.kind,
                AbilityKind::Slam
                    | AbilityKind::Nova
                    | AbilityKind::Spin
                    | AbilityKind::Cloud
                    | AbilityKind::Pulse
                    | AbilityKind::Hymn
            );
            if area {
                let w = m[art_of(&a.id)[0]].cell[0] as f32 / 2.0;
                assert!(w >= a.radius && w <= a.radius + 12.0, "{}: {w}", a.id);
            }
        }
    }
}
