//! Zone (room) definitions, parsed from the plain-text `.zone` files in `godot/levels/`.
//!
//! A zone file is a small header of directives followed by one ASCII grid (one char per 16 px
//! tile). See `docs/LEVELS.md` for the full format. Short version:
//!
//! ```text
//! // comment
//! zone hub                     id (must match the file name)
//! name Lanternrest             display name
//! biome ruins                  tileset + backdrop: ruins | crystal | ... | eaves
//! map 0 0                      top-left of this zone in world tile coordinates (world map)
//! start                        (one zone only) where new players arrive
//! exit 1 mossgate_walk 2       exit cells '1' lead to exit '2' of zone mossgate_walk
//! legend a sign Welcome!       bind a grid char to an object (see ObjKind::parse)
//! grid
//! ##########
//! 1....P...#
//! ##########
//! end
//! ```
//!
//! Terrain chars: `#` solid, `=` one-way platform, `.` air. Digits `1`-`9` are exit cells (air)
//! and must touch the map edge. Every other char is an object placed in an air cell; built-in
//! chars are listed in [`default_legend`], and `legend` lines add or override them.

use std::collections::BTreeMap;

use super::autotile::{TileCatalog, cell_hash};
use super::math::V2;

pub const TILE: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Biome {
    Ruins,
    Crystal,
    /// Cinderworks: an abandoned ember-lit foundry (act 3).
    Foundry,
    /// The Galewell: a wind-scoured chasm under the Great Kiln (act 4).
    Gale,
    /// The Slackwater: a sunless tidal sea below the Galewell (act 5).
    Tide,
    /// The Plumbless: the dusk under everything, where weight comes loose (act 6).
    Dusk,
    /// The Eaves: the loft over everything, where light holds you (act 7).
    Eaves,
}

impl Biome {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ruins" => Some(Biome::Ruins),
            "crystal" => Some(Biome::Crystal),
            "foundry" => Some(Biome::Foundry),
            "gale" => Some(Biome::Gale),
            "tide" => Some(Biome::Tide),
            "dusk" => Some(Biome::Dusk),
            "eaves" => Some(Biome::Eaves),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Biome::Ruins => "ruins",
            Biome::Crystal => "crystal",
            Biome::Foundry => "foundry",
            Biome::Gale => "gale",
            Biome::Tide => "tide",
            Biome::Dusk => "dusk",
            Biome::Eaves => "eaves",
        }
    }

    pub const ALL: [Biome; 7] = [
        Biome::Ruins,
        Biome::Crystal,
        Biome::Foundry,
        Biome::Gale,
        Biome::Tide,
        Biome::Dusk,
        Biome::Eaves,
    ];

    /// Footstep surface of the biome's ground (audio).
    pub fn surface(self) -> Surface {
        match self {
            Biome::Ruins => Surface::Moss,
            Biome::Crystal => Surface::Crystal,
            Biome::Foundry => Surface::Metal,
            Biome::Gale | Biome::Tide | Biome::Dusk => Surface::Stone,
            Biome::Eaves => Surface::Wood,
        }
    }
}

/// What a floor sounds like underfoot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    Stone,
    Moss,
    Crystal,
    Metal,
    Wood,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Air,
    Solid,
    OneWay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub fn opposite(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
        }
    }
}

/// What opens a gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateTrigger {
    /// A lever object bound to this grid char.
    Lever(char),
    /// All enemies in the zone defeated (at the same time).
    Clear,
    /// Boss arena gate: open, sealed while the zone's boss fight runs (shared prop state 2),
    /// open again after the fight (state 1).
    Boss,
    /// "Clear the room": every enemy that spawns within this many tiles of the gate is down.
    Room(u8),
    /// [`GateTrigger::Room`] that also opens for a player standing at it on the side away from
    /// its foes (`gate room=<tiles> latch`): whoever starts a session behind it gets out.
    RoomLatch(u8),
    /// Lantern Trials (`trials.rs`): opened by the trial's shared state: 0 = the start
    /// gate (opens when the run begins), n = lock n of the Twinlock Vault.
    Trial(u8),
}

/// Lodging objects (`ObjKind::Lodge`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodgeObj {
    /// Lanternrest's lodging door (Up: your room, or visit a friend's).
    Door,
    /// A room's door out (Up: leave to Lanternrest).
    Exit,
    /// Bram's furnishing cart (Up: buy furnishings).
    Cart,
    /// A room's ledger (Up: decorate, styles, the door, the guest book; visitors: sign, admire).
    Ledger,
}

