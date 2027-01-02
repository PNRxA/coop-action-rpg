//! Performance probe: frame-time statistics, the perf harness and the hidden debug overlay.
//!
//! Always present (added by `Game`), but idle unless asked:
//!
//! - **F3** (or `--perf-overlay`) toggles a small overlay: frame-time graph, FPS, draw calls,
//!   nodes, lights, remote players, enemies, bandwidth, memory. Players on a real GPU can
//!   report these numbers (`docs/PERFORMANCE.md`).
//! - `--perf-harness=<scene>`: per-system spans on; after `--perf-warmup=<frames>` (default
//!   120) it records `--perf-frames=<n>` frames (default 1200), then prints one
//!   `[perf-summary] {json}` line (and writes it to `--perf-out=<file>`); `--perf-quit` quits
//!   afterwards. CPU-side numbers: frame interval, the game tick and its per-system spans,
//!   Rust allocations per frame. GPU-side proxies: draw calls, objects, primitives,
//!   texture / video memory (0 headless).
//! - `--perf-soak=<secs>`: every SECS of game time a `[perf-soak]` line with RSS, nodes, orphan nodes,
//!   objects, resources and texture memory (leak hunting over long runs).

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::time::Instant;

use godot::classes::performance::Monitor;
use godot::classes::rendering_server::RenderingInfo;
use godot::classes::{
    CanvasLayer, Control, IControl, INode, InputEvent, InputEventKey, Os, Performance,
    RenderingServer, ThemeDb,
};
use godot::global::Key;
use godot::prelude::*;

use super::theme;
use crate::logic::perf::{self, SYS_COUNT, Summary, Sys};

/// Frames shown in the overlay graph.
const GRAPH_FRAMES: usize = 240;
/// The harness logs where a frame longer than this went.
const HITCH_MS: f64 = 50.0;

#[derive(Default, Clone)]
struct Config {
    harness: Option<String>,
    warmup: u32,
    frames: u32,
    out: Option<String>,
    quit: bool,
    overlay: bool,
    soak: Option<f64>,
    /// Save a screenshot (with the overlay, if shown) here when the harness finishes.
    shot: Option<String>,
}

