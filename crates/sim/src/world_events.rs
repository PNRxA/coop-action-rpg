//! World events: timed, zone-level co-op events anyone in the world can drop into (pure rules;
//! the Godot glue is `nodes/game/world_event.rs`, the design is in docs/COOP.md).
//!
//! - **Schedule**: every [`PERIOD`] seconds of the *server's* clock (`Welcome::server_time`;
//!   the local clock solo) one event runs. Its kind, zone and start offset are a pure function
//!   of the slot number, so every client on every world of a server agrees without messages,
//!   and the announcement ("in a minute", "now") is local.
//! - **Running it**: only while players are in the event's zone; that zone's simulation
//!   runs it (waves, the elite, progress) and shares its state (`GameEvent::WorldEventState`,
//!   protocol v13). The games show it; a zone taken up again continues from it.
//! - **Progress only goes up** and nothing a player does can fail an event for others: it ends
//!   when its goal is reached (success) or its time runs out (a smaller reward by progress).
//! - **Contribution** is tracked by each player for themselves (kills they hit, items
//!   gathered, revives, time present) and rewards are computed locally from it, against a
//!   fair share scaled to the time they were there, so late joiners and helpers are paid
//!   fairly and nobody can be shut out.

use coop_protocol::EntityId;

use super::enemy_ai::{Archetype, enemy_def, kind_id};
use super::math::V2;
use super::zone::ZoneDef;

/// Seconds between event starts (one event per slot).
pub const PERIOD: u64 = 900;
/// Announced this long before it starts.
pub const LEAD: u64 = 60;
/// Latest start within a slot (start = slot start + 0..=MAX_OFFSET).
pub const MAX_OFFSET: u64 = 240;
/// Scaling stops growing past this many participants (the event still takes any number).
pub const SCALE_CAP: u32 = 8;
/// Event enemies are dormant extra copies of the zone's own creatures, with these ids.
pub const POOL_BASE: u32 = 900;
pub const POOL_SIZE: u32 = 12;
/// Whoever runs an event repeats its state this often.
pub const STATE_EVERY: f32 = 2.0;
/// Seconds between two creatures it sends in.
pub const SPAWN_EVERY: f32 = 1.2;
/// Flyers appear and hover this far above the event's floor.
const FLYER_LIFT: f32 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// Lantern Vigil: waves of the zone's creatures converge on its beacon; defeat enough.
    Vigil,
    /// Elite Hunt: a hulking elite with an escort stalks the zone; bring it down.
    Hunt,
    /// Glowfall (gathering rush): every resource node in the zone is replenished and rich;
    /// gather enough between you.
    Rush,
}

impl EventKind {
    pub const ALL: [EventKind; 3] = [EventKind::Vigil, EventKind::Hunt, EventKind::Rush];

    pub fn num(self) -> u8 {
        match self {
            EventKind::Vigil => 1,
            EventKind::Hunt => 2,
            EventKind::Rush => 3,
        }
    }

    pub fn from_num(n: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.num() == n)
    }

    pub fn id(self) -> &'static str {
        match self {
            EventKind::Vigil => "vigil",
            EventKind::Hunt => "hunt",
            EventKind::Rush => "rush",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            EventKind::Vigil => "Lantern Vigil",
            EventKind::Hunt => "Elite Hunt",
            EventKind::Rush => "Glowfall",
        }
    }

    /// One-line goal for the tracker.
    pub fn goal_text(self) -> &'static str {
        match self {
            EventKind::Vigil => "Defend the beacon",
            EventKind::Hunt => "Bring down the quarry",
            EventKind::Rush => "Gather glowing nodes",
        }
    }

    /// How long it runs (seconds).
    pub fn duration(self) -> u64 {
        match self {
            EventKind::Vigil => 180,
            EventKind::Hunt => 240,
            EventKind::Rush => 150,
        }
    }

    /// Zones it can happen in (combat zones with ground spawners; no hub, no boss arena).
    pub fn zones(self) -> &'static [&'static str] {
        match self {
            EventKind::Vigil | EventKind::Hunt => &[
                "rootwound",
                "mossgate_walk",
                "echo_pools",
                "glimmer_hall",
                "slag_galleries",
                "crucible_hall",
                "cinder_gate",
                "banner_bridges",
                "breathing_hall",
                "wreckers_row",
                "bell_deeps",
            ],
            EventKind::Rush => &[
                "rootwound",
                "mossgate_walk",
                "ivy_cistern",
                "echo_pools",
                "geode_hollow",
                "glimmer_hall",
                "slag_galleries",
                "crucible_hall",
                "windbreak_gallery",
                "banner_bridges",
                "weeping_steps",
                "tidelocks",
                "wreckers_row",
                "bell_deeps",
            ],
        }
    }

    /// Goal for `participants` players: kills (vigil), 1 elite (hunt), items (rush).
    pub fn goal(self, participants: u32) -> u32 {
        let extra = participants.clamp(1, SCALE_CAP) - 1;
        match self {
            EventKind::Vigil => 10 + 5 * extra,
            EventKind::Hunt => 1,
            EventKind::Rush => 8 + 4 * extra,
        }
    }

    /// Event enemies alive at once (vigil waves, hunt escort).
    pub fn concurrent(self, participants: u32) -> u32 {
        let n = participants.clamp(1, SCALE_CAP);
        match self {
            EventKind::Vigil => (2 + n).min(POOL_SIZE),
            EventKind::Hunt => (1 + n / 2).min(4),
            EventKind::Rush => 0,
        }
    }

    /// The hunt elite's HP multiplier (on top of the usual player-count scaling).
    pub fn elite_hp_mul(self) -> f32 {
        match self {
            EventKind::Hunt => 3.0,
            _ => 1.0,
        }
    }
}

