//! The **pilot**: a human-like player bot for play-testing (`--pilot`, `nodes/game/pilot.rs`).
//!
//! Unlike the test bots (`--bot`: scripted [`MoveInput`](super::movement::MoveInput), short
//! teleports, `--invulnerable`), the pilot only *presses keys*: its decisions become key events
//! through Godot's input map (`nodes/monkey.rs::send_action`), so it walks, jumps, dashes and
//! swings through exactly the path a player's keyboard takes, with normal damage and normal
//! vulnerability. It plays like a competent but imperfect person:
//!
//! - it sees foes [`Skill::reaction`] late (a short memory of what they did), so a telegraphed
//!   attack is dodged only sometimes ([`Skill::dodge`]) and never instantly;
//! - it misjudges range a little ([`Skill::range_lo`]..[`Skill::range_hi`]), so some swings whiff;
//! - its jumps start a few pixels off and are planned with the real movement controller over
//!   the zone's tiles ([`nav`]), so a route is one a player could run, and a slip means a replan;
//! - it drinks a potion when low, revives a downed friend when nobody is on top of it, and
//!   otherwise does what its [`Order`] says (the trial strategies: [`trial`]).
//!
//! Pure logic: [`Pilot::tick`] turns a [`View`] of the world and an [`Order`] into the [`Keys`]
//! to hold this frame. Never used in normal play (only with `--pilot`).

pub mod nav;
pub mod preset;
pub mod trial;

use std::collections::VecDeque;

use super::math::V2;
use super::movement::MoveParams;
use nav::{Edge, Nav};

/// How well the pilot plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skill {
    /// Seconds between something happening and the pilot reacting to it, and the spread.
    pub reaction: f32,
    pub reaction_jitter: f32,
    /// Chance to dodge a telegraphed attack it is in reach of.
    pub dodge: f32,
    /// A swing starts when the foe looks this far inside the true reach (a range: some whiff).
    pub range_lo: f32,
    pub range_hi: f32,
    /// Pixels a jump starts away from the ideal spot (each way).
    pub sloppy_px: f32,
    /// Seconds between attack presses.
    pub swing_gap: f32,
    /// Drink a potion below this share of Max HP.
    pub potion_at: f32,
}

impl Skill {
    /// A competent player: a quarter-second reaction, dodges half the telegraphs, a few whiffs.
    pub const COMPETENT: Skill = Skill {
        reaction: 0.24,
        reaction_jitter: 0.06,
        dodge: 0.5,
        range_lo: 0.75,
        range_hi: 1.2,
        sloppy_px: 2.5,
        swing_gap: 0.36,
        potion_at: 0.35,
    };
    /// A careful, quick player (Gold runs).
    pub const GOOD: Skill = Skill {
        reaction: 0.18,
        reaction_jitter: 0.04,
        dodge: 0.75,
        range_lo: 0.8,
        range_hi: 1.05,
        sloppy_px: 1.5,
        swing_gap: 0.32,
        potion_at: 0.4,
    };
    /// A new player: slow, rarely dodges, swings early.
    pub const NOVICE: Skill = Skill {
        reaction: 0.38,
        reaction_jitter: 0.1,
        dodge: 0.15,
        range_lo: 0.7,
        range_hi: 1.45,
        sloppy_px: 4.0,
        swing_gap: 0.45,
        potion_at: 0.25,
    };

    pub fn named(name: &str) -> Option<Skill> {
        match name {
            "competent" | "" => Some(Self::COMPETENT),
            "good" => Some(Self::GOOD),
            "novice" => Some(Self::NOVICE),
            _ => None,
        }
    }
}

/// What a foe's telegraph (or running attack) asks of a player who reads it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Threat {
    /// Get out of reach: dash away.
    #[default]
    Strike,
    /// Runs low over the floor (an oar's sweep, a snapping neck): jump as it comes.
    Low,
    /// Comes down in front: dash away early.
    High,
    /// A sweeping beam from a lamp at this x: run in under it.
    Beam(f32),
    /// A body bowling along the floor at this speed (px/s, signed): hop it as it comes.
    Roll(f32),
}

/// A foe as the pilot sees it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Foe {
    pub id: u32,
    pub feet: V2,
    pub center: V2,
    /// Hurtbox half width.
    pub half_w: f32,
    pub alive: bool,
    pub aggro: bool,
    /// Winding up an attack (the telegraph).
    pub winding: bool,
    pub flyer: bool,
    /// A side slash from where we stand would be blocked (shield facing us).
    pub shielded: bool,
    /// Can't be hit right now (burrowed, a phase change).
    pub untouchable: bool,
    pub hp: i32,
    pub max_hp: i32,
    /// Shoots or lobs from afar (its telegraph means "jump", not "dash away").
    pub ranged: bool,
    /// What its telegraph (`winding`) or its running roll / beam means.
    pub threat: Threat,
    /// Seconds left of its telegraph.
    pub wind_left: f32,
    /// Singing a healing song that a hit breaks.
    pub chanting: bool,
}

/// Another player in the zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ally {
    pub id: u32,
    pub feet: V2,
    pub downed: bool,
}

/// What the pilot knows this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    pub t: f32,
    pub dt: f32,
    pub feet: V2,
    pub vel: V2,
    pub on_floor: bool,
    /// Carried by deep water (the Slackwater's tides).
    pub swimming: bool,
    pub facing: i8,
    pub hp: i32,
    pub max_hp: i32,
    pub alive: bool,
    pub potions: u32,
    /// The side slash's reach (px past the feet).
    pub reach: f32,
    /// Swinging now (a press would only be buffered).
    pub swinging: bool,
    pub foes: Vec<Foe>,
    pub allies: Vec<Ally>,
    /// Up (interact) does something here right now (the game's prompt is up).
    pub prompt: bool,
    /// Abilities on the bar (slots 1..=n).
    pub abilities: u8,
}

/// Which foes to fight.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Fight {
    /// Don't start fights (a hit back when cornered still happens).
    #[default]
    Avoid,
    /// Foes within `r` of a point.
    Near(V2, f32),
    /// Any awake foe within `r` of us.
    Around(f32),
    /// These foes first (by id), then nothing else.
    Only(Vec<u32>),
}

