//! The bot that fights Old Fathom, for tests and for its balance (docs/OLD_FATHOM.md, "Measured").
//!
//! It walks, jumps and strikes by the same input as a player and takes every blow it doesn't get away from. It climbs by a
//! short cut: after as long as the climb takes it stands up there. What it does goes by its place among those here, so that a few of
//! them share the work as people who talk would.
//!
//! - `--giant-bot[=0..1]` plays (how many of its blows it sees coming; 0.75 without a number).
//! - `--giant-go[=SECS]` goes down the Low Line, SECS into the session. `--giant-call`: calls it. `--giant-wait=N`: rings the bell when
//!   so many are here.
//! - `--giant-coins=N`: so many coins; `--giant-beaten`: the Great Balance is level, so that it may be called. `--giant-fights=N`: after so
//!   many it goes up the line again and quits. `--giant-go-when=FILE`: goes down once that file is there.
//! - `--giant-level=N` `--giant-gear=forged|best`: the typical character of that level, in that gear.
//! - `--giant-again`: goes on to the next fight. Without it the bot stops after the first.
//! - `--giant-leave=SECS`: its game is gone SECS into the fight. `--giant-off=SECS`: it goes up the line then.
//! - `--giant-idle`: stands about. `--giant-lie`: is where the blows fall, and lies there.
//! - `--giant-shots=DIR`: pictures of every part of the fight. `--giant-quit`: quits once it has been paid.

use coop_sim::giant::pose::{self, NEAREST};
use coop_sim::giant::{Act, Does, Ground, Looks, Part, Stage};
use godot::prelude::*;

use super::giant::Pick;
use super::{Game, Session};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;

/// How long a climb to the brow takes, and to the head's side.
const CLIMB: f32 = 4.0;

#[derive(Default)]
pub(in crate::nodes) struct GiantBot {
    pub on: bool,
    skill: f32,
    go: Option<f32>,
    call: bool,
    wait: usize,
    again: bool,
    leave: Option<f32>,
    off: Option<f32>,
    idle: bool,
    lie: bool,
    quit: bool,
    fights: u32,
    when: Option<String>,
    shots: Option<String>,
    shot: std::collections::BTreeSet<String>,
    shot_t: f32,
    /// The next picture, and in how many frames.
    due: Option<(String, u32)>,
    t: f32,
    think_t: f32,
    climb_t: f32,
    strike_t: f32,
    /// The last move of each hand and the head we have made up our mind about, and whether we saw it.
    minds: [(u16, bool); 3],
    done: u32,
    dice: u32,
}

impl GiantBot {
    pub fn from_args(args: &[String]) -> Self {
        let val = |key: &str| {
            args.iter().find_map(|a| {
                let rest = a.strip_prefix(key)?;
                (rest.is_empty() || rest.starts_with('='))
                    .then(|| rest.trim_start_matches('=').to_owned())
            })
        };
        let num = |key: &str| val(key).and_then(|v| v.parse::<f32>().ok());
        let on = val("--giant-bot").is_some();
        Self {
            on,
            skill: num("--giant-bot").unwrap_or(0.75).clamp(0.0, 1.0),
            go: val("--giant-go").map(|v| v.parse().unwrap_or(2.0)),
            call: val("--giant-call").is_some(),
            wait: num("--giant-wait").map_or(0, |n| n as usize),
            again: val("--giant-again").is_some(),
            leave: num("--giant-leave"),
            off: num("--giant-off"),
            idle: val("--giant-idle").is_some(),
            lie: val("--giant-lie").is_some(),
            quit: val("--giant-quit").is_some(),
            fights: num("--giant-fights").map_or(0, |n| n as u32),
            when: val("--giant-go-when"),
            shots: val("--giant-shots"),
            dice: std::process::id() | 1,
            ..Self::default()
        }
    }

    fn chance(&mut self) -> f32 {
        self.dice = crate::logic::enemy_ai::defs::mix(self.dice.wrapping_add(0x9e37_79b9));
        (self.dice % 4096) as f32 / 4096.0
    }
}

