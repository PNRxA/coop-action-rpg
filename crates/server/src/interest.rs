//! Interest management (protocol v13): what each recipient in a zone needs of the zone's
//! snapshots. Routing decisions only (the relay still never looks at gameplay):
//!
//! - **Player states** are relayed at the full 20 Hz between players near each other. A player
//!   far from the recipient (off their screen by a margin) is relayed at most every
//!   [`FAR_INTERVAL`], and a player whose state hasn't changed at all (standing still, in a
//!   menu, at a station) at most every [`IDLE_INTERVAL`] as a keep-alive. Anything that changes
//!   what the recipient must react to (HP, animation such as downed / dead, statuses, auras,
//!   level, Kindle) goes through at once.
//! - **Enemy snapshots** carry only the enemies within [`ENTITY_RANGE`] of the recipient
//!   (all of them while the recipient's position is unknown). Far puppets hold their last
//!   state until they come in range; joins (`ZoneWelcome`) and the stored zone snapshot stay
//!   complete.

use std::time::{Duration, Instant};

use coop_protocol::{EntityState, PlayerState};

/// Players further apart than this (|dx| or |dy|, px) are "far" (the view is 640x360).
pub const FAR_X: f32 = 720.0;
pub const FAR_Y: f32 = 440.0;
pub const FAR_INTERVAL: Duration = Duration::from_millis(200);
pub const IDLE_INTERVAL: Duration = Duration::from_millis(500);
/// Enemies within this box around the recipient are relayed (half-widths, px).
pub const ENTITY_RANGE: [f32; 2] = [800.0, 520.0];

/// The last state relayed from one player to one recipient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Relayed {
    pub at: Instant,
    pub state: PlayerState,
}

/// What the recipient reacts to besides motion.
fn vitals_changed(a: &PlayerState, b: &PlayerState) -> bool {
    a.anim != b.anim
        || a.hp != b.hp
        || a.max_hp != b.max_hp
        || a.status != b.status
        || a.aura != b.aura
        || a.level != b.level
        || a.total_level != b.total_level
        || a.kindle != b.kindle
        || a.facing != b.facing
}

fn far(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() > FAR_X || (a[1] - b[1]).abs() > FAR_Y
}

/// Whether `src`'s new state goes to a recipient at `viewer` (its last known position).
pub fn relay_player(
    src: &PlayerState,
    viewer: Option<[f32; 2]>,
    last: Option<&Relayed>,
    now: Instant,
) -> bool {
    let Some(last) = last else {
        return true;
    };
    if vitals_changed(src, &last.state) {
        return true;
    }
    let since = now.saturating_duration_since(last.at);
    if *src == last.state {
        return since >= IDLE_INTERVAL;
    }
    match viewer {
        Some(v) if far(src.pos, v) && far(last.state.pos, v) => since >= FAR_INTERVAL,
        _ => true,
    }
}

/// The enemies of `states` a recipient at `viewer` gets; `None` = all of them.
pub fn entities_for(states: &[EntityState], viewer: Option<[f32; 2]>) -> Option<Vec<EntityState>> {
    let v = viewer?;
    let near = |e: &EntityState| {
        (e.pos[0] - v[0]).abs() <= ENTITY_RANGE[0] && (e.pos[1] - v[1]).abs() <= ENTITY_RANGE[1]
    };
    if states.iter().all(near) {
        return None;
    }
    Some(states.iter().copied().filter(near).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::{AnimState, EntityId};

    fn st(x: f32) -> PlayerState {
        PlayerState {
            pos: [x, 100.0],
            hp: 50,
            max_hp: 60,
            ..Default::default()
        }
    }

    #[test]
    fn first_state_and_near_movement_always_go() {
        let t0 = Instant::now();
        assert!(relay_player(&st(10.0), Some([0.0, 100.0]), None, t0));
        let last = Relayed {
            at: t0,
            state: st(10.0),
        };
        let t = t0 + Duration::from_millis(50);
        assert!(relay_player(&st(14.0), Some([0.0, 100.0]), Some(&last), t));
        // Unknown viewer position: treated as near.
        assert!(relay_player(&st(14.0), None, Some(&last), t));
    }

    #[test]
    fn idle_players_are_kept_alive_at_two_hertz() {
        let t0 = Instant::now();
        let last = Relayed {
            at: t0,
            state: st(10.0),
        };
        let v = Some([0.0, 100.0]);
        assert!(!relay_player(
            &st(10.0),
            v,
            Some(&last),
            t0 + Duration::from_millis(50)
        ));
        assert!(!relay_player(
            &st(10.0),
            v,
            Some(&last),
            t0 + Duration::from_millis(450)
        ));
        assert!(relay_player(&st(10.0), v, Some(&last), t0 + IDLE_INTERVAL));
    }

    #[test]
    fn far_players_drop_to_five_hertz_but_vitals_go_at_once() {
        let t0 = Instant::now();
        let last = Relayed {
            at: t0,
            state: st(2000.0),
        };
        let v = Some([0.0, 100.0]);
        let t = t0 + Duration::from_millis(50);
        assert!(!relay_player(&st(2004.0), v, Some(&last), t));
        assert!(relay_player(&st(2004.0), v, Some(&last), t0 + FAR_INTERVAL));
        let mut downed = st(2004.0);
        downed.anim = AnimState::Downed;
        assert!(relay_player(&downed, v, Some(&last), t));
        let mut hurt = st(2004.0);
        hurt.hp = 10;
        assert!(relay_player(&hurt, v, Some(&last), t));
        // Coming on screen: full rate again (the last relayed position was far, the new one
        // isn't).
        assert!(relay_player(&st(600.0), v, Some(&last), t));
    }

    #[test]
    fn enemies_are_filtered_by_distance() {
        let e = |id: u32, x: f32| EntityState {
            id: EntityId(id),
            pos: [x, 100.0],
            ..Default::default()
        };
        let all = vec![e(0, 10.0), e(1, 500.0), e(2, 3000.0)];
        assert_eq!(entities_for(&all, None), None);
        assert_eq!(entities_for(&all[..2], Some([0.0, 100.0])), None);
        let near = entities_for(&all, Some([0.0, 100.0])).unwrap();
        assert_eq!(near.iter().map(|e| e.id.0).collect::<Vec<_>>(), vec![0, 1]);
        assert!(entities_for(&all, Some([0.0, 5000.0])).unwrap().is_empty());
    }
}
