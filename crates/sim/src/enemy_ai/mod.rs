//! Enemy brains: one small state machine per AI archetype (crawler, flyer, turret, brute,
//! dropper, boss), driven by the data-driven roster in [`defs`] (`godot/data/enemies.json`).
//!
//! Only the zone's simulation runs [`EnemyBrain::tick`]; everyone else restores the
//! replicated state ([`EnemyBrain::restore`] from `EntityState::ai`) to animate and telegraph.
//! Because the whole state machine is in that wire state, a zone that is made again
//! continues each fight where it was (mid-windup, mid-charge, boss phase and pattern).
//!
//! The brain never touches the engine: the Godot node feeds it a [`Sense`] (position, contacts,
//! targets) and applies the returned [`Drive`] with `move_and_slide`; attacks that spawn things
//! (projectiles, summons, telegraphs, boss cues) come out as [`BrainEvent`]s.

pub mod defs;

pub mod afterlit;
pub mod ambusher;
pub mod beacon;
mod bearer;
pub mod blinker;
mod boss;
pub mod bristler;
mod burrower;
pub mod champion;
pub mod chimer;
pub mod crusher;
pub mod cues;
pub mod douser;
pub mod drifter;
mod dropper;
mod duelist;
mod flyer;
pub mod footing;
mod grappler;
mod ground;
mod guard;
mod jetter;
pub mod keep;
pub mod keeper;
pub mod leaper;
pub mod life;
mod lobber;
pub mod mender;
pub mod pose;
mod pulser;
pub mod rare;
pub mod rebounder;
pub mod roller;
pub mod rouse;
mod rules;
pub mod scales;
pub mod show;
pub mod shroud;
mod skimmer;
mod sniper;
pub mod sough;
pub mod splicer;
pub mod summoner;
mod swarm;
mod turret;
mod warden;
pub mod wraith;

use coop_protocol::{AnimState, EnemyAi};

pub use defs::{
    Archetype, Elite, EliteTuning, EnemyDef, catalog, enemy_def, kind_id, projectile_def,
    projectile_id,
};

pub use footing::Footing;
pub use rules::Rules;
pub use sniper::LOCK as SNIPER_LOCK;

use super::math::{Rect, V2, approach};

/// State machine states (wire value `EnemyAi::mode`). Meanings per archetype are documented in
/// each archetype's module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Mode {
    /// Patrol / hover / rooted / cling / boss waiting (dormant when `phase == 0`).
    #[default]
    Idle = 0,
    Chase = 1,
    /// Telegraph before `n` (an [`AttackId`]); `aim` is the locked target point.
    Windup = 2,
    /// The attack `n` is live.
    Attack = 3,
    /// After an attack: slow, open to punishment.
    Recover = 4,
    /// Wall-stunned brute / staggered boss (takes extra damage).
    Stunned = 5,
    /// Dropper falling from its ceiling.
    Fall = 6,
    /// Dropper hunting on the ground.
    Prowl = 7,
    /// Dropper returning to its ceiling (`k` = 1 while rising).
    Climb = 8,
    /// Boss intro (roar; the arena seals).
    Intro = 9,
    /// Boss phase transition.
    PhaseShift = 10,
    /// Burrower diving back under the floor.
    Burrow = 11,
}

impl Mode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Mode::Chase,
            2 => Mode::Windup,
            3 => Mode::Attack,
            4 => Mode::Recover,
            5 => Mode::Stunned,
            6 => Mode::Fall,
            7 => Mode::Prowl,
            8 => Mode::Climb,
            9 => Mode::Intro,
            10 => Mode::PhaseShift,
            11 => Mode::Burrow,
            _ => Mode::Idle,
        }
    }
}

/// Attack ids (wire `EnemyAi::n`, `GameEvent::EnemyTelegraph::attack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum AttackId {
    #[default]
    None = 0,
    Lunge = 1,
    Dive = 2,
    Spit = 3,
    Charge = 4,
    Drop = 5,
    Pounce = 6,
    Slam = 7,
    Volley = 8,
    Summon = 9,
    Shards = 10,
    /// Guard's shield bash.
    Bash = 11,
    /// Burrower surfacing under a player.
    Erupt = 12,
    /// Lobber's spread of arcing bombs.
    Lob = 13,
    /// Swarm mite's dart.
    Dart = 14,
    /// Wraith boss: dash across the arena, leaving flames.
    Dash = 15,
    /// Wraith boss: leap above a player and dive onto the marked spot.
    Leap = 16,
    /// Wraith boss: fan of ember bolts.
    Fan = 17,
    /// Wraith boss: cling to a wall high up and shoot down.
    Perch = 18,
    /// Skimmer: a flat rake across a locked altitude (airborne players).
    Rake = 19,
    /// Grappler: a hook thrown at a player (reels them in).
    Hook = 20,
    /// Grappler: a quick snap at close range.
    Bite = 21,
    /// Summoner: calls dormant minions.
    Conjure = 22,
    /// Summoner: a burst around it when cornered.
    Hush = 23,
    /// Warden: a wall of wind rolling along the floor.
    Shove = 24,
    /// Gale boss: a dipping sweep across the arena.
    Swoop = 25,
    /// Gale boss: a wind-lance marked on every player.
    Lances = 26,
    /// Gale boss: pulls every player toward its mouth (gills open), then exhales.
    Inhale = 27,
    /// Gale boss: lands and sends gust waves along the floor.
    Squall = 28,
    /// Ambusher: the neck whips forward, low and long.
    Snap = 29,
    /// Roller: bowls along the floor in its shell.
    Roll = 30,
    /// Pulser: a ring burst around it.
    Toll = 31,
    /// Jetter: a burst of straight ink bolts.
    InkSpit = 32,
    /// Jetter: jets away backward, leaving an ink cloud.
    Jet = 33,
    /// Duelist: a low cut over the floor (jump it).
    Sweep = 34,
    /// Duelist: a smash in front and a short ground wave.
    Overhead = 35,
    /// Ferrymaster: slings his lamp in an arc.
    Throw = 36,
    /// Mender: a long phrase that ends in a healing chord.
    Chant = 37,
    /// Mender: a weak puff of salt when cornered.
    Puff = 38,
    /// Beacon boss: a lunging snap of the claw.
    Pincer = 39,
    /// Beacon boss: the lamp's sweeping beam.
    Beam = 40,
    /// Beacon boss: lobs lit barnacles.
    Barnacles = 41,
    /// Beacon boss: floods the harbour, lamp open.
    Surge = 42,
    /// Beacon boss: a sideways dash across the arena.
    Scuttle = 43,
    /// Beacon boss: falling lights on marked spots.
    Flares = 44,
    /// Leaper: springs in an arc onto a marked spot.
    Bound = 45,
    /// Sniper: a thin line, then one fast star-bolt at the farthest player.
    Glint = 46,
    /// Blinker: folds away and steps out beside someone (a ring marks the spot).
    Step = 47,
    /// Blinker: one posed cut.
    Reave = 48,
    /// Bearer: a short heavy butt.
    Stoop = 49,
    /// Crusher: both fists down, a ring all round.
    Press = 50,
    /// Splicer: ties its thread to an ally.
    Splice = 51,
    /// Scales boss: a pan dropped on a marked spot, waves both ways.
    Pan = 52,
    /// Scales boss: both pans swept low in front.
    Swing = 53,
    /// Scales boss: the beam tips, one side of the arena heavy, the other light.
    Tip = 54,
    /// Scales boss: lobs counterweights.
    Weights = 55,
    /// Scales boss: bobs drop on marked spots.
    Plumbfall = 56,
    /// Scales boss: spins across the arena, low enough to jump.
    Whirl = 57,
    // Mini-bosses: one per [`defs::Pattern`].
    Cleave = 58,
    Quake = 59,
    Rush = 60,
    Vault = 61,
    Hail = 62,
    Barrage = 63,
    Nova = 64,
    Downpour = 65,
    Plunge = 66,
    Own = 67,
    /// Rare foes: calling others.
    Call = 68,
    /// Drifter: gathers itself, then rolls along the floor.
    Tumble = 69,
    /// Douser: puts its cone on a burning lamp (a ring closes round it).
    Cap = 70,
    /// Douser: hops onto a marked spot, cone first (its "Drop").
    Snuff = 71,
    /// Shroud: the sheet goes up and comes down wide to both sides.
    Billow = 72,
    /// Rebounder: a charge that walls and beam ends throw back.
    Run = 73,
    /// Bristler: swells, then all its pins fly in a fan.
    Pins = 74,
    /// Bristler: a short jab with its needle.
    Jab = 75,
    /// Chimer: a hammer blow on the shared beat, a ring of sound along the floor.
    Strike = 76,
    /// Chimer: a shove between two strokes.
    Shoulder = 77,
    /// Keeper boss: a long low sweep with the broom, a roll of dust runs on (its "Sweep").
    Broom = 78,
    /// Keeper boss: the broom brought down on a marked spot, waves both ways.
    Beat = 79,
    /// Keeper boss: reaches out with its pole and caps a lamp.
    Reach = 93,
    /// Keeper boss: the great sheet falls over the whole room; a burning lamp's light spares.
    Cover = 94,
    /// Keeper boss: shakes mothballs out of a cloth, one player after another.
    Shake = 90,
    /// Keeper boss: turns out what sleeps in the wainscot.
    TurnOut = 91,
    /// Keeper boss: runs the whole room behind its broom and back, low enough to jump.
    SpringClean = 92,
    // Afterlit bosses ([`afterlit`]).
    /// The Colossus: its lamp-post swept low through everything in front.
    Reap = 80,
    /// The Colossus: the post driven into the floor; lamps of light stand up out of it.
    Plant = 81,
    /// The Kilnwraith: glass blown into the room, one bubble low and one high.
    Blow = 82,
    /// The Kilnwraith: both claws shut before it, and doors of fire run in from both ends of the hall.
    Shut = 83,
    /// The Soughmother: the great bell at her tail's end comes down before her.
    Knell = 84,
    /// The Soughmother: shut in her own wings, and out of them in a ring of plumes.
    Furl = 85,
    /// The Falselight: its whole tower comes over and down before it, lamp first.
    Landfall = 86,
    /// The Falselight: three blasts of its horn, not evenly apart, each along the floor.
    Foghorn = 87,
    /// The Counterpoise: the pan with the day in it goes out along the floor on its chain, and comes back.
    Lend = 88,
    /// The Counterpoise: hauled up by its own line, and let go.
    Settle = 89,
}

