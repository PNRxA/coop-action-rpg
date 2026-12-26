//! The gathering skill checks (and the crafting "focus" hit), as small deterministic state
//! machines: `tick(dt, input)` until they report `Done(Outcome)` or `Failed`. Each also has a
//! `bot()` policy (the ideal input for the moment) that the smoke tests and the balance sim use.
//!
//! - **Strike** (Delving): a marker sweeps a bar; strike (attack) inside the sweet spot. A
//!   perfect hit counts double; every strike moves the spot and speeds the marker up. Enough
//!   points before the swings run out cracks the vein.
//! - **Cut** (Foraging): the plant pulses open and shut; cut (attack) while it is open, near the
//!   peak for a clean cut. Cutting while it's shut bruises it (three bruises spoil it). Fragile
//!   plants snap shut if you're hit.
//! - **Reel** (Angling), two buttons: hold attack to reel (tension rises), tap jump to give line
//!   (tension drops). The fish pulls in bursts. Reeling with the tension inside the band brings
//!   it in; over the top the line snaps, too slack for too long and it gets away.
//! - **Pry** (Scrounging): pry in the shown direction (movement keys) before the beat runs out;
//!   the wrong way jams it.
//! - **Focus** (crafting): one strike on a sweeping marker; a perfect hit makes a fine batch.

use super::data::{FishDef, GameKind, Tuning};
use crate::logic::loot::Rng;

/// A direction for the pry check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];

    pub fn action(self) -> &'static str {
        match self {
            Dir::Left => "move_left",
            Dir::Right => "move_right",
            Dir::Up => "move_up",
            Dir::Down => "move_down",
        }
    }
}

/// Input for one tick (pressed = this tick only).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameInput {
    pub primary: bool,
    pub primary_held: bool,
    pub secondary: bool,
    pub dir: Option<Dir>,
}

/// How a check went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// 0..=100.
    pub quality: u32,
    pub perfects: u32,
    pub misses: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Done(Outcome),
    Failed(&'static str),
}

/// The last press, for feedback (sound, flash, text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Perfect,
    Good,
    Miss,
}

/// Values the UI draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum View {
    /// Marker and zone on a 0..1 bar; progress `got / need`; swings left.
    Bar {
        marker: f32,
        zone_c: f32,
        zone_w: f32,
        perfect_w: f32,
        got: u32,
        need: u32,
        left: u32,
    },
    /// Ripeness 0..1 and the ripe threshold; cuts done / needed; bruises.
    Pulse {
        ripe: f32,
        threshold: f32,
        got: u32,
        need: u32,
        bruises: u32,
    },
    /// Tension 0..1 with its band, distance left 0..1, a pull going on, slack time 0..1.
    Line {
        tension: f32,
        lo: f32,
        hi: f32,
        dist: f32,
        pulling: bool,
        slack: f32,
    },
    /// The direction to press, time left 0..1, steps done / total.
    Arrows {
        dir: Dir,
        left: f32,
        got: u32,
        need: u32,
    },
}

#[derive(Debug, Clone)]
pub struct Strike {
    t: f32,
    period: f32,
    speedup: f32,
    zone_c: f32,
    zone_w: f32,
    perfect_frac: f32,
    /// Floors: the quickest period, and the shortest good / perfect window (seconds).
    min_period: f32,
    min_good: f32,
    min_perfect: f32,
    got: u32,
    need: u32,
    left: u32,
    perfects: u32,
    goods: u32,
    misses: u32,
    rng: Rng,
    pub last: Option<Hit>,
}

fn tri(x: f32) -> f32 {
    let p = x.rem_euclid(1.0);
    if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 }
}

impl Strike {
    /// `points` needed (a perfect counts double), `zone_w` half-width of the sweet spot.
    pub fn new(points: u32, zone_w: f32, period: f32, tuning: (f32, f32, u8), seed: u32) -> Self {
        let (speedup_pct, perfect_frac, extra) = tuning;
        let mut rng = Rng::new(seed);
        let zone_w = zone_w.clamp(0.04, 0.4);
        let zone_c = zone_w + rng.range_f(0.0, 1.0 - 2.0 * zone_w);
        Self {
            // Start on the far side from the zone, so the first strike needs a look.
            t: 0.0,
            period: period.max(0.3),
            speedup: (speedup_pct / 100.0).clamp(0.0, 0.3),
            zone_c,
            zone_w,
            perfect_frac: perfect_frac.clamp(0.1, 1.0),
            min_period: 0.0,
            min_good: 0.0,
            min_perfect: 0.0,
            got: 0,
            need: points.max(1),
            left: points.max(1) + u32::from(extra),
            perfects: 0,
            goods: 0,
            misses: 0,
            rng,
            last: None,
        }
    }

