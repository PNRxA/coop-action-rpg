//! Soak test driver (`--monkey=SECS [--monkey-seed=N]`): random input through the real input
//! map (`nodes/monkey.rs`), a referee fed once a second (`logic/monkey.rs`: stuck players,
//! NaN / negative / over-maximum numbers), then save and quit. Logs `[monkey] BAD ...` for
//! every problem and `[monkey] done ...` at the end; the smoke stage `monkey` reloads the save
//! afterwards.

use godot::prelude::*;

use super::Game;
use crate::logic::monkey::{Sample, Watch};
use crate::nodes::monkey::MonkeyInput;

pub(super) struct MonkeyRun {
    node: Gd<MonkeyInput>,
    watch: Watch,
    t: f32,
    next_sample: f32,
    bad: u32,
    done: bool,
}

impl Game {
    pub(super) fn monkey_install(&mut self) {
        let Some(secs) = self.opts.monkey else {
            return;
        };
        let mut node = MonkeyInput::create(self.opts.monkey_seed);
        node.set_name("MonkeyInput");
        node.set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
        self.base_mut().add_child(&node);
        godot_print!(
            "[monkey] {secs:.0} s of random input, seed {}",
            self.opts.monkey_seed
        );
        self.monkey = Some(MonkeyRun {
            node,
            watch: Watch::default(),
            t: 0.0,
            next_sample: 1.0,
            bad: 0,
            done: false,
        });
    }

    pub(super) fn monkey_tick(&mut self, dt: f32) {
        let Some(secs) = self.opts.monkey else {
            return;
        };
        let held = self.monkey_held();
        let sample = self.session.as_ref().map(|s| {
            let p = s.player.bind();
            Sample {
                t: 0.0,
                pos: p.feet(),
                held,
                hp: p.hp,
                max_hp: p.max_hp,
                kindle: s.kit.kindle.cur,
                kindle_max: s.kit.kindle.max,
            }
        });
        let in_session = self.session.is_some();
        let Some(m) = &mut self.monkey else {
            return;
        };
        if m.done {
            return;
        }
        m.node.bind_mut().in_session = in_session;
        m.t += dt;
        if m.t >= m.next_sample {
            m.next_sample += 1.0;
            if let Some(mut s) = sample {
                s.t = m.t;
                for b in m.watch.sample(s) {
                    m.bad += 1;
                    godot_error!("[monkey] BAD {b}");
                }
            }
        }
        if m.t >= secs {
            m.done = true;
            m.node.bind_mut().release_all();
            let presses = m.node.bind().presses;
            let (bad, worst) = (m.bad, m.watch.worst_still);
            self.save_character();
            godot_print!(
                "[monkey] done: {:.0} s, {presses} presses, {bad} problem(s), longest free stand-still {worst:.0} s, in session: {in_session}",
                secs
            );
            self.base().get_tree().quit();
        }
    }

    /// Something legitimately keeps the player from moving right now.
    fn monkey_held(&self) -> bool {
        let Some(s) = &self.session else {
            return true;
        };
        let p = s.player.bind();
        self.menu_is_open()
            || s.quests.dialogue_open()
            || s.zone.overlay_open()
            || s.zone.fade_active()
            || s.social.captures_input()
            || self.prof_busy(s)
            || !p.alive()
            || !s.combat.vitals.is_alive()
            || p.frozen
    }

    /// `Quit game` during a soak run: back to the title instead (the run goes on).
    pub(super) fn monkey_quit_instead(&mut self) -> bool {
        if self.opts.monkey.is_none() {
            return false;
        }
        godot_print!("[monkey] 'Quit game' pressed: back to the title instead");
        self.close_pause();
        if self.session.is_some() {
            self.rpg.quit_requested = true;
        }
        true
    }
}
