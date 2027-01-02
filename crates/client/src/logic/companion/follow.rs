//! How a companion gets about: it trails a little behind its owner, hovering (fliers) or walking at
//! the owner's feet height, catches up quickly when left behind and is simply there again when it
//! has fallen far behind (zone travel, fast travel, a respawn). It has no collision, so it can't get
//! stuck, block a shot or be hit; it only avoids standing over nothing.

use super::super::math::V2;

/// Distance beyond which a companion jumps straight to its owner.
pub const TELEPORT: f32 = 220.0;
/// Seconds after its owner's last blow (given or taken) that a companion keeps back.
pub const FIGHT_SECS: f32 = 2.5;
/// Seconds its owner must stand still before it lies down.
pub const DOZE_SECS: f32 = 30.0;
/// A walker waits on the floor through its owner's jumps; it comes along through the air only when
/// they are off the floor for longer than this...
const HOP_SECS: f32 = 1.3;
/// ...or farther from it than a double jump goes (px).
const HOP_PX: f32 = 130.0;
/// Longest a companion is away on an errand.
const ERRAND_SECS: f32 = 2.2;
/// An errand's spot is reached within this distance.
const REACHED: f32 = 10.0;

/// Seconds after it has come to its owner that the game says it can be petted.
const ASKS_SECS: f32 = 6.0;
/// It has come once it is this near to its place beside them.
const BESIDE: f32 = 12.0;

/// What its owner is doing, as far as a companion cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mood {
    #[default]
    Calm,
    /// The owner is fighting: keep well behind.
    Fight,
    /// The owner sits (a rest, the emote): lie down.
    Rest,
    /// The owner is down: cower close by.
    Hide,
}

/// The animation row of a companion's sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Row {
    #[default]
    Idle = 0,
    Move = 1,
    Happy = 2,
    Sleep = 3,
}

impl Row {
    pub const COUNT: i32 = 4;

    /// Frames per second.
    pub const fn fps(self) -> f32 {
        match self {
            Row::Idle => 6.0,
            Row::Move => 10.0,
            Row::Happy => 9.0,
            Row::Sleep => 2.0,
        }
    }
}

/// Its owner this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Owner {
    pub feet: V2,
    /// -1 / 1.
    pub facing: i8,
    pub mood: Mood,
    /// Off the floor (jumping, falling, on a wall): a walker waits for the landing.
    pub airborne: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    pub pos: V2,
    pub vel: V2,
    /// Facing (-1 / 1), towards where it goes.
    pub facing: i8,
    pub t: f32,
    pub row: Row,
    /// Seconds since the row changed (its animation starts at the first frame).
    pub row_t: f32,
    started: bool,
    mood: Mood,
    /// Height a walker walks at: its owner's last floor.
    floor: f32,
    /// Seconds its owner has been off the floor.
    aloft: f32,
    /// Seconds its owner has stood still.
    still: f32,
    last_owner: V2,
    /// Its owner's speed, smoothed: it runs along instead of trailing ever farther behind.
    pace: V2,
    /// Seconds of joy left.
    happy: f32,
    errand: Option<Errand>,
    /// It was called, or is new: seconds left to say that it can be petted, from when it is there.
    asks: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Errand {
    to: V2,
    left: f32,
    reached: bool,
}

impl Default for Follow {
    fn default() -> Self {
        Self {
            pos: V2::ZERO,
            vel: V2::ZERO,
            facing: 1,
            t: 0.0,
            row: Row::Idle,
            row_t: 0.0,
            started: false,
            mood: Mood::Calm,
            floor: 0.0,
            aloft: 0.0,
            still: 0.0,
            last_owner: V2::ZERO,
            pace: V2::ZERO,
            happy: 0.0,
            errand: None,
            asks: 0.0,
        }
    }
}

impl Follow {
    /// Where the companion wants to be: behind its owner, farther back in a fight.
    pub fn target(o: &Owner, flying: bool) -> V2 {
        let side = if o.facing < 0 { 1.0 } else { -1.0 };
        let (back, up) = match (o.mood, flying) {
            (Mood::Calm, true) => (20.0, -30.0),
            (Mood::Calm, false) => (22.0, 0.0),
            (Mood::Fight, true) => (38.0, -40.0),
            (Mood::Fight, false) => (40.0, 0.0),
            // Lying down, everyone lies on the floor.
            (Mood::Rest, _) => (22.0, 0.0),
            (Mood::Hide, _) => (16.0, 0.0),
        };
        o.feet + V2::new(back * side, up)
    }

    /// Something good happened: `secs` of its happy dance (as soon as it stands still).
    pub fn cheer(&mut self, secs: f32) {
        self.happy = self.happy.max(secs);
        self.still = 0.0;
    }

