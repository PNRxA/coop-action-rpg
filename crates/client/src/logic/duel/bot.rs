//! A fighter that plays by presses of buttons like anybody: the two bots of `--duel-test` and the
//! pairs `sim.rs` measures the weights with. Middling on purpose: it misjudges distances, sees a
//! shot late and guesses what a blade will do.

use coop_protocol::DuelRing;

use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::stats::WeaponClass;

/// What the bot sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub class: Option<WeaponClass>,
    pub ring: DuelRing,
    pub me: V2,
    pub on_floor: bool,
    pub them: V2,
    /// How far our blade reaches (px).
    pub reach: f32,
    /// A press would strike, shoot or cast now.
    pub ready: bool,
    /// 0..1 of a charge or a draw under way.
    pub draw: Option<f32>,
    /// Lights we have out (knots, burning ground), and whether the focus is bright.
    pub lit: usize,
    pub bright: bool,
    pub wisp: Option<V2>,
    /// The nearest thing that flies at us.
    pub shot: Option<V2>,
}

/// What it is told to do now and then, for the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Habit {
    /// Slashes at everything that comes near.
    pub deflect: bool,
    /// Dashes whenever they are close.
    pub dodge: bool,
}

#[derive(Debug, Clone)]
pub struct Bot {
    rng: Rng,
    pub habit: Habit,
    /// Seconds until it may strike again (it thinks), it goes back, it holds a charge.
    think: f32,
    back: f32,
    charge: bool,
    /// Its guess of a good distance now.
    want: f32,
    want_t: f32,
    /// Seconds until it answers the shot it saw, and how.
    answer: Option<(f32, u32)>,
    calm: f32,
    cross: f32,
    n: u32,
}

impl Bot {
    pub fn new(seed: u32, habit: Habit) -> Self {
        Self {
            rng: Rng::new(seed),
            habit,
            think: 0.3,
            back: 0.0,
            charge: false,
            want: 0.0,
            want_t: 0.0,
            answer: None,
            calm: 0.0,
            cross: 0.0,
            n: 0,
        }
    }

    /// Runs to `x`.
    pub fn walk(me: V2, x: f32) -> MoveInput {
        let d = x - me.x;
        MoveInput {
            x: if d.abs() > 5.0 { d.signum() } else { 0.0 },
            ..Default::default()
        }
    }

    pub fn step(&mut self, v: &View, dt: f32) -> MoveInput {
        for t in [
            &mut self.think,
            &mut self.back,
            &mut self.want_t,
            &mut self.calm,
            &mut self.cross,
        ] {
            *t = (*t - dt).max(0.0);
        }
        let far = v.class.is_some_and(WeaponClass::is_far);
        let mut input = if far { self.shoot(v) } else { self.swing(v) };
        self.guard(v, far, dt, &mut input);
        // Never out of the ring.
        let edge = 14.0;
        if v.me.x < v.ring.x0 + edge {
            input.x = 1.0;
        } else if v.me.x > v.ring.x1 - edge {
            input.x = -1.0;
        }
        input
    }

    /// Shots on their way, and blades about to come.
    fn guard(&mut self, v: &View, far: bool, dt: f32, input: &mut MoveInput) {
        let d = v.them - v.me;
        if self.habit.dodge && self.calm <= 0.0 && d.x.abs() < 46.0 {
            self.calm = 0.8;
            input.dash_pressed = true;
            return;
        }
        if let Some((t, how)) = &mut self.answer {
            *t -= dt;
            if *t > 0.0 {
                return;
            }
            let how = *how;
            self.answer = None;
            match how {
                // (A slash the way it comes from.)
                0..=34 if !far => {
                    input.x = d.x.signum();
                    input.up = false;
                    input.attack_pressed = true;
                }
                35..=64 => input.dash_pressed = true,
                65..=74 if v.on_floor => {
                    input.jump_pressed = true;
                    input.jump_held = true;
                }
                _ => {}
            }
            return;
        }
        let near = v.shot.is_some_and(|s| (s - v.me).length() < 90.0);
        if near && self.calm <= 0.0 {
            self.calm = 0.35;
            let how = if self.habit.deflect {
                0
            } else {
                self.rng.below(100)
            };
            self.answer = Some((self.rng.range_f(0.02, 0.12), how));
        }
    }

