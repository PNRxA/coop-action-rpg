//! Snapshot interpolation for remote puppets (players and non-authority enemies).
//!
//! Snapshots are stamped with local receive time; the puppet is rendered `delay` seconds in the
//! past so there are usually two samples to blend between. If samples run out we extrapolate a
//! little using the last velocity, then hold.
//!
//! **Adaptive delay** (remote players, v14): the relay sends far players at 5 Hz and near ones
//! at 20 Hz (interest management), so a fixed 0.1 s delay ran dry between far samples and the
//! puppet stuttered (extrapolate, hold, snap). With `adaptive` set, the delay follows the
//! observed gap between *moving* samples (1.25 gaps + 50 ms, 0.1..0.4 s) and changes smoothly
//! (the render clock runs at 0.6x..1.4x while it adapts), never jumping.

use std::collections::VecDeque;

use super::math::V2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub t: f64,
    pub pos: V2,
    pub vel: V2,
}

/// Adaptive delay bounds and how fast it may change (seconds of delay per second).
pub const MIN_DELAY: f64 = 0.1;
pub const MAX_DELAY: f64 = 0.4;
const SLEW: f64 = 0.4;

#[derive(Debug, Clone)]
pub struct InterpBuffer {
    samples: VecDeque<Sample>,
    pub delay: f64,
    pub max_extrapolate: f64,
    /// Follow the sample rate (see the module docs).
    pub adaptive: bool,
    /// Smoothed gap between moving samples (s).
    gap: f64,
    last_push: Option<(f64, V2)>,
    last_sample_t: Option<f64>,
}

impl Default for InterpBuffer {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(16),
            delay: MIN_DELAY,
            max_extrapolate: 0.15,
            adaptive: false,
            gap: 0.05,
            last_push: None,
            last_sample_t: None,
        }
    }
}

impl InterpBuffer {
    /// Buffer that adapts its delay to the sample rate (remote players).
    pub fn adaptive() -> Self {
        Self {
            adaptive: true,
            ..Self::default()
        }
    }

    /// The delay the adaptive buffer is heading for.
    pub fn target_delay(&self) -> f64 {
        (self.gap * 1.25 + 0.05).clamp(MIN_DELAY, MAX_DELAY)
    }

    pub fn push(&mut self, t: f64, pos: V2, vel: V2) {
        // Ignore out-of-order samples (shouldn't happen over TCP, but be safe).
        if self.samples.back().is_some_and(|s| s.t > t) {
            return;
        }
        if let Some((pt, pp)) = self.last_push
            && (pp - pos).length() > 0.01
        {
            // Only gaps between moving samples: an idle player's 2 Hz keep-alives say nothing
            // about how fast samples come while it moves.
            let g = (t - pt).clamp(0.0, 1.0);
            self.gap += (g - self.gap) * 0.25;
        }
        self.last_push = Some((t, pos));
        self.samples.push_back(Sample { t, pos, vel });
        while self.samples.len() > 32 {
            self.samples.pop_front();
        }
    }

