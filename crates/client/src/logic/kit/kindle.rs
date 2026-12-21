//! Kindle — the second resource — and Hearthmend, the channelled self-heal that spends it.
//!
//! Kindle fills when your hits land (more for heavy swings, crits, pogos) and drains when you
//! use an ability or Hearthmend. It is local to the player's own client (never replicated);
//! what it buys is (abilities via `AbilityCast`, heals via `PlayerHealed`).

use super::data::{KindleTuning, MendTuning};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kindle {
    pub cur: f32,
    pub max: f32,
}

impl Kindle {
    pub fn new(max: f32) -> Self {
        Self {
            cur: 0.0,
            max: max.max(1.0),
        }
    }

    pub fn set_max(&mut self, max: f32) {
        self.max = max.max(1.0);
        self.cur = self.cur.min(self.max);
    }

    pub fn gain(&mut self, amount: f32) {
        self.cur = (self.cur + amount.max(0.0)).min(self.max);
    }

    pub fn can_pay(&self, cost: f32) -> bool {
        self.cur + 1e-3 >= cost
    }

    /// Spends `cost` if there is enough.
    pub fn spend(&mut self, cost: f32) -> bool {
        if !self.can_pay(cost) {
            return false;
        }
        self.cur = (self.cur - cost).max(0.0);
        true
    }

    pub fn frac(&self) -> f32 {
        (self.cur / self.max).clamp(0.0, 1.0)
    }
}

/// What a landed melee hit is worth.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HitKind {
    pub heavy: bool,
    pub crit: bool,
    pub pogo: bool,
    /// An ability / special effect hit (smaller gain, so abilities don't refill themselves).
    pub ability: bool,
}

/// Kindle gained for one hit, with the relics' `kindle_on_hit_pct` and flat pogo bonus.
pub fn hit_gain(t: &KindleTuning, h: HitKind, bonus_pct: i32, pogo_bonus: f32) -> f32 {
    let base = if h.ability {
        t.per_ability_hit
    } else {
        let mut g = if h.heavy { t.per_heavy } else { t.per_hit };
        if h.crit {
            g += t.per_crit;
        }
        if h.pogo {
            g += t.per_pogo + pogo_bonus;
        }
        g
    };
    base * (100 + bonus_pct.max(-100)) as f32 / 100.0
}

/// Hearthmend: a rooted channel; damage breaks it (the kindle is spent either way).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mend {
    /// Seconds into the channel, while channelling.
    t: Option<f32>,
    total: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MendStart {
    Started,
    NotEnoughKindle,
    AlreadyChannelling,
}

impl Mend {
    /// Starts channelling if there is enough kindle (spends it).
    pub fn start(&mut self, kindle: &mut Kindle, t: &MendTuning) -> MendStart {
        if self.t.is_some() {
            return MendStart::AlreadyChannelling;
        }
        if !kindle.spend(t.cost) {
            return MendStart::NotEnoughKindle;
        }
        self.t = Some(0.0);
        self.total = t.channel.max(0.05);
        MendStart::Started
    }

    /// Advances the channel; true when it completes this tick (heal now).
    pub fn tick(&mut self, dt: f32) -> bool {
        let Some(t) = &mut self.t else {
            return false;
        };
        *t += dt;
        if *t >= self.total {
            self.t = None;
            return true;
        }
        false
    }

    /// Damage (or death, or a zone change) breaks the channel. True if one was running.
    pub fn interrupt(&mut self) -> bool {
        self.t.take().is_some()
    }

    pub fn active(&self) -> bool {
        self.t.is_some()
    }

    /// 0..1 while channelling.
    pub fn progress(&self) -> Option<f32> {
        self.t.map(|t| (t / self.total).clamp(0.0, 1.0))
    }
}

/// HP restored by a completed Hearthmend.
pub fn mend_heal(max_hp: i32, t: &MendTuning, bonus_pct: i32) -> i32 {
    (max_hp * t.heal_pct * (100 + bonus_pct.max(0)) / 10_000).max(1)
}

#[cfg(test)]
mod tests {
    use super::super::data::kit;
    use super::*;

    #[test]
    fn fills_on_hits_and_caps() {
        let t = &kit().kindle;
        let mut k = Kindle::new(t.max);
        assert_eq!(k.cur, 0.0);
        let plain = hit_gain(t, HitKind::default(), 0, 0.0);
        let heavy = hit_gain(
            t,
            HitKind {
                heavy: true,
                crit: true,
                ..Default::default()
            },
            0,
            0.0,
        );
        assert!(heavy > plain);
        let boosted = hit_gain(t, HitKind::default(), 50, 0.0);
        assert!((boosted - plain * 1.5).abs() < 1e-4);
        let pogo = hit_gain(
            t,
            HitKind {
                pogo: true,
                ..Default::default()
            },
            0,
            8.0,
        );
        assert!((pogo - (t.per_hit + t.per_pogo + 8.0)).abs() < 1e-4);
        let ability = hit_gain(
            t,
            HitKind {
                ability: true,
                ..Default::default()
            },
            0,
            0.0,
        );
        assert!(ability < plain);
        for _ in 0..100 {
            k.gain(plain);
        }
        assert_eq!(k.cur, k.max);
        assert!(k.spend(30.0));
        assert!((k.cur - (k.max - 30.0)).abs() < 1e-4);
        assert!(!k.spend(500.0));
        k.set_max(50.0);
        assert_eq!(k.cur, 50.0);
    }

    #[test]
    fn mend_channels_roots_and_can_be_interrupted() {
        let t = &kit().mend;
        let mut k = Kindle::new(100.0);
        let mut m = Mend::default();
        assert_eq!(m.start(&mut k, t), MendStart::NotEnoughKindle);
        k.gain(100.0);
        assert_eq!(m.start(&mut k, t), MendStart::Started);
        assert_eq!(m.start(&mut k, t), MendStart::AlreadyChannelling);
        assert!((k.cur - (100.0 - t.cost)).abs() < 1e-4, "spent on start");
        let mut done = false;
        let mut frames = 0;
        while !done && frames < 600 {
            done = m.tick(1.0 / 60.0);
            frames += 1;
        }
        assert!(done);
        assert!((frames as f32 / 60.0 - t.channel).abs() < 0.05);
        assert!(!m.active());
        // Interrupted: no heal, kindle stays spent.
        k.gain(100.0);
        m.start(&mut k, t);
        m.tick(0.3);
        assert!(m.interrupt());
        assert!(!m.tick(5.0));
        assert!(!m.interrupt());
        assert_eq!(mend_heal(100, t, 0), t.heal_pct);
        assert!(mend_heal(100, t, 40) > mend_heal(100, t, 0));
    }
}