impl LodgeObj {
    pub fn tag(self) -> &'static str {
        match self {
            LodgeObj::Door => "lodgings",
            LodgeObj::Exit => "lodge_exit",
            LodgeObj::Cart => "furnisher",
            LodgeObj::Ledger => "ledger",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ObjKind {
    /// Player spawn (exactly one per zone): where you appear when entering without an exit.
    Spawn,
    /// Enemy spawner by kind key from `data/enemies.json` (e.g. `shellgrub`). `elite`: always
    /// spawns an elite (chest guards); `summon`: a boss minion, dormant until summoned.
    Enemy(EnemySpawn),
    Shrine,
    Chest {
        id: Option<String>,
    },
    Gate(GateTrigger),
    Lever,
    Pot,
    Crate,
    /// Spikes on the floor (`up`) or hanging from the ceiling (`down`).
    Spikes {
        ceiling: bool,
    },
    /// Moving platform travelling `dx`,`dy` tiles from its start and back at `speed` px/s.
    Platform {
        dx: f32,
        dy: f32,
        speed: f32,
    },
    Sign(String),
    Merchant,
    /// Hub service station: forge, stash chest or bounty board (`forge` / `stash` / `board`).
    Station(Station),
    /// A decoration tile by name, or a group (`grass`, `rocks`, `vine`) picked per cell.
    Deco(String),
    /// Fast-travel waypoint (unlocks per character when touched; Up = rest / travel menu).
    Waypoint,
    /// Steam vent in the floor: every `period` s (offset `phase`) it hisses for a moment, then
    /// blasts a scalding column `height` tiles tall. Runs on the wall clock (shared for free).
    Vent {
        period: f32,
        phase: f32,
        height: f32,
    },
    /// Crumbling ledge (one-way, one tile): gives way shortly after someone stands on it and
    /// re-forms a few seconds later. Shared in the zone (`GameEvent::HazardTriggered`).
    Crumble,
    /// Conveyor belt segment (solid, top half of the cell's floor): carries whatever stands on
    /// it at `speed` px/s (negative = to the left).
    Conveyor {
        speed: f32,
    },
    /// Secret wall: drawn as rock, but you can walk through it (it turns see-through).
    Hidden,
    /// Decorative prop by sheet name in `props/props.json` (`prop furnace`), standing on the
    /// bottom of its cell; animated with its first animation, no collision.
    Prop(String),
    /// A named NPC (`npc <id>`, an id from `data/npcs.json`), standing on the bottom of its
    /// cell. Whether it is there depends on the character's story (`npcs.json` `appear`).
    Npc(String),
    /// Resource node by id in `data/professions.json` (`node copper_vein [rich]`): every player
    /// harvests their own copy. `rich`: always rich (otherwise rich by chance per respawn).
    Node {
        kind: String,
        rich: bool,
    },
    /// Production station by id in `data/professions.json` (`station kitchen|still|campfire`).
    Craft(String),
    /// Gust lane (Galewell): `w` x `h` tiles from this cell (its bottom-left) that blows
    /// players `dir` (-1 / 1) for `on` s every `period` s (offset `phase`), after a warning.
    /// Wall clock, shared for free (`wind.rs`).
    Gust {
        dir: i8,
        w: f32,
        h: f32,
        period: f32,
        phase: f32,
        on: f32,
    },
    /// Updraft (Galewell): a column two tiles wide rising `h` tiles from this cell that lifts
    /// players; with a `period` it runs for `on` s of every period (0 = always).
    Updraft {
        h: f32,
        period: f32,
        phase: f32,
        on: f32,
    },
    /// Tide (the Slackwater): a basin `w` tiles wide from this cell (its bottom-left) whose
    /// surface moves between `low` and `high` tiles over its floor every `period` s (offset
    /// `phase`; 0 = still water at `high`). `flood`: dry until the zone's boss floods it.
    /// Wall clock, shared for free (`tide.rs`).
    Tide {
        w: f32,
        low: f32,
        high: f32,
        period: f32,
        phase: f32,
        flood: bool,
    },
    /// Hollow (the Plumbless): `w` x `h` tiles from this cell (its bottom-left) in which players
    /// weigh less, more, or either by turns (`weight.rs`). Wall clock, shared for free.
    Hollow {
        w: f32,
        h: f32,
        pull: super::weight::Pull,
        period: f32,
        phase: f32,
    },
    /// Shaft of daylight (the Eaves): `w` x `h` tiles from this cell (its bottom-left) in which `dust`
    /// bears. `period` 0: always there; `dx` 0: open for `on` s of every period; else it sweeps `dx`
    /// tiles to the side and back in one. Wall clock, shared for free (`daylight.rs`).
    Shaft {
        w: f32,
        h: f32,
        dx: f32,
        period: f32,
        phase: f32,
        on: f32,
    },
    /// Wakelamp (the Eaves): burns while a player is beside it and `burn` s after. Its light is
    /// `w` x `h` tiles, its bottom-left cell `dx`,`dy` from the lamp's. The zone says how it stands.
    Wakelamp {
        dx: i32,
        dy: i32,
        w: f32,
        h: f32,
        burn: f32,
    },
    /// A cell of dust: a one-way ledge (its surface the cell's top) while a light falls on it.
    Dust,
    /// The Sounding well (the endgame's entrance; Up = start or join a run).
    Sounding,
    /// The Trial Gate in the hub (Lantern Trials' entrance; Up = the trial board).
    TrialGate,
    /// A trial room's bell (Up = begin the run / leave the trial).
    TrialBell,
    /// A trial pressure plate of lock `n` (Twinlock Vault).
    Plate(u8),
    /// Where a trial's lantern waits at the start (Gloam Crossing).
    TrialLantern,
    /// The altar the lantern is carried to (Gloam Crossing).
    TrialAltar,
    /// Lodgings (`logic/lodging`): the hub's door, a room's way out, Bram's furnishing cart,
    /// a room's ledger.
    Lodge(LodgeObj),
}

impl ObjKind {
    /// Parses `kind args...` from a `legend` line.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let spec = spec.trim();
        let (kind, rest) = spec.split_once(char::is_whitespace).unwrap_or((spec, ""));
        let rest = rest.trim();
        let args: Vec<&str> = rest.split_whitespace().collect();
        let num = |i: usize, name: &str| -> Result<f32, String> {
            args.get(i)
                .ok_or_else(|| format!("{kind}: missing {name}"))?
                .parse::<f32>()
                .map_err(|_| format!("{kind}: {name} must be a number"))
        };
        Ok(match kind {
            "spawn" => ObjKind::Spawn,
            "enemy" => {
                let kind = args
                    .first()
                    .ok_or("enemy: missing kind (e.g. shellgrub)")?
                    .to_string();
                let mut spawn = EnemySpawn::new(&kind);
                for flag in &args[1..] {
                    match *flag {
                        "elite" => spawn.elite = true,
                        "summon" => spawn.summon = true,
                        other => return Err(format!("enemy: unknown flag `{other}`")),
                    }
                }
                ObjKind::Enemy(spawn)
            }
            "shrine" => ObjKind::Shrine,
            "chest" => ObjKind::Chest {
                id: args.first().map(|s| s.to_string()),
            },
            "gate" => match args.first().copied() {
                None | Some("clear") => ObjKind::Gate(GateTrigger::Clear),
                Some("boss") => ObjKind::Gate(GateTrigger::Boss),
                Some(a) if a.starts_with("trial=") => ObjKind::Gate(GateTrigger::Trial(
                    a.strip_prefix("trial=")
                        .and_then(|n| n.parse::<u8>().ok())
                        .filter(|n| *n < 16)
                        .ok_or("gate: `trial=<lock 0-15>` needs a number")?,
                )),
                Some(a) if a.starts_with("room") => {
                    let tiles = a
                        .strip_prefix("room=")
                        .map_or(Ok(10), str::parse::<u8>)
                        .map_err(|_| "gate: `room=<tiles>` needs a number")?;
                    ObjKind::Gate(match args.get(1).copied() {
                        None => GateTrigger::Room(tiles),
                        Some("latch") => GateTrigger::RoomLatch(tiles),
                        Some(other) => return Err(format!("gate: unknown flag `{other}`")),
                    })
                }
                Some(a) => {
                    let c = a
                        .strip_prefix("lever=")
                        .and_then(|c| {
                            let mut it = c.chars();
                            let ch = it.next()?;
                            it.next().is_none().then_some(ch)
                        })
                        .ok_or(
                            "gate: expected `clear`, `room=<tiles>`, `boss`, `trial=<n>` or \
                             `lever=<char>`",
                        )?;
                    ObjKind::Gate(GateTrigger::Lever(c))
                }
            },
            "lever" => ObjKind::Lever,
            "pot" => ObjKind::Pot,
            "crate" => ObjKind::Crate,
            "spikes" => ObjKind::Spikes {
                ceiling: args.first() == Some(&"down"),
            },
            "platform" => ObjKind::Platform {
                dx: num(0, "dx")?,
                dy: num(1, "dy")?,
                speed: if args.len() > 2 {
                    num(2, "speed")?
                } else {
                    40.0
                },
            },
            "sign" => {
                if rest.is_empty() {
                    return Err("sign: missing text".into());
                }
                ObjKind::Sign(rest.replace("\\n", "\n"))
            }
            "merchant" => ObjKind::Merchant,
            "forge" => ObjKind::Station(Station::Forge),
            "stash" => ObjKind::Station(Station::Stash),
            "board" => ObjKind::Station(Station::Board),
            "mirror" => ObjKind::Station(Station::Mirror),
            "market" => ObjKind::Station(Station::Market),
            "friends_chest" => ObjKind::Station(Station::Chest),
            "deco" => ObjKind::Deco(args.first().ok_or("deco: missing name")?.to_string()),
            "waypoint" => ObjKind::Waypoint,
            "vent" => ObjKind::Vent {
                period: if !args.is_empty() {
                    num(0, "period")?.max(1.5)
                } else {
                    3.2
                },
                phase: if args.len() > 1 {
                    num(1, "phase")?
                } else {
                    0.0
                },
                height: if args.len() > 2 {
                    num(2, "height")?.clamp(1.0, 12.0)
                } else {
                    4.0
                },
            },
            "crumble" => ObjKind::Crumble,
            "gust" => {
                let dir = match args.first().copied() {
                    Some("left") => -1,
                    Some("right") => 1,
                    _ => return Err("gust: expected `left` or `right`".into()),
                };
                let opt = |i: usize, d: f32, name: &str| -> Result<f32, String> {
                    if args.len() > i { num(i, name) } else { Ok(d) }
                };
                ObjKind::Gust {
                    dir,
                    w: num(1, "width")?.clamp(1.0, 64.0),
                    h: num(2, "height")?.clamp(1.0, 32.0),
                    period: opt(3, 5.0, "period")?.max(2.0),
                    phase: opt(4, 0.0, "phase")?,
                    on: opt(5, 1.8, "on")?.clamp(0.3, 10.0),
                }
            }
            "updraft" => {
                let opt = |i: usize, d: f32, name: &str| -> Result<f32, String> {
                    if args.len() > i { num(i, name) } else { Ok(d) }
                };
                ObjKind::Updraft {
                    h: num(0, "height")?.clamp(2.0, 40.0),
                    period: opt(1, 0.0, "period")?.max(0.0),
                    phase: opt(2, 0.0, "phase")?,
                    on: opt(3, 3.0, "on")?.max(1.0),
                }
            }
            "tide" => {
                let opt = |i: usize, d: f32, name: &str| -> Result<f32, String> {
                    if args.len() > i { num(i, name) } else { Ok(d) }
                };
                let low = num(1, "low")?.clamp(0.0, 60.0);
                ObjKind::Tide {
                    w: num(0, "width")?.clamp(1.0, 200.0),
                    low,
                    high: num(2, "high")?.clamp(low, 60.0),
                    period: opt(3, 24.0, "period")?.max(0.0),
                    phase: opt(4, 0.0, "phase")?,
                    flood: false,
                }
            }
            "flood" => ObjKind::Tide {
                w: num(0, "width")?.clamp(1.0, 200.0),
                low: 0.0,
                high: num(1, "high")?.clamp(1.0, 60.0),
                period: 0.0,
                phase: 0.0,
                flood: true,
            },
            "hollow" => {
                use super::weight::Pull;
                let opt = |i: usize, d: f32, name: &str| -> Result<f32, String> {
                    if args.len() > i { num(i, name) } else { Ok(d) }
                };
                ObjKind::Hollow {
                    w: num(0, "width")?.clamp(1.0, 200.0),
                    h: num(1, "height")?.clamp(1.0, 100.0),
                    pull: match args.get(2).copied() {
                        Some("light") => Pull::Light,
                        Some("heavy") => Pull::Heavy,
                        Some("turn") => Pull::Turn,
                        Some("scale") => Pull::Scale,
                        _ => {
                            return Err(
                                "hollow: expected `light`, `heavy`, `turn` or `scale`".into()
                            );
                        }
                    },
                    period: opt(3, 16.0, "period")?.max(super::weight::MIN_PERIOD as f32),
                    phase: opt(4, 0.0, "phase")?,
                }
            }
            "shaft" => {
                let opt = |i: usize, d: f32, name: &str| -> Result<f32, String> {
                    if args.len() > i { num(i, name) } else { Ok(d) }
                };
                let sweeps = args.get(2).copied() == Some("sweep");
                let i = if sweeps { 4 } else { 2 };
                let period = if sweeps {
                    num(4, "period")?
                } else {
                    opt(2, 0.0, "period")?
                };
                let dx = if sweeps { num(3, "dx")? } else { 0.0 };
                if sweeps && (dx == 0.0 || period <= 0.0) {
                    return Err("shaft: `sweep <dx> <period>` needs a way and a time".into());
                }
                let on = (period / 2.0).max(super::daylight::MIN_ON);
                ObjKind::Shaft {
                    w: num(0, "width")?.clamp(1.0, 100.0),
                    h: num(1, "height")?.clamp(1.0, 100.0),
                    dx,
                    period: period.max(0.0),
                    phase: opt(i + 1, 0.0, "phase")?,
                    on: if sweeps { 0.0 } else { opt(i + 2, on, "on")? },
                }
            }
            "wakelamp" => {
                use super::daylight::{BURN, BURN_RANGE};
                let whole = |i: usize, name: &str| -> Result<i32, String> {
                    let v = num(i, name)?;
                    if v.fract() != 0.0 || v.abs() > 100.0 {
                        return Err(format!("wakelamp: {name} must be a whole number of tiles"));
                    }
                    Ok(v as i32)
                };
                let burn = if args.len() > 4 {
                    num(4, "burn")?
                } else {
                    BURN
                };
                if !(BURN_RANGE.0..=BURN_RANGE.1).contains(&burn) {
                    return Err(format!(
                        "wakelamp: burns for {} to {} s",
                        BURN_RANGE.0, BURN_RANGE.1
                    ));
                }
                ObjKind::Wakelamp {
                    dx: whole(0, "dx")?,
                    dy: whole(1, "dy")?,
                    w: num(2, "width")?.clamp(1.0, 100.0),
                    h: num(3, "height")?.clamp(1.0, 100.0),
                    burn,
                }
            }
            "dust" => ObjKind::Dust,
            "sounding" => ObjKind::Sounding,
            "trials" => ObjKind::TrialGate,
            "trial_bell" => ObjKind::TrialBell,
            "trial_lantern" => ObjKind::TrialLantern,
            "trial_altar" => ObjKind::TrialAltar,
            "lodgings" => ObjKind::Lodge(LodgeObj::Door),
            "lodge_exit" => ObjKind::Lodge(LodgeObj::Exit),
            "furnisher" => ObjKind::Lodge(LodgeObj::Cart),
            "ledger" => ObjKind::Lodge(LodgeObj::Ledger),
            "plate" => ObjKind::Plate(
                args.first()
                    .and_then(|n| n.parse::<u8>().ok())
                    .filter(|n| (1..16).contains(n))
                    .ok_or("plate: expected a lock number 1-15")?,
            ),
            "conveyor" => ObjKind::Conveyor {
                speed: match args.first().copied() {
                    Some("left") => -50.0,
                    Some("right") | None => 50.0,
                    Some(_) => num(0, "speed")?,
                },
            },
            "hidden" => ObjKind::Hidden,
            "prop" => ObjKind::Prop(args.first().ok_or("prop: missing sheet name")?.to_string()),
            "npc" => ObjKind::Npc(args.first().ok_or("npc: missing npc id")?.to_string()),
            "node" => {
                let kind = args
                    .first()
                    .ok_or("node: missing kind (e.g. copper_vein)")?
                    .to_string();
                let rich = match args.get(1).copied() {
                    None => false,
                    Some("rich") => true,
                    Some(o) => return Err(format!("node: unknown flag `{o}`")),
                };
                ObjKind::Node { kind, rich }
            }
            "station" => ObjKind::Craft(
                args.first()
                    .ok_or("station: missing id (kitchen, still, campfire)")?
                    .to_string(),
            ),
            other => return Err(format!("unknown object kind `{other}`")),
        })
    }
}

/// Hub service stations (economy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Station {
    Forge,
    Stash,
    Board,
    /// The dressing mirror: opens the dressing room (`nodes/game/dressing.rs`).
    Mirror,
    /// The market between players (`nodes/game/market.rs`).
    Market,
    /// The chest a world's players share (same).
    Chest,
}

