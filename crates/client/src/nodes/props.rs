//! Zone props: checkpoint shrines, chests, gates + levers, breakables, spikes, moving platforms,
//! signposts, the merchant and the hub stations (forge, stash, bounty board). Visuals come from `props.json` sheets.
//!
//! Prop state is **local to each player** for now (a chest I open stays closed for my friends,
//! a gate I open is open only for me). The ids are stable (`<zone>/<kind><n>`), so replicating
//! it later only needs a reliable "prop changed" event carrying the id; see `docs/LEVELS.md`.

use std::collections::HashSet;

use godot::classes::{
    AnimatableBody2D, CollisionShape2D, Node, Node2D, PhysicsBody2D, RectangleShape2D, Sprite2D,
    StaticBody2D,
};
use godot::prelude::*;

use super::daylight::DaylightBody;
use super::hollow::HollowBody;
use super::outline::SpriteOutline;
use super::sheet_sprite::{PROPS_MANIFEST, SheetSprite, manifest};
use super::water::{Turn, WaterBody};
use super::zone_view::z;
use super::{gv, layers};
use crate::logic::interact::{Candidate, Source};
use crate::logic::math::{Rect, V2};
use crate::logic::terrain::{
    CRUMBLE_GONE, CRUMBLE_REFORM, CRUMBLE_SHAKE, CrumbleStage, platform_at,
};
use crate::logic::zone::{GateTrigger, ObjKind, Station, TILE, ZoneDef, ZoneObject};

const SPIKE_DAMAGE: i32 = 3;
/// How close (px, horizontally) the player must be to interact with a prop. 14 px meant a
/// player touching the merchant / a station sprite got no prompt; hub props are 3 tiles apart,
/// so 20 px never lets two prompts overlap.
pub(crate) const REACH: f32 = 20.0;
/// The forge's own reach: Bran, whom you talk to through it, stands two tiles beside it.
const FORGE_REACH: f32 = 36.0;

/// What the props did this tick; the game reacts (heal, loot, travel menus, signals...).
#[derive(Debug, Clone, PartialEq)]
pub enum PropEvent {
    /// A shrine was touched for the first time this session: new checkpoint.
    ShrineActivated {
        id: String,
        pos: V2,
    },
    /// Interact pressed at a shrine (rest + travel menu).
    ShrineUsed {
        id: String,
        pos: V2,
    },
    ChestOpened {
        id: String,
        pos: V2,
    },
    MerchantTalk {
        pos: V2,
    },
    /// Interact pressed at a forge / stash / bounty board.
    StationUse {
        station: Station,
        pos: V2,
    },
    ReadSign(String),
    GateOpened {
        id: String,
    },
    LeverPulled {
        id: String,
    },
    Broken {
        id: String,
        pos: V2,
    },
    /// Spikes hit the player.
    Hazard {
        damage: i32,
        from_x: f32,
    },
    /// The player touched a fast-travel waypoint (lit it, if new this session).
    WaypointTouched {
        id: String,
        pos: V2,
    },
    /// Interact pressed at a waypoint (rest + travel menu).
    WaypointUsed {
        id: String,
        pos: V2,
    },
    /// The local player set off a shared hazard (a crumbling ledge): tell the zone.
    HazardTriggered {
        id: String,
    },
    /// A one-off sound of a hazard (positional).
    HazardSound {
        event: &'static str,
        pos: V2,
    },
    /// A steam vent scalded the player (upward knock).
    Scald {
        damage: i32,
        pos: V2,
    },
    /// A tide near the player turned (`nodes/water.rs`): its bell, its rise, its ebb. `pos`:
    /// where it sounds from (the basin's bell if it has one, else its surface).
    Tide {
        turn: super::water::Turn,
        pos: V2,
    },
    /// A turning hollow near the player (`nodes/hollow.rs`): its chime, or it has turned. `pos`:
    /// where it sounds from (its `turn_chime` if it has one).
    Hollow {
        turn: super::hollow::Turn,
        pos: V2,
    },
    /// A light near the player came, warns or went (`nodes/daylight.rs`), or a lamp of theirs did.
    Daylight {
        turn: super::daylight::Turn,
        pos: V2,
    },
    /// The player struck the cap on a wakelamp: tell the zone.
    LampStruck {
        id: String,
        pos: V2,
    },
    /// Interact pressed at the Sounding well (the endgame).
    SoundingUsed {
        pos: V2,
    },
    /// Interact pressed at the Trial Gate (the trial board, `game/trials.rs`).
    TrialGateUsed {
        pos: V2,
    },
    /// Interact pressed at a trial room's bell (begin / leave).
    TrialBellUsed {
        pos: V2,
    },
    /// Interact pressed at a lodging object (`game/lodging.rs`).
    LodgeUsed {
        obj: crate::logic::zone::LodgeObj,
        pos: V2,
    },
}

/// Per-tick inputs from the game.
pub struct PropCtx<'a> {
    pub dt: f32,
    /// Shared clock (unix seconds) so moving platforms line up between players.
    pub clock: f64,
    pub player_box: Rect,
    pub player_feet: V2,
    pub player_alive: bool,
    /// Active melee hitbox this tick, if any.
    pub attack: Option<Rect>,
    /// Where our shots flew this tick (they break things, but pull no levers).
    pub shots: &'a [Rect],
    /// Interact (up) pressed this tick.
    pub interact: bool,
    /// The prop the interaction arbiter chose (`logic::interact`), if any.
    pub target: Option<usize>,
    /// Scripted bots open chests just by standing next to them.
    pub auto_open: bool,
    /// A screenshot tour shows the whole zone: draw every basin, however far.
    pub wide_view: bool,
    /// The zone boss's flood, 0..1 (`flood` basins).
    pub flood: f32,
    /// How the zone's boss tips its arena (`hollow ... scale`).
    pub tilt: Option<crate::logic::weight::Tilt>,
    /// Ids of props this player already used (chests, levers, gates, shrines).
    pub used: &'a mut HashSet<String>,
}

enum Kind {
    Shrine,
    Chest,
    Gate {
        trigger: GateTrigger,
        shape: Gd<CollisionShape2D>,
    },
    Lever {
        ch: char,
    },
    Breakable {
        anim: &'static str,
    },
    Spikes {
        hitbox: Rect,
    },
    Platform {
        body: Gd<AnimatableBody2D>,
        start: V2,
        delta: V2,
        period: f64,
    },
    Sign(String),
    Merchant,
    Station(Station),
    Waypoint,
    Vent {
        period: f64,
        phase: f64,
        height: f32,
        column: Option<SheetSprite>,
        outline: Box<SpriteOutline>,
        /// Last phase seen: 0 idle, 1 warning, 2 blast (sounds on change).
        stage: u8,
    },
    Crumble {
        body: Gd<StaticBody2D>,
        shape: Gd<CollisionShape2D>,
        stage: CrumbleStage,
        t: f32,
    },
    Conveyor,
    Decor(String),
    /// A tide bell or gauge (`prop tide_bell` / `prop tide_gauge`): rings when the nearest tide
    /// is about to turn (its index in `ZoneProps::water`).
    TideBell {
        basin: usize,
    },
    /// A plumb line (`prop plumb_line`: slack while it is light, dead straight while it is heavy,
    /// trembling before a turn) or a chime (`prop turn_chime`: rings before a turn). They follow
    /// the nearest hollow (its index in `ZoneProps::hollows`); a line far from every hollow follows
    /// none and hangs straight.
    Plumb {
        hollow: usize,
        chime: bool,
    },
    /// A moored boat or a light adrift inside a basin: rides its surface, `draft` px deep.
    Afloat {
        name: String,
        basin: usize,
        draft: f32,
    },
    /// Galewell gust lane (`logic/wind.rs`): streaks over the lane show its stage.
    Gust {
        current: crate::logic::wind::Current,
        streaks: Vec<(Gd<Sprite2D>, V2)>,
        stage: crate::logic::wind::Stage,
    },
    /// Galewell updraft: a rising column of motes over a carved grate.
    Updraft {
        current: crate::logic::wind::Current,
        column: Option<SheetSprite>,
        stage: crate::logic::wind::Stage,
    },
    /// The Sounding well (endgame entrance).
    Sounding,
    /// The Trial Gate (Lantern Trials' entrance) and a trial room's bell.
    TrialGate,
    TrialBell,
    /// Lodgings: the hub door, a room's way out, the furnishing cart, a room's ledger.
    Lodge(crate::logic::zone::LodgeObj),
}

/// Light-giving prop kinds (see [`ZoneProps::lights`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropLight {
    Shrine,
    Waypoint,
    Forge,
    Merchant,
    Vent,
    Furnace,
    Crucible,
    /// The players' market: one small lantern, so its dark boards stay dark beside the forge.
    Market,
    /// Slackwater: a lantern on a post (or a moored boat's), a light adrift.
    HarbourLamp,
    DrownedLight,
    /// Plumbless: a lamp hung head-down, a star in a jar.
    HungLamp,
    StarJar,
}

