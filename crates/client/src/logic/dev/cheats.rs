//! The cheats in effect. They belong to the running game, never to a save.

use super::netsim::Conditions;

#[derive(Debug, Clone, PartialEq)]
pub struct Cheats {
    /// No damage.
    pub god: bool,
    /// Kindle and potions never run out.
    pub infinite: bool,
    /// Every hit kills.
    pub one_hit: bool,
    /// Abilities and tonics are always ready.
    pub no_cooldown: bool,
    /// Fly through walls.
    pub noclip: bool,
    /// Move speed multiplier.
    pub speed: f32,
    /// Enemies stand still (on the client that simulates them).
    pub freeze_ai: bool,
    /// Game speed (1 = normal). Only while alone in the zone.
    pub time: f32,
    /// The game stands still (`pause`, `step`).
    pub paused: bool,
    /// Simulated network conditions (`netsim`; kept from one session to the next).
    pub net: Conditions,
}

impl Default for Cheats {
    fn default() -> Self {
        Self {
            god: false,
            infinite: false,
            one_hit: false,
            no_cooldown: false,
            noclip: false,
            speed: 1.0,
            freeze_ai: false,
            time: 1.0,
            paused: false,
            net: Conditions::default(),
        }
    }
}

impl Cheats {
    /// Nothing takes HP from the player (flying through walls would hit everything).
    pub fn untouchable(&self) -> bool {
        self.god || self.noclip
    }

    /// The HUD's DEV marker: what is on (`None`: nothing).
    pub fn marker(&self) -> Option<String> {
        let mut v: Vec<String> = [
            (self.god, "god"),
            (self.infinite, "infinite"),
            (self.one_hit, "one-hit"),
            (self.no_cooldown, "no cooldown"),
            (self.noclip, "noclip"),
            (self.freeze_ai, "AI frozen"),
            // (Mock-up branch: not said, so that paused pictures are clean.)
            (false && self.paused, "paused"),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, n)| n.to_owned())
        .collect();
        if self.speed != 1.0 {
            v.push(format!("move x{}", self.speed));
        }
        if self.time != 1.0 {
            v.push(format!("time x{}", self.time));
        }
        if !self.net.off() {
            v.push(format!("net {}", self.net.describe()));
        }
        (!v.is_empty()).then(|| format!("DEV {}", v.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_names_what_is_on() {
        assert_eq!(Cheats::default().marker(), None);
        let c = Cheats {
            god: true,
            time: 0.5,
            net: Conditions::new(80, 0, 2),
            ..Default::default()
        };
        assert_eq!(
            c.marker().as_deref(),
            Some("DEV god, time x0.5, net 80 ms, 2 % loss")
        );
    }
}