    /// Fairness floors (data: `min_period_pct`, `min_good_ms`, `min_perfect_ms`): the rhythm
    /// stops quickening at `min_period`, and however quick the marker the sweet spot stays open
    /// `min_good` s per pass, its bright centre `min_perfect` s.
    pub fn with_floors(mut self, min_period: f32, min_good: f32, min_perfect: f32) -> Self {
        self.min_period = min_period.min(self.period);
        self.min_good = min_good.max(0.0);
        self.min_perfect = min_perfect.max(0.0);
        let w = self.widths().0;
        self.zone_c = self.zone_c.clamp(w, 1.0 - w);
        self
    }

    pub fn marker(&self) -> f32 {
        tri(self.t / self.period)
    }

    /// Half-widths (bar units) of the sweet spot and of its perfect centre right now.
    fn widths(&self) -> (f32, f32) {
        // The marker crosses 2 bar lengths per period.
        let speed = 2.0 / self.period;
        let good = self.zone_w.max(self.min_good * speed / 2.0).min(0.45);
        let perfect = (self.zone_w * self.perfect_frac)
            .max(self.min_perfect * speed / 2.0)
            .min(good);
        (good, perfect)
    }

    fn judge(&self) -> Hit {
        let d = (self.marker() - self.zone_c).abs();
        let (good, perfect) = self.widths();
        if d <= perfect {
            Hit::Perfect
        } else if d <= good {
            Hit::Good
        } else {
            Hit::Miss
        }
    }

    fn quality(&self) -> u32 {
        let n = self.perfects + self.goods + self.misses;
        if n == 0 {
            return 0;
        }
        ((self.perfects * 100 + self.goods * 65) / n).min(100)
    }

    pub fn tick(&mut self, dt: f32, input: GameInput) -> Status {
        // A press counts where the marker was drawn (before this tick moves it).
        if !input.primary {
            self.t += dt;
            return Status::Running;
        }
        let hit = self.judge();
        self.t += dt;
        self.last = Some(hit);
        match hit {
            Hit::Perfect => {
                self.got += 2;
                self.perfects += 1;
            }
            Hit::Good => {
                self.got += 1;
                self.goods += 1;
            }
            Hit::Miss => self.misses += 1,
        }
        self.left = self.left.saturating_sub(1);
        // The seam shifts and the rhythm quickens (down to its floor).
        let phase = self.t / self.period;
        self.period = (self.period * (1.0 - self.speedup)).max(self.min_period);
        self.t = phase * self.period;
        let w = self.widths().0;
        self.zone_c = w + self.rng.range_f(0.0, 1.0 - 2.0 * w);
        if self.got >= self.need {
            return Status::Done(Outcome {
                quality: self.quality(),
                perfects: self.perfects,
                misses: self.misses,
            });
        }
        if self.left == 0 {
            return Status::Failed("The vein holds - try again");
        }
        Status::Running
    }

    pub fn bot(&self) -> GameInput {
        let d = (self.marker() - self.zone_c).abs();
        GameInput {
            primary: d <= self.widths().1 * 0.9,
            ..Default::default()
        }
    }

