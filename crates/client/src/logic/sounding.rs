//! **The Sounding**: the repeatable endgame (design in docs/ENDGAME.md).
//!
//! The Galewell's wardens measured the deep with a lantern line. From the Sounding well in the
//! Windbreak Gallery a party drops down **fathom** by fathom: every fathom is a room remixed
//! from an existing combat zone (exits walled up, its spawners re-rolled from a seeded roster of
//! the game's creatures, everything else stripped), at a fixed level ([`LEVEL`]) that only gets
//! tougher with depth and the run's **modifiers**. Clear every foe and the line glows: Up at it
//! to go deeper. Every fifth fathom is a quiet **landing**: the party votes one of three
//! modifiers onto the rest of the run (riskier, and each one raises the fathom reward).
//!
//! Everything about a room is a pure function of its id, `sounding-<week>-<run>-<depth>-<mods>`
//! (hex), so the netcode needs nothing new: the id *is* the zone (zone authority, hand-over,
//! zone memory, late joiners, travel-to-ally all work as for any zone), a friend dropping in
//! mid-run lands in the same room with the same rules, and the whole week shares one seed: the
//! room order and the vote offers are the same for everyone that week (server clock). A landing's
//! vote travels as shared prop state (`GameEvent::PropChanged`): each voter's pick under
//! `sounding/vote/<player>` and the first descender's tally under [`DECISION_PROP`], so everyone
//! who goes down from that landing goes to the same next room.
//!
//! Rewards feed skills and looks rather than power: per fathom a little Wayfaring XP and coins
//! (once per run and depth), the deepest fathom of the week and of all time (saved), and depth
//! milestones that unlock the Sounding's cosmetics and a title.

use serde::{Deserialize, Serialize};

use super::enemy_ai::defs::mix;
use super::math::V2;
use super::zone::{EnemySpawn, ObjKind, TILE, ZoneDef, ZoneObject};

/// Zone id prefix of Sounding rooms.
pub const PREFIX: &str = "sounding-";
/// Every room's level (enemies, loot): the top of the story. Depth adds HP and damage instead.
pub const LEVEL: u16 = 50;
/// The deepest fathom there is: far below any anyone reached. (Deeper ones, in the zone name of
/// somebody we follow, would only spoil our record.)
pub const MAX_DEPTH: u16 = 999;
/// A landing (vote, no foes) every this many fathoms.
pub const LANDING_EVERY: u16 = 5;
/// Shared prop id under which a landing's decision is stored (`state` = option index + 1).
pub const DECISION_PROP: &str = "sounding/decision";
/// Prefix of a player's vote prop (`sounding/vote/<player id>`, `state` = option index + 1).
pub const VOTE_PROP: &str = "sounding/vote/";
/// Deepest fathom the depth scaling grows to (beyond it only modifiers add).
pub const DEPTH_CAP: u16 = 40;

/// Zones a fathom can be remixed from: combat zones with room to fight (no hub, no rest stops,
/// no boss arenas, no tiny secret rooms).
pub const ROOM_POOL: &[&str] = &[
    "mossgate_walk",
    "rootwound",
    "sunken_belfry",
    "hollow_drop",
    "prism_chimney",
    "echo_pools",
    "glimmer_hall",
    "ivy_cistern",
    "geode_hollow",
    "cinder_gate",
    "slag_galleries",
    "bellows_shaft",
    "crucible_hall",
    "gale_stair",
    "chime_spires",
    "banner_bridges",
    "breathing_hall",
    "weeping_steps",
    "tidelocks",
    "wreckers_row",
    "bell_deeps",
    "upside_row",
    "slack_lines",
    "long_plumb",
];
/// Kinds that hover: they take a room's air slots, come to you, and need no floor.
pub(crate) const AIR: &[&str] = &[
    "gloam_moth",
    "sparkmite",
    "galeshrike",
    "knelljelly",
    "inkcuttle",
    "glintwing",
];
/// The landing every fifth fathom (a small, quiet room).
pub const LANDING_BASE: &str = "hollow_reliquary";

/// Pool zones whose spawn point can't reach every foe once the exits are walled up (a shaft
/// entered at the bottom): their rooms are entered at this exit's arrival instead. The sweep
/// test `every_room_of_many_weeks_can_be_cleared` checks every pool zone's entry.
pub const ROOM_ENTRY: &[(&str, char)] = &[("hollow_drop", '1'), ("prism_chimney", '1')];

/// Where a room built from `base` is entered (feet): its spawn, or the exit named in
/// [`ROOM_ENTRY`].
pub fn room_entry(base: &ZoneDef) -> V2 {
    ROOM_ENTRY
        .iter()
        .find(|(z, _)| *z == base.id)
        .and_then(|(_, d)| base.exits.iter().find(|e| e.digit == *d))
        .map_or(base.spawn, |e| e.arrival)
}

