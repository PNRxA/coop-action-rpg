//! Enemy roster glue for a play session (a child module of `game`): what the brains in
//! `logic::enemy_ai` ask for, and the boss fight around them.
//!
//! - **Authority side**: brain events become network events — telegraphs (`EnemyTelegraph`),
//!   projectiles (`ProjectileFired`), fight moments (`EnemyCue`); summons wake the arena's
//!   dormant minions; respawns roll elites (more likely with more players); a volatile elite's
//!   death leaves a fused blast; the boss arena's gate follows the fight (`PropChanged`, state
//!   2 = sealed, 1 = open), so late joiners get it in their `ZoneWelcome`.
//! - **Every client**: simulates projectiles, takes damage from them (victim-authoritative),
//!   strikes them down with slashes (`ProjectileGone`; a slash early in the swing deflects them
//!   back), shows the boss bar, forces the boss music, holds the bleed-out of downed players
//!   while the fight runs (only allies can revive them; a wipe resets the fight and they
//!   respawn), and on a kill grants XP/loot through the economy's hooks (kind, level, elite;
//!   bosses burst extra loot, record the defeat in the character save, first-kill reward).

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId, Rarity};
use godot::classes::Node2D;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::{Track, ev};
use crate::logic::coop::scaled_damage;
use crate::logic::enemy_ai::defs::{draw_elite_seed, elite_roll};
use crate::logic::enemy_ai::{Archetype, AttackId, BrainEvent, Cue, Elite, EliteTuning, catalog};
use crate::logic::inbound;
use crate::logic::loot::{Drop, roll_equipment, roll_kill_in};
use crate::logic::math::V2;
use crate::logic::movement::AttackDir;
use crate::logic::projectile::FRIENDLY_BIT;
use crate::nodes::audio;
use crate::nodes::bead_line::BeadLine;
use crate::nodes::boss_hud::BossHud;
use crate::nodes::prefs;
use crate::nodes::projectiles::ProjectileLayer;

/// Owner id of projectiles deflected by players.
const PLAYER_OWNED: EntityId = EntityId(u32::MAX);

pub(super) struct Encounter {
    pub shots: ProjectileLayer,
    pub(super) hud: BossHud,
    shot_seq: u32,
    /// Boss gate state this authority last announced.
    gate_sent: Option<u8>,
    /// A boss fight runs in this zone (music, bleed-out hold, HUD).
    pub boss_active: bool,
    /// The Falselight's beam burns now, and it has hurt us already (once per sweep).
    beam_live: bool,
    beam_hit: bool,
    /// Its flood stands over the harbour floor (log edge).
    flooded: bool,
    /// It tips its arena (log edge).
    tipped: bool,
    /// Splicers' threads on screen, by splicer.
    threads: std::collections::BTreeMap<EntityId, Gd<BeadLine>>,
    root: Gd<Node2D>,
    /// Logged the boss's state since this fight became visible to us (late joiners).
    logged_state: bool,
    /// The mini-boss whose bar shows.
    pub(super) mini_seen: Option<EntityId>,
    /// Its bar hangs at the top of the screen (settled when it appears).
    pub(super) mini_top: bool,
    /// The elite seed of the zone we are in: online from the server (`ZoneWelcome::seed`), solo
    /// drawn on the first visit and kept in the zone's memory.
    pub zone_elite_seed: Option<u32>,
    /// What we draw one from alone: this session's number (0: the fixed rolls, online too) and
    /// the rests heard of since it began.
    pub elite_number: u32,
    pub rests: u32,
}

impl Encounter {
    pub fn new(world_root: &mut Gd<Node2D>) -> Self {
        Self {
            shots: ProjectileLayer::new(world_root),
            hud: BossHud::new(world_root),
            shot_seq: 0,
            gate_sent: None,
            boss_active: false,
            beam_live: false,
            beam_hit: false,
            flooded: false,
            tipped: false,
            threads: Default::default(),
            root: world_root.clone(),
            logged_state: false,
            mini_seen: None,
            mini_top: false,
            zone_elite_seed: None,
            elite_number: 0,
            rests: 0,
        }
    }

    pub fn free(&mut self) {
        self.shots.clear();
        for (_, mut l) in std::mem::take(&mut self.threads) {
            l.queue_free();
        }
        self.hud.free();
    }
}

/// A boss name with exactly one article: data names may or may not start with "The".
fn the_name(name: &str, sentence_start: bool) -> String {
    let bare = name
        .strip_prefix("The ")
        .or_else(|| name.strip_prefix("the "))
        .unwrap_or(name);
    format!("{} {bare}", if sentence_start { "The" } else { "the" })
}

fn cue_name(c: Cue) -> &'static str {
    match c {
        Cue::Intro => "intro",
        Cue::Phase => "phase",
        Cue::Stagger => "stagger",
        Cue::Summon => "summon",
        Cue::Reset => "reset",
        Cue::WallStun => "wall-stun",
    }
}

/// Two death reports of the same enemy within this many seconds are one kill.
const DUPLICATE_DEATH_SECS: f32 = 5.0;

impl Game {
    // -----------------------------------------------------------------------------------------
    // Authority: brain events
    // -----------------------------------------------------------------------------------------

    /// Turns an enemy's brain events into network events and local effects (authority).
    pub(super) fn enc_enemy_events(
        &mut self,
        s: &mut Session,
        id: EntityId,
        events: Vec<BrainEvent>,
    ) {
        for ev in events {
            match ev {
                BrainEvent::Telegraph { attack, secs, aim } => {
                    s.send(ClientMsg::Event(GameEvent::EnemyTelegraph {
                        entity: id,
                        attack: attack as u8,
                        secs,
                        aim: aim.arr(),
                    }));
                    Self::enc_telegraph_sound(s, id, attack);
                }
                BrainEvent::Fire {
                    kind,
                    pos,
                    vel,
                    delay,
                } => self.enc_fire(s, id, kind, pos, vel, delay),
                BrainEvent::Cue { cue, arg } => {
                    s.send(ClientMsg::Event(GameEvent::EnemyCue {
                        entity: id,
                        cue: cue as u8,
                        arg,
                    }));
                    self.enc_cue(s, id, cue, arg);
                    // (A mini-boss has no helpers: the motes about are a piper's, or an event's.)
                    if cue == Cue::Reset && s.enemies.get(&id).is_some_and(|e| e.bind().is_boss()) {
                        Self::enc_clear_minions(s);
                    }
                }
                BrainEvent::Summon { count } => self.enc_summon(s, id, count),
                BrainEvent::Heal { range, pct } => Self::enc_heal(s, id, range, pct),
                BrainEvent::Call { range } => Self::enc_call(s, id, range),
                BrainEvent::Respawned => {}
            }
        }
    }

