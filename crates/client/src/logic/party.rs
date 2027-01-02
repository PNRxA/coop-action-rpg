//! Party quality of life and co-op synergies (pure rules; Godot glue in
//! `nodes/game/party.rs`): party-list arrows and off-screen markers, the ping wheel's kinds,
//! "travel to player" rules, and the combo effects that reward playing together.

use super::math::V2;

/// Co-op state saved with the character (a defaulted field added in v14: older saves load with
/// nothing pending and nothing paid).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CoopSave {
    /// Trades agreed but not finished with the peer (`logic/trade.rs` journal).
    pub trades: super::trade::Journal,
    /// World events paid and the running one's contribution.
    pub events: super::world_events::EventSave,
    /// This character's id for servers that keep their worlds (random, made on its first join;
    /// 0 = not yet). Added with protocol v22, like `custody`.
    pub id: u64,
    /// Goods in a server's custody on their way out of or into this save.
    pub custody: super::custody::Custody,
}

impl CoopSave {
    /// Test helper / journal view: events paid.
    pub fn events_paid(&self) -> &[super::world_events::EventKey] {
        &self.events.paid
    }
}

// ---------------------------------------------------------------------------------------------
// Pings
// ---------------------------------------------------------------------------------------------

/// One ping-wheel entry: wire kind (`GameEvent::Ping::kind`), label, colour (RGB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PingKind {
    pub kind: u8,
    pub name: &'static str,
    pub rgb: [u8; 3],
}

/// The ping wheel, clockwise from the top (kind 2 "go" is the old quick ping some clients
/// still send; it shows like "here").
pub const PINGS: [PingKind; 4] = [
    PingKind {
        kind: 0,
        name: "Here",
        rgb: [255, 220, 120],
    },
    PingKind {
        kind: 1,
        name: "Help!",
        rgb: [255, 110, 90],
    },
    PingKind {
        kind: 3,
        name: "Loot",
        rgb: [140, 230, 140],
    },
    PingKind {
        kind: 4,
        name: "Danger",
        rgb: [255, 70, 200],
    },
];

pub fn ping_kind(kind: u8) -> PingKind {
    PINGS
        .iter()
        .copied()
        .find(|p| p.kind == kind)
        .unwrap_or(PINGS[0])
}

/// Ping-wheel slot under a stick / mouse direction (y down), or `None` inside the dead zone.
pub fn ping_slot(x: f32, y: f32, dead: f32) -> Option<usize> {
    if !(x.is_finite() && y.is_finite()) || (x * x + y * y).sqrt() < dead {
        return None;
    }
    // Up, right, down, left.
    Some(if y.abs() >= x.abs() {
        if y < 0.0 { 0 } else { 2 }
    } else if x > 0.0 {
        1
    } else {
        3
    })
}

/// How long a ping stays on screen / as an edge marker (seconds).
pub const PING_SECS: f32 = 6.0;
/// The same player can ping at most this often (no spam).
pub const PING_COOLDOWN: f32 = 0.6;

// ---------------------------------------------------------------------------------------------
// Party list and markers
// ---------------------------------------------------------------------------------------------

/// Distance to show in the party list ("12m"): tiles of 16 px.
pub fn distance_m(from: V2, to: V2) -> u32 {
    ((to - from).length() / 16.0).round() as u32
}

/// Party-list bearing: "->12m" (nothing when they are right here).
pub fn bearing(from: V2, to: V2) -> String {
    let m = distance_m(from, to);
    if m < 3 {
        String::new()
    } else {
        format!("{}{m}m", arrow(from, to))
    }
}