impl AttackId {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => AttackId::Lunge,
            2 => AttackId::Dive,
            3 => AttackId::Spit,
            4 => AttackId::Charge,
            5 => AttackId::Drop,
            6 => AttackId::Pounce,
            7 => AttackId::Slam,
            8 => AttackId::Volley,
            9 => AttackId::Summon,
            10 => AttackId::Shards,
            11 => AttackId::Bash,
            12 => AttackId::Erupt,
            13 => AttackId::Lob,
            14 => AttackId::Dart,
            15 => AttackId::Dash,
            16 => AttackId::Leap,
            17 => AttackId::Fan,
            18 => AttackId::Perch,
            19 => AttackId::Rake,
            20 => AttackId::Hook,
            21 => AttackId::Bite,
            22 => AttackId::Conjure,
            23 => AttackId::Hush,
            24 => AttackId::Shove,
            25 => AttackId::Swoop,
            26 => AttackId::Lances,
            27 => AttackId::Inhale,
            28 => AttackId::Squall,
            29 => AttackId::Snap,
            30 => AttackId::Roll,
            31 => AttackId::Toll,
            32 => AttackId::InkSpit,
            33 => AttackId::Jet,
            34 => AttackId::Sweep,
            35 => AttackId::Overhead,
            36 => AttackId::Throw,
            37 => AttackId::Chant,
            38 => AttackId::Puff,
            39 => AttackId::Pincer,
            40 => AttackId::Beam,
            41 => AttackId::Barnacles,
            42 => AttackId::Surge,
            43 => AttackId::Scuttle,
            44 => AttackId::Flares,
            45 => AttackId::Bound,
            46 => AttackId::Glint,
            47 => AttackId::Step,
            48 => AttackId::Reave,
            49 => AttackId::Stoop,
            50 => AttackId::Press,
            51 => AttackId::Splice,
            52 => AttackId::Pan,
            53 => AttackId::Swing,
            54 => AttackId::Tip,
            55 => AttackId::Weights,
            56 => AttackId::Plumbfall,
            57 => AttackId::Whirl,
            58 => AttackId::Cleave,
            59 => AttackId::Quake,
            60 => AttackId::Rush,
            61 => AttackId::Vault,
            62 => AttackId::Hail,
            63 => AttackId::Barrage,
            64 => AttackId::Nova,
            65 => AttackId::Downpour,
            66 => AttackId::Plunge,
            67 => AttackId::Own,
            68 => AttackId::Call,
            69 => AttackId::Tumble,
            70 => AttackId::Cap,
            71 => AttackId::Snuff,
            72 => AttackId::Billow,
            73 => AttackId::Run,
            74 => AttackId::Pins,
            75 => AttackId::Jab,
            76 => AttackId::Strike,
            77 => AttackId::Shoulder,
            78 => AttackId::Broom,
            79 => AttackId::Beat,
            93 => AttackId::Reach,
            94 => AttackId::Cover,
            90 => AttackId::Shake,
            91 => AttackId::TurnOut,
            92 => AttackId::SpringClean,
            80 => AttackId::Reap,
            81 => AttackId::Plant,
            82 => AttackId::Blow,
            83 => AttackId::Shut,
            84 => AttackId::Knell,
            85 => AttackId::Furl,
            86 => AttackId::Landfall,
            87 => AttackId::Foghorn,
            88 => AttackId::Lend,
            89 => AttackId::Settle,
            _ => AttackId::None,
        }
    }

    fn from_name(s: &str) -> Self {
        // (`+`: it goes over into the next, [`afterlit`].)
        match s.trim_end_matches('+') {
            "slam" => AttackId::Slam,
            "volley" => AttackId::Volley,
            "summon" => AttackId::Summon,
            "shards" => AttackId::Shards,
            "dash" => AttackId::Dash,
            "leap" => AttackId::Leap,
            "fan" => AttackId::Fan,
            "perch" => AttackId::Perch,
            "swoop" => AttackId::Swoop,
            "lances" => AttackId::Lances,
            "inhale" => AttackId::Inhale,
            "squall" => AttackId::Squall,
            "pincer" => AttackId::Pincer,
            "beam" => AttackId::Beam,
            "barnacles" => AttackId::Barnacles,
            "surge" => AttackId::Surge,
            "scuttle" => AttackId::Scuttle,
            "flares" => AttackId::Flares,
            "pan" => AttackId::Pan,
            "swing" => AttackId::Swing,
            "tip" => AttackId::Tip,
            "weights" => AttackId::Weights,
            "plumbfall" => AttackId::Plumbfall,
            "whirl" => AttackId::Whirl,
            "broom" => AttackId::Broom,
            "beat" => AttackId::Beat,
            "reach" => AttackId::Reach,
            "cover" => AttackId::Cover,
            "shake" => AttackId::Shake,
            "turnout" => AttackId::TurnOut,
            "clean" => AttackId::SpringClean,
            "reap" => AttackId::Reap,
            "plant" => AttackId::Plant,
            "blow" => AttackId::Blow,
            "shut" => AttackId::Shut,
            "knell" => AttackId::Knell,
            "furl" => AttackId::Furl,
            "landfall" => AttackId::Landfall,
            "foghorn" => AttackId::Foghorn,
            "lend" => AttackId::Lend,
            "settle" => AttackId::Settle,
            _ => AttackId::None,
        }
    }

    /// Name used by `sounds.attacks` in the roster.
    pub fn name(self) -> &'static str {
        match self {
            AttackId::None => "none",
            AttackId::Lunge => "lunge",
            AttackId::Dive => "dive",
            AttackId::Spit => "spit",
            AttackId::Charge => "charge",
            AttackId::Drop => "drop",
            AttackId::Pounce => "pounce",
            AttackId::Slam => "slam",
            AttackId::Volley => "volley",
            AttackId::Summon => "summon",
            AttackId::Shards => "shards",
            AttackId::Bash => "bash",
            AttackId::Erupt => "erupt",
            AttackId::Lob => "lob",
            AttackId::Dart => "dart",
            AttackId::Dash => "dash",
            AttackId::Leap => "leap",
            AttackId::Fan => "fan",
            AttackId::Perch => "perch",
            AttackId::Rake => "rake",
            AttackId::Hook => "hook",
            AttackId::Bite => "bite",
            AttackId::Conjure => "conjure",
            AttackId::Hush => "hush",
            AttackId::Shove => "shove",
            AttackId::Swoop => "swoop",
            AttackId::Lances => "lances",
            AttackId::Inhale => "inhale",
            AttackId::Squall => "squall",
            AttackId::Snap => "snap",
            AttackId::Roll => "roll",
            AttackId::Toll => "toll",
            AttackId::InkSpit => "ink_spit",
            AttackId::Jet => "jet",
            AttackId::Sweep => "sweep",
            AttackId::Overhead => "overhead",
            AttackId::Throw => "throw",
            AttackId::Chant => "chant",
            AttackId::Puff => "puff",
            AttackId::Pincer => "pincer",
            AttackId::Beam => "beam",
            AttackId::Barnacles => "barnacles",
            AttackId::Surge => "surge",
            AttackId::Scuttle => "scuttle",
            AttackId::Flares => "flares",
            AttackId::Bound => "bound",
            AttackId::Glint => "glint",
            AttackId::Step => "step",
            AttackId::Reave => "reave",
            AttackId::Stoop => "stoop",
            AttackId::Press => "press",
            AttackId::Splice => "splice",
            AttackId::Pan => "pan",
            AttackId::Swing => "swing",
            AttackId::Tip => "tip",
            AttackId::Weights => "weights",
            AttackId::Plumbfall => "plumbfall",
            AttackId::Whirl => "whirl",
            AttackId::Cleave => "cleave",
            AttackId::Quake => "quake",
            AttackId::Rush => "rush",
            AttackId::Vault => "vault",
            AttackId::Hail => "hail",
            AttackId::Barrage => "barrage",
            AttackId::Nova => "nova",
            AttackId::Downpour => "downpour",
            AttackId::Plunge => "plunge",
            AttackId::Own => "own",
            AttackId::Call => "call",
            AttackId::Tumble => "tumble",
            AttackId::Cap => "cap",
            AttackId::Snuff => "snuff",
            AttackId::Billow => "billow",
            AttackId::Run => "run",
            AttackId::Pins => "pins",
            AttackId::Jab => "jab",
            AttackId::Strike => "strike",
            AttackId::Shoulder => "shoulder",
            AttackId::Broom => "broom",
            AttackId::Beat => "beat",
            AttackId::Reach => "reach",
            AttackId::Cover => "cover",
            AttackId::Shake => "shake",
            AttackId::TurnOut => "turnout",
            AttackId::SpringClean => "clean",
            AttackId::Reap => "reap",
            AttackId::Plant => "plant",
            AttackId::Blow => "blow",
            AttackId::Shut => "shut",
            AttackId::Knell => "knell",
            AttackId::Furl => "furl",
            AttackId::Landfall => "landfall",
            AttackId::Foghorn => "foghorn",
            AttackId::Lend => "lend",
            AttackId::Settle => "settle",
        }
    }
}

/// One-off fight moments (wire `GameEvent::EnemyCue::cue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Cue {
    /// Boss fight starts (`arg` = phase 1).
    Intro = 1,
    /// Boss entered phase `arg`.
    Phase = 2,
    /// Boss staggered.
    Stagger = 3,
    /// Boss summons `arg` minions.
    Summon = 4,
    /// Nobody left standing: the fight resets.
    Reset = 5,
    /// A brute slammed into a wall.
    WallStun = 6,
}

impl Cue {
    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            1 => Cue::Intro,
            2 => Cue::Phase,
            3 => Cue::Stagger,
            4 => Cue::Summon,
            5 => Cue::Reset,
            6 => Cue::WallStun,
            _ => return None,
        })
    }

    /// For the log.
    pub fn name(self) -> &'static str {
        match self {
            Cue::Intro => "intro",
            Cue::Phase => "phase",
            Cue::Stagger => "stagger",
            Cue::Summon => "summon",
            Cue::Reset => "reset",
            Cue::WallStun => "wall-stun",
        }
    }
}

