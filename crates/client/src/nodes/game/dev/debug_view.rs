//! The debug view's drawing: one node over the world for boxes, lines and labels, one on a
//! canvas layer for the text panel. They exist only while a layer of `view` is on; the lists
//! they draw are filled once per tick by [`Game::dev_debug_draw`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use godot::classes::performance::Monitor;
use godot::classes::rendering_server::RenderingInfo;
use godot::classes::{CanvasLayer, Font, INode2D, Node2D, Time};
use godot::prelude::*;

use super::super::{Game, Session};
use super::ui::{SIDE_EDGE, SIDE_W};
use crate::logic::dev::debugview::{
    Layers, ReachView, enemy_lines, enemy_target, prop_name, return_line, settle, tile_runs,
};
use crate::logic::math::{Rect, V2};
use crate::logic::perf;
use crate::logic::zone::{Side, TILE, ZoneDef, cell_feet};
use crate::net::{ping, traffic};
use crate::nodes::perf::{monitor, render_info};
use crate::nodes::player::HURTBOX;
use crate::nodes::{gv, theme};

/// Name of the panel's canvas layer (it stays in screenshots; the menu and the console don't).
pub(super) const PANEL_LAYER: &str = "DevViewPanel";
const FONT: i32 = theme::FONT_SMALL;
/// Lines of the panel. It stands at the right edge between the party list (top right) and the
/// quick bar (bottom right), where the HUD has no text (a hint card docks above it).
const PANEL_LINES: usize = 13;

/// What the shapes over the world are drawn in: told apart from each other and from the game's
/// art, so not the theme's colours (text on the panel is).
const RED: Color = Color::from_rgb(1.0, 0.3, 0.25);
const ORANGE: Color = Color::from_rgb(1.0, 0.65, 0.2);
const YELLOW: Color = Color::from_rgb(1.0, 0.95, 0.4);
const GREEN: Color = Color::from_rgb(0.4, 1.0, 0.5);
const BLUE: Color = Color::from_rgb(0.45, 0.75, 1.0);
const PINK: Color = Color::from_rgb(1.0, 0.55, 1.0);
const WHITE: Color = Color::from_rgb(0.95, 0.95, 1.0);
const GREY: Color = Color::from_rgb(0.6, 0.6, 0.7);

enum Shape {
    Box(Rect, Color, f32),
    Line(V2, V2, Color),
    Text(V2, String, Color),
}

/// The theme's small text, measured.
struct Type {
    font: Option<Gd<Font>>,
    /// From one line to the next.
    line: f32,
}

impl Type {
    fn now() -> Self {
        let font = theme::ui_theme().get_font("font", "Label");
        Self {
            line: font.as_ref().map_or(0.0, line_h),
            font,
        }
    }
    fn width(&self, text: &str) -> f32 {
        self.font.as_ref().map_or(0.0, |f| text_w(f, text))
    }
}

fn line_h(f: &Gd<Font>) -> f32 {
    f.get_height_ex().font_size(FONT).done() + theme::SP_XS as f32
}

fn text_w(f: &Gd<Font>, text: &str) -> f32 {
    f.get_string_size_ex(text).font_size(FONT).done().x
}

/// Draws a list of shapes and texts.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct DevDraw {
    base: Base<Node2D>,
    shapes: Vec<Shape>,
    /// Labels keep their size on screen when the free camera zooms.
    #[init(val = 1.0)]
    text_scale: f32,
    font: Option<Gd<Font>>,
}

#[godot_api]
impl INode2D for DevDraw {
    fn ready(&mut self) {
        self.font = Type::now().font;
    }

