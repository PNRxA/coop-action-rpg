//! The enemy roster (`godot/data/enemies.json`): kind id -> stats, AI archetype + parameters,
//! hurtbox, damage, XP, sprite and sounds; projectile kinds; elite and level scaling.
//!
//! The catalogue is loaded once: Godot calls [`install`] with the file's text at startup; if it
//! never does (unit tests, a missing file) the copy embedded at build time is used.

use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

use super::super::math::V2;
use super::AttackId;
use super::afterlit::Fire;

/// The data file as it was at build time (fallback + tests).
pub const EMBEDDED: &str = include_str!("../../../../godot/data/enemies.json");
pub const ENEMIES_PATH: &str = "res://data/enemies.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Archetype {
    /// Ground patrol, chase, telegraphed lunge.
    Crawler,
    /// Hovers and patrols, telegraphed dive at a player, recovers.
    Flyer,
    /// Rooted; telegraphed lobbed projectiles.
    Turret,
    /// Patrols, winds up, charges; stuns itself on walls.
    Brute,
    /// Hangs from the ceiling, drops on players below, pounces, climbs back.
    Dropper,
    /// Multi-phase boss.
    Boss,
    /// Shield-bearer: blocks hits from the front (strike it from behind, or pogo/up-slash it),
    /// telegraphed shield bash, guard down while it recovers.
    Guard,
    /// Swims under the floor (untouchable), surfaces under a player after a rumbling
    /// telegraph, then lies exposed before diving again.
    Burrower,
    /// Mobile mortar: keeps its distance and lobs a spread of arcing bombs.
    Lobber,
    /// Tiny swarming flyer: circles its target with its siblings and darts in one by one.
    Swarm,
    /// Wind-riding flyer that rakes across the altitude of airborne players.
    Skimmer,
    /// Throws a hook that reels a player in, then bites.
    Grappler,
    /// Paired shield-bearer: linked with a partner it blocks sideways hits from both sides.
    Warden,
    /// Keeps away and wakes dormant minions placed near it.
    Summoner,
    /// Disguised as scenery until a player is near, then a long low snap.
    Ambusher,
    /// Rolls in its shell, ricocheting off walls; a down-slash stops it.
    Roller,
    /// Drifts closer in strokes and tolls a ring around itself.
    Pulser,
    /// Shoots from range; jets away in an ink cloud when pressed.
    Jetter,
    /// Two posed melee attacks (three for the elite) picked by distance and habit.
    Duelist,
    /// Keeps behind its allies and heals them with a chant any hit breaks.
    Mender,
    /// Springs in an arc onto a marked spot, a short wave both ways, then stuck.
    Leaper,
    /// Hangs high and shoots the farthest player it sees; never someone close.
    Sniper,
    /// Steps out beside distant players and cuts (the elite steps twice, slings a weight).
    Blinker,
    /// Armoured above and behind; butts in front.
    Bearer,
    /// Makes whoever is close heavy, then a ring all round.
    Crusher,
    /// Ties a line to an ally that softens every hit on it, until it is hit itself.
    Splicer,
    /// Loose fluff: a blow goes half through it until it gathers itself for a roll.
    Drifter,
    /// Caps burning lamps nobody minds; hops onto marked spots.
    Douser,
    /// Furniture under a sheet until somebody is near; then the sheet comes down wide.
    Shroud,
    /// Charges, bounces back from walls and beam ends, tips over.
    Rebounder,
    /// Two quick blows and all its pins fly; bare after that.
    Bristler,
    /// Strikes on the shared clock's beat, with all its kind.
    Chimer,
    /// Mini-boss ([`super::champion`]; `ai.mini`): asleep until struck, moves from a shared set and
    /// one thing of its own.
    Champion,
    /// Rare foe ([`super::rare`]; `ai.rare`): flees, hides or calls others.
    Rare,
    /// A part of the giant ([`crate::giant`]): it neither moves nor thinks, the zone puts it where the giant has it. `w` is
    /// what a blow on it counts for (percent), `k` 1 while it is out of reach.
    Part,
}

/// Attack patterns of mini-bosses (`ai.mini.moves[].pattern`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    /// A box in front (`box`), with a lunge if it has one.
    Cleave,
    /// A box, and waves along the floor both ways.
    Quake,
    /// Runs along the floor until a wall, a ledge or its time stops it.
    Rush,
    /// Leaps in an arc onto a marked spot; waves where it lands, if it has some.
    Vault,
    /// Lobs `shots`, one after another.
    Hail,
    /// `shots` straight ones in a `fan`, one after another (`gap` 0: at once).
    Barrage,
    /// A burst all round, `radius` px.
    Nova,
    /// Marked areas on the floor under everyone (`line`: in a row, away from it).
    Downpour,
    /// Those that hang or fly: down onto a marked spot.
    Plunge,
    /// Its own thing ([`Own`]).
    Own,
}

/// What a mini-boss has that no other has (`ai.mini.own`, docs/MINIBOSSES.md): code in
/// `enemy_ai/champion/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Own {
    #[default]
    None,
    Toll,
    Drink,
    Ring,
    Draught,
    Listen,
    Thread,
    Mirrors,
    Echo,
    Shell,
    Dark,
    Pressure,
    Pools,
    Blow,
    Locked,
    Rail,
    String,
    Vane,
    Sequence,
    Banner,
    Breath,
    Hands,
    Statues,
    Tide,
    Anchor,
    Bubble,
    Mortar,
    Ceiling,
    Balance,
    Pendulum,
    Pull,
    Scoop,
    Nest,
    Drawers,
    Halves,
}

/// One move of a mini-boss.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MoveDef {
    /// Its sheet rows: `<anim>_windup`, `<anim>` (`a`, `b`, `c`).
    pub anim: String,
    pub pattern: Pattern,
    pub windup: f32,
    /// Used at targets this far to the side (px, from-to).
    pub range: [f32; 2],
    /// Melee box `[x, y, w, h]` from the feet, facing right.
    #[serde(default, rename = "box")]
    pub hit: [f32; 4],
    /// How long the attack is live (s).
    #[serde(default = "quarter")]
    pub time: f32,
    /// The opening after it (s).
    #[serde(default = "one")]
    pub recover: f32,
    #[serde(default)]
    pub lunge: f32,
    /// Projectile key.
    #[serde(default)]
    pub proj: String,
    #[serde(default)]
    pub shots: u8,
    #[serde(default)]
    pub gap: f32,
    /// Px between aimed-at spots.
    #[serde(default)]
    pub spread: f32,
    /// Radians the shots of a barrage fan out over.
    #[serde(default)]
    pub fan: f32,
    #[serde(default)]
    pub speed: f32,
    /// Waves each way.
    #[serde(default)]
    pub waves: u8,
    #[serde(default)]
    pub radius: f32,
    /// How high a leap goes.
    #[serde(default)]
    pub arc: f32,
    #[serde(default)]
    pub volleys: u8,
    #[serde(default)]
    pub line: bool,
    /// Seconds before it may be used again (0: whenever its turn comes).
    #[serde(default)]
    pub cooldown: f32,
}

