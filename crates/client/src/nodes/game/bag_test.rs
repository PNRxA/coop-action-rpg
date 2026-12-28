//! Test hooks for somebody who owns very much (smoke stages `bag-*`):
//!
//! - `--many-items=N`: at the start the bag and the stash hold N stacks each, of every kind.
//! - `--bag-measure`: opens, scrolls, sorts, stores, picks up and saves with them, logs how long each
//!   held the game up (`[bag] measured open: 3.1 ms`), and quits.

use std::time::Instant;

use godot::classes::Os;
use godot::prelude::*;

use super::Game;
use super::menus::Tab;
use super::station::{Act, Key, Screen};
use crate::logic::inventory::{Inventory, SortBy};
use crate::logic::items::Item;
use crate::logic::loot::{Drop, Rng};

#[derive(Default)]
pub(super) struct BagTest {
    read: bool,
    many: usize,
    measure: bool,
    step: u32,
}

/// `n` stacks of all sorts of things.
pub(super) fn fill(inv: &mut Inventory, n: usize, rng: &mut Rng) {
    let defs: Vec<u16> = (1..5000).filter(|d| Item::new(*d, 1).is_valid()).collect();
    while inv.used() < n {
        let def = defs[rng.below(defs.len() as u32) as usize];
        let rarity = crate::logic::dev::content::rarity(
            ["common", "uncommon", "rare", "epic", "legendary"][rng.below(5) as usize],
        );
        let mut it = crate::logic::dev::content::make(def, rarity, 1 + rng.below(50) as u16, rng);
        it.count = it.def().map_or(1, |d| d.max_stack.max(1));
        let _ = inv.add(it);
    }
}

fn say(what: &str, t: Instant) {
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    godot_print!("[bag] measured {what}: {ms:.1} ms");
}

impl Game {
    pub(super) fn bag_test_tick(&mut self) {
        let t = &mut self.rpg.econ.bag_test;
        if !t.read {
            t.read = true;
            for a in Os::singleton().get_cmdline_user_args().as_slice() {
                let a = a.to_string();
                if let Some(v) = a.strip_prefix("--many-items=") {
                    t.many = v.parse().unwrap_or(0);
                }
                t.measure |= a == "--bag-measure";
            }
        }
        if t.many == 0 && !t.measure || self.session.as_ref().is_none_or(|s| s.time < 0.5) {
            return;
        }
        let t = &mut self.rpg.econ.bag_test;
        let many = std::mem::take(&mut t.many);
        if many > 0 {
            let mut rng = Rng::new(7);
            fill(&mut self.character.bag, many, &mut rng);
            let _ = self.with_account(|_, a| fill(&mut a.stash, many, &mut rng));
            self.save_both();
            godot_print!("[bag] {many} stacks in the bag and in the stash");
            return;
        }
        t.step += 1;
        self.bag_measure(self.rpg.econ.bag_test.step);
    }

    /// One thing after another, a few ticks apart so that each page is laid out.
    fn bag_measure(&mut self, step: u32) {
        let t = Instant::now();
        match step {
            20 => {
                self.open_menu(Tab::Inventory);
                say("open the bag", t);
            }
            // The wheel, and the bar dragged to the end and back.
            30..=90 => {
                let bar = step >= 80;
                self.long_scroll_by(if bar {
                    9000 * (step as i32 % 3 - 1)
                } else {
                    35
                });
                let t = Instant::now();
                self.menu_hotkeys();
                say(
                    if bar {
                        "jump in the bag"
                    } else {
                        "scroll the bag"
                    },
                    t,
                );
            }
            100 => {
                self.act_sort(SortBy::Name);
                say("sort the bag", t);
            }
            110 => {
                self.menu_select(super::menus::Sel::Bag(9));
                say("choose in the bag", t);
            }
            120 => {
                self.close_menu();
                self.open_station_here(Screen::Stash);
                say("open the stash (bag)", t);
            }
            130 => {
                self.station_set_tab(1);
                say("open the stash", t);
            }
            140..=160 => {
                self.long_scroll_by(60);
                let t = Instant::now();
                self.menu_hotkeys();
                say("scroll the stash", t);
            }
            170 => {
                let key = |k: &Key| matches!(k, Key::StashSlot(_));
                let key = self.station_keys().into_iter().filter(key).nth(40);
                let t = Instant::now();
                let ok = key.is_some_and(|k| self.station_run(k, Act::Withdraw));
                say("withdraw", t);
                if !ok {
                    godot_error!("[bag] nothing to withdraw");
                }
            }
            180 => {
                self.close_station();
                say("close the stash", t);
            }
            190 => {
                let Some(mut s) = self.session.take() else {
                    return;
                };
                let t = Instant::now();
                for def in [101, 901, 963] {
                    self.collect(&mut s, &Drop::Item(Item::new(def, 1)));
                }
                say("pick up three things", t);
                self.session = Some(s);
                let t = Instant::now();
                self.save_character_soon();
                say("save after a pickup", t);
                let t = Instant::now();
                self.save_both_soon();
                say("save bag and stash", t);
                let t = Instant::now();
                self.save_both();
                say("save bag and stash and wait for the disk", t);
                let t = Instant::now();
                let _ = self.with_account(|_, _| ());
                say("look for milestones", t);
            }
            200 => {
                let (bag, stash) = (self.character.bag.used(), self.acct().stash.used());
                godot_print!("[bag] measured all: {bag} and {stash} stacks");
                if let Some(mut tree) = self.base().get_tree_or_null() {
                    tree.quit();
                }
            }
            _ => {}
        }
    }

    /// Moves the open page's list as the wheel does.
    fn long_scroll_by(&mut self, by: i32) {
        if let Some((l, _)) = self.rpg.menu.as_mut().and_then(|m| m.long.as_mut()) {
            l.scroll_by(by);
        }
        if let Some(l) = self.station_long() {
            l.scroll_by(by);
        }
    }
}
