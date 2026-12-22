//! Skills in a play session: turns what the player does into skill XP (through the pure
//! `logic::skills::xp::Trainer`), grants it, announces gains and level-ups (toast, jingle,
//! burst, `GameEvent::SkillLevelUp` for everyone else), applies the live tree effects that are
//! not plain stats (sprint, zone haste, auras given and received) and runs the skills test
//! hooks (`--skill-xp`, `--skill-bot`).
//!
//! The hooks the other session modules call are the `skills_*` methods below; everything else
//! about skills (data, rules, numbers) lives in `logic/skills/`.

use std::collections::BTreeMap;

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId};
use godot::classes::CanvasLayer;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::math::V2;
use crate::logic::skills::xp::{Trainer, ids};
use crate::logic::skills::{LevelUp, skills};
use crate::nodes::audio;
use crate::nodes::player::TickOut;
use crate::nodes::skill_toast::SkillToasts;

/// Aura bits (`PlayerState::aura`).
pub(super) const AURA_DAMAGE: u8 = 1;
pub(super) const AURA_DEFENCE: u8 = 2;
pub(super) const AURA_REGEN: u8 = 4;
pub(super) const AURA_POWER: u8 = 8;

/// Distance within which an ally counts as "near" for Kinship XP and the kill split.
const NEAR_ALLY: f32 = 200.0;
/// Seconds between `[skills] xp` log lines.
const LOG_EVERY: f32 = 3.0;

/// Auras received from allies near us (percent).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct AuraIn {
    pub damage_pct: i32,
    pub defence_pct: i32,
    pub regen_pct: i32,
}

pub(super) struct SkillSession {
    pub trainer: Trainer,
    pub toasts: SkillToasts,
    last_feet: Option<V2>,
    pub(super) last_kindle: f32,
    /// Seconds of zone haste left.
    pub zone_haste_t: f32,
    run_t: f32,
    /// Movement speed multiplier from sprint / zone haste (applied with statuses).
    pub speed_factor: f32,
    pub aura_in: AuraIn,
    regen_acc: f32,
    /// XP gained since the last log line / toast, per skill.
    log: BTreeMap<String, u32>,
    log_t: f32,
    toast_acc: BTreeMap<String, (u32, f32)>,
    setup_done: bool,
    bot_t: f32,
    /// Allies' (combat, total) level last logged.
    seen_allies: BTreeMap<PlayerId, (u16, u16)>,
}

impl SkillSession {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        Self {
            trainer: Trainer::new(),
            toasts: SkillToasts::new(layer),
            last_feet: None,
            last_kindle: 0.0,
            zone_haste_t: 0.0,
            run_t: 0.0,
            speed_factor: 1.0,
            aura_in: AuraIn::default(),
            regen_acc: 0.0,
            log: BTreeMap::new(),
            log_t: 0.0,
            toast_acc: BTreeMap::new(),
            setup_done: false,
            bot_t: 0.0,
            seen_allies: BTreeMap::new(),
        }
    }

    pub fn free(&mut self) {
        self.toasts.free();
    }

    /// The zone changed: no running XP for the teleport, haste for a few seconds.
    pub fn on_zone_entered(&mut self) {
        self.last_feet = None;
        self.zone_haste_t = skills().zone_haste_secs;
    }
}

/// Skills that show a toast only in larger batches (they tick constantly).
fn trickles(skill: &str) -> bool {
    matches!(
        skill,
        ids::STRIDE | ids::VAULTING | ids::EMBERLORE | ids::KINSHIP
    )
}

impl Game {
    /// Skill id trained by the wielded weapon (none unarmed).
    pub(super) fn weapon_skill_id(&self) -> Option<String> {
        self.character
            .wielded()
            .map(|c| skills().weapon_skill(c).id.clone())
    }