/// What the strategy wants this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Order {
    /// Stand within `.1` px (horizontally) of this point.
    pub go: Option<(V2, f32)>,
    pub fight: Fight,
    /// Tap Up once there (an interaction; a new key re-arms it), then wait (and tap again
    /// after a while if nothing happened).
    pub tap_up: Option<u32>,
    /// A list menu is open: pick the option starting with this (the node does the keys).
    pub menu: Option<&'static str>,
    /// The pilot may not swing or dash (the lantern's bearer).
    pub no_attack: bool,
    /// Don't chase a foe out of this circle (the lantern's light): wait for it at the edge.
    pub leash: Option<(V2, f32)>,
}

/// Keys to hold this frame (the node turns changes into press / release events).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keys {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
    pub attack: bool,
    pub dash: bool,
    pub interact: bool,
    pub potion: bool,
    /// Ability bar slots 1-3.
    pub ability: [bool; 3],
}

impl Keys {
    fn x(&mut self, dir: f32) {
        self.left = dir < -0.1;
        self.right = dir > 0.1;
    }
}

/// Counters for the run's report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub swings: u32,
    pub dodges: u32,
    pub potions: u32,
    pub replans: u32,
    pub slips: u32,
    pub revives: u32,
    /// Foes given up on (out of reach for a while).
    pub gave_up: u32,
    pub casts: u32,
}

/// A tiny deterministic generator (the pilot's dice).
#[derive(Debug, Clone)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

/// A hop in progress: the edge, seconds since its start, left the ground yet.
#[derive(Debug, Clone, Copy)]
struct Hop {
    edge: Edge,
    t: f32,
    airborne: bool,
    /// Where it actually started.
    x0: f32,
}

/// Following a route.
#[derive(Debug, Default)]
struct Mover {
    plan: Vec<Edge>,
    /// Where the plan leads (spot x, spot y, tolerance in px).
    target: Option<(V2, f32)>,
    hop: Option<Hop>,
    /// A frame with jump released before a jump (the key must go up first).
    prime: bool,
    /// Seconds without progress, and where it was measured.
    stuck_t: f32,
    stuck_x: f32,
    replan_t: f32,
    /// Offset of the next hop's start (sloppiness).
    slop: f32,
    /// Running-start set-up: backing off from the take-off point.
    backoff: bool,
    /// The last search found no route.
    no_route: bool,
    /// Jumping out of water: seconds jump stays held, and the way to steer.
    leap: Option<(f32, f32)>,
}

pub struct Pilot {
    pub skill: Skill,
    dice: Dice,
    /// What the pilot remembers of foes, oldest first: (time, foes).
    seen: VecDeque<(f32, Vec<Foe>)>,
    /// The reaction delay in use (re-rolled now and then).
    lag: f32,
    lag_t: f32,
    forgive_t: f32,
    mover: Mover,
    swing_t: f32,
    potion_t: f32,
    /// Seconds until the next ability press, and the slot to try.
    cast_t: f32,
    cast_slot: usize,
    /// A dodge on its way: (seconds until it fires, direction).
    dodge: Option<(f32, f32)>,
    dodge_jump: bool,
    /// Running in under a beam: (the lamp's x, seconds left of it).
    under: Option<(f32, f32)>,
    /// Foes whose current telegraph was already judged (no second roll for the same one).
    judged: Vec<u32>,
    /// Range factor for the next swing.
    range_k: f32,
    tapped: bool,
    tap_key: Option<u32>,
    up_t: f32,
    last: Keys,
    /// The foe being fought: (id, its lowest HP seen, seconds since it last lost HP).
    fighting: Option<(u32, i32, f32)>,
    /// Foes given up on for now (out of reach): (id, seconds left).
    ignored: Vec<(u32, f32)>,
    pub stats: Stats,
    pub params: MoveParams,
    /// Debug notes (`--pilot-debug` prints them).
    pub debug: bool,
    pub notes: Vec<String>,
}

/// How far the pilot looks for foes when told to fight "around" itself.
pub const AROUND: f32 = 150.0;

impl Pilot {
    pub fn new(skill: Skill, seed: u64, params: MoveParams) -> Self {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let range_k = dice.range(skill.range_lo, skill.range_hi);
        Self {
            skill,
            lag: skill.reaction,
            dice,
            seen: VecDeque::new(),
            lag_t: 0.0,
            forgive_t: 0.0,
            mover: Mover::default(),
            swing_t: 0.0,
            potion_t: 0.0,
            cast_t: 0.0,
            cast_slot: 0,
            dodge: None,
            dodge_jump: false,
            under: None,
            judged: Vec::new(),
            range_k,
            tapped: false,
            tap_key: None,
            up_t: 0.0,
            last: Keys::default(),
            fighting: None,
            ignored: Vec::new(),
            stats: Stats::default(),
            params,
            debug: false,
            notes: Vec::new(),
        }
    }

    fn note(&mut self, s: String) {
        if self.debug && self.notes.len() < 64 {
            self.notes.push(s);
        }
    }

    /// Forget the route (a new zone, a respawn).
    pub fn reset_route(&mut self) {
        self.mover = Mover::default();
        self.tapped = false;
    }

    /// Foes as the pilot perceives them now: as they were `lag` seconds ago (alive / dead and
    /// positions of foes that weren't there then are taken from now).
    fn perceived(&self, v: &View) -> Vec<Foe> {
        let when = v.t - self.lag;
        let old = self
            .seen
            .iter()
            .rev()
            .find(|(t, _)| *t <= when)
            .or(self.seen.front())
            .map(|(_, f)| f);
        v.foes
            .iter()
            .map(|now| {
                let f = old
                    .and_then(|o| o.iter().find(|p| p.id == now.id))
                    .copied()
                    .unwrap_or(*now);
                // (A foe that died a moment ago still looks alive: the pilot swings at it
                // once more; one that just rose is not noticed yet.)
                f
            })
            .filter(|f| f.alive)
            .collect()
    }

