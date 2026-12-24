//! World commands: spawning, bosses, events, trials, time.
//!
//! Spawned enemies have their own range of entity ids, so no client confuses them with the
//! zone's: only the client that spawned one built it from a command, everyone else (friends,
//! late joiners, the next authority, ourselves coming back) builds it from the first snapshot
//! that shows it alive ([`Game::dev_adopt_enemy`]). They never respawn; their nodes go a while
//! after they fell.

use std::collections::BTreeMap;

use coop_protocol::{ClientMsg, EntityId, EntityState, GameEvent};
use godot::classes::Engine;
use godot::prelude::*;

use super::{Command, Out, Tone, say};
use crate::logic::coop::scaled_max_hp;
use crate::logic::dev::names::Named;
use crate::logic::dev::parse::quoted;
use crate::logic::dev::places;
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Names, Scope, Section, Spec};
use crate::logic::enemy_ai::{BrainEvent, catalog, enemy_def, kind_id};
use crate::logic::math::V2;
use crate::logic::trials::Phase;
use crate::logic::world_events::EventKind;
use crate::nodes::enemy::{EnemyNode, SpawnInfo};
use crate::nodes::game::{Game, Session, econ, travel, trials};

/// Entity ids of spawned enemies (the zone's spawners count up from 0, world events use 900 on).
const FIRST_ID: u32 = 5000;
const IDS: u32 = 1000;
/// Most spawned enemies in a zone at once.
const MAX_ALIVE: usize = 200;
/// A fallen one's node goes after this long (its death is over, its reward paid).
const CORPSE_SECS: f32 = 10.0;
/// `kill near` reaches this far (pixels).
const NEAR: f32 = 240.0;
/// `kill` keeps hitting this long (shields, friends' authority answering), this often.
const KILL_SECS: f32 = 3.0;
const KILL_EVERY: f32 = 0.25;

pub(in crate::nodes::game) fn is_dev_enemy(id: EntityId) -> bool {
    (FIRST_ID..FIRST_ID + IDS).contains(&id.0)
}