    /// Grants `xp` to `skill` now: toasts, level-up flourish, network, save on level-up.
    pub(super) fn skills_grant(&mut self, s: &mut Session, skill: &str, xp: u32) {
        if xp == 0 {
            return;
        }
        let before = self.character.skills.xp(skill);
        let up = self.character.add_skill_xp(skill, xp);
        let got = self.character.skills.xp(skill) - before;
        if got == 0 {
            return;
        }
        *s.skills.log.entry(skill.to_owned()).or_default() += got;
        let e = s.skills.toast_acc.entry(skill.to_owned()).or_default();
        e.0 += got;
        if let Some(up) = up {
            self.skills_level_up(s, &up);
        }
    }

    /// Grants XP with or without a session (menus, stations): the session path shows toasts.
    pub(super) fn skills_grant_now(&mut self, skill: &str, xp: u32) {
        if let Some(mut s) = self.session.take() {
            self.skills_grant(&mut s, skill, xp);
            self.session = Some(s);
        } else if let Some(up) = self.character.add_skill_xp(skill, xp) {
            godot_print!("[skills] level up {} {} -> {}", up.skill, up.from, up.to);
        }
    }

    /// A flat source (`base` XP, scaled with the skill's level), granted now.
    pub(super) fn skills_flat_now(&mut self, skill: &str, base: f32) {
        let lvl = self.character.skill_level(skill);
        let xp = crate::logic::skills::xp::scaled(skills(), base, lvl).round() as u32;
        self.skills_grant_now(skill, xp);
    }

    /// A flat source inside the session (accumulated with the other trickles).
    pub(super) fn skills_flat(&mut self, s: &mut Session, skill: &str, base: f32) {
        let lvl = self.character.skill_level(skill);
        s.skills.trainer.flat(skill, base, lvl);
    }

    fn skills_level_up(&mut self, s: &mut Session, up: &LevelUp) {
        let Some(def) = skills().skill(&up.skill) else {
            return;
        };
        let combat = self.character.combat_level();
        let total = self.character.total_level();
        godot_print!(
            "[skills] level up {} {} -> {} combat={combat} total={total} unspent={}",
            up.skill,
            up.from,
            up.to,
            self.character.skills.unspent(&up.skill)
        );
        audio::play("skill_level_up");
        let feet = s.player.bind().feet();
        s.combat
            .fx
            .bind_mut()
            .level_up(feet, up.to / 10 > up.from / 10);
        let gained = up.to - up.from;
        let extra = if gained == 1 {
            "+1 point".to_owned()
        } else {
            format!("+{gained} points")
        };
        s.skills
            .toasts
            .level_up(&def.id, &def.name, &def.icon_key(), up.to, &extra);
        s.skills.toast_acc.remove(&def.id);
        s.send(ClientMsg::Event(GameEvent::SkillLevelUp {
            skill: def.num,
            level: up.to,
            combat,
            total: total.min(u32::from(u16::MAX)) as u16,
        }));
        self.econ_skills_milestones();
        self.apply_character(s);
        self.save_character_soon();
    }

    /// Another player's skill level-up: a flourish over them and a feed line.
    pub(super) fn skills_on_remote_level_up(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        skill: u8,
        level: u16,
        combat: u16,
    ) {
        let name = s.remote_name(from);
        let what = skills()
            .skill_by_num(skill)
            .map_or_else(|| "a skill".to_owned(), |d| d.name.clone());
        if let Some(r) = s.remotes.get(&from) {
            let feet = r.bind().feet();
            s.combat
                .fx
                .bind_mut()
                .level_up(feet, level.is_multiple_of(10));
            audio::play_at(ev::LEVEL_UP, feet);
        }
        godot_print!("[skills] {name} reached {what} {level} (combat {combat})");
        s.rpg.hud.push(
            &format!("{name}: {what} {level}"),
            crate::nodes::theme::COL_DIM,
        );
    }

