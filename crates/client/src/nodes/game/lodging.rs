//! Lodgings in play (rules: `logic/lodging`; design: docs/LODGINGS.md).
//!
//! - **The door** in Lanternrest opens a list: your own lodging, and the lodging of every other
//!   player in the world. Visiting knocks first (`LodgingMsg::Knock` to the owner, wherever they
//!   are); the owner's client answers with the layout (`Layout`) or a refusal (the door is closed
//!   or open to party members only), and the visitor travels in. Travelling to a player who is
//!   in a lodging (Party window) knocks on arrival the same way.
//! - **A room** is an instanced zone, `lodge-<owner id>`, built on demand from
//!   `levels/lodgings/lodge.zone` ([`Game::lodging_ensure`]). Its furnishings are drawn from the
//!   layout: the owner's own save, or for a visitor the owner's last `Layout` (validated,
//!   `logic::lodging::wire`). The owner is the authority: arrivals get the layout, every change
//!   in edit mode goes to the room (at most every `wire::SEND_EVERY`). When the owner leaves or
//!   drops, visitors keep the last layout, read-only, until they leave.
//! - **The ledger** (owner): decorate, wall / floor / lighting / music box / door settings, the
//!   guest book, the trophies; (visitors): sign the guest book, admire the room, read the
//!   trophies. **Pieces** with a function answer Up (seats, the mirror, the mannequin, racks,
//!   the music box, the stash chest, instruments on their stands).
//! - Edit mode is `game/lodging_edit.rs`, test hooks `game/lodging_test.rs`.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{ClientMsg, GameEvent, LodgingLayout, LodgingMsg, PlayerId};
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    AtlasTexture, Button, CanvasLayer, Control, Label, LineEdit, Node2D, PanelContainer,
    ScrollContainer, Sprite2D, Texture2D, VBoxContainer,
};
use godot::prelude::*;

use super::travel::{Arrival, MenuOpt};
use super::{Game, Session};
use crate::logic::lodging::catalog::{self, Func, FurnDef, MOODS, MUSIC, Mount, catalog};
use crate::logic::lodging::{self as lg, guest, trophies, wire};
use crate::logic::math::V2;
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::{audio, theme};

/// Room geometry (px, see `levels/lodgings/lodge.zone`): the grid's left edge, the floor line.
pub(super) const ORIGIN_X: f32 = 32.0;
pub(super) const FLOOR_Y: f32 = 304.0;
pub(super) const CELL: f32 = 8.0;
/// The trophy board (top-left, px) and where you stand to read it.
const BOARD_AT: Vector2 = Vector2::new(48.0, 88.0);
const BOARD_FEET: V2 = V2::new(112.0, FLOOR_Y);
const PLAQUE_COLS: usize = 7;
/// A knock not answered within this long gives up.
const KNOCK_WAIT: f32 = 6.0;
/// Rule-based furnishings are checked this often.
const CLAIM_EVERY: f32 = 2.0;

/// Bottom-left pixel of grid cell (x, y).
pub(super) fn cell_px(x: f32, y: f32) -> V2 {
    V2::new(ORIGIN_X + CELL * x, FLOOR_Y - CELL * y)
}

/// The grid cell under world point `p` (may be outside the grid).
pub(super) fn px_cell(p: V2) -> (i32, i32) {
    (
        ((p.x - ORIGIN_X) / CELL).floor() as i32,
        ((FLOOR_Y - p.y) / CELL).floor() as i32,
    )
}

/// What a lodging menu choice does (`MenuOpt::Lodge`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum LodgeAct {
    EnterMine,
    Visit(PlayerId, String),
    Decorate,
    Wall,
    Floor,
    Mood,
    MusicMenu,
    Music(u8),
    Door,
    Book,
    Trophies,
    Sign,
    Admire,
    Outfit(usize, Option<usize>),
    Display(usize, u16),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Here {
    pub owner: u32,
    pub mine: bool,
}

struct Knock {
    owner: PlayerId,
    name: String,
    t: f32,
}

/// Something in the room that answers Up.
#[derive(Clone, Copy)]
enum Spot {
    Board,
    Piece(usize),
}

struct Visuals {
    root: Gd<Node2D>,
    rigs: Vec<Gd<AppearanceRig>>,
    /// The companion asleep on its bed: the sprite and its species' row.
    nap: Option<(Gd<Sprite2D>, i32)>,
}

/// One of the lodging windows (vendor, trophies, guest book): rows of buttons, a detail line.
pub(super) struct Window {
    pub root: Gd<Control>,
    rows: Vec<(String, WinAct, String)>,
    buttons: Vec<Gd<Button>>,
    detail: Option<Gd<Label>>,
    pub sel: usize,
    pub kind: WinKind,
    input: Option<Gd<LineEdit>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WinKind {
    Vendor,
    Trophies,
    Book,
    Sign,
}

#[derive(Clone, Debug, PartialEq)]
enum WinAct {
    Buy(String),
    BuySeals(String),
    ClearBook,
    Say(String),
    SendTyped,
    Close,
    Info,
}

pub(super) struct LodgingSession {
    pub here: Option<Here>,
    /// What the room shows (ours from the save; a visitor's from the owner's layout).
    pub shown: Option<wire::Shown>,
    visuals: Option<Visuals>,
    spots: Vec<(Spot, V2, f32)>,
    /// Owner: the layout changed and the room hasn't been told yet.
    pub dirty: bool,
    send_t: f32,
    /// The last layout heard from each owner (a knock's answer), by player id.
    pub(super) heard: BTreeMap<u32, LodgingLayout>,
    knock: Option<Knock>,
    /// Players who shared a zone with us this session ("party only" doors).
    pub met: BTreeSet<PlayerId>,
    /// Visitors we let in by a knock (the arrival check doesn't refuse them).
    admitted: BTreeSet<PlayerId>,
    /// A layout waiting to be shown (applied once per tick: changes coalesce).
    pending: Option<(PlayerId, LodgingLayout)>,
    /// The owner of the room we visit was seen gone (logged once).
    owner_gone: bool,
    /// The name of the owner of the room we visit (to know them again after a reconnect,
    /// which gives them a new player id and so a new room id).
    owner_name: Option<String>,
    /// A returned owner (new id) we already knocked on to follow them to their room.
    followed: Option<PlayerId>,
    pub edit: Option<super::lodging_edit::Edit>,
    pub window: Option<Window>,
    pub layer: Gd<CanvasLayer>,
    /// Up prompt for the room's pieces (the HUD shows it).
    pub prompt: Option<String>,
    music: Option<String>,
    claim_t: f32,
    /// Seconds the owner of the room we're in has been out of it.
    away_t: f32,
    pub bot: super::lodging_test::LodgeBot,
    /// Last layout hash shown (logs).
    pub hash: u64,
}

impl LodgingSession {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(12);
        layer.set_name("LodgingLayer");
        parent.add_child(&layer);
        Self {
            here: None,
            shown: None,
            visuals: None,
            spots: Vec::new(),
            dirty: false,
            send_t: 0.0,
            heard: BTreeMap::new(),
            knock: None,
            met: BTreeSet::new(),
            admitted: BTreeSet::new(),
            pending: None,
            owner_gone: false,
            owner_name: None,
            followed: None,
            edit: None,
            window: None,
            layer,
            prompt: None,
            music: None,
            claim_t: 0.0,
            away_t: 0.0,
            bot: super::lodging_test::LodgeBot::from_args(),
            hash: 0,
        }
    }

    /// Edit mode or a lodging window takes the input (no walking, no Up).
    pub fn captures_input(&self) -> bool {
        self.edit.is_some() || self.window.is_some()
    }

    /// Where the camera looks while editing (the cursor).
    pub fn camera_focus(&self) -> Option<V2> {
        self.edit.as_ref().map(|e| e.focus())
    }

    /// The room's lighting mood (None outside a lodging).
    pub fn mood(&self) -> Option<u8> {
        self.here?;
        self.shown.as_ref().map(|s| s.room.mood)
    }

    pub fn in_own(&self) -> bool {
        self.here.is_some_and(|h| h.mine)
    }

    /// Which lodging window is open (the UI tour).
    pub fn window_kind(&self) -> Option<WinKind> {
        self.window.as_ref().map(|w| w.kind)
    }

    pub fn close_window(&mut self) {
        if let Some(mut w) = self.window.take() {
            w.root.queue_free();
        }
    }
}

thread_local! {
    static BASE: std::cell::RefCell<Option<crate::logic::zone::ZoneDef>> =
        const { std::cell::RefCell::new(None) };
}

/// A texture of the lodging art (Godot's resource cache keeps it; nothing is held here, so
/// nothing outlives the engine at exit).
pub(super) fn tex(path: &'static str) -> Option<Gd<Texture2D>> {
    godot::tools::try_load::<Texture2D>(path).ok()
}

