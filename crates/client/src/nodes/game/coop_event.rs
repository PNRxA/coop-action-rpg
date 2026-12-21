//! World events in play (rules and schedule: `logic/world_events.rs`; design: docs/COOP.md).
//!
//! - Every client reads the same schedule from the server's clock and announces the next
//!   event itself ("in a minute", "has begun", where), and shows a tracker line.
//! - Zones that can host the Vigil / Hunt get a pool of dormant extra copies of their own
//!   creatures (ids [`POOL_BASE`]..), built identically on every client, so the authority can
//!   wake them like boss minions and every puppet, late joiner and new authority already
//!   has them.
//! - The zone's authority runs the event (waves, the elite, progress) and sends
//!   `WorldEventState` every couple of seconds and on every change; gathering progress
//!   (Glowfall) comes from each gatherer as `WorldEventPoints`.
//! - Each player tracks their own contribution and pays themselves at the end.
//!
//! Test hook `--world-event=<kind>[@zone][:period]` (see `ScheduleCfg::from_flag`).

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId};
use godot::classes::{CanvasLayer, Label, Os};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::{Archetype, Elite};
use crate::logic::math::V2;
use crate::logic::world_events::{
    self as we, Contribution, EventKind, POOL_BASE, POOL_SIZE, Progress, ScheduleCfg, When,
};
use crate::nodes::audio;
use crate::nodes::enemy::{EnemyNode, SpawnInfo};
use crate::nodes::theme;

/// The authority repeats the event state this often (late joiners, a new authority).
const STATE_EVERY: f32 = 2.0;
/// Between two vigil spawns.
const SPAWN_EVERY: f32 = 1.2;

struct Active {
    slot: u64,
    kind: EventKind,
    progress: Progress,
    mine: Contribution,
    finished: bool,
    state_t: f32,
    spawn_t: f32,
    next_pool: u32,
    glowfall: bool,
    /// Heard any state from an authority (or are one).
    synced: bool,
}

pub(super) struct EventSession {
    tracker: Gd<Label>,
    cfg: ScheduleCfg,
    /// (slot, stage) last announced: 1 = soon, 2 = begun.
    announced: (u64, u8),
    active: Option<Active>,
    /// Zone the pool was built for.
    pool_zone: Option<String>,
    /// Finished events (slot) so a re-entry doesn't pay twice.
    paid: Vec<u64>,
    log_t: f32,
}

impl EventSession {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let cfg = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .find_map(|a| {
                a.to_string()
                    .strip_prefix("--world-event=")
                    .and_then(ScheduleCfg::from_flag)
            })
            .unwrap_or_default();
        let mut tracker = Label::new_alloc();
        tracker.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        tracker.add_theme_color_override("font_color", Color::from_rgba8(255, 214, 140, 255));
        tracker.add_theme_color_override("font_outline_color", Color::from_rgba8(0, 0, 0, 255));
        tracker.add_theme_constant_override("outline_size", 3);
        tracker.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        tracker.set_position(Vector2::new(170.0, 18.0));
        tracker.set_size(Vector2::new(300.0, 10.0));
        tracker.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        layer.add_child(&tracker);
        Self {
            tracker,
            cfg,
            announced: (u64::MAX, 0),
            active: None,
            pool_zone: None,
            paid: Vec::new(),
            log_t: 0.0,
        }
    }
}

