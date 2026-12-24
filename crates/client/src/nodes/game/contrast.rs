//! `--contrast-shots=DIR`: pictures from which `scripts/contrast_check.py` works out how well foes,
//! shots, spikes, chests... stand out with the air between the lamps (`nodes/atmosphere.rs`) and without.
//!
//! Every zone (`--contrast-zones=a,b`: only these), the trial rooms too. A few ticks after we enter,
//! some shots, marks, wind-up signs and loot are put there and the world stands still. Then a few views
//! that show everything once (`logic/contrast.rs`), six pictures each: air full, reduced and off, with
//! the subjects and without. Without them only their drawing is gone: their light, and the clear air round
//! them, stay, so a pixel is the subject's where the two differ, and the other picture is what is behind it.
//! `DIR/<zone>_<view>_<full|reduced|off>_<shown|hidden>.png`, 640x360, and `DIR/contrast.json` with the boxes.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::JoinHandle;

use godot::classes::image::Format;
use godot::classes::{CanvasItem, DisplayServer, Engine, Node2D, RenderingServer, Sprite2D};
use godot::prelude::*;
use serde_json::{Value, json};

use coop_protocol::{EntityId, PlayerId, Rarity};

use super::{Game, Session};
use crate::logic::contrast::{self, Shown};
use crate::logic::enemy_ai::{projectile_def, projectile_id};
use crate::logic::items::{IRON_ORE, Item};
use crate::logic::loot::{Drop, roll_equipment};
use crate::logic::math::{Rect, V2};
use crate::logic::prefs::Atmosphere;
use crate::logic::trials::{RunId, TrialKind};
use crate::logic::zone::TILE;
use crate::nodes::fx::LoopSprite;
use crate::nodes::lighting::unshaded_material;
use crate::nodes::{arg_value, atmosphere, gv, loot_visuals, prefs};

/// Ticks in a new zone before it stands still (foes come to rest on the floor).
const SETTLE: u32 = 12;
/// Places for things that are put there.
const PLACES: usize = 16;
/// Shots that fly through many zones, on top of what the zone's own foes throw.
const SHOTS: [&str; 3] = ["glob", "ember_bolt", "shockwave"];
/// Marks of what is about to hit (`true`: the mark on the floor below it).
const MARKS: [(&str, bool); 3] = [("blast", false), ("slam", false), ("glob", true)];

/// The pictures of a view in turn: air, and whether the subjects are there. (Of each change of the air
/// there is one: it is built anew.)
const PICTURES: [(Atmosphere, &str, bool); 6] = [
    (Atmosphere::Full, "full", true),
    (Atmosphere::Full, "full", false),
    (Atmosphere::Reduced, "reduced", false),
    (Atmosphere::Reduced, "reduced", true),
    (Atmosphere::Off, "off", true),
    (Atmosphere::Off, "off", false),
];

/// The cells of secret walls that touch real rock, each with that rock: they must look alike.
fn walls_beside_rock(z: &crate::logic::zone::ZoneDef) -> Vec<((i32, i32), (i32, i32))> {
    (0..z.width * z.height)
        .map(|i| (i % z.width, i / z.width))
        .filter(|(x, y)| z.hidden(*x, *y))
        .flat_map(|(x, y)| {
            [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dy)| ((x, y), (x + dx, y + dy)))
        })
        .filter(|(_, (x, y))| z.solid(*x, *y) && !z.hidden(*x, *y))
        .collect()
}

/// A subject of this zone: what is drawn of it, and where.
struct Seen {
    kind: &'static str,
    name: String,
    cell: (i32, i32),
    drawn: Vec<Gd<CanvasItem>>,
    area: Rect,
}

#[derive(Default)]
enum Phase {
    /// Not looked at the command line yet.
    #[default]
    New,
    /// No tour, or it is over.
    Over,
    Enter,
    Settle(u32),
    /// The world stands still: view and picture.
    Look(usize, usize),
}

#[derive(Default)]
pub(super) struct ContrastTour {
    phase: Phase,
    dir: PathBuf,
    zones: Vec<String>,
    /// The next one of `zones`.
    next: usize,
    seen: Vec<Seen>,
    views: Vec<Shown>,
    /// What was put into this zone.
    placed: Option<Gd<Node2D>>,
    /// Frames drawn when the last change was made.
    since: i32,
    report: Vec<Value>,
    writer: Option<Writer>,
}