    /// One frame: the keys to hold.
    pub fn tick(&mut self, v: &View, nav: &mut Nav, o: &Order) -> Keys {
        let dt = v.dt.max(1e-4);
        self.seen.push_back((v.t, v.foes.clone()));
        while self.seen.len() > 2 && self.seen.get(1).is_some_and(|(t, _)| *t < v.t - 1.0) {
            self.seen.pop_front();
        }
        self.forgive_t += dt;
        if self.forgive_t > 30.0 {
            self.forgive_t = 0.0;
            nav.forgive();
        }
        self.lag_t -= dt;
        if self.lag_t <= 0.0 {
            self.lag_t = 2.0;
            let j = self.skill.reaction_jitter;
            self.lag = (self.skill.reaction + self.dice.range(-j, j)).max(0.05);
        }
        self.swing_t -= dt;
        self.potion_t -= dt;
        self.cast_t -= dt;
        for (_, t) in &mut self.ignored {
            *t -= dt;
        }
        self.ignored.retain(|(_, t)| *t > 0.0);
        self.up_t -= dt;
        let mut k = Keys::default();
        if !v.alive {
            self.reset_route();
            self.dodge = None;
            self.under = None;
            self.last = k;
            return k;
        }
        let foes = self.perceived(v);
        // A potion when low (one at a time).
        if v.max_hp > 0
            && (v.hp as f32) < v.max_hp as f32 * self.skill.potion_at
            && v.potions > 0
            && self.potion_t <= 0.0
        {
            self.potion_t = 2.5;
            self.stats.potions += 1;
            k.potion = true;
        }
        // A dodge already decided on.
        if let Some((t, dir)) = &mut self.dodge {
            *t -= dt;
            if *t <= 0.0 {
                let dir = *dir;
                self.dodge = None;
                if !o.no_attack || self.dodge_jump {
                    self.stats.dodges += 1;
                    k.x(dir);
                    if self.dodge_jump {
                        k.jump = v.on_floor && !self.last.jump;
                    } else {
                        k.dash = true;
                    }
                    self.mover.hop = None;
                    return self.finish(k);
                }
            }
        }
        // Under the lamp while its beam burns.
        if let Some((x, t)) = &mut self.under {
            *t -= dt;
            let (x, left) = (*x, *t);
            let beam = foes
                .iter()
                .any(|f| matches!(f.threat, Threat::Beam(_)) && f.alive);
            if left <= 0.0 || (!beam && left < 1.6) {
                self.under = None;
            } else if (x - v.feet.x).abs() > 26.0 {
                k.x((x - v.feet.x).signum());
                self.mover.hop = None;
                return self.finish(k);
            }
        }
        // Telegraphs in reach: dodge some of them.
        for f in &foes {
            let level = (f.feet.y - v.feet.y).abs() < 40.0;
            let gap = (f.center.x - v.feet.x).abs();
            let near = match f.threat {
                Threat::Beam(_) => true,
                // Seconds until it is here, less what it moved since we saw it: time to jump?
                Threat::Roll(sp) if !f.winding => {
                    let eta = (gap - f.half_w - 5.0) / sp.abs().max(1.0) - self.lag;
                    (v.feet.x - f.center.x) * sp > 0.0 && level && eta < 0.2
                }
                _ if f.ranged => (f.center - v.feet).length() < 190.0,
                Threat::Low | Threat::High => gap < 80.0 && level,
                _ => gap < 56.0 && level,
            };
            let act = f.winding || matches!(f.threat, Threat::Roll(_));
            if act && near {
                if !self.judged.contains(&f.id) {
                    self.judged.push(f.id);
                    if self.dice.next() < self.skill.dodge && self.dodge.is_none() {
                        let away = if f.center.x > v.feet.x { -1.0 } else { 1.0 };
                        // (What it saw is `lag` old: the blow lands that much sooner.)
                        let left = (f.wind_left - self.lag).max(0.0);
                        match f.threat {
                            Threat::Beam(x) => self.under = Some((x, left + 1.9)),
                            // Up just before the oar comes round.
                            Threat::Low => {
                                self.dodge = Some(((left - 0.1).max(0.0), 0.0));
                                self.dodge_jump = true;
                            }
                            // Over the shell as it comes, down on top of it.
                            Threat::Roll(sp) if !f.winding => {
                                self.dodge = Some((0.0, -sp.signum()));
                                self.dodge_jump = true;
                            }
                            // Still tucking in: nothing to dodge yet.
                            Threat::Roll(_) => {}
                            _ => {
                                // A shot: jump it a moment later (0 = sidestep with a dash now).
                                self.dodge = Some((if f.ranged { 0.25 } else { 0.0 }, away));
                                self.dodge_jump = f.ranged;
                            }
                        }
                    }
                }
            } else if !act {
                self.judged.retain(|id| *id != f.id);
            }
        }
        // Revive a downed friend when nobody is right on top of us.
        let threatened = foes
            .iter()
            .any(|f| f.aggro && (f.feet - v.feet).length() < 48.0);
        if let Some(a) = v
            .allies
            .iter()
            .filter(|a| a.downed && (a.feet - v.feet).length() < 260.0)
            .min_by(|a, b| {
                (a.feet - v.feet)
                    .length()
                    .total_cmp(&(b.feet - v.feet).length())
            })
            && !threatened
        {
            let (mk, there) = self.go(v, nav, a.feet, 10.0);
            if there {
                k.interact = true;
                self.stats.revives += u32::from(!self.last.interact);
            } else {
                k = Self::merge_move(k, mk);
            }
            return self.finish(k);
        }
        // Fights.
        let target = if o.no_attack {
            None
        } else {
            self.pick_target(v, &foes, &o.fight)
        };
        // A foe that loses no HP for a while is out of reach (on a ledge it can't get to, up
        // on the ceiling): leave it for now, as a player would.
        match (target, &mut self.fighting) {
            (Some(t), Some((id, low, since))) if *id == t.id => {
                if t.hp < *low {
                    *low = t.hp;
                    *since = 0.0;
                } else {
                    *since += dt;
                    // (Not a foe the order names: those are waited for.)
                    if *since > 6.0 && !matches!(o.fight, Fight::Only(_)) {
                        self.ignored.push((t.id, 12.0));
                        self.fighting = None;
                        self.stats.gave_up += 1;
                    }
                }
            }
            (Some(t), _) => self.fighting = Some((t.id, t.hp, 0.0)),
            (None, _) => self.fighting = None,
        }
        if let Some(t) = target
            && !self.ignored.iter().any(|(id, _)| *id == t.id)
        {
            let mut fk = self.engage(v, nav, &t);
            if let Some((c, r)) = o.leash {
                let step = if fk.left {
                    -8.0
                } else if fk.right {
                    8.0
                } else {
                    0.0
                };
                let out = (v.feet.x + step - c.x).abs() > r * 0.85;
                if step != 0.0 && out && (v.feet.x + step - c.x).abs() > (v.feet.x - c.x).abs() {
                    // At the edge of the light: let it come (face it, keep swinging).
                    fk.left = false;
                    fk.right = false;
                }
            }
            return self.finish(Self::merge_move(k, fk));
        }
        // Somewhere to be.
        if let Some((to, tol)) = o.go {
            let (mk, there) = self.go(v, nav, to, tol);
            k = Self::merge_move(k, mk);
            if o.tap_up != self.tap_key {
                self.tap_key = o.tap_up;
                self.tapped = false;
            }
            // (Tap again if nothing came of it after a while: the press can land on a frame
            // where the prompt wasn't up yet.)
            if self.tapped && self.up_t < -2.0 {
                self.tapped = false;
            }
            if there && o.tap_up.is_some() && !self.tapped && v.on_floor && v.prompt {
                self.tapped = true;
                self.up_t = 0.0;
                k.up = true;
            }
        }
        self.finish(k)
    }

