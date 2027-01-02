//! RPG layer of a play session: loot pickups, chest loot, potions, death penalty and the HUD.
//! (Chests and checkpoint shrines themselves are zone props, see `game/travel.rs`.) A child module of `game` so it can reach `Game`/`Session` internals without
//! widening their API.

use coop_protocol::{ClientMsg, GameEvent, Rarity};
use godot::classes::{CanvasLayer, Node2D};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::character::Character;
use crate::logic::econ;
use crate::logic::items::{Item, PotionEffect};
use crate::logic::loot::{Drop, roll_chest, roll_kill_in};
use crate::logic::math::V2;
use crate::logic::pickups::{DROPPED_DELAY, POP_DELAY, PickupBody};
use crate::nodes::hud::{Hud, HudData};
use crate::nodes::{gv, loot_visuals as vis, theme};

pub(super) const POTION_COOLDOWN: f32 = 4.0;

pub(super) struct Pickup {
    pub(super) body: PickupBody,
    pub(super) drop: Drop,
    /// Coins lost at a death: they never come along by themselves.
    lost: bool,
    /// They wait where they lie (`Character::fallen`).
    fallen: bool,
    node: Gd<Node2D>,
    look: vis::PickupLook,
}

/// Per-session RPG state (instanced: everything here is local to this player).
pub(super) struct RpgSession {
    pub hud: Hud,
    pub(super) pickups: Vec<Pickup>,
    /// Loot of this zone that fell out of it at the bottom.
    below: Vec<Drop>,
    pub potion_cd: f32,
    pub fury: f32,
    fury_pct: i32,
    t: f32,
}

impl RpgSession {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        Self {
            hud: Hud::new(layer),
            pickups: Vec::new(),
            below: Vec::new(),
            potion_cd: 0.0,
            fury: 0.0,
            fury_pct: 0,
            t: 0.0,
        }
    }

    pub fn pickup_count(&self) -> usize {
        self.pickups.len()
    }

    pub fn free(&mut self) {
        self.hud.free();
        self.clear_pickups();
    }

    pub fn clear_pickups(&mut self) {
        self.take_left();
    }

    /// Clears the floor. Returns the loot that lay there, without the coins lost at a death.
    fn take_left(&mut self) -> Vec<Drop> {
        let mut left = std::mem::take(&mut self.below);
        for mut p in std::mem::take(&mut self.pickups) {
            p.node.queue_free();
            if !p.lost {
                left.push(p.drop);
            }
        }
        left
    }
}

impl Game {
    /// Damage, knockback multiplier and crit flag for one landed hit (rolls crit, applies
    /// buffs).
    pub(super) fn roll_hit(&self, s: &mut Session) -> (i32, f32, bool) {
        let p = self.character.combat();
        let crit = s.rng.chance(p.crit_pct);
        let mut dmg = p.hit_damage(crit);
        // Consumable Attack buffs (elixirs, meals) don't stack: the strongest applies.
        let fury = if s.rpg.fury > 0.0 { s.rpg.fury_pct } else { 0 };
        let pct = crate::logic::prof::buffs::attack_pct(fury, s.prof.buffs.meal_attack_pct());
        if pct > 0 {
            dmg = dmg * (100 + pct) / 100;
        }
        // The Sounding: Glass Lantern.
        dmg = (dmg * Self::sounding_dealt_pct(s) / 100).max(1);
        (dmg, p.weapon.knockback, crit)
    }

    /// Pushes derived stats (HP, speed, weapon timing/reach, dash) and the look to the avatar,
    /// and broadcasts the look if it changed.
    pub(super) fn apply_character(&self, s: &mut Session) {
        // Meals raise Max HP / Defence / speed / crit (`game/professions.rs`).
        let own = s.prof.buffs.apply(self.character.combat());
        let profile = if s.coop.duel.even() {
            crate::logic::stats::CombatProfile {
                max_hp: own.max_hp,
                ..self.combat_now(s)
            }
        } else {
            own
        };
        s.player
            .bind_mut()
            .apply_combat(&profile, self.character.combat_level());
        let look = self.character.effective_appearance();
        if look != s.sent_appearance {
            s.player.bind_mut().set_appearance(&look);
            s.rpg.hud.set_portrait(&look);
            s.send(ClientMsg::SetAppearance(look.clone()));
            s.sent_appearance = look;
        }
        self.kit_refresh(s);
    }