    fn enc_telegraph_sound(s: &Session, id: EntityId, attack: AttackId) {
        let Some(e) = s.enemies.get(&id) else {
            return;
        };
        let e = e.bind();
        let sounds = &e.brain().def.sounds;
        // Per-attack sounds first (bosses with several moves); the big ones only roar for
        // their charge/slam, volleys and drops are quieter cues.
        let sound = sounds
            .attacks
            .get(attack.name())
            .cloned()
            .or_else(|| match attack {
                AttackId::Volley | AttackId::Summon | AttackId::Shards | AttackId::Drop => None,
                _ => sounds.attack.clone(),
            })
            .unwrap_or_else(|| ev::ENEMY_ATTACK.to_owned());
        // (Its caption says who and what: some foes share a sound.)
        audio::play_untold(&sound, Some(e.feet()));
        crate::nodes::captions::wind_up(
            &e.brain().def.name,
            crate::logic::minis::move_words(e.brain().def, attack),
            e.is_boss() || e.brain().def.is_mini(),
            e.threatens(s.player.bind().feet()),
            e.center(),
        );
    }

    /// Launches a projectile owned by enemy `owner` (authority) and tells the zone.
    pub(super) fn enc_fire(
        &mut self,
        s: &mut Session,
        owner: EntityId,
        kind: u8,
        pos: V2,
        vel: V2,
        delay: f32,
    ) {
        s.enc.shot_seq = s.enc.shot_seq.wrapping_add(1);
        let seq = s.enc.shot_seq;
        let key = (s.me(), seq);
        let damage = Self::enc_shot_damage(s, owner, kind);
        let level = s.level.clone();
        s.enc
            .shots
            .spawn(key, owner, kind, pos, vel, delay, damage, &level);
        s.send(ClientMsg::Event(GameEvent::ProjectileFired {
            seq,
            owner,
            kind,
            pos: pos.arr(),
            vel: vel.arr(),
            delay,
        }));
    }

    /// Damage of a projectile (kind's base, scaled by the owner's level and elite).
    fn enc_shot_damage(s: &Session, owner: EntityId, kind: u8) -> i32 {
        if kind & FRIENDLY_BIT != 0 {
            return 0;
        }
        let base = crate::logic::enemy_ai::projectile_def(kind).map_or(0, |d| d.damage);
        s.enemies
            .get(&owner)
            .map_or(base, |e| e.bind().projectile_damage(base))
    }

    /// Wakes up to `count` dormant boss minions (authority).
    /// Wakes `count` dormant minions. A boss wakes them where they were placed; a summoner
    /// (Hushpiper) wakes the ones placed nearest to it, bursting out of its pipe.
    fn enc_summon(&mut self, s: &mut Session, by: EntityId, count: u8) {
        let caller = s.enemies.get(&by).map(|e| {
            let e = e.bind();
            (e.feet(), e.brain().def.is_boss(), e.brain().roused())
        });
        let mut dormant: Vec<(EntityId, f32)> = s
            .enemies
            .iter()
            .filter(|(id, e)| {
                let e = e.bind();
                // Never a world event's dormant pool (ids 900-911).
                e.brain().summon_only && !e.alive() && !super::coop_event::is_pool_id(**id)
            })
            .map(|(id, e)| {
                let d = caller.map_or(0.0, |(p, ..)| (e.bind().brain().home - p).length());
                (*id, d)
            })
            .collect();
        if caller.is_some_and(|(_, boss, _)| !boss) {
            dormant.sort_by(|a, b| a.1.total_cmp(&b.1));
            // A piper only calls minions placed near it.
            dormant.retain(|(_, d)| *d < 260.0);
        }
        let dormant: Vec<EntityId> = dormant
            .into_iter()
            .map(|(id, _)| id)
            .take(usize::from(count))
            .collect();
        for (i, id) in dormant.iter().enumerate() {
            if let Some(e) = s.enemies.get_mut(id) {
                let home = match caller {
                    Some((p, false, _)) => {
                        p + V2::new(
                            (i as f32 - 0.5 * (dormant.len() as f32 - 1.0)) * 14.0,
                            -22.0,
                        )
                    }
                    _ => e.bind().brain().home,
                };
                e.bind_mut().activate(home);
                if let Some((_, false, true)) = caller {
                    // The piper is being shot at from afar: its motes go for the shooter.
                    e.bind_mut().rouse();
                }
                let feet = e.bind().feet();
                s.combat.fx.bind_mut().enemy_spawn(feet);
                audio::play_at(ev::ENEMY_SPAWNED, feet);
            }
        }
        godot_print!("[boss] summoned {} minion(s)", dormant.len());
    }

    /// A choir's chord (authority): every other living foe it can mend within `range` gets
    /// `pct` % of its Max HP back. Everyone else sees it in the next snapshot.
    fn enc_heal(s: &mut Session, by: EntityId, range: f32, pct: u8) {
        let Some(at) = s.enemies.get(&by).map(|e| e.bind().feet()) else {
            return;
        };
        let (mut n, mut total) = (0, 0);
        for (id, e) in s.enemies.iter_mut() {
            let mut e = e.bind_mut();
            if *id == by
                || !crate::logic::enemy_ai::mender::can_heal(e.brain().def)
                || (e.feet() - at).length() > range
            {
                continue;
            }
            let gain = e.heal(pct);
            if gain > 0 {
                n += 1;
                total += gain;
            }
        }
        godot_print!("[enemies] chord e={} mended {n} foe(s) for {total}", by.0);
    }

    /// A rare foe calls (authority): every living ordinary foe within `range` comes.
    fn enc_call(s: &mut Session, by: EntityId, range: f32) {
        let Some(at) = s.enemies.get(&by).map(|e| e.bind().feet()) else {
            return;
        };
        let mut n = 0;
        for e in s.enemies.values_mut() {
            let mut e = e.bind_mut();
            if e.alive() && e.brain().is_ordinary() && (e.feet() - at).length() <= range {
                e.rouse();
                n += 1;
            }
        }
        godot_print!("[enemies] e={} calls: {n} foe(s) come", by.0);
    }