pub(super) const COMMANDS: &[Command] = &[
    Command::session(
        Spec::new("spawn", Section::World, "Spawns enemies next to you, or at the mouse cursor")
            .args(&[
                req("enemy", Kind::Name(Domain::Enemy)),
                opt("n", Kind::Int(1, 50)),
                opt("rank", Kind::Word(&["normal", "elite"])),
                opt("where", Kind::Word(&["here", "cursor"])),
                opt("x", Kind::Num(-100_000.0, 100_000.0)),
                opt("y", Kind::Num(-100_000.0, 100_000.0)),
            ])
            .scope(Scope::Authority)
            .more("At the zone's level; at most 200 at once. They drop loot and give XP to everyone here but stay down once beaten (a spawned boss doesn't count as beating the real one). x y: an exact position.")
            .examples(&["spawn shellgrub", "spawn stonehorn 3 elite", "spawn gloam_moth 5 normal cursor"]),
        spawn,
    )
    .forward(spawn_line),
    Command::session(
        Spec::new("kill", Section::World, "Kills the zone's enemies, or those near you")
            .aliases(&["killall"])
            .args(&[opt("which", Kind::Word(&["all", "near"]))])
            .more("Your own hits, big enough: loot, XP and quests count as for any kill. If a friend runs the zone's enemies, burrowed ones may get away."),
        kill,
    ),
    Command::session(
        Spec::new("respawn", Section::World, "Wakes the zone's fallen enemies, its boss too")
            .scope(Scope::Authority)
            .more("At once, in sight or not. In play only a rest brings regular enemies back: `rest` does what a shrine does."),
        |g, s, _| {
            g.zone_raise(s);
            let bosses = raise_bosses(s, None);
            say(format!(
                "the fallen return{}",
                if bosses > 0 { ", the boss too" } else { "" }
            ))
        },
    ),
    Command::session(
        Spec::new("rest", Section::World, "Rests as at a shrine: heals you, the world's fallen enemies return")
            .scope(Scope::Local)
            .more("Regular enemies stay down until someone rests. Where other players are, those in anyone's sight wait until nobody can see them."),
        |g, s, _| {
            g.world_rest(s);
            say("you rest; the world's fallen return")
        },
    ),
    Command::session(
        Spec::new("rare", Section::World, "A rare foe stands in for the zone's foe nearest to you")
            .args(&[opt("kind", Kind::Name(Domain::Enemy))])
            .scope(Scope::Authority)
            .more("One of the biome's, or the one named; any other rare foe here is an ordinary one again.")
            .examples(&["rare", "rare cutpurse"]),
        |g, s, a| {
            let kind = a.str("kind").map(str::to_owned);
            g.rare_here(s, kind.as_deref())
                .and_then(|name| say(format!("{name} is here")))
        },
    ),
    Command::session(
        Spec::new("freeze", Section::World, "Enemies stand still, or move again")
            .args(&[opt("on", Kind::OnOff)])
            .scope(Scope::Authority)
            .more("Boss timers stop too; shots already in the air fly on, and touching an enemy still hurts. Ends when you change zones."),
        |g, _, a| {
            let on = a.toggle("on", g.dev.cheats.freeze_ai);
            g.dev.cheats.freeze_ai = on;
            say(if on { "enemies stand still" } else { "enemies move again" })
        },
    ),
    Command::session(
        Spec::new("put", Section::World, "Sets an enemy down anywhere, over a drop too")
            .args(&[
                req("id", Kind::Int(0, 100_000)),
                req("x", Kind::Num(-100_000.0, 100_000.0)),
                req("y", Kind::Num(-100_000.0, 100_000.0)),
            ])
            .scope(Scope::Authority)
            .more("Its feet go exactly there, in rock or out of the zone if you say so; its home stays where it was. `spawn` says an enemy's number.")
            .examples(&["put 5000 1176 420"]),
        |_, s, a| {
            let id = a.int("id").unwrap_or(0) as u32;
            let to = V2::new(a.num("x").unwrap_or(0.0), a.num("y").unwrap_or(0.0));
            let e = s.enemies.get_mut(&EntityId(id));
            let Some(mut e) = e.filter(|e| e.bind().alive()).cloned() else {
                return Err(format!("put: no living enemy has the number {id}"));
            };
            e.bind_mut().stand_at(to);
            say(format!("e{id} is at {:.0} {:.0}", to.x, to.y))
        },
    ),
    Command::session(
        Spec::new("phase", Section::World, "Skips the zone's boss to a phase (1 starts the fight over)")
            .args(&[req("n", Kind::Int(1, 9))])
            .scope(Scope::Authority)
            .examples(&["phase 3"]),
        phase,
    ),
    Command::session(
        Spec::new("event", Section::World, "Starts, advances or ends a world event")
            .args(&[
                req("event", Kind::Name(Domain::Event)),
                req("do", Kind::Word(&["start", "advance", "end"])),
                opt("zone", Kind::Name(Domain::Zone)),
                opt("at", Kind::Int(0, 1 << 40)),
            ])
            .scope(Scope::Zone)
            .more("start: here, or in the zone named (you travel there), instead of the schedule until it is over; it pays like a real one. advance: a quarter of the goal, credited to everyone here. end: time is up. (at: the start second friends' clients are told.)")
            .examples(&["event vigil start", "event glowfall start rootwound", "event vigil end"]),
        event,
    )
    .forward(event_line),
    Command::session(
        Spec::new("trialtime", Section::World, "Sets the running trial's clock")
            .args(&[req("seconds", Kind::Num(0.0, 3600.0))])
            .scope(Scope::Authority),
        |_, s, a| {
            let to = a.num("seconds").unwrap_or(0.0);
            let run = s
                .trials
                .run
                .as_mut()
                .filter(|r| r.phase == Phase::Running)
                .ok_or("trialtime: no trial is running (`trial <id>`, then `trial_begin`)")?;
            // (The next wave is due at a run time: it keeps its distance.)
            run.stage_at += to - run.secs;
            run.secs = to;
            say(format!("the trial's clock reads {}", crate::logic::trials::clock(to)))
        },
    ),
    Command::session(
        Spec::new("week", Section::World, "Plays another week: the featured trial, the Sounding's rooms")
            .args(&[opt("week", Kind::Text)])
            .more("A week number, +1, -1, or now for the real one. Without one, says which it is. Only for you, until the game ends; records made meanwhile count for that week.")
            .examples(&["week +1", "week now"]),
        week,
    ),
    Command::session(
        Spec::new("open", Section::World, "Pulls every lever and opens every gate of the zone")
            .more("For everyone here, as if you had done it. Not a boss arena's gate or a trial's locks."),
        |g, s, _| {
            let (levers, gates) = s.zone.props.as_ref().map_or_else(Default::default, |p| {
                (
                    p.lever_ids().map(str::to_owned).collect::<Vec<_>>(),
                    p.closed_gate_ids().map(str::to_owned).collect::<Vec<_>>(),
                )
            });
            let levers = g.zone_open_props(s, levers);
            let gates = g.zone_open_props(s, gates);
            say(format!("{levers} lever(s) pulled, {gates} gate(s) opened"))
        },
    ),
    Command::session(
        Spec::new("timescale", Section::World, "Game speed: 0.05 to 4 (1 = normal)")
            .args(&[opt("speed", Kind::Num(0.05, 4.0))])
            .scope(Scope::Alone)
            .more("Without a number: back to normal. Online it only holds while you are alone in the zone. What runs on the real clock (vents, gusts, world events) keeps its pace."),
        |g, _, a| {
            let x = a.num("speed").unwrap_or(1.0);
            set_time(g, x);
            say(format!("time x{x}"))
        },
    ),
    Command::session(
        Spec::new("pause", Section::World, "Stops the game, or lets it run on (solo only)")
            .args(&[opt("on", Kind::OnOff)])
            .scope(Scope::Alone)
            .harmless(),
        |g, s, a| {
            solo(s, "pause")?;
            let on = a.toggle("on", g.dev.cheats.paused);
            g.dev.cheats.paused = on;
            g.dev.steps = 0;
            say(if on { "paused (`step` runs one frame)" } else { "running" })
        },
    ),
    Command::session(
        Spec::new("step", Section::World, "Runs a paused game for some frames (solo only)")
            .args(&[opt("frames", Kind::Int(1, 3600))])
            .scope(Scope::Alone)
            .harmless(),
        |g, s, a| {
            solo(s, "step")?;
            let n = a.int("frames").unwrap_or(1);
            g.dev.cheats.paused = true;
            g.dev.steps = n as u32;
            say(format!("{n} frame(s)"))
        },
    ),
];

