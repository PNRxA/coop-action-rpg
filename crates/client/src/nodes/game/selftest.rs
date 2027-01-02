//! Scripted end-to-end check of the RPG layer (`--rpg-selftest`), used by `scripts/smoke.sh`.
//!
//! Solo: picks up loot, levels up, opens every screen, equips/unequips/uses/drops/destroys/sorts,
//! spends points, changes the wardrobe, opens a chest, dies, saves + reloads, and exercises the
//! character select screen. With `--shots=<dir>` it also saves a PNG of each screen (needs a
//! real renderer, i.e. not `--headless`).
//!
//! Online: kills an enemy (XP is shared with everyone in the world) and equips a hat (others
//! see it), with the menu open to prove co-op never pauses.

use std::path::PathBuf;

use coop_protocol::{EntityId, EquipSlot, Rarity, Slot};
use godot::classes::DisplayServer;
use godot::prelude::*;

use super::menus::{Sel, Tab};
use super::{Game, Session};
use crate::logic::character::{Character, Look};
use crate::logic::items::{CRAWLER_SHELL, Item, RED_TONIC};
use crate::logic::loot::Drop;
use crate::logic::math::V2;
use crate::logic::pickups::POP_DELAY;

pub(super) struct SelfTest {
    step: usize,
    wait: f32,
    shots: Option<PathBuf>,
    failures: Vec<String>,
    coins: u32,
    pos: V2,
    time: f32,
    pickups: usize,
    profiles: usize,
    done: bool,
}

impl SelfTest {
    pub fn new(shots: Option<String>) -> Self {
        Self {
            step: 0,
            wait: 1.0,
            shots: shots.map(PathBuf::from),
            failures: Vec::new(),
            coins: 0,
            pos: V2::ZERO,
            time: 0.0,
            pickups: 0,
            profiles: 0,
            done: false,
        }
    }
}

const HAT: u16 = 203;

/// The picture of the hat.
fn hat_look() -> u16 {
    crate::logic::items::item_def(HAT)
        .and_then(|d| d.visual)
        .map_or(0, |(_, v)| v)
}
const BLADE: u16 = 102;
/// Level-1 headgear for the online test.
const HOOD: u16 = 201;

fn loot_item(def: u16, rarity: Rarity) -> Drop {
    let mut it = Item::new(def, 1);
    it.rarity = rarity;
    Drop::Item(it)
}

impl Game {
    /// Runs one step of the self-test when it is due. Called every physics frame.
    pub(super) fn selftest_tick(&mut self, dt: f32) {
        self.econ_selftest_tick(dt);
        self.stash_test_tick();
        self.bag_test_tick();
        self.kit_menu_shot_tick();
        self.skills_shot_tick();
        let Some(mut t) = self.rpg.selftest.take() else {
            return;
        };
        if t.done {
            self.rpg.selftest = Some(t);
            return;
        }
        t.wait -= dt;
        if t.wait <= 0.0 {
            let online = self.session.as_ref().is_some_and(|s| s.net.is_some());
            let advance = if online {
                self.selftest_online(&mut t)
            } else {
                self.selftest_solo(&mut t);
                true
            };
            if advance {
                t.step += 1;
            }
        }
        self.rpg.selftest = Some(t);
    }

    fn check(t: &mut SelfTest, ok: bool, what: &str) {
        if ok {
            godot_print!("[selftest] ok: {what}");
        } else {
            godot_print!("[selftest] FAILED: {what}");
            t.failures.push(what.to_owned());
        }
    }