impl Station {
    pub fn id(self) -> &'static str {
        match self {
            Station::Forge => "forge",
            Station::Stash => "stash",
            Station::Board => "board",
            Station::Mirror => "mirror",
            Station::Market => "market",
            Station::Chest => "friends_chest",
        }
    }
}

/// An enemy spawner (`enemy <kind> [elite] [summon]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnemySpawn {
    pub kind: String,
    pub elite: bool,
    pub summon: bool,
}

impl EnemySpawn {
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            elite: false,
            summon: false,
        }
    }
}

/// A room gate opens when every enemy spawning within `tiles` (horizontally; half that
/// vertically) of it is down at the same time. A room without enemies never opens by itself.
pub fn room_cleared(gate: V2, tiles: u8, enemies: &[(V2, bool)]) -> bool {
    let r = f32::from(tiles) * TILE;
    let mut any = false;
    for (home, alive) in enemies {
        if (home.x - gate.x).abs() <= r && (home.y - gate.y).abs() <= r * 0.5 {
            any = true;
            if *alive {
                return false;
            }
        }
    }
    any
}

/// What a player's blows do to the things of a zone this tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct Blows<'a> {
    /// The hitbox of a swing.
    pub swing: Option<super::math::Rect>,
    /// Where shots, needles, coals and the wisp flew.
    pub shots: &'a [super::math::Rect],
}

impl Blows<'_> {
    /// Pots and crates break under both.
    pub fn breaks(&self, body: &super::math::Rect) -> bool {
        self.swing
            .iter()
            .chain(self.shots)
            .any(|a| a.intersects(body))
    }

    /// A lever wants a hand or a blade on it: nothing that flies pulls one.
    pub fn pulls(&self, lever: &super::math::Rect) -> bool {
        self.swing.is_some_and(|a| a.intersects(lever))
    }
}

/// A latched room gate opens for a player standing right at it with every foe it counts on the
/// other side.
pub fn latch_opens(gate: V2, player: V2, tiles: u8, enemies: &[(V2, bool)]) -> bool {
    if (player.x - gate.x).abs() > 26.0 || (player.y - gate.y).abs() > 20.0 {
        return false;
    }
    let mut foes = enemies
        .iter()
        .filter(|(home, _)| room_cleared(gate, tiles, &[(*home, false)]))
        .peekable();
    foes.peek().is_some() && foes.all(|(h, _)| (h.x - gate.x) * (player.x - gate.x) < 0.0)
}

