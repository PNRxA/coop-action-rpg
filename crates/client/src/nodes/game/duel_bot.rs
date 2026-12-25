//! Test hook `--duel-test=WORD,WORD...`: two bots fight real duels (`logic/duel/bot.rs` moves them,
//! by the presses a player makes).
//!
//! - `ask` asks whoever stands near (`with:NAME`: only them), `accept` says yes, `no` says no, `mute` doesn't answer; `wait`
//!   asks only once the file of `--go=` is there.
//! - `hits` / `light`, `one` / `three`, `even` / `gear`: the rules asked for.
//! - `deflect`, `dodge`: slashes at, or dashes from, whatever comes near; `meek`: strikes nobody.
//! - `leave:SECS`, `giveup:SECS`: that long into the first round it walks out of the zone, or gives up.
//! - `times:N`: asks again until there were N duels.
//!
//! `--duel-shots=DIR`: screenshots of the card, the countdown, the fight and its end.

use godot::prelude::*;

use super::travel::Arrival;
use super::{Game, Session};
use crate::logic::duel::bot::{Bot, Habit, View};
use crate::logic::duel::{Phase, default_rules};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::nodes::arg_value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Ask,
    Accept,
    No,
    Mute,
    Watch,
}

pub(super) struct DuelTest {
    part: Option<Part>,
    bot: Option<Bot>,
    habit: Habit,
    meek: bool,
    wait: bool,
    with: Option<String>,
    leave: Option<f32>,
    give_up: Option<f32>,
    times: u32,
    asked: u32,
    /// Seconds before it asks (again), before it answers, and of fighting so far.
    pause: f32,
    answer: f32,
    fought: f32,
    cast: f32,
    shots: Option<String>,
    shot_t: f32,
    shot_n: u32,
    shot_of: &'static str,
    /// Why it can't ask, once logged.
    why: &'static str,
}

impl DuelTest {
    pub(super) fn from_args() -> Self {
        let words = arg_value("--duel-test");
        let list: Vec<String> = words
            .iter()
            .flat_map(|w| w.split(','))
            .map(str::to_owned)
            .collect();
        let has = |w: &str| list.iter().any(|x| x == w);
        let num = |w: &str| -> Option<f32> {
            list.iter()
                .find_map(|x| x.strip_prefix(w)?.strip_prefix(':')?.parse().ok())
        };
        let shots = arg_value("--duel-shots");
        let part = if has("ask") {
            Some(Part::Ask)
        } else if has("accept") {
            Some(Part::Accept)
        } else if has("no") {
            Some(Part::No)
        } else if has("mute") {
            Some(Part::Mute)
        } else {
            shots.as_ref().map(|_| Part::Watch)
        };
        Self {
            part,
            bot: None,
            habit: Habit {
                deflect: has("deflect"),
                dodge: has("dodge"),
            },
            meek: has("meek"),
            wait: has("wait"),
            with: list
                .iter()
                .find_map(|x| x.strip_prefix("with:").map(str::to_owned)),
            leave: num("leave"),
            give_up: num("giveup"),
            times: num("times").map_or(1, |n| n as u32),
            asked: 0,
            pause: 3.0,
            answer: 0.0,
            fought: 0.0,
            cast: 1.0,
            shots,
            shot_t: 0.0,
            shot_n: 0,
            shot_of: "",
            why: "",
        }
    }

    pub(super) fn on(&self) -> bool {
        self.part.is_some_and(|p| p != Part::Watch)
    }
}

/// The rules `--duel-test` names.
fn rules() -> coop_protocol::DuelRules {
    let words = arg_value("--duel-test").unwrap_or_default();
    let has = |w: &str| words.split(',').any(|x| x == w);
    let r = default_rules();
    coop_protocol::DuelRules {
        hits: has("hits"),
        best_of: if has("one") { 1 } else { r.best_of },
        even: !has("gear"),
    }
}

