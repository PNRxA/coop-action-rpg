//! The foes: what they see, how they move, what they do.

use super::dev::is_dev;
use super::{Person, ZoneSim};
use crate::body::Body;
use crate::coop::Arena;
use crate::enemy_ai::defs::Own;
use crate::enemy_ai::keep::{Bounds, Keep, Lost};
use crate::enemy_ai::{
    Archetype, BrainEvent, Cue, Elite, EnemyBrain, Footing, Sense, catalog, enemy_def, keeper,
    mender, rare, splicer,
};
use crate::foe::{self, InTerrain, Order};
use crate::hitstop::HitStop;
use crate::lure::Decoy;
use crate::math::V2;
use crate::status::StatusSet;
use crate::terrain::Terrain;
use crate::world_events::is_pool;
use crate::zone::{EnemySpawn, TILE, ZoneDef};
use coop_protocol::{EntityId, GameEvent, PlayerId};

/// A body killed in the air falls for this long at most.
const FALLS: f32 = 3.0;
/// A piper only calls minions placed this near to it.
const PIPED: f32 = 260.0;

/// How an enemy spawner was set up (from the zone file + level).
#[derive(Debug, Clone, Copy, Default)]
pub struct SpawnInfo {
    pub level: u16,
    /// Feet position while hanging from the ceiling found above the spawner (droppers).
    pub ceiling: Option<V2>,
    pub forced_elite: bool,
    pub summon_only: bool,
    /// Percent of its harm (0: all of it).
    pub harm_pct: i32,
}

impl SpawnInfo {
    /// Of a spawner of the zone at `home`, whose foe is a `kind`: its own, or one standing in for it.
    pub fn of(zone: &ZoneDef, spawn: &EnemySpawn, kind: u16, home: V2, level: u16) -> Self {
        let def = enemy_def(kind);
        let hangs = def.archetype == Archetype::Dropper;
        Self {
            level,
            ceiling: hangs
                .then(|| zone.ceiling_above(home, def.ai.ceiling_search, def.size[1]))
                .flatten(),
            forced_elite: spawn.elite,
            summon_only: spawn.summon,
            harm_pct: if spawn.summon { helper_harm(zone) } else { 0 },
        }
    }
}

/// What the helpers of the zone's boss do, percent of their usual harm.
fn helper_harm(zone: &ZoneDef) -> i32 {
    let kinds = zone.enemy_spawns().into_iter();
    kinds
        .filter_map(|(k, _)| catalog().by_name(&k))
        .find(|d| d.is_boss())
        .map_or(100, |d| d.ai.boss.helper_harm_pct)
}

/// Not one of the zone's own: a world event's creature, something of the giant's, or one the developer tools put there. No boss and
/// no summoner calls them.
pub(super) fn is_guest(id: EntityId) -> bool {
    is_pool(id) || is_dev(id) || crate::giant::is_its(id)
}

pub struct Foe {
    pub brain: EnemyBrain,
    pub body: Body,
    pub statuses: StatusSet,
    /// Whose the harm of a status is (its number).
    pub(super) owners: Vec<(u8, PlayerId)>,
    /// No light can be left on it for so long.
    pub(super) unlit: f32,
    /// Whether it is an elite is settled.
    pub(super) rolled: bool,
    pub(super) knock: V2,
    pub(super) hold: HitStop,
    /// How long it has been dead.
    pub(super) dead_t: f32,
    /// It fell here (and wasn't dead already when the zone was taken up).
    pub(super) seen: bool,
    keep: Keep,
    /// It stands there since the zone began: whoever has rounds to go turns first, and begins them to the
    /// right.
    pub(super) turns: bool,
    /// Between these it stays.
    limits: (f32, f32),
}

/// What there is to see for all of them.
struct Sight<'a> {
    terrain: &'a Terrain,
    bounds: Bounds<'a>,
    /// The step, and the same for one that is slowed.
    step: f32,
    dt: f32,
    sense: Sense<'a>,
}