    fn draw(&mut self) {
        let shapes = std::mem::take(&mut self.shapes);
        let font = self.font.clone();
        let k = self.text_scale;
        let Some(f) = &font else {
            self.shapes = shapes;
            return;
        };
        let (line, ascent) = (line_h(f), f.get_ascent_ex().font_size(FONT).done());
        let mut b = self.base_mut();
        for s in &shapes {
            match s {
                Shape::Box(r, c, fill) => {
                    let r = Rect2::new(gv(r.pos), gv(r.size));
                    if *fill > 0.0 {
                        b.draw_rect(r, c.with_alpha(*fill));
                    }
                    b.draw_rect_ex(r, *c).filled(false).width(1.0).done();
                }
                Shape::Line(p, q, c) => {
                    b.draw_line_ex(gv(*p), gv(*q), *c).width(1.0).done();
                }
                Shape::Text(at, text, _) => {
                    // The backings of every line first: they never cover another line's text.
                    let size = Vector2::new(text_w(f, text) + 2.0, line + 1.0) * k;
                    b.draw_rect(
                        Rect2::new(gv(*at) - Vector2::new(k, 0.0), size),
                        theme::COL_SHADE.with_alpha(0.72),
                    );
                }
            }
        }
        for s in &shapes {
            if let Shape::Text(at, text, c) = s {
                b.draw_set_transform_ex(gv(*at))
                    .scale(Vector2::new(k, k))
                    .done();
                b.draw_string_ex(f, Vector2::new(0.0, ascent), text.as_str())
                    .font_size(FONT)
                    .modulate(*c)
                    .done();
            }
        }
        b.draw_set_transform(Vector2::ZERO);
        drop(b);
        self.shapes = shapes;
    }
}

/// The reach check running in the background.
struct ReachJob {
    zone: String,
    stop: Arc<AtomicBool>,
    done: mpsc::Receiver<Option<ReachView>>,
    thread: Option<JoinHandle<()>>,
}

impl ReachJob {
    fn start(z: ZoneDef) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, done) = mpsc::channel();
        let zone = z.id.clone();
        let halt = stop.clone();
        let thread = std::thread::Builder::new()
            .name("dev-reach".into())
            .spawn(move || {
                let _ = tx.send(ReachView::compute(&z, &halt));
            })
            .ok()?;
        Some(Self {
            zone,
            stop,
            done,
            thread: Some(thread),
        })
    }
}

impl Drop for ReachJob {
    /// Never outlives the game: the library may be unloaded after it.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Counted while the debug view's panel shows them.
#[derive(Default)]
struct Rates {
    at: f64,
    last: (u64, u64, u64, u64),
    /// Bytes in / out and messages in / out per second.
    now: [f32; 4],
    particles: i32,
}

#[derive(Default)]
pub(super) struct DebugView {
    pub layers: Layers,
    world: Option<Gd<DevDraw>>,
    panel: Option<(Gd<CanvasLayer>, Gd<DevDraw>)>,
    tiles: Vec<(Rect, bool)>,
    reach_job: Option<ReachJob>,
    /// Zones already checked.
    reach: std::collections::BTreeMap<String, ReachView>,
    rates: Rates,
    /// The zone authority changed this often, and the last ones: (from, to).
    pub handovers: u32,
    last_handover: String,
    authority: Option<coop_protocol::PlayerId>,
}

struct Pen {
    shapes: Vec<Shape>,
    labels: Vec<Rect>,
    view: Rect,
    k: f32,
    text: Type,
}

impl Pen {
    fn rect(&mut self, r: Rect, c: Color, fill: f32) {
        if r.intersects(&self.view) {
            self.shapes.push(Shape::Box(r, c, fill));
        }
    }
    fn line(&mut self, a: V2, b: V2, c: Color) {
        self.shapes.push(Shape::Line(a, b, c));
    }
    /// Lines of text whose bottom centre is at `at`, moved up where another label is.
    fn label(&mut self, at: V2, lines: &[&str], c: Color) {
        let w = lines.iter().map(|l| self.text.width(l)).fold(0.0, f32::max);
        let step = self.text.line * self.k;
        let (w, h) = (w * self.k, lines.len() as f32 * step);
        let want = Rect::new((at.x - w / 2.0).round(), (at.y - h).round(), w, h);
        if !want.intersects(&self.view) {
            return;
        }
        let Some(r) = settle(&self.labels, want) else {
            return;
        };
        self.labels.push(r);
        for (i, l) in lines.iter().enumerate() {
            self.shapes.push(Shape::Text(
                V2::new(r.pos.x, r.pos.y + i as f32 * step),
                (*l).to_owned(),
                c,
            ));
        }
    }
}

impl DebugView {
    /// Nodes gone, nothing kept but the checked zones.
    pub fn free(&mut self) {
        if let Some(mut n) = self.world.take()
            && n.is_instance_valid()
        {
            n.queue_free();
        }
        if let Some((mut l, _)) = self.panel.take()
            && l.is_instance_valid()
        {
            l.queue_free();
        }
        self.tiles = Vec::new();
    }