/// What the enemy perceives this tick.
#[derive(Debug, Clone, Copy)]
pub struct Sense<'a> {
    pub dt: f32,
    /// Feet (bottom-centre of the hurtbox).
    pub pos: V2,
    pub vel: V2,
    pub on_floor: bool,
    /// -1 wall on the left, 1 on the right, 0 none.
    pub wall: i8,
    pub on_ceiling: bool,
    /// No floor just ahead (in the facing direction) while standing: a ledge or a pit.
    pub ledge: bool,
    /// Feet of living, targetable players in the zone.
    pub targets: &'a [V2],
    /// Players in the zone (attack pattern scaling).
    pub players: u32,
    /// Per target (same order as `targets`): in the air (jumping, falling, riding a current).
    /// Empty = unknown (all grounded).
    pub airborne: &'a [bool],
    /// Wardens: the feet of the nearest other living warden in the zone, if any.
    /// Menders: the feet of the nearest living foe they can heal.
    pub partner: Option<V2>,
    /// Menders: a foe they can heal within their range is hurt.
    pub wounded: bool,
    /// Splicers: every living foe they may tie to (entity id, feet).
    pub allies: &'a [(u32, V2)],
    /// The terrain, for the kinds that ask for it ([`EnemyDef::needs_footing`]); `None` = unknown.
    pub footing: Option<Footing<'a>>,
    /// Rare foes: spikes they keep off.
    pub hazards: &'a [Rect],
    /// Sluicejaw: how high the tide round its feet stands, 0 low .. 1 high; `None`: no tide there.
    pub water: Option<f32>,
    /// The zone's lights and lamps as they are now (the Eaves); `None`: it has none.
    pub light: Option<&'a super::daylight::Daylight>,
    /// The clock everybody shares (s; chimers strike on it), and the seconds the zone has run: those never
    /// jump, whatever becomes of the clock.
    pub clock: f64,
    pub time: f64,
}

/// What stands around a foe, for the kinds that care ([`Sense`] has the details).
#[derive(Debug, Clone, Copy, Default)]
pub struct Around<'a> {
    pub partner: Option<V2>,
    pub wounded: bool,
    pub allies: &'a [(u32, V2)],
    pub footing: Option<Footing<'a>>,
    pub hazards: &'a [Rect],
    pub water: Option<f32>,
    /// The terrain, for keeping it inside ([`keep`]).
    pub bounds: Option<keep::Bounds<'a>>,
}

impl<'a> Sense<'a> {
    pub fn new(dt: f32, pos: V2, targets: &'a [V2]) -> Self {
        Self {
            dt,
            pos,
            vel: V2::ZERO,
            on_floor: true,
            wall: 0,
            on_ceiling: false,
            ledge: false,
            targets,
            players: 1,
            airborne: &[],
            partner: None,
            wounded: false,
            allies: &[],
            footing: None,
            hazards: &[],
            water: None,
            light: None,
            clock: 0.0,
            time: 0.0,
        }
    }

    /// Nothing solid between two points, as far as it knows.
    pub fn sees(&self, a: V2, b: V2) -> bool {
        self.footing.is_none_or(|f| f.clear(a, b))
    }
}

/// Movement request for the node: horizontal velocity, optional vertical velocity (`None` keeps
/// the physics one), gravity on/off, and an optional teleport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drive {
    pub vx: f32,
    pub vy: Option<f32>,
    pub gravity: bool,
    pub snap: Option<V2>,
}

impl Drive {
    pub fn ground(vx: f32) -> Self {
        Self {
            vx,
            vy: None,
            gravity: true,
            snap: None,
        }
    }

    pub fn fly(v: V2) -> Self {
        Self {
            vx: v.x,
            vy: Some(v.y),
            gravity: false,
            snap: None,
        }
    }

    pub fn hold() -> Self {
        Self::fly(V2::ZERO)
    }
}

/// Side effects of a tick or a hit, drained by the owner.
#[derive(Debug, Clone, PartialEq)]
pub enum BrainEvent {
    /// A telegraph started (`aim` = locked target point).
    Telegraph {
        attack: AttackId,
        secs: f32,
        aim: V2,
    },
    /// Launch a projectile (`kind` from the roster's projectile table).
    Fire {
        kind: u8,
        pos: V2,
        vel: V2,
        delay: f32,
    },
    Cue {
        cue: Cue,
        arg: u8,
    },
    /// Boss: wake `count` dormant minions.
    Summon {
        count: u8,
    },
    /// Mender: every other foe it can heal within `range` px gets `pct` % of its Max HP back.
    Heal {
        range: f32,
        pct: u8,
    },
    /// Rare foe: every other ordinary foe within `range` px comes to it.
    Call {
        range: f32,
    },
    /// It puts a cap on a wakelamp (an index of [`super::daylight::Daylight::lamps`]) for `secs`, or until
    /// players have struck it `blows` times.
    CapLamp {
        lamp: u8,
        secs: f32,
        blows: u8,
    },
    /// It takes the cap off again.
    UncapLamp {
        lamp: u8,
    },
    /// Came back to life at home.
    Respawned,
}

/// Outcome of applying damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitResult {
    Ignored,
    Damaged,
    /// An elite shield absorbed it (applied, no HP lost).
    Shielded,
    /// A guard's shield turned it aside (applied, no HP lost).
    Blocked,
    Killed,
}

