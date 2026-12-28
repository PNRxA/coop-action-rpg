//! Test hooks for a client killed at the stash or the glint shelf (smoke stages `stash-kill`,
//! `glint-kill`, `mini-kill`). They press the
//! station's own buttons:
//!
//! - `--stash-do=TAB:ROW:BUTTON`: at the open stash, on that tab, the first row whose name holds
//!   ROW, the first button whose name begins with BUTTON (`0:Crawler Shell:Deposit all`). TAB
//!   `shelf`: the glint shelf. `--stash-do=owed`: no press, but the first challenge that is paid;
//!   `--stash-do=mini`: the first win over a mini-boss.
//! - `--stash-stop=before|account|character|both`: that press goes no further than before the two
//!   saves, after the account's, after the character's, after both; it waits there to be killed.
//! - `--stash-churn=SEED`: buttons at random, one after another, until killed.
//! - `--stash-go=FILE`: nothing of this before FILE exists.

use std::path::PathBuf;

use godot::classes::Os;
use godot::prelude::*;

use super::Game;
use super::station::Screen;
use crate::logic::loot::Rng;

#[derive(Default)]
pub(super) struct StashTest {
    read: bool,
    /// Where, row, button.
    press: Option<(Screen, usize, String, String)>,
    churn: Option<Rng>,
    stop: String,
    go: Option<PathBuf>,
    /// The press that `stop` is for is being made.
    armed: bool,
    mini: bool,
}

impl StashTest {
    fn read_args(&mut self) {
        self.read = true;
        for a in Os::singleton().get_cmdline_user_args().as_slice() {
            let a = a.to_string();
            if let Some(v) = a.strip_prefix("--stash-do=") {
                if let [tab, row, button] = v.splitn(3, ':').collect::<Vec<_>>()[..] {
                    let (screen, tab) = match tab {
                        "shelf" => (Screen::Challenges, 1),
                        n => (Screen::Stash, n.parse().unwrap_or(0)),
                    };
                    self.press = Some((screen, tab, row.into(), button.into()));
                }
                self.armed = v == "owed";
                self.mini = v == "mini";
            } else if let Some(v) = a.strip_prefix("--stash-stop=") {
                v.clone_into(&mut self.stop);
            } else if let Some(v) = a.strip_prefix("--stash-churn=") {
                self.churn = Some(Rng::new(v.parse().unwrap_or(1)));
            } else if let Some(v) = a.strip_prefix("--stash-go=") {
                self.go = Some(v.into());
            }
        }
    }

    /// The game is to be killed between two saves.
    pub(super) fn waits(&self) -> bool {
        self.armed && !self.stop.is_empty()
    }

    /// The order of the saves is the other way round for once.
    pub(super) fn account_first(&self) -> bool {
        self.armed && self.stop == "account"
    }
}

impl Game {
    /// `--stash-stop`: the end is awaited here.
    pub(super) fn stash_test_dies(&self, at: &str) {
        let t = &self.rpg.econ.stash_test;
        if t.armed && t.stop == at {
            godot_print!("[stash] test: waits to be killed ({at})");
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }

    /// `--stash-do=mini`: the saves of a mini-boss's first win are the ones `--stash-stop` is for.
    pub(super) fn stash_test_mini(&mut self, now: bool) {
        let t = &mut self.rpg.econ.stash_test;
        t.armed = now && t.mini || t.armed && !t.mini;
    }

    pub(super) fn stash_test_tick(&mut self) {
        let t = &mut self.rpg.econ.stash_test;
        if !t.read {
            t.read_args();
        }
        if t.press.is_none() && t.churn.is_none() {
            return;
        }
        if self.session.as_ref().is_none_or(|s| s.time < 0.5) {
            return;
        }
        let screen = t.press.as_ref().map_or(Screen::Stash, |p| p.0);
        if self.station_screen() != Some(screen) {
            self.open_station_here(screen);
            godot_print!("[stash] test: ready");
            return;
        }
        let t = &mut self.rpg.econ.stash_test;
        if t.go.as_ref().is_some_and(|f| !f.exists()) {
            return;
        }
        t.go = None;
        if let Some((_, tab, row, button)) = t.press.take() {
            t.armed = true;
            let ok = self.station_press(tab, |r| r.contains(&row), |b| b.starts_with(&button));
            self.rpg.econ.stash_test.armed = false;
            godot_print!("[stash] test: pressed ({ok})");
        } else if let Some(mut rng) = t.churn.take() {
            for _ in 0..8 {
                let (tab, row, button) = (rng.below(2), rng.below(30), rng.below(3));
                // (Coins and what is stored already are the first rows: often enough.)
                let row = if rng.chance(30) { row % 2 } else { row };
                let (mut rows, mut buttons) = (row, button);
                let nth = |n: &mut u32| {
                    let hit = *n == 0;
                    *n = n.wrapping_sub(1);
                    hit
                };
                if self.station_press(tab as usize, |_| nth(&mut rows), |_| nth(&mut buttons)) {
                    break;
                }
            }
            self.rpg.econ.stash_test.churn = Some(rng);
        }
    }
}
