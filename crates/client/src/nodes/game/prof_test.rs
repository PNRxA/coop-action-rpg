//! Professions test hooks for the smoke script and screenshots.
//!
//! `--prof-test` (solo, in a zone with nodes and stations, e.g. the hub): walks to every node
//! of the zone in turn (teleports next to it), plays its check with the bot policy, then cooks,
//! brews and smelts at the stations (station screens, batch and focus crafting), eats a meal,
//! applies a coating, reads a recipe note, and logs `[prof] self-test ok`.
//!
//! `--prof-test=coop`: harvests the zone's first node, then waits by the camp-fire; with
//! `--prof-feast` it also cooks a feast there once an ally has arrived.
//!
//! `--prof-shots=<dir>` (windowed) saves screenshots of a strike, a reel, a station screen
//! and the focus hit while the test runs.
//!
//! `--prof-test=gather`: works every node of the zone in turn, over and over (no stations):
//! a gatherer for world-event tests (Glowfall replenishes the nodes).
//!
//! `--prof-test=interrupt`: starts fishing at the zone's pool, is hit a moment later (the check
//! is interrupted) and quits right after: the exit must leave no orphan node or leaked object
//! (smoke stage `prof`).
//!
//! `--prof-bot` alone just lets the bot policy play any check that's started.

use godot::classes::DisplayServer;
use godot::prelude::*;

use super::station::{Act, Key, Screen};
use super::{Game, Session};
use crate::logic::crafting::recipes;
use crate::logic::items::Item;
use crate::logic::math::V2;

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Wait(f32),
    /// Go to node `i` and start it.
    Node(usize),
    /// Waiting for the check at node `i` to finish.
    Working(usize, f32),
    /// Waiting for the harvest's drops, then node `i`.
    Collect(usize, f32),
    /// Station stage `k`, seconds in it.
    Stations(u8, f32),
    Focus(f32),
    Consume,
    Feast,
    CoopFire(f32),
    /// Fishing at node `i`, seconds in: a hit, then quitting.
    Interrupt(usize, f32),
    /// After the interrupted check: orphan nodes before it, seconds since the hit.
    AfterHit(f64, f32),
    Done,
}

pub(super) struct ProfTest {
    step: Step,
    coop: bool,
    gather: bool,
    interrupt: bool,
    feast: bool,
    harvests: u32,
    shots: Option<String>,
    shot_n: u32,
}

impl ProfTest {
    pub fn new(mode: &str, feast: bool, shots: Option<String>) -> Self {
        Self {
            step: Step::Wait(2.0),
            coop: mode == "coop",
            gather: mode == "gather",
            interrupt: mode == "interrupt",
            feast,
            harvests: 0,
            shots,
            shot_n: 0,
        }
    }
}

impl Game {
    pub(super) fn prof_test_active(&self, s: &Session) -> bool {
        s.prof.test.is_some()
    }