fn union(a: &Rect, b: &Rect) -> Rect {
    let (x0, y0) = (a.pos.x.min(b.pos.x), a.pos.y.min(b.pos.y));
    let x1 = (a.pos.x + a.size.x).max(b.pos.x + b.size.x);
    let y1 = (a.pos.y + a.size.y).max(b.pos.y + b.size.y);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

#[derive(Debug, Clone)]
pub struct EnemyBrain {
    pub def: &'static EnemyDef,
    /// Enemy level (from the zone): scales HP, damage and XP.
    pub level: u16,
    /// Its zone's ([`Self::set_rules`] also makes it as strong as they say).
    pub rules: Rules,
    pub elite: Elite,
    /// Elite shield hits left.
    pub shield: u8,
    /// A splicer's line holds on it: hits do [`splicer::TIED_PCT`] % (every client sets it each
    /// frame from the splicers' replicated state; not on the wire itself).
    pub tied: bool,
    /// A Warding elite stands near ([`crate::dusk::WARD_RADIUS`]).
    pub warded: bool,
    /// It stands in a light (the Eaves; the zone and every client find that out each frame).
    pub in_light: bool,
    pub hp: i32,
    /// Current max HP (kind x level x elite, scaled for the number of players).
    pub max_hp: i32,
    pub facing: i8,
    pub home: V2,
    pub mode: Mode,
    /// Time left in the current mode.
    pub t: f32,
    /// Attack cooldown (boss volley: time to the next orb).
    pub cd: f32,
    pub aim: V2,
    pub n: AttackId,
    pub k: u8,
    pub r: u8,
    /// Boss phase (0 = dormant / not engaged).
    pub phase: u8,
    pub meter: u8,
    /// Mini-bosses: which move comes next, and the place of something of theirs that stays. A part of the giant: what a
    /// blow on it counts for, percent.
    pub w: u8,
    pub spot: Option<V2>,
    /// A part of the giant: how large it is now, if not as its kind says. (Whoever shows it knows from the giant.)
    pub bulk: Option<V2>,
    /// Mini-bosses (simulation only): how long until each move may be used again, and what their own
    /// thing keeps count of between ticks.
    pub mini: champion::Local,
    /// Seconds it stays roused by a far shot ([`rouse`]; ordinary foes: replicated in `meter`,
    /// with the stage in `phase`).
    rouse_t: f32,
    /// Seconds in the current rouse stage without getting anywhere (bosses: with nobody close).
    rouse_wait: f32,
    /// What the next hit counts towards a boss's stagger, percent of a blow (a bow's arrows are
    /// light: `ranged.json` `stagger_pct`); back to 100 after it.
    pub blow_pct: u8,
    /// Percent of a hit in the stagger meter beyond its whole ones (simulation only).
    meter_part: u16,
    /// Chasing speed multiplier this tick (1 unless roused by someone far).
    haste: f32,
    /// Whether a target is in aggro range (music, bots).
    pub aggro: bool,
    /// Droppers: a ceiling to hang from was found above the spawner.
    pub has_ceiling: bool,
    /// Boss minion: stays dormant until summoned, never respawns on its own or from a rest.
    pub summon_only: bool,
    /// Percent of its harm (a boss's helper: `BossParams::helper_harm_pct`).
    pub harm_pct: i32,
    /// Spawner always spawns an elite.
    pub forced_elite: bool,
    /// Lives so far (seeds the elite roll of each respawn).
    pub lives: u32,
    /// Factor on the wind-ups that start from now on (`logic/assist.rs`; simulation only, 1 with
    /// anybody else in the zone).
    pub windup_mul: f32,
    /// The factor the current wind-up started with.
    stretch: f32,
    pub events: Vec<BrainEvent>,
    players: u32,
    clock: f32,
    stun_t: f32,
    /// Bristlers: seconds since the last blow. Chimers: the stroke its arms are up for. (Simulation only.)
    since_blow: f32,
    stroke: Option<chimer::Stroke>,
    /// Dead: time until it comes back by itself (infinite: only a rest brings it back).
    respawn_t: f32,
    /// Dead, and someone rested since: it returns once nobody can see its home.
    rested: bool,
    flash_t: f32,
    lonely_t: f32,
    /// Where it patrols since it couldn't get home from where it went: (the home that was, x).
    /// Not replicated: a zone made again finds out the same way.
    post: Option<(V2, f32)>,
}

impl EnemyBrain {
    /// One of the usual world ([`Rules::USUAL`]).
    pub fn new(def: &'static EnemyDef, home: V2, level: u16) -> Self {
        Self::with_rules(def, home, level, Rules::USUAL)
    }

    pub fn with_rules(def: &'static EnemyDef, home: V2, level: u16, rules: Rules) -> Self {
        let mut b = Self {
            def,
            level: level.max(1),
            rules,
            elite: Elite::None,
            shield: 0,
            tied: false,
            warded: false,
            in_light: false,
            hp: 1,
            max_hp: 1,
            facing: -1,
            home,
            mode: Mode::Idle,
            t: 0.0,
            cd: 0.0,
            aim: V2::ZERO,
            n: AttackId::None,
            k: 0,
            r: 0,
            phase: 0,
            meter: 0,
            w: 0,
            spot: None,
            bulk: None,
            mini: champion::Local::default(),
            rouse_t: 0.0,
            rouse_wait: 0.0,
            blow_pct: 100,
            meter_part: 0,
            haste: 1.0,
            aggro: false,
            has_ceiling: false,
            summon_only: false,
            harm_pct: 100,
            forced_elite: false,
            lives: 0,
            windup_mul: 1.0,
            stretch: 1.0,
            events: Vec::new(),
            players: 1,
            clock: home.x * 0.37,
            stun_t: 0.0,
            since_blow: f32::INFINITY,
            stroke: None,
            respawn_t: 0.0,
            rested: false,
            flash_t: 0.0,
            lonely_t: 0.0,
            post: None,
        };
        b.max_hp = b.base_max_hp();
        b.hp = b.max_hp;
        b.w = b.usual_w();
        if def.archetype == Archetype::Dropper {
            b.mode = Mode::Prowl;
        }
        b
    }

    /// Its zone goes by other rules now: it is made anew by them, whole.
    pub fn set_rules(&mut self, rules: Rules) {
        self.rules = rules;
        self.max_hp = self.base_max_hp();
        if self.alive() {
            self.hp = self.max_hp;
        }
    }

    /// Dropper: hang from the ceiling at `anchor` (feet while hanging).
    pub fn set_ceiling(&mut self, anchor: Option<V2>) {
        if self.def.archetype != Archetype::Dropper {
            return;
        }
        match anchor {
            Some(a) => {
                self.has_ceiling = true;
                self.home = a;
                self.mode = Mode::Idle;
            }
            None => {
                self.has_ceiling = false;
                self.mode = Mode::Prowl;
            }
        }
    }

    /// Boss minion: starts dormant (dead, never respawns until [`Self::activate`]).
    pub fn make_summon_only(&mut self) {
        self.summon_only = true;
        self.hp = 0;
        self.respawn_t = f32::INFINITY;
    }

    pub fn catalog_elite() -> &'static EliteTuning {
        &catalog().elite
    }

    /// Unscaled max HP: kind x level x elite.
    pub fn base_max_hp(&self) -> i32 {
        let hp = catalog().level_scaling.hp(self.def.hp, self.level);
        let mul = if self.def.is_boss() || self.def.is_part() {
            self.rules.boss_hp
        } else {
            self.rules.hp
        };
        let hp = ((hp as f32) * mul).round() as i32;
        if self.elite.is_elite() {
            ((hp as f32) * Self::catalog_elite().hp_mul).round() as i32
        } else {
            hp
        }
    }

    /// Damage scaled by level and elite (not by player count; the victim does that).
    pub fn scale_damage(&self, base: i32) -> i32 {
        let d = catalog().level_scaling.damage(base, self.level);
        let d = if d > 0 {
            (d * self.harm_pct / 100).max(1)
        } else {
            d
        };
        let d = if d > 0 {
            ((d as f32) * self.rules.harm).round().max(1.0) as i32
        } else {
            d
        };
        if self.elite.is_elite() && d > 0 {
            ((d as f32) * Self::catalog_elite().damage_mul).round() as i32
        } else {
            d
        }
    }

    pub fn xp(&self) -> u32 {
        let xp = catalog().level_scaling.xp(self.def.xp, self.level);
        if self.elite.is_elite() {
            ((xp as f32) * Self::catalog_elite().xp_mul).round() as u32
        } else {
            xp
        }
    }

    /// Loot rolls a kill grants each player.
    pub fn loot_rolls(&self) -> u32 {
        self.def.loot_rolls
            + if self.elite.is_elite() {
                Self::catalog_elite().extra_loot_rolls
            } else {
                0
            }
    }

    /// Sets the elite modifier (simulation on spawn, puppets from snapshots). Returns true if it
    /// changed (the caller re-applies player scaling via [`Self::rescale`]).
    pub fn set_elite(&mut self, e: Elite) -> bool {
        if self.def.is_boss()
            || matches!(
                self.def.archetype,
                Archetype::Champion | Archetype::Rare | Archetype::Part
            )
            || e == self.elite
        {
            return false;
        }
        self.elite = e;
        self.shield = if e == Elite::Shielded {
            Self::catalog_elite().shield_hits
        } else {
            0
        };
        true
    }

    /// Movement/recovery multiplier (fast elites).
    pub fn speed_mul(&self) -> f32 {
        let room = self.rules.speed;
        if self.elite == Elite::Fast {
            Self::catalog_elite().fast_mul * room
        } else {
            room
        }
    }

    /// Hurtbox size (elites are bigger).
    pub fn size(&self) -> V2 {
        let s = self.bulk.unwrap_or(self.def.size_v());
        if self.elite.is_elite() {
            s * (1.0 + (Self::catalog_elite().scale - 1.0) * 0.6)
        } else {
            s * champion::scale(self)
        }
    }

    /// Where its warning mark stands (unscaled px from the feet, facing right).
    pub fn warn_at(&self) -> [f32; 2] {
        // (Spinning low, the Counterpoise is a third of its height.)
        if self.n == AttackId::Whirl {
            return [0.0, -64.0];
        }
        // (So is the Caretaker behind its broom.)
        if keeper::cleaning(self) {
            return [10.0, -66.0];
        }
        self.def.warn_at.unwrap_or([0.0, -self.def.size[1]])
    }

    /// Visual scale.
    pub fn visual_scale(&self) -> f32 {
        if self.elite.is_elite() {
            Self::catalog_elite().scale
        } else {
            champion::scale(self)
        }
    }

    /// Changes max HP (player-count scaling), keeping the HP fraction.
    pub fn rescale(&mut self, new_max: i32) {
        self.hp = super::coop::rescale_hp(self.hp, self.max_hp, new_max);
        self.max_hp = new_max.max(1);
    }

    pub fn alive(&self) -> bool {
        self.hp > 0
    }

    /// Gives back `pct` % of Max HP (a mender's chord). Returns the HP gained.
    pub fn heal(&mut self, pct: u8) -> i32 {
        if !self.alive() {
            return 0;
        }
        let before = self.hp;
        let gain = (self.max_hp as f32 * f32::from(pct) / 100.0).ceil() as i32;
        self.hp = (self.hp + gain).min(self.max_hp);
        self.hp - before
    }

    pub fn flashing(&self) -> bool {
        self.flash_t > 0.0
    }

    /// Local cosmetic hit flash (also used on the players' screens for instant feedback).
    pub fn flash(&mut self) {
        self.flash_t = 0.12;
    }

    /// True during a telegraph.
    pub fn winding_up(&self) -> bool {
        self.alive() && self.mode == Mode::Windup
    }

    /// True during the windup + live part of an attack.
    pub fn attacking(&self) -> bool {
        self.alive() && matches!(self.mode, Mode::Windup | Mode::Attack)
    }

    /// Boss fight running (engaged, not dead).
    pub fn fight_active(&self) -> bool {
        self.def.is_boss() && self.alive() && self.phase > 0
    }

    /// Hanging from its ceiling (droppers): drawn upside down, harmless body, hard to spot.
    pub fn hanging(&self) -> bool {
        self.has_ceiling
            && match self.mode {
                Mode::Idle => true,
                Mode::Windup => self.n == AttackId::Drop,
                Mode::Climb => self.k == 1,
                _ => false,
            }
    }

    /// Takes extra damage right now (stunned brute, staggered boss).
    pub fn vulnerable(&self) -> bool {
        self.mode == Mode::Stunned
            || (self.def.ai.boss.style == "sough" && sough::inhaling(self))
            || beacon::lamp_open(self)
            || keeper::tangled(self)
            || champion::open(self)
            || rare::open(self)
            || (matches!(
                self.def.archetype,
                Archetype::Ambusher | Archetype::Leaper | Archetype::Blinker | Archetype::Shroud
            ) && self.mode == Mode::Recover)
            || self.def.archetype == Archetype::Bristler && bristler::bare(self)
            || self.def.archetype == Archetype::Douser
                && self.mode == Mode::Recover
                && self.n == AttackId::Snuff
    }

    /// Something of it is open right now (drawn in the gold of an opening).
    pub fn opening(&self) -> bool {
        self.vulnerable() || scales::eye_open(self)
    }

    /// The boxes players' hits land on for a body standing at `feet`: the hurtbox, plus what an
    /// attack stretches out of it (an ambusher's neck, the beacon boss's open lamp).
    pub fn hurt_rect(&self, feet: V2) -> Rect {
        let s = self.size();
        let body = Rect::from_feet(feet, s.x, s.y);
        if self.def.archetype == Archetype::Ambusher
            && matches!(self.mode, Mode::Attack | Mode::Recover)
        {
            return union(&body, &self.front_box(self.def.ai.strike, feet));
        }
        if beacon::lamp_open(self) {
            let l = beacon::lamp(self, feet);
            return union(&body, &Rect::new(l.x - 16.0, l.y - 16.0, 32.0, 32.0));
        }
        scales::hurt_rect(self, feet)
            .or_else(|| keeper::hurt_rect(self, feet))
            .unwrap_or(body)
    }

    /// An open weak spot (the scales boss's eye while its arena is tipped, the keeper boss's light while it is tangled): its box, and what a
    /// slash on it and a shot through it are worth, percent. The attacker's client looks and puts it in the hit's damage
    /// (the zone doesn't know where on the body a hit landed).
    pub fn weak_spot(&self, feet: V2) -> Option<(Rect, [i32; 2])> {
        let bp = &self.def.ai.boss;
        let spot = scales::eye_box(self, feet).or_else(|| keeper::light_box(self, feet));
        spot.map(|r| (r, [bp.eye_pct, bp.eye_shot_pct]))
    }

    /// What `damage` is worth on it while it is tied to a splicer.
    pub fn tied_damage(&self, damage: i32) -> i32 {
        if self.tied {
            (damage * splicer::TIED_PCT / 100).max(1)
        } else {
            damage
        }
    }

    /// What `damage` with this knockback is worth on it: a splicer's line, a mini-boss's shell...
    pub fn worth(&self, damage: i32, knock: V2) -> i32 {
        let mut d = self.tied_damage(damage);
        if self.warded {
            d = (d * crate::dusk::WARD_PCT / 100).max(1);
        }
        match self.def.archetype {
            Archetype::Champion => (d * champion::damage_pct(self, knock) / 100).max(1),
            Archetype::Rare => (d * rare::damage_pct(self) / 100).max(1),
            Archetype::Part => (i64::from(d) * i64::from(self.w) / 100).max(1) as i32,
            Archetype::Drifter if !drifter::thick(self) => (d * drifter::LOOSE_PCT / 100).max(1),
            _ => d,
        }
    }

    /// The part of the body that hurts on touch.
    pub fn contact_rect(&self, feet: V2) -> Rect {
        let s = self.size();
        beacon::contact_rect(self, feet)
            .or_else(|| scales::contact_rect(self, feet))
            .or_else(|| keeper::contact_rect(self, feet))
            .unwrap_or_else(|| Rect::from_feet(feet, s.x, s.y).inset(self.def.contact_inset))
    }

    /// A `[x, y, w, h]` box from the roster (relative to the feet, facing right) in the world.
    fn front_box(&self, b: [f32; 4], feet: V2) -> Rect {
        let k = self.visual_scale();
        let (x, y, w, h) = (b[0] * k, b[1] * k, b[2] * k, b[3] * k);
        let left = if self.facing >= 0 { x } else { -x - w };
        Rect::new(feet.x + left, feet.y + y, w, h)
    }

    /// The live melee strike right now, if any (every client checks its own player against it,
    /// like the body): its box, damage (level and elite applied) and knockback multiplier.
    pub fn strike(&self, feet: V2) -> Option<(Rect, i32, f32)> {
        if !self.alive() || self.mode != Mode::Attack {
            return None;
        }
        let ap = &self.def.ai;
        let dmg = self.scale_damage(self.def.attack);
        if self.def.archetype == Archetype::Champion {
            return champion::strike(self, feet).map(|r| (r, dmg, self.def.knockback));
        }
        if self.def.archetype == Archetype::Rare {
            return rare::strike(self, feet).map(|r| (r, dmg, self.def.knockback));
        }
        if let Some(r) = scales::pan_rect(self).or_else(|| keeper::beat_rect(self)) {
            return Some((r, dmg, self.def.knockback));
        }
        let b = match self.n {
            AttackId::Snap | AttackId::Sweep | AttackId::Reave | AttackId::Stoop => ap.strike,
            AttackId::Overhead | AttackId::Shoulder => ap.strike_over,
            AttackId::Jab => ap.strike,
            AttackId::Strike if chimer::lands(self) => ap.strike,
            AttackId::Billow if shroud::strikes(self) => ap.strike,
            AttackId::Snuff if self.k == 1 => ap.strike,
            AttackId::Pincer => ap.boss.pincer_box,
            AttackId::Swing => scales::swing_box(self)?,
            AttackId::Broom => keeper::broom_box(self)?,
            _ => afterlit::strike_box(self)?,
        };
        Some((self.front_box(b, feet), dmg, self.def.knockback))
    }

    /// Body contact damage and knockback multiplier right now (unscaled for players), if the
    /// body is dangerous.
    pub fn contact_damage(&self) -> Option<(i32, f32)> {
        if !self.alive() {
            return None;
        }
        let d = self.def;
        let (base, knock) = match d.archetype {
            Archetype::Crawler | Archetype::Flyer => {
                if self.mode == Mode::Attack {
                    (d.attack, d.knockback)
                } else {
                    (d.contact, 1.0)
                }
            }
            Archetype::Turret => (d.contact, 1.0),
            Archetype::Brute => match self.mode {
                Mode::Attack => (d.attack, d.knockback),
                Mode::Stunned => (0, 1.0),
                _ => (d.contact, 1.0),
            },
            Archetype::Dropper => {
                if self.hanging() {
                    (0, 1.0)
                } else if matches!(self.mode, Mode::Attack | Mode::Fall) {
                    (d.attack, d.knockback)
                } else {
                    (d.contact, 1.0)
                }
            }
            Archetype::Boss => {
                if self.phase == 0
                    || self.mode == Mode::Intro
                    || scales::harmless(self)
                    || keeper::harmless(self)
                {
                    (0, 1.0)
                } else if self.mode == Mode::Attack
                    && matches!(
                        self.n,
                        AttackId::Dash
                            | AttackId::Leap
                            | AttackId::Swoop
                            | AttackId::Inhale
                            | AttackId::Scuttle
                            | AttackId::Whirl
                            | AttackId::SpringClean
                    )
                    || sough::dropping(self)
                    || afterlit::charging(self)
                {
                    (d.attack, d.knockback)
                } else {
                    (d.contact, 1.0)
                }
            }
            Archetype::Guard
            | Archetype::Swarm
            | Archetype::Lobber
            | Archetype::Skimmer
            | Archetype::Grappler
            | Archetype::Warden
            | Archetype::Summoner => {
                if self.mode == Mode::Attack {
                    (d.attack, d.knockback)
                } else {
                    (d.contact, 1.0)
                }
            }
            Archetype::Burrower => match self.mode {
                Mode::Attack => (d.attack, d.knockback),
                Mode::Recover => (d.contact, 1.0),
                _ => (0, 1.0),
            },
            Archetype::Champion => (champion::contact(self), d.knockback),
            Archetype::Rare => (rare::contact(self), 1.0),
            // A lantern is a lantern until it snaps; stretched out it is harmless.
            Archetype::Ambusher | Archetype::Part => (0, 1.0),
            Archetype::Roller => match self.mode {
                Mode::Attack => (d.attack, d.knockback),
                Mode::Stunned => (0, 1.0),
                _ => (d.contact, 1.0),
            },
            // Limp after a toll.
            Archetype::Pulser if self.mode == Mode::Recover => (0, 1.0),
            // Stuck in the floor; a hole between two places, or bowed and open.
            Archetype::Leaper => match self.mode {
                Mode::Attack => (d.attack, d.knockback),
                Mode::Recover => (0, 1.0),
                _ => (d.contact, 1.0),
            },
            Archetype::Blinker
                if self.mode == Mode::Recover || self.n == AttackId::Step && self.attacking() =>
            {
                (0, 1.0)
            }
            Archetype::Drifter | Archetype::Rebounder => match self.mode {
                Mode::Attack => (d.attack, d.knockback),
                Mode::Stunned => (0, 1.0),
                _ => (d.contact, 1.0),
            },
            // On its way down it is the cone that lands; stuck under it, it hurts nobody.
            Archetype::Douser => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Snuff) => (d.attack, d.knockback),
                (Mode::Recover, _) | (_, AttackId::Cap) => (0, 1.0),
                _ => (d.contact, 1.0),
            },
            // Furniture, or something flat on the floor.
            Archetype::Shroud => match self.mode {
                Mode::Idle | Mode::Intro | Mode::Recover => (0, 1.0),
                _ => (d.contact, 1.0),
            },
            Archetype::Bristler if bristler::bare(self) => (0, 1.0),
            Archetype::Pulser
            | Archetype::Bristler
            | Archetype::Chimer
            | Archetype::Jetter
            | Archetype::Duelist
            | Archetype::Mender
            | Archetype::Sniper
            | Archetype::Blinker
            | Archetype::Bearer
            | Archetype::Crusher
            | Archetype::Splicer => (d.contact, 1.0),
        };
        let dmg = self.scale_damage(base);
        (dmg > 0).then_some((dmg, knock))
    }

    /// Applies a hit with no direction (see [`Self::take_hit_from`]).
    pub fn take_hit(&mut self, damage: i32) -> HitResult {
        self.take_hit_from(damage, V2::ZERO)
    }

    /// Can't be touched at all: under the floor (burrowers), between two places (blinkers).
    pub fn untouchable(&self) -> bool {
        self.def.archetype == Archetype::Burrower
            && matches!(
                self.mode,
                Mode::Idle | Mode::Chase | Mode::Windup | Mode::Burrow
            )
            || blinker::folded(self)
            || champion::untouchable(self)
            || self.def.is_part() && self.k == 1
    }

    /// Whether a blade or an ability can meet it at all (what isn't there gives no footing for a
    /// pogo either).
    pub fn touchable(&self) -> bool {
        self.alive() && !self.untouchable()
    }

    /// Whether a blow that pushes it by `knock` may come to nothing because of what it does in the next
    /// moment: slip away, or turn its guard to it. Whoever strikes sees it a little late, and can't tell.
    pub fn may_foil(&self, knock: V2) -> bool {
        let sideways = knock.x.abs() > knock.y.abs();
        match self.def.archetype {
            Archetype::Burrower | Archetype::Blinker | Archetype::Champion | Archetype::Part => {
                true
            }
            Archetype::Guard | Archetype::Warden => sideways,
            Archetype::Roller => knock != V2::ZERO && !roller::from_above(knock),
            Archetype::Bearer => knock != V2::ZERO && (sideways || knock.y > 0.0),
            Archetype::Boss => (scales::is(self) || keeper::is(self)) && knock != V2::ZERO,
            // (Loose, it can only be thicker by then. Gathering or rolling, it stays thick long enough.)
            Archetype::Drifter => {
                drifter::thick(self) && !matches!(self.mode, Mode::Windup | Mode::Attack)
            }
            _ => false,
        }
    }

    /// Whether a guard's shield turns aside a hit that pushes it by `knock`: a sideways hit
    /// from the side it faces, while its guard is up (not recovering from a bash or stunned).
    /// Up/down slashes (mostly vertical knockback) always get through.
    pub fn blocks(&self, knock: V2) -> bool {
        let guard_up = self.alive()
            && !matches!(self.mode, Mode::Recover | Mode::Stunned)
            && knock.x.abs() > knock.y.abs();
        match self.def.archetype {
            Archetype::Guard => guard_up && knock.x * f32::from(self.facing) < 0.0,
            // Wardens: the front always; both sides while linked with a partner (`r`).
            Archetype::Warden => {
                guard_up && (self.r == 1 || knock.x * f32::from(self.facing) < 0.0)
            }
            // A rolling shell: everything but a down-slash (damage over time has no direction
            // and gets through).
            Archetype::Roller => {
                roller::rolling(self) && knock != V2::ZERO && !roller::from_above(knock)
            }
            // As its chain frays or its line snaps: everything rings off the pillar.
            Archetype::Boss => {
                (scales::ringing(self) || keeper::ringing(self)) && knock != V2::ZERO
            }
            // The keystone on its back, until a butt has made it slip.
            Archetype::Bearer => {
                self.alive()
                    && !matches!(self.mode, Mode::Recover | Mode::Stunned)
                    && bearer::turns_aside(self.facing, knock)
            }
            Archetype::Champion => champion::rings_off(self, knock),
            _ => false,
        }
    }

    /// Wardens: linked with a partner right now (sideways hits from behind are turned too).
    pub fn linked(&self) -> bool {
        self.def.archetype == Archetype::Warden && self.alive() && self.r == 1
    }

    /// Applies a hit. `knock` is the knockback the attacker gave it (its direction
    /// tells which side the hit came from).
    pub fn take_hit_from(&mut self, damage: i32, knock: V2) -> HitResult {
        self.land_hit(damage, knock, false)
    }

    /// `steady`: a roused foe on its way to a far shooter doesn't flinch.
    fn land_hit(&mut self, damage: i32, knock: V2, steady: bool) -> HitResult {
        if !self.alive() || self.untouchable() {
            return HitResult::Ignored;
        }
        self.flash();
        if self.blocks(knock) {
            return HitResult::Blocked;
        }
        if self.shield > 0 {
            self.shield -= 1;
            match self.def.archetype {
                Archetype::Mender => mender::on_hit(self),
                Archetype::Splicer => splicer::on_hit(self),
                _ => {}
            }
            return HitResult::Shielded;
        }
        let blow = std::mem::replace(&mut self.blow_pct, 100);
        let mut dmg = self.worth(damage.max(1), knock) as f32;
        if self.vulnerable() {
            dmg *= match self.def.archetype {
                Archetype::Boss => self.def.ai.boss.stagger_damage_mul,
                _ => self.def.ai.stun_damage_mul,
            };
        }
        let dmg = dmg.round() as i32;
        if self.hp <= dmg {
            self.keep_arena();
        }
        self.hp -= dmg;
        if self.hp <= 0 {
            self.hp = 0;
            self.start_dead();
            self.reset_state();
            return HitResult::Killed;
        }
        match self.def.archetype {
            Archetype::Boss if beacon::is(self) => beacon::on_hit(self, blow),
            Archetype::Boss if scales::is(self) => scales::on_hit(self, blow),
            Archetype::Boss if keeper::is(self) => keeper::on_hit(self, blow),
            Archetype::Boss => boss::on_hit(self, blow),
            Archetype::Roller => roller::on_hit(self, knock),
            Archetype::Champion => champion::on_hit(self, knock),
            Archetype::Rare => rare::on_hit(self),
            Archetype::Part => {}
            Archetype::Shroud => shroud::on_hit(self),
            Archetype::Rebounder => rebounder::on_hit(self, knock),
            Archetype::Bristler => bristler::on_hit(self, knock),
            Archetype::Jetter => {
                if !jetter::on_hit(self) {
                    self.flinch(steady);
                }
            }
            // The burrower stays put while exposed (that's the point); a guard shrugs off
            // hits from behind without losing its bash.
            Archetype::Burrower | Archetype::Guard | Archetype::Warden if self.def.poise => {}
            Archetype::Dropper if self.hanging() => {
                // Knocked off its perch.
                self.mode = Mode::Fall;
                self.n = AttackId::None;
            }
            _ => {
                if !self.def.poise {
                    self.flinch(steady);
                }
            }
        }
        HitResult::Damaged
    }

    /// It is about to be dead: a flooded or tipped arena settles from how it stands now.
    fn keep_arena(&mut self) {
        if scales::is(self) {
            scales::on_death(self);
        } else if keeper::is(self) {
            keeper::on_death(self);
        } else {
            beacon::on_death(self);
        }
    }

    fn flinch(&mut self, steady: bool) {
        if !steady {
            self.stun_t = self.def.hit_stun;
            self.interrupt();
        }
    }

    /// A hit-stun cancels the current attack (rewarding aggression).
    fn interrupt(&mut self) {
        match self.def.archetype {
            Archetype::Flyer | Archetype::Swarm | Archetype::Skimmer | Archetype::Sniper => {
                if matches!(self.mode, Mode::Windup | Mode::Attack) {
                    self.mode = Mode::Recover;
                    self.t = self.def.ai.recover_time;
                }
            }
            Archetype::Dropper => {
                if matches!(self.mode, Mode::Windup) {
                    self.mode = Mode::Prowl;
                    self.cd = self.def.ai.cooldown;
                }
            }
            Archetype::Mender => mender::on_hit(self),
            Archetype::Splicer => splicer::on_hit(self),
            Archetype::Drifter if self.attacking() => drifter::shake(self),
            _ => {
                if matches!(self.mode, Mode::Windup | Mode::Attack) {
                    self.mode = Mode::Idle;
                    self.cd = self.def.ai.cooldown * 0.5;
                }
            }
        }
    }

    fn usual_w(&self) -> u8 {
        if self.def.is_part() { 100 } else { 0 }
    }

    fn reset_state(&mut self) {
        self.mode = if self.def.archetype == Archetype::Dropper && !self.has_ceiling {
            Mode::Prowl
        } else {
            Mode::Idle
        };
        self.t = 0.0;
        self.cd = 0.0;
        self.n = AttackId::None;
        self.k = 0;
        self.r = 0;
        self.phase = 0;
        self.meter = 0;
        self.w = self.usual_w();
        self.spot = None;
        self.mini = champion::Local::default();
        self.stun_t = 0.0;
        self.since_blow = f32::INFINITY;
        self.stroke = None;
        self.lonely_t = 0.0;
        self.post = None;
        self.rouse_t = 0.0;
        self.rouse_wait = 0.0;
        self.haste = 1.0;
    }

    /// Zone memory: a boss everyone left in the middle of its fight has given it up, as after a
    /// wipe, once it was alone as long as that takes. True if it did (it stands at home again).
    pub fn left_alone(&mut self, empty_secs: f32) -> bool {
        let over = self.fight_active() && empty_secs >= self.def.ai.boss.reset_after;
        if over {
            self.hp = self.max_hp;
            self.reset_state();
        }
        over
    }

    /// It just died: how long it stays dead.
    fn start_dead(&mut self) {
        self.rested = false;
        self.respawn_t = if self.summon_only {
            f32::INFINITY
        } else {
            self.respawn_secs()
        };
    }

    /// Puppet: the zone reported this enemy dead. Starts the local countdown (if its kind
    /// has one) so a zone made again keeps to the same schedule.
    pub fn mark_dead(&mut self) {
        if self.alive() {
            self.keep_arena();
            self.start_dead();
        }
        self.hp = 0;
        self.reset_state();
    }

    /// Seconds until a dead enemy of this kind comes back by itself. Regular enemies: never
    /// (infinite; only a rest brings them back), unless `--respawn` or the room's rules say
    /// otherwise. Bosses: their rematch delay.
    pub fn respawn_secs(&self) -> f32 {
        if self.def.is_boss() {
            return self.def.respawn.unwrap_or(f32::INFINITY);
        }
        // Inside a Sounding run the fallen stay down (Pack Hunters: they rise again).
        let own = self.rules.respawn.or(self.rules.respawn_hook);
        own.unwrap_or(f32::INFINITY)
    }

    /// Time until a dead enemy comes back by itself (infinite: it doesn't).
    pub fn respawn_in(&self) -> f32 {
        if self.alive() { 0.0 } else { self.respawn_t }
    }

    /// Zone memory: a dead enemy's remaining time, from a snapshot (minions keep sleeping).
    pub fn set_respawn_in(&mut self, secs: f32) {
        // A negative countdown on the wire means "never by itself" (the usual case).
        if !self.alive() && !self.summon_only && secs.is_finite() && secs >= 0.0 {
            self.respawn_t = secs;
        }
    }

    /// Someone in the world rested: a dead regular enemy is called back (not boss minions, not
    /// a beaten boss, not the foes of a Sounding dive or a Lantern Trial). It returns when
    /// [`Self::return_now`] says so: at once if nobody can see its home, else once nobody
    /// does. True if it was called back.
    pub fn rest(&mut self) -> bool {
        let room = self.rules.respawn.is_some();
        if !self.alive() && !self.summon_only && !self.def.is_boss() && !room {
            self.rested = true;
        }
        self.rested
    }

    /// Dead, called back by a rest, and not returned yet.
    pub fn rest_pending(&self) -> bool {
        !self.alive() && self.rested
    }

    /// The zone: a dead regular enemy returns on the next tick, whoever is looking (a
    /// called-back one whose moment has come; the dev command `respawn`). True if it does.
    pub fn return_now(&mut self) -> bool {
        let back = !self.alive() && !self.summon_only && !self.def.is_boss();
        if back {
            self.respawn_t = 0.0;
        }
        back
    }

    /// Puppet / zone memory: whether a rest already called this dead enemy back.
    pub fn set_rested(&mut self, ai: &EnemyAi) {
        self.rested = false;
        if ai.k == EnemyAi::RESTED {
            self.rest();
        }
    }

    /// Zone memory: whole and calm again (a mini-boss asleep), whatever it was in the middle of.
    pub fn start_over(&mut self, max_hp: i32) {
        self.max_hp = max_hp.max(1);
        self.hp = self.max_hp;
        self.aggro = false;
        self.events.clear();
        self.reset_state();
    }

    /// The zone: kill silently (boss minions when the fight ends). No rewards.
    pub fn despawn(&mut self) {
        self.mark_dead();
    }

    /// The zone: wake a dormant minion at `pos`.
    pub fn activate(&mut self, pos: V2) {
        self.hp = self.max_hp;
        self.reset_state();
        self.home = pos;
        self.respawn_t = 0.0;
        self.rested = false;
        self.events.push(BrainEvent::Respawned);
    }

    /// Developer tools: the next hit lands (no elite shield, not under the floor, no boss between
    /// two phases).
    pub fn expose(&mut self) {
        self.shield = 0;
        if scales::ringing(self) || keeper::ringing(self) {
            self.mode = Mode::Idle;
            self.t = 0.0;
        }
        if self.def.is_part() {
            (self.k, self.w) = (0, 100);
        }
        // (A mini-boss's shell, bronze or shut door.)
        if champion::is(self) {
            self.mode = Mode::Stunned;
            self.t = 1.0;
        }
        if self.untouchable() || rare::hidden(self) || drifter::loose(self) {
            self.mode = Mode::Recover;
            self.t = 1.0;
        }
    }

    /// Phases of a boss (0: not a boss).
    pub fn phases(&self) -> u8 {
        if self.def.is_boss() {
            self.def.ai.boss.phase_thresholds.len() as u8 + 1
        } else {
            0
        }
    }

    /// Developer tools: a boss just before phase `n` (see [`boss::before_phase`]).
    pub fn before_phase(&mut self, n: u8) {
        if (1..=self.phases()).contains(&n) {
            boss::before_phase(self, n);
        }
    }

    /// Puppet: cosmetic timers plus the respawn countdown (never respawns by itself).
    pub fn tick_puppet(&mut self, dt: f32) {
        self.tick_cosmetic(dt);
        if !self.alive() {
            self.respawn_t = (self.respawn_t - dt).max(0.0);
        } else if beacon::is(self)
            || scales::is(self)
            || keeper::is(self)
            || self.def.remembers.is_some()
            || matches!(
                self.def.archetype,
                Archetype::Blinker | Archetype::Champion | Archetype::Rare
            )
        {
            // The beam, the flood, the tip, the great sheet (and a hole folding shut) are functions of `t`: keep it
            // running between snapshots.
            // (Looking for someone to get at, a mini-boss counts up.)
            if self.mode != Mode::Chase {
                self.t = (self.t - dt).max(0.0);
            }
        }
    }

    /// Advances cosmetic timers only.
    pub fn tick_cosmetic(&mut self, dt: f32) {
        self.flash_t = (self.flash_t - dt).max(0.0);
        self.clock += dt;
    }

    /// Advances the brain. Comes back at home when its timer (if any) runs out.
    pub fn tick(&mut self, s: &Sense) -> Drive {
        let dt = s.dt;
        self.players = s.players.max(1);
        self.tick_cosmetic(dt);
        if !self.alive() {
            self.respawn_t -= dt;
            if self.respawn_t <= 0.0 && !self.summon_only {
                self.hp = self.max_hp;
                self.rested = false;
                self.reset_state();
                self.lives += 1;
                self.events.push(BrainEvent::Respawned);
                return Drive {
                    snap: Some(self.home),
                    ..Drive::hold()
                };
            }
            return Drive::hold();
        }
        self.cd = (self.cd - dt).max(0.0);
        if self.stun_t > 0.0 {
            self.stun_t -= dt;
            let flying = matches!(
                self.def.archetype,
                Archetype::Flyer
                    | Archetype::Swarm
                    | Archetype::Skimmer
                    | Archetype::Pulser
                    | Archetype::Jetter
                    | Archetype::Sniper
            );
            return Drive {
                vx: approach(s.vel.x, 0.0, 600.0 * dt),
                vy: flying.then(|| approach(s.vel.y, 0.0, 600.0 * dt)),
                gravity: !flying,
                snap: None,
            };
        }
        if self.def.archetype == Archetype::Splicer {
            splicer::keep(self, s);
        }
        if let Some(d) = rouse::tick(self, s) {
            return d;
        }
        let mut d = self.act(s);
        // What an attack leaves of its speed ends at a ledge, as the attack itself does: a charge that
        // ran out of steam just before one skidded over it.
        let out = self.mode == Mode::Recover && self.is_ordinary() && d.gravity && d.vy.is_none();
        if out && s.on_floor && s.ledge && d.vx * f32::from(self.facing) > 0.0 {
            d.vx = 0.0;
        }
        d
    }

    /// The archetype's own brain.
    fn act(&mut self, s: &Sense) -> Drive {
        match self.def.archetype {
            Archetype::Crawler => ground::tick_crawler(self, s),
            Archetype::Brute => ground::tick_brute(self, s),
            Archetype::Flyer => flyer::tick(self, s),
            Archetype::Turret => turret::tick(self, s),
            Archetype::Dropper => dropper::tick(self, s),
            Archetype::Boss if self.def.ai.boss.style == "wraith" => wraith::tick(self, s),
            Archetype::Boss if self.def.ai.boss.style == "sough" => sough::tick(self, s),
            Archetype::Boss if beacon::is(self) => beacon::tick(self, s),
            Archetype::Boss if scales::is(self) => scales::tick(self, s),
            Archetype::Boss if keeper::is(self) => keeper::tick(self, s),
            Archetype::Boss => boss::tick(self, s),
            Archetype::Guard => guard::tick(self, s),
            Archetype::Burrower => burrower::tick(self, s),
            Archetype::Lobber => lobber::tick(self, s),
            Archetype::Swarm => swarm::tick(self, s),
            Archetype::Skimmer => skimmer::tick(self, s),
            Archetype::Grappler => grappler::tick(self, s),
            Archetype::Warden => warden::tick(self, s),
            Archetype::Summoner => summoner::tick(self, s),
            Archetype::Ambusher => ambusher::tick(self, s),
            Archetype::Roller => roller::tick(self, s),
            Archetype::Pulser => pulser::tick(self, s),
            Archetype::Jetter => jetter::tick(self, s),
            Archetype::Duelist => duelist::tick(self, s),
            Archetype::Mender => mender::tick(self, s),
            Archetype::Leaper => leaper::tick(self, s),
            Archetype::Sniper => sniper::tick(self, s),
            Archetype::Blinker => blinker::tick(self, s),
            Archetype::Bearer => bearer::tick(self, s),
            Archetype::Crusher => crusher::tick(self, s),
            Archetype::Splicer => splicer::tick(self, s),
            Archetype::Drifter => drifter::tick(self, s),
            Archetype::Douser => douser::tick(self, s),
            Archetype::Shroud => shroud::tick(self, s),
            Archetype::Rebounder => rebounder::tick(self, s),
            Archetype::Bristler => bristler::tick(self, s),
            Archetype::Chimer => chimer::tick(self, s),
            Archetype::Champion => champion::tick(self, s),
            Archetype::Rare => rare::tick(self, s),
            Archetype::Part => Drive::hold(),
        }
    }

    fn stretch_of(&self, attack: AttackId) -> f32 {
        // (Two are no strikes, and what is drawn or heard of them is made to their length: a
        // blinker folding away, and the Counterpoise's tell, whose clunk is the arena going.)
        match attack {
            AttackId::Step | AttackId::Tip => 1.0,
            _ => self.windup_mul,
        }
    }

    /// Starts a telegraphed attack.
    fn begin_windup(&mut self, attack: AttackId, secs: f32, aim: V2) {
        self.stretch = self.stretch_of(attack);
        let secs = secs * self.stretch;
        self.mode = Mode::Windup;
        self.n = attack;
        self.t = secs;
        self.aim = aim;
        self.events
            .push(BrainEvent::Telegraph { attack, secs, aim });
    }

    /// A wall or a ledge right in front (walkers turn / stop there).
    fn blocked_ahead(&self, s: &Sense) -> bool {
        (s.wall != 0 && s.wall == self.facing) || (s.on_floor && s.ledge)
    }

    /// Nobody in sight: up and down around its home. One that went where there is no way back from
    /// (another ledge, across a gap) keeps its rounds there.
    fn patrol(&mut self, s: &Sense) -> Drive {
        let ap = &self.def.ai;
        let post = match self.post {
            Some((home, x)) if home == self.home => x,
            _ => self.home.x,
        };
        let far = (s.pos.x - post).abs() > ap.patrol_radius;
        if self.blocked_ahead(s) {
            let homeward = (post - s.pos.x) * f32::from(self.facing) > 0.0;
            self.facing = -self.facing;
            if far && homeward {
                let x = s.pos.x + f32::from(self.facing) * ap.patrol_radius;
                self.post = Some((self.home, x));
            }
        } else if far {
            self.facing = if s.pos.x > post { -1 } else { 1 };
        }
        Drive::ground(f32::from(self.facing) * self.def.speed * self.speed_mul())
    }

    /// Walks to `x` whichever way it faced (`None`: it is there). The wall and the ledge it senses
    /// are those on the side it faced, so it turns first and goes on the next tick; at an edge it
    /// waits, still facing that way.
    fn walk_to(&mut self, s: &Sense, x: f32) -> Option<Drive> {
        if (x - s.pos.x).abs() <= 8.0 {
            return None;
        }
        let way = if x > s.pos.x { 1 } else { -1 };
        let turned = way != self.facing;
        self.facing = way;
        Some(if turned || self.blocked_ahead(s) {
            Drive::ground(approach(s.vel.x, 0.0, 900.0 * s.dt))
        } else {
            Drive::ground(f32::from(way) * self.chase_speed() * self.speed_mul())
        })
    }

    fn face_toward(&mut self, x: f32, from: f32) {
        if (x - from).abs() > 1.0 {
            self.facing = if x > from { 1 } else { -1 };
        }
    }

    /// Wire state for snapshots.
    pub fn wire(&self) -> EnemyAi {
        EnemyAi {
            mode: self.mode as u8,
            // A dead enemy has no state machine running: `t` carries its countdown (negative:
            // none, it stays dead until a rest) and `k` whether a rest called it back, so a
            // later simulation (or the zone's retained snapshot) continues the same way.
            t: if self.alive() {
                self.t
            } else if self.respawn_t.is_finite() {
                self.respawn_t
            } else {
                -1.0
            },
            cd: self.cd,
            aim: self.aim.arr(),
            n: self.n as u8,
            k: if self.rest_pending() {
                EnemyAi::RESTED
            } else {
                self.k
            },
            r: self.r,
            phase: self.phase,
            meter: rouse::wire(self),
            w: self.w,
            spot: self.spot.map(V2::arr),
        }
    }

    /// Puppet: adopt the zone's state (also what a zone made again continues from).
    pub fn restore(&mut self, ai: &EnemyAi) {
        self.mode = Mode::from_u8(ai.mode);
        self.t = ai.t;
        self.cd = ai.cd;
        self.aim = V2::from_arr(ai.aim);
        self.n = AttackId::from_u8(ai.n);
        // (By `windup_mul`: 1 unless whoever shows it knows better.)
        self.stretch = self.stretch_of(self.n);
        self.k = ai.k;
        self.r = ai.r;
        self.phase = ai.phase;
        self.meter = ai.meter;
        self.w = ai.w;
        self.spot = ai.spot.map(V2::from_arr);
        rouse::restore(self);
    }

    /// How far it can have come to `at`, where it stands, by itself, going by what it does there: so many px,
    /// and so many more for each second. From further off it was set down there.
    pub fn reached(&self, at: V2) -> (f32, f32) {
        // Whatever is put back at home is calm there, and no move ends without a pause: it only walks, or a blow
        // threw it.
        let calm = matches!(self.mode, Mode::Idle | Mode::Chase | Mode::Prowl);
        let home = calm && (at - self.home).length() < 16.0;
        blinker::reached(self)
            .or_else(|| champion::reached(self))
            .or(home.then_some((48.0, 160.0)))
            // (Faster than anybody runs or is thrown.)
            .unwrap_or((0.0, 720.0))
    }

    /// Sheet animation for the current state, and whether it is drawn hanging (droppers).
    pub fn sprite_anim(&self, vel: V2) -> &'static str {
        if !self.alive() {
            return "death";
        }
        if self.stun_t > 0.0 && !matches!(self.def.archetype, Archetype::Boss | Archetype::Champion)
        {
            return "hurt";
        }
        let moving = vel.x.abs() > 4.0;
        // A wind-up holds its drawn anticipation (`pose.rs`); kinds without one ask for a
        // `windup` row all the same, so a sheet that gains one is used (else: the idle row).
        if self.mode == Mode::Windup {
            return pose::windup(self.def, self.n, self.phase).map_or("windup", |(row, _)| row);
        }
        if let Some((m, _)) = afterlit::striking(self) {
            return &m.name;
        }
        match self.def.archetype {
            Archetype::Crawler => {
                if self.mode == Mode::Attack {
                    "lunge"
                } else if moving {
                    "walk"
                } else {
                    "idle"
                }
            }
            Archetype::Flyer => match self.mode {
                Mode::Attack => flyer::dive_row(self.aim),
                Mode::Recover => "recover",
                _ => "hover",
            },
            Archetype::Turret => match self.mode {
                Mode::Attack => "attack",
                _ => "idle",
            },
            Archetype::Brute => match self.mode {
                Mode::Attack => "charge",
                Mode::Recover => "recover",
                Mode::Stunned => "stun",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Dropper => match self.mode {
                Mode::Idle if self.has_ceiling => "cling",
                // On its thread.
                Mode::Climb if self.k == 1 => "climb",
                Mode::Fall => "drop",
                Mode::Attack => "pounce",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Boss if self.def.ai.boss.style == "wraith" => {
                wraith::sprite_anim(self, moving)
            }
            Archetype::Boss if self.def.ai.boss.style == "sough" => sough::sprite_anim(self),
            Archetype::Boss if beacon::is(self) => beacon::sprite_anim(self, moving),
            Archetype::Boss if scales::is(self) => scales::sprite_anim(self, moving),
            Archetype::Boss if keeper::is(self) => keeper::sprite_anim(self, moving),
            Archetype::Boss => match self.mode {
                Mode::Attack => match self.n {
                    AttackId::Slam => "slam",
                    _ => "volley",
                },
                Mode::Stunned | Mode::PhaseShift => "hurt",
                _ => "idle",
            },
            Archetype::Guard => match self.mode {
                Mode::Attack => "bash",
                Mode::Recover => "recover",
                // (Somebody is behind it: it takes its time to turn.)
                Mode::Chase if self.t > 0.0 => "brace",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Burrower => match self.mode {
                Mode::Attack => "erupt",
                Mode::Recover => "exposed",
                Mode::Burrow => "dive",
                _ => "burrow",
            },
            Archetype::Lobber => match self.mode {
                Mode::Attack => "attack",
                Mode::Recover => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Swarm => match self.mode {
                Mode::Attack => swarm::dart_row(self.aim),
                Mode::Recover => "recover",
                _ => "fly",
            },
            Archetype::Skimmer => match self.mode {
                Mode::Attack => "rake",
                Mode::Recover => "recover",
                _ => "glide",
            },
            Archetype::Grappler => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Hook) => "reel",
                (Mode::Attack, _) => "bite",
                (Mode::Recover, _) => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Warden => match self.mode {
                Mode::Attack => "shove",
                Mode::Recover => "recover",
                Mode::Chase if self.t > 0.0 => "brace",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Summoner => match self.mode {
                Mode::Attack if self.n == AttackId::Hush => "hush",
                Mode::Attack => "play",
                Mode::Recover => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Ambusher => match self.mode {
                Mode::Attack => "snap",
                Mode::Recover if self.t <= pose::NECK_FOLD => "fold",
                Mode::Recover => "recover",
                _ => "disguise",
            },
            Archetype::Roller => match self.mode {
                Mode::Attack => "roll",
                Mode::Stunned => "dizzy",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Pulser => match self.mode {
                Mode::Attack => "toll",
                Mode::Recover => "recover",
                Mode::Chase => "stroke",
                _ => "drift",
            },
            Archetype::Jetter => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Jet) => "jet",
                (Mode::Attack, _) => "spit",
                (Mode::Recover, _) => "recover",
                _ => "swim",
            },
            Archetype::Duelist => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Overhead) => "overhead",
                (Mode::Attack, AttackId::Throw) => "throw",
                (Mode::Attack, _) => "sweep",
                (Mode::Recover, _) => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Mender => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Puff) => "puff",
                (Mode::Attack, _) => "sing",
                (Mode::Recover, _) => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Leaper => match self.mode {
                Mode::Attack => "leap",
                Mode::Recover => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Sniper => match self.mode {
                Mode::Attack => "shoot",
                Mode::Recover => "recover",
                _ => "glide",
            },
            Archetype::Blinker => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Step) => "appear",
                (Mode::Attack, AttackId::Throw) => "throw",
                (Mode::Attack, _) => "reave",
                (Mode::Recover, _) => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Bearer => match self.mode {
                Mode::Attack => "stoop",
                Mode::Recover => "recover",
                Mode::Chase if self.t > 0.0 => "brace",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Crusher => match self.mode {
                Mode::Attack => "press",
                Mode::Recover => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Drifter => match self.mode {
                Mode::Attack => "roll",
                Mode::Recover => "recover",
                _ if moving && self.in_light => "walk_thick",
                _ if self.in_light => "idle_thick",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Douser => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Cap) => "capping",
                (Mode::Attack, _) => "drop",
                (Mode::Recover, AttackId::Cap) => "recover",
                (Mode::Recover, _) => "stuck",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Shroud => match self.mode {
                Mode::Idle => "hidden",
                Mode::Intro => "rise",
                Mode::Attack => "billow",
                Mode::Recover => "flat",
                // (It has no other rest than its hiding: up and still it shuffles on the spot.)
                _ => "walk",
            },
            Archetype::Rebounder => match self.mode {
                Mode::Attack if rebounder::bouncing(self) => "bounce",
                Mode::Attack => "run",
                Mode::Stunned => "tipped",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Bristler => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Pins) => "pins",
                (Mode::Attack, _) => "jab",
                (Mode::Recover, AttackId::Pins) if self.t > bristler::GROWS => "bare",
                (Mode::Recover, AttackId::Pins) => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Chimer => match (self.mode, self.n) {
                (Mode::Attack, AttackId::Strike) => "strike",
                (Mode::Attack, _) => "shove",
                (Mode::Recover, AttackId::Strike) => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
            Archetype::Champion => champion::sprite_anim(self, moving),
            Archetype::Rare => rare::sprite_anim(self, moving),
            Archetype::Part => crate::giant::part_row(self),
            Archetype::Splicer => match self.mode {
                Mode::Attack => "splice",
                Mode::Recover => "recover",
                _ if moving => "walk",
                _ => "idle",
            },
        }
    }

    /// Coarse animation for the wire (`EntityState::anim`).
    pub fn anim(&self, vel_x: f32) -> AnimState {
        if !self.alive() {
            AnimState::Dead
        } else if self.stun_t > 0.0 || self.mode == Mode::Stunned {
            AnimState::Hurt
        } else if self.attacking() {
            AnimState::AttackSide
        } else if vel_x.abs() > 1.0 {
            AnimState::Run
        } else {
            AnimState::Idle
        }
    }

    /// Projectile spawn point (feet-relative muzzle, mirrored by facing).
    fn muzzle(&self, feet: V2) -> V2 {
        let m = self.def.ai.muzzle;
        V2::new(feet.x + m[0] * f32::from(self.facing), feet.y + m[1])
    }

    /// Nearest target by horizontal distance within `max_dx` / `max_dy`.
    fn nearest(&self, s: &Sense, max_dx: f32, max_dy: f32) -> Option<V2> {
        s.targets
            .iter()
            .copied()
            .filter(|t| (t.y - s.pos.y).abs() < max_dy && (t.x - s.pos.x).abs() < max_dx)
            .min_by(|a, b| (a.x - s.pos.x).abs().total_cmp(&(b.x - s.pos.x).abs()))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_afterlit;
#[cfg(test)]
mod tests_range;
#[cfg(test)]
mod tests_view;

#[cfg(test)]
mod tests_gale;

#[cfg(test)]
mod tests_tide;

#[cfg(test)]
mod tests_dusk;

#[cfg(test)]
mod tests_eaves;

#[cfg(test)]
mod tests_keeper;

#[cfg(test)]
mod tests_rare;