/// Something to do.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Job {
    /// Be at x, and strike there (up: over oneself).
    Strike {
        x: f32,
        reach: f32,
        up: bool,
    },
    /// Fetch a lantern.
    Fetch {
        x: f32,
        id: u8,
    },
    Bring,
    Turn(usize),
    /// Up on its head, to strike what is there.
    Climb {
        to: V2,
        x: f32,
    },
    Wait,
}

impl Game {
    /// What the bot does that needs no keys: going down, calling, ringing, pictures, leaving.
    pub(super) fn giant_bot(&mut self, s: &mut Session, dt: f32) {
        s.giant.bot.t += dt;
        let (t, done) = (s.giant.bot.t, s.giant.bot.done);
        if !s.giant.here() {
            let due = s
                .giant
                .bot
                .when
                .as_ref()
                .is_some_and(|f| std::path::Path::new(f).exists());
            if due {
                (s.giant.bot.when, s.giant.bot.go) = (None, Some(0.0));
            }
            if s.giant.bot.fights > 0 && s.giant.ends >= s.giant.bot.fights && !s.zone.fade_active()
            {
                self.save_character_now();
                self.base().get_tree().quit();
                return;
            }
            if let Some(at) = s.giant.bot.go
                && t >= at
                && !s.zone.fade_active()
                && !s.zone.awaiting_welcome
                && done == 0
            {
                s.giant.bot.go = None;
                self.giant_menu_pick(s, Pick::Down);
            }
            return;
        }
        if s.zone.awaiting_welcome || !s.giant.seen.heard() {
            return;
        }
        self.giant_shots(s, dt);
        let secs = s.giant.seen.s.secs;
        let stage = s.giant.stage();
        if stage.fights() && s.giant.bot.leave.is_some_and(|at| secs >= at) {
            godot_print!("[giant] bot: this game ends here");
            self.base().get_tree().quit();
            s.giant.bot.leave = None;
            return;
        }
        if stage.fights() && s.giant.bot.off.is_some_and(|at| secs >= at) {
            s.giant.bot.off = None;
            return self.giant_go_up(s);
        }
        if s.giant.bot.fights > 0 && s.giant.ends >= s.giant.bot.fights && stage == Stage::Calm {
            if !s.zone.fade_active() {
                self.giant_go_up(s);
            }
            return;
        }
        if s.giant.ends > 0 && s.giant.bot.quit && stage != Stage::LetsGo {
            s.giant.bot.quit = false;
            self.save_character_now();
            self.base().get_tree().quit();
            return;
        }
        s.giant.bot.think_t -= dt;
        if s.giant.bot.think_t > 0.0 {
            return;
        }
        s.giant.bot.think_t = 1.0;
        let here = s.remotes.len() + 1;
        match stage {
            Stage::Calm
                if s.giant.bot.call
                    && s.giant.idle()
                    && (done == 0 || s.giant.bot.again)
                    && (s.giant.bot.fights == 0 || s.giant.ends < s.giant.bot.fights) =>
            {
                s.giant.bot.done += 1;
                self.giant_menu_pick(s, Pick::Call);
            }
            Stage::Coming if s.giant.bot.wait > 0 && here >= s.giant.bot.wait => {
                self.giant_menu_pick(s, Pick::Ring);
            }
            _ => {}
        }
    }

    /// `--giant-level=N`: the typical character of that level, `--giant-gear=forged|best`: in the best that is forged for it.
    pub(super) fn giant_preset(&mut self) {
        let arg = crate::nodes::arg_value;
        if let Some(n) = arg("--giant-coins").and_then(|v| v.parse().ok()) {
            self.character.coins = n;
        }
        if arg("--giant-beaten").is_some() {
            let key = super::giant::GATE_BOSS.to_owned();
            self.character.bosses_defeated.insert(key);
        }
        let Some(level) = arg("--giant-level").and_then(|v| v.parse().ok()) else {
            return;
        };
        self.pilot_typical(level);
        if let Some(gear) = arg("--giant-gear") {
            let best = gear == "best";
            crate::logic::pilot::preset::forge(&mut self.character, level, 1, best);
        }
        godot_print!("[giant] bot: a character of level {level}");
    }