/// An 8-way arrow glyph pointing from `from` to `to` (y down), for the party list.
pub fn arrow(from: V2, to: V2) -> &'static str {
    let d = to - from;
    if d.length() < 24.0 {
        return "o";
    }
    let a = d.y.atan2(d.x); // 0 = right, pi/2 = down
    let i = ((a / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
    ["->", "\\v", "v", "v/", "<-", "^\\", "^", "/^"][i as usize]
}

/// Where an off-screen marker for `target` sits: clamped to the view rectangle (`view_min`
/// .. `view_max`, world coordinates) inset by `margin`, with the direction it points in.
/// `None` if the target is on screen.
pub fn edge_marker(view_min: V2, view_max: V2, target: V2, margin: f32) -> Option<(V2, V2)> {
    let inside = target.x >= view_min.x
        && target.x <= view_max.x
        && target.y >= view_min.y
        && target.y <= view_max.y;
    if inside {
        return None;
    }
    let c = (view_min + view_max) * 0.5;
    let half = (view_max - view_min) * 0.5 - V2::new(margin, margin);
    let d = target - c;
    if d.length() < 1e-3 || half.x <= 0.0 || half.y <= 0.0 {
        return None;
    }
    // Scale the direction until it touches the inset rectangle.
    let sx = if d.x.abs() > 1e-6 {
        half.x / d.x.abs()
    } else {
        f32::INFINITY
    };
    let sy = if d.y.abs() > 1e-6 {
        half.y / d.y.abs()
    } else {
        f32::INFINITY
    };
    let s = sx.min(sy);
    Some((c + d * s, d * (1.0 / d.length())))
}

// ---------------------------------------------------------------------------------------------
// Travel to a player
// ---------------------------------------------------------------------------------------------

/// Channel before travelling to a party member (stand still; damage interrupts it).
pub const TRAVEL_CHANNEL: f32 = 3.0;
/// Between two travels.
pub const TRAVEL_COOLDOWN: f32 = 20.0;
/// No travelling this soon after taking damage or hitting something.
pub const TRAVEL_COMBAT_LOCK: f32 = 5.0;

/// What the player is doing, for [`can_travel`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TravelCheck {
    pub online: bool,
    pub target_zone_known: bool,
    pub same_zone: bool,
    pub downed_or_dead: bool,
    /// Seconds since we last took damage or landed a hit.
    pub since_combat: f32,
    pub cooldown_left: f32,
    /// A boss fight in our zone is on (its gate is sealed).
    pub boss_fight: bool,
    /// The target zone is a boss arena whose fight is going on as far as we know.
    pub target_boss_arena: bool,
}

/// In a fight: a boss encounter runs in our zone, or we took or landed a hit moments ago.
pub fn in_fight(boss_fight: bool, since_combat: f32) -> bool {
    boss_fight || since_combat < TRAVEL_COMBAT_LOCK
}

/// Why trading waits right now (`None`: go ahead). While it does, other players are no Up
/// target (no "trade with ..." prompt, Up does nothing to them) and the Party window's trade
/// says this line: a trade window would stop a player mid-fight.
pub fn trade_wait(trial_running: bool, in_fight: bool) -> Option<&'static str> {
    if trial_running {
        Some("Trade after the trial")
    } else if in_fight {
        Some("Trade after the fight")
    } else {
        None
    }
}

/// Foes this many levels above one's Combat level are worth a warning (going there, arriving).
pub const FAR_ABOVE: u16 = 8;

/// Whether foes of level `foes` are far above someone of Combat level `mine`. Combat stops at
/// [`MAX_LEVEL`](super::stats::MAX_LEVEL) while the last zones go on past it: who can't train any
/// further isn't told to.
pub fn far_above(foes: u16, mine: u16) -> bool {
    foes.min(super::stats::MAX_LEVEL) > mine + FAR_ABOVE
}

/// Why "travel to player" isn't possible right now (a short reason for the toast), or Ok.
/// Waypoint rules, sensibly: anywhere outside a fight, to wherever a party member is (you land
/// next to them, like the waypoint menu's "travel to ally"), but not out of a sealed boss
/// arena, not while down, not straight out of combat, and with a cooldown.
pub fn can_travel(c: &TravelCheck) -> Result<(), &'static str> {
    if !c.online {
        return Err("you are not in a shared world");
    }
    if !c.target_zone_known {
        return Err("they are between zones");
    }
    if c.same_zone {
        return Err("already in their zone");
    }
    if c.downed_or_dead {
        return Err("not while you are down");
    }
    if c.boss_fight {
        return Err("the arena is sealed");
    }
    if c.since_combat < TRAVEL_COMBAT_LOCK {
        return Err("not in the middle of a fight");
    }
    if c.cooldown_left > 0.0 {
        return Err("travel is recovering");
    }
    let _ = c.target_boss_arena; // joining a fight is allowed (late join is supported)
    Ok(())
}

