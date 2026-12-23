//! **Lantern Trials**: short, repeatable challenge rooms built around playing together (design in
//! docs/TRIALS.md).
//!
//! A trial is opened at the Trial Gate in Lanternrest. Every run is an instance: its own zone
//! id, `trial-<kind>-<run>-<level>-<mods>` (hex), built on demand from a hand-made room in
//! `godot/levels/trials/` (exactly like the Sounding builds its rooms), so zone authority,
//! hand-over, zone memory, late joiners and travel-to-ally work as for any zone. Three kinds,
//! each with one cooperation mechanic that scales with the party and has a solo variant:
//!
//! - **Gloam Crossing** ([`TrialKind::Lantern`]): carry a lantern through the gloom to the far
//!   altar. Its bearer can't attack, dash or cast; everyone outside its light slowly loses HP.
//!   Each hit the bearer takes dims the flame (the run's bonus). Solo: set it down, fight in its
//!   light, pick it up again.
//! - **Twinlock Vault** ([`TrialKind::Plates`]): every lock has a plate on each of two split
//!   paths and opens only while both are held at once; a plate keeps holding for a moment after
//!   you step off ([`plate_latch`]: seconds alone, a breath with friends). The last lock has four
//!   plates.
//! - **Tethered Hall** ([`TrialKind::Linked`]): waves of foes bound in tethers. Fell every member
//!   of a tether within the window ([`link_window`]) or the fallen rise again. Tethers grow with
//!   the party ([`link_size`]).
//!
//! The run's shared state ([`Run`]) is owned by the trial zone's authority and replicated as
//! `GameEvent::TrialState` (protocol v15); players ask the authority with `GameEvent::TrialAct`
//! and the hub hears `GameEvent::TrialNotice`. Score, rank, rewards and records are computed by
//! every client for itself from the same final state ([`Outcome`]), paid once per run
//! ([`TrialSave::record`]). The weekly featured trial reuses the Sounding's modifiers and week.

use std::collections::BTreeMap;

use coop_protocol::{PlayerId, TrialSnap};
use serde::{Deserialize, Serialize};

use super::enemy_ai::defs::mix;
use super::math::V2;
use super::sounding::Modifier;
use super::zone::{ObjKind, TILE, ZoneDef};

/// Zone id prefix of trial runs.
pub const PREFIX: &str = "trial-";
/// Folder of the trial rooms (not part of the world graph).
pub const LEVELS_DIR: &str = "res://levels/trials";
/// Seconds of countdown between "begin" and the start gate opening.
pub const COUNTDOWN: f32 = 4.0;
/// Highest level a trial runs at (the story's top).
pub const MAX_LEVEL: u16 = 50;
/// The authority repeats the trial state this often (late joiners, a new authority).
pub const STATE_EVERY: f32 = 2.0;
/// To be paid, a player must have been in the run at least this long (or the whole run).
pub const MIN_PRESENT: f32 = 45.0;
/// No trial can be run in less than this (seconds): two bots that nothing hurts carry the lantern
/// past every foe in 14.
pub const SHORTEST: f32 = 5.0;

/// The trial kinds. Append only: the number is on the wire and in run ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrialKind {
    Lantern,
    Plates,
    Linked,
}

impl TrialKind {
    pub const ALL: [TrialKind; 3] = [TrialKind::Lantern, TrialKind::Plates, TrialKind::Linked];

    pub fn num(self) -> u8 {
        self as u8
    }

    pub fn from_num(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n)).copied()
    }

    /// One letter in run ids.
    pub fn letter(self) -> char {
        match self {
            TrialKind::Lantern => 'l',
            TrialKind::Plates => 'p',
            TrialKind::Linked => 'k',
        }
    }

    pub fn from_letter(c: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| c.len() == 1 && c.starts_with(k.letter()))
    }

    /// Key in records (`TrialSave::bests`).
    pub fn key(self) -> &'static str {
        match self {
            TrialKind::Lantern => "gloam_crossing",
            TrialKind::Plates => "twinlock_vault",
            TrialKind::Linked => "tethered_hall",
        }
    }

    /// The room file in [`LEVELS_DIR`] (`<key>.zone`).
    pub fn base_zone(self) -> &'static str {
        self.key()
    }

    pub fn name(self) -> &'static str {
        match self {
            TrialKind::Lantern => "Gloam Crossing",
            TrialKind::Plates => "Twinlock Vault",
            TrialKind::Linked => "Tethered Hall",
        }
    }

    /// One line on the trial board.
    pub fn blurb(self) -> &'static str {
        match self {
            TrialKind::Lantern => {
                "Carry the lantern to the far altar. Its bearer can't fight: guard them."
            }
            TrialKind::Plates => "Hold both plates of a lock at once to open it.",
            TrialKind::Linked => "Fell every foe of a tether within seconds, or they rise.",
        }
    }

    /// What the bonus measures (results screen).
    pub fn bonus_name(self) -> &'static str {
        match self {
            TrialKind::Lantern => "Flame kept",
            TrialKind::Plates => "Locks in step",
            TrialKind::Linked => "Clean tethers",
        }
    }

    /// Par time in seconds for the full time score (a solo run gets a fifth more).
    pub fn par(self) -> f32 {
        match self {
            TrialKind::Lantern => 330.0,
            TrialKind::Plates => 300.0,
            TrialKind::Linked => 330.0,
        }
    }
}

/// The week a run counts in for the featured bonus: the week it was when the run began (seen
/// leaving the lobby), so a run that crosses the week's end keeps the bonus it started for. (Days
/// lock the same way, for the challenges.)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WeekLock(pub Option<u32>);

impl WeekLock {
    /// Called every frame with the run's phase and the clock's week; returns the run's week.
    pub fn see(&mut self, phase: Phase, now: u32) -> u32 {
        if phase != Phase::Lobby && self.0.is_none() {
            self.0 = Some(now);
        }
        self.0.unwrap_or(now)
    }
}

/// Week number of a unix time (the Sounding's weeks: one featured trial per week).
pub fn week_of(unix_secs: f64) -> u32 {
    super::sounding::week_of(unix_secs)
}

/// Modifiers a featured trial can carry (the Sounding's, minus those that only make sense in
/// its rooms: gusts, respawning packs, depth).
pub const FEATURED_MODS: [Modifier; 7] = [
    Modifier::ThickHide,
    Modifier::SharpTeeth,
    Modifier::SwiftFoes,
    Modifier::EliteTide,
    Modifier::GlassLantern,
    Modifier::ThinAir,
    Modifier::Volatile,
];

/// This week's featured trial and its modifier (the same for everyone: the server's week).
pub fn featured(week: u32) -> (TrialKind, Modifier) {
    let h = mix(week.wrapping_mul(0x2545_f491) ^ 0x7121_a1a5);
    let kind = TrialKind::ALL[h as usize % TrialKind::ALL.len()];
    let m = FEATURED_MODS[mix(h ^ 0x0bad_5eed) as usize % FEATURED_MODS.len()];
    (kind, m)
}

/// A trial run, parsed from / written to its zone id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId {
    pub kind: TrialKind,
    /// Distinguishes runs in one world (from the opening minute and the opener's id).
    pub run: u16,
    /// Enemy / reward level (the opener's Combat level, capped).
    pub level: u16,
    /// Sounding modifiers (bit mask); the featured run carries one.
    pub mods: u16,
}