/// Mini-bosses (`ai.mini`). The Ferrymaster and the Assayer have it too, without moves: they fight
/// as their archetype does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct MiniParams {
    pub own: Own,
    pub flies: bool,
    pub rooted: bool,
    /// It wakes for a player this close (0: only when struck).
    pub wakes_at: f32,
    /// It leaves whoever is further than this from its place alone.
    pub leash: f32,
    /// It never flies further than this from its place to either side (0: as far as it likes).
    pub roam: f32,
    /// Blows that stagger it (0: none do).
    pub stagger_hits: u8,
    pub moves: Vec<MoveDef>,
    /// Name of what the first win brings (docs, compendium).
    pub reward: String,
}

impl Default for MiniParams {
    fn default() -> Self {
        Self {
            own: Own::None,
            flies: false,
            rooted: false,
            wakes_at: 0.0,
            leash: 300.0,
            roam: 0.0,
            stagger_hits: 0,
            moves: Vec::new(),
            reward: String::new(),
        }
    }
}

/// What a rare foe does (`ai.rare.way`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RareWay {
    Flee,
    Hide,
    Call,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RareParams {
    pub way: RareWay,
    pub biome: String,
    /// Compendium hint while it isn't found.
    pub hint: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sounds {
    pub attack: Option<String>,
    pub death: Option<String>,
    pub idle: Option<String>,
    pub roar: Option<String>,
    /// Telegraph sound per attack name (`dash`, `leap`, ...); falls back to `attack`.
    pub attacks: std::collections::BTreeMap<String, String>,
    /// Hit blocked by a guard.
    pub block: Option<String>,
}

/// Boss-only parameters (`ai.boss`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct BossParams {
    /// A living player within this horizontal distance of the boss's home starts the fight.
    pub trigger_range: f32,
    pub intro_time: f32,
    /// HP fractions at which phase 2, 3... begin (descending).
    pub phase_thresholds: Vec<f32>,
    /// Speed multiplier per phase (timings divide by it, movement multiplies).
    pub phase_speed: Vec<f32>,
    pub phase_shift_time: f32,
    pub slam_windup: f32,
    pub slam_time: f32,
    pub slam_impact_at: f32,
    pub wave_speed: f32,
    pub wave_offset: f32,
    pub volley_windup: f32,
    pub volley_gap: f32,
    /// Orbs per volley by phase (index 0 = phase 1); +1 per extra player.
    pub volley_orbs: Vec<u8>,
    pub orb_pace: f32,
    pub summon_windup: f32,
    /// Minions per summon by phase.
    pub summon_count: Vec<u8>,
    /// What its helpers' blows and shots do, percent of what the same foe does out in its zones: an
    /// arena's are one more thing beside the boss, whose own blows are light and many.
    pub helper_harm_pct: i32,
    pub shards_windup: f32,
    pub shard_count: u8,
    pub shard_delay: f32,
    pub shard_spread: f32,
    pub shard_height: f32,
    pub recover_time: f32,
    /// Hits that stagger the boss (solo), plus this many per extra player.
    pub stagger_hits: u8,
    pub stagger_hits_per_player: u8,
    pub stagger_time: f32,
    pub stagger_damage_mul: f32,
    /// Seconds with no living player around before the fight resets (wipe).
    pub reset_after: f32,
    /// Stops walking when this close to its target.
    pub near: f32,
    /// Attack cooldown shrinks by this fraction per extra player.
    pub cooldown_per_player: f32,
    /// Attack rotation per phase: `slam`, `volley`, `summon`, `shards` (colossus) or `dash`,
    /// `leap`, `fan`, `perch` (wraith).
    pub patterns: Vec<Vec<String>>,
    /// Fighting style: `colossus` (slow slammer) or `wraith` (agile: dashes, leaps, perches).
    pub style: String,
    /// Wraith: half the arena's width (perch walls are this far from home).
    pub arena_half: f32,
    pub dash_windup: f32,
    pub dash_speed: f32,
    pub dash_time: f32,
    /// Horizontal spacing of the flames a dash leaves behind.
    pub trail_gap: f32,
    pub leap_windup: f32,
    pub leap_height: f32,
    pub dive_speed: f32,
    pub fan_windup: f32,
    /// Bolts per fan by phase (+1 per extra player).
    pub fan_bolts: Vec<u8>,
    pub fan_spread: f32,
    pub bolt_speed: f32,
    pub perch_windup: f32,
    pub perch_shots: u8,
    pub perch_gap: f32,
    pub perch_height: f32,
    /// Distance the wraith likes to keep from its target between attacks.
    pub keep_away: f32,
    // Gale style (the Soughmother).
    /// Gliding height of its feet over the arena floor between moves.
    pub hover: f32,
    pub swoop_windup: f32,
    pub swoop_speed: f32,
    /// Passes per swoop by phase, and the wind-up of the ones after the first.
    pub swoop_passes: Vec<u8>,
    pub swoop_return: f32,
    pub lance_windup: f32,
    /// Lances per player by phase.
    pub lance_count: Vec<u8>,
    pub lance_delay: f32,
    pub lance_spread: f32,
    /// Volleys per lances move by phase, and the seconds between them.
    pub lance_volleys: Vec<u8>,
    pub lance_gap: f32,
    pub inhale_windup: f32,
    pub inhale_time: f32,
    /// Inhale pull on players (px/s added to their target speed, near the mouth).
    pub inhale_pull: f32,
    pub inhale_range: f32,
    pub squall_windup: f32,
    /// Gust waves per squall by phase.
    pub squall_waves: Vec<u8>,
    pub squall_gap: f32,
    // Beacon style (the Falselight).
    /// The lamp's centre by phase, relative to the feet, facing right: standing, aiming its
    /// beam, during a surge, and dormant (the sheet's `meta.points`, minus its feet pixel).
    pub lamp: Vec<[f32; 2]>,
    pub lamp_beam: Vec<[f32; 2]>,
    pub lamp_surge: Vec<[f32; 2]>,
    pub lamp_rest: [f32; 2],
    pub pincer_windup: f32,
    pub pincer_time: f32,
    /// Lunge speed over the first half of the snap.
    pub pincer_speed: f32,
    /// Targets further away than this get barnacles instead.
    pub pincer_range: f32,
    /// The claw's box while it snaps: `[x, y, w, h]` relative to the feet, facing right.
    pub pincer_box: [f32; 4],
    /// Telegraph line (never under 0.9 s) and length of the sweep.
    pub beam_windup: f32,
    pub beam_time: f32,
    /// How far the beam sweeps, by phase (rad, away from the boss).
    pub beam_arc: Vec<f32>,
    /// Beams in a row by phase.
    pub beam_count: Vec<u8>,
    pub beam_half: f32,
    pub beam_damage: i32,
    pub barnacle_windup: f32,
    /// Barnacles per volley by phase (+1 per extra player).
    pub barnacle_count: Vec<u8>,
    pub barnacle_gap: f32,
    pub surge_windup: f32,
    /// The flood rises, holds and ebbs over these (s).
    pub surge_rise: f32,
    pub surge_hold: f32,
    pub surge_ebb: f32,
    pub scuttle_windup: f32,
    pub scuttle_speed: f32,
    pub flare_windup: f32,
    /// Flares per player.
    pub flare_count: u8,
    // Scales style (the Counterpoise).
    pub pan_windup: f32,
    pub pan_time: f32,
    /// Into the attack the pan hits the floor, and it hurts for `pan_live` from then on.
    pub pan_impact: f32,
    pub pan_live: f32,
    /// How far in front of it the pan comes down, and the box it hits (from the feet, facing right).
    pub pan_at: f32,
    pub pan_box: [f32; 4],
    /// Drops in a row by phase.
    pub pan_drops: Vec<u8>,
    pub swing_windup: f32,
    pub swing_time: f32,
    /// The sweep hurts from this far into the attack, for this long.
    pub swing_from: f32,
    pub swing_live: f32,
    pub swing_box: [f32; 4],
    /// Targets further away than this get weights instead.
    pub swing_range: f32,
    pub tip_windup: f32,
    /// The arena tips, stays and levels over these (s).
    pub tip_rise: f32,
    pub tip_hold: f32,
    pub tip_level: f32,
    pub weight_windup: f32,
    /// Weights per volley by phase (+1 per extra player).
    pub weight_count: Vec<u8>,
    pub weight_gap: f32,
    pub plumb_windup: f32,
    /// Bobs per player.
    pub plumb_count: u8,
    pub whirl_windup: f32,
    pub whirl_speed: f32,
    /// The eye's centre by phase, relative to the feet, facing right: standing, during a tip,
    /// whirling, and dormant (the sheet's `meta.points`, minus its feet pixel).
    pub eye: Vec<[f32; 2]>,
    pub eye_tip: Vec<[f32; 2]>,
    pub eye_whirl: [f32; 2],
    pub eye_rest: [f32; 2],
    // Keeper style (the Caretaker): its Beat has the numbers of the pan, its Broom those of the swing (`swing_range`
    // = where the dust leaves it), its Shake those of the weights, its Spring Clean those of the whirl; `eye` is
    // its night-light, `eye_tip` while it is tangled.
    pub reach_windup: f32,
    /// How far in front of it the cone on its pole comes down.
    pub reach_at: f32,
    /// Lamps it caps in a row by phase, for how long (s), and the blows that knock a cone off.
    pub cap_count: Vec<u8>,
    pub cap_secs: f32,
    pub cap_blows: u8,
    /// The sheet is held up for so long, by phase; then it falls, lies, and it stands tangled in it.
    pub cover_windup: Vec<f32>,
    pub cover_fall: f32,
    pub cover_time: f32,
    pub tangled_time: f32,
    pub cover_damage: i32,
    /// But never more than this share of anybody's Max HP, percent.
    pub cover_most_pct: i32,
    /// What a slash on the open eye is worth, percent (it takes a jump each time), and a shot
    /// through it.
    pub eye_pct: i32,
    pub eye_shot_pct: i32,

    /// Moves only this one has ([`super::afterlit`]), and how far from its middle they still reach
    /// (`arena_half`).
    pub own: Vec<super::afterlit::OwnMove>,
}

