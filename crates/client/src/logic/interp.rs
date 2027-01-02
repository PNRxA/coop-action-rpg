//! Snapshot interpolation for remote puppets (other players, and the zone's foes).
//!
//! Snapshots are stamped with local receive time; the puppet is rendered `delay` seconds in the
//! past so there are usually two samples to blend between. If samples run out we extrapolate a
//! little using the last velocity, then hold.
//!
//! **Adaptive delay** (remote players, v14): the relay sends far players at 5 Hz and near ones
//! at 20 Hz (interest management), so a fixed 0.1 s delay ran dry between far samples and the
//! puppet stuttered (extrapolate, hold, snap). With `adaptive` set, the delay follows the
//! observed gap between *moving* samples (the longest of the last few, +10 % + 30 ms;
//! 0.1..0.4 s) and changes smoothly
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
/// Players send their state at 20 Hz (`nodes/game.rs` `STATE_RATE`), a little under.
pub const MIN_SAMPLE_GAP: f64 = 0.045;

#[derive(Debug, Clone)]
pub struct InterpBuffer {
    samples: VecDeque<Sample>,
    pub delay: f64,
    pub max_extrapolate: f64,
    /// Follow the sample rate (see the module docs).
    pub adaptive: bool,
    /// Of samples that arrive together only the last one counts.
    last_counts: bool,
    /// Smoothed gap between moving samples (s).
    gap: f64,
    /// The last few gaps between moving samples (s).
    gaps: VecDeque<f64>,
    last_push: Option<(f64, V2)>,
    last_sample_t: Option<f64>,
    /// Where a foe is shown.
    shown: Option<V2>,
}

impl Default for InterpBuffer {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(16),
            delay: MIN_DELAY,
            max_extrapolate: 0.15,
            adaptive: false,
            last_counts: false,
            gap: 0.05,
            gaps: VecDeque::with_capacity(12),
            last_push: None,
            last_sample_t: None,
            shown: None,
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

    /// For foes: as late as ever (but for a hit-stop), and what arrives late or all at once doesn't make them hop.
    pub fn steady() -> Self {
        Self {
            last_counts: true,
            ..Self::default()
        }
    }

    /// Whether nothing that moves gets to `pos` from where it was last told to be: it was set down there.
    /// (However long that took to arrive: a late snapshot makes no leap of a run.) `by_itself`: how far it can
    /// have come by itself, in px and px/s (`EnemyBrain::reached`).
    pub fn leaps(&self, now: f64, pos: V2, by_itself: (f32, f32)) -> bool {
        /// Between two snapshots (s).
        const USUAL: f64 = 1.0 / 15.0;
        /// No snapshot is later than that (s): whoever was silent for longer may have come far, but nobody
        /// has to see the way.
        const LATEST: f64 = 0.35;
        /// Silent for so long, it was out of range, or the connection was gone (s).
        const AWAY: f64 = 1.0;
        self.samples.back().is_some_and(|s| {
            let secs = match now - s.t {
                away if away > AWAY => USUAL,
                secs => secs.clamp(USUAL, LATEST),
            };
            (pos - s.pos).length() > by_itself.0 + by_itself.1 * secs as f32
        })
    }

    /// The delay the adaptive buffer is heading for.
    pub fn target_delay(&self) -> f64 {
        // The longest recent gap, not the average: one late sample is what makes a puppet run
        // dry and then jump (far players come at 5 Hz with extra samples on animation changes,
        // so the average says little about the gaps).
        let worst = self.gaps.iter().copied().fold(0.0, f64::max);
        (worst * 1.1 + 0.03).clamp(MIN_DELAY, MAX_DELAY)
    }