/// What came of a step.
enum Ticked {
    /// It is held still by a blow: nothing.
    Held,
    Went,
    /// It was put back at its home, from where and why.
    Home(V2, Lost),
}

impl Foe {
    pub(super) fn new(brain: EnemyBrain, feet: V2, limits: (f32, f32)) -> Self {
        let mut body = Body::new(feet, brain.size());
        body.on_floor = true;
        Self {
            seen: brain.alive(),
            brain,
            body,
            statuses: StatusSet::default(),
            owners: Vec::new(),
            unlit: 0.0,
            rolled: false,
            knock: V2::ZERO,
            hold: HitStop::default(),
            dead_t: 0.0,
            keep: Keep::default(),
            turns: false,
            limits,
        }
    }

    pub fn alive(&self) -> bool {
        self.brain.alive()
    }

    pub fn feet(&self) -> V2 {
        self.body.feet
    }

    pub fn center(&self) -> V2 {
        self.body.feet - V2::new(0.0, self.brain.size().y / 2.0)
    }

    pub fn is_boss(&self) -> bool {
        self.brain.def.is_boss()
    }

    /// One that sleeps gets up at `at`.
    pub fn activate(&mut self, at: V2) {
        self.brain.activate(at);
        self.stand_at(at);
    }

    /// Gone without a word: nobody killed it.
    pub fn despawn(&mut self) {
        self.brain.despawn();
        self.seen = false;
    }

    /// Stands there from now on, as it is.
    pub fn stand_at(&mut self, at: V2) {
        self.body.feet = at;
        self.body.vel = V2::ZERO;
    }

    pub fn set_home(&mut self, home: V2) {
        self.brain.home = home;
    }

    pub fn set_elite(&mut self, e: Elite) -> bool {
        let changed = self.brain.set_elite(e);
        if changed {
            self.body.size = self.brain.size();
        }
        changed
    }

    pub fn rescale(&mut self, new_max: i32) {
        self.brain.rescale(new_max);
    }

    /// A blow moved it.
    pub(super) fn pushed(&mut self, knock: V2) {
        self.knock = knock;
        self.keep.touched();
    }

    fn tick(&mut self, s: &Sight) -> Ticked {
        let (dt, terrain) = (s.dt, s.terrain);
        if self.hold.tick(dt) {
            self.brain.tick_cosmetic(dt);
            return Ticked::Held;
        }
        let alive = self.brain.alive();
        let (pos, mut vel) = (self.body.feet, self.body.vel);
        let on_floor = self.body.on_floor;
        let turns = std::mem::take(&mut self.turns);
        let mut slide = InTerrain {
            body: &mut self.body,
            terrain,
            dt: s.step,
        };
        let sense = Sense {
            dt,
            pos,
            vel,
            on_floor,
            wall: slide.body.wall,
            on_ceiling: slide.body.on_ceiling,
            ledge: on_floor && alive && (turns || foe::ledge_ahead(&slide, &self.brain)),
            ..s.sense
        };
        if let Some(why) = self.keep.tick(&self.brain, &s.bounds, &sense) {
            // (One made over a shaft gets the floor beside it for a home.)
            let b = &mut self.brain;
            b.home = s.bounds.settle(b.home, b.size(), b.def.flies());
            let to = s.bounds.way_back(b, sense.targets).unwrap_or(b.home);
            b.brought_home();
            self.knock = V2::ZERO;
            self.body.wall = 0;
            self.stand_at(to);
            return Ticked::Home(pos, why);
        }
        let drive = self.brain.tick(&sense);
        let returned = self.brain.events.contains(&BrainEvent::Respawned);
        if returned || drive.snap.is_some() {
            vel = V2::ZERO;
        }
        if let Some(p) = drive.snap {
            slide.body.feet = p;
        }
        if self.brain.alive() {
            (self.dead_t, self.seen) = (0.0, true);
            let order = Order {
                drive,
                pos,
                vel,
                dt,
                step: s.step,
                on_floor,
                bounds: Some(&s.bounds),
                limits: Some(self.limits),
            };
            let on = foe::go(
                &mut slide,
                &self.brain,
                &order,
                &mut self.keep,
                &mut self.knock,
            );
            let b = &mut self.body;
            (b.wall, b.on_floor, b.on_ceiling) = (on.wall, on.floor, on.ceiling);
        } else {
            self.dead_t += s.step;
            // (A rare foe that got away leaves no body.)
            self.seen &= self.dead_t < FALLS && !rare::gone(&self.brain);
            if self.seen && !on_floor {
                foe::drop_body(&mut slide, vel.y, dt);
            }
        }
        Ticked::Went
    }
}