    pub(super) fn spawn_drops(&mut self, s: &mut Session, pos: V2, drops: Vec<Drop>, delay: f32) {
        let n = drops.len();
        for (i, drop) in drops.into_iter().enumerate() {
            let vel = PickupBody::pop_velocity(&mut s.rng, i, n);
            let start = V2::new(pos.x, pos.y - 6.0);
            let (mut node, look) = vis::pickup_visual(&drop);
            node.set_position(gv(start));
            s.world_root.add_child(&node);
            s.rpg.pickups.push(Pickup {
                body: PickupBody::new(start, vel, delay),
                lost: false,
                fallen: false,
                drop,
                node,
                look,
            });
        }
    }

    /// Coins of ours lying at `pos` (the console's `drop_coins`): they fall straight down.
    pub(super) fn coins_at(&mut self, s: &mut Session, pos: V2, n: u32) {
        self.spawn_drops(s, pos, vec![Drop::Coins(n)], POP_DELAY);
        if let Some(p) = s.rpg.pickups.last_mut() {
            p.body.vel = V2::ZERO;
        }
    }

    /// The coins this character lost in `zone` lie there again.
    pub(super) fn lay_fallen(&mut self, s: &mut Session, zone: &str) {
        let here: Vec<_> = (self.character.fallen.iter())
            .filter(|f| f.zone == zone)
            .map(|f| (V2::from_arr(f.at), f.coins))
            .collect();
        for (at, n) in here {
            self.coins_at(s, at, n);
            if let Some(p) = s.rpg.pickups.last_mut() {
                (p.lost, p.fallen) = (true, true);
            }
            godot_print!(
                "[loot] {n} coins of ours lie in {zone} at {:.0} {:.0}",
                at.x,
                at.y
            );
        }
    }

    /// Each player's own loot roll for a kill at `pos`.
    /// Materials depend on the enemy kind and the zone's biome (`data/balance.json`); the kill
    /// also counts for bounties and the compendium.
    pub(super) fn on_kill_loot(
        &mut self,
        s: &mut Session,
        pos: V2,
        kind: Option<&str>,
        enemy_level: u16,
        elite: bool,
    ) {
        Self::kill_quickens(s);
        // (Without a kind it is a reward, of an event or a trial: whoever happens to stand beside us
        // was not beaten, drops nothing and gets no mark in the bestiary.)
        let ctx = Self::kill_ctx(s, kind, elite);
        let level = self.character.combat_level();
        let mut drops = roll_kill_in(&mut s.rng, enemy_level, level, &ctx);
        // Gleaning (and other trees): extra materials, gear, gems.
        crate::logic::loot::find_bonus(&mut s.rng, &mut drops, &s.kit.relics, &ctx, enemy_level);
        // Relics / Lorestones / movement unlocks from elites and bosses.
        let boss = ctx.kind.is_some_and(|k| {
            crate::logic::enemy_ai::catalog()
                .kinds
                .iter()
                .any(|d| d.key == k && d.is_boss())
        });
        let source = if boss {
            Some(crate::logic::kit::drops::KitSource::Boss)
        } else if elite {
            Some(crate::logic::kit::drops::KitSource::Elite)
        } else {
            None
        };
        if let Some(src) = source {
            for it in crate::logic::kit::drops::roll_kit_drops(&mut s.rng, level, src) {
                godot_print!("[loot] kit drop {} from {src:?}", it.display_name());
                drops.push(Drop::Item(it));
            }
        }
        // Recipe notes (professions).
        self.prof_kill_drops(s, &mut drops, elite || boss);
        let from = match (boss, elite) {
            (true, _) => crate::logic::charts::loot::Source::Boss,
            (_, true) => crate::logic::charts::loot::Source::Elite,
            _ => crate::logic::charts::loot::Source::Kill,
        };
        self.charts_found(s, from, &mut drops);
        self.spawn_drops(s, pos, drops, POP_DELAY);
        self.kill_counted(s, ctx.kind);
    }

