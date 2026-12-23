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
//!   complete. An enemy that comes into a recipient's range (it walked there, the enemy
//!   moved, or it teleported to a checkpoint) gets its remembered state at once (v14), so
//!   dead / dormant enemies (only in every full snapshot) never show stale on arrival. One that
//!   returns to life goes to everybody once: whether a room is cleared hangs on it (that it
//!   fell is an event of its own, which everybody gets).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use coop_protocol::{EntityId, EntityState, PlayerState};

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

fn near_entity(e: &EntityState, viewer: Option<[f32; 2]>) -> bool {
    viewer.is_none_or(|v| {
        (e.pos[0] - v[0]).abs() <= ENTITY_RANGE[0] && (e.pos[1] - v[1]).abs() <= ENTITY_RANGE[1]
    })
}

/// Those of `states` that were dead in the zone's memory (`stored`) and live again.
pub fn returned(stored: &[EntityState], states: &[EntityState]) -> Vec<EntityState> {
    let dead = |id| stored.iter().any(|e| e.id == id && e.hp <= 0);
    states
        .iter()
        .filter(|e| e.hp > 0 && dead(e.id))
        .copied()
        .collect()
}

/// Those of `states` a recipient at `viewer` doesn't get with the snapshot.
pub fn out_of_range(states: &[EntityState], viewer: Option<[f32; 2]>) -> Vec<EntityState> {
    states
        .iter()
        .filter(|e| !near_entity(e, viewer))
        .copied()
        .collect()
}

/// [`entities_for`] for one recipient (v14): also the remembered state (`stored`, the zone
/// memory after merging `states`) of every enemy that came into the recipient's range since
/// the last snapshot and isn't in `states` (dead / dormant ones between full snapshots).
/// `in_range` is the recipient's set from the last call (updated). `None` = all of `states`.
pub fn entities_for_member(
    states: &[EntityState],
    stored: &[EntityState],
    viewer: Option<[f32; 2]>,
    in_range: &mut HashSet<EntityId>,
) -> Option<Vec<EntityState>> {
    let now_in: HashSet<EntityId> = stored
        .iter()
        .chain(states)
        .filter(|e| near_entity(e, viewer))
        .map(|e| e.id)
        .collect();
    let mut extra: Vec<EntityState> = stored
        .iter()
        .filter(|e| {
            now_in.contains(&e.id)
                && !in_range.contains(&e.id)
                && !states.iter().any(|s| s.id == e.id)
        })
        .copied()
        .collect();
    *in_range = now_in;
    let base = entities_for(states, viewer);
    if extra.is_empty() {
        return base;
    }
    let mut v = base.unwrap_or_else(|| states.to_vec());
    v.append(&mut extra);
    Some(v)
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

    #[test]
    fn enemies_coming_into_range_get_their_remembered_state() {
        let e = |id: u32, x: f32, hp: i32| EntityState {
            id: EntityId(id),
            pos: [x, 100.0],
            hp,
            ..Default::default()
        };
        // Zone memory: 0 alive near, 1 dead far, 2 alive far.
        let stored = vec![e(0, 10.0, 5), e(1, 3000.0, 0), e(2, 3100.0, 7)];
        // A partial snapshot (the living only).
        let live = vec![e(0, 10.0, 5), e(2, 3100.0, 7)];
        let mut seen = HashSet::new();
        let v = Some([0.0, 100.0]);
        let first = entities_for_member(&live, &stored, v, &mut seen).unwrap();
        assert_eq!(first.iter().map(|e| e.id.0).collect::<Vec<_>>(), vec![0]);
        // The recipient teleports next to the dead one: it gets the remembered (dead) state
        // with the next snapshot even though the authority left it out.
        let v = Some([3050.0, 100.0]);
        let next = entities_for_member(&live, &stored, v, &mut seen).unwrap();
        let mut ids: Vec<u32> = next.iter().map(|e| e.id.0).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2]);
        assert!(next.iter().any(|e| e.id.0 == 1 && e.hp == 0));
        // Once in range it isn't repeated (the next full snapshot carries it).
        let again = entities_for_member(&live, &stored, v, &mut seen).unwrap();
        assert_eq!(again.iter().map(|e| e.id.0).collect::<Vec<_>>(), vec![2]);
        // Unknown position: everything, the remembered dead included, once.
        let mut fresh = HashSet::new();
        let all = entities_for_member(&live, &stored, None, &mut fresh).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(entities_for_member(&live, &stored, None, &mut fresh), None);
    }
}
