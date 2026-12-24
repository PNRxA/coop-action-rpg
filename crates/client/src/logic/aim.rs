//! Where a ranged weapon points: the movement keys, the right stick or the mouse, and the left
//! mouse button as its Attack (pure; in play: `nodes/game/ranged.rs`).

use super::math::V2;
use super::ranged::{angle_between, ballistic};

/// What chose a direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum By {
    Keys,
    Stick,
    /// The mouse, at this point of the world.
    Pointer(V2),
}

/// Where the weapon points (unit vector, from the chest).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub dir: V2,
    pub by: By,
}

impl Aim {
    pub fn keys(dir: V2) -> Self {
        Self { dir, by: By::Keys }
    }
}

/// Everything that could aim this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sources {
    /// The eight ways of the keys (`ranged::keys_aim`).
    pub keys: V2,
    /// The right stick while it is pushed.
    pub stick: Option<V2>,
    /// The mouse in the world, and the chest it is seen from.
    pub pointer: V2,
    pub chest: V2,
    /// The left mouse button is down as Attack.
    pub mouse: bool,
    /// Attack is down (whatever holds it).
    pub attack: bool,
    /// A draw or an early press is still to be loosed.
    pub due: bool,
}

/// Remembers what aimed last: a shot often leaves on the tick its stick or button comes up, or a
/// moment later, and goes where that pointed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Aimer {
    last: Option<Aim>,
}

impl Aimer {
    /// One tick. The mouse goes before the stick, both before the keys.
    pub fn pick(&mut self, s: &Sources) -> Aim {
        let pointed = || {
            let dir = (s.pointer - s.chest).normalized();
            let by = By::Pointer(s.pointer);
            (dir != V2::ZERO).then_some(Aim { dir, by })
        };
        self.last = if s.mouse {
            pointed().or(self.last)
        } else if let Some(dir) = s.stick {
            Some(Aim { dir, by: By::Stick })
        } else {
            // (Attack still down, or down again: that shot is the keys'.)
            self.last
                .filter(|_| s.due && !s.attack)
                .map(|l| match l.by {
                    By::Pointer(_) => pointed().unwrap_or(l),
                    _ => l,
                })
        };
        self.last.unwrap_or(Aim::keys(s.keys))
    }

    /// The draw is off: nothing of it aims a later shot.
    pub fn clear(&mut self) {
        self.last = None;
    }
}

/// The left mouse button as Attack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    held: bool,
    /// It went down for something else, or was cut off: it has to come up first.
    wait: bool,
    dropped: bool,
}

impl Default for Click {
    fn default() -> Self {
        Self {
            held: false,
            wait: true,
            dropped: false,
        }
    }
}

impl Click {
    /// One tick with the weapon in hand and nothing else using the mouse. While it is Attack:
    /// whether it just went down.
    pub fn step(&mut self, down: bool) -> Option<bool> {
        self.wait &= down;
        let was = std::mem::replace(&mut self.held, down && !self.wait);
        self.held.then_some(!was)
    }

    /// Something else has the mouse or the input now.
    pub fn cut(&mut self) {
        self.dropped |= self.held;
        (self.held, self.wait) = (false, true);
    }

    pub fn held(&self) -> bool {
        self.held
    }

    /// It was cut off while down: what it drew is let down, not loosed.
    pub fn take_dropped(&mut self) -> bool {
        std::mem::take(&mut self.dropped)
    }
}

/// The straight line from the weapon at `from` to the pointer `at`. `None`: that is on the weapon
/// or behind it, so the way it lies from the chest (`dir`) has to do.
pub fn sight(from: V2, at: V2, dir: V2) -> Option<V2> {
    let d = at - from;
    (d.length() > 4.0 && angle_between(d, dir) <= 45.0).then(|| d.normalized())
}