/// The atlas region of a furnishing, as a texture (palette buttons, the vendor).
pub(super) fn piece_icon(key: &str) -> Option<Gd<AtlasTexture>> {
    let d = catalog().get(key)?;
    let atlas = tex("res://assets/lodgings/furnishings.png")?;
    let mut a = AtlasTexture::new_gd();
    a.set_atlas(&atlas);
    let [x, y, w, h] = d.atlas;
    a.set_region(Rect2::new(
        Vector2::new(f32::from(x), f32::from(y)),
        Vector2::new(f32::from(w), f32::from(h)),
    ));
    Some(a)
}

/// A lodging zone built from the base room (None if `zone` isn't one).
pub(super) fn build_zone(zone: &str) -> Option<crate::logic::zone::ZoneDef> {
    lg::owner_of(zone)?;
    let base = BASE.with(|b| b.borrow().clone()).or_else(|| {
        let path = format!("{}/{}.zone", lg::LEVELS_DIR, lg::BASE_ZONE);
        let text = godot::classes::FileAccess::get_file_as_string(&path).to_string();
        match crate::logic::zone::ZoneDef::parse(&text) {
            Ok(z) => {
                BASE.with(|b| *b.borrow_mut() = Some(z.clone()));
                Some(z)
            }
            Err(e) => {
                godot_error!("[lodge] room {path}: {e}");
                None
            }
        }
    })?;
    let mut z = base;
    z.id = zone.to_owned();
    // Object ids carry the zone id (shared prop state is per zone).
    for o in &mut z.objects {
        if let Some(rest) = o.id.strip_prefix(lg::BASE_ZONE) {
            o.id = format!("{zone}{rest}");
        }
    }
    Some(z)
}

/// A player's name (the world roster knows players in other zones too).
fn name_of(s: &Session, id: PlayerId) -> String {
    s.zone
        .party
        .get(&id)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| s.remote_name(id))
}

