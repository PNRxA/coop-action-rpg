//! Scripted end-to-end check of the economy (`--solo --econ-selftest`, used by
//! `scripts/smoke.sh`): merchant buy / sell / buy-back / cosmetics, forge craft / upgrade /
//! reroll / salvage, the stash shared by two characters, bounty accept + complete, compendium
//! milestones + titles, and a save/reload of both the character and the account. Drives the
//! real screens through the same entry points as their buttons. With `--shots=<dir>` it saves a
//! PNG of every screen (needs a renderer, i.e. not `--headless`).

use std::path::PathBuf;

use coop_protocol::{EquipSlot, Rarity, Slot};
use godot::classes::{DisplayServer, Os};
use godot::prelude::*;

use super::Game;
use super::menus::Tab;
use super::station::{Act, Key, Screen};
use crate::logic::account::Account;
use crate::logic::balance::balance;
use crate::logic::bounties::{self, Goal};
use crate::logic::character::Character;
use crate::logic::crafting::recipes;
use crate::logic::items::{
    COPPER_ORE, CRAWLER_SHELL, GLIMMER_DUST, IRON_ORE, Item, MOSS_TUFT, RED_TONIC, RESONANT_EMBER,
    SCRAP_BUNDLE, SUNSTONE,
};

pub(crate) struct EconSelfTest {
    step: usize,
    wait: f32,
    shots: Option<PathBuf>,
    failures: Vec<String>,
    coins: u32,
    a: String,
    b: String,
    blade: Option<Item>,
    done: bool,
}

impl Game {
    /// Starts the economy self-test if `--econ-selftest` was passed, then runs its steps.
    pub(super) fn econ_selftest_tick(&mut self, dt: f32) {
        if !self.rpg.econ.selftest_checked {
            self.rpg.econ.selftest_checked = true;
            let args = Os::singleton().get_cmdline_user_args();
            if args.as_slice().iter().any(|a| *a == "--econ-selftest") {
                godot_print!("[econ-selftest] starting");
                // Deterministic forge rolls: crafted gear rarity (a 12% bump to Rare, which
                // makes salvage ask for confirmation) used to depend on the wall clock.
                self.rpg.econ.rng = Some(crate::logic::loot::Rng::new(0x05EE_DEC0));
                self.rpg.econ.selftest = Some(EconSelfTest {
                    step: 0,
                    wait: 1.0,
                    shots: self.opts.shots.clone().map(PathBuf::from),
                    failures: Vec::new(),
                    coins: 0,
                    a: String::new(),
                    b: String::new(),
                    blade: None,
                    done: false,
                });
            }
        }
        let Some(mut t) = self.rpg.econ.selftest.take() else {
            return;
        };
        if !t.done && self.session.is_some() {
            t.wait -= dt;
            if t.wait <= 0.0 {
                t.wait = 0.35;
                self.econ_step(&mut t);
                t.step += 1;
            }
        }
        self.rpg.econ.selftest = Some(t);
    }

    fn echeck(t: &mut EconSelfTest, ok: bool, what: &str) {
        if ok {
            godot_print!("[econ-selftest] ok: {what}");
        } else {
            godot_print!("[econ-selftest] FAILED: {what}");
            t.failures.push(what.to_owned());
        }
    }

    fn eshot(&self, t: &EconSelfTest, name: &str) {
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
        godot_print!("[econ-selftest] screenshot {}", path.display());
    }

    fn bag_index(&self, f: impl Fn(&Item) -> bool) -> Option<usize> {
        self.character
            .bag
            .iter()
            .find(|(_, it)| f(it))
            .map(|(i, _)| i)
    }