/// What the foes see, gathered anew every tick. (Kept, so that nothing is allocated for it.)
#[derive(Default)]
pub struct Senses {
    targets: Vec<V2>,
    airborne: Vec<bool>,
    /// The same, of who is inside a sealed arena.
    targets_in: Vec<V2>,
    airborne_in: Vec<bool>,
    lures: Vec<Decoy>,
    /// Who turns a winch or carries a lantern: ravels go for those.
    busy_people: Vec<V2>,
    wardens: Vec<(EntityId, V2)>,
    /// Whom a mender can mend, and whether they are hurt.
    patients: Vec<(V2, bool)>,
    /// Whom a splicer can tie, and who ties whom.
    tieable: Vec<(u32, V2)>,
    lines: Vec<(EntityId, u32)>,
    allies: Vec<(u32, V2)>,
    /// Foes with something to say.
    busy: Vec<EntityId>,
    home: Vec<(EntityId, V2, Lost)>,
}

impl Senses {
    fn look(&mut self, z: &ZoneSim, arena: Option<Arena>) {
        let s = self;
        for v in [&mut s.targets, &mut s.targets_in] {
            v.clear();
        }
        for v in [&mut s.airborne, &mut s.airborne_in] {
            v.clear();
        }
        s.lures.clear();
        for p in z.people.values().filter(|p| p.stands() && !p.spared()) {
            s.targets.push(p.feet);
            s.airborne.push(p.airborne());
            if arena.is_some_and(|a| a.inside(p.feet)) {
                s.targets_in.push(p.feet);
                s.airborne_in.push(p.airborne());
            }
        }
        s.busy_people.clear();
        s.busy_people.extend(z.giant_busy());
        for p in z.people.values() {
            s.lures.extend_from_slice(&p.decoys);
        }
        s.lures.extend(z.people.values().filter_map(|p| p.wisp()));
        s.wardens.clear();
        s.patients.clear();
        s.tieable.clear();
        s.lines.clear();
        for (id, f) in z.foes.iter().filter(|(_, f)| f.alive()) {
            let (d, feet) = (f.brain.def, f.feet());
            match d.archetype {
                Archetype::Warden => s.wardens.push((*id, feet)),
                Archetype::Splicer => {
                    s.lines.extend(splicer::link(&f.brain).map(|to| (*id, to)));
                }
                _ => {}
            }
            if mender::can_heal(d) {
                s.patients.push((feet, f.brain.hp < f.brain.max_hp));
            }
            if splicer::can_tie(d) {
                s.tieable.push((id.0, feet));
            }
        }
        s.busy.clear();
        s.home.clear();
    }
}

impl ZoneSim {
    /// Puts a foe into the zone, whole and at `home`, or asleep if somebody has to call it. Any other of
    /// that id is gone.
    pub(super) fn foe_add(
        &mut self,
        id: EntityId,
        kind: u16,
        home: V2,
        info: SpawnInfo,
        bounds: (f32, f32),
    ) {
        let mut brain = EnemyBrain::with_rules(enemy_def(kind), home, info.level, self.rules);
        brain.forced_elite = info.forced_elite;
        brain.set_ceiling(info.ceiling);
        if info.summon_only {
            brain.make_summon_only();
        }
        if info.harm_pct > 0 {
            brain.harm_pct = info.harm_pct;
        }
        let feet = info.ceiling.unwrap_or(home);
        self.foes.insert(id, Foe::new(brain, feet, bounds));
    }