impl Config {
    fn from_args() -> Self {
        let args: Vec<String> = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .map(|s| s.to_string())
            .collect();
        let val = |k: &str| {
            args.iter()
                .find_map(|a| a.strip_prefix(k).map(str::to_owned))
        };
        Self {
            harness: val("--perf-harness="),
            warmup: val("--perf-warmup=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(120),
            frames: val("--perf-frames=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1200),
            out: val("--perf-out="),
            quit: args.iter().any(|a| a == "--perf-quit"),
            overlay: args.iter().any(|a| a == "--perf-overlay"),
            soak: val("--perf-soak=").and_then(|v| v.parse().ok()),
            shot: val("--perf-shot="),
        }
    }
}

/// Everything recorded per measured frame.
#[derive(Default)]
struct Record {
    frame_ms: Vec<f64>,
    allocs: Vec<f64>,
    alloc_kb: Vec<f64>,
    draw_calls: Vec<f64>,
    objects: Vec<f64>,
    primitives: Vec<f64>,
    sys: Vec<Vec<f64>>,
    sys_allocs: Vec<u64>,
    nodes_max: f64,
    lights_max: u32,
    remotes_max: u32,
    enemies_max: u32,
    enemies_active: Vec<f64>,
    rss_start: u64,
    bytes_in: u64,
    bytes_out: u64,
    started: Option<Instant>,
}

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct PerfProbe {
    base: Base<Node>,
    cfg: Config,
    last: Option<Instant>,
    frame: u64,
    last_allocs: (u64, u64),
    /// Recent frame times (ms) for the overlay graph.
    recent: VecDeque<f32>,
    rec: Option<Record>,
    done: bool,
    /// Game seconds since start, and when the next `[perf-soak]` line is due.
    game_t: f64,
    soak_next: f64,
    started: Option<Instant>,
    prev_probe: Option<Instant>,
    overlay: Option<(Gd<CanvasLayer>, Gd<PerfOverlay>)>,
    /// Overlay text refresh timer, last traffic totals and when.
    text_t: f64,
    traffic: (u64, u64, Option<Instant>),
}

#[godot_api]
impl INode for PerfProbe {
    fn ready(&mut self) {
        self.cfg = Config::from_args();
        self.started = Some(Instant::now());
        if let Some(scene) = &self.cfg.harness {
            perf::set_enabled(true);
            godot_print!(
                "[perf] harness '{scene}': warmup {} frames, measuring {}",
                self.cfg.warmup,
                self.cfg.frames
            );
        }
        if self.cfg.overlay {
            self.toggle_overlay();
        }
        // Always last in the frame, so the interval covers everything else.
        self.base_mut().set_process_priority(i32::MAX);
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
    }

    fn exit_tree(&mut self) {
        // The game quit before the harness had all its frames (a tour that ended): report
        // what was measured.
        if self.cfg.harness.is_some() && !self.done && self.rec.is_some() {
            self.cfg.quit = false;
            self.cfg.shot = None;
            self.finish();
        }
    }

    fn input(&mut self, ev: Gd<InputEvent>) {
        if let Ok(k) = ev.try_cast::<InputEventKey>()
            && k.is_pressed()
            && !k.is_echo()
            && k.get_keycode() == Key::F3
        {
            self.toggle_overlay();
        }
    }

    fn process(&mut self, delta: f64) {
        let now = Instant::now();
        let dt_ms = self
            .last
            .map_or(0.0, |l| now.duration_since(l).as_secs_f64() * 1000.0);
        self.last = Some(now);
        self.frame += 1;
        let allocs = perf::allocs();
        let (da, db) = (allocs.0 - self.last_allocs.0, allocs.1 - self.last_allocs.1);
        self.last_allocs = allocs;
        if self.overlay.is_some() {
            self.recent.push_back(dt_ms as f32);
            while self.recent.len() > GRAPH_FRAMES {
                self.recent.pop_front();
            }
            self.update_overlay(dt_ms, da);
        }
        let spans = perf::take();
        let span_allocs = perf::take_allocs();
        // Engine time around the game tick: from the previous frame's probe to the tick's
        // start (deletions, rendering, input), and from its end to now (physics, process).
        let around = perf::take_tick_at()
            .zip(self.prev_probe)
            .map(|((t0, t1), prev)| {
                (
                    t0.saturating_duration_since(prev).as_secs_f64() * 1000.0,
                    now.saturating_duration_since(t1).as_secs_f64() * 1000.0,
                )
            });
        self.prev_probe = Some(now);
        if self.cfg.harness.is_some() && !self.done {
            self.harness_frame(dt_ms, da, db, &spans, &span_allocs, around);
        }
        if let Some(every) = self.cfg.soak {
            // Game time (a --fixed-fps soak runs many times faster than the clock).
            self.game_t += delta;
            if self.game_t >= self.soak_next {
                self.soak_next = self.game_t + every;
                self.soak_line();
            }
        }
    }
}

pub(crate) fn monitor(m: Monitor) -> f64 {
    Performance::singleton().get_monitor(m)
}

pub(crate) fn render_info(i: RenderingInfo) -> f64 {
    RenderingServer::singleton().get_rendering_info(i) as f64
}

impl PerfProbe {
    fn harness_frame(
        &mut self,
        dt_ms: f64,
        da: u64,
        db: u64,
        spans: &[u64; SYS_COUNT],
        span_allocs: &[u64; SYS_COUNT],
        around: Option<(f64, f64)>,
    ) {
        if self.frame <= u64::from(self.cfg.warmup) {
            return;
        }
        let rec = self.rec.get_or_insert_with(|| {
            let t = crate::net::traffic::totals();
            Record {
                sys: vec![Vec::new(); SYS_COUNT],
                sys_allocs: vec![0; SYS_COUNT],
                rss_start: perf::rss_bytes(),
                bytes_in: t.0,
                bytes_out: t.1,
                started: Some(Instant::now()),
                ..Default::default()
            }
        });
        rec.frame_ms.push(dt_ms);
        if dt_ms > HITCH_MS {
            // Where a long frame went (CPU side; the rest is the engine / renderer).
            let mut top: Vec<(u64, Sys)> = spans
                .iter()
                .zip(Sys::ALL)
                .filter(|(_, s)| *s != Sys::Tick)
                .map(|(ns, s)| (*ns, s))
                .collect();
            top.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
            let top: Vec<String> = top
                .iter()
                .take(3)
                .filter(|(ns, _)| *ns > 100_000)
                .map(|(ns, s)| format!("{}={:.1}", s.name(), *ns as f64 / 1e6))
                .collect();
            let (before, after) = around.unwrap_or_default();
            godot_print!(
                "[perf] hitch {dt_ms:.1} ms at frame {}: engine before tick={before:.1} tick={:.1} engine after={after:.1} | {}",
                self.frame,
                spans[Sys::Tick as usize] as f64 / 1e6,
                top.join(" ")
            );
        }
        rec.allocs.push(da as f64);
        rec.alloc_kb.push(db as f64 / 1024.0);
        rec.draw_calls
            .push(render_info(RenderingInfo::TOTAL_DRAW_CALLS_IN_FRAME));
        rec.objects
            .push(render_info(RenderingInfo::TOTAL_OBJECTS_IN_FRAME));
        rec.primitives
            .push(render_info(RenderingInfo::TOTAL_PRIMITIVES_IN_FRAME));
        for (i, ns) in spans.iter().enumerate() {
            rec.sys[i].push(*ns as f64 / 1e6);
            rec.sys_allocs[i] += span_allocs[i];
        }
        rec.nodes_max = rec.nodes_max.max(monitor(Monitor::OBJECT_NODE_COUNT));
        let sc = perf::scene();
        rec.lights_max = rec.lights_max.max(sc.lights);
        rec.remotes_max = rec.remotes_max.max(sc.remotes);
        rec.enemies_max = rec.enemies_max.max(sc.enemies);
        rec.enemies_active.push(f64::from(sc.enemies_active));
        if rec.frame_ms.len() as u32 >= self.cfg.frames {
            self.finish();
        }
    }

    fn finish(&mut self) {
        self.done = true;
        let Some(rec) = self.rec.take() else {
            return;
        };
        let scene = self.cfg.harness.clone().unwrap_or_default();
        let secs = rec
            .started
            .map_or(1.0, |t| t.elapsed().as_secs_f64())
            .max(1e-3);
        let t = crate::net::traffic::totals();
        let mut j = String::new();
        let _ = write!(
            j,
            "{{\"scene\":\"{scene}\",\"frames\":{},\"wall_s\":{secs:.2},",
            rec.frame_ms.len()
        );
        let mut series = |name: &str, v: &[f64]| {
            let _ = write!(j, "\"{name}\":{},", Summary::of(v).json());
        };
        series("frame_ms", &rec.frame_ms);
        series("allocs_per_frame", &rec.allocs);
        series("alloc_kb_per_frame", &rec.alloc_kb);
        series("draw_calls", &rec.draw_calls);
        series("objects", &rec.objects);
        series("primitives", &rec.primitives);
        series("enemies_active", &rec.enemies_active);
        j.push_str("\"sys_ms\":{");
        for (i, s) in Sys::ALL.iter().enumerate() {
            let _ = write!(
                j,
                "{}\"{}\":{}",
                if i > 0 { "," } else { "" },
                s.name(),
                Summary::of(&rec.sys[i]).json()
            );
        }
        j.push_str("},\"sys_allocs_per_frame\":{");
        let frames = rec.frame_ms.len().max(1) as f64;
        for (i, s) in Sys::ALL.iter().enumerate() {
            let _ = write!(
                j,
                "{}\"{}\":{:.1}",
                if i > 0 { "," } else { "" },
                s.name(),
                rec.sys_allocs[i] as f64 / frames
            );
        }
        j.push_str("},\"events_ms\":{");
        for (i, s) in [Sys::Compose, Sys::ComposeBg, Sys::ZoneLoad, Sys::Save]
            .iter()
            .enumerate()
        {
            let _ = write!(
                j,
                "{}\"{}\":{}",
                if i > 0 { "," } else { "" },
                s.name(),
                Summary::of(&perf::events(*s)).json()
            );
        }
        let _ = write!(
            j,
            "}},\"nodes\":{:.0},\"nodes_max\":{:.0},\"orphans\":{:.0},\"objects_total\":{:.0},\
             \"resources\":{:.0},\"texture_mb\":{:.1},\"video_mb\":{:.1},\"static_mb\":{:.1},\
             \"rss_mb\":{:.1},\"rss_start_mb\":{:.1},\"lights_max\":{},\"remotes_max\":{},\
             \"enemies_max\":{},\"net_in_kbs\":{:.1},\"net_out_kbs\":{:.1},\"startup_ms\":{:.0}}}",
            monitor(Monitor::OBJECT_NODE_COUNT),
            rec.nodes_max,
            monitor(Monitor::OBJECT_ORPHAN_NODE_COUNT),
            monitor(Monitor::OBJECT_COUNT),
            monitor(Monitor::OBJECT_RESOURCE_COUNT),
            render_info(RenderingInfo::TEXTURE_MEM_USED) / 1048576.0,
            render_info(RenderingInfo::VIDEO_MEM_USED) / 1048576.0,
            monitor(Monitor::MEMORY_STATIC) / 1048576.0,
            perf::rss_bytes() as f64 / 1048576.0,
            rec.rss_start as f64 / 1048576.0,
            rec.lights_max,
            rec.remotes_max,
            rec.enemies_max,
            (t.0 - rec.bytes_in) as f64 / secs / 1000.0,
            (t.1 - rec.bytes_out) as f64 / secs / 1000.0,
            startup_ms(),
        );
        godot_print!("[perf-summary] {j}");
        if let Some(path) = &self.cfg.out
            && let Err(e) = std::fs::write(path, format!("{j}\n"))
        {
            godot_warn!("[perf] could not write {path}: {e}");
        }
        perf::set_enabled(false);
        if let Some(path) = self.cfg.shot.clone() {
            self.screenshot(&path);
        }
        if self.cfg.quit {
            self.base().get_tree().quit();
        }
    }

    fn screenshot(&self, path: &str) {
        if godot::classes::DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|t| t.get_image())
        else {
            return;
        };
        img.save_png(path);
        godot_print!("[perf] screenshot {path}");
    }

    fn soak_line(&self) {
        let t = self.game_t;
        let sheets = super::sheet_sprite::foes_held();
        godot_print!(
            "[perf-soak] t={t:.0} sheets_mb={:.1} sheets_shown_mb={:.1} rss_mb={:.1} static_mb={:.1} nodes={:.0} orphans={:.0} objects={:.0} resources={:.0} texture_mb={:.1} remotes={} enemies={} allocs={}",
            sheets.0 as f64 / 1048576.0,
            sheets.1 as f64 / 1048576.0,
            perf::rss_bytes() as f64 / 1048576.0,
            monitor(Monitor::MEMORY_STATIC) / 1048576.0,
            monitor(Monitor::OBJECT_NODE_COUNT),
            monitor(Monitor::OBJECT_ORPHAN_NODE_COUNT),
            monitor(Monitor::OBJECT_COUNT),
            monitor(Monitor::OBJECT_RESOURCE_COUNT),
            render_info(RenderingInfo::TEXTURE_MEM_USED) / 1048576.0,
            perf::scene().remotes,
            perf::scene().enemies,
            perf::allocs().0,
        );
    }

    pub fn overlay_on(&self) -> bool {
        self.overlay.is_some()
    }

    pub fn toggle_overlay(&mut self) {
        if let Some((mut layer, _)) = self.overlay.take() {
            layer.queue_free();
            self.recent.clear();
            return;
        }
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("PerfOverlay");
        layer.set_layer(128);
        let mut o = PerfOverlay::new_alloc();
        o.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        o.set_size(OVERLAY_SIZE);
        o.set_position(overlay_pos(360.0, OVERLAY_SIZE.y));
        layer.add_child(&o);
        self.base_mut().add_child(&layer);
        self.text_t = 0.0;
        self.overlay = Some((layer, o));
    }

    fn update_overlay(&mut self, dt_ms: f64, allocs: u64) {
        let Some((_, o)) = &mut self.overlay else {
            return;
        };
        let mut ov = o.bind_mut();
        ov.graph.clear();
        ov.graph.extend(self.recent.iter().copied());
        self.text_t += dt_ms / 1000.0;
        if self.text_t >= 0.25 || ov.text.is_empty() {
            let secs = self.text_t.max(1e-3);
            self.text_t = 0.0;
            let now = Instant::now();
            let t = crate::net::traffic::totals();
            let (kin, kout) = match self.traffic.2 {
                Some(at) => {
                    let s = now.duration_since(at).as_secs_f64().max(1e-3);
                    (
                        (t.0 - self.traffic.0) as f64 / s / 1000.0,
                        (t.1 - self.traffic.1) as f64 / s / 1000.0,
                    )
                }
                None => (0.0, 0.0),
            };
            let _ = secs;
            self.traffic = (t.0, t.1, Some(now));
            let n = self.recent.len().max(1) as f32;
            let avg = self.recent.iter().sum::<f32>() / n;
            let worst = self.recent.iter().copied().fold(0.0, f32::max);
            let sc = perf::scene();
            ov.text = format!(
                "{:.1} ms avg ({:.0} fps)  worst {:.1}\ndraw {:.0}  objs {:.0}  nodes {:.0}\nlights {}  remotes {}  enemies {}\nnet in {:.1} out {:.1} KB/s\nrss {:.0} MB  tex {:.0} MB  alloc/f {}",
                avg,
                1000.0 / avg.max(0.01),
                worst,
                render_info(RenderingInfo::TOTAL_DRAW_CALLS_IN_FRAME),
                render_info(RenderingInfo::TOTAL_OBJECTS_IN_FRAME),
                monitor(Monitor::OBJECT_NODE_COUNT),
                sc.lights,
                sc.remotes,
                sc.enemies,
                kin,
                kout,
                perf::rss_bytes() as f64 / 1048576.0,
                render_info(RenderingInfo::TEXTURE_MEM_USED) / 1048576.0,
                allocs,
            );
        }
        drop(ov);
        let h = o
            .get_viewport()
            .map_or(360.0, |v| v.get_visible_rect().size.y);
        let pos = overlay_pos(h, o.get_size().y);
        o.set_position(pos);
        o.queue_redraw();
    }
}

const OVERLAY_SIZE: Vector2 = Vector2::new(216.0, 92.0);

/// Where the overlay sits on the 640x360 HUD canvas: the left edge, between the quest tracker
/// (under the player frame, top left) and the feed / chat (bottom left), level with the open
/// world. Nothing of the HUD has a home there (docs/UI.md, HUD priority): the player frame,
/// quest tracker, feed, quick bar, party list, boss bar and hint card all stay uncovered.
fn overlay_pos(view_h: f32, h: f32) -> Vector2 {
    let top = 140.0_f32;
    // Bottom of the free band: the feed's top line (5 lines + chat above the bottom edge).
    let bottom = view_h - 124.0;
    Vector2::new(4.0, top.min((bottom - h).max(4.0)))
}

/// Milliseconds from engine start to the first frame of the title / session (set once).
fn startup_ms() -> f64 {
    STARTUP.with(std::cell::Cell::get)
}

thread_local! {
    static STARTUP: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// Records the startup time (engine start -> now) once, and logs it.
pub fn mark_startup(what: &str) {
    if STARTUP.with(std::cell::Cell::get) > 0.0 {
        return;
    }
    let ms = godot::classes::Time::singleton().get_ticks_usec() as f64 / 1000.0;
    STARTUP.with(|c| c.set(ms));
    godot_print!("[perf] startup: {what} after {ms:.0} ms");
}

/// The overlay's drawing (graph + text).
#[derive(GodotClass)]
#[class(base = Control, init)]
pub struct PerfOverlay {
    base: Base<Control>,
    graph: Vec<f32>,
    text: String,
}

#[godot_api]
impl IControl for PerfOverlay {
    fn draw(&mut self) {
        let size = self.base().get_size();
        let gh = 26.0;
        let graph = std::mem::take(&mut self.graph);
        let text = self.text.clone();
        let mut b = self.base_mut();
        b.draw_rect(
            Rect2::new(Vector2::ZERO, size),
            theme::alpha(theme::COL_SHADE, 0.6),
        );
        // 16.7 ms and 33.3 ms guides; the graph scales to 50 ms.
        let y_of = |ms: f32| gh - (ms / 50.0).min(1.0) * gh + 2.0;
        for (ms, c) in [
            (16.7, theme::alpha(theme::good(), 0.5)),
            (33.3, theme::alpha(theme::COL_PROGRESS, 0.5)),
        ] {
            b.draw_line(
                Vector2::new(0.0, y_of(ms)),
                Vector2::new(size.x, y_of(ms)),
                c,
            );
        }
        let dx = size.x / GRAPH_FRAMES as f32;
        for (i, ms) in graph.iter().enumerate() {
            let x = i as f32 * dx;
            let col = if *ms > 33.3 {
                theme::bad()
            } else if *ms > 17.5 {
                theme::COL_PROGRESS
            } else {
                theme::good()
            };
            b.draw_line(Vector2::new(x, gh + 2.0), Vector2::new(x, y_of(*ms)), col);
        }
        if let Some(font) = ThemeDb::singleton().get_fallback_font() {
            for (i, line) in text.lines().enumerate() {
                b.draw_string_ex(&font, Vector2::new(3.0, gh + 13.0 + i as f32 * 12.0), line)
                    .font_size(10)
                    .modulate(theme::text())
                    .done();
            }
        }
        drop(b);
        self.graph = graph;
    }
}