/// Scheduling knobs (tests and the `--world-event=` hook shorten them / force kind and zone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleCfg {
    pub period: u64,
    pub lead: u64,
    pub max_offset: u64,
    pub forced_kind: Option<EventKind>,
    pub forced_zone: Option<String>,
    /// Tests: every event lasts this long instead of its kind's duration.
    pub duration: Option<u64>,
    /// Developer tools: just one event, starting at this unix second (its slot number too).
    pub once: Option<u64>,
}

/// [`ScheduleCfg::period`] of events started by the developer tools: their save records never
/// mix with the real schedule's.
pub const DEV_PERIOD: u64 = 1;

/// Who hears of an event, and who is spared one: (told, spared). `own`: a schedule set by a test or
/// the developer tools, always told. `learning`: in the tutorial. `known`: they can get to its
/// zone. `here`: they are in it. `solo`: nobody else runs or sees the zone, so sparing them one
/// changes nothing anyone else has to agree on.
pub fn news(own: bool, learning: bool, known: bool, here: bool, solo: bool) -> (bool, bool) {
    let spared = !own && learning && solo;
    (own || !spared && (here || !learning && known), spared)
}

impl Default for ScheduleCfg {
    fn default() -> Self {
        Self::USUAL
    }
}

impl ScheduleCfg {
    /// The game's own.
    pub const USUAL: Self = Self {
        period: PERIOD,
        lead: LEAD,
        max_offset: MAX_OFFSET,
        forced_kind: None,
        forced_zone: None,
        duration: None,
        once: None,
    };

    /// The test hook `--world-event=<kind>[@zone][:period[:duration]]`: that kind (and
    /// zone) every `period` seconds (default 300), starting right at the slot start,
    /// announced 10 s before, lasting `duration` seconds (default: the kind's). Every client
    /// of a test must pass the same value.
    pub fn from_flag(v: &str) -> Option<Self> {
        let mut parts = v.split(':');
        let rest = parts.next()?;
        let period: u64 = match parts.next() {
            Some(p) => p.parse().ok()?,
            None => 300,
        };
        let duration: Option<u64> = match parts.next() {
            Some(d) => Some(d.parse().ok()?),
            None => None,
        };
        let (kind, zone) = match rest.split_once('@') {
            Some((k, z)) => (k, Some(z.to_owned())),
            None => (rest, None),
        };
        let kind = EventKind::from_id(kind)?;
        if period < duration.unwrap_or(kind.duration()) + 10 || duration == Some(0) {
            return None;
        }
        Some(Self {
            period,
            lead: 10,
            max_offset: 0,
            forced_kind: Some(kind),
            forced_zone: zone,
            duration,
            once: None,
        })
    }

    /// One event of `kind` in `zone`, starting at unix second `start` (developer tools).
    pub fn dev(kind: EventKind, zone: &str, start: u64) -> Self {
        Self {
            period: DEV_PERIOD,
            lead: 0,
            max_offset: 0,
            forced_kind: Some(kind),
            forced_zone: Some(zone.to_owned()),
            duration: None,
            once: Some(start),
        }
    }

    /// Whether `e` is still the event that matters at `now` ([`current_or_next`] would say the same).
    pub fn holds(&self, e: &Scheduled, now: u64) -> bool {
        let slot = now / self.period.max(1);
        e.slot == slot && now < e.end || e.slot == slot + 1 || self.once == Some(e.slot)
    }

    /// How long events of `kind` run under this schedule.
    pub fn duration(&self, kind: EventKind) -> u64 {
        self.duration.unwrap_or(kind.duration())
    }
}

/// One scheduled event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scheduled {
    /// Slot number (unique id of this event on the server).
    pub slot: u64,
    pub kind: EventKind,
    pub zone: String,
    /// Unix seconds (server clock).
    pub start: u64,
    pub end: u64,
}

/// Where an event is relative to a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    /// Not yet announced.
    Later,
    /// Announced: starts in this many seconds.
    Soon(u64),
    /// Running: this many seconds left.
    Running(u64),
    Over,
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

impl Scheduled {
    pub fn when(&self, now: u64, cfg: &ScheduleCfg) -> When {
        if now >= self.end {
            When::Over
        } else if now >= self.start {
            When::Running(self.end - now)
        } else if now + cfg.lead >= self.start {
            When::Soon(self.start - now)
        } else {
            When::Later
        }
    }

    /// Seconds into the event at `now` (0 before it starts).
    pub fn elapsed(&self, now: u64) -> u64 {
        now.saturating_sub(self.start).min(self.end - self.start)
    }
}

/// The event of slot `slot`.
pub fn event_of_slot(slot: u64, cfg: &ScheduleCfg) -> Scheduled {
    let h = mix(slot ^ 0x5eed_1a47_e125);
    let kind = cfg
        .forced_kind
        .unwrap_or(EventKind::ALL[(h % EventKind::ALL.len() as u64) as usize]);
    let zones = kind.zones();
    let zone = cfg
        .forced_zone
        .clone()
        .unwrap_or_else(|| zones[((h >> 16) % zones.len() as u64) as usize].to_owned());
    let offset = if cfg.max_offset == 0 {
        0
    } else {
        (h >> 40) % (cfg.max_offset + 1)
    };
    let start = slot * cfg.period + offset;
    Scheduled {
        slot,
        kind,
        zone,
        start,
        end: start + cfg.duration(kind),
    }
}