    /// Cosmetic cues of attacks going live, derived on every client from the replicated state:
    /// a choir's chord rings out over every foe it can reach.
    fn enc_live_cues(s: &mut Session) {
        let mut chords: Vec<(V2, f32)> = Vec::new();
        for e in s.enemies.values_mut() {
            let started = e.bind_mut().take_started();
            if started == Some(AttackId::Chant) {
                let e = e.bind();
                chords.push((e.center(), e.brain().def.ai.heal_range));
            }
            let changed = e.bind_mut().take_changed();
            if let Some(sound) = changed {
                audio::play_at(sound, e.bind().center());
            }
            if started == Some(AttackId::Toll) {
                audio::play_at("knell_toll", e.bind().center());
            }
        }
        for (at, range) in chords {
            audio::play_at("choir_heal", at);
            let mended: Vec<V2> = s
                .enemies
                .values()
                .filter_map(|e| {
                    let e = e.bind();
                    (e.alive()
                        && crate::logic::enemy_ai::mender::can_heal(e.brain().def)
                        && (e.feet() - at).length() <= range + 12.0)
                        .then(|| e.feet())
                })
                .collect();
            let mut fx = s.combat.fx.bind_mut();
            fx.notes(at);
            for p in mended {
                fx.sparkle(p);
            }
        }
    }

    /// The Falselight's beam against our own character (victim-authoritative, like contact
    /// damage), from the replicated state: at most once per sweep, i-frames respected.
    fn enc_beam_tick(&mut self, s: &mut Session) {
        let beam = s.enemies.iter().find_map(|(id, e)| {
            let e = e.bind();
            let b = e.beam().filter(|b| b.live)?;
            let base = e.brain().def.ai.boss.beam_damage;
            Some((*id, b, e.projectile_damage(base)))
        });
        let Some((id, beam, dmg)) = beam else {
            s.enc.beam_live = false;
            s.enc.beam_hit = false;
            return;
        };
        if !s.enc.beam_live {
            s.enc.beam_live = true;
            godot_print!(
                "[boss] beam burns e={} at x={:.0} toward x={:.0}",
                id.0,
                beam.end.x,
                beam.sweep_to.x
            );
        }
        if s.enc.beam_hit || !s.combat.vitals.is_alive() || !s.player.bind().alive() {
            return;
        }
        let hb = s.player.bind().hurtbox();
        if !beam.hits(&hb) {
            return;
        }
        let players = s.combat.scale_players.max(1);
        let raw = scaled_damage(dmg, players, &s.combat.tuning.coop);
        s.combat.hurt_cause = "beam";
        if self.combat_damage_player_knock(s, raw, beam.origin.x, Some(id), 1.0) {
            s.enc.beam_hit = true;
            self.kit_hurt_by(s, "falselight_beam", raw);
        }
    }

    /// How high the zone's boss has flooded its arena (0 = dry .. 1), on every client from the
    /// boss's replicated state: the level of the zone's `flood` basins (`logic/tide.rs`).
    pub(super) fn enc_boss_flood(&self, s: &Session) -> f32 {
        s.enemies
            .values()
            .map(|e| crate::logic::enemy_ai::beacon::flood(e.bind().brain()))
            .fold(0.0, f32::max)
    }

    /// How the zone's boss tips its arena (the Counterpoise), on every client from the boss's
    /// replicated state: the weight in the zone's `hollow ... scale` (`logic/weight.rs`).
    pub(super) fn enc_boss_tilt(&self, s: &Session) -> Option<crate::logic::weight::Tilt> {
        s.enemies.values().find_map(|e| {
            let e = e.bind();
            crate::logic::enemy_ai::scales::tilt(e.brain(), e.feet())
        })
    }

    /// `damage` of a hit of ours on foe `eid`, more if it meets its open weak spot (`on` looks at
    /// the spot's box).
    pub(super) fn enc_weak_spot(
        &self,
        s: &Session,
        eid: EntityId,
        damage: i32,
        shot: bool,
        on: impl Fn(&crate::logic::math::Rect) -> bool,
    ) -> i32 {
        let spot = s.enemies.get(&eid).and_then(|e| e.bind().weak_spot());
        match spot.filter(|(r, _)| on(r)) {
            Some((_, pct)) => {
                godot_print!("[combat] on the open eye of e={}", eid.0);
                damage.saturating_mul(pct[usize::from(shot)]) / 100
            }
            None => damage,
        }
    }