    pub fn session_ended(&mut self, keep_layers: bool) {
        self.free();
        if !keep_layers {
            self.layers = Layers::default();
        }
        self.reach_job = None;
        self.handovers = 0;
        self.last_handover.clear();
        self.authority = None;
    }

    /// Notes when another client takes over the zone's enemies.
    pub fn watch_authority(&mut self, s: &Session) {
        if self.authority == s.authority {
            return;
        }
        if let (Some(a), Some(b)) = (self.authority, s.authority) {
            self.handovers += 1;
            self.last_handover = format!("#{}>#{}", a.0, b.0);
        }
        self.authority = s.authority;
    }

    pub fn checking_reach(&self) -> bool {
        self.reach_job.is_some()
    }

    /// The finished reach check's summary, once.
    pub fn poll_reach(&mut self) -> Option<Vec<String>> {
        let got = self.reach_job.as_ref()?.done.try_recv().ok()?;
        self.reach_job = None;
        let r = got?;
        let lines = r.summary();
        self.reach.insert(r.zone.clone(), r);
        Some(lines)
    }

    /// Starts the check of this zone if it isn't known (or being worked out).
    fn want_reach(&mut self, z: &ZoneDef) {
        if self.reach.contains_key(&z.id) || self.reach_job.as_ref().is_some_and(|j| j.zone == z.id)
        {
            return;
        }
        // (Another zone's check stops here; a stopped one ends within milliseconds.)
        self.reach_job = None;
        self.reach_job = ReachJob::start(z.clone());
    }
}

impl Game {
    /// Fills the view's lists from the session as it is now.
    pub(super) fn dev_debug_draw(&mut self, s: &mut Session) {
        let mut d = std::mem::take(&mut self.dev.debug.view);
        self.dev_debug_fill(&mut d, s);
        self.dev.debug.view = d;
    }

    fn dev_debug_fill(&mut self, d: &mut DebugView, s: &mut Session) {
        let on = d.layers;
        let world = match &d.world {
            Some(w) if w.is_instance_valid() => w.clone(),
            _ => {
                let mut w = DevDraw::new_alloc();
                w.set_name("DevView");
                w.set_z_index(4000);
                w.set_material(&crate::nodes::lighting::unshaded_material());
                s.world_root.add_child(&w);
                d.world = Some(w.clone());
                w
            }
        };
        let (centre, zoom) = {
            let c = &s.combat.camera;
            (crate::nodes::lv(c.get_global_position()), c.get_zoom().x)
        };
        let k = 1.0 / zoom.max(0.05);
        let half = V2::new(320.0 * k, 180.0 * k);
        let mut world = world;
        let mut pen = Pen {
            shapes: std::mem::take(&mut world.bind_mut().shapes),
            labels: Vec::new(),
            view: Rect::new(
                centre.x - half.x,
                centre.y - half.y,
                half.x * 2.0,
                half.y * 2.0,
            ),
            k,
            text: Type::now(),
        };
        pen.shapes.clear();

        if on.has("tiles") {
            Self::draw_tiles(d, s, &mut pen);
        }
        if on.has("reach") {
            d.want_reach(s.zone.zone());
            if let Some(r) = d.reach.get(&s.zone.zone_id) {
                Self::draw_reach(r, &mut pen);
            }
        }
        if on.has("exits") {
            Self::draw_exits(s.zone.zone(), &mut pen);
        }
        if on.has("props") {
            for o in &s.zone.zone().objects {
                let Some(name) = prop_name(o) else { continue };
                let used = s.zone.props.as_ref().is_some_and(|p| p.is_done(&o.id));
                let at = o.feet();
                pen.rect(
                    Rect::from_feet(at, 12.0, 12.0),
                    if used { GREY } else { PINK },
                    0.0,
                );
                pen.label(
                    at + V2::new(0.0, -14.0),
                    &[&name],
                    if used { GREY } else { PINK },
                );
            }
        }
        if on.has("hurtboxes") {
            Self::draw_hurtboxes(s, &mut pen);
        }
        if on.has("hitboxes") {
            Self::draw_hitboxes(s, &mut pen);
        }
        if on.has("ai") {
            Self::draw_ai(s, &mut pen);
        }
        {
            let mut w = world.bind_mut();
            w.shapes = pen.shapes;
            w.text_scale = k;
        }
        world.queue_redraw();
        self.dev_debug_panel(d, s);
    }

