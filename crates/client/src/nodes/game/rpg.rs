//! RPG layer of a play session: loot pickups, chests, checkpoints, potions, death penalty and
//! the HUD. A child module of `game` so it can reach `Game`/`Session` internals without
//! widening their API.

use coop_protocol::{ClientMsg, GameEvent, Rarity};
use godot::classes::{CanvasLayer, Input, Label, Node2D};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::character::Character;
use crate::logic::items::{Item, PotionEffect};
use crate::logic::level::Level;
use crate::logic::loot::{Drop, roll_chest, roll_kill};
use crate::logic::math::V2;
use crate::logic::pickups::{DROPPED_DELAY, POP_DELAY, PickupBody};
use crate::nodes::hud::{Hud, HudData};
use crate::nodes::{gv, loot_visuals as vis, theme};

pub(super) const POTION_COOLDOWN: f32 = 4.0;
/// Interaction reach around a chest/shrine (half extents).
const REACH: V2 = V2::new(14.0, 18.0);

struct Pickup {
    body: PickupBody,
    drop: Drop,
    node: Gd<Node2D>,
}

struct Chest {
    pos: V2,
    opened: bool,
    lid: Gd<Node2D>,
    prompt: Gd<Label>,
}

struct Shrine {
    pos: V2,
    flame: Gd<Node2D>,
}

/// Per-session RPG state (instanced: everything here is local to this player).
pub(super) struct RpgSession {
    pub hud: Hud,
    pickups: Vec<Pickup>,
    chests: Vec<Chest>,
    shrines: Vec<Shrine>,
    active_shrine: Option<usize>,
    pub potion_cd: f32,
    pub fury: f32,
    fury_pct: i32,
    bag_full_cd: f32,
    t: f32,
}

impl RpgSession {
    pub fn new(world: &mut Gd<Node2D>, level: &Level, layer: &mut Gd<CanvasLayer>) -> Self {
        let chests = level
            .chests
            .iter()
            .map(|&pos| {
                let (mut root, lid, prompt) = vis::chest_visual();
                root.set_position(gv(pos));
                world.add_child(&root);
                Chest {
                    pos,
                    opened: false,
                    lid,
                    prompt,
                }
            })
            .collect();
        let shrines = level
            .checkpoints
            .iter()
            .map(|&pos| {
                let (mut root, flame) = vis::shrine_visual();
                root.set_position(gv(pos));
                world.add_child(&root);
                Shrine { pos, flame }
            })
            .collect();
        Self {
            hud: Hud::new(layer),
            pickups: Vec::new(),
            chests,
            shrines,
            active_shrine: None,
            potion_cd: 0.0,
            fury: 0.0,
            fury_pct: 0,
            bag_full_cd: 0.0,
            t: 0.0,
        }
    }

    pub fn pickup_count(&self) -> usize {
        self.pickups.len()
    }

    pub fn chest_count(&self) -> (usize, usize) {
        (
            self.chests.iter().filter(|c| c.opened).count(),
            self.chests.len(),
        )
    }

    pub fn free(&mut self) {
        self.hud.free();
    }
}

fn near(a: V2, b: V2) -> bool {
    (a.x - b.x).abs() <= REACH.x && (a.y - b.y).abs() <= REACH.y
}

impl Game {
    /// Damage, knockback multiplier and crit flag for one landed hit (rolls crit, applies
    /// buffs).
    pub(super) fn roll_hit(&self, s: &mut Session) -> (i32, f32, bool) {
        let p = self.character.combat();
        let crit = s.rng.chance(p.crit_pct);
        let mut dmg = p.hit_damage(crit);
        if s.rpg.fury > 0.0 {
            dmg = dmg * (100 + s.rpg.fury_pct) / 100;
        }
        (dmg, p.weapon.knockback, crit)
    }

    /// Pushes derived stats (HP, speed, weapon timing/reach, dash) and the look to the avatar,
    /// and broadcasts the look if it changed.
    pub(super) fn apply_character(&self, s: &mut Session) {
        let profile = self.character.combat();
        s.player
            .bind_mut()
            .apply_combat(&profile, self.character.level);
        let look = self.character.effective_appearance();
        if look != s.sent_appearance {
            s.player.bind_mut().set_appearance(&look);
            s.send(ClientMsg::SetAppearance(look.clone()));
            s.sent_appearance = look;
        }
    }

    pub(super) fn spawn_drops(&mut self, s: &mut Session, pos: V2, drops: Vec<Drop>, delay: f32) {
        let n = drops.len();
        for (i, drop) in drops.into_iter().enumerate() {
            let vel = PickupBody::pop_velocity(&mut s.rng, i, n);
            let start = V2::new(pos.x, pos.y - 6.0);
            let mut node = vis::pickup_visual(&drop);
            node.set_position(gv(start));
            s.world_root.add_child(&node);
            s.rpg.pickups.push(Pickup {
                body: PickupBody::new(start, vel, delay),
                drop,
                node,
            });
        }
    }

