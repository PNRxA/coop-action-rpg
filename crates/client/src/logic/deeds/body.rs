//! The deeds of the body: jumps, falls, floats and runs, watched tick by tick. Pure: the game tells
//! where the player is and what they just did.

use super::notes::Note;
use crate::logic::math::V2;
use crate::logic::zone::{Biome, TILE};

/// Seconds of sitting still for [`Body::sat`].
pub const SIT_SECS: f32 = 120.0;
/// A fall that counts (tiles): caught by water or wind, or all the way down.
pub const SOFT_TILES: f32 = 12.0;
pub const LONG_TILES: f32 = 25.0;
/// Running is noted in lots of so many tiles.
pub const LOT: u32 = 50;
/// How long before a crumbling ledge goes a jump off it is "just as it goes" (it shakes for 0.5 s),
/// and a moment of grace after.
const LEDGE: (f32, f32) = (0.3, 0.6);
/// The shaft of the chimney: its zone, the floor one starts on and the height one has to reach
/// (tiles from the top).
pub const CHIMNEY: &str = "bellows_shaft";
const CHIMNEY_FLOOR: f32 = 76.0;
const CHIMNEY_TOP: f32 = 5.0;
/// Farther than this in a tick is no step but a journey.
const TELEPORT: f32 = 48.0;

/// The player this tick, after they moved.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub dt: f32,
    pub zone: &'a str,
    pub biome: Biome,
    pub feet: V2,
    pub fall: f32,
    pub on_floor: bool,
    pub wall: bool,
    pub swimming: bool,
    /// How deep the feet are under water.
    pub depth: f32,
    /// The wind: sideways, and up.
    pub push: f32,
    pub lift: f32,
    pub facing: i8,
    pub jumped: bool,
    pub air_jumped: bool,
    pub wall_jumped: bool,
    pub dashed: bool,
    /// A down-slash hit something and threw us up.
    pub bounced: bool,
    pub sitting: bool,
    pub alive: bool,
}

#[derive(Debug, Default)]
pub struct Body {
    zone: String,
    feet: V2,
    /// Since the ground (or water) was left.
    walls: u32,
    bounces: u32,
    /// Wall jump, jump in the air, dash.
    tricks: [bool; 3],
    all_tricks: bool,
    /// Seconds without floor, wall, water or updraft.
    aloft: f32,
    /// Where the fall under way began.
    top: Option<f32>,
    fell_long: bool,
    /// How far the water has carried us up.
    risen: f32,
    dry: f32,
    ran: f32,
    /// In the chimney, unhurt since its floor.
    climbing: bool,
    /// The crumbling ledge we set off, and how long ago.
    ledge: Option<(V2, f32)>,
    sat: f32,
    sat_done: bool,
}

impl Body {
    /// We were hurt.
    pub fn hurt(&mut self) {
        self.climbing = false;
    }

    /// A crumbling ledge at `at` began to shake under us.
    pub fn shook(&mut self, at: V2) {
        self.ledge = Some((at, 0.0));
    }

    fn landed(&mut self) {
        self.walls = 0;
        self.bounces = 0;
        self.tricks = [false; 3];
        self.all_tricks = false;
        self.aloft = 0.0;
        self.top = None;
        self.fell_long = false;
    }