/// How long one waits, on arriving, for the ally one travelled to (seconds). They may have
/// entered the zone themselves only a moment before and not said yet where they stand.
pub const JOIN_WAIT: f32 = 4.0;
/// Feet further than this from where one arrived: walked off (settling on the ground isn't).
const JOIN_MOVED: f32 = 12.0;

/// "Take me to them": the wish of somebody who travelled to an ally, from the moment they enter
/// the zone until the ally's position there is known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JoinAlly<Id> {
    pub who: Id,
    /// Where we arrived.
    from: V2,
    hp: i32,
    waited: f32,
}

/// What is known when the wish is looked at.
#[derive(Debug, Clone, Copy)]
pub struct JoinCheck {
    /// The ally is in our zone.
    pub here: bool,
    /// Where they stand, once they said so.
    pub ally: Option<V2>,
    pub feet: V2,
    pub hp: i32,
    /// In a fight, down, resting, at a menu or in a talk: not to be moved.
    pub busy: bool,
    /// A boss arena here is sealed.
    pub sealed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Join {
    Wait,
    /// Next to them, here.
    Go(V2),
    /// Not any more, and why.
    Drop(&'static str),
}

impl<Id> JoinAlly<Id> {
    pub fn new(who: Id, from: V2, hp: i32) -> Self {
        Self {
            who,
            from,
            hp,
            waited: 0.0,
        }
    }

    /// `dt` after the last look (0: just arrived). Nobody is moved who has begun something else,
    /// and nobody who waited is put into an arena that is sealed by now.
    pub fn look(&mut self, c: &JoinCheck, dt: f32) -> Join {
        self.waited += dt;
        if !c.here {
            Join::Drop("they left")
        } else if (c.feet - self.from).length() > JOIN_MOVED {
            Join::Drop("you moved")
        } else if c.hp < self.hp {
            Join::Drop("you were hurt")
        } else if c.busy {
            Join::Drop("you are busy")
        } else if c.sealed {
            Join::Drop("the arena is sealed")
        } else if let Some(at) = c.ally {
            Join::Go(at + V2::new(-14.0, 0.0))
        } else if self.waited >= JOIN_WAIT {
            Join::Drop("no word from them")
        } else {
            Join::Wait
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Co-op synergies (all feed the Kinship skill)
// ---------------------------------------------------------------------------------------------

/// Kindred Strike: hitting an enemy that carries a status somebody *else* put on it.
pub const KINDRED_BONUS: f32 = 0.15;
/// Kinship XP per kindred strike (once per enemy per few seconds, see `KINDRED_EVERY`).
pub const KINDRED_XP: u32 = 6;
pub const KINDRED_EVERY: f32 = 3.0;

/// Damage multiplier for a hit on an enemy with `enemy_status` (mask) when we applied
/// `mine` (mask of statuses this player put on it in the last few seconds). Only statuses
/// from someone else count, and only harmful ones (`harmful` mask).
pub fn kindred_strike(enemy_status: u16, mine: u16, harmful: u16) -> Option<f32> {
    let theirs = enemy_status & harmful & !mine;
    (theirs != 0).then_some(1.0 + KINDRED_BONUS)
}

/// Shared Hearth: standing within this range of an ally who is channelling Hearthmend.
pub const HEARTH_RANGE: f32 = 48.0;
/// Heal per second (percent of max HP) while in a friend's Hearthmend.
pub const HEARTH_HEAL_PCT_PER_SEC: f32 = 4.0;
/// Kinship XP per second spent in a friend's Hearthmend.
pub const HEARTH_XP_PER_SEC: f32 = 2.0;

/// Shared Hearth heal for `dt` seconds (fractional HP carried by the caller).
pub fn hearth_heal(max_hp: i32, dt: f32) -> f32 {
    max_hp.max(0) as f32 * HEARTH_HEAL_PCT_PER_SEC / 100.0 * dt
}

/// Kinship XP for eating a camp-fire feast someone else cooked.
pub const FEAST_SHARED_XP: u32 = 25;
/// Kinship XP for finishing a world event with other players there.
pub const EVENT_WITH_ALLIES_XP: u32 = 60;

/// The right side of a friend's row: Combat level and where they are. Nobody has level 0: that is one
/// whose profile hasn't come yet.
pub fn row_status(level: u16, bearing: &str) -> String {
    match level {
        0 => bearing.to_owned(),
        l => format!("C{l} {bearing}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friend_without_a_profile_yet_has_no_level() {
        assert_eq!(row_status(0, "<-12m"), "<-12m");
        assert_eq!(row_status(20, "<-12m"), "C20 <-12m");
    }

    fn arrived() -> (JoinAlly<u32>, JoinCheck) {
        let from = V2::new(100.0, 368.0);
        let c = JoinCheck {
            here: true,
            ally: None,
            feet: from,
            hp: 35,
            busy: false,
            sealed: false,
        };
        (JoinAlly::new(1, from, 35), c)
    }

    #[test]
    fn one_lands_next_to_an_ally_whose_position_comes_late() {
        let at = V2::new(40.0, 368.0);
        let to = Join::Go(at + V2::new(-14.0, 0.0));
        // Known on arrival.
        let (mut j, mut c) = arrived();
        c.ally = Some(at);
        assert_eq!(j.look(&c, 0.0), to);
        // They came just before us and say it later (settling on the ground is not walking off).
        let (mut j, mut c) = arrived();
        assert_eq!(j.look(&c, 0.0), Join::Wait);
        c.feet.y += 4.0;
        for _ in 0..60 {
            assert_eq!(j.look(&c, 1.0 / 60.0), Join::Wait);
        }
        c.ally = Some(at);
        assert_eq!(j.look(&c, 1.0 / 60.0), to);
    }

    #[test]
    fn the_wish_to_join_ends_when_something_else_began() {
        type Change = fn(&mut JoinCheck);
        let ends: [(Change, &str); 5] = [
            (|c| c.here = false, "they left"),
            (|c| c.feet.x += 20.0, "you moved"),
            (|c| c.hp -= 1, "you were hurt"),
            (|c| c.busy = true, "you are busy"),
            (|c| c.sealed = true, "the arena is sealed"),
        ];
        for (change, why) in ends {
            // Also when their position comes in that very moment.
            for ally in [None, Some(V2::new(40.0, 368.0))] {
                let (mut j, mut c) = arrived();
                assert_eq!(j.look(&c, 0.0), Join::Wait);
                change(&mut c);
                c.ally = ally;
                assert_eq!(j.look(&c, 0.1), Join::Drop(why));
            }
        }
    }

    #[test]
    fn nobody_waits_for_an_ally_for_long() {
        let (mut j, c) = arrived();
        assert_eq!(j.look(&c, JOIN_WAIT - 0.1), Join::Wait);
        assert_eq!(j.look(&c, 0.2), Join::Drop("no word from them"));
    }

    #[test]
    fn nobody_at_the_cap_is_told_to_train() {
        assert!(far_above(14, 5) && !far_above(13, 5));
        // (The Great Balance is level 66: Combat 20 is warned, the cap never is.)
        assert!(far_above(66, 20) && far_above(66, 40) && !far_above(66, 42));
        assert!(!far_above(66, 50) && !far_above(60, 50));
    }

    #[test]
    fn ping_wheel_slots_and_kinds() {
        assert_eq!(ping_slot(0.0, -1.0, 0.3), Some(0));
        assert_eq!(ping_slot(1.0, 0.1, 0.3), Some(1));
        assert_eq!(ping_slot(0.0, 1.0, 0.3), Some(2));
        assert_eq!(ping_slot(-1.0, 0.0, 0.3), Some(3));
        assert_eq!(ping_slot(0.1, 0.1, 0.3), None);
        assert_eq!(ping_kind(4).name, "Danger");
        assert_eq!(
            ping_kind(2).name,
            "Here",
            "the old 'go' ping shows as 'here'"
        );
        assert_eq!(ping_kind(77).name, "Here");
    }

    #[test]
    fn trading_waits_for_trials_bosses_and_fights() {
        // Nothing going on (a fresh session's last fight is long ago).
        assert!(!in_fight(false, 100.0));
        assert_eq!(trade_wait(false, false), None);
        // A boss encounter counts however long ago the last blow was.
        assert!(in_fight(true, 100.0));
        // A blow given or taken counts for the same time as for travel.
        assert!(in_fight(false, 0.0));
        assert!(in_fight(false, TRAVEL_COMBAT_LOCK - 0.1));
        assert!(!in_fight(false, TRAVEL_COMBAT_LOCK));
        assert!(trade_wait(false, true).is_some_and(|w| w.contains("fight")));
        // The trial's line wins: a trial is a fight too.
        for f in [false, true] {
            assert!(trade_wait(true, f).is_some_and(|w| w.contains("trial")));
        }
    }

    #[test]
    fn arrows_and_distances() {
        let o = V2::new(100.0, 100.0);
        assert_eq!(arrow(o, V2::new(400.0, 100.0)), "->");
        assert_eq!(arrow(o, V2::new(-400.0, 100.0)), "<-");
        assert_eq!(arrow(o, V2::new(100.0, -300.0)), "^");
        assert_eq!(arrow(o, V2::new(100.0, 500.0)), "v");
        assert_eq!(arrow(o, V2::new(105.0, 100.0)), "o");
        assert_eq!(distance_m(o, V2::new(260.0, 100.0)), 10);
        assert_eq!(bearing(o, V2::new(260.0, 100.0)), "->10m");
        assert_eq!(bearing(o, V2::new(110.0, 100.0)), "");
    }

    #[test]
    fn edge_markers_clamp_to_the_view() {
        let (a, b) = (V2::new(0.0, 0.0), V2::new(640.0, 360.0));
        assert_eq!(edge_marker(a, b, V2::new(300.0, 200.0), 8.0), None);
        let (p, dir) = edge_marker(a, b, V2::new(2000.0, 180.0), 8.0).unwrap();
        assert!((p.x - 632.0).abs() < 0.01 && (p.y - 180.0).abs() < 0.01);
        assert!(dir.x > 0.99);
        let (p, _) = edge_marker(a, b, V2::new(320.0, -900.0), 8.0).unwrap();
        assert!((p.y - 8.0).abs() < 0.01 && (p.x - 320.0).abs() < 0.01);
        // Diagonal: lands on the edge it reaches first, inside the inset rect.
        let (p, _) = edge_marker(a, b, V2::new(-1000.0, 1000.0), 8.0).unwrap();
        assert!(p.x >= 7.99 && p.x <= 632.01 && p.y >= 7.99 && p.y <= 352.01);
    }

    #[test]
    fn travel_rules() {
        let ok = TravelCheck {
            online: true,
            target_zone_known: true,
            since_combat: 60.0,
            ..Default::default()
        };
        assert_eq!(can_travel(&ok), Ok(()));
        for (bad, why) in [
            (
                TravelCheck {
                    online: false,
                    ..ok
                },
                "shared",
            ),
            (
                TravelCheck {
                    same_zone: true,
                    ..ok
                },
                "already",
            ),
            (
                TravelCheck {
                    downed_or_dead: true,
                    ..ok
                },
                "down",
            ),
            (
                TravelCheck {
                    boss_fight: true,
                    ..ok
                },
                "sealed",
            ),
            (
                TravelCheck {
                    since_combat: 1.0,
                    ..ok
                },
                "fight",
            ),
            (
                TravelCheck {
                    cooldown_left: 3.0,
                    ..ok
                },
                "recovering",
            ),
            (
                TravelCheck {
                    target_zone_known: false,
                    ..ok
                },
                "between",
            ),
        ] {
            assert!(can_travel(&bad).unwrap_err().contains(why));
        }
        // Joining friends who are fighting a boss is fine.
        assert!(
            can_travel(&TravelCheck {
                target_boss_arena: true,
                ..ok
            })
            .is_ok()
        );
    }

    #[test]
    fn kindred_strike_needs_someone_elses_status() {
        let harmful = 0b0111;
        assert_eq!(kindred_strike(0, 0, harmful), None);
        assert_eq!(
            kindred_strike(0b0001, 0b0001, harmful),
            None,
            "our own burn"
        );
        assert_eq!(
            kindred_strike(0b1000, 0, harmful),
            None,
            "a buff isn't a combo"
        );
        assert_eq!(kindred_strike(0b0011, 0b0001, harmful), Some(1.15));
        assert!((hearth_heal(100, 0.5) - 2.0).abs() < 1e-4);
    }
}
