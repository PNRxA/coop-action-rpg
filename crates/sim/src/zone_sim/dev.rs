//! Developer commands that concern the zone (docs/DEVTOOLS.md). Whoever passes a line on has seen to it that
//! its sender may use them; what it says is still checked here.

use std::collections::BTreeMap;

use super::foes::{SpawnInfo, is_guest};
use super::{Foe, Out, ZoneSim};
use crate::balance::zone_level;
use crate::coop::scaled_max_hp;
use crate::enemy_ai::{BrainEvent, enemy_def, kind_id};
use crate::math::V2;
use crate::places::spots;
use coop_protocol::{EntityId, PlayerId};

/// Entity ids of spawned enemies (the zone's spawners count up from 0, world events use 900 on).
pub const FIRST_ID: u32 = 5000;
pub const IDS: u32 = 1000;
/// Most spawned enemies in a zone at once.
pub const MAX_ALIVE: usize = 200;
/// A fallen one goes after this long (its death is over, its reward paid).
pub const CORPSE_SECS: f32 = 10.0;
/// `kill near` reaches this far (pixels).
pub const NEAR: f32 = 240.0;
/// Farthest place a command may name, and longest line.
const FARTHEST: f32 = 100_000.0;
const LONGEST_LINE: usize = 200;

/// One that `spawn` put there.
pub fn is_dev(id: EntityId) -> bool {
    (FIRST_ID..FIRST_ID + IDS).contains(&id.0)
}

/// Room for one more of them.
pub(super) fn room_for_one(foes: &BTreeMap<EntityId, Foe>) -> bool {
    let up = foes.range(EntityId(FIRST_ID)..).filter(|(_, f)| f.alive());
    up.count() < MAX_ALIVE
}

#[derive(Default)]
pub struct Dev {
    /// Who wants the foes to stand still.
    frozen: Option<PlayerId>,
    /// Ids given out so far (the next one gets a later one).
    used: u32,
}

type Answer = Result<String, String>;

/// Argument `i` as a number between two others; `None`: there is none.
fn num(args: &[&str], i: usize, lo: f32, hi: f32) -> Result<Option<f32>, String> {
    let Some(a) = args.get(i) else {
        return Ok(None);
    };
    let v = a.parse::<f32>().ok().filter(|v| (lo..=hi).contains(v));
    v.map(Some).ok_or_else(|| {
        format!(
            "expected a number from {lo} to {hi}, not `{}`",
            a.escape_debug()
        )
    })
}

fn place(args: &[&str], i: usize) -> Result<Option<V2>, String> {
    let x = num(args, i, -FARTHEST, FARTHEST)?;
    let y = num(args, i + 1, -FARTHEST, FARTHEST)?;
    Ok(x.zip(y).map(|(x, y)| V2::new(x, y)))
}