    /// The test runs (session stored in `self`: station callbacks).
    pub(super) fn prof_test_running(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.prof.test.is_some())
    }

    pub(super) fn prof_test_start(&mut self, s: &mut Session) {
        let c = &self.character;
        let levels: Vec<String> = crate::logic::prof::data::ids::GATHERING
            .iter()
            .chain(&["hearthcraft", "stillwork"])
            .map(|id| format!("{id} {}", c.skill_level(id)))
            .collect();
        godot_print!(
            "[prof] professions: {} total {} relic_slots={}",
            levels.join(" "),
            c.total_level(),
            c.relic_slots()
        );
        if let Some(mode) = self.opts.prof_test.clone() {
            godot_print!("[prof] self-test start ({mode})");
            s.prof.test = Some(ProfTest::new(
                &mode,
                self.opts.prof_feast,
                self.opts.prof_shots.clone(),
            ));
        }
    }

    fn prof_shot(&self, s: &mut Session, name: &str) {
        let Some(t) = &mut s.prof.test else {
            return;
        };
        let Some(dir) = t.shots.clone() else {
            return;
        };
        if DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|tex| tex.get_image())
        else {
            return;
        };
        t.shot_n += 1;
        std::fs::create_dir_all(&dir).ok();
        let path = std::path::Path::new(&dir).join(format!("prof_{:02}_{name}.png", t.shot_n));
        img.save_png(path.to_string_lossy().as_ref());
        godot_print!("[prof] shot {}", path.display());
    }

    /// Puts recipe inputs in the bag if missing (test only; logged).
    fn prof_test_stock(&mut self, recipe: &str) {
        let Some(r) = crate::logic::crafting::recipe(recipe) else {
            return;
        };
        for (d, n) in &r.inputs {
            let have = self.character.bag.count_of(*d);
            if have < u32::from(*n) {
                let need = u32::from(*n) - have;
                godot_print!("[prof] test: stocking {d} x{need} for {recipe}");
                let _ = self.character.add_item(Item::new(*d, need as u16));
            }
        }
        self.character.coins = self.character.coins.max(500);
    }

    pub(super) fn prof_test_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut t) = s.prof.test.take() else {
            return;
        };
        let nodes = s.prof.node_list();
        let next = match t.step.clone() {
            Step::Wait(left) => {
                if left - dt > 0.0 {
                    Step::Wait(left - dt)
                } else if t.interrupt {
                    match nodes.iter().position(|(_, k, _)| k.ends_with("pool")) {
                        Some(i) => {
                            let (_, _, pos) = nodes[i].clone();
                            s.player.bind_mut().teleport(pos + V2::new(-28.0, 0.0));
                            s.prof.test = Some(t);
                            let started = self.prof_start(s, i);
                            t = s.prof.test.take().expect("test");
                            godot_print!("[prof] test: fishing at node {i} started={started}");
                            Step::Interrupt(i, 0.0)
                        }
                        None => {
                            godot_print!("[prof] test: no pool in {}", s.zone.zone_id);
                            Step::Done
                        }
                    }
                } else if nodes.is_empty() {
                    godot_print!("[prof] test: no nodes in {}", s.zone.zone_id);
                    Step::Stations(0, 0.0)
                } else {
                    Step::Node(0)
                }
            }
            Step::Node(i) => {
                if i >= nodes.len() || (t.coop && i >= 1) {
                    if t.gather {
                        Step::Wait(1.0)
                    } else if t.coop {
                        Step::CoopFire(0.0)
                    } else {
                        Step::Stations(0, 0.0)
                    }
                } else {
                    let (id, kind, pos) = nodes[i].clone();
                    let reach = if kind.ends_with("pool") { 28.0 } else { 14.0 };
                    let side = if i % 2 == 0 { -reach } else { reach };
                    s.player.bind_mut().teleport(pos + V2::new(side, 0.0));
                    let level = self.character.skill_level(
                        crate::logic::prof::prof()
                            .node(&kind)
                            .map_or("", |d| d.skill.as_str()),
                    );
                    godot_print!("[prof] test: node {i} {id} ({kind}) at skill {level}");
                    s.prof.test = Some(t);
                    let started = self.prof_start(s, i);
                    t = s.prof.test.take().expect("test");
                    if started {
                        Step::Working(i, 0.0)
                    } else {
                        Step::Node(i + 1)
                    }
                }
            }
            Step::Collect(i, left) => {
                if left - dt > 0.0 {
                    Step::Collect(i, left - dt)
                } else {
                    Step::Node(i)
                }
            }
            Step::Working(i, el) => {
                if el < 0.6 && el + dt >= 0.6 {
                    s.prof.test = Some(t);
                    self.prof_shot(s, "check");
                    t = s.prof.test.take().expect("test");
                }
                if s.prof.busy() && el < 30.0 {
                    Step::Working(i, el + dt)
                } else {
                    t.harvests += 1;
                    if el >= 30.0 {
                        godot_print!("[prof] test: node {i} took too long");
                    }
                    // Let the drops fly into the bag before moving on.
                    Step::Collect(i + 1, 1.4)
                }
            }
            // Station steps run from `prof_test_frame` (the session must sit in `self`).
            st @ (Step::Stations(..) | Step::Focus(_) | Step::Consume | Step::Feast) => st,
            Step::Interrupt(i, el) => {
                let el = el + dt;
                if el >= 0.8 {
                    // A hit lands mid-check (as an enemy's would: HP drops).
                    let orphans = orphan_nodes();
                    let mut p = s.player.bind_mut();
                    p.hp = (p.hp - 1).max(1);
                    drop(p);
                    godot_print!("[prof] test: hit while fishing (busy={})", s.prof.busy());
                    Step::AfterHit(orphans, 0.0)
                } else {
                    Step::Interrupt(i, el)
                }
            }
            Step::AfterHit(before, el) => {
                let el = el + dt;
                if el >= 0.5 {
                    // Freed nodes are gone by now: the interrupted check left nothing behind.
                    let after = orphan_nodes();
                    godot_print!(
                        "[prof] test: interrupted check busy={} orphans before={before:.0} after={after:.0}",
                        s.prof.busy()
                    );
                    godot_print!("[prof] test: quitting right after the interrupted check");
                    self.base().get_tree().quit();
                    Step::Done
                } else {
                    Step::AfterHit(before, el)
                }
            }
            Step::CoopFire(el) => {
                let fire = s
                    .prof
                    .station_list()
                    .into_iter()
                    .find(|(id, _)| id == "campfire")
                    .map(|(_, p)| p);
                match fire {
                    None => {
                        godot_print!("[prof] test: no camp-fire here");
                        Step::Done
                    }
                    Some(p) => {
                        let off = if t.feast { -10.0 } else { 12.0 };
                        s.player.bind_mut().teleport(p + V2::new(off, 0.0));
                        let ally_near = s
                            .remotes
                            .values()
                            .any(|r| (r.bind().feet() - p).length() < 60.0);
                        if t.feast && (ally_near || el > 25.0) && el > 3.0 {
                            Step::Feast
                        } else if !t.feast && el > 40.0 {
                            Step::Done
                        } else {
                            Step::CoopFire(el + dt)
                        }
                    }
                }
            }
            Step::Done => {
                godot_print!(
                    "[prof] self-test ok: {} harvests, delving {} foraging {} angling {} scrounging {} hearthcraft {} stillwork {} anvilwork {}",
                    t.harvests,
                    self.character.skill_level("delving"),
                    self.character.skill_level("foraging"),
                    self.character.skill_level("angling"),
                    self.character.skill_level("scrounging"),
                    self.character.skill_level("hearthcraft"),
                    self.character.skill_level("stillwork"),
                    self.character.skill_level("anvilwork"),
                );
                self.save_character();
                return;
            }
        };
        t.step = next;
        s.prof.test = Some(t);
    }
}