    fn giant_shots(&mut self, s: &mut Session, dt: f32) {
        let Some(d) = s.giant.bot.shots.clone() else {
            return;
        };
        s.giant.bot.shot_t += dt;
        // (Only what is taken is drawn: with `--fixed-fps`, on a machine without a graphics card.)
        let mut drawing = godot::classes::RenderingServer::singleton();
        if let Some((name, frames)) = &mut s.giant.bot.due {
            *frames -= 1;
            if *frames > 0 {
                return;
            }
            let name = std::mem::take(name);
            s.giant.bot.due = None;
            self.combat_screenshot(&d, &name);
            drawing.set_render_loop_enabled(false);
            return;
        }
        let g = &s.giant.seen.s;
        let stage = Stage::from_num(g.stage);
        let mut name = String::new();
        for (side, h) in g.hands.iter().enumerate() {
            let does = Does::from_num(h.does);
            if !matches!(does, Does::Away) && (h.t > h.len * 0.6 || h.t > 0.5) {
                name = format!("{stage:?}_{does:?}_{side}");
                if !s.giant.bot.shot.contains(&name) {
                    break;
                }
            }
        }
        let head = Looks::from_num(g.head.does);
        if (name.is_empty() || s.giant.bot.shot.contains(&name)) && g.head.t > 0.4 {
            name = format!("{stage:?}_head_{head:?}");
        }
        if !name.is_empty() && s.giant.bot.shot_t > 0.5 && s.giant.bot.shot.insert(name.clone()) {
            s.giant.bot.shot_t = 0.0;
            s.giant.bot.due = Some((name, 5));
            drawing.set_render_loop_enabled(true);
        }
    }

    /// The keys of the bot.
    pub(super) fn giant_bot_input(&mut self, s: &mut Session, dt: f32) -> Option<MoveInput> {
        if !s.giant.bot.on {
            return None;
        }
        let Some(g) = s.giant.ground else {
            return Some(MoveInput::default());
        };
        let stage = s.giant.stage();
        let up = s.player.bind().alive() && s.combat.vitals.is_alive();
        if !up || s.zone.fade_active() || s.giant.bot.idle {
            return Some(MoveInput::default());
        }
        let feet = s.player.bind().feet();
        if !stage.fights() {
            // Out on the landing, waiting.
            let to = g.left + 60.0 + 24.0 * (s.me().0 % 8) as f32;
            return Some(Self::walks(feet, to, 14.0));
        }
        if s.giant.bot.lie {
            return Some(Self::walks(feet, g.mid - 200.0, 10.0));
        }
        let job = self.giant_job(s, &g, feet);
        let mut input = MoveInput::default();
        s.giant.bot.strike_t -= dt;
        match job {
            Job::Strike { x, reach, up } => {
                input = Self::walks(feet, x, reach);
                if (feet.x - x).abs() <= reach + 6.0 {
                    if input.x == 0.0 && (x - feet.x).abs() > 4.0 {
                        // (Towards it: a blow goes where one looks.)
                        input.x = 0.2 * (x - feet.x).signum();
                    }
                    input.up = up;
                    if s.giant.bot.strike_t <= 0.0 {
                        s.giant.bot.strike_t = 0.3;
                        input.attack_pressed = true;
                    }
                    if up && s.player.bind().on_floor() {
                        input.jump_pressed = true;
                    }
                    input.jump_held = true;
                }
            }
            Job::Fetch { x, id } => {
                input = Self::walks(feet, x, 12.0);
                if (feet.x - x).abs() < 20.0 && s.giant.idle() {
                    self.giant_request(s, Act::Take, u32::from(id));
                }
            }
            Job::Bring => input = Self::walks(feet, g.mid, 10.0),
            Job::Turn(side) => {
                let at = g.winches[side].x;
                input = Self::walks(feet, at, 10.0);
                if (feet.x - at).abs() < 14.0 {
                    input = MoveInput::default();
                    self.giant_turns(s, Some(side));
                }
            }
            Job::Climb { to, x } => {
                if (feet - to).length() < 60.0 {
                    s.giant.bot.climb_t = 0.0;
                    input = Self::walks(feet, x, 26.0);
                    if input.x == 0.0 {
                        input.x = 0.2 * (x - feet.x).signum();
                    }
                    if s.giant.bot.strike_t <= 0.0 {
                        s.giant.bot.strike_t = 0.3;
                        input.attack_pressed = true;
                    }
                } else {
                    s.giant.bot.climb_t += dt;
                    if s.giant.bot.climb_t > CLIMB {
                        s.giant.bot.climb_t = 0.0;
                        s.player.bind_mut().teleport(to - V2::new(0.0, 3.0));
                    }
                }
            }
            Job::Wait => {}
        }
        self.giant_dodges(s, &g, feet, &mut input);
        Some(input)
    }