impl ZoneSim {
    /// A line of somebody's console. They are told what came of it.
    pub(super) fn dev_heard(&mut self, by: PlayerId, line: &str) {
        if line.len() > LONGEST_LINE || line.chars().any(char::is_control) {
            return;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((name, args)) = words.split_first() else {
            return;
        };
        self.log(format!("[dev] #{}: {line}", by.0));
        let said = match *name {
            "spawn" => self.dev_spawn(by, args),
            "kill" | "killall" => self.dev_kill(by, args),
            "respawn" => Ok(self.dev_respawn()),
            "rare" => {
                let at = self.dev_at(by);
                self.rare_here(at, args.first().copied())
                    .map(|name| format!("{name} is here"))
            }
            "freeze" => Ok(self.dev_freeze(by, args)),
            "put" => self.dev_put(args),
            "phase" => self.dev_phase(by, args),
            "helpers" => Ok(self.dev_helpers()),
            "open" => {
                let (levers, gates) = self.gates_open_all();
                Ok(format!("{levers} lever(s) pulled, {gates} gate(s) opened"))
            }
            "cap" => self.dev_cap(by, args),
            "event" => self.event_dev(by, args),
            "giant" => self.giant_dev(args),
            "haul" => self.haul_dev(args),
            "trial_rules" => self.trial_dev(by, args),
            "trialtime" => match num(args, 0, 0.0, 3600.0) {
                Ok(Some(secs)) => self.trial_time(secs),
                Ok(None) => Err("trialtime: expected seconds".to_owned()),
                Err(e) => Err(e),
            },
            _ => Err(format!(
                "{}: the zone knows no such command",
                name.escape_debug()
            )),
        };
        let said = said.unwrap_or_else(|e| e);
        // (Nothing to say: heard before.)
        if !said.is_empty() {
            self.out.push(Out::Tell(by, said));
        }
    }

    /// Where whoever gave a command stands.
    fn dev_at(&self, by: PlayerId) -> V2 {
        let p = self.people.get(&by).filter(|p| p.st.is_some());
        p.map_or(self.zone.spawn, |p| p.feet)
    }

    /// `spawn <enemy> [n] [normal|elite] [here] [x y]`
    fn dev_spawn(&mut self, by: PlayerId, args: &[&str]) -> Answer {
        let key = args.first().ok_or("spawn: expected an enemy")?;
        let kind = kind_id(key)
            .ok_or_else(|| format!("spawn: there is no enemy `{}`", key.escape_debug()))?;
        let def = enemy_def(kind);
        let n = num(args, 1, 1.0, 50.0)?.unwrap_or(1.0) as usize;
        let elite = args.get(2) == Some(&"elite");
        if elite && def.is_boss() {
            return Err("spawn: a boss has no elite form".to_owned());
        }
        let at = place(args, 4)?.unwrap_or_else(|| self.dev_at(by) + V2::new(48.0, 0.0));
        let up = self.foes.range(EntityId(FIRST_ID)..);
        let n = n.min(MAX_ALIVE.saturating_sub(up.filter(|(_, f)| f.alive()).count()));
        if n == 0 {
            return Err(format!(
                "spawn: {MAX_ALIVE} spawned enemies stand here already: expected fewer (`kill`)"
            ));
        }
        let players = u32::from(self.scale.max(1));
        let info = SpawnInfo {
            level: zone_level(&self.zone.id),
            forced_elite: elite,
            summon_only: true,
            ..Default::default()
        };
        let mut first = None;
        let mut made = 0;
        for pos in spots(&self.zone, at, n, def.size_v(), def.flies()) {
            // The next id nobody has (they come round again after a thousand).
            let used = self.dev.used;
            let free = |k: &u32| !self.foes.contains_key(&EntityId(FIRST_ID + k));
            let Some(k) = (0..IDS).map(|i| (used + i) % IDS).find(free) else {
                break;
            };
            self.dev.used = k + 1;
            let id = EntityId(FIRST_ID + k);
            self.foe_add(id, kind, pos, info, self.foe_bounds());
            if let Some(f) = self.foes.get_mut(&id) {
                let max = scaled_max_hp(f.brain.base_max_hp(), players, &self.content.tuning.coop);
                f.rescale(max);
                f.activate(pos);
            }
            self.log(format!(
                "[dev] spawned e={} {} at {:.0},{:.0}{}",
                id.0,
                def.key,
                pos.x,
                pos.y,
                if elite { " elite" } else { "" }
            ));
            first = first.or(Some(id.0));
            made += 1;
        }
        Ok(format!(
            "{made} {}{} (e{})",
            if elite { "elite " } else { "" },
            def.name,
            first.unwrap_or_default()
        ))
    }

    /// `kill [all|near]`: blows of theirs, big enough. Loot, XP and quests count as for any kill.
    fn dev_kill(&mut self, by: PlayerId, args: &[&str]) -> Answer {
        let (near, at) = (args.first() == Some(&"near"), self.dev_at(by));
        let up = self.foes.iter().filter(|(_, f)| f.alive());
        let ids: Vec<EntityId> = up
            .filter(|(_, f)| !near || (f.feet() - at).length() <= NEAR)
            .map(|(id, _)| *id)
            .collect();
        for id in &ids {
            let Some(f) = self.foes.get_mut(id) else {
                continue;
            };
            f.brain.expose();
            let damage = f.brain.max_hp.saturating_mul(20);
            // (Upwards: a guard's shield doesn't cover that.)
            self.strike_plain(by, *id, damage, V2::new(0.0, -10.0));
        }
        Ok(match (ids.len(), near) {
            (0, true) => "no enemy near you".to_owned(),
            (0, false) => "no enemy stands here".to_owned(),
            (n, _) => format!("{n} hit"),
        })
    }

    /// The zone's fallen get up, its boss too.
    fn dev_respawn(&mut self) -> String {
        self.raise(|_| true);
        let mut boss = false;
        for (id, f) in &mut self.foes {
            if f.is_boss() && !f.alive() && !is_dev(*id) {
                f.activate(f.brain.home);
                boss = true;
            }
        }
        let boss = if boss { ", the boss too" } else { "" };
        format!("the fallen return{boss}")
    }

    /// One of each kind that a boss calls stands there at once, where it was placed.
    fn dev_helpers(&mut self) -> String {
        let mut kinds = Vec::new();
        for (id, f) in &mut self.foes {
            let kind = f.brain.def.id;
            if f.brain.summon_only && !f.alive() && !is_guest(*id) && !kinds.contains(&kind) {
                kinds.push(kind);
                f.activate(f.brain.home);
            }
        }
        format!("{} helper(s) called", kinds.len())
    }

    fn dev_freeze(&mut self, by: PlayerId, args: &[&str]) -> String {
        self.dev.frozen = match args.first().copied() {
            Some("on") => Some(by),
            Some("off") => None,
            _ if self.dev.frozen.is_some() => None,
            _ => Some(by),
        };
        let now = if self.dev.frozen.is_some() {
            "enemies stand still"
        } else {
            "enemies move again"
        };
        now.to_owned()
    }

    /// Player `by` has left, or may not use the developer tools any more: the foes don't stand still for them,
    /// nor does a trial go by their rules.
    pub fn dev_ends(&mut self, by: PlayerId) {
        if self.dev.frozen == Some(by) {
            self.dev.frozen = None;
            self.log("[dev] enemies move again: nobody holds them");
        }
        self.trial_dev_ends(by);
    }

    /// `put <id> <x> <y>`
    fn dev_put(&mut self, args: &[&str]) -> Answer {
        let id = args.first().and_then(|a| a.parse().ok());
        let (id, to) = id
            .zip(place(args, 1)?)
            .ok_or("put: expected an enemy's number, x and y")?;
        let f = self.foes.get_mut(&EntityId(id)).filter(|f| f.alive());
        let f = f.ok_or_else(|| format!("put: no living enemy has the number {id}"))?;
        f.stand_at(to);
        Ok(format!("e{id} is at {:.0} {:.0}", to.x, to.y))
    }

    /// `phase <n>`: of the boss that fights, else the zone's own.
    fn dev_phase(&mut self, by: PlayerId, args: &[&str]) -> Answer {
        let n = num(args, 0, 1.0, 9.0)?.ok_or("phase: expected a number")? as u8;
        let boss = self.foes.iter_mut();
        let boss = boss
            .filter(|(_, f)| f.is_boss() && f.alive())
            .min_by_key(|(id, f)| (!f.brain.fight_active(), **id));
        let (id, f) = boss.ok_or("phase: no boss stands here (`boss <id>` takes you to one)")?;
        let (id, phases, name) = (*id, f.brain.phases(), &f.brain.def.name);
        if n > phases {
            return Err(format!(
                "phase: {name} has {phases}: expected 1 to {phases}"
            ));
        }
        f.brain.before_phase(n);
        // A real hit starts it: cues, banners and everyone's health bar follow.
        self.strike_plain(by, id, 1, V2::ZERO);
        Ok(format!("{name}: phase {n} of {phases}"))
    }

    /// `cap [blows]`: on the wakelamp nearest to them.
    fn dev_cap(&mut self, by: PlayerId, args: &[&str]) -> Answer {
        let blows = num(args, 0, 1.0, 9.0)?.unwrap_or(3.0) as u8;
        let at = self.dev_at(by);
        let lamps = self.daylight().lamps().iter().enumerate();
        let near = lamps.min_by(|a, b| {
            let far = |l: &crate::daylight::Lamp| (l.at - at).length();
            far(a.1).total_cmp(&far(b.1))
        });
        let i = near.ok_or("cap: there is no wakelamp here")?.0;
        self.lamp_cap(i, 14.0, blows);
        Ok(format!("a cap on it: {blows} blow(s)"))
    }

    /// Before the foes move.
    pub(super) fn dev_tick(&mut self, dt: f32) {
        if self.dev.frozen.is_some() {
            for f in self.foes.values_mut() {
                // (A fresh one needs its first tick: elite roll, scaling.)
                if f.alive() && !f.brain.events.contains(&BrainEvent::Respawned) {
                    f.hold.add(dt * 1.5);
                }
            }
        }
        let gone = |(id, f): (&EntityId, &Foe)| (f.dead_t >= CORPSE_SECS).then_some(*id);
        let gone = self.foes.range(EntityId(FIRST_ID)..).find_map(gone);
        if let Some(id) = gone {
            self.foes.remove(&id);
        }
    }
}
