//! Gates, and the arena a boss is fought in.

use std::collections::BTreeMap;

use super::ZoneSim;
use super::dev::is_dev;
use crate::coop::Arena;
use crate::daylight::is_lamp;
use crate::math::V2;
use crate::minis::optional;
use crate::zone::{GateTrigger, ObjKind, ZoneDef, latch_opens, room_cleared};
use coop_protocol::GameEvent;

/// State of a prop as everybody is told it: opened (pulled, lit...), and a boss's gate that is shut.
const OPEN: u8 = 1;
const SEALED: u8 = 2;
/// How many props a zone remembers besides those the level has (a landing's votes; names somebody made up),
/// and the longest name of one.
const MOST_PROPS: usize = 1024;
const LONGEST_ID: usize = 64;

struct Gate {
    id: String,
    feet: V2,
    trigger: GateTrigger,
    open: bool,
}

pub struct Gates {
    all: Vec<Gate>,
    /// (id, what it is called by its gates, pulled)
    levers: Vec<(String, char, bool)>,
    /// The arena while a boss's gate is shut.
    pub(super) sealed: Option<Arena>,
    /// Where the foes a room's gate waits for belong, and whether they stand.
    homes: Vec<(V2, bool)>,
}

impl Gates {
    pub fn new(zone: &ZoneDef) -> Self {
        let gate = |o: &crate::zone::ZoneObject| match &o.kind {
            ObjKind::Gate(t) => Some(Gate {
                id: o.id.clone(),
                feet: o.feet(),
                trigger: t.clone(),
                open: *t == GateTrigger::Boss,
            }),
            _ => None,
        };
        let levers = zone.objects.iter().filter(|o| o.kind == ObjKind::Lever);
        Self {
            all: zone.objects.iter().filter_map(gate).collect(),
            levers: levers.map(|o| (o.id.clone(), o.ch, false)).collect(),
            sealed: None,
            homes: Vec::new(),
        }
    }
}

impl ZoneSim {
    /// The arena of a boss fight whose gate is shut.
    pub(super) fn arena(&self) -> Option<Arena> {
        self.gates.sealed
    }

    /// Whether only the zone itself says how prop `id` stands (a boss's gate, a trial's, a wakelamp, a dead lamp post). What a player says
    /// of one is nothing to pass on.
    pub fn owns_prop(&self, id: &str) -> bool {
        let own = |t: &GateTrigger| matches!(t, GateTrigger::Boss | GateTrigger::Trial(_));
        self.gates.all.iter().any(|g| g.id == id && own(&g.trigger))
            || is_lamp(id)
            || self.is_post(id)
    }

    /// The props [`Self::owns_prop`] is true for.
    pub fn own_props(&self) -> Vec<String> {
        let ids = self.gates.all.iter().map(|g| g.id.as_str());
        let ids = ids.filter(|id| self.owns_prop(id)).chain(self.lamp_ids());
        ids.map(str::to_owned).chain(self.post_ids()).collect()
    }

    /// Opens or shuts gate `i`. True if that changed anything.
    fn gate_set(&mut self, i: usize, open: bool) -> bool {
        let g = &mut self.gates.all[i];
        if g.open == open {
            return false;
        }
        g.open = open;
        self.terrain.set_gate(&g.id, !open);
        let state = if open { OPEN } else { SEALED };
        self.props.insert(g.id.clone(), state);
        true
    }

    /// The zone goes on from how its props stood. `going`: a fight may be going on in it.
    pub(super) fn gates_from(&mut self, props: &BTreeMap<String, u8>, going: bool) {
        for (id, state) in props.iter().filter(|(id, _)| !is_lamp(id)) {
            let mut state = *state;
            if let Some(i) = self.gates.all.iter().position(|g| g.id == *id) {
                let boss = self.gates.all[i].trigger == GateTrigger::Boss;
                if boss && !going {
                    state = OPEN;
                }
                if boss || state != 0 {
                    self.gate_set(i, !(boss && state == SEALED));
                }
            }
            self.props.insert(id.clone(), state);
            if state != 0 {
                self.lever_pulled(id, false);
            }
        }
    }

    /// The boss of a sealed arena decides which side is inside.
    pub(super) fn arena_look(&mut self) {
        let shut = |g: &&Gate| g.trigger == GateTrigger::Boss && !g.open;
        let gate = self.gates.all.iter().find(shut);
        self.gates.sealed = gate.and_then(|g| {
            let boss = self.foes.values().find(|f| f.is_boss())?;
            Some(Arena::new(g.feet.x, boss.brain.home.x))
        });
    }

    /// Lever `id`, if it is one and not pulled yet, opens its gates.
    fn lever_pulled(&mut self, id: &str, tell: bool) {
        let lever = self.gates.levers.iter_mut().find(|(l, ..)| l == id);
        let Some((_, ch, pulled)) = lever.filter(|(.., pulled)| !pulled) else {
            return;
        };
        *pulled = true;
        let ch = *ch;
        for i in 0..self.gates.all.len() {
            if self.gates.all[i].trigger == GateTrigger::Lever(ch) {
                self.gate_opens(i, tell);
            }
        }
    }