/// The event that matters at `now`: the running one, or else the next one.
pub fn current_or_next(now: u64, cfg: &ScheduleCfg) -> Scheduled {
    if let Some(start) = cfg.once {
        return event_of_slot(start, cfg);
    }
    let slot = now / cfg.period.max(1);
    let e = event_of_slot(slot, cfg);
    if now < e.end {
        e
    } else {
        event_of_slot(slot + 1, cfg)
    }
}

/// Shared state of a running event (what `GameEvent::WorldEventState` carries).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub progress: u32,
    pub goal: u32,
    /// Most players seen in the zone during the event (scaling and rewards).
    pub participants: u32,
    pub done: bool,
}

impl Progress {
    pub fn new(kind: EventKind, participants: u32) -> Self {
        Self {
            progress: 0,
            goal: kind.goal(participants),
            participants: participants.max(1),
            done: false,
        }
    }

    /// More players turned up: the goal grows with them (never shrinks: leaving can't make
    /// it harder for those who stay, nor easier mid-way).
    pub fn grow(&mut self, kind: EventKind, players_now: u32) {
        if players_now > self.participants {
            self.participants = players_now;
            self.goal = self.goal.max(kind.goal(players_now));
        }
    }

    /// Adds progress (monotonic); returns true when this reached the goal.
    pub fn add(&mut self, n: u32) -> bool {
        if self.done {
            return false;
        }
        self.progress = (self.progress + n).min(self.goal);
        if self.progress >= self.goal {
            self.done = true;
            return true;
        }
        false
    }

    pub fn fraction(&self) -> f32 {
        if self.goal == 0 {
            0.0
        } else {
            (self.progress as f32 / self.goal as f32).clamp(0.0, 1.0)
        }
    }
}

/// Points per thing a player does for an event.
pub const PTS_KILL: f32 = 10.0;
pub const PTS_GATHER: f32 = 6.0;
pub const PTS_REVIVE: f32 = 12.0;
/// Being there (per second), so a helper who mostly heals / shields still earns.
pub const PTS_PER_SEC: f32 = 0.1;
/// Presence needed to be rewarded at all with no points.
pub const MIN_PRESENT: f32 = 15.0;

/// One player's own contribution to one event.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Contribution {
    pub points: f32,
    /// Seconds spent in the event's zone while it ran.
    pub present: f32,
    pub kills: u32,
    pub gathered: u32,
    pub revives: u32,
}

impl Contribution {
    pub fn kill(&mut self) {
        self.kills += 1;
        self.points += PTS_KILL;
    }
    pub fn gather(&mut self, n: u32) {
        self.gathered += n;
        self.points += PTS_GATHER * n as f32;
    }
    pub fn revive(&mut self) {
        self.revives += 1;
        self.points += PTS_REVIVE;
    }
    pub fn tick(&mut self, dt: f32) {
        self.present += dt;
        self.points += PTS_PER_SEC * dt;
    }
}

/// What a player gets at the end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reward {
    pub coins: u32,
    /// Skill XP (to the Combat skills / the gathering skill used, plus Kinship with allies).
    pub xp: u32,
    /// Extra loot rolls (an event cache).
    pub loot_rolls: u32,
    /// 0.35..1.3: how the player's contribution compared to a fair share.
    pub share: f32,
}

/// A fair share of points for someone present `present` of a `duration`-second event with
/// `participants` players: the goal's worth split evenly, scaled by time present. (Kills
/// are credited to everyone who hit the enemy, so the party total exceeds the goal's worth:
/// the 0.6 keeps an ordinary share around 1.)
pub fn fair_share(kind: EventKind, p: &Progress, present: f32, duration: f32) -> f32 {
    let per_unit = match kind {
        EventKind::Vigil => PTS_KILL,
        EventKind::Hunt => PTS_KILL * 6.0,
        EventKind::Rush => PTS_GATHER,
    };
    let n = p.participants.max(1) as f32;
    let time = (present / duration.max(1.0)).clamp(0.05, 1.0);
    (p.goal.max(1) as f32 * per_unit * 0.6 / n + PTS_PER_SEC * duration) * time
}

/// The reward of one player (`zone_level` scales coins and XP like kills do). `None` if they
/// took no part (no points and under [`MIN_PRESENT`] seconds there).
pub fn reward(
    kind: EventKind,
    p: &Progress,
    mine: &Contribution,
    zone_level: u16,
    duration: f32,
) -> Option<Reward> {
    let earned = mine.points - PTS_PER_SEC * mine.present;
    if earned <= 0.0 && mine.present < MIN_PRESENT {
        return None;
    }
    let fair = fair_share(kind, p, mine.present, duration).max(1.0);
    let share = (0.35 + 0.65 * mine.points / fair).clamp(0.35, 1.3);
    let tier = if p.done {
        1.0
    } else {
        0.25 + 0.5 * p.fraction()
    };
    // Bigger events are harder (scaled goal and enemies) and pay a little more.
    let size = 1.0 + 0.12 * (p.participants.clamp(1, SCALE_CAP) - 1) as f32;
    let lvl = f32::from(zone_level.max(1));
    let base_coins = 40.0 + 9.0 * lvl;
    let base_xp = 60.0 + 14.0 * lvl;
    Some(Reward {
        coins: (base_coins * tier * share * size).round() as u32,
        xp: (base_xp * tier * share * size).round() as u32,
        loot_rolls: if p.done {
            1 + u32::from(share >= 0.9)
        } else {
            0
        },
        share,
    })
}