/// A stable hash of what a room shows (the smoke tests compare owner and visitors).
pub(super) fn room_hash(r: &crate::logic::lodging::layout::Room) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{r:?}").hash(&mut h);
    h.finish() & 0xffff_ffff
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Zones
    // -----------------------------------------------------------------------------------------

    /// Builds a lodging into the local world if `zone` is one and it isn't there yet.
    pub(super) fn lodging_ensure(&mut self, s: &mut Session, zone: &str) {
        if s.zone.world.zone(zone).is_some() || !lg::is_lodge(zone) {
            return;
        }
        if let Some(mut z) = build_zone(zone) {
            // Named after its owner (the zone banner, the party list).
            let owner = lg::owner_of(zone).map(PlayerId);
            let name = if owner == Some(s.my_id.unwrap_or(PlayerId(0))) {
                Some(self.character.name.clone())
            } else {
                owner.and_then(|o| s.zone.party.get(&o).map(|m| m.name.clone()))
            };
            if let Some(n) = name {
                z.name = format!("{n}'s Lodging");
            }
            godot_print!("[lodge] built {} ({})", z.id, z.name);
            std::rc::Rc::make_mut(&mut s.zone.world)
                .zones
                .insert(z.id.clone(), z);
        }
    }

    /// My own lodging's zone id (solo: player 0).
    pub(super) fn lodging_my_zone(s: &Session) -> String {
        lg::zone_id(s.my_id.map_or(0, |p| p.0))
    }

    /// Entering any zone (before it is built): who owns the room, what it shows.
    pub(super) fn lodging_entered(&mut self, s: &mut Session, zone: &str) {
        self.lodging_close_edit(s, false);
        s.lodging.close_window();
        if let Some(mut v) = s.lodging.visuals.take() {
            v.root.queue_free();
        }
        s.lodging.spots.clear();
        s.lodging.owner_gone = false;
        s.lodging.away_t = 0.0;
        s.lodging.followed = None;
        s.lodging.owner_name = lg::owner_of(zone)
            .and_then(|o| s.zone.party.get(&PlayerId(o)))
            .map(|m| m.name.clone());
        let Some(owner) = lg::owner_of(zone) else {
            if s.lodging.here.take().is_some() {
                s.player.bind_mut().set_companion_hidden(false);
            }
            s.lodging.shown = None;
            return;
        };
        let me = s.my_id.map_or(0, |p| p.0);
        let mine = owner == me;
        s.lodging.here = Some(Here { owner, mine });
        if mine {
            self.lodging_refresh_own(s);
            if !self.character.lodging.visited {
                self.character.lodging.visited = true;
                self.save_character_soon();
            }
            s.quests.push(crate::logic::quests::QuestEvent::Action(
                crate::logic::quests::data::Action::EnterLodging,
            ));
        } else {
            s.lodging.shown = s
                .lodging
                .heard
                .get(&owner)
                .map(|l| wire::from_wire(l, catalog()));
            // Knock on arrival (followed someone in, or a reconnect): the owner answers with
            // the layout, or a refusal that sends us out.
            s.send(ClientMsg::Event(GameEvent::Lodging {
                to: Some(PlayerId(owner)),
                msg: LodgingMsg::Knock,
            }));
        }
        let (n, rev) = s
            .lodging
            .shown
            .as_ref()
            .map_or((0, 0), |sh| (sh.room.items.len(), sh.rev));
        godot_print!(
            "[lodge] entered {zone} (owner #{owner}{}, {n} pieces, rev {rev})",
            if mine { ", mine" } else { "" }
        );
    }

    /// The owner's room as the save has it (trophies, companion), validated like any layout.
    pub(super) fn lodging_refresh_own(&mut self, s: &mut Session) {
        let cat = catalog();
        let c = &mut self.character;
        let owned = lg::LodgingSave {
            owned: c.lodging.owned.clone(),
            ..Default::default()
        };
        let dropped = c.lodging.room.sanitize(cat, |k| owned.owned_count(cat, k));
        if dropped > 0 {
            godot_print!("[lodge] {dropped} piece(s) no longer fit the room: back in storage");
        }
        // (The account is loaded first: a stashed weapon on a rack must still count as owned.)
        let acct = self.account().clone();
        lg::prune_displays(&mut self.character, &acct);
        let layout = self.lodging_layout();
        s.lodging.shown = Some(wire::from_wire(&layout, cat));
    }

    /// The owner's layout for the wire.
    pub(super) fn lodging_layout(&mut self) -> LodgingLayout {
        let comp = self.account().compendium.clone();
        let t = trophies::earned(&self.character, &comp);
        let companion = self.character.effective_appearance().style.companion;
        wire::to_wire(&self.character.lodging, catalog(), &t, companion)
    }

    /// After the zone is built: the room's furnishings, styles, trophy board.
    pub(super) fn lodging_build_visuals(&mut self, s: &mut Session, parent: &mut Gd<Node2D>) {
        if s.lodging.here.is_none() {
            return;
        }
        let mut root = Node2D::new_alloc();
        root.set_name("Lodging");
        parent.add_child(&root);
        s.lodging.visuals = Some(Visuals {
            root,
            rigs: Vec::new(),
            nap: None,
        });
        self.lodging_redraw(s);
    }

    /// Redraws the room from `shown` (after a layout change).
    pub(super) fn lodging_redraw(&mut self, s: &mut Session) {
        let Some(v) = &mut s.lodging.visuals else {
            return;
        };
        for mut c in v.root.get_children().iter_shared() {
            c.queue_free();
        }
        v.rigs.clear();
        v.nap = None;
        s.lodging.spots.clear();
        let Some(sh) = s.lodging.shown.clone() else {
            return;
        };
        let cat = catalog();
        let root = &mut v.root;
        // Wallpaper over the inside, the floor style over the floor's top: one repeating
        // sprite each (a style's cell cut from its strip), or a grid of atlas cells if the
        // image can't be read.
        let styles = [
            (
                "res://assets/lodgings/walls.png",
                sh.room.wall,
                Vector2::new(32.0, 32.0),
                Rect2::new(
                    Vector2::new(ORIGIN_X, FLOOR_Y - 256.0),
                    Vector2::new(704.0, 256.0),
                ),
                crate::nodes::zone_view::z::BACKWALL + 1,
            ),
            (
                "res://assets/lodgings/floors.png",
                sh.room.floor,
                Vector2::new(32.0, 16.0),
                Rect2::new(Vector2::new(ORIGIN_X, FLOOR_Y), Vector2::new(704.0, 16.0)),
                crate::nodes::zone_view::z::TERRAIN + 1,
            ),
        ];
        for (path, style, cell, area, z) in styles {
            let Some(t) = tex(path) else { continue };
            let from = Vector2::new(f32::from(style) * cell.x, 0.0);
            let tile = t
                .get_image()
                .and_then(|img| {
                    img.get_region(Rect2i::new(
                        Vector2i::new(from.x as i32, 0),
                        Vector2i::new(cell.x as i32, cell.y as i32),
                    ))
                })
                .and_then(|sub| godot::classes::ImageTexture::create_from_image(&sub));
            match tile {
                Some(tile) => {
                    let mut sp = Sprite2D::new_alloc();
                    sp.set_texture(&tile);
                    sp.set_centered(false);
                    sp.set_texture_repeat(godot::classes::canvas_item::TextureRepeat::ENABLED);
                    sp.set_region_enabled(true);
                    sp.set_region_rect(Rect2::new(Vector2::ZERO, area.size));
                    sp.set_position(area.position);
                    sp.set_z_index(z);
                    root.add_child(&sp);
                }
                None => {
                    let mut a = AtlasTexture::new_gd();
                    a.set_atlas(&t);
                    a.set_region(Rect2::new(from, cell));
                    let mut grid = Node2D::new_alloc();
                    grid.set_z_index(z);
                    let (nx, ny) = (
                        (area.size.x / cell.x).ceil() as i32,
                        (area.size.y / cell.y).ceil() as i32,
                    );
                    for gy in 0..ny {
                        for gx in 0..nx {
                            let mut c = Sprite2D::new_alloc();
                            c.set_texture(&a);
                            c.set_centered(false);
                            c.set_position(
                                area.position
                                    + Vector2::new(cell.x * gx as f32, cell.y * gy as f32),
                            );
                            grid.add_child(&c);
                        }
                    }
                    root.add_child(&grid);
                }
            }
        }
        // The house around the room (ceiling beams, walls and foundation over the zone's rock),
        // and the skirting, cornice and posts on the wallpaper.
        for (path, z) in [
            (
                "res://assets/lodgings/trim.png",
                crate::nodes::zone_view::z::BACKWALL + 2,
            ),
            (
                "res://assets/lodgings/shell.png",
                crate::nodes::zone_view::z::TERRAIN + 1,
            ),
        ] {
            if let Some(t) = tex(path) {
                let mut sp = Sprite2D::new_alloc();
                sp.set_texture(&t);
                sp.set_centered(false);
                sp.set_z_index(z);
                root.add_child(&sp);
            }
        }
        // The trophy board and its plaques.
        if let Some(t) = tex("res://assets/lodgings/trophy_board.png") {
            let mut b = Sprite2D::new_alloc();
            b.set_texture(&t);
            b.set_centered(false);
            b.set_position(BOARD_AT);
            b.set_z_index(-4);
            root.add_child(&b);
        }
        if let Some(t) = tex("res://assets/lodgings/trophies.png") {
            for (i, id) in sh.trophies.iter().enumerate() {
                let Some(tr) = trophies::info(*id) else {
                    continue;
                };
                let mut a = AtlasTexture::new_gd();
                a.set_atlas(&t);
                a.set_region(Rect2::new(
                    Vector2::new(16.0 * tr.plaque.column() as f32, 0.0),
                    Vector2::new(16.0, 16.0),
                ));
                let mut p = Sprite2D::new_alloc();
                p.set_texture(&a);
                p.set_centered(false);
                p.set_position(
                    BOARD_AT
                        + Vector2::new(
                            5.0 + 17.0 * (i % PLAQUE_COLS) as f32,
                            13.0 + 17.0 * (i / PLAQUE_COLS) as f32,
                        ),
                );
                p.set_z_index(-4);
                root.add_child(&p);
            }
        }
        s.lodging.spots.push((Spot::Board, BOARD_FEET, 56.0));
        // The pieces.
        let atlas = tex("res://assets/lodgings/furnishings.png");
        let owner_companion = sh.companion;
        for (i, p) in sh.room.items.iter().enumerate() {
            let Some(d) = cat.get(&p.key) else { continue };
            let bl = cell_px(f32::from(p.x), f32::from(p.y));
            let (w, h) = (f32::from(d.w) * CELL, f32::from(d.h) * CELL);
            let mut node = Node2D::new_alloc();
            node.set_position(Vector2::new(bl.x, bl.y - h));
            node.set_z_index(match d.mount {
                Mount::Wall | Mount::Ceiling => -4,
                Mount::Rug => -1,
                Mount::Floor | Mount::Small => -1,
            });
            if let Some(t) = &atlas {
                let mut sp = Sprite2D::new_alloc();
                sp.set_texture(t);
                sp.set_centered(false);
                sp.set_region_enabled(true);
                let [ax, ay, aw, ah] = d.atlas;
                sp.set_region_rect(Rect2::new(
                    Vector2::new(f32::from(ax), f32::from(ay)),
                    Vector2::new(f32::from(aw), f32::from(ah)),
                ));
                sp.set_flip_h(p.flipped());
                node.add_child(&sp);
            }
            // What it displays.
            if d.func.is_some_and(Func::displays) {
                // One place per peg or pad, filled from the left.
                let n = coop_protocol::LODGING_MAX_SHOWN as f32;
                for (k, def) in p.shown.iter().enumerate() {
                    if let Some(icon) = theme::item_icon(*def) {
                        let mut sp = Sprite2D::new_alloc();
                        sp.set_texture(&icon);
                        let x = w * (k as f32 + 0.5) / n;
                        let y = if d.is(Func::WeaponRack) {
                            h * 0.5
                        } else {
                            h - 12.0
                        };
                        sp.set_position(Vector2::new(x, y));
                        if d.is(Func::WeaponRack) {
                            sp.set_rotation(-0.6);
                        }
                        node.add_child(&sp);
                    }
                }
            }
            if d.is(Func::Mannequin)
                && !p.text.is_empty()
                && let Ok(look) = crate::logic::outfit::decode(&p.text)
            {
                let mut rig = AppearanceRig::new_alloc();
                rig.set_position(Vector2::new(w * 0.5, h - 2.0));
                node.add_child(&rig);
                rig.bind_mut().show_clothes_only();
                rig.bind_mut().set_appearance_async(&look);
                rig.bind_mut().set_facing(if p.flipped() { -1 } else { 1 });
                v.rigs.push(rig);
            }
            if d.is(Func::CompanionBed)
                && let Some(row) = crate::logic::cosmetic_catalog::catalog()
                    .companions
                    .iter()
                    .position(|c| c.num == owner_companion)
                && let Some(t) = tex("res://assets/lodgings/naps.png")
            {
                let row = row as i32;
                let mut sp = Sprite2D::new_alloc();
                sp.set_texture(&t);
                sp.set_hframes(2);
                sp.set_vframes((t.get_height() / 16).max(row + 1));
                sp.set_frame(row * 2);
                sp.set_position(Vector2::new(w * 0.5, h - 9.0));
                node.add_child(&sp);
                v.nap = Some((sp, row));
            }
            root.add_child(&node);
            if d.func
                .is_some_and(|f| !matches!(f, Func::Surface | Func::CompanionBed))
            {
                let feet = V2::new(bl.x + w * 0.5, FLOOR_Y);
                s.lodging
                    .spots
                    .push((Spot::Piece(i), feet, (w * 0.5).max(14.0) + 6.0));
            }
        }
        crate::nodes::lighting::soften(&root.clone().upcast());
        s.lodging.hash = room_hash(&sh.room);
        self.lodging_apply_music(s);
    }

    /// The music box's tune (or the room's quiet hub theme) for everyone in the room.
    fn lodging_apply_music(&mut self, s: &mut Session) {
        let Some(sh) = &s.lodging.shown else { return };
        let has_box = sh
            .room
            .items
            .iter()
            .any(|p| catalog().get(&p.key).is_some_and(|d| d.is(Func::MusicBox)));
        let track = if has_box { sh.room.music } else { 0 };
        let key = format!("lodge{track}");
        if s.lodging.music.as_deref() != Some(key.as_str()) {
            godot_print!(
                "[lodge] music: {} ({})",
                MUSIC[usize::from(track)].0,
                MUSIC[usize::from(track)].1
            );
            audio::biome(&key);
            s.lodging.music = Some(key);
        }
    }

    /// Light sources of the room's lit pieces (`tick_lighting`).
    pub(super) fn lodging_lights(s: &Session) -> Vec<crate::nodes::lighting::Source> {
        use crate::nodes::lighting::{LightSize, Source};
        let mut out = Vec::new();
        let Some(sh) = &s.lodging.shown else {
            return out;
        };
        if s.lodging.here.is_none() {
            return out;
        }
        for p in &sh.room.items {
            let Some(d) = catalog().get(&p.key) else {
                continue;
            };
            let Some([r, g, b, size]) = d.light else {
                continue;
            };
            let bl = cell_px(f32::from(p.x), f32::from(p.y));
            let at = Vector2::new(
                bl.x + f32::from(d.w) * CELL * 0.5,
                bl.y - f32::from(d.h) * CELL * 0.6,
            );
            let (sz, e) = match size {
                1 => (LightSize::Small, 0.55),
                2 => (LightSize::Medium, 0.7),
                _ => (LightSize::Large, 0.8),
            };
            out.push(
                Source::new(at, Color::from_rgba8(r, g, b, 255), e, sz)
                    .flicker(0.04)
                    .halo(0.18),
            );
        }
        out
    }

    // -----------------------------------------------------------------------------------------
    // The tick
    // -----------------------------------------------------------------------------------------

    pub(super) fn lodging_tick(&mut self, s: &mut Session, dt: f32) {
        s.lodging.prompt = None;
        for id in s.remotes.keys() {
            s.lodging.met.insert(*id);
        }
        // Earned furnishings (quests, bosses, events, depths; older characters too).
        s.lodging.claim_t -= dt;
        if s.lodging.claim_t <= 0.0 {
            s.lodging.claim_t = CLAIM_EVERY;
            self.lodging_claim(s);
        }
        if let Some(k) = &mut s.lodging.knock {
            k.t -= dt;
            if k.t <= 0.0 {
                let name = k.name.clone();
                s.lodging.knock = None;
                s.toast(format!("Nobody answers at {name}'s door"));
                godot_print!("[lodge] knock on {name}: no answer");
            }
        }
        self.lodging_test_tick(s, dt);
        let Some(here) = s.lodging.here else {
            self.lodging_window_keys(s);
            return;
        };
        if let Some((from, l)) = s.lodging.pending.take() {
            self.lodging_show_layout(s, from, l);
        }
        if here.mine {
            s.lodging.send_t -= dt;
            if s.lodging.dirty && s.lodging.send_t <= 0.0 {
                s.lodging.dirty = false;
                s.lodging.send_t = wire::SEND_EVERY;
                let l = self.lodging_layout();
                godot_print!(
                    "[lodge] layout sent rev={} items={} hash={:08x} visitors={}",
                    l.rev,
                    l.items.len(),
                    s.lodging.hash,
                    s.remotes.len()
                );
                s.send(ClientMsg::Event(GameEvent::Lodging {
                    to: None,
                    msg: LodgingMsg::Layout(l),
                }));
            }
        } else {
            // The owner left the room (or the world): keep the last layout, read-only.
            let present = s.remotes.contains_key(&PlayerId(here.owner));
            s.lodging.away_t = if present { 0.0 } else { s.lodging.away_t + dt };
            if s.lodging.away_t > 1.0 && !s.lodging.owner_gone {
                s.lodging.owner_gone = true;
                let rev = s.lodging.shown.as_ref().map_or(0, |sh| sh.rev);
                let online = s.zone.party.contains_key(&PlayerId(here.owner));
                godot_print!(
                    "[lodge] the owner #{} is not in the room ({}): keeping layout rev={rev} hash={:08x}, read-only",
                    here.owner,
                    if online { "elsewhere" } else { "offline" },
                    s.lodging.hash
                );
            } else if present && s.lodging.owner_gone {
                s.lodging.owner_gone = false;
            }
            if present && s.lodging.owner_name.is_none() {
                s.lodging.owner_name = s
                    .zone
                    .party
                    .get(&PlayerId(here.owner))
                    .map(|m| m.name.clone());
            }
            // The owner dropped and came back: a reconnect is a new player id, and so a new
            // room id. Knock on the returned owner (known by name) and follow them to it,
            // instead of staying in a stale copy nobody can update.
            if s.lodging.owner_gone
                && !s.zone.party.contains_key(&PlayerId(here.owner))
                && let Some(name) = s.lodging.owner_name.clone()
                && let Some(new_id) = s
                    .zone
                    .party
                    .iter()
                    .find(|(id, m)| Some(**id) != s.my_id && id.0 != here.owner && m.name == name)
                    .map(|(id, _)| *id)
                && s.lodging.followed != Some(new_id)
                && s.lodging.knock.is_none()
            {
                s.lodging.followed = Some(new_id);
                godot_print!(
                    "[lodge] the owner {name} is back as #{} (was #{}): following them to {}",
                    new_id.0,
                    here.owner,
                    lg::zone_id(new_id.0)
                );
                self.lodging_knock(s, new_id, &name);
            }
        }
        if let Some(v) = &mut s.lodging.visuals {
            for r in &mut v.rigs {
                // A dress form stands still: only a look still being composed is polled.
                let pending = r.bind().look_pending();
                if pending {
                    r.bind_mut().advance(0.0);
                }
            }
            if let Some((sp, row)) = &mut v.nap {
                // Breathing: in and out every 2.4 s.
                let out = i32::from((s.time * 2.0 / 2.4) as i64 % 2 == 1);
                sp.set_frame(*row * 2 + out);
            }
        }
        // The owner's companion naps on the companion bed while they are home.
        let napping = s.lodging.shown.as_ref().is_some_and(|sh| {
            sh.companion != 0
                && sh.room.items.iter().any(|p| {
                    catalog()
                        .get(&p.key)
                        .is_some_and(|d| d.is(Func::CompanionBed))
                })
        });
        if here.mine {
            s.player.bind_mut().set_companion_hidden(napping);
        } else if let Some(r) = s.remotes.get_mut(&PlayerId(here.owner)) {
            r.bind_mut().set_companion_hidden(napping);
        }
        self.lodging_edit_tick(s, dt);
        self.lodging_window_keys(s);
        self.lodging_interact(s);
    }

    fn lodging_claim(&mut self, s: &mut Session) {
        let kinds = lg::event_kinds_done(&self.character);
        let got = lg::claim_earned(&mut self.character, &kinds);
        if got.is_empty() {
            return;
        }
        for k in &got {
            let name = catalog().get(k).map_or(k.as_str(), |d| d.name.as_str());
            godot_print!("[lodge] earned furnishing {k}");
            s.toast(format!("New furnishing for your lodging: {name}"));
        }
        self.save_character_soon();
    }

    /// Up targets in the room (the arbiter picks among them and everything else).
    pub(super) fn lodging_candidates(
        &self,
        s: &Session,
        feet: V2,
        out: &mut Vec<crate::logic::interact::Candidate>,
    ) {
        use crate::logic::interact::{Candidate, Source};
        if s.lodging.here.is_none() || s.lodging.captures_input() {
            return;
        }
        let mine = s.lodging.in_own();
        for (i, (spot, pos, reach)) in s.lodging.spots.iter().enumerate() {
            if let Spot::Piece(p) = spot
                && !mine
                && s.lodging.shown.as_ref().is_some_and(|sh| {
                    sh.room
                        .items
                        .get(*p)
                        .and_then(|x| catalog().get(&x.key))
                        .is_some_and(|d| d.is(Func::Stash))
                })
            {
                continue;
            }
            let c = Candidate::new(Source::Lodging, i, *pos, *reach).vertical(40.0, 8.0);
            if c.in_reach(feet) {
                out.push(c);
            }
        }
    }

    fn lodging_interact(&mut self, s: &mut Session) {
        use crate::logic::interact::Source;
        let Some(i) = s.interact.of(Source::Lodging) else {
            return;
        };
        let Some((spot, _, _)) = s.lodging.spots.get(i).copied() else {
            return;
        };
        let mine = s.lodging.in_own();
        let piece = match spot {
            Spot::Board => None,
            Spot::Piece(p) => s
                .lodging
                .shown
                .as_ref()
                .and_then(|sh| sh.room.items.get(p).cloned()),
        };
        let def = piece.as_ref().and_then(|p| catalog().get(&p.key));
        let prompt = match (spot, def.and_then(|d| d.func)) {
            (Spot::Board, _) => "Up: read the trophy plaques".to_owned(),
            (_, Some(Func::Seat)) => format!("Up: sit on the {}", def.map_or("", |d| &d.name)),
            (_, Some(Func::Bed)) => format!("Up: rest on the {}", def.map_or("", |d| &d.name)),
            (_, Some(Func::Mirror)) => "Up: dress up at the mirror".to_owned(),
            (_, Some(Func::Mannequin)) if mine => "Up: dress the mannequin".to_owned(),
            (_, Some(Func::Mannequin)) => "Up: save this look to your wishlist".to_owned(),
            (_, Some(Func::WeaponRack | Func::RelicShelf)) if mine => {
                "Up: choose what it shows".to_owned()
            }
            (_, Some(Func::WeaponRack | Func::RelicShelf)) => "Up: look closer".to_owned(),
            (_, Some(Func::MusicBox)) if mine => "Up: choose the music box's tune".to_owned(),
            (_, Some(Func::MusicBox)) => "Up: listen to the music box".to_owned(),
            (_, Some(Func::Stash)) => "Up: open your stash".to_owned(),
            (_, Some(Func::Instrument)) => {
                let Some(inst) = def.and_then(FurnDef::instrument) else {
                    return;
                };
                let verb = if self.character.music.has(inst) {
                    "play"
                } else {
                    "look at"
                };
                format!("Up: {verb} the {}", inst.name())
            }
            _ => return,
        };
        s.lodging.prompt = Some(prompt);
        if !s.interact.pressed_on(Source::Lodging, i) {
            return;
        }
        self.lodging_use(s, spot);
    }

    /// Up on something in the room.
    fn lodging_use(&mut self, s: &mut Session, spot: Spot) {
        let mine = s.lodging.in_own();
        if let Spot::Board = spot {
            self.lodging_trophies_window(s);
            return;
        }
        let Spot::Piece(i) = spot else { return };
        let Some(p) = s
            .lodging
            .shown
            .as_ref()
            .and_then(|sh| sh.room.items.get(i).cloned())
        else {
            return;
        };
        let Some(d) = catalog().get(&p.key) else {
            return;
        };
        match d.func {
            Some(Func::Seat | Func::Bed) => {
                let bl = cell_px(f32::from(p.x), 0.0);
                let x = bl.x + f32::from(d.w) * CELL * 0.5;
                {
                    let mut pl = s.player.bind_mut();
                    pl.teleport(V2::new(x, FLOOR_Y));
                    pl.set_pose(Some(coop_protocol::AnimState::Sit), None);
                }
                godot_print!("[lodge] sat on {}", p.key);
            }
            Some(Func::Mirror) => {
                audio::play(crate::logic::audio::ev::MIRROR_SHIMMER);
                self.open_dressing(false);
            }
            Some(Func::Mannequin) if mine => self.lodging_outfit_menu(s, i),
            Some(Func::Mannequin) => {
                if p.text.is_empty() {
                    s.toast("The mannequin stands bare");
                } else {
                    let owner = self.lodging_owner_name(s);
                    let acct = self.account();
                    acct.wishlist.push(crate::logic::outfit::SavedOutfit {
                        name: format!("{owner}'s mannequin"),
                        code: p.text.clone(),
                    });
                    while acct.wishlist.len() > 20 {
                        acct.wishlist.remove(0);
                    }
                    self.econ_mark_dirty();
                    s.toast("Saved the mannequin's look to your wishlist");
                }
            }
            Some(f @ (Func::WeaponRack | Func::RelicShelf)) if mine => {
                self.lodging_display_menu(s, i, f)
            }
            Some(Func::WeaponRack | Func::RelicShelf) => {
                let names: Vec<String> = p
                    .shown
                    .iter()
                    .filter_map(|d| crate::logic::items::item_def(*d).map(|x| x.name.to_string()))
                    .collect();
                s.toast(if names.is_empty() {
                    format!("The {} is empty", d.name)
                } else {
                    format!("On the {}: {}", d.name, names.join(", "))
                });
            }
            Some(Func::MusicBox) if mine => self.lodging_menu_pick(s, LodgeAct::MusicMenu),
            Some(Func::MusicBox) => {
                let m = s.lodging.shown.as_ref().map_or(0, |sh| sh.room.music);
                s.toast(format!("The music box plays: {}", MUSIC[usize::from(m)].0));
            }
            Some(Func::Stash) if mine => {
                self.open_station(s, super::station::Screen::Stash);
            }
            Some(Func::Instrument) => {
                let Some(inst) = d.instrument() else { return };
                if self.character.music.has(inst) {
                    godot_print!("[lodge] played {}", p.key);
                    self.music_take_out(s, inst);
                } else {
                    let owner = self.lodging_owner_name(s);
                    s.toast(format!(
                        "{owner}'s {}. With one of your own you could play here",
                        inst.name()
                    ));
                }
            }
            _ => {}
        }
    }

    fn lodging_owner_name(&self, s: &Session) -> String {
        match s.lodging.here {
            Some(h) if h.mine => self.character.name.clone(),
            Some(h) => s
                .zone
                .party
                .get(&PlayerId(h.owner))
                .map_or_else(|| "Someone".to_owned(), |m| m.name.clone()),
            None => String::new(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Doors, the ledger, menus
    // -----------------------------------------------------------------------------------------

    /// Up at a lodging object (props).
    pub(super) fn lodging_prop(&mut self, s: &mut Session, obj: crate::logic::zone::LodgeObj) {
        use crate::logic::zone::LodgeObj;
        match obj {
            LodgeObj::Door => self.lodging_door_menu(s),
            LodgeObj::Exit => self.lodging_leave(s),
            LodgeObj::Cart => self.lodging_vendor_window(s),
            LodgeObj::Ledger => self.lodging_ledger_menu(s, 0),
        }
    }

    pub(super) fn lodging_door_menu(&mut self, s: &mut Session) {
        let mut opts = vec![(
            "Enter your lodging".to_owned(),
            MenuOpt::Lodge(LodgeAct::EnterMine),
        )];
        for (id, m) in &s.zone.party {
            if Some(*id) == s.my_id {
                continue;
            }
            let at_home = lg::owner_of(&m.zone) == Some(id.0);
            opts.push((
                format!(
                    "Visit {}'s lodging{}",
                    m.name,
                    if at_home { " (home)" } else { "" }
                ),
                MenuOpt::Lodge(LodgeAct::Visit(*id, m.name.clone())),
            ));
        }
        opts.push(("Close".to_owned(), MenuOpt::Lodge(LodgeAct::Close)));
        self.show_list_menu(s, "Lodgings", opts, 0);
    }

    pub(super) fn lodging_ledger_menu(&mut self, s: &mut Session, sel: usize) {
        let cat = catalog();
        let Some(here) = s.lodging.here else { return };
        let Some(sh) = s.lodging.shown.clone() else {
            return;
        };
        let n_trophies = sh.trophies.len();
        let opts = if here.mine {
            let l = &self.character.lodging;
            let has_box = l
                .room
                .items
                .iter()
                .any(|p| cat.get(&p.key).is_some_and(|d| d.is(Func::MusicBox)));
            vec![
                (
                    format!(
                        "Decorate ({} / {} points)",
                        l.room.budget_used(cat),
                        crate::logic::lodging::layout::BUDGET
                    ),
                    MenuOpt::Lodge(LodgeAct::Decorate),
                ),
                (
                    format!("Walls: {}", cat.walls[usize::from(l.room.wall)]),
                    MenuOpt::Lodge(LodgeAct::Wall),
                ),
                (
                    format!("Floor: {}", cat.floors[usize::from(l.room.floor)]),
                    MenuOpt::Lodge(LodgeAct::Floor),
                ),
                (
                    format!("Lighting: {}", MOODS[usize::from(l.room.mood)]),
                    MenuOpt::Lodge(LodgeAct::Mood),
                ),
                (
                    if has_box {
                        format!("Music box: {}", MUSIC[usize::from(l.room.music)].0)
                    } else {
                        "Music box: place one to choose a tune".to_owned()
                    },
                    MenuOpt::Lodge(LodgeAct::MusicMenu),
                ),
                (
                    format!("Door: {}", lg::DOORS[usize::from(l.door.min(2))]),
                    MenuOpt::Lodge(LodgeAct::Door),
                ),
                (
                    format!("Guest book ({} notes)", l.book.len()),
                    MenuOpt::Lodge(LodgeAct::Book),
                ),
                (
                    format!("Trophies ({n_trophies})"),
                    MenuOpt::Lodge(LodgeAct::Trophies),
                ),
                ("Close".to_owned(), MenuOpt::Lodge(LodgeAct::Close)),
            ]
        } else {
            let owner = self.lodging_owner_name(s);
            let admired = !self.character.lodging.admire.can_give(
                &self.character.name,
                &owner,
                super::econ::now_day(),
            );
            vec![
                (
                    format!("Sign {owner}'s guest book"),
                    MenuOpt::Lodge(LodgeAct::Sign),
                ),
                (
                    if admired {
                        "Admired today (come back tomorrow)".to_owned()
                    } else {
                        "Admire the room".to_owned()
                    },
                    MenuOpt::Lodge(LodgeAct::Admire),
                ),
                (
                    format!("Trophies ({n_trophies})"),
                    MenuOpt::Lodge(LodgeAct::Trophies),
                ),
                ("Close".to_owned(), MenuOpt::Lodge(LodgeAct::Close)),
            ]
        };
        let title = format!("{}'s lodging", self.lodging_owner_name(s));
        let sel = sel.min(opts.len() - 1);
        self.show_list_menu(s, &title, opts, sel);
    }

    /// A lodging menu choice (`MenuOpt::Lodge`).
    pub(super) fn lodging_menu_pick(&mut self, s: &mut Session, act: LodgeAct) {
        let cat = catalog();
        match act {
            LodgeAct::EnterMine => {
                let zone = Self::lodging_my_zone(s);
                self.lodging_ensure(s, &zone);
                godot_print!("[lodge] going home to {zone}");
                audio::play(crate::logic::audio::ev::LODGE_DOOR);
                self.start_travel(s, &zone, Arrival::Spawn);
            }
            LodgeAct::Visit(id, name) => self.lodging_knock(s, id, &name),
            LodgeAct::Decorate => self.lodging_open_edit(s),
            LodgeAct::Wall | LodgeAct::Floor | LodgeAct::Mood | LodgeAct::Door => {
                let l = &mut self.character.lodging;
                let sel = match act {
                    LodgeAct::Wall => {
                        l.room.wall = (l.room.wall + 1) % cat.walls.len() as u8;
                        1
                    }
                    LodgeAct::Floor => {
                        l.room.floor = (l.room.floor + 1) % cat.floors.len() as u8;
                        2
                    }
                    LodgeAct::Mood => {
                        l.room.mood = (l.room.mood + 1) % MOODS.len() as u8;
                        3
                    }
                    _ => {
                        l.door = (l.door + 1) % lg::DOORS.len() as u8;
                        5
                    }
                };
                self.lodging_changed(s);
                self.lodging_ledger_menu(s, sel);
            }
            LodgeAct::MusicMenu => {
                let has_box = self
                    .character
                    .lodging
                    .room
                    .items
                    .iter()
                    .any(|p| cat.get(&p.key).is_some_and(|d| d.is(Func::MusicBox)));
                if !has_box {
                    s.toast("Place a music box first (Bram sells them)");
                    return;
                }
                let cur = self.character.lodging.room.music;
                let opts = MUSIC
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, (name, _))| {
                        (
                            format!("{}{name}", if i as u8 == cur { "* " } else { "" }),
                            MenuOpt::Lodge(LodgeAct::Music(i as u8)),
                        )
                    })
                    .collect();
                self.show_list_menu(s, "The music box", opts, usize::from(cur.max(1)) - 1);
            }
            LodgeAct::Music(m) => {
                self.character.lodging.room.music = m.min(MUSIC.len() as u8 - 1);
                self.lodging_changed(s);
            }
            LodgeAct::Book => self.lodging_book_window(s),
            LodgeAct::Trophies => self.lodging_trophies_window(s),
            LodgeAct::Sign => self.lodging_sign_window(s),
            LodgeAct::Admire => self.lodging_admire(s),
            LodgeAct::Outfit(piece, slot) => {
                let code = slot.and_then(|k| {
                    self.account()
                        .outfits
                        .get(k)
                        .cloned()
                        .flatten()
                        .map(|o| o.code)
                });
                if let Some(p) = self.character.lodging.room.items.get_mut(piece) {
                    p.text = code.unwrap_or_default();
                }
                self.lodging_changed(s);
            }
            LodgeAct::Display(piece, def) => {
                if let Some(p) = self.character.lodging.room.items.get_mut(piece) {
                    if let Some(k) = p.shown.iter().position(|d| *d == def) {
                        p.shown.remove(k);
                    } else if p.shown.len() < coop_protocol::LODGING_MAX_SHOWN {
                        p.shown.push(def);
                    } else {
                        s.toast("It shows four at most: take one down first");
                    }
                }
                self.lodging_changed(s);
                let f = self
                    .character
                    .lodging
                    .room
                    .items
                    .get(piece)
                    .and_then(|p| cat.get(&p.key))
                    .and_then(|d| d.func);
                if let Some(f) = f {
                    self.lodging_display_menu(s, piece, f);
                }
            }
            LodgeAct::Close => {}
        }
    }

    /// The owner changed the room: save, redraw, tell visitors (rate-limited).
    /// Another companion is out (or none): its owner's room shows who sleeps on the bed.
    pub(super) fn lodging_companion_changed(&mut self, s: &mut Session) {
        let out = self.character.appearance.style.companion;
        if s.lodging.in_own()
            && s.lodging
                .shown
                .as_ref()
                .is_some_and(|sh| sh.companion != out)
        {
            self.lodging_changed(s);
        }
    }

    pub(super) fn lodging_changed(&mut self, s: &mut Session) {
        self.character.lodging.touch();
        self.save_character_soon();
        if s.lodging.in_own() {
            self.lodging_refresh_own(s);
            self.lodging_redraw(s);
            s.lodging.dirty = true;
        }
    }

    fn lodging_outfit_menu(&mut self, s: &mut Session, piece: usize) {
        let outfits = self.account().outfits.clone();
        let mut opts = vec![(
            "Bare (no outfit)".to_owned(),
            MenuOpt::Lodge(LodgeAct::Outfit(piece, None)),
        )];
        for (k, o) in outfits.iter().enumerate() {
            if let Some(o) = o {
                opts.push((
                    format!("Outfit {}: {}", k + 1, o.name),
                    MenuOpt::Lodge(LodgeAct::Outfit(piece, Some(k))),
                ));
            }
        }
        if opts.len() == 1 {
            opts.push((
                "Save outfits in the dressing room first".to_owned(),
                MenuOpt::Lodge(LodgeAct::Close),
            ));
        }
        self.show_list_menu(s, "Dress the mannequin", opts, 0);
    }

    fn lodging_display_menu(&mut self, s: &mut Session, piece: usize, f: Func) {
        let acct = self.account().clone();
        let ids = lg::displayable(&self.character, &acct, f);
        let shown = self
            .character
            .lodging
            .room
            .items
            .get(piece)
            .map(|p| p.shown.clone())
            .unwrap_or_default();
        let mut opts: Vec<(String, MenuOpt)> = ids
            .iter()
            .filter_map(|d| {
                let def = crate::logic::items::item_def(*d)?;
                Some((
                    format!(
                        "{}{}",
                        if shown.contains(d) { "[x] " } else { "[ ] " },
                        def.name
                    ),
                    MenuOpt::Lodge(LodgeAct::Display(piece, *d)),
                ))
            })
            .take(14)
            .collect();
        if opts.is_empty() {
            opts.push((
                match f {
                    Func::WeaponRack => "You have no weapons to show".to_owned(),
                    _ => "You have no relics to show".to_owned(),
                },
                MenuOpt::Lodge(LodgeAct::Close),
            ));
        }
        let title = match f {
            Func::WeaponRack => "The weapon rack (shows, never takes)",
            _ => "The relic shelf (shows, never takes)",
        };
        self.show_list_menu(s, title, opts, 0);
    }

    /// Back to Lanternrest, by the lodging door.
    pub(super) fn lodging_leave(&mut self, s: &mut Session) {
        let door = s.zone.world.zone("hub").and_then(|z| {
            z.objects
                .iter()
                .find(|o| {
                    o.kind == crate::logic::zone::ObjKind::Lodge(crate::logic::zone::LodgeObj::Door)
                })
                .map(|o| o.feet())
        });
        godot_print!("[lodge] leaving to Lanternrest");
        audio::play(crate::logic::audio::ev::LODGE_DOOR);
        let arrival = door.map_or(Arrival::Spawn, |p| Arrival::Pos(p + V2::new(-18.0, 0.0)));
        self.start_travel(s, "hub", arrival);
    }

    // -----------------------------------------------------------------------------------------
    // Visiting (knocks, layouts, notes, admiring)
    // -----------------------------------------------------------------------------------------

    pub(super) fn lodging_knock(&mut self, s: &mut Session, owner: PlayerId, name: &str) {
        if s.net.is_none() {
            s.toast("Play online to visit friends");
            return;
        }
        godot_print!("[lodge] knocking on {name}'s door (#{})", owner.0);
        s.toast(format!("Knocking on {name}'s door..."));
        audio::play(crate::logic::audio::ev::UI_CONFIRM);
        s.lodging.knock = Some(Knock {
            owner,
            name: name.to_owned(),
            t: KNOCK_WAIT,
        });
        s.send(ClientMsg::Event(GameEvent::Lodging {
            to: Some(owner),
            msg: LodgingMsg::Knock,
        }));
    }

    /// Someone (new) is in our zone: an owner at home sends them the room (or sends them out).
    pub(super) fn lodging_on_player_joined(&mut self, s: &mut Session, id: PlayerId) {
        if !s.lodging.in_own() {
            return;
        }
        let door = self.character.lodging.door;
        let met = s.lodging.met.contains(&id) || s.lodging.admitted.contains(&id);
        match lg::door_admits(door, met) {
            Ok(()) => {
                let l = self.lodging_layout();
                godot_print!("[lodge] welcome #{}: layout rev={}", id.0, l.rev);
                s.send(ClientMsg::Event(GameEvent::Lodging {
                    to: Some(id),
                    msg: LodgingMsg::Layout(l),
                }));
            }
            Err(reason) => {
                godot_print!(
                    "[lodge] #{} walked in but the door says no ({reason})",
                    id.0
                );
                s.send(ClientMsg::Event(GameEvent::Lodging {
                    to: Some(id),
                    msg: LodgingMsg::Refused { reason },
                }));
            }
        }
    }

    pub(super) fn lodging_handle_event(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        to: Option<PlayerId>,
        msg: LodgingMsg,
    ) {
        if to.is_some() && to != s.my_id {
            return;
        }
        match msg {
            LodgingMsg::Knock => {
                let door = self.character.lodging.door;
                let met = s.lodging.met.contains(&from);
                let name = name_of(s, from);
                match lg::door_admits(door, met) {
                    Ok(()) => {
                        s.lodging.admitted.insert(from);
                        let l = self.lodging_layout();
                        godot_print!(
                            "[lodge] knock from {name} (#{}): admitted (rev {})",
                            from.0,
                            l.rev
                        );
                        s.send(ClientMsg::Event(GameEvent::Lodging {
                            to: Some(from),
                            msg: LodgingMsg::Layout(l),
                        }));
                    }
                    Err(reason) => {
                        godot_print!(
                            "[lodge] knock from {name} (#{}): refused ({reason})",
                            from.0
                        );
                        s.send(ClientMsg::Event(GameEvent::Lodging {
                            to: Some(from),
                            msg: LodgingMsg::Refused { reason },
                        }));
                    }
                }
            }
            LodgingMsg::Layout(l) => {
                // Only the room's owner speaks for it.
                let ours = s.lodging.here.is_some_and(|h| !h.mine && h.owner == from.0);
                let knocked = s.lodging.knock.as_ref().is_some_and(|k| k.owner == from);
                if !ours && !knocked {
                    godot_print!(
                        "[lodge] ignored a layout from #{} (not the room's owner)",
                        from.0
                    );
                    return;
                }
                if knocked && let Some(k) = s.lodging.knock.take() {
                    let zone = lg::zone_id(from.0);
                    s.lodging.heard.insert(from.0, l.clone());
                    godot_print!("[lodge] {} opened the door: travelling to {zone}", k.name);
                    audio::play(crate::logic::audio::ev::LODGE_DOOR);
                    if !ours {
                        self.lodging_ensure(s, &zone);
                        self.start_travel(s, &zone, Arrival::Spawn);
                        return;
                    }
                }
                s.lodging.heard.insert(from.0, l.clone());
                s.lodging.pending = Some((from, l));
            }
            LodgingMsg::Refused { reason } => {
                let name = name_of(s, from);
                godot_print!("[lodge] refused by {name}: {}", lg::refusal_text(reason));
                s.toast(format!("{name}: {}", lg::refusal_text(reason)));
                s.lodging.knock = None;
                if s.lodging.here.is_some_and(|h| !h.mine && h.owner == from.0) {
                    self.lodging_leave(s);
                }
            }
            LodgingMsg::Note { text } => {
                let name = name_of(s, from);
                let day = super::econ::now_day();
                match guest::sign(&mut self.character.lodging.book, &name, &text, day) {
                    Ok(()) => {
                        let n = self
                            .character
                            .lodging
                            .book
                            .last()
                            .cloned()
                            .unwrap_or_default();
                        godot_print!("[lodge] note from {}: {}", n.from, n.text);
                        s.toast(format!("{} signed your guest book", n.from));
                        self.save_character_soon();
                    }
                    Err(e) => godot_print!("[lodge] note from {name} not kept ({e:?})"),
                }
            }
            LodgingMsg::Admire { day: _ } => {
                let name = name_of(s, from);
                let day = super::econ::now_day();
                let me = self.character.name.clone();
                let ok = self.character.lodging.admire.receive(&me, &name, day);
                godot_print!(
                    "[lodge] admired by {name}{}",
                    if ok {
                        " (counted)"
                    } else {
                        " (not again today)"
                    }
                );
                if ok {
                    s.toast(format!("{name} admired your lodging"));
                    self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, guest::ADMIRE_XP);
                    godot_print!("[lodge] kinship for an admire (owner)");
                    self.save_character_soon();
                }
                s.send(ClientMsg::Event(GameEvent::Lodging {
                    to: Some(from),
                    msg: LodgingMsg::Admired { ok },
                }));
            }
            LodgingMsg::Admired { ok } => {
                let name = name_of(s, from);
                godot_print!("[lodge] admire answered by {name}: ok={ok}");
                if ok {
                    self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, guest::ADMIRE_XP);
                    godot_print!("[lodge] kinship for an admire (visitor)");
                    s.toast(format!("{name} was pleased (Kinship)"));
                } else {
                    s.toast(format!("{name}'s room was admired enough today"));
                }
            }
        }
    }

    /// A visitor shows the owner's (validated) layout.
    fn lodging_show_layout(&mut self, s: &mut Session, from: PlayerId, l: LodgingLayout) {
        let Some(here) = s.lodging.here else { return };
        if here.mine || here.owner != from.0 {
            return;
        }
        // (One sender's reliable messages arrive in order: the latest is the owner's newest.)
        let shown = wire::from_wire(&l, catalog());
        let (rev, n, dropped) = (shown.rev, shown.room.items.len(), shown.dropped);
        s.lodging.shown = Some(shown);
        self.lodging_redraw(s);
        godot_print!(
            "[lodge] layout from #{}: rev={rev} items={n} dropped={dropped} hash={:08x}",
            from.0,
            s.lodging.hash
        );
    }

    fn lodging_admire(&mut self, s: &mut Session) {
        let Some(here) = s.lodging.here else { return };
        if here.mine {
            return;
        }
        let owner = self.lodging_owner_name(s);
        let day = super::econ::now_day();
        let me = self.character.name.clone();
        if !self.character.lodging.admire.give(&me, &owner, day) {
            godot_print!("[lodge] already admired {owner}'s room today");
            s.toast("You already admired this room today");
            return;
        }
        godot_print!("[lodge] admiring {owner}'s room");
        self.save_character_soon();
        audio::play(crate::logic::audio::ev::UI_CONFIRM);
        s.send(ClientMsg::Event(GameEvent::Lodging {
            to: Some(PlayerId(here.owner)),
            msg: LodgingMsg::Admire { day },
        }));
    }

    /// Sends a note to the owner of the room we're in.
    pub(super) fn lodging_send_note(&mut self, s: &mut Session, text: &str) {
        let Some(here) = s.lodging.here else { return };
        let Some(text) = guest::sanitize_note(text) else {
            s.toast("Write something first");
            return;
        };
        godot_print!("[lodge] signed the guest book: {text}");
        s.send(ClientMsg::Event(GameEvent::Lodging {
            to: Some(PlayerId(here.owner)),
            msg: LodgingMsg::Note { text },
        }));
        s.toast("You signed the guest book");
    }

    // -----------------------------------------------------------------------------------------
    // Windows (vendor, trophies, guest book): buttons for keyboard, mouse and gamepad
    // -----------------------------------------------------------------------------------------

    fn lodging_window_open(
        &mut self,
        s: &mut Session,
        kind: WinKind,
        title: &str,
        rows: Vec<(String, WinAct, String)>,
        input: bool,
    ) {
        s.lodging.close_window();
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 3);
        let mut t = Label::new_alloc();
        t.set_text(title);
        t.add_theme_color_override("font_color", theme::COL_ACCENT);
        col.add_child(&t);
        let mut field = None;
        if input {
            let mut e = LineEdit::new_alloc();
            e.set_placeholder("Type a note (Enter: send)");
            e.set_max_length(coop_protocol::LODGING_MAX_NOTE as i32);
            e.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            e.set_custom_minimum_size(Vector2::new(300.0, 14.0));
            col.add_child(&e);
            field = Some(e);
        }
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", 1);
        let gd = self.to_gd();
        let mut buttons = Vec::new();
        for (i, (text, _, _)) in rows.iter().enumerate() {
            let mut b = crate::nodes::ui::button(text);
            theme::set_row(&mut b, false);
            b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
            b.set_custom_minimum_size(Vector2::new(300.0, 14.0));
            b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.lodging_window_pick(i));
            b.signals()
                .focus_entered()
                .connect_other(&gd, move |g: &mut Self| g.lodging_window_select(i));
            b.signals()
                .mouse_entered()
                .connect_other(&gd, move |g: &mut Self| g.lodging_window_hover(i));
            list.add_child(&b);
            buttons.push(b);
        }
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(312.0, (rows.len() as f32 * 15.0).min(196.0)));
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        scroll.set_follow_focus(true);
        scroll.add_child(&list);
        col.add_child(&scroll);
        let mut detail = None;
        if rows.iter().any(|r| !r.2.is_empty()) {
            // (The frame is its own box: a label has no "panel" style, so it drew none.)
            let mut inset = PanelContainer::new_alloc();
            inset.set_theme_type_variation("InsetPanel");
            let mut d = Label::new_alloc();
            d.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            d.add_theme_color_override("font_color", theme::dim());
            d.set_autowrap_mode(AutowrapMode::WORD_SMART);
            d.set_custom_minimum_size(Vector2::new(304.0, 40.0));
            inset.add_child(&d);
            col.add_child(&inset);
            detail = Some(d);
        }
        let mut hint = Label::new_alloc();
        hint.set_text(&super::coop::hint_line(&[
            ("updown", "choose"),
            ("confirm", "select"),
            ("back", "close"),
        ]));
        hint.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        hint.add_theme_color_override("font_color", theme::dim());
        hint.set_autowrap_mode(AutowrapMode::WORD_SMART);
        hint.set_custom_minimum_size(Vector2::new(312.0, 0.0));
        col.add_child(&hint);
        panel.add_child(&col);
        panel.set_position(Vector2::new(320.0 - 166.0, 22.0));
        panel.set_custom_minimum_size(Vector2::new(332.0, 0.0));
        root.add_child(&panel);
        s.lodging.layer.add_child(&root);
        match &field {
            Some(e) => {
                e.clone().call_deferred("grab_focus", &[]);
            }
            None => {
                if let Some(b) = buttons.first() {
                    b.clone().call_deferred("grab_focus", &[]);
                }
            }
        }
        if let Some(d) = &mut detail {
            d.set_text(rows.first().map_or("", |r| r.2.as_str()));
        }
        audio::play(crate::logic::audio::ev::INVENTORY_OPEN);
        godot_print!("[lodge] window {kind:?} ({} rows)", rows.len());
        s.lodging.window = Some(Window {
            root,
            rows,
            buttons,
            detail,
            sel: 0,
            kind,
            input: field,
        });
    }

    fn lodging_window_select(&mut self, i: usize) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        if let Some(w) = &mut s.lodging.window
            && w.sel != i
        {
            w.sel = i;
            audio::play(crate::logic::audio::ev::UI_MOVE);
            let text = w.rows.get(i).map(|r| r.2.clone()).unwrap_or_default();
            if let Some(d) = &mut w.detail {
                d.set_text(&text);
            }
        }
        self.session = Some(s);
    }

    fn lodging_window_hover(&mut self, i: usize) {
        if let Some(s) = &self.session
            && let Some(w) = &s.lodging.window
            && let Some(b) = w.buttons.get(i)
        {
            b.clone().call_deferred("grab_focus", &[]);
        }
    }

    fn lodging_window_pick(&mut self, i: usize) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        let act = s
            .lodging
            .window
            .as_ref()
            .and_then(|w| w.rows.get(i).map(|r| r.1.clone()));
        if let Some(act) = act {
            self.lodging_window_act(&mut s, act);
        }
        self.session = Some(s);
    }

    fn lodging_window_act(&mut self, s: &mut Session, act: WinAct) {
        let cat = catalog();
        match act {
            WinAct::Buy(key) | WinAct::BuySeals(key) => {
                let seals = cat
                    .get(&key)
                    .is_some_and(|d| d.source == catalog::Source::Seals);
                let res = if seals {
                    let mut purse = self.character.trials.seals;
                    let r = self.character.lodging.buy_with_seals(cat, &key, &mut purse);
                    self.character.trials.seals = purse;
                    r
                } else {
                    let mut purse = self.character.coins;
                    let r = self.character.lodging.buy(cat, &key, &mut purse);
                    self.character.coins = purse;
                    r
                };
                match res {
                    Ok(price) => {
                        godot_print!(
                            "[lodge] bought {key} for {price} {}",
                            if seals { "seals" } else { "coins" }
                        );
                        audio::play(crate::logic::audio::ev::COIN);
                        s.toast(format!(
                            "Bought: {} (it waits in your lodging)",
                            cat.get(&key).map_or("", |d| d.name.as_str())
                        ));
                        self.save_character_soon();
                        let sel = s.lodging.window.as_ref().map_or(0, |w| w.sel);
                        self.lodging_vendor_window(s);
                        if let Some(w) = &s.lodging.window
                            && let Some(b) = w.buttons.get(sel)
                        {
                            b.clone().call_deferred("grab_focus", &[]);
                        }
                    }
                    Err(e) => {
                        audio::play(crate::logic::audio::ev::UI_CANCEL);
                        s.toast(format!("Can't buy it: {e}"));
                    }
                }
            }
            WinAct::ClearBook => {
                self.character.lodging.book.clear();
                self.save_character_soon();
                godot_print!("[lodge] guest book cleared");
                s.toast("Guest book cleared");
                s.lodging.close_window();
            }
            WinAct::Say(text) => {
                s.lodging.close_window();
                self.lodging_send_note(s, &text);
            }
            WinAct::SendTyped => {
                let text = s
                    .lodging
                    .window
                    .as_ref()
                    .and_then(|w| w.input.as_ref())
                    .map(|e| e.get_text().to_string())
                    .unwrap_or_default();
                s.lodging.close_window();
                self.lodging_send_note(s, &text);
            }
            WinAct::Close => {
                s.lodging.close_window();
                audio::play(crate::logic::audio::ev::INVENTORY_CLOSE);
            }
            WinAct::Info => {}
        }
    }

    fn lodging_window_keys(&mut self, s: &mut Session) {
        let Some(w) = &s.lodging.window else { return };
        let i = godot::classes::Input::singleton();
        let typing = w.input.as_ref().is_some_and(|e| e.has_focus());
        if let Some(e) = &w.input
            && crate::nodes::osk::outcome(e) == Some(crate::logic::osk::End::Done)
        {
            self.lodging_window_act(s, WinAct::SendTyped);
            return;
        }
        let back = i.is_action_just_pressed("menu") || i.is_action_just_pressed("ui_cancel");
        if back || (!typing && crate::nodes::hands::back()) {
            godot_print!("[lodge] window {:?} closed", s.lodging.window_kind());
            s.lodging.close_window();
            audio::play(crate::logic::audio::ev::INVENTORY_CLOSE);
            return;
        }
        if typing {
            // Enter sends; Space is also "accept" in the input map, but it is a space in a
            // note (typing "Lovely lanterns" sent "Lovely").
            let enter = i.is_key_pressed(godot::global::Key::ENTER)
                || i.is_key_pressed(godot::global::Key::KP_ENTER);
            if i.is_action_just_pressed("ui_accept") && enter {
                self.lodging_window_act(s, WinAct::SendTyped);
            }
            return;
        }
        if (i.is_action_just_pressed("jump") || i.is_action_just_pressed("attack"))
            && !i.is_action_just_pressed("ui_accept")
            && let Some(b) = w.buttons.get(w.sel)
        {
            b.clone()
                .call_deferred("emit_signal", &["pressed".to_variant()]);
        }
    }

    pub(super) fn lodging_vendor_window(&mut self, s: &mut Session) {
        let cat = catalog();
        let l = &self.character.lodging;
        let mut rows = Vec::new();
        for d in cat.all() {
            let (price, unit, act) = match d.source {
                catalog::Source::Vendor => (d.price, "coins", WinAct::Buy(d.key.clone())),
                catalog::Source::Seals => (d.price, "seals", WinAct::BuySeals(d.key.clone())),
                _ => continue,
            };
            let own = l.owned_count(cat, &d.key);
            rows.push((
                format!(
                    "{}  {price} {unit}{}",
                    d.name,
                    if own > 0 {
                        format!("  (have {own})")
                    } else {
                        String::new()
                    }
                ),
                act,
                format!(
                    "{} {}x{} cells, {} budget point{}{}. {}",
                    d.cat,
                    d.w,
                    d.h,
                    d.cost,
                    if d.cost == 1 { "" } else { "s" },
                    if d.light.is_some() {
                        ", gives light"
                    } else {
                        ""
                    },
                    d.blurb
                ),
            ));
        }
        rows.push(("Close".into(), WinAct::Close, String::new()));
        let title = format!(
            "Bram's Furnishings  -  {} coins, {} seals",
            self.character.coins, self.character.trials.seals
        );
        self.lodging_window_open(s, WinKind::Vendor, &title, rows, false);
    }

    pub(super) fn lodging_trophies_window(&mut self, s: &mut Session) {
        let Some(sh) = &s.lodging.shown else { return };
        let mut rows: Vec<(String, WinAct, String)> = sh
            .trophies
            .iter()
            .filter_map(|t| trophies::info(*t))
            .map(|t| (t.name.clone(), WinAct::Info, t.text.clone()))
            .collect();
        if rows.is_empty() {
            rows.push((
                "No trophies yet".into(),
                WinAct::Info,
                "Trophies appear here by themselves: bosses felled, Gold trial ranks, Sounding depths, masteries and more.".into(),
            ));
        }
        rows.push(("Close".into(), WinAct::Close, String::new()));
        let title = format!("{}'s trophies", self.lodging_owner_name(s));
        self.lodging_window_open(s, WinKind::Trophies, &title, rows, false);
    }

    fn lodging_book_window(&mut self, s: &mut Session) {
        let book = self.character.lodging.book.clone();
        let mut rows: Vec<(String, WinAct, String)> = book
            .iter()
            .rev()
            .map(|n| {
                (
                    format!("{}: {}", n.from, n.text),
                    WinAct::Info,
                    n.text.clone(),
                )
            })
            .collect();
        if rows.is_empty() {
            rows.push((
                "Nobody has signed it yet".into(),
                WinAct::Info,
                String::new(),
            ));
        } else {
            rows.push((
                "Clear the guest book".into(),
                WinAct::ClearBook,
                String::new(),
            ));
        }
        rows.push(("Close".into(), WinAct::Close, String::new()));
        self.lodging_window_open(s, WinKind::Book, "Your guest book", rows, false);
    }

    fn lodging_sign_window(&mut self, s: &mut Session) {
        let mut rows: Vec<(String, WinAct, String)> = [
            "What a lovely room!",
            "So cosy. I'm never leaving.",
            "Those trophies!",
            "Great taste in rugs.",
            "Thanks for having me!",
        ]
        .iter()
        .map(|t| ((*t).to_owned(), WinAct::Say((*t).to_owned()), String::new()))
        .collect();
        rows.push(("Send what I typed".into(), WinAct::SendTyped, String::new()));
        rows.push(("Close".into(), WinAct::Close, String::new()));
        let owner = self.lodging_owner_name(s);
        self.lodging_window_open(
            s,
            WinKind::Sign,
            &format!("Sign {owner}'s guest book"),
            rows,
            true,
        );
    }
}