    pub fn push(&mut self, t: f64, pos: V2, vel: V2) {
        // Ignore out-of-order samples (shouldn't happen over TCP, but be safe).
        if self.samples.back().is_some_and(|s| s.t > t) {
            return;
        }
        if self.last_counts
            && let Some(s) = self.samples.back_mut()
            && t < s.t + MIN_SAMPLE_GAP
        {
            (s.pos, s.vel) = (pos, vel);
            return;
        }
        // Samples are stamped on receipt: two that arrive close together (a hitch, a burst)
        // would make a short segment the puppet crosses too fast. A player sends at most
        // 20 states a second, so consecutive ones are at least that far apart at the source:
        // space them like that (the delay absorbs it).
        let mut t = t;
        if self.adaptive
            && let Some(b) = self.samples.back()
            && t < b.t + MIN_SAMPLE_GAP
        {
            t = b.t + MIN_SAMPLE_GAP;
        }
        if let Some((pt, pp)) = self.last_push
            && (pp - pos).length() > 0.01
            && t > pt
        {
            // Only gaps between moving samples: an idle player's 2 Hz keep-alives say nothing
            // about how fast samples come while it moves.
            let g = (t - pt).clamp(0.0, 1.0);
            self.gap += (g - self.gap) * 0.25;
            if g < 0.6 {
                // (Longer: they stopped, or a hitch; not the rate.)
                self.gaps.push_back(g);
                while self.gaps.len() > 10 {
                    self.gaps.pop_front();
                }
            }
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
        self.shown = None;
        self.push(t, pos, V2::ZERO);
    }

    /// The puppet's clock stands still for `dt` (hit-stop): it carries on from the same
    /// moment afterwards, later by `dt` (the delay of a player's or a foe's eases back).
    pub fn pause(&mut self, dt: f64) {
        self.delay += dt;
        if let Some(l) = &mut self.last_sample_t {
            *l += dt;
        }
    }

    /// The buffered samples (debugging).
    pub fn debug_samples(&self) -> String {
        self.samples
            .iter()
            .map(|s| format!("{:.3}:({:.0},{:.0})", s.t, s.pos.x, s.pos.y))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Receive time of the newest sample.
    pub fn newest_t(&self) -> f64 {
        self.samples.back().map_or(0.0, |s| s.t)
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Position to display at local time `now`.
    pub fn sample(&mut self, now: f64) -> Option<V2> {
        let secs = self.last_sample_t.map_or(0.0, |l| (now - l).max(0.0)) as f32;
        let to = self.place(now)?;
        if !self.last_counts {
            return Some(to);
        }
        // (It went on another way than was guessed while nothing came: there it goes, fast, and doesn't hop.)
        const CATCHES_UP: f32 = 1200.0;
        let from = self.shown.unwrap_or(to);
        let (way, most) = (to - from, CATCHES_UP * secs);
        let far = way.length();
        let at = if far > most {
            from + way * (most / far)
        } else {
            to
        };
        self.shown = Some(at);
        Some(at)
    }

    fn place(&mut self, now: f64) -> Option<V2> {
        if self.adaptive || self.last_counts {
            let dt = self
                .last_sample_t
                .map_or(0.0, |l| (now - l).clamp(0.0, 0.25));
            let step = SLEW * dt;
            let target = if self.adaptive {
                self.target_delay()
            } else {
                MIN_DELAY
            };
            self.delay += (target - self.delay).clamp(-step, step);
            // (A paused puppet may have pushed it up; never further behind than this.)
            self.delay = self.delay.min(MAX_DELAY + 0.3);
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
    use coop_protocol::EntityState;

    /// What `EnemyBrain::reached` says of one that may have run.
    const RUNS: (f32, f32) = (0.0, 720.0);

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

    /// A foe that charges at 300 px/s; every now and then its snapshots come late, all at once or only the
    /// last of them.
    #[test]
    fn a_foe_doesnt_hop_after_a_silence() {
        for only_last in [false, true] {
            let mut b = InterpBuffer::steady();
            let x = |t: f64| V2::new(300.0 * t as f32, 0.0);
            let (mut was, mut worst) = (None, 0.0_f32);
            for frame in 0..600 {
                let now = f64::from(frame) / 60.0;
                // (15 a second, and 0.25 s of silence in each second.)
                let silent = |f: i32| f % 60 < 15;
                let mut due: Vec<i32> = Vec::new();
                if !silent(frame) {
                    let first = (0..=frame).rev().take_while(|f| *f == frame || silent(*f));
                    due = first.filter(|f| f % 4 == 0).collect();
                    due.reverse();
                }
                if only_last {
                    due.drain(..due.len().saturating_sub(1));
                }
                for f in due {
                    let at = x(f64::from(f) / 60.0);
                    assert!(!b.leaps(now, at, RUNS), "{now}");
                    b.push(now, at, V2::new(300.0, 0.0));
                }
                let Some(p) = b.sample(now) else { continue };
                if let Some(q) = was.replace(p) {
                    worst = worst.max((p - q).length());
                }
            }
            assert!(worst < 25.0, "{worst} px in a frame");
            // Set down somewhere else.
            assert!(b.leaps(10.0, x(10.0) + V2::new(200.0, 0.0), RUNS));
        }
    }

    /// Every tick of a fight with one of `key`, as the zone tells of it: somebody runs to and fro before it.
    /// (East of the pit: a step shields Jory's stall, and who comes up against it has nowhere to go.)
    fn fights(key: &str, secs: u32) -> Vec<EntityState> {
        use coop_protocol::{GameEvent, Hit, PlayerId, PlayerState, Visitor};
        use coop_sim::zone_sim::{Clock, From, Hooks, Setup, ZoneSim};
        let hooks = Hooks {
            elite_seed: Some(0),
            no_rares: true,
            ..Default::default()
        };
        let setup = Setup {
            zone: "rootwound",
            dusk: 0,
            seed: 7,
            from: From::Fresh,
            clock: Clock::default(),
            hooks: &hooks,
            first: Visitor::default(),
        };
        let mut z = ZoneSim::new(&coop_sim::content::Content::built_in(), setup).unwrap();
        let me = PlayerId(1);
        z.enters(me, Visitor::default());
        let mut st = PlayerState {
            hp: 100,
            max_hp: 100,
            pos: [900.0, 368.0],
            ..Default::default()
        };
        z.state(me, &st);
        let line = format!("spawn {key} 1 normal here 960 368");
        z.hears(me, &GameEvent::Dev { line });
        let mut told: Vec<EntityState> = Vec::new();
        for n in 1..=secs * 60 {
            let t = f64::from(n) / 60.0;
            st.pos[0] = 900.0 + 90.0 * (t * 0.9).sin() as f32;
            z.state(me, &st);
            // (Struck now and then: some sleep until they are.)
            if n % 150 == 1
                && let Some(e) = told.last()
            {
                let hit = Hit {
                    seq: n,
                    entity: e.id,
                    damage: 1,
                    crit: false,
                    knockback: [if n % 300 == 1 { 280.0 } else { -280.0 }, -260.0],
                    hold_ms: 0,
                    shooter: None,
                    status: None,
                    limn: None,
                    strikes: false,
                };
                z.hears(me, &GameEvent::Hit(hit));
            }
            let clock = Clock {
                cycle: t,
                unix: t as u64,
            };
            z.tick(1.0 / 60.0, clock);
            z.take_out();
            let foe = z.states(true).into_iter().rfind(|e| e.id.0 >= 5000);
            told.extend(foe);
        }
        told
    }

    /// Of a fight, for every two snapshots so many ticks apart: how far it is from one to the other, whether it
    /// was set down somewhere else in between, and whether we take it for that.
    fn leaps_in(told: &[EntityState], apart: usize) -> Vec<(f32, bool, bool, EntityState)> {
        use crate::logic::enemy_ai::{EnemyBrain, enemy_def};
        let at = |e: &EntityState| V2::from_arr(e.pos);
        let mut brain = EnemyBrain::new(enemy_def(told[0].kind), at(&told[0]), 1);
        let mut out = Vec::new();
        for w in told.windows(apart + 1).filter(|w| w[0].hp > 0) {
            let (was, is) = (&w[0], &w[apart]);
            // (Nothing moves 13 px in a tick.)
            let set_down = w
                .windows(2)
                .any(|w| (at(&w[1]) - at(&w[0])).length() > 13.0);
            let mut b = InterpBuffer::steady();
            b.push(5.0, at(was), V2::from_arr(was.vel));
            brain.restore(&is.ai);
            let now = 5.0 + apart as f64 / 60.0;
            let leaps = b.leaps(now, at(is), brain.reached(at(is)));
            out.push(((at(is) - at(was)).length(), set_down, leaps, *is));
        }
        out
    }

    /// Those that change places in a fight are there at once, also when the snapshot that says so comes late or
    /// was kept back for their warning's sake.
    #[test]
    fn one_that_changes_places_never_slides_there() {
        for key in ["sevenfold", "snuffer", "saltwidow", "lacuna", "assayer"] {
            let told = fights(key, 90);
            for apart in [4, 6, 8, 12, 16] {
                let all = leaps_in(&told, apart);
                let set_down = all.iter().filter(|l| l.1 && l.0 > 32.0);
                let n = set_down.clone().count();
                assert!(n >= apart, "{key}: {n}");
                for (far, _, leaps, e) in set_down {
                    assert!(leaps, "{key} slid {far} px in {apart} ticks: {e:?}");
                }
            }
        }
    }

    /// Whatever a foe does by itself, no two snapshots of it look like a leap, late or not.
    #[test]
    fn no_foe_that_runs_leaps_or_dives_hops() {
        for d in &crate::logic::enemy_ai::catalog().kinds {
            let told = fights(&d.key, 25);
            assert!(!told.is_empty(), "{}", d.key);
            for apart in [1, 4, 8, 12, 16, 20] {
                for (far, set_down, leaps, e) in leaps_in(&told, apart) {
                    let wrong = leaps && !set_down;
                    assert!(!wrong, "{} hopped {far} px in {apart} ticks: {e:?}", d.key);
                }
            }
        }
    }

    /// One nobody told us of for a while (it was out of range) is where it is, and doesn't sweep there.
    #[test]
    fn a_foe_that_comes_into_range_again_doesnt_sweep_across_the_screen() {
        for (secs, far) in [(0.6, 300.0), (2.0, 60.0), (2.0, 600.0), (60.0, 600.0)] {
            let mut b = InterpBuffer::steady();
            b.push(1.0, V2::ZERO, V2::ZERO);
            assert!(b.leaps(1.0 + secs, V2::new(far, 0.0), RUNS), "{secs} {far}");
        }
    }

    /// One that is put back at home is there, however late we hear of it.
    #[test]
    fn a_foe_that_is_put_back_doesnt_slide_home() {
        use crate::logic::enemy_ai::{EnemyBrain, enemy_def};
        let home = V2::new(400.0, 300.0);
        let brain = EnemyBrain::new(enemy_def(4), home, 1);
        for (secs, far) in [(0.067, 64.0), (0.25, 100.0), (0.35, 110.0)] {
            let mut b = InterpBuffer::steady();
            b.push(1.0, home + V2::new(far, 0.0), V2::ZERO);
            assert!(b.leaps(1.0 + secs, home, brain.reached(home)), "{secs}");
        }
    }

    /// It was thrown up as its snapshots stopped, and lies on the floor when the next one comes.
    #[test]
    fn a_wrong_guess_is_put_right_without_a_hop() {
        let mut b = InterpBuffer::steady();
        b.push(0.0, V2::ZERO, V2::new(0.0, -400.0));
        let (mut was, mut worst) = (V2::ZERO, 0.0_f32);
        for frame in 0..60 {
            let now = f64::from(frame) / 60.0;
            if frame == 15 {
                b.push(now, V2::ZERO, V2::ZERO);
            }
            let p = b.sample(now).unwrap();
            worst = worst.max((p - was).length());
            was = p;
        }
        assert!(worst < 21.0, "{worst} px in a frame");
        assert_eq!(was, V2::ZERO);
        b.reset(1.0, V2::new(500.0, 0.0));
        assert_eq!(b.sample(1.0), Some(V2::new(500.0, 0.0)), "set down there");
    }

    #[test]
    fn a_foe_goes_on_from_where_a_hit_stop_held_it() {
        let mut b = InterpBuffer::steady();
        let (mut was, mut worst, mut last) = (0.0, 0.0_f32, 0.0);
        for frame in 0..240 {
            let now = f64::from(frame) / 60.0;
            let x = 300.0 * now as f32;
            if frame % 4 == 0 {
                b.push(now, V2::new(x, 0.0), V2::new(300.0, 0.0));
            }
            if (60..72).contains(&frame) {
                b.pause(1.0 / 60.0);
                continue;
            }
            let p = b.sample(now).unwrap().x;
            worst = worst.max(p - was);
            (was, last) = (p, x - p);
        }
        assert!(worst < 10.0, "{worst} px in a frame");
        assert!((last - 30.0).abs() < 1.0, "in time again: {last}");
    }

    #[test]
    fn samples_arriving_together_are_spaced_out() {
        let mut b = InterpBuffer::adaptive();
        // 20 Hz, then a hitch delivers three at once.
        let mut t = 0.0;
        for i in 0..20 {
            b.push(t, V2::new(i as f32 * 6.0, 0.0), V2::new(120.0, 0.0));
            t += 0.05;
        }
        for i in 20..23 {
            b.push(t + 0.1, V2::new(i as f32 * 6.0, 0.0), V2::new(120.0, 0.0));
        }
        // Rendered at 60 fps through the burst: no step much faster than the real 2 px/frame.
        let mut prev = b.sample(0.95).unwrap();
        let mut now = 0.95;
        let mut worst: f32 = 0.0;
        while now < 1.6 {
            now += 1.0 / 60.0;
            let p = b.sample(now).unwrap();
            worst = worst.max((p - prev).length());
            prev = p;
        }
        assert!(worst < 5.0, "burst stepped {worst} px in a frame");
    }
}