/// PNGs are packed on a thread of their own.
struct Writer {
    to: SyncSender<(PathBuf, Vec<u8>)>,
    thread: JoinHandle<()>,
}

fn writer() -> Writer {
    let (to, from) = sync_channel::<(PathBuf, Vec<u8>)>(24);
    let thread = std::thread::spawn(move || {
        for (path, rgb) in from {
            if let Err(e) = write_png(&path, &rgb) {
                eprintln!("[contrast] {}: {e}", path.display());
            }
        }
    });
    Writer { to, thread }
}

fn write_png(path: &Path, rgb: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let mut e = png::Encoder::new(std::fs::File::create(path)?, 640, 360);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    e.write_header()?.write_image_data(rgb)?;
    Ok(())
}

/// The world view as it was drawn last.
fn picture() -> Option<Vec<u8>> {
    let mut img = crate::nodes::display::world_viewport()?
        .get_texture()?
        .get_image()?;
    img.convert(Format::RGB8);
    (img.get_width() == 640 && img.get_height() == 360).then(|| img.get_data().to_vec())
}

fn frames() -> i32 {
    Engine::singleton().get_frames_drawn()
}

/// The part of the world that the sprites of `n` cover.
fn drawn_area(n: &Gd<CanvasItem>, area: &mut Option<Rect>) {
    if !n.is_visible() {
        return;
    }
    if let Ok(s) = n.clone().try_cast::<Sprite2D>() {
        let r = s.get_global_transform() * s.get_rect();
        let (a, b) = (r.position, r.end());
        *area = Some(match *area {
            None => Rect::new(a.x, a.y, b.x - a.x, b.y - a.y),
            Some(o) => {
                let (x, y) = (o.pos.x.min(a.x), o.pos.y.min(a.y));
                let r = (o.pos.x + o.size.x).max(b.x);
                let l = (o.pos.y + o.size.y).max(b.y);
                Rect::new(x, y, r - x, l - y)
            }
        });
    }
    for c in n.get_children().iter_shared() {
        if let Ok(c) = c.try_cast::<CanvasItem>() {
            drawn_area(&c, area);
        }
    }
}

fn seen(kind: &'static str, name: &str, drawn: Vec<Gd<CanvasItem>>, or: Rect) -> Seen {
    let mut area = None;
    for d in &drawn {
        drawn_area(d, &mut area);
    }
    let area = area.unwrap_or(or);
    let at = or.center();
    Seen {
        kind,
        name: name.to_owned(),
        cell: ((at.x / TILE) as i32, (at.y / TILE) as i32),
        drawn,
        area,
    }
}

impl Game {
    /// Whether the world stands still for the pictures. Before the session's own tick.
    pub(super) fn contrast_tick(&mut self, s: &mut Session) -> bool {
        match self.contrast.phase {
            Phase::Over => false,
            Phase::New => {
                self.contrast_begin(s);
                false
            }
            Phase::Enter => {
                self.contrast_enter(s);
                false
            }
            Phase::Settle(n) if n < SETTLE => {
                self.contrast.phase = Phase::Settle(n + 1);
                false
            }
            Phase::Settle(_) => {
                self.contrast_freeze(s);
                true
            }
            Phase::Look(view, step) => {
                self.contrast_look(s, view, step);
                true
            }
        }
    }

    fn contrast_begin(&mut self, s: &Session) {
        self.contrast.phase = Phase::Over;
        let Some(dir) = arg_value("--contrast-shots").filter(|d| !d.is_empty()) else {
            return;
        };
        if DisplayServer::singleton().get_name() == "headless" {
            godot_error!("[contrast] pictures need a display (xvfb-run)");
            self.base().get_tree().quit();
            return;
        }
        let trials = TrialKind::ALL.map(|k| RunId::new(k, 1, 20, 0).zone_id());
        let zones = match arg_value("--contrast-zones") {
            Some(z) => z.split(',').map(str::to_owned).collect(),
            None => s.zone.world.zones.keys().cloned().chain(trials).collect(),
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            godot_error!("[contrast] {dir}: {e}");
        }
        // (No flicker, no drifting specks: two pictures differ only by what is asked.)
        prefs::update_unsaved(|p| p.graphics.ambient = false);
        // (From the project, not from the build: numbers can be tried without building anew.)
        if let Err(e) = atmosphere::reload() {
            godot_error!("[contrast] atmosphere.json: {e}");
        }
        self.contrast = ContrastTour {
            phase: Phase::Enter,
            dir: dir.into(),
            zones,
            writer: Some(writer()),
            ..Default::default()
        };
    }

