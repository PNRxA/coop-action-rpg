//! The debug view, free camera, HUD, screenshots, the engine's log in the console.
//!
//! Canvas layers named `Dev...` belong to the developer tools: `hud off` leaves them alone and
//! `shot` leaves them out of the picture (but for the debug view's panel).

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use godot::classes::{
    CanvasLayer, DisplayServer, Engine, Input, LineEdit, Os, ProjectSettings, TextEdit,
};
use godot::global::Key;
use godot::prelude::*;

use super::debug_view::{DebugView, PANEL_LAYER};
use super::{Command, DevState, Out, Tone, say};
use crate::logic::dev::debugview::LAYERS;
use crate::logic::dev::englog::{self, Reader};
use crate::logic::dev::names::Named;
use crate::logic::dev::registry::opt;
use crate::logic::dev::{Args, Domain, Kind, Names, Section, Spec};
use crate::logic::math::V2;
use crate::nodes::game::{Game, Session};
use crate::nodes::perf::PerfProbe;

const ON: crate::logic::dev::Arg = opt("on", Kind::OnOff);

pub(super) const COMMANDS: &[Command] = &[
    Command::session(
        Spec::new("view", Section::Debug, "Draws a layer of the debug view over the world")
            .args(&[opt("layer", Kind::NameOr(Domain::View, &["all"])), ON])
            .harmless()
            .more("Without a layer, lists what is on. reach: where a character without unlocks can get to, worked out once per zone.")
            .examples(&["view hitboxes", "view ai on", "view all off"]),
        view_cmd,
    ),
    Command::game(
        Spec::new("perf", Section::Debug, "Shows the frame time overlay (F3)")
            .args(&[ON])
            .harmless()
            .anywhere(),
        |g, a| {
            let Some(mut p) = g.base().try_get_node_as::<PerfProbe>("PerfProbe") else {
                return Err("perf: the overlay is missing".into());
            };
            let now = p.bind().overlay_on();
            let on = a.toggle("on", now);
            if on != now {
                p.bind_mut().toggle_overlay();
            }
            say(state("perf", on))
        },
    ),
    Command::session(
        Spec::new("hud", Section::Debug, "Shows or hides the whole HUD, for clean pictures")
            .args(&[ON])
            .harmless()
            .more("Menus still show while they are open."),
        |g, _, a| {
            let on = a.toggle("on", !g.dev.debug.hud_off);
            g.dev.debug.hud_off = !on;
            say(state("hud", on))
        },
    ),
    Command::game(
        Spec::new("atmosphere", Section::Debug, "Mist, shade and lamps: the level for this run, or their file read anew")
            .args(&[opt("what", Kind::Word(&["off", "reduced", "full", "setting", "reload"]))])
            .harmless()
            .anywhere()
            .more("reload: `data/atmosphere.json` as it is on disk, for tuning while playing. setting: what the settings say again."),
        |_, a| {
            use crate::logic::prefs::Atmosphere;
            use crate::nodes::atmosphere;
            let what = a.str("what").unwrap_or("setting").to_owned();
            match what.as_str() {
                "reload" => atmosphere::reload().map_err(|e| format!("atmosphere: {e}"))?,
                "off" => atmosphere::force(Some(Atmosphere::Off)),
                "reduced" => atmosphere::force(Some(Atmosphere::Reduced)),
                "full" => atmosphere::force(Some(Atmosphere::Full)),
                _ => atmosphere::force(None),
            }
            say(format!("atmosphere: {what}"))
        },
    ),
    Command::session(
        Spec::new("weather", Section::Debug, "The weather: what there is, or another one for this run")
            .args(&[
                opt("kind", Kind::Word(&["clear", "rain", "spores", "ash", "mist", "glass", "draught", "setting"])),
                opt("strength", Kind::Num(0.0, 1.0)),
            ])
            .harmless()
            .more("Looks and sound only, and only for you. setting: the zone's own again. How much of it shows is up to Settings, Graphics, Weather."),
        |g, s, a| {
            use crate::logic::weather::{Kind, Weather};
            if let Some(what) = a.str("kind") {
                g.weather.instead = Kind::named(what).map(|kind| Weather {
                    kind,
                    strength: a.num("strength").unwrap_or(1.0),
                });
                g.tick_weather(s, 0.0);
            }
            say(g.weather_say(s))
        },
    ),
    Command::session(
        Spec::new("freecam", Section::Debug, "Flies the camera with the move keys; your character stands still")
            .args(&[ON])
            .harmless()
            .more("Page Up / Page Down zoom, Dash flies faster. The world keeps running. Ends with a zone change."),
        freecam,
    ),
    Command::game(
        Spec::new("shot", Section::Debug, "Saves a picture of the window, without the menu and the console")
            .args(&[opt("name", Kind::Text)])
            .harmless()
            .anywhere()
            .more("Into the folder screenshots of the game's user folder; prints the full path."),
        shot,
    ),
    Command::game(
        Spec::new("where", Section::Debug, "Prints zone, position, tile, who runs the zone and build")
            .harmless()
            .anywhere(),
        where_cmd,
    ),
    Command::game(
        Spec::new("log", Section::Debug, "Lists the engine's last warnings and errors, and where the full log is")
            .args(&[opt("n", Kind::Int(1, 200))])
            .harmless()
            .anywhere(),
        log_cmd,
    ),
];

