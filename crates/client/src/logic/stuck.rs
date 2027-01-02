//! "I'm stuck" in the pause menu: where it takes the player, or why not now.
//!
//! Back to the last rest point, as after a fall. Home when there is none, or when the player
//! already stands at it (it may lie in the dead end itself). It is not a rest and not a death:
//! nothing is healed, paid, lost or woken. Rooms with a way out of their own are left by it, since
//! the bell or the line may be just what a stuck player can't get back to.

use super::math::V2;

/// No leaving this soon after a blow dealt or taken (s).
pub const CALM_SECS: f32 = 6.0;
/// This close to the rest point counts as standing at it (px; three tiles).
pub const AT_REST_POINT: f32 = 48.0;

/// Where the player is, as far as leaving goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    World,
    Trial,
    Sounding,
    Lodging,
    /// The Dead Mile.
    Road,
    /// The same, beside the cart.
    Cart,
}

/// What the player is doing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Situation<'a> {
    pub zone: &'a str,
    pub feet: V2,
    /// Zone and feet of the last rest point, if its zone still exists.
    pub rest_point: Option<(&'a str, V2)>,
    pub place: Place,
    pub down: bool,
    /// Fading to another zone, or channelling a travel.
    pub travelling: bool,
    pub trading: bool,
    /// A boss fight runs here (its arena is sealed).
    pub boss_fight: bool,
    /// A quest's race is on: the way back must not win it.
    pub racing: bool,
    /// Seconds since we dealt or took a blow.
    pub since_combat: f32,
}

/// Where it leads.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    RestPoint(String, V2),
    /// The start zone's spawn.
    Home,
    LeaveTrial,
    ClimbOut,
    /// Beside the lamp cart: nobody gives a journey up for a ledge.
    ToCart,
    /// Whoever stands there already wants to go: back to Hob.
    LeaveRoad,
}

/// Where "I'm stuck" takes the player now, or the reason shown instead.
pub fn way_out(s: &Situation) -> Result<Way, &'static str> {
    if s.down {
        return Err("Not while you are down");
    }
    if s.travelling {
        return Err("You are already on your way");
    }
    if s.trading {
        return Err("Finish the trade first");
    }
    if s.place == Place::Lodging {
        return Err("The door leads out of here");
    }
    if s.boss_fight {
        return Err("Not during a boss fight");
    }
    if s.racing {
        return Err("Not while a race is on");
    }
    if s.since_combat < CALM_SECS {
        return Err("Too soon after a fight");
    }
    Ok(match (s.place, s.rest_point) {
        (Place::Trial, _) => Way::LeaveTrial,
        (Place::Sounding, _) => Way::ClimbOut,
        (Place::Road, _) => Way::ToCart,
        (Place::Cart, _) => Way::LeaveRoad,
        (_, Some((zone, at))) if zone != s.zone || (at - s.feet).length() > AT_REST_POINT => {
            Way::RestPoint(zone.to_owned(), at)
        }
        _ => Way::Home,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHRINE: V2 = V2 { x: 400.0, y: 300.0 };

    fn calm() -> Situation<'static> {
        Situation {
            zone: "rootwound",
            feet: V2::new(100.0, 300.0),
            rest_point: Some(("rootwound", SHRINE)),
            since_combat: 60.0,
            ..Situation::default()
        }
    }

    #[test]
    fn back_to_the_rest_point_here_or_elsewhere() {
        let to = Ok(Way::RestPoint("rootwound".into(), SHRINE));
        assert_eq!(way_out(&calm()), to);
        // The same spot in another zone is not "already there".
        let s = Situation {
            zone: "hollow_drop",
            feet: SHRINE,
            ..calm()
        };
        assert_eq!(way_out(&s), to);
    }

    #[test]
    fn home_without_a_rest_point_or_at_it() {
        let s = Situation {
            rest_point: None,
            ..calm()
        };
        assert_eq!(way_out(&s), Ok(Way::Home));
        for (dx, way) in [
            (0.0, Way::Home),
            (AT_REST_POINT, Way::Home),
            (
                AT_REST_POINT + 1.0,
                Way::RestPoint("rootwound".into(), SHRINE),
            ),
        ] {
            let s = Situation {
                feet: SHRINE - V2::new(dx, 0.0),
                ..calm()
            };
            assert_eq!(way_out(&s), Ok(way), "{dx} px off");
        }
    }

    #[test]
    fn rooms_are_left_by_their_own_way() {
        let at = |place| way_out(&Situation { place, ..calm() });
        assert_eq!(at(Place::Trial), Ok(Way::LeaveTrial));
        assert_eq!(at(Place::Sounding), Ok(Way::ClimbOut));
        assert_eq!(at(Place::Road), Ok(Way::ToCart));
        assert_eq!(at(Place::Cart), Ok(Way::LeaveRoad));
        assert!(at(Place::Lodging).is_err());
    }

    #[test]
    fn refused_with_a_reason() {
        let c = calm();
        let cases = [
            Situation { down: true, ..c },
            Situation {
                travelling: true,
                ..c
            },
            Situation { trading: true, ..c },
            Situation {
                boss_fight: true,
                ..c
            },
            Situation { racing: true, ..c },
            Situation {
                since_combat: CALM_SECS - 0.1,
                ..c
            },
        ];
        let mut said = std::collections::BTreeSet::new();
        for s in cases {
            // No room and no missing rest point is a way round it.
            for place in [Place::World, Place::Trial, Place::Sounding] {
                for rest_point in [c.rest_point, None] {
                    let why = way_out(&Situation {
                        place,
                        rest_point,
                        ..s
                    })
                    .expect_err("refused");
                    // (It has one row of the pause menu, two lines of thirty letters.)
                    assert!(why.len() <= 30, "{why}");
                    said.insert(why);
                }
            }
        }
        assert_eq!(said.len(), cases.len(), "each has its own reason");
        // Calm again.
        assert!(
            way_out(&Situation {
                since_combat: CALM_SECS,
                ..c
            })
            .is_ok()
        );
    }
}