    fn econ_step(&mut self, t: &mut EconSelfTest) {
        let price = |it: &Item, lvl| balance().buy_price(it, lvl);
        match t.step {
            0 => {
                // Fresh account + character.
                let path = self.account_file();
                std::fs::remove_file(&path).ok();
                self.reload_account();
                t.a = self.create_profile("Econ A").unwrap_or_default();
                Self::echeck(t, !t.a.is_empty(), "create test character");
                let c = &mut self.character;
                // Combat level 8 (shop level) and Anvilwork 8 (recipes), like the old level 8.
                let xp = crate::logic::skills::skills().xp_for_level(8);
                for id in ["thornblade", "barkhide", "emberlore", "anvilwork"] {
                    c.skills.xp.insert(id.to_owned(), xp);
                }
                c.coins = 20_000;
                for (d, n) in [
                    (MOSS_TUFT, 12),
                    (COPPER_ORE, 12),
                    (CRAWLER_SHELL, 12),
                    (IRON_ORE, 12),
                    (GLIMMER_DUST, 12),
                    (RESONANT_EMBER, 6),
                    (SUNSTONE, 1),
                ] {
                    let _ = c.add_item(Item::new(d, n));
                }
                // One session tick of the economy: records the zone we're in.
                if let Some(mut s) = self.session.take() {
                    self.econ_tick(&mut s, 0.0);
                    self.session = Some(s);
                }
                self.open_station_here(Screen::Shop);
                Self::echeck(
                    t,
                    self.station_is_open() && self.menu_is_open() && self.sim_paused(),
                    "shop opens (solo pauses)",
                );
                t.wait = 0.6;
            }
            1 => {
                self.eshot(t, "shop_buy");
                let lvl = self.character.combat_level();
                let before = (self.character.coins, self.character.bag.count_of(RED_TONIC));
                let ok = self.station_run(Key::Staple(RED_TONIC), Act::Buy(5));
                let unit = price(&Item::new(RED_TONIC, 1), lvl);
                Self::echeck(
                    t,
                    ok && self.character.coins == before.0 - 5 * unit
                        && self.character.bag.count_of(RED_TONIC) == before.1 + 5,
                    "buy 5 tonics",
                );
                let coins = self.character.coins;
                let ok = self.station_run(Key::Gear(0), Act::Buy(1));
                Self::echeck(t, ok && self.character.coins < coins, "buy rotating gear");
                Self::echeck(
                    t,
                    !self.station_run(Key::Gear(0), Act::Buy(1)),
                    "rotating gear sells out",
                );
                self.station_set_tab(1);
            }
            2 => {
                self.eshot(t, "shop_sell");
                let i = self.bag_index(|it| it.def == CRAWLER_SHELL).unwrap_or(0);
                let it = self.character.bag.get(i).cloned();
                t.coins = self.character.coins;
                let ok = self.station_run(Key::Bag(i), Act::Sell);
                let paid = it.as_ref().map_or(0, |it| balance().sell_price(it));
                Self::echeck(
                    t,
                    ok && self.character.coins == t.coins + paid
                        && self.character.bag.count_of(CRAWLER_SHELL) == 0
                        && self.character.econ.buyback.first().map(|s| &s.item) == it.as_ref(),
                    "sell a stack",
                );
                self.station_set_tab(2);
            }
            3 => {
                self.eshot(t, "shop_buyback");
                let ok = self.station_run(Key::Buyback(0), Act::BuyBack);
                Self::echeck(
                    t,
                    ok && self.character.bag.count_of(CRAWLER_SHELL) == 12
                        && self.character.coins == t.coins,
                    "buy back for the same price",
                );
                self.station_set_tab(3);
            }
            4 => {
                self.eshot(t, "shop_cosmetics");
                let ok = self.station_run(Key::Dye("crimson"), Act::Unlock);
                Self::echeck(
                    t,
                    ok && self.acct().dyes.contains("crimson"),
                    "unlock a dye",
                );
                let ok = self.station_run(Key::Look(Slot::Cape, 5), Act::Unlock);
                Self::echeck(
                    t,
                    ok && self.character.owns_look(Slot::Cape, 5)
                        && self.acct().looks.contains(&(Slot::Cape, 5)),
                    "unlock a gear look",
                );
                self.close_station();
                self.open_station_here(Screen::Forge);
            }
            5 => {
                self.eshot(t, "forge_craft");
                let idx = |id: &str| recipes().iter().position(|r| r.id == id).unwrap_or(0);
                let tonics = self.character.bag.count_of(RED_TONIC);
                // Tonics are brewed at the still (Stillwork) since the professions.
                self.close_station();
                self.open_station_here(Screen::Still);
                let ok = self.station_run(Key::Recipe(idx("red_tonic")), Act::Make(1));
                self.close_station();
                self.open_station_here(Screen::Forge);
                Self::echeck(
                    t,
                    ok && self.character.bag.count_of(RED_TONIC) == tonics + 2,
                    "craft tonics",
                );
                let before: Vec<Item> = self.character.bag.iter().map(|(_, i)| i.clone()).collect();
                let ok = self.station_run(Key::Recipe(idx("forge_shortblade")), Act::Craft);
                t.blade = self
                    .character
                    .bag
                    .iter()
                    .map(|(_, i)| i.clone())
                    .find(|i| i.def == 101 && !before.contains(i));
                Self::echeck(
                    t,
                    ok && t
                        .blade
                        .as_ref()
                        .is_some_and(|b| b.rarity >= Rarity::Uncommon && !b.affixes.is_empty()),
                    "craft gear",
                );
                let ok = self.station_run(Key::Recipe(idx("dye_ember_red")), Act::Craft);
                Self::echeck(
                    t,
                    ok && self.acct().dyes.contains("ember_red"),
                    "craft a dye",
                );
                self.station_set_tab(1);
            }
            6 => {
                self.eshot(t, "forge_upgrade");
                let w = self.character.equipment.get(&EquipSlot::Weapon).cloned();
                let ok = self.station_run(Key::Equipped(EquipSlot::Weapon), Act::Upgrade);
                let after = self.character.equipment.get(&EquipSlot::Weapon);
                Self::echeck(
                    t,
                    ok && w
                        .zip(after)
                        .is_some_and(|(a, b)| b.upgrades == a.upgrades + 1 && b.ilvl == a.ilvl + 1),
                    "upgrade the equipped weapon +1",
                );
                self.station_set_tab(2);
            }
            7 => {
                self.eshot(t, "forge_reroll");
                let blade = t.blade.clone();
                let i = self.bag_index(|it| Some(it) == blade.as_ref());
                let ok = i.is_some_and(|i| self.station_run(Key::Bag(i), Act::Reroll(0)));
                let after = i.and_then(|i| self.character.bag.get(i)).cloned();
                Self::echeck(
                    t,
                    ok && blade
                        .zip(after.clone())
                        .is_some_and(|(a, b)| a.affixes[0].stat != b.affixes[0].stat),
                    "reroll an affix",
                );
                t.blade = after;
                self.station_set_tab(3);
            }
            8 => {
                self.eshot(t, "forge_salvage");
                let blade = t.blade.clone();
                let scrap = self.character.bag.count_of(SCRAP_BUNDLE);
                let i = self.bag_index(|it| Some(it) == blade.as_ref());
                let mut ok = i.is_some_and(|i| self.station_run(Key::Bag(i), Act::Salvage));
                // Rare+ (or upgraded) gear asks for confirmation first: confirm it.
                if !ok
                    && blade
                        .as_ref()
                        .is_some_and(|b| b.rarity >= Rarity::Rare || b.upgrades > 0)
                {
                    ok = self.station_act(Act::Salvage);
                }
                Self::echeck(
                    t,
                    ok && self.character.bag.count_of(SCRAP_BUNDLE) > scrap
                        && self.bag_index(|it| Some(it) == blade.as_ref()).is_none(),
                    "salvage gear into materials",
                );
                // Valuable items ask first.
                let mut rare = Item::new(203, 1);
                rare.rarity = Rarity::Rare;
                let _ = self.character.add_item(rare.clone());
                self.station_set_tab(3);
                let i = self.bag_index(|it| *it == rare).unwrap_or(0);
                let first = self.station_run(Key::Bag(i), Act::Salvage);
                let still = self.bag_index(|it| *it == rare).is_some();
                let second = self.station_act(Act::Salvage);
                Self::echeck(
                    t,
                    !first && still && second && self.bag_index(|it| *it == rare).is_none(),
                    "salvaging a rare item needs confirmation",
                );
                self.close_station();
                self.open_station_here(Screen::Stash);
            }
            9 => {
                self.eshot(t, "stash_deposit");
                let mut hat = Item::new(205, 1);
                hat.rarity = Rarity::Uncommon;
                let _ = self.character.add_item(hat);
                self.station_set_tab(0);
                let i = self.bag_index(|it| it.def == 205).unwrap_or(0);
                let ok = self.station_run(Key::Bag(i), Act::Deposit);
                let ok2 = self.station_run(Key::CoinsIn, Act::DepositCoins(100));
                Self::echeck(
                    t,
                    ok && ok2
                        && self.acct().stash.count_of(205) == 1
                        && self.acct().stash_coins == 100
                        && self.bag_index(|it| it.def == 205).is_none(),
                    "deposit an item and coins",
                );
                // Second character on the same account.
                t.b = self.create_profile("Econ B").unwrap_or_default();
                Self::echeck(
                    t,
                    !t.b.is_empty() && self.character.name == "Econ B",
                    "switch to a second character",
                );
                self.station_set_tab(1);
            }
            10 => {
                self.eshot(t, "stash_withdraw");
                let slot = self
                    .station_keys()
                    .into_iter()
                    .find(|k| matches!(k, Key::StashSlot(i) if self.acct().stash.get(*i).is_some_and(|it| it.def == 205)));
                let ok = slot.is_some_and(|k| self.station_run(k, Act::Withdraw));
                let coins = self.character.coins;
                let ok2 = self.station_run(Key::CoinsOut, Act::WithdrawCoins(u32::MAX));
                Self::echeck(
                    t,
                    ok && ok2
                        && self.character.bag.count_of(205) == 1
                        && self.character.coins == coins + 100,
                    "second character withdraws from the shared stash",
                );
                let disk = Account::load_from(&self.account_file());
                Self::echeck(
                    t,
                    disk.is_ok_and(|a| a.stash.count_of(205) == 0 && a.stash_coins == 0),
                    "stash state saved to the account file",
                );
                let a = t.a.clone();
                self.select_profile(&a);
                Self::echeck(
                    t,
                    self.character.name == "Econ A",
                    "back to the first character",
                );
                self.close_station();
                // (All of a day's notices: hunts are only posted for places one has been.)
                if let Some(s) = &mut self.session {
                    let all: Vec<String> = s.zone.world.zones.keys().cloned().collect();
                    s.zone.progress.discovered.extend(all);
                }
                self.open_station_here(Screen::Board);
            }
            11 => {
                self.eshot(t, "board");
                let world = self
                    .session
                    .as_ref()
                    .map(Self::econ_world)
                    .unwrap_or_default();
                let offers = bounties::offers(&world, self.station_day());
                let mut accepted = 0;
                for i in 0..offers.len() {
                    if self.station_run(Key::Offer(i), Act::Accept) {
                        accepted += 1;
                    }
                }
                Self::echeck(
                    t,
                    accepted == offers.len() && self.character.econ.bounties.len() == accepted,
                    "accept the day's bounties",
                );
                // Make progress through the real hooks (plus one kill for the compendium).
                self.econ_kill(Some("shellgrub"));
                for o in &offers {
                    match &o.goal {
                        Goal::Defeat { kind, count } => {
                            for _ in 0..*count {
                                self.econ_kill(Some(kind));
                            }
                        }
                        Goal::Chests { count } => {
                            for _ in 0..*count {
                                self.econ_chest();
                            }
                        }
                        Goal::Collect { def, count } => {
                            let _ = self.character.add_item(Item::new(*def, *count as u16));
                        }
                        Goal::Gather { skill, count } => crate::logic::bounties::on_gather(
                            &mut self.character,
                            skill,
                            955,
                            *count,
                        ),
                        Goal::Craft { skill, count } => {
                            crate::logic::bounties::on_craft(&mut self.character, skill, *count)
                        }
                    }
                }
                self.station_set_tab(0);
            }
            12 => {
                self.eshot(t, "board_ready");
                let (coins, skills_before) =
                    (self.character.coins, self.character.skills.xp.clone());
                let mut done = 0;
                while !self.character.econ.bounties.is_empty() && done < 5 {
                    if !self.station_run(Key::Active(0), Act::TurnIn) {
                        break;
                    }
                    done += 1;
                }
                Self::echeck(
                    t,
                    done == 3
                        && self.character.coins > coins
                        && self.character.skills.xp != skills_before
                        && self.acct().compendium.bounties == 3,
                    "complete bounties (coins + XP)",
                );
                self.close_station();
                self.econ_sync();
                let acct = self.acct();
                Self::echeck(
                    t,
                    acct.milestones.contains("kinds_1")
                        && acct.titles.contains("forgehand")
                        && acct.titles.contains("notice_regular"),
                    "compendium milestones unlock rewards",
                );
                self.open_station_here(Screen::Compendium);
            }
            13 => {
                self.eshot(t, "compendium_milestones");
                self.station_set_tab(1);
            }
            14 => {
                self.eshot(t, "compendium_items");
                Self::echeck(
                    t,
                    self.acct().compendium.items.contains(&SCRAP_BUNDLE),
                    "compendium records found items",
                );
                self.station_set_tab(2);
            }
            15 => {
                self.eshot(t, "compendium_looks");
                self.station_set_tab(3);
            }
            16 => {
                self.eshot(t, "compendium_foes");
                Self::echeck(
                    t,
                    self.acct().compendium.zones.contains("hub")
                        && self
                            .acct()
                            .compendium
                            .kills
                            .get("shellgrub")
                            .copied()
                            .unwrap_or(0)
                            > 0,
                    "compendium records zones and foes",
                );
                self.station_set_tab(5);
            }
            17 => {
                self.eshot(t, "compendium_titles");
                let ok = self.station_run(Key::Title("forgehand"), Act::UseTitle);
                Self::echeck(
                    t,
                    ok && self.character.title_text() == Some("Forgehand"),
                    "set a title",
                );
                self.close_station();
                self.open_menu(Tab::Character);
            }
            18 => {
                self.eshot(t, "sheet_title");
                // Wardrobe: the unlocked dyes join the cycle (cape row 7).
                self.menu_set_tab(Tab::Wardrobe);
                let crimson = crate::logic::cosmetics::dye("crimson").map(|d| d.rgb);
                let mut found = false;
                for _ in 0..crate::logic::cosmetics::DYE_CATALOG.len() {
                    self.act_dye(7);
                    if Some(self.character.tint(Slot::Cape)) == crimson {
                        found = true;
                        break;
                    }
                }
                Self::echeck(t, found, "unlocked dye usable in the wardrobe");
                self.close_menu();
            }
            19 => {
                // Save + reload both files.
                self.save_character();
                self.econ_save();
                let back = Character::load_from(&self.save_path);
                Self::echeck(
                    t,
                    back.as_ref().is_ok_and(|c| *c == self.character),
                    "character save/reload round-trips",
                );
                let text = std::fs::read_to_string(&self.save_path).unwrap_or_default();
                Self::echeck(
                    t,
                    text.contains(&format!(
                        "\"version\": {}",
                        crate::logic::character::SAVE_VERSION
                    )) && text.contains("\"econ\"")
                        && text.contains("\"kit\""),
                    "save written as the current version",
                );
                let mem = self.acct().clone();
                self.reload_account();
                let disk = self.account().clone();
                Self::echeck(t, disk == mem, "account save/reload round-trips");
                Self::echeck(
                    t,
                    self.character.title_text() == Some("Forgehand"),
                    "title persists",
                );
            }
            _ => {
                // Clean up this run's characters and account.
                let (a, b) = (t.a.clone(), t.b.clone());
                self.delete_profile(&b);
                self.delete_profile(&a);
                std::fs::remove_file(self.account_file()).ok();
                if t.failures.is_empty() {
                    godot_print!("[econ-selftest] economy self-test ok");
                } else {
                    godot_print!(
                        "[econ-selftest] economy self-test FAILED: {}",
                        t.failures.join("; ")
                    );
                }
                t.done = true;
                self.base().get_tree().quit();
            }
        }
    }
}