    fn contrast_enter(&mut self, s: &mut Session) {
        let Some(id) = self.contrast.zones.get(self.contrast.next).cloned() else {
            return self.contrast_end();
        };
        // (Nothing to look at until it stands still.)
        RenderingServer::singleton().set_render_loop_enabled(false);
        atmosphere::force(Some(Atmosphere::Off));
        s.combat.camera.bind_mut().set_free(None);
        self.enter_zone(s, &id, super::travel::Arrival::Spawn, false);
        s.zone.banner.set_visible(false);
        self.contrast.phase = Phase::Settle(0);
    }

    fn contrast_freeze(&mut self, s: &mut Session) {
        let mut all = Self::contrast_standing(s);
        all.extend(self.contrast_place(s, &all));
        let zone = s.zone.zone();
        let size = zone.pixel_size();
        // (What lies beyond the zone's edge can't be seen.)
        let boxes: Vec<Rect> = all
            .iter()
            .map(|s| contrast::viewable(s.area, size))
            .collect();
        let views = contrast::views(&boxes, size);
        let list = |v: &Shown| -> Vec<Value> {
            let corner = v.at - V2::new(320.0, 180.0);
            let one = |i: &usize| {
                let (s, b) = (&all[*i], &boxes[*i]);
                let at = b.pos - corner;
                json!({"kind": s.kind, "name": s.name, "cell": [s.cell.0, s.cell.1],
                    "box": [at.x.round(), at.y.round(), b.size.x.round(), b.size.y.round()]})
            };
            v.boxes.iter().map(one).collect()
        };
        let pairs = walls_beside_rock(zone);
        for (i, v) in views.iter().enumerate() {
            let px = |c: (i32, i32)| {
                let corner = v.at - V2::new(320.0, 180.0);
                let at = V2::new(c.0 as f32, c.1 as f32) * TILE - corner;
                [at.x.round(), at.y.round()]
            };
            let walls: Vec<_> = pairs.iter().map(|(a, b)| [px(*a), px(*b)]).collect();
            self.contrast.report.push(json!({
                "zone": s.zone.zone_id, "biome": zone.biome.id(),
                "files": format!("{}_{i}", s.zone.zone_id),
                "at": [v.at.x, v.at.y], "subjects": list(v), "walls": walls,
            }));
        }
        godot_print!(
            "[contrast] {} of {}: {}, {} subjects, {} views",
            self.contrast.next + 1,
            self.contrast.zones.len(),
            s.zone.zone_id,
            all.len(),
            views.len()
        );
        self.contrast.seen = all;
        self.contrast.views = views;
        // (A swing or a spark that hangs in the air is nobody's ground.)
        s.combat.fx.set_visible(false);
        // (The shaders' clock and every particle stop with it.)
        Engine::singleton().set_time_scale(0.0);
        RenderingServer::singleton().set_render_loop_enabled(true);
        self.contrast_view(s, 0);
    }

