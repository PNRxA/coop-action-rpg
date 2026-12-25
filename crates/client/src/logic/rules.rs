//! What the zone we are in makes of its foes ([`Rules`]): the game is in one zone at a time, and every foe
//! it builds goes by them.

use std::sync::RwLock;

pub use coop_sim::enemy_ai::Rules;

use super::dusk;
use super::sounding::Scaling;

static CURRENT: RwLock<Rules> = RwLock::new(Rules::USUAL);

fn change(f: impl FnOnce(&mut Rules)) {
    f(&mut CURRENT.write().unwrap_or_else(|e| e.into_inner()));
}

pub fn current() -> Rules {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Foes built from now on are of `zone`, in the world as dark as it is now. `scaling`: a run's numbers.
pub fn enter(zone: &str, scaling: Option<&Scaling>) {
    change(|r| *r = Rules::of_zone(zone, dusk::now(), scaling, r.respawn_hook));
}

/// Test hook (`--respawn=<secs>`): every regular foe comes back by itself.
pub fn set_respawn_hook(secs: Option<f32>) {
    change(|r| r.respawn_hook = secs.map(|s| s.max(0.1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (One for the whole process: put back at the end.)
    #[test]
    fn the_hook_outlasts_the_zones() {
        set_respawn_hook(Some(2.0));
        let s = Scaling {
            hp_mul: 1.5,
            ..Scaling::NONE
        };
        enter("sounding-x", Some(&s));
        assert_eq!((current().hp, current().respawn_hook), (1.5, Some(2.0)));
        enter("hub", None);
        assert_eq!((current().hp, current().respawn_hook), (1.0, Some(2.0)));
        set_respawn_hook(None);
        assert_eq!(current(), Rules::USUAL);
    }
}