pub(super) fn names(_g: &Game, n: &mut Names) {
    n.set(
        Domain::View,
        LAYERS
            .iter()
            .map(|(id, what)| Named::new(*id, *what))
            .collect(),
    );
}

pub(super) fn view(g: &Game, v: &mut crate::logic::dev::menu::View) {
    let d = &g.dev.debug;
    v.layers = d.view.layers.names().map(str::to_owned).collect();
    v.hud_off = d.hud_off;
    v.freecam = d.free.is_some();
    v.perf = g
        .base()
        .try_get_node_as::<PerfProbe>("PerfProbe")
        .is_some_and(|p| p.bind().overlay_on());
}

fn state(what: &str, on: bool) -> String {
    format!("{what}: {}", if on { "on" } else { "off" })
}

/// The free camera.
struct Free {
    pos: V2,
    zoom: f32,
    zone: String,
}

/// A picture on its way: taken once the tools' own layers are gone from the screen.
struct Shot {
    dir: String,
    name: String,
    /// Frame drawn from which on the picture is clean.
    after: i32,
    hidden: Vec<Gd<CanvasLayer>>,
}

/// Follows the engine's log file.
#[derive(Default)]
struct EngineLog {
    file: Option<std::fs::File>,
    path: PathBuf,
    at: u64,
    timer: f32,
    reader: Reader,
    buf: Vec<u8>,
}

#[derive(Default)]
pub(in crate::nodes::game) struct DevDebug {
    pub(super) view: DebugView,
    hud_off: bool,
    /// Layers hidden by `hud off`.
    hidden: Vec<Gd<CanvasLayer>>,
    free: Option<Free>,
    shot: Option<Shot>,
    log: EngineLog,
}

impl DevDebug {
    /// A picture is being taken: the next command waits for it.
    pub(super) fn busy(&self) -> bool {
        self.shot.is_some()
    }
}

fn view_cmd(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let d = &mut g.dev.debug.view;
    let Some(layer) = a.str("layer") else {
        let on: Vec<&str> = d.layers.names().collect();
        return say(if on.is_empty() {
            let left = ["DevView", PANEL_LAYER]
                .iter()
                .filter(|n| {
                    let root = g.base().clone().upcast::<Node>();
                    root.find_child_ex(**n).owned(false).done().is_some()
                        || s.world_root
                            .find_child_ex(**n)
                            .owned(false)
                            .done()
                            .is_some()
                })
                .count();
            format!(
                "nothing is on ({left} nodes left). Layers: {}",
                LAYERS.map(|l| l.0).join(", ")
            )
        } else {
            format!("on: {}", on.join(", "))
        });
    };
    let now = if layer == "all" {
        d.layers.any()
    } else {
        d.layers.has(layer)
    };
    let on = a.toggle("on", now);
    d.layers.set(layer, on);
    if !d.layers.any() {
        d.free();
    } else {
        g.dev_debug_draw(s);
    }
    say(state(&format!("view {layer}"), on))
}

