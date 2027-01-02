//! Professions in play: resource nodes in the zone (each player harvests their own copy),
//! the skill checks (mini-games) drawn over the node, timed buffs from meals / feasts /
//! coatings, bombs, recipe notes, camp-fire feasts for the party, other players' gathering
//! animation and loot pops, and the test hooks (`--prof-test`, `--prof-bot`).
//!
//! Pure rules are in `logic/prof/`; station screens in `game/prof_station.rs`.
//!
//! Hooks for other systems (quests, achievements): [`Game::on_gathered`], [`Game::on_crafted`]
//! and [`Game::on_caught`] are called once per finished harvest / craft / catch.

use std::collections::BTreeMap;

use coop_protocol::{ClientMsg, GameEvent, PlayerId};
use godot::classes::{
    CanvasLayer, ColorRect, Control, HBoxContainer, Input, Label, Line2D, Node2D, PanelContainer,
    Sprite2D, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::assist;
use crate::logic::deeds::notes;
use crate::logic::interact::{Candidate, Source};
use crate::logic::items::{DefId, Item, item_def};
use crate::logic::loot::Drop;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::prof::buffs::{ActiveBuffs, Coating, potency};
use crate::logic::prof::data::{ConsumableKind, GameKind, prof};
use crate::logic::prof::minigame::{Dir, GameInput, Hit, MiniGame, Status, View};
use crate::logic::prof::nodes::{self, Gate};
use crate::logic::zone::ObjKind;
use crate::nodes::sheet_sprite::{PROPS_MANIFEST, SheetSprite};
use crate::nodes::zone_view::z;
use crate::nodes::{audio, fx, glyphs, gv, prefs, theme};

/// How close (px, feet to node) you must stand to work a node / use a station.
const REACH: f32 = 26.0;
const STATION_REACH: f32 = 24.0;
/// After a check ends, Up doesn't start the next one for this long (s).
const RESTART_LOCK: f32 = 0.6;

/// Pools are wide: fish from the bank.
fn reach_of(kind: &str) -> f32 {
    if kind.ends_with("pool") { 36.0 } else { REACH }
}

/// One node of the current zone (this player's copy).
struct NodeInst {
    id: String,
    kind: String,
    pos: V2,
    forced_rich: bool,
    /// Rich by the level file (what `forced_rich` returns to after a Glowfall).
    level_rich: bool,
    root: Gd<Node2D>,
    sprite: Option<SheetSprite>,
    sparkle_t: f32,
    /// Shown state: (ready, rich).
    shown: Option<(bool, bool)>,
}

struct StationInst {
    station: String,
    pos: V2,
    sprite: Option<SheetSprite>,
}

/// The check being played.
struct Active {
    node: usize,
    game: MiniGame,
    catch: Option<DefId>,
    rich: bool,
    hp: i32,
    t: f32,
    view: GameView,
    line: Option<Gd<Line2D>>,
}

/// Another player working a node (for their animation).
struct RemoteGather {
    pos: V2,
    skill: String,
    t: f32,
    line: Option<Gd<Line2D>>,
}

/// A small floating "+2 Copper Ore" icon.
struct Pop {
    node: Gd<Node2D>,
    t: f32,
}

/// The mini-game panel drawn over the node (world space).
pub(super) struct GameView {
    root: Gd<Node2D>,
    bar: Gd<ColorRect>,
    zone: Gd<ColorRect>,
    perfect: Gd<ColorRect>,
    marker: Gd<ColorRect>,
    fill: Gd<ColorRect>,
    info: Gd<Label>,
    prompts: Gd<VBoxContainer>,
    /// The backing around `prompts`.
    prompt_panel: Gd<PanelContainer>,
    prompt_key: String,
}

const BAR_W: f32 = 64.0;
const BAR_H: f32 = 6.0;

fn rect(parent: &mut Gd<Node2D>, pos: Vector2, size: Vector2, c: Color) -> Gd<ColorRect> {
    let mut r = ColorRect::new_alloc();
    r.set_position(pos);
    r.set_size(size);
    r.set_color(c);
    r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
    parent.add_child(&r);
    r
}

impl GameView {
    pub(super) fn new(world: &mut Gd<CanvasLayer>, at: V2) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("ProfCheck");
        root.set_z_index(40);
        root.set_position(gv(at));
        world.add_child(&root);
        let x0 = -BAR_W / 2.0;
        let _frame = rect(
            &mut root,
            Vector2::new(x0 - 2.0, -2.0),
            Vector2::new(BAR_W + 4.0, BAR_H + 4.0),
            theme::alpha(theme::COL_PIT, 0.9),
        );
        let bar = rect(
            &mut root,
            Vector2::new(x0, 0.0),
            Vector2::new(BAR_W, BAR_H),
            theme::COL_WELL,
        );
        let fill = rect(
            &mut root,
            Vector2::new(x0, 0.0),
            Vector2::new(0.0, BAR_H),
            theme::good(),
        );
        let zone = rect(
            &mut root,
            Vector2::new(x0, 0.0),
            Vector2::new(1.0, BAR_H),
            theme::COL_PROGRESS,
        );
        let perfect = rect(
            &mut root,
            Vector2::new(x0, 0.0),
            Vector2::new(1.0, BAR_H),
            theme::COL_HOT,
        );
        let marker = rect(
            &mut root,
            Vector2::new(x0, -2.0),
            Vector2::new(2.0, BAR_H + 4.0),
            theme::text(),
        );
        let mut info = Label::new_alloc();
        info.set_position(Vector2::new(x0 - 8.0, BAR_H + 2.0));
        info.set_size(Vector2::new(BAR_W + 16.0, 10.0));
        info.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        info.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        info.add_theme_color_override("font_outline_color", theme::COL_INK);
        info.add_theme_constant_override("outline_size", 2);
        crate::nodes::theme::text_shadow(&mut info);
        theme::use_outline_font(&mut info);
        root.add_child(&info);
        let mut prompts = VBoxContainer::new_alloc();
        prompts.add_theme_constant_override("separation", 1);
        let mut prompt_panel = glyphs::prompt_panel(&prompts);
        theme::apply(&mut prompt_panel);
        prompt_panel.set_visible(false);
        root.add_child(&prompt_panel);
        Self {
            root,
            bar,
            zone,
            perfect,
            marker,
            fill,
            info,
            prompts,
            prompt_panel,
            prompt_key: String::new(),
        }
    }

    pub(super) fn set_prompts(&mut self, lines: &[(&'static str, &'static str)]) {
        let key: String = lines.iter().map(|(a, t)| format!("{a}{t}")).collect();
        let key = format!("{key}{}", crate::nodes::prefs::epoch());
        if key == self.prompt_key {
            return;
        }
        self.prompt_key = key;
        for mut c in self.prompts.get_children().iter_shared() {
            // Out of the box at once, so the backing below is sized for the new lines only.
            self.prompts.remove_child(&c);
            c.queue_free();
        }
        for (action, text) in lines {
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", 2);
            let mut g = glyphs::action_glyph(action);
            g.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
            row.add_child(&g);
            let mut l = Label::new_alloc();
            l.set_text(*text);
            l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            l.add_theme_color_override("font_color", theme::text());
            l.add_theme_color_override("font_outline_color", theme::COL_INK);
            l.add_theme_constant_override("outline_size", 2);
            crate::nodes::theme::text_shadow(&mut l);
            theme::use_outline_font(&mut l);
            row.add_child(&l);
            self.prompts.add_child(&row);
        }
        let n = lines.len() as f32;
        self.prompt_panel.set_visible(!lines.is_empty());
        self.prompt_panel
            .set_position(Vector2::new(-BAR_W / 2.0 - 10.0, -6.0 - 15.0 * n));
        self.prompt_panel.reset_size();
    }

    pub(super) fn show(&mut self, v: View) {
        let x0 = -BAR_W / 2.0;
        let at = |u: f32| x0 + u.clamp(0.0, 1.0) * BAR_W;
        let hide = |r: &mut Gd<ColorRect>| r.set_size(Vector2::new(0.0, BAR_H));
        match v {
            View::Bar {
                marker,
                zone_c,
                zone_w,
                perfect_w,
                got,
                need,
                left,
            } => {
                self.zone
                    .set_position(Vector2::new(at(zone_c - zone_w), 0.0));
                self.zone
                    .set_size(Vector2::new(zone_w * 2.0 * BAR_W, BAR_H));
                self.perfect
                    .set_position(Vector2::new(at(zone_c - perfect_w), 0.0));
                self.perfect
                    .set_size(Vector2::new(perfect_w * 2.0 * BAR_W, BAR_H));
                self.marker
                    .set_position(Vector2::new(at(marker) - 1.0, -2.0));
                hide(&mut self.fill);
                self.info.set_text(&format!("{got}/{need}  swings {left}"));
            }
            View::Pulse {
                ripe,
                threshold,
                got,
                need,
                bruises,
            } => {
                self.fill.set_size(Vector2::new(ripe * BAR_W, BAR_H));
                let open = ripe >= threshold;
                self.fill.set_color(if open {
                    theme::good()
                } else {
                    theme::good().darkened(0.4)
                });
                self.zone.set_position(Vector2::new(at(threshold), 0.0));
                self.zone
                    .set_size(Vector2::new((1.0 - threshold) * BAR_W, BAR_H));
                self.zone.set_color(theme::alpha(theme::COL_PROGRESS, 0.47));
                hide(&mut self.perfect);
                self.marker.set_position(Vector2::new(at(ripe) - 1.0, -2.0));
                let b = if bruises > 0 {
                    format!("  bruised {bruises}/3")
                } else {
                    String::new()
                };
                self.info.set_text(&format!("cut {got}/{need}{b}"));
            }
            View::Line {
                tension,
                lo,
                hi,
                dist,
                pulling,
                slack,
            } => {
                self.zone.set_position(Vector2::new(at(lo), 0.0));
                self.zone.set_size(Vector2::new((hi - lo) * BAR_W, BAR_H));
                self.zone.set_color(theme::alpha(theme::COL_LINK, 0.8));
                hide(&mut self.perfect);
                self.fill
                    .set_size(Vector2::new((1.0 - dist.min(1.0)) * BAR_W, 2.0));
                self.fill.set_position(Vector2::new(x0, BAR_H + 1.0));
                self.fill.set_color(theme::good());
                self.marker
                    .set_position(Vector2::new(at(tension) - 1.0, -2.0));
                self.marker.set_color(if tension > hi {
                    theme::bad()
                } else {
                    theme::text()
                });
                let mut t = if pulling {
                    "It pulls!".to_owned()
                } else {
                    "tension".to_owned()
                };
                if slack > 0.3 {
                    t = "Too slack!".to_owned();
                }
                self.info.set_text(&t);
            }
            View::Arrows {
                dir,
                left,
                got,
                need,
            } => {
                self.fill.set_size(Vector2::new(left * BAR_W, BAR_H));
                self.fill.set_color(if left < 0.3 {
                    theme::bad()
                } else {
                    theme::good()
                });
                hide(&mut self.zone);
                hide(&mut self.perfect);
                self.marker.set_position(Vector2::new(at(left) - 1.0, -2.0));
                let way = match dir {
                    Dir::Left => "left",
                    Dir::Right => "right",
                    Dir::Up => "up",
                    Dir::Down => "down",
                };
                self.info.set_text(&format!("pry {way}  {got}/{need}"));
            }
        }
        let _ = &self.bar;
    }

    pub(super) fn free(&mut self) {
        self.root.queue_free();
    }
}