    /// Where foes stay: a tile from the zone's edges.
    pub(super) fn foe_bounds(&self) -> (f32, f32) {
        (TILE, self.ground.size.x - TILE)
    }

    pub(super) fn foes_tick(&mut self, dt: f32) {
        let arena = self.arena();
        let mut s = std::mem::take(&mut self.senses);
        s.look(self, arena);
        self.foes_move(dt, arena, &mut s);
        for (id, from, why) in s.home.drain(..) {
            self.log(format!(
                "[foe] e={} brought home from ({:.0},{:.0}): {why:?}",
                id.0, from.x, from.y
            ));
        }
        for id in s.busy.drain(..) {
            let Some(f) = self.foes.get_mut(&id) else {
                continue;
            };
            let events = std::mem::take(&mut f.brain.events);
            if events.contains(&BrainEvent::Respawned) {
                f.statuses.clear();
                f.owners.clear();
                self.urgent = true;
                self.foe_renewed(id);
            }
            self.foe_events(id, events);
        }
        self.senses = s;
        self.foes_ties();
    }

    fn foes_move(&mut self, dt: f32, arena: Option<Arena>, s: &mut Senses) {
        let players = self.players();
        let windups = self.windups();
        let (clock, time) = (self.clock.cycle, self.time);
        let g = &self.ground;
        let footing = Footing {
            solids: &g.level.solids,
            platforms: &g.level.platforms,
            gates: self.terrain.closed_gate_rects(),
            span: (TILE, g.size.x - TILE),
        };
        let bounds = Bounds {
            ground: footing,
            deepest: &g.level.deepest,
            height: g.size.y,
        };
        let light = Some(&self.lights.day).filter(|d| !d.is_empty());
        for (id, f) in &mut self.foes {
            let d = f.brain.def;
            if let Some(l) = light {
                f.brain.in_light = l.lights_up(f.body.feet);
            }
            if d.is_part() {
                // (It is where the giant has it: `giant.rs`.)
                f.hold.tick(dt);
                f.brain.events.clear();
                continue;
            }
            let feet = f.feet();
            let mut sight = Sight {
                terrain: &self.terrain,
                bounds,
                step: dt,
                // Chill slows everything the enemy does (haste quickens it).
                dt: dt * f.statuses.speed_mul(),
                sense: Sense::new(dt, feet, &[]),
            };
            if !f.alive() {
                let went = matches!(f.tick(&sight), Ticked::Went);
                if went && !f.brain.events.is_empty() {
                    s.busy.push(*id);
                }
                continue;
            }
            // Lures: enemies near a decoy chase it instead of the players.
            let big = d.is_boss() || d.is_mini();
            let lured = s.lures.iter().find(|l| l.pulls(feet) && !(l.small && big));
            let lured = lured.map(|l| [l.pos]);
            let (aim, air): (&[V2], &[bool]) = if let Some(at) = &lured {
                (at, &[])
            } else if !s.busy_people.is_empty() && crate::giant::is_ravel(*id) {
                (&s.busy_people, &[])
            } else if arena.is_some_and(|a| a.inside(feet)) {
                // A sealed boss arena: enemies inside it don't see players outside the gate. Otherwise a
                // wipe would never end the fight, with everybody back at the shrine out there.
                (&s.targets_in, &s.airborne_in)
            } else {
                (&s.targets, &s.airborne)
            };
            let near = |a: &V2, b: &V2| (a.x - feet.x).abs().total_cmp(&(b.x - feet.x).abs());
            let (partner, wounded) = if d.archetype == Archetype::Mender {
                let range = d.ai.heal_range;
                let close = |p: &V2, r: f32| (*p - feet).length() <= r;
                let all = s.patients.iter();
                (
                    all.map(|(p, _)| *p)
                        .filter(|p| close(p, range * 2.0))
                        .min_by(near),
                    s.patients.iter().any(|(p, hurt)| *hurt && close(p, range)),
                )
            } else {
                let others = s.wardens.iter().filter(|(w, _)| w != id);
                (others.map(|(_, p)| *p).min_by(near), false)
            };
            // (One line on a foe is enough: another splicer looks for someone else.)
            s.allies.clear();
            if d.archetype == Archetype::Splicer {
                let tied = |a: u32| s.lines.iter().any(|(by, to)| by != id && *to == a);
                let free = s.tieable.iter().filter(|(a, _)| !tied(*a));
                s.allies.extend(free);
            }
            let tide = d.own() == Own::Tide;
            sight.sense = Sense {
                targets: aim,
                players,
                airborne: air,
                partner,
                wounded,
                allies: &s.allies,
                footing: d.needs_footing().then_some(footing),
                hazards: &g.spikes,
                water: tide
                    .then(|| g.tides.iter().find_map(|t| t.risen_at(feet, clock)))
                    .flatten(),
                light,
                clock,
                time,
                ..sight.sense
            };
            f.brain.windup_mul = windups;
            match f.tick(&sight) {
                Ticked::Home(from, why) => s.home.push((*id, from, why)),
                Ticked::Went if !f.brain.events.is_empty() => s.busy.push(*id),
                _ => {}
            }
        }
    }