    /// Shrike Talon and its like: a kill quickens you.
    pub(super) fn kill_quickens(s: &mut Session) {
        if s.kit.relics.kill_haste > 0
            && let Some(d) =
                crate::logic::kit::kit().status_by_kind(crate::logic::kit::data::StatusKind::Haste)
        {
            let secs = s.kit.relics.kill_haste as f32 / 10.0;
            s.kit.status.apply(d, secs, 0, false);
        }
    }

    /// A kill in the account's books, and what any kill may leave behind (cosmetics, companions).
    pub(super) fn kill_counted(&mut self, s: &mut Session, kind: Option<&str>) {
        let before = kind.map(|k| crate::logic::bestiary::step_of(k, &self.acct().compendium));
        self.econ_kill(kind);
        if let (Some(k), Some(b)) = (kind, before) {
            self.book_grew(s, k, b);
        }
        self.cosmetic_kill_drop(s);
        self.companion_kill_drop(s, kind);
    }

    /// Loot for a chest opened at `pos` (wired to the zone props' `chest_opened` hook).
    pub(super) fn chest_loot(&mut self, s: &mut Session, pos: V2) {
        let level = self.character.combat_level();
        let mut drops = roll_chest(&mut s.rng, level);
        crate::logic::loot::chest_bonus(&mut s.rng, &mut drops, &s.kit.relics, level);
        let chest_xp = crate::logic::skills::skills().xp.chest;
        self.skills_flat(s, crate::logic::skills::xp::ids::GLEANING, chest_xp);
        for it in crate::logic::kit::drops::roll_kit_drops(
            &mut s.rng,
            level,
            crate::logic::kit::drops::KitSource::Chest,
        ) {
            godot_print!("[loot] kit drop {} from a chest", it.display_name());
            drops.push(Drop::Item(it));
        }
        self.charts_found(s, crate::logic::charts::loot::Source::Chest, &mut drops);
        self.spawn_drops(s, pos, drops, POP_DELAY);
        crate::nodes::audio::play_at(crate::logic::audio::ev::CHEST, pos);
        s.toast("Opened a treasure chest!");
        self.econ_chest();
    }

    /// Quick-use: drinks the smallest healing potion. Returns true if one was drunk.
    pub(super) fn quick_potion(&mut self, s: &mut Session) -> bool {
        if s.duel_forbids("No tonics") {
            return false;
        }
        if s.rpg.potion_cd > 0.0 || !s.player.bind().alive() {
            return false;
        }
        let Some(slot) = self.character.quick_potion_slot() else {
            s.rpg.hud.push("No tonics left", theme::bad());
            return false;
        };
        self.use_bag_item(s, slot)
    }

    /// Uses (drinks) the bag item at `slot`, applying its effect. Shares the potion cooldown.
    pub(super) fn use_bag_item(&mut self, s: &mut Session, slot: usize) -> bool {
        if s.duel_forbids("Nothing from the bag") {
            return false;
        }
        if s.rpg.potion_cd > 0.0 {
            s.rpg.hud.push("Potion on cooldown", theme::dim());
            return false;
        }
        let name = self
            .character
            .bag
            .get(slot)
            .map(Item::display_name)
            .unwrap_or_default();
        let fine = self
            .character
            .bag
            .get(slot)
            .is_some_and(|it| it.rarity > Rarity::Common);
        let used = self.character.bag.get(slot).cloned();
        let Some(effect) = self.character.use_item(slot) else {
            return false;
        };
        self.dev_put_back(slot, used);
        match effect {
            PotionEffect::Heal(pct) => {
                // Tending: tonics heal more.
                let pct = pct * (100 + s.kit.relics.potion_heal_pct.max(0)) / 100;
                let mut p = s.player.bind_mut();
                let amount = (p.max_hp * pct / 100).max(1);
                p.hp = (p.hp + amount).min(p.max_hp);
                let feet = p.feet();
                drop(p);
                self.named_drank(s, pct);
                crate::nodes::audio::play(crate::logic::audio::ev::HEAL);
                s.combat.fx.bind_mut().sparkle(feet);
                s.skills.trainer.healed(pct as f32, false);
                s.quests.push(crate::logic::quests::QuestEvent::Action(
                    crate::logic::quests::data::Action::Heal,
                ));
                s.rpg
                    .hud
                    .push(&format!("{name}: +{amount} HP"), theme::good());
            }
            PotionEffect::Fury { pct, secs } => {
                s.rpg.fury = secs;
                s.rpg.fury_pct = pct;
                s.rpg
                    .hud
                    .push(&format!("{name}: +{pct}% Attack"), theme::COL_ACCENT);
            }
            // Meals, coatings, bombs, recipe notes (`game/professions.rs`); no potion cooldown.
            PotionEffect::Prof(id) => {
                return self.prof_use(s, id, fine);
            }
        }
        s.rpg.potion_cd = POTION_COOLDOWN;
        true
    }