    fn gate_opens(&mut self, i: usize, tell: bool) {
        if !self.gate_set(i, true) || !tell {
            return;
        }
        let id = self.gates.all[i].id.clone();
        self.log(format!("[zone] gate opened: {id}"));
        self.say(GameEvent::PropChanged { id, state: OPEN });
    }

    /// Somebody pulled a lever, voted on a landing, opened a gate.
    pub(super) fn prop_heard(&mut self, id: &str, state: u8) {
        if self.owns_prop(id) {
            return;
        }
        if id == super::afterlight::PROP {
            self.afterlight_heard(state);
            return;
        }
        let own = || self.zone.objects.iter().any(|o| o.id == id);
        let room = self.props.len() < MOST_PROPS || self.props.contains_key(id) || own();
        if id.len() > LONGEST_ID || !room {
            return;
        }
        if let Some(i) = self.gates.all.iter().position(|g| g.id == id) {
            // (They all have it from whoever said it.)
            if state != 0 {
                self.gate_opens(i, false);
            }
            return;
        }
        self.props.insert(id.to_owned(), state);
        if state != 0 {
            self.lever_pulled(id, true);
        }
    }

    /// Opens every lever's, room's and cleared zone's gate that is shut and pulls every lever, for everybody
    /// here (developer tools). How many levers and gates.
    pub(super) fn gates_open_all(&mut self) -> (usize, usize) {
        let mut n = (0, 0);
        for i in 0..self.gates.levers.len() {
            let (id, _, pulled) = &self.gates.levers[i];
            if *pulled {
                continue;
            }
            let id = id.clone();
            self.props.insert(id.clone(), OPEN);
            self.lever_pulled(&id, true);
            self.say(GameEvent::PropChanged { id, state: OPEN });
            n.0 += 1;
        }
        for i in 0..self.gates.all.len() {
            let g = &self.gates.all[i];
            if !g.open && !matches!(g.trigger, GateTrigger::Boss | GateTrigger::Trial(_)) {
                self.gate_opens(i, true);
                n.1 += 1;
            }
        }
        n
    }

    /// Gates of a trial that are open, by bit. True if that opened any.
    pub(super) fn set_trial_gates(&mut self, open: u32) -> bool {
        let mut any = false;
        for i in 0..self.gates.all.len() {
            if let GateTrigger::Trial(n) = self.gates.all[i].trigger
                && open & (1 << u32::from(n).min(31)) != 0
            {
                any |= self.gate_set(i, true);
            }
        }
        any
    }

    /// Tells the whole world, in the name of somebody in the zone.
    pub(super) fn world_say(&mut self, ev: GameEvent) {
        if let Some(id) = self.people.keys().next() {
            self.out.push(super::Out::World(*id, ev));
        }
    }

    pub(super) fn gates_tick(&mut self) {
        if self.gates.all.is_empty() {
            return;
        }
        self.gates_boss();
        self.gates_rooms();
        self.arena_look();
    }

    /// The arena's gate keeps in step with the fight. (Only of the zone's own boss: a spawned one, developer
    /// tools, may stand anywhere.)
    fn gates_boss(&mut self) {
        let mut foes = self.foes.iter();
        let fights = foes.any(|(id, f)| !is_dev(*id) && f.brain.fight_active());
        let mut any = false;
        for i in 0..self.gates.all.len() {
            if self.gates.all[i].trigger != GateTrigger::Boss || !self.gate_set(i, !fights) {
                continue;
            }
            any = true;
            let id = self.gates.all[i].id.clone();
            let state = if fights { SEALED } else { OPEN };
            self.say(GameEvent::PropChanged { id, state });
        }
        if any {
            let what = if fights { "sealed" } else { "opened" };
            self.log(format!("[boss] arena gate {what}"));
        }
    }

    /// Gates that wait for the zone, or the room before them, to be cleared.
    fn gates_rooms(&mut self) {
        use GateTrigger::{Clear, Room, RoomLatch};
        let waits = |g: &Gate| !g.open && matches!(g.trigger, Clear | Room(_) | RoomLatch(_));
        if !self.gates.all.iter().any(waits) {
            return;
        }
        let mut homes = std::mem::take(&mut self.gates.homes);
        homes.clear();
        let mut cleared = !self.foes.is_empty();
        for (id, f) in &self.foes {
            // (No gate waits for these.)
            if optional(id.0, f.brain.def) {
                continue;
            }
            cleared &= !f.alive();
            if !f.brain.summon_only {
                homes.push((f.brain.home, f.alive()));
            }
        }
        for i in 0..self.gates.all.len() {
            let g = &self.gates.all[i];
            let done = waits(g)
                && match g.trigger {
                    Clear => cleared,
                    Room(n) => room_cleared(g.feet, n, &homes),
                    RoomLatch(n) => {
                        // Whoever stands right at it with all of them on the other side gets out.
                        let mut up = self.people.values().filter(|p| p.stands());
                        room_cleared(g.feet, n, &homes)
                            || up.any(|p| latch_opens(g.feet, p.feet, n, &homes))
                    }
                    _ => false,
                };
            if done {
                self.gate_opens(i, true);
            }
        }
        self.gates.homes = homes;
    }
}
