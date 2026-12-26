//! The moment a blow holds whoever strikes and whoever is struck.

/// A freeze timer. Freezes never shorten: a new, shorter freeze doesn't cut a longer one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HitStop {
    remaining: f32,
}

impl HitStop {
    pub fn add(&mut self, seconds: f32) {
        self.remaining = self.remaining.max(seconds);
    }

    /// Advances by `dt`; returns true while frozen (the caller skips its simulation step).
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.remaining <= 0.0 {
            return false;
        }
        self.remaining = (self.remaining - dt).max(0.0);
        true
    }

    pub fn active(&self) -> bool {
        self.remaining > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitstop_freezes_then_releases_and_never_shortens() {
        let mut h = HitStop::default();
        assert!(!h.tick(0.016));
        h.add(0.05);
        h.add(0.01);
        let mut frozen = 0;
        while h.tick(1.0 / 60.0) {
            frozen += 1;
        }
        assert_eq!(frozen, 3, "0.05 s = 3 ticks at 60 Hz");
        assert!(!h.active());
    }
}