impl Game {
    fn test_step(&self) -> Option<Step> {
        self.session
            .as_ref()
            .and_then(|s| s.prof.test.as_ref())
            .map(|t| t.step.clone())
    }

    fn set_test_step(&mut self, step: Step) {
        if let Some(t) = self.session.as_mut().and_then(|s| s.prof.test.as_mut()) {
            t.step = step;
        }
    }

    fn open_here(&mut self, screen: Screen) {
        if let Some(s) = self.session.take() {
            self.open_station(&s, screen);
            self.session = Some(s);
        }
    }

    fn has_station(&self, id: &str) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.prof.station_list().iter().any(|(st, _)| st == id))
    }

    /// Runs `act` on recipe `id` in the open station (as if pressed).
    fn prof_test_run(&mut self, id: &str, act: Act) -> bool {
        let Some(i) = recipes().iter().position(|r| r.id == id) else {
            godot_print!("[prof] test: no recipe {id}");
            return false;
        };
        let ok = self.station_run(Key::Recipe(i), act);
        godot_print!("[prof] test: {id} {act:?} -> {ok}");
        ok
    }

    fn shot_here(&mut self, name: &str) {
        if let Some(mut s) = self.session.take() {
            self.prof_shot(&mut s, name);
            self.session = Some(s);
        }
    }

    /// The station part of the test, per frame with the session stored in `self`.
    pub(super) fn prof_test_frame(&mut self, dt: f32) {
        let Some(step) = self.test_step() else {
            return;
        };
        match step {
            Step::Stations(k, t) => {
                // Cook, brew and smelt with what we gathered (topped up if a check failed);
                // each screen stays up a moment (screenshots).
                let hold = 0.5;
                let next = |k: u8| Step::Stations(k, 0.0);
                let step = match (k, t) {
                    (0, _) if !self.has_station("kitchen") => next(2),
                    (0, _) => {
                        self.prof_test_stock("cook_grilled_mudskip");
                        self.open_here(Screen::Kitchen);
                        self.prof_test_run("cook_grilled_mudskip", Act::Make(u32::MAX));
                        next(1)
                    }
                    (1, t) if t < hold => Step::Stations(1, t + dt),
                    (1, _) => {
                        self.shot_here("kitchen");
                        self.close_station();
                        next(2)
                    }
                    (2, _) if !self.has_station("still") => next(4),
                    (2, _) => {
                        self.prof_test_stock("grind_herb_paste");
                        self.open_here(Screen::Still);
                        self.prof_test_run("grind_herb_paste", Act::Make(1));
                        next(3)
                    }
                    (3, t) if t < hold => Step::Stations(3, t + dt),
                    (3, _) => {
                        self.shot_here("still");
                        self.close_station();
                        next(4)
                    }
                    (4, _) => {
                        // The forge smelts a copper bar (Anvilwork).
                        self.prof_test_stock("smelt_copper_bar");
                        self.open_here(Screen::Forge);
                        self.prof_test_run("smelt_copper_bar", Act::Craft);
                        self.close_station();
                        next(5)
                    }
                    _ => {
                        // A focus hit at the kitchen for a fine batch.
                        if self.has_station("kitchen") {
                            self.prof_test_stock("cook_grilled_mudskip");
                            self.open_here(Screen::Kitchen);
                            self.prof_test_run("cook_grilled_mudskip", Act::MakeFocus);
                        }
                        Step::Focus(0.0)
                    }
                };
                self.set_test_step(step);
            }
            Step::Focus(el) => {
                let running = self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.prof.focus.is_some());
                if el > 0.4 && el - dt <= 0.4 {
                    self.shot_here("focus");
                }
                if (running || el < 0.2) && el < 10.0 {
                    self.set_test_step(Step::Focus(el + dt));
                } else {
                    self.set_test_step(Step::Consume);
                }
            }
            Step::Consume => {
                self.close_station();
                let Some(mut s) = self.session.take() else {
                    return;
                };
                // Eat a meal, coat the weapon, read a note, throw a bomb.
                for (def, what) in [
                    (1201u16, "meal"),
                    (1311, "coating"),
                    (1351, "note"),
                    (1321, "bomb"),
                ] {
                    if self.character.bag.count_of(def) == 0 {
                        let _ = self.character.add_item(Item::new(def, 1));
                    }
                    if let Some(slot) = self.character.bag.find(def) {
                        s.rpg.potion_cd = 0.0;
                        let ok = self.use_bag_item(&mut s, slot);
                        godot_print!("[prof] test: used a {what}: {ok}");
                    }
                }
                let hp = s.player.bind().max_hp;
                godot_print!(
                    "[prof] test: max hp with the meal {hp} (without {})",
                    self.character.combat().max_hp
                );
                self.session = Some(s);
                self.set_test_step(Step::Done);
            }
            Step::Feast => {
                self.prof_test_stock("feast_camp_stew");
                self.open_here(Screen::Camp);
                self.station_set_tab(1);
                self.prof_test_run("feast_camp_stew", Act::Make(1));
                self.close_station();
                self.set_test_step(Step::Done);
            }
            _ => {}
        }
    }
}

/// Nodes outside the scene tree that nothing freed (Godot's orphan monitor).
fn orphan_nodes() -> f64 {
    godot::classes::Performance::singleton()
        .get_monitor(godot::classes::performance::Monitor::OBJECT_ORPHAN_NODE_COUNT)
}