fn freecam(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let on = a.toggle("on", g.dev.debug.free.is_some());
    if on && g.photo_is_open() {
        return Err("freecam: photo mode has the camera".into());
    }
    if on && g.dev.debug.free.is_none() {
        let pos = crate::nodes::lv(s.combat.camera.get_global_position());
        s.combat.camera.bind_mut().set_free(Some((pos, 1.0)));
        g.dev.debug.free = Some(Free {
            pos,
            zoom: 1.0,
            zone: s.zone.zone_id.clone(),
        });
    } else if !on && g.dev.debug.free.take().is_some() {
        end_freecam(s);
    }
    say(state("freecam", on))
}

fn end_freecam(s: &mut Session) {
    s.social.dev_hold = false;
    let feet = s.player.bind().feet();
    let mut c = s.combat.camera.bind_mut();
    c.set_free(None);
    c.reset_view();
    c.snap(feet);
}

fn shot(g: &mut Game, a: &Args) -> Out {
    if DisplayServer::singleton().get_name() == "headless" {
        return Err("shot: there is no picture without a window (running --headless)".into());
    }
    let name: String = a
        .str("name")
        .map(str::to_owned)
        .unwrap_or_else(|| {
            let t = godot::classes::Time::singleton().get_datetime_string_from_system();
            format!("shot_{t}")
        })
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_end_matches(".png").trim_matches('.').to_owned();
    if name.is_empty() {
        return Err("shot: expected a name of letters, digits, - and _".into());
    }
    let dir = ProjectSettings::singleton()
        .globalize_path("user://screenshots")
        .to_string();
    let mut hidden = Vec::new();
    for mut l in canvas_layers(&g.base().clone().upcast()) {
        if is_tools(&l, g.dev.debug.hud_off) && l.is_visible() {
            l.set_visible(false);
            hidden.push(l);
        }
    }
    g.dev.debug.shot = Some(Shot {
        dir,
        name,
        // The frame being built now is the first without them.
        after: Engine::singleton().get_frames_drawn() + 2,
        hidden,
    });
    Ok(Vec::new())
}

fn where_cmd(g: &mut Game, _: &Args) -> Out {
    let mut out = Vec::new();
    if let Some(s) = &g.session {
        let feet = s.player.bind().feet();
        let z = s.zone.zone();
        out.push(format!(
            "{} ({}), {} biome, {}x{} tiles",
            z.id,
            z.name,
            z.biome.id(),
            z.width,
            z.height
        ));
        out.push(format!(
            "at {:.0},{:.0}, tile {},{}",
            feet.x,
            feet.y,
            (feet.x / crate::logic::zone::TILE).floor(),
            ((feet.y - 0.5) / crate::logic::zone::TILE).floor()
        ));
        out.push(match &s.net {
            None => "solo: this game runs the zone".into(),
            Some(_) => format!(
                "online in '{}' as #{}: the server runs the zone",
                s.world_code,
                s.my_id.map_or(0, |i| i.0)
            ),
        });
    }
    out.push(format!(
        "game {} ({}, {}), network v{}, Godot {}, {}",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) {
            "debug build"
        } else {
            "release build"
        },
        if exported() {
            "exported"
        } else {
            "from source"
        },
        coop_protocol::PROTOCOL_VERSION,
        Engine::singleton()
            .get_version_info()
            .get("string")
            .map(|v| v.to_string())
            .unwrap_or_default(),
        std::env::consts::OS,
    ));
    Ok(out)
}