    /// Death penalty: lose a share of coins, dropped where you fell (recoverable).
    /// (Not in a world darker than one is ready for, docs/DUSK.md.)
    pub(super) fn on_player_died(&mut self, s: &mut Session) {
        if s.giant.here() || s.haul.here() {
            self.save_character_soon();
            return;
        }
        if self.dusk_spares() {
            godot_print!("[dusk] a fall costs nothing here");
            self.save_character_soon();
            return;
        }
        let lost = self.character.apply_death_penalty();
        if lost > 0 {
            let pos = s.player.bind().feet();
            self.spawn_drops(s, pos, vec![Drop::Coins(lost)], DROPPED_DELAY);
            let zone = s.zone.zone_id.clone();
            let waits = !Self::is_room(&zone);
            if waits {
                self.character.coins_fell(&zone, pos, lost);
            }
            if let Some(p) = s.rpg.pickups.last_mut() {
                (p.lost, p.fallen) = (true, waits);
            }
            s.rpg.hud.push(
                &format!("Dropped {} where you fell", econ::coins(lost)),
                theme::bad(),
            );
        }
        self.save_character_soon();
    }

    /// We leave the area, whichever way: the loot we left lying comes along into the bag. Returns what to
    /// say about it. The caller saves. (It was nowhere but on the floor of this session, so if the
    /// game dies before that save it is gone, and never there twice.)
    pub(super) fn bring_along(&mut self, s: &mut Session) -> Option<String> {
        let left = s.rpg.take_left();
        if left.is_empty() {
            return None;
        }
        let pct = 100 + s.kit.relics.coin_pct.max(0) as u32;
        let b = crate::logic::pickups::bring_along(&mut self.character, left, pct);
        for def in &b.kinds {
            self.account().compendium.see_item(*def);
        }
        let x = &crate::logic::skills::skills().xp;
        let xp = b.coins as f32 / x.coins_per_xp.max(1.0) + x.material * b.materials as f32;
        s.own_trainer().gleaned(xp);
        // (Before we tell the server that we go: who stays behind hears it, too.)
        for (rarity, name) in b.finds.clone() {
            godot_print!("[loot] friends hear of {name}");
            s.send(ClientMsg::Event(GameEvent::LootFound { rarity, name }));
        }
        let text = b.text()?;
        godot_print!(
            "[loot] {text} (from {}), now {} coins",
            s.zone.zone_id,
            self.character.coins
        );
        Some(text)
    }

    /// [`Self::bring_along`] when the session ends: nobody is there to read it any more.
    pub(super) fn bring_along_at_end(&mut self, s: &mut Session) {
        if self.bring_along(s).is_some() {
            for (skill, n) in s.skills.trainer.drain() {
                self.character.add_skill_xp(&skill, n);
            }
        }
    }