    /// What its brain asked for, in the zone and for everybody to know.
    pub(super) fn foe_events(&mut self, id: EntityId, events: Vec<BrainEvent>) {
        for ev in events {
            match ev {
                BrainEvent::Telegraph { attack, secs, aim } => {
                    self.say(GameEvent::EnemyTelegraph {
                        entity: id,
                        attack: attack as u8,
                        secs,
                        aim: aim.arr(),
                    });
                }
                BrainEvent::Fire {
                    kind,
                    pos,
                    vel,
                    delay,
                } => self.fire(id, kind, pos, vel, delay),
                BrainEvent::Cue { cue, arg } => self.foe_cue(id, cue, arg),
                BrainEvent::Summon { count } => self.foe_summons(id, count),
                BrainEvent::Heal { range, pct } => self.foe_mends(id, range, pct),
                BrainEvent::Call { range } => self.foe_calls(id, range),
                BrainEvent::CapLamp { lamp, secs, blows } => {
                    if self.may_be_capped(id, usize::from(lamp)) {
                        self.lamp_cap(usize::from(lamp), secs, blows);
                    }
                }
                BrainEvent::UncapLamp { lamp } => self.lamp_uncap(usize::from(lamp)),
                BrainEvent::Respawned => {}
            }
        }
    }

    /// Where a boss covers the whole room but for the light of its lamps, its helpers leave them alone while it
    /// does, and never take one that somebody needs. It itself never takes the last (a helper's cone may have come
    /// down while it reached out).
    pub(super) fn may_be_capped(&self, by: EntityId, lamp: usize) -> bool {
        let mut all = self.foes.iter();
        let Some((id, f)) = all.find(|(_, f)| keeper::is(&f.brain) && f.brain.fight_active())
        else {
            return true;
        };
        let up = |p: &&Person| p.stands() && !p.spared();
        let people: Vec<V2> = self.people.values().filter(up).map(|p| p.feet).collect();
        let secs = keeper::run_secs(&f.brain, f.brain.phase);
        if *id == by {
            let mut lamps = self.lights.day.lamps().iter().enumerate();
            return lamps.any(|(i, l)| i != lamp && !l.capped());
        }
        !keeper::covering(&f.brain) && self.lights.day.may_cap(lamp, &people, secs)
    }