    /// Sends it to a spot nearby (a coin, the way on); it comes back by itself. Not while it
    /// sleeps, cowers, keeps back from a fight or is already out.
    pub fn send(&mut self, to: V2) -> bool {
        if self.errand.is_some()
            || !self.started
            || self.mood != Mood::Calm
            || self.row == Row::Sleep
            || (to - self.pos).length() > TELEPORT * 0.8
        {
            return false;
        }
        self.errand = Some(Errand {
            to,
            left: ERRAND_SECS,
            reached: false,
        });
        true
    }

    pub fn on_errand(&self) -> bool {
        self.errand.is_some()
    }

    /// Comes straight back (its owner called) and wakes up.
    pub fn recall(&mut self) {
        self.errand = None;
        self.still = 0.0;
        self.asks = ASKS_SECS;
    }

    /// It was petted: no need to say that one can.
    pub fn petted(&mut self) {
        self.asks = 0.0;
    }

    /// It has just come to its owner (not merely caught up with them), and was not petted since.
    pub fn just_came(&self) -> bool {
        self.asks > 0.0 && self.asks < ASKS_SECS
    }

    /// Height of the floor its owner stands on (or left last).
    pub fn floor_y(&self) -> f32 {
        self.floor
    }

    /// Seconds its owner has stood still.
    pub fn owner_still(&self) -> f32 {
        self.still
    }

    /// Advances by `dt`. `floor(p)`: whether there is something to stand on just under `p`
    /// (walkers only). Returns true on the tick it reaches an errand's spot.
    pub fn step(&mut self, o: &Owner, flying: bool, dt: f32, floor: impl Fn(V2) -> bool) -> bool {
        self.t += dt;
        self.mood = o.mood;
        self.happy = (self.happy - dt).max(0.0);
        if (o.feet - self.last_owner).length() > 0.5 || o.mood == Mood::Fight {
            self.still = 0.0;
        } else {
            self.still += dt;
        }
        let step = (o.feet - self.last_owner) * (1.0 / dt.max(1e-4));
        // (A blink or a teleport is no pace.)
        let pace = if step.length() > 600.0 {
            V2::ZERO
        } else {
            step
        };
        self.pace += (pace - self.pace) * (dt * 8.0).min(1.0);
        self.last_owner = o.feet;
        // A walker stays on the floor its owner left, unless that is a real journey through the air
        // (a shaft, an updraft): then it comes along until they land.
        if o.airborne {
            self.aloft += dt;
            if (o.feet.y - self.floor).abs() > HOP_PX {
                self.aloft = self.aloft.max(HOP_SECS);
            }
        } else {
            self.aloft = 0.0;
        }
        if !o.airborne || self.aloft >= HOP_SECS || !self.started {
            self.floor = o.feet.y;
        }

        if matches!(o.mood, Mood::Hide | Mood::Rest | Mood::Fight) {
            self.errand = None;
            self.asks = 0.0;
        }
        let lying = matches!(o.mood, Mood::Hide | Mood::Rest)
            || (self.still > DOZE_SECS && self.happy <= 0.0);
        let home = if lying && o.mood == Mood::Calm {
            Self::target(
                &Owner {
                    mood: Mood::Rest,
                    ..*o
                },
                flying,
            )
        } else {
            Self::target(o, flying)
        };
        let low = !flying || lying;
        let mut target = home;
        if low {
            target.y = self.floor;
            // Nothing under that spot (a ledge's end): stand closer to the owner instead.
            if !floor(target) {
                target.x = o.feet.x + (home.x - o.feet.x) * 0.15;
            }
        } else {
            target.y += (self.t * 3.0).sin() * 2.0;
        }
        let mut reached = false;
        if let Some(e) = &mut self.errand {
            e.left -= dt;
            target = e.to;
            if !e.reached && (e.to - self.pos).length() < REACHED {
                (e.reached, reached) = (true, true);
                // It looks around for a moment, then trots back.
                e.left = e.left.min(0.35);
            }
            if e.left <= 0.0 {
                self.errand = None;
            }
        }

        if !self.started || (home - self.pos).length() > TELEPORT {
            self.pos = home;
            self.vel = V2::ZERO;
            self.pace = V2::ZERO;
            self.started = true;
            self.errand = None;
            self.facing = if o.facing < 0 { -1 } else { 1 };
            self.set_row(if lying { Row::Sleep } else { Row::Idle }, dt);
            return false;
        }
        let to = target - self.pos;
        // Critically damped-ish spring, capped speed.
        let k = if flying { 9.0 } else { 12.0 };
        let along = if self.errand.is_some() {
            V2::ZERO
        } else {
            self.pace
        };
        let mut acc = to * k - (self.vel - along) * 6.0;
        if low && self.errand.is_none() {
            acc.y = 0.0;
            self.vel.y = 0.0;
            // Walkers step to the floor's height.
            self.pos.y += to.y * (dt * 10.0).min(1.0);
        }
        self.vel += acc * dt;
        let max = 340.0;
        let sp = self.vel.length();
        if sp > max {
            self.vel = self.vel * (max / sp);
        }
        self.pos += self.vel * dt;
        if self.errand.is_none() && (self.pos - home).length() < BESIDE {
            self.asks = (self.asks - dt).max(0.0);
        }
        if self.vel.x.abs() > 6.0 {
            self.facing = if self.vel.x > 0.0 { 1 } else { -1 };
        } else {
            self.facing = if o.facing < 0 { -1 } else { 1 };
        }
        let moving = self.vel.length() > 12.0;
        let row = if moving {
            Row::Move
        } else if lying {
            Row::Sleep
        } else if self.happy > 0.0 {
            Row::Happy
        } else {
            Row::Idle
        };
        self.set_row(row, dt);
        reached
    }

