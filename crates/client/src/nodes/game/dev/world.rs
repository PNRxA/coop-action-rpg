//! World commands: spawning, bosses, events, trials, time.
//!
//! What concerns the zone, the zone does (`coop_sim::zone_sim::dev`): most commands here are nothing but
//! their line. Spawned enemies have their own range of entity ids, so no client confuses them with the
//! zone's: everybody builds one from the first snapshot that shows it alive
//! ([`Game::dev_adopt_enemy`]). They never respawn; their nodes go a while after they fell.

use std::collections::BTreeMap;

use coop_protocol::{EntityId, EntityState};
use godot::classes::Engine;
use godot::prelude::*;

use coop_sim::zone_sim::dev::{CORPSE_SECS, FIRST_ID, MAX_ALIVE};

use super::{Command, Out, Tone, say};
use crate::logic::dev::names::Named;
use crate::logic::dev::parse::quoted;
use crate::logic::dev::places;
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Names, Scope, Section, Spec};
use crate::logic::enemy_ai::{catalog, enemy_def};
use crate::logic::math::V2;
use crate::logic::world_events::EventKind;
use crate::nodes::enemy::{EnemyNode, SpawnInfo};
use crate::nodes::game::{Game, Session, econ, travel, trials};

pub(in crate::nodes::game) use coop_sim::zone_sim::dev::is_dev as is_dev_enemy;