    /// Our kill (or one we were around for) of `eid` worth `xp`: split into skill XP.
    pub(super) fn skills_kill(
        &mut self,
        s: &mut Session,
        eid: Option<EntityId>,
        xp: u32,
        enemy_level: u16,
    ) {
        let feet = s.player.bind().feet();
        let ally_near = s.remotes.values().any(|r| {
            let r = r.bind();
            !r.is_downed() && (r.feet() - feet).length() < NEAR_ALLY
        });
        let shared = s.kit.relics.shared_xp_pct;
        let (mine, others) = eid.map_or((false, false), |e| s.skills.trainer.touched(e.0));
        let how = match (mine, others) {
            (true, true) => "assist",
            (true, false) => "own",
            _ => "shared",
        };
        let save = &self.character.skills;
        let split = s.skills.trainer.kill(
            eid.map_or(u32::MAX, |e| e.0),
            xp,
            enemy_level,
            ally_near,
            shared,
            |id| save.level(id),
        );
        if !split.is_empty() {
            let parts: Vec<String> = split.iter().map(|(k, v)| format!("{k}+{v}")).collect();
            godot_print!(
                "[skills] kill xp={xp} lvl={enemy_level} ({how}) -> {}",
                parts.join(" ")
            );
        }
        for (skill, n) in split {
            self.skills_grant(s, &skill, n);
        }
    }

    /// One of our hits landed (`special`: a charged class special / relic wave).
    pub(super) fn skills_weapon_hit(&mut self, s: &mut Session, eid: EntityId, damage: i32) {
        let Some(skill) = self.weapon_skill_id() else {
            return;
        };
        let level = self.character.skill_level(&skill);
        let enemy = s.enemies.get(&eid).map_or(1, |e| e.bind().kind_level());
        s.skills
            .trainer
            .weapon_hit(&skill, eid.0, damage, enemy, level);
    }

    /// One of our ability hits landed.
    pub(super) fn skills_ability_hit(&mut self, s: &mut Session, eid: EntityId, damage: i32) {
        let level = self.character.skill_level(ids::EMBERLORE);
        let enemy = s.enemies.get(&eid).map_or(1, |e| e.bind().kind_level());
        s.skills.trainer.ability_hit(eid.0, damage, enemy, level);
    }

