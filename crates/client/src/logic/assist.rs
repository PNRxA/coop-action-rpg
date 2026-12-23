//! The assist options for the player's own character (Settings, Access; `docs/GAMEPLAY.md`,
//! "Assist options"), engine-free. Factors come from `nodes::prefs`; 1 is today's game to the
//! last digit.
//!
//! **Which factor a source uses.** Something a foe did (its body, its attacks, its shots, a
//! boss's beam, the burn or poison they leave) counts as a *blow*: [`Harm::Blow`]. Something
//! the level did (thorns, spikes, steam vents and the burn they leave, the Lantern Trial's gloom)
//! is a *hazard*: [`Harm::Hazard`]. Falling out of a level and deep water cost nothing anyway.
//!
//! Everything here is applied on the player's own client, at the very end, so what goes out (HP,
//! `PlayerHurt`) is what really happened, and nothing tells anyone why.

use super::access::AimAssist;
use super::math::Rect;

/// Where harm to the player comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Harm {
    /// A foe.
    #[default]
    Blow,
    /// The level.
    Hazard,
}

impl Harm {
    /// By the foe that dealt it, if one did.
    pub fn of<T>(source: Option<T>) -> Self {
        if source.is_some() {
            Harm::Blow
        } else {
            Harm::Hazard
        }
    }
}

/// The player's two damage factors (0..=1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shares {
    pub blows: f32,
    pub hazards: f32,
}

impl Default for Shares {
    fn default() -> Self {
        Self {
            blows: 1.0,
            hazards: 1.0,
        }
    }
}

impl Shares {
    /// The factor for one source, whole percent.
    pub fn pct(self, harm: Harm) -> i32 {
        let f = match harm {
            Harm::Blow => self.blows,
            Harm::Hazard => self.hazards,
        };
        (f.clamp(0.0, 1.0) * 100.0).round() as i32
    }

    /// What is left of a hit of `amount` (after defence and shells). One that does damage does
    /// at least 1, unless the option says nothing at all.
    pub fn hit(self, harm: Harm, amount: i32) -> i32 {
        let pct = self.pct(harm);
        if amount <= 0 || pct >= 100 {
            return amount;
        }
        if pct == 0 {
            return 0;
        }
        ((i64::from(amount) * i64::from(pct) + 50) / 100).max(1) as i32
    }
}

/// Burns and poison: many small ticks. The part of a tick that is less than 1 HP waits for the
/// next one (rounding each up would leave a weak burn as it was).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DotPart(i64);

impl DotPart {
    pub fn tick(&mut self, amount: i32, pct: i32) -> i32 {
        if amount <= 0 || pct >= 100 {
            return amount;
        }
        self.0 += i64::from(amount) * i64::from(pct.max(0));
        let whole = self.0 / 100;
        self.0 -= whole * 100;
        whole as i32
    }
}

/// Whose burn it is after another one was lit on top: the two merge into the stronger, so that
/// one's source decides (the older one's if they are alike). `now`, `new`: damage per tick; `now`
/// is `None` if nothing burns.
pub fn burn_source(now: Option<(Harm, i32)>, new: (Harm, i32)) -> Harm {
    match now {
        Some((harm, power)) if power >= new.1 => harm,
        _ => new.0,
    }
}

/// What a blow teaches (Barkhide) and what thorns give back: a foe's in full, so that the option
/// costs nobody their training; a hazard's only as far as it hurt (else a bed of spikes that
/// costs nothing would train somebody who just stands in it).
pub fn felt(harm: Harm, full: i32, dealt: i32) -> i32 {
    match harm {
        Harm::Blow => full,
        Harm::Hazard => dealt,
    }
}

/// The dash can come again at least this long after its protection ended: with longer timing
/// windows dashing on and on would otherwise be a shield without a gap.
pub const DASH_GAP: f32 = 0.08;

/// Seconds a dash protects. `again`: the time until the next dash.
pub fn dash_safe(dash_time: f32, again: f32, timing: f32) -> f32 {
    if timing <= 1.0 {
        return dash_time;
    }
    (dash_time * timing).min(again - DASH_GAP).max(dash_time)
}

/// Factor on foes' wind-ups this tick. Only this player may notice: somebody else in the zone,
/// or somebody else simulating the foes, means the usual length.
pub fn windups(option: f32, authority: bool, others_here: usize) -> f32 {
    if authority && others_here == 0 {
        option.clamp(1.0, 2.0)
    } else {
        1.0
    }
}

/// Clock of a skill check (the trades, the focus hit): it runs slower, everything in it alike, so
/// that every window is open that much longer and the same skill earns the same quality.
pub fn check_dt(dt: f32, timing: f32) -> f32 {
    dt / timing.max(1.0)
}