    fn foe_cue(&mut self, id: EntityId, cue: Cue, arg: u8) {
        self.say(GameEvent::EnemyCue {
            entity: id,
            cue: cue as u8,
            arg,
        });
        let Some(f) = self.foes.get(&id) else {
            return;
        };
        let d = f.brain.def;
        self.log(format!(
            "[boss] {} {arg} e={} ({})",
            cue.name(),
            id.0,
            d.name
        ));
        // (A mini-boss has no helpers: the motes about are a piper's, or an event's.)
        if cue == Cue::Reset && d.is_boss() {
            self.minions_away();
        }
    }

    /// Wakes `count` dormant minions. A boss wakes them where they were placed; a summoner
    /// (Hushpiper) wakes the ones placed nearest to it, bursting out of its pipe.
    fn foe_summons(&mut self, by: EntityId, count: u8) {
        let Some(f) = self.foes.get(&by) else {
            return;
        };
        let (at, boss, roused) = (f.feet(), f.is_boss(), f.brain.roused());
        let mut dormant: Vec<(EntityId, f32)> = self
            .foes
            .iter()
            .filter(|(id, f)| f.brain.summon_only && !f.alive() && !is_guest(**id))
            .map(|(id, f)| (*id, (f.brain.home - at).length()))
            .collect();
        if !boss {
            dormant.sort_by(|a, b| a.1.total_cmp(&b.1));
            dormant.retain(|(_, d)| *d < PIPED);
        }
        dormant.truncate(usize::from(count));
        let n = dormant.len();
        for (i, (id, _)) in dormant.into_iter().enumerate() {
            let Some(f) = self.foes.get_mut(&id) else {
                continue;
            };
            if boss {
                f.activate(f.brain.home);
                continue;
            }
            let dx = (i as f32 - 0.5 * (n as f32 - 1.0)) * 14.0;
            f.activate(at + V2::new(dx, -22.0));
            if roused {
                // The piper is being shot at from afar: its motes go for the shooter.
                f.brain.rouse();
            }
        }
        self.log(format!("[boss] summoned {n} minion(s)"));
    }

    /// A choir's chord: every other living foe it can mend within `range` gets `pct` % of its Max HP
    /// back.
    fn foe_mends(&mut self, by: EntityId, range: f32, pct: u8) {
        let Some(at) = self.foes.get(&by).map(Foe::feet) else {
            return;
        };
        let (mut n, mut total) = (0, 0);
        for (id, f) in &mut self.foes {
            let far = (f.feet() - at).length() > range;
            if *id == by || far || !mender::can_heal(f.brain.def) {
                continue;
            }
            let gain = f.brain.heal(pct);
            if gain > 0 {
                n += 1;
                total += gain;
            }
        }
        self.log(format!(
            "[enemies] chord e={} mended {n} foe(s) for {total}",
            by.0
        ));
    }

    /// A rare foe calls: every living ordinary foe within `range` comes.
    fn foe_calls(&mut self, by: EntityId, range: f32) {
        let Some(at) = self.foes.get(&by).map(Foe::feet) else {
            return;
        };
        let mut n = 0;
        for f in self.foes.values_mut() {
            if f.alive() && f.brain.is_ordinary() && (f.feet() - at).length() <= range {
                f.brain.rouse();
                n += 1;
            }
        }
        self.log(format!("[enemies] e={} calls: {n} foe(s) come", by.0));
    }

    /// Puts the boss's living minions back to sleep: when it falls and when the fight resets, so a new
    /// attempt never starts against the last one's helpers.
    pub(super) fn minions_away(&mut self) {
        for (id, f) in &mut self.foes {
            if f.brain.summon_only && f.alive() && !is_guest(*id) {
                f.despawn();
            }
        }
    }

    /// Who is tied to a splicer (hits on them do less).
    fn foes_ties(&mut self) {
        let mut lines = std::mem::take(&mut self.senses.lines);
        lines.clear();
        for (id, f) in &self.foes {
            lines.extend(splicer::link(&f.brain).map(|to| (*id, to)));
        }
        for (id, f) in &mut self.foes {
            f.brain.tied = f.alive() && lines.iter().any(|(_, to)| *to == id.0);
        }
        self.senses.lines = lines;
    }
}