/// Run modifiers (bit `n` of the room id's modifier mask).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    ThickHide,
    SharpTeeth,
    EliteTide,
    SwiftFoes,
    Squalls,
    GlassLantern,
    ThinAir,
    Volatile,
    PackHunters,
    DeepPressure,
}

impl Modifier {
    pub const ALL: [Modifier; 10] = [
        Modifier::ThickHide,
        Modifier::SharpTeeth,
        Modifier::EliteTide,
        Modifier::SwiftFoes,
        Modifier::Squalls,
        Modifier::GlassLantern,
        Modifier::ThinAir,
        Modifier::Volatile,
        Modifier::PackHunters,
        Modifier::DeepPressure,
    ];

    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }

    pub fn name(self) -> &'static str {
        match self {
            Modifier::ThickHide => "Thick Hide",
            Modifier::SharpTeeth => "Sharp Teeth",
            Modifier::EliteTide => "Elite Tide",
            Modifier::SwiftFoes => "Swift Foes",
            Modifier::Squalls => "Squalls",
            Modifier::GlassLantern => "Glass Lantern",
            Modifier::ThinAir => "Thin Air",
            Modifier::Volatile => "Volatile Deep",
            Modifier::PackHunters => "Pack Hunters",
            Modifier::DeepPressure => "Deep Pressure",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Modifier::ThickHide => "Foes have 40% more HP.",
            Modifier::SharpTeeth => "Foes hit 30% harder.",
            Modifier::EliteTide => "A third of all foes are elites.",
            Modifier::SwiftFoes => "Foes move and recover 20% faster.",
            Modifier::Squalls => "Gusts sweep every fathom.",
            Modifier::GlassLantern => "You deal 25% more damage and take 25% more.",
            Modifier::ThinAir => "Healing is halved.",
            Modifier::Volatile => "Every foe bursts when it falls.",
            Modifier::PackHunters => "Fallen foes rise again after 25 s.",
            Modifier::DeepPressure => "Depth toughens foes twice as fast.",
        }
    }

    /// Extra fathom reward (percent) for running with it.
    pub fn reward_pct(self) -> u32 {
        match self {
            Modifier::GlassLantern | Modifier::Squalls | Modifier::ThinAir => 10,
            Modifier::DeepPressure | Modifier::PackHunters => 20,
            _ => 15,
        }
    }
}

/// The modifiers of a mask, in order.
pub fn modifiers(mask: u16) -> Vec<Modifier> {
    Modifier::ALL
        .into_iter()
        .filter(|m| mask & m.bit() != 0)
        .collect()
}

/// Week number of a unix time (weeks since the epoch; the shared server clock online).
pub fn week_of(unix_secs: f64) -> u32 {
    (unix_secs.max(0.0) / (7.0 * 86_400.0)) as u32
}

/// A Sounding room, parsed from / written to its zone id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoomId {
    pub week: u32,
    /// Distinguishes parallel runs in one world (from the start time).
    pub run: u16,
    /// 1-based fathom.
    pub depth: u16,
    pub mods: u16,
}

impl RoomId {
    /// The first fathom of a new run.
    pub fn first(week: u32, run: u16) -> Self {
        Self {
            week,
            run,
            depth: 1,
            mods: 0,
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        let rest = id.strip_prefix(PREFIX)?;
        let mut it = rest.split('-');
        let hex = |s: Option<&str>| s.and_then(|v| u32::from_str_radix(v, 16).ok());
        let week = hex(it.next())?;
        let run = u16::try_from(hex(it.next())?).ok()?;
        let depth = u16::try_from(hex(it.next())?).ok()?;
        let mods = u16::try_from(hex(it.next())?).ok()?;
        if it.next().is_some()
            || depth == 0
            || depth > MAX_DEPTH
            || mods >= 1 << Modifier::ALL.len()
        {
            return None;
        }
        Some(Self {
            week,
            run,
            depth,
            mods,
        })
    }

    /// The zone id (at most 32 chars, `[a-z0-9-]`).
    pub fn zone_id(&self) -> String {
        format!(
            "{PREFIX}{:x}-{:x}-{:x}-{:x}",
            self.week, self.run, self.depth, self.mods
        )
    }

    pub fn is_landing(&self) -> bool {
        self.depth.is_multiple_of(LANDING_EVERY)
    }

    pub fn has(&self, m: Modifier) -> bool {
        self.mods & m.bit() != 0
    }

    /// The next fathom; from a landing, with the voted modifier (if any) added.
    pub fn next(&self, picked: Option<Modifier>) -> Self {
        let mut n = *self;
        n.depth = self.depth.saturating_add(1).min(MAX_DEPTH);
        if let Some(m) = picked {
            n.mods |= m.bit();
        }
        n
    }

    fn seed(&self) -> u32 {
        mix(self.week.wrapping_mul(0x9e37_79b9) ^ 0x50_d1d0)
    }

    /// The zone this fathom is remixed from (seeded by the week: every run that week dives
    /// through the same rooms; never the same room twice in a row).
    pub fn base_zone(&self) -> &'static str {
        if self.is_landing() {
            return LANDING_BASE;
        }
        let pick = |d: u16| {
            mix(self.seed() ^ u32::from(d).wrapping_mul(0x85eb_ca6b)) as usize % ROOM_POOL.len()
        };
        // Walk down from the top so a room never follows itself (landings in between count).
        let mut prev = usize::MAX;
        let mut i = 0;
        for d in 1..=self.depth.min(400) {
            i = pick(d);
            if i == prev {
                i = (i + 1) % ROOM_POOL.len();
            }
            prev = if d % LANDING_EVERY == 0 {
                usize::MAX
            } else {
                i
            };
        }
        ROOM_POOL[i]
    }