    fn merge_move(mut k: Keys, m: Keys) -> Keys {
        k.left |= m.left;
        k.right |= m.right;
        k.jump |= m.jump;
        k.dash |= m.dash;
        k.down |= m.down;
        k.up |= m.up;
        k.attack |= m.attack;
        for i in 0..3 {
            k.ability[i] |= m.ability[i];
        }
        k
    }

    fn finish(&mut self, k: Keys) -> Keys {
        self.last = k;
        k
    }

    fn pick_target(&self, v: &View, foes: &[Foe], fight: &Fight) -> Option<Foe> {
        // A foe singing its friends better comes first (as if it stood that much closer).
        let dist = |f: &Foe| {
            (f.feet.x - v.feet.x).abs() + (f.feet.y - v.feet.y).abs() * 1.5
                - if f.chanting { 120.0 } else { 0.0 }
        };
        let ok = |f: &&Foe| !f.untouchable && !self.ignored.iter().any(|(id, _)| *id == f.id);
        let pool: Vec<&Foe> = match fight {
            Fight::Avoid => foes
                .iter()
                .filter(ok)
                // Cornered: something awake right on us is hit back.
                .filter(|f| f.aggro && (f.center - v.feet).length() < 34.0)
                .collect(),
            Fight::Near(p, r) => foes
                .iter()
                .filter(ok)
                .filter(|f| {
                    (f.feet - *p).length() <= *r && (f.aggro || (f.feet - *p).length() < r * 0.6)
                })
                .collect(),
            Fight::Around(r) => foes
                .iter()
                .filter(ok)
                .filter(|f| (f.feet - v.feet).length() <= *r)
                .collect(),
            Fight::Only(ids) => {
                // In the given order of preference: the first id that stands.
                return ids
                    .iter()
                    .find_map(|id| foes.iter().find(|f| f.id == *id && ok(f)))
                    .copied();
            }
        };
        pool.into_iter()
            .min_by(|a, b| dist(a).total_cmp(&dist(b)))
            .copied()
    }

    /// Close in and swing at `f`.
    fn engage(&mut self, v: &View, nav: &mut Nav, f: &Foe) -> Keys {
        let mut k = Keys::default();
        let dx = f.center.x - v.feet.x;
        let dy = f.feet.y - v.feet.y;
        let reach = v.reach.max(20.0);
        // Not on our floor (and not a flyer we can jump at): walk by the planner to a place it
        // can be hit from.
        let (c, half) = (f.center, f.half_w);
        // A foe on a ledge above is fought from the ledge (jump-slashes from below rarely
        // land); flyers come down to a jump.
        let high = if f.flyer { 95.0 } else { 40.0 };
        // A flyer that hasn't noticed us: get close enough for it to (it then dives).
        let lure = f.flyer && !f.aggro;
        let strike = move |p: V2| {
            if lure {
                (p.x - c.x).abs() <= 48.0 && (p - V2::new(0.0, 13.0) - c).length() <= 122.0
            } else {
                (p.x - c.x).abs() <= reach + half && c.y >= p.y - high && c.y <= p.y + 4.0
            }
        };
        let jumpable = f.flyer && dy > -90.0 && dy < 30.0;
        if !strike(v.feet) && ((dy.abs() > 26.0 && !jumpable) || dx.abs() > 56.0) {
            let key = V2::new((c.x / 24.0).round() * 24.0, (c.y / 24.0).round() * 24.0);
            let (mk, _) = self.go_where(v, nav, key, reach, &strike, &strike);
            if !self.mover.no_route {
                return mk;
            }
            // Nowhere to hit it from (a flyer up under the ceiling): get under it and wait
            // for it to come down.
        }
        if self.mover.hop.is_some() && !v.on_floor {
            // Finish a hop in progress first.
            let (mk, _) = self.go_continue(v, nav);
            return mk;
        }
        self.mover.hop = None;
        self.mover.plan.clear();
        let gap = dx.abs() - f.half_w;
        let want = reach * self.range_k;
        if f.shielded && v.on_floor && dx.abs() < 46.0 {
            // Shield towards us: hop over it and come down on its back.
            k.x(dx.signum());
            k.jump = !self.last.jump;
            return k;
        }
        if !v.on_floor && dy > 4.0 && dx.abs() < 18.0 {
            // Above it: a down-slash (pogo).
            k.down = true;
            if self.swing_t <= 0.0 {
                k.attack = true;
                self.swing();
            }
            return k;
        }
        if gap > want {
            k.x(dx.signum());
        } else if gap < 2.0 {
            // Too close: step back (contact hurts).
            k.x(-dx.signum());
        } else if f32::from(v.facing) * dx < 0.0 {
            // Face it.
            k.x(dx.signum());
        }
        // A flyer above: jump and slash up at it.
        let above = f.center.y < v.feet.y - 34.0;
        let jump_now = above && dx.abs() < 26.0 && v.on_floor && !self.last.jump;
        let keep_rising = !v.on_floor && self.last.jump && v.vel.y < 0.0;
        if jump_now || keep_rising {
            k.jump = true;
        }
        // Abilities now and then when close (the game refuses an empty slot, a cooldown or too
        // little kindle: a player presses anyway).
        if gap <= want * 2.5 && self.cast_t <= 0.0 && v.abilities > 0 {
            self.cast_t = self.dice.range(1.8, 3.2);
            let slot = self.cast_slot % usize::from(v.abilities);
            self.cast_slot += 1;
            k.ability[slot] = true;
            self.stats.casts += 1;
            return k;
        }
        if gap <= want && self.swing_t <= 0.0 && !v.swinging {
            k.attack = true;
            k.up = above && dx.abs() < 24.0;
            self.swing();
        }
        k
    }