impl Default for BossParams {
    fn default() -> Self {
        Self {
            trigger_range: 300.0,
            intro_time: 2.6,
            phase_thresholds: vec![0.66, 0.33],
            phase_speed: vec![1.0, 1.2, 1.4],
            phase_shift_time: 1.6,
            slam_windup: 0.9,
            slam_time: 0.6,
            slam_impact_at: 0.3,
            wave_speed: 150.0,
            wave_offset: 30.0,
            volley_windup: 0.7,
            volley_gap: 0.28,
            volley_orbs: vec![3, 4, 5],
            orb_pace: 140.0,
            summon_windup: 0.8,
            summon_count: vec![0, 2, 3],
            helper_harm_pct: 100,
            shards_windup: 0.8,
            shard_count: 5,
            shard_delay: 1.0,
            shard_spread: 56.0,
            shard_height: 150.0,
            recover_time: 0.6,
            stagger_hits: 12,
            stagger_hits_per_player: 4,
            stagger_time: 2.4,
            stagger_damage_mul: 1.5,
            reset_after: 3.0,
            near: 64.0,
            cooldown_per_player: 0.08,
            patterns: vec![
                vec!["slam".into(), "volley".into()],
                vec!["slam".into(), "volley".into(), "summon".into()],
                vec![
                    "slam".into(),
                    "shards".into(),
                    "volley".into(),
                    "summon".into(),
                ],
            ],
            style: "colossus".into(),
            arena_half: 200.0,
            dash_windup: 0.6,
            dash_speed: 330.0,
            dash_time: 1.2,
            trail_gap: 36.0,
            leap_windup: 0.75,
            leap_height: 110.0,
            dive_speed: 430.0,
            fan_windup: 0.55,
            fan_bolts: vec![3, 4, 5],
            fan_spread: 0.5,
            bolt_speed: 170.0,
            perch_windup: 0.7,
            perch_shots: 3,
            perch_gap: 0.5,
            perch_height: 96.0,
            keep_away: 90.0,
            hover: 60.0,
            swoop_windup: 0.8,
            swoop_speed: 300.0,
            swoop_passes: vec![1],
            swoop_return: 0.7,
            lance_windup: 0.6,
            lance_count: vec![1, 2, 3],
            lance_delay: 1.0,
            lance_spread: 44.0,
            lance_volleys: vec![1],
            lance_gap: 0.9,
            inhale_windup: 0.9,
            inhale_time: 2.2,
            inhale_pull: 110.0,
            inhale_range: 360.0,
            squall_windup: 0.7,
            squall_waves: vec![1, 2, 3],
            squall_gap: 0.55,
            lamp: vec![[-21.0, -121.0], [-28.0, -120.0], [8.0, -113.0]],
            lamp_beam: vec![[14.0, -107.0], [14.0, -107.0], [27.0, -100.0]],
            lamp_surge: vec![[-15.0, -106.0], [-22.0, -106.0], [-6.0, -94.0]],
            lamp_rest: [-19.0, -91.0],
            pincer_windup: 0.65,
            pincer_time: 0.4,
            pincer_speed: 220.0,
            pincer_range: 130.0,
            pincer_box: [20.0, -54.0, 62.0, 50.0],
            beam_windup: 1.05,
            beam_time: 1.2,
            beam_arc: vec![0.3, 0.36, 0.42],
            beam_count: vec![1, 1, 2],
            beam_half: 6.0,
            beam_damage: 10,
            barnacle_windup: 0.65,
            barnacle_count: vec![3, 4, 5],
            barnacle_gap: 0.26,
            surge_windup: 1.0,
            surge_rise: 1.3,
            surge_hold: 5.0,
            surge_ebb: 1.3,
            scuttle_windup: 0.65,
            scuttle_speed: 270.0,
            flare_windup: 0.7,
            flare_count: 3,
            pan_windup: 0.8,
            pan_time: 0.4,
            pan_impact: 0.08,
            pan_live: 0.14,
            pan_at: 68.0,
            pan_box: [49.0, -20.0, 38.0, 20.0],
            pan_drops: vec![1, 1, 2],
            swing_windup: 0.7,
            swing_time: 0.4,
            swing_from: 0.083,
            swing_live: 0.167,
            swing_box: [0.0, -30.0, 88.0, 30.0],
            swing_range: 92.0,
            tip_windup: 1.3,
            tip_rise: 0.9,
            tip_hold: 5.0,
            tip_level: 0.9,
            weight_windup: 0.65,
            weight_count: vec![3, 4, 5],
            weight_gap: 0.28,
            plumb_windup: 0.75,
            plumb_count: 3,
            whirl_windup: 0.7,
            whirl_speed: 340.0,
            eye: vec![[-1.0, -97.0], [-1.0, -97.0], [-1.0, -99.0]],
            eye_tip: vec![[5.0, -98.0]],
            eye_whirl: [0.0, -30.0],
            eye_rest: [0.0, -82.0],
            reach_windup: 1.0,
            reach_at: 75.0,
            cap_count: vec![1, 2, 2],
            cap_secs: 14.0,
            cap_blows: 3,
            cover_windup: vec![2.6, 2.6, 2.0],
            cover_fall: 0.35,
            cover_time: 0.8,
            tangled_time: 4.0,
            cover_damage: 6,
            cover_most_pct: 60,
            eye_pct: 300,
            eye_shot_pct: 160,
            own: Vec::new(),
        }
    }
}