    /// What is in the zone by itself.
    fn contrast_standing(s: &Session) -> Vec<Seen> {
        let mut all = Vec::new();
        for t in contrast::standing(s.zone.zone()) {
            let mut drawn = Vec::new();
            for id in &t.ids {
                let name = match t.kind {
                    "npc" if t.name != "merchant" => format!("Npc_{}", t.name),
                    _ => id.replace('/', "_"),
                };
                let node = s.zone.root.as_ref();
                let Some(n) = node.and_then(|r| r.try_get_node_as::<Node2D>(&name)) else {
                    continue;
                };
                for c in n.get_children().iter_shared() {
                    // (Not the piece of wall a door stands in.)
                    if let Ok(c) = c.try_cast::<Node2D>()
                        && c.get_z_index() >= 0
                        && c.is_visible_in_tree()
                    {
                        drawn.push(c.upcast());
                    }
                }
            }
            // (Some people are only there in a part of the story.)
            if drawn.is_empty() && t.kind != "exit" {
                continue;
            }
            let mut one = seen(t.kind, &t.name, drawn, t.area);
            one.cell = t.cell;
            all.push(one);
        }
        for e in s.enemies.values() {
            let b = e.bind();
            if b.alive() {
                let kind = if b.is_boss() { "boss" } else { "foe" };
                let node = e.clone().upcast::<CanvasItem>();
                all.push(seen(kind, b.kind_key(), vec![node], b.hurtbox()));
            }
        }
        let feet = s.player.bind().feet();
        let node = s.player.clone().upcast::<CanvasItem>();
        let body = Rect::from_feet(feet, 24.0, 36.0);
        all.push(seen("player", "", vec![node], body));
        all
    }

    /// Shots, marks on the ground and loot in free places, and a wind-up sign over one of each foe.
    fn contrast_place(&mut self, s: &mut Session, there: &[Seen]) -> Vec<Seen> {
        let mut out = Vec::new();
        let mut root = Node2D::new_alloc();
        root.set_name("ContrastTest");
        s.world_root.add_child(&root);
        let mut hangs = |node: Gd<Node2D>, at: V2| {
            let mut node = node;
            node.set_position(gv(at).round());
            root.add_child(&node);
            vec![node.upcast::<CanvasItem>()]
        };
        let taken: Vec<Rect> = there.iter().map(|t| t.area).collect();
        let mut places = contrast::free_places(s.zone.zone(), &taken, PLACES).into_iter();

        // --- Shots and marks ---
        let mut thrown: Vec<u8> = SHOTS.iter().map(|k| projectile_id(k)).collect();
        for e in s.enemies.values() {
            let p = e.bind().brain().def.ai.projectile;
            if thrown.len() < 6 && !thrown.contains(&p) {
                thrown.push(p);
            }
        }
        let shots = thrown.into_iter().map(|p| (p, 0.0, false));
        let marks = MARKS.map(|(k, below)| (projectile_id(k), 0.8, below));
        for (i, (kind, delay, below)) in shots.chain(marks).enumerate() {
            let (Some(at), Some(def)) = (places.next(), projectile_def(kind)) else {
                break;
            };
            let up = if below {
                44.0
            } else if def.ground {
                0.0
            } else {
                (def.size[1] / 2.0).max(18.0)
            };
            let start = at - V2::new(0.0, up);
            let key = (PlayerId(0), 0xC000_0000 + i as u32);
            let vel = V2::new(if delay > 0.0 { 0.0 } else { 90.0 }, 0.0);
            let level = &s.level;
            if !(s.enc.shots).spawn(key, EntityId(0), kind, start, vel, delay, 1, level) {
                continue;
            }
            // (Put into its first real pose.)
            s.enc.shots.step(0.02, &[]);
            let (what, spot) = if below {
                ("mark", Rect::from_feet(at, 24.0, 8.0))
            } else if delay > 0.0 {
                let y = if def.ground { 0.0 } else { def.size[1] / 2.0 };
                let foot = start + V2::new(0.0, y);
                ("mark", Rect::from_feet(foot, def.size[0], def.size[1]))
            } else {
                match s.enc.shots.get(&key) {
                    Some(shot) => ("shot", shot.p.rect()),
                    None => continue,
                }
            };
            let nodes = s.enc.shots.drawn(&key, below);
            out.push(seen(what, &def.key, nodes, spot));
        }

        // --- Loot ---
        let level = 20;
        let mut item = |r| {
            let mut it = roll_equipment(&mut s.rng, level, r, 0);
            it.rarity = r;
            Drop::Item(it)
        };
        let loot = [
            ("coins", Drop::Coins(3)),
            ("common", item(Rarity::Common)),
            ("epic", item(Rarity::Epic)),
            ("material", Drop::Item(Item::new(IRON_ORE, 1))),
        ];
        for (name, drop) in loot {
            let Some(at) = places.next() else { break };
            let (node, _) = loot_visuals::pickup_visual(&drop);
            let nodes = hangs(node, at);
            out.push(seen("pickup", name, nodes, Rect::from_feet(at, 12.0, 12.0)));
        }

        // --- "!" ---
        let mut kinds = Vec::new();
        for e in s.enemies.values() {
            let e = e.bind();
            if !e.alive() || kinds.contains(&e.kind()) {
                continue;
            }
            kinds.push(e.kind());
            let Some(sign) = LoopSprite::new("warn_mark", "") else {
                continue;
            };
            let mut sprite = sign.sprite;
            sprite.set_material(&unshaded_material());
            sprite.set_z_index(4);
            let [x, y] = e.brain().warn_at();
            let at = e.feet() + V2::new(x, y - 11.0);
            let nodes = hangs(sprite.upcast(), at);
            out.push(seen(
                "tell",
                e.kind_key(),
                nodes,
                Rect::from_feet(at, 8.0, 10.0),
            ));
        }
        self.contrast.placed = Some(root);
        out
    }