    fn swing(&mut self) {
        self.swing_t = self.skill.swing_gap * self.dice.range(0.9, 1.25);
        self.range_k = self.dice.range(self.skill.range_lo, self.skill.range_hi);
        self.stats.swings += 1;
    }

    /// Keys to get to `to` (feet, within `tol` px horizontally); `true` when there.
    pub fn go(&mut self, v: &View, nav: &mut Nav, to: V2, tol: f32) -> (Keys, bool) {
        let (gx, gy) = (to.x, to.y);
        let wide = tol.max(8.0);
        self.go_where(
            v,
            nav,
            to,
            tol,
            &move |f: V2| (f.x - gx).abs() <= wide && (f.y - gy).abs() <= 14.0,
            &move |f: V2| (f.x - gx).abs() <= tol && (f.y - gy).abs() <= 14.0,
        )
    }

    /// Keys to get to a standing place where `goal(feet)` holds (planned spots) / `there(feet)`
    /// (where we stand now); `key` names the destination (a new one replans) and `tol` is how
    /// close to it walking straight is enough.
    fn go_where(
        &mut self,
        v: &View,
        nav: &mut Nav,
        key: V2,
        tol: f32,
        goal: &dyn Fn(V2) -> bool,
        there: &dyn Fn(V2) -> bool,
    ) -> (Keys, bool) {
        let dt = v.dt.max(1e-4);
        let to = key;
        let changed = self
            .mover
            .target
            .is_none_or(|(p, t)| (p - to).length() > 20.0 || (t - tol).abs() > 0.5);
        if changed {
            // (A goal next to one just found unreachable: don't search again right away.)
            let near_failed = self.mover.no_route
                && self
                    .mover
                    .target
                    .is_some_and(|(p, _)| (p - to).length() < 96.0);
            self.mover.target = Some((to, tol));
            self.mover.plan.clear();
            self.mover.backoff = false;
            if !near_failed {
                self.mover.replan_t = 0.0;
                self.mover.no_route = false;
            }
        }
        if let Some((left, dir)) = self.mover.leap {
            self.mover.leap = (left > dt && !v.on_floor).then_some((left - dt, dir));
            let mut k = Keys::default();
            k.x(dir);
            k.jump = true;
            return (k, false);
        }
        if v.swimming {
            return self.swim(v, nav, to, tol, goal);
        }
        if self.mover.hop.is_some() {
            return self.go_continue(v, nav);
        }
        if there(v.feet) && v.on_floor {
            self.mover.plan.clear();
            return (Keys::default(), true);
        }
        if !v.on_floor {
            // Knocked into the air or falling: wait to land (steer a little toward the goal).
            let mut k = Keys::default();
            if (to.x - v.feet.x).abs() > tol {
                k.x((to.x - v.feet.x).signum() * 0.5);
            }
            return (k, false);
        }
        let Some(cur) = nav.spot_at(v.feet) else {
            // The planner doesn't see a floor here (a moving platform, a crumble): walk.
            let mut k = Keys::default();
            k.x((to.x - v.feet.x).signum());
            return (k, false);
        };
        self.mover.replan_t -= dt;
        let on_plan = self.mover.plan.iter().any(|e| e.from == cur);
        if (!on_plan && (!self.mover.plan.is_empty() || self.mover.replan_t <= 0.0))
            || self.mover.replan_t <= 0.0
        {
            let g = |s: (i32, i32)| goal(nav::spot_feet(s));
            match nav.plan(cur, &g, to, 4_000) {
                Some(p) => {
                    self.mover.plan = p;
                    self.mover.replan_t = 3.0;
                    self.mover.no_route = false;
                }
                None => {
                    self.note(format!(
                        "no route from {cur:?} ({:.0},{:.0}) to ({:.0},{:.0})",
                        v.feet.x, v.feet.y, to.x, to.y
                    ));
                    // No route (yet): walk straight at it and try again in a moment.
                    self.mover.no_route = true;
                    self.mover.plan.clear();
                    self.mover.replan_t = 1.0;
                }
            }
            self.stats.replans += 1;
            self.mover.slop = self.dice.range(-self.skill.sloppy_px, self.skill.sloppy_px);
        }
        let i = self
            .mover
            .plan
            .iter()
            .position(|e| e.from == cur)
            .unwrap_or(0);
        self.mover.plan.drain(..i.min(self.mover.plan.len()));
        // Walk along the floor to the next take-off.
        let next = self.mover.plan.iter().position(|e| !e.is_walk());
        let mut k = Keys::default();
        let Some(n) = next else {
            // Only walking left (or no route): straight there.
            let dx = to.x - v.feet.x;
            if dx.abs() > tol.min(3.0) {
                k.x(dx.signum());
            }
            self.watch_stuck(v, nav, cur, dt);
            return (k, false);
        };
        let e = self.mover.plan[n];
        let start = e.x + self.mover.slop;
        let dx = start - v.feet.x;
        let speed = v.vel.x.abs();
        let running_ok = e.pat.running
            && e.pat.dir0 != 0.0
            && v.vel.x.signum() == e.pat.dir0.signum()
            && speed >= self.params.run_speed * 0.75;
        let on_spot = e.from == cur;
        if on_spot && e.pat.running && !running_ok && !self.mover.backoff && dx.abs() < 14.0 {
            // Need a run-up: back off first.
            self.mover.backoff = true;
        }
        if !e.pat.running {
            self.mover.backoff = false;
        }
        if self.mover.backoff {
            let back = start - e.pat.dir0.signum() * 20.0;
            if (back - v.feet.x).abs() > 3.0 {
                k.x((back - v.feet.x).signum());
                self.watch_stuck(v, nav, cur, dt);
                return (k, false);
            }
            self.mover.backoff = false;
        }
        let ready = on_spot
            && if e.pat.running {
                running_ok && dx.abs() <= 7.0
            } else {
                dx.abs() <= 3.0 && speed < 40.0
            };
        if ready {
            if e.pat.jump && self.last.jump {
                // Let go of jump for a frame first.
                self.mover.prime = true;
                return (k, false);
            }
            self.mover.hop = Some(Hop {
                edge: e,
                t: 0.0,
                airborne: false,
                x0: v.feet.x,
            });
            self.mover.plan.remove(n);
            return self.go_continue(v, nav);
        }
        if dx.abs() > 2.0 || e.pat.running {
            let dir = if e.pat.running && dx.abs() <= 7.0 {
                e.pat.dir0
            } else {
                dx.signum()
            };
            k.x(dir);
        }
        self.watch_stuck(v, nav, cur, dt);
        (k, false)
    }