    /// Display name ("Fathom 7 (echoes of the Banner Bridges)" is built by the caller).
    pub fn name(&self) -> String {
        if self.is_landing() {
            format!("The Sounding - Landing {}", self.depth)
        } else {
            format!("The Sounding - Fathom {}", self.depth)
        }
    }

    /// The three modifiers offered at this landing (seeded by the week and depth; never one
    /// already running). Empty once every modifier is on.
    pub fn offers(&self) -> Vec<Modifier> {
        let mut pool: Vec<Modifier> = Modifier::ALL
            .into_iter()
            .filter(|m| !self.has(*m))
            .collect();
        let mut out = Vec::new();
        let mut h = mix(self.seed() ^ 0x0ff3 ^ u32::from(self.depth));
        while out.len() < 3 && !pool.is_empty() {
            let i = h as usize % pool.len();
            out.push(pool.remove(i));
            h = mix(h ^ 0x1234_5679);
        }
        out
    }

    /// Enemy kinds of this fathom (by placement): ground and air slots.
    pub fn roster(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        const GROUND: &[&str] = &[
            "shellgrub",
            "stonehorn",
            "bloomspitter",
            "anvilback",
            "slagworm",
            "cinderpot",
            "reelhook",
            "cairnwarden",
            "hushpiper",
            "wicklure",
            "ballastback",
            "oarsman",
            "brinechoir",
            "thudkin",
            "lacuna",
            "lintelhob",
            "lodehulk",
            "splicer",
        ];
        let mut h = mix(self.seed() ^ u32::from(self.depth).wrapping_mul(0x27d4_eb2f));
        let mut pick = |from: &[&'static str], n: usize| {
            let mut pool = from.to_vec();
            let mut out = Vec::new();
            while out.len() < n && !pool.is_empty() {
                out.push(pool.remove(h as usize % pool.len()));
                h = mix(h ^ 0x5bd1_e995);
            }
            out
        };
        // Deeper fathoms mix more kinds.
        let kinds = 2 + usize::from(self.depth.min(20) / 7);
        (pick(GROUND, kinds), pick(AIR, 2))
    }

    /// The rules of this fathom.
    pub fn scaling(&self) -> Scaling {
        let d = f32::from(self.depth.min(DEPTH_CAP).saturating_sub(1));
        let steep = if self.has(Modifier::DeepPressure) {
            2.0
        } else {
            1.0
        };
        let mut s = Scaling {
            hp_mul: 1.0 + 0.05 * d * steep,
            dmg_mul: 1.0 + 0.025 * d * steep,
            speed_mul: 1.0,
            elite_third: self.has(Modifier::EliteTide),
            volatile: self.has(Modifier::Volatile),
            respawn: if self.has(Modifier::PackHunters) {
                Some(25.0)
            } else {
                None
            },
            player_dmg_pct: 100,
            player_taken_pct: 100,
            heal_pct: 100,
        };
        if self.has(Modifier::ThickHide) {
            s.hp_mul *= 1.4;
        }
        if self.has(Modifier::SharpTeeth) {
            s.dmg_mul *= 1.3;
        }
        if self.has(Modifier::SwiftFoes) {
            s.speed_mul = 1.2;
        }
        if self.has(Modifier::GlassLantern) {
            s.player_dmg_pct = 125;
            s.player_taken_pct = 125;
        }
        if self.has(Modifier::ThinAir) {
            s.heal_pct = 50;
        }
        s
    }