fn log_cmd(g: &mut Game, a: &Args) -> Out {
    let n = a.int("n").unwrap_or(10) as usize;
    let mut out: Vec<String> = g
        .dev
        .log
        .iter()
        .rev()
        .filter(|l| l.tone == Tone::Engine)
        .take(n)
        .map(|l| l.text.clone())
        .collect();
    out.reverse();
    if out.is_empty() {
        out.push("no engine warnings or errors so far".into());
    }
    out.push(if g.dev.debug.log.file.is_some() {
        format!("full log: {}", g.dev.debug.log.path.display())
    } else {
        "the engine writes no log file here".into()
    });
    Ok(out)
}

/// An exported game (its data is packed beside the program), not one run from source.
pub(super) fn exported() -> bool {
    Os::singleton().has_feature("template")
}

/// The canvas layers right under `n` (the session's hang under the game and its world).
fn canvas_layers(n: &Gd<Node>) -> Vec<Gd<CanvasLayer>> {
    n.get_children()
        .iter_shared()
        .filter_map(|c| c.try_cast::<CanvasLayer>().ok())
        .collect()
}

/// The dev menu's and the console's layers. The DEV marker stays in pictures of the HUD (it
/// says what was on), not in clean ones.
fn is_tools(l: &Gd<CanvasLayer>, clean: bool) -> bool {
    let name = l.get_name().to_string();
    name.starts_with("Dev") && name != PANEL_LAYER && (clean || !name.contains("Marker"))
}

/// The engine's log file, if it writes one.
fn log_path() -> Option<PathBuf> {
    let args = Os::singleton().get_cmdline_args();
    let args = args.as_slice();
    if let Some(i) = args.iter().position(|a| *a == "--log-file")
        && let Some(f) = args.get(i + 1)
    {
        return Some(PathBuf::from(f.to_string()));
    }
    let ps = ProjectSettings::singleton();
    let on = ps
        .get_setting_with_override("debug/file_logging/enable_file_logging")
        .try_to::<bool>()
        .unwrap_or(false);
    let path = ps
        .get_setting_with_override("debug/file_logging/log_path")
        .try_to::<GString>()
        .ok()?;
    on.then(|| PathBuf::from(ps.globalize_path(&path).to_string()))
}

impl EngineLog {
    /// Most read at once; a longer backlog (tools switched on late) starts near its end.
    const CHUNK: u64 = 128 * 1024;

    /// The warnings and errors added since the last call.
    fn poll(&mut self) -> Vec<String> {
        let Some(f) = &mut self.file else {
            return Vec::new();
        };
        let len = f.metadata().map_or(self.at, |m| m.len());
        if len == self.at {
            return self.reader.flush().into_iter().collect();
        }
        if len < self.at || len - self.at > 4 * Self::CHUNK {
            // (Shorter: another copy of the game started the file over.)
            self.at = len.saturating_sub(Self::CHUNK);
        }
        self.buf.clear();
        let read = f
            .seek(SeekFrom::Start(self.at))
            .and_then(|_| f.take(Self::CHUNK).read_to_end(&mut self.buf));
        let Ok(n) = read else {
            self.file = None;
            return Vec::new();
        };
        self.at += n as u64;
        self.reader.feed(&self.buf)
    }
}

impl DevState {
    /// A warning or error of the engine; one that came before lately only counts up.
    fn engine_line(&mut self, text: &str) {
        let again = self
            .log
            .iter_mut()
            .rev()
            .take(40)
            .filter(|l| l.tone == Tone::Engine)
            .find_map(|l| englog::repeat(&l.text, text).map(|t| (l, t)));
        if let Some((l, t)) = again {
            l.text = t;
            self.log_rev += 1;
            return;
        }
        self.print(Tone::Engine, text);
    }
}

impl Game {
    pub(super) fn dev_debug_install(&mut self) {
        if self.dev.forced_off {
            return;
        }
        // Opened now and kept: another copy of the game renames the file when it starts.
        if let Some(path) = log_path() {
            self.dev.debug.log.file = std::fs::File::open(&path).ok();
            self.dev.debug.log.path = path;
        }
    }