    fn shot(&self, t: &SelfTest, name: &str) {
        let Some(dir) = &t.shots else {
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
        std::fs::create_dir_all(dir).ok();
        let path = dir.join(format!("{name}.png"));
        img.save_png(path.to_string_lossy().as_ref());
        godot_print!("[selftest] screenshot {}", path.display());
    }

    fn with_session<R>(&mut self, f: impl FnOnce(&mut Self, &mut Session) -> R) -> Option<R> {
        let mut s = self.session.take()?;
        let r = f(self, &mut s);
        self.session = Some(s);
        Some(r)
    }

    fn selftest_solo(&mut self, t: &mut SelfTest) {
        t.wait = 0.4;
        match t.step {
            0 => {
                // Loot pops out of a kill and is magnetised in.
                t.coins = self.character.coins;
                self.with_session(|g, s| {
                    let feet = s.player.bind().feet();
                    g.grant_kill_rewards(s, 0, 1, feet);
                    let drops = vec![
                        Drop::Coins(25),
                        loot_item(HAT, Rarity::Uncommon),
                        loot_item(BLADE, Rarity::Rare),
                        Drop::Item(Item::new(RED_TONIC, 2)),
                        Drop::Item(Item::new(CRAWLER_SHELL, 3)),
                    ];
                    g.spawn_drops(s, feet, drops, POP_DELAY);
                    t.pickups = s.rpg.pickup_count();
                });
                Self::check(t, t.pickups >= 5, "loot spawned in the world");
                t.wait = 3.0;
            }
            1 => {
                self.shot(t, "hud");
                let c = &self.character;
                Self::check(t, c.coins >= t.coins + 25, "coins collected by magnet");
                Self::check(
                    t,
                    c.bag.find(HAT).is_some() && c.bag.find(BLADE).is_some(),
                    "items picked up",
                );
                Self::check(
                    t,
                    !self
                        .character
                        .equipment
                        .get(&EquipSlot::Head)
                        .is_some_and(|i| i.def == HAT),
                    "no auto-equip",
                );
                // Level up: skill XP for the wielded weapon's skill (kill XP is skill XP).
                let skill = self.weapon_skill_id().unwrap_or_default();
                let level = self.character.skill_level(&skill);
                // Enough for Combat level 4+ (the hat and long blade need 3).
                let cat = crate::logic::skills::skills();
                let (w, o) = (cat.xp_for_level(6), cat.xp_for_level(4));
                self.with_session(|g, s| {
                    g.skills_grant(s, &skill, w);
                    g.skills_grant(s, "barkhide", o);
                    g.skills_grant(s, "emberlore", o);
                });
                Self::check(
                    t,
                    self.character.combat_level() >= 4,
                    "combat level from skills",
                );
                Self::check(
                    t,
                    self.character.skill_level(&skill) > level,
                    "weapon skill level up",
                );
                Self::check(
                    t,
                    self.character.skills.unspent(&skill) > 0,
                    "tree points granted",
                );
            }
            2 => {
                self.open_menu(Tab::Inventory);
                t.pos = self
                    .session
                    .as_ref()
                    .map_or(V2::ZERO, |s| s.player.bind().feet());
                t.time = self.session.as_ref().map_or(0.0, |s| s.time);
                Self::check(
                    t,
                    self.menu_is_open() && self.sim_paused(),
                    "inventory opens, solo pauses",
                );
                t.wait = 0.6;
            }
            3 => {
                self.shot(t, "inventory");
                let time = self.session.as_ref().map_or(0.0, |s| s.time);
                Self::check(
                    t,
                    (time - t.time).abs() < 1e-6,
                    "simulation paused while menu open",
                );
                let hat = self.character.bag.find(HAT).unwrap_or(0);
                self.menu_select(Sel::Bag(hat));
            }
            4 => {
                self.shot(t, "inventory_actions");
                let hat = self.character.bag.find(HAT).unwrap_or(0);
                let ok = self.act_equip(hat);
                let shown = self.character.effective_appearance().get(Slot::Headgear);
                let sent = self
                    .session
                    .as_ref()
                    .and_then(|s| s.sent_appearance.get(Slot::Headgear));
                Self::check(
                    t,
                    ok && shown.map(|p| p.id) == Some(hat_look()) && sent == shown,
                    "equip hat (look updated + broadcast)",
                );
                let blade = self.character.bag.find(BLADE).unwrap_or(0);
                let need = self.character.bag.get(blade).map_or(1, Item::level_req);
                let ok = self.character.combat_level() >= need && self.act_equip(blade);
                Self::check(t, ok, "equip long blade");
                let reach = self.character.combat().weapon.reach;
                Self::check(t, reach > 1.2, "weapon class changes reach");
                self.menu_hover(super::menus::Focus::Bag(0));
            }
            5 => {
                self.shot(t, "inventory_equipped");
                Self::check(t, self.act_unequip(EquipSlot::Head), "unequip hat");
                Self::check(
                    t,
                    self.character.bag.find(HAT).is_some(),
                    "unequipped hat back in bag",
                );
                // Use a potion.
                self.with_session(|_, s| s.player.bind_mut().hp = 3);
                let tonic = self.character.bag.find(RED_TONIC).unwrap_or(0);
                let before = self.character.bag.count_of(RED_TONIC);
                self.act_use(tonic);
                let hp = self.session.as_ref().map_or(0, |s| s.player.bind().hp);
                Self::check(
                    t,
                    hp > 3 && self.character.bag.count_of(RED_TONIC) == before - 1,
                    "use potion heals",
                );
                // Destroy materials.
                let shell = self.character.bag.find(CRAWLER_SHELL).unwrap_or(0);
                self.act_destroy(shell);
                Self::check(
                    t,
                    self.character.bag.count_of(CRAWLER_SHELL) == 0,
                    "destroy item",
                );
                self.bag_sort(Default::default());
                let first = self.character.bag.get(0).and_then(Item::def);
                Self::check(
                    t,
                    first.is_some_and(|d| d.equip_slot().is_some()),
                    "sort puts gear first",
                );
                // Drop the hat into the world, close the menu and walk... it comes back.
                t.pickups = self.session.as_ref().map_or(0, |s| s.rpg.pickup_count());
                let hat = self.character.bag.find(HAT).unwrap_or(0);
                self.act_drop(hat);
                let n = self.session.as_ref().map_or(0, |s| s.rpg.pickup_count());
                Self::check(
                    t,
                    n == t.pickups + 1 && self.character.bag.find(HAT).is_none(),
                    "drop item into the world",
                );
                self.close_menu();
                t.wait = 3.5;
            }
            6 => {
                Self::check(
                    t,
                    self.character.bag.find(HAT).is_some(),
                    "dropped item picked up again",
                );
                // Skills tab: train the wielded weapon's skill, open its tree, buy the root.
                self.open_menu(Tab::Skills);
                let skill = self.weapon_skill_id().unwrap_or_default();
                let xp = crate::logic::skills::skills().xp_for_level(3);
                self.with_session(|g, s| g.skills_grant(s, &skill, xp));
                let atk_before = self.character.combat().attack;
                let ok = self.act_open_tree(&skill) && self.act_buy_first_node();
                Self::check(
                    t,
                    ok && self.character.skills.points_spent(&skill) > 0,
                    "buy a skill-tree node",
                );
                Self::check(
                    t,
                    self.character.combat().attack > atk_before,
                    "tree node takes effect",
                );
            }
            7 => {
                self.shot(t, "character");
                self.menu_set_tab(Tab::Wardrobe);
                // Weapon row (8): Gear -> Hidden.
                self.act_cycle_look(8, 1);
                Self::check(
                    t,
                    self.character.wardrobe.get(&Slot::Weapon) == Some(&Look::Hidden)
                        && self
                            .character
                            .effective_appearance()
                            .get(Slot::Weapon)
                            .is_none(),
                    "wardrobe hides weapon",
                );
                // Show the owned hat look without wearing it (headgear row 4).
                for _ in 0..12 {
                    if self.character.wardrobe.get(&Slot::Headgear) == Some(&Look::Part(hat_look()))
                    {
                        break;
                    }
                    self.act_cycle_look(4, 1);
                }
                Self::check(
                    t,
                    self.character
                        .effective_appearance()
                        .get(Slot::Headgear)
                        .is_some_and(|p| p.id == hat_look()),
                    "wardrobe shows owned part",
                );
                let hair = self.character.appearance.get(Slot::Hair);
                self.act_cycle_look(1, 1);
                self.act_dye(1);
                Self::check(
                    t,
                    self.character.appearance.get(Slot::Hair) != hair,
                    "free hair change",
                );
            }
            8 => {
                self.shot(t, "wardrobe");
                self.close_menu();
                // Chest: stand next to it and open it.
                t.coins = self.character.coins;
                let opened = self
                    .with_session(|g, s| g.open_first_chest(s))
                    .unwrap_or(false);
                let (open, total) = self.session.as_ref().map_or((0, 0), Self::chest_count);
                Self::check(t, opened && open == 1 && total >= 1, "open treasure chest");
                t.wait = 1.4;
            }
            9 => {
                // Mid-pickup: loot beams + the pickup feed.
                self.shot(t, "chest_loot");
                t.wait = 2.0;
            }
            10 => {
                Self::check(t, self.character.coins > t.coins, "chest loot collected");
                // Death penalty.
                t.coins = self.character.coins;
                let died = self
                    .with_session(|g, s| {
                        let x = s.player.bind().feet().x;
                        let mut p = s.player.bind_mut();
                        p.hp = 1;
                        let hit = p.take_damage(50, 0, x - 5.0);
                        let dead = !p.alive();
                        drop(p);
                        if dead {
                            g.on_player_died(s);
                        }
                        hit.is_some() && dead
                    })
                    .unwrap_or(false);
                Self::check(
                    t,
                    died && self.character.coins < t.coins,
                    "death drops coins",
                );
                t.wait = 3.0;
            }
            11 => {
                let alive = self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.player.bind().alive());
                Self::check(t, alive, "respawned after death");
                // Save + reload.
                self.save_character();
                let back = Character::load_from(&self.save_path);
                Self::check(
                    t,
                    back.as_ref().is_ok_and(|c| *c == self.character),
                    "save and reload round-trips",
                );
                // Showcase drops out of magnet reach, for the screenshot.
                self.with_session(|g, s| {
                    let feet = s.player.bind().feet();
                    let drops = vec![
                        loot_item(105, Rarity::Common),
                        loot_item(302, Rarity::Uncommon),
                        loot_item(108, Rarity::Rare),
                        loot_item(205, Rarity::Epic),
                        Drop::Coins(12),
                        Drop::Item(Item::new(RED_TONIC, 1)),
                    ];
                    g.spawn_drops(s, V2::new(feet.x + 150.0, feet.y), drops, 30.0);
                });
                t.wait = 1.6;
            }
            12 => {
                self.shot(t, "loot_drops");
                // Character select screen.
                self.rpg.quit_requested = true;
            }
            13 => {
                self.show_profiles();
                t.profiles = self.rpg.store.as_ref().map_or(0, |s| s.list().len());
            }
            14 => {
                self.shot(t, "profiles");
                let me = self.rpg.profile_id.clone().unwrap_or_default();
                let temp = self.create_profile("Temp Hero");
                let n = self.rpg.store.as_ref().map_or(0, |s| s.list().len());
                Self::check(t, temp.is_some() && n == t.profiles + 1, "create character");
                Self::check(
                    t,
                    self.character.name == "Temp Hero",
                    "new character selected",
                );
                if let Some(id) = temp {
                    self.delete_profile(&id);
                }
                self.select_profile(&me);
                let n = self.rpg.store.as_ref().map_or(0, |s| s.list().len());
                Self::check(t, n == t.profiles, "delete character");
                Self::check(
                    t,
                    self.character.total_level() > 18,
                    "original character restored",
                );
                // Clean up this run's character so repeated runs don't pile up.
                self.delete_profile(&me);
                self.show_menu();
            }
            15 => {
                self.shot(t, "menu");
                if t.failures.is_empty() {
                    godot_print!("[selftest] rpg self-test ok");
                } else {
                    godot_print!("[selftest] rpg self-test FAILED: {}", t.failures.join("; "));
                }
                t.done = true;
                self.base().get_tree().quit();
            }
            _ => {}
        }
    }