    /// Coins and the Wayfaring XP multiplier for clearing this fathom (paid once per run and
    /// depth, see [`SoundingSave::reward_due`]).
    pub fn reward(&self) -> Reward {
        let d = u32::from(self.depth.min(30));
        let bonus: u32 = modifiers(self.mods).iter().map(|m| m.reward_pct()).sum();
        Reward {
            coins: (25 + 5 * d) * (100 + bonus) / 100,
            xp_mul: 1.0 + d as f32 * 0.05 + bonus as f32 / 100.0,
        }
    }
}

/// What a fathom does to foes and players.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scaling {
    pub hp_mul: f32,
    pub dmg_mul: f32,
    pub speed_mul: f32,
    /// Every third spawner is an elite.
    pub elite_third: bool,
    /// Every foe bursts on death.
    pub volatile: bool,
    /// Foes rise again after this many seconds (else not at all inside a run).
    pub respawn: Option<f32>,
    pub player_dmg_pct: i32,
    pub player_taken_pct: i32,
    pub heal_pct: i32,
}

impl Scaling {
    pub const NONE: Scaling = Scaling {
        hp_mul: 1.0,
        dmg_mul: 1.0,
        speed_mul: 1.0,
        elite_third: false,
        volatile: false,
        respawn: None,
        player_dmg_pct: 100,
        player_taken_pct: 100,
        heal_pct: 100,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reward {
    pub coins: u32,
    pub xp_mul: f32,
}

/// Is this zone id a Sounding room?
pub fn is_room(zone: &str) -> bool {
    zone.starts_with(PREFIX)
}

/// The landing's decision from the votes seen (`(voter, option index)`): most votes wins, a tie
/// goes to the lower option. `None` without votes (the descender's own pick then decides).
pub fn tally(votes: &[(u32, u8)], options: usize) -> Option<u8> {
    if options == 0 || votes.is_empty() {
        return None;
    }
    let mut count = vec![0u32; options];
    for (_, v) in votes {
        if let Some(c) = count.get_mut(usize::from(*v)) {
            *c += 1;
        }
    }
    let best = count.iter().copied().max().unwrap_or(0);
    if best == 0 {
        return None;
    }
    count.iter().position(|c| *c == best).map(|i| i as u8)
}

/// Builds a fathom from its base zone: exits walled up, every object except terrain hazards
/// and enemy spawners stripped, spawners re-rolled from the fathom's roster (landings: none),
/// the lantern line placed at the spawn, and gust lanes added under the Squalls modifier.
pub fn build_room(base: &ZoneDef, id: &RoomId) -> ZoneDef {
    let mut z = base.walled_copy(&id.zone_id(), &id.name());
    let (ground, air) = id.roster();
    let landing = id.is_landing();
    let mut n_ground = 0usize;
    let mut n_air = 0usize;
    let mut objects = Vec::new();
    for o in &base.objects {
        let keep = match &o.kind {
            ObjKind::Enemy(spawn) => {
                if landing || spawn.summon {
                    None
                } else {
                    // Ceiling droppers count as air slots: a walker put on a ceiling falls to
                    // whatever is below, which can be a pit no one can reach.
                    let flying = AIR.contains(&spawn.kind.as_str()) || spawn.kind == "driplurk";
                    let kind = if flying {
                        n_air += 1;
                        air[(n_air - 1) % air.len()]
                    } else {
                        n_ground += 1;
                        ground[(n_ground - 1) % ground.len()]
                    };
                    let mut s = EnemySpawn::new(kind);
                    s.elite = spawn.elite;
                    Some(ObjKind::Enemy(s))
                }
            }
            k @ (ObjKind::Spikes { .. }
            | ObjKind::Platform { .. }
            | ObjKind::Vent { .. }
            | ObjKind::Crumble
            | ObjKind::Conveyor { .. }
            | ObjKind::Gust { .. }
            | ObjKind::Updraft { .. }
            | ObjKind::Tide { flood: false, .. }
            | ObjKind::Hollow {
                pull:
                    super::weight::Pull::Light | super::weight::Pull::Heavy | super::weight::Pull::Turn,
                ..
            }
            | ObjKind::Hidden
            | ObjKind::Deco(_)
            | ObjKind::Prop(_)
            | ObjKind::Pot
            | ObjKind::Crate) => Some(k.clone()),
            _ => None,
        };
        if let Some(kind) = keep {
            objects.push(ZoneObject {
                kind,
                ch: o.ch,
                cell: o.cell,
                id: o.id.replacen(&base.id, &z.id, 1),
            });
        }
    }
    // A hushpiper calls hushmotes: give each one a pair of dormant motes beside it.
    let pipers: Vec<(i32, i32)> = objects
        .iter()
        .filter(|o| matches!(&o.kind, ObjKind::Enemy(s) if s.kind == "hushpiper"))
        .map(|o| o.cell)
        .collect();
    for (k, (x, y)) in pipers.into_iter().enumerate() {
        for dx in [-1, 1] {
            // In open air only (a mote spawned inside rock would be stuck).
            let (mx, my) = (x + dx, (y - 2).max(1));
            if base.solid(mx, my) || base.solid(mx, my + 1) {
                continue;
            }
            let mut s = EnemySpawn::new("hushmote");
            s.summon = true;
            objects.push(ZoneObject {
                kind: ObjKind::Enemy(s),
                ch: 'm',
                cell: (mx, my),
                id: format!("{}/mote{}", z.id, k * 2 + usize::from(dx > 0)),
            });
        }
    }
    // The lantern line: where you arrive (Up at it once the fathom is clear).
    z.spawn = room_entry(base);
    let mut spawn_cell = (
        (z.spawn.x / TILE).floor() as i32,
        (z.spawn.y / TILE).ceil() as i32 - 1,
    );
    // On the floor you land on, in a room entered from above.
    while spawn_cell.1 + 1 < z.height && !z.standable(spawn_cell.0, spawn_cell.1 + 1) {
        spawn_cell.1 += 1;
    }
    objects.push(ZoneObject {
        kind: ObjKind::Sounding,
        ch: 'O',
        cell: spawn_cell,
        id: format!("{}/line", z.id),
    });
    if id.has(Modifier::Squalls) {
        // Two gust lanes across the room, blowing opposite ways out of step.
        for (k, frac) in [(0, 0.35f32), (1, 0.7)] {
            let y = ((z.height as f32 * frac) as i32).clamp(3, z.height - 2);
            objects.push(ZoneObject {
                kind: ObjKind::Gust {
                    dir: if k == 0 { 1 } else { -1 },
                    w: (z.width - 4).max(1) as f32,
                    h: 5.0,
                    period: 7.0,
                    phase: 3.5 * k as f32,
                    on: 1.8,
                },
                ch: 'g',
                cell: (2, y),
                id: format!("{}/squall{k}", z.id),
            });
        }
    }
    z.objects = objects;
    z.map_pos = (-4000, 4000);
    z
}

/// Per character: the Sounding's records. A defaulted save field (older saves have none).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundingSave {
    /// Deepest fathom ever cleared.
    pub best: u16,
    /// Week of `week_best`.
    pub week: u32,
    /// Deepest fathom cleared this week.
    pub week_best: u16,
    /// The run fathom rewards were last paid in, and the deepest paid: `(week, run, depth)`.
    pub paid: (u32, u16, u16),
    /// The same for the last [`RUNS_KEPT`] runs one was in, the latest last (since save field
    /// `paid` alone, a cleared room of one run paid again after a visit to another's).
    pub runs: Vec<(u32, u16, u16)>,
}

/// Runs remembered as paid. The only way back into the cleared room of another run is to a
/// friend who stands there, so this is more than there can be in turn.
const RUNS_KEPT: usize = 64;

impl SoundingSave {
    /// Records a cleared fathom; returns whether its reward is due (once per run and depth).
    pub fn cleared(&mut self, id: &RoomId) -> bool {
        self.best = self.best.max(id.depth);
        if self.week != id.week {
            self.week = id.week;
            self.week_best = 0;
        }
        self.week_best = self.week_best.max(id.depth);
        // (A save from before `runs` knows the last one only.)
        let here = |(w, r, _): &(u32, u16, u16)| (*w, *r) == (id.week, id.run);
        let known = match self.runs.iter().position(here) {
            Some(i) => Some(self.runs.remove(i)),
            None => Some(self.paid).filter(here),
        };
        let before = known.map_or(0, |k| k.2);
        let now = (id.week, id.run, before.max(id.depth));
        if self.runs.len() >= RUNS_KEPT {
            self.runs.remove(0);
        }
        self.runs.push(now);
        self.paid = now;
        id.depth > before
    }

