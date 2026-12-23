//! Sheets of music lying about in the world (`found` in `godot/data/music.json`), and what quests
//! have brought: instruments and sheets are given by rule from the save, once each.

use godot::classes::{Node2D, Sprite2D};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::math::V2;
use crate::logic::music::catalog::{Source, claim_earned, sources};
use crate::logic::music::tunes;
use crate::logic::zone::TILE;
use crate::nodes::{audio, gv, music_fx};

const LOOK_EVERY: f32 = 0.5;
/// How near one picks a sheet up (px).
const REACH: f32 = 20.0;
/// Its cell in `icons.png`.
const SHEET_ICON: i32 = 6;

#[derive(Default)]
pub(super) struct Found {
    zone: String,
    look_t: f32,
    /// (tune id, where, its sprite).
    lying: Vec<(String, V2, Gd<Node2D>)>,
    t: f32,
}

impl Game {
    pub(super) fn music_found_tick(&mut self, s: &mut Session, dt: f32) {
        let mut f = std::mem::take(&mut s.music.found);
        if f.zone != s.zone.zone_id {
            f.zone = s.zone.zone_id.clone();
            for (_, _, mut n) in f.lying.drain(..) {
                n.queue_free();
            }
            for (id, src) in &sources().sheets {
                let Source::Found { zone, x, y } = src else {
                    continue;
                };
                if *zone != f.zone || self.character.music.sheets.contains(id) {
                    continue;
                }
                let at = V2::new(*x as f32 * TILE + TILE / 2.0, (*y as f32 + 1.0) * TILE);
                f.lying.push((id.clone(), at, sheet_sprite(s, at)));
            }
        }
        f.t += dt;
        let bob = crate::nodes::prefs::still((f.t * 2.4).sin() * 2.0, 0.0);
        for (_, at, n) in &mut f.lying {
            n.set_position(gv(*at + V2::new(0.0, bob - 12.0)).round());
        }
        let feet = s.player.bind().feet();
        let near = |at: &V2| (*at - feet).length() < REACH;
        if let Some(i) = f.lying.iter().position(|l| near(&l.1)) {
            let (id, _, mut n) = f.lying.remove(i);
            n.queue_free();
            if self.character.music.give_sheet(&id) {
                let name = tunes::by_id(&id).map_or("", |t| &t.name);
                godot_print!("[music] found sheet {id}");
                s.toast(format!("A sheet of music: {name} (in your tune book)"));
                audio::play(ev::ITEM);
                self.save_character_soon();
            }
        }
        f.look_t -= dt;
        if f.look_t <= 0.0 {
            f.look_t = LOOK_EVERY;
            for what in claim_earned(&mut self.character) {
                godot_print!("[music] got {what}");
                s.toast(format!("You have {what}"));
                audio::play(ev::ITEM);
                self.save_character_soon();
            }
        }
        s.music.found = f;
    }
}

fn sheet_sprite(s: &mut Session, at: V2) -> Gd<Node2D> {
    let mut n = Node2D::new_alloc();
    n.set_name("Sheet");
    n.set_position(gv(at));
    n.set_z_index(5);
    let mut sp = Sprite2D::new_alloc();
    if let Some(t) = music_fx::texture("icons") {
        sp.set_texture(&t);
        sp.set_hframes((t.get_width() / 16).max(1));
        sp.set_frame(SHEET_ICON);
        sp.set_material(&crate::nodes::lighting::unshaded_material());
    }
    n.add_child(&sp);
    s.world_root.add_child(&n);
    n
}