    /// The camera to view `i`, all as in the first picture.
    fn contrast_view(&mut self, s: &mut Session, i: usize) {
        let at = self.contrast.views[i].at;
        s.combat.camera.bind_mut().set_free(Some((at, 1.0)));
        s.combat.camera.force_update_scroll();
        atmosphere::force(Some(PICTURES[0].0));
        self.contrast_show(PICTURES[0].2);
        // (A whole second at once: the front shapes are where they want to be.)
        self.look_from(s, gv(at), 1.0, true);
        self.contrast_then(i, 0);
    }

    fn contrast_then(&mut self, view: usize, step: usize) {
        self.contrast.since = frames();
        self.contrast.phase = Phase::Look(view, step);
    }

    fn contrast_look(&mut self, s: &mut Session, view: usize, step: usize) {
        // What was changed last is drawn after this tick, and there to be read in the next.
        if frames() <= self.contrast.since {
            return;
        }
        let (air, name, shown) = PICTURES[step];
        let with = if shown { "shown" } else { "hidden" };
        let file = format!("{}_{view}_{name}_{with}.png", s.zone.zone_id);
        match (picture(), &self.contrast.writer) {
            (Some(rgb), Some(w)) => {
                w.to.send((self.contrast.dir.join(file), rgb)).ok();
            }
            _ => godot_error!("[contrast] no picture for {file}"),
        }
        let Some(&(next, _, show)) = PICTURES.get(step + 1) else {
            if view + 1 < self.contrast.views.len() {
                return self.contrast_view(s, view + 1);
            }
            return self.contrast_leave(s);
        };
        if show != shown {
            self.contrast_show(show);
        }
        if next != air {
            atmosphere::force(Some(next));
            let at = gv(self.contrast.views[view].at);
            self.look_from(s, at, 1.0, false);
        }
        self.contrast_then(view, step + 1);
    }

    fn contrast_show(&mut self, on: bool) {
        for n in self.contrast.seen.iter_mut().flat_map(|s| &mut s.drawn) {
            n.set_visible(on);
        }
    }

    fn contrast_leave(&mut self, s: &mut Session) {
        Engine::singleton().set_time_scale(1.0);
        self.contrast.seen.clear();
        if let Some(mut r) = self.contrast.placed.take() {
            r.queue_free();
        }
        s.enc.shots.clear();
        s.combat.fx.set_visible(true);
        self.contrast.next += 1;
        self.contrast.phase = Phase::Enter;
    }

    fn contrast_end(&mut self) {
        self.contrast.phase = Phase::Over;
        if let Some(w) = self.contrast.writer.take() {
            drop(w.to);
            w.thread.join().ok();
        }
        let views = std::mem::take(&mut self.contrast.report);
        let path = self.contrast.dir.join("contrast.json");
        let n = views.len();
        match std::fs::write(&path, json!({ "views": views }).to_string()) {
            Ok(()) => godot_print!("[contrast] done: {n} views, {}", path.display()),
            Err(e) => godot_error!("[contrast] {}: {e}", path.display()),
        }
        self.base().get_tree().quit();
    }
}