    fn draw_tiles(d: &mut DebugView, s: &Session, pen: &mut Pen) {
        tile_runs(s.zone.zone(), pen.view, &mut d.tiles);
        for (r, one_way) in &d.tiles {
            pen.rect(*r, if *one_way { GREEN } else { BLUE }, 0.22);
        }
        let z = s.zone.zone();
        for o in &z.objects {
            if o.kind == crate::logic::zone::ObjKind::Hidden {
                let r = Rect::from_feet(o.feet(), TILE, TILE);
                pen.rect(r, PINK, 0.25);
            }
        }
        if let Some(p) = &s.zone.props {
            let clock = Time::singleton().get_unix_time_from_system();
            p.debug_boxes(clock, |r, what, live| {
                let c = match what {
                    "spikes" | "vent" => RED,
                    "gate" => ORANGE,
                    "gust" | "updraft" => YELLOW,
                    "light" => WHITE,
                    "heavy" => PINK,
                    _ => GREEN,
                };
                pen.rect(r, c, if live { 0.3 } else { 0.0 });
            });
        }
    }

    fn draw_reach(r: &ReachView, pen: &mut Pen) {
        let v = pen.view;
        let cell = |p: f32| (p / TILE).floor() as i32;
        for x in cell(v.pos.x)..=cell(v.pos.x + v.size.x) {
            // (The set is ordered by column, then row.)
            let rows = (x, cell(v.pos.y))..=(x, cell(v.pos.y + v.size.y));
            for &(cx, cy) in r.spots.range(rows) {
                pen.rect(Rect::from_feet(cell_feet(cx, cy), 10.0, 3.0), GREEN, 0.5);
            }
        }
        for (name, at) in &r.missing {
            pen.rect(Rect::from_feet(*at, TILE, TILE), RED, 0.35);
            pen.label(
                *at + V2::new(0.0, -TILE - 2.0),
                &[&format!("out of reach: {name}")],
                RED,
            );
        }
    }

    fn draw_exits(z: &ZoneDef, pen: &mut Pen) {
        for e in &z.exits {
            for (x, y) in &e.cells {
                pen.rect(Rect::from_feet(cell_feet(*x, *y), TILE, TILE), YELLOW, 0.2);
            }
            let Some((x, y)) = e.cells.first() else {
                continue;
            };
            // Beside the opening, inside the zone, where it can be read.
            let text = format!("exit {} > {}:{}", e.digit, e.target_zone, e.target_exit);
            let dx = pen.text.width(&text) / 2.0 * pen.k + 10.0;
            let off = match e.side {
                Side::Left => V2::new(dx, 0.0),
                Side::Right => V2::new(-dx, 0.0),
                Side::Top => V2::new(0.0, 2.0 * TILE),
                Side::Bottom => V2::new(0.0, -2.0 * TILE),
            };
            pen.label(cell_feet(*x, *y) + off, &[&text], YELLOW);
            Self::cross(pen, e.arrival, YELLOW);
        }
        Self::cross(pen, z.spawn, GREEN);
        pen.label(z.spawn + V2::new(0.0, -8.0), &["spawn"], GREEN);
    }

    fn cross(pen: &mut Pen, at: V2, c: Color) {
        pen.line(at + V2::new(-5.0, 0.0), at + V2::new(5.0, 0.0), c);
        pen.line(at + V2::new(0.0, -5.0), at + V2::new(0.0, 5.0), c);
    }

    fn draw_hurtboxes(s: &Session, pen: &mut Pen) {
        pen.rect(s.player.bind().hurtbox(), GREEN, 0.15);
        for r in s.remotes.values() {
            let r = r.bind();
            if r.has_state() {
                pen.rect(Rect::from_feet(r.feet(), HURTBOX.x, HURTBOX.y), BLUE, 0.15);
            }
        }
        for e in s.enemies.values() {
            let e = e.bind();
            if e.alive() {
                let b = e.brain();
                // Grey: under the floor, nothing touches it. Orange: takes extra damage.
                let c = if b.untouchable() {
                    GREY
                } else if b.vulnerable() {
                    ORANGE
                } else {
                    YELLOW
                };
                pen.rect(e.hurtbox(), c, 0.12);
            }
        }
    }