    /// Discards history and snaps to `pos` (teleports, respawns).
    pub fn reset(&mut self, t: f64, pos: V2) {
        self.samples.clear();
        self.last_push = None;
        self.push(t, pos, V2::ZERO);
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Position to display at local time `now`.
    pub fn sample(&mut self, now: f64) -> Option<V2> {
        if self.adaptive {
            let dt = self.last_sample_t.map_or(0.0, |l| (now - l).clamp(0.0, 0.25));
            let step = SLEW * dt;
            self.delay += (self.target_delay() - self.delay).clamp(-step, step);
        }
        self.last_sample_t = Some(now);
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

    /// A player running back and forth (150 px/s, turning every 1.3 s) and hopping
    /// (a 0.5 s parabola every 2 s): position and velocity at time `t`.
    fn runner(t: f64) -> (V2, V2) {
        let period = 2.6;
        let ph = t % period;
        let (x, vx) = if ph < period / 2.0 {
            (150.0 * ph, 150.0)
        } else {
            (150.0 * (period - ph), -150.0)
        };
        let hp = t % 2.0;
        let (y, vy) = if hp < 0.5 {
            (-400.0 * hp * (0.5 - hp), -400.0 * (0.5 - 2.0 * hp))
        } else {
            (0.0, 0.0)
        };
        (V2::new(x as f32, y as f32), V2::new(vx as f32, vy as f32))
    }

    /// Plays `runner` whose samples arrive every `every` s (late by up to `jitter`, stamped on
    /// receipt like the game does), rendered at 60 fps; returns the largest per-frame step and
    /// how many frames stepped more than twice the fastest real motion (visible jumps).
    fn run(b: &mut InterpBuffer, every: f64, jitter: f64, secs: f64) -> (f32, u32) {
        let frame = 1.0 / 60.0;
        let mut t = 0.0;
        let mut next = 0.0;
        let mut k = 0u32;
        let mut prev: Option<V2> = None;
        let (mut max_step, mut jumps) = (0.0f32, 0u32);
        // Fastest real motion per frame: |(150, 100)| / 60.
        let limit = 2.0 * 180.0 / 60.0;
        while t < secs {
            while next <= t {
                let late = jitter * f64::from((k * 7919) % 11) / 10.0;
                let (p, v) = runner(next);
                b.push(next + late, p, v);
                k += 1;
                next += every;
            }
            if let Some(p) = b.sample(t) {
                if let Some(q) = prev
                    && t > 1.5
                {
                    let step = (p - q).length();
                    max_step = max_step.max(step);
                    if step > limit {
                        jumps += 1;
                    }
                }
                prev = Some(p);
            }
            t += frame;
        }
        (max_step, jumps)
    }

    #[test]
    fn far_players_at_five_hertz_move_smoothly() {
        let mut fixed = InterpBuffer::default();
        let (step_f, jumps_f) = run(&mut fixed, 0.2, 0.03, 20.0);
        let mut ad = InterpBuffer::adaptive();
        let (step_a, jumps_a) = run(&mut ad, 0.2, 0.03, 20.0);
        println!(
            "5 Hz + 30 ms jitter, runner: fixed 0.1 s delay: max step {step_f:.1} px, {jumps_f} \
             jumps; adaptive ({:.2} s): max step {step_a:.1} px, {jumps_a} jumps",
            ad.delay
        );
        // The fixed buffer runs dry between samples: it extrapolates past a turn, holds, then
        // snaps back.
        assert!(jumps_f > 5, "fixed: {step_f} {jumps_f}");
        assert_eq!(jumps_a, 0, "adaptive max step {step_a}");
        // At 20 Hz it stays at the short delay and is smooth too.
        let mut near = InterpBuffer::adaptive();
        let (step_n, jumps_n) = run(&mut near, 0.05, 0.01, 10.0);
        assert_eq!(jumps_n, 0, "20 Hz max step {step_n}");
        assert!((near.delay - MIN_DELAY).abs() < 0.02, "{}", near.delay);
    }

    #[test]
    fn idle_keep_alives_do_not_stretch_the_delay() {
        let mut b = InterpBuffer::adaptive();
        for i in 0..20 {
            b.push(f64::from(i) * 0.5, V2::new(10.0, 0.0), V2::ZERO);
            b.sample(f64::from(i) * 0.5);
        }
        assert!((b.target_delay() - MIN_DELAY).abs() < 0.03);
    }

    #[test]
    fn the_delay_changes_gradually() {
        let mut b = InterpBuffer::adaptive();
        // Fast samples, then the rate drops: the delay grows at most SLEW per second.
        let mut t = 0.0;
        let mut x = 0.0;
        let mut last = b.delay;
        while t < 3.0 {
            let every = if t < 1.0 { 0.05 } else { 0.2 };
            b.push(t, V2::new(x, 0.0), V2::ZERO);
            for k in 0..((every * 60.0) as i32) {
                b.sample(t + f64::from(k) / 60.0);
                assert!((b.delay - last).abs() <= SLEW / 60.0 + 1e-9);
                last = b.delay;
            }
            t += every;
            x += 10.0;
        }
        assert!(b.delay > 0.25);
    }
}