    pub fn tick(&mut self, now: &Now) -> Vec<Note> {
        let mut out = Vec::new();
        let step = now.feet - self.feet;
        if self.zone != now.zone || step.length() > TELEPORT || !now.alive {
            let ran = self.ran;
            *self = Self {
                zone: now.zone.to_owned(),
                feet: now.feet,
                ran,
                ..Default::default()
            };
            if !now.alive {
                return out;
            }
        }
        let step = now.feet - self.feet;
        self.feet = now.feet;

        // The ledge goes: off it, with nothing to spare.
        if let Some((at, t)) = &mut self.ledge {
            *t += now.dt;
            let there = (now.feet.x - at.x).abs() < 20.0 && (now.feet.y - at.y).abs() < 24.0;
            if now.jumped && there && (LEDGE.0..=LEDGE.1).contains(t) {
                out.push(Note::Add("last_one_off", 1));
                self.ledge = None;
            } else if *t > LEDGE.1 {
                self.ledge = None;
            }
        }

        // The wind.
        if now.dashed
            && now.biome == Biome::Gale
            && now.push != 0.0
            && (now.push > 0.0) != (now.facing > 0)
        {
            out.push(Note::Add("against_wind", 1));
        }

        // In the air.
        if now.wall_jumped {
            self.walls += 1;
            out.push(Note::Best("no_floor", self.walls));
            self.tricks[0] = true;
        }
        self.tricks[1] |= now.air_jumped;
        self.tricks[2] |= now.dashed && !now.on_floor;
        if !self.all_tricks && self.tricks == [true; 3] {
            self.all_tricks = true;
            out.push(Note::Add("repertoire", 1));
        }
        if now.bounced && !now.on_floor {
            self.bounces += 1;
            if self.bounces > 1 {
                out.push(Note::Best("bounce", self.bounces));
            }
        }
        if now.on_floor || now.wall || now.swimming || now.lift > 0.0 {
            self.aloft = 0.0;
        } else {
            let before = self.aloft as u32;
            self.aloft += now.dt;
            if self.aloft as u32 > before && now.biome == Biome::Dusk {
                out.push(Note::Best("hang_time", self.aloft as u32));
            }
        }

        // Falling.
        let falling = !now.on_floor && !now.wall && now.fall > 0.0;
        let height = self.top.map_or(0.0, |top| (now.feet.y - top) / TILE);
        let caught = now.swimming || now.lift > 0.0;
        if caught && height >= SOFT_TILES {
            out.push(Note::Add("soft_landing", 1));
        }
        if falling && !caught {
            self.top.get_or_insert(now.feet.y - step.y.max(0.0));
            if height >= LONG_TILES && !self.fell_long {
                self.fell_long = true;
                out.push(Note::Add("quicker_down", 1));
            }
        } else {
            self.top = None;
            self.fell_long = false;
        }
        if now.on_floor || now.swimming {
            self.landed();
        }

        // The tide. (At rest in the water, not kicking up through it: only the surface lifts.)
        if now.swimming && now.biome == Biome::Tide {
            self.dry = 0.0;
            let resting = (now.depth - crate::logic::tide::FLOAT_DEPTH).abs() < 4.0;
            if resting && step.y < 0.0 {
                self.risen -= step.y;
            }
            if self.risen >= RISE * TILE {
                self.risen = 0.0;
                out.push(Note::Add("rising_tide", 1));
            }
        } else {
            self.dry += now.dt;
            if self.dry > 0.5 {
                self.risen = 0.0;
            }
        }

        // The chimney.
        if now.zone == CHIMNEY {
            let y = now.feet.y / TILE;
            if y >= CHIMNEY_FLOOR && now.on_floor {
                self.climbing = true;
            } else if self.climbing && y < CHIMNEY_TOP {
                self.climbing = false;
                out.push(Note::Add("chimney", 1));
            }
        }

        // Shoe leather.
        if now.on_floor {
            self.ran += step.x.abs() / TILE;
            if self.ran >= LOT as f32 {
                self.ran -= LOT as f32;
                out.push(Note::Add("worn_soles", LOT));
            }
        }

        // Nowhere to be.
        if now.sitting {
            self.sat += now.dt;
            if self.sat >= SIT_SECS && !self.sat_done {
                self.sat_done = true;
                out.push(Note::Add("nowhere_to_be", 1));
            }
        } else {
            self.sat = 0.0;
            self.sat_done = false;
        }
        out
    }
}

/// Tiles the tide has to carry one up.
pub const RISE: f32 = 8.0;