    fn draw_hitboxes(s: &Session, pen: &mut Pen) {
        if let Some(r) = s.player.bind().attack_box() {
            pen.rect(r, WHITE, 0.35);
        }
        for e in s.enemies.values() {
            let e = e.bind();
            if e.contact_damage().is_some() {
                pen.rect(e.contact_box(), RED, 0.2);
            }
        }
        for shot in s.enc.shots.iter() {
            let c = if shot.p.friendly { GREEN } else { ORANGE };
            pen.rect(shot.p.rect(), c, if shot.p.live() { 0.4 } else { 0.0 });
        }
        for (r, mine) in s.ranged.flying().chain(s.magic.shapes()) {
            pen.rect(r, if mine { WHITE } else { BLUE }, 0.4);
        }
    }

    fn draw_ai(s: &Session, pen: &mut Pen) {
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            if !e.alive() {
                // Where a fallen one returns, and what it waits for.
                if !b.summon_only {
                    let why = return_line(b);
                    pen.label(b.home, &[&format!("#{} {}", id.0, b.def.key), &why], GREY);
                }
                continue;
            }
            let at = e.center();
            if let Some(aim) = enemy_target(b) {
                pen.line(at, aim, RED);
                Self::cross(pen, aim, RED);
            } else {
                pen.line(at, b.home, GREY.with_alpha(0.5));
            }
            let [head, state] = enemy_lines(id.0, b);
            let c = if e.aggro() { ORANGE } else { WHITE };
            let top = e.feet() - V2::new(0.0, b.size().y + 10.0);
            pen.label(top, &[&head, &state], c);
        }
    }

    /// The text panel (`net`, `scene`, and what the reach check is doing).
    fn dev_debug_panel(&mut self, d: &mut DebugView, s: &Session) {
        let on = d.layers;
        let wanted = on.has("net") || on.has("scene") || on.has("reach");
        if !wanted {
            if let Some((mut l, _)) = d.panel.take() {
                l.queue_free();
            }
            return;
        }
        // Four times a second: numbers a person can read.
        let fresh = d.panel.is_none();
        let now = crate::nodes::now_secs();
        let since = now - d.rates.at;
        if !fresh && since < 0.25 {
            return;
        }
        if on.has("net") {
            ping::ask();
        }
        let t = traffic::totals();
        if since < 2.0 {
            let rate = |a: u64, b: u64| (a.saturating_sub(b)) as f32 / since.max(0.01) as f32;
            let l = d.rates.last;
            let raw = [
                rate(t.0, l.0),
                rate(t.1, l.1),
                rate(t.2, l.2),
                rate(t.3, l.3),
            ];
            // Smoothed: a quarter second holds only a few messages.
            for (v, r) in d.rates.now.iter_mut().zip(raw) {
                *v += (r - *v) * 0.3;
            }
        }
        d.rates.last = t;
        d.rates.at = now;
        let mut lines: Vec<(String, Color)> = Vec::new();
        if on.has("net") {
            Self::net_lines(d, s, &mut lines);
        }
        if on.has("scene") {
            Self::scene_lines(d, s, &mut lines);
        }
        if on.has("reach") {
            lines.push(match d.reach.get(&s.zone.zone_id) {
                Some(r) => (
                    format!("reach {}, missing {}", r.spots.len(), r.missing.len()),
                    if r.missing.is_empty() {
                        theme::good()
                    } else {
                        theme::bad()
                    },
                ),
                None => ("reach: working it out".into(), theme::dim()),
            });
        }
        lines.truncate(PANEL_LINES);

        if fresh {
            let mut layer = CanvasLayer::new_alloc();
            layer.set_name(PANEL_LAYER);
            layer.set_layer(8);
            let node = DevDraw::new_alloc();
            layer.add_child(&node);
            self.base_mut().add_child(&layer);
            d.panel = Some((layer, node));
        }
        let Some((_, node)) = &mut d.panel else {
            return;
        };
        let text = Type::now();
        let (pad_x, pad_y) = (theme::SP_M as f32, (theme::SP_S + theme::SP_XS) as f32);
        let h = lines.len() as f32 * text.line + 2.0 * pad_y;
        let bottom = self.dev_marker_top().map_or_else(
            || s.rpg.hud.quickbar_top() - theme::SCREEN_MARGIN,
            |y| y - theme::SP_S as f32,
        );
        let (x, y) = (SIDE_EDGE - SIDE_W, bottom - h);
        {
            let mut n = node.bind_mut();
            n.shapes.clear();
            n.shapes.push(Shape::Box(
                Rect::new(x, y, SIDE_W, h),
                theme::COL_SHADE,
                0.78,
            ));
            for (i, (mut l, c)) in lines.into_iter().enumerate() {
                while text.width(&l) > SIDE_W - 2.0 * pad_x && l.pop().is_some() {}
                n.shapes.push(Shape::Text(
                    V2::new(x + pad_x, y + pad_y + i as f32 * text.line),
                    l,
                    c,
                ));
            }
        }
        node.queue_redraw();
    }