    /// Each player's own loot roll for a kill at `pos`.
    pub(super) fn on_kill_loot(&mut self, s: &mut Session, pos: V2, enemy_level: u16) {
        let drops = roll_kill(&mut s.rng, enemy_level, self.character.level);
        self.spawn_drops(s, pos, drops, POP_DELAY);
    }

    /// Drops an item from the bag into the world in front of the player.
    pub(super) fn drop_in_world(&mut self, s: &mut Session, item: Item) {
        let feet = s.player.bind().feet();
        let facing = f32::from(s.player.bind().state().facing);
        let mut node = vis::pickup_visual(&Drop::Item(item.clone()));
        let start = V2::new(feet.x + facing * 6.0, feet.y - 8.0);
        node.set_position(gv(start));
        s.world_root.add_child(&node);
        s.rpg.pickups.push(Pickup {
            body: PickupBody::new(start, V2::new(facing * 60.0, -120.0), DROPPED_DELAY),
            drop: Drop::Item(item),
            node,
        });
    }

    pub(super) fn open_chest(&mut self, s: &mut Session, i: usize) -> bool {
        let Some(c) = s.rpg.chests.get_mut(i) else {
            return false;
        };
        if c.opened {
            return false;
        }
        c.opened = true;
        c.prompt.set_visible(false);
        vis::set_chest_open(&mut c.lid, true);
        let pos = c.pos;
        let drops = roll_chest(&mut s.rng, self.character.level);
        self.spawn_drops(s, pos, drops, POP_DELAY);
        crate::nodes::audio::play_at(crate::logic::audio::ev::CHEST, pos);
        s.toast("Opened a treasure chest!");
        true
    }

    /// Quick-use: drinks the smallest healing potion. Returns true if one was drunk.
    pub(super) fn quick_potion(&mut self, s: &mut Session) -> bool {
        if s.rpg.potion_cd > 0.0 || !s.player.bind().alive() {
            return false;
        }
        let Some(slot) = self.character.quick_potion_slot() else {
            s.rpg.hud.push("No tonics left", theme::COL_BAD);
            return false;
        };
        self.use_bag_item(s, slot)
    }

    /// Uses (drinks) the bag item at `slot`, applying its effect. Shares the potion cooldown.
    pub(super) fn use_bag_item(&mut self, s: &mut Session, slot: usize) -> bool {
        if s.rpg.potion_cd > 0.0 {
            s.rpg.hud.push("Potion on cooldown", theme::COL_DIM);
            return false;
        }
        let name = self
            .character
            .bag
            .get(slot)
            .map(Item::display_name)
            .unwrap_or_default();
        let Some(effect) = self.character.use_item(slot) else {
            return false;
        };
        match effect {
            PotionEffect::Heal(pct) => {
                let mut p = s.player.bind_mut();
                let amount = (p.max_hp * pct / 100).max(1);
                p.hp = (p.hp + amount).min(p.max_hp);
                let feet = p.feet();
                drop(p);
                crate::nodes::audio::play(crate::logic::audio::ev::HEAL);
                s.combat.fx.bind_mut().sparkle(feet);
                s.rpg
                    .hud
                    .push(&format!("{name}: +{amount} HP"), theme::COL_GOOD);
            }
            PotionEffect::Fury { pct, secs } => {
                s.rpg.fury = secs;
                s.rpg.fury_pct = pct;
                s.rpg
                    .hud
                    .push(&format!("{name}: +{pct}% Attack"), theme::COL_ACCENT);
            }
        }
        s.rpg.potion_cd = POTION_COOLDOWN;
        true
    }

    /// Death penalty: lose a share of coins, dropped where you fell (recoverable).
    pub(super) fn on_player_died(&mut self, s: &mut Session) {
        let lost = self.character.apply_death_penalty();
        if lost > 0 {
            let pos = s.player.bind().feet();
            self.spawn_drops(s, pos, vec![Drop::Coins(lost)], DROPPED_DELAY);
            s.rpg.hud.push(
                &format!("Dropped {lost} coins where you fell"),
                theme::COL_BAD,
            );
        }
        self.save_character();
    }