    pub(super) fn dev_debug_tick(&mut self, dt: f32) {
        let log = &mut self.dev.debug.log;
        log.timer -= dt;
        if log.timer <= 0.0 {
            log.timer = 0.5;
            if log.file.is_some() && crate::nodes::prefs::get().dev.tools {
                for l in self.dev.debug.log.poll() {
                    self.dev.engine_line(&l);
                }
            }
        }
        if self.dev.debug.hud_off || !self.dev.debug.hidden.is_empty() {
            self.dev_hud_tick();
        }
        if self.dev.debug.shot.is_some() {
            self.dev_shot_tick();
        }
        if let Some(lines) = self.dev.debug.view.poll_reach() {
            for l in lines {
                self.dev.print(Tone::Output, l);
            }
        }
        if self.dev.debug.free.is_some() || self.dev.debug.view.layers.any() {
            self.dev_view_tick(dt);
        }
    }

    /// While the free camera or a layer is on: camera keys, and the view itself
    /// while the game is paused (its tick draws it otherwise).
    fn dev_view_tick(&mut self, dt: f32) {
        let paused = self.sim_paused();
        let Some(mut s) = self.session.take() else {
            return;
        };
        self.dev_freecam_tick(&mut s, dt);
        if paused && self.dev.debug.view.layers.any() {
            self.dev_debug_draw(&mut s);
        }
        self.session = Some(s);
    }

