//! What a player who cannot hear needs to know about the world around them, read from the session
//! each tick: foes winding up, shots on their way and friends who are down, for the signs at the
//! edge of the view (`nodes/sound_signs.rs`) and the captions of shots (`nodes/captions.rs`).

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::math::{Rect, V2};
use crate::logic::sound_signs::{Kind, comes_near, on_screen};
use crate::logic::sounds::Rank;
use crate::nodes::projectiles::ShotKey;
use crate::nodes::{captions, display, prefs, sound_signs};

/// Foes farther away than this strike at somebody else.
const FOE_NEAR: f32 = 560.0;

/// Buffers of the signs (kept, so that a tick allocates nothing).
#[derive(Default)]
pub(super) struct Signs {
    pub cues: Vec<(Kind, V2)>,
    pub taken: Vec<Rect>,
    /// Shots with a caption already.
    told: Vec<ShotKey>,
}

/// A world position in the UI's 640x360 view.
fn in_view(xf: &Transform2D, p: V2) -> V2 {
    let v = *xf * Vector2::new(p.x, p.y);
    V2::new(v.x, v.y)
}

impl Game {
    /// Gathers this tick's cues (nothing while both options are off).
    pub(super) fn signs_gather(s: &Session, out: &mut Signs) {
        out.cues.clear();
        out.taken.clear();
        let (signs, all) = (prefs::sound_cues(), prefs::captions_all());
        if !signs && !all {
            out.told.clear();
            return;
        }
        let Some(xf) = display::world_viewport().map(|v| v.get_canvas_transform()) else {
            return;
        };
        let me = s.player.bind().feet() - V2::new(0.0, 16.0);
        if signs {
            for e in s.enemies.values() {
                let e = e.bind();
                let near = e.is_boss() || (e.center() - me).length() < FOE_NEAR;
                if near && e.winding_up() {
                    let kind = if e.is_boss() || e.brain().def.is_mini() {
                        Kind::Boss
                    } else {
                        Kind::Foe
                    };
                    out.cues.push((kind, in_view(&xf, e.center())));
                }
            }
            for r in s.remotes.values() {
                let r = r.bind();
                if r.is_downed() {
                    let at = r.feet() - V2::new(0.0, 12.0);
                    out.cues.push((Kind::Friend, in_view(&xf, at)));
                }
            }
            sound_signs::recent(|k, p| out.cues.push((k, in_view(&xf, p))));
            out.taken.extend(s.coop.marker_rects());
        }
        out.told.retain(|k| s.enc.shots.get(k).is_some());
        for k in s.enc.shots.iter_keys() {
            let Some(shot) = s.enc.shots.get(k) else {
                continue;
            };
            let p = &shot.p;
            if p.friendly || !comes_near(p.pos, p.vel, me) {
                continue;
            }
            let at = in_view(&xf, p.pos);
            if signs {
                out.cues.push((Kind::Shot, at));
            }
            // On screen the shot is its own message.
            if all && !on_screen(at) && !out.told.contains(k) {
                out.told.push(*k);
                captions::tell("a shot", Some(p.pos), Rank::Near);
            }
        }
    }

    /// The player as drawn, in the view: the caption strip keeps clear of them.
    pub(super) fn player_in_view(s: &Session) -> Option<Rect> {
        let xf = display::world_viewport()?.get_canvas_transform();
        let at = in_view(&xf, s.player.bind().feet());
        Some(Rect::new(at.x - 14.0, at.y - 40.0, 28.0, 42.0))
    }
}