/// A paused client would not hear its server any more (nor who joins it).
fn solo(s: &Session, what: &str) -> Result<(), String> {
    if s.net.is_some() {
        return Err(format!(
            "{what}: only in a solo game (online the world runs on)"
        ));
    }
    Ok(())
}

pub(super) fn names(_g: &Game, n: &mut Names) {
    let mut kinds: Vec<Named> = catalog()
        .kinds
        .iter()
        .map(|d| Named::new(&d.key, &d.name).grouped(format!("{:?}", d.archetype)))
        .collect();
    kinds.sort_by(|a, b| (&a.group, &a.label).cmp(&(&b.group, &b.label)));
    n.set(Domain::Enemy, kinds);
    n.set(
        Domain::Event,
        EventKind::ALL
            .iter()
            .map(|k| Named::new(k.id(), k.name()))
            .collect(),
    );
}

pub(super) fn view(g: &Game, v: &mut crate::logic::dev::menu::View) {
    if let Some(s) = &g.session {
        v.boss_phases = the_boss(s)
            .and_then(|id| s.enemies.get(&id))
            .map_or(0, |e| e.bind().brain().phases());
    }
}

/// The boss `phase` means (standing): the one that fights, else the zone's own.
fn the_boss(s: &Session) -> Option<EntityId> {
    s.enemies
        .iter()
        .filter(|(_, e)| e.bind().is_boss() && e.bind().alive())
        .min_by_key(|(id, e)| (!e.bind().brain().fight_active(), **id))
        .map(|(id, _)| *id)
}