/// What a foe does about someone who shoots it from out of its sight or reach
/// (`ai.rouse`, [`super::rouse`]). Nothing here matters until a far shot lands.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct RouseParams {
    /// It stays roused this long after the last far shot.
    pub secs: f32,
    /// How far it notices players while roused (its `aggro` otherwise).
    pub sight: f32,
    /// How far above or below it a ranged answer looks for its target (0: as ever). Bosses:
    /// a target this far over the arena's floor is out of reach of what `swap` lists.
    pub height: f32,
    /// Reach of its ranged answer (its `ai.range` otherwise; 0: no longer than ever).
    pub range: f32,
    /// Chasing speed multiplier while the shooter is far.
    pub haste: f32,
    /// It springs up ledges this high, and over gaps (0: it can't).
    pub leap: f32,
    /// Seconds without getting anywhere before it takes cover. Bosses: seconds with nobody
    /// close before it counts as kept at range.
    pub patience: f32,
    /// Percent of a far shot's damage it takes behind its guard (100: it never takes cover).
    pub cover: i32,
    /// Bosses kept at range by a target out of reach: this attack instead of that one.
    pub swap: std::collections::BTreeMap<String, String>,
}

impl Default for RouseParams {
    fn default() -> Self {
        Self {
            secs: 6.0,
            sight: 460.0,
            height: 0.0,
            range: 0.0,
            haste: 1.8,
            leap: 0.0,
            patience: 1.2,
            cover: 25,
            swap: Default::default(),
        }
    }
}

/// AI tunables. One flat table; each archetype reads the fields it uses.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct AiParams {
    /// Telegraph length before the main attack.
    pub windup: f32,
    pub cooldown: f32,
    /// Distance to a target that triggers the attack.
    pub range: f32,
    // Crawler.
    pub lunge_time: f32,
    pub lunge_speed: f32,
    // Flyer.
    pub hover_height: f32,
    pub hover_amp: f32,
    pub patrol_radius: f32,
    pub dive_speed: f32,
    pub dive_time: f32,
    pub recover_time: f32,
    pub rise_speed: f32,
    // Turret.
    pub attack_time: f32,
    pub fire_at: f32,
    pub projectile: u8,
    /// Horizontal pace of lobbed projectiles (flight time = distance / pace, clamped).
    pub pace: f32,
    pub flight_min: f32,
    pub flight_max: f32,
    /// Projectile spawn point relative to the feet, facing right.
    pub muzzle: [f32; 2],
    // Brute.
    pub charge_speed: f32,
    pub charge_time: f32,
    pub stun_time: f32,
    pub skid_time: f32,
    pub stun_damage_mul: f32,
    // Dropper.
    pub drop_range_x: f32,
    pub drop_range_y: f32,
    pub drop_windup: f32,
    pub pounce_speed_x: f32,
    pub pounce_jump: f32,
    pub pounces: u8,
    pub climb_speed: f32,
    pub ceiling_search: f32,
    pub give_up: f32,
    // Guard.
    /// Seconds to turn around toward a target behind it (the opening to get behind it).
    pub turn_time: f32,
    pub bash_speed: f32,
    pub bash_time: f32,
    // Burrower.
    /// Speed while swimming under the floor toward its target point (windup).
    pub tunnel_speed: f32,
    pub erupt_jump: f32,
    pub erupt_time: f32,
    /// Exposed after surfacing (the punish window).
    pub exposed_time: f32,
    pub dive_time_burrow: f32,
    // Lobber.
    /// Backs away from players closer than this; walks closer beyond `range`.
    pub keep_away: f32,
    pub shots: u8,
    pub shot_gap: f32,
    pub spread: f32,
    // Swarm.
    pub orbit_radius: f32,
    pub orbit_speed: f32,
    pub dart_speed: f32,
    pub dart_time: f32,
    // Skimmer.
    pub rake_speed: f32,
    pub rake_time: f32,
    // Grappler.
    pub hook_speed: f32,
    /// Seconds it braces while the hook is out.
    pub reel_time: f32,
    pub bite_range: f32,
    pub bite_windup: f32,
    // Warden.
    /// A partner within this horizontal distance links their wards.
    pub link_range: f32,
    pub shove_speed: f32,
    // Summoner.
    /// Minions woken per conjure (solo).
    pub summons: u8,
    // Ambusher, duelist.
    /// Melee box while the attack is live: `[x, y, w, h]` relative to the feet, facing right
    /// (the snap, the duelist's sweep).
    pub strike: [f32; 4],
    // Roller.
    /// Walls it ricochets off before it ends up on its back.
    pub bounces: u8,
    // Pulser.
    pub stroke_time: f32,
    // Jetter (`dart_speed` = the jet, `dash_time` its length, `bite_*` = when it jets).
    pub bolt_speed: f32,
    pub dash_time: f32,
    /// Projectile id of the ink cloud.
    pub cloud: u8,
    // Duelist.
    pub strike_over: [f32; 4],
    /// Sweeps at targets this close, smashes up to `over_range`, throws up to `range`.
    pub sweep_range: f32,
    pub over_range: f32,
    pub over_windup: f32,
    pub throw_windup: f32,
    /// Pause between the two attacks of a series.
    pub combo_gap: f32,
    /// Projectile id of the lamp it throws (0 = it has none).
    pub lamp: u8,
    // Mender.
    pub heal_range: f32,
    /// Percent of Max HP its chord gives back.
    pub heal_pct: u8,
    // Leaper (`shove_speed` = its waves).
    /// How high over the higher end of a bound its arc goes.
    pub arc: f32,
    // Sniper (`keep_away` = closer than this is point blank).
    /// Sinking to head height, spent.
    pub sink_speed: f32,
    // Blinker (`strike` = the cut, `lamp` = what the elite slings, `keep_away` = far enough to step).
    pub step_windup: f32,
    /// Stepping out takes this long.
    pub step_time: f32,
    /// Steps in a row.
    pub steps: u8,
    /// How far beside its target it steps out.
    pub step_beside: f32,
    /// It slings its weight this far.
    pub throw_range: f32,
    // Crusher.
    /// Whoever is this close to its middle is heavy.
    pub heft: f32,
    // Splicer (`link_range` = how far it can tie).
    /// Further apart than this the line snaps.
    pub snap_range: f32,
    // Douser (`arc` = its hop, `strike` = the rim of its cone as it lands).
    pub cap_windup: f32,
    /// Its cone stays on a lamp for so long, if nobody strikes it off.
    pub cap_secs: f32,
    /// How far off it sees a lamp to go for.
    pub lamp_sight: f32,
    // Bristler (`strike` = the jab, `exposed_time` = bare, `bolt_speed` = its pins).
    pub swell_windup: f32,
    pub rouse: RouseParams,
    pub boss: BossParams,
    /// Mini-bosses only.
    pub mini: Option<MiniParams>,
    /// Rare foes only.
    pub rare: Option<RareParams>,
}