impl RunId {
    pub fn new(kind: TrialKind, run: u16, level: u16, mods: u16) -> Self {
        Self {
            kind,
            run,
            level: level.clamp(1, MAX_LEVEL),
            mods,
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        let rest = id.strip_prefix(PREFIX)?;
        let mut it = rest.split('-');
        let kind = TrialKind::from_letter(it.next()?)?;
        let hex = |s: Option<&str>| s.and_then(|v| u32::from_str_radix(v, 16).ok());
        let run = u16::try_from(hex(it.next())?).ok()?;
        let level = u16::try_from(hex(it.next())?).ok()?;
        let mods = u16::try_from(hex(it.next())?).ok()?;
        if it.next().is_some()
            || level == 0
            || level > MAX_LEVEL
            || mods >= 1 << Modifier::ALL.len()
        {
            return None;
        }
        Some(Self {
            kind,
            run,
            level,
            mods,
        })
    }

    /// The zone id (short, `[a-z0-9-]`).
    pub fn zone_id(&self) -> String {
        format!(
            "{PREFIX}{}-{:x}-{:x}-{:x}",
            self.kind.letter(),
            self.run,
            self.level,
            self.mods
        )
    }

    pub fn modifiers(&self) -> Vec<Modifier> {
        super::sounding::modifiers(self.mods)
    }

    /// The featured run of `week` (its kind with that week's modifier).
    pub fn is_featured(&self, week: u32) -> bool {
        let (k, m) = featured(week);
        self.kind == k && self.mods == m.bit()
    }

    /// The modifiers' effect on foes and players (the Sounding's rules, without depth); foes
    /// never come back inside a run.
    pub fn scaling(&self) -> super::sounding::Scaling {
        let mut s = super::sounding::Scaling::NONE;
        let has = |m: Modifier| self.mods & m.bit() != 0;
        if has(Modifier::ThickHide) {
            s.hp_mul *= 1.4;
        }
        if has(Modifier::SharpTeeth) {
            s.dmg_mul *= 1.3;
        }
        if has(Modifier::SwiftFoes) {
            s.speed_mul = 1.2;
        }
        s.elite_third = has(Modifier::EliteTide);
        s.volatile = has(Modifier::Volatile);
        if has(Modifier::GlassLantern) {
            s.player_dmg_pct = 125;
            s.player_taken_pct = 125;
        }
        if has(Modifier::ThinAir) {
            s.heal_pct = 50;
        }
        s
    }

    /// Display name ("Gloam Crossing", "Gloam Crossing - Sharp Teeth").
    pub fn title(&self) -> String {
        let mods: Vec<&str> = self.modifiers().iter().map(|m| m.name()).collect();
        if mods.is_empty() {
            self.kind.name().to_owned()
        } else {
            format!("{} - {}", self.kind.name(), mods.join(" / "))
        }
    }
}

/// Is this zone id a trial run?
pub fn is_trial(zone: &str) -> bool {
    zone.starts_with(PREFIX)
}

/// Builds a run's room from its hand-made base: renamed, object ids moved to the run's id.
pub fn build_run(base: &ZoneDef, id: &RunId) -> ZoneDef {
    let mut z = base.walled_copy(&id.zone_id(), id.kind.name());
    for o in &mut z.objects {
        o.id = o.id.replacen(&base.id, &z.id, 1);
    }
    z.map_pos = (-6000, 6000);
    z
}

// ---------------------------------------------------------------------------------------------
// Party scaling
// ---------------------------------------------------------------------------------------------

/// Seconds a pressure plate keeps holding after everyone stepped off: long enough alone to run
/// to the twin plate, a breath with friends (who should stand on both at once).
///
/// Measured with the player bot (docs/TRIALS.md, "Measured"): 8 s alone missed every lock of
/// the vault (a climb through a shaft takes a person 6-10 s), so alone it is 12 s.
pub fn plate_latch(players: u32) -> f32 {
    match players {
        0 | 1 => 12.0,
        2 => 2.5,
        _ => 2.0,
    }
}

/// The latch of a plate whose lock has `plates` plates: with fewer players than plates
/// (two players at the last lock's four) somebody has to run from one plate to another, so
/// the latch is long enough for that run.
pub fn plate_latch_for(players: u32, plates: usize) -> f32 {
    if players as usize >= plates {
        plate_latch(players)
    } else if players <= 1 {
        // Alone at the last hall's four plates: two more seconds per extra plate.
        plate_latch(1) + 2.0 * plates.saturating_sub(2) as f32
    } else {
        6.0
    }
}

/// Seconds every foe of a tether must fall within once the first one fell.
///
/// Alone: 12 s (measured: the two members start in different quarters of the hall, and a
/// person needs most of 8 s just to cross to the second).
pub fn link_window(players: u32) -> f32 {
    match players {
        0 | 1 => 12.0,
        2 => 4.5,
        _ => 3.5,
    }
}

/// Foes per tether.
pub fn link_size(players: u32) -> usize {
    match players {
        0..=2 => 2,
        3..=5 => 3,
        _ => 4,
    }
}

/// Tethers in wave `wave` (1-based) for a party of `players`.
pub fn link_groups(wave: u8, players: u32) -> usize {
    match wave {
        1 => 1,
        2 => 2,
        3 => 2 + usize::from(players >= 4),
        _ => 3 + usize::from(players >= 6),
    }
}

/// Waves of the Tethered Hall.
pub const LINK_WAVES: u8 = 4;

/// Waves for a wave built for `players` (`Run::size`): alone the hall ends after three
/// (measured: four solo waves took a competent player 11-18 minutes with 5-9 falls).
pub fn link_waves(players: u8) -> u8 {
    if players <= 1 { 3 } else { LINK_WAVES }
}
/// Seconds between two waves.
pub const WAVE_GAP: f32 = 4.0;
/// Bands the tether spawners are sorted into (by x), slots per band.
pub const LINK_BANDS: usize = 4;

/// The Tethered Hall's tether spawners (`summon` enemies of the room), as entity indices
/// (spawner order, like `EntityId`s), sorted into [`LINK_BANDS`] bands by x (left to right)
/// and, within a band, bottom to top. Member `m` of tether `g` comes from band
/// `band_of(m, size, players)`, slot `g`: tether members start in different quarters.
pub fn link_slots(z: &ZoneDef) -> Vec<Vec<u32>> {
    let mut summons: Vec<(u32, V2)> = z
        .enemy_spawners()
        .into_iter()
        .enumerate()
        .filter(|(_, (s, _))| s.summon)
        .map(|(i, (_, p))| (i as u32, p))
        .collect();
    summons.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let per = summons.len().div_ceil(LINK_BANDS).max(1);
    let mut bands: Vec<Vec<(u32, V2)>> = summons.chunks(per).map(<[_]>::to_vec).collect();
    // Lowest first: the first wave's tether stands on the floor, later waves climb (measured:
    // starting with the perches over the far quarters, a level-20 player alone spent the whole
    // run on wave 1, 0 of 5 clears in 20 minutes).
    for b in &mut bands {
        b.sort_by(|a, b| b.1.y.total_cmp(&a.1.y).then(a.0.cmp(&b.0)));
    }
    bands
        .into_iter()
        .map(|b| b.into_iter().map(|(i, _)| i).collect())
        .collect()
}

/// Which band member `m` of a tether of `size` comes from (spread out over the hall; alone,
/// the two middle quarters, so one person can reach both within the window).
fn band_of(m: usize, size: usize, players: u32) -> usize {
    match size {
        0..=2 if players <= 1 => [1, 2][m.min(1)],
        0..=2 => [0, 3][m.min(1)],
        3 => [0, 3, 1][m.min(2)],
        _ => [0, 3, 1, 2][m.min(3)],
    }
}

/// The tethers of a wave: lists of entity indices (from [`link_slots`]).
pub fn wave_tethers(slots: &[Vec<u32>], wave: u8, players: u32) -> Vec<Vec<u32>> {
    let size = link_size(players);
    let groups = link_groups(wave, players);
    // Each wave draws different slots where the room has them (row = tether index + offset).
    let offset = usize::from(wave.saturating_sub(1)) % 2;
    (0..groups)
        .map(|g| {
            (0..size)
                .filter_map(|m| {
                    let band = slots.get(band_of(m, size, players))?;
                    if band.is_empty() {
                        return None;
                    }
                    Some(band[(g + offset) % band.len()])
                })
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The lantern
// ---------------------------------------------------------------------------------------------

/// Flame lost when the bearer is hit / goes down; it never goes below [`FLAME_MIN`].
pub const FLAME_HIT: u8 = 6;
pub const FLAME_FALL: u8 = 20;
pub const FLAME_MIN: u8 = 10;
/// Seconds outside the light before the gloom starts to hurt; HP lost per second after it
/// (percent of Max HP).
/// (Measured: 3 % after 2 s made the walk back from the antechamber after a fall cost a third
/// of a level-20 character's HP; the solo crossing took 11-14 minutes.)
pub const GLOOM_GRACE: f32 = 3.0;
pub const GLOOM_PCT: f32 = 2.0;
/// Reach (px) to take the lantern / set it on the altar.
pub const LANTERN_REACH: f32 = 26.0;

/// Radius (px) of the lantern's light at `flame`.
pub fn light_radius(flame: u8) -> f32 {
    56.0 + f32::from(flame.min(100)) * 0.6
}

/// The flame after the bearer was hit (`fell`: went down).
pub fn dim(flame: u8, fell: bool) -> u8 {
    flame
        .saturating_sub(if fell { FLAME_FALL } else { FLAME_HIT })
        .max(FLAME_MIN)
}

// ---------------------------------------------------------------------------------------------
// Run state (owned by the zone's authority, replicated as `TrialSnap`)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// Waiting in the antechamber (anyone can still come in).
    Lobby,
    /// "Begin" was rung: a short countdown.
    Countdown,
    Running,
    Done,
}

impl Phase {
    pub fn num(self) -> u8 {
        self as u8
    }

    pub fn from_num(n: u8) -> Self {
        match n {
            1 => Phase::Countdown,
            2 => Phase::Running,
            3 => Phase::Done,
            _ => Phase::Lobby,
        }
    }
}

/// Requests to the authority (`GameEvent::TrialAct::act`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Ring the bell: start the countdown.
    Begin,
    /// Take the lantern.
    Take,
    /// Set the lantern down where the sender stands (`arg` 1: the bearer went down).
    Drop,
    /// The bearer was hit while carrying (`arg` 1: went down).
    BearerHit,
    /// Set the lantern on the altar.
    Deliver,
}

impl Act {
    pub fn num(self) -> u8 {
        match self {
            Act::Begin => 0,
            Act::Take => 1,
            Act::Drop => 2,
            Act::BearerHit => 3,
            Act::Deliver => 4,
        }
    }

    pub fn from_num(n: u8) -> Option<Self> {
        Some(match n {
            0 => Act::Begin,
            1 => Act::Take,
            2 => Act::Drop,
            3 => Act::BearerHit,
            4 => Act::Deliver,
            _ => return None,
        })
    }
}

/// One trial run's shared state (see `TrialSnap` for the wire form).
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub kind: TrialKind,
    pub phase: Phase,
    /// Countdown left (countdown), run time (running), final time (done).
    pub secs: f32,
    pub falls: u16,
    /// Most players seen in the run.
    pub party: u8,
    pub carrier: Option<PlayerId>,
    pub item: V2,
    pub flame: u8,
    /// Locks open (plates), tethers cleared this wave (linked; bit 31: the wave was summoned),
    /// bit 0 lantern delivered.
    pub open: u32,
    /// Plate latches / tether windows, seconds left.
    pub timers: Vec<f32>,
    /// Linked: the wave (0 before the first).
    pub stage: u8,
    /// Linked: players the current wave was built for.
    pub size: u8,
    /// Linked: run time at which the current wave is summoned.
    pub stage_at: f32,
    pub misses: u16,
}

/// Bit 31 of `Run::open` (linked): this wave's tethers were summoned.
pub const SUMMONED: u32 = 1 << 31;

impl Run {
    pub fn new(kind: TrialKind, item: V2) -> Self {
        Self {
            kind,
            phase: Phase::Lobby,
            secs: 0.0,
            falls: 0,
            party: 1,
            carrier: None,
            item,
            flame: 100,
            open: 0,
            timers: Vec::new(),
            stage: 0,
            size: 1,
            stage_at: 0.0,
            misses: 0,
        }
    }