/// `kill` at work.
struct KillJob {
    /// (enemy, its kill was seen)
    ids: Vec<EntityId>,
    left: f32,
    next: f32,
}

/// World-side state of the developer tools.
#[derive(Default)]
pub(in crate::nodes::game) struct DevWorld {
    /// Ids given out or seen so far (the next spawned enemy gets a later one).
    used: u32,
    /// Fallen spawned enemies: seconds since.
    corpses: BTreeMap<EntityId, f32>,
    kill: Option<KillJob>,
    /// The zone `dev_arrived` ran for.
    here: String,
    /// `boss`: on arriving in this zone, its boss of this kind gets up if it is down.
    pub wake: Option<(String, u16)>,
    /// `tpall`: zones visited so far (the last one is where we should be).
    pub tour: Option<usize>,
    /// The engine's own physics rate (while `timescale` changes it).
    ticks: Option<i32>,
}

impl Game {
    pub(super) fn dev_world_tick(&mut self, s: &mut Session, dt: f32) {
        if !s.zone.fade_active()
            && !s.zone.awaiting_welcome
            && self.dev.world.here != s.zone.zone_id
        {
            self.dev_arrived(s);
        }
        if self.dev.cheats.time != 1.0 && !s.remotes.is_empty() {
            set_time(self, 1.0);
            self.dev
                .print(Tone::Output, "time x1: you are not alone any more");
        }
        if self.dev.cheats.freeze_ai && s.is_authority() {
            for e in s.enemies.values_mut() {
                let mut e = e.bind_mut();
                // (A fresh one needs its first tick: elite roll, scaling.)
                if e.alive() && !e.brain().events.contains(&BrainEvent::Respawned) {
                    e.freeze(dt * 1.5);
                }
            }
        }
        if self.dev.world.kill.is_some() {
            self.dev_kill_tick(s, dt);
        }
        self.dev_corpses(s, dt);
        self.wev_dev_tick(s, dt);
    }

    /// We are in a zone we weren't in before.
    fn dev_arrived(&mut self, s: &mut Session) {
        let w = &mut self.dev.world;
        let first = w.here.is_empty();
        w.here.clone_from(&s.zone.zone_id);
        w.corpses.clear();
        w.kill = None;
        if let Some((zone, kind)) = w.wake.take()
            && zone == s.zone.zone_id
        {
            wake_boss(s, kind);
        }
        if self.dev.cheats.freeze_ai && !first {
            self.dev.cheats.freeze_ai = false;
            self.dev
                .print(Tone::Output, "enemies move again (another zone)");
        }
        if !s.remotes.is_empty() && has_flag("--dev-hostile") {
            send_hostile(s);
        }
        // Whoever is here already hasn't heard of the event we started for this zone.
        if !s.remotes.is_empty()
            && let Some(line) = running_event_line(s)
        {
            send(s, line);
        }
    }

    /// Fallen spawned enemies disappear after a while, on every client by itself.
    fn dev_corpses(&mut self, s: &mut Session, dt: f32) {
        let mut gone = Vec::new();
        for (id, e) in s.enemies.range(EntityId(FIRST_ID)..) {
            if e.bind().alive() {
                continue;
            }
            let t = self.dev.world.corpses.entry(*id).or_insert(0.0);
            *t += dt;
            if *t >= CORPSE_SECS {
                gone.push(*id);
            }
        }
        for id in gone {
            self.dev.world.corpses.remove(&id);
            if let Some(mut e) = s.enemies.remove(&id) {
                e.queue_free();
            }
        }
    }