    fn collect(&mut self, s: &mut Session, drop: &Drop) -> bool {
        match drop {
            Drop::Coins(n) => {
                self.character.coins = self.character.coins.saturating_add(*n);
                crate::nodes::audio::play(crate::logic::audio::ev::COIN);
                s.rpg.hud.push(&format!("+{n} coins"), theme::COL_COIN);
                true
            }
            Drop::Item(item) => {
                let label = item.label();
                let rarity = item.rarity;
                match self.character.add_item(item.clone()) {
                    Ok(()) => {
                        crate::nodes::audio::play(if rarity >= Rarity::Rare {
                            crate::logic::audio::ev::RARE_ITEM
                        } else {
                            crate::logic::audio::ev::ITEM
                        });
                        s.rpg.hud.push(&label, theme::rarity_color(rarity));
                        godot_print!("[loot] picked up {label} ({rarity:?})");
                        if rarity >= Rarity::Rare {
                            s.send(ClientMsg::Event(GameEvent::LootFound {
                                rarity,
                                name: item.display_name(),
                            }));
                        }
                        true
                    }
                    Err(_) => {
                        if s.rpg.bag_full_cd <= 0.0 {
                            s.rpg.hud.push("Bag full!", theme::COL_BAD);
                            s.rpg.bag_full_cd = 3.0;
                        }
                        false
                    }
                }
            }
        }
    }

    /// Per-tick RPG update: timers, hotkeys, chests, shrines, pickups, HUD.
    pub(super) fn rpg_tick(&mut self, s: &mut Session, dt: f32, accept_input: bool) {
        let r = &mut s.rpg;
        r.t += dt;
        r.potion_cd = (r.potion_cd - dt).max(0.0);
        r.fury = (r.fury - dt).max(0.0);
        r.bag_full_cd = (r.bag_full_cd - dt).max(0.0);

        let alive = s.player.bind().alive();
        let feet = s.player.bind().feet();
        let input = Input::singleton();
        let bot = self.opts.bot;

        if accept_input && !bot && input.is_action_just_pressed("use_potion") {
            self.quick_potion(s);
        }

        // Chests: stand next to one and press up (or the bot walks into it).
        let mut prompt = None;
        let mut open = None;
        for (i, c) in s.rpg.chests.iter_mut().enumerate() {
            let close = alive && !c.opened && near(feet, c.pos);
            c.prompt.set_visible(close);
            if close {
                prompt = Some("Up: open chest".to_owned());
                if accept_input && (bot || input.is_action_just_pressed("move_up")) {
                    open = Some(i);
                }
            }
        }
        if let Some(i) = open {
            self.open_chest(s, i);
        }

        // Checkpoints: touching one makes it the respawn point.
        let t = s.rpg.t;
        let mut activated = None;
        for (i, sh) in s.rpg.shrines.iter_mut().enumerate() {
            if alive && near(feet, sh.pos) && s.rpg.active_shrine != Some(i) {
                activated = Some(i);
            }
            vis::set_shrine_lit(&mut sh.flame, s.rpg.active_shrine == Some(i), t);
        }
        if let Some(i) = activated {
            s.rpg.active_shrine = Some(i);
            let pos = s.rpg.shrines[i].pos;
            s.player.bind_mut().spawn = pos;
            crate::nodes::audio::play(crate::logic::audio::ev::CHECKPOINT);
            s.toast("Checkpoint reached");
        }

        // Pickups.
        let target = alive.then(|| V2::new(feet.x, feet.y - 12.0));
        let mut pickups = std::mem::take(&mut s.rpg.pickups);
        let mut kept = Vec::with_capacity(pickups.len());
        let mut changed = false;
        for mut p in pickups.drain(..) {
            let hit = p.body.step(dt, &s.level.solids, &s.level.platforms, target);
            if hit && self.collect(s, &p.drop) {
                p.node.queue_free();
                changed = true;
                continue;
            }
            if hit {
                // Couldn't take it (bag full): bounce it away and wait.
                p.body.delay = DROPPED_DELAY;
                p.body.magnetised = false;
                p.body.vel = V2::new(if p.body.pos.x < feet.x { -80.0 } else { 80.0 }, -120.0);
            }
            if p.body.pos.y > s.level.pixel_size().y + 64.0 {
                p.node.queue_free();
                continue;
            }
            p.node.set_position(gv(p.body.pos));
            vis::animate_pickup(&mut p.node, p.body.age, p.body.grounded);
            kept.push(p);
        }
        s.rpg.pickups = kept;
        if changed {
            self.save_character();
        }

        let data = self.hud_data(s, prompt);
        s.rpg.hud.update(&data, dt);
    }

    fn hud_data(&self, s: &Session, prompt: Option<String>) -> HudData {
        let c: &Character = &self.character;
        let p = s.player.bind();
        HudData {
            hp: p.hp,
            max_hp: p.max_hp,
            level: c.level,
            xp: c.xp,
            xp_next: Character::xp_to_next(c.level),
            coins: c.coins,
            potions: c.healing_potions(),
            potion_cd: s.rpg.potion_cd / POTION_COOLDOWN,
            points: c.points,
            fury: s.rpg.fury,
            prompt,
        }
    }
}
