//! Test hooks of the Dead Mile, and what the pilot sees of it (its strategy: `logic/pilot/haul.rs`).
//!
//! `--haul-open[=SEED]`: opens a road (with this seed) as soon as the session stands. `--haul-join`: goes after the first party member
//! who is on one (`--haul-join=SECS`: that long after they set out). `--haul-back`: back to the journey this character left, as
//! Hob's menu offers it. `--haul-wait=N`: nobody pushes before N are here.
//! `--haul-leave=SECS`: this game ends so long into the journey
//! (`--haul-leave-can`: with a can in hand, from then on). `--haul-go=SECS`: walks out to Hob instead. `--haul-idle`: does nothing at all.
//! `--haul-quit`: ends after the results. `--haul-shots=DIR`: a picture of every place and of each foe striking in the dark; `--haul-film=PLACE:SECS`: twelve a second of this one
//! (`start`, `hoist`...) for so long instead.

use coop_protocol::PlayerId;
use coop_sim::haul::run::{Load, Stage};
use coop_sim::haul::{is_road, road::Kind};
use godot::prelude::*;

use super::travel::Arrival;
use super::{Game, Session};
use crate::logic::pilot::View;
use crate::logic::pilot::haul::{Does, Memory, RoadView, order};

#[derive(Debug, Default)]
pub(in crate::nodes) struct HaulBot {
    open: Option<Option<u32>>,
    join: Option<f32>,
    back: bool,
    wait: usize,
    leave: Option<f32>,
    with_can: bool,
    go: Option<f32>,
    idle: bool,
    quit: bool,
    shots: Option<String>,
    shot_t: f32,
    shot: Vec<Kind>,
    /// Foes photographed as they strike out of the dark.
    struck: Vec<String>,
    /// A picture that is due, and how many more frames are drawn before it.
    due: Option<(String, u8)>,
    film: Option<(String, f32)>,
    /// Seconds of it so far.
    filmed: f32,
    frame: u32,
    t: f32,
    joined_t: f32,
    done_t: f32,
}

fn arg(name: &str) -> Option<String> {
    let all = godot::classes::Os::singleton().get_cmdline_user_args();
    all.as_slice().iter().find_map(|a| {
        let a = a.to_string();
        let rest = a.strip_prefix(name)?;
        match rest.strip_prefix('=') {
            Some(v) => Some(v.to_owned()),
            None => rest.is_empty().then(String::new),
        }
    })
}

impl HaulBot {
    pub fn from_args() -> Self {
        let secs = |n: &str| arg(n).map(|v| v.parse().unwrap_or(0.0));
        Self {
            open: arg("--haul-open").map(|v| v.parse().ok()),
            join: secs("--haul-join"),
            back: arg("--haul-back").is_some(),
            wait: arg("--haul-wait").and_then(|v| v.parse().ok()).unwrap_or(1),
            leave: secs("--haul-leave"),
            with_can: arg("--haul-leave-can").is_some(),
            go: secs("--haul-go"),
            idle: arg("--haul-idle").is_some(),
            quit: arg("--haul-quit").is_some(),
            shots: arg("--haul-shots"),
            film: arg("--haul-film").and_then(|v| {
                let (place, secs) = v.split_once(':')?;
                Some((place.to_owned(), secs.parse().ok()?))
            }),
            ..Default::default()
        }
    }
}

impl Game {
    pub(super) fn haul_bot(&mut self, s: &mut Session, dt: f32) {
        let b = &mut s.haul.bot;
        b.t += dt;
        let calm = !s.zone.fade_active() && !s.zone.awaiting_welcome;
        if !calm || s.haul.bot.t < 1.0 {
            return;
        }
        if !s.haul.here() {
            if let Some(seed) = s.haul.bot.open.take() {
                self.haul_open(s, seed);
            } else if std::mem::take(&mut s.haul.bot.back) {
                let waits = self.character.haul.waits(super::econ::server_now());
                godot_print!("[haul] bot: back to {waits:?}");
                if waits.is_some() {
                    self.haul_menu_pick(s, super::haul::Pick::Back);
                }
            } else if let Some(wait) = s.haul.bot.join {
                let there = s.zone.party.values().find(|m| is_road(&m.zone));
                if let Some((zone, id)) = there.map(|m| (m.zone.clone(), m.id)) {
                    s.haul.bot.joined_t += dt;
                    if s.haul.bot.joined_t >= wait {
                        s.haul.bot.join = None;
                        godot_print!("[haul] bot: after {}", id.0);
                        self.start_travel(s, &zone, Arrival::Ally(id));
                    }
                }
            } else if s.haul.bot.quit && s.haul.bot.done_t > 0.0 {
                self.base().get_tree().quit();
            }
            return;
        }
        self.haul_shots(s, dt);
        let secs = s.haul.s.secs;
        let rolls = s.haul.stage() == Stage::Rolls;
        let can = s.haul.load_of(s.me()) == Some(Load::Can);
        if rolls && s.haul.bot.leave.is_some_and(|at| secs >= at) && (can || !s.haul.bot.with_can) {
            godot_print!("[haul] bot: this game ends here, can in hand: {can}");
            s.haul.bot.leave = None;
            self.base().get_tree().quit();
            return;
        }
        if rolls && s.haul.bot.go.is_some_and(|at| secs >= at) {
            s.haul.bot.go = None;
            return self.haul_go_back(s);
        }
        if s.haul.stage().over() {
            s.haul.bot.done_t += dt;
            if s.haul.bot.quit && s.haul.bot.done_t > 6.0 {
                self.save_character_now();
                self.base().get_tree().quit();
            }
        }
    }

