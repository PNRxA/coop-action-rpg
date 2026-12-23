//! Where skill XP comes from: the per-session [`Trainer`] turns what the player does (running,
//! jumping, hits, heals, discoveries...) into XP per skill, with per-second caps on movement
//! and hit XP (no XP for running into walls: only real displacement counts), and splits kill
//! XP between the skills that were used in the fight ([`split_kill`]), with diminishing returns
//! against enemies far below a skill's level ([`dim_pct`]). Rates live in `skills.json`.

use std::collections::BTreeMap;

use super::data::{SkillCatalog, skills};

/// Skill ids the glue code refers to (they must exist in skills.json; checked in tests).
pub mod ids {
    pub const STRIDE: &str = "stride";
    pub const VAULTING: &str = "vaulting";
    pub const BARKHIDE: &str = "barkhide";
    pub const EMBERLORE: &str = "emberlore";
    pub const TENDING: &str = "tending";
    pub const ANVILWORK: &str = "anvilwork";
    pub const GLEANING: &str = "gleaning";
    pub const HAGGLING: &str = "haggling";
    pub const WAYFARING: &str = "wayfaring";
    pub const KINSHIP: &str = "kinship";
    pub const ALL: [&str; 10] = [
        STRIDE, VAULTING, BARKHIDE, EMBERLORE, TENDING, ANVILWORK, GLEANING, HAGGLING, WAYFARING,
        KINSHIP,
    ];
}

/// Percent of XP a skill at `skill_level` still gets from an enemy of `enemy_level`.
pub fn dim_pct(c: &SkillCatalog, skill_level: u16, enemy_level: u16) -> u32 {
    let k = &c.kill;
    let diff = u32::from(skill_level).saturating_sub(u32::from(enemy_level));
    if diff <= k.dim_grace {
        100
    } else {
        100u32
            .saturating_sub((diff - k.dim_grace) * k.dim_step_pct)
            .max(k.dim_min_pct)
    }
}

/// A flat XP source (`base` XP) scaled for a skill at `level` (`xp.level_scale_pct`).
pub fn scaled(c: &SkillCatalog, base: f32, level: u16) -> f32 {
    base * (100 + c.xp.level_scale_pct * u32::from(level.max(1) - 1)) as f32 / 100.0
}

/// Token bucket: at most `rate` XP per second on average (bursts up to two seconds' worth).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateCap {
    rate: f32,
    tokens: f32,
}

impl RateCap {
    pub fn new(rate: f32) -> Self {
        Self {
            rate: rate.max(0.0),
            tokens: rate.max(0.0) * 2.0,
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.tokens = (self.tokens + self.rate * dt).min(self.rate * 2.0);
    }

    /// Takes up to `xp`; returns what the cap allowed.
    pub fn take(&mut self, xp: f32) -> f32 {
        let g = xp.max(0.0).min(self.tokens);
        self.tokens -= g;
        g
    }
}

/// What one player knows about a kill (their own view of the fight).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KillInput {
    /// The kill's XP (zone level, elite already applied).
    pub xp: u32,
    pub enemy_level: u16,
    /// Damage this player dealt to the enemy, per skill (weapon skill ids, `emberlore`).
    pub dealt: BTreeMap<String, f32>,
    /// Combat skills this player used recently (for kills they didn't touch).
    pub recent: Vec<String>,
    /// Hurt within the toughness window.
    pub hurt: bool,
    /// Another player also hit it (or landed the kill) while we did.
    pub assisted: bool,
    pub ally_near: bool,
    /// `SharedXpPct` from Kinship.
    pub shared_bonus_pct: i32,
}