    /// In deep water: make for the route's next real floor. The surface carries us, so the only
    /// decisions are which way to paddle, when to jump out (the floor within a jump of the
    /// surface; until then the tide is left to do the lifting) and when to hold Down for
    /// something below.
    fn swim(
        &mut self,
        v: &View,
        nav: &mut Nav,
        to: V2,
        tol: f32,
        goal: &dyn Fn(V2) -> bool,
    ) -> (Keys, bool) {
        /// What a jump from the surface climbs (px), with a little to spare.
        const LEAP: f32 = 50.0;
        let dt = v.dt.max(1e-4);
        self.mover.hop = None;
        self.mover.backoff = false;
        self.mover.replan_t -= dt;
        if self.mover.replan_t <= 0.0 {
            self.mover.replan_t = 1.5;
            if let Some(cur) = nav.swim_spot(v.feet) {
                let g = |s: (i32, i32)| goal(nav::spot_feet(s));
                self.mover.plan = nav.plan(cur, &g, to, 4_000).unwrap_or_default();
                self.mover.no_route = self.mover.plan.is_empty();
            }
        }
        // The first floor out of this water on the way (or the next basin over a sill), and
        // where the route leaves for it.
        let ashore = self
            .mover
            .plan
            .iter()
            .find(|e| !nav.afloat(e.to) || !nav.same_water(e.from, e.to))
            .copied();
        let aim = ashore.map_or(to, |e| nav::spot_feet(e.to));
        let (dx, up) = (aim.x - v.feet.x, v.feet.y - aim.y);
        let mut k = Keys::default();
        if self.mover.plan.is_empty() {
            // No route yet: float (the next plan is made on the surface), don't leap at walls.
            return (k, false);
        }
        if up > LEAP {
            // Too high yet: wait under the take-off for the tide (keep clear of ledges above).
            let wait_x = ashore.map_or(aim.x, |e| e.x);
            if (wait_x - v.feet.x).abs() > 4.0 {
                k.x((wait_x - v.feet.x).signum());
            }
            return (k, false);
        }
        if dx.abs() > tol.clamp(2.0, 5.0) {
            k.x(dx.signum());
        }
        if up < -20.0 && dx.abs() < 24.0 {
            k.down = true;
        } else if up > -6.0 && dx.abs() < 84.0 || dx.abs() > 6.0 && v.vel.x.abs() < 8.0 {
            // Out onto it; or a wall is in the way: hop at it (jump let go of first).
            if !self.last.jump {
                self.mover.leap = Some((0.45, dx.signum()));
                k.jump = true;
            }
        }
        (k, false)
    }

    /// Runs the hop in progress.
    fn go_continue(&mut self, v: &View, nav: &mut Nav) -> (Keys, bool) {
        let dt = v.dt.max(1e-4);
        let Some(mut h) = self.mover.hop else {
            return (Keys::default(), false);
        };
        let p = h.edge.pat;
        let mut k = Keys::default();
        let dir = if h.t < p.turn_t { p.dir0 } else { p.dir1 };
        k.x(dir);
        // Jump: held from the start for half a second (a second press with an air jump, after
        // a frame released).
        k.jump = p.jump
            && match p.jump2_t {
                // (Released for the frame before the second press.)
                Some(j) => h.t < j - dt * 1.5 || (h.t >= j - dt * 0.5 && h.t < j + 0.5),
                None => h.t < 0.5,
            };
        k.dash = p.dash_t.is_some_and(|d| h.t >= d && h.t < d + dt * 1.5);
        if !v.on_floor {
            h.airborne = true;
        }
        h.t += dt;
        let landed = v.on_floor && (h.airborne || !p.jump) && h.t > 0.1;
        let walked_off = !p.jump && v.on_floor && !h.airborne && h.t > 0.6;
        if landed || walked_off || h.t > 2.8 {
            self.mover.hop = None;
            let now = nav.spot_at(v.feet);
            // (A landing a cell or two off along the same floor is fine: walk the rest.)
            let close = now.is_some_and(|n| n.1 == h.edge.to.1 && (n.0 - h.edge.to.0).abs() <= 3);
            if now != Some(h.edge.to) && !close {
                self.note(format!(
                    "slip {:?} -> {:?}: landed {:?} at ({:.0},{:.0}) after {:.2}s, from x {:.1} (planned {:.1}) {:?}",
                    h.edge.from, h.edge.to, now, v.feet.x, v.feet.y, h.t, h.x0, h.edge.x, h.edge.pat
                ));
                self.stats.slips += 1;
                nav.fail(h.edge.from, h.edge.to);
                self.mover.plan.clear();
            }
            self.mover.slop = self.dice.range(-self.skill.sloppy_px, self.skill.sloppy_px);
            return (Keys::default(), false);
        }
        self.mover.hop = Some(h);
        (k, false)
    }