pub(super) const COMMANDS: &[Command] = &[
    Command::zone(
        Spec::new("spawn", Section::World, "Spawns enemies next to you, or at the mouse cursor")
            .args(&[
                req("enemy", Kind::Name(Domain::Enemy)),
                opt("n", Kind::Int(1, 50)),
                opt("rank", Kind::Word(&["normal", "elite"])),
                opt("where", Kind::Word(&["here", "cursor"])),
                opt("x", Kind::Num(-100_000.0, 100_000.0)),
                opt("y", Kind::Num(-100_000.0, 100_000.0)),
            ])
            .more("At the zone's level; at most 200 at once. They drop loot and give XP to everyone here but stay down once beaten (a spawned boss doesn't count as beating the real one). x y: an exact position.")
            .examples(&["spawn shellgrub", "spawn stonehorn 3 elite", "spawn gloam_moth 5 normal cursor"]),
    )
    .forward(spawn_line),
    Command::zone(
        Spec::new("kill", Section::World, "Kills the zone's enemies, or those near you")
            .aliases(&["killall"])
            .args(&[opt("which", Kind::Word(&["all", "near"]))])
            .more("Hits of yours, big enough: loot, XP and quests count as for any kill."),
    ),
    Command::zone(
        Spec::new("respawn", Section::World, "Wakes the zone's fallen enemies, its boss too")
            .more("At once, in sight or not. In play only a rest brings regular enemies back: `rest` does what a shrine does."),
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
    Command::zone(
        Spec::new("rare", Section::World, "A rare foe stands in for the zone's foe nearest to you")
            .args(&[opt("kind", Kind::Name(Domain::Enemy))])
            .more("One of the biome's, or the one named; any other rare foe here is an ordinary one again.")
            .examples(&["rare", "rare cutpurse"]),
    ),
    Command::zone(
        Spec::new("giant", Section::World, "Old Fathom, at the Lowest Landing")
            .args(&[req("what", Kind::Word(&["call", "now", "next", "flare", "out"]))])
            .more("call: it is on its way; now: it is here; next: what holds in this part comes undone; flare: the Low Lamp flares; out: the lamp goes out. (To go there: tp lowest_landing.)")
            .examples(&["giant now", "giant next"]),
    ),
    Command::zone(
        Spec::new("haul", Section::World, "The lamp cart, on the Dead Mile")
            .args(&[req("what", Kind::Text), opt("value", Kind::Text)])
            .more("A number: on to that stop of the road, with a full lamp; oil <0-100>; hurry <times>: everything on the road goes so much faster. (To go there: Hob Tallow, Cinderworks Gate.)")
            .examples(&["haul 5", "haul oil 10"]),
    ),
    Command::session(
        Spec::new("freeze", Section::World, "Enemies stand still, or move again")
            .args(&[opt("on", Kind::OnOff)])
            .scope(Scope::Zone)
            .more("Boss timers stop too; shots already in the air fly on, and touching an enemy still hurts. Ends when you change zones."),
        |g, s, a| {
            let on = a.toggle("on", g.dev.cheats.freeze_ai);
            g.dev.cheats.freeze_ai = on;
            g.dev_asks_zone(s, format!("freeze {}", if on { "on" } else { "off" }));
            Ok(Vec::new())
        },
    )
    .forward(|_, _| None),
    Command::zone(
        Spec::new("put", Section::World, "Sets an enemy down anywhere, over a drop too")
            .args(&[
                req("id", Kind::Int(0, 100_000)),
                req("x", Kind::Num(-100_000.0, 100_000.0)),
                req("y", Kind::Num(-100_000.0, 100_000.0)),
            ])
            .more("Its feet go exactly there, in rock or out of the zone if you say so; its home stays where it was. `spawn` says an enemy's number.")
            .examples(&["put 5000 1176 420"]),
    ),
    Command::zone(
        Spec::new("phase", Section::World, "Skips the zone's boss to a phase (1 starts the fight over)")
            .args(&[req("n", Kind::Int(1, 9))])
            .examples(&["phase 3"]),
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
            .more("start: here, or in the zone named (you travel there), instead of the schedule until it is over; it pays like a real one. advance: a quarter of the goal, credited to you. end: time is up. (at: the second it starts, which is its number.)")
            .examples(&["event vigil start", "event glowfall start rootwound", "event vigil end"]),
        event,
    )
    .forward(event_line),
    Command::zone(
        Spec::new("trialtime", Section::World, "Sets the running trial's clock")
            .args(&[req("seconds", Kind::Num(0.0, 3600.0))]),
    ),
    Command::session(
        Spec::new("week", Section::World, "Plays another week: the featured trial, the Sounding's rooms")
            .args(&[opt("week", Kind::Text)])
            .more("A week number, +1, -1, or now for the real one. Without one, says which it is. Only for you, until the game ends; records made meanwhile count for that week.")
            .examples(&["week +1", "week now"]),
        week,
    ),
    Command::zone(
        Spec::new("open", Section::World, "Pulls every lever and opens every gate of the zone")
            .more("For everyone here, as if you had done it. Not a boss arena's gate or a trial's locks."),
    ),
    Command::zone(
        Spec::new("cap", Section::World, "Puts a cap on the wakelamp nearest to you")
            .args(&[opt("blows", Kind::Int(1, 9))])
            .more("For 14 s, or until somebody has struck it so often (3).")
            .examples(&["cap", "cap 1"]),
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

/// World-side state of the developer tools.
#[derive(Default)]
pub(in crate::nodes::game) struct DevWorld {
    /// Fallen spawned enemies: seconds since.
    corpses: BTreeMap<EntityId, f32>,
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
        self.dev_corpses(s, dt);
        self.wev_dev_tick(s, dt);
    }

    /// We are in a zone we weren't in before.
    fn dev_arrived(&mut self, s: &mut Session) {
        let w = &mut self.dev.world;
        let first = w.here.is_empty();
        w.here.clone_from(&s.zone.zone_id);
        w.corpses.clear();
        if let Some((zone, kind)) = w.wake.take()
            && zone == s.zone.zone_id
        {
            self.dev_wake_boss(s, kind);
        }
        if self.dev.cheats.freeze_ai && !first {
            self.dev.cheats.freeze_ai = false;
            self.dev
                .print(Tone::Output, "enemies move again (another zone)");
        }
        if !s.remotes.is_empty() && has_flag("--dev-hostile") {
            self.dev_hostile(s);
        }
        // The zone hasn't heard of the event we started for it.
        if let Some(line) = running_event_line(s).filter(|_| !Game::wev_told(s)) {
            self.dev_asks_zone(s, line);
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
        if self.dev_make_enemy(s, st.id, st.kind, pos) && s.online() {
            godot_print!("[dev] enemy e={} {} seen", st.id.0, enemy_def(st.kind).key);
        }
    }

    /// Builds a (dormant) spawned enemy's node.
    fn dev_make_enemy(&mut self, s: &mut Session, id: EntityId, kind: u16, home: V2) -> bool {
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
                    summon_only: true,
                    ..Default::default()
                },
            );
        }
        s.enemies.insert(id, e);
        true
    }

    /// The boss `boss` took us to gets up if it is down.
    pub(super) fn dev_wake_boss(&mut self, s: &mut Session, kind: u16) {
        let down = |(id, e): (&EntityId, &Gd<EnemyNode>)| {
            !is_dev_enemy(*id) && e.bind().kind() == kind && !e.bind().alive()
        };
        if s.enemies.iter().any(down) {
            self.dev_asks_zone(s, "respawn".to_owned());
        }
    }

    /// Test hook `--dev-hostile` (smoke stage `dev-coop`): lines no honest client sends, to the zone we
    /// just entered. All of them must be ignored or refused, none may do harm.
    fn dev_hostile(&mut self, s: &mut Session) {
        let lines = hostile_lines();
        godot_print!("[dev] test hook: {} hostile lines sent", lines.len());
        for l in lines {
            self.dev_asks_zone(s, l);
        }
    }
}