/// Built-in legend; zone files can add/override with `legend <char> <kind> [args]`.
pub fn default_legend() -> BTreeMap<char, ObjKind> {
    let mut m = BTreeMap::new();
    m.insert('P', ObjKind::Spawn);
    m.insert('E', ObjKind::Enemy(EnemySpawn::new("shellgrub")));
    m.insert('S', ObjKind::Shrine);
    m.insert('C', ObjKind::Chest { id: None });
    m.insert('G', ObjKind::Gate(GateTrigger::Clear));
    m.insert('L', ObjKind::Lever);
    m.insert('o', ObjKind::Pot);
    m.insert('x', ObjKind::Crate);
    m.insert('^', ObjKind::Spikes { ceiling: false });
    m.insert('$', ObjKind::Merchant);
    m.insert('&', ObjKind::Station(Station::Forge));
    m.insert('%', ObjKind::Station(Station::Stash));
    m.insert('!', ObjKind::Station(Station::Board));
    m.insert('"', ObjKind::Deco("grass".into()));
    m.insert(',', ObjKind::Deco("rocks".into()));
    m.insert('v', ObjKind::Deco("vine".into()));
    m.insert('l', ObjKind::Deco("lantern".into()));
    m.insert('m', ObjKind::Deco("mushrooms".into()));
    m.insert('*', ObjKind::Deco("crystal".into()));
    m.insert('r', ObjKind::Deco("roots".into()));
    m.insert('k', ObjKind::Deco("skull".into()));
    m.insert('W', ObjKind::Waypoint);
    m.insert(
        'V',
        ObjKind::Vent {
            period: 3.2,
            phase: 0.0,
            height: 4.0,
        },
    );
    m.insert('~', ObjKind::Crumble);
    m.insert('<', ObjKind::Conveyor { speed: -50.0 });
    m.insert('>', ObjKind::Conveyor { speed: 50.0 });
    m.insert('?', ObjKind::Hidden);
    m
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneObject {
    pub kind: ObjKind,
    /// Grid char that placed it (levers are referenced by gates through this).
    pub ch: char,
    pub cell: (i32, i32),
    /// Stable id within the world, e.g. `hub/chest0`.
    pub id: String,
}

impl ZoneObject {
    /// Bottom-centre of the cell (where a floor prop's feet go).
    pub fn feet(&self) -> V2 {
        cell_feet(self.cell.0, self.cell.1)
    }
}

pub fn cell_feet(x: i32, y: i32) -> V2 {
    V2::new((x as f32 + 0.5) * TILE, (y + 1) as f32 * TILE)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExitDef {
    pub digit: char,
    pub target_zone: String,
    pub target_exit: char,
    pub side: Side,
    pub cells: Vec<(i32, i32)>,
    /// Where a player arriving through this exit appears (feet).
    pub arrival: V2,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneDef {
    pub id: String,
    pub name: String,
    pub biome: Biome,
    pub map_pos: (i32, i32),
    pub start: bool,
    pub seed: u32,
    pub auto_decor: bool,
    pub width: i32,
    pub height: i32,
    cells: Vec<Cell>,
    /// Exit digit per cell (0 = none).
    exit_cells: Vec<u8>,
    /// Secret-wall cells (`hidden`): air for collision, drawn as rock.
    hidden: Vec<bool>,
    pub exits: Vec<ExitDef>,
    pub objects: Vec<ZoneObject>,
    pub spawn: V2,
    /// `resume <exit> until <zone>`: a character who hasn't been to `zone` yet and has no
    /// checkpoint here starts a session at that exit's arrival, not at the spawn (which lies
    /// past a barrier they haven't opened).
    pub resume: Option<(char, String)>,
    /// `place <x> <y> miniboss <kind>`: the zone's mini-boss and where its feet are (docs/MINIBOSSES.md).
    /// Not one of [`Self::enemy_spawners`]: gates, quests, dives and entity ids don't know it.
    pub miniboss: Option<(String, V2)>,
}

impl ZoneDef {
    pub fn cell(&self, x: i32, y: i32) -> Cell {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Cell::Solid;
        }
        self.cells[(y * self.width + x) as usize]
    }

    /// Solid for autotiling: out of bounds counts as solid so borders read as continuous rock.
    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.cell(x, y) == Cell::Solid
    }

    /// Cell as drawn, including a margin outside the map: rock everywhere except straight out
    /// of an exit opening, so exits read as passages instead of dead ends.
    pub fn view_cell(&self, x: i32, y: i32) -> Cell {
        if x >= 0 && y >= 0 && x < self.width && y < self.height {
            return self.cell(x, y);
        }
        let cx = x.clamp(0, self.width - 1);
        let cy = y.clamp(0, self.height - 1);
        if self.exit_at(cx, cy).is_some() {
            Cell::Air
        } else {
            Cell::Solid
        }
    }

    /// A secret-wall cell (walk-through rock).
    pub fn hidden(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && x < self.width
            && y < self.height
            && self.hidden[(y * self.width + x) as usize]
    }

    /// Looks like rock (solid, secret wall, or the drawn margin): autotiling and decorations use
    /// this so secret walls blend in.
    pub fn looks_solid(&self, x: i32, y: i32) -> bool {
        self.view_cell(x, y) == Cell::Solid || self.hidden(x, y)
    }

    /// A copy with `cells` filled with rock and nothing in them (what a photo doesn't show).
    pub fn with_rock(&self, cells: &std::collections::HashSet<(i32, i32)>) -> ZoneDef {
        let mut z = self.clone();
        for (x, y) in cells {
            if *x >= 0 && *y >= 0 && *x < z.width && *y < z.height {
                z.cells[(y * z.width + x) as usize] = Cell::Solid;
            }
        }
        z.objects.retain(|o| !cells.contains(&o.cell));
        z
    }

    /// The zone's fast-travel waypoint, if it has one.
    /// A copy of this zone under another id and name with every exit walled up (Sounding
    /// rooms, `sounding.rs`).
    pub fn walled_copy(&self, id: &str, name: &str) -> ZoneDef {
        let mut z = self.clone();
        // A floor exit's shaft is filled up to the floor it leads out of: with its exit walled
        // it would be a pit nobody gets out of.
        for e in self.exits.iter().filter(|e| e.side == Side::Bottom) {
            let Some(x0) = e.cells.iter().map(|c| c.0).min() else {
                continue;
            };
            let x1 = e.cells.iter().map(|c| c.0).max().unwrap_or(x0);
            let top = e.cells.iter().map(|c| c.1).min().unwrap_or(0);
            for y in (0..top).rev() {
                if self.cell(x0 - 1, y) != Cell::Solid || self.cell(x1 + 1, y) != Cell::Solid {
                    break;
                }
                for x in x0..=x1 {
                    z.cells[(y * z.width + x) as usize] = Cell::Solid;
                }
            }
        }
        for i in 0..z.cells.len() {
            if z.exit_cells[i] != 0 {
                z.cells[i] = Cell::Solid;
                z.exit_cells[i] = 0;
            }
        }
        z.exits.clear();
        // (A mini-boss belongs to its zone, not to what is built from it.)
        z.miniboss = None;
        z.resume = None;
        z.id = id.to_owned();
        z.name = name.to_owned();
        z.start = false;
        z
    }

    pub fn waypoint(&self) -> Option<&ZoneObject> {
        self.objects.iter().find(|o| o.kind == ObjKind::Waypoint)
    }

    /// Something you can stand on (solid or one-way).
    /// Every open cell there is a way to from `feet` with the gate cells `shut` closed, for
    /// something that flies (a rough "is it on this side of the gate"). Empty from inside rock.
    pub fn open_from(
        &self,
        feet: V2,
        shut: &[(i32, i32)],
    ) -> std::collections::HashSet<(i32, i32)> {
        let start = (
            (feet.x / TILE).floor() as i32,
            ((feet.y - 8.0) / TILE).floor() as i32,
        );
        if self.solid(start.0, start.1) {
            return Default::default();
        }
        let mut seen = std::collections::HashSet::from([start]);
        let mut todo = vec![start];
        while let Some((x, y)) = todo.pop() {
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let inside = nx >= 0 && ny >= 0 && nx < self.width && ny < self.height;
                if inside
                    && !self.solid(nx, ny)
                    && !shut.contains(&(nx, ny))
                    && seen.insert((nx, ny))
                {
                    todo.push((nx, ny));
                }
            }
        }
        seen
    }

    pub fn standable(&self, x: i32, y: i32) -> bool {
        self.cell(x, y) != Cell::Air
    }

    /// Hanging position (feet) under the ceiling above a spawner, if there is one within `search`
    /// pixels (droppers): the body hangs from the ceiling's underside.
    pub fn ceiling_above(&self, feet: V2, search: f32, height: f32) -> Option<V2> {
        let cx = (feet.x / TILE).floor() as i32;
        let cy = (feet.y / TILE).floor() as i32 - 1;
        let max = (search / TILE).ceil() as i32;
        (0..=max).find_map(|d| {
            let y = cy - d;
            self.solid(cx, y - 1)
                .then(|| V2::new(feet.x, y as f32 * TILE + height))
        })
    }

    pub fn exit_at(&self, x: i32, y: i32) -> Option<&ExitDef> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let d = self.exit_cells[(y * self.width + x) as usize];
        if d == 0 {
            return None;
        }
        self.exits.iter().find(|e| e.digit as u8 == d)
    }

    /// The exit (if any) the player at `feet` is touching (uses the body centre).
    pub fn exit_for_feet(&self, feet: V2) -> Option<&ExitDef> {
        let cx = (feet.x / TILE).floor() as i32;
        let cy = ((feet.y - 12.0) / TILE).floor() as i32;
        self.exit_at(cx, cy)
    }

    pub fn exit(&self, digit: char) -> Option<&ExitDef> {
        self.exits.iter().find(|e| e.digit == digit)
    }

    pub fn pixel_size(&self) -> V2 {
        V2::new(self.width as f32 * TILE, self.height as f32 * TILE)
    }

    pub fn objects_of<'a>(
        &'a self,
        pred: impl Fn(&ObjKind) -> bool + 'a,
    ) -> impl Iterator<Item = &'a ZoneObject> + 'a {
        self.objects.iter().filter(move |o| pred(&o.kind))
    }

    /// Every enemy spawner in grid order (row-major): the index is the entity id within the
    /// zone (boss minions included).
    pub fn enemy_spawners(&self) -> Vec<(EnemySpawn, V2)> {
        self.objects
            .iter()
            .filter_map(|o| match &o.kind {
                ObjKind::Enemy(e) => Some((e.clone(), o.feet())),
                _ => None,
            })
            .collect()
    }

    /// Kinds and feet of the enemies that are around from the start (no dormant minions).
    pub fn enemy_spawns(&self) -> Vec<(String, V2)> {
        self.objects
            .iter()
            .filter_map(|o| match &o.kind {
                ObjKind::Enemy(e) if !e.summon => Some((e.kind.clone(), o.feet())),
                _ => None,
            })
            .collect()
    }

    pub fn shrine(&self) -> Option<&ZoneObject> {
        self.objects.iter().find(|o| o.kind == ObjKind::Shrine)
    }

    /// Parses a zone file. Structural problems (unknown chars, missing spawn, exits that don't
    /// touch the edge...) are errors; cross-zone links are checked by [`super::world`].
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut id = None;
        let mut name = None;
        let mut biome = None;
        let mut map_pos = None;
        let mut start = false;
        let mut seed = None;
        let mut auto_decor = true;
        let mut resume = None;
        let mut exit_lines: BTreeMap<char, (String, char)> = BTreeMap::new();
        let mut legend = default_legend();
        let mut grid: Vec<&str> = Vec::new();
        let mut in_grid = false;
        let mut grid_done = false;
        // `place <x> <y> <kind args>` lines: objects at a cell without touching the grid.
        let mut placed: Vec<(i32, i32, ObjKind)> = Vec::new();
        let mut miniboss: Option<(String, i32, i32)> = None;

        for (ln, raw) in src.lines().enumerate() {
            let ln = ln + 1;
            let err = |m: String| format!("line {ln}: {m}");
            if in_grid {
                if raw.trim() == "end" {
                    in_grid = false;
                    grid_done = true;
                } else {
                    grid.push(raw.trim_end());
                }
                continue;
            }
            let line = raw.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let rest = rest.trim();
            match key {
                "zone" => id = Some(rest.to_owned()),
                "name" => name = Some(rest.to_owned()),
                "biome" => {
                    biome = Some(
                        Biome::parse(rest).ok_or_else(|| err(format!("unknown biome `{rest}`")))?,
                    )
                }
                "map" => {
                    let v: Vec<i32> = rest
                        .split_whitespace()
                        .map(|s| s.parse::<i32>())
                        .collect::<Result<_, _>>()
                        .map_err(|_| err("map: expected two integers".into()))?;
                    if v.len() != 2 {
                        return Err(err("map: expected two integers".into()));
                    }
                    map_pos = Some((v[0], v[1]));
                }
                "start" => start = true,
                "seed" => {
                    seed = Some(
                        rest.parse::<u32>()
                            .map_err(|_| err("seed: expected an integer".into()))?,
                    )
                }
                "decor" => {
                    auto_decor = match rest {
                        "auto" => true,
                        "none" => false,
                        _ => return Err(err("decor: expected `auto` or `none`".into())),
                    }
                }
                "exit" => {
                    let a: Vec<&str> = rest.split_whitespace().collect();
                    let digit = |s: &str| {
                        let mut it = s.chars();
                        match (it.next(), it.next()) {
                            (Some(c @ '1'..='9'), None) => Some(c),
                            _ => None,
                        }
                    };
                    match a.as_slice() {
                        [d, zone, td] => {
                            let d = digit(d).ok_or_else(|| err("exit: digit 1-9".into()))?;
                            let td =
                                digit(td).ok_or_else(|| err("exit: target digit 1-9".into()))?;
                            if exit_lines.insert(d, ((*zone).to_owned(), td)).is_some() {
                                return Err(err(format!("exit {d} defined twice")));
                            }
                        }
                        _ => {
                            return Err(err("exit: expected `exit <digit> <zone> <digit>`".into()));
                        }
                    }
                }
                "resume" => {
                    let a: Vec<&str> = rest.split_whitespace().collect();
                    match a.as_slice() {
                        [d, "until", zone] if d.len() == 1 => {
                            resume = Some((d.chars().next().unwrap_or('1'), (*zone).to_owned()));
                        }
                        _ => {
                            return Err(
                                err("resume: expected `resume <exit> until <zone>`".into()),
                            );
                        }
                    }
                }
                "legend" => {
                    let mut it = rest.chars();
                    let c = it
                        .next()
                        .ok_or_else(|| err("legend: missing char".into()))?;
                    if matches!(c, '#' | '=' | '.' | '1'..='9') || c.is_whitespace() {
                        return Err(err(format!("legend: `{c}` is reserved")));
                    }
                    let spec: String = it.collect();
                    let kind = ObjKind::parse(&spec).map_err(err)?;
                    legend.insert(c, kind);
                }
                "place" => {
                    let mut it = rest.splitn(3, char::is_whitespace);
                    let (Some(x), Some(y), Some(spec)) = (it.next(), it.next(), it.next()) else {
                        return Err(err("place: expected `place <x> <y> <kind args>`".into()));
                    };
                    let (x, y) = (
                        x.parse::<i32>()
                            .map_err(|_| err("place: x must be an integer".into()))?,
                        y.parse::<i32>()
                            .map_err(|_| err("place: y must be an integer".into()))?,
                    );
                    if let Some(kind) = spec.trim().strip_prefix("miniboss ") {
                        if miniboss.replace((kind.trim().to_owned(), x, y)).is_some() {
                            return Err(err("only one mini-boss per zone".into()));
                        }
                        continue;
                    }
                    let kind = ObjKind::parse(spec).map_err(err)?;
                    if !matches!(
                        kind,
                        ObjKind::Node { .. }
                            | ObjKind::Craft(_)
                            | ObjKind::Npc(_)
                            | ObjKind::Station(Station::Mirror | Station::Market | Station::Chest)
                            | ObjKind::TrialGate
                            | ObjKind::Lodge(_)
                            | ObjKind::Shaft { .. }
                            | ObjKind::Wakelamp { .. }
                            | ObjKind::Prop(_)
                    ) {
                        return Err(err(
                            "place: only `node`, `station`, `npc`, `mirror`, `market`, `friends_chest`, `prop`, \
                             `trials`, `shaft`, `wakelamp` and lodging objects"
                                .into(),
                        ));
                    }
                    placed.push((x, y, kind));
                }
                "grid" => {
                    if grid_done {
                        return Err(err("only one grid per zone".into()));
                    }
                    in_grid = true;
                }
                other => return Err(err(format!("unknown directive `{other}`"))),
            }
        }
        if in_grid {
            return Err("grid: missing `end`".into());
        }
        let id = id.ok_or("missing `zone <id>`")?;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(format!("zone id `{id}` must be [a-z0-9_]"));
        }
        let height = grid.len() as i32;
        if height < 4 {
            return Err("grid: too small".into());
        }
        let width = grid[0].chars().count() as i32;
        for (y, row) in grid.iter().enumerate() {
            let w = row.chars().count() as i32;
            if w != width {
                return Err(format!(
                    "grid row {y} is {w} wide, expected {width} (rows must be equal width)"
                ));
            }
        }

        let mut z = ZoneDef {
            name: name.unwrap_or_else(|| id.clone()),
            seed: seed
                .unwrap_or_else(|| id.bytes().fold(17u32, |h, b| h.wrapping_mul(31) ^ b as u32)),
            id,
            biome: biome.ok_or("missing `biome`")?,
            map_pos: map_pos.ok_or("missing `map <x> <y>`")?,
            start,
            auto_decor,
            width,
            height,
            cells: vec![Cell::Air; (width * height) as usize],
            exit_cells: vec![0; (width * height) as usize],
            hidden: vec![false; (width * height) as usize],
            exits: Vec::new(),
            objects: Vec::new(),
            spawn: V2::ZERO,
            resume,
            miniboss: None,
        };

        let mut exit_cells: BTreeMap<char, Vec<(i32, i32)>> = BTreeMap::new();
        let mut counters: BTreeMap<&'static str, u32> = BTreeMap::new();
        let mut spawns = 0;
        for (y, row) in grid.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let (x, y) = (x as i32, y as i32);
                let i = (y * width + x) as usize;
                match c {
                    '#' => z.cells[i] = Cell::Solid,
                    '=' => z.cells[i] = Cell::OneWay,
                    '.' | ' ' => {}
                    '1'..='9' => {
                        z.exit_cells[i] = c as u8;
                        exit_cells.entry(c).or_default().push((x, y));
                    }
                    _ => {
                        let kind = legend
                            .get(&c)
                            .ok_or_else(|| format!("grid ({x},{y}): unknown char `{c}`"))?
                            .clone();
                        let tag = match &kind {
                            ObjKind::Chest { .. } => "chest",
                            ObjKind::Gate(_) => "gate",
                            ObjKind::Lever => "lever",
                            ObjKind::Shrine => "shrine",
                            ObjKind::Sign(_) => "sign",
                            ObjKind::Pot | ObjKind::Crate => "breakable",
                            ObjKind::Platform { .. } => "platform",
                            ObjKind::Enemy(_) => "enemy",
                            ObjKind::Station(st) => st.id(),
                            ObjKind::Waypoint => "waypoint",
                            ObjKind::Vent { .. } => "vent",
                            ObjKind::Crumble => "crumble",
                            ObjKind::Gust { .. } => "gust",
                            ObjKind::Updraft { .. } => "updraft",
                            ObjKind::Tide { .. } => "tide",
                            ObjKind::Hollow { .. } => "hollow",
                            ObjKind::Shaft { .. } => "shaft",
                            ObjKind::Wakelamp { .. } => "wakelamp",
                            ObjKind::Dust => "dust",
                            ObjKind::Sounding => "sounding",
                            ObjKind::TrialGate => "trials",
                            ObjKind::TrialBell => "bell",
                            ObjKind::Plate(_) => "plate",
                            ObjKind::TrialLantern => "lantern",
                            ObjKind::TrialAltar => "altar",
                            ObjKind::Lodge(o) => o.tag(),
                            ObjKind::Conveyor { .. } => "conveyor",
                            ObjKind::Hidden => "hidden",
                            ObjKind::Npc(_) => "npc",
                            ObjKind::Node { .. } => "node",
                            ObjKind::Craft(_) => "station",
                            _ => "obj",
                        };
                        let n = counters.entry(tag).or_default();
                        let id = match &kind {
                            ObjKind::Chest { id: Some(custom) } => custom.clone(),
                            _ => format!("{}/{tag}{n}", z.id),
                        };
                        *n += 1;
                        if kind == ObjKind::Spawn {
                            spawns += 1;
                            z.spawn = cell_feet(x, y);
                        }
                        if kind == ObjKind::Hidden {
                            z.hidden[i] = true;
                        }
                        z.objects.push(ZoneObject {
                            kind,
                            ch: c,
                            cell: (x, y),
                            id,
                        });
                    }
                }
            }
        }
        if spawns != 1 {
            return Err(format!(
                "zone needs exactly one player spawn `P` (found {spawns})"
            ));
        }
        // Placed nodes / stations (ids continue the grid's counters).
        if let Some((kind, x, y)) = miniboss {
            if z.cell(x, y) != Cell::Air {
                return Err(format!("miniboss {kind}: ({x},{y}) is not a free cell"));
            }
            let feet = V2::new((x as f32 + 0.5) * TILE, (y + 1) as f32 * TILE);
            z.miniboss = Some((kind, feet));
        }
        for (x, y, kind) in placed {
            if x < 0 || y < 0 || x >= width || y >= height {
                return Err(format!("place {x} {y}: outside the grid"));
            }
            // (A shaft is only light: it may begin in rock, or where something stands.)
            let light = matches!(kind, ObjKind::Shaft { .. });
            let free = z.cell(x, y) == Cell::Air
                && z.exit_cells[(y * width + x) as usize] == 0
                && !z.objects.iter().any(|o| o.cell == (x, y));
            if !light && !free {
                return Err(format!("place {x} {y}: not a free air cell"));
            }
            if !light && !z.standable(x, y + 1) {
                return Err(format!("place {x} {y}: nothing to stand on below"));
            }
            let tag = match kind {
                ObjKind::Node { .. } => "node",
                ObjKind::Npc(_) => "npc",
                ObjKind::TrialGate => "trials",
                ObjKind::Lodge(o) => o.tag(),
                ObjKind::Shaft { .. } => "shaft",
                ObjKind::Wakelamp { .. } => "wakelamp",
                ObjKind::Prop(_) => "prop",
                _ => "station",
            };
            let n = counters.entry(tag).or_default();
            let id = format!("{}/{tag}{n}", z.id);
            *n += 1;
            z.objects.push(ZoneObject {
                kind,
                ch: '.',
                cell: (x, y),
                id,
            });
        }

        // Gates must reference levers that exist.
        for o in &z.objects {
            if let ObjKind::Gate(GateTrigger::Lever(c)) = &o.kind
                && !z
                    .objects
                    .iter()
                    .any(|l| l.ch == *c && l.kind == ObjKind::Lever)
            {
                return Err(format!(
                    "gate at {:?} references missing lever `{c}`",
                    o.cell
                ));
            }
        }

        super::daylight::check(&z)?;

        for (d, cells) in &exit_cells {
            let (target_zone, target_exit) = exit_lines
                .get(d)
                .ok_or_else(|| format!("exit cells `{d}` have no `exit {d} ...` line"))?
                .clone();
            let side = exit_side(&cells[..], width, height)
                .ok_or_else(|| format!("exit {d} must touch exactly one map edge"))?;
            let arrival = z
                .arrival_point(side, cells)
                .ok_or_else(|| format!("exit {d}: no floor to arrive on near the exit"))?;
            z.exits.push(ExitDef {
                digit: *d,
                target_zone,
                target_exit,
                side,
                cells: cells.clone(),
                arrival,
            });
        }
        for d in exit_lines.keys() {
            if !exit_cells.contains_key(d) {
                return Err(format!("exit {d} has no `{d}` cells in the grid"));
            }
        }
        Ok(z)
    }

    /// First air cell with standable ground below it, scanning down from (x, y0).
    fn drop_to_floor(&self, x: i32, y0: i32) -> Option<(i32, i32)> {
        (y0.max(0)..self.height - 1).find_map(|y| {
            (self.cell(x, y) == Cell::Air
                && self.cell(x, y - 1) == Cell::Air
                && self.exit_at(x, y).is_none()
                && self.standable(x, y + 1))
            .then_some((x, y))
        })
    }

    fn arrival_point(&self, side: Side, cells: &[(i32, i32)]) -> Option<V2> {
        let min_x = cells.iter().map(|c| c.0).min()?;
        let max_x = cells.iter().map(|c| c.0).max()?;
        let min_y = cells.iter().map(|c| c.1).min()?;
        let max_y = cells.iter().map(|c| c.1).max()?;
        let feet = |(x, y): (i32, i32)| cell_feet(x, y);
        match side {
            Side::Left => self.drop_to_floor(max_x + 2, min_y).map(feet),
            Side::Right => self.drop_to_floor(min_x - 2, min_y).map(feet),
            // Falling in from above: appear just under the opening and drop.
            Side::Top => {
                let x = (min_x + max_x) / 2;
                let y = max_y + 2;
                (self.cell(x, y) == Cell::Air && self.cell(x, y - 1) == Cell::Air)
                    .then(|| feet((x, y)))
            }
            // Jumped up through a floor opening: stand on the nearest ledge beside it.
            Side::Bottom => {
                for dist in 1..=10 {
                    for x in [min_x - dist, max_x + dist] {
                        if x < 0 || x >= self.width {
                            continue;
                        }
                        let lo = (self.height - 12).max(0);
                        for y in (lo..self.height - 1).rev() {
                            if self.cell(x, y) == Cell::Air
                                && self.cell(x, y - 1) == Cell::Air
                                && self.exit_at(x, y).is_none()
                                && self.standable(x, y + 1)
                            {
                                return Some(feet((x, y)));
                            }
                        }
                    }
                }
                None
            }
        }
    }

    /// Decoration tiles to draw: explicit `Deco` objects plus (unless `decor none`) automatic
    /// grass/rocks/vines placed by deterministic per-cell randomness. Returns (cell, tile name).
    pub fn decorations(&self, cat: &TileCatalog) -> Vec<((i32, i32), String)> {
        let mut out = Vec::new();
        let mut taken = vec![false; (self.width * self.height) as usize];
        for o in &self.objects {
            let (x, y) = o.cell;
            taken[(y * self.width + x) as usize] = true;
            if let ObjKind::Deco(name) = &o.kind {
                let h = cell_hash(self.seed, x, y);
                self.place_deco(cat, name, x, y, h, &mut out);
            }
        }
        if !self.auto_decor {
            return out;
        }
        let is_free = |x: i32, y: i32| {
            x >= 0
                && y >= 0
                && x < self.width
                && y < self.height
                && self.cell(x, y) == Cell::Air
                && self.exit_at(x, y).is_none()
                && !taken[(y * self.width + x) as usize]
        };
        let crystal = self.biome != Biome::Ruins;
        let rock = |x: i32, y: i32| self.solid(x, y) || self.hidden(x, y);
        for y in 0..self.height {
            for x in 0..self.width {
                if !is_free(x, y) {
                    continue;
                }
                let h = cell_hash(self.seed, x, y);
                let roll = h % 100;
                if rock(x, y + 1) && y + 1 < self.height {
                    // Floor.
                    let name = match roll {
                        0..=17 => "grass",
                        18..=21 => "rocks",
                        22..=23 if crystal => "crystal",
                        24..=25 => "mushrooms",
                        26..=29 => "debris",
                        _ => continue,
                    };
                    self.place_deco(cat, name, x, y, h >> 8, &mut out);
                } else if rock(x, y - 1) && y > 0 {
                    // Ceiling.
                    let name = match roll {
                        0..=9 => "vine",
                        10..=13 => "roots",
                        _ => continue,
                    };
                    self.place_deco(cat, name, x, y, h >> 8, &mut out);
                }
            }
        }
        // Drop decorations that ended up overlapping each other (vines growing into stuff).
        let mut seen = std::collections::BTreeSet::new();
        out.retain(|(c, _)| seen.insert(*c));
        out
    }

    fn place_deco(
        &self,
        cat: &TileCatalog,
        name: &str,
        x: i32,
        y: i32,
        h: u32,
        out: &mut Vec<((i32, i32), String)>,
    ) {
        let pick = |opts: &[&str]| -> String {
            let avail: Vec<&&str> = opts
                .iter()
                .filter(|n| cat.decorations.contains_key(**n))
                .collect();
            if avail.is_empty() {
                String::new()
            } else {
                avail[h as usize % avail.len()].to_string()
            }
        };
        match name {
            "grass" => out.push(((x, y), pick(&["grass_1", "grass_2", "grass_3"]))),
            "rocks" => out.push(((x, y), pick(&["rocks_1", "rocks_2"]))),
            "debris" => out.push(((x, y), pick(&["debris_1", "debris_2"]))),
            "vine" => {
                // Hang down while there's air, 1-3 tiles long.
                let len = 1 + (h % 3) as i32;
                let mut n = 0;
                while n < len
                    && self.cell(x, y + n) == Cell::Air
                    && !self.hidden(x, y + n)
                    && self.exit_at(x, y + n).is_none()
                {
                    n += 1;
                }
                for i in 0..n {
                    let piece = if i == 0 && n > 1 {
                        "vine_top"
                    } else if i == n - 1 {
                        "vine_end"
                    } else {
                        "vine_mid"
                    };
                    out.push(((x, y + i), piece.to_owned()));
                }
            }
            other => out.push(((x, y), other.to_owned())),
        }
        out.retain(|(_, n)| !n.is_empty() && cat.decorations.contains_key(n));
    }
}