    pub fn view(&self) -> View {
        let (good, perfect) = self.widths();
        View::Bar {
            marker: self.marker(),
            zone_c: self.zone_c,
            zone_w: good,
            perfect_w: perfect,
            got: self.got.min(self.need),
            need: self.need,
            left: self.left,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Cut {
    t: f32,
    period: f32,
    window: f32,
    need: u32,
    got: u32,
    bruises: u32,
    bruise_pct: u32,
    quality_sum: u32,
    perfects: u32,
    pub last: Option<Hit>,
}

impl Cut {
    pub fn new(cuts: u32, window: f32, period: f32, bruise_pct: u32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            // A random point in the cycle, but never already open.
            t: period * rng.range_f(0.05, 0.3),
            period: period.max(0.4),
            window: window.clamp(0.05, 0.6),
            need: cuts.max(1),
            got: 0,
            bruises: 0,
            bruise_pct,
            quality_sum: 0,
            perfects: 0,
            last: None,
        }
    }

    pub fn ripe(&self) -> f32 {
        0.5 - 0.5 * (std::f32::consts::TAU * self.t / self.period).cos()
    }

    fn threshold(&self) -> f32 {
        1.0 - self.window
    }

    /// 1 at the peak, 0 at the edges of the open window, linear in time (ripeness itself is
    /// flat near the peak, so judging by it made every cut in the window near-perfect).
    fn closeness(&self) -> f32 {
        use std::f32::consts::PI;
        let theta =
            (std::f32::consts::TAU * self.t / self.period).rem_euclid(std::f32::consts::TAU);
        // Open while cos(theta) <= 1 - 2 * threshold, i.e. |theta - PI| <= half.
        let half = PI - (1.0 - 2.0 * self.threshold()).clamp(-1.0, 1.0).acos();
        (1.0 - (theta - PI).abs() / half.max(0.01)).clamp(0.0, 1.0)
    }

    pub fn tick(&mut self, dt: f32, input: GameInput) -> Status {
        let r = self.ripe();
        self.t += dt;
        if !input.primary {
            return Status::Running;
        }
        if r >= self.threshold() {
            let closeness = self.closeness();
            let q = 60 + (40.0 * closeness) as u32;
            if q >= 90 {
                self.perfects += 1;
                self.last = Some(Hit::Perfect);
            } else {
                self.last = Some(Hit::Good);
            }
            self.quality_sum += q;
            self.got += 1;
            // The next stem is a little quicker.
            let phase = self.t / self.period;
            self.period *= 0.92;
            self.t = phase * self.period;
            if self.got >= self.need {
                let q = (self.quality_sum / self.need)
                    .saturating_sub(self.bruises * self.bruise_pct)
                    .min(100);
                return Status::Done(Outcome {
                    quality: q,
                    perfects: self.perfects,
                    misses: self.bruises,
                });
            }
        } else {
            self.last = Some(Hit::Miss);
            self.bruises += 1;
            if self.bruises >= 3 {
                return Status::Failed("Bruised - it wilted");
            }
        }
        Status::Running
    }

    /// Hit while cutting: fragile plants snap shut, others lose a stem.
    pub fn hurt(&mut self, fragile: bool) -> Option<&'static str> {
        if fragile {
            return Some("It snapped shut!");
        }
        self.got = self.got.saturating_sub(1);
        None
    }

    pub fn bot(&self) -> GameInput {
        GameInput {
            primary: self.ripe() >= 1.0 - self.window * 0.25,
            ..Default::default()
        }
    }

    pub fn view(&self) -> View {
        View::Pulse {
            ripe: self.ripe(),
            threshold: self.threshold(),
            got: self.got,
            need: self.need,
            bruises: self.bruises,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Reel {
    tension: f32,
    dist: f32,
    lo: f32,
    hi: f32,
    pull: f32,
    pull_left: f32,
    next_pull: f32,
    pull_every: f32,
    pull_secs: f32,
    reel_rate: f32,
    slack_rate: f32,
    give_line: f32,
    slack_limit: f32,
    reel_speed: f32,
    slack_t: f32,
    in_band: f32,
    total: f32,
    rng: Rng,
    pub catch: u16,
}

impl Reel {
    pub fn new(t: &super::data::ReelTuning, fish: &FishDef, window_pct: i32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let half = (fish.band / 2.0) * (100 + window_pct.clamp(0, 100)) as f32 / 100.0;
        let center = 0.55;
        let next = t.pull_every * rng.range_f(0.6, 1.2);
        Self {
            tension: 0.35,
            dist: fish.fight.max(0.3),
            lo: (center - half).max(0.05),
            hi: (center + half).min(0.95),
            pull: fish.pull,
            pull_left: 0.0,
            next_pull: next,
            pull_every: t.pull_every,
            pull_secs: t.pull_secs,
            reel_rate: t.reel_rate,
            slack_rate: t.slack_rate,
            give_line: t.give_line,
            slack_limit: t.slack_limit,
            reel_speed: t.reel_speed,
            slack_t: 0.0,
            in_band: 0.0,
            total: 0.0,
            rng,
            catch: fish.item,
        }
    }

    pub fn pulling(&self) -> bool {
        self.pull_left > 0.0
    }

    pub fn tick(&mut self, dt: f32, input: GameInput) -> Status {
        self.total += dt;
        // The fish's bursts.
        if self.pull_left > 0.0 {
            self.pull_left -= dt;
            self.tension += self.pull * dt;
        } else {
            self.next_pull -= dt;
            if self.next_pull <= 0.0 {
                self.pull_left = self.pull_secs * self.rng.range_f(0.7, 1.3);
                self.next_pull = self.pull_every * self.rng.range_f(0.6, 1.4);
            }
        }
        if input.primary_held {
            self.tension += self.reel_rate * dt;
        } else {
            self.tension -= self.slack_rate * dt;
        }
        if input.secondary {
            self.tension -= self.give_line;
            self.dist += 0.03;
        }
        self.tension = self.tension.max(0.0);
        if self.tension >= 1.0 {
            return Status::Failed("The line snapped!");
        }
        let inside = self.tension >= self.lo && self.tension <= self.hi;
        if inside {
            self.in_band += dt;
            // Reeling brings it in; holding steady (not reeling) still tires it a little.
            let k = if input.primary_held { 1.0 } else { 0.6 };
            self.dist -= self.reel_speed * k * dt;
        }
        if self.tension < self.lo {
            self.slack_t += dt;
            if self.slack_t >= self.slack_limit {
                return Status::Failed("It got away");
            }
        } else {
            self.slack_t = 0.0;
        }
        if self.dist <= 0.0 {
            let q = (100.0 * self.in_band / self.total.max(0.01)).round() as u32;
            return Status::Done(Outcome {
                quality: q.min(100),
                perfects: u32::from(q >= 85),
                misses: 0,
            });
        }
        Status::Running
    }

    pub fn bot(&self) -> GameInput {
        let mid = (self.lo + self.hi) * 0.5;
        // Ease off while it pulls; reel when it's slack; give line just before the top.
        let held = if self.pulling() {
            self.tension < self.lo + 0.04
        } else {
            self.tension < mid + 0.05
        };
        GameInput {
            primary_held: held,
            secondary: self.tension > self.hi - 0.03,
            ..Default::default()
        }
    }

    pub fn view(&self) -> View {
        View::Line {
            tension: self.tension.min(1.0),
            lo: self.lo,
            hi: self.hi,
            dist: self.dist.max(0.0),
            pulling: self.pulling(),
            slack: (self.slack_t / self.slack_limit).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pry {
    seq: Vec<Dir>,
    i: usize,
    step: f32,
    left: f32,
    misses: u32,
    jam_pct: u32,
    quality_sum: u32,
    perfects: u32,
    since: f32,
    pub last: Option<Hit>,
}

impl Pry {
    pub fn new(steps: u32, step_secs: f32, jam_pct: u32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let mut seq = Vec::new();
        let mut prev = None;
        for _ in 0..steps.max(1) {
            // Never the same direction twice in a row.
            let mut d = Dir::ALL[rng.below(4) as usize];
            if Some(d) == prev {
                d = Dir::ALL[(Dir::ALL.iter().position(|x| *x == d).unwrap_or(0) + 1) % 4];
            }
            prev = Some(d);
            seq.push(d);
        }
        let step = step_secs.max(0.35);
        Self {
            seq,
            i: 0,
            step,
            left: step,
            misses: 0,
            jam_pct,
            quality_sum: 0,
            perfects: 0,
            since: 0.0,
            last: None,
        }
    }

    pub fn current(&self) -> Option<Dir> {
        self.seq.get(self.i).copied()
    }

    fn advance(&mut self) -> Status {
        self.i += 1;
        self.left = self.step;
        self.since = 0.0;
        if self.i >= self.seq.len() {
            let n = self.seq.len() as u32;
            let q = (self.quality_sum / n.max(1)).saturating_sub(self.misses * self.jam_pct);
            return Status::Done(Outcome {
                quality: q.min(100),
                perfects: self.perfects,
                misses: self.misses,
            });
        }
        Status::Running
    }

    pub fn tick(&mut self, dt: f32, input: GameInput) -> Status {
        let Some(want) = self.current() else {
            return Status::Failed("Nothing to pry");
        };
        self.left -= dt;
        self.since += dt;
        if let Some(d) = input.dir {
            if d == want {
                let q = 55 + (45.0 * (self.left / self.step).clamp(0.0, 1.0)) as u32;
                if q >= 85 {
                    self.perfects += 1;
                    self.last = Some(Hit::Perfect);
                } else {
                    self.last = Some(Hit::Good);
                }
                self.quality_sum += q;
                return self.advance();
            }
            self.last = Some(Hit::Miss);
            self.misses += 1;
            // A jam costs time.
            self.left -= self.step * 0.3;
        }
        if self.left <= 0.0 {
            self.last = Some(Hit::Miss);
            self.misses += 1;
            if self.misses * 2 > self.seq.len() as u32 + 1 {
                return Status::Failed("Jammed - it won't budge");
            }
            return self.advance();
        }
        if self.misses * 2 > self.seq.len() as u32 + 1 {
            return Status::Failed("Jammed - it won't budge");
        }
        Status::Running
    }

    pub fn bot(&self) -> GameInput {
        GameInput {
            dir: (self.since >= 0.12).then_some(self.current()).flatten(),
            ..Default::default()
        }
    }

    pub fn view(&self) -> View {
        View::Arrows {
            dir: self.current().unwrap_or(Dir::Up),
            left: (self.left / self.step).clamp(0.0, 1.0),
            got: self.i as u32,
            need: self.seq.len() as u32,
        }
    }
}

/// One running gathering check.
#[derive(Debug, Clone)]
pub enum MiniGame {
    Strike(Strike),
    Cut(Cut),
    Reel(Reel),
    Pry(Pry),
}

impl MiniGame {
    /// The check for a node of `kind` / `tier`; `window_pct` widens windows (skill trees);
    /// `fish` is the catch on the line (pools).
    pub fn new(
        t: &Tuning,
        kind: GameKind,
        tier: u8,
        window_pct: i32,
        fish: Option<&FishDef>,
        seed: u32,
    ) -> Self {
        let tier_f = f32::from(tier.max(1) - 1);
        let wide = (100 + window_pct.clamp(0, 100)) as f32 / 100.0;
        let kind = if kind == GameKind::Reel && fish.is_none() {
            GameKind::Strike
        } else {
            kind
        };
        match kind {
            GameKind::Strike => {
                let s = &t.strike;
                let period = s.period * (1.0 - 0.04 * tier_f);
                MiniGame::Strike(
                    Strike::new(
                        2 + u32::from(tier.max(1)),
                        (s.zone + s.zone_per_tier * tier_f) * wide,
                        period,
                        (s.speedup_pct, s.perfect_frac, s.swings_extra),
                        seed,
                    )
                    .with_floors(
                        period * s.min_period_pct / 100.0,
                        s.min_good_ms / 1000.0 * wide,
                        s.min_perfect_ms / 1000.0 * wide,
                    ),
                )
            }
            GameKind::Cut => {
                let c = &t.cut;
                MiniGame::Cut(Cut::new(
                    2 + u32::from(tier.max(1) - 1) / 2,
                    (c.window + c.window_per_tier * tier_f) * wide,
                    c.period * (1.0 - 0.05 * tier_f),
                    c.bruise_pct,
                    seed,
                ))
            }
            GameKind::Reel => MiniGame::Reel(Reel::new(
                &t.reel,
                fish.expect("guarded above"),
                window_pct,
                seed,
            )),
            GameKind::Pry => {
                let p = &t.pry;
                MiniGame::Pry(Pry::new(
                    3 + u32::from(tier.max(1)),
                    (p.step_secs + p.step_per_tier * tier_f) * wide,
                    p.jam_pct,
                    seed,
                ))
            }
        }
    }

    pub fn tick(&mut self, dt: f32, input: GameInput) -> Status {
        match self {
            MiniGame::Strike(g) => g.tick(dt, input),
            MiniGame::Cut(g) => g.tick(dt, input),
            MiniGame::Reel(g) => g.tick(dt, input),
            MiniGame::Pry(g) => g.tick(dt, input),
        }
    }

    pub fn bot(&self) -> GameInput {
        match self {
            MiniGame::Strike(g) => g.bot(),
            MiniGame::Cut(g) => g.bot(),
            MiniGame::Reel(g) => g.bot(),
            MiniGame::Pry(g) => g.bot(),
        }
    }

    pub fn view(&self) -> View {
        match self {
            MiniGame::Strike(g) => g.view(),
            MiniGame::Cut(g) => g.view(),
            MiniGame::Reel(g) => g.view(),
            MiniGame::Pry(g) => g.view(),
        }
    }

    /// Feedback of the last press (taken: reported once).
    pub fn take_hit(&mut self) -> Option<Hit> {
        match self {
            MiniGame::Strike(g) => g.last.take(),
            MiniGame::Cut(g) => g.last.take(),
            MiniGame::Pry(g) => g.last.take(),
            MiniGame::Reel(_) => None,
        }
    }

    /// The player was hit while gathering. `Some(reason)` ends the check.
    pub fn hurt(&mut self, fragile: bool) -> Option<&'static str> {
        match self {
            MiniGame::Cut(g) => g.hurt(fragile),
            MiniGame::Reel(_) => Some("You dropped the line"),
            MiniGame::Strike(_) | MiniGame::Pry(_) if fragile => Some("Knocked away"),
            // Progress is kept: you can go straight back in.
            MiniGame::Strike(_) | MiniGame::Pry(_) => Some("Knocked away - your progress waits"),
        }
    }

    /// Prompt lines: (input action, what it does).
    pub fn prompts(&self) -> Vec<(&'static str, &'static str)> {
        match self {
            MiniGame::Strike(_) => vec![("attack", "strike in the bright mark")],
            MiniGame::Cut(_) => vec![("attack", "cut when it opens")],
            MiniGame::Reel(_) => vec![("attack", "hold: reel"), ("jump", "give line")],
            MiniGame::Pry(g) => vec![(g.current().unwrap_or(Dir::Up).action(), "pry this way")],
        }
    }
}

/// The crafting focus hit: one strike on a sweeping marker.
#[derive(Debug, Clone)]
pub struct Focus {
    t: f32,
    period: f32,
    zone_c: f32,
    zone_w: f32,
    perfect_frac: f32,
}

impl Focus {
    pub fn new(t: &super::data::FocusTuning, window_pct: i32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let zone_w = (t.zone * (100 + window_pct.clamp(0, 100)) as f32 / 100.0).clamp(0.05, 0.4);
        Self {
            t: 0.0,
            period: t.period.max(0.3),
            zone_c: zone_w + rng.range_f(0.0, 1.0 - 2.0 * zone_w),
            zone_w,
            perfect_frac: t.perfect_frac,
        }
    }

    pub fn marker(&self) -> f32 {
        tri(self.t / self.period)
    }

    /// Advances; a press returns the result.
    pub fn tick(&mut self, dt: f32, press: bool) -> Option<Hit> {
        let d = (self.marker() - self.zone_c).abs();
        self.t += dt;
        if !press {
            return None;
        }
        Some(if d <= self.zone_w * self.perfect_frac {
            Hit::Perfect
        } else if d <= self.zone_w {
            Hit::Good
        } else {
            Hit::Miss
        })
    }

    pub fn bot(&self) -> bool {
        (self.marker() - self.zone_c).abs() <= self.zone_w * self.perfect_frac * 0.9
    }

    pub fn view(&self) -> View {
        View::Bar {
            marker: self.marker(),
            zone_c: self.zone_c,
            zone_w: self.zone_w,
            perfect_w: self.zone_w * self.perfect_frac,
            got: 0,
            need: 1,
            left: 1,
        }
    }
}

/// Runs a check to the end with the bot (or a sloppy player who presses every `every` seconds
/// with `primary_held` always on, when `sloppy`). Returns the status and the seconds it took.
pub fn simulate(game: &mut MiniGame, sloppy: Option<f32>) -> (Status, f32) {
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let mut next = 0.0;
    let mut k = 0usize;
    while t < 60.0 {
        let input = match sloppy {
            None => game.bot(),
            Some(every) => {
                let press = t >= next;
                if press {
                    next += every;
                    k += 1;
                }
                GameInput {
                    primary: press,
                    primary_held: true,
                    secondary: false,
                    dir: press.then(|| Dir::ALL[k % 4]),
                }
            }
        };
        let st = game.tick(dt, input);
        t += dt;
        if st != Status::Running {
            return (st, t);
        }
    }
    (Status::Failed("timeout"), t)
}

/// A human-like player for fairness tests: aims at the middle of each window but presses up
/// to `err` seconds early or late (a fixed pseudo-random spread), reacts to new pry arrows
/// after `reaction` s, and reels on what it saw `reaction` s ago.
#[cfg(test)]
pub fn simulate_human(game: &mut MiniGame, err: f32, reaction: f32, seed: u32) -> (Status, f32) {
    let dt = 1.0 / 60.0;
    let mut rng = Rng::new(seed);
    let mut t = 0.0;
    let mut press_at: Option<f32> = None;
    let mut reel_seen: std::collections::VecDeque<GameInput> = std::collections::VecDeque::new();
    let mut last_tap = -1.0;
    let mut pry_seen: Option<(u32, f32)> = None;
    // Time from now to the next middle of the window, by looking ahead on a copy.
    let next_centre = |g: &MiniGame| -> Option<f32> {
        let mut c = g.clone();
        let dist = |g: &MiniGame| match g {
            MiniGame::Strike(s) => (s.marker() - s.zone_c).abs(),
            MiniGame::Cut(c) => 1.0 - c.ripe(),
            _ => 0.0,
        };
        let mut prev = dist(&c);
        let mut falling = false;
        let mut k = 0.0;
        while k < 4.0 {
            c.tick(dt, GameInput::default());
            k += dt;
            let d = dist(&c);
            if d < prev {
                falling = true;
            } else if falling && d > prev {
                return Some(k - dt);
            }
            prev = d;
        }
        None
    };
    while t < 60.0 {
        let mut input = GameInput::default();
        match game {
            MiniGame::Strike(_) | MiniGame::Cut(_) => {
                if press_at.is_none() {
                    let e = rng.range_f(-err, err);
                    press_at = next_centre(game).map(|c| t + (c + e).max(0.0));
                }
                if press_at.is_some_and(|p| t >= p) {
                    input.primary = true;
                    press_at = None;
                }
            }
            MiniGame::Pry(p) => {
                let i = p.i as u32;
                let (seen_i, at) = *pry_seen.get_or_insert((i, t));
                if seen_i != i {
                    pry_seen = Some((i, t));
                } else if t - at >= reaction + rng.range_f(0.0, err) {
                    input.dir = p.current();
                    pry_seen = Some((u32::MAX, t));
                }
            }
            MiniGame::Reel(r) => {
                // Acts on what it saw `reaction` s ago; taps at most every 0.15 s.
                reel_seen.push_back(r.bot());
                if reel_seen.len() as f32 * dt > reaction {
                    let seen = reel_seen.pop_front().unwrap_or_default();
                    input.primary_held = seen.primary_held;
                    if seen.secondary && t - last_tap >= 0.15 {
                        input.secondary = true;
                        last_tap = t;
                    }
                }
            }
        }
        let st = game.tick(dt, input);
        t += dt;
        if st != Status::Running {
            return (st, t);
        }
    }
    (Status::Failed("timeout"), t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::prof::data::{MAX_TIER, prof};

    fn game(kind: GameKind, tier: u8, seed: u32) -> MiniGame {
        let p = prof();
        let fish = match kind {
            // (The hardest fish of each tier's pools.)
            GameKind::Reel => p.fish(match tier {
                1..=6 => 1020 + u16::from(tier),
                7 => 1028,
                8 => 1030,
                9 => 1042,
                _ => 1044,
            }),
            _ => None,
        };
        MiniGame::new(&p.tuning, kind, tier, 0, fish, seed)
    }

    #[test]
    fn the_bot_wins_every_check_with_high_quality() {
        for kind in [
            GameKind::Strike,
            GameKind::Cut,
            GameKind::Reel,
            GameKind::Pry,
        ] {
            for tier in 1..=MAX_TIER {
                for seed in 1..20 {
                    let mut g = game(kind, tier, seed);
                    let (st, secs) = simulate(&mut g, None);
                    match st {
                        Status::Done(o) => {
                            assert!(o.quality >= 70, "{kind:?} t{tier} s{seed}: {o:?}");
                            assert!(secs < 16.0, "{kind:?} t{tier}: {secs:.1} s");
                        }
                        other => panic!("{kind:?} tier {tier} seed {seed}: {other:?}"),
                    }
                }
            }
        }
    }

    /// The timing option slows a check's clock (`assist::check_dt`): the ideal player earns the
    /// same, a shaky one wins at least as often.
    #[test]
    fn a_slower_clock_is_easier_and_pays_the_same() {
        use crate::logic::assist::check_dt;
        let play = |g: &mut MiniGame, timing: f32| {
            // (One cut each time the plant opens. The bot alone would press at every tick: sixty
            // cuts a second, and the longer an opening the more of them, so at the top tiers the
            // slower clock took it less time.)
            let mut cut = false;
            for n in 0..20_000 {
                let mut input = g.bot();
                if let MiniGame::Cut(c) = &*g {
                    cut &= c.ripe() >= c.threshold();
                    input.primary &= !cut;
                    cut |= input.primary;
                }
                let st = g.tick(check_dt(1.0 / 60.0, timing), input);
                if st != Status::Running {
                    return (st, n);
                }
            }
            (Status::Failed("timeout"), 20_000)
        };
        for kind in [
            GameKind::Strike,
            GameKind::Cut,
            GameKind::Reel,
            GameKind::Pry,
        ] {
            for tier in 1..=MAX_TIER {
                let quality = |timing| {
                    let (mut q, mut ticks) = (0, 0);
                    for seed in 1..20 {
                        let (st, n) = play(&mut game(kind, tier, seed), timing);
                        let Status::Done(o) = st else {
                            panic!("{kind:?} {tier} x{timing}: {st:?}");
                        };
                        q += o.quality as i32;
                        ticks += n;
                    }
                    (q / 19, ticks)
                };
                let (usual, slow) = (quality(1.0), quality(2.0));
                assert!(
                    (usual.0 - slow.0).abs() <= 8 && slow.1 > usual.1 * 3 / 2,
                    "{kind:?} {tier}: (quality, ticks) {usual:?} {slow:?}"
                );
            }
            // (`simulate_human` runs at the usual clock: at half of it the same hands are half as
            // far off.)
            for tier in 1..=MAX_TIER {
                let won = |k: f32| {
                    (1..60)
                        .filter(|seed| {
                            let mut g = game(kind, tier, *seed);
                            let (st, _) = simulate_human(&mut g, 0.22 / k, 0.5 / k, *seed);
                            matches!(st, Status::Done(_))
                        })
                        .count()
                };
                let (usual, slow) = (won(1.0), won(2.0));
                assert!(slow >= usual, "{kind:?} {tier}: won {usual}, slower {slow}");
            }
        }
    }

    #[test]
    fn mashing_does_worse_than_timing() {
        let mut worse = 0;
        let mut total = 0;
        for kind in [
            GameKind::Strike,
            GameKind::Cut,
            GameKind::Pry,
            GameKind::Reel,
        ] {
            for seed in 1..30 {
                let mut a = game(kind, 3, seed);
                let mut b = game(kind, 3, seed);
                let q = |s: Status| match s {
                    Status::Done(o) => o.quality,
                    _ => 0,
                };
                let good = q(simulate(&mut a, None).0);
                let bad = q(simulate(&mut b, Some(0.23)).0);
                total += 1;
                if bad < good {
                    worse += 1;
                }
            }
        }
        assert!(worse * 10 >= total * 9, "{worse}/{total}");
    }

    #[test]
    fn strike_scoring_is_exact() {
        // A zone in the middle; the marker starts at 0 and climbs 1/0.5 s.
        let mut s = Strike::new(3, 0.2, 1.0, (0.0, 0.5, 2), 7);
        s.zone_c = 0.5;
        // Press at marker 0.5: perfect (+2).
        assert_eq!(s.tick(0.25, GameInput::default()), Status::Running);
        let st = s.tick(
            0.0,
            GameInput {
                primary: true,
                ..Default::default()
            },
        );
        assert_eq!(st, Status::Running);
        assert_eq!((s.got, s.perfects), (2, 1));
        // A miss far from the zone.
        s.zone_c = 0.9;
        s.t = 0.0;
        s.tick(
            0.0,
            GameInput {
                primary: true,
                ..Default::default()
            },
        );
        assert_eq!(s.misses, 1);
        // A good hit finishes it (3 points), quality (100 + 65 + 0) / 3.
        s.zone_c = 0.25;
        s.t = 0.2 * s.period; // marker 0.4: inside, not perfect
        let st = s.tick(
            0.0,
            GameInput {
                primary: true,
                ..Default::default()
            },
        );
        assert_eq!(
            st,
            Status::Done(Outcome {
                quality: 55,
                perfects: 1,
                misses: 1
            })
        );
    }

    /// Fairness: a steady player (within 40 ms of the window's middle, 0.3 s reactions) lands
    /// nearly every check at every tier with no tree bonus; a sloppy one (+-150 ms) clearly
    /// does worse at high tiers (skill matters).
    #[test]
    fn checks_are_fair_and_skill_expressive() {
        let rate = |kind: GameKind, tier: u8, err: f32| {
            let mut won = 0;
            let mut q = 0;
            for seed in 1..=40 {
                let mut g = game(kind, tier, seed);
                // Reeling is continuous: it acts on what it saw 0.2 s ago.
                let react = if kind == GameKind::Reel { 0.2 } else { 0.3 };
                if let (Status::Done(o), _) = simulate_human(&mut g, err, react, seed * 7) {
                    won += 1;
                    q += o.quality;
                }
            }
            (won, q / won.max(1))
        };
        for kind in [
            GameKind::Strike,
            GameKind::Cut,
            GameKind::Pry,
            GameKind::Reel,
        ] {
            for tier in 1..=MAX_TIER {
                let (steady, sq) = rate(kind, tier, 0.04);
                let (sloppy, lq) = rate(kind, tier, 0.15);
                println!(
                    "{kind:?} tier {tier}: steady {steady}/40 q{sq}, sloppy {sloppy}/40 q{lq}"
                );
                assert!(
                    steady >= 36,
                    "{kind:?} t{tier}: steady player won {steady}/40"
                );
                if tier >= 4 && matches!(kind, GameKind::Strike | GameKind::Cut) {
                    assert!(
                        sloppy * 100 + lq < steady * 100 + sq,
                        "{kind:?} t{tier}: timing doesn't matter"
                    );
                }
            }
        }
    }

    #[test]
    fn reel_snaps_and_escapes() {
        let p = prof();
        let fish = p.fish(1026).unwrap();
        // Always reeling: the tension runs over the top.
        let mut g = Reel::new(&p.tuning.reel, fish, 0, 3);
        let mut st = Status::Running;
        for _ in 0..600 {
            st = g.tick(
                1.0 / 60.0,
                GameInput {
                    primary_held: true,
                    ..Default::default()
                },
            );
            if st != Status::Running {
                break;
            }
        }
        assert_eq!(st, Status::Failed("The line snapped!"));
        // Never reeling: it gets away.
        let mut g = Reel::new(&p.tuning.reel, fish, 0, 3);
        let mut st = Status::Running;
        for _ in 0..600 {
            st = g.tick(1.0 / 60.0, GameInput::default());
            if st != Status::Running {
                break;
            }
        }
        assert_eq!(st, Status::Failed("It got away"));
    }

    #[test]
    fn hurt_rules() {
        let mut g = game(GameKind::Cut, 4, 1);
        assert!(g.hurt(true).is_some(), "fragile plants snap shut");
        assert!(g.hurt(false).is_none(), "others lose a stem");
        let mut g = game(GameKind::Reel, 1, 1);
        assert!(g.hurt(false).is_some());
    }

    #[test]
    fn wider_windows_help() {
        let p = prof();
        let narrow = MiniGame::new(&p.tuning, GameKind::Strike, 6, 0, None, 5);
        let wide = MiniGame::new(&p.tuning, GameKind::Strike, 6, 40, None, 5);
        let w = |g: &MiniGame| match g.view() {
            View::Bar { zone_w, .. } => zone_w,
            _ => 0.0,
        };
        assert!(w(&wide) > w(&narrow) * 1.3);
    }

    #[test]
    fn focus_hit() {
        let p = prof();
        let mut f = Focus::new(&p.tuning.focus, 0, 9);
        let mut res = None;
        for _ in 0..600 {
            let press = f.bot();
            if let Some(h) = f.tick(1.0 / 60.0, press) {
                res = Some(h);
                break;
            }
        }
        assert_eq!(res, Some(Hit::Perfect));
        let mut f = Focus::new(&p.tuning.focus, 0, 9);
        f.zone_c = 0.9;
        assert_eq!(f.tick(0.0, true), Some(Hit::Miss));
    }
}