// ---------------------------------------------------------------------------------------------
// Where an event happens in its zone (v14)
// ---------------------------------------------------------------------------------------------

/// The event's ground in a combat zone: a beacon on a long, open floor near a landmark
/// players already know (shrine, waypoint, spawn), where event creatures appear (at the ends
/// of the floor, so they walk in) and converge. The hunt's quarry roams between `roam`.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    /// Feet position of the beacon.
    pub beacon: V2,
    /// Where creatures appear (feet; flyers spawn a little above).
    pub spawns: Vec<V2>,
    /// The quarry's patrol points (feet), visited in turn.
    pub roam: Vec<V2>,
    /// The open floor (pixels): x range and floor height.
    pub floor: (f32, f32, f32),
}

/// Seconds the hunt's quarry heads for each roam point (deterministic on the server clock,
/// so a zone made again sends it the same way).
pub const ROAM_SECS: u64 = 18;

/// The roam point the quarry heads for at server time `now`.
pub fn roam_target(site: &Site, now: u64) -> V2 {
    if site.roam.is_empty() {
        return site.beacon;
    }
    site.roam[((now / ROAM_SECS) % site.roam.len() as u64) as usize]
}

/// Computes the event ground of zone `z` (pure, the same on every client). `None` if the
/// zone has no open floor of at least 8 tiles near a landmark.
pub fn site(z: &ZoneDef) -> Option<Site> {
    use super::zone::{Cell, ObjKind, TILE};
    // Cells the event ground must not run through: gates (several tiles tall), breakables and
    // anything else that blocks or hurts (crates stopped creatures behind them), hazards.
    let gates: std::collections::BTreeSet<(i32, i32)> = z
        .objects
        .iter()
        .filter(|o| {
            matches!(
                o.kind,
                ObjKind::Gate(_)
                    | ObjKind::Pot
                    | ObjKind::Crate
                    | ObjKind::Chest { .. }
                    | ObjKind::Spikes { .. }
                    | ObjKind::Vent { .. }
                    | ObjKind::Station(_)
                    | ObjKind::Merchant
            )
        })
        .flat_map(|o| {
            let tall = if matches!(o.kind, ObjKind::Gate(_)) {
                4
            } else {
                1
            };
            (0..tall).map(move |dy| (o.cell.0, o.cell.1 - dy))
        })
        // Updrafts (two tiles wide) would toss the event's fighters into the air.
        .chain(
            z.objects
                .iter()
                .filter(|o| matches!(o.kind, ObjKind::Updraft { .. }))
                .flat_map(|o| (0..2).map(move |dx| (o.cell.0 + dx, o.cell.1))),
        )
        // Basins deep enough to float in (at high water) would carry the fighters off.
        .chain(super::tide::tides(z).into_iter().flat_map(|t| {
            let top = t.floor_y - t.high + super::tide::SWIM_DEPTH;
            let cell = |v: f32| (v / TILE).floor() as i32;
            let xs = cell(t.x)..cell(t.x + t.w - 1.0) + 1;
            (cell(top)..cell(t.floor_y - 1.0) + 1)
                .flat_map(move |y| xs.clone().map(move |x| (x, y)))
        }))
        .collect();
    // Solid for walking (secret walls are air).
    let floor = |x: i32, y: i32| z.cell(x, y) != Cell::Air && !z.hidden(x, y);
    let open = |x: i32, y: i32| {
        (z.cell(x, y) == Cell::Air || z.hidden(x, y))
            && !gates.contains(&(x, y))
            && z.exit_at(x, y).is_none()
    };
    // A spot where a body stands: floor at row `fy`, two open rows above.
    let stand = |x: i32, fy: i32| floor(x, fy) && open(x, fy - 1) && open(x, fy - 2);
    let settle = |p: V2| -> Option<(i32, i32)> {
        let cx = (p.x / TILE).floor() as i32;
        let mut y = ((p.y - 1.0) / TILE).floor() as i32;
        while y < z.height {
            if floor(cx, y) {
                return stand(cx, y).then_some((cx, y));
            }
            y += 1;
        }
        None
    };
    let mut landmarks: Vec<V2> = Vec::new();
    if let Some(o) = z.shrine() {
        landmarks.push(o.feet());
    }
    if let Some(o) = z.waypoint() {
        landmarks.push(o.feet());
    }
    landmarks.push(z.spawn);
    landmarks.extend(z.exits.iter().map(|e| e.arrival));
    // Then the zone's own creatures' homes (open ground they already walk).
    landmarks.extend(
        z.enemy_spawners()
            .into_iter()
            .filter(|(sp, _)| !sp.summon)
            .map(|(_, home)| home),
    );
    const REACH: i32 = 16;
    let mut best: Option<(i32, i32, i32)> = None;
    for p in landmarks {
        let Some((cx, fy)) = settle(p) else { continue };
        // Not right at an exit (arrivals stand there; creatures would block the way in).
        let ok = |x: i32| stand(x, fy) && x >= 2 && x < z.width - 2;
        if !ok(cx) {
            continue;
        }
        let mut l = cx;
        while l > cx - REACH && ok(l - 1) {
            l -= 1;
        }
        let mut r = cx;
        while r < cx + REACH && ok(r + 1) {
            r += 1;
        }
        let len = r - l + 1;
        if best.is_none_or(|(bl, br, _)| len > br - bl + 1) {
            best = Some((l, r, fy));
        }
        // The first landmark with a good floor wins (shrine before waypoint before spawn).
        if len >= 14 {
            break;
        }
    }
    let (l, r, fy) = best?;
    if r - l + 1 < 8 {
        return None;
    }
    let y = fy as f32 * TILE;
    let x0 = l as f32 * TILE;
    let x1 = (r + 1) as f32 * TILE;
    let mid = ((x0 + x1) / 2.0 / TILE).floor() * TILE + TILE / 2.0;
    let beacon = V2::new(mid, y);
    let edge = TILE * 1.5;
    let spawns = vec![
        V2::new(x0 + edge, y),
        V2::new(x1 - edge, y),
        V2::new(x0 + edge + TILE * 2.0, y),
        V2::new(x1 - edge - TILE * 2.0, y),
    ];
    let roam = vec![V2::new(x0 + edge, y), beacon, V2::new(x1 - edge, y), beacon];
    Some(Site {
        beacon,
        spawns,
        roam,
        floor: (x0, x1, y),
    })
}