    /// Someone entered our zone: tell them what they can't know.
    pub(super) fn dev_world_joined(&mut self, s: &mut Session) {
        if s.is_authority()
            && let Some(line) = running_event_line(s)
        {
            send(s, line);
        }
    }

    /// The tools were switched off.
    pub(super) fn dev_world_off(&mut self) {
        // (Before the cheats are cleared: they say whether the engine's speed is changed.)
        set_time(self, 1.0);
        trials::set_week_shift(0);
        self.dev.world.tour = None;
    }

    pub(super) fn dev_world_ended(&mut self) {
        set_time(self, 1.0);
        trials::set_week_shift(0);
        self.dev.world = DevWorld::default();
    }

    /// A snapshot of an enemy someone spawned: builds it here if we don't have it. Called for
    /// every state, before it is applied.
    pub(in crate::nodes::game) fn dev_adopt_enemy(&mut self, s: &mut Session, st: &EntityState) {
        if !is_dev_enemy(st.id) {
            return;
        }
        self.dev.world.used = self.dev.world.used.max(st.id.0 - FIRST_ID + 1);
        let same = s
            .enemies
            .get(&st.id)
            .is_some_and(|e| e.bind().kind() == st.kind);
        let pos = V2::from_arr(st.pos);
        if same
            || st.hp <= 0
            || catalog().kind(st.kind).is_none()
            || !(pos.x.is_finite() && pos.y.is_finite())
            || s.enemies.range(EntityId(FIRST_ID)..).count() >= MAX_ALIVE
        {
            return;
        }
        if self.dev_make_enemy(s, st.id, st.kind, pos, false) {
            godot_print!("[dev] enemy e={} {} seen", st.id.0, enemy_def(st.kind).key);
        }
    }

    /// Builds a (dormant) spawned enemy's node.
    fn dev_make_enemy(
        &mut self,
        s: &mut Session,
        id: EntityId,
        kind: u16,
        home: V2,
        elite: bool,
    ) -> bool {
        let Some(mut root) = s.zone.root.clone() else {
            return false;
        };
        if let Some(mut old) = s.enemies.remove(&id) {
            old.queue_free();
        }
        self.dev.world.corpses.remove(&id);
        let mut e = EnemyNode::new_alloc();
        root.add_child(&e);
        {
            let mut e = e.bind_mut();
            e.setup(
                id,
                kind,
                home,
                SpawnInfo {
                    level: crate::logic::balance::balance().zone_level(&s.zone.zone_id),
                    ceiling: None,
                    forced_elite: elite,
                    summon_only: true,
                    harm_pct: 0,
                },
            );
            e.set_bounds(16.0, s.zone.zone().pixel_size().x - 16.0);
            let players = s.combat.scale_players.max(1);
            let max = scaled_max_hp(e.base_max_hp(), players, &s.combat.tuning.coop);
            e.rescale(max);
        }
        s.enemies.insert(id, e);
        true
    }

    fn dev_kill_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut job) = self.dev.world.kill.take() else {
            return;
        };
        job.left -= dt;
        job.next -= dt;
        if job.next <= 0.0 {
            job.next = KILL_EVERY;
            for id in &job.ids {
                self.dev_kill_hit(s, *id);
            }
        }
        let all = job.ids.len();
        job.ids
            .retain(|id| s.enemies.get(id).is_some_and(|e| e.bind().alive()));
        if job.ids.is_empty() {
            return;
        }
        if job.left > 0.0 {
            self.dev.world.kill = Some(job);
        } else {
            self.dev.print(
                Tone::Error,
                format!("kill: {} of {all} got away (out of reach)", job.ids.len()),
            );
        }
    }

    /// One hit that kills, through the path of every hit of ours.
    fn dev_kill_hit(&mut self, s: &mut Session, id: EntityId) {
        let auth = s.is_authority();
        let Some(e) = s.enemies.get_mut(&id).filter(|e| e.bind().alive()) else {
            return;
        };
        if auth {
            e.bind_mut().expose();
        }
        // (Upwards: a guard's shield doesn't cover that.)
        let damage = e.bind().max_hp().saturating_mul(2);
        let seq = Self::next_hit_seq(s);
        self.send_enemy_hit(s, seq, id, damage, false, V2::new(0.0, -10.0));
    }
}

