//! Snapshot interpolation for remote puppets (players and non-authority enemies).
//!
//! Snapshots are stamped with local receive time; the puppet is rendered `delay` seconds in the
//! past so there are usually two samples to blend between. If samples run out we extrapolate a
//! little using the last velocity, then hold.

use std::collections::VecDeque;

use super::math::V2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub t: f64,
    pub pos: V2,
    pub vel: V2,
}

#[derive(Debug, Clone)]
pub struct InterpBuffer {
    samples: VecDeque<Sample>,
    pub delay: f64,
    pub max_extrapolate: f64,
}

impl Default for InterpBuffer {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(16),
            delay: 0.1,
            max_extrapolate: 0.15,
        }
    }
}

impl InterpBuffer {
    pub fn push(&mut self, t: f64, pos: V2, vel: V2) {
        // Ignore out-of-order samples (shouldn't happen over TCP, but be safe).
        if self.samples.back().is_some_and(|s| s.t > t) {
            return;
        }
        self.samples.push_back(Sample { t, pos, vel });
        while self.samples.len() > 32 {
            self.samples.pop_front();
        }
    }

    /// Discards history and snaps to `pos` (teleports, respawns).
    pub fn reset(&mut self, t: f64, pos: V2) {
        self.samples.clear();
        self.push(t, pos, V2::ZERO);
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Position to display at local time `now`.
    pub fn sample(&mut self, now: f64) -> Option<V2> {
        let render_t = now - self.delay;
        // Drop samples that are fully in the past (keep one before render_t).
        while self.samples.len() >= 2 && self.samples[1].t <= render_t {
            self.samples.pop_front();
        }
        let first = *self.samples.front()?;
        if render_t <= first.t {
            return Some(first.pos);
        }
        if let Some(next) = self.samples.get(1) {
            let span = (next.t - first.t).max(1e-6);
            let a = ((render_t - first.t) / span).clamp(0.0, 1.0) as f32;
            return Some(first.pos.lerp(next.pos, a));
        }
        let dt = (render_t - first.t).min(self.max_extrapolate) as f32;
        Some(first.pos + first.vel * dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_between_samples() {
        let mut b = InterpBuffer::default();
        b.push(0.0, V2::new(0.0, 0.0), V2::ZERO);
        b.push(0.1, V2::new(10.0, 0.0), V2::ZERO);
        let p = b.sample(0.15).unwrap(); // render_t = 0.05
        assert!((p.x - 5.0).abs() < 1e-3);
    }

    #[test]
    fn extrapolates_briefly_then_holds() {
        let mut b = InterpBuffer::default();
        b.push(0.0, V2::new(0.0, 0.0), V2::new(100.0, 0.0));
        let p = b.sample(0.15).unwrap(); // 0.05s past the only sample
        assert!((p.x - 5.0).abs() < 1e-3);
        let far = b.sample(10.0).unwrap();
        assert!((far.x - 15.0).abs() < 1e-3, "capped at max_extrapolate");
    }

    #[test]
    fn ignores_out_of_order() {
        let mut b = InterpBuffer::default();
        b.push(1.0, V2::new(1.0, 0.0), V2::ZERO);
        b.push(0.5, V2::new(99.0, 0.0), V2::ZERO);
        assert_eq!(b.sample(0.0).unwrap().x, 1.0);
    }

    #[test]
    fn empty_is_none() {
        assert!(InterpBuffer::default().sample(1.0).is_none());
    }
}