// ---------------------------------------------------------------------------------------------
// The creatures of an event
// ---------------------------------------------------------------------------------------------

/// One of an event's own creatures?
pub fn is_pool(id: EntityId) -> bool {
    (POOL_BASE..POOL_BASE + POOL_SIZE).contains(&id.0)
}

/// Where a creature of archetype `a` goes that is sent to `at` on the event's floor.
pub fn over_floor(a: Archetype, at: V2) -> V2 {
    let flies = matches!(
        a,
        Archetype::Flyer
            | Archetype::Swarm
            | Archetype::Pulser
            | Archetype::Jetter
            | Archetype::Sniper
    );
    if flies {
        at - V2::new(0.0, FLYER_LIFT)
    } else {
        at
    }
}

/// The creatures that sleep in zone `z` until an event wakes them: (kind, home), the first with id
/// [`POOL_BASE`]. The first is the hunt's quarry: one that walks, if any does. Empty where no event
/// has creatures.
pub fn pool(z: &ZoneDef) -> Vec<(u16, V2)> {
    let hosts = |k: EventKind| k.zones().contains(&z.id.as_str());
    if !hosts(EventKind::Vigil) && !hosts(EventKind::Hunt) {
        return Vec::new();
    }
    // The zone's own ground and air creatures (not ceiling hangers, burrowers or minions).
    let mut homes: Vec<(u16, V2)> = z
        .enemy_spawners()
        .into_iter()
        .filter(|(sp, _)| !sp.summon)
        .filter_map(|(sp, home)| {
            let id = kind_id(&sp.kind)?;
            let def = enemy_def(id);
            (!def.is_boss()
                && !def.is_mini()
                && !matches!(
                    def.archetype,
                    Archetype::Dropper
                        | Archetype::Burrower
                        | Archetype::Summoner
                        // (A lantern doesn't walk to the beacon; a choir alone is no foe.)
                        | Archetype::Ambusher
                        | Archetype::Shroud
                        | Archetype::Mender
                        // (A splicer alone neither.)
                        | Archetype::Splicer
                ))
            .then_some((id, home))
        })
        .collect();
    let walks = |(id, _): &(u16, V2)| {
        matches!(
            enemy_def(*id).archetype,
            Archetype::Crawler
                | Archetype::Brute
                | Archetype::Guard
                | Archetype::Lobber
                | Archetype::Roller
                | Archetype::Duelist
                | Archetype::Leaper
                | Archetype::Blinker
                | Archetype::Bearer
                | Archetype::Crusher
                | Archetype::Drifter
                | Archetype::Douser
                | Archetype::Rebounder
                | Archetype::Bristler
                | Archetype::Chimer
        )
    };
    if homes.is_empty() {
        return homes;
    }
    if let Some(i) = homes.iter().position(walks) {
        homes.swap(0, i);
    }
    let n = homes.len();
    (0..POOL_SIZE as usize)
        .map(|i| {
            let (kind, home) = homes[i % n];
            let aside = ((i / n) as f32 - 1.0) * 14.0;
            (kind, home + V2::new(aside, 0.0))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Persistence (character save, v14): an event pays once per character, and a reconnect or a
// trip out of the zone keeps what you did so far.
// ---------------------------------------------------------------------------------------------

/// Events remembered as paid (oldest dropped first).
pub const PAID_KEEP: usize = 32;

/// One event, identified by its schedule (`period`, so test schedules never collide with the
/// real one) and slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EventKey {
    pub period: u64,
    pub slot: u64,
}

/// World-event part of `Character::coop`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EventSave {
    /// Events this character has been paid for.
    pub paid: Vec<EventKey>,
    /// Contribution to the event it last took part in (restored on re-entry / reconnect).
    pub current: Option<(EventKey, Contribution)>,
}

impl EventSave {
    pub fn is_paid(&self, k: EventKey) -> bool {
        self.paid.contains(&k)
    }

    /// Paid for the event of `cfg` that matters `now`.
    pub fn is_paid_now(&self, now: u64, cfg: &ScheduleCfg) -> bool {
        let key = |slot| EventKey {
            period: cfg.period,
            slot,
        };
        !self.paid.is_empty() && self.is_paid(key(current_or_next(now, cfg).slot))
    }

    /// Marks `k` paid (once); returns false if it already was.
    pub fn mark_paid(&mut self, k: EventKey) -> bool {
        if self.is_paid(k) {
            return false;
        }
        self.paid.push(k);
        if self.paid.len() > PAID_KEEP {
            let extra = self.paid.len() - PAID_KEEP;
            self.paid.drain(..extra);
        }
        if self.current.is_some_and(|(c, _)| c == k) {
            self.current = None;
        }
        true
    }

    /// What we did so far in `k` (zero for another event).
    pub fn contribution(&self, k: EventKey) -> Contribution {
        match self.current {
            Some((c, m)) if c == k => m,
            _ => Contribution::default(),
        }
    }

    /// A developer event never takes the place of a real one: there is only this one, and the
    /// session may end before the real one goes on.
    pub fn remember(&mut self, k: EventKey, m: Contribution) {
        let real = |k: &EventKey| k.period != DEV_PERIOD;
        if !real(&k) && self.current.is_some_and(|(c, _)| real(&c)) {
            return;
        }
        self.current = Some((k, m));
    }

    /// Drops the records of schedule `period`, except of slot `keep` (developer tools: their
    /// events must not push real ones out of the list).
    pub fn forget(&mut self, period: u64, keep: Option<u64>) {
        let stale = |k: &EventKey| k.period == period && Some(k.slot) != keep;
        self.paid.retain(|k| !stale(k));
        if self.current.is_some_and(|(k, _)| stale(&k)) {
            self.current = None;
        }
    }
}

/// What a client does about the schedule's event on a tick (`Game::wev_tick`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Running here and not paid yet: take part (or keep going).
    TakePart,
    /// Running here, but this character was already paid for it (a restart or a reconnect
    /// after the finish): stay out of it, and say so the first time.
    AlreadyPaid,
    /// Not running, or not in this zone.
    Outside,
}