    fn walks(feet: V2, to: f32, near: f32) -> MoveInput {
        let d = to - feet.x;
        MoveInput {
            x: if d.abs() > near { d.signum() } else { 0.0 },
            ..MoveInput::default()
        }
    }

    /// Out from under what it sees coming.
    fn giant_dodges(&mut self, s: &mut Session, g: &Ground, feet: V2, input: &mut MoveInput) {
        let snap = s.giant.seen.s.clone();
        let skill = s.giant.bot.skill;
        let limbs = [&snap.hands[0], &snap.hands[1], &snap.head];
        let mut sees = [false; 3];
        for (i, h) in limbs.into_iter().enumerate() {
            if s.giant.bot.minds[i].0 != h.no {
                // (A sweep is the end of the draw it saw, a slap of the lift.)
                let goes_on = i < 2
                    && matches!(
                        Does::from_num(h.does),
                        Does::Sweep | Does::Slap | Does::Drum
                    );
                let saw = if goes_on {
                    s.giant.bot.minds[i].1
                } else {
                    s.giant.bot.chance() < skill
                };
                s.giant.bot.minds[i] = (h.no, saw);
            }
            sees[i] = s.giant.bot.minds[i].1;
        }
        let low = g.floor - feet.y < 30.0;
        let floor = s.player.bind().on_floor();
        for side in 0..2 {
            let h = &snap.hands[side];
            let does = Does::from_num(h.does);
            // (It takes a moment to see it.)
            if !sees[side] || !low || (does.warns() && h.t < 0.3) {
                continue;
            }
            if does == Does::Sweep {
                let d = pose::hand(side, h).x - feet.x;
                if d.abs() < 110.0 && floor {
                    input.jump_pressed = true;
                }
                input.jump_held = true;
                continue;
            }
            let mut out: Option<f32> = None;
            if does != Does::Draw {
                pose::marks(g, side, h, |a, b| {
                    if feet.x > a - 14.0 && feet.x < b + 14.0 {
                        let way = if feet.x < (a + b) / 2.0 { -1.0 } else { 1.0 };
                        out = out.or(Some(way));
                    }
                });
            }
            if let Some(way) = out {
                self.giant_lets_go(s);
                input.x = way;
                input.attack_pressed = false;
                input.up = false;
                if h.len - h.t < 0.35 {
                    input.dash_pressed = true;
                }
            }
        }
        // Low waves, falling masonry.
        for shot in s.enc.shots.iter() {
            let d = shot.p.pos - feet;
            if shot.p.vel.y.abs() < 1.0 && d.x.abs() < 42.0 && d.y.abs() < 20.0 && low {
                if sees[2] || skill > 0.5 {
                    input.jump_pressed |= floor;
                    input.jump_held = true;
                }
            } else if d.x.abs() < 20.0 && d.y < 0.0 && sees[2] && shot.p.vel.x == 0.0 {
                input.x = if d.x > 0.0 { -1.0 } else { 1.0 };
            }
        }
    }

    fn giant_lets_go(&mut self, s: &mut Session) {
        if s.giant.turning.is_some() {
            self.giant_turns(s, None);
        }
    }