    pub fn to_snap(&self) -> TrialSnap {
        TrialSnap {
            kind: self.kind.num(),
            phase: self.phase.num(),
            secs: self.secs,
            falls: self.falls,
            party: self.party,
            carrier: self.carrier,
            item: self.item.arr(),
            meter: self.flame,
            open: self.open,
            timers: self
                .timers
                .iter()
                .map(|t| (t.max(0.0) * 1000.0).round().min(65_535.0) as u16)
                .collect(),
            stage: self.stage,
            size: self.size,
            stage_at: self.stage_at,
            misses: self.misses,
        }
    }

    pub fn from_snap(s: &TrialSnap) -> Option<Self> {
        Some(Self {
            kind: TrialKind::from_num(s.kind)?,
            phase: Phase::from_num(s.phase),
            secs: if s.secs.is_finite() {
                s.secs.max(0.0)
            } else {
                0.0
            },
            falls: s.falls,
            party: s.party.max(1),
            carrier: s.carrier,
            item: V2::from_arr(s.item),
            flame: s.meter.min(100),
            open: s.open,
            timers: s.timers.iter().map(|t| f32::from(*t) / 1000.0).collect(),
            stage: s.stage,
            size: s.size.max(1),
            stage_at: if s.stage_at.is_finite() {
                s.stage_at
            } else {
                0.0
            },
            misses: s.misses,
        })
    }

    /// Whether a state somebody sends is taken over. The authority's is. Another player's (sent
    /// to a new authority) only by who knows nothing yet or is behind: it may be a little old.
    pub fn believes(&self, other: &Run, unsynced: bool, from_authority: bool) -> bool {
        unsynced || from_authority || other.phase > self.phase
    }

    /// Merges a state heard from the authority into ours. The authority's state wins (its
    /// clock is the run's clock, even when ours ran ahead between states), except that the
    /// phase never goes back (a stale message from an earlier phase is ignored; done stays
    /// done) and the counts (falls, most players, misses) only go up.
    pub fn merge(&mut self, other: &Run) {
        if other.kind != self.kind || other.phase < self.phase {
            return;
        }
        let falls = self.falls.max(other.falls);
        let party = self.party.max(other.party);
        let misses = self.misses.max(other.misses);
        *self = other.clone();
        self.falls = falls;
        self.party = party;
        self.misses = misses;
    }

    /// The run's bonus, 0..=100.
    pub fn bonus(&self) -> u8 {
        match self.kind {
            TrialKind::Lantern => self.flame,
            // (6 per miss: the vault has eight locks since its second section; at 12 the same
            // care per lock that scored about 50 over four locks scored 0.)
            TrialKind::Plates => 100u16.saturating_sub(self.misses.saturating_mul(6)) as u8,
            TrialKind::Linked => 100u16.saturating_sub(self.misses.saturating_mul(15)) as u8,
        }
    }

    /// The final outcome (once done).
    pub fn outcome(&self) -> Outcome {
        Outcome {
            kind: self.kind,
            secs: self.secs,
            falls: self.falls,
            bonus: self.bonus(),
            party: self.party,
        }
    }

    /// Run time when the trial is running, else 0.
    pub fn running_secs(&self) -> f32 {
        match self.phase {
            Phase::Running | Phase::Done => self.secs,
            _ => 0.0,
        }
    }

    /// Authority: advances the clocks (countdown, run time, latches, tether windows).
    /// Returns true when the countdown just ended.
    pub fn tick(&mut self, dt: f32) -> bool {
        match self.phase {
            Phase::Countdown => {
                self.secs -= dt;
                if self.secs <= 0.0 {
                    self.phase = Phase::Running;
                    self.secs = 0.0;
                    return true;
                }
            }
            Phase::Running => self.secs += dt,
            _ => {}
        }
        false
    }

    /// Authority: "begin" was rung.
    pub fn begin(&mut self) -> bool {
        if self.phase != Phase::Lobby {
            return false;
        }
        self.phase = Phase::Countdown;
        self.secs = COUNTDOWN;
        true
    }

    pub fn finish(&mut self) {
        if self.phase == Phase::Running {
            self.phase = Phase::Done;
            self.carrier = None;
        }
    }

    pub fn see_players(&mut self, n: u32) {
        self.party = self.party.max(n.clamp(1, 255) as u8);
    }
}

// ---- The lantern (authority side) ----------------------------------------------------------

/// What a lantern request did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanternEvent {
    Taken(PlayerId),
    Dropped,
    Dimmed(u8),
    Delivered,
    Refused,
}

impl Run {
    /// Authority: applies a lantern request from `who` standing at `pos`. `altar`: where the
    /// lantern goes.
    pub fn lantern_act(
        &mut self,
        who: PlayerId,
        act: Act,
        arg: u32,
        pos: V2,
        altar: V2,
    ) -> LanternEvent {
        if self.kind != TrialKind::Lantern || self.phase != Phase::Running {
            return LanternEvent::Refused;
        }
        match act {
            Act::Take => {
                // Generous reach: the request left the bearer's client a moment ago.
                if self.carrier.is_none() && (pos - self.item).length() <= LANTERN_REACH * 2.5 {
                    self.carrier = Some(who);
                    LanternEvent::Taken(who)
                } else {
                    LanternEvent::Refused
                }
            }
            Act::Drop => {
                if self.carrier != Some(who) {
                    return LanternEvent::Refused;
                }
                self.carrier = None;
                self.item = pos;
                if arg == 1 {
                    self.flame = dim(self.flame, true);
                }
                LanternEvent::Dropped
            }
            Act::BearerHit => {
                if self.carrier != Some(who) {
                    return LanternEvent::Refused;
                }
                self.flame = dim(self.flame, arg == 1);
                LanternEvent::Dimmed(self.flame)
            }
            Act::Deliver => {
                if self.carrier != Some(who) || (pos - altar).length() > LANTERN_REACH * 3.0 {
                    return LanternEvent::Refused;
                }
                self.carrier = None;
                self.item = altar;
                self.open |= 1;
                self.finish();
                LanternEvent::Delivered
            }
            Act::Begin => LanternEvent::Refused,
        }
    }