    /// Lost coins come back as they were lost; everything else is found.
    fn pick_up(&mut self, s: &mut Session, p: &Pickup) -> bool {
        let Drop::Coins(n) = &p.drop else {
            return self.collect(s, &p.drop);
        };
        if !p.fallen {
            return self.collect(s, &p.drop);
        }
        let zone = s.zone.zone_id.clone();
        self.character.fetch_fallen(&zone, *n);
        crate::nodes::audio::play(crate::logic::audio::ev::COIN);
        let text = format!("{} you had lost are yours again", econ::coins(*n));
        s.rpg.hud.push(&text, theme::COL_COIN);
        godot_print!("[loot] {text}, now {}", self.character.coins);
        true
    }

    pub(super) fn collect(&mut self, s: &mut Session, drop: &Drop) -> bool {
        match drop {
            Drop::Coins(n) => {
                // Relic: more coins.
                let more = 100 + s.kit.relics.coin_pct.max(0) as u32;
                let n = &crate::logic::balance::percent(*n, more);
                self.character.earn(*n);
                let per = crate::logic::skills::skills().xp.coins_per_xp.max(1.0);
                s.own_trainer().gleaned(*n as f32 / per);
                crate::nodes::audio::play(crate::logic::audio::ev::COIN);
                s.rpg
                    .hud
                    .push(&format!("+{}", econ::coins(*n)), theme::COL_COIN);
                godot_print!("[loot] +{n} coins, now {}", self.character.coins);
                true
            }
            Drop::Item(item) => {
                let label = item.label();
                let rarity = item.rarity;
                match self.character.add_item(item.clone()) {
                    Ok(()) => {
                        self.account().compendium.see_item(item.def);
                        if item
                            .def()
                            .is_some_and(|d| d.kind == crate::logic::items::ItemKind::Material)
                        {
                            let x = crate::logic::skills::skills().xp.material;
                            s.own_trainer().gleaned(x * f32::from(item.count));
                        }
                        crate::nodes::audio::play(if rarity >= Rarity::Rare {
                            crate::logic::audio::ev::RARE_ITEM
                        } else {
                            crate::logic::audio::ev::ITEM
                        });
                        s.rpg.hud.push(
                            &crate::logic::items::in_words(label.clone(), rarity),
                            theme::rarity_color(rarity),
                        );
                        godot_print!("[loot] picked up {label} ({rarity:?})");
                        if crate::logic::pickups::worth_telling(rarity) {
                            s.send(ClientMsg::Event(GameEvent::LootFound {
                                rarity,
                                name: item.display_name(),
                            }));
                        }
                        true
                    }
                    // (Nothing this version knows.)
                    Err(_) => false,
                }
            }
        }
    }