    fn net_lines(d: &DebugView, s: &Session, out: &mut Vec<(String, Color)>) {
        if s.net.is_none() {
            let why = if s.online.target.is_some() {
                "net: connection lost"
            } else {
                "net: solo, no server"
            };
            out.push((why.into(), theme::dim()));
            return;
        }
        let me = s.my_id.map_or_else(|| "?".into(), |i| i.0.to_string());
        let who = match s.authority {
            Some(_) if s.is_authority() => "you".to_owned(),
            Some(a) => format!("{} #{}", s.remote_name(a), a.0),
            None => "?".into(),
        };
        out.push((format!("you #{me}, enemies: {who}"), theme::text()));
        let mut l = format!("hand-overs {}", d.handovers);
        if d.handovers > 0 {
            l.push_str(&format!(" {}", d.last_handover));
        }
        out.push((l, theme::text()));
        let sim = crate::net::conditions();
        let ms = ping::rtt_ms().map_or_else(|| "...".into(), |p| format!("{p:.0} ms"));
        out.push((
            format!("ping {ms}{}", if sim.off() { "" } else { " + netsim" }),
            theme::text(),
        ));
        let [bi, bo, mi, mo] = d.rates.now;
        out.push((
            format!("in  {:.1} KB/s {mi:.0} msg/s", bi / 1000.0),
            theme::text(),
        ));
        out.push((
            format!("out {:.1} KB/s {mo:.0} msg/s", bo / 1000.0),
            theme::text(),
        ));
        if !sim.off() {
            out.push((
                format!(
                    "netsim {}+{} ms {} %",
                    sim.latency_ms, sim.jitter_ms, sim.loss
                ),
                theme::COL_KEY,
            ));
        }
        for (id, r) in s.remotes.iter().take(5) {
            let r = r.bind();
            let name: String = r.player_name.chars().take(10).collect();
            out.push((
                format!("#{} {name} {:.0} ms late", id.0, r.motion.delay * 1000.0),
                theme::COL_HINT,
            ));
        }
    }

    fn scene_lines(d: &mut DebugView, s: &Session, out: &mut Vec<(String, Color)>) {
        let sc = perf::scene();
        let emitters = s
            .world_root
            .find_children_ex("*")
            .type_("CPUParticles2D")
            .recursive(true)
            .owned(false)
            .done();
        d.rates.particles = emitters
            .iter_shared()
            .filter_map(|n| n.try_cast::<godot::classes::CpuParticles2D>().ok())
            .filter(|p| p.is_emitting() && p.is_visible_in_tree())
            .map(|p| p.get_amount())
            .sum();
        out.push((
            format!(
                "nodes {:.0}  draws {:.0}",
                monitor(Monitor::OBJECT_NODE_COUNT),
                render_info(RenderingInfo::TOTAL_DRAW_CALLS_IN_FRAME)
            ),
            theme::text(),
        ));
        out.push((
            format!("lights {}  particles {}", sc.lights, d.rates.particles),
            theme::text(),
        ));
        out.push((
            format!(
                "enemies {} of {} shots {}",
                s.enemies.values().filter(|e| e.bind().alive()).count(),
                s.enemies.len(),
                s.enc.shots.len()
            ),
            theme::text(),
        ));
        out.push((
            format!(
                "remotes {}  orphans {:.0}",
                sc.remotes,
                monitor(Monitor::OBJECT_ORPHAN_NODE_COUNT)
            ),
            theme::text(),
        ));
    }
}