/// Splits a kill's XP into skill XP (see `skills.json` `kill`). `level_of` gives a skill's
/// current level (diminishing returns against weak enemies).
pub fn split_kill(
    c: &SkillCatalog,
    k: &KillInput,
    level_of: impl Fn(&str) -> u16,
) -> Vec<(String, u32)> {
    let kc = &c.kill;
    let xp = k.xp as f32 * kc.xp_mul_pct as f32 / 100.0;
    let mut out: BTreeMap<String, f32> = BTreeMap::new();
    let total: f32 = k.dealt.values().filter(|d| **d > 0.0).sum();
    if total > 0.0 {
        let pool = xp * kc.weapon_pct as f32 / 100.0;
        let ability = k.dealt.get(ids::EMBERLORE).copied().unwrap_or(0.0).max(0.0);
        let ability_share = (ability / total).min(kc.kindle_share_max_pct as f32 / 100.0);
        let weapon_total = total - ability;
        if ability > 0.0 {
            *out.entry(ids::EMBERLORE.to_owned()).or_default() += pool * ability_share;
        }
        let weapon_pool = pool * (1.0 - ability_share);
        if weapon_total > 0.0 {
            for (s, d) in k.dealt.iter().filter(|(s, _)| *s != ids::EMBERLORE) {
                *out.entry(s.clone()).or_default() += weapon_pool * d.max(0.0) / weapon_total;
            }
        } else {
            // Only abilities touched it: the rest goes to Emberlore too.
            *out.entry(ids::EMBERLORE.to_owned()).or_default() += weapon_pool;
        }
        if k.assisted {
            *out.entry(ids::KINSHIP.to_owned()).or_default() += xp * kc.assist_pct as f32 / 100.0;
        }
    } else if !k.recent.is_empty() {
        let pool =
            xp * kc.shared_pct as f32 / 100.0 * (100 + k.shared_bonus_pct.max(0)) as f32 / 100.0;
        let each = pool / k.recent.len() as f32;
        for s in &k.recent {
            *out.entry(s.clone()).or_default() += each;
        }
    }
    if k.hurt && (total > 0.0 || !k.recent.is_empty()) {
        *out.entry(ids::BARKHIDE.to_owned()).or_default() += xp * kc.toughness_pct as f32 / 100.0;
    }
    if k.ally_near {
        *out.entry(ids::KINSHIP.to_owned()).or_default() += xp * kc.near_ally_pct as f32 / 100.0;
    }
    out.into_iter()
        .filter(|(s, _)| c.skill(s).is_some())
        .map(|(s, v)| {
            let d = dim_pct(c, level_of(&s), k.enemy_level);
            let n = (v * d as f32 / 100.0).round() as u32;
            (s, n)
        })
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// Damage this player dealt to one enemy, per skill.
#[derive(Debug, Clone, Default)]
struct Fight {
    dealt: BTreeMap<String, f32>,
    others: bool,
    t: f32,
}

/// Per-session XP bookkeeping: fractional XP per skill, caps, recent use, fights.
#[derive(Debug, Clone)]
pub struct Trainer {
    pending: BTreeMap<String, f32>,
    run: RateCap,
    acro: RateCap,
    hits: RateCap,
    glean: RateCap,
    /// Last time each combat skill was used.
    recent: BTreeMap<String, f32>,
    fights: BTreeMap<u32, Fight>,
    time: f32,
    last_hurt: f32,
    /// Running time on the ground (for sprint).
    pub run_secs: f32,
}

impl Default for Trainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Trainer {
    pub fn new() -> Self {
        let x = &skills().xp;
        Self {
            pending: BTreeMap::new(),
            run: RateCap::new(x.run_cap_per_sec),
            acro: RateCap::new(x.acro_cap_per_sec),
            hits: RateCap::new(x.weapon_hit_cap_per_sec),
            glean: RateCap::new(x.gleaning_cap_per_sec),
            recent: BTreeMap::new(),
            fights: BTreeMap::new(),
            time: 0.0,
            last_hurt: -1000.0,
            run_secs: 0.0,
        }
    }

    fn add(&mut self, skill: &str, xp: f32) {
        if xp > 0.0 {
            *self.pending.entry(skill.to_owned()).or_default() += xp;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        for c in [
            &mut self.run,
            &mut self.acro,
            &mut self.hits,
            &mut self.glean,
        ] {
            c.tick(dt);
        }
        let t = self.time;
        self.fights.retain(|_, f| t - f.t < 60.0);
    }

    /// Ground distance actually travelled this tick (pixels).
    pub fn ran(&mut self, px: f32) {
        let x = &skills().xp;
        let xp = self.run.take(px.max(0.0) / x.run_px_per_xp.max(1.0));
        self.add(ids::STRIDE, xp);
    }

    /// Acrobatics XP (jumps, dashes, air time...): capped per second.
    pub fn acrobatics(&mut self, xp: f32) {
        let xp = self.acro.take(xp);
        self.add(ids::VAULTING, xp);
    }

    /// Our swing (or special) hit enemy `entity`.
    pub fn weapon_hit(
        &mut self,
        skill: &str,
        entity: u32,
        damage: i32,
        enemy_level: u16,
        skill_level: u16,
    ) {
        let c = skills();
        let base = c.xp.weapon_hit_base + c.xp.weapon_hit_per_level * f32::from(enemy_level);
        let xp = base * dim_pct(c, skill_level, enemy_level) as f32 / 100.0;
        let xp = self.hits.take(xp);
        self.add(skill, xp);
        self.dealt(skill, entity, damage);
    }

    /// Our ability hit enemy `entity`.
    pub fn ability_hit(&mut self, entity: u32, damage: i32, enemy_level: u16, skill_level: u16) {
        let c = skills();
        let xp = c.xp.ability_hit * dim_pct(c, skill_level, enemy_level) as f32 / 100.0;
        let xp = self.hits.take(xp);
        self.add(ids::EMBERLORE, xp);
        self.dealt(ids::EMBERLORE, entity, damage);
    }

    fn dealt(&mut self, skill: &str, entity: u32, damage: i32) {
        let t = self.time;
        self.recent.insert(skill.to_owned(), t);
        let f = self.fights.entry(entity).or_default();
        *f.dealt.entry(skill.to_owned()).or_default() += damage.max(1) as f32;
        f.t = t;
    }

    /// Whether we dealt damage to `entity` in this fight (and whether someone else did too).
    pub fn touched(&self, entity: u32) -> (bool, bool) {
        self.fights
            .get(&entity)
            .map_or((false, false), |f| (!f.dealt.is_empty(), f.others))
    }

    /// The foe came back to life: who hit it before has no part in its next death.
    pub fn foe_returned(&mut self, entity: u32) {
        self.fights.remove(&entity);
    }

    /// Another zone: its foes have the same numbers and are others.
    pub fn zone_changed(&mut self) {
        self.fights.clear();
    }

    /// Someone else's hit on an enemy (for assists).
    pub fn other_hit(&mut self, entity: u32) {
        if let Some(f) = self.fights.get_mut(&entity) {
            f.others = true;
        }
    }

    pub fn ability_cast(&mut self, kindle_cost: f32) {
        let xp = kindle_cost.max(0.0) * skills().xp.ability_cast_per_kindle;
        self.recent.insert(ids::EMBERLORE.to_owned(), self.time);
        self.add(ids::EMBERLORE, xp);
    }

    pub fn kindle_gained(&mut self, amount: f32) {
        let xp = amount.max(0.0) / skills().xp.kindle_per_xp.max(1.0);
        self.add(ids::EMBERLORE, xp);
    }

    /// Took damage: `pct` of Max HP.
    pub fn hurt(&mut self, pct: f32) {
        let x = &skills().xp;
        self.last_hurt = self.time;
        self.add(
            ids::BARKHIDE,
            (pct.max(0.0) * x.hurt_per_pct_hp).min(x.hurt_cap_per_hit),
        );
    }

    /// A shell / guard absorbed a blow.
    pub fn guarded(&mut self) {
        self.last_hurt = self.time;
        self.add(ids::BARKHIDE, skills().xp.guarded_hit);
    }

    /// Healed `pct` of someone's Max HP (`ally` = someone else).
    pub fn healed(&mut self, pct: f32, ally: bool) {
        let x = &skills().xp;
        let mul = if ally { x.heal_ally_mul } else { 1.0 };
        self.add(ids::TENDING, pct.max(0.0) * x.heal_per_pct_hp * mul);
    }

    /// A flat source (chest, forge work, discovery...) for `skill` at `level`.
    pub fn flat(&mut self, skill: &str, base: f32, level: u16) {
        let xp = scaled(skills(), base, level);
        self.add(skill, xp);
    }

    /// Gleaning sources that can come in bursts (coins, materials), capped per second.
    pub fn gleaned(&mut self, xp: f32) {
        let xp = self.glean.take(xp);
        self.add(ids::GLEANING, xp);
    }

    /// Seconds fighting near an ally (Kinship), only while we fought recently.
    pub fn near_allies(&mut self, dt: f32) {
        if self.fought_recently(5.0) {
            self.add(ids::KINSHIP, dt * skills().xp.near_ally_per_sec);
        }
    }

    pub fn fought_recently(&self, secs: f32) -> bool {
        self.recent.values().any(|t| self.time - t < secs)
    }

    /// Combat skills used within the shared-XP window, most recent first.
    pub fn recent_skills(&self) -> Vec<String> {
        let w = skills().kill.recent_secs;
        let mut v: Vec<(&String, f32)> = self
            .recent
            .iter()
            .filter(|(_, t)| self.time - **t < w)
            .map(|(s, t)| (s, *t))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.into_iter().map(|(s, _)| s.clone()).collect()
    }

    /// The kill of `entity` worth `xp`: splits it (and forgets the fight).
    pub fn kill(
        &mut self,
        entity: u32,
        xp: u32,
        enemy_level: u16,
        ally_near: bool,
        shared_bonus_pct: i32,
        level_of: impl Fn(&str) -> u16,
    ) -> Vec<(String, u32)> {
        let c = skills();
        let f = self.fights.remove(&entity).unwrap_or_default();
        let input = KillInput {
            xp,
            enemy_level,
            assisted: f.others && !f.dealt.is_empty(),
            dealt: f.dealt,
            recent: self.recent_skills(),
            hurt: self.time - self.last_hurt < c.kill.toughness_window,
            ally_near,
            shared_bonus_pct,
        };
        split_kill(c, &input, level_of)
    }

    /// Whole XP points ready to grant (fractions stay pending).
    pub fn drain(&mut self) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        for (s, v) in &mut self.pending {
            if *v >= 1.0 {
                let n = v.floor();
                *v -= n;
                out.push((s.clone(), n as u32));
            }
        }
        out
    }

    #[cfg(test)]
    fn pending(&self, s: &str) -> f32 {
        self.pending.get(s).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lv1(_: &str) -> u16 {
        1
    }

    fn total(v: &[(String, u32)], s: &str) -> u32 {
        v.iter().filter(|(k, _)| k == s).map(|(_, n)| *n).sum()
    }

    #[test]
    fn ids_exist() {
        for id in ids::ALL {
            assert!(skills().skill(id).is_some(), "{id}");
        }
    }

    #[test]
    fn running_xp_is_capped_and_needs_distance() {
        let c = skills();
        let mut t = Trainer::new();
        // Pressing into a wall: no distance, no XP.
        for _ in 0..600 {
            t.tick(1.0 / 60.0);
            t.ran(0.0);
        }
        assert!(t.drain().is_empty());
        // Running at an absurd speed for 100 s gives at most the cap (+ the initial burst).
        for _ in 0..6000 {
            t.tick(1.0 / 60.0);
            t.ran(1000.0);
        }
        let got = total(&t.drain(), "stride");
        let cap = c.xp.run_cap_per_sec * 102.0;
        assert!(got as f32 <= cap + 1.0, "{got} > {cap}");
        assert!(got as f32 >= cap * 0.9, "{got}");
        // Normal running (120 px/s) for 10 s.
        let mut t = Trainer::new();
        for _ in 0..600 {
            t.tick(1.0 / 60.0);
            t.ran(2.0);
        }
        let got = total(&t.drain(), "stride") as f32 + t.pending("stride");
        let want = 1200.0 / c.xp.run_px_per_xp;
        assert!(
            (got - want.min(c.xp.run_cap_per_sec * 12.0)).abs() < 1.0,
            "{got}"
        );
    }

    #[test]
    fn acrobatics_spam_is_capped() {
        let c = skills();
        let mut t = Trainer::new();
        for _ in 0..600 {
            t.tick(1.0 / 60.0);
            t.acrobatics(c.xp.jump * 5.0);
        }
        let got = total(&t.drain(), "vaulting") as f32;
        assert!(got <= c.xp.acro_cap_per_sec * 12.0 + 1.0, "{got}");
    }

    #[test]
    fn diminishing_returns() {
        let c = skills();
        assert_eq!(dim_pct(c, 5, 10), 100);
        assert_eq!(dim_pct(c, 10, 10), 100);
        assert_eq!(dim_pct(c, 10 + c.kill.dim_grace as u16, 10), 100);
        let lower = dim_pct(c, 13 + c.kill.dim_grace as u16, 10);
        assert!(lower < 100 && lower > c.kill.dim_min_pct);
        assert_eq!(dim_pct(c, 50, 1), c.kill.dim_min_pct);
    }

    #[test]
    fn kill_xp_goes_to_the_skills_used() {
        let c = skills();
        // Kill XP worth 100 skill XP after the data's multiplier.
        let base = 10_000 / c.kill.xp_mul_pct;
        let mut k = KillInput {
            xp: base,
            enemy_level: 5,
            ..Default::default()
        };
        k.dealt.insert("stonebreak".into(), 60.0);
        k.dealt.insert("fangwork".into(), 20.0);
        let out = split_kill(c, &k, lv1);
        let w = (base * c.kill.xp_mul_pct) as f32 / 100.0;
        assert_eq!(total(&out, "stonebreak"), (w * 0.75).round() as u32);
        assert_eq!(total(&out, "fangwork"), (w * 0.25).round() as u32);
        assert_eq!(total(&out, "kinship"), 0);
        assert_eq!(total(&out, "barkhide"), 0);
        // Abilities take their share (capped), toughness and assist add on top.
        k.dealt.insert("emberlore".into(), 80.0);
        k.hurt = true;
        k.assisted = true;
        let out = split_kill(c, &k, lv1);
        let ember = total(&out, "emberlore");
        let pct = |p: u32| (w * p as f32 / 100.0).round() as u32;
        assert_eq!(ember, pct(c.kill.kindle_share_max_pct.min(50)));
        assert_eq!(total(&out, "barkhide"), pct(c.kill.toughness_pct));
        assert_eq!(total(&out, "kinship"), pct(c.kill.assist_pct));
        let sum = total(&out, "stonebreak") + total(&out, "fangwork") + ember;
        assert!(sum.abs_diff(w.round() as u32) <= 1, "{sum}");
        // Diminishing: a level-45 hammer barely learns from a level-5 kill.
        let full = total(&out, "stonebreak");
        let out = split_kill(c, &k, |s| if s == "stonebreak" { 45 } else { 1 });
        assert!(total(&out, "stonebreak") * 3 < full);
    }

    #[test]
    fn shared_kill_xp_follows_recent_skills() {
        let c = skills();
        let base = 10_000 / c.kill.xp_mul_pct;
        let w = (base * c.kill.xp_mul_pct) as f32 / 100.0;
        let mut k = KillInput {
            xp: base,
            enemy_level: 5,
            recent: vec!["reaping".into(), "emberlore".into()],
            ally_near: true,
            ..Default::default()
        };
        let out = split_kill(c, &k, lv1);
        let each = w * c.kill.shared_pct as f32 / 200.0;
        assert_eq!(total(&out, "reaping"), each.round() as u32);
        assert_eq!(total(&out, "emberlore"), each.round() as u32);
        assert_eq!(
            total(&out, "kinship"),
            (w * c.kill.near_ally_pct as f32 / 100.0).round() as u32
        );
        k.shared_bonus_pct = 20;
        let out = split_kill(c, &k, lv1);
        assert_eq!(total(&out, "reaping"), (each * 1.2).round() as u32);
        // Idle players far from the fight get nothing for combat skills.
        let idle = KillInput {
            xp: base,
            enemy_level: 5,
            ..Default::default()
        };
        assert!(split_kill(c, &idle, lv1).is_empty());
    }

    /// Hit with a bow, then fight with a blade: somebody else's kill of the same number in the
    /// next zone, or in its next life, is not the bow's.
    #[test]
    fn a_hit_counts_for_that_foe_in_that_life_only() {
        type Forget = fn(&mut Trainer);
        let ways: [(Forget, bool); 3] = [
            (|_| {}, true),
            (|t| t.foe_returned(7), false),
            (|t| t.zone_changed(), false),
        ];
        for (forget, counts) in ways {
            let mut t = Trainer::new();
            t.weapon_hit("hewing", 7, 30, 5, 1);
            t.other_hit(7);
            forget(&mut t);
            assert_eq!(t.touched(7), (counts, counts));
            // (Long enough for "used of late" to be over, not the record of the fight.)
            for _ in 0..50 {
                t.tick(1.0);
            }
            let out = t.kill(7, 100, 5, false, 0, lv1);
            assert_eq!(total(&out, "hewing") > 0, counts, "{out:?}");
            assert_eq!(total(&out, "kinship") > 0, counts, "assist: {out:?}");
        }
        // Another's return leaves it.
        let mut t = Trainer::new();
        t.weapon_hit("hewing", 7, 30, 5, 1);
        t.foe_returned(8);
        assert!(t.touched(7).0);
    }

    #[test]
    fn trainer_tracks_fights() {
        let mut t = Trainer::new();
        t.tick(0.1);
        t.weapon_hit("hewing", 7, 30, 5, 1);
        t.ability_hit(7, 10, 5, 1);
        t.other_hit(7);
        t.tick(0.1);
        let out = t.kill(7, 100, 5, false, 0, lv1);
        assert!(total(&out, "hewing") > total(&out, "emberlore"));
        assert!(total(&out, "kinship") > 0, "assist");
        // A second kill of another enemy we never touched: shared via recent skills.
        let out = t.kill(8, 100, 5, false, 0, lv1);
        assert!(total(&out, "hewing") > 0);
        let drained = t.drain();
        assert!(total(&drained, "hewing") >= 1, "hit XP");
        // Hurt: Barkhide XP now and on the next kill.
        t.hurt(25.0);
        assert!(t.pending("barkhide") > 0.0);
        t.weapon_hit("hewing", 9, 30, 5, 1);
        let out = t.kill(9, 100, 5, false, 0, lv1);
        assert!(total(&out, "barkhide") > 0);
    }
}