    /// What there is to do for us: by our place among those here.
    fn giant_job(&self, s: &Session, g: &Ground, feet: V2) -> Job {
        let me = s.me();
        let mut ids: Vec<_> = s.remotes.keys().copied().collect();
        ids.push(me);
        ids.sort();
        let (role, n) = (ids.iter().position(|p| *p == me).unwrap_or(0), ids.len());
        let snap = &s.giant.seen.s;
        if s.giant.carried_by(me).is_some() {
            return Job::Bring;
        }
        let stage = s.giant.stage();
        let at = |p: Part| {
            let alive = s.enemies.get(&p.id()).is_some_and(|e| e.bind().alive());
            pose::part(snap, g, p).filter(|_| alive).map(|r| r.center())
        };
        // Somebody friendly closer to a lantern gets it.
        let others: Vec<V2> = s.remotes.values().map(|r| r.bind().feet()).collect();
        let carrying = snap.lanterns.iter().filter(|l| l.by.is_some()).count();
        let need = snap.flame < 60 || n == 1 || role % 3 == 0;
        if need && carrying < 1 + n / 4 {
            let free = snap.lanterns.iter().filter(|l| l.by.is_none());
            let near = |l: &&coop_protocol::GiantLantern| (l.at[0] - feet.x).abs() as i32;
            if let Some(l) = free.min_by_key(near) {
                let mine = near(&l);
                let first = others.iter().all(|o| (l.at[0] - o.x).abs() as i32 >= mine);
                if first || n == 1 {
                    return Job::Fetch {
                        x: l.at[0],
                        id: l.id,
                    };
                }
            }
        }
        // A hand at the lamp.
        let reach = snap
            .hands
            .iter()
            .position(|h| matches!(Does::from_num(h.does), Does::Reach | Does::Cover));
        if let Some(side) = reach
            && stage == Stage::Over
            && role % 2 == 0
        {
            let x = pose::hand(side, &snap.hands[side]).x;
            return Job::Strike {
                x,
                reach: 30.0,
                up: true,
            };
        }
        let snag = |side: usize| {
            at(Part::snag(side)).map(|c| {
                let high = g.floor - c.y;
                if high > 125.0 {
                    // (From the slab beside its head.)
                    Job::Climb {
                        to: c + V2::new(pose::sign(side) * 34.0, 18.0),
                        x: c.x,
                    }
                } else {
                    Job::Strike {
                        x: c.x,
                        reach: 18.0,
                        up: true,
                    }
                }
            })
        };
        let knot = |side: usize| {
            at(Part::knot(side)).map(|c| Job::Strike {
                x: c.x,
                reach: 26.0,
                up: false,
            })
        };
        let side = role % 2;
        match stage {
            Stage::Hands => {
                let first = if role % 4 == 3 {
                    snag(side).or(snag(1 - side))
                } else {
                    None
                };
                first
                    .or(knot(side))
                    .or(knot(1 - side))
                    .or(snag(side))
                    .or(snag(1 - side))
                    .unwrap_or(Job::Wait)
            }
            Stage::Haul => {
                let home = |i: usize| snap.winch[i] >= 100;
                let ravel = s.enemies.iter().find(|(id, e)| {
                    coop_sim::giant::is_ravel(**id)
                        && e.bind().alive()
                        && (e.bind().feet() - feet).length() < if n == 1 { 60.0 } else { 160.0 }
                });
                if let Some((_, e)) = ravel
                    && (n == 1 || role % 3 == 2)
                {
                    return Job::Strike {
                        x: e.bind().feet().x,
                        reach: 20.0,
                        up: false,
                    };
                }
                let high = if role % 3 == 2 || n == 1 && home(0) && home(1) {
                    snag(side).or(snag(1 - side))
                } else {
                    None
                };
                if let Some(j) = high {
                    return j;
                }
                match (home(side), home(1 - side)) {
                    (false, _) => Job::Turn(side),
                    (true, false) => Job::Turn(1 - side),
                    _ => snag(side).or(snag(1 - side)).unwrap_or(Job::Wait),
                }
            }
            _ => {
                let keep = at(Part::Keeping).map(|c| Job::Strike {
                    x: c.x,
                    reach: 40.0,
                    up: false,
                });
                let line = at(Part::Line).map(|c| Job::Climb {
                    to: c + V2::new(-36.0, 17.0),
                    x: c.x,
                });
                let (a, b) = if side == 0 {
                    (keep, line)
                } else {
                    (line, keep)
                };
                let way = Job::Strike {
                    x: g.mid + pose::sign(side) * NEAREST,
                    reach: 60.0,
                    up: false,
                };
                a.or(b).unwrap_or(way)
            }
        }
    }
}