    /// Per tick, after the local player moved: movement XP, kindle, near allies, auras,
    /// sprint / zone haste, grants, toasts, logs, test hooks.
    pub(super) fn skills_after_player(&mut self, s: &mut Session, out: &TickOut, dt: f32) {
        self.skills_setup(s);
        let sk = &mut s.skills;
        sk.trainer.tick(dt);
        let x = &skills().xp;
        let (feet, on_floor, vel, alive) = {
            let p = s.player.bind();
            (p.feet(), p.on_floor(), p.velocity(), p.alive())
        };
        // Running: real ground displacement only (walls / standing still give nothing).
        if let Some(last) = sk.last_feet
            && alive
            && on_floor
        {
            let dx = (feet.x - last.x).abs();
            if dx < 40.0 {
                sk.trainer.ran(dx);
            }
        }
        sk.last_feet = Some(feet);
        // Acrobatics.
        let ev = &out.events;
        let mut acro = 0.0;
        if ev.wall_jumped {
            acro += x.wall_jump;
        } else if ev.air_jumped {
            acro += x.air_jump;
        } else if ev.jumped {
            acro += x.jump;
        }
        if ev.dashed {
            acro += x.dash;
        }
        // (Floating in water is no acrobatics.)
        if alive && !on_floor && !s.player.bind().swimming() {
            acro += x.air_per_sec * dt;
        }
        if out.wall_sliding {
            acro += x.wall_slide_per_sec * dt;
        }
        if acro > 0.0 {
            sk.trainer.acrobatics(acro);
        }
        // Kindle gathered.
        let k = s.kit.kindle.cur;
        if k > sk.last_kindle {
            sk.trainer.kindle_gained(k - sk.last_kindle);
        }
        sk.last_kindle = k;

        // Allies near: Kinship while fighting, auras they project on us.
        let mut aura_bits = 0u8;
        let mut near = false;
        let radius = skills().aura.radius;
        for r in s.remotes.values() {
            let r = r.bind();
            let Some(st) = r.last_state() else { continue };
            if r.is_downed() || st.hp <= 0 {
                continue;
            }
            let d = (r.feet() - feet).length();
            near |= d < NEAR_ALLY;
            if d < radius {
                aura_bits |= st.aura;
            }
        }
        if near && alive {
            sk.trainer.near_allies(dt);
        }
        // Allies' Combat / Total level (from their snapshots), logged when it changes.
        for (id, r) in &s.remotes {
            let r = r.bind();
            if let Some(st) = r.last_state() {
                let v = (st.level, st.total_level);
                if sk.seen_allies.get(id) != Some(&v) {
                    sk.seen_allies.insert(*id, v);
                    godot_print!(
                        "[skills] ally {} combat {} total {}",
                        r.player_name,
                        st.level,
                        st.total_level
                    );
                }
            }
        }
        let a = &skills().aura;
        let power = if aura_bits & AURA_POWER != 0 {
            100 + a.power_pct
        } else {
            100
        };
        let on = |bit: u8, v: i32| {
            if aura_bits & bit != 0 {
                v * power / 100
            } else {
                0
            }
        };
        sk.aura_in = AuraIn {
            damage_pct: on(AURA_DAMAGE, a.damage_pct),
            defence_pct: on(AURA_DEFENCE, a.defence_pct),
            regen_pct: on(AURA_REGEN, a.regen_pct),
        };
        if sk.aura_in.regen_pct > 0 && alive {
            let max = s.player.bind().max_hp;
            sk.regen_acc += max as f32 * sk.aura_in.regen_pct as f32 / 100.0 * dt;
            if sk.regen_acc >= 1.0 {
                let n = sk.regen_acc.floor();
                sk.regen_acc -= n;
                s.player.bind_mut().heal(n as i32);
            }
        }

        // Our own auras go out with our snapshot.
        let b = &s.kit.relics;
        let mine = [
            (b.aura_damage, AURA_DAMAGE),
            (b.aura_defence, AURA_DEFENCE),
            (b.aura_regen, AURA_REGEN),
            (b.aura_power, AURA_POWER),
        ]
        .iter()
        .filter(|(v, _)| *v > 0)
        .fold(0u8, |m, (_, bit)| m | bit);
        // Sprint (keep running on the ground) and zone haste.
        let running = alive && on_floor && vel.x.abs() > 60.0;
        sk.run_t = if running { sk.run_t + dt } else { 0.0 };
        sk.trainer.run_secs = sk.run_t;
        sk.zone_haste_t = (sk.zone_haste_t - dt).max(0.0);
        let mut f = 1.0;
        if b.sprint_pct > 0 && sk.run_t >= skills().sprint.after_secs {
            f += b.sprint_pct as f32 / 100.0;
        }
        if b.zone_haste_pct > 0 && sk.zone_haste_t > 0.0 {
            f += b.zone_haste_pct as f32 / 100.0;
        }
        sk.speed_factor = f.min(1.6);
        {
            let mut p = s.player.bind_mut();
            p.aura = mine;
            p.total_level = self.character.total_level().min(u32::from(u16::MAX)) as u16;
        }

        // Grant whole points.
        let drained = s.skills.trainer.drain();
        for (skill, n) in drained {
            self.skills_grant(s, &skill, n);
        }
        self.skills_toasts_and_log(s, dt);
        self.skills_bot(s, dt);
    }