impl Default for AiParams {
    fn default() -> Self {
        Self {
            windup: 0.38,
            cooldown: 1.6,
            range: 44.0,
            lunge_time: 0.2,
            lunge_speed: 170.0,
            hover_height: 46.0,
            hover_amp: 6.0,
            patrol_radius: 40.0,
            dive_speed: 230.0,
            dive_time: 0.9,
            recover_time: 1.1,
            rise_speed: 55.0,
            attack_time: 0.5,
            fire_at: 0.17,
            projectile: 1,
            pace: 150.0,
            flight_min: 0.55,
            flight_max: 1.25,
            muzzle: [10.0, -17.0],
            charge_speed: 230.0,
            charge_time: 1.6,
            stun_time: 2.0,
            skid_time: 0.5,
            stun_damage_mul: 1.5,
            drop_range_x: 28.0,
            drop_range_y: 150.0,
            drop_windup: 0.35,
            pounce_speed_x: 130.0,
            pounce_jump: 230.0,
            pounces: 3,
            climb_speed: 60.0,
            ceiling_search: 96.0,
            give_up: 3.0,
            turn_time: 0.6,
            bash_speed: 160.0,
            bash_time: 0.25,
            tunnel_speed: 90.0,
            erupt_jump: 300.0,
            erupt_time: 0.45,
            exposed_time: 1.3,
            dive_time_burrow: 0.45,
            keep_away: 80.0,
            shots: 3,
            shot_gap: 0.18,
            spread: 26.0,
            orbit_radius: 38.0,
            orbit_speed: 2.2,
            dart_speed: 250.0,
            dart_time: 0.4,
            rake_speed: 280.0,
            rake_time: 0.75,
            hook_speed: 260.0,
            reel_time: 0.6,
            bite_range: 30.0,
            bite_windup: 0.38,
            link_range: 110.0,
            shove_speed: 150.0,
            summons: 2,
            strike: [8.0, -14.0, 40.0, 14.0],
            bounces: 2,
            stroke_time: 1.1,
            bolt_speed: 200.0,
            dash_time: 0.45,
            cloud: 0,
            strike_over: [6.0, -44.0, 40.0, 44.0],
            sweep_range: 46.0,
            over_range: 78.0,
            over_windup: 0.65,
            throw_windup: 0.6,
            combo_gap: 0.35,
            lamp: 0,
            heal_range: 110.0,
            heal_pct: 20,
            arc: 44.0,
            sink_speed: 80.0,
            step_windup: 0.65,
            step_time: 0.34,
            steps: 1,
            step_beside: 26.0,
            throw_range: 200.0,
            heft: 60.0,
            snap_range: 180.0,
            cap_windup: 1.2,
            cap_secs: 6.0,
            lamp_sight: 260.0,
            swell_windup: 0.6,
            rouse: RouseParams::default(),
            boss: BossParams::default(),
            mini: None,
            rare: None,
        }
    }
}