    /// Authority: the bearer is no longer in the zone (left, disconnected): the lantern drops
    /// where they were last seen.
    pub fn bearer_gone(&mut self, last_seen: V2) -> bool {
        if self.carrier.take().is_some() {
            self.item = last_seen;
            true
        } else {
            false
        }
    }

    /// Where the light is (the bearer's feet when carried, else where it rests).
    pub fn light_at(&self, bearer_feet: Option<V2>) -> V2 {
        match (self.carrier, bearer_feet) {
            (Some(_), Some(p)) => p,
            _ => self.item,
        }
    }
}

// ---- Plates (authority side) ----------------------------------------------------------------

/// A pressure plate of the Twinlock Vault: its lock (1-based) and where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    pub lock: u8,
    pub pos: V2,
}

/// The vault's plates in zone order (their index is the index into `Run::timers`).
pub fn plates(z: &ZoneDef) -> Vec<Plate> {
    z.objects
        .iter()
        .filter_map(|o| match o.kind {
            ObjKind::Plate(lock) => Some(Plate {
                lock,
                pos: o.feet(),
            }),
            _ => None,
        })
        .collect()
}

/// Is a player standing on a plate (feet on its cell, a little forgiving)?
pub fn on_plate(plate: V2, feet: V2) -> bool {
    (feet.x - plate.x).abs() <= TILE * 0.9 && (feet.y - plate.y).abs() <= 6.0
}

/// What a plates tick did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlatesTick {
    /// Locks that opened this tick.
    pub opened: Vec<u8>,
    /// Plates whose latch ran out without their lock opening (a miss each).
    pub missed: usize,
    /// The last lock opened: the vault is done.
    pub finished: bool,
    /// Something visible changed (send the state).
    pub changed: bool,
}

impl Run {
    /// Authority: plate latches from who stands where (`pressed[i]` for plate `i`), with a
    /// latch of `latch` seconds; opens every lock whose plates all hold.
    pub fn plates_tick(
        &mut self,
        plates: &[Plate],
        pressed: &[bool],
        latch: f32,
        dt: f32,
    ) -> PlatesTick {
        self.plates_tick_with(plates, pressed, &|_| latch, dt)
    }

    /// [`Run::plates_tick`] with a latch per lock (`latch_of(lock)`).
    pub fn plates_tick_with(
        &mut self,
        plates: &[Plate],
        pressed: &[bool],
        latch_of: &dyn Fn(u8) -> f32,
        dt: f32,
    ) -> PlatesTick {
        let mut out = PlatesTick::default();
        if self.kind != TrialKind::Plates || self.phase != Phase::Running {
            return out;
        }
        self.timers.resize(plates.len(), 0.0);
        for (i, p) in plates.iter().enumerate() {
            let open = self.open & (1 << p.lock) != 0;
            let t = &mut self.timers[i];
            if open {
                if *t != 0.0 {
                    *t = 0.0;
                    out.changed = true;
                }
                continue;
            }
            let latch = latch_of(p.lock);
            if pressed.get(i).copied().unwrap_or(false) {
                if *t < latch - 0.25 {
                    out.changed = true;
                }
                *t = latch;
            } else if *t > 0.0 {
                *t -= dt;
                if *t <= 0.0 {
                    *t = 0.0;
                    out.changed = true;
                    // Its twin(s) never came: a miss.
                    out.missed += 1;
                }
            }
        }
        let last = plates.iter().map(|p| p.lock).max().unwrap_or(0);
        let mut locks: Vec<u8> = plates.iter().map(|p| p.lock).collect();
        locks.sort_unstable();
        locks.dedup();
        for lock in locks {
            if self.open & (1 << lock) != 0 {
                continue;
            }
            let all = plates
                .iter()
                .enumerate()
                .filter(|(_, p)| p.lock == lock)
                .all(|(i, _)| self.timers[i] > 0.0);
            if all {
                self.open |= 1 << lock;
                out.opened.push(lock);
                out.changed = true;
                for (i, p) in plates.iter().enumerate() {
                    if p.lock == lock {
                        self.timers[i] = 0.0;
                    }
                }
                if lock == last {
                    out.finished = true;
                }
            }
        }
        self.misses = self.misses.saturating_add(out.missed as u16);
        if out.finished {
            self.finish();
        }
        out
    }
}

// ---- Tethers (authority side) ---------------------------------------------------------------

/// What a tether tick did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkTick {
    /// Summon these entity indices (a new wave).
    pub summon: Vec<u32>,
    /// These fell too early: raise them again.
    pub rise: Vec<u32>,
    /// Tethers cleared this tick (index in the wave).
    pub cleared: Vec<usize>,
    pub wave_done: bool,
    pub finished: bool,
    pub changed: bool,
}