    /// No progress along the floor for a while: the next step is blocked (an enemy, a gate
    /// the planner thinks open, a crate): plan around it.
    fn watch_stuck(&mut self, v: &View, nav: &mut Nav, cur: (i32, i32), dt: f32) {
        if (v.feet.x - self.mover.stuck_x).abs() > 6.0 {
            self.mover.stuck_x = v.feet.x;
            self.mover.stuck_t = 0.0;
            return;
        }
        self.mover.stuck_t += dt;
        if self.mover.stuck_t > 2.0 {
            self.mover.stuck_t = 0.0;
            let next = self.mover.plan.first().copied();
            self.note(format!(
                "stuck at ({:.0},{:.0}) spot {cur:?}, next {:?}",
                v.feet.x, v.feet.y, next
            ));
            if let Some(e) = self.mover.plan.first() {
                nav.fail(cur, e.to);
            }
            self.mover.plan.clear();
            self.mover.backoff = false;
            self.stats.slips += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::movement::{Contacts, Controller, MoveInput};
    use crate::logic::reach::Collider;
    use crate::logic::trials::TrialKind;
    use crate::logic::zone::ZoneDef;

    fn room(kind: TrialKind) -> ZoneDef {
        let path = format!(
            "{}/../../godot/levels/trials/{}.zone",
            env!("CARGO_MANIFEST_DIR"),
            kind.base_zone()
        );
        ZoneDef::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Plays the pilot's keys through the real controller against the tile collider (one
    /// frame of input lag, like key events), until it stands at `to` or time runs out.
    fn walk(z: &ZoneDef, from: V2, to: V2, secs: f32) -> (bool, V2, Stats) {
        let c = Collider::new(z);
        let tides = crate::logic::tide::tides(z);
        let params = MoveParams::default();
        let mut nav = Nav::new(z, params, &[]);
        let mut pilot = Pilot::new(Skill::COMPETENT, 7, params);
        let mut ctl = Controller::new(params);
        let (mut x, mut feet, mut vel) = (from.x, from.y, V2::ZERO);
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        let mut held = Keys::default();
        let mut prev = Keys::default();
        let order = Order {
            go: Some((to, 6.0)),
            ..Default::default()
        };
        while t < secs {
            let on_floor = c.on_floor(x, feet);
            ctl.water = crate::logic::tide::water_at(&tides, V2::new(x, feet), f64::from(t), 0.0);
            let v = View {
                swimming: ctl.water.deep() && !on_floor,
                t,
                dt,
                feet: V2::new(x, feet),
                vel,
                on_floor,
                facing: 1,
                hp: 10,
                max_hp: 10,
                alive: true,
                reach: 30.0,
                ..Default::default()
            };
            let keys = pilot.tick(&v, &mut nav, &order);
            // Last frame's keys act this frame.
            let input = MoveInput {
                x: f32::from(i8::from(held.right) - i8::from(held.left)),
                jump_pressed: held.jump && !prev.jump,
                jump_held: held.jump,
                dash_pressed: held.dash && !prev.dash,
                down: held.down,
                ..Default::default()
            };
            prev = held;
            held = keys;
            let contacts = Contacts {
                on_floor,
                wall: c.wall(x, feet),
            };
            let (nv, _) = ctl.step(dt, &input, contacts, vel);
            let (nx, nf, nv) = c.slide(x, feet, nv * dt, nv);
            x = nx;
            feet = nf;
            vel = nv;
            t += dt;
            if (x - to.x).abs() <= 6.0 && (feet - to.y).abs() <= 14.0 && c.on_floor(x, feet) {
                return (true, V2::new(x, feet), pilot.stats);
            }
        }
        (false, V2::new(x, feet), pilot.stats)
    }

    #[test]
    fn the_pilot_climbs_the_vault_shaft_to_the_upper_plate() {
        let z = room(TrialKind::Plates);
        let plates = crate::logic::trials::plates(&z);
        let lock1: Vec<V2> = plates
            .iter()
            .filter(|p| p.lock == 1)
            .map(|p| p.pos)
            .collect();
        let (lo, hi) = if lock1[0].y > lock1[1].y {
            (lock1[0], lock1[1])
        } else {
            (lock1[1], lock1[0])
        };
        let (ok, at, st) = walk(&z, lo, hi, 20.0);
        assert!(ok, "stuck at {at:?} (wanted {hi:?}), {st:?}");
        let (ok, at, st) = walk(&z, hi, lo, 20.0);
        assert!(ok, "down: stuck at {at:?} (wanted {lo:?}), {st:?}");
    }

    #[test]
    fn the_pilot_rides_a_tide_up_to_a_ledge_and_never_sticks_in_the_water() {
        let z = ZoneDef::parse(
            "zone t\nname T\nbiome tide\nmap 0 0\nlegend t tide 8 1 6 14\ngrid\n\
             ################\n\
             #..............#\n\
             #..............#\n\
             #........#######\n\
             #........#######\n\
             #........#######\n\
             #........#######\n\
             #........#######\n\
             #........#######\n\
             #t.P.....#######\n\
             ################\nend\n",
        )
        .unwrap();
        let ledge = V2::new(12.5 * 16.0, 48.0);
        let (ok, at, st) = walk(&z, z.spawn, ledge, 45.0);
        assert!(ok, "up: stuck at {at:?}, {st:?}");
        let bed = V2::new(2.5 * 16.0, 160.0);
        let (ok, at, st) = walk(&z, ledge, bed, 45.0);
        assert!(ok, "down: stuck at {at:?}, {st:?}");
    }

    /// The Tidelocks the way the smoke test's route bot goes: up both locks to the lever, back
    /// to the lock gate's side.
    #[test]
    fn the_pilot_rides_the_tidelocks() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../godot/levels/tidelocks.zone"
        );
        let z = ZoneDef::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let lever = z
            .objects
            .iter()
            .filter(|o| o.kind == crate::logic::zone::ObjKind::Lever)
            .map(|o| o.feet())
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        let (ok, at, st) = walk(&z, z.exit('1').unwrap().arrival, lever, 120.0);
        assert!(
            ok,
            "to the lever: stuck at {at:?} (wanted {lever:?}), {st:?}"
        );
        let out = z.exit('2').unwrap().arrival;
        let (ok, at, st) = walk(&z, lever, out, 120.0);
        assert!(
            ok,
            "to the way out: stuck at {at:?} (wanted {out:?}), {st:?}"
        );
    }

    #[test]
    fn the_pilot_walks_every_trial_room_end_to_end_with_real_keys() {
        for k in TrialKind::ALL {
            let z = room(k);
            // The far end of the spawn's floor (every room's goal side).
            let far_x = (z.width as f32 - 3.5) * crate::logic::zone::TILE;
            let to = V2::new(far_x, z.spawn.y);
            let (ok, at, st) = walk(&z, z.spawn, to, 90.0);
            assert!(ok, "{k:?}: stuck at {at:?} (wanted {to:?}), {st:?}");
        }
    }

    /// A pilot that always dodges what it reads, on an open floor at x = 200, facing one foe.
    fn reads(foe: Foe, secs: f32) -> Vec<(f32, Keys)> {
        let z = room(TrialKind::ALL[0]);
        let mut nav = Nav::new(&z, MoveParams::default(), &[]);
        let skill = Skill {
            dodge: 1.0,
            ..Skill::COMPETENT
        };
        let mut p = Pilot::new(skill, 3, MoveParams::default());
        let mut out = Vec::new();
        let calm = Foe {
            winding: false,
            threat: Threat::Strike,
            ..foe
        };
        for i in 0..((secs + 0.5) * 60.0) as u32 {
            let t = i as f32 / 60.0;
            // The telegraph starts half a second in.
            let seen = if t < 0.5 {
                calm
            } else {
                Foe {
                    wind_left: (foe.wind_left - (t - 0.5)).max(0.0),
                    ..foe
                }
            };
            let v = View {
                t,
                dt: 1.0 / 60.0,
                feet: V2::new(200.0, 160.0),
                on_floor: true,
                facing: 1,
                hp: 100,
                max_hp: 100,
                alive: true,
                reach: 30.0,
                foes: vec![seen],
                ..Default::default()
            };
            let k = p.tick(&v, &mut nav, &Order::default());
            if t >= 0.5 {
                out.push((t - 0.5, k));
            }
        }
        out
    }

    fn foe_at(dx: f32) -> Foe {
        let feet = V2::new(200.0 + dx, 160.0);
        Foe {
            id: 1,
            feet,
            center: feet - V2::new(0.0, 14.0),
            half_w: 10.0,
            alive: true,
            aggro: true,
            winding: true,
            wind_left: 0.55,
            hp: 50,
            max_hp: 50,
            ..Default::default()
        }
    }

    #[test]
    fn it_jumps_a_sweep_late_and_dashes_from_an_overhead_early() {
        let low = reads(
            Foe {
                threat: Threat::Low,
                ..foe_at(34.0)
            },
            0.6,
        );
        let (at, k) = low.iter().find(|(_, k)| k.jump).expect("jumps the sweep");
        assert!((0.35..0.56).contains(at) && !k.dash, "as it comes: {at}");
        let high = reads(
            Foe {
                threat: Threat::High,
                ..foe_at(34.0)
            },
            0.6,
        );
        let (at, k) = high.iter().find(|(_, k)| k.dash).expect("dashes away");
        assert!(k.left && !k.right, "away from it");
        // Never sooner than it can see it.
        assert!((0.15..0.4).contains(at), "{at}");
    }

    #[test]
    fn it_runs_in_under_a_beam() {
        let foe = Foe {
            threat: Threat::Beam(320.0),
            wind_left: 1.0,
            half_w: 42.0,
            ..foe_at(130.0)
        };
        let keys = reads(foe, 1.0);
        let (at, _) = keys.iter().find(|(_, k)| k.right).expect("runs in");
        assert!((0.15..0.4).contains(at), "after a reaction: {at}");
        assert!(keys.iter().all(|(_, k)| !k.left));
        assert!(keys.last().unwrap().1.right, "and keeps going");
    }

    #[test]
    fn it_hops_a_rolling_shell_only_as_it_arrives() {
        let shell = |dx: f32, sp: f32| Foe {
            winding: false,
            shielded: true,
            aggro: false,
            threat: Threat::Roll(sp),
            ..foe_at(dx)
        };
        let jumps = |f| reads(f, 0.6).iter().any(|(_, k)| k.jump);
        assert!(jumps(shell(90.0, -205.0)), "coming");
        assert!(!jumps(shell(90.0, 205.0)), "rolling away");
        assert!(!jumps(shell(190.0, -205.0)), "still far off");
    }

    #[test]
    fn a_singing_choir_is_fought_first() {
        let p = Pilot::new(Skill::COMPETENT, 1, MoveParams::default());
        let v = View {
            feet: V2::new(200.0, 160.0),
            ..Default::default()
        };
        let calm = |id, dx| Foe {
            id,
            winding: false,
            ..foe_at(dx)
        };
        let far = calm(2, 110.0);
        let pick = |foes: &[Foe]| p.pick_target(&v, foes, &Fight::Around(150.0)).unwrap().id;
        assert_eq!(pick(&[calm(1, 30.0), far]), 1, "the nearest");
        let sings = Foe {
            chanting: true,
            ..far
        };
        assert_eq!(pick(&[calm(1, 30.0), sings]), 2);
    }

    /// The Weeping Steps' still pools: out over the planks, pillar by pillar, to the quay.
    #[test]
    fn the_pilot_gets_out_of_still_pools() {
        let path = format!(
            "{}/../../godot/levels/weeping_steps.zone",
            env!("CARGO_MANIFEST_DIR")
        );
        let z = ZoneDef::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let exit = z.exit('2').unwrap().arrival;
        for x in [560.0, 677.0, 725.0, 830.0] {
            let (ok, at, _) = walk(&z, V2::new(x, 818.0), exit, 60.0);
            assert!(ok, "from the pool at {x}: stuck at {at:?}");
        }
    }
}