fn has_flag(flag: &str) -> bool {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    args.as_slice().iter().any(|a| *a == flag)
}

fn hostile_lines() -> Vec<String> {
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
    // More at once than anybody types.
    lines.extend((0..100).map(|_| "trialtime 5".to_owned()));
    lines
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

fn spawn_line(s: &Session, a: &Args) -> Option<String> {
    let at = spawn_at(s, a);
    Some(format!(
        "spawn {} {} {} here {:.0} {:.0}",
        quoted(a.need("enemy")),
        a.int("n").unwrap_or(1),
        a.str("rank").unwrap_or("normal"),
        at.x,
        at.y
    ))
}

// ---- World events ----------------------------------------------------------------------------

/// The line that tells the zone of the event we started for it.
fn running_event_line(s: &Session) -> Option<String> {
    // (Not one that is over: they would join it for its whole length.)
    let (kind, zone, at) = Game::wev_dev_running(s).filter(|_| !Game::wev_dev_over(s))?;
    (zone == s.zone.zone_id).then(|| format!("event {} start {zone} {at}", kind.id()))
}

fn event_line(s: &Session, a: &Args) -> Option<String> {
    let (kind, what) = (a.need("event"), a.need("do"));
    if what != "start" {
        return Some(format!("event {kind} {what}"));
    }
    // (One for another zone is told there.)
    running_event_line(s)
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
            return match Game::wev_dev_advance(s) {
                Some(()) => Ok(Vec::new()),
                None => Err("event: none runs in this zone (`event <id> start`)".into()),
            };
        }
        _ => {
            return match Game::wev_dev_running(s) {
                Some((k, ..)) if k == kind => {
                    Game::wev_dev_end(s);
                    Ok(Vec::new())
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
    let at = told.unwrap_or_else(|| Game::wev_dev_next(s));
    if at > now + 30 || at + kind.duration() <= now {
        return Err("event: that one is over".into());
    }
    if !g.wev_dev_start(s, kind, &zone, at) {
        // (Heard again: the line is repeated for whoever comes in.)
        return Ok(Vec::new());
    }
    let label = travel::zone_label(s, &zone);
    if zone != s.zone.zone_id {
        g.start_travel(s, &zone, travel::Arrival::Waypoint);
        return say(format!(
            "{} starts in {label}: travelling there",
            kind.name()
        ));
    }
    Ok(Vec::new())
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