/// `running`: the event's window is open; `here`: it is in our zone (and the zone can host it);
/// `paid`: this character's save has it paid.
pub fn part(running: bool, here: bool, paid: bool) -> Part {
    match (running && here, paid) {
        (true, false) => Part::TakePart,
        (true, true) => Part::AlreadyPaid,
        (false, _) => Part::Outside,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_is_for_those_who_can_come() {
        // (own, learning, known, here, solo)
        assert_eq!(news(false, true, true, true, true), (false, true));
        assert_eq!(news(false, true, true, false, false), (false, false));
        // Online the zone's event runs for everyone in it, newcomers too.
        assert_eq!(news(false, true, false, true, false), (true, false));
        assert_eq!(news(false, false, false, false, true), (false, false));
        assert_eq!(news(false, false, true, false, true), (true, false));
        assert_eq!(news(true, true, false, false, true), (true, false));
    }

    #[test]
    fn a_restart_into_an_event_it_was_paid_for_stays_out_at_once() {
        let cfg = ScheduleCfg::from_flag("vigil@mossgate_walk:130:120").expect("flag");
        let ev = event_of_slot(1000, &cfg);
        let now = ev.start + 60;
        let running = matches!(ev.when(now, &cfg), When::Running(_));
        assert!(running);
        let k = EventKey {
            period: cfg.period,
            slot: ev.slot,
        };
        // Paid at the finish, then the game restarts inside the same event's window: the
        // save alone decides, on the first tick in the zone (nothing waits for a log cadence
        // or the bot to stay in the zone).
        let mut save = EventSave::default();
        save.remember(k, Contribution::default());
        assert_eq!(part(running, true, save.is_paid(k)), Part::TakePart);
        assert!(save.mark_paid(k));
        let restored: EventSave =
            serde_json::from_str(&serde_json::to_string(&save).expect("ser")).expect("de");
        assert_eq!(part(running, true, restored.is_paid(k)), Part::AlreadyPaid);
        assert_eq!(restored.contribution(k), Contribution::default());
        // Until its time is up, and no longer.
        assert!(!EventSave::default().is_paid_now(now, &cfg));
        assert!(restored.is_paid_now(now, &cfg));
        assert!(!restored.is_paid_now(now + cfg.period, &cfg));
        // Elsewhere, or after the window: nothing.
        assert_eq!(part(running, false, true), Part::Outside);
        assert_eq!(part(false, true, true), Part::Outside);
    }

    #[test]
    fn an_events_creatures_are_the_zones_own_and_the_quarry_walks() {
        let c = crate::content::Content::built_in();
        for k in [EventKind::Vigil, EventKind::Hunt] {
            for id in k.zones() {
                let z = c.zone(id).expect(id);
                let p = pool(&z);
                assert_eq!(p.len(), POOL_SIZE as usize, "{id}");
                let own: Vec<u16> = (z.enemy_spawners().iter())
                    .filter_map(|(s, _)| kind_id(&s.kind))
                    .collect();
                assert!(p.iter().all(|(k, _)| own.contains(k)), "{id}");
                let quarry = enemy_def(p[0].0).archetype;
                assert_eq!(over_floor(quarry, V2::ZERO), V2::ZERO, "{id}: it flies");
                assert!(site(&z).is_some_and(|s| !s.spawns.is_empty()), "{id}");
            }
        }
        assert!(pool(&c.zone("hub").unwrap()).is_empty());
        assert!(is_pool(EntityId(POOL_BASE)) && is_pool(EntityId(POOL_BASE + POOL_SIZE - 1)));
        assert!(!is_pool(EntityId(POOL_BASE - 1)) && !is_pool(EntityId(POOL_BASE + POOL_SIZE)));
    }

    #[test]
    fn a_remembered_event_holds_as_long_as_it_matters() {
        let short = ScheduleCfg::from_flag("hunt@glimmer_hall:60:45").unwrap();
        let once = ScheduleCfg::dev(EventKind::Hunt, "rootwound", 5000);
        for cfg in [ScheduleCfg::default(), short, once] {
            let mut e = current_or_next(4000, &cfg);
            for now in 4000..8000 {
                if !cfg.holds(&e, now) {
                    e = current_or_next(now, &cfg);
                }
                assert_eq!(e, current_or_next(now, &cfg), "{now}");
            }
        }
    }

    #[test]
    fn schedule_is_a_pure_function_of_time() {
        let cfg = ScheduleCfg::default();
        // Any two clients asking at any time within a slot agree.
        for t in [1_700_000_000u64, 1_700_000_123, 1_700_000_899] {
            let a = current_or_next(t, &cfg);
            let b = current_or_next(t, &cfg);
            assert_eq!(a, b);
            assert!(a.end > a.start);
            assert!(t < a.end, "current_or_next never returns a past event");
        }
        // Same slot -> same event, whichever moment of the slot it is computed at.
        let slot = 1_888_888;
        let e = event_of_slot(slot, &cfg);
        assert!(e.start >= slot * PERIOD && e.start <= slot * PERIOD + MAX_OFFSET);
        assert!(
            e.end <= (slot + 1) * PERIOD,
            "an event ends inside its slot"
        );
        assert!(e.kind.zones().contains(&e.zone.as_str()));
    }

    #[test]
    fn every_kind_and_many_zones_come_up() {
        let cfg = ScheduleCfg::default();
        let mut kinds = std::collections::HashSet::new();
        let mut zones = std::collections::HashSet::new();
        for slot in 0..200 {
            let e = event_of_slot(slot, &cfg);
            kinds.insert(e.kind);
            zones.insert(e.zone);
        }
        assert_eq!(kinds.len(), 3);
        assert!(zones.len() >= 6);
    }

    #[test]
    fn when_runs_through_the_phases() {
        let cfg = ScheduleCfg::default();
        let e = event_of_slot(10, &cfg);
        assert_eq!(e.when(e.start - LEAD - 1, &cfg), When::Later);
        assert_eq!(e.when(e.start - 5, &cfg), When::Soon(5));
        assert_eq!(e.when(e.start, &cfg), When::Running(e.kind.duration()));
        assert_eq!(e.when(e.end, &cfg), When::Over);
        assert_eq!(e.elapsed(e.end + 100), e.kind.duration());
    }

    #[test]
    fn forced_schedule_from_the_test_flag() {
        let cfg = ScheduleCfg::from_flag("vigil@rootwound").unwrap();
        assert_eq!(cfg.period, 300);
        let e = current_or_next(1000 * 300 + 5, &cfg);
        assert_eq!(e.kind, EventKind::Vigil);
        assert_eq!(e.zone, "rootwound");
        assert_eq!(e.start, 1000 * 300);
        assert!(ScheduleCfg::from_flag("rush:600").is_some());
        let short = ScheduleCfg::from_flag("hunt@glimmer_hall:60:45").unwrap();
        let e = current_or_next(7 * 60 + 50, &short);
        assert_eq!(
            (e.start, e.end, e.zone.as_str()),
            (8 * 60, 8 * 60 + 45, "glimmer_hall")
        );
        assert!(
            ScheduleCfg::from_flag("hunt:60").is_none(),
            "period shorter than the event"
        );
        assert!(ScheduleCfg::from_flag("party").is_none());
    }

    #[test]
    fn a_dev_event_runs_once_and_leaves_no_records() {
        let cfg = ScheduleCfg::dev(EventKind::Hunt, "rootwound", 1_800_000_000);
        for now in [1_800_000_000, 1_800_000_100, 1_800_009_999] {
            let e = current_or_next(now, &cfg);
            assert_eq!((e.slot, e.start), (1_800_000_000, 1_800_000_000));
            assert_eq!((e.kind, e.zone.as_str()), (EventKind::Hunt, "rootwound"));
        }
        let e = current_or_next(0, &cfg);
        assert_eq!(e.when(e.start + 1, &cfg), When::Running(239));
        assert_eq!(e.when(e.end, &cfg), When::Over);
        let key = |period, slot| EventKey { period, slot };
        let mut save = EventSave::default();
        assert!(save.mark_paid(key(PERIOD, 7)));
        assert!(save.mark_paid(key(DEV_PERIOD, 1)));
        assert!(save.mark_paid(key(DEV_PERIOD, 2)));
        assert!(!save.mark_paid(key(DEV_PERIOD, 2)));
        save.remember(key(DEV_PERIOD, 1), Contribution::default());
        save.forget(DEV_PERIOD, Some(2));
        assert_eq!(save.paid, [key(PERIOD, 7), key(DEV_PERIOD, 2)]);
        assert!(save.current.is_none());
        // What we did in the scheduled event is still there after a dev event.
        let mut did = Contribution::default();
        did.kill();
        save.remember(key(PERIOD, 8), did);
        save.remember(key(DEV_PERIOD, 3), Contribution::default());
        assert_eq!(save.contribution(key(PERIOD, 8)), did);
        save.remember(key(PERIOD, 9), Contribution::default());
        assert_eq!(save.current.unwrap().0, key(PERIOD, 9));
    }

    #[test]
    fn goals_scale_with_players_and_stop_at_the_cap() {
        for k in EventKind::ALL {
            assert!(k.goal(1) <= k.goal(4));
            assert_eq!(k.goal(SCALE_CAP), k.goal(30));
            assert!(k.concurrent(30) <= POOL_SIZE);
        }
        assert_eq!(EventKind::Vigil.goal(1), 10);
        assert_eq!(EventKind::Vigil.goal(3), 20);
    }

    #[test]
    fn progress_is_monotonic_and_grows_but_never_shrinks() {
        let mut p = Progress::new(EventKind::Vigil, 1);
        assert!(!p.add(4));
        p.grow(EventKind::Vigil, 3);
        assert_eq!(p.goal, 20);
        p.grow(EventKind::Vigil, 1); // someone left: goal stays
        assert_eq!(p.goal, 20);
        assert!(p.add(100));
        assert!(p.done && p.progress == 20);
        assert!(!p.add(1), "finishing only happens once");
    }

    #[test]
    fn solo_players_can_finish_every_event() {
        // A solo vigil asks for 10 kills in 3 minutes, a rush for 8 items in 2.5.
        assert!(EventKind::Vigil.goal(1) as u64 * 12 <= EventKind::Vigil.duration());
        assert!(EventKind::Rush.goal(1) as u64 * 15 <= EventKind::Rush.duration());
        let mut p = Progress::new(EventKind::Vigil, 1);
        let mut me = Contribution::default();
        for _ in 0..10 {
            me.kill();
            p.add(1);
        }
        me.tick(150.0);
        let r = reward(EventKind::Vigil, &p, &me, 5, 180.0).unwrap();
        assert!(r.coins > 0 && r.loot_rolls >= 1);
        assert!(
            r.share >= 0.9,
            "a solo player doing everything gets a full share"
        );
    }

    #[test]
    fn late_joiners_and_helpers_are_paid_fairly() {
        let kind = EventKind::Vigil;
        let dur = kind.duration() as f32;
        let mut p = Progress::new(kind, 4);
        p.add(p.goal);
        // Everyone present the whole time, kills shared out.
        let mut full = Contribution::default();
        for _ in 0..8 {
            full.kill();
        }
        full.tick(dur);
        // A late joiner for the last quarter who pulled their weight for that time.
        let mut late = Contribution::default();
        for _ in 0..2 {
            late.kill();
        }
        late.tick(dur / 4.0);
        let rf = reward(kind, &p, &full, 10, dur).unwrap();
        let rl = reward(kind, &p, &late, 10, dur).unwrap();
        assert!((rf.share - rl.share).abs() < 0.15, "{rf:?} vs {rl:?}");
        // A healer who landed no kills but was there the whole time still gets a real share.
        let mut healer = Contribution::default();
        healer.tick(dur);
        healer.revive();
        let rh = reward(kind, &p, &healer, 10, dur).unwrap();
        assert!(rh.coins * 3 >= rf.coins, "{rh:?} vs {rf:?}");
        // Someone who walked through for 5 s gets nothing; more points never pay less.
        let mut passer = Contribution::default();
        passer.tick(5.0);
        assert!(reward(kind, &p, &passer, 10, dur).is_none());
        let mut more = full;
        more.kill();
        assert!(reward(kind, &p, &more, 10, dur).unwrap().coins >= rf.coins);
    }

    #[test]
    fn success_pays_more_than_running_out_of_time() {
        let kind = EventKind::Rush;
        let mut me = Contribution::default();
        me.gather(4);
        me.tick(100.0);
        let mut won = Progress::new(kind, 2);
        won.add(won.goal);
        let mut lost = Progress::new(kind, 2);
        lost.add(won.goal / 2);
        let a = reward(kind, &won, &me, 8, 150.0).unwrap();
        let b = reward(kind, &lost, &me, 8, 150.0).unwrap();
        assert!(a.coins > b.coins && a.loot_rolls > b.loot_rolls);
        assert!(
            b.coins > 0,
            "running out of time still pays for what was done"
        );
    }

    #[test]
    fn events_pay_once_per_character_and_keep_contribution() {
        let k = EventKey {
            period: 900,
            slot: 5,
        };
        let mut save = EventSave::default();
        let mut m = Contribution::default();
        m.kill();
        save.remember(k, m);
        // A reconnect (a new session) starts from the saved contribution.
        let back: EventSave = serde_json::from_str(&serde_json::to_string(&save).unwrap()).unwrap();
        assert_eq!(back.contribution(k).kills, 1);
        assert_eq!(
            back.contribution(EventKey {
                period: 60,
                slot: 5
            }),
            Contribution::default()
        );
        assert!(save.mark_paid(k));
        assert!(!save.mark_paid(k), "paid twice");
        assert!(save.current.is_none());
        for slot in 10..100 {
            save.mark_paid(EventKey { period: 900, slot });
        }
        assert_eq!(save.paid.len(), PAID_KEEP);
        // An empty object (older games) loads as nothing paid.
        let old: EventSave = serde_json::from_str("{}").unwrap();
        assert!(old.paid.is_empty() && old.current.is_none());
    }
}
