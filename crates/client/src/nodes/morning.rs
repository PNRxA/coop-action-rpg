//! The stripe of morning that walks across Lanternrest once the last shutter stands open (the end of act 7,
//! docs/QUESTS.md): a beam like those of the Eaves (`nodes/daylight.rs`), only to be looked at. It goes by the
//! shared clock, but who sees it depends on the character, like the relit lamps.

use godot::prelude::*;

use super::daylight::{self, DayBeams};
use super::lighting::Source;
use super::prefs;
use super::zone_view::z;
use crate::logic::math::Rect;
use crate::logic::quests::QuestSave;
use crate::logic::zone::{TILE, ZoneDef};

/// It takes this long from wall to wall (s) ...
const WALK: f64 = 80.0;
/// ... and comes again after so long.
const DAY: f64 = 600.0;
/// While Whisk's friend is on the way to Wick it is always just coming.
const SOON: f64 = 90.0;
/// Tiles wide: the shutter open by a hand's breadth, or by two.
const HAND: f32 = 3.0;
const TWO_HANDS: f32 = 6.0;
/// It fades in and out over so many tiles by the walls.
const EDGE: f32 = 3.0;

/// How wide the stripe is for this character and how often it comes: `None` before the shutter was opened.
pub fn seen_by(q: &QuestSave) -> Option<(f32, f64)> {
    let wide = if q.flag("shutter_two") {
        TWO_HANDS
    } else {
        HAND
    };
    if q.flag("morning_comes") {
        Some((wide, DAY))
    } else {
        q.flag("whisk_home").then_some((wide, SOON))
    }
}

/// How far across it is (0 to 1), while it is there.
fn way(clock: f64, every: f64) -> Option<f32> {
    let t = clock.rem_euclid(every) / WALK;
    (t < 1.0).then_some(t as f32)
}

/// Where it falls and how bright, `wide` tiles of it, in a zone of `w` by `h` tiles.
fn stripe(at: f32, wide: f32, (w, h): (f32, f32)) -> (Rect, f32) {
    let x = 1.0 + (w - 2.0 - wide) * at;
    let near = (x - 1.0).min(w - 1.0 - wide - x);
    let area = Rect::new(x * TILE, 3.0 * TILE, wide * TILE, (h - 3.0) * TILE);
    (area, (near / EDGE).clamp(0.0, 1.0))
}

pub struct Morning {
    beams: Gd<DayBeams>,
    size: (f32, f32),
    now: Option<(Rect, f32)>,
}

impl Morning {
    pub fn new(zone: &ZoneDef, parent: &mut Gd<Node2D>) -> Self {
        let mut beams = DayBeams::new_alloc();
        beams.set_name("Morning");
        beams.set_z_index(z::DECOR + 1);
        beams.set_material(&super::lighting::unshaded_material());
        parent.add_child(&beams);
        Self {
            beams,
            size: (zone.width as f32, zone.height as f32),
            now: None,
        }
    }

    /// `true` when it has just come.
    pub fn tick(&mut self, dt: f32, clock: f64, seen: Option<(f32, f64)>) -> bool {
        let was = self.now.is_some();
        self.now = seen.and_then(|(wide, every)| Some(stripe(way(clock, every)?, wide, self.size)));
        if self.now.is_some() || was {
            let dt = if prefs::ambient() { dt } else { 0.0 };
            self.beams.bind_mut().show_one(self.now, dt);
        }
        self.now.is_some() && !was
    }

    /// Its light in the zone, near the floor.
    pub fn sources(&self) -> impl Iterator<Item = Source> + '_ {
        self.now
            .iter()
            .flat_map(|(a, on)| daylight::pools(a, *on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_walks_from_wall_to_wall_and_comes_again() {
        assert_eq!((way(0.0, DAY), way(WALK + 1.0, DAY)), (Some(0.0), None));
        assert_eq!(way(DAY + WALK / 2.0, DAY), Some(0.5));
        let size = (72.0, 28.0);
        for wide in [HAND, TWO_HANDS] {
            let mut last = 0.0;
            for i in 0..=100 {
                let (a, on) = stripe(i as f32 / 100.0, wide, size);
                assert!(a.pos.x > last && a.pos.x + a.size.x <= 71.0 * TILE + 0.1);
                assert!((0.0..=1.0).contains(&on));
                last = a.pos.x;
            }
            assert_eq!(stripe(0.0, wide, size).1, 0.0);
            assert_eq!(stripe(0.5, wide, size).1, 1.0);
        }
    }

    #[test]
    fn only_those_who_opened_the_shutter_see_it() {
        let mut q = QuestSave::default();
        assert!(seen_by(&q).is_none());
        q.flags.insert("shutter_one".into());
        assert!(seen_by(&q).is_none());
        q.flags.insert("whisk_home".into());
        assert_eq!(seen_by(&q), Some((HAND, SOON)));
        q.flags.insert("morning_comes".into());
        assert_eq!(seen_by(&q), Some((HAND, DAY)));
        // (A character placed past the end never chose: a hand's breadth.)
        q.flags.remove("shutter_one");
        assert_eq!(seen_by(&q), Some((HAND, DAY)));
        q.flags.insert("shutter_two".into());
        assert_eq!(seen_by(&q), Some((TWO_HANDS, DAY)));
    }
}
