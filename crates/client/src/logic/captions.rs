//! Sound captions (Settings -> Access -> Sound captions): the important sound cues as short
//! subtitle lines, engine-free. `nodes::captions` shows them.

use super::audio::ev;

/// Seconds a caption stays.
pub const SECS: f32 = 3.0;
/// Lines shown at once.
pub const MAX_LINES: usize = 3;

/// The caption of a sound event that matters for play, if it has one. Footsteps, swings and
/// menu ticks have none: captions are for cues a deaf or hard-of-hearing player would
/// otherwise miss.
pub fn caption(event: &str) -> Option<&'static str> {
    Some(match event {
        ev::BOSS_ROAR => "[a boss roars]",
        ev::PING_HELP => "[a call for help]",
        ev::PING_DANGER => "[a danger ping]",
        ev::TRIAL_BELL => "[the trial bell rings]",
        ev::TRIAL_TETHER_SNAP => "[a tether snaps]",
        ev::TRIAL_LOCK => "[a lock opens]",
        ev::EVENT_HORN => "[a horn: a world event]",
        ev::EVENT_START => "[the world event begins]",
        ev::EVENT_FAIL => "[the world event is lost]",
        ev::EVENT_FANFARE => "[fanfare: the world event is won]",
        ev::LOW_HEALTH => "[heartbeat: low health]",
        ev::JOINED => "[a player joins]",
        ev::REST => "[a bell and a slow breath: rest]",
        ev::REST_FAR => "[a distant bell: the fallen return]",
        ev::LEFT => "[a player leaves]",
        ev::TRADE_REQUEST => "[a trade request]",
        // Ranged combat: what the weapon tells you (looses and plain hits have none).
        ev::ARBALEST_READY => "[a clunk: the arbalest is ready]",
        ev::QUIVER_EMPTY => "[a dry click: the weapon isn't ready]",
        ev::SHOT_HIT_SHIELD => "[a clank: a shot is turned aside]",
        // (A dark focus clicks like an empty quiver.) Magic: the gold of the glow, and past it.
        ev::GLOW_BRIGHT => "[a rising ring: the focus is bright]",
        ev::GLOW_GUTTER => "[a sputter: the focus goes dark]",
        ev::COMPANION_NOSE => "[a soft chime: something hidden is near]",
        // (The Slackwater: the bell before the water rises.)
        "tide_bell" => "[a harbour bell: the tide turns]",
        // (The Plumbless: the chime before a turning hollow changes.)
        ev::HOLLOW_TURN => "[a music box chime: weight is about to turn]",
        _ if event.ends_with("_roar") => "[a boss roars]",
        _ => return None,
    })
}

/// Where a sound at `dx` world pixels from the view centre comes from, as a caption prefix
/// (the stereo pan a hearing player gets).
pub fn side(dx: f32) -> &'static str {
    if dx < -120.0 {
        "< "
    } else if dx > 120.0 {
        "> "
    } else {
        ""
    }
}

/// A boss's telegraph (the wind-up before a big move): `[The Lantern Colossus: slam]`.
pub fn telegraph(boss: &str, attack: &str) -> String {
    format!("[{boss} winds up: {}]", attack.replace('_', " "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn important_cues_have_captions_and_noise_does_not() {
        for e in [
            ev::BOSS_ROAR,
            ev::PING_HELP,
            ev::TRIAL_BELL,
            "kilnwraith_roar",
            "false_roar",
            "tide_bell",
            ev::HOLLOW_TURN,
            "poise_roar",
            ev::ARBALEST_READY,
            ev::QUIVER_EMPTY,
            ev::SHOT_HIT_SHIELD,
            ev::GLOW_BRIGHT,
            ev::GLOW_GUTTER,
            ev::COMPANION_NOSE,
        ] {
            assert!(caption(e).is_some(), "{e}");
        }
        for e in [
            ev::FOOTSTEP,
            ev::SWING,
            ev::UI_MOVE,
            ev::BOW_LOOSE,
            ev::SHOT_HIT_FLESH,
            ev::QUIVER_REFILL,
            ev::NEEDLE_THROW,
            ev::CAST_HIT,
            ev::WISP_HUM,
            ev::SMOULDER_LIGHT,
            ev::COMPANION_CHIRP_SMALL,
            ev::COMPANION_PET,
        ] {
            assert!(caption(e).is_none(), "{e}");
        }
        assert_eq!(side(-300.0), "< ");
        assert_eq!(side(0.0), "");
        assert_eq!(
            telegraph("The Soughmother", "inhale"),
            "[The Soughmother winds up: inhale]"
        );
    }
}