    fn swing(&mut self, v: &View) -> MoveInput {
        let d = v.them - v.me;
        let toward = d.x.signum();
        let mut input = MoveInput {
            attack_held: self.charge,
            ..Default::default()
        };
        if self.want_t <= 0.0 {
            // (Where it thinks its blade ends.)
            self.want_t = 0.7;
            self.want = v.reach + self.rng.range_f(-8.0, 8.0);
        }
        if self.back > 0.0 {
            input.x = -toward;
            return input;
        }
        if d.x.abs() > self.want {
            input.x = toward;
            if !self.charge && d.x.abs() > 70.0 && self.think <= 0.0 && self.rng.chance(2) {
                // Winds up on the way in.
                self.charge = true;
            }
            return input;
        }
        // (Face them, then strike.)
        input.x = toward * 0.3;
        if self.charge {
            if v.draw.is_some_and(|c| c >= 1.0) {
                self.charge = false;
                input.attack_held = false;
                self.after();
            }
            return input;
        }
        if v.ready && self.think <= 0.0 && d.y.abs() < 40.0 {
            input.attack_pressed = true;
            input.up = d.y < -24.0;
            self.after();
        }
        input
    }

    /// A blow is struck: another, or a step back.
    fn after(&mut self) {
        self.n += 1;
        if self.rng.chance(55) {
            self.back = self.rng.range_f(0.2, 0.55);
        }
        self.think = self.rng.range_f(0.02, 0.35);
    }

    fn shoot(&mut self, v: &View) -> MoveInput {
        let d = v.them - v.me;
        let toward = if d.x < 0.0 { -1.0 } else { 1.0 };
        let mut input = MoveInput::default();
        let lamp = v.class == Some(WeaponClass::Wisplamp);
        // Crowded: past them or away, wherever there is more room.
        if self.cross > 0.0 {
            input.x = if self.n.is_multiple_of(2) {
                toward
            } else {
                -toward
            };
            input.attack_held = lamp && v.wisp.is_some();
            return input;
        }
        // Too close to draw anything: a few steps back, as long as there is room.
        let slow = matches!(
            v.class,
            Some(WeaponClass::Arbalest | WeaponClass::Sling | WeaponClass::Censer)
        );
        let room = if toward > 0.0 {
            v.me.x - v.ring.x0
        } else {
            v.ring.x1 - v.me.x
        };
        if slow && d.x.abs() < 64.0 && room > 40.0 && self.think <= 0.0 && self.back <= 0.0 {
            input.x = -toward;
            input.attack_held = v.draw.is_some_and(|d| d < 0.6);
            return input;
        }
        if d.x.abs() < 40.0 && self.back <= 0.0 && self.calm <= 0.0 && self.rng.chance(12) {
            self.n = u32::from(room > 70.0);
            (self.cross, self.back) = (0.3, 1.1);
            input.x = if self.n.is_multiple_of(2) {
                toward
            } else {
                -toward
            };
            input.dash_pressed = true;
            return input;
        }
        if let Some(w) = v.wisp.filter(|_| lamp) {
            // Feet planted, the keys steer.
            let to = v.them - V2::new(0.0, 12.0) - w;
            input.aim = true;
            input.x = if to.x.abs() > 8.0 { to.x.signum() } else { 0.0 };
            input.up = to.y < -10.0;
            input.down = to.y > 10.0;
            input.attack_held = !(v.bright && to.length() < 34.0);
            return input;
        }
        let good = match v.class {
            Some(WeaponClass::Arbalest) => 170.0,
            Some(WeaponClass::Censer) => 80.0,
            _ => 120.0,
        };
        if let Some(draw) = v.draw {
            // (Weapons drawn to loose; or the special on its way.)
            let pressed = v.shot.is_some_and(|s| (s - v.me).length() < 90.0) || d.x.abs() < 70.0;
            let full = match (self.charge, pressed) {
                (_, true) if slow => 0.45,
                (true, _) => 1.0,
                _ => 0.75,
            };
            input.attack_held = draw < full;
            // (Going back as it draws, while there is room; what it looses it looses at them.)
            input.x = if input.attack_held && slow && d.x.abs() < good && room > 30.0 {
                -toward
            } else {
                toward * 0.3
            };
            input.aim = !input.attack_held || input.x * toward > 0.0;
            if !input.attack_held {
                self.charge = self.rng.chance(35);
                self.think = self.rng.range_f(0.1, 0.45);
            }
            return input;
        }
        if v.ready && self.think <= 0.0 && d.x.abs() < 230.0 {
            input.x = toward * 0.3;
            input.aim = true;
            input.attack_pressed = true;
            let special = match v.class {
                Some(WeaponClass::Spindle | WeaponClass::Censer) => v.lit > 1 && v.bright,
                Some(WeaponClass::Bow) => self.rng.chance(18),
                _ => true,
            };
            input.attack_held = special;
            if matches!(
                v.class,
                Some(WeaponClass::Bow | WeaponClass::Spindle | WeaponClass::Censer)
            ) {
                self.charge = special;
            }
            if !special {
                self.think = self.rng.range_f(0.05, 0.4);
            }
            return input;
        }
        if d.x.abs() < good - 30.0 {
            input.x = -toward;
        } else if d.x.abs() > good + 40.0 {
            input.x = toward;
        }
        input
    }
}