fn send(s: &Session, line: String) {
    s.send(ClientMsg::Event(GameEvent::Dev { line }));
}

fn has_flag(flag: &str) -> bool {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    args.as_slice().iter().any(|a| *a == flag)
}

/// Test hook `--dev-hostile` (smoke stage `dev-coop`): lines no honest client sends, to everyone
/// in the zone we just entered. All of them must be ignored or refused, none may do harm.
fn send_hostile(s: &Session) {
    let mut lines: Vec<String> = [
        "give red_tonic 99",
        "reset",
        "title",
        "exec /etc/passwd",
        "alias spawn title",
        "timescale 4",
        "kill all",
        "spawn shellgrub 50; title",
        "spawn shellgrub 2\ntitle",
        "spawn nosuchfoe 5",
        "spawn shellgrub 99999999999999999999",
        "spawn shellgrub 1 normal here nan inf",
        "event vigil start rootwound 1",
        "event vigil start rootwound 999999999999",
        "event vigil start nowhere",
        "phase 9",
        "",
        ";;;",
        "\"",
        "\u{0}\u{202e}\u{7}",
    ]
    .map(str::to_owned)
    .to_vec();
    lines.push(format!("spawn {}", "x".repeat(300)));
    lines.push("x".repeat(100_000));
    // More at once than a client keeps waiting.
    lines.extend((0..100).map(|_| "trialtime 5".to_owned()));
    godot_print!("[dev] test hook: {} hostile lines sent", lines.len());
    for l in lines {
        send(s, l);
    }
}

/// The zone's own bosses (of `kind`, or any) that are down get up. How many did.
fn raise_bosses(s: &mut Session, kind: Option<u16>) -> usize {
    let mut n = 0;
    for (id, e) in &mut s.enemies {
        let mut e = e.bind_mut();
        if e.is_boss() && !e.alive() && !is_dev_enemy(*id) && kind.is_none_or(|k| e.kind() == k) {
            let home = e.brain().home;
            e.activate(home);
            n += 1;
        }
    }
    n
}

/// The boss `boss` took us to gets up if it is down (the authority's console does it).
pub(super) fn wake_boss(s: &mut Session, kind: u16) {
    if s.is_authority() {
        raise_bosses(s, Some(kind));
    } else if zone_boss_down(s, kind) {
        send(s, "respawn".into());
    }
}

fn zone_boss_down(s: &Session, kind: u16) -> bool {
    s.enemies
        .iter()
        .any(|(id, e)| !is_dev_enemy(*id) && e.bind().kind() == kind && !e.bind().alive())
}

// ---- Spawning --------------------------------------------------------------------------------

/// Where `spawn` puts them: the position given, the mouse, or just in front of us.
fn spawn_at(s: &Session, a: &Args) -> V2 {
    if let (Some(x), Some(y)) = (a.num("x"), a.num("y")) {
        return V2::new(x, y);
    }
    if a.str("where") == Some("cursor") {
        let m = s.world_root.get_global_mouse_position();
        return V2::new(m.x, m.y);
    }
    let p = s.player.bind();
    p.feet() + V2::new(48.0 * f32::from(p.facing()), 0.0)
}

fn spawn_line(s: &Session, a: &Args) -> String {
    let at = spawn_at(s, a);
    format!(
        "spawn {} {} {} here {:.0} {:.0}",
        quoted(a.need("enemy")),
        a.int("n").unwrap_or(1),
        a.str("rank").unwrap_or("normal"),
        at.x,
        at.y
    )
}