fn fmt_secs(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

fn is_pool(eid: EntityId) -> bool {
    (POOL_BASE..POOL_BASE + POOL_SIZE).contains(&eid.0)
}

/// A world event's dormant pool creature (summoners must never wake these).
pub(super) fn is_pool_id(eid: EntityId) -> bool {
    is_pool(eid)
}

fn zone_name(s: &Session, id: &str) -> String {
    s.zone
        .world
        .zone(id)
        .map_or_else(|| id.to_owned(), |z| z.name.clone())
}

impl Game {
    /// Builds the zone's dormant event pool (from `enter_zone`, every client the same).
    pub(super) fn wev_build_pool(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        let zone = s.zone.zone().clone();
        let hosts = EventKind::Vigil.zones().contains(&zone.id.as_str())
            || EventKind::Hunt.zones().contains(&zone.id.as_str());
        s.coop.wev.pool_zone = None;
        if !hosts {
            return;
        }
        let level = crate::logic::balance::balance().zone_level(&zone.id);
        // The zone's own ground / air creatures (not ceiling hangers, burrowers or minions).
        let homes: Vec<(u16, V2)> = zone
            .enemy_spawners()
            .into_iter()
            .filter(|(sp, _)| !sp.summon)
            .filter_map(|(sp, home)| {
                let id = crate::nodes::sheet_sprite::enemy_kind_id(&sp.kind)?;
                let def = crate::logic::enemy_ai::enemy_def(id);
                (!def.is_boss()
                    && !matches!(
                        def.archetype,
                        Archetype::Dropper | Archetype::Burrower | Archetype::Summoner
                    ))
                .then_some((id, home))
            })
            .collect();
        if homes.is_empty() {
            return;
        }
        let w = zone.pixel_size().x;
        for i in 0..POOL_SIZE {
            let (kind, home) = homes[i as usize % homes.len()];
            let home = home + V2::new(((i / homes.len() as u32) as f32 - 1.0) * 14.0, 0.0);
            let mut e = EnemyNode::new_alloc();
            root.add_child(&e);
            let eid = EntityId(POOL_BASE + i);
            e.bind_mut().setup(
                eid,
                kind,
                home,
                SpawnInfo {
                    level,
                    ceiling: None,
                    forced_elite: false,
                    summon_only: true,
                },
            );
            e.bind_mut().set_bounds(16.0, w - 16.0);
            s.enemies.insert(eid, e);
        }
        s.coop.wev.pool_zone = Some(zone.id.clone());
    }

    /// Per tick: schedule, announcements, tracker, running the event in our zone.
    pub(super) fn wev_tick(&mut self, s: &mut Session, dt: f32) {
        let now = super::econ::server_now();
        let ev = we::current_or_next(now, &s.coop.wev.cfg);
        let when = ev.when(now, &s.coop.wev.cfg);
        let zname = zone_name(s, &ev.zone);
        // Announcements (everyone in every zone).
        let stage = match when {
            When::Soon(_) => 1,
            When::Running(_) => 2,
            _ => 0,
        };
        if stage > 0 && s.coop.wev.announced != (ev.slot, stage) {
            let first = s.coop.wev.announced.0 != ev.slot || s.coop.wev.announced.1 < stage;
            s.coop.wev.announced = (ev.slot, stage);
            if first {
                let text = match when {
                    When::Soon(secs) => {
                        format!("World event: {} in {zname} in {secs} s", ev.kind.name())
                    }
                    _ => format!(
                        "World event: {} has begun in {zname}! Anyone can join",
                        ev.kind.name()
                    ),
                };
                godot_print!(
                    "[event] announce slot={} kind={} zone={} stage={stage}",
                    ev.slot,
                    ev.kind.id(),
                    ev.zone
                );
                s.toast(text);
                audio::play("quest_accepted");
            }
        }
        let here = ev.zone == s.zone.zone_id && s.coop.wev.pool_zone.is_some()
            || (ev.zone == s.zone.zone_id && ev.kind == EventKind::Rush);
        let running = matches!(when, When::Running(_));
        // Start / continue / end our part.
        if running && here && !s.coop.wev.paid.contains(&ev.slot) {
            let players = s.remotes.len() as u32 + 1;
            let fresh = s.coop.wev.active.as_ref().is_none_or(|a| a.slot != ev.slot);
            if fresh {
                godot_print!(
                    "[event] joined slot={} kind={} zone={} players={players} t+{}s",
                    ev.slot,
                    ev.kind.id(),
                    ev.zone,
                    ev.elapsed(now)
                );
                s.coop.wev.active = Some(Active {
                    slot: ev.slot,
                    kind: ev.kind,
                    progress: Progress::new(ev.kind, players),
                    mine: Contribution::default(),
                    finished: false,
                    state_t: STATE_EVERY,
                    spawn_t: 0.0,
                    next_pool: 0,
                    glowfall: false,
                    synced: s.is_authority(),
                });
            }
            if let Some(a) = &mut s.coop.wev.active {
                a.mine.tick(dt);
            }
            if ev.kind == EventKind::Rush && s.coop.wev.active.as_ref().is_some_and(|a| !a.glowfall)
            {
                if let Some(a) = &mut s.coop.wev.active {
                    a.glowfall = true;
                }
                self.prof_glowfall(s, true);
                godot_print!("[event] glowfall: nodes replenished and rich");
            }
            if s.is_authority() {
                self.wev_authority(s, dt, players);
            }
        } else if let Some(a) = &s.coop.wev.active {
            // Time ran out, or we left the zone.
            let over = a.slot != ev.slot || !running;
            if over || !here {
                let slot = a.slot;
                let finished = a.finished;
                if over && !finished {
                    self.wev_finish(s, "time");
                }
                if s.coop.wev.active.as_ref().is_some_and(|a| a.glowfall) {
                    self.prof_glowfall(s, false);
                }
                if !over {
                    godot_print!("[event] left the event zone (slot={slot})");
                }
                s.coop.wev.active = None;
            }
        }
        // The authority puts away event creatures when no event runs here.
        if s.is_authority() && s.coop.wev.active.as_ref().is_none_or(|a| a.finished) {
            let alive: Vec<EntityId> = s
                .enemies
                .iter()
                .filter(|(id, e)| is_pool(**id) && e.bind().alive())
                .map(|(id, _)| *id)
                .collect();
            for id in alive {
                if let Some(e) = s.enemies.get_mut(&id) {
                    e.bind_mut().despawn();
                }
            }
        }
        // Tracker line.
        let text = match (&s.coop.wev.active, when) {
            (Some(a), When::Running(left)) if !a.finished => format!(
                "{}: {} {}/{}  {}",
                a.kind.name(),
                a.kind.goal_text(),
                a.progress.progress,
                a.progress.goal,
                fmt_secs(left)
            ),
            (Some(a), _) if a.finished => format!("{}: complete!", a.kind.name()),
            (None, When::Running(left)) if !s.coop.wev.paid.contains(&ev.slot) => {
                format!("{} in {zname}: {} left", ev.kind.name(), fmt_secs(left))
            }
            (_, When::Soon(secs)) => format!("{} in {zname} in {secs} s", ev.kind.name()),
            _ => String::new(),
        };
        if s.coop.wev.tracker.get_text() != text.as_str() {
            s.coop.wev.tracker.set_text(&text);
        }
        s.coop.wev.log_t += dt;
        if s.coop.wev.log_t >= 5.0 {
            s.coop.wev.log_t = 0.0;
            if let Some(a) = &s.coop.wev.active {
                godot_print!(
                    "[event] status slot={} {}/{} participants={} points={:.0} present={:.0}s auth={}",
                    a.slot,
                    a.progress.progress,
                    a.progress.goal,
                    a.progress.participants,
                    a.mine.points,
                    a.mine.present,
                    s.is_authority()
                );
            }
        }
    }

    /// The authority runs the event: scaling, spawns, the hunt elite, sharing the state.
    fn wev_authority(&mut self, s: &mut Session, dt: f32, players: u32) {
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished {
            return;
        }
        let before = a.progress;
        a.progress.grow(a.kind, players);
        a.synced = true;
        let kind = a.kind;
        let want = kind.concurrent(a.progress.participants);
        let pool: Vec<EntityId> = (0..POOL_SIZE)
            .map(|i| EntityId(POOL_BASE + i))
            .filter(|id| s.enemies.contains_key(id))
            .collect();
        let alive = pool
            .iter()
            .filter(|id| s.enemies.get(id).is_some_and(|e| e.bind().alive()))
            .count() as u32;
        a.spawn_t -= dt;
        let left = a.progress.goal.saturating_sub(a.progress.progress);
        let spawn = match kind {
            EventKind::Vigil => alive < want && alive < left && a.spawn_t <= 0.0,
            EventKind::Hunt => alive < want && a.spawn_t <= 0.0,
            EventKind::Rush => false,
        };
        if spawn && !pool.is_empty() {
            a.spawn_t = SPAWN_EVERY;
            // Next dormant one, round robin (so they come from all over the zone).
            let n = pool.len() as u32;
            let pick = (0..n)
                .map(|k| pool[((a.next_pool + k) % n) as usize])
                .find(|id| s.enemies.get(id).is_some_and(|e| !e.bind().alive()));
            if let Some(id) = pick {
                a.next_pool = (id.0 - POOL_BASE + 1) % n;
                if let Some(e) = s.enemies.get_mut(&id) {
                    let home = e.bind().brain().home;
                    e.bind_mut().activate(home);
                    let feet = e.bind().feet();
                    s.combat.fx.bind_mut().sparkle(feet);
                    audio::play_at(crate::logic::audio::ev::ENEMY_SPAWNED, feet);
                }
                godot_print!("[event] spawned e={}", id.0);
            }
        }
        // The hunt's quarry: the first pool creature, a shielded elite five times as tough.
        if kind == EventKind::Hunt
            && let Some(first) = pool.first()
            && let Some(e) = s.enemies.get_mut(first)
            && e.bind().alive()
            && e.bind().elite() == Elite::None
        {
            e.bind_mut().set_elite(Elite::Shielded);
            let base = e.bind().base_max_hp();
            let players = s.combat.scale_players.max(1);
            let max = crate::logic::coop::scaled_max_hp(base, players, &s.combat.tuning.coop);
            let max = (max as f32 * kind.elite_hp_mul()) as i32;
            e.bind_mut().rescale(max);
            godot_print!("[event] hunt quarry e={} hp={max}", first.0);
        }
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        a.state_t += dt;
        if a.state_t >= STATE_EVERY || a.progress != before {
            a.state_t = 0.0;
            Self::wev_send_state(s);
        }
    }

    fn wev_send_state(s: &Session) {
        let Some(a) = &s.coop.wev.active else { return };
        s.send(ClientMsg::Event(GameEvent::WorldEventState {
            slot: a.slot,
            kind: a.kind.num(),
            progress: a.progress.progress.min(u32::from(u16::MAX)) as u16,
            goal: a.progress.goal.min(u32::from(u16::MAX)) as u16,
            participants: a.progress.participants.min(u32::from(u16::MAX)) as u16,
            done: a.progress.done,
        }));
    }

    /// Someone entered the zone: the authority shares the state at once.
    pub(super) fn wev_on_player_joined(&mut self, s: &mut Session) {
        if s.is_authority() && s.coop.wev.active.is_some() {
            Self::wev_send_state(s);
        }
    }

    /// The authority's state.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wev_on_state(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        slot: u64,
        kind: u8,
        progress: u16,
        goal: u16,
        participants: u16,
        done: bool,
    ) {
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.slot != slot || Some(a.kind.num()) != Some(kind) {
            return;
        }
        let first = !a.synced;
        a.synced = true;
        a.progress.merge(Progress {
            progress: u32::from(progress),
            goal: u32::from(goal),
            participants: u32::from(participants),
            done,
        });
        if first {
            godot_print!(
                "[event] state from #{}: {progress}/{goal} participants={participants}",
                from.0
            );
        }
        if a.progress.done && !a.finished {
            self.wev_finish(s, "goal");
        }
    }

    /// A gatherer's progress (Glowfall), added by the authority.
    pub(super) fn wev_on_points(&mut self, s: &mut Session, from: PlayerId, slot: u64, n: u16) {
        if !s.is_authority() {
            return;
        }
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.slot != slot || a.finished {
            return;
        }
        godot_print!("[event] +{n} from #{}", from.0);
        let done = a.progress.add(u32::from(n));
        Self::wev_send_state(s);
        if done {
            self.wev_finish(s, "goal");
        }
    }

    /// Any kill in the zone (every client, from the kill rewards): our contribution, if we
    /// hit it.
    pub(super) fn wev_on_kill(&mut self, s: &mut Session, eid: EntityId) {
        if !is_pool(eid) {
            return;
        }
        let touched = s.skills.trainer.touched(eid.0).0;
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished {
            return;
        }
        if touched {
            a.mine.kill();
        }
        godot_print!("[event] kill e={} mine={touched}", eid.0);
    }

    /// The authority saw a kill (`enc_on_kill`): event progress.
    pub(super) fn wev_authority_kill(&mut self, s: &mut Session, eid: EntityId) {
        if !is_pool(eid) {
            return;
        }
        let elite = s
            .enemies
            .get(&eid)
            .is_some_and(|e| e.bind().elite() != Elite::None);
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished {
            return;
        }
        let counts = match a.kind {
            EventKind::Vigil => true,
            EventKind::Hunt => elite,
            EventKind::Rush => false,
        };
        if counts {
            let done = a.progress.add(1);
            Self::wev_send_state(s);
            if done {
                self.wev_finish(s, "goal");
            }
        }
    }

    /// Items we gathered (Glowfall progress and our contribution).
    pub(super) fn wev_on_gathered(&mut self, s: &mut Session, n: u32) {
        let auth = s.is_authority();
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.kind != EventKind::Rush || a.finished || n == 0 {
            return;
        }
        a.mine.gather(n);
        let slot = a.slot;
        if auth {
            let done = a.progress.add(n);
            Self::wev_send_state(s);
            if done {
                self.wev_finish(s, "goal");
            }
        } else {
            s.send(ClientMsg::Event(GameEvent::WorldEventPoints {
                slot,
                amount: n.min(u32::from(u16::MAX)) as u16,
            }));
        }
    }

    /// We revived someone (counts for the event).
    pub(super) fn wev_on_revive(&mut self, s: &mut Session) {
        if let Some(a) = &mut s.coop.wev.active
            && !a.finished
        {
            a.mine.revive();
        }
    }

    /// The event ended for us (goal reached or time up): pay ourselves from our contribution.
    fn wev_finish(&mut self, s: &mut Session, why: &str) {
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished {
            return;
        }
        a.finished = true;
        let (slot, kind, progress, mine) = (a.slot, a.kind, a.progress, a.mine);
        s.coop.wev.paid.push(slot);
        let level = crate::logic::balance::balance().zone_level(&s.zone.zone_id);
        let allies = !s.remotes.is_empty() || progress.participants > 1;
        let dur = s.coop.wev.cfg.duration(kind) as f32;
        let reward = we::reward(kind, &progress, &mine, level, dur);
        godot_print!(
            "[event] finished slot={slot} kind={} why={why} done={} {}/{} participants={} points={:.0} present={:.0}s",
            kind.id(),
            progress.done,
            progress.progress,
            progress.goal,
            progress.participants,
            mine.points,
            mine.present
        );
        let Some(r) = reward else {
            godot_print!("[event] no reward (took no part)");
            return;
        };
        self.character.coins += r.coins;
        let skill = match kind {
            EventKind::Rush => None,
            _ => self.weapon_skill_id(),
        };
        if allies {
            self.skills_flat(
                s,
                crate::logic::skills::xp::ids::KINSHIP,
                (crate::logic::party::EVENT_WITH_ALLIES_XP + r.xp / 2) as f32,
            );
        }
        let main = if allies { r.xp / 2 } else { r.xp };
        match skill {
            Some(sk) => self.skills_flat(s, &sk, main as f32),
            None => self.skills_flat(s, crate::logic::skills::xp::ids::GLEANING, main as f32),
        }
        let feet = s.player.bind().feet();
        for _ in 0..r.loot_rolls {
            self.on_kill_loot(s, feet, None, level, true);
        }
        s.quests.push(crate::logic::quests::QuestEvent::WorldEvent {
            kind: kind.id().to_owned(),
            allies,
            done: progress.done,
        });
        godot_print!(
            "[event] reward coins={} xp={} loot={} share={:.2} allies={allies}",
            r.coins,
            r.xp,
            r.loot_rolls,
            r.share
        );
        let text = if progress.done {
            format!("{} complete! +{} coins", kind.name(), r.coins)
        } else {
            format!("{} is over. +{} coins", kind.name(), r.coins)
        };
        s.toast(text);
        s.enc.hud.banner(
            if progress.done {
                "EVENT COMPLETE"
            } else {
                "EVENT OVER"
            },
            3.0,
        );
        audio::play("quest_complete");
        self.sync_character(s);
        self.save_character();
    }
}