impl Run {
    /// Authority: the Tethered Hall. `tethers`: this wave's tethers (from [`wave_tethers`] with
    /// `self.size`); `alive(e)`: is entity index `e` standing; `players`: in the zone now.
    pub fn link_tick(
        &mut self,
        slots: &[Vec<u32>],
        alive: &dyn Fn(u32) -> bool,
        players: u32,
        dt: f32,
    ) -> LinkTick {
        let mut out = LinkTick::default();
        if self.kind != TrialKind::Linked || self.phase != Phase::Running {
            return out;
        }
        if self.stage == 0 {
            self.stage = 1;
            self.size = players.clamp(1, 255) as u8;
            self.stage_at = self.secs + 1.0;
            self.open = 0;
            out.changed = true;
        }
        let tethers = wave_tethers(slots, self.stage, u32::from(self.size));
        if self.open & SUMMONED == 0 {
            if self.secs >= self.stage_at {
                self.open = SUMMONED;
                self.timers = vec![0.0; tethers.len()];
                out.summon = tethers.iter().flatten().copied().collect();
                out.changed = true;
            }
            return out;
        }
        self.timers.resize(tethers.len(), 0.0);
        let window = link_window(players);
        for (g, members) in tethers.iter().enumerate() {
            if self.open & (1 << g) != 0 {
                continue;
            }
            let down = members.iter().filter(|e| !alive(**e)).count();
            if down == members.len() && !members.is_empty() {
                self.open |= 1 << g;
                self.timers[g] = 0.0;
                out.cleared.push(g);
                out.changed = true;
            } else if down > 0 {
                if self.timers[g] <= 0.0 {
                    // The first fall starts the window.
                    self.timers[g] = window;
                    out.changed = true;
                } else {
                    self.timers[g] -= dt;
                    if self.timers[g] <= 0.0 {
                        self.timers[g] = 0.0;
                        out.rise
                            .extend(members.iter().filter(|e| !alive(**e)).copied());
                        self.misses = self.misses.saturating_add(1);
                        out.changed = true;
                    }
                }
            } else if self.timers[g] > 0.0 {
                // (Risen again before the window ended: start fresh.)
                self.timers[g] = 0.0;
            }
        }
        let all = (0..tethers.len()).all(|g| self.open & (1 << g) != 0);
        if all {
            out.wave_done = true;
            out.changed = true;
            if self.stage >= link_waves(self.size) {
                out.finished = true;
                self.finish();
            } else {
                self.stage += 1;
                self.size = players.clamp(1, 255) as u8;
                self.stage_at = self.secs + WAVE_GAP;
                self.open = 0;
                self.timers.clear();
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Score, rank, rewards
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Rank {
    Bronze,
    Silver,
    Gold,
}

impl Rank {
    pub fn name(self) -> &'static str {
        match self {
            Rank::Bronze => "Bronze",
            Rank::Silver => "Silver",
            Rank::Gold => "Gold",
        }
    }
}

/// Gold from this score, silver from [`SILVER`]; any clear is bronze.
/// (Measured: at 800 a competent solo player took Gold in the vault three runs in five at
/// level 20; at 850 Gold needs a near-clean run as well as a fast one.)
pub const GOLD: u32 = 850;
pub const SILVER: u32 = 550;
/// Score lost per fall.
pub const FALL_COST: u32 = 60;

/// A finished run as every client sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub kind: TrialKind,
    pub secs: f32,
    pub falls: u16,
    /// 0..=100.
    pub bonus: u8,
    pub party: u8,
}

/// The time of a run whose clock another player kept (`theirs`), for somebody who was there for
/// `present` seconds of it by their own. Theirs counts, as for everybody: a slow machine, or one
/// that stood still for a moment, counts fewer seconds than passed. Only one that says hardly
/// anything did is not believed, since a record of no time at all would stand for good.
pub fn told_secs(theirs: f32, present: f32) -> f32 {
    if theirs < present * 0.5 {
        present - 2.0
    } else {
        theirs
    }
}

impl Outcome {
    /// Par for this party (solo runs get a fifth more time).
    pub fn par(&self) -> f32 {
        self.kind.par() * if self.party <= 1 { 1.2 } else { 1.0 }
    }

    /// Time score: 500 at or under par, falling to 0 at 2.5 x par.
    pub fn time_score(&self) -> u32 {
        let par = self.par();
        let over = (self.secs - par).max(0.0) / (1.5 * par);
        (500.0 * (1.0 - over).clamp(0.0, 1.0)).round() as u32
    }

    /// 5 x bonus + the time score weighted by the bonus (40 % of it with no bonus, all of it
    /// at 100) - falls. (Measured: with the full time score for anyone, two players who ran the
    /// lantern past every foe in 45 s with the flame at 10 took Silver, while a party that
    /// guarded it took Bronze: ignoring the mechanic paid. Speed counts most when the mechanic
    /// was played well.)
    pub fn score(&self) -> u32 {
        let bonus = u32::from(self.bonus.min(100));
        let s = bonus * 5 + self.time_score() * (40 + 60 * bonus / 100) / 100;
        s.saturating_sub(u32::from(self.falls) * FALL_COST)
    }

    pub fn rank(&self) -> Rank {
        match self.score() {
            s if s >= GOLD => Rank::Gold,
            s if s >= SILVER => Rank::Silver,
            _ => Rank::Bronze,
        }
    }
}

/// What a clear pays one player.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Reward {
    pub seals: u32,
    pub coins: u32,
    /// Flat skill XP (the weapon skill; Kinship too with allies).
    pub xp: u32,
    pub loot_rolls: u32,
    /// The first clear of this trial today (full value).
    pub first_today: bool,
    /// The first clear of the featured trial this week (bonus seals).
    pub featured: bool,
}

/// Seals for a rank: the day's first clear of a trial / every later one.
pub fn seals(rank: Rank, first_today: bool) -> u32 {
    match (rank, first_today) {
        (Rank::Bronze, true) => 6,
        (Rank::Silver, true) => 9,
        (Rank::Gold, true) => 14,
        (Rank::Bronze, false) => 1,
        (Rank::Silver, false) => 2,
        (Rank::Gold, false) => 3,
    }
}

/// Extra seals for the week's first clear of the featured trial.
pub const FEATURED_SEALS: u32 = 12;

/// The reward for a clear at `level`. Coins, XP and loot only on the day's first clear of each
/// trial: repeats pay a few seals, so trials are never a better coin or XP farm than the rest
/// of the game (`logic/exploits.rs`).
pub fn reward(rank: Rank, level: u16, first_today: bool, featured: bool) -> Reward {
    let l = u32::from(level.clamp(1, MAX_LEVEL));
    let mul = match rank {
        Rank::Bronze => 100,
        Rank::Silver => 115,
        Rank::Gold => 130,
    };
    let mut r = Reward {
        seals: seals(rank, first_today),
        first_today,
        featured,
        ..Default::default()
    };
    if first_today {
        r.coins = (20 + 8 * l) * mul / 100;
        r.xp = (150 + 12 * l) * mul / 100;
        r.loot_rolls = 1 + rank as u32;
    }
    if featured {
        r.seals += FEATURED_SEALS;
    }
    r
}

// ---------------------------------------------------------------------------------------------
// Per character: records, seals, the once-per-run / once-per-day ledger (a defaulted save field)
// ---------------------------------------------------------------------------------------------

/// Best run of one trial.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub score: u32,
    pub rank: Option<Rank>,
    /// Fastest clear (seconds; 0 = none).
    pub secs: f32,
    pub falls: u16,
    pub party: u8,
    pub clears: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrialSave {
    /// Trial seals (the trial shop's currency).
    pub seals: u32,
    /// Best run per trial key (`TrialKind::key`).
    pub bests: BTreeMap<String, Best>,
    /// The day of `today` and the trials cleared that day (bit = kind).
    pub day: u32,
    pub today: u8,
    /// The week the featured trial was last cleared in (its bonus once a week).
    pub featured_week: Option<u32>,
    /// Runs already paid (zone ids, the last few), so a reconnect never pays a run twice.
    pub paid: Vec<String>,
}

/// Runs remembered in `TrialSave::paid`.
const PAID_KEEP: usize = 24;

/// A recorded clear: what it paid and whether it beat the record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recorded {
    pub reward: Reward,
    pub new_best: bool,
    pub rank: Rank,
    pub score: u32,
}

impl TrialSave {
    /// Records a clear of `run` (zone id) with `o`, on `day` / `week`. `None` if this run was
    /// already paid (a reconnect, a second finish message).
    pub fn record(&mut self, run: &RunId, o: &Outcome, day: u32, week: u32) -> Option<Recorded> {
        let id = run.zone_id();
        if self.paid.contains(&id) {
            return None;
        }
        self.paid.push(id);
        if self.paid.len() > PAID_KEEP {
            let n = self.paid.len() - PAID_KEEP;
            self.paid.drain(..n);
        }
        if self.day != day {
            self.day = day;
            self.today = 0;
        }
        let bit = 1u8 << run.kind.num();
        let first_today = self.today & bit == 0;
        self.today |= bit;
        let featured = run.is_featured(week) && self.featured_week != Some(week);
        if featured {
            self.featured_week = Some(week);
        }
        let rank = o.rank();
        let score = o.score();
        let r = reward(rank, run.level, first_today, featured);
        self.seals = self.seals.saturating_add(r.seals);
        let b = self.bests.entry(run.kind.key().to_owned()).or_default();
        b.clears += 1;
        let new_best = score > b.score || b.rank.is_none();
        if new_best {
            b.score = score;
            b.rank = Some(rank);
            b.falls = o.falls;
            b.party = o.party;
        }
        if b.secs <= 0.0 || o.secs < b.secs {
            b.secs = o.secs;
        }
        Some(Recorded {
            reward: r,
            new_best,
            rank,
            score,
        })
    }

    pub fn best(&self, kind: TrialKind) -> Option<&Best> {
        self.bests.get(kind.key())
    }

    /// Cleared today (full rewards are used up for it)?
    pub fn cleared_today(&self, kind: TrialKind, day: u32) -> bool {
        self.day == day && self.today & (1 << kind.num()) != 0
    }

    /// Spends seals; false (nothing spent) if there aren't enough.
    pub fn spend(&mut self, n: u32) -> bool {
        if self.seals < n {
            return false;
        }
        self.seals -= n;
        true
    }
}

// ---------------------------------------------------------------------------------------------
// The trial shop (cosmetics with source `trial` in `cosmetics.json`, priced in seals)
// ---------------------------------------------------------------------------------------------

/// Formats seconds as `m:ss`.
pub fn clock(secs: f32) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Is the player in the lobby part of the room (left of the start gate)? Used for the gloom:
/// the antechamber is always lit.
pub fn in_antechamber(z: &ZoneDef, feet: V2) -> bool {
    z.objects
        .iter()
        .find(|o| matches!(o.kind, ObjKind::Gate(super::zone::GateTrigger::Trial(0))))
        .is_some_and(|g| feet.x < g.feet().x)
}

/// The altar's feet (lantern trial).
pub fn altar(z: &ZoneDef) -> Option<V2> {
    z.objects
        .iter()
        .find(|o| o.kind == ObjKind::TrialAltar)
        .map(|o| o.feet())
}

/// Where the lantern waits at the start.
pub fn lantern_start(z: &ZoneDef) -> Option<V2> {
    z.objects
        .iter()
        .find(|o| o.kind == ObjKind::TrialLantern)
        .map(|o| o.feet())
}