    /// Returns whether to advance to the next step.
    fn selftest_online(&mut self, t: &mut SelfTest) -> bool {
        t.wait = 1.0;
        match t.step {
            // Wait (up to ~20 s) until someone else is in the world.
            0 => {
                t.wait = 0.25;
                t.pickups += 1;
                // With a scripted route, wait until it's walked (both players in the same zone).
                let (others, arrived) = self
                    .session
                    .as_ref()
                    .map_or((0, true), |s| (s.remotes.len(), s.zone.route_finished()));
                return (others > 0 && arrived) || t.pickups > 160;
            }
            1 => {}
            2 => {
                let killed = self
                    .with_session(|g, s| {
                        let up = s
                            .enemies
                            .get(&EntityId(0))
                            .is_some_and(|e| e.bind().alive());
                        if up {
                            g.damage_enemy(s, EntityId(0), 9_999, V2::ZERO);
                        }
                        up
                    })
                    .unwrap_or(false);
                godot_print!("[selftest] online kill sent: {killed}");
                self.open_menu(Tab::Inventory);
                t.time = self.session.as_ref().map_or(0.0, |s| s.time);
                // Unequip first so the look changes even if a hat was saved from a previous run.
                if self.character.equipment.contains_key(&EquipSlot::Head) {
                    self.act_unequip(EquipSlot::Head);
                }
                let mut hat = Item::new(HOOD, 1);
                hat.rarity = Rarity::Rare;
                let _ = self.character.add_item(hat);
                if let Some(i) = self.character.bag.find(HOOD) {
                    self.act_equip(i);
                }
                Self::check(
                    t,
                    self.character.equipment.contains_key(&EquipSlot::Head),
                    "online: equipped a hat",
                );
            }
            3 => {
                let time = self.session.as_ref().map_or(0.0, |s| s.time);
                Self::check(t, time > t.time + 0.5, "online: menu does not pause co-op");
                self.close_menu();
                if t.failures.is_empty() {
                    godot_print!("[selftest] online self-test ok");
                }
                t.done = true;
            }
            _ => {}
        }
        true
    }
}