    /// Per-tick RPG update: timers, hotkeys, pickups, HUD.
    pub(super) fn rpg_tick(&mut self, s: &mut Session, dt: f32, accept_input: bool) {
        let r = &mut s.rpg;
        r.t += dt;
        r.potion_cd = (r.potion_cd - dt).max(0.0);
        r.fury = (r.fury - dt).max(0.0);

        let alive = s.player.bind().alive();
        let feet = s.player.bind().feet();
        let bot = self.opts.bot;

        // (With the ability modifier its button casts.)
        if accept_input && !bot && crate::nodes::hands::just_pressed("use_potion") {
            self.quick_potion(s);
        }

        let prompt = s
            .quests
            .prompt
            .clone()
            .or_else(|| s.zone.prompt.map(str::to_owned))
            .or_else(|| s.lodging.prompt.clone())
            .or_else(|| s.coop.prompt.clone())
            .or_else(|| s.companions.prompt.clone())
            .or_else(|| Self::gate_prompt(s, feet));

        // Pickups.
        let target = alive.then(|| V2::new(feet.x, feet.y - 12.0));
        let mut pickups = std::mem::take(&mut s.rpg.pickups);
        let mut kept = Vec::with_capacity(pickups.len());
        let mut changed = false;
        let magnet = crate::logic::pickups::MAGNET_RADIUS
            * (100 + s.kit.relics.magnet_pct.max(0)) as f32
            / 100.0;
        for mut p in pickups.drain(..) {
            p.body.magnet = magnet;
            let hit = p.body.step(dt, &s.level.solids, &s.level.platforms, target);
            if hit && self.pick_up(s, &p) {
                let mut fx = s.combat.fx.bind_mut();
                fx.play("pickup_sparkle", "", p.body.pos - V2::new(0.0, 6.0), 1.0);
                drop(fx);
                p.node.queue_free();
                changed = true;
                continue;
            }
            if hit {
                // Couldn't take it: bounce it away and wait.
                p.body.delay = DROPPED_DELAY;
                p.body.magnetised = false;
                p.body.vel = V2::new(if p.body.pos.x < feet.x { -80.0 } else { 80.0 }, -120.0);
            }
            if p.body.pos.y > s.level.pixel_size().y + 64.0 {
                p.node.queue_free();
                if !p.lost {
                    s.rpg.below.push(p.drop);
                }
                continue;
            }
            p.node.set_position(gv(p.body.pos).round());
            p.look.advance(dt, p.body.age, p.body.grounded);
            kept.push(p);
        }
        s.rpg.pickups = kept;
        if changed {
            self.save_character_soon();
        }

        self.econ_tick(s, dt);
        self.bestiary_tick(s, dt);
        self.photo_tick(s, dt);
        let data = self.hud_data(s, prompt);
        s.rpg.hud.update(&data, dt);
        if s.rpg.hud.has_prompt() {
            use crate::logic::math::Rect;
            let mut near = vec![s.player.bind().hurtbox()];
            if let Some(c) = s.player.bind().companion() {
                near.push(Rect::from_feet(c.bind().feet(), 20.0, 20.0));
            }
            // (Mirrored sprites and hats: a little more than a body.)
            near.extend(
                s.quests
                    .light_spots()
                    .map(|p| Rect::from_feet(p, 24.0, 44.0)),
            );
            let near: Vec<_> = near
                .into_iter()
                .filter_map(crate::nodes::display::on_ui)
                .map(|r| (r.pos.x, r.pos.y, r.size.x, r.size.y))
                .collect();
            s.rpg.hud.place_prompt(&near, !s.enc.hud.shown());
        }
    }

    /// Before a shut gate: what it waits for.
    fn gate_prompt(s: &Session, feet: V2) -> Option<String> {
        use crate::logic::zone::{GateTrigger, room_cleared};
        let (at, trigger) = s.zone.props.as_ref()?.shut_gate_at(feet)?;
        let keeps = |id: &coop_protocol::EntityId, e: &Gd<crate::nodes::enemy::EnemyNode>| {
            let e = e.bind();
            let b = e.brain();
            let counts = e.alive() && !b.summon_only && !coop_sim::minis::optional(id.0, b.def);
            counts
                && match trigger {
                    GateTrigger::Room(n) | GateTrigger::RoomLatch(n) => {
                        room_cleared(at, *n, &[(b.home, false)])
                    }
                    _ => true,
                }
        };
        let left: Vec<_> = s.enemies.iter().filter(|(id, e)| keeps(id, e)).collect();
        let boss = left.iter().map(|(_, e)| e.bind()).find(|e| e.is_boss());
        let boss = boss.map(|e| e.brain().def.name.clone());
        crate::logic::interact::gate_words(trigger, left.len(), boss.as_deref())
    }

    fn hud_data(&self, s: &Session, prompt: Option<String>) -> HudData {
        let c: &Character = &self.character;
        let p = s.player.bind();
        HudData {
            name: c.name.clone(),
            title: c.title_text().map(str::to_owned),
            zone: s.zone.zone().name.clone(),
            net: self.net_line(s),
            hp: p.hp,
            max_hp: p.max_hp,
            level: crate::logic::social::shown_level(c),
            progress: crate::logic::social::shown_progress(c, &s.skills.strip),
            coins: c.coins,
            potions: c.healing_potions(),
            potion_cd: s.rpg.potion_cd / POTION_COOLDOWN,
            points: c.skills.unspent_total().min(u32::from(u16::MAX)) as u16,
            fury: s.rpg.fury,
            duel: s.coop.duel.live().map(|d| (d.light, d.rules.hits)),
            prompt,
        }
    }
}