/// Which map edge an exit region touches (must be exactly one).
fn exit_side(cells: &[(i32, i32)], w: i32, h: i32) -> Option<Side> {
    let mut sides = Vec::new();
    if cells.iter().any(|c| c.0 == 0) {
        sides.push(Side::Left);
    }
    if cells.iter().any(|c| c.0 == w - 1) {
        sides.push(Side::Right);
    }
    if cells.iter().any(|c| c.1 == 0) {
        sides.push(Side::Top);
    }
    if cells.iter().any(|c| c.1 == h - 1) {
        sides.push(Side::Bottom);
    }
    match sides.as_slice() {
        [s] => Some(*s),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = r#"
// a tiny test room
zone test_room
name Test Room
biome ruins
map 0 0
exit 1 other 2
exit 2 other 1
exit 3 below 1
legend a sign Hello\nworld
legend g gate lever=L
legend p platform 4 0 30
grid
##########33######
1................#
1....a.......E...2
1..P.....L...g...2
######==###...####
#################.
######...........#
##################
end
"#;

    #[test]
    fn parses_header_and_grid() {
        let z = ZoneDef::parse(SMALL).unwrap();
        assert_eq!(z.id, "test_room");
        assert_eq!(z.name, "Test Room");
        assert_eq!(z.biome, Biome::Ruins);
        assert_eq!((z.width, z.height), (18, 8));
        assert_eq!(z.cell(0, 0), Cell::Solid);
        assert_eq!(z.cell(6, 4), Cell::OneWay);
        assert_eq!(z.cell(1, 1), Cell::Air);
        assert_eq!(z.cell(-1, 3), Cell::Solid, "out of bounds is solid");
        assert_eq!(
            z.view_cell(-3, 3),
            Cell::Air,
            "drawn margin keeps exits open"
        );
        assert_eq!(z.view_cell(-3, 4), Cell::Solid);
        assert_eq!(z.view_cell(10, -2), Cell::Air, "top exit column");
        assert_eq!(z.spawn, cell_feet(3, 3));
        let sign = z.objects.iter().find(|o| o.ch == 'a').unwrap();
        assert_eq!(sign.kind, ObjKind::Sign("Hello\nworld".into()));
        let gate = z.objects.iter().find(|o| o.ch == 'g').unwrap();
        assert_eq!(gate.kind, ObjKind::Gate(GateTrigger::Lever('L')));
        assert_eq!(
            z.enemy_spawns(),
            vec![("shellgrub".into(), cell_feet(13, 2))]
        );
    }

    #[test]
    fn nodes_and_stations_by_legend_and_place() {
        let src = SMALL.replacen(
            "grid",
            "legend n node copper_vein rich\nplace 2 3 node mud_pool\nplace 4 3 station campfire\ngrid",
            1,
        );
        // The legend char isn't used in the grid; the two placed objects are.
        let z = ZoneDef::parse(&src).unwrap();
        let pool = z.objects.iter().find(|o| o.cell == (2, 3)).unwrap();
        assert_eq!(
            pool.kind,
            ObjKind::Node {
                kind: "mud_pool".into(),
                rich: false
            }
        );
        assert_eq!(pool.id, "test_room/node0");
        let fire = z.objects.iter().find(|o| o.cell == (4, 3)).unwrap();
        assert_eq!(fire.kind, ObjKind::Craft("campfire".into()));
        assert_eq!(fire.id, "test_room/station0");
        assert_eq!(
            ObjKind::parse("node copper_vein rich"),
            Ok(ObjKind::Node {
                kind: "copper_vein".into(),
                rich: true
            })
        );
        assert!(ObjKind::parse("node copper_vein shiny").is_err());
        // Placing on rock, on another object or outside the grid fails.
        let bad = SMALL.replacen("grid", "place 0 0 node mud_pool\ngrid", 1);
        assert!(ZoneDef::parse(&bad).is_err());
        let bad = SMALL.replacen("grid", "place 99 3 node mud_pool\ngrid", 1);
        assert!(ZoneDef::parse(&bad).is_err());
        let bad = SMALL.replacen("grid", "place 3 3 station kitchen\ngrid", 1);
        assert!(ZoneDef::parse(&bad).is_err(), "the spawn is there");
        let bad = SMALL.replacen("grid", "place 2 1 node mud_pool\ngrid", 1);
        assert!(ZoneDef::parse(&bad).is_err(), "in mid-air");
        let bad = SMALL.replacen("grid", "place 2 3 chest\ngrid", 1);
        assert!(ZoneDef::parse(&bad).is_err(), "only nodes and stations");
        // Older object ids don't move.
        let plain = ZoneDef::parse(SMALL).unwrap();
        for o in &plain.objects {
            assert!(z.objects.iter().any(|p| p.id == o.id && p.cell == o.cell));
        }
    }

    #[test]
    fn exits_sides_and_arrivals() {
        let z = ZoneDef::parse(SMALL).unwrap();
        let e1 = z.exit('1').unwrap();
        assert_eq!(e1.side, Side::Left);
        assert_eq!(e1.target_zone, "other");
        assert_eq!(e1.target_exit, '2');
        // Arrive two columns inside the opening, standing on the floor.
        assert_eq!(e1.arrival, cell_feet(2, 3));
        let e2 = z.exit('2').unwrap();
        assert_eq!(e2.side, Side::Right);
        assert_eq!(e2.arrival, cell_feet(15, 3));
        let e3 = z.exit('3').unwrap();
        assert_eq!(e3.side, Side::Top);
        assert_eq!(e3.arrival, cell_feet(10, 2));
        // Body centre inside an exit cell triggers it.
        assert_eq!(z.exit_for_feet(cell_feet(0, 3)).map(|e| e.digit), Some('1'));
        assert!(z.exit_for_feet(e1.arrival).is_none());
    }

    #[test]
    fn bottom_exit_arrival_finds_ledge() {
        let src = "zone b\nbiome crystal\nmap 0 0\nexit 1 a 1\ngrid\n########\n#......#\n#.P....#\n#......#\n####.###\n####1###\nend\n";
        // Exit 1 touches the bottom edge only.
        let z = ZoneDef::parse(src).unwrap();
        let e = z.exit('1').unwrap();
        assert_eq!(e.side, Side::Bottom);
        // Nearest ledge beside the hole at row 3, standing on row 4.
        assert_eq!(e.arrival, cell_feet(3, 3));
    }

    #[test]
    fn rejects_bad_zones() {
        let base = "zone a\nbiome ruins\nmap 0 0\n";
        let bad = [
            (
                format!("{base}grid\n####\n#..#\n#..#\n####\nend\n"),
                "spawn",
            ),
            (
                format!("{base}grid\n####\n#P.#\n#.#\n####\nend\n"),
                "equal width",
            ),
            (
                format!("{base}grid\n####\n#PQ#\n#..#\n####\nend\n"),
                "unknown char",
            ),
            (format!("{base}grid\n####\n#P.#\n#.1#\n####\nend\n"), "exit"),
            (
                format!("{base}exit 1 b 1\ngrid\n####\n#P.#\n#..#\n####\nend\n"),
                "no `1` cells",
            ),
            (
                format!("{base}legend g gate lever=z\ngrid\n####\n#Pg#\n#..#\n####\nend\n"),
                "missing lever",
            ),
            (
                "zone a\nmap 0 0\ngrid\n####\n#P.#\n#..#\n####\nend\n".to_owned(),
                "biome",
            ),
        ];
        for (src, want) in bad {
            let e = ZoneDef::parse(&src).unwrap_err();
            assert!(e.contains(want), "expected `{want}` in `{e}`");
        }
    }

    #[test]
    fn decorations_are_deterministic_and_on_surfaces() {
        let cat =
            TileCatalog::from_json(include_str!("../../../godot/assets/tiles/ruins_tiles.json"))
                .unwrap();
        let z = ZoneDef::parse(SMALL).unwrap();
        let a = z.decorations(&cat);
        assert_eq!(a, z.decorations(&cat));
        for ((x, y), name) in &a {
            assert_eq!(z.cell(*x, *y), Cell::Air, "{name} at {x},{y}");
            assert!(cat.decorations.contains_key(name));
            assert!(z.exit_at(*x, *y).is_none());
        }
    }

    #[test]
    fn enemy_flags_and_gate_kinds() {
        assert_eq!(
            ObjKind::parse("enemy stonehorn elite").unwrap(),
            ObjKind::Enemy(EnemySpawn {
                kind: "stonehorn".into(),
                elite: true,
                summon: false
            })
        );
        assert!(matches!(
            ObjKind::parse("enemy gloam_moth summon").unwrap(),
            ObjKind::Enemy(EnemySpawn { summon: true, .. })
        ));
        assert!(ObjKind::parse("enemy x bogus").is_err());
        assert_eq!(
            ObjKind::parse("gate room=12").unwrap(),
            ObjKind::Gate(GateTrigger::Room(12))
        );
        assert_eq!(
            ObjKind::parse("gate boss").unwrap(),
            ObjKind::Gate(GateTrigger::Boss)
        );
        let gate = V2::new(100.0, 100.0);
        let near = V2::new(150.0, 100.0);
        let far = V2::new(900.0, 100.0);
        assert!(!room_cleared(gate, 12, &[]), "an empty room stays shut");
        assert!(!room_cleared(gate, 12, &[(near, true), (far, true)]));
        assert!(room_cleared(gate, 12, &[(near, false), (far, true)]));
    }

    #[test]
    fn a_latched_gate_opens_from_behind_only() {
        let g = V2::new(400.0, 100.0);
        let foes = [(V2::new(500.0, 100.0), true), (V2::new(560.0, 100.0), true)];
        assert!(latch_opens(g, V2::new(384.0, 100.0), 12, &foes));
        assert!(
            !latch_opens(g, V2::new(416.0, 100.0), 12, &foes),
            "their side"
        );
        assert!(!latch_opens(g, V2::new(340.0, 100.0), 12, &foes), "too far");
        assert!(
            !latch_opens(g, V2::new(384.0, 100.0), 2, &foes),
            "counts nobody"
        );
        let both = [
            (V2::new(500.0, 100.0), true),
            (V2::new(300.0, 100.0), false),
        ];
        assert!(!latch_opens(g, V2::new(384.0, 100.0), 12, &both));
        assert_eq!(
            ObjKind::parse("gate room=12 latch").unwrap(),
            ObjKind::Gate(GateTrigger::RoomLatch(12))
        );
        assert!(ObjKind::parse("gate room=12 what").is_err());
    }
}
