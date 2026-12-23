//! Playing with less: taps in place of holds, one press at a time (Settings -> Access -> Hands),
//! and the gamepad's ability modifier. Engine-free.
//!
//! [`Modifier`] decides which gamepad inputs cast and mute what they do otherwise;
//! [`Hands::step`] turns what the player presses into the [`MoveInput`] the game acts on. Only
//! real input goes through it (`read_input` in `nodes/game.rs`): bots and pilots don't.

use super::movement::MoveInput;

/// An armed modifier waits this long for its button.
pub const ARMED_SECS: f32 = 3.0;
/// A direction let go within this time was a tap.
const TAP: f32 = 0.25;
/// With "keep running": Up or Down tapped this long before an attack still aims it.
const AIM_MEMORY: f32 = 0.4;
/// Draw weapons let go here while Attack is held: just short of the full-draw special.
pub const LOOSE_AT: f32 = 0.85;
/// A full jump is over by then.
const FULL_JUMP: f32 = 0.8;
/// A wind-up that never gets full (an empty quiver) gives up.
const CHARGE_MAX: f32 = 4.0;

/// Most inputs that have a second use with the modifier.
pub const LAYER: usize = 12;

/// The ability modifier as the game sees it this tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModKeys {
    pub pressed: bool,
    pub held: bool,
    /// Tap to arm, in place of holding.
    pub toggle: bool,
    /// Nothing else has the input (menus, dialogue).
    pub free: bool,
}

/// One input with a second use.
#[derive(Debug, Clone, Copy, Default)]
pub struct Key {
    pub pressed: bool,
    pub held: bool,
}

/// One step in a list by two actions that share inputs but not their dead zone (what moves the
/// character, the menus' keys): one push of a stick is one step, whichever notices it first.
pub fn one_step(a: Key, b: Key) -> bool {
    let held = |k: Key| k.held && !k.pressed;
    (a.pressed || b.pressed) && !held(a) && !held(b)
}

/// The gamepad's ability modifier. While it is on, an input with a second use does that one and
/// its own is muted, until it is let go.
#[derive(Debug, Clone, Default)]
pub struct Modifier {
    armed: f32,
    on: bool,
    fired: [bool; LAYER],
    down: [bool; LAYER],
    /// Pressed while the modifier was on, and not let go since.
    taken: [bool; LAYER],
}

impl Modifier {
    pub fn step(&mut self, m: ModKeys, keys: &[Key], dt: f32) {
        self.fired = [false; LAYER];
        self.armed = (self.armed - dt).max(0.0);
        for (i, k) in keys.iter().enumerate().take(LAYER) {
            self.down[i] = k.held;
            self.taken[i] &= k.held || k.pressed;
        }
        if !m.free {
            (self.armed, self.on) = (0.0, false);
            return;
        }
        if !m.toggle {
            self.armed = 0.0;
        } else if m.pressed {
            self.armed = if self.armed > 0.0 { 0.0 } else { ARMED_SECS };
        }
        self.on = m.held || self.armed > 0.0;
        if !self.on {
            return;
        }
        for (i, k) in keys.iter().enumerate().take(LAYER) {
            if k.pressed {
                (self.fired[i], self.taken[i], self.armed) = (true, true, 0.0);
            }
        }
    }

    /// Held or armed.
    pub fn on(&self) -> bool {
        self.on
    }

    /// Tapped, and waiting for a button.
    pub fn armed(&self) -> bool {
        self.armed > 0.0
    }

    /// Input `i` does its second thing now.
    pub fn fired(&self, i: usize) -> bool {
        self.fired.get(i) == Some(&true)
    }

    /// Input `i` was pressed for its second thing and is still down.
    pub fn taken(&self, i: usize) -> bool {
        self.taken.get(i) == Some(&true)
    }

    /// What input `i` does by itself doesn't count now.
    pub fn muted(&self, i: usize) -> bool {
        self.taken(i) || self.on && self.down.get(i) == Some(&true)
    }
}