/// The launch that carries a shot from `from` through `at` (the flat arc); out of reach, the one
/// that gets furthest that way.
pub fn arc(from: V2, at: V2, speed: f32, gravity: f32) -> V2 {
    if let Some([flat, _]) = ballistic(from, at, speed, gravity) {
        return flat;
    }
    let d = at - from;
    let up = (speed * speed).atan2(gravity * d.x.abs());
    V2::new(d.x.signum() * up.cos(), -up.sin())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::ranged::{Flight, Shooter, Step, Trigger, Tune, launch_speed, ranged};
    use crate::logic::stats::WeaponClass;

    const DT: f32 = 1.0 / 60.0;
    const RIGHT: V2 = V2::new(1.0, 0.0);
    const UP: V2 = V2::new(0.0, -1.0);
    const LEFT: V2 = V2::new(-1.0, 0.0);
    const NONE: Sources = Sources {
        keys: RIGHT,
        stick: None,
        pointer: V2::ZERO,
        chest: V2::ZERO,
        mouse: false,
        attack: false,
        due: false,
    };

    /// A weapon as `ranged_input` and `ranged_after_player` run it: where each shot went.
    struct Archer {
        class: WeaponClass,
        aimer: Aimer,
        shooter: Shooter,
        stick: bool,
        mouse: bool,
    }

    impl Archer {
        fn new(class: WeaponClass) -> Self {
            Self {
                class,
                aimer: Aimer::default(),
                shooter: Shooter::new(class.params().combo),
                stick: false,
                mouse: false,
            }
        }

        /// `key`: Attack on the keyboard, `press`: it went down this tick.
        fn tick(&mut self, key: bool, press: bool, s: Sources, free: bool) -> Option<Aim> {
            let def = ranged(self.class).unwrap();
            let p = self.class.params();
            let tune = Tune {
                capacity: p.combo,
                cooldown: p.cooldown,
                rate: 1.0,
                reach: 1.0,
                buffer: 0.15,
            };
            let attack = key || s.mouse;
            let aim = self.aimer.pick(&Sources {
                attack,
                due: self.shooter.due(),
                ..s
            });
            if !free {
                self.aimer.clear();
            }
            let pushed = s.stick.is_some();
            let push = !std::mem::replace(&mut self.stick, pushed) && pushed;
            let click = !std::mem::replace(&mut self.mouse, s.mouse) && s.mouse;
            let t = Trigger {
                pressed: press || click || push,
                held: attack || pushed,
                rapid: pushed && !attack && !def.draw_to_loose,
                free,
                ..Trigger::default()
            };
            self.shooter.step(def, &tune, t, DT).loose.map(|_| aim)
        }

        /// So many ticks of the same; the shots of them.
        fn run(&mut self, ticks: usize, s: Sources) -> Vec<Aim> {
            (0..ticks)
                .filter_map(|_| self.tick(false, false, s, true))
                .collect()
        }
    }

    fn at(x: f32, y: f32, mouse: bool) -> Sources {
        Sources {
            pointer: V2::new(x, y),
            mouse,
            ..NONE
        }
    }

    fn stick(dir: V2) -> Sources {
        Sources {
            stick: Some(dir),
            ..NONE
        }
    }

    #[test]
    fn a_drawn_shot_goes_to_the_pointer_when_the_button_comes_up() {
        for class in [WeaponClass::Arbalest, WeaponClass::Sling] {
            let mut a = Archer::new(class);
            assert!(a.run(20, at(-90.0, 0.0, true)).is_empty());
            // (The mouse went on: where it is as the button comes up counts.)
            let shot = a.run(1, at(0.0, -90.0, false));
            assert_eq!(shot.len(), 1, "{class:?}");
            assert_eq!(shot[0].dir, UP);
            assert_eq!(shot[0].by, By::Pointer(V2::new(0.0, -90.0)));
        }
    }

    #[test]
    fn a_bow_shoots_at_the_pointer_and_so_does_its_special() {
        let mut a = Archer::new(WeaponClass::Bow);
        let shots = a.run(60, at(-90.0, 0.0, true));
        assert_eq!(shots.iter().map(|s| s.dir).collect::<Vec<_>>(), [LEFT]);
        assert_eq!(a.run(1, at(-90.0, 0.0, false))[0].dir, LEFT);
    }

    #[test]
    fn a_click_too_early_waits_and_still_goes_to_the_pointer() {
        let mut a = Archer::new(WeaponClass::Bow);
        assert_eq!(a.run(2, at(-90.0, 0.0, true)).len(), 1);
        let mut shots = Vec::new();
        for _ in 0..40 {
            // (Clicks as fast as one likes: one of them comes a little early.)
            shots.extend(a.run(2, at(-90.0, 0.0, false)));
            shots.extend(a.run(1, at(-90.0, 0.0, true)));
        }
        assert!(shots.len() > 2);
        assert!(shots.iter().all(|s| s.dir == LEFT), "{shots:?}");
    }

    #[test]
    fn a_drawn_shot_goes_where_the_stick_was_pushed() {
        for class in [WeaponClass::Arbalest, WeaponClass::Sling] {
            let mut a = Archer::new(class);
            assert!(a.run(20, stick(LEFT)).is_empty());
            assert!(a.run(1, stick(UP)).is_empty());
            // Springing back through the middle it is let go: `ranged::stick_aim` says `None`.
            let shot = a.run(1, NONE);
            assert_eq!(shot.len(), 1, "{class:?}");
            assert_eq!((shot[0].dir, shot[0].by), (UP, By::Stick));
        }
    }

    #[test]
    fn nothing_old_aims_a_later_shot() {
        let mut a = Archer::new(WeaponClass::Arbalest);
        for old in [stick(LEFT), at(-90.0, 0.0, true)] {
            // Loosed; cut off by a menu or a blow; the crank not ready: the keys aim after each.
            for how in ["loosed", "cut off", "not ready"] {
                a.run(20, old);
                match how {
                    "loosed" => assert_eq!(a.run(1, NONE).len(), 1),
                    "cut off" => assert_eq!(a.tick(false, false, NONE, false), None),
                    _ => {
                        a.run(1, NONE);
                        a.run(1, old);
                        a.run(30, NONE);
                    }
                }
                a.run(120, NONE);
                assert_eq!(a.tick(true, true, NONE, true), None);
                a.tick(true, false, NONE, true);
                let shot = a.tick(false, false, NONE, true);
                assert_eq!(shot, Some(Aim::keys(RIGHT)), "{how}");
                a.run(120, NONE);
            }
        }
    }

    #[test]
    fn attack_held_on_after_the_stick_or_the_mouse_is_the_keys() {
        for old in [stick(LEFT), at(-90.0, 0.0, true)] {
            let mut a = Archer::new(WeaponClass::Arbalest);
            a.tick(true, true, old, true);
            assert_eq!(a.tick(true, false, NONE, true), None);
            assert_eq!(a.run(1, NONE), [Aim::keys(RIGHT)]);
        }
    }

    #[test]
    fn keys_aim_as_they_did() {
        // Whatever a draw does, and wherever the mouse rests: the direction held that tick.
        for (attack, due) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut a = Aimer::default();
            for keys in [RIGHT, UP, LEFT] {
                let s = Sources {
                    keys,
                    attack,
                    due,
                    ..at(-50.0, 50.0, false)
                };
                assert_eq!(a.pick(&s), Aim::keys(keys));
            }
        }
    }

    #[test]
    fn a_pointer_on_the_chest_keeps_the_last_way() {
        let mut a = Aimer::default();
        assert_eq!(a.pick(&at(0.0, 0.0, true)), Aim::keys(RIGHT));
        a.pick(&at(0.0, -20.0, true));
        assert_eq!(a.pick(&at(0.0, 0.0, true)).dir, UP);
    }

    #[test]
    fn a_click_that_belonged_to_something_else_is_no_attack() {
        let mut c = Click::default();
        // Down since before there was a weapon to use.
        assert_eq!(c.step(true), None);
        assert_eq!(c.step(false), None);
        assert_eq!((c.step(true), c.step(true)), (Some(true), Some(false)));
        // A menu opens over a draw: it is let down, and the button is no attack until it was up.
        c.cut();
        assert!(!c.held() && c.take_dropped() && !c.take_dropped());
        assert_eq!((c.step(true), c.step(true)), (None, None));
        // The click that closes the menu.
        c.cut();
        assert_eq!(c.step(true), None);
        assert_eq!((c.step(false), c.step(true)), (None, Some(true)));
        // Let go in play: nothing dropped.
        assert_eq!(c.step(false), None);
        c.cut();
        assert!(!c.take_dropped());
    }

    #[test]
    fn shots_come_by_the_pointer() {
        let from = V2::new(12.0, -15.0);
        for class in [WeaponClass::Bow, WeaponClass::Arbalest, WeaponClass::Sling] {
            let def = ranged(class).unwrap();
            for draw in [0.0, 0.5, 1.0] {
                let speed = launch_speed(def, draw, false);
                for (x, y) in [
                    (60.0, -20.0),
                    (-60.0, 10.0),
                    (45.0, 40.0),
                    (0.0, -30.0),
                    (180.0, -40.0),
                    (-200.0, 0.0),
                ] {
                    let to = from + V2::new(x, y);
                    let dir = arc(from, to, speed, def.gravity);
                    assert!((dir.length() - 1.0).abs() < 1e-3);
                    let mut f = Flight::new(class, false, from, dir * speed, 1.0).unwrap();
                    let mut near = f32::MAX;
                    while f.step(&[]) == Step::Fly {
                        near = near.min((f.pos - to).length());
                    }
                    if ballistic(from, to, speed, def.gravity).is_some() {
                        assert!(near < 4.0, "{class:?} {draw} to {x},{y}: off by {near}");
                    } else {
                        // As far as it goes: about 45 degrees up that way.
                        assert!(dir.x * x > 0.0 && (0.3..0.95).contains(&-dir.y), "{dir:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_pointer_at_the_weapon_does_not_turn_the_shot() {
        let from = V2::new(12.0, 0.0);
        assert_eq!(sight(from, V2::new(100.0, 0.0), RIGHT), Some(RIGHT));
        for x in [2.0, 11.0, 12.0, 14.0] {
            assert_eq!(sight(from, V2::new(x, 0.0), RIGHT), None);
        }
    }
}