impl Game {
    /// The bot's hands while it is in a duel.
    pub(super) fn duel_bot_input(
        &mut self,
        s: &mut Session,
        input: MoveInput,
        dt: f32,
    ) -> MoveInput {
        if !s.coop.duel.test.on() || !s.coop.duel.on() {
            return input;
        }
        let me = s.player.bind().feet();
        let place = s.coop.duel.place;
        let Some(d) = s.coop.duel.live() else {
            return input;
        };
        let (phase, ring, them) = (d.phase, d.ring, d.them);
        match phase {
            Phase::Places { .. } => return Bot::walk(me, place),
            Phase::Fight => {}
            _ => return MoveInput::default(),
        }
        let Some(foe) = s.remotes.get(&them).map(|r| r.bind().feet()) else {
            return MoveInput::default();
        };
        let class = self.weapon_class();
        let chest = me - V2::new(0.0, 13.0);
        let shot = s
            .ranged
            .flying()
            .chain(s.magic.shapes())
            .filter(|(_, mine)| !mine)
            .map(|(r, _)| r.center())
            .chain(s.remotes.get(&them).and_then(|r| {
                let r = r.bind();
                let w = r.last_state()?.wisp?;
                Some(r.feet() + V2::new(f32::from(w[0]), f32::from(w[1])))
            }))
            .min_by(|a, b| (*a - chest).length().total_cmp(&(*b - chest).length()));
        let (ready, on_floor, reach, charge) = {
            let p = s.player.bind();
            let c = p.controller();
            (
                c.attack_ready(),
                p.on_floor(),
                30.0 * c.params.attack_reach + 6.0,
                if c.charged() { 1.0 } else { 0.0 },
            )
        };
        let mut v = View {
            class,
            ring,
            me,
            on_floor,
            them: foe,
            reach,
            ready,
            draw: Some(charge),
            lit: 0,
            bright: false,
            wisp: None,
            shot,
        };
        if let Some(w) = s.ranged.state() {
            (v.ready, v.draw) = (w.ready, w.draw);
        } else if let Some(w) = s.magic.state() {
            (v.ready, v.lit, v.wisp) = (w.ready, usize::from(w.lights), w.wisp);
            v.draw = w.charge.filter(|c| *c > 0.1);
            v.bright = !w.dark && w.glow >= w.bright_from;
        }
        let seed = s.my_id.map_or(1, |i| i.0) * 7919 + 13;
        let t = &mut s.coop.duel.test;
        t.fought += dt;
        t.cast -= dt;
        let habit = t.habit;
        let mut input = t
            .bot
            .get_or_insert_with(|| Bot::new(seed, habit))
            .step(&v, dt);
        if t.meek {
            (input.attack_pressed, input.attack_held) = (false, false);
            return input;
        }
        if t.cast <= 0.0 && (foe - me).length() < 90.0 {
            t.cast = 2.5;
            for slot in 0..4 {
                if self.kit_cast_slot(s, slot) {
                    break;
                }
            }
        }
        input
    }

    pub(super) fn duel_test_tick(&mut self, s: &mut Session, dt: f32) {
        self.duel_test_shots(s, dt);
        let Some(part) = s.coop.duel.test.part else {
            return;
        };
        if s.coop.duel.on() {
            let t = &s.coop.duel.test;
            let (fought, leave, give_up) = (t.fought, t.leave, t.give_up);
            if leave.is_some_and(|at| fought >= at) && !s.zone.fade_active() {
                s.coop.duel.test.leave = None;
                godot_print!("[duel] test: walking out");
                self.start_travel(s, "mossgate_walk", Arrival::Spawn);
            } else if give_up.is_some_and(|at| fought >= at) {
                s.coop.duel.test.give_up = None;
                self.duel_give_up(s, "test");
            }
            return;
        }
        match part {
            Part::Ask => {
                let ready = !s.coop.duel.test.wait
                    || arg_value("--go").is_some_and(|f| std::path::Path::new(&f).exists());
                if !ready
                    || s.coop.duel.asking.now.is_some()
                    || s.coop.duel.test.asked >= s.coop.duel.test.times
                    || s.remotes.is_empty()
                {
                    return;
                }
                if let Some(why) = self.duel_not_now(s) {
                    if s.coop.duel.test.why != why {
                        s.coop.duel.test.why = why;
                        godot_print!("[duel] test: not here: {why}");
                    }
                    return;
                }
                let feet = s.player.bind().feet();
                let with = s.coop.duel.test.with.as_deref();
                let near = s
                    .remotes
                    .iter()
                    .filter(|(_, r)| with.is_none_or(|w| r.bind().player_name == w))
                    .filter(|(_, r)| r.bind().has_state() && r.bind().is_visible_now())
                    .map(|(id, r)| (*id, (r.bind().feet() - feet).length()))
                    .filter(|(_, d)| *d <= crate::logic::trade::RANGE)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let Some((who, _)) = near else { return };
                s.coop.duel.test.pause -= dt;
                if s.coop.duel.test.pause > 0.0 {
                    return;
                }
                let t = &mut s.coop.duel.test;
                (t.pause, t.asked) = (3.0, t.asked + 1);
                s.coop.duel.rules = rules();
                self.duel_ask(s, who);
            }
            Part::Accept | Part::No if s.coop.duel.asking.invited().is_some() => {
                let t = &mut s.coop.duel.test;
                t.answer += dt;
                if t.answer > 1.5 {
                    t.answer = 0.0;
                    self.duel_answer(s, part == Part::Accept);
                }
            }
            _ => {}
        }
    }

    fn duel_test_shots(&mut self, s: &mut Session, dt: f32) {
        let Some(dir) = s.coop.duel.test.shots.clone() else {
            return;
        };
        let what = if s.coop.duel.card.is_some() {
            "card"
        } else if s.coop.duel.menu.is_some() {
            "menu"
        } else {
            let phase = Self::duel_in_view(s).and_then(|w| s.coop.duel.board.of(w));
            match phase.map(|d| d.phase) {
                None => "",
                Some(crate::logic::duel::COUNTING) => "count",
                Some(crate::logic::duel::FIGHTING) => "fight",
                Some(crate::logic::duel::RESTING) => "rest",
                Some(crate::logic::duel::DONE) => "over",
                Some(_) => "places",
            }
        };
        let t = &mut s.coop.duel.test;
        t.shot_t -= dt;
        if what != t.shot_of {
            t.shot_of = what;
            t.shot_t = 0.6;
            return;
        }
        if what.is_empty() || t.shot_t > 0.0 || t.shot_n >= 60 {
            return;
        }
        t.shot_t = 0.9;
        t.shot_n += 1;
        let n = t.shot_n;
        self.combat_screenshot(&dir, &format!("{n:02}_{what}"));
    }
}