/// Per-session professions state (everything here is this player's own).
pub(super) struct ProfSession {
    pub buffs: ActiveBuffs,
    /// World-space UI above the darkened world (mini-game bars, loot pops, fishing lines): a
    /// canvas layer that follows the camera, so `CanvasModulate` doesn't touch it.
    world_ui: Gd<CanvasLayer>,
    nodes: Vec<NodeInst>,
    stations: Vec<StationInst>,
    active: Option<Active>,
    /// A check knocked out of your hands: (node index, check), resumable for a few seconds.
    resume: Option<(usize, MiniGame, f32)>,
    remotes: BTreeMap<PlayerId, RemoteGather>,
    pops: Vec<Pop>,
    hud: Gd<HBoxContainer>,
    hud_key: String,
    prompts: BTreeMap<String, &'static str>,
    pub(super) test: Option<super::prof_test::ProfTest>,
    regen_t: f32,
    pub(super) focus: Option<super::prof_station::FocusRun>,
    last_hp: i32,
    /// Seconds after a check ends during which Up doesn't start another one (the presses
    /// that played the check, e.g. a pry Up, must not restart it).
    restart_lock: f32,
}

impl ProfSession {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut hud = HBoxContainer::new_alloc();
        hud.set_name("ProfBuffs");
        hud.add_theme_constant_override("separation", 3);
        hud.set_position(Vector2::new(8.0, 62.0));
        hud.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        layer.add_child(&hud);
        let mut world_ui = CanvasLayer::new_alloc();
        world_ui.set_name("ProfWorldUi");
        world_ui.set_layer(4);
        world_ui.set_follow_viewport(true);
        if let Some(mut parent) = layer.get_parent() {
            parent.add_child(&world_ui);
        }
        Self {
            buffs: ActiveBuffs::default(),
            world_ui,
            nodes: Vec::new(),
            stations: Vec::new(),
            active: None,
            resume: None,
            remotes: BTreeMap::new(),
            pops: Vec::new(),
            hud,
            hud_key: String::new(),
            prompts: BTreeMap::new(),
            test: None,
            regen_t: 0.0,
            focus: None,
            last_hp: 0,
            restart_lock: 0.0,
        }
    }

    pub fn free(&mut self) {
        self.hud.queue_free();
        self.world_ui.queue_free();
        for mut p in self.pops.drain(..) {
            p.node.queue_free();
        }
        if let Some(mut f) = self.focus.take() {
            f.free();
        }
    }

    /// True while a check is being played (movement input is held).
    /// The layer over the darkened world, for checks that are not at a node.
    pub(super) fn world_ui(&self) -> Gd<CanvasLayer> {
        self.world_ui.clone()
    }

    pub fn busy(&self) -> bool {
        self.active.is_some()
    }

    fn prompt(&mut self, text: String) -> &'static str {
        if let Some(p) = self.prompts.get(&text) {
            return p;
        }
        let leaked: &'static str = Box::leak(text.clone().into_boxed_str());
        self.prompts.insert(text, leaked);
        leaked
    }

    /// Light sources for this frame (nodes glint so they can be found in the dark, rich ones
    /// brighter; crystal seams, glow / slag pools, embers and the stations light their
    /// surroundings).
    pub fn push_lights(&self, l: &mut crate::nodes::lighting::Lighting) {
        use crate::nodes::lighting::{LightSize, Source};
        for n in &self.nodes {
            let Some((ready, rich)) = n.shown else {
                continue;
            };
            if !ready {
                continue;
            }
            let Some(def) = prof().node(&n.kind) else {
                continue;
            };
            let (color, glow) = match def.sprite.1.as_str() {
                "prism" | "glow" => (Color::from_rgba(0.45, 1.0, 0.95, 1.0), 0.55),
                "glowquartz" | "starsteel" | "prismbloom" => {
                    (Color::from_rgba(0.75, 0.85, 1.0, 1.0), 0.5)
                }
                "cinderite" | "slag" | "emberroot" | "boiler" => {
                    (Color::from_rgba(1.0, 0.55, 0.25, 1.0), 0.55)
                }
                "glimmercap" => (Color::from_rgba(0.5, 1.0, 0.9, 1.0), 0.45),
                _ => (Color::from_rgba(1.0, 0.9, 0.7, 1.0), 0.3),
            };
            let (energy, size) = if rich {
                (glow + 0.35, LightSize::Small)
            } else {
                (glow, LightSize::Glint)
            };
            let at = gv(n.pos) + Vector2::new(0.0, -8.0);
            l.clear.push(crate::logic::atmosphere::Clear::new(
                n.pos - V2::new(0.0, 8.0),
                V2::new(8.0, 9.0),
                38.0,
            ));
            l.push(Source::new(at, color, energy, size).halo(if rich { 0.3 } else { 0.12 }));
        }
        for st in &self.stations {
            let at = gv(st.pos);
            let s = match st.station.as_str() {
                "still" => Source::new(
                    at + Vector2::new(0.0, -14.0),
                    Color::from_rgba(0.6, 1.0, 0.55, 1.0),
                    0.5,
                    LightSize::Small,
                ),
                "campfire" => Source::new(
                    at + Vector2::new(0.0, -8.0),
                    Color::from_rgba(1.0, 0.6, 0.3, 1.0),
                    0.9,
                    LightSize::Medium,
                )
                .flicker(0.09),
                _ => Source::new(
                    at + Vector2::new(0.0, -10.0),
                    Color::from_rgba(1.0, 0.62, 0.32, 1.0),
                    0.8,
                    LightSize::Medium,
                )
                .flicker(0.07),
            };
            l.push(s);
        }
    }

    /// Node positions of the zone (tests, the smoke bots).
    pub fn node_list(&self) -> Vec<(String, String, V2)> {
        self.nodes
            .iter()
            .map(|n| (n.id.clone(), n.kind.clone(), n.pos))
            .collect()
    }

    pub fn station_list(&self) -> Vec<(String, V2)> {
        self.stations
            .iter()
            .map(|s| (s.station.clone(), s.pos))
            .collect()
    }
}