    /// What the pilot does on the road. (`None`: we aren't on one.)
    pub(super) fn haul_pilot(
        &self,
        s: &Session,
        v: &View,
        m: &mut Memory,
        wait: usize,
    ) -> Option<Does> {
        let road = s.haul.road.clone().filter(|_| s.haul.is_heard())?;
        if s.haul.bot.idle {
            return Some(Does::Keys(Default::default()));
        }
        let me = s.me();
        let mut ids: Vec<PlayerId> = s.remotes.keys().copied().collect();
        ids.push(me);
        ids.sort_unstable();
        let r = RoadView {
            s: &s.haul.s,
            road: &road,
            me,
            role: ids.iter().position(|p| *p == me).unwrap_or(0),
            party: ids.len(),
            wait: wait.max(s.haul.bot.wait),
            holds: s.haul.hold.is_some(),
        };
        let does = order(&r, v, m);
        if let Some(text) = m.report.take() {
            godot_print!("{text}");
        }
        Some(does)
    }

    /// A picture of every place as the cart comes through it.
    fn haul_shots(&mut self, s: &mut Session, dt: f32) {
        let Some(dir) = s.haul.bot.shots.clone() else {
            return;
        };
        s.haul.bot.shot_t += dt;
        // (Without a graphics card drawing is what takes the time: only the frames before a picture are drawn. Needs --fixed-fps, and
        // that no particles of the graphics card are in the picture.)
        let mut server = godot::classes::RenderingServer::singleton();
        if let Some((path, left)) = &mut s.haul.bot.due {
            *left -= 1;
            if *left == 0 {
                let view = self.base().get_viewport();
                let img = view
                    .and_then(|v| v.get_texture())
                    .and_then(|t| t.get_image());
                if let Some(img) = img {
                    img.save_png(path.as_str());
                    godot_print!("[haul] picture {path}");
                }
                s.haul.bot.due = None;
                server.set_render_loop_enabled(false);
            }
            return;
        }
        if let Some((place, secs)) = s.haul.bot.film.clone() {
            let at = (s.haul.road.as_ref()).and_then(|r| coop_sim::haul::run::place(&s.haul.s, r));
            let on = at.is_some_and(|k| format!("{k:?}").eq_ignore_ascii_case(&place));
            let on = on && (at != Some(Kind::Hoist) || s.haul.s.lift > 30.0);
            server.set_render_loop_enabled(on);
            if !on {
                return;
            }
            let was = (s.haul.bot.filmed * 12.0) as u32;
            s.haul.bot.filmed += dt;
            let now = (s.haul.bot.filmed * 12.0) as u32;
            if now > was && now > 3 {
                s.haul.bot.frame += 1;
                let path = format!("{dir}/film_{:04}.png", s.haul.bot.frame);
                let view = self.base().get_viewport();
                let img = view
                    .and_then(|v| v.get_texture())
                    .and_then(|t| t.get_image());
                if let Some(img) = img {
                    img.save_png(path.as_str());
                }
            }
            if s.haul.bot.filmed > secs {
                self.base().get_tree().quit();
            }
            return;
        }
        server.set_render_loop_enabled(false);
        let Some(r) = s.haul.road.clone() else {
            return;
        };
        let (x, v) = (s.haul.s.x, s.haul.s.v);
        let Some((_, p)) = r.piece_at(x) else {
            return;
        };
        // (Hob's first note, a second after it came up.)
        let reads = s.haul.note.as_ref().is_some_and(|(_, t)| *t < 3.5);
        if reads && !s.haul.bot.struck.iter().any(|k| k == "note") {
            s.haul.bot.struck.push("note".into());
            s.haul.bot.due = Some((format!("{dir}/note.png"), 8));
            server.set_render_loop_enabled(true);
            return;
        }
        // (And each kind of foe once as it winds up out in the dark.)
        let strikes = s.enemies.values().find_map(|e| {
            let e = e.bind();
            let at = e.feet();
            let kind = e.brain().def.name.clone();
            let dark = !coop_sim::haul::is_lit(&s.haul.s, &r, at);
            let new = dark && e.brain().winding_up() && !s.haul.bot.struck.contains(&kind);
            let here = (at - s.player.bind().feet()).length() < 260.0;
            (new && here).then_some(kind)
        });
        if let Some(kind) = strikes {
            let path = format!("{dir}/strike_{}.png", kind.replace(' ', "_")).to_lowercase();
            s.haul.bot.struck.push(kind);
            s.haul.bot.due = Some((path, 6));
            server.set_render_loop_enabled(true);
            return;
        }
        let mid = x > (p.x0 + p.x1) * 0.5 - 60.0 || v.abs() < 1.0 && x > p.x0 + 180.0;
        if mid && !s.haul.bot.shot.contains(&p.kind) && s.haul.bot.shot_t > 2.0 {
            s.haul.bot.shot.push(p.kind);
            s.haul.bot.shot_t = 0.0;
            let path = format!("{dir}/haul_{:?}.png", p.kind).to_lowercase();
            s.haul.bot.due = Some((path, 8));
            server.set_render_loop_enabled(true);
        }
    }
}