/// The options (Settings -> Access -> Hands).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Opts {
    pub hold_attack: bool,
    pub auto_run: bool,
    pub full_jumps: bool,
    pub aim_toggle: bool,
}

/// The character this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Body {
    pub on_floor: bool,
    /// Hurt or staggered.
    pub hurt: bool,
    /// Something that hurts is right ahead in the direction of running.
    pub danger: bool,
    /// A press of Attack would go off now.
    pub ready: bool,
    /// The special is ready: let go.
    pub charged: bool,
    pub ranged: bool,
    /// A weapon that is drawn and let go, and how far it is drawn.
    pub draws: bool,
    pub draw: Option<f32>,
}

/// What the options need to remember between ticks.
#[derive(Debug, Clone, Default)]
pub struct Hands {
    aim: bool,
    aim_key: bool,
    /// Running by itself: -1 or 1.
    run: i8,
    /// The direction pressed, for how long, and whether that press only stopped the run.
    dir: i8,
    dir_t: f32,
    stopped: bool,
    down_key: bool,
    up_t: f32,
    down_t: f32,
    jump_t: f32,
    /// Winding up the special by itself, for how long.
    charge: Option<f32>,
    /// Attack was down when something else had the input: it has to come up first.
    attack_wait: bool,
}

impl Hands {
    /// Something else has the input, or the character is gone from here: nothing goes on by
    /// itself.
    pub fn rest(&mut self) {
        *self = Self {
            // (A direction or the aim key still down is not a new press afterwards.)
            dir: self.dir,
            dir_t: TAP,
            aim_key: self.aim_key,
            down_key: self.down_key,
            attack_wait: true,
            ..Self::default()
        };
    }

    /// Runs on by itself: -1, 1 or 0.
    pub fn running(&self) -> i8 {
        self.run
    }

    /// `charge`: the "Charged attack" button went down.
    pub fn step(
        &mut self,
        o: Opts,
        raw: MoveInput,
        charge: bool,
        body: Body,
        dt: f32,
    ) -> MoveInput {
        let mut out = raw;
        self.step_aim(o, raw, body, &mut out);
        self.step_run(o, raw, body, dt, &mut out);
        if o.full_jumps {
            self.jump_t = if raw.jump_pressed {
                FULL_JUMP
            } else {
                (self.jump_t - dt).max(0.0)
            };
            out.jump_held |= self.jump_t > 0.0;
        }
        self.attack_wait &= raw.attack_held && !raw.attack_pressed;
        self.step_attack(o, raw, charge, body, dt, &mut out);
        out
    }

    fn step_aim(&mut self, o: Opts, raw: MoveInput, body: Body, out: &mut MoveInput) {
        let pressed = raw.aim && !std::mem::replace(&mut self.aim_key, raw.aim);
        self.aim_key = raw.aim;
        if !o.aim_toggle || !body.ranged || body.hurt {
            self.aim = false;
        } else if pressed {
            self.aim = !self.aim;
        }
        if o.aim_toggle {
            out.aim = self.aim;
        }
    }

    fn step_run(&mut self, o: Opts, raw: MoveInput, body: Body, dt: f32, out: &mut MoveInput) {
        let dir = if raw.x > 0.5 {
            1
        } else if raw.x < -0.5 {
            -1
        } else {
            0
        };
        let down = raw.down && !self.down_key;
        self.down_key = raw.down;
        if !o.auto_run {
            (self.run, self.stopped, self.dir) = (0, false, dir);
            (self.up_t, self.down_t) = (0.0, 0.0);
            return;
        }
        if dir != self.dir {
            if dir != 0 {
                self.stopped = self.run != 0;
                self.run = 0;
                self.dir_t = 0.0;
            } else {
                if !self.stopped && self.dir_t < TAP {
                    self.run = self.dir;
                }
                self.stopped = false;
            }
            self.dir = dir;
        }
        self.dir_t += dt;
        if self.dir_t >= TAP {
            // Kept down: walks, like without the option.
            self.stopped = false;
        }
        // (In the air Down aims a slash.)
        if body.hurt || out.aim || (body.danger || down) && body.on_floor {
            self.run = 0;
        }
        if self.stopped {
            out.x = 0.0;
        } else if self.dir == 0 && self.run != 0 {
            out.x = f32::from(self.run);
        }
        // One press at a time: Up or Down just before an attack still counts.
        for (t, now) in [(&mut self.up_t, raw.up), (&mut self.down_t, raw.down)] {
            *t = if now { AIM_MEMORY } else { (*t - dt).max(0.0) };
        }
        out.up |= self.up_t > 0.0 && !raw.down;
        out.down |= self.down_t > 0.0 && !raw.up && !body.on_floor;
    }