fn spawn(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let key = a.need("enemy");
    let kind = kind_id(key).ok_or_else(|| format!("spawn: there is no enemy `{key}`"))?;
    let def = enemy_def(kind);
    let n = a.int("n").unwrap_or(1) as usize;
    let elite = a.str("rank") == Some("elite");
    if elite && def.is_boss() {
        return Err("spawn: a boss has no elite form".into());
    }
    let alive = s
        .enemies
        .range(EntityId(FIRST_ID)..)
        .filter(|(_, e)| e.bind().alive())
        .count();
    let n = n.min(MAX_ALIVE.saturating_sub(alive));
    if n == 0 {
        return Err(format!(
            "spawn: {MAX_ALIVE} spawned enemies stand here already: expected fewer (`kill`)"
        ));
    }
    let flying = def.flies();
    let at = spawn_at(s, a);
    let spots = places::spots(s.zone.zone(), at, n, def.size_v(), flying);
    let mut ids = Vec::new();
    for pos in spots {
        // The next id nobody has (they come round again after a thousand).
        let used = g.dev.world.used;
        let Some(k) = (0..IDS)
            .map(|i| (used + i) % IDS)
            .find(|k| !s.enemies.contains_key(&EntityId(FIRST_ID + k)))
        else {
            break;
        };
        g.dev.world.used = k + 1;
        let id = EntityId(FIRST_ID + k);
        if !g.dev_make_enemy(s, id, kind, pos, elite) {
            break;
        }
        if let Some(e) = s.enemies.get_mut(&id) {
            e.bind_mut().activate(pos);
        }
        godot_print!(
            "[dev] spawned e={} {} at {:.0},{:.0}{}",
            id.0,
            def.key,
            pos.x,
            pos.y,
            if elite { " elite" } else { "" }
        );
        ids.push(id.0);
    }
    say(format!(
        "{} {}{} (e{})",
        ids.len(),
        if elite { "elite " } else { "" },
        def.name,
        ids.first().copied().unwrap_or_default()
    ))
}

fn kill(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let near = a.str("which") == Some("near");
    let feet = s.player.bind().feet();
    let ids: Vec<EntityId> = s
        .enemies
        .iter()
        .filter(|(_, e)| {
            let e = e.bind();
            e.alive() && (!near || (e.feet() - feet).length() <= NEAR)
        })
        .map(|(id, _)| *id)
        .collect();
    if ids.is_empty() {
        return say(if near {
            "no enemy near you"
        } else {
            "no enemy stands here"
        });
    }
    let n = ids.len();
    for id in &ids {
        g.dev_kill_hit(s, *id);
    }
    g.dev.world.kill = Some(KillJob {
        ids,
        left: KILL_SECS,
        next: KILL_EVERY,
    });
    say(format!("{n} hit"))
}

fn phase(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let n = a.int("n").unwrap_or(1) as u8;
    let boss = the_boss(s).and_then(|id| Some((id, s.enemies.get_mut(&id)?)));
    let Some((id, e)) = boss else {
        return Err("phase: no boss stands here (`boss <id>` takes you to one)".into());
    };
    let (phases, name) = {
        let e = e.bind();
        (e.brain().phases(), e.brain().def.name.clone())
    };
    if n > phases {
        return Err(format!(
            "phase: {name} has {phases}: expected 1 to {phases}"
        ));
    }
    e.bind_mut().before_phase(n);
    // A real hit starts it: cues, banners and everyone's health bar follow.
    g.damage_enemy(s, id, 1, V2::ZERO);
    say(format!("{name}: phase {n} of {phases}"))
}

// ---- World events ----------------------------------------------------------------------------

/// The line that tells another client of the event started by hand that runs in this zone.
fn running_event_line(s: &Session) -> Option<String> {
    // (Not one that is over: they would join it for its whole length.)
    let (kind, zone, at) = Game::wev_dev_running(s).filter(|_| !Game::wev_dev_over(s))?;
    (zone == s.zone.zone_id).then(|| format!("event {} start {zone} {at}", kind.id()))
}