const VENT_WARN: f64 = 0.8;
const VENT_BLAST: f64 = 1.0;
const VENT_DAMAGE: i32 = 3;

/// Steam vent stage at `clock` (wall-clock seconds): 0 idle, 1 warning, 2 blast.
pub fn vent_stage(clock: f64, period: f64, phase: f64) -> u8 {
    let t = (clock + phase).rem_euclid(period.max(1.0));
    if t < VENT_BLAST {
        2
    } else if t >= period - VENT_WARN {
        1
    } else {
        0
    }
}

struct Prop {
    id: String,
    pos: V2,
    kind: Kind,
    sprite: Option<SheetSprite>,
    outline: SpriteOutline,
    node: Gd<Node2D>,
    /// Opened / pulled / broken / activated.
    done: bool,
}

pub struct ZoneProps {
    props: Vec<Prop>,
    /// The zone's tides and floods (Slackwater).
    water: Vec<WaterBody>,
    /// The zone's hollows (the Plumbless).
    hollows: Vec<HollowBody>,
    /// Its shafts of light, wakelamps and dust (the Eaves).
    daylight: Option<DaylightBody>,
    /// Lever chars pulled by someone else (shared state); their gates open next tick.
    pending_pulls: Vec<char>,
}

fn sheet_for(kind: &ObjKind) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        ObjKind::Shrine => ("checkpoint_shrine", "inactive"),
        ObjKind::Chest { .. } => ("chest", "closed"),
        ObjKind::Gate(_) => ("gate", "closed"),
        ObjKind::Lever => ("lever", "off"),
        ObjKind::Pot => ("breakables", "pot"),
        ObjKind::Crate => ("breakables", "crate"),
        ObjKind::Spikes { .. } => ("spikes", "static"),
        ObjKind::Platform { .. } => ("moving_platform", "idle"),
        ObjKind::Sign(_) => ("signpost", "idle"),
        ObjKind::Merchant => ("merchant", "idle"),
        ObjKind::Station(Station::Forge) => ("forge", "idle"),
        ObjKind::Station(Station::Stash) => ("stash_chest", "closed"),
        ObjKind::Station(Station::Board) => ("notice_board", "idle"),
        ObjKind::Station(Station::Mirror) => ("dressing_mirror", "idle"),
        ObjKind::Station(Station::Chest) => ("friends_chest", "closed"),
        ObjKind::Station(Station::Market) => ("market_stall", "idle"),
        ObjKind::Waypoint => ("waypoint", "dormant"),
        ObjKind::Vent { .. } => ("steam_vent", "idle"),
        ObjKind::Crumble => ("crumble_ledge", "solid"),
        ObjKind::Conveyor { .. } => ("conveyor", "run"),
        ObjKind::Gust { .. } => ("gust_vane", "idle"),
        ObjKind::Updraft { .. } => ("updraft_grate", "idle"),
        ObjKind::Sounding => ("sounding_well", "idle"),
        ObjKind::TrialGate => ("trial_gate", "idle"),
        ObjKind::TrialBell => ("trial_bell", "idle"),
        ObjKind::Lodge(o) => match o {
            crate::logic::zone::LodgeObj::Door | crate::logic::zone::LodgeObj::Exit => {
                ("lodge_door", "idle")
            }
            crate::logic::zone::LodgeObj::Cart => ("lodge_cart", "idle"),
            crate::logic::zone::LodgeObj::Ledger => ("lodge_ledger", "idle"),
        },
        _ => return None,
    })
}

/// Sheet of a prop that looks different per biome (gate, signpost, waypoint, shrine, spikes): the biome's own
/// `<sheet>_<biome>` if the manifest has it, else the plain one (ruins).
fn biome_sheet(sheet: &str, biome: &str, has: impl Fn(&str) -> bool) -> String {
    let own = format!("{sheet}_{biome}");
    if has(&own) { own } else { sheet.into() }
}

