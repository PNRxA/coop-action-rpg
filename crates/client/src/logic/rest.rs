//! Resting and the fallen: regular enemies stay dead until someone in the world rests
//! (`GameEvent::WorldRested`), then come back where no player in the zone can see it happen.
//!
//! The zone's authority decides (like everything about enemies): each tick, an enemy a rest
//! called back ([`EnemyBrain::rest_pending`]) returns once its home is outside every player's
//! view. The pending mark rides in the enemy snapshot (`EnemyAi::RESTED`), so it survives an
//! authority hand-over; a zone that empties brings its pending enemies back for whoever enters
//! next.
//!
//! [`EnemyBrain::rest_pending`]: super::enemy_ai::EnemyBrain::rest_pending

use super::feel::{VIEW, clamp_view, zone_view_limits};
use super::math::{Rect, V2};
use super::tuning::CameraTuning;

/// Kept clear around each player's screen: covers a large enemy's body, camera smoothing and
/// how far a remote player runs before their next position arrives.
pub const VIEW_MARGIN: f32 = 96.0;

/// Everything a player standing at `feet` may have on screen in a zone of `zone` pixels,
/// whichever way they face, plus [`VIEW_MARGIN`].
pub fn view_rect(feet: V2, zone: V2, cam: &CameraTuning) -> Rect {
    let limits = zone_view_limits(zone.x, zone.y);
    let c = V2::new(feet.x, feet.y + cam.offset_y);
    let slack = V2::new(cam.look_ahead, cam.dead_zone_up.max(cam.dead_zone_down));
    let lo = clamp_view(c - slack, limits);
    let hi = clamp_view(c + slack, limits);
    Rect::new(
        lo.x - VIEW.x / 2.0 - VIEW_MARGIN,
        lo.y - VIEW.y / 2.0 - VIEW_MARGIN,
        hi.x - lo.x + VIEW.x + 2.0 * VIEW_MARGIN,
        hi.y - lo.y + VIEW.y + 2.0 * VIEW_MARGIN,
    )
}

/// Whether nobody can see `home`. `players`: the feet of everyone in the zone, standing or
/// not; `None` for someone whose position isn't known yet (they might see anything).
pub fn out_of_sight(
    home: V2,
    players: impl IntoIterator<Item = Option<V2>>,
    zone: V2,
    cam: &CameraTuning,
) -> bool {
    players
        .into_iter()
        .all(|p| p.is_some_and(|feet| !view_rect(feet, zone, cam).contains(home)))
}

#[cfg(test)]
mod tests {
    use super::super::feel::CameraFollow;
    use super::*;

    #[test]
    fn dives_and_trials_are_run_zones() {
        for p in [super::super::trials::PREFIX, super::super::sounding::PREFIX] {
            assert!(coop_protocol::is_run_zone(&format!("{p}x")), "{p}");
        }
        assert!(!coop_protocol::is_run_zone("rootwound"));
    }

    const ZONE: V2 = V2::new(4000.0, 720.0);

    fn cam() -> CameraTuning {
        CameraTuning::default()
    }

    #[test]
    fn hidden_only_when_off_every_screen() {
        let home = V2::new(2000.0, 600.0);
        let near = Some(V2::new(1800.0, 600.0));
        let far = Some(V2::new(200.0, 600.0));
        let c = cam();
        assert!(out_of_sight(home, [far], ZONE, &c));
        assert!(!out_of_sight(home, [near], ZONE, &c));
        assert!(!out_of_sight(home, [far, near], ZONE, &c), "one is enough");
        assert!(!out_of_sight(home, [far, None], ZONE, &c), "unknown place");
        assert!(out_of_sight(home, [], ZONE, &c), "an empty zone");
        // Just past the edge of the screen is still too close; past the margin is not.
        let edge = VIEW.x / 2.0 + c.look_ahead;
        let at = |d: f32| Some(V2::new(2000.0 - d, 600.0));
        assert!(!out_of_sight(
            home,
            [at(edge + VIEW_MARGIN - 1.0)],
            ZONE,
            &c
        ));
        assert!(out_of_sight(home, [at(edge + VIEW_MARGIN + 1.0)], ZONE, &c));
    }

    #[test]
    fn at_a_zone_edge_the_whole_screen_counts() {
        // Standing at the left wall the camera stops: the screen shows 0..640.
        let c = cam();
        let me = [Some(V2::new(20.0, 600.0))];
        assert!(!out_of_sight(V2::new(630.0, 600.0), me, ZONE, &c));
        assert!(out_of_sight(V2::new(760.0, 600.0), me, ZONE, &c));
        // A zone no larger than the screen is always in view.
        let small = V2::new(600.0, 300.0);
        assert!(!out_of_sight(
            V2::new(590.0, 290.0),
            [Some(V2::new(10.0, 290.0))],
            small,
            &c
        ));
    }

    #[test]
    fn covers_the_real_camera_wherever_it_looks() {
        let c = cam();
        let limits = zone_view_limits(ZONE.x, ZONE.y);
        let mut f = CameraFollow::new(V2::new(300.0, 600.0), &c);
        let mut feet = V2::new(300.0, 600.0);
        for i in 0..2400 {
            // Runs back and forth, jumping.
            let dir = if (i / 600) % 2 == 0 { 1.0 } else { -1.0 };
            let vel = V2::new(170.0 * dir, 0.0);
            feet.x += vel.x / 60.0;
            feet.y = 600.0 - 60.0 * ((i % 60) as f32 / 60.0 * std::f32::consts::PI).sin();
            let pos = f.update(1.0 / 60.0, feet, vel, dir as i8, i % 60 == 0, &c);
            let mid = clamp_view(pos, limits);
            let r = view_rect(feet, ZONE, &c);
            for (sx, sy) in [(-1.0, -1.0), (1.0, 1.0)] {
                let corner = mid + V2::new(sx * (VIEW.x / 2.0 - 1.0), sy * (VIEW.y / 2.0 - 1.0));
                assert!(r.contains(corner), "step {i}: {corner:?} outside {r:?}");
            }
        }
    }
}