fn quarter() -> f32 {
    0.25
}
fn hundred() -> i32 {
    100
}
fn one() -> f32 {
    1.0
}
fn one_u32() -> u32 {
    1
}
fn hit_stun() -> f32 {
    0.25
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EnemyDef {
    pub id: u16,
    /// Spawner name in zone files (`enemy <key>`).
    pub key: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub name: String,
    pub archetype: Archetype,
    /// `enemies.json` sheet key (`assets/enemies/enemies.json`).
    pub sprite: String,
    /// Hurtbox / collision box (w, h), standing on the feet.
    pub size: [f32; 2],
    /// Pixel of a sheet cell that sits on the feet (bottom-centre of the hurtbox).
    pub sprite_feet: [f32; 2],
    /// Same while hanging from a ceiling (droppers).
    #[serde(default)]
    pub sprite_feet_hanging: Option<[f32; 2]>,
    /// Where its warning mark stands while it winds up, over the feet, facing right (none: on top of the
    /// hurtbox; for poses drawn higher than that).
    #[serde(default)]
    pub warn_at: Option<[f32; 2]>,
    /// Contact box = hurtbox shrunk by this much on each side (big bodies).
    #[serde(default)]
    pub contact_inset: f32,
    pub hp: i32,
    /// Damage of touching the body (0 = harmless body).
    pub contact: i32,
    /// Damage of the kind's attack (lunge, dive, charge, pounce, projectiles use their own).
    pub attack: i32,
    /// Knockback multiplier of its attack on players.
    #[serde(default = "one")]
    pub knockback: f32,
    pub xp: u32,
    /// Bosses only: seconds until a beaten boss waits in its arena again (dormant, for a
    /// rematch). Regular kinds have none: they stay dead until someone rests.
    #[serde(default)]
    pub respawn: Option<f32>,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub chase_speed: f32,
    #[serde(default)]
    pub aggro: f32,
    /// Hits don't interrupt its attacks (heavy enemies).
    #[serde(default)]
    pub poise: bool,
    /// What a ranged weapon's shot does to it, percent: the hides of bosses are thick, and
    /// something that large is never missed (docs/RANGED.md, "Thick hides").
    #[serde(default = "hundred")]
    pub shot_pct: i32,
    /// The same for casts of a focus (docs/MAGIC.md); what a shot does when left out.
    #[serde(default)]
    pub cast_pct: Option<i32>,
    #[serde(default = "hit_stun")]
    pub hit_stun: f32,
    /// Loot rolls on a kill (the boss bursts).
    #[serde(default = "one_u32")]
    pub loot_rolls: u32,
    #[serde(default)]
    pub sounds: Sounds,
    #[serde(default)]
    pub ai: AiParams,
    /// An afterlit boss ([`super::afterlit`]): the kind it once was.
    #[serde(default)]
    pub remembers: Option<String>,
    /// What every further player adds to its health beyond what they add to every foe's (share of its own).
    #[serde(default)]
    pub party_hp: f32,
}

impl EnemyDef {
    /// What it counts as wherever foes are told apart by kind: an afterlit boss as the one it remembers.
    pub fn counts_as(&self) -> &str {
        self.remembers.as_deref().unwrap_or(&self.key)
    }

    pub fn size_v(&self) -> V2 {
        V2::new(self.size[0], self.size[1])
    }

    /// What a cast of a focus does to it, percent.
    pub fn cast_hide(&self) -> i32 {
        self.cast_pct.unwrap_or(self.shot_pct)
    }

    pub fn is_boss(&self) -> bool {
        self.archetype == Archetype::Boss
    }

    /// A named mini-boss (bar with its name, reward once, on the map once met).
    pub fn is_mini(&self) -> bool {
        self.ai.mini.is_some()
    }

    /// A part of the giant.
    pub fn is_part(&self) -> bool {
        self.archetype == Archetype::Part
    }

    pub fn is_rare(&self) -> bool {
        self.ai.rare.is_some()
    }

    /// What a mini-boss has of its own.
    pub fn own(&self) -> Own {
        self.ai.mini.as_ref().map_or(Own::None, |m| m.own)
    }

    /// Looks along lines of sight or for places to stand ([`super::Sense::footing`]).
    pub fn needs_footing(&self) -> bool {
        matches!(
            self.archetype,
            Archetype::Leaper
                | Archetype::Sniper
                | Archetype::Blinker
                | Archetype::Douser
                | Archetype::Champion
                | Archetype::Rare
        )
    }

    /// Hangs in the air by itself (where it is placed, how it is reached).
    pub fn flies(&self) -> bool {
        matches!(
            self.archetype,
            Archetype::Flyer
                | Archetype::Swarm
                | Archetype::Skimmer
                | Archetype::Pulser
                | Archetype::Jetter
                | Archetype::Sniper
        ) || self.archetype == Archetype::Champion && self.ai.mini.as_ref().is_some_and(|m| m.flies)
    }

    pub fn matches(&self, name: &str) -> bool {
        self.key == name || self.aliases.iter().any(|a| a == name)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ProjectileDef {
    pub id: u8,
    pub key: String,
    #[serde(default)]
    pub sprite: Option<String>,
    pub size: [f32; 2],
    #[serde(default)]
    pub gravity: f32,
    pub damage: i32,
    pub life: f32,
    /// A slash destroys it (and down-slashes bounce off it).
    #[serde(default)]
    pub strikable: bool,
    /// Travels along the floor (shockwaves); its position is its bottom-centre.
    #[serde(default)]
    pub ground: bool,
    /// Keeps going after hitting a player (each player is hit at most once).
    #[serde(default)]
    pub pierce: bool,
    /// Sound when it bursts on the level geometry.
    #[serde(default)]
    pub impact_sound: Option<String>,
    /// Reels a player it hits toward where it was thrown from (grappler hooks).
    #[serde(default)]
    pub pull: bool,
    /// Knockback multiplier on players (gust walls push hard).
    #[serde(default = "one")]
    pub knock: f32,
    /// Its hit area is a disc as wide as `size`, not a box.
    #[serde(default)]
    pub round: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct LevelScaling {
    pub hp_per_level: f32,
    pub damage_per_level: f32,
    pub xp_per_level: f32,
}

impl Default for LevelScaling {
    fn default() -> Self {
        Self {
            hp_per_level: 0.25,
            damage_per_level: 0.15,
            xp_per_level: 0.35,
        }
    }
}

impl LevelScaling {
    fn mul(per: f32, level: u16) -> f32 {
        1.0 + per * f32::from(level.max(1) - 1)
    }
    pub fn hp(&self, base: i32, level: u16) -> i32 {
        ((base as f32) * Self::mul(self.hp_per_level, level)).round() as i32
    }
    pub fn damage(&self, base: i32, level: u16) -> i32 {
        if base <= 0 {
            return 0;
        }
        ((base as f32) * Self::mul(self.damage_per_level, level))
            .round()
            .max(1.0) as i32
    }
    pub fn xp(&self, base: u32, level: u16) -> u32 {
        ((base as f32) * Self::mul(self.xp_per_level, level)).round() as u32
    }
}

/// Elite modifiers (replicated as `EntityState::elite`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Elite {
    #[default]
    None = 0,
    /// Absorbs the first few hits (a visible shield).
    Shielded = 1,
    /// Moves and recovers faster (telegraphs keep their length).
    Fast = 2,
    /// Bursts on death after a telegraphed fuse.
    Volatile = 3,
    // ---- Only in darker worlds (docs/DUSK.md) ----
    /// Leaves flames where it goes.
    Smouldering = 4,
    /// Covers the foes round it: they take half of every blow until it falls.
    Warding = 5,
}

impl Elite {
    pub const MODIFIERS: [Elite; 3] = [Elite::Shielded, Elite::Fast, Elite::Volatile];
    /// In darker worlds: two of five.
    pub const DARK: [Elite; 5] = [
        Elite::Shielded,
        Elite::Smouldering,
        Elite::Fast,
        Elite::Warding,
        Elite::Volatile,
    ];

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Elite::Shielded,
            2 => Elite::Fast,
            3 => Elite::Volatile,
            4 => Elite::Smouldering,
            5 => Elite::Warding,
            _ => Elite::None,
        }
    }

    pub fn is_elite(self) -> bool {
        self != Elite::None
    }

    pub fn label(self) -> &'static str {
        match self {
            Elite::None => "",
            Elite::Shielded => "Shielded",
            Elite::Fast => "Swift",
            Elite::Volatile => "Volatile",
            Elite::Smouldering => "Smouldering",
            Elite::Warding => "Warding",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct EliteTuning {
    /// Chance per (re)spawn, plus `chance_per_player` per extra player, capped.
    pub chance: f32,
    pub chance_per_player: f32,
    pub max_chance: f32,
    /// Story zones below this level roll none (placed elites stand anyway): the first foes of a
    /// new character are ordinary ones.
    pub min_zone_level: u16,
    pub hp_mul: f32,
    pub damage_mul: f32,
    pub xp_mul: f32,
    /// Visual and hurtbox scale.
    pub scale: f32,
    pub extra_loot_rolls: u32,
    pub shield_hits: u8,
    pub fast_mul: f32,
    /// Fuse of a volatile elite's death blast (the `blast` projectile).
    pub blast_delay: f32,
}

impl Default for EliteTuning {
    fn default() -> Self {
        Self {
            chance: 0.08,
            chance_per_player: 0.05,
            max_chance: 0.4,
            min_zone_level: 0,
            hp_mul: 2.2,
            damage_mul: 1.3,
            xp_mul: 2.5,
            scale: 1.25,
            extra_loot_rolls: 2,
            shield_hits: 4,
            fast_mul: 1.35,
            blast_delay: 0.9,
        }
    }
}

impl EliteTuning {
    /// Chance (0..1) that a (re)spawn is elite with `players` in the zone.
    pub fn chance_for(&self, players: u32) -> f32 {
        (self.chance + self.chance_per_player * players.saturating_sub(1) as f32)
            .clamp(0.0, self.max_chance.max(self.chance))
    }

    /// Whether ordinary spawners of a story zone of this level roll at all.
    pub fn rolls_at(&self, zone_level: u16) -> bool {
        zone_level >= self.min_zone_level
    }

    /// Deterministic elite roll from a seed ([`elite_roll`]). `forced` spawners are always elite.
    /// Bosses are never elite. `dusk`: how dark the world is ([`crate::dusk`]).
    pub fn roll(&self, seed: u32, players: u32, forced: bool, dusk: u8) -> Elite {
        let h = mix(seed);
        let kinds: &[Elite] = if dusk > 0 {
            &Elite::DARK
        } else {
            &Elite::MODIFIERS
        };
        let pick = kinds[mix(h ^ 0x9e37) as usize % kinds.len()];
        if forced {
            return pick;
        }
        let roll = (h % 10_000) as f32 / 10_000.0;
        if roll < self.chance_for(players) + crate::dusk::step(dusk).elites {
            pick
        } else {
            Elite::None
        }
    }
}

/// The elite seed a player alone draws for a zone: from the session's number
/// (`--elite-seed=N`, else the clock's) and the rests it has seen, so a zone made up again after
/// a rest gets other elites. Number 0 always draws 0: the same rolls in every session.
pub fn draw_elite_seed(session: u32, rests: u32) -> u32 {
    if session == 0 {
        return 0;
    }
    mix(session.wrapping_add(rests.wrapping_mul(0x9e37_79b9))).max(1)
}

/// The elite seed of a zone on a server, from the seed the server keeps with it
/// (`ZoneWelcome::seed`): the same for everyone in it and for whoever takes it over, and another
/// one when a rest renews the empty zone. (Never 0, which would mean the fixed roll.)
pub fn online_elite_seed(zone_seed: u64) -> u32 {
    ((zone_seed >> 32) as u32 ^ zone_seed as u32).max(1)
}

/// The number behind one (re)spawn's elite roll: the zone's elite seed (0 adds nothing), the
/// zone's own seed, the spawner and its life count. Only the zone's simulation rolls; everyone
/// else is told (`EntityState::elite`).
pub fn elite_roll(elite_seed: u32, zone: u32, spawner: u32, lives: u32) -> u32 {
    let fixed = mix(zone ^ spawner.wrapping_mul(0x9e37_79b9) ^ lives.wrapping_mul(0x85eb_ca6b));
    if elite_seed == 0 {
        fixed
    } else {
        mix(fixed ^ elite_seed)
    }
}

/// Small integer hash (deterministic across clients).
pub fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EnemyCatalog {
    #[serde(default)]
    pub level_scaling: LevelScaling,
    #[serde(default)]
    pub elite: EliteTuning,
    #[serde(default)]
    pub projectiles: Vec<ProjectileDef>,
    pub kinds: Vec<EnemyDef>,
}

/// A kind that `remembers` another says only what is different; the rest is that one's.
fn fill_in(kinds: &mut [Value]) -> Result<(), String> {
    for i in 0..kinds.len() {
        let Some(of) = kinds[i].get("remembers").and_then(Value::as_str) else {
            continue;
        };
        let base = kinds.iter().find(|k| k["key"] == of);
        let mut base = base
            .ok_or(format!("nobody is the remembered `{of}`"))?
            .clone();
        if let Some(o) = base.as_object_mut() {
            o.remove("aliases");
        }
        lay_over(&mut base, std::mem::take(&mut kinds[i]));
        kinds[i] = base;
    }
    Ok(())
}

fn lay_over(base: &mut Value, new: Value) {
    match (base, new) {
        (Value::Object(b), Value::Object(n)) => {
            for (k, v) in n {
                lay_over(b.entry(k).or_insert(Value::Null), v);
            }
        }
        (b, n) => *b = n,
    }
}

impl EnemyCatalog {
    pub fn parse(json: &str) -> Result<Self, String> {
        let mut v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if let Some(Value::Array(kinds)) = v.get_mut("kinds") {
            fill_in(kinds)?;
        }
        let mut c: EnemyCatalog = serde_json::from_value(v).map_err(|e| e.to_string())?;
        for m in c.kinds.iter_mut().flat_map(|k| &mut k.ai.boss.own) {
            m.wound = format!("{}_windup", m.name);
        }
        c.validate()?;
        Ok(c)
    }

    fn validate(&self) -> Result<(), String> {
        if self.kinds.is_empty() {
            return Err("no enemy kinds".into());
        }
        for (i, k) in self.kinds.iter().enumerate() {
            if self.kinds[..i].iter().any(|o| o.id == k.id) {
                return Err(format!("duplicate enemy id {}", k.id));
            }
            if k.hp <= 0 || k.size[0] <= 0.0 || k.size[1] <= 0.0 {
                return Err(format!("{}: hp and size must be positive", k.key));
            }
            let shoots = matches!(
                k.archetype,
                Archetype::Turret
                    | Archetype::Lobber
                    | Archetype::Pulser
                    | Archetype::Jetter
                    | Archetype::Duelist
                    | Archetype::Mender
                    | Archetype::Leaper
                    | Archetype::Sniper
                    | Archetype::Crusher
                    | Archetype::Bristler
                    | Archetype::Chimer
            );
            if shoots && self.projectile(k.ai.projectile).is_none() {
                return Err(format!("{}: unknown projectile {}", k.key, k.ai.projectile));
            }
            for a in k.ai.rouse.swap.iter().flat_map(|(a, b)| [a, b]) {
                if AttackId::from_name(a) == AttackId::None {
                    return Err(format!("{}: unknown attack {a}", k.key));
                }
            }
            if k.archetype == Archetype::Champion && k.ai.mini.is_none()
                || k.archetype == Archetype::Rare && k.ai.rare.is_none()
            {
                return Err(format!("{}: no `ai.mini` / `ai.rare`", k.key));
            }
            for m in k.ai.mini.iter().flat_map(|m| &m.moves) {
                if !m.proj.is_empty() && self.projectile_by_key(&m.proj).is_none() {
                    return Err(format!("{}: unknown projectile {}", k.key, m.proj));
                }
                if !["a", "b", "c"].contains(&m.anim.as_str()) {
                    return Err(format!("{}: unknown rows {}", k.key, m.anim));
                }
            }
            for m in &k.ai.boss.own {
                if AttackId::from_name(&m.name) == AttackId::None || m.beats.is_empty() {
                    return Err(format!("{}: {} is no move", k.key, m.name));
                }
                let unknown = |f: &&Fire| self.projectile_by_key(&f.proj).is_none();
                if let Some(f) = m.fires.iter().find(unknown) {
                    return Err(format!("{}: unknown projectile {}", k.key, f.proj));
                }
            }
            for extra in [k.ai.cloud, k.ai.lamp] {
                if extra != 0 && self.projectile(extra).is_none() {
                    return Err(format!("{}: unknown projectile {extra}", k.key));
                }
            }
        }
        Ok(())
    }

    pub fn kind(&self, id: u16) -> Option<&EnemyDef> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// The afterlit form of the kind `key`, if it has one.
    pub fn afterlit(&self, key: &str) -> Option<&EnemyDef> {
        let mut all = self.kinds.iter();
        all.find(|k| k.remembers.as_deref() == Some(key))
    }

    pub fn by_name(&self, name: &str) -> Option<&EnemyDef> {
        self.kinds.iter().find(|k| k.matches(name))
    }

    pub fn projectile(&self, id: u8) -> Option<&ProjectileDef> {
        self.projectiles.iter().find(|p| p.id == id)
    }

    pub fn projectile_by_key(&self, key: &str) -> Option<&ProjectileDef> {
        self.projectiles.iter().find(|p| p.key == key)
    }
}

static CATALOG: OnceLock<EnemyCatalog> = OnceLock::new();

/// Installs the catalogue from the data file's text (once, before first use). Returns an error
/// if it doesn't parse (the embedded copy is used then) or a catalogue is already in use.
pub fn install(json: &str) -> Result<(), String> {
    let c = EnemyCatalog::parse(json)?;
    CATALOG
        .set(c)
        .map_err(|_| "enemy catalogue already initialised".to_owned())
}

/// The roster (the installed data file, or the embedded copy).
pub fn catalog() -> &'static EnemyCatalog {
    CATALOG.get_or_init(|| EnemyCatalog::parse(EMBEDDED).expect("embedded enemies.json is valid"))
}

/// Enemy kind by id (unknown ids fall back to the first kind).
pub fn enemy_def(id: u16) -> &'static EnemyDef {
    let c = catalog();
    c.kind(id).unwrap_or(&c.kinds[0])
}

/// Kind id for a spawner name in a zone file (`shellgrub`, `crawler`, ...).
pub fn kind_id(name: &str) -> Option<u16> {
    catalog().by_name(name).map(|k| k.id)
}

pub fn projectile_def(id: u8) -> Option<&'static ProjectileDef> {
    catalog().projectile(id)
}