    fn skills_toasts_and_log(&mut self, s: &mut Session, dt: f32) {
        let cat = skills();
        let sk = &mut s.skills;
        // Batch toasts: trickling skills show every few seconds, others at once.
        let mut show = Vec::new();
        for (skill, (amount, t)) in &mut sk.toast_acc {
            *t += dt;
            if *amount > 0 && (!trickles(skill) || *t >= 4.0) {
                show.push((skill.clone(), *amount));
                *amount = 0;
                *t = 0.0;
            }
        }
        for (skill, amount) in show {
            if let Some(d) = cat.skill(&skill) {
                sk.toasts.gain(&d.id, &d.name, &d.icon_key(), amount);
            }
        }
        sk.toasts.tick(dt);
        // The bar itself shows the progress; the name has to fit the player frame.
        let (label, _, _) = crate::logic::social::shown_progress(&self.character);
        let last = self.character.skills.last.clone().unwrap_or_default();
        let lvl = self.character.skill_level(&last);
        sk.toasts.set_current(&format!("{label} {lvl}"));
        sk.log_t += dt;
        if sk.log_t >= LOG_EVERY && !sk.log.is_empty() {
            sk.log_t = 0.0;
            let parts: Vec<String> = std::mem::take(&mut sk.log)
                .into_iter()
                .map(|(k, v)| format!("{k}+{v}"))
                .collect();
            godot_print!(
                "[skills] xp {} (combat {} total {})",
                parts.join(" "),
                self.character.combat_level(),
                self.character.total_level()
            );
        }
    }

    /// Test hooks once per session: `--skill-xp`.
    fn skills_setup(&mut self, s: &mut Session) {
        if s.skills.setup_done {
            return;
        }
        s.skills.setup_done = true;
        s.skills.last_kindle = s.kit.kindle.cur;
        let grants = self.opts.skill_xp.clone();
        for (id, xp) in grants {
            if skills().skill(&id).is_some() {
                // Quietly (no toasts / flourish): a test set-up, not play.
                let up = self.character.add_skill_xp(&id, xp);
                godot_print!(
                    "[skills] test grant {id} +{xp} -> level {}",
                    up.map_or(self.character.skill_level(&id), |u| u.to)
                );
            }
        }
        // `--pilot-level`: the typical character of that level (measurement runs).
        self.pilot_preset();
        if self.opts.skill_auto {
            for d in &skills().skills {
                self.character.skills.auto_spend(&d.id);
            }
        }
        self.character.sync_kit();
        self.apply_character(s);
        self.econ_skills_milestones();
        godot_print!(
            "[skills] session: combat {} total {} unspent {}",
            self.character.combat_level(),
            self.character.total_level(),
            self.character.skills.unspent_total()
        );
    }

    /// `--skill-bot`: every few seconds buys an affordable node (Stride first, so the effect
    /// is easy to see: run speed) and logs what changed.
    fn skills_bot(&mut self, s: &mut Session, dt: f32) {
        if !self.opts.skill_bot {
            return;
        }
        s.skills.bot_t += dt;
        if s.skills.bot_t < 2.0 {
            return;
        }
        s.skills.bot_t = 0.0;
        let mut order: Vec<String> = vec![ids::STRIDE.to_owned()];
        order.extend(skills().skills.iter().map(|d| d.id.clone()));
        for skill in order {
            let Some(def) = skills().skill(&skill) else {
                continue;
            };
            let Some(node) = def
                .tree
                .iter()
                .find(|n| self.character.skills.can_buy(&skill, &n.id).is_ok())
            else {
                continue;
            };
            let before = self.character.combat();
            let hp_before = self.character.stats();
            let node_id = node.id.clone();
            if let Ok(rank) = self.character.buy_node(&skill, &node_id) {
                s.quests.push(crate::logic::quests::QuestEvent::BuyNode {
                    skill: skill.clone(),
                });
                let after = self.character.combat();
                let hp_after = self.character.stats();
                godot_print!(
                    "[skills] bought {skill}/{node_id} rank {rank}: speed {:.2} -> {:.2} hp {} -> {} attack {} -> {} dash {:.3} -> {:.3}",
                    before.speed_mul,
                    after.speed_mul,
                    hp_before.get(crate::logic::stats::Stat::MaxHp),
                    hp_after.get(crate::logic::stats::Stat::MaxHp),
                    before.attack,
                    after.attack,
                    before.dash_cooldown,
                    after.dash_cooldown
                );
                self.apply_character(s);
                let applied = s.player.bind().controller().speed_mul;
                godot_print!("[skills] avatar speed_mul now {applied:.2}");
                self.save_character();
                return;
            }
        }
    }
}
