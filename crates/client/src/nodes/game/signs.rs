//! What a player who cannot hear needs to know about the world around them, read from the session
//! each tick, and what nobody can see coming: foes winding up, shots on their way and friends who are down, for the signs at the
//! edge of the view (`nodes/sound_signs.rs`) and the captions of shots (`nodes/captions.rs`).

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::math::{Rect, V2};
use crate::logic::sound_signs::{Kind, comes_near, meant_for_me, nearest_to_view, on_screen};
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
    /// Gathers this tick's cues: blows and shots from out of view that are meant for us, always; the
    /// rest with *Sounds as signs*.
    pub(super) fn signs_gather(s: &Session, out: &mut Signs) {
        out.cues.clear();
        out.taken.clear();
        let (signs, all) = (prefs::sound_cues(), prefs::captions_all());
        let Some(xf) = display::world_viewport().map(|v| v.get_canvas_transform()) else {
            return;
        };
        let me = s.player.bind().feet() - V2::new(0.0, 16.0);
        // (Nobody strikes at who is down, and they could do nothing about it.)
        let up = s.combat.vitals.is_alive();
        for e in s.enemies.values() {
            let e = e.bind();
            if !e.winding_up() {
                continue;
            }
            let b = e.brain();
            let others = s.remotes.values().filter_map(|r| {
                let r = r.bind();
                (!r.is_downed()).then(|| r.feet() - V2::new(0.0, 16.0))
            });
            let mine = up && meant_for_me(b.n, b.aim, me, others, e.is_boss());
            let near = e.is_boss() || (e.center() - me).length() < FOE_NEAR;
            if mine || (signs && near) {
                let kind = if e.is_boss() || b.def.is_mini() {
                    Kind::Boss
                } else {
                    Kind::Foe
                };
                let body = b.hurt_rect(e.feet());
                let at = in_view(&xf, body.pos);
                let to = in_view(&xf, body.pos + body.size);
                let seen = Rect::new(at.x, at.y, to.x - at.x, to.y - at.y);
                out.cues.push((kind, nearest_to_view(seen)));
            }
        }
        out.taken.extend(s.coop.marker_rects());
        if signs {
            for r in s.remotes.values() {
                let r = r.bind();
                if r.is_downed() {
                    let at = r.feet() - V2::new(0.0, 12.0);
                    out.cues.push((Kind::Friend, in_view(&xf, at)));
                }
            }
            sound_signs::recent(|k, p| out.cues.push((k, in_view(&xf, p))));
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
            if signs || up {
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