/// Projectile id by key (`glob`, `orb`, `shockwave`, `shard`, `blast`, `slam`).
pub fn projectile_id(key: &str) -> u8 {
    catalog().projectile_by_key(key).map_or(0, |p| p.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_file_parses_with_every_kind() {
        let c = EnemyCatalog::parse(EMBEDDED).unwrap();
        for (key, arch) in [
            ("shellgrub", Archetype::Crawler),
            ("gloam_moth", Archetype::Flyer),
            ("bloomspitter", Archetype::Turret),
            ("stonehorn", Archetype::Brute),
            ("driplurk", Archetype::Dropper),
            ("colossus", Archetype::Boss),
            ("anvilback", Archetype::Guard),
            ("slagworm", Archetype::Burrower),
            ("cinderpot", Archetype::Lobber),
            ("sparkmite", Archetype::Swarm),
            ("kilnwraith", Archetype::Boss),
            ("wicklure", Archetype::Ambusher),
            ("ballastback", Archetype::Roller),
            ("knelljelly", Archetype::Pulser),
            ("inkcuttle", Archetype::Jetter),
            ("oarsman", Archetype::Duelist),
            ("brinechoir", Archetype::Mender),
            ("ferrymaster", Archetype::Duelist),
            ("falselight", Archetype::Boss),
            ("thudkin", Archetype::Leaper),
            ("glintwing", Archetype::Sniper),
            ("lacuna", Archetype::Blinker),
            ("lintelhob", Archetype::Bearer),
            ("lodehulk", Archetype::Crusher),
            ("splicer", Archetype::Splicer),
            ("assayer", Archetype::Blinker),
            ("counterpoise", Archetype::Boss),
            ("caretaker", Archetype::Boss),
            ("dustkin", Archetype::Drifter),
            ("douser", Archetype::Douser),
            ("swathe", Archetype::Shroud),
            ("castor", Archetype::Rebounder),
            ("pincushion", Archetype::Bristler),
            ("quarterjack", Archetype::Chimer),
        ] {
            let k = c.by_name(key).unwrap_or_else(|| panic!("{key} missing"));
            assert_eq!(k.archetype, arch);
        }
        assert_eq!(c.by_name("crawler").unwrap().id, 1, "legacy alias");
        for key in [
            "glob",
            "orb",
            "shockwave",
            "shard",
            "blast",
            "slam",
            "cinder",
            "ember_bolt",
            "ember_trail",
        ] {
            assert!(c.projectile_by_key(key).is_some(), "{key}");
        }
        // Every attack telegraph is long enough to react to.
        for k in &c.kinds {
            if k.archetype != Archetype::Boss {
                assert!(k.ai.windup >= 0.35, "{}: windup too short", k.key);
            }
        }
        let b = &c.by_name("colossus").unwrap().ai.boss;
        assert!(b.slam_windup >= 0.6 && b.volley_windup >= 0.5);
        assert_eq!(b.patterns.len(), 3);
    }

    #[test]
    fn sprite_keys_exist_in_the_art_manifest() {
        let (m, _) = crate::sheet::parse_manifest(include_str!(
            "../../../../godot/assets/enemies/enemies.json"
        ))
        .unwrap();
        for k in &catalog().kinds {
            assert!(m.contains_key(&k.sprite), "{}: sheet {}", k.key, k.sprite);
        }
    }

    #[test]
    fn level_scaling() {
        let s = LevelScaling::default();
        assert_eq!(s.hp(100, 1), 100);
        assert_eq!(s.hp(100, 3), 150);
        assert_eq!(s.damage(4, 1), 4);
        assert!(s.damage(4, 5) > 4);
        assert_eq!(s.damage(0, 9), 0);
        assert!(s.xp(10, 4) > 10);
    }

    /// A placed elite (a chest's guard, the Ferrymaster, the Assayer) is one in every session.
    #[test]
    fn placed_elites_do_not_depend_on_the_session() {
        let t = EliteTuning::default();
        for session in 0..500 {
            let seed = draw_elite_seed(session, session % 3);
            for players in [1, 4] {
                assert!(
                    t.roll(elite_roll(seed, 7, 12, 1), players, true, 0)
                        .is_elite()
                );
            }
        }
    }

    #[test]
    fn elite_rolls_are_deterministic_and_scale_with_players() {
        let t = EliteTuning::default();
        assert_eq!(t.roll(42, 1, false, 0), t.roll(42, 1, false, 0));
        assert!(t.roll(7, 1, true, 0).is_elite());
        let count = |players| {
            (0..4000u32)
                .filter(|s| t.roll(*s, players, false, 0).is_elite())
                .count()
        };
        let (solo, four) = (count(1), count(4));
        assert!(solo > 150 && solo < 500, "{solo}");
        assert!(four > solo * 2, "{solo} vs {four}");
        assert!(t.chance_for(100) <= t.max_chance);
        // All three modifiers show up.
        for m in Elite::MODIFIERS {
            assert!((0..200u32).any(|s| t.roll(s, 1, true, 0) == m));
        }
        // The dark ones only in darker worlds, and there more of all of them.
        for m in Elite::DARK {
            assert!((0..200u32).any(|s| t.roll(s, 1, true, 1) == m));
            assert_eq!(Elite::from_u8(m as u8), m);
            let usual = (0..200u32).any(|s| t.roll(s, 1, true, 0) == m);
            assert_eq!(usual, Elite::MODIFIERS.contains(&m));
        }
        let dark = |n| {
            (0..4000u32)
                .filter(|s| t.roll(*s, 1, false, n).is_elite())
                .count()
        };
        assert!(dark(0) < dark(1) && dark(1) < dark(2) && dark(2) < dark(3));
    }
}