    /// This week's deepest fathom as of `week`.
    pub fn week_best(&self, week: u32) -> u16 {
        if self.week == week { self.week_best } else { 0 }
    }
}

/// Depth milestones (deepest fathom ever cleared): cosmetic set pieces, a title, a badge. The
/// cosmetics catalogue's `sounding:<depth>` sources unlock from these.
pub const MILESTONES: &[u16] = &[5, 10, 15, 20];

/// The title earned at fathom 10.
pub const TITLE: (&str, u16) = ("deep_sounded", 10);

/// Where the lantern line of a room is (feet), if it has one.
pub fn line_feet(z: &ZoneDef) -> Option<V2> {
    z.objects
        .iter()
        .find(|o| o.kind == ObjKind::Sounding)
        .map(|o| o.feet())
}

/// A landing's decision when the first one went down with nothing picked. (Not an offer's index:
/// who follows picks nothing either, whatever is voted since, and lands in the same room.)
pub const NO_PICK: u8 = u8::MAX;

/// The decision after hearing the shared prop `state` (an offer's index + 1; 255: nothing).
pub fn decided(before: Option<u8>, state: u8) -> Option<u8> {
    match state {
        0 => before,
        255 => before.or(Some(NO_PICK)),
        v => Some(v - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A friend's zone name can't make a record nobody could have dived to.
    #[test]
    fn there_is_a_deepest_fathom() {
        let last = RoomId {
            depth: MAX_DEPTH,
            ..RoomId::first(7, 9)
        };
        assert_eq!(RoomId::parse(&last.zone_id()), Some(last));
        assert_eq!(last.next(None), last);
        let deeper = RoomId {
            depth: MAX_DEPTH + 1,
            ..last
        };
        assert_eq!(RoomId::parse(&deeper.zone_id()), None);
    }

    #[test]
    fn going_down_with_nothing_picked_is_a_decision() {
        assert_eq!(decided(None, 0), None);
        assert_eq!(decided(None, 2), Some(1));
        let none = decided(None, 255);
        assert_eq!(none, Some(NO_PICK), "kept: a vote after it changes nothing");
        assert_eq!(decided(Some(1), 255), Some(1), "a pick stands");
        for r in (0..40).map(|d| RoomId {
            depth: d,
            ..RoomId::first(7, 9)
        }) {
            assert!(r.offers().get(usize::from(NO_PICK)).is_none());
        }
    }
    use crate::logic::world::WorldDef;

    fn world() -> WorldDef {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        WorldDef::load_dir(&dir).unwrap()
    }

    #[test]
    fn room_ids_round_trip_and_stay_short() {
        let r = RoomId {
            week: 2_919,
            run: 0xbeef,
            depth: 37,
            mods: (1 << 10) - 1,
        };
        let id = r.zone_id();
        assert!(id.len() <= coop_protocol::MAX_ZONE_LEN, "{id}");
        assert_eq!(coop_protocol::normalize_zone(&id), id, "survives the wire");
        assert_eq!(RoomId::parse(&id), Some(r));
        for bad in [
            "sounding-",
            "sounding-1-2-0-0",
            "sounding-1-2-3",
            "hub",
            "sounding-1-2-3-4-5",
            "sounding-1-2-3-ffff",
        ] {
            assert_eq!(RoomId::parse(bad), None, "{bad}");
        }
        assert!(is_room(&id) && !is_room("hub"));
    }

    #[test]
    fn the_week_seed_fixes_rooms_and_offers_for_everyone() {
        let a = RoomId::first(100, 1);
        let b = RoomId::first(100, 999);
        let c = RoomId::first(101, 1);
        let rooms = |r: RoomId| -> Vec<&str> {
            let mut r = r;
            (0..12)
                .map(|_| {
                    let z = r.base_zone();
                    r = r.next(None);
                    z
                })
                .collect()
        };
        assert_eq!(rooms(a), rooms(b), "same week, same dive");
        assert_ne!(rooms(a), rooms(c), "a new week, a new dive");
        // Never the same room twice in a row; a landing every fifth fathom.
        let rs = rooms(a);
        for w in rs.windows(2) {
            assert_ne!(w[0], w[1]);
        }
        assert_eq!(rs[4], LANDING_BASE);
        assert_eq!(rs[9], LANDING_BASE);
        let l = RoomId { depth: 5, ..a };
        assert_eq!(l.offers(), RoomId { depth: 5, ..b }.offers());
        assert_eq!(l.offers().len(), 3);
        // Offers never repeat a running modifier, and run dry when everything is on.
        let all = RoomId {
            mods: (1 << 10) - 1,
            ..l
        };
        assert!(all.offers().is_empty());
        let one = l.next(Some(l.offers()[0]));
        let later = RoomId { depth: 10, ..one };
        assert!(!later.offers().contains(&l.offers()[0]));
    }

    #[test]
    fn depth_and_modifiers_toughen_foes_and_pay_more() {
        let r = RoomId::first(7, 7);
        let deep = RoomId { depth: 21, ..r };
        assert_eq!(r.scaling(), Scaling { ..r.scaling() });
        assert!((r.scaling().hp_mul - 1.0).abs() < 1e-6);
        assert!(deep.scaling().hp_mul > 1.9 && deep.scaling().dmg_mul > 1.45);
        let capped = RoomId { depth: 400, ..r };
        assert!(capped.scaling().hp_mul <= 1.0 + 0.05 * f32::from(DEPTH_CAP));
        let pressure = RoomId {
            mods: Modifier::DeepPressure.bit(),
            ..deep
        };
        assert!(pressure.scaling().hp_mul > deep.scaling().hp_mul * 1.4);
        let s = RoomId {
            mods: Modifier::GlassLantern.bit()
                | Modifier::ThinAir.bit()
                | Modifier::PackHunters.bit(),
            ..r
        }
        .scaling();
        assert_eq!(
            (s.player_dmg_pct, s.player_taken_pct, s.heal_pct),
            (125, 125, 50)
        );
        assert_eq!(s.respawn, Some(25.0));
        // Rewards grow with depth and risk, and stop growing at depth 30.
        assert!(deep.reward().coins > r.reward().coins);
        assert!(pressure.reward().coins > deep.reward().coins);
        assert_eq!(
            RoomId { depth: 30, ..r }.reward(),
            RoomId { depth: 99, ..r }.reward()
        );
        assert!(
            RoomId {
                depth: 99,
                mods: (1 << 10) - 1,
                ..r
            }
            .reward()
            .coins
                < 500
        );
    }

    #[test]
    fn votes_tally_by_majority_then_the_lower_option() {
        assert_eq!(tally(&[], 3), None);
        assert_eq!(tally(&[(1, 2)], 3), Some(2));
        assert_eq!(tally(&[(1, 2), (2, 0), (3, 2)], 3), Some(2));
        assert_eq!(tally(&[(1, 1), (2, 0)], 3), Some(0), "tie: lower option");
        assert_eq!(tally(&[(1, 9)], 3), None, "bad votes ignored");
    }

    #[test]
    fn rooms_are_remixed_walled_and_have_a_line() {
        let w = world();
        let mut r = RoomId::first(2_919, 3);
        r.mods = Modifier::Squalls.bit();
        for _ in 0..20 {
            let base = &w.zones[r.base_zone()];
            let z = build_room(base, &r);
            assert_eq!(z.id, r.zone_id());
            assert!(z.exits.is_empty(), "walled");
            for e in &base.exits {
                for (x, y) in &e.cells {
                    assert!(z.solid(*x, *y), "{} exit walled", base.id);
                }
            }
            assert!(line_feet(&z).is_some());
            assert!(z.miniboss.is_none(), "{}", z.id);
            let enemies = z.enemy_spawners();
            if r.is_landing() {
                assert!(enemies.is_empty(), "landings are quiet");
            } else {
                assert!(!enemies.is_empty(), "{} has foes", base.id);
                let (ground, air) = r.roster();
                for (s, _) in &enemies {
                    assert!(
                        ground.contains(&s.kind.as_str())
                            || air.contains(&s.kind.as_str())
                            || (s.kind == "hushmote" && s.summon),
                        "{}",
                        s.kind
                    );
                }
            }
            for o in &z.objects {
                assert!(
                    !matches!(
                        o.kind,
                        ObjKind::Chest { .. }
                            | ObjKind::Npc(_)
                            | ObjKind::Node { .. }
                            | ObjKind::Waypoint
                            | ObjKind::Shrine
                            | ObjKind::Gate(_)
                            | ObjKind::Craft(_)
                    ),
                    "{}: {:?} stripped",
                    base.id,
                    o.kind
                );
            }
            assert!(
                z.objects
                    .iter()
                    .any(|o| matches!(o.kind, ObjKind::Gust { .. })),
                "squalls"
            );
            // Deterministic: every client builds the same room.
            assert_eq!(z, build_room(base, &r));
            r = r.next(None);
        }
    }

    #[test]
    fn fathom_rewards_are_paid_once_per_run_and_depth() {
        let mut s = SoundingSave::default();
        let r = RoomId::first(10, 1);
        assert!(s.cleared(&r));
        assert!(!s.cleared(&r), "the same fathom of the same run pays once");
        let r2 = r.next(None);
        assert!(s.cleared(&r2));
        assert!(!s.cleared(&r), "going back up pays nothing");
        // A new run pays again from the top (it is a new dive), and records hold.
        let n = RoomId::first(10, 2);
        assert!(s.cleared(&n));
        assert_eq!((s.best, s.week_best(10)), (2, 2));
        // A new week starts a new weekly record.
        let w = RoomId::first(11, 1);
        assert!(s.cleared(&w));
        assert_eq!((s.best, s.week_best(11), s.week_best(10)), (2, 1, 0));
        // Old saves (no `sounding` field) load with empty records; a saved record survives.
        use crate::logic::character::Character;
        let mut c = Character::new("Old");
        c.sounding = s.clone();
        let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        assert_eq!(Character::from_json(&v.to_string()).unwrap().sounding, s);
        v["character"].as_object_mut().unwrap().remove("sounding");
        let old = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(old.sounding, SoundingSave::default());
        assert_eq!(old.name, "Old");
    }

    #[test]
    fn going_back_and_forth_between_runs_pays_nothing_again() {
        let at = |run, depth| RoomId {
            depth,
            ..RoomId::first(10, run)
        };
        let mut s = SoundingSave::default();
        assert!(s.cleared(&at(1, 7)) && s.cleared(&at(2, 9)));
        // Friends stand in cleared rooms of two runs; one's own new dives in between.
        for own in 100..300 {
            assert!(s.cleared(&at(own, 1)), "a new dive pays");
            assert!(!s.cleared(&at(1, 7)) && !s.cleared(&at(2, 9)));
        }
        assert!(s.cleared(&at(1, 8)), "deeper in a run one was in does");
        assert_eq!(s.runs.len(), RUNS_KEPT);
        // An older save: its last run is paid, and stays so.
        let mut old: SoundingSave =
            serde_json::from_str(r#"{"best":7,"week":10,"week_best":7,"paid":[10,1,7]}"#).unwrap();
        assert!(!old.cleared(&at(1, 7)));
        assert!(old.cleared(&at(2, 1)) && !old.cleared(&at(1, 7)));
    }

    #[test]
    fn room_ids_survive_every_world_zone_lookup_rules() {
        // A room id never collides with a real zone id, and real zones never parse as rooms.
        let w = world();
        for id in w.zones.keys() {
            assert!(RoomId::parse(id).is_none() && !is_room(id));
        }
        for z in ROOM_POOL.iter().chain([&LANDING_BASE]) {
            assert!(w.zones.contains_key(*z), "{z}");
        }
    }

    /// Where a ground foe placed at `cell` ends up: the floor (solid or one-way) under it.
    fn landing_floor(z: &ZoneDef, (x, mut y): (i32, i32)) -> (i32, i32) {
        while y + 1 < z.height && !z.standable(x, y + 1) {
            y += 1;
        }
        (x, y)
    }

    /// Soft-lock hunt over many weekly seeds: every fathom down to 20 (the first offer voted at
    /// each landing, so modifiers pile up) has foes, and every foe can be fought by a player
    /// with no movement unlocks: fliers come to you; every walker, turret, warden, burrower...
    /// lands on a floor reachable from where the room is entered (the line is there too).
    #[test]
    fn every_room_of_many_weeks_can_be_cleared() {
        use crate::logic::movement::MoveParams;
        let w = world();
        // A room's floors depend only on its base zone (gusts don't change them).
        let reach: std::collections::HashMap<&str, crate::logic::reach::Reach> =
            crate::logic::reach::par_map(ROOM_POOL, |b| {
                let z = build_room(&w.zones[*b], &RoomId::first(0, 1));
                (
                    *b,
                    crate::logic::reach::explore(&z, &[z.spawn], MoveParams::default()),
                )
            })
            .into_iter()
            .collect();
        let weeks = (0..60).chain(2_900..3_200);
        let mut rooms = 0;
        for week in weeks {
            let mut r = RoomId::first(week, 1);
            for _ in 0..20 {
                let base = r.base_zone();
                let z = build_room(&w.zones[base], &r);
                if r.is_landing() {
                    assert!(z.enemy_spawners().is_empty());
                } else {
                    rooms += 1;
                    let foes = z.enemy_spawns();
                    assert!(!foes.is_empty(), "{}: no foes", z.id);
                    let at = &reach[base];
                    for o in &z.objects {
                        let ObjKind::Enemy(s) = &o.kind else {
                            continue;
                        };
                        if s.summon {
                            continue;
                        }
                        assert!(
                            crate::logic::enemy_ai::kind_id(&s.kind).is_some(),
                            "roster kind {} exists",
                            s.kind
                        );
                        if AIR.contains(&s.kind.as_str()) {
                            continue;
                        }
                        let (x, y) = landing_floor(&z, o.cell);
                        let ok = at
                            .spots
                            .iter()
                            .any(|(sx, sy)| (sx - x).abs() <= 2 && (sy - y).abs() <= 1);
                        assert!(
                            ok,
                            "{} (from {base}): {} at {:?} lands at {:?}, out of reach of the entry",
                            z.id,
                            s.kind,
                            o.cell,
                            (x, y)
                        );
                    }
                }
                r = if r.is_landing() {
                    r.next(r.offers().first().copied())
                } else {
                    r.next(None)
                };
            }
        }
        assert!(rooms > 5_000);
    }
}