fn skill_num(skill: &str) -> u8 {
    crate::logic::skills::skills()
        .skill(skill)
        .map_or(0, |s| s.num)
}

fn skill_by_num(num: u8) -> String {
    crate::logic::skills::skills()
        .skill_by_num(num)
        .map_or_else(String::new, |s| s.id.clone())
}

pub(super) fn just(action: &str) -> bool {
    Input::singleton().is_action_just_pressed(action)
}

thread_local! {
    /// Settings -> Access -> Fishing reel: Tap to toggle keeps reeling between taps.
    static REEL_LATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The reel's prompt follows Settings -> Access -> Fishing reel.
fn reel_prompts(mut p: Vec<(&'static str, &'static str)>) -> Vec<(&'static str, &'static str)> {
    if crate::nodes::prefs::access().reel == crate::logic::prefs::HoldMode::Toggle {
        for (_, what) in &mut p {
            if *what == "hold: reel" {
                *what = "tap: reel on / off";
            }
        }
    }
    p
}

/// Real input for a check.
pub(super) fn read_game_input() -> GameInput {
    let i = Input::singleton();
    let dir = Dir::ALL
        .into_iter()
        .find(|d| i.is_action_just_pressed(d.action()));
    let primary = i.is_action_just_pressed("attack");
    let primary_held =
        if crate::nodes::prefs::access().reel == crate::logic::prefs::HoldMode::Toggle {
            REEL_LATCH.with(|l| {
                if primary {
                    l.set(!l.get());
                    godot_print!("[prof] reel toggled: {}", l.get());
                }
                l.get()
            })
        } else {
            i.is_action_pressed("attack")
        };
    GameInput {
        primary,
        primary_held,
        secondary: i.is_action_just_pressed("jump"),
        dir,
    }
}

impl Game {
    // -- zone ---------------------------------------------------------------------------------

    /// Builds this player's copies of the zone's nodes and its stations (zone entry).
    pub(super) fn prof_enter_zone(&mut self, s: &mut Session) {
        self.prof_cancel(s, None);
        s.prof.resume = None;
        s.prof.nodes.clear();
        s.prof.stations.clear();
        for (_, mut r) in std::mem::take(&mut s.prof.remotes) {
            if let Some(l) = &mut r.line {
                l.queue_free();
            }
        }
        let Some(mut root) = s.zone.root.clone() else {
            return;
        };
        let zone = s.zone.zone().clone();
        let p = prof();
        for o in &zone.objects {
            match &o.kind {
                ObjKind::Node { kind, rich } => {
                    let Some(def) = p.node(kind) else {
                        godot_warn!("[prof] {}: unknown node kind `{kind}`", o.id);
                        continue;
                    };
                    let mut node = Node2D::new_alloc();
                    node.set_name(&o.id.replace('/', "_"));
                    node.set_z_index(z::PROPS);
                    node.set_position(gv(o.feet()));
                    let sprite = SheetSprite::new(PROPS_MANIFEST, &def.sprite.0, &def.sprite.1);
                    match &sprite {
                        Some(sp) => node.add_child(&sp.sprite),
                        None => godot_warn!("[prof] sheet {} missing", def.sprite.0),
                    }
                    root.add_child(&node);
                    s.prof.nodes.push(NodeInst {
                        id: o.id.clone(),
                        kind: kind.clone(),
                        pos: o.feet(),
                        forced_rich: *rich,
                        level_rich: *rich,
                        root: node,
                        sprite,
                        sparkle_t: 0.0,
                        shown: None,
                    });
                }
                ObjKind::Craft(id) => {
                    let Some(def) = p.station(id) else {
                        godot_warn!("[prof] {}: unknown station `{id}`", o.id);
                        continue;
                    };
                    let mut node = Node2D::new_alloc();
                    node.set_name(&o.id.replace('/', "_"));
                    node.set_z_index(z::PROPS);
                    node.set_position(gv(o.feet()));
                    let sprite = SheetSprite::new(PROPS_MANIFEST, &def.sprite, "idle");
                    if let Some(sp) = &sprite {
                        node.add_child(&sp.sprite);
                    }
                    root.add_child(&node);
                    s.prof.stations.push(StationInst {
                        station: id.clone(),
                        pos: o.feet(),
                        sprite,
                    });
                }
                _ => {}
            }
        }
        if !s.prof.nodes.is_empty() || !s.prof.stations.is_empty() {
            godot_print!(
                "[prof] zone {}: {} nodes, stations [{}]",
                zone.id,
                s.prof.nodes.len(),
                s.prof
                    .stations
                    .iter()
                    .map(|st| st.station.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        self.character.prof.prune(Self::unix_now());
    }

    fn unix_now() -> f64 {
        godot::classes::Time::singleton().get_unix_time_from_system()
    }

    fn who_seed(&self) -> u32 {
        nodes::player_seed(&self.character.name)
    }

    fn node_rich(&self, n: &NodeInst) -> bool {
        let b = self
            .character
            .bonuses()
            .prof_of(prof().node(&n.kind).map_or("", |d| d.skill.as_str()));
        n.forced_rich
            || nodes::is_rich(
                prof(),
                &n.id,
                self.character.prof.cycle(&n.id),
                self.who_seed(),
                &b,
            )
    }

    // -- per tick ------------------------------------------------------------------------------

    /// Input override while a check runs: the character stands still.
    pub(super) fn prof_input(&self, s: &Session) -> Option<MoveInput> {
        s.prof.busy().then(MoveInput::default)
    }

    /// Nodes, checks, buffs, remote animations, HUD (after the zone tick).
    pub(super) fn prof_tick(&mut self, s: &mut Session, dt: f32) {
        self.prof_test_tick(s, dt);
        self.prof_buffs_tick(s, dt);
        self.prof_nodes_visuals(s, dt);
        self.prof_remotes_tick(s, dt);
        if s.prof.active.is_some() {
            self.prof_active_tick(s, dt);
        } else {
            self.prof_idle_tick(s);
        }
        if let Some((_, _, t)) = &mut s.prof.resume {
            *t -= dt;
            if *t <= 0.0 {
                s.prof.resume = None;
            }
        }
        s.prof.last_hp = s.player.bind().hp;
        s.prof.restart_lock = (s.prof.restart_lock - dt).max(0.0);
        // Camp-fires crackle (positional; culled by distance like other world loops).
        let feet = s.player.bind().feet();
        let fire = s
            .prof
            .stations
            .iter()
            .filter(|st| st.station == "campfire")
            .map(|st| st.pos)
            .min_by(|a, b| (*a - feet).length().total_cmp(&(*b - feet).length()))
            .filter(|p| (*p - feet).length() < 240.0);
        audio::set_loop(
            "campfire",
            crate::logic::audio::ev::CAMPFIRE_LOOP,
            fire,
            false,
        );
        self.prof_hud(s);
    }

    fn prof_buffs_tick(&mut self, s: &mut Session, dt: f32) {
        // (A meal waits until the duel is over: its end would change our Max HP in the middle of it.)
        if s.coop.duel.on() {
            return;
        }
        let had_meal = s.prof.buffs.meal.is_some();
        let heal_pct = s.prof.buffs.tick(dt);
        if heal_pct > 0 && s.player.bind().alive() {
            let mut p = s.player.bind_mut();
            let amount = (p.max_hp * heal_pct / 100).max(1);
            if p.hp < p.max_hp {
                p.heal(amount);
            }
        }
        if had_meal && s.prof.buffs.meal.is_none() {
            s.rpg.hud.push("Your meal wore off", theme::dim());
            godot_print!("[prof] meal wore off");
            self.apply_character(s);
        }
        s.prof.regen_t += dt;
    }

    fn prof_nodes_visuals(&mut self, s: &mut Session, dt: f32) {
        let now = Self::unix_now();
        let mut infos = Vec::new();
        for (i, n) in s.prof.nodes.iter().enumerate() {
            let Some(def) = prof().node(&n.kind) else {
                continue;
            };
            let b = self.character.bonuses().prof_of(&def.skill);
            let ready = self.character.prof.ready(&n.id, def, now, &b);
            infos.push((i, ready, ready && self.node_rich(n)));
        }
        for (i, ready, rich) in infos {
            let n = &mut s.prof.nodes[i];
            if let Some(sp) = &mut n.sprite {
                sp.advance(dt);
            }
            if n.shown != Some((ready, rich)) {
                n.shown = Some((ready, rich));
                let col = match (ready, rich) {
                    (false, _) => Color::from_rgba(0.45, 0.42, 0.5, 0.75),
                    (true, true) => Color::from_rgb(1.25, 1.12, 0.75),
                    (true, false) => Color::WHITE,
                };
                n.root.set_modulate(col);
                if let Some(sp) = &mut n.sprite {
                    let want = if ready {
                        prof()
                            .node(&n.kind)
                            .map_or("idle".to_owned(), |d| d.sprite.1.clone())
                    } else {
                        "spent".to_owned()
                    };
                    if sp.has_anim(&want) {
                        sp.play(&want);
                    }
                }
            }
            if rich && ready {
                n.sparkle_t -= dt;
                if n.sparkle_t <= 0.0 {
                    n.sparkle_t = 1.6;
                    let at = n.pos;
                    s.combat.fx.bind_mut().play("glint_rich", "", at, 1.0);
                }
            }
        }
        for st in &mut s.prof.stations {
            if let Some(sp) = &mut st.sprite {
                sp.advance(dt);
            }
        }
        // Loot pops rise and fade.
        s.prof.pops.retain_mut(|p| {
            p.t += dt;
            let y = p.node.get_position().y - 14.0 * dt;
            let x = p.node.get_position().x;
            p.node.set_position(Vector2::new(x, y));
            let a = (1.6 - p.t).clamp(0.0, 1.0);
            p.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            if p.t >= 1.6 {
                p.node.queue_free();
                false
            } else {
                true
            }
        });
    }

    /// A check or a focus hit is being played (Up belongs to it).
    pub(super) fn prof_busy(&self, s: &Session) -> bool {
        s.prof.active.is_some() || s.prof.focus.is_some()
    }

    /// Stations and resource nodes the player could use, for the interaction arbiter.
    pub(super) fn prof_candidates(&self, s: &Session, _feet: V2, out: &mut Vec<Candidate>) {
        for (i, st) in s.prof.stations.iter().enumerate() {
            out.push(
                Candidate::new(Source::Station, i, st.pos, STATION_REACH).vertical(20.0, 20.0),
            );
        }
        let now = Self::unix_now();
        for (i, n) in s.prof.nodes.iter().enumerate() {
            let usable = prof().node(&n.kind).is_some_and(|def| {
                let level = self.character.skill_level(&def.skill);
                let b = self.character.bonuses().prof_of(&def.skill);
                nodes::gate(&self.character.prof, &n.id, def, level, now, &b).is_none()
            });
            out.push(
                Candidate::new(Source::Node, i, n.pos, reach_of(&n.kind))
                    .vertical(20.0, 20.0)
                    .usable(usable),
            );
        }
    }

    /// The arbiter's station or node: the prompt, and Up to start.
    fn prof_idle_tick(&mut self, s: &mut Session) {
        let alive = s.player.bind().alive();
        if !alive || s.zone.overlay_open() || s.zone.fade_active() {
            return;
        }
        if let Some(si) = s.interact.of(Source::Station) {
            let st = s.prof.stations[si].station.clone();
            let verb = match st.as_str() {
                "still" => "Up: brew at the still",
                "campfire" => "Up: cook at the camp-fire",
                _ => "Up: cook in the kitchen",
            };
            s.zone.prompt = Some(verb);
            if s.interact.pressed_on(Source::Station, si) {
                self.prof_open_station(s, &st);
            }
            return;
        }
        let Some(i) = s.interact.of(Source::Node) else {
            return;
        };
        let (id, kind) = (s.prof.nodes[i].id.clone(), s.prof.nodes[i].kind.clone());
        let now = Self::unix_now();
        let Some(def) = prof().node(&kind) else {
            return;
        };
        let level = self.character.skill_level(&def.skill);
        let b = self.character.bonuses().prof_of(&def.skill);
        let skill_name = crate::logic::skills::skills()
            .skill(&def.skill)
            .map_or(def.skill.clone(), |d| d.name.clone());
        let text = match nodes::gate(&self.character.prof, &id, def, level, now, &b) {
            Some(Gate::Level(l)) => format!("{}: needs {skill_name} {l}", def.name),
            Some(Gate::Respawning(w)) => format!("{}: grows back in {:.0} s", def.name, w.ceil()),
            None => format!("Up: {} the {}", def.game.verb(), def.name),
        };
        s.zone.prompt = Some(s.prof.prompt(text));
        if s.interact.pressed_on(Source::Node, i) && s.prof.restart_lock <= 0.0 {
            self.prof_start(s, i);
        }
    }

    /// Starts the check at node `i` (if this player's copy is ready and the level allows).
    pub(super) fn prof_start(&mut self, s: &mut Session, i: usize) -> bool {
        let Some(n) = s.prof.nodes.get(i) else {
            return false;
        };
        let (id, kind, pos) = (n.id.clone(), n.kind.clone(), n.pos);
        let Some(def) = prof().node(&kind) else {
            return false;
        };
        let level = self.character.skill_level(&def.skill);
        let b = self.character.bonuses().prof_of(&def.skill);
        let now = Self::unix_now();
        if let Some(g) = nodes::gate(&self.character.prof, &id, def, level, now, &b) {
            godot_print!("[prof] can't work {id}: {g:?}");
            ui_bad(
                s,
                match g {
                    Gate::Level(_) => "Your skill is too low for this one",
                    Gate::Respawning(_) => "Nothing left here yet",
                },
            );
            return false;
        }
        let rich = self.node_rich(&s.prof.nodes[i]);
        let resumed = match s.prof.resume.take() {
            Some((ri, g, _)) if ri == i => Some(g),
            _ => None,
        };
        let seed = s.rng.next_u32();
        let catch = (def.game == GameKind::Reel)
            .then(|| nodes::pick_catch(def, level, b.rare_find_pct, &mut s.rng))
            .flatten();
        let game = resumed.unwrap_or_else(|| {
            MiniGame::new(
                &prof().tuning,
                def.game,
                def.tier,
                b.window_pct,
                catch.and_then(|c| prof().fish(c)),
                seed,
            )
        });
        let catch = match &game {
            MiniGame::Reel(r) => Some(r.catch),
            _ => catch,
        };
        let mut view = GameView::new(&mut s.prof.world_ui, pos - V2::new(0.0, 52.0));
        view.set_prompts(&reel_prompts(game.prompts()));
        let line = (def.game == GameKind::Reel).then(|| {
            let mut l = Line2D::new_alloc();
            l.set_width(1.0);
            l.set_default_color(Color::from_rgba8(236, 236, 244, 230));
            l.set_z_index(20);
            s.prof.world_ui.add_child(&l);
            l
        });
        let hp = s.player.bind().hp;
        s.prof.active = Some(Active {
            node: i,
            game,
            catch,
            rich,
            hp,
            t: 0.0,
            view,
            line,
        });
        godot_print!(
            "[prof] start {id} ({kind}, {:?} tier {}) {} lvl {level}{}",
            def.game,
            def.tier,
            def.skill,
            if rich { " rich" } else { "" }
        );
        Self::cosmetic_gather_pose(s, &def.skill, true);
        s.send(ClientMsg::Event(GameEvent::Gathering {
            node: id,
            skill: skill_num(&def.skill),
            active: true,
        }));
        true
    }

    fn prof_active_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut a) = s.prof.active.take() else {
            return;
        };
        a.t += dt;
        let (node_id, kind, pos) = {
            let n = &s.prof.nodes[a.node];
            (n.id.clone(), n.kind.clone(), n.pos)
        };
        let Some(def) = prof().node(&kind) else {
            a.view.free();
            return;
        };
        let (feet, alive, hp) = {
            let p = s.player.bind();
            (p.feet(), p.alive(), p.hp)
        };
        // Walking away, dying, or the cancel button ends it.
        let cancel = !self.opts.bot && !self.prof_test_active(s) && just("dash");
        if !alive || cancel || (feet.x - pos.x).abs() > reach_of(&kind) * 2.5 {
            self.prof_end(s, a, &node_id, def.skill.clone(), Some("Stopped"));
            return;
        }
        // Hit while gathering.
        if hp < a.hp {
            let reason = a.game.hurt(def.fragile);
            a.hp = hp;
            if let Some(r) = reason {
                godot_print!("[prof] interrupted at {node_id}: {r}");
                if !def.fragile && !matches!(a.game, MiniGame::Reel(_) | MiniGame::Cut(_)) {
                    s.prof.resume = Some((a.node, a.game.clone(), 6.0));
                }
                self.prof_end(s, a, &node_id, def.skill.clone(), Some(r));
                return;
            }
        }
        a.hp = hp;
        let bot = self.opts.prof_bot || self.prof_test_active(s);
        let input = if bot && self.opts.prof_shots.is_some() && a.t < 0.9 {
            // (Screenshots: let the check run a moment before the bot plays it.)
            GameInput::default()
        } else if bot {
            a.game.bot()
        } else if self.menu_is_open() {
            GameInput::default()
        } else {
            read_game_input()
        };
        let st = a.game.tick(assist::check_dt(dt, prefs::timing()), input);
        if st != Status::Running {
            REEL_LATCH.with(|l| l.set(false));
        }
        if let Some(hit) = a.game.take_hit() {
            let crystal = kind.ends_with("_seam");
            self.prof_hit_fx(s, def.game, pos, hit, crystal);
        }
        // The reel clicks while you wind it in.
        let reeling =
            matches!(a.game, MiniGame::Reel(_)) && input.primary_held && st == Status::Running;
        audio::set_loop(
            "prof_reel",
            crate::logic::audio::ev::PROF_REEL_LOOP,
            reeling.then_some(pos),
            true,
        );
        a.view.show(a.game.view());
        a.view.set_prompts(&reel_prompts(a.game.prompts()));
        // Fishing line from the player to the pool, bobbing.
        if let Some(l) = &mut a.line {
            let hand = feet - V2::new(-6.0 * f32::from(s.player.bind().facing()), 18.0);
            let bob = crate::nodes::prefs::still((a.t * 6.0).sin() * 1.5, 0.0);
            l.clear_points();
            l.add_point(gv(hand));
            l.add_point(gv(V2::new((hand.x + pos.x) / 2.0, hand.y - 10.0)));
            l.add_point(gv(pos - V2::new(0.0, 3.0 - bob)));
        }
        // Plants open and close with the check.
        if let (MiniGame::Cut(c), Some(sp)) = (&a.game, &mut s.prof.nodes[a.node].sprite) {
            let r = c.ripe();
            sp.sprite
                .set_scale(Vector2::new(1.0 + 0.12 * r, 0.9 + 0.2 * r));
        }
        match st {
            Status::Running => s.prof.active = Some(a),
            Status::Failed(reason) => {
                godot_print!("[prof] failed at {node_id}: {reason}");
                if reason == "The line snapped!" {
                    audio::play(crate::logic::audio::ev::PROF_LINE_SNAP);
                }
                self.prof_end(s, a, &node_id, def.skill.clone(), Some(reason));
            }
            Status::Done(outcome) => {
                if matches!(a.game, MiniGame::Reel(_)) {
                    audio::play(crate::logic::audio::ev::PROF_SPLASH);
                }
                let catch = a.catch;
                let rich = a.rich;
                self.prof_end(s, a, &node_id, def.skill.clone(), None);
                self.prof_harvest(s, &node_id, &kind, pos, outcome, rich, catch);
            }
        }
    }

    fn prof_hit_fx(&mut self, s: &mut Session, game: GameKind, pos: V2, hit: Hit, crystal: bool) {
        use crate::logic::audio::ev;
        let at = pos - V2::new(0.0, 8.0);
        // Crystal seams chime instead of chinking.
        let hit_sound = match game {
            GameKind::Strike if crystal => ev::PROF_CRYSTAL,
            GameKind::Strike => ev::PROF_STRIKE,
            GameKind::Cut => ev::PROF_CUT,
            GameKind::Pry => ev::PROF_PRY,
            GameKind::Reel => ev::HIT,
        };
        match hit {
            Hit::Perfect => {
                audio::play(match game {
                    GameKind::Strike if crystal => ev::PROF_CRYSTAL,
                    GameKind::Strike => ev::PROF_STRIKE_PERFECT,
                    _ => hit_sound,
                });
                s.combat
                    .fx
                    .bind_mut()
                    .hit_spark(at, V2::new(0.0, -1.0), true);
            }
            Hit::Good => {
                audio::play(hit_sound);
                s.combat
                    .fx
                    .bind_mut()
                    .hit_spark(at, V2::new(0.0, -1.0), false);
            }
            Hit::Miss => audio::play(match game {
                GameKind::Pry => ev::PROF_JAM,
                _ => ev::UI_CANCEL,
            }),
        }
    }

    /// Ends the running check (with a reason shown if it didn't finish).
    fn prof_end(
        &mut self,
        s: &mut Session,
        mut a: Active,
        node: &str,
        skill: String,
        reason: Option<&'static str>,
    ) {
        a.view.free();
        s.prof.restart_lock = RESTART_LOCK;
        audio::set_loop(
            "prof_reel",
            crate::logic::audio::ev::PROF_REEL_LOOP,
            None,
            true,
        );
        if reason == Some("It snapped shut!") {
            audio::play(crate::logic::audio::ev::PROF_SNAP_SHUT);
        }
        if let Some(mut l) = a.line.take() {
            l.queue_free();
        }
        if let Some(sp) = &mut s.prof.nodes[a.node].sprite {
            sp.sprite.set_scale(Vector2::new(1.0, 1.0));
        }
        if let Some(r) = reason {
            s.rpg.hud.push(r, theme::dim());
        }
        Self::cosmetic_gather_pose(s, &skill, false);
        s.send(ClientMsg::Event(GameEvent::Gathering {
            node: node.to_owned(),
            skill: skill_num(&skill),
            active: false,
        }));
    }

    /// Cancels a running check (zone change, menus).
    pub(super) fn prof_cancel(&mut self, s: &mut Session, reason: Option<&'static str>) {
        if let Some(a) = s.prof.active.take() {
            let n = s
                .prof
                .nodes
                .get(a.node)
                .map(|n| (n.id.clone(), n.kind.clone()));
            let (id, kind) = n.unwrap_or_default();
            let skill = prof()
                .node(&kind)
                .map_or(String::new(), |d| d.skill.clone());
            self.prof_end(s, a, &id, skill, reason);
        }
    }

    /// A finished harvest: roll it, pop the loot, grant XP, record the respawn.
    #[allow(clippy::too_many_arguments)]
    fn prof_harvest(
        &mut self,
        s: &mut Session,
        node_id: &str,
        kind: &str,
        pos: V2,
        outcome: crate::logic::prof::minigame::Outcome,
        rich: bool,
        catch: Option<DefId>,
    ) {
        let Some(def) = prof().node(kind) else {
            return;
        };
        let level = self.character.skill_level(&def.skill);
        let b = self.character.bonuses().prof_of(&def.skill);
        let h = nodes::harvest(
            prof(),
            crate::logic::skills::skills(),
            def,
            outcome,
            level,
            rich,
            catch,
            &b,
            s.prof.buffs.gather_xp_pct(),
            &mut s.rng,
        );
        self.character
            .prof
            .record(node_id, Self::unix_now(), &h.items);
        let names: Vec<String> = h
            .items
            .iter()
            .map(|(d, n)| format!("{}x{n}", item_def(*d).map_or("?", |d| d.name)))
            .collect();
        godot_print!(
            "[prof] harvest {node_id} ({kind}) q={} perfects={} rich={} items=[{}] xp={}+{}",
            outcome.quality,
            outcome.perfects,
            rich,
            names.join(", "),
            def.skill,
            h.xp
        );
        if outcome.perfects > 0 {
            notes::add("perfect_timing", outcome.perfects);
        }
        self.skills_grant(s, &def.skill.clone(), h.xp);
        // Kinship: gathering side by side.
        let near_ally = s.remotes.values().any(|r| {
            let f = r.bind().feet();
            (f - pos).length() <= prof().near_ally_radius
        });
        if near_ally {
            let x = prof().near_ally_xp;
            self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, x);
            godot_print!("[prof] gathered near an ally: kinship");
        }
        let mut drops: Vec<Drop> = h
            .items
            .iter()
            .map(|(d, n)| Drop::Item(Item::new(*d, *n)))
            .collect();
        if def.skill == "scrounging" {
            self.charts_found(s, crate::logic::charts::loot::Source::Rubbish, &mut drops);
        }
        self.spawn_drops(
            s,
            pos - V2::new(0.0, 4.0),
            drops,
            crate::logic::pickups::POP_DELAY,
        );
        if rich {
            s.rpg.hud.push("A rich find!", theme::COL_ACCENT);
        }
        if h.rare {
            audio::play(crate::logic::audio::ev::RARE_ITEM);
        }
        if let Some((first, n)) = h.items.first() {
            s.send(ClientMsg::Event(GameEvent::Gathered {
                node: node_id.to_owned(),
                item: *first,
                count: *n,
                rich,
            }));
        }
        for (d, n) in &h.items {
            self.on_gathered(s, &def.skill.clone(), *d, *n);
            if def.game == GameKind::Reel && Some(*d) == catch {
                self.on_caught(s, *d);
                self.companion_catch(s);
            }
        }
        if let Some((d, _)) = h.items.first() {
            self.companion_harvest(s, *d);
        }
        if let Some(n) = s.prof.nodes.iter_mut().find(|n| n.id == node_id) {
            n.shown = None;
        }
        self.save_character_soon();
    }

    // -- quest / bounty hooks --------------------------------------------------------------

    /// Hook: this player gathered `count` of `item` with gathering skill `skill` (every unit of
    /// every finished harvest: the yield, extras and rare finds). Bounties count it here; other
    /// systems (quests) can listen here too.
    /// World event "Glowfall" (`game/coop_event.rs`): every node of the zone grows back at
    /// once and is rich (`on`), or goes back to its own rich roll (`!on`).
    pub(super) fn prof_glowfall(&mut self, s: &mut Session, on: bool) {
        for n in &mut s.prof.nodes {
            if on {
                self.character.prof.harvested.remove(&n.id);
            }
            n.forced_rich = on || n.level_rich;
            n.shown = None;
        }
    }

    pub(super) fn on_gathered(&mut self, s: &mut Session, skill: &str, item: DefId, count: u16) {
        self.wev_on_gathered(s, u32::from(count));
        crate::logic::bounties::on_gather(&mut self.character, skill, item, u32::from(count));
        s.quests.push(crate::logic::quests::QuestEvent::Gather {
            skill: skill.to_owned(),
            item,
            count: u32::from(count),
        });
        godot_print!("[prof] hook gathered {skill} {item} x{count}");
    }

    /// Hook: this player landed a catch (`item`) while angling (also reported by
    /// [`Self::on_gathered`]).
    pub(super) fn on_caught(&mut self, s: &mut Session, item: DefId) {
        s.quests
            .push(crate::logic::quests::QuestEvent::Catch { item });
        godot_print!("[prof] hook caught {item}");
    }

    /// Hook: this player crafted `count` of recipe `recipe` (skill `skill`; `item` = what it
    /// made, `None` for dyes and feasts). Called once per batch.
    pub(super) fn on_crafted(
        &mut self,
        recipe: &str,
        skill: &str,
        item: Option<DefId>,
        count: u32,
    ) {
        crate::logic::bounties::on_craft(&mut self.character, skill, count);
        // (Not from the quest events: they wait while the station pauses solo play.)
        self.challenges_deed_here(&crate::logic::challenges::Deed::Craft {
            skill: skill.to_owned(),
            count,
        });
        self.quest_event_now(crate::logic::quests::QuestEvent::Produce {
            skill: skill.to_owned(),
            recipe: recipe.to_owned(),
            count,
        });
        godot_print!("[prof] hook crafted {recipe} ({skill}) item={item:?} x{count}");
    }

    // -- consumables ---------------------------------------------------------------------------

    /// Uses a professions consumable from the bag (already taken out): meal, coating, bomb,
    /// recipe note. Returns true if it did something.
    pub(super) fn prof_use(&mut self, s: &mut Session, id: DefId, fine: bool) -> bool {
        let Some(c) = prof().consumable(id) else {
            return false;
        };
        let b = self.character.bonuses().prof_of(&c.skill);
        match c.kind {
            ConsumableKind::Meal => {
                let (e, secs) = potency(c, fine, b.buff_power_pct, b.buff_secs_pct);
                s.prof.buffs.eat(id, e, secs, false);
                godot_print!("[prof] ate {} for {secs:.0} s: {:?}", c.name, e.describe());
                s.rpg.hud.push(
                    &format!("{}: {}", c.name, e.describe().join(", ")),
                    theme::good(),
                );
                audio::play(crate::logic::audio::ev::HEAL);
                self.apply_character(s);
            }
            ConsumableKind::Coating => {
                let Some(st) = crate::logic::kit::kit().status_by_id(&c.status) else {
                    return false;
                };
                let (_, secs) = potency(c, fine, 0, b.buff_secs_pct);
                s.prof.buffs.coat(Coating {
                    id,
                    status: st.num,
                    chance: c.chance,
                    left: secs.max(c.secs),
                    power_pct: if fine { 120 } else { 100 } + b.buff_power_pct,
                });
                godot_print!("[prof] coated the weapon with {}", c.name);
                s.rpg
                    .hud
                    .push(&format!("{} applied", c.name), theme::COL_ACCENT);
                audio::play(crate::logic::audio::ev::EQUIP);
            }
            ConsumableKind::Bomb => self.prof_throw(s, id, fine),
            ConsumableKind::Note => {
                let learn = |a: &mut _| crate::logic::prof::craft::learn(a, &c.recipe);
                let learned = match self.with_account(|_, a| learn(a)) {
                    Ok(new) => new,
                    Err(e) => {
                        // (The note was taken out of the bag already.)
                        let mut note = crate::logic::items::Item::new(id, 1);
                        if fine {
                            note.rarity = coop_protocol::Rarity::Uncommon;
                        }
                        let _ = self.character.add_item(note);
                        s.toast(e);
                        return false;
                    }
                };
                // The note is gone and the recipe known in the same save.
                self.save_both_soon();
                let name = crate::logic::crafting::recipe(&c.recipe)
                    .map_or_else(|| c.recipe.clone(), |r| r.name());
                godot_print!("[prof] learned recipe {} (new={learned})", c.recipe);
                s.rpg.hud.push(
                    &if learned {
                        format!("Recipe learned: {name}")
                    } else {
                        format!("You already know {name}")
                    },
                    theme::COL_ACCENT,
                );
                audio::play(crate::logic::audio::ev::RARE_ITEM);
            }
            ConsumableKind::Tonic | ConsumableKind::Feast => return false,
        }
        true
    }

    /// A bomb lands ahead of the player: damage + status to every enemy in its radius (the
    /// normal hit path: the zone applies them).
    fn prof_throw(&mut self, s: &mut Session, id: DefId, fine: bool) {
        let Some(c) = prof().consumable(id) else {
            return;
        };
        let Some(st) = crate::logic::kit::kit().status_by_id(&c.status) else {
            return;
        };
        let (feet, facing) = {
            let p = s.player.bind();
            (p.feet(), f32::from(p.facing()))
        };
        let at = V2::new(feet.x + facing * 44.0, feet.y - 10.0);
        let b = self.character.bonuses().prof_of(&c.skill);
        let attack = self.character.combat().attack;
        let pct = c.power * (if fine { 120 } else { 100 } + b.buff_power_pct) / 100;
        let damage = self.test_hit_mul((attack * pct / 100).max(1));
        let foes: Vec<(coop_protocol::EntityId, V2)> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().alive())
            .map(|(id, e)| (*id, e.bind().center()))
            .collect();
        let targets: Vec<(coop_protocol::EntityId, V2)> = foes
            .iter()
            .filter(|(_, ctr)| (*ctr - at).length() <= c.radius)
            .copied()
            .collect();
        {
            let mut fx = s.combat.fx.bind_mut();
            fx.death_burst(at, Color::from_rgb(1.0, 0.8, 0.5));
            fx.hit_spark(at, V2::new(0.0, -1.0), true);
        }
        audio::play(crate::logic::audio::ev::BOMB_THROW);
        audio::play_at(crate::logic::audio::ev::BOMB_POP, at);
        let power = match st.kind {
            crate::logic::kit::data::StatusKind::Burn
            | crate::logic::kit::data::StatusKind::Poison => (attack * 15 / 100).max(1),
            _ => 0,
        };
        for (eid, ctr) in &targets {
            let seq = Self::next_hit_seq(s);
            let knock = V2::new((ctr.x - at.x).signum() * 60.0, -40.0);
            let status = crate::logic::coop::HitStatus {
                status: st.num,
                secs: 4.0,
                power,
                stacks: 1,
            };
            self.challenges_mark_hit(*eid);
            self.send_enemy_hit_ex(s, seq, *eid, damage, false, knock, Some(status));
        }
        // The Pin Bomb's pins: one blow for all that stick in the same foe.
        let far: Vec<f32> = foes.iter().map(|(_, ctr)| (*ctr - at).length()).collect();
        let pin = attack * (c.pin_power * pct / c.power.max(1)) / 100;
        for (i, n) in crate::logic::prof::buffs::pins_fly(c.pins, &far) {
            let (eid, ctr) = foes[i];
            let seq = Self::next_hit_seq(s);
            let damage = self.test_hit_mul((pin * n as i32).max(1));
            s.combat.fx.bind_mut().hit_spark(ctr, ctr - at, false);
            self.challenges_mark_hit(eid);
            self.send_enemy_hit_ex(s, seq, eid, damage, false, V2::ZERO, None);
        }
        godot_print!(
            "[prof] threw {} at ({:.0},{:.0}): {} enemies hit for {damage}",
            c.name,
            at.x,
            at.y,
            targets.len()
        );
    }

    /// On-hit status from the weapon coating (rolled per landed swing).
    pub(super) fn prof_coating_hit(
        &mut self,
        s: &mut Session,
    ) -> Option<crate::logic::coop::HitStatus> {
        let c = s.prof.buffs.coating?;
        if !s.rng.chance(c.chance) {
            return None;
        }
        let def = crate::logic::kit::kit().status_by_num(c.status)?;
        let attack = self.character.combat().attack;
        let power = match def.kind {
            crate::logic::kit::data::StatusKind::Burn => attack * 15 * c.power_pct / 10_000,
            crate::logic::kit::data::StatusKind::Poison => attack * 10 * c.power_pct / 10_000,
            _ => 0,
        };
        Some(crate::logic::coop::HitStatus {
            status: c.status,
            secs: 3.0,
            power: power.max(i32::from(power > 0)),
            stacks: 1,
        })
    }

    /// Extra drops of a kill: recipe notes (rare; elites and bosses more often).
    pub(super) fn prof_kill_drops(&mut self, s: &mut Session, drops: &mut Vec<Drop>, elite: bool) {
        let per_mille = if elite { 60 } else { 6 };
        if s.rng.below(1000) >= per_mille {
            return;
        }
        let notes: Vec<DefId> = prof()
            .consumables
            .iter()
            .filter(|c| c.kind == ConsumableKind::Note)
            .map(|c| c.id)
            .collect();
        if notes.is_empty() {
            return;
        }
        let pick = notes[s.rng.below(notes.len() as u32) as usize];
        godot_print!("[loot] recipe note {pick}");
        drops.push(Drop::Item(Item::new(pick, 1)));
    }

    // -- camp-fire feasts ------------------------------------------------------------------------

    /// A feast cooked at a camp-fire: eat it yourself and serve everyone nearby.
    pub(super) fn prof_feast(&mut self, s: &mut Session, id: DefId, fine: bool) {
        let Some(c) = prof().consumable(id) else {
            return;
        };
        let b = self.character.bonuses().prof_of(&c.skill);
        let power = 100 + b.buff_power_pct + if fine { 20 } else { 0 };
        let (_, secs) = potency(c, fine, 0, b.buff_secs_pct);
        let pos = s.player.bind().feet();
        let effects = c.effects.scaled(power - 100);
        s.prof.buffs.eat(id, effects, secs, false);
        self.apply_character(s);
        let radius = prof().camp_radius;
        let allies = s
            .remotes
            .values()
            .filter(|r| (r.bind().feet() - pos).length() <= radius)
            .count();
        godot_print!(
            "[prof] cooked feast {} for {allies} allies nearby ({secs:.0} s)",
            c.name
        );
        s.rpg.hud.push(
            &format!("{} served - everyone nearby eats", c.name),
            theme::good(),
        );
        s.combat.fx.bind_mut().sparkle(pos);
        audio::play(crate::logic::audio::ev::HEAL);
        s.quests
            .push(crate::logic::quests::QuestEvent::Feast { allies });
        if allies > 0 {
            let x = prof().near_ally_xp * 3.0 * allies as f32;
            self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, x);
        }
        s.send(ClientMsg::Event(GameEvent::CampFeast {
            feast: id,
            pos: pos.arr(),
            radius,
            secs,
            power,
        }));
    }

    // -- other players ---------------------------------------------------------------------------

    /// Someone entered our zone: they see what we are gathering.
    pub(super) fn prof_on_player_joined(&mut self, s: &mut Session) {
        let Some(a) = &s.prof.active else { return };
        let n = &s.prof.nodes[a.node];
        let Some(def) = prof().node(&n.kind) else {
            return;
        };
        s.send(ClientMsg::Event(GameEvent::Gathering {
            node: n.id.clone(),
            skill: skill_num(&def.skill),
            active: true,
        }));
    }

    /// Professions events from other players.
    pub(super) fn prof_on_event(&mut self, s: &mut Session, from: PlayerId, event: GameEvent) {
        match event {
            GameEvent::Gathering {
                node,
                skill,
                active,
            } => {
                let pos = s
                    .prof
                    .nodes
                    .iter()
                    .find(|n| n.id == node)
                    .map(|n| n.pos)
                    .or_else(|| s.remotes.get(&from).map(|r| r.bind().feet()));
                if let Some(mut old) = s.prof.remotes.remove(&from)
                    && let Some(l) = &mut old.line
                {
                    l.queue_free();
                }
                let who = s.remote_name(from);
                godot_print!("[prof] {who} gathering at {node} active={active}");
                if active && let Some(pos) = pos {
                    let skill = skill_by_num(skill);
                    let line = (skill == crate::logic::prof::data::ids::ANGLING).then(|| {
                        let mut l = Line2D::new_alloc();
                        l.set_width(1.0);
                        l.set_default_color(Color::from_rgba8(220, 220, 230, 170));
                        l.set_z_index(20);
                        s.prof.world_ui.add_child(&l);
                        l
                    });
                    s.prof.remotes.insert(
                        from,
                        RemoteGather {
                            pos,
                            skill,
                            t: 0.0,
                            line,
                        },
                    );
                }
            }
            GameEvent::Gathered {
                node,
                item,
                count,
                rich,
            } => {
                let who = s.remote_name(from);
                let name = item_def(item).map_or("?", |d| d.name);
                godot_print!(
                    "[prof] {who} gathered {name} x{count} at {node}{}",
                    if rich { " (rich)" } else { "" }
                );
                if let Some(feet) = s.remotes.get(&from).map(|r| r.bind().feet()) {
                    self.prof_pop(s, feet - V2::new(0.0, 40.0), item, count);
                }
            }
            GameEvent::CampFeast {
                feast,
                pos,
                radius,
                secs,
                power,
            } => {
                let who = s.remote_name(from);
                let feet = s.player.bind().feet();
                let d = (feet - V2::from_arr(pos)).length();
                let Some(c) = prof().consumable(feast) else {
                    return;
                };
                if d > radius || !s.player.bind().alive() {
                    godot_print!("[prof] {who} cooked {} too far away ({d:.0} px)", c.name);
                    return;
                }
                // Victim-authoritative: we apply it to ourselves.
                let effects = c.effects.scaled(power - 100);
                s.prof.buffs.eat(feast, effects, secs, true);
                self.apply_character(s);
                godot_print!(
                    "[prof] ate {} from {who}: {}",
                    c.name,
                    effects.describe().join(", ")
                );
                s.rpg
                    .hud
                    .push(&format!("{who} shared a {}", c.name), theme::good());
                s.combat.fx.bind_mut().sparkle(feet);
            }
            _ => {}
        }
    }

    fn prof_pop(&mut self, s: &mut Session, at: V2, item: DefId, count: u16) {
        let mut root = Node2D::new_alloc();
        root.set_z_index(45);
        root.set_position(gv(at));
        if let Some(t) = theme::item_icon(item) {
            let mut sp = Sprite2D::new_alloc();
            sp.set_texture(&t);
            sp.set_position(Vector2::new(-6.0, 0.0));
            root.add_child(&sp);
        }
        let mut l = Label::new_alloc();
        l.set_text(&format!("+{count}"));
        l.set_position(Vector2::new(3.0, -7.0));
        l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        l.add_theme_color_override("font_outline_color", theme::COL_INK);
        l.add_theme_constant_override("outline_size", 2);
        crate::nodes::theme::text_shadow(&mut l);
        theme::use_outline_font(&mut l);
        root.add_child(&l);
        s.prof.world_ui.add_child(&root);
        s.prof.pops.push(Pop { node: root, t: 0.0 });
    }

    /// Other players' gathering: sparks / leaves at the node, a fishing line from them.
    fn prof_remotes_tick(&mut self, s: &mut Session, dt: f32) {
        let _by = fx::by_other(true);
        let ids: Vec<PlayerId> = s.prof.remotes.keys().copied().collect();
        for id in ids {
            let Some(feet) = s.remotes.get(&id).map(|r| r.bind().feet()) else {
                if let Some(mut g) = s.prof.remotes.remove(&id)
                    && let Some(l) = &mut g.line
                {
                    l.queue_free();
                }
                continue;
            };
            let Some(g) = s.prof.remotes.get_mut(&id) else {
                continue;
            };
            let before = g.t;
            g.t += dt;
            let tick = (g.t / 0.55).floor() != (before / 0.55).floor();
            let pos = g.pos;
            if let Some(l) = &mut g.line {
                let hand = feet - V2::new(0.0, 18.0);
                let bob = crate::nodes::prefs::still((g.t * 6.0).sin() * 1.5, 0.0);
                l.clear_points();
                l.add_point(gv(hand));
                l.add_point(gv(V2::new((hand.x + pos.x) / 2.0, hand.y - 10.0)));
                l.add_point(gv(pos - V2::new(0.0, 3.0 - bob)));
            }
            if tick {
                let skill = g.skill.clone();
                let at = pos - V2::new(0.0, 8.0);
                match skill.as_str() {
                    crate::logic::prof::data::ids::DELVING
                    | crate::logic::prof::data::ids::SCROUNGING => {
                        s.combat
                            .fx
                            .bind_mut()
                            .hit_spark(at, V2::new(0.0, -1.0), false);
                        audio::play_at(crate::logic::audio::ev::CLANK, at);
                    }
                    crate::logic::prof::data::ids::FORAGING => {
                        s.combat.fx.bind_mut().sparkle(pos);
                    }
                    _ => {}
                }
            }
        }
    }

    // -- HUD ----------------------------------------------------------------------------------------

    fn prof_hud(&mut self, s: &mut Session) {
        let lines = s.prof.buffs.hud();
        let key: String = lines
            .iter()
            .map(|(k, t)| {
                format!(
                    "{k}:{}",
                    (t / 60.0).ceil() as i32 + (*t < 60.0) as i32 * 1000
                )
            })
            .collect();
        if key == s.prof.hud_key {
            return;
        }
        s.prof.hud_key = key;
        for mut c in s.prof.hud.get_children().iter_shared() {
            c.queue_free();
        }
        for (icon, left) in lines {
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", 1);
            if let Some(t) = theme::icon_by_key(&icon) {
                let mut r = TextureRect::new_alloc();
                r.set_texture(&t);
                row.add_child(&r);
            }
            let mut l = Label::new_alloc();
            l.set_text(&if left >= 60.0 {
                format!("{}m", (left / 60.0).ceil())
            } else {
                format!("{:.0}s", left.ceil())
            });
            l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            l.add_theme_color_override("font_outline_color", theme::COL_INK);
            l.add_theme_constant_override("outline_size", 2);
            crate::nodes::theme::text_shadow(&mut l);
            row.add_child(&l);
            s.prof.hud.add_child(&row);
        }
        let _: Option<Gd<Control>> = None;
    }

    /// Opens the station screen for a station id (`kitchen`, `still`, `campfire`).
    pub(super) fn prof_open_station(&mut self, s: &mut Session, id: &str) {
        let screen = match id {
            "still" => super::station::Screen::Still,
            "campfire" => super::station::Screen::Camp,
            _ => super::station::Screen::Kitchen,
        };
        Self::cosmetic_craft_pose(s);
        self.open_station(s, screen);
    }

    /// Whether the player stands at a camp-fire (feasts are cooked there).
    pub(super) fn prof_at_campfire(s: &Session) -> bool {
        let feet = s.player.bind().feet();
        s.prof
            .stations
            .iter()
            .any(|st| st.station == "campfire" && (st.pos - feet).length() <= STATION_REACH * 2.0)
    }
}

fn ui_bad(s: &mut Session, text: &str) {
    s.rpg.hud.push(text, theme::bad());
    audio::play(crate::logic::audio::ev::UI_CANCEL);
}