    fn set_row(&mut self, row: Row, dt: f32) {
        if row == self.row {
            self.row_t += dt;
        } else {
            self.row = row;
            self.row_t = 0.0;
        }
    }

    /// Column of the current frame (0..4).
    pub fn frame(&self) -> i32 {
        ((self.row_t * self.row.fps()) as i32).rem_euclid(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn at(x: f32, y: f32) -> Owner {
        Owner {
            feet: V2::new(x, y),
            facing: 1,
            mood: Mood::Calm,
            airborne: false,
        }
    }

    fn run(f: &mut Follow, o: &Owner, flying: bool, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            f.step(o, flying, DT, |_| true);
        }
    }

    #[test]
    fn follows_and_settles_behind() {
        let mut f = Follow::default();
        f.step(&at(100.0, 200.0), false, DT, |_| true);
        assert_eq!(
            f.pos,
            Follow::target(&at(100.0, 200.0), false),
            "starts in place"
        );
        // Its owner walks right; it follows and settles behind (to the left).
        let mut moving = false;
        for i in 0..120 {
            f.step(&at(100.0 + i as f32 * 2.0, 200.0), false, DT, |_| true);
            moving |= f.row == Row::Move;
        }
        assert!(moving);
        let o = at(338.0, 200.0);
        run(&mut f, &o, false, 5.0);
        let want = Follow::target(&o, false);
        assert!((f.pos - want).length() < 2.0, "{:?} vs {want:?}", f.pos);
        assert!(f.pos.x < o.feet.x, "behind a right-facing owner");
        assert_eq!(f.row, Row::Idle);
    }

    #[test]
    fn keeps_up_with_a_sprint_and_never_strays_past_the_teleport() {
        for flying in [false, true] {
            let mut f = Follow::default();
            let mut x = 0.0;
            for _ in 0..600 {
                x += 230.0 * DT;
                f.step(&at(x, 0.0), flying, DT, |_| true);
                assert!((f.pos.x - x).abs() < TELEPORT, "{flying}: lost at {x}");
            }
            assert!((f.pos.x - x).abs() < 40.0, "{flying}: far behind a sprint");
        }
    }

    #[test]
    fn teleports_when_far_and_fliers_hover() {
        let mut f = Follow::default();
        f.step(&at(0.0, 0.0), true, DT, |_| true);
        f.send(V2::new(30.0, 0.0));
        f.step(&at(1000.0, 0.0), true, DT, |_| true);
        assert!((f.pos.x - 1000.0).abs() < 40.0, "jumped to its owner");
        assert!(!f.on_errand(), "and forgot its errand");
        assert!(f.pos.y < -20.0, "hovers above the feet");
    }

    #[test]
    fn a_walker_waits_on_the_floor_for_a_jump_and_follows_a_climb() {
        let mut f = Follow::default();
        f.step(&at(0.0, 100.0), false, DT, |_| true);
        let mut up = at(0.0, 70.0);
        up.airborne = true;
        // Hopping about on the spot, as high as a jump goes: it never leaves the floor.
        for _ in 0..5 {
            up.feet.y = 35.0;
            run(&mut f, &up, false, 0.6);
            assert!((f.pos.y - 100.0).abs() < 1.0, "in the air: {}", f.pos.y);
            f.step(&at(0.0, 100.0), false, DT, |_| true);
        }
        // Landing on a ledge above: up it goes.
        run(&mut f, &at(0.0, 35.0), false, 1.0);
        assert!((f.pos.y - 35.0).abs() < 2.0);
        // Carried off by an updraft: it comes along.
        up.feet.y = -120.0;
        run(&mut f, &up, false, 1.0);
        assert!((f.pos.y + 120.0).abs() < 2.0, "left behind: {}", f.pos.y);
    }

    #[test]
    fn a_walker_does_not_stand_over_a_pit() {
        let mut f = Follow::default();
        let o = at(100.0, 50.0);
        // The floor begins at x = 95.
        for _ in 0..240 {
            f.step(&o, false, DT, |p| p.x >= 95.0);
        }
        assert!(f.pos.x > 95.0, "{:?}", f.pos);
    }

    #[test]
    fn keeps_back_in_a_fight_and_cowers_or_sleeps_beside_its_owner() {
        let calm = at(0.0, 0.0);
        let mood = |mood| Owner { mood, ..calm };
        for flying in [false, true] {
            let near = Follow::target(&calm, flying).x.abs();
            assert!(Follow::target(&mood(Mood::Fight), flying).x.abs() > near + 10.0);
            let mut f = Follow::default();
            f.step(&calm, flying, DT, |_| true);
            for m in [Mood::Rest, Mood::Hide] {
                run(&mut f, &mood(m), flying, 2.0);
                assert_eq!(f.row, Row::Sleep, "{m:?}");
                assert!(f.pos.y.abs() < 1.0, "lies on the floor: {:?}", f.pos);
            }
            run(&mut f, &mood(Mood::Fight), flying, 2.0);
            assert!(!f.send(V2::new(50.0, 0.0)), "no errands in a fight");
            run(&mut f, &calm, flying, 2.0);
            assert_eq!(f.row, Row::Idle, "up again");
        }
    }

    #[test]
    fn dozes_off_when_its_owner_stands_about_and_cheers() {
        let mut f = Follow::default();
        let o = at(0.0, 0.0);
        run(&mut f, &o, true, DOZE_SECS - 1.0);
        assert_eq!(f.row, Row::Idle);
        run(&mut f, &o, true, 4.0);
        assert_eq!(f.row, Row::Sleep);
        assert!(!f.send(V2::new(20.0, 0.0)), "asleep");
        f.cheer(1.5);
        run(&mut f, &o, true, 1.0);
        assert_eq!(f.row, Row::Happy, "woken by good news");
        run(&mut f, &o, true, 1.0);
        assert_eq!(f.row, Row::Idle);
    }

    /// The prompt came up at nearly every stop. Trailing along, an errand and a jump after us are no
    /// coming; being called is, for a few seconds.
    #[test]
    fn asks_to_be_petted_only_when_it_has_come() {
        for flying in [false, true] {
            let mut f = Follow::default();
            for x in [0.0, 60.0, 130.0, 900.0] {
                for _ in 0..180 {
                    f.step(&at(x, 0.0), flying, DT, |_| true);
                    assert!(!f.just_came(), "only stood still at {x}");
                }
            }
            let o = at(900.0, 0.0);
            assert!(f.send(V2::new(960.0, -6.0)));
            for _ in 0..240 {
                f.step(&o, flying, DT, |_| true);
                assert!(!f.just_came(), "back from an errand");
            }
            f.recall();
            run(&mut f, &o, flying, 2.0);
            assert!(f.just_came(), "called");
            run(&mut f, &o, flying, ASKS_SECS);
            assert!(!f.just_came(), "not for ever");
            // From where it was: first it has to get here.
            f.recall();
            f.step(&at(1080.0, 0.0), flying, DT, |_| true);
            assert!(!f.just_came(), "on its way");
            run(&mut f, &at(1080.0, 0.0), flying, 3.0);
            assert!(f.just_came(), "there");
            f.petted();
            run(&mut f, &at(1080.0, 0.0), flying, 1.0);
            assert!(!f.just_came(), "petted");
        }
    }

    #[test]
    fn runs_an_errand_once_and_comes_back() {
        for flying in [false, true] {
            let mut f = Follow::default();
            let o = at(0.0, 0.0);
            run(&mut f, &o, flying, 0.5);
            let to = V2::new(70.0, -6.0);
            assert!(f.send(to));
            assert!(!f.send(to), "one at a time");
            let mut reached = 0;
            for _ in 0..240 {
                reached += u32::from(f.step(&o, flying, DT, |_| true));
            }
            assert_eq!(reached, 1);
            assert!(!f.on_errand());
            assert!((f.pos - Follow::target(&o, flying)).length() < 6.0);
            assert!(!f.send(V2::new(500.0, 0.0)), "too far");
        }
    }
}