fn event_line(s: &Session, a: &Args) -> String {
    let (kind, what) = (a.need("event"), a.need("do"));
    if what != "start" {
        return format!("event {kind} {what}");
    }
    let at = Game::wev_dev_next(s);
    s.coop.wev.dev.line_at.set(at);
    let zone = a.str("zone").unwrap_or(&s.zone.zone_id);
    format!("event {kind} start {zone} {at}")
}

fn event(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let id = a.need("event");
    let kind = EventKind::from_id(id).ok_or("event: expected a world event")?;
    match a.need("do") {
        "start" => {}
        "advance" => {
            if let Some(k) = s.coop.wev.kind_here().filter(|k| *k != kind) {
                return Err(format!("event: the one running is {}", k.id()));
            }
            return match g.wev_dev_advance(s) {
                Some(p) => say(format!("{}: {} of {}", kind.name(), p.progress, p.goal)),
                None => Err("event: none runs in this zone (`event <id> start`)".into()),
            };
        }
        _ => {
            return match Game::wev_dev_running(s) {
                Some((k, ..)) if k == kind => {
                    Game::wev_dev_end(s);
                    say(format!("{}: time is up", kind.name()))
                }
                Some((k, ..)) => Err(format!("event: the one running is {}", k.id())),
                None => Err("event: none started with `event` is running".into()),
            };
        }
    }
    let zone = a.str("zone").unwrap_or(&s.zone.zone_id).to_owned();
    if !kind.zones().contains(&zone.as_str()) {
        return Err(format!(
            "event: {} can't run in {zone}: expected one of {}",
            kind.name(),
            kind.zones().join(", ")
        ));
    }
    let now = econ::server_now();
    let told = a.int("at").map(|v| v as u64);
    let at = told.unwrap_or_else(|| match s.coop.wev.dev.line_at.take() {
        0 => Game::wev_dev_next(s),
        t => t,
    });
    if at > now + 30 || at + kind.duration() <= now {
        return Err("event: that one is over".into());
    }
    if !g.wev_dev_start(s, kind, &zone, at) {
        // (Heard again: the line is repeated for whoever comes in.)
        return Ok(Vec::new());
    }
    let label = travel::zone_label(s, &zone);
    if told.is_none() && zone != s.zone.zone_id {
        g.start_travel(s, &zone, travel::Arrival::Waypoint);
        return say(format!(
            "{} starts in {label}: travelling there",
            kind.name()
        ));
    }
    say(format!("{} starts in {label}", kind.name()))
}

// ---- Time ------------------------------------------------------------------------------------

/// Sets the game's speed. Faster than normal runs more physics frames, not longer ones: nothing
/// passes through walls.
fn set_time(g: &mut Game, x: f32) {
    if g.dev.cheats.time == x && g.dev.world.ticks.is_none() {
        return;
    }
    g.dev.cheats.time = x;
    let mut e = Engine::singleton();
    let ticks = *g
        .dev
        .world
        .ticks
        .get_or_insert_with(|| e.get_physics_ticks_per_second());
    e.set_time_scale(f64::from(x));
    e.set_physics_ticks_per_second((ticks as f32 * x.max(1.0)).round() as i32);
    if x == 1.0 {
        g.dev.world.ticks = None;
    }
}

fn week(_: &mut Game, _: &mut Session, a: &Args) -> Out {
    let real = crate::logic::trials::week_of(econ::server_now() as f64);
    if let Some(t) = a.str("week") {
        let w = places::week(t, real).map_err(|e| format!("week: {e}"))?;
        trials::set_week_shift(w.wrapping_sub(real));
    }
    let now = trials::week_now();
    let (kind, m) = crate::logic::trials::featured(now);
    say(format!(
        "week {now}{}: featured trial {} with {}",
        if now == real {
            String::new()
        } else {
            format!(" (really {real})")
        },
        kind.name(),
        m.name()
    ))
}