    fn step_attack(
        &mut self,
        o: Opts,
        raw: MoveInput,
        charge: bool,
        body: Body,
        dt: f32,
        out: &mut MoveInput,
    ) {
        if let Some(t) = &mut self.charge {
            // (While it is being drawn it will get full, however long that takes.)
            if body.draw.is_none() {
                *t += dt;
            }
            // Full, pressed again, struck, or something else to do with the weapon.
            let full = body.charged && (body.ready || body.ranged);
            if full || charge || body.hurt || raw.attack_pressed || *t > CHARGE_MAX {
                self.charge = None;
                out.attack_held = false;
                return;
            }
            (out.attack_held, out.attack_pressed) = (true, false);
            return;
        }
        if charge && !body.hurt {
            self.charge = Some(0.0);
            (out.attack_held, out.attack_pressed) = (true, false);
            return;
        }
        if !o.hold_attack {
            return;
        }
        let held = raw.attack_held && !self.attack_wait;
        if body.ranged && body.draws {
            out.attack_held = held && body.draw.is_none_or(|d| d < LOOSE_AT);
        } else {
            out.attack_held = false;
            out.attack_pressed |= held && body.ready;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::math::V2;
    use crate::logic::movement::{AttackDir, Contacts, Controller};

    const DT: f32 = 1.0 / 60.0;
    const ALL: Opts = Opts {
        hold_attack: true,
        auto_run: true,
        full_jumps: true,
        aim_toggle: true,
    };
    const FLOOR: Body = Body {
        on_floor: true,
        hurt: false,
        danger: false,
        ready: true,
        charged: false,
        ranged: false,
        draws: false,
        draw: None,
    };

    fn key(pressed: bool, held: bool) -> Key {
        Key { pressed, held }
    }

    const MOD: ModKeys = ModKeys {
        pressed: false,
        held: true,
        toggle: false,
        free: true,
    };
    const TAPPED: ModKeys = ModKeys {
        pressed: true,
        held: true,
        toggle: true,
        free: true,
    };
    const LEFT_ALONE: ModKeys = ModKeys {
        pressed: false,
        held: false,
        toggle: true,
        free: true,
    };

    #[test]
    fn holding_the_modifier_mutes_and_casts() {
        let mut m = Modifier::default();
        // Down before the modifier: no cast, but muted meanwhile.
        m.step(MOD, &[key(false, true), key(true, true)], DT);
        assert!(!m.fired(0) && m.muted(0) && !m.taken(0));
        assert!(m.fired(1) && m.muted(1));
        // The modifier goes first: the button it used stays muted until it is let go.
        let off = ModKeys { held: false, ..MOD };
        m.step(off, &[key(false, true), key(false, true)], DT);
        assert!(!m.muted(0) && m.muted(1) && !m.fired(1));
        m.step(off, &[key(false, false), key(false, false)], DT);
        m.step(off, &[key(true, true), key(true, true)], DT);
        assert!(!m.muted(0) && !m.muted(1) && !m.fired(0));
        // Several casts under one hold.
        for _ in 0..2 {
            m.step(MOD, &[key(true, true)], DT);
            assert!(m.fired(0));
            m.step(MOD, &[key(false, false)], DT);
        }
    }

    #[test]
    fn a_tapped_modifier_waits_for_one_button() {
        let mut m = Modifier::default();
        m.step(TAPPED, &[Key::default()], DT);
        for _ in 0..60 {
            m.step(LEFT_ALONE, &[Key::default()], DT);
        }
        assert!(m.on() && m.armed());
        m.step(LEFT_ALONE, &[key(true, true)], DT);
        assert!(m.fired(0) && !m.armed());
        m.step(LEFT_ALONE, &[key(false, true)], DT);
        assert!(m.muted(0) && !m.on());
        m.step(LEFT_ALONE, &[key(false, false)], DT);
        m.step(LEFT_ALONE, &[key(true, true)], DT);
        assert!(!m.fired(0) && !m.muted(0), "one button for one tap");
        // Tapped again, waited too long, or a menu came up: off.
        m.step(TAPPED, &[Key::default()], DT);
        m.step(LEFT_ALONE, &[Key::default()], DT);
        m.step(TAPPED, &[Key::default()], DT);
        m.step(LEFT_ALONE, &[Key::default()], DT);
        assert!(!m.on());
        m.step(TAPPED, &[Key::default()], DT);
        for _ in 0..200 {
            m.step(LEFT_ALONE, &[Key::default()], DT);
        }
        assert!(!m.on());
        m.step(TAPPED, &[Key::default()], DT);
        m.step(
            ModKeys {
                free: false,
                ..LEFT_ALONE
            },
            &[Key::default()],
            DT,
        );
        m.step(LEFT_ALONE, &[key(true, true)], DT);
        assert!(!m.fired(0));
        // Holding it works all the same.
        m.step(TAPPED, &[Key::default()], DT);
        let held = ModKeys {
            pressed: false,
            ..TAPPED
        };
        for _ in 0..2 {
            m.step(held, &[key(true, true)], DT);
            assert!(m.fired(0));
            m.step(held, &[key(false, false)], DT);
        }
        m.step(LEFT_ALONE, &[Key::default()], DT);
        assert!(!m.on());
    }

    #[test]
    fn nothing_changes_without_an_option() {
        let mut h = Hands::default();
        for n in 0..256u32 {
            let b = |i: u32| n >> i & 1 == 1;
            let raw = MoveInput {
                x: if b(0) { 1.0 } else { -0.4 },
                up: b(1),
                down: b(2),
                jump_pressed: b(3),
                jump_held: b(4),
                dash_pressed: b(5),
                attack_pressed: b(6),
                attack_held: b(7),
                aim: b(1) ^ b(3),
                stick: b(2).then_some(V2::new(1.0, 0.0)),
            };
            let body = Body {
                ranged: b(4),
                draws: b(5),
                ..FLOOR
            };
            assert_eq!(h.step(Opts::default(), raw, false, body, DT), raw);
        }
    }

    fn walk(x: f32) -> MoveInput {
        MoveInput {
            x,
            ..MoveInput::default()
        }
    }

    fn hold(h: &mut Hands, raw: MoveInput, body: Body, secs: f32) -> MoveInput {
        let mut out = MoveInput::default();
        for _ in 0..(secs / DT).round() as u32 {
            out = h.step(ALL, raw, false, body, DT);
        }
        out
    }

    #[test]
    fn a_tap_runs_on_until_told_otherwise() {
        let stops: [(&str, MoveInput, Body); 5] = [
            ("the same way again", walk(1.0), FLOOR),
            ("the other way", walk(-1.0), FLOOR),
            (
                "down",
                MoveInput {
                    down: true,
                    ..walk(0.0)
                },
                FLOOR,
            ),
            (
                "struck",
                walk(0.0),
                Body {
                    hurt: true,
                    ..FLOOR
                },
            ),
            (
                "thorns ahead",
                walk(0.0),
                Body {
                    danger: true,
                    ..FLOOR
                },
            ),
        ];
        for (what, raw, body) in stops {
            let mut h = Hands::default();
            assert_eq!(hold(&mut h, walk(1.0), FLOOR, 0.1).x, 1.0);
            assert_eq!(hold(&mut h, walk(0.0), FLOOR, 5.0).x, 1.0, "{what}");
            assert_eq!(hold(&mut h, raw, body, 0.1).x, 0.0, "{what}");
            assert_eq!(hold(&mut h, walk(0.0), FLOOR, 0.1).x, 0.0, "{what}");
        }
        let mut h = Hands::default();
        hold(&mut h, walk(-1.0), FLOOR, 0.1);
        hold(&mut h, walk(0.0), FLOOR, 0.1);
        assert_eq!(h.running(), -1);
        h.rest();
        assert_eq!(hold(&mut h, walk(0.0), FLOOR, 0.1).x, 0.0);
        // Kept down, a direction walks as ever: also the one that stopped the run.
        assert_eq!(hold(&mut h, walk(1.0), FLOOR, 1.0).x, 1.0);
        assert_eq!(hold(&mut h, walk(0.0), FLOOR, 0.1).x, 0.0);
        hold(&mut h, walk(1.0), FLOOR, 0.1);
        hold(&mut h, walk(0.0), FLOOR, 0.1);
        assert_eq!(hold(&mut h, walk(-1.0), FLOOR, 0.5).x, -1.0);
        assert_eq!(hold(&mut h, walk(0.0), FLOOR, 0.1).x, 0.0);
    }

    #[test]
    fn up_and_down_can_be_tapped_before_the_attack() {
        let mut h = Hands::default();
        let up = MoveInput {
            up: true,
            ..MoveInput::default()
        };
        hold(&mut h, up, FLOOR, 0.05);
        let hit = MoveInput {
            attack_pressed: true,
            ..MoveInput::default()
        };
        assert!(hold(&mut h, hit, FLOOR, DT).up);
        assert!(!hold(&mut h, hit, FLOOR, 1.0).up);
        let air = Body {
            on_floor: false,
            ..FLOOR
        };
        let down = MoveInput {
            down: true,
            ..MoveInput::default()
        };
        hold(&mut h, down, air, 0.05);
        assert!(hold(&mut h, hit, air, DT).down);
    }

    /// The real controller under the filter, `secs` long: swings (ordinary, heavy).
    fn swings(
        o: Opts,
        input: impl Fn(u32) -> (MoveInput, bool),
        secs: f32,
    ) -> (Vec<AttackDir>, u32) {
        let mut h = Hands::default();
        let mut c = Controller::default();
        let on = Contacts {
            on_floor: true,
            wall: 0,
        };
        let (mut plain, mut heavy) = (Vec::new(), 0);
        for n in 0..(secs / DT) as u32 {
            let (raw, charge) = input(n);
            let body = Body {
                ready: c.attack_ready(),
                charged: c.charged(),
                ..FLOOR
            };
            let i = h.step(o, raw, charge, body, DT);
            let (_, ev) = c.step(DT, &i, on, V2::ZERO);
            match ev.attack {
                Some(_) if ev.heavy => heavy += 1,
                Some(d) => plain.push(d),
                None => {}
            }
        }
        (plain, heavy)
    }

    #[test]
    fn a_held_attack_repeats_at_the_weapons_pace() {
        let held = |n| {
            let i = MoveInput {
                attack_pressed: n == 0,
                attack_held: true,
                ..MoveInput::default()
            };
            (i, false)
        };
        let (plain, heavy) = swings(ALL, held, 3.5);
        // One each 0.34 s, as fast as pressing.
        assert!((10..=11).contains(&plain.len()), "{}", plain.len());
        assert_eq!(heavy, 0);
        assert_eq!(swings(Opts::default(), held, 3.5).0.len(), 1);
    }

    #[test]
    fn one_press_charges_and_lets_go() {
        for o in [ALL, Opts::default()] {
            let once = |n| (MoveInput::default(), n == 5);
            assert_eq!(swings(o, once, 3.0), (vec![], 1));
            // Again, early: called off.
            let twice = |n| (MoveInput::default(), n == 5 || n == 15);
            assert_eq!(swings(o, twice, 3.0), (vec![], 0));
            // Right after a swing: it waits for the weapon.
            let after = |n| {
                let i = MoveInput {
                    attack_pressed: n == 0,
                    attack_held: n < 3,
                    ..MoveInput::default()
                };
                (i, n == 4)
            };
            assert_eq!(swings(o, after, 3.0), (vec![AttackDir::Side], 1));
        }
    }

    #[test]
    fn a_held_draw_weapon_shoots_short_of_its_special() {
        let raw = MoveInput {
            attack_held: true,
            ..MoveInput::default()
        };
        let body = |d| Body {
            ranged: true,
            draws: true,
            draw: d,
            ..FLOOR
        };
        let mut h = Hands::default();
        assert!(h.step(ALL, raw, false, body(None), DT).attack_held);
        assert!(h.step(ALL, raw, false, body(Some(0.5)), DT).attack_held);
        assert!(!h.step(ALL, raw, false, body(Some(0.9)), DT).attack_held);
        assert!(h.step(ALL, raw, false, body(None), DT).attack_held);
    }

    #[test]
    fn an_attack_that_confirmed_something_does_not_swing() {
        let held = MoveInput {
            attack_held: true,
            ..MoveInput::default()
        };
        let pressed = MoveInput {
            attack_pressed: true,
            ..held
        };
        let bow = Body {
            ranged: true,
            draws: true,
            ..FLOOR
        };
        let acts = |i: MoveInput, b: Body| {
            if b.draws {
                i.attack_held
            } else {
                i.attack_pressed
            }
        };
        for body in [FLOOR, bow] {
            // Let go first, or pressed again.
            for then in [MoveInput::default(), pressed] {
                let mut h = Hands::default();
                h.rest();
                for _ in 0..30 {
                    assert!(!acts(h.step(ALL, held, false, body, DT), body));
                }
                h.step(ALL, then, false, body, DT);
                assert!(acts(h.step(ALL, held, false, body, DT), body));
            }
            // Without the option a held button is what it was.
            let mut h = Hands::default();
            h.rest();
            assert_eq!(h.step(Opts::default(), held, false, body, DT), held);
        }
    }

    #[test]
    fn one_push_of_a_stick_is_one_step() {
        // Past one dead zone first, a tick or more later past the other; either way round.
        for (a, b) in [(0, 3), (3, 0), (2, 2)] {
            let at = |n: i32, from: i32| key(n == from, n >= from);
            let steps = (0..10).filter(|n| one_step(at(*n, a), at(*n, b))).count();
            assert_eq!(steps, 1, "{a} {b}");
        }
        assert!(one_step(key(true, true), key(false, false)));
    }

    #[test]
    fn taps_jump_high_and_aim() {
        let mut h = Hands::default();
        let tap = MoveInput {
            jump_pressed: true,
            jump_held: true,
            ..MoveInput::default()
        };
        h.step(ALL, tap, false, FLOOR, DT);
        assert!(hold(&mut h, MoveInput::default(), FLOOR, 0.4).jump_held);
        assert!(!hold(&mut h, MoveInput::default(), FLOOR, 1.0).jump_held);
        let bow = Body {
            ranged: true,
            ..FLOOR
        };
        let aim = MoveInput {
            aim: true,
            ..MoveInput::default()
        };
        assert!(hold(&mut h, aim, bow, 0.1).aim);
        assert!(hold(&mut h, MoveInput::default(), bow, 2.0).aim);
        assert!(!hold(&mut h, aim, bow, 0.1).aim);
        hold(&mut h, MoveInput::default(), bow, 0.1);
        assert!(hold(&mut h, aim, bow, 0.1).aim);
        // Another weapon in hand: not still on when the bow comes back.
        hold(&mut h, MoveInput::default(), FLOOR, 0.1);
        assert!(!hold(&mut h, MoveInput::default(), bow, 0.1).aim);
    }
}