/// Row of `door_surround` (the piece of wall a door stands in) for a prop; a biome without a row
/// gets none.
fn surround_row(kind: &ObjKind, biome: &'static str) -> Option<&'static str> {
    match kind {
        ObjKind::Gate(_) => Some(biome),
        ObjKind::TrialGate => Some("trial"),
        ObjKind::Lodge(crate::logic::zone::LodgeObj::Door) => Some("lodge"),
        _ => None,
    }
}

/// How close (px, horizontally) the player must be to use a prop.
fn reach_of(kind: &Kind) -> f32 {
    match kind {
        Kind::Station(st) => station_reach(*st),
        _ => REACH,
    }
}

fn station_reach(st: Station) -> f32 {
    match st {
        Station::Forge => FORGE_REACH,
        Station::Stash | Station::Board | Station::Mirror | Station::Market | Station::Chest => {
            REACH
        }
    }
}

pub(super) fn rect_shape(r: [f32; 4], anchor: [f32; 2]) -> Gd<CollisionShape2D> {
    // Manifest rects are in cell pixels; convert to node-local (anchor at origin).
    let local = Rect::new(r[0] - anchor[0], r[1] - anchor[1], r[2], r[3]);
    let mut shape = RectangleShape2D::new_gd();
    shape.set_size(Vector2::new(r[2], r[3]));
    let mut col = CollisionShape2D::new_alloc();
    col.set_shape(&shape);
    col.set_position(gv(local.center()));
    col
}

fn setup_body<T: Inherits<PhysicsBody2D> + Inherits<Node>>(body: &Gd<T>) {
    let mut b = body.clone().upcast::<PhysicsBody2D>();
    b.set_collision_layer(layers::WORLD);
    b.set_collision_mask(0);
}

impl ZoneProps {
    pub fn new(zone: &ZoneDef, parent: &mut Gd<Node2D>, used: &HashSet<String>) -> Self {
        let mut props: Vec<Prop> = zone
            .objects
            .iter()
            .filter_map(|o| Self::make(o, zone.biome.id(), parent, used))
            .collect();
        // Things used earlier this session start in their end state.
        for p in &mut props {
            if p.done {
                Self::show_done(p);
            }
        }
        let water = WaterBody::all(zone, parent);
        // Each tide bell belongs to the nearest basin that moves.
        for p in &mut props {
            if let Kind::TideBell { basin } = &mut p.kind {
                let gap = |w: &WaterBody| (w.tide.area().center().x - p.pos.x).abs();
                *basin = water
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| !w.tide.is_still() && !w.tide.flood)
                    .min_by(|(_, a), (_, b)| gap(a).total_cmp(&gap(b)))
                    .map_or(usize::MAX, |(i, _)| i);
            }
        }
        let hollows = HollowBody::all(zone, parent);
        // Each plumb line and chime belongs to the nearest hollow (a line: if one is close by; a
        // chime: that turns).
        use crate::logic::weight;
        for p in &mut props {
            if let Kind::Plumb { hollow, chime } = &mut p.kind {
                *hollow = if *chime {
                    let gap = |h: &HollowBody| h.hollow.gap(p.pos);
                    hollows
                        .iter()
                        .enumerate()
                        .filter(|(_, h)| h.hollow.turns())
                        .min_by(|(_, a), (_, b)| gap(a).total_cmp(&gap(b)))
                        .map(|(i, _)| i)
                } else {
                    let all = hollows.iter().map(|h| &h.hollow);
                    weight::nearest(all, p.pos, weight::LINE_REACH)
                }
                .unwrap_or(usize::MAX);
            }
        }
        // Boats and drowned lights placed in a basin ride its surface.
        for p in &mut props {
            let Kind::Decor(name) = &p.kind else {
                continue;
            };
            let draft = match name.as_str() {
                "ferry_boat" => 9.0,
                "drowned_light" => -5.0,
                _ => continue,
            };
            let inside = |w: &WaterBody| {
                let a = w.tide.area();
                !w.tide.flood
                    && p.pos.x >= a.pos.x
                    && p.pos.x <= a.pos.x + a.size.x
                    && p.pos.y >= a.pos.y
                    && p.pos.y <= w.tide.floor_y + 1.0
            };
            if let Some(basin) = water.iter().position(inside) {
                // (In front of the water's fill, like the characters.)
                p.node.set_z_index(z::PROPS);
                p.kind = Kind::Afloat {
                    name: name.clone(),
                    basin,
                    draft,
                };
            }
        }
        Self {
            props,
            water,
            hollows,
            daylight: DaylightBody::new(zone, parent),
            pending_pulls: Vec::new(),
        }
    }

    /// Applies shared state from another player (`GameEvent::PropChanged`): a lever pulled or a
    /// gate opened in this zone. Returns true if it changed anything. Chests are never shared.
    pub fn set_shared(&mut self, id: &str, used: &mut HashSet<String>) -> bool {
        for p in &mut self.props {
            if p.id != id || p.done {
                continue;
            }
            match &p.kind {
                Kind::Lever { ch } => {
                    p.done = true;
                    used.insert(p.id.clone());
                    self.pending_pulls.push(*ch);
                    if let Some(s) = &mut p.sprite {
                        s.play("pull");
                    }
                    return true;
                }
                Kind::Gate { .. } => {
                    // The gate loop in `tick` animates it open (and reports `GateOpened`).
                    p.done = true;
                    return true;
                }
                _ => return false,
            }
        }
        false
    }

    fn make(
        o: &ZoneObject,
        biome: &'static str,
        parent: &mut Gd<Node2D>,
        used: &HashSet<String>,
    ) -> Option<Prop> {
        if let ObjKind::Prop(name) = &o.kind {
            let mut sprite = SheetSprite::new(PROPS_MANIFEST, name, "idle");
            let Some(sp) = &mut sprite else {
                godot_warn!("prop sheet `{name}` missing; {} has no visual", o.id);
                return None;
            };
            let mut node = Node2D::new_alloc();
            node.set_name(&o.id.replace('/', "_"));
            node.set_z_index(z::DECOR);
            node.set_position(gv(o.feet()));
            node.add_child(&sp.sprite);
            // (The giant's view and the afterlight's glue show how these stand.)
            if matches!(name.as_str(), "low_lamp" | "landing_winch" | "afterlight") {
                sp.sprite.set_visible(false);
            }
            parent.add_child(&node);
            return Some(Prop {
                id: o.id.clone(),
                pos: o.feet(),
                kind: if matches!(name.as_str(), "tide_bell" | "tide_gauge") {
                    Kind::TideBell { basin: usize::MAX }
                } else if matches!(name.as_str(), "plumb_line" | "turn_chime") {
                    Kind::Plumb {
                        hollow: usize::MAX,
                        chime: name == "turn_chime",
                    }
                } else {
                    Kind::Decor(name.clone())
                },
                sprite,
                outline: SpriteOutline::default(),
                node,
                done: false,
            });
        }
        let (key, anim) = sheet_for(&o.kind)?;
        let sheets = manifest(PROPS_MANIFEST);
        let key = match &o.kind {
            ObjKind::Gate(_)
            | ObjKind::Sign(_)
            | ObjKind::Waypoint
            | ObjKind::Shrine
            | ObjKind::Spikes { .. } => biome_sheet(key, biome, |k| sheets.contains_key(k)),
            _ => key.to_owned(),
        };
        let mut node = Node2D::new_alloc();
        node.set_name(&o.id.replace('/', "_"));
        node.set_z_index(z::PROPS);
        let mut pos = o.feet();
        let mut sprite = SheetSprite::new(PROPS_MANIFEST, &key, anim);
        if sprite.is_none() {
            godot_warn!("prop sheet `{key}` missing; {} has no visual", o.id);
        }
        if let (ObjKind::Merchant, Some(sp)) = (&o.kind, &mut sprite) {
            // Pell is a person, not furniture: lit like the other NPCs.
            sp.sprite.set_material(&super::fx::person_material());
        }
        if let Some(row) = surround_row(&o.kind, biome)
            && let Some(def) = sheets.get("door_surround")
            && def.animations.contains_key(row)
            && let Some(mut wall) = SheetSprite::new(PROPS_MANIFEST, "door_surround", row)
        {
            wall.sprite.set_z_index(z::DOOR_SURROUND - z::PROPS);
            node.add_child(&wall.sprite);
        }
        let def = sprite.as_ref().map(|s| s.def.clone());
        let anchor = def.as_ref().map(|d| d.anchor);
        let collision = def.as_ref().and_then(|d| d.rect("collision"));
        let kind = match &o.kind {
            ObjKind::Shrine => Kind::Shrine,
            ObjKind::Chest { .. } => Kind::Chest,
            ObjKind::Gate(t) => {
                let shape = rect_shape(
                    collision.unwrap_or([5.0, 5.0, 22.0, 42.0]),
                    anchor.unwrap_or([16.0, 47.0]),
                );
                let mut body = StaticBody2D::new_alloc();
                setup_body(&body);
                body.add_child(&shape);
                node.add_child(&body);
                Kind::Gate {
                    trigger: t.clone(),
                    shape,
                }
            }
            ObjKind::Lever => Kind::Lever { ch: o.ch },
            ObjKind::Pot => Kind::Breakable { anim: "pot_break" },
            ObjKind::Crate => Kind::Breakable {
                anim: "crate_break",
            },
            ObjKind::Spikes { ceiling } => {
                let r = collision.unwrap_or([0.0, 6.0, 16.0, 10.0]);
                let a = anchor.unwrap_or([8.0, 15.0]);
                let mut hit = Rect::new(r[0] - a[0], r[1] - a[1], r[2], r[3]);
                if *ceiling {
                    // Hang from the ceiling: flip the node; anchor on the cell's top edge.
                    pos.y -= TILE;
                    node.set_scale(Vector2::new(1.0, -1.0));
                    hit = Rect::new(hit.pos.x, -hit.pos.y - hit.size.y, hit.size.x, hit.size.y);
                }
                // Slightly forgiving hitbox.
                Kind::Spikes {
                    hitbox: Rect::new(
                        pos.x + hit.pos.x + 2.0,
                        pos.y + hit.pos.y + 2.0,
                        hit.size.x - 4.0,
                        hit.size.y - 2.0,
                    ),
                }
            }
            ObjKind::Platform { dx, dy, speed } => {
                let mut shape = rect_shape(
                    collision.unwrap_or([1.0, 3.0, 46.0, 6.0]),
                    anchor.unwrap_or([24.0, 3.0]),
                );
                shape.set_one_way_collision(true);
                let mut body = AnimatableBody2D::new_alloc();
                setup_body(&body);
                body.set_sync_to_physics(true);
                body.add_child(&shape);
                let delta = V2::new(dx * TILE, dy * TILE);
                let dist = delta.length().max(1.0);
                let period = f64::from(2.0 * dist / speed.max(1.0));
                body.set_position(gv(pos));
                if let Some(s) = &sprite {
                    body.add_child(&s.sprite);
                }
                node.add_child(&body);
                parent.add_child(&node);
                return Some(Prop {
                    id: o.id.clone(),
                    pos,
                    kind: Kind::Platform {
                        body,
                        start: pos,
                        delta,
                        period,
                    },
                    sprite,
                    outline: SpriteOutline::default(),
                    node,
                    done: false,
                });
            }
            ObjKind::Sign(text) => Kind::Sign(text.clone()),
            ObjKind::Merchant => Kind::Merchant,
            ObjKind::Station(st) => Kind::Station(*st),
            ObjKind::Waypoint => Kind::Waypoint,
            ObjKind::Vent {
                period,
                phase,
                height,
            } => {
                // The steam column: a 4-tile sheet stretched to the vent's height.
                let mut column = SheetSprite::new(PROPS_MANIFEST, "steam_column", "blast");
                if let Some(c) = &mut column {
                    c.sprite.set_scale(Vector2::new(1.0, height / 4.0));
                    c.sprite.set_visible(false);
                    c.sprite.set_z_index(1);
                    node.add_child(&c.sprite);
                }
                Kind::Vent {
                    period: f64::from(*period),
                    phase: f64::from(*phase),
                    height: *height,
                    column,
                    outline: Box::default(),
                    stage: 0,
                }
            }
            ObjKind::Gust { .. } | ObjKind::Updraft { .. } => {
                let current =
                    crate::logic::wind::current_of(o).expect("a gust or updraft is a current");
                let local = |v: V2| v - pos;
                if let ObjKind::Gust { dir, w, h, .. } = &o.kind {
                    // A few streaks scattered over the lane (additive, so they read in the dark).
                    let mut streaks = Vec::new();
                    let n = ((w * h) / 6.0).clamp(3.0, 18.0) as usize;
                    let tex = super::sheet_sprite::texture("res://assets/props/gust_streak.png");
                    for k in 0..n {
                        let Some(t) = &tex else { break };
                        let fx = ((k as f32 * 0.618_034) % 1.0) * current.area.size.x;
                        let fy = ((k as f32 * 0.414_214 + 0.3) % 1.0) * current.area.size.y;
                        let at = current.area.pos + V2::new(fx, fy);
                        let mut sp = Sprite2D::new_alloc();
                        sp.set_texture(t);
                        sp.set_material(&super::lighting::additive_material());
                        sp.set_flip_h(*dir < 0);
                        sp.set_position(gv(local(at)));
                        sp.set_z_index(2);
                        sp.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.0));
                        node.add_child(&sp);
                        streaks.push((sp, local(at)));
                    }
                    if let Some(sp) = &mut sprite {
                        sp.sprite.set_flip_h(*dir < 0);
                    }
                    Kind::Gust {
                        current,
                        streaks,
                        stage: crate::logic::wind::Stage::Calm,
                    }
                } else {
                    let h = current.area.size.y;
                    let mut column = SheetSprite::new(PROPS_MANIFEST, "updraft_column", "rise");
                    if let Some(c) = &mut column {
                        // A 4-tile sheet stretched to the column's height, from the grate up.
                        c.sprite.set_scale(Vector2::new(1.0, h / (4.0 * TILE)));
                        c.sprite.set_material(&super::lighting::additive_material());
                        c.sprite.set_position(Vector2::new(8.0, 0.0));
                        c.sprite.set_z_index(1);
                        node.add_child(&c.sprite);
                    }
                    // The grate's anchor is the middle of its first cell: it lies under the column as is.
                    Kind::Updraft {
                        current,
                        column,
                        stage: crate::logic::wind::Stage::Calm,
                    }
                }
            }
            ObjKind::Sounding => Kind::Sounding,
            ObjKind::TrialGate => Kind::TrialGate,
            ObjKind::TrialBell => Kind::TrialBell,
            ObjKind::Lodge(o) => Kind::Lodge(*o),
            ObjKind::Crumble => {
                let shape = rect_shape(
                    collision.unwrap_or([0.0, 0.0, 16.0, 6.0]),
                    anchor.unwrap_or([8.0, 0.0]),
                );
                let mut shape = shape;
                shape.set_one_way_collision(true);
                let mut body = StaticBody2D::new_alloc();
                setup_body(&body);
                body.add_child(&shape);
                node.add_child(&body);
                // A ledge sits on the top of its cell.
                pos.y -= TILE;
                Kind::Crumble {
                    body,
                    shape,
                    stage: CrumbleStage::Solid,
                    t: 0.0,
                }
            }
            ObjKind::Conveyor { speed } => {
                let shape = rect_shape(
                    collision.unwrap_or([0.0, 8.0, 16.0, 8.0]),
                    anchor.unwrap_or([8.0, 15.0]),
                );
                let mut body = StaticBody2D::new_alloc();
                setup_body(&body);
                // Moves whatever stands on it without moving itself.
                body.set_constant_linear_velocity(Vector2::new(*speed, 0.0));
                body.add_child(&shape);
                node.add_child(&body);
                if *speed < 0.0
                    && let Some(sp) = &mut sprite
                {
                    sp.sprite.set_flip_h(true);
                }
                Kind::Conveyor
            }
            _ => return None,
        };
        node.set_position(gv(pos));
        if let Some(s) = &mut sprite {
            node.add_child(&s.sprite);
        }
        parent.add_child(&node);
        let boss_gate = matches!(o.kind, ObjKind::Gate(GateTrigger::Boss));
        Some(Prop {
            // Boss arena gates start open (they seal while the fight runs); waypoints this
            // character lit before start lit.
            done: used.contains(&o.id) || boss_gate,
            id: o.id.clone(),
            pos,
            kind,
            sprite,
            outline: SpriteOutline::default(),
            node,
        })
    }

    /// Puts a prop straight into its end state (no animation), e.g. re-entering a zone.
    fn show_done(p: &mut Prop) {
        let end = match &mut p.kind {
            Kind::Shrine => "active",
            Kind::Waypoint => "lit",
            Kind::Chest => "open",
            Kind::Lever { .. } => "on",
            Kind::Gate { shape, .. } => {
                shape.set_deferred("disabled", &true.to_variant());
                "open"
            }
            _ => return,
        };
        if let Some(s) = &mut p.sprite {
            s.play(end);
        }
    }

    /// Boss arena gates: (id, feet).
    pub fn boss_gates(&self) -> Vec<(String, V2)> {
        self.props
            .iter()
            .filter(|p| {
                matches!(
                    p.kind,
                    Kind::Gate {
                        trigger: GateTrigger::Boss,
                        ..
                    }
                )
            })
            .map(|p| (p.id.clone(), p.pos))
            .collect()
    }

    /// The first boss arena gate while it is sealed: (id, feet).
    pub fn sealed_boss_gate(&self) -> Option<(String, V2)> {
        self.props
            .iter()
            .find(|p| {
                matches!(
                    p.kind,
                    Kind::Gate {
                        trigger: GateTrigger::Boss,
                        ..
                    }
                ) && !p.done
            })
            .map(|p| (p.id.clone(), p.pos))
    }

    /// The shut gate `feet` stand before, and what opens it.
    pub fn shut_gate_at(&self, feet: V2) -> Option<(V2, &GateTrigger)> {
        self.props.iter().find_map(|p| match &p.kind {
            Kind::Gate { trigger, .. } if !p.done => {
                let d = p.pos - feet;
                (d.x.abs() < 34.0 && d.y.abs() < 24.0).then_some((p.pos, trigger))
            }
            _ => None,
        })
    }

    /// Closed gates as rects (enemy projectiles stop at them like at a wall).
    pub fn closed_gate_rects(&self) -> Vec<Rect> {
        self.closed_gate_cells()
            .into_iter()
            .map(|(x, y)| Rect::new(x as f32 * TILE, y as f32 * TILE, TILE, TILE))
            .collect()
    }

    /// Where the prop called `id` stands.
    pub fn pos_of(&self, id: &str) -> Option<V2> {
        self.props.iter().find(|p| p.id == id).map(|p| p.pos)
    }

    pub fn is_boss_gate(&self, id: &str) -> bool {
        self.boss_gates().iter().any(|(g, _)| g == id)
    }

    /// A lock of a trial, which follows the run.
    pub fn is_trial_gate(&self, id: &str) -> bool {
        self.props.iter().any(|p| {
            let trial = matches!(
                p.kind,
                Kind::Gate {
                    trigger: GateTrigger::Trial(_),
                    ..
                }
            );
            trial && p.id == id
        })
    }

    /// Levers that are pulled and gates that are open for good (not a boss's, not a trial's).
    pub fn opened(&self) -> Vec<String> {
        let for_good = |p: &&Prop| match &p.kind {
            Kind::Lever { .. } => true,
            Kind::Gate { trigger, .. } => {
                !matches!(trigger, GateTrigger::Boss | GateTrigger::Trial(_))
            }
            _ => false,
        };
        let open = self.props.iter().filter(|p| p.done).filter(for_good);
        open.map(|p| p.id.clone()).collect()
    }

    /// Seals (`true`) or opens the boss arena gates. Returns true if anything changed.
    pub fn set_boss_gates(&mut self, sealed: bool) -> bool {
        let mut changed = false;
        for p in &mut self.props {
            let Kind::Gate {
                trigger: GateTrigger::Boss,
                shape,
            } = &mut p.kind
            else {
                continue;
            };
            if sealed == !p.done {
                continue;
            }
            changed = true;
            if sealed {
                p.done = false;
                shape.set_deferred("disabled", &false.to_variant());
                if let Some(s) = &mut p.sprite {
                    s.play("closed");
                }
            } else {
                // The gate loop in `tick` animates it open.
                p.done = true;
            }
        }
        changed
    }

    /// Lantern Trials: opens every `gate trial=<n>` whose bit `n` is set in `mask` (the run's
    /// shared state; the gate loop in `tick` animates it). Returns true if one started opening.
    pub fn set_trial_gates(&mut self, mask: u32) -> bool {
        let mut changed = false;
        for p in &mut self.props {
            if let Kind::Gate {
                trigger: GateTrigger::Trial(n),
                ..
            } = &p.kind
                && !p.done
                && mask & (1 << u32::from(*n).min(31)) != 0
            {
                p.done = true;
                changed = true;
            }
        }
        changed
    }

    /// Trial gates still shut (the plates stage checks that every one follows the locks).
    pub fn trial_gates_shut(&self) -> usize {
        self.props
            .iter()
            .filter(|p| {
                let trial = matches!(
                    p.kind,
                    Kind::Gate {
                        trigger: GateTrigger::Trial(_),
                        ..
                    }
                );
                trial && !p.done
            })
            .count()
    }

    /// Cells a closed gate fills (the player bot's planner treats them as rock).
    pub fn closed_gate_cells(&self) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for p in &self.props {
            if matches!(p.kind, Kind::Gate { .. }) && !p.done {
                let x = (p.pos.x / TILE).floor() as i32;
                let y = ((p.pos.y - 0.5) / TILE).floor() as i32;
                out.extend((0..3).map(|d| (x, y - d)));
            }
        }
        out
    }

    /// Something in `area` hurts whoever walks into it.
    pub fn spikes_in(&self, area: &Rect) -> bool {
        self.props
            .iter()
            .any(|p| matches!(&p.kind, Kind::Spikes { hitbox } if hitbox.intersects(area)))
    }

    /// Where hazards and moving floors are right now, for the debug view: (box, what, live).
    pub fn debug_boxes(&self, clock: f64, mut f: impl FnMut(Rect, &'static str, bool)) {
        use crate::logic::wind::Stage;
        for p in &self.props {
            let left = p.pos.x - TILE / 2.0;
            match &p.kind {
                Kind::Gate { .. } => f(Rect::from_feet(p.pos, 22.0, 42.0), "gate", !p.done),
                Kind::Spikes { hitbox } => f(*hitbox, "spikes", true),
                Kind::Vent {
                    period,
                    phase,
                    height,
                    ..
                } => f(
                    Rect::from_feet(p.pos, 12.0, *height * TILE),
                    "vent",
                    vent_stage(clock, *period, *phase) == 2,
                ),
                Kind::Crumble { stage, .. } => f(
                    Rect::new(left, p.pos.y, TILE, 6.0),
                    "crumble",
                    *stage != CrumbleStage::Gone,
                ),
                Kind::Conveyor => f(Rect::new(left, p.pos.y - 7.0, TILE, 8.0), "conveyor", true),
                Kind::Platform { body, .. } => {
                    let at = super::lv(body.get_global_position());
                    f(Rect::new(at.x - 23.0, at.y, 46.0, 6.0), "platform", true);
                }
                Kind::Gust { current, .. } => {
                    f(current.area, "gust", current.stage(clock) == Stage::Blowing);
                }
                Kind::Updraft { current, .. } => {
                    f(
                        current.area,
                        "updraft",
                        current.stage(clock) == Stage::Blowing,
                    );
                }
                _ => {}
            }
        }
        for h in &self.hollows {
            let (mut at, tilt) = (h.hollow.area, None);
            at.pos.x += 1.0;
            let heavy = h.hollow.weight(at.center().x, clock, tilt) > 1.0;
            f(h.hollow.area, if heavy { "heavy" } else { "light" }, heavy);
        }
        if let Some(d) = &self.daylight {
            for (i, l) in d.day.lights().iter().enumerate() {
                f(l.area_at(clock), "daylight", d.day.light_left(i) > 0.0);
            }
            for c in d.day.dust() {
                let at = Rect::new(c.cell.0 as f32 * TILE, c.cell.1 as f32 * TILE, TILE, 6.0);
                f(at, "dust", d.day.left(c) > 0.0);
            }
        }
    }

    /// Opened, pulled, broken or lit already? (By id; false for props without a state.)
    pub fn is_done(&self, id: &str) -> bool {
        self.props.iter().any(|p| p.id == id && p.done)
    }

    /// Feet of the Trial Gate / a trial bell, if the zone has one.
    pub fn trial_spot(&self, bell: bool) -> Option<V2> {
        self.props
            .iter()
            .find(|p| {
                if bell {
                    matches!(p.kind, Kind::TrialBell)
                } else {
                    matches!(p.kind, Kind::TrialGate)
                }
            })
            .map(|p| p.pos)
    }

    /// Applies a hazard someone else in the zone set off (`GameEvent::HazardTriggered`).
    pub fn trigger_shared_hazard(&mut self, id: &str) -> bool {
        for p in &mut self.props {
            if p.id == id
                && let Kind::Crumble { stage, t, .. } = &mut p.kind
                && *stage == CrumbleStage::Solid
            {
                *stage = CrumbleStage::Shaking;
                *t = CRUMBLE_SHAKE;
                if let Some(s) = &mut p.sprite {
                    s.play("shake");
                }
                return true;
            }
        }
        false
    }

    /// Props that give off light, for `nodes::lighting`: (index for [`Self::lit`], feet, kind).
    pub fn lights(&self) -> Vec<(usize, V2, PropLight)> {
        self.props
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let k = match &p.kind {
                    Kind::Shrine => PropLight::Shrine,
                    Kind::Waypoint => PropLight::Waypoint,
                    Kind::Station(Station::Forge) => PropLight::Forge,
                    Kind::Merchant
                    | Kind::TrialGate
                    | Kind::Lodge(
                        crate::logic::zone::LodgeObj::Cart | crate::logic::zone::LodgeObj::Door,
                    ) => PropLight::Merchant,
                    Kind::Station(Station::Market) => PropLight::Market,
                    Kind::Vent { .. } => PropLight::Vent,
                    Kind::Decor(name) if name == "furnace" => PropLight::Furnace,
                    Kind::Decor(name) if name == "crucible" => PropLight::Crucible,
                    Kind::Decor(name) if name == "harbour_lamp" => PropLight::HarbourLamp,
                    Kind::Decor(name) if name == "hung_lamp" => PropLight::HungLamp,
                    Kind::Decor(name) if name == "star_jar" => PropLight::StarJar,
                    Kind::Decor(name) | Kind::Afloat { name, .. } if name == "drowned_light" => {
                        PropLight::DrownedLight
                    }
                    _ => return None,
                };
                // (A floating light's glow is fixed at the mean water line.)
                let pos = match &p.kind {
                    Kind::Afloat { basin, .. } => self.water.get(*basin).map_or(p.pos, |w| {
                        let mean = (w.tide.low + w.tide.high) / 2.0;
                        V2::new(p.pos.x, w.tide.floor_y - mean)
                    }),
                    // (Its lantern hangs over the counter, right of the middle.)
                    Kind::Station(Station::Market) => p.pos + V2::new(16.0, 0.0),
                    _ => p.pos,
                };
                Some((i, pos, k))
            })
            .collect()
    }

    /// Whether prop `i` (from [`Self::lights`]) is in its activated state (lit waypoint,
    /// active shrine).
    pub fn lit(&self, i: usize) -> bool {
        self.props.get(i).is_some_and(|p| p.done)
    }

    /// Feet position of the zone's waypoint (id, pos, lit).
    pub fn waypoint(&self) -> Option<(&str, V2, bool)> {
        self.props
            .iter()
            .find(|p| matches!(p.kind, Kind::Waypoint))
            .map(|p| (p.id.as_str(), p.pos, p.done))
    }

    /// Centre of the conveyor belts (for their loop sound), if any.
    pub fn conveyor_centre(&self) -> Option<V2> {
        let belts: Vec<V2> = self
            .props
            .iter()
            .filter(|p| matches!(p.kind, Kind::Conveyor))
            .map(|p| p.pos)
            .collect();
        (!belts.is_empty()).then(|| {
            let sum = belts.iter().fold(V2::ZERO, |a, b| a + *b);
            sum * (1.0 / belts.len() as f32)
        })
    }

    /// The zone's air currents (gust lanes, updrafts) for the player's movement.
    pub fn air_at(&self, feet: V2, clock: f64) -> crate::logic::wind::AirCurrent {
        let mut a = crate::logic::wind::AirCurrent::default();
        for p in &self.props {
            if let Kind::Gust { current, .. } | Kind::Updraft { current, .. } = &p.kind {
                a.add(current.air_at(feet, clock));
            }
        }
        a
    }

    /// The water around `feet` (tides and the boss's flood) for the player's movement.
    pub fn water_at(&self, feet: V2, clock: f64, flood: f32) -> crate::logic::tide::Water {
        self.water
            .iter()
            .map(|w| w.water_at(feet, clock, flood))
            .fold(crate::logic::tide::Water::default(), |a, b| a.max(b))
    }

    /// How far the tide round `feet` has risen, 0 low .. 1 high (`None`: none turns there).
    pub fn tide_at(&self, feet: V2, clock: f64) -> Option<f32> {
        self.water.iter().find_map(|w| w.tide.risen_at(feet, clock))
    }

    /// How heavy a player at `feet` is (hollows, and a boss that tips its arena).
    pub fn weight_at(&self, feet: V2, clock: f64, tilt: Option<crate::logic::weight::Tilt>) -> f32 {
        let all = self.hollows.iter().map(|h| &h.hollow);
        crate::logic::weight::weight_at(all, feet, clock, tilt)
    }

    /// Does this zone have hollows? (A boss's doesn't count.)
    pub fn has_hollows(&self) -> bool {
        use crate::logic::weight::Pull;
        self.hollows.iter().any(|h| h.hollow.pull != Pull::Scale)
    }

    /// The zone's daylight, if it has any.
    pub fn daylight(&self) -> Option<&DaylightBody> {
        self.daylight.as_ref()
    }

    /// The zone says how wakelamp `id` stands. `false`: there is none of that name.
    pub fn lamp_hears(&mut self, id: &str, word: u8) -> bool {
        self.daylight.as_mut().is_some_and(|d| d.hears(id, word))
    }

    /// All the water there is just now: from x, to x, its surface, its bed.
    pub fn surfaces(&self, clock: f64, flood: f32) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.water
            .iter()
            .filter(move |w| w.tide.level(clock, flood) >= 1.0)
            .map(move |w| {
                let t = &w.tide;
                [t.x, t.x + t.w, t.surface_y(clock, flood), t.floor_y]
            })
    }

    /// Does this zone have any water? (Nothing to look up otherwise.)
    pub fn has_water(&self) -> bool {
        !self.water.is_empty()
    }

    /// Feet position of the Sounding well, if the zone has one.
    pub fn sounding(&self) -> Option<V2> {
        self.props
            .iter()
            .find(|p| matches!(p.kind, Kind::Sounding))
            .map(|p| p.pos)
    }

    /// Feet of the levers nobody pulled yet.
    pub fn levers_left(&self) -> impl Iterator<Item = V2> {
        self.props
            .iter()
            .filter(|p| matches!(p.kind, Kind::Lever { .. }) && !p.done)
            .map(|p| p.pos)
    }

    /// Ids of every lever in the zone.
    pub fn lever_ids(&self) -> impl Iterator<Item = &str> {
        self.props
            .iter()
            .filter(|p| matches!(p.kind, Kind::Lever { .. }))
            .map(|p| p.id.as_str())
    }

    /// Feet position of every chest (id, pos, opened).
    pub fn chests(&self) -> impl Iterator<Item = (&str, V2, bool)> {
        self.props
            .iter()
            .filter(|p| matches!(p.kind, Kind::Chest))
            .map(|p| (p.id.as_str(), p.pos, p.done))
    }

    /// Marks a chest open (animated) without interaction; returns false if it was already open.
    pub fn force_open_chest(&mut self, id: &str, used: &mut HashSet<String>) -> bool {
        for p in &mut self.props {
            if p.id == id && matches!(p.kind, Kind::Chest) && !p.done {
                p.done = true;
                used.insert(p.id.clone());
                if let Some(s) = &mut p.sprite {
                    s.play("opening");
                }
                return true;
            }
        }
        false
    }

    /// Every prop the player at `feet` could use with Up, for the interaction arbiter.
    pub fn interact_candidates(&self, feet: V2, out: &mut Vec<Candidate>) {
        for (i, p) in self.props.iter().enumerate() {
            let h = match &p.kind {
                Kind::Shrine
                | Kind::Waypoint
                | Kind::Merchant
                | Kind::Station(_)
                | Kind::Sounding
                | Kind::TrialGate
                | Kind::TrialBell
                | Kind::Lodge(_) => 40.0,
                Kind::Chest if !p.done => 24.0,
                Kind::Lever { .. } if !p.done => 24.0,
                Kind::Sign(_) => 24.0,
                _ => continue,
            };
            let c = Candidate::new(Source::Prop, i, p.pos, reach_of(&p.kind)).vertical(h, 8.0);
            if c.in_reach(feet) {
                out.push(c);
            }
        }
    }

    /// Advances every prop. Returns the events plus the interaction hint to show, if any.
    pub fn tick(&mut self, ctx: &mut PropCtx) -> (Vec<PropEvent>, Option<&'static str>) {
        let mut ev = Vec::new();
        let pb = ctx.player_box;
        let feet = ctx.player_feet;
        let within = |pos: V2, reach: f32, h: f32| {
            (pos.x - feet.x).abs() <= reach && feet.y > pos.y - h && feet.y < pos.y + 8.0
        };
        let near = |pos: V2, h: f32| within(pos, REACH, h);
        let mut prompt: Option<&'static str> = None;
        let mut pulled: Vec<char> = std::mem::take(&mut self.pending_pulls);
        let alive = ctx.player_alive;
        let blows = crate::logic::zone::Blows {
            swing: ctx.attack,
            shots: ctx.shots,
        };
        // Only the prop the interaction arbiter picked answers Up and shows its prompt.
        let target = ctx.target;
        let any_interact = ctx.interact;

        // Tides: the water follows the clock; a turn near the player rings its bell.
        for i in 0..self.water.len() {
            let w = &mut self.water[i];
            let Some(turn) = w.tick(ctx.clock, ctx.flood, feet, ctx.wide_view) else {
                continue;
            };
            let mut pos = w.voice(feet, ctx.clock, ctx.flood);
            if turn == Turn::Bell {
                for p in &self.props {
                    if matches!(p.kind, Kind::TideBell { basin } if basin == i) {
                        pos = p.pos + V2::new(0.0, -24.0);
                    }
                }
            }
            ev.push(PropEvent::Tide { turn, pos });
        }

        // Hollows: a turn near the player chimes first.
        for i in 0..self.hollows.len() {
            let h = &mut self.hollows[i];
            let Some(turn) = h.tick(ctx.clock, ctx.tilt, feet, ctx.wide_view) else {
                continue;
            };
            let mut pos = h.voice(feet);
            for p in &self.props {
                if matches!(p.kind, Kind::Plumb { hollow, chime: true } if hollow == i) {
                    pos = p.pos + V2::new(0.0, -20.0);
                }
            }
            ev.push(PropEvent::Hollow { turn, pos });
        }

        if let Some(d) = &mut self.daylight {
            use super::daylight::Turn;
            let mut struck = None;
            d.tick(
                ctx.dt,
                ctx.clock,
                feet,
                &blows,
                ctx.wide_view,
                |turn, pos| {
                    if let Turn::Struck(i) = turn {
                        struck = Some((i, pos));
                    } else {
                        ev.push(PropEvent::Daylight { turn, pos });
                    }
                },
            );
            if let Some((i, pos)) = struck {
                let id = d.day.lamps()[i].id.clone();
                ev.push(PropEvent::LampStruck { id, pos });
            }
        }

        for (idx, p) in self.props.iter_mut().enumerate() {
            let interact = any_interact && target == Some(idx);
            let focused = target == Some(idx);
            let mut my_prompt: Option<&'static str> = None;
            if let Some(s) = &mut p.sprite {
                s.advance(ctx.dt);
            }
            match &mut p.kind {
                Kind::Shrine => {
                    if alive && near(p.pos, 40.0) {
                        if !p.done {
                            p.done = true;
                            ctx.used.insert(p.id.clone());
                            if let Some(s) = &mut p.sprite {
                                s.play("active");
                            }
                            ev.push(PropEvent::ShrineActivated {
                                id: p.id.clone(),
                                pos: p.pos,
                            });
                        }
                        my_prompt = Some("Up: rest at shrine");
                        if interact {
                            ev.push(PropEvent::ShrineUsed {
                                id: p.id.clone(),
                                pos: p.pos,
                            });
                        }
                    }
                }
                Kind::Chest => {
                    if alive && !p.done && near(p.pos, 24.0) {
                        my_prompt = Some("Up: open chest");
                        if interact || ctx.auto_open {
                            p.done = true;
                            ctx.used.insert(p.id.clone());
                            if let Some(s) = &mut p.sprite {
                                s.play("opening");
                            }
                            ev.push(PropEvent::ChestOpened {
                                id: p.id.clone(),
                                pos: p.pos,
                            });
                        }
                    }
                    if let Some(s) = &mut p.sprite
                        && s.anim() == "opening"
                        && s.finished()
                    {
                        s.play("open");
                    }
                }
                Kind::Lever { ch } => {
                    let close = alive && near(p.pos, 24.0);
                    let struck = blows.pulls(&Rect::from_feet(p.pos, 12.0, 14.0));
                    if !p.done && close {
                        my_prompt = Some("Up: pull lever");
                    }
                    if !p.done && ((interact && close) || struck) {
                        p.done = true;
                        ctx.used.insert(p.id.clone());
                        pulled.push(*ch);
                        if let Some(s) = &mut p.sprite {
                            s.play("pull");
                        }
                        ev.push(PropEvent::LeverPulled { id: p.id.clone() });
                    }
                    if let Some(s) = &mut p.sprite
                        && s.anim() == "pull"
                        && s.finished()
                    {
                        s.play("on");
                    }
                }
                // (The zone says when one opens; a lever's opens below.)
                Kind::Gate { .. } => {}
                Kind::Breakable { anim } => {
                    let body = Rect::from_feet(p.pos, 14.0, 16.0);
                    if !p.done && blows.breaks(&body) {
                        p.done = true;
                        if let Some(s) = &mut p.sprite {
                            s.play(anim);
                        }
                        ev.push(PropEvent::Broken {
                            id: p.id.clone(),
                            pos: p.pos,
                        });
                    }
                    if p.done && p.sprite.as_ref().is_none_or(SheetSprite::finished) {
                        p.node.set_visible(false);
                    }
                }
                Kind::Spikes { hitbox } => {
                    if let Some(s) = &p.sprite {
                        p.outline.follow(&s.sprite, super::prefs::outline_hazards());
                    }
                    if alive && hitbox.intersects(&pb) {
                        ev.push(PropEvent::Hazard {
                            damage: SPIKE_DAMAGE,
                            from_x: p.pos.x,
                        });
                    }
                }
                Kind::Platform {
                    body,
                    start,
                    delta,
                    period,
                } => {
                    let pos = platform_at(*start, *delta, *period, ctx.clock);
                    body.set_position(gv(pos).round());
                    p.pos = pos;
                }
                Kind::Waypoint => {
                    if alive && near(p.pos, 40.0) {
                        if !p.done {
                            p.done = true;
                            ctx.used.insert(p.id.clone());
                            if let Some(s) = &mut p.sprite {
                                s.play("lit");
                            }
                        }
                        ev.push(PropEvent::WaypointTouched {
                            id: p.id.clone(),
                            pos: p.pos,
                        });
                        my_prompt = Some("Up: use the waypoint (rest / travel)");
                        if interact {
                            ev.push(PropEvent::WaypointUsed {
                                id: p.id.clone(),
                                pos: p.pos,
                            });
                        }
                    }
                }
                Kind::Vent {
                    period,
                    phase,
                    height,
                    column,
                    outline,
                    stage,
                } => {
                    let now = vent_stage(ctx.clock, *period, *phase);
                    if now != *stage {
                        *stage = now;
                        if let Some(s) = &mut p.sprite {
                            s.play(match now {
                                2 => "blast",
                                1 => "warn",
                                _ => "idle",
                            });
                        }
                        if let Some(c) = column {
                            c.sprite.set_visible(now == 2);
                            c.play("blast");
                        }
                        let near_player = (p.pos - feet).length() < 360.0;
                        if near_player && now > 0 {
                            ev.push(PropEvent::HazardSound {
                                event: if now == 2 {
                                    "hazard_steam_vent"
                                } else {
                                    "hazard_vent_warning"
                                },
                                pos: p.pos,
                            });
                        }
                    }
                    let line = super::prefs::outline_hazards();
                    if let Some(c) = column {
                        c.advance(ctx.dt);
                        outline.follow(&c.sprite, line);
                    }
                    if let Some(s) = &p.sprite {
                        p.outline.follow(&s.sprite, line);
                    }
                    let col = Rect::new(
                        p.pos.x - 6.0,
                        p.pos.y - *height * TILE,
                        12.0,
                        *height * TILE,
                    );
                    if now == 2 && alive && col.intersects(&pb) {
                        ev.push(PropEvent::Scald {
                            damage: VENT_DAMAGE,
                            pos: p.pos,
                        });
                    }
                }
                Kind::Gust {
                    current,
                    streaks,
                    stage,
                } => {
                    use crate::logic::wind::{CurrentKind, Stage};
                    let now = current.stage(ctx.clock);
                    if now != *stage {
                        *stage = now;
                        if let Some(s) = &mut p.sprite {
                            s.play(match now {
                                Stage::Blowing => "blow",
                                Stage::Warn => "warn",
                                Stage::Calm => "idle",
                            });
                        }
                        let near_player = (current.area.center() - feet).length() < 400.0;
                        if near_player && now != Stage::Calm {
                            ev.push(PropEvent::HazardSound {
                                event: if now == Stage::Blowing {
                                    "hazard_gust"
                                } else {
                                    "hazard_gust_warning"
                                },
                                pos: current.area.center(),
                            });
                        }
                    }
                    let dir = match current.kind {
                        CurrentKind::Gust { dir, .. } => dir,
                        _ => 1.0,
                    };
                    // (Calm: the streaks still point the way, but creep.)
                    let calm = super::prefs::flash_scale() <= 0.0;
                    let (alpha, speed) = match now {
                        Stage::Blowing if calm => (0.6, 30.0),
                        Stage::Warn if calm => (0.3, 12.0),
                        Stage::Blowing => (0.85, 260.0),
                        Stage::Warn => {
                            let blink = 0.35 + 0.25 * (ctx.clock * 18.0).sin().abs() as f32;
                            (super::prefs::steady_fast(blink, 0.5), 40.0)
                        }
                        Stage::Calm => (0.0, 0.0),
                    };
                    let w = current.area.size.x;
                    let x0 = current.area.pos.x - p.pos.x;
                    for (k, (sp, home)) in streaks.iter_mut().enumerate() {
                        let drift = ((ctx.clock * speed + k as f64 * 37.0)
                            .rem_euclid(f64::from(w.max(16.0))))
                            as f32;
                        let x = x0 + (home.x - x0 + dir * drift).rem_euclid(w.max(16.0));
                        sp.set_position(Vector2::new(x, home.y));
                        sp.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, alpha));
                    }
                }
                Kind::Updraft {
                    current,
                    column,
                    stage,
                } => {
                    use crate::logic::wind::Stage;
                    let now = current.stage(ctx.clock);
                    if now != *stage {
                        *stage = now;
                        if let Some(s) = &mut p.sprite {
                            s.play(if now == Stage::Calm { "idle" } else { "on" });
                        }
                    }
                    if let Some(c) = column {
                        c.advance(ctx.dt);
                        let a = match now {
                            Stage::Blowing => 0.75,
                            Stage::Warn => super::prefs::steady_fast(
                                0.25 + 0.3 * (ctx.clock * 14.0).sin().abs() as f32,
                                0.4,
                            ),
                            Stage::Calm => 0.05,
                        };
                        c.sprite.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
                    }
                }
                Kind::Afloat { basin, draft, .. } => {
                    if let Some(w) = self.water.get(*basin) {
                        let y = (w.tide.surface_y(ctx.clock, ctx.flood) + *draft).round();
                        if y != p.pos.y {
                            p.pos.y = y;
                            p.node.set_position(gv(p.pos));
                        }
                    }
                }
                Kind::TideBell { basin } => {
                    // The bell rings from the turn until the water has risen; a gauge's lamp
                    // stands low, climbs and stands high with it.
                    use crate::logic::tide::Stage;
                    let stage = self
                        .water
                        .get(*basin)
                        .map_or(Stage::Still, |w| w.tide.stage(ctx.clock));
                    let want = match stage {
                        Stage::Turning | Stage::Rising => ["ring", "turning"],
                        Stage::High => ["idle", "high"],
                        _ => ["idle", "low"],
                    };
                    if let Some(s) = &mut p.sprite
                        && let Some(a) = want.into_iter().find(|a| s.has_anim(a))
                    {
                        s.play(a);
                    }
                }
                Kind::Plumb { hollow, chime } => {
                    use crate::logic::weight::Stage;
                    let stage = self
                        .hollows
                        .get(*hollow)
                        .map(|h| h.hollow.stage_at(p.pos.x, ctx.clock, ctx.tilt));
                    let warn = matches!(stage, Some(Stage::LightWarn | Stage::HeavyWarn));
                    let want = match (*chime, stage) {
                        (true, _) if warn => "ring",
                        (true, _) => "idle",
                        (false, _) if warn => "turning",
                        (false, Some(Stage::Light)) => "light",
                        (false, _) => "heavy",
                    };
                    if let Some(s) = &mut p.sprite {
                        s.play(want);
                    }
                }
                Kind::Sounding => {
                    if alive && near(p.pos, 40.0) {
                        my_prompt = Some("Up: descend into the Sounding");
                        if interact {
                            ev.push(PropEvent::SoundingUsed { pos: p.pos });
                        }
                    }
                }
                Kind::TrialGate => {
                    if alive && near(p.pos, 40.0) {
                        my_prompt = Some("Up: open the Trial Gate (Lantern Trials)");
                        if interact {
                            ev.push(PropEvent::TrialGateUsed { pos: p.pos });
                        }
                    }
                }
                Kind::TrialBell => {
                    if alive && near(p.pos, 40.0) {
                        my_prompt = Some("Up: ring the trial bell");
                        if interact {
                            ev.push(PropEvent::TrialBellUsed { pos: p.pos });
                        }
                    }
                }
                Kind::Lodge(o) => {
                    use crate::logic::zone::LodgeObj;
                    if alive && near(p.pos, 40.0) {
                        my_prompt = Some(match o {
                            LodgeObj::Door => "Up: open the lodging door (your room, or visit)",
                            LodgeObj::Exit => "Up: leave by the door (to Lanternrest)",
                            LodgeObj::Cart => "Up: buy at Bram's furnishing cart",
                            LodgeObj::Ledger => "Up: open the room ledger",
                        });
                        if interact {
                            ev.push(PropEvent::LodgeUsed {
                                obj: *o,
                                pos: p.pos,
                            });
                        }
                    }
                }
                Kind::Crumble {
                    body,
                    shape,
                    stage,
                    t,
                } => {
                    let on_it =
                        alive && (feet.x - p.pos.x).abs() < 11.0 && (feet.y - p.pos.y).abs() < 2.5;
                    match stage {
                        CrumbleStage::Solid => {
                            if on_it {
                                *stage = CrumbleStage::Shaking;
                                *t = CRUMBLE_SHAKE;
                                if let Some(s) = &mut p.sprite {
                                    s.play("shake");
                                }
                                ev.push(PropEvent::HazardTriggered { id: p.id.clone() });
                            }
                        }
                        CrumbleStage::Shaking => {
                            *t -= ctx.dt;
                            let side = if (*t * 40.0).sin() > 0.0 { 1.0 } else { -1.0 };
                            let jitter = super::prefs::still(side, 0.0);
                            p.node.set_position(gv(V2::new(p.pos.x + jitter, p.pos.y)));
                            if *t <= 0.0 {
                                *stage = CrumbleStage::Gone;
                                *t = CRUMBLE_GONE;
                                shape.set_deferred("disabled", &true.to_variant());
                                p.node.set_position(gv(p.pos));
                                if let Some(s) = &mut p.sprite {
                                    s.play("fall");
                                }
                                ev.push(PropEvent::HazardSound {
                                    event: "hazard_crumble",
                                    pos: p.pos,
                                });
                            }
                        }
                        CrumbleStage::Gone => {
                            *t -= ctx.dt;
                            if *t <= 0.0 {
                                *stage = CrumbleStage::Reforming;
                                *t = CRUMBLE_REFORM;
                                if let Some(s) = &mut p.sprite {
                                    s.play("reform");
                                }
                            }
                        }
                        CrumbleStage::Reforming => {
                            *t -= ctx.dt;
                            if *t <= 0.0 {
                                *stage = CrumbleStage::Solid;
                                shape.set_deferred("disabled", &false.to_variant());
                                if let Some(s) = &mut p.sprite {
                                    s.play("solid");
                                }
                            }
                        }
                    }
                    let _ = body;
                }
                Kind::Conveyor | Kind::Decor(_) => {}
                Kind::Sign(text) => {
                    if alive && near(p.pos, 24.0) {
                        my_prompt = Some("Up: read sign");
                        if interact {
                            ev.push(PropEvent::ReadSign(text.clone()));
                        }
                    }
                }
                Kind::Merchant => {
                    if alive && near(p.pos, 40.0) {
                        my_prompt = Some("Up: trade at the stall");
                        if interact {
                            ev.push(PropEvent::MerchantTalk { pos: p.pos });
                        }
                    }
                }
                Kind::Station(st) => {
                    let close = alive && within(p.pos, station_reach(*st), 40.0);
                    if close {
                        my_prompt = Some(match st {
                            Station::Forge => "Up: use the forge",
                            Station::Stash => "Up: open your stash",
                            Station::Board => "Up: read the bounty board",
                            Station::Mirror => "Up: dress up at the mirror",
                            Station::Market => "Up: trade at the market",
                            Station::Chest => "Up: open the friends' chest",
                        });
                        if interact {
                            ev.push(PropEvent::StationUse {
                                station: *st,
                                pos: p.pos,
                            });
                        }
                    }
                    // The lid of the stash and of the friends' chest stands open while you're at it.
                    if matches!(st, Station::Stash | Station::Chest)
                        && let Some(s) = &mut p.sprite
                    {
                        let want = if close { "open" } else { "closed" };
                        if s.anim() != want {
                            s.play(want);
                        }
                    }
                }
            }
            if focused && my_prompt.is_some() {
                prompt = my_prompt;
            }
        }

        // Levers open their gates; gates that just became open animate.
        for p in &mut self.props {
            if let Kind::Gate { trigger, shape } = &mut p.kind {
                if matches!(trigger, GateTrigger::Lever(c) if pulled.contains(c)) {
                    p.done = true;
                }
                let anim = p.sprite.as_ref().map_or("closed", |s| s.anim());
                if p.done && anim == "closed" {
                    shape.set_deferred("disabled", &true.to_variant());
                    ctx.used.insert(p.id.clone());
                    if let Some(s) = &mut p.sprite {
                        s.play("opening");
                    }
                    ev.push(PropEvent::GateOpened { id: p.id.clone() });
                } else if p.done
                    && let Some(s) = &mut p.sprite
                    && s.anim() == "opening"
                    && s.finished()
                {
                    s.play("open");
                }
            }
        }
        (ev, prompt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::sheet::parse_manifest;
    use crate::logic::zone::{Biome, LodgeObj};

    #[test]
    fn a_prop_takes_its_biomes_sheet_or_the_plain_one() {
        let has = |k: &str| ["gate", "gate_crystal"].contains(&k);
        assert_eq!(biome_sheet("gate", "crystal", has), "gate_crystal");
        assert_eq!(biome_sheet("gate", "ruins", has), "gate");
        assert_eq!(biome_sheet("gate", "a_new_biome", has), "gate");
    }

    #[test]
    fn a_keeper_stands_in_reach_of_the_station_they_are_talked_to_through() {
        use crate::logic::quests::data::{OpenScreen, quests};
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let w = crate::logic::world::WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        let hub = w.zone("hub").unwrap();
        let mut seen = 0;
        for o in &hub.objects {
            let ObjKind::Npc(id) = &o.kind else { continue };
            let st = match quests().npc(id).unwrap().station {
                Some(OpenScreen::Forge) => Station::Forge,
                Some(OpenScreen::Stash) => Station::Stash,
                Some(OpenScreen::Board) => Station::Board,
                Some(
                    OpenScreen::Shop
                    | OpenScreen::Instruments
                    | OpenScreen::Rack
                    | OpenScreen::Haul,
                )
                | None => {
                    continue;
                }
            };
            let at = hub.objects.iter().find(|s| s.kind == ObjKind::Station(st));
            let gap = (at.unwrap().feet().x - o.feet().x).abs();
            assert!(
                gap <= station_reach(st),
                "{id}: {gap} px from their station"
            );
            seen += 1;
        }
        assert_eq!(seen, 3);
    }

    #[test]
    fn nothing_else_answers_up_where_the_market_and_the_friends_chest_do() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let w = crate::logic::world::WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        let hub = w.zone("hub").unwrap();
        for st in [Station::Market, Station::Chest] {
            let is = |o: &&crate::logic::zone::ZoneObject| o.kind == ObjKind::Station(st);
            let at = hub.objects.iter().find(is).unwrap().feet();
            for o in hub.objects.iter().filter(|o| !is(o)) {
                if matches!(
                    o.kind,
                    ObjKind::Pot | ObjKind::Crate | ObjKind::Deco(_) | ObjKind::Prop(_)
                ) {
                    continue;
                }
                // Up reaches at most 40 px to either side, 24 px above a target and 8 px below it.
                let gap = o.feet() - at;
                assert!(
                    gap.x.abs() > 80.0 || gap.y.abs() > 32.0,
                    "{} is in the way of the {}",
                    o.id,
                    st.id()
                );
            }
        }
    }

    #[test]
    fn shipped_signposts_waypoints_and_shrines_share_one_layout() {
        let text = include_str!("../../../../godot/assets/props/props.json");
        let (sheets, _) = parse_manifest(text).unwrap();
        let marks = [
            ObjKind::Sign(String::new()),
            ObjKind::Waypoint,
            ObjKind::Shrine,
        ];
        for (name, rest) in marks.iter().map(|k| sheet_for(k).unwrap()) {
            let plain = &sheets[name];
            assert!(plain.animations.contains_key(rest));
            for biome in Biome::ALL {
                let key = biome_sheet(name, biome.id(), |k| sheets.contains_key(k));
                assert_eq!(key == name, biome == Biome::Ruins, "{key}");
                let own = &sheets[key.as_str()];
                assert_eq!((own.cell, own.anchor), (plain.cell, plain.anchor));
                assert_eq!(own.rect("collision"), plain.rect("collision"));
                assert_eq!(own.animations.len(), plain.animations.len());
                for (anim, a) in &plain.animations {
                    let b = &own.animations[anim];
                    assert_eq!((a.row, a.frames, a.fps), (b.row, b.frames, b.fps));
                }
            }
        }
    }

    #[test]
    fn shipped_gates_share_one_layout_and_doors_have_a_wall() {
        let text = include_str!("../../../../godot/assets/props/props.json");
        let (sheets, _) = parse_manifest(text).unwrap();
        let plain = &sheets["gate"];
        for biome in Biome::ALL {
            let g = &sheets[biome_sheet("gate", biome.id(), |k| sheets.contains_key(k)).as_str()];
            assert_eq!((g.cell, g.anchor), (plain.cell, plain.anchor));
            assert_eq!(g.rect("collision"), plain.rect("collision"));
        }
        let rows = &sheets["door_surround"].animations;
        assert!(sheets.contains_key("gate_tide") && rows.contains_key("tide"));
        for kind in [ObjKind::TrialGate, ObjKind::Lodge(LodgeObj::Door)] {
            assert!(rows.contains_key(surround_row(&kind, "ruins").unwrap()));
        }
        let gate = ObjKind::Gate(GateTrigger::Clear);
        assert!(rows.contains_key(surround_row(&gate, "ruins").unwrap()));
        assert_eq!(surround_row(&ObjKind::Lodge(LodgeObj::Exit), "ruins"), None);
        assert_eq!(surround_row(&ObjKind::Lever, "ruins"), None);
    }
}