/// Half angle (degrees) in which a shot is drawn to a foe, of a family with `cone`. `None`: not at
/// all.
pub fn aim_cone(help: AimAssist, cone: f32) -> Option<f32> {
    match help {
        AimAssist::Off => None,
        AimAssist::Normal => Some(cone),
        // (The keys aim in eight directions, 45 degrees apart: from 22.5 on, there is always one
        // that finds the foe.)
        AimAssist::Strong => Some((cone * 2.0).max(24.0)),
    }
}

/// A side slash is about to start, no direction held, with [`AimAssist::Strong`]: the way to turn,
/// if nobody stands in reach in front but somebody does right behind. `reach`: the blade's.
pub fn turn_to_foe(
    help: AimAssist,
    facing: i8,
    me: Rect,
    reach: f32,
    foes: impl Iterator<Item = Rect>,
) -> Option<i8> {
    if help != AimAssist::Strong {
        return None;
    }
    let side = |dir: i8| {
        let x = if dir > 0 {
            me.center().x
        } else {
            me.center().x - reach
        };
        Rect::new(x, me.pos.y, reach, me.size.y)
    };
    let (front, back) = (side(facing), side(-facing));
    let mut behind = false;
    for f in foes {
        if f.intersects(&front) {
            return None;
        }
        behind |= f.intersects(&back);
    }
    behind.then_some(-facing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::access::{DAMAGE, HAZARDS, TIMING, WINDUPS};
    use crate::logic::math::V2;

    fn f(pct: u16) -> f32 {
        f32::from(pct) / 100.0
    }

    #[test]
    fn a_hit_is_scaled_once_and_still_hurts() {
        let usual = Shares::default();
        for n in [-3, 0, 1, 7, 250, 99_999] {
            assert_eq!(usual.hit(Harm::Blow, n), n);
            assert_eq!(usual.hit(Harm::Hazard, n), n);
        }
        let s = Shares {
            blows: 0.5,
            hazards: 0.25,
        };
        assert_eq!(s.hit(Harm::Blow, 40), 20);
        assert_eq!(s.hit(Harm::Blow, 7), 4);
        assert_eq!(s.hit(Harm::Hazard, 40), 10);
        for pct in DAMAGE {
            let s = Shares {
                blows: f(pct),
                ..usual
            };
            assert_eq!(s.pct(Harm::Blow), i32::from(pct));
            assert_eq!(s.pct(Harm::Hazard), 100, "the other one stays");
            for n in 1..200 {
                let got = s.hit(Harm::Blow, n);
                assert!((1..=n).contains(&got), "{n} at {pct}%: {got}");
            }
            assert_eq!(s.hit(Harm::Blow, 0), 0, "a shell took it all");
        }
    }

    #[test]
    fn hazards_can_cost_nothing_but_blows_cannot() {
        let none = Shares {
            blows: 0.1,
            hazards: 0.0,
        };
        assert_eq!(none.hit(Harm::Hazard, 500), 0);
        assert_eq!(none.hit(Harm::Blow, 3), 1);
        assert!(HAZARDS.contains(&0) && !DAMAGE.contains(&0));
        assert_eq!(Harm::of(Some(7)), Harm::Blow);
        assert_eq!(Harm::of(None::<i32>), Harm::Hazard);
    }

    #[test]
    fn a_burn_adds_up_to_its_share() {
        for pct in DAMAGE.into_iter().chain(HAZARDS) {
            let mut part = DotPart::default();
            let sum: i32 = (0..100).map(|_| part.tick(3, i32::from(pct))).sum();
            assert_eq!(sum, 3 * i32::from(pct), "{pct}%");
        }
    }

    #[test]
    fn a_burn_belongs_to_whoever_lit_the_stronger_one() {
        use Harm::{Blow, Hazard};
        assert_eq!(burn_source(None, (Hazard, 1)), Hazard);
        assert_eq!(burn_source(Some((Blow, 5)), (Hazard, 2)), Blow);
        assert_eq!(burn_source(Some((Hazard, 5)), (Blow, 2)), Hazard);
        assert_eq!(burn_source(Some((Hazard, 2)), (Blow, 5)), Blow);
        assert_eq!(burn_source(Some((Hazard, 3)), (Blow, 3)), Hazard);
    }

    #[test]
    fn a_foes_blow_teaches_in_full_and_free_spikes_nothing() {
        assert_eq!(felt(Harm::Blow, 40, 4), 40);
        assert_eq!(felt(Harm::Hazard, 40, 0), 0);
        assert_eq!(felt(Harm::Hazard, 40, 40), 40);
    }

    #[test]
    fn a_dash_protects_longer_but_never_all_the_time() {
        assert_eq!(dash_safe(0.16, 0.45, 1.0), 0.16);
        assert_eq!(dash_safe(0.16, 0.45, 2.0), 0.32);
        for t in TIMING {
            for again in [0.21, 0.3, 0.45, 0.6] {
                let safe = dash_safe(0.16, again, f(t));
                assert!(safe >= 0.16);
                assert!(
                    safe <= 0.16 || again - safe > DASH_GAP - 1e-4,
                    "{t} {again}"
                );
            }
        }
    }

    #[test]
    fn windups_are_longer_only_alone() {
        for w in WINDUPS {
            assert_eq!(windups(f(w), true, 0), f(w));
            assert_eq!(windups(f(w), true, 1), 1.0, "somebody arrived");
            assert_eq!(windups(f(w), false, 0), 1.0, "not ours to simulate");
        }
        assert_eq!(windups(1.0, true, 0), 1.0);
    }

    #[test]
    fn the_cone_is_off_the_familys_or_wider() {
        for cone in [9.0, 14.0, 16.0] {
            assert_eq!(aim_cone(AimAssist::Off, cone), None);
            assert_eq!(aim_cone(AimAssist::Normal, cone), Some(cone));
            assert!(aim_cone(AimAssist::Strong, cone).unwrap() > 22.5);
        }
        assert_eq!(AimAssist::default(), AimAssist::Normal);
    }

    #[test]
    fn a_slash_turns_only_to_a_foe_right_behind() {
        let me = Rect::from_feet(V2::new(100.0, 100.0), 12.0, 28.0);
        let foe = |x: f32| Rect::from_feet(V2::new(x, 100.0), 16.0, 20.0);
        let turn = |help, foes: &[Rect]| turn_to_foe(help, 1, me, 32.0, foes.iter().copied());
        let strong = AimAssist::Strong;
        assert_eq!(turn(strong, &[foe(75.0)]), Some(-1));
        assert_eq!(turn(strong, &[foe(75.0), foe(125.0)]), None, "one in front");
        assert_eq!(turn(strong, &[foe(30.0)]), None, "out of reach");
        assert_eq!(turn(strong, &[]), None);
        assert_eq!(turn(AimAssist::Normal, &[foe(75.0)]), None);
        assert_eq!(turn(AimAssist::Off, &[foe(75.0)]), None);
    }

    /// Two players side by side: one with everything on, one with nothing. Each client works
    /// out its own numbers, so what one sets must not show in the other's.
    #[test]
    fn a_friends_assists_change_nothing_for_me() {
        use crate::logic::enemy_ai::{EnemyBrain, Mode, Sense, catalog};
        let ann = Shares {
            blows: 0.1,
            hazards: 0.0,
        };
        let bob = Shares::default();
        let roster = &catalog().kinds;
        let def = roster.iter().find(|d| d.key == "stonehorn").unwrap();
        // The wind-up of a foe Ann simulates, in seconds, with `others` in the zone.
        let measure = |others: usize| {
            let mut b = EnemyBrain::new(def, V2::ZERO, 5);
            b.windup_mul = windups(1.5, true, others);
            let bobs = [V2::new(60.0, 0.0)];
            let (mut t, mut secs) = (0.0, 0.0);
            while t < 20.0 {
                let s = Sense {
                    dt: 1.0 / 60.0,
                    pos: V2::ZERO,
                    vel: V2::ZERO,
                    on_floor: true,
                    wall: 0,
                    on_ceiling: false,
                    ledge: false,
                    targets: &bobs,
                    players: 1 + others as u32,
                    airborne: &[false],
                    partner: None,
                    wounded: false,
                    allies: &[],
                    hazards: &[],
                    water: None,
                    footing: None,
                };
                b.tick(&s);
                t += s.dt;
                if b.mode == Mode::Windup {
                    secs += s.dt;
                } else if secs > 0.0 {
                    break;
                }
            }
            (secs, b.contact_damage(), b.xp(), b.loot_rolls(), b.max_hp)
        };
        let (alone, together) = (measure(0), measure(1));
        assert!((together.0 - def.ai.windup).abs() < 0.04, "{together:?}");
        assert!((alone.0 - def.ai.windup * 1.5).abs() < 0.04, "{alone:?}");
        // The blow, what the kill is worth and what it takes are the same foe's.
        assert_eq!(
            (alone.1, alone.2, alone.3, alone.4),
            (together.1, together.2, together.3, together.4)
        );
        let blow = together.1.unwrap().0;
        assert_eq!(bob.hit(Harm::Blow, blow), blow);
        assert!(ann.hit(Harm::Blow, blow) < blow);
    }
}