    fn dev_freecam_tick(&mut self, s: &mut Session, dt: f32) {
        if self.dev.debug.free.is_none() {
            return;
        }
        let menu = self.menu_is_open() || self.dev_menu_open();
        // Someone types (console, chat): the letters are not for the camera.
        let typing = self
            .base()
            .get_viewport()
            .and_then(|v| v.gui_get_focus_owner())
            .is_some_and(|c| {
                c.clone().try_cast::<LineEdit>().is_ok() || c.try_cast::<TextEdit>().is_ok()
            });
        let Some(f) = &mut self.dev.debug.free else {
            return;
        };
        if f.zone != s.zone.zone_id {
            self.dev.debug.free = None;
            end_freecam(s);
            return;
        }
        s.social.dev_hold = true;
        if menu || typing {
            return;
        }
        let i = Input::singleton();
        let x = i.get_axis("move_left", "move_right") + i.get_axis("ui_left", "ui_right");
        let y = i.get_axis("move_up", "move_down") + i.get_axis("ui_up", "ui_down");
        let fast = if i.is_action_pressed("dash") {
            3.0
        } else {
            1.0
        };
        let step = 320.0 * fast * dt / f.zoom.min(1.0);
        f.pos += V2::new(x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)) * step;
        // A little past the map's edge, not lost in the dark.
        let size = s.level.pixel_size();
        f.pos.x = f.pos.x.clamp(-160.0, size.x + 160.0);
        f.pos.y = f.pos.y.clamp(-90.0, size.y + 90.0);
        let zoom = f32::from(i8::from(i.is_physical_key_pressed(Key::PAGEUP)))
            - f32::from(i8::from(i.is_physical_key_pressed(Key::PAGEDOWN)));
        f.zoom = (f.zoom * (1.0 + zoom * 1.5 * dt)).clamp(0.25, 4.0);
        s.combat.camera.bind_mut().set_free(Some((f.pos, f.zoom)));
    }

    /// `hud off` hides canvas layers, and new ones too (a session makes its own); while a menu
    /// is open they come back, because the menus are on one of them.
    fn dev_hud_tick(&mut self) {
        // (Photo mode puts away what is still there, and only that.)
        if self.photo_is_open() {
            return;
        }
        let hide = self.dev_hud_hidden();
        if !hide {
            for mut l in std::mem::take(&mut self.dev.debug.hidden) {
                if l.is_instance_valid() {
                    l.set_visible(true);
                }
            }
            return;
        }
        let mut layers = canvas_layers(&self.base().clone().upcast());
        if let Some(s) = &self.session {
            layers.extend(canvas_layers(&s.world_root.clone().upcast()));
        }
        for mut l in layers {
            // (Below 0: the picture of the world itself. 100 and up: the F3 overlay.)
            let hud = (0..100).contains(&l.get_layer());
            if hud && l.is_visible() && !l.get_name().to_string().starts_with("Dev") {
                l.set_visible(false);
                self.dev.debug.hidden.push(l);
            }
        }
    }

    /// Photo mode gives back the layers it put away: with `hud off` they stay away, and are ours.
    pub(in crate::nodes::game) fn dev_hud_back(&mut self, layers: Vec<Gd<CanvasLayer>>) {
        for mut l in layers.into_iter().filter(|l| l.is_instance_valid()) {
            if self.dev.debug.hud_off {
                self.dev.debug.hidden.push(l);
            } else {
                l.set_visible(true);
            }
        }
    }

    /// The free camera or a layer of the debug view is on.
    pub(in crate::nodes::game) fn dev_view_is_on(&self) -> bool {
        self.dev.debug.free.is_some() || self.dev.debug.view.layers.any()
    }

    /// The HUD is off and nothing that needs its layers is open.
    pub(in crate::nodes::game) fn dev_hud_hidden(&self) -> bool {
        self.dev.debug.hud_off
            && !self.menu_is_open()
            // (Photo mode puts it away by itself.)
            && !self.photo_is_open()
            && self.session.as_ref().is_none_or(|s| {
                !(s.zone.overlay_open()
                    || s.quests.dialogue_open()
                    // (Not `captures_input`: the free camera counts there.)
                    || s.social.blocks_hotkeys()
                    || s.coop.captures_input()
                    || s.coop.wev.results_open()
                    || s.lodging.captures_input()
                    || s.trials.results_up())
            })
    }

    fn dev_shot_tick(&mut self) {
        let ready = self
            .dev
            .debug
            .shot
            .as_ref()
            .is_some_and(|s| Engine::singleton().get_frames_drawn() >= s.after);
        if !ready {
            return;
        }
        let Some(shot) = self.dev.debug.shot.take() else {
            return;
        };
        self.combat_screenshot(&shot.dir, &shot.name);
        for mut l in shot.hidden {
            if l.is_instance_valid() {
                l.set_visible(true);
            }
        }
        let path = PathBuf::from(&shot.dir).join(format!("{}.png", shot.name));
        if path.exists() {
            self.dev
                .print(Tone::Output, format!("saved {}", path.display()));
        } else {
            self.dev.print(
                Tone::Error,
                format!("shot: could not write {}", path.display()),
            );
        }
    }

    /// The end of the session's tick: everything is where this frame shows it.
    pub(in crate::nodes::game) fn dev_debug_session(&mut self, s: &mut Session) {
        if self.dev.debug.view.layers.any() {
            self.dev_debug_draw(s);
        }
    }

    /// The tools were switched off: no view, no free camera, the HUD back.
    pub(super) fn dev_debug_off(&mut self, s: Option<&mut Session>) {
        let d = &mut self.dev.debug;
        d.view.layers.set("all", false);
        d.view.free();
        // (`dev_hud_tick` shows the layers again.)
        d.hud_off = false;
        if d.free.take().is_some()
            && let Some(s) = s
        {
            end_freecam(s);
        }
    }

    pub(super) fn dev_debug_ended(&mut self) {
        // (`reconnect` keeps what is on.)
        let stay = self.reconnect.is_some();
        let d = &mut self.dev.debug;
        d.view.session_ended(stay);
        d.free = None;
        d.hud_off &= stay;
        for mut l in std::mem::take(&mut d.hidden) {
            if l.is_instance_valid() {
                l.set_visible(true);
            }
        }
    }
}