/// The bell's feet (begin / leave).
pub fn bell(z: &ZoneDef) -> Option<V2> {
    z.objects
        .iter()
        .find(|o| o.kind == ObjKind::TrialBell)
        .map(|o| o.feet())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::zone::GateTrigger;

    fn rooms() -> Vec<ZoneDef> {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels/trials");
        TrialKind::ALL
            .iter()
            .map(|k| {
                let p = dir.join(format!("{}.zone", k.base_zone()));
                let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p:?}: {e}"));
                ZoneDef::parse(&text).unwrap_or_else(|e| panic!("{p:?}: {e}"))
            })
            .collect()
    }

    #[test]
    fn the_featured_week_is_locked_when_the_run_begins() {
        let mut w = WeekLock::default();
        assert_eq!(w.see(Phase::Lobby, 10), 10, "the lobby follows the clock");
        assert_eq!(w.see(Phase::Lobby, 11), 11);
        assert_eq!(w.see(Phase::Countdown, 11), 11, "locked at the bell");
        assert_eq!(w.see(Phase::Running, 12), 11, "the week turned mid-run");
        assert_eq!(w.see(Phase::Done, 12), 11);
        // The featured run of week 11 still pays its bonus when it ends in week 12.
        let (fk, fm) = featured(11);
        let run = RunId::new(fk, 1, 20, fm.bit());
        let mut save = TrialSave::default();
        let o = Outcome {
            kind: fk,
            secs: 200.0,
            falls: 0,
            bonus: 100,
            party: 1,
        };
        let r = save.record(&run, &o, 80, w.see(Phase::Done, 12)).unwrap();
        assert!(
            r.reward.featured,
            "the bonus was lost across the week boundary"
        );
    }

    #[test]
    fn run_ids_round_trip_and_stay_short() {
        for kind in TrialKind::ALL {
            let r = RunId::new(kind, 0xbeef, 44, (1 << 10) - 1);
            let id = r.zone_id();
            assert!(id.len() <= coop_protocol::MAX_ZONE_LEN, "{id}");
            assert_eq!(coop_protocol::normalize_zone(&id), id, "survives the wire");
            assert_eq!(RunId::parse(&id), Some(r));
            assert!(is_trial(&id));
            assert!(!super::super::sounding::is_room(&id));
        }
        for bad in [
            "trial-",
            "trial-x-1-5-0",
            "trial-l-1-0-0",
            "trial-l-1-33-0",
            "trial-l-1-5",
            "trial-l-1-5-0-0",
            "trial-l-1-5-ffff",
            "hub",
        ] {
            assert_eq!(RunId::parse(bad), None, "{bad}");
        }
        assert_eq!(RunId::new(TrialKind::Plates, 1, 99, 0).level, MAX_LEVEL);
        assert_eq!(RunId::new(TrialKind::Plates, 1, 0, 0).level, 1);
    }

    #[test]
    fn the_featured_trial_is_the_same_all_week_and_changes() {
        let a = featured(2_919);
        assert_eq!(a, featured(2_919));
        let weeks: std::collections::BTreeSet<(TrialKind, u16)> = (2_900..2_960)
            .map(|w| {
                let (k, m) = featured(w);
                (k, m.bit())
            })
            .collect();
        assert!(weeks.len() > 8, "featured trials vary: {weeks:?}");
        for k in TrialKind::ALL {
            assert!(
                (2_900..2_960).any(|w| featured(w).0 == k),
                "{k:?} is featured some week"
            );
        }
        let (k, m) = featured(2_919);
        let run = RunId::new(k, 3, 20, m.bit());
        assert!(run.is_featured(2_919));
        assert!(!RunId::new(k, 3, 20, 0).is_featured(2_919));
        // The modifiers' rules: no depth, no respawning packs.
        let s = RunId::new(
            k,
            3,
            20,
            Modifier::ThickHide.bit() | Modifier::GlassLantern.bit(),
        )
        .scaling();
        assert!((s.hp_mul - 1.4).abs() < 1e-6);
        assert_eq!((s.player_dmg_pct, s.player_taken_pct), (125, 125));
        assert_eq!(s.respawn, None);
    }

    #[test]
    fn two_players_get_a_running_latch_at_a_lock_with_more_plates_than_them() {
        assert!(
            plate_latch_for(2, 4) >= 5.0,
            "one of two runs between two plates"
        );
        assert_eq!(plate_latch_for(2, 2), plate_latch(2));
        assert_eq!(plate_latch_for(4, 4), plate_latch(4));
        assert!(plate_latch_for(1, 4) > plate_latch(1), "four plates alone");
        assert_eq!(plate_latch_for(1, 2), plate_latch(1));
    }

    #[test]
    fn party_scaling_has_a_solo_variant_and_tightens_with_friends() {
        assert!(
            plate_latch(1) >= 6.0,
            "alone: time to run to the twin plate"
        );
        assert!(plate_latch(2) < plate_latch(1) && plate_latch(8) <= plate_latch(2));
        assert!(link_window(1) > link_window(2) && link_window(2) >= link_window(8));
        assert_eq!(link_size(1), 2);
        assert!(link_size(4) > link_size(2) && link_size(8) > link_size(4));
        for players in [1, 2, 4, 8, 30] {
            // A wave never needs more slots than the hall has (four bands of four).
            assert!(link_size(players) <= LINK_BANDS);
            for w in 1..=LINK_WAVES {
                assert!(link_groups(w, players) <= 4, "{players} wave {w}");
            }
        }
        assert!(link_groups(4, 8) > link_groups(4, 1));
    }

    #[test]
    fn the_rooms_parse_and_have_their_mechanics() {
        let rooms = rooms();
        for (kind, z) in TrialKind::ALL.iter().zip(&rooms) {
            assert_eq!(z.id, kind.base_zone());
            assert!(bell(z).is_some(), "{}: a bell", z.id);
            assert!(z.exits.is_empty(), "{}: a closed room", z.id);
            let start_gate = z
                .objects
                .iter()
                .filter(|o| matches!(o.kind, ObjKind::Gate(GateTrigger::Trial(0))))
                .count();
            assert_eq!(start_gate, 1, "{}: one start gate", z.id);
            assert!(
                in_antechamber(z, z.spawn),
                "{}: the spawn is in the antechamber",
                z.id
            );
            match kind {
                TrialKind::Lantern => {
                    let (l, a) = (lantern_start(z).unwrap(), altar(z).unwrap());
                    assert!(a.x - l.x > 60.0 * TILE, "{}: a long crossing", z.id);
                    assert!(!z.enemy_spawns().is_empty());
                }
                TrialKind::Plates => {
                    let ps = plates(z);
                    let mut locks: Vec<u8> = ps.iter().map(|p| p.lock).collect();
                    locks.sort_unstable();
                    locks.dedup();
                    // Two sections: three twin locks and a hall of four plates each.
                    assert_eq!(locks, (1..=8).collect::<Vec<u8>>(), "{}", z.id);
                    for l in &locks {
                        let n = ps.iter().filter(|p| p.lock == *l).count();
                        assert!(n >= 2, "lock {l} has {n} plates");
                        // Every lock opens a gate.
                        assert!(
                            z.objects.iter().any(
                                |o| matches!(o.kind, ObjKind::Gate(GateTrigger::Trial(g)) if g == *l)
                            ) || *l == 8,
                            "lock {l} gate"
                        );
                    }
                }
                TrialKind::Linked => {
                    let slots = link_slots(z);
                    assert_eq!(slots.len(), LINK_BANDS);
                    for b in &slots {
                        assert!(b.len() >= 4, "4 slots per band: {slots:?}");
                    }
                    // Every wave at every party size draws distinct spawners.
                    for players in [1, 2, 3, 4, 6, 8] {
                        for w in 1..=LINK_WAVES {
                            let t = wave_tethers(&slots, w, players);
                            let all: Vec<u32> = t.iter().flatten().copied().collect();
                            let mut d = all.clone();
                            d.sort_unstable();
                            d.dedup();
                            assert_eq!(d.len(), all.len(), "wave {w} x{players}: {t:?}");
                            assert_eq!(t.len(), link_groups(w, players));
                            for g in &t {
                                assert_eq!(g.len(), link_size(players));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_room_is_walkable_without_unlocks() {
        for z in rooms() {
            let bad = crate::logic::reach::unreachable(&z);
            assert!(bad.is_empty(), "{}: unreachable: {bad:?}", z.id);
        }
    }

    #[test]
    fn runs_are_built_from_their_room() {
        let rooms = rooms();
        let r = RunId::new(TrialKind::Plates, 0x1f, 12, 0);
        let z = build_run(&rooms[1], &r);
        assert_eq!(z.id, r.zone_id());
        assert!(z.objects.iter().all(|o| o.id.starts_with(&z.id)));
        assert_eq!(plates(&z), plates(&rooms[1]));
        assert_eq!(z, build_run(&rooms[1], &r), "deterministic");
    }

    #[test]
    fn a_new_authority_that_came_late_is_told_of_the_run() {
        let lobby = Run::new(TrialKind::Plates, V2::new(10.0, 20.0));
        let mut running = lobby.clone();
        running.phase = Phase::Running;
        // It had begun afresh already.
        assert!(lobby.believes(&running, false, false));
        assert!(lobby.believes(&running, true, false));
        // One who knows the run keeps their own: what others send may be a little old.
        assert!(!running.believes(&running, false, false));
        assert!(!running.believes(&lobby, false, false));
        assert!(running.believes(&running, false, true), "the authority's");
    }

    #[test]
    fn snapshots_round_trip_and_merge_forward() {
        let mut r = Run::new(TrialKind::Plates, V2::new(10.0, 20.0));
        r.phase = Phase::Running;
        r.secs = 42.5;
        r.timers = vec![0.0, 1.25, 7.0];
        r.open = 0b110;
        r.falls = 2;
        r.party = 4;
        let back = Run::from_snap(&r.to_snap()).unwrap();
        assert_eq!(back.timers, vec![0.0, 1.25, 7.0]);
        assert_eq!(back.secs, r.secs);
        assert_eq!(back.open, r.open);
        // The authority's clock wins (ours may have run ahead); counts only go up.
        let mut mine = back.clone();
        mine.secs = 50.0;
        mine.falls = 3;
        let mut stale = back.clone();
        stale.secs = 20.0;
        stale.falls = 1;
        stale.party = 6;
        mine.merge(&stale);
        assert_eq!((mine.secs, mine.falls, mine.party), (20.0, 3, 6));
        // A message from an earlier phase never takes the run back.
        let mut lobby = back.clone();
        lobby.phase = Phase::Lobby;
        mine.merge(&lobby);
        assert_eq!(mine.phase, Phase::Running);
        let mut done = back.clone();
        done.phase = Phase::Done;
        mine.merge(&done);
        assert_eq!(mine.phase, Phase::Done);
        mine.merge(&stale);
        assert_eq!(mine.phase, Phase::Done, "done stays done");
        assert!(
            Run::from_snap(&TrialSnap {
                kind: 9,
                ..Default::default()
            })
            .is_none()
        );
    }

    fn running(kind: TrialKind) -> Run {
        let mut r = Run::new(kind, V2::new(100.0, 200.0));
        assert!(r.begin());
        assert!(!r.begin(), "begins once");
        let mut started = false;
        for _ in 0..(COUNTDOWN * 60.0) as usize + 2 {
            started |= r.tick(1.0 / 60.0);
        }
        assert!(started);
        assert_eq!(r.phase, Phase::Running);
        r
    }

    #[test]
    fn the_lantern_is_carried_dimmed_dropped_and_delivered() {
        let altar = V2::new(2000.0, 200.0);
        let mut r = running(TrialKind::Lantern);
        let (a, b) = (PlayerId(1), PlayerId(2));
        assert_eq!(
            r.lantern_act(a, Act::Take, 0, V2::new(400.0, 200.0), altar),
            LanternEvent::Refused,
            "too far"
        );
        assert_eq!(
            r.lantern_act(a, Act::Take, 0, V2::new(105.0, 200.0), altar),
            LanternEvent::Taken(a)
        );
        assert_eq!(
            r.lantern_act(b, Act::Take, 0, V2::new(105.0, 200.0), altar),
            LanternEvent::Refused,
            "one bearer at a time"
        );
        assert_eq!(
            r.lantern_act(a, Act::BearerHit, 0, V2::ZERO, altar),
            LanternEvent::Dimmed(100 - FLAME_HIT)
        );
        assert!(light_radius(r.flame) < light_radius(100));
        // The bearer goes down: the lantern falls where they are, dimmer.
        assert_eq!(
            r.lantern_act(a, Act::Drop, 1, V2::new(600.0, 200.0), altar),
            LanternEvent::Dropped
        );
        assert_eq!(r.item, V2::new(600.0, 200.0));
        assert_eq!(r.flame, 100 - FLAME_HIT - FLAME_FALL);
        assert_eq!(r.light_at(None), V2::new(600.0, 200.0));
        // Someone else takes it on; the bearer disconnects: it drops where they were seen.
        assert_eq!(
            r.lantern_act(b, Act::Take, 0, V2::new(610.0, 200.0), altar),
            LanternEvent::Taken(b)
        );
        assert!(r.bearer_gone(V2::new(900.0, 180.0)));
        assert!(!r.bearer_gone(V2::ZERO));
        assert_eq!((r.carrier, r.item), (None, V2::new(900.0, 180.0)));
        // The flame never goes out.
        for _ in 0..50 {
            r.flame = dim(r.flame, true);
        }
        assert_eq!(r.flame, FLAME_MIN);
        r.lantern_act(a, Act::Take, 0, V2::new(900.0, 180.0), altar);
        assert_eq!(
            r.lantern_act(a, Act::Deliver, 0, V2::new(1000.0, 200.0), altar),
            LanternEvent::Refused,
            "not at the altar yet"
        );
        assert_eq!(
            r.lantern_act(a, Act::Deliver, 0, altar, altar),
            LanternEvent::Delivered
        );
        assert_eq!(r.phase, Phase::Done);
        assert_eq!(r.bonus(), FLAME_MIN);
    }

    fn vault() -> Vec<Plate> {
        let p = |lock, x| Plate {
            lock,
            pos: V2::new(x, 100.0),
        };
        vec![p(1, 0.0), p(1, 500.0), p(2, 1000.0), p(2, 1500.0)]
    }

    #[test]
    fn a_lock_opens_only_while_both_plates_hold() {
        let plates = vault();
        // Two players, short latch: one plate then the other too late = a miss.
        let mut r = running(TrialKind::Plates);
        let latch = plate_latch(2);
        let dt = 1.0 / 60.0;
        for _ in 0..30 {
            r.plates_tick(&plates, &[true, false, false, false], latch, dt);
        }
        let mut missed = 0;
        for _ in 0..((latch + 0.5) * 60.0) as usize {
            missed += r.plates_tick(&plates, &[false; 4], latch, dt).missed;
        }
        assert_eq!(missed, 1);
        assert_eq!(r.misses, 1);
        assert_eq!(r.open, 0);
        // Both at once: the lock opens, its plates are done.
        let t = r.plates_tick(&plates, &[true, true, false, false], latch, dt);
        assert_eq!(t.opened, vec![1]);
        assert!(r.open & 2 != 0);
        // Solo: the long latch lets one player run from plate to plate.
        let mut solo = running(TrialKind::Plates);
        let latch1 = plate_latch(1);
        solo.plates_tick(&plates, &[false, false, true, false], latch1, dt);
        let mut opened = Vec::new();
        for _ in 0..(5.0 * 60.0) as usize {
            opened.extend(solo.plates_tick(&plates, &[false; 4], latch1, dt).opened);
        }
        let t = solo.plates_tick(&plates, &[false, false, false, true], latch1, dt);
        assert_eq!(t.opened, vec![2], "{opened:?}");
        assert!(t.finished, "the last lock finishes the vault");
        assert_eq!(solo.phase, Phase::Done);
        assert_eq!(solo.misses, 0);
        assert_eq!(solo.bonus(), 100);
    }

    #[test]
    fn tethers_must_fall_together_or_rise() {
        // Four bands of four slots.
        let slots: Vec<Vec<u32>> = (0..4)
            .map(|b| (0..4).map(|s| b * 4 + s).collect())
            .collect();
        let mut r = running(TrialKind::Linked);
        let mut dead: std::collections::BTreeSet<u32> = Default::default();
        let dt = 1.0 / 60.0;
        let tick = |r: &mut Run, dead: &std::collections::BTreeSet<u32>| {
            let d = dead.clone();
            r.link_tick(&slots, &move |e| !d.contains(&e), 2, dt)
        };
        // Wave 1 for two players: one tether of two, summoned after a second.
        let mut summoned = Vec::new();
        for _ in 0..120 {
            summoned.extend(tick(&mut r, &dead).summon);
            r.tick(dt);
        }
        assert_eq!(summoned.len(), 2, "{summoned:?}");
        assert_eq!(r.stage, 1);
        // One falls; the other survives the window: the fallen one rises.
        dead.insert(summoned[0]);
        let mut rise = Vec::new();
        for _ in 0..((link_window(2) + 0.5) * 60.0) as usize {
            rise.extend(tick(&mut r, &dead).rise);
            r.tick(dt);
        }
        assert_eq!(rise, vec![summoned[0]]);
        assert_eq!(r.misses, 1);
        dead.clear();
        // Both fall within the window: cleared, next wave after the gap.
        dead.insert(summoned[0]);
        tick(&mut r, &dead);
        dead.insert(summoned[1]);
        let t = tick(&mut r, &dead);
        assert_eq!(t.cleared, vec![0]);
        assert!(t.wave_done);
        assert_eq!(r.stage, 2);
        // Through every wave (everyone falls together) to the end.
        let mut waves = 1;
        let mut guard = 0;
        while r.phase == Phase::Running && guard < 100_000 {
            guard += 1;
            let t = tick(&mut r, &dead);
            if !t.summon.is_empty() {
                waves += 1;
                dead.clear();
                dead.extend(t.summon.iter().copied());
            }
            r.tick(dt);
        }
        assert_eq!(waves, link_waves(2) as usize);
        assert_eq!(r.phase, Phase::Done);
        assert_eq!(r.bonus(), 85);
        // A new authority continues the wave from the snapshot.
        let mut a = running(TrialKind::Linked);
        for _ in 0..120 {
            a.link_tick(&slots, &|_| true, 3, dt);
            a.tick(dt);
        }
        let b = Run::from_snap(&a.to_snap()).unwrap();
        assert_eq!(
            (b.stage, b.size, b.open & SUMMONED != 0),
            (a.stage, a.size, true)
        );
    }

    #[test]
    fn scores_and_ranks() {
        let o = |secs: f32, falls: u16, bonus: u8, party: u8| Outcome {
            kind: TrialKind::Plates,
            secs,
            falls,
            bonus,
            party,
        };
        let par = TrialKind::Plates.par();
        assert_eq!(o(par, 0, 100, 2).score(), 1000);
        assert_eq!(o(par, 0, 100, 2).rank(), Rank::Gold);
        assert_eq!(o(par * 2.5, 0, 0, 2).score(), 0);
        assert_eq!(o(par * 2.5, 0, 0, 2).rank(), Rank::Bronze);
        // Falls cost, slow runs cost, a solo run gets more time.
        assert!(o(par, 2, 100, 2).score() < o(par, 0, 100, 2).score());
        assert!(o(par * 1.6, 0, 100, 2).score() < o(par * 1.1, 0, 100, 2).score());
        assert!(o(par * 1.15, 0, 80, 1).score() > o(par * 1.15, 0, 80, 2).score());
        assert_eq!(o(par * 1.15, 0, 80, 1).time_score(), 500);
        assert_eq!(o(par * 1.3, 0, 70, 2).rank(), Rank::Silver);
        assert_eq!(o(10.0, 20, 100, 2).score(), 0, "never below zero");
        // Rushing past the mechanic (bonus 10 at par) is no better than Bronze, and a careful
        // run a little slower beats it.
        assert_eq!(o(par * 0.2, 0, 10, 2).rank(), Rank::Bronze);
        assert!(o(par * 1.3, 0, 90, 2).score() > o(par * 0.2, 0, 10, 2).score());
    }

    #[test]
    fn a_run_pays_once_and_full_rewards_once_a_day() {
        let mut s = TrialSave::default();
        let week = 2_919;
        let (fk, fm) = featured(week);
        let other = TrialKind::ALL.into_iter().find(|k| *k != fk).unwrap();
        let run = RunId::new(other, 1, 20, 0);
        let gold = Outcome {
            kind: other,
            secs: 200.0,
            falls: 0,
            bonus: 100,
            party: 2,
        };
        let first = s.record(&run, &gold, 10, week).unwrap();
        assert!(first.reward.first_today && first.new_best);
        assert_eq!(first.rank, Rank::Gold);
        assert!(first.reward.coins > 0 && first.reward.xp > 0 && first.reward.loot_rolls == 3);
        assert!(
            s.record(&run, &gold, 10, week).is_none(),
            "the same run pays once"
        );
        // A second run the same day: a few seals only.
        let again = s
            .record(&RunId::new(other, 2, 20, 0), &gold, 10, week)
            .unwrap();
        assert!(!again.reward.first_today);
        assert_eq!(
            (again.reward.coins, again.reward.xp, again.reward.loot_rolls),
            (0, 0, 0)
        );
        assert_eq!(again.reward.seals, seals(Rank::Gold, false));
        // The next day pays in full again.
        let next = s
            .record(&RunId::new(other, 3, 20, 0), &gold, 11, week)
            .unwrap();
        assert!(next.reward.first_today);
        // The featured run: bonus seals once a week.
        let f = RunId::new(fk, 4, 20, fm.bit());
        let fo = Outcome { kind: fk, ..gold };
        let fr = s.record(&f, &fo, 11, week).unwrap();
        assert!(fr.reward.featured);
        assert_eq!(fr.reward.seals, seals(Rank::Gold, true) + FEATURED_SEALS);
        let fr2 = s
            .record(&RunId::new(fk, 5, 20, fm.bit()), &fo, 12, week)
            .unwrap();
        assert!(!fr2.reward.featured, "featured bonus once a week");
        // Records: best score, fastest time, clears.
        let b = s.best(other).unwrap();
        assert_eq!((b.clears, b.rank), (3, Some(Rank::Gold)));
        let slower = Outcome {
            secs: 900.0,
            falls: 3,
            ..gold
        };
        let r = s
            .record(&RunId::new(other, 6, 20, 0), &slower, 12, week)
            .unwrap();
        assert!(!r.new_best);
        assert_eq!(s.best(other).unwrap().secs, 200.0);
        // Spending seals.
        let have = s.seals;
        assert!(!s.spend(have + 1));
        assert!(s.spend(have));
        assert_eq!(s.seals, 0);
        // The ledger stays short.
        for i in 0..100 {
            s.record(&RunId::new(other, 100 + i, 20, 0), &gold, 12, week);
        }
        assert!(s.paid.len() <= PAID_KEEP);
    }

    #[test]
    fn trial_records_are_a_defaulted_save_field() {
        use crate::logic::character::Character;
        let mut c = Character::new("Old");
        let run = RunId::new(TrialKind::Linked, 1, 9, 0);
        let o = Outcome {
            kind: TrialKind::Linked,
            secs: 321.0,
            falls: 1,
            bonus: 70,
            party: 3,
        };
        c.trials.record(&run, &o, 5, 9).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        let back = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(back.trials, c.trials);
        assert!(back.trials.seals > 0);
        // A save from before trials (no `trials` field) loads with empty records.
        v["character"].as_object_mut().unwrap().remove("trials");
        let old = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(old.trials, TrialSave::default());
        assert_eq!(old.name, "Old");
        // Unknown fields inside it (a newer game) are ignored.
        let mut v2: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        v2["character"]["trials"]["future"] = serde_json::json!(1);
        assert_eq!(
            Character::from_json(&v2.to_string()).unwrap().trials,
            c.trials
        );
    }

    #[test]
    fn clocks_read_as_minutes() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(61.4), "1:01");
        assert_eq!(clock(-3.0), "0:00");
    }

    #[test]
    fn the_time_of_a_run_is_what_its_host_says_unless_that_is_absurd() {
        // A host who lost 28 s to a slow machine: their time, as in their own results.
        assert_eq!(told_secs(300.0, 328.0), 300.0);
        assert_eq!(told_secs(300.0, 12.0), 300.0, "a late joiner");
        assert_eq!(told_secs(170.0, 330.0), 170.0);
        let of = |secs| Outcome {
            kind: TrialKind::Plates,
            secs,
            falls: 0,
            bonus: 100,
            party: 2,
        };
        let (host, friend) = (of(300.0), of(told_secs(300.0, 328.0)));
        assert_eq!((host.score(), host.rank()), (friend.score(), friend.rank()));
        // A clock that stands still.
        assert_eq!(told_secs(0.0, 330.0), 328.0);
    }
}
