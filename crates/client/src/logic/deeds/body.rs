//! The deeds of the body: jumps, falls, floats and runs, watched tick by tick. Pure: the game tells
//! where the player is and what they just did.

use super::notes::Note;
use crate::logic::math::V2;
use crate::logic::movement::{Contacts, Controller, MoveInput, StepEvents};
use crate::logic::tide::FLOAT_DEPTH;
use crate::logic::zone::{Biome, TILE};

/// Seconds of sitting still for [`Body::sat`].
pub const SIT_SECS: f32 = 120.0;
/// A fall that counts (tiles): into deep water, or all the way down.
pub const SOFT_TILES: f32 = 12.0;
pub const LONG_TILES: f32 = 25.0;
/// Running is noted in lots of so many tiles.
pub const LOT: u32 = 50;
/// How long before a crumbling ledge goes a jump off it is "just as it goes" (it shakes for 0.5 s),
/// and a moment of grace after.
const LEDGE: (f32, f32) = (0.3, 0.6);
/// Seconds before the light goes in which a jump off dust is "the last of it", and the grace after.
const LAST_LIGHT: (f32, f32) = (0.5, 0.12);
/// Seconds on dust that a friend's lamp holds up until it was a crossing.
const MINDED: f32 = 1.5;
/// The shaft of the chimney: its zone, the floor one starts on and the height one has to reach
/// (tiles from the top).
pub const CHIMNEY: &str = "bellows_shaft";
const CHIMNEY_FLOOR: f32 = 76.0;
const CHIMNEY_TOP: f32 = 5.0;
/// Tiles the tide has to carry one up in one ride.
pub const RISE: f32 = 8.0;
/// A body afloat is this much deeper than at rest (px) while the fastest tides lift it: they rise at
/// up to 96 px/s, and the water pulls at 6 px/s for each px.
const LAG: f32 = 18.0;
/// The tide lifts nobody who jumped or kicked this lately (seconds).
const STILL: f32 = 0.5;
/// Farther than this in a tick is no step but a journey.
const TELEPORT: f32 = 48.0;

/// The player this tick, after they moved.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub dt: f32,
    pub zone: &'a str,
    pub biome: Biome,
    pub feet: V2,
    /// Its own velocity, without what a platform or a belt adds.
    pub vel: V2,
    /// Where the player steers, -1 to 1.
    pub steer: f32,
    pub on_floor: bool,
    pub wall: bool,
    pub swimming: bool,
    /// How deep the feet are under water.
    pub depth: f32,
    /// The wind: sideways, and up.
    pub push: f32,
    pub lift: f32,
    pub facing: i8,
    /// Any jump, also off a wall, in the air or out of the water.
    pub jumped: bool,
    pub kicked: bool,
    pub air_jumped: bool,
    pub wall_jumped: bool,
    pub dashed: bool,
    /// The down-slash (its number) that hit a foe and threw us up.
    pub bounced: Option<u32>,
    pub sitting: bool,
    pub alive: bool,
}

impl<'a> Now<'a> {
    /// What the movement controller did this tick: `on` and `vel` are after the move.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        (zone, biome): (&'a str, Biome),
        dt: f32,
        c: &Controller,
        input: &MoveInput,
        ev: &StepEvents,
        on: Contacts,
        feet: V2,
        vel: V2,
    ) -> Self {
        Self {
            dt,
            zone,
            biome,
            feet,
            vel,
            steer: input.x,
            on_floor: on.on_floor,
            wall: on.wall != 0,
            swimming: c.swimming(on),
            depth: c.water.depth,
            push: c.air.push,
            lift: c.air.lift,
            facing: c.facing,
            jumped: ev.jumped,
            kicked: ev.kicked,
            air_jumped: ev.air_jumped,
            wall_jumped: ev.wall_jumped,
            dashed: ev.dashed,
            bounced: None,
            sitting: false,
            alive: !c.dead,
        }
    }
}