    /// Splicers' threads, on every client from the replicated state: who is tied (hits on them do
    /// less), and the red line between the two.
    pub(super) fn enc_links(&self, s: &mut Session, dt: f32) {
        use crate::logic::enemy_ai::splicer;
        let mut tied: Vec<u32> = Vec::new();
        // (splicer, from, to, how far it is tied)
        let mut lines: Vec<(EntityId, V2, V2, f32)> = Vec::new();
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            let held = splicer::link(b).map(|to| (to, 1.0));
            let Some((to, k)) = held.or_else(|| splicer::tying(b)) else {
                continue;
            };
            let Some(friend) = s.enemies.get(&EntityId(to)).filter(|f| f.bind().alive()) else {
                continue;
            };
            if held.is_some() {
                tied.push(to);
            }
            // (Out of its hand, so the thread never lies over its face.)
            let hand = e.feet() + V2::new(12.0 * f32::from(b.facing), -9.0);
            lines.push((*id, hand, friend.bind().center(), k));
        }
        for (id, e) in s.enemies.iter_mut() {
            let on = tied.contains(&id.0);
            if e.bind().brain().tied != on {
                e.bind_mut().set_tied(on);
            }
        }
        s.enc.threads.retain(|id, l| {
            let on = lines.iter().any(|(i, ..)| i == id);
            if !on {
                l.queue_free();
            }
            on
        });
        for (id, from, to, k) in lines {
            if !s.enc.threads.contains_key(&id) {
                let mut l = BeadLine::new_alloc();
                l.set_z_index(4);
                l.bind_mut().set_cord(Color::from_rgba8(232, 64, 72, 255));
                s.enc.root.clone().add_child(&l);
                s.enc.threads.insert(id, l);
            }
            let Some(l) = s.enc.threads.get_mut(&id) else {
                continue;
            };
            // Red; fainter and reaching while it is being tied.
            let a = if k >= 1.0 { 1.0 } else { 0.55 };
            l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            let end = from.lerp(to, k);
            let pts = vec![crate::nodes::gv(from), crate::nodes::gv(end)];
            l.bind_mut().set_line(pts, false, dt);
        }
    }

    /// Weight a foe next to our player gives them (the Lodehulk), 0 if none does.
    pub(super) fn enc_foe_weight(&self, s: &Session, feet: V2) -> f32 {
        s.enemies
            .values()
            .map(|e| {
                let e = e.bind();
                crate::logic::enemy_ai::crusher::weight_near(e.brain(), e.feet(), feet)
            })
            .filter(|w| *w > 1.0)
            .fold(0.0, f32::max)
    }

    /// Air pulling on our player from an inhaling boss (the Soughmother), on every client from
    /// the boss's replicated state.
    pub(super) fn enc_boss_air(&self, s: &Session, feet: V2) -> crate::logic::wind::AirCurrent {
        use crate::logic::enemy_ai::sough;
        let mut air = crate::logic::wind::AirCurrent::default();
        for e in s.enemies.values() {
            let e = e.bind();
            let b = e.brain();
            if b.def.is_boss() && b.def.ai.boss.style == "sough" && sough::inhaling(b) {
                let bp = &b.def.ai.boss;
                air.add(crate::logic::wind::inhale_pull(
                    sough::mouth(b, e.feet()),
                    feet,
                    bp.inhale_pull,
                    bp.inhale_range,
                ));
            }
        }
        air
    }

    /// A (re)spawned enemy: roll its elite modifier and rescale (authority).
    pub(super) fn enc_on_respawn(&mut self, s: &mut Session, id: EntityId) {
        let seed = s.zone.zone().seed;
        let players = s.combat.scale_players.max(1);
        let all = self.opts.all_elite;
        let coop = s.combat.tuning.coop.clone();
        let tide_rule = Self::room_scaling(s).elite_third;
        let elite_seed = Self::enc_zone_elite_seed(s);
        // (The first zone of the story rolls none; a trial goes by its own level.)
        let calm = s.trials.room.is_none()
            && !catalog()
                .elite
                .rolls_at(crate::logic::balance::balance().zone_level(&s.zone.zone_id));
        let Some(e) = s.enemies.get_mut(&id) else {
            return;
        };
        // (`forced` on a summoned one: the developer tools' `spawn ... elite`.)
        let (summon, boss, forced, lives) = {
            let e = e.bind();
            let b = e.brain();
            (b.summon_only, b.def.is_boss(), b.forced_elite, b.lives)
        };
        e.bind_mut().known = true;
        if boss || !e.bind().alive() {
            return;
        }
        let tuning: &EliteTuning = &catalog().elite;
        // (Mini-bosses and rare foes are none, whatever the dice say.)
        let own_kind = matches!(
            e.bind().brain().def.archetype,
            Archetype::Champion | Archetype::Rare
        );
        let elite = if own_kind || (summon || calm && !all) && !forced {
            Elite::None
        } else {
            let roll_seed = elite_roll(elite_seed, seed, id.0, lives);
            // The Sounding's Elite Tide: every third spawner is an elite.
            let tide = tide_rule && id.0.is_multiple_of(3);
            let dusk = if crate::logic::dusk::reaches(&s.zone.zone_id) {
                crate::logic::dusk::now()
            } else {
                0
            };
            tuning.roll(roll_seed, players, forced || all || tide, dusk)
        };
        e.bind_mut().set_elite(elite);
        let base = e.bind().base_max_hp();
        let max = crate::logic::coop::scaled_max_hp(base, players, &coop);
        e.bind_mut().rescale(max);
        if elite.is_elite() {
            godot_print!(
                "[enemies] elite e={} {} {} hp={}",
                id.0,
                elite.label(),
                e.bind().kind_key(),
                max
            );
        }
    }

    /// The seed our rolls in this zone go by (authority): the zone's own, or if nobody has drawn
    /// one yet, ours from now on, told to the relay and everyone here.
    pub(super) fn enc_zone_elite_seed(s: &mut Session) -> u32 {
        // A trial and a Sounding dive are the same for everyone who plays them (records, the
        // featured trial, the week's rooms): no seed of their own, nothing shared.
        if coop_protocol::is_run_zone(&s.zone.zone_id) {
            return 0;
        }
        if let Some(seed) = s.enc.zone_elite_seed {
            return seed;
        }
        let seed = draw_elite_seed(s.enc.elite_number, s.enc.rests);
        s.enc.zone_elite_seed = Some(seed);
        godot_print!(
            "[enemies] elite seed of {} drawn: {seed:08x}",
            s.zone.zone_id
        );
        seed
    }

    /// We simulate the zone from now on: rolls elites for every enemy nobody told us about. In a
    /// fresh zone that is all of them; after a hand-over only those the last authority left
    /// without ever sending them (it was gone before its first snapshot), or, offline after a
    /// lost connection, those too far away to have been sent.
    pub(super) fn enc_roll_elites(&mut self, s: &mut Session) {
        // (Nobody told us of any: a fresh zone. Those of one handed over are what they are.)
        if s.enemies.values().all(|e| !e.bind().known) {
            self.rare_afresh(s);
        }
        let ids: Vec<EntityId> = s
            .enemies
            .iter()
            .filter(|(_, e)| !e.bind().known)
            .map(|(id, _)| *id)
            .collect();
        // (Also with nothing left to roll: whoever comes after us must find a seed. A lodging has
        // no foes and needs none.)
        if !s.enemies.is_empty() {
            Self::enc_zone_elite_seed(s);
        }
        let mut n = 0;
        for id in ids {
            self.enc_on_respawn(s, id);
            // (Sleeping minions, event creatures and the zone's mini-boss have nothing to roll.)
            let e = s.enemies[&id].bind();
            n += usize::from(
                !e.brain().summon_only && !crate::logic::enemy_ai::champion::is(e.brain()),
            );
        }
        Self::enc_log_elites(s, &format!("we run it, {n} rolled"));
    }

    /// One line with the zone's elites as this client has them (the smoke stages compare it
    /// between clients).
    pub(super) fn enc_log_elites(s: &Session, how: &str) {
        let list: Vec<String> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().elite().is_elite())
            .map(|(id, e)| format!("{}:{}", id.0, e.bind().elite().label()))
            .collect();
        godot_print!(
            "[enemies] elites in {}: [{}] seed={} ({how})",
            s.zone.zone_id,
            list.join(" "),
            s.enc
                .zone_elite_seed
                .map_or("none".to_owned(), |n| format!("{n:08x}"))
        );
    }

    /// An enemy died (authority): volatile blast, boss clean-up.
    pub(super) fn enc_on_kill(&mut self, s: &mut Session, eid: EntityId) {
        // The relay's copy of the zone hears of it now, not with the next full snapshot up to a
        // second later: we may walk out before that, and the fallen must stay down.
        s.entity_sends = 0;
        s.entity_timer = super::ENTITY_RATE;
        self.wev_authority_kill(s, eid);
        let Some(e) = s.enemies.get(&eid) else {
            return;
        };
        let (elite, center, boss) = {
            let e = e.bind();
            (e.elite(), e.center(), e.is_boss())
        };
        // Volatile elites, and every foe under the Sounding's Volatile Deep.
        if elite == Elite::Volatile || (Self::room_scaling(s).volatile && !boss) {
            let kind = crate::logic::enemy_ai::projectile_id("blast");
            let fuse = catalog().elite.blast_delay;
            self.enc_fire(s, eid, kind, center, V2::ZERO, fuse);
        }
        if boss {
            Self::enc_clear_minions(s);
        }
    }

    /// Puts the boss's living minions back to sleep, without rewards (authority): when it falls
    /// and when the fight resets, so a new attempt never starts against the last one's helpers. (A
    /// world event's creatures are nobody's helpers, though they are woken the same way.)
    pub(super) fn enc_clear_minions(s: &mut Session) {
        let minions: Vec<EntityId> = s
            .enemies
            .iter()
            .filter(|(_, e)| {
                let e = e.bind();
                e.brain().summon_only && e.alive() && !super::coop_event::is_pool_id(e.id)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in minions {
            if let Some(m) = s.enemies.get_mut(&id) {
                m.bind_mut().despawn();
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Every client
    // -----------------------------------------------------------------------------------------

    /// Network events of the enemy roster.
    pub(super) fn enc_handle_event(&mut self, s: &mut Session, from: PlayerId, event: GameEvent) {
        match event {
            GameEvent::EnemyTelegraph {
                entity,
                attack,
                secs,
                ..
            } => {
                if s.is_authority() {
                    return;
                }
                if let Some(e) = s.enemies.get_mut(&entity) {
                    e.bind_mut().telegraph(secs);
                }
                Self::enc_telegraph_sound(s, entity, AttackId::from_u8(attack));
            }
            GameEvent::ProjectileFired {
                seq,
                owner,
                kind,
                pos,
                vel,
                delay,
            } => {
                let damage = Self::enc_shot_damage(s, owner, kind);
                let level = s.level.clone();
                s.enc.shots.spawn(
                    (from, seq),
                    owner,
                    kind,
                    V2::from_arr(pos),
                    V2::from_arr(vel),
                    delay,
                    damage,
                    &level,
                );
            }
            GameEvent::ProjectileGone { by, seq, struck } => {
                let of = s.enc.shots.get(&(by, seq)).map(|x| (x.owner, x.p.kind));
                if let Some((owner, kind)) = of.filter(|_| struck) {
                    Self::minis_shot_struck(s, owner, kind);
                }
                if let Some(at) = s.enc.shots.remove(&(by, seq))
                    && struck
                {
                    s.combat
                        .fx
                        .bind_mut()
                        .hit_spark(at, V2::new(0.0, -60.0), false);
                    audio::play_at(ev::CLANK, at);
                }
            }
            GameEvent::EnemyCue { entity, cue, arg } => {
                if let Some(c) = Cue::from_u8(cue) {
                    self.enc_cue(s, entity, c, arg);
                }
            }
            _ => {}
        }
    }

    /// A fight moment, on every client (local on the authority, `EnemyCue` elsewhere).
    fn enc_cue(&mut self, s: &mut Session, eid: EntityId, cue: Cue, arg: u8) {
        let Some(e) = s.enemies.get(&eid) else {
            return;
        };
        let (mini, feet, name, roar) = {
            let e = e.bind();
            let d = e.brain().def;
            (
                d.is_mini(),
                e.feet(),
                d.name.clone(),
                d.sounds
                    .roar
                    .clone()
                    .unwrap_or_else(|| ev::BOSS_ROAR.to_owned()),
            )
        };
        godot_print!("[boss] {} {arg} e={} ({name})", cue_name(cue), eid.0);
        match cue {
            // Only those near it notice a mini-boss wake, reel or settle; nobody else is in this
            // fight.
            Cue::Intro | Cue::Reset | Cue::Stagger if mini && !Self::mini_near(s, eid) => {}
            Cue::Intro => {
                if mini {
                    // ("... wakes": the caption is its sound's, `logic/sounds.rs`.)
                    audio::play_at(&roar, feet);
                } else {
                    audio::play_untold(&roar, Some(feet));
                    crate::nodes::captions::roar(&name, feet);
                }
                s.combat
                    .camera
                    .bind_mut()
                    .add_trauma(if mini { 0.4 } else { 0.7 });
                s.enc.hud.banner(&name.to_uppercase(), 3.0);
            }
            Cue::Phase => {
                audio::play_untold(&roar, Some(feet));
                crate::nodes::captions::roar(&name, feet);
                s.combat.camera.bind_mut().add_trauma(0.6);
                let text = match arg {
                    2 => format!("{} burns brighter!", the_name(&name, true)),
                    _ => format!("{} is desperate!", the_name(&name, true)),
                };
                s.enc.hud.banner(&text, 2.5);
            }
            Cue::Stagger => {
                s.combat.camera.bind_mut().add_trauma(0.35);
                audio::play_at(ev::CLANK, feet);
                s.toast(if mini {
                    // (Its name as it is: not every one of them is a "the".)
                    format!("{name} is wide open - strike now!")
                } else {
                    format!("{} staggers - strike now!", the_name(&name, true))
                });
            }
            Cue::Summon => {
                audio::play_at(ev::ENEMY_SPAWNED, feet);
            }
            Cue::Reset if mini => {
                let text = format!("{name} settles down again.");
                s.enc.hud.banner(&text, 2.5);
            }
            Cue::Reset => {
                s.enc
                    .hud
                    .banner(&format!("{} slumbers again...", the_name(&name, true)), 2.5);
            }
            Cue::WallStun => {
                s.combat.camera.bind_mut().add_trauma(0.3);
                audio::play_at(ev::CLANK, feet);
            }
        }
    }

    /// A slash met a projectile (local player). Returns true if it connected.
    pub(super) fn enc_strike(&mut self, s: &mut Session, eid: EntityId, dir: AttackDir) -> bool {
        let Some(key) = s.enc.shots.key_for(eid) else {
            return false;
        };
        let window = s.combat.tuning.combat.parry_window * prefs::timing();
        let age = s.player.bind().swing_age().unwrap_or(f32::MAX);
        let Some(shot) = s.enc.shots.get(&key) else {
            return false;
        };
        let (pos, owner, kind) = (shot.p.pos, shot.owner, shot.p.kind);
        s.enc.shots.remove(&key);
        Self::minis_shot_struck(s, owner, kind);
        s.send(ClientMsg::Event(GameEvent::ProjectileGone {
            by: key.0,
            seq: key.1,
            struck: true,
        }));
        audio::play(ev::HIT);
        if dir == AttackDir::Down {
            audio::play(ev::POGO);
        }
        s.combat
            .fx
            .bind_mut()
            .hit_spark(pos, V2::new(0.0, -80.0), false);
        s.combat.last_fight_t = s.time;
        godot_print!("[combat] struck down a projectile ({dir:?})");
        if age <= window && dir != AttackDir::Down {
            // Deflect: back at whoever threw it.
            let toward = s
                .enemies
                .get(&owner)
                .filter(|e| e.bind().alive())
                .map(|e| e.bind().center());
            let def = crate::logic::enemy_ai::projectile_def(kind);
            let Some(def) = def else {
                return true;
            };
            let mut p = crate::logic::projectile::Projectile::new(def, pos, V2::ZERO, 0.0);
            let facing = f32::from(s.player.bind().facing());
            p.vel = V2::new(facing * 200.0, -60.0);
            p.deflect(toward);
            s.enc.shot_seq = s.enc.shot_seq.wrapping_add(1);
            let seq = s.enc.shot_seq;
            let me = s.me();
            let fk = kind | FRIENDLY_BIT;
            let level = s.level.clone();
            s.enc
                .shots
                .spawn((me, seq), PLAYER_OWNED, fk, pos, p.vel, 0.0, 0, &level);
            if let Some(sh) = s.enc.shots.get_mut(&(me, seq)) {
                sh.mine = true;
                sh.p.gravity = p.gravity;
                sh.p.life = p.life;
            }
            s.send(ClientMsg::Event(GameEvent::ProjectileFired {
                seq,
                owner: PLAYER_OWNED,
                kind: fk,
                pos: pos.arr(),
                vel: p.vel.arr(),
                delay: 0.0,
            }));
            audio::play(ev::CLANK);
            s.combat.camera.bind_mut().add_trauma(0.2);
            godot_print!("[combat] deflected a projectile");
            let x = crate::logic::skills::skills().xp.deflect;
            s.skills.trainer.acrobatics(x);
            self.deeds_deflected(s, seq, owner);
        }
        true
    }

    /// One of our shots met a strikable projectile: it is gone (no deflecting from afar).
    pub(super) fn enc_shoot_down(&mut self, s: &mut Session, eid: EntityId) -> bool {
        let Some(key) = s.enc.shots.key_for(eid) else {
            return false;
        };
        let of = s.enc.shots.get(&key).map(|x| (x.owner, x.p.kind));
        let Some(pos) = s.enc.shots.remove(&key) else {
            return false;
        };
        if let Some((owner, kind)) = of {
            Self::minis_shot_struck(s, owner, kind);
        }
        s.send(ClientMsg::Event(GameEvent::ProjectileGone {
            by: key.0,
            seq: key.1,
            struck: true,
        }));
        s.combat
            .fx
            .bind_mut()
            .hit_spark(pos, V2::new(0.0, -80.0), false);
        s.combat.last_fight_t = s.time;
        godot_print!("[combat] shot down a projectile");
        true
    }

    /// Per tick on every client: projectiles, boss HUD/music/gate, late-join log.
    pub(super) fn enc_tick(&mut self, s: &mut Session, dt: f32) {
        // Flights.
        let level = s.level.clone();
        // Closed gates stop shots like walls (a sealed arena's shockwaves stay inside it).
        let gates = s
            .zone
            .props
            .as_ref()
            .map(|p| p.closed_gate_rects())
            .unwrap_or_default();
        let solids: std::borrow::Cow<[crate::logic::math::Rect]> = if gates.is_empty() {
            std::borrow::Cow::Borrowed(&level.solids)
        } else {
            std::borrow::Cow::Owned([level.solids.as_slice(), &gates].concat())
        };
        for (_, at, step, kind) in s.enc.shots.step(dt, &solids) {
            if step == crate::logic::projectile::Step::HitSolid {
                let mut fx = s.combat.fx.bind_mut();
                fx.shot_end(at, kind & FRIENDLY_BIT != 0);
                drop(fx);
                let def = crate::logic::enemy_ai::projectile_def(kind & !FRIENDLY_BIT);
                if let Some(sound) = def.and_then(|d| d.impact_sound.as_deref()) {
                    audio::play_at(sound, at);
                }
                // Lit barnacles burst.
                if let Some(d) =
                    def.filter(|d| matches!(d.key.as_str(), "barnacle" | "counterweight"))
                {
                    s.combat
                        .fx
                        .bind_mut()
                        .shot_burst(at, d.sprite.as_deref().unwrap_or_default());
                }
            }
        }
        // Hostile projectiles vs our character (victim-authoritative).
        if s.combat.vitals.is_alive() && s.player.bind().alive() {
            let hb = s.player.bind().hurtbox();
            for (key, dmg, from_x, owner, pierce) in s.enc.shots.hits_on(&hb) {
                let small = s.enc.shots.get(&key).is_some_and(|x| x.p.strikable);
                if small && self.named_rings_off(s, from_x) {
                    s.enc.shots.remove(&key);
                    s.send(ClientMsg::Event(GameEvent::ProjectileGone {
                        by: key.0,
                        seq: key.1,
                        struck: true,
                    }));
                    continue;
                }
                let players = s.combat.scale_players.max(1);
                let raw = scaled_damage(dmg, players, &s.combat.tuning.coop);
                let pdef = s
                    .enc
                    .shots
                    .get(&key)
                    .and_then(|sh| crate::logic::enemy_ai::projectile_def(sh.p.kind & 0x7f));
                let kind = pdef.map(|d| d.key.clone());
                let (pull, knock) = pdef.map_or((false, 1.0), |d| (d.pull, d.knock));
                s.combat.hurt_cause = pdef.map_or("shot", |d| d.key.as_str());
                let landed =
                    self.combat_damage_player_knock(s, raw, from_x, Some(owner), 1.2 * knock);
                if landed && let Some(k) = kind {
                    self.kit_hurt_by(s, &k, raw);
                }
                // A grappler's hook reels us toward whoever threw it.
                if landed
                    && pull
                    && let Some(src) = s.enemies.get(&owner).map(|e| e.bind().feet())
                {
                    s.player.bind_mut().reel_toward(src);
                }
                if landed && !pierce {
                    s.enc.shots.remove(&key);
                    s.send(ClientMsg::Event(GameEvent::ProjectileGone {
                        by: key.0,
                        seq: key.1,
                        struck: false,
                    }));
                }
            }
        }
        // Our deflected shots vs enemies.
        let boxes: Vec<(EntityId, crate::logic::math::Rect)> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().brain().touchable())
            .map(|(id, e)| (*id, e.bind().hurtbox()))
            .collect();
        for (key, eid, vel) in s.enc.shots.friendly_hits(&boxes) {
            let (dmg, _, crit) = self.roll_hit(s);
            let mul = s.combat.tuning.combat.parry_damage_mul;
            let dmg = self.test_hit_mul(((dmg as f32) * mul).round() as i32);
            let knock = vel.normalized() * 150.0;
            let seq = Self::next_hit_seq(s);
            if let Some(e) = s.enemies.get_mut(&eid) {
                let mut e = e.bind_mut();
                e.flash();
                let center = e.center();
                drop(e);
                s.combat.fx.bind_mut().hit_spark(center, knock, crit);
            }
            let own = key.0 == s.me() && self.deeds_was_theirs(key.1, eid);
            self.challenges_mark_returned(eid, own);
            self.send_enemy_hit(s, seq, eid, dmg, crit, knock);
            s.enc.shots.remove(&key);
            s.send(ClientMsg::Event(GameEvent::ProjectileGone {
                by: key.0,
                seq: key.1,
                struck: true,
            }));
        }
        self.enc_beam_tick(s);
        Self::enc_live_cues(s);
        let flooded = self.enc_boss_flood(s) > 0.5;
        if flooded != s.enc.flooded {
            s.enc.flooded = flooded;
            godot_print!(
                "[boss] the harbour {}",
                if flooded { "floods" } else { "drains" }
            );
        }
        let tilt = self.enc_boss_tilt(s).filter(|t| t.amount.abs() > 0.5);
        if tilt.is_some() != s.enc.tipped {
            s.enc.tipped = tilt.is_some();
            match tilt {
                Some(t) => godot_print!(
                    "[boss] the balance tips: {} of x={:.0} is heavy",
                    if t.amount > 0.0 { "right" } else { "left" },
                    t.x
                ),
                None => godot_print!("[boss] the balance is level"),
            }
        }
        self.enc_boss_tick(s, dt);
    }

    fn enc_boss_tick(&mut self, s: &mut Session, dt: f32) {
        let boss = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().is_boss())
            // (A spawned one, developer tools, only while the zone's own doesn't fight.)
            .min_by_key(|(id, e)| (!e.bind().brain().fight_active(), **id))
            .map(|(id, e)| (*id, e.clone()));
        let Some((bid, boss)) = boss else {
            if let Some((n, hp, max, ph, phs)) = super::ui_tour::fake(|f| f.boss.clone()) {
                if phs == 0 {
                    let top = super::ui_tour::fake(|f| f.boss_top);
                    let top = top.then(|| Self::bar_under(s)).flatten();
                    s.enc.hud.set_mini(Some((n.as_str(), hp, max)), top, dt);
                } else {
                    s.enc.hud.set(Some((n.as_str(), hp, max, ph, phs)), dt);
                }
            } else {
                self.mini_bar(s, dt);
            }
            return;
        };
        let (active, hp, max_hp, phase, name, phases, track) = {
            let e = boss.bind();
            let b = e.brain();
            (
                b.fight_active(),
                b.hp,
                b.max_hp,
                b.phase,
                b.def.name.clone(),
                b.def.ai.boss.phase_thresholds.len() as u8 + 1,
                // Each boss has its own theme.
                match b.def.ai.boss.style.as_str() {
                    "wraith" => Track::Boss2,
                    "sough" => Track::Boss3,
                    "beacon" => Track::Boss4,
                    "scales" => Track::Boss5,
                    _ => Track::Boss,
                },
            )
        };
        if active != s.enc.boss_active {
            s.enc.boss_active = active;
            if active {
                audio::music(Some(track));
            } else {
                audio::music(Some(Track::Explore));
                s.enc.logged_state = false;
            }
        }
        if active && !s.enc.logged_state {
            s.enc.logged_state = true;
            godot_print!(
                "[boss] fight state e={} phase={phase} hp={hp}/{max_hp} auth={}",
                bid.0,
                if s.is_authority() { "me" } else { "other" }
            );
        }
        if active {
            let show = Some((name.as_str(), hp, max_hp, phase, phases));
            s.enc.hud.set(show, dt);
        } else {
            self.mini_bar(s, dt);
        }

        // The authority keeps the arena gate in step with the fight (shared prop state).
        if s.is_authority() {
            let gates: Vec<String> = s
                .zone
                .props
                .as_ref()
                .map(|p| p.boss_gates().into_iter().map(|(id, _)| id).collect())
                .unwrap_or_default();
            // (Only for its own boss: a spawned one, developer tools, may stand anywhere.)
            let sealed = s.enemies.iter().any(|(id, e)| {
                let e = e.bind();
                e.is_boss() && !super::dev::is_dev_enemy(*id) && e.brain().fight_active()
            });
            let want = if sealed { 2 } else { 1 };
            if !gates.is_empty() && s.enc.gate_sent != Some(want) {
                s.enc.gate_sent = Some(want);
                self.enc_set_gate(s, sealed);
                for id in gates {
                    s.send(ClientMsg::Event(GameEvent::PropChanged { id, state: want }));
                }
            }
        }
    }

    /// Seals / opens the arena gate locally. Sealing pulls a living player standing outside it
    /// into the arena (late joiners arrive at the entrance).
    pub(super) fn enc_set_gate(&mut self, s: &mut Session, sealed: bool) {
        let Some(props) = &mut s.zone.props else {
            return;
        };
        if !props.set_boss_gates(sealed) {
            return;
        }
        let gates = props.boss_gates();
        godot_print!(
            "[boss] arena gate {}",
            if sealed { "sealed" } else { "opened" }
        );
        let what = if sealed {
            "the arena's gate shuts"
        } else {
            "the arena's gate opens"
        };
        audio::play_untold(ev::CHEST, None);
        crate::nodes::captions::always(what, None, crate::logic::sounds::Rank::Main);
        if !sealed {
            return;
        }
        let home = s
            .enemies
            .iter()
            .find(|(id, e)| e.bind().is_boss() && !super::dev::is_dev_enemy(**id))
            .map(|(_, e)| e.bind().brain().home);
        let (Some(home), Some((_, gate))) = (home, gates.first().cloned()) else {
            return;
        };
        let inside = if home.x < gate.x { -1.0 } else { 1.0 };
        let feet = s.player.bind().feet();
        let alive = s.player.bind().alive();
        if alive && (feet.x - gate.x) * inside < 0.0 {
            let to = V2::new(gate.x + inside * 30.0, gate.y);
            s.player.bind_mut().teleport(to);
            s.combat.camera.bind_mut().snap(to);
            let mut fx = s.combat.fx.bind_mut();
            fx.play("ability_wisp_step", "arrive", to, inside);
            drop(fx);
            s.toast("The arena seals - you are drawn inside");
            godot_print!("[boss] pulled into the arena");
        }
    }

    /// XP and loot for a kill, on every client (`EntityDied` / the authority's own kill):
    /// through the economy hooks with the kind, level and elite flag; bosses burst extra loot,
    /// mark the defeat in the character save and give a first-kill reward.
    pub(super) fn enc_kill_rewards(&mut self, s: &mut Session, eid: EntityId, xp: u32, pos: V2) {
        // One reward per death: a duplicate report of the same kill within a few seconds
        // would count it twice. (One that came back since is forgotten: `combat.rs`.)
        let now = s.time;
        s.combat
            .rewarded
            .retain(|_, t| now - *t < DUPLICATE_DEATH_SECS);
        if s.combat.rewarded.insert(eid, now).is_some() {
            godot_print!("[combat] duplicate death of e={} ignored", eid.0);
            return;
        }
        // World events: our contribution (before the kill's XP split forgets who hit it).
        self.wev_on_kill(s, eid);
        self.trials_on_kill(s, eid);
        self.challenges_kill(s, eid);
        let info = s.enemies.get(&eid).map(|e| {
            let e = e.bind();
            (
                e.kind_key(),
                e.kind_level(),
                e.elite().is_elite(),
                e.loot_rolls(),
                // (Beating a spawned boss, developer tools, isn't beating the arena's.)
                e.is_boss() && !super::dev::is_dev_enemy(eid),
                e.brain().def.name.clone(),
                e.brain().summon_only,
            )
        });
        let xp = match s.enemies.get(&eid) {
            Some(e) => inbound::foe_xp(xp, e.bind().xp()),
            // Whoever runs this zone says that something died which was never here.
            None if !super::dev::is_dev_enemy(eid) => {
                godot_print!("[combat] death of an unknown e={} ignored", eid.0);
                return;
            }
            None => xp,
        };
        let Some((kind, level, elite, rolls, boss, name, summoned)) = info else {
            self.grant_kill_rewards_for(s, Some(eid), xp, None, 1, false, pos);
            return;
        };
        // (What it leaves is never above the usual world's best, however dark this one is.)
        let level = if crate::logic::dusk::reaches(&s.zone.zone_id) {
            crate::logic::dusk::loot_cap(level)
        } else {
            level
        };
        if !super::dev::is_dev_enemy(eid) {
            let what = s.enemies.get(&eid).map(|e| e.bind().elite());
            self.named_foe_fell(s, what.unwrap_or_default(), pos);
        }
        if self.mini_kill(s, eid, pos) {
            return;
        }
        self.grant_kill_rewards_for(s, Some(eid), xp, Some(kind), level, elite, pos);
        // Quests: every kill in the zone counts for everyone here.
        s.quests.push(crate::logic::quests::QuestEvent::Kill {
            kind: kind.to_owned(),
            elite,
            boss,
        });
        if !boss && !summoned {
            s.quests.fallen.insert(kind);
        }
        let named = !super::dev::is_dev_enemy(eid);
        if !boss && !summoned && named {
            self.named_after_kill(s, kind, elite, pos);
        }
        // Extra loot rolls (bosses, heavy kinds): same tables, no extra bounty/compendium count.
        for i in 1..rolls {
            let mut ctx = Self::kill_ctx(s, pos);
            ctx.kind = Some(kind);
            ctx.elite = elite;
            let drops = roll_kill_in(&mut s.rng, level, self.character.combat_level(), &ctx);
            let at = pos + V2::new(((i % 5) as f32 - 2.0) * 6.0, -4.0);
            self.spawn_drops(s, at, drops, 0.15 + 0.08 * i as f32);
        }
        if !boss {
            return;
        }
        let first = self.character.record_boss_defeat(kind);
        godot_print!("[boss] victory over {kind} e={} first={first}", eid.0);
        s.enc.hud.banner("VICTORY", 4.0);
        audio::play(ev::LEVEL_UP);
        s.combat.camera.bind_mut().add_trauma(0.8);
        if first {
            let item = roll_equipment(&mut s.rng, level, Rarity::Epic, 40);
            let coins = 60 * u32::from(level.max(1));
            let drops = vec![Drop::Item(item), Drop::Coins(coins)];
            self.spawn_drops(s, pos + V2::new(0.0, -10.0), drops, 0.6);
            s.toast(format!(
                "First victory over {}! A rare spoil awaits.",
                the_name(&name, false)
            ));
            Self::dusk_story_over(s, kind);
        } else {
            s.toast(format!("{} falls again.", the_name(&name, true)));
        }
        // (Last: a piece's name takes the banner's place.)
        if named {
            self.named_after_kill(s, kind, elite, pos);
        }
        self.save_character();
    }

    /// We left the zone: its projectiles and fight belong to it.
    pub(super) fn enc_zone_reset(&mut self, s: &mut Session) {
        s.enc.shots.clear();
        self.deeds_zone_reset();
        self.minis_zone_reset(s);
        s.enc.gate_sent = None;
        s.enc.logged_state = false;
        s.enc.mini_seen = None;
        s.enc.beam_live = false;
        s.enc.beam_hit = false;
        s.enc.flooded = false;
        s.enc.tipped = false;
        for (_, mut l) in std::mem::take(&mut s.enc.threads) {
            l.queue_free();
        }
        if s.enc.boss_active {
            s.enc.boss_active = false;
            audio::music(Some(Track::Explore));
        }
    }
}