#[derive(Debug, Default)]
pub struct Body {
    zone: String,
    feet: V2,
    /// Since the ground (or water) was left.
    walls: u32,
    bounces: u32,
    /// The down-slash that threw us up last.
    swing: Option<u32>,
    /// Wall jump, jump in the air, dash.
    tricks: [bool; 3],
    all_tricks: bool,
    /// Seconds without floor, wall, water or updraft.
    aloft: f32,
    /// How long the dust we last stood on had yet to bear (falls below 0 once it has gone).
    dust: Option<f32>,
    /// Seconds on dust that a friend's lamp holds up, without solid ground in between.
    minded: f32,
    /// Where the fall under way began.
    top: Option<f32>,
    fell_long: bool,
    /// How far the water has carried us up in this ride, and how long ago we jumped or kicked.
    risen: f32,
    kick_t: f32,
    dry: f32,
    ran: f32,
    /// In the chimney, unhurt since its floor.
    climbing: bool,
    /// The crumbling ledges we set off, and how long ago. (Each tile of a row is one.)
    ledges: Vec<(V2, f32)>,
    sat: f32,
    sat_done: bool,
}

impl Body {
    /// We were hurt.
    pub fn hurt(&mut self) {
        self.climbing = false;
    }

    /// A tick of a friendly duel, in which nothing counts and no run ends: it goes on from here.
    pub fn pause(&mut self, feet: V2) {
        self.feet = feet;
        self.landed();
        self.ledges.clear();
        (self.risen, self.sat, self.sat_done) = (0.0, 0.0, false);
    }

    /// What lasts from one leap to the next: tiles run towards the next lot, and the climb.
    pub fn lasting(&self) -> (f32, bool) {
        (self.ran, self.climbing)
    }

    /// A crumbling ledge at `at` began to shake under us.
    pub fn shook(&mut self, at: V2) {
        self.ledges.push((at, 0.0));
    }

    /// After the tick: how long the dust under our feet still bears (`None`: no dust), and whether a
    /// friend's lamp alone holds it up.
    pub fn on_dust(&mut self, now: &Now, left: Option<f32>, minded: bool) -> Option<Note> {
        if let Some(left) = left.filter(|_| now.on_floor) {
            self.dust = Some(left);
            self.minded += if minded { now.dt } else { 0.0 };
            return None;
        }
        if !now.on_floor {
            return None;
        }
        self.dust = None;
        let crossed = std::mem::take(&mut self.minded) >= MINDED;
        crossed.then_some(Note::Add("minding_it", 1))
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
        for (_, t) in &mut self.ledges {
            *t += now.dt;
        }
        self.ledges.retain(|(_, t)| *t <= LEDGE.1);
        if now.jumped && !now.air_jumped && !now.wall_jumped {
            let due = |(at, t): &(V2, f32)| {
                let d = now.feet - *at;
                d.x.abs() < 20.0 && d.y.abs() < 24.0 && *t >= LEDGE.0
            };
            if self.ledges.iter().any(due) {
                out.push(Note::Add("last_one_off", 1));
                self.ledges.clear();
            }
        }

        // The light goes: off its dust, with nothing to spare.
        if let Some(left) = &mut self.dust {
            *left -= now.dt;
            if now.jumped && !now.air_jumped && !now.wall_jumped {
                if (-LAST_LIGHT.1..=LAST_LIGHT.0).contains(left) {
                    out.push(Note::Add("last_of_light", 1));
                }
                self.dust = None;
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
        if now.bounced.is_some() && now.bounced != self.swing && !now.on_floor {
            // (One slash may reach several foes, one after the other.)
            self.swing = now.bounced;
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
        let falling = !now.on_floor && !now.wall && now.vel.y > 0.0;
        let height = self.top.map_or(0.0, |top| (now.feet.y - top) / TILE);
        let caught = now.swimming || now.lift > 0.0;
        if now.swimming && height >= SOFT_TILES {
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

        // The tide: it lifts whoever lets it. A jump, a kick or dry feet end the ride, and what the
        // water takes back (the ebb, a dive) has to be risen again.
        self.kick_t = if now.jumped || now.kicked {
            STILL
        } else {
            (self.kick_t - now.dt).max(0.0)
        };
        if now.swimming && now.biome == Biome::Tide {
            self.dry = 0.0;
            if self.kick_t > 0.0 {
                self.risen = 0.0;
            } else if step.y > 0.0 || now.depth <= FLOAT_DEPTH + LAG {
                // (Deeper down one floats up by oneself.)
                self.risen = (self.risen - step.y).max(0.0);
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

        // Shoe leather: what the legs do, not what a platform, a belt or the wind does.
        if now.on_floor && now.steer * step.x > 0.0 && now.vel.x * step.x > 0.0 {
            self.ran += step.x.abs().min((now.vel.x * now.dt).abs()) / TILE;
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
