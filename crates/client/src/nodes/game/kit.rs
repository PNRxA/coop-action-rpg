//! The kit in a play session: Kindle and Hearthmend, the ability bar, weapon-class specials,
//! relic effects and status effects on players and enemies. A child module of `game` (like
//! `combat.rs`); the session tick calls the `kit_*` hooks.
//!
//! Network model (docs/ARCHITECTURE.md, "Abilities, relics and statuses"):
//! - a cast is announced with `AbilityCast` (telegraph, then everyone replays the effect
//!   cosmetically); only the caster's client detects its hits, which go through the normal
//!   enemy-hit path (`EntityHit` / `EntityHitStatus` → authority → `HitResolved`);
//! - statuses on enemies live on the zone's authority (`EntityState::status` mask for others);
//!   damage over time is applied by the authority as its own hits;
//! - support abilities are victim-authoritative: `SupportPulse` → each player in range heals /
//!   buffs themselves → `PlayerHealed`; statuses on players are replicated in
//!   `PlayerState::status`;
//! - the lure's decoy is honoured by whichever client simulates the enemies.

use std::collections::BTreeMap;

use coop_protocol::{ClientMsg, EntityId, EquipSlot, GameEvent, PlayerId};
use godot::classes::{CanvasLayer, Node2D};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::assist::{self, DotPart, Harm};
use crate::logic::audio::ev;
use crate::logic::coop::HitStatus;
use crate::logic::kit::ability::{
    self, Area, CastEffects, Caster, Cooldowns, Decoy, HitInfo, MEND_NUM, SLOTS, SPECIAL_NUM_BASE,
    Shot, StatusApply, WAVE_NUM,
};
use crate::logic::kit::data::{AbilityDef, AbilityKind, StatusKind, kit};
use crate::logic::kit::kindle::{HitKind, Kindle, Mend, MendStart, hit_gain, mend_heal};
use crate::logic::kit::relic::RelicBonuses;
use crate::logic::kit::status::{StatusSet, mask_statuses, on_players};
use crate::logic::math::V2;
use crate::logic::movement::{AttackDir, MoveInput};
use crate::logic::named::fight::sign;
use crate::logic::stats::{Stat, WeaponClass};
use crate::nodes::ability_hud::{AbilityHud, AbilityView};
use crate::nodes::audio;
use crate::nodes::hands;
use crate::nodes::kit_fx::{self, FxArea, FxRing, FxShot, KitFrame, KitFx};
use crate::nodes::player::TickOut;

const ABILITY_ACTIONS: [&str; SLOTS] = ["ability_1", "ability_2", "ability_3"];
/// Status wire id meaning "none" in `SupportPulse`.
const NO_STATUS: u8 = 255;
/// Seconds without being hurt / fighting before relic regeneration starts.
const REGEN_DELAY: f32 = 4.0;

struct LiveShot {
    shot: Shot,
    mine: bool,
    /// A returning blade (it doesn't ring like a bolt).
    blade: bool,
    /// Its effect sheet (`nodes/kit_fx.rs`).
    art: &'static str,
    /// The friend whose it is: a returning one goes back to them.
    by: Option<PlayerId>,
}

struct LiveArea {
    area: Area,
    mine: bool,
    facing: f32,
    /// Its effect sheets, and how long they play at least.
    art: &'static [&'static str],
    art_secs: f32,
}

impl LiveArea {
    fn new(area: Area, mine: bool, facing: f32, id: &str) -> Self {
        let art = kit_fx::art_of(id);
        Self {
            area,
            mine,
            facing,
            art,
            art_secs: kit_fx::art_secs(art),
        }
    }
}

struct LiveDecoy {
    owner: PlayerId,
    decoy: Decoy,
    mine: bool,
    ability: u8,
}

#[derive(Clone, Copy)]
enum Anchor {
    Me,
    Remote(PlayerId),
    At(V2),
}

struct Ring {
    at: Anchor,
    t: f32,
    total: f32,
    color: Color,
    art: &'static str,
}

impl Ring {
    /// Light drawn in around the caster during a wind-up, in the ability's colour.
    fn cast(at: Anchor, secs: f32, num: u8) -> Self {
        Self {
            at,
            t: 0.0,
            total: secs,
            color: ability_color(num),
            art: "cast_gather",
        }
    }

    /// The wave of a pulse or a chime going out from the caster's feet.
    fn wave(feet: V2, id: &str) -> Option<Self> {
        Some(Self {
            at: Anchor::At(feet + V2::new(0.0, -12.0)),
            t: 0.0,
            total: 0.6,
            color: Color::WHITE,
            art: kit_fx::art_of(id).first()?,
        })
    }
}

/// A cast between its telegraph and its effect.
struct Pending {
    /// `None` = our own cast.
    who: Option<PlayerId>,
    num: u8,
    t: f32,
    pos: V2,
    dir: f32,
}

/// Casts of one player's shown at once. One after another is what anybody does; many come together
/// only when this game stood still for a while.
const CASTS_OF_ONE: usize = 64;

fn room_to_cast(pending: &[Pending], who: PlayerId) -> bool {
    pending.iter().filter(|p| p.who == Some(who)).count() < CASTS_OF_ONE
}

/// A hit on our character after shells, the assist options and relics.
pub(super) struct Hit {
    pub amount: i32,
    /// Before the assist options.
    pub after_shell: i32,
    /// An assist option took part of it.
    pub eased: bool,
    /// It costs nothing at all (hazards at 0%).
    pub free: bool,
}

/// Per-session kit state.
pub(super) struct KitSession {
    pub kindle: Kindle,
    pub mend: Mend,
    pub cds: Cooldowns,
    /// The local player's statuses.
    pub status: StatusSet,
    /// What lit the burn on us, and the part of a tick below 1 HP (assist options).
    burn_from: Harm,
    dot_part: DotPart,
    pub relics: RelicBonuses,
    pub caster: Caster,
    shots: Vec<LiveShot>,
    areas: Vec<LiveArea>,
    decoys: Vec<LiveDecoy>,
    rings: Vec<Ring>,
    pending: Vec<Pending>,
    /// Slam waiting for the plunge to land.
    plunge_area: Option<Area>,
    /// The kindle meter was full last tick (for the "full" chime).
    kindle_was_full: bool,
    fx: Gd<KitFx>,
    /// Areas, rings and channels: behind the characters.
    fx_back: Gd<KitFx>,
    hud: AbilityHud,
    shield_t: f32,
    cheat_cd: f32,
    regen_acc: f32,
    last_hurt_t: f32,
    /// Remote Hearthmend channels: progress per player.
    remote_mend: BTreeMap<PlayerId, (f32, f32)>,
    remote_masks: BTreeMap<PlayerId, u16>,
    enemy_masks: BTreeMap<EntityId, u16>,
    my_mask: u16,
    setup_done: bool,
    hurt_self_done: bool,
    bot_t: f32,
    bot_slot: usize,
    /// Kit bot: holding attack to charge a heavy swing (seconds left) and its cooldown.
    bot_charge: f32,
    bot_charge_cd: f32,
    pub casts: u32,
    /// What named gear shows this tick (`game/named.rs`).
    pub loose: Vec<kit_fx::Loose>,
    time: f32,
}

/// What a duel uses up, as it was before (`game/duel.rs`).
pub(super) struct KitNote {
    kindle: Kindle,
    cds: Cooldowns,
    status: StatusSet,
    burn_from: Harm,
    dot_part: DotPart,
    shield_t: f32,
    cheat_cd: f32,
    regen_acc: f32,
}

impl KitSession {
    pub(super) fn note(&self) -> KitNote {
        KitNote {
            kindle: self.kindle,
            cds: self.cds.clone(),
            status: self.status.clone(),
            burn_from: self.burn_from,
            dot_part: self.dot_part,
            shield_t: self.shield_t,
            cheat_cd: self.cheat_cd,
            regen_acc: self.regen_acc,
        }
    }

    pub(super) fn put_back(&mut self, n: KitNote) {
        // What the world did to us meanwhile stays (a duel's blows bring no ailments).
        let bad = |k: StatusKind| {
            use StatusKind::{Burn, Chill, Poison, Stagger};
            matches!(k, Burn | Chill | Poison | Stagger)
        };
        let real: Vec<_> = self
            .status
            .iter()
            .filter(|s| bad(s.kind))
            .copied()
            .collect();
        let burn_from = self.burn_from;
        self.duel_fresh();
        // (No chime for a kindle that was full before.)
        self.kindle_was_full = true;
        (self.kindle, self.cds, self.status) = (n.kindle, n.cds, n.status);
        (self.burn_from, self.dot_part) = (n.burn_from, n.dot_part);
        for r in real {
            if r.kind == StatusKind::Burn {
                self.burn_from = burn_from;
            }
            self.status.apply_num(r.num, r.secs, r.power, false);
        }
        (self.shield_t, self.cheat_cd, self.regen_acc) = (n.shield_t, n.cheat_cd, n.regen_acc);
    }

    /// A round of a duel begins: a full kindle, every ability ready, nothing of ours about.
    pub(super) fn duel_fresh(&mut self) {
        self.kindle.cur = self.kindle.max;
        self.kindle_was_full = true;
        self.cds = Cooldowns::default();
        self.status.clear();
        self.mend.interrupt();
        self.shots.retain(|s| !s.mine);
        self.areas.retain(|a| !a.mine);
        self.decoys.retain(|d| !d.mine);
        self.pending.retain(|p| p.who.is_some());
        self.plunge_area = None;
    }

    /// An area of ours made elsewhere (named gear).
    pub(super) fn add_area(&mut self, a: Area, facing: f32) {
        let id = art_id(a.hit.source);
        self.areas.push(LiveArea::new(a, true, facing, id));
    }

    /// A shot of ours, or of friend `by` to look at.
    pub(super) fn add_shot(&mut self, shot: Shot, by: Option<PlayerId>) {
        let Some(art) = kit_fx::art_of(art_id(shot.hit.source)).first() else {
            return;
        };
        self.shots.push(LiveShot {
            shot,
            mine: by.is_none(),
            blade: true,
            art,
            by,
        });
    }

    pub(super) fn friends_shots(&self) -> usize {
        self.shots.iter().filter(|s| !s.mine).count()
    }

    pub(super) fn add_decoy(&mut self, owner: PlayerId, decoy: Decoy, ability: u8) {
        self.decoys.push(LiveDecoy {
            owner,
            decoy,
            // (It bursts for nobody.)
            mine: false,
            ability,
        });
    }

    pub(super) fn has_decoy(&self, owner: PlayerId, ability: u8) -> bool {
        self.decoys
            .iter()
            .any(|d| d.owner == owner && d.ability == ability)
    }

    pub(super) fn new(world_root: &mut Gd<Node2D>, layer: &mut Gd<CanvasLayer>) -> Self {
        let mut fx = KitFx::new_alloc();
        fx.set_name("KitFx");
        world_root.add_child(&fx);
        let mut fx_back = KitFx::new_alloc();
        fx_back.set_name("KitFxBack");
        fx_back.bind_mut().back = true;
        world_root.add_child(&fx_back);
        let cat = kit();
        Self {
            kindle: Kindle::new(cat.kindle.max),
            mend: Mend::default(),
            cds: Cooldowns::default(),
            status: StatusSet::default(),
            burn_from: Harm::default(),
            dot_part: DotPart::default(),
            relics: RelicBonuses::default(),
            caster: Caster {
                attack: 1,
                max_hp: 1,
                defence: 0,
                dash_pct: 0,
            },
            shots: Vec::new(),
            areas: Vec::new(),
            decoys: Vec::new(),
            rings: Vec::new(),
            pending: Vec::new(),
            plunge_area: None,
            kindle_was_full: false,
            fx,
            fx_back,
            hud: AbilityHud::new(layer),
            shield_t: 0.0,
            cheat_cd: 0.0,
            regen_acc: 0.0,
            last_hurt_t: -100.0,
            remote_mend: BTreeMap::new(),
            remote_masks: BTreeMap::new(),
            enemy_masks: BTreeMap::new(),
            my_mask: 0,
            setup_done: false,
            hurt_self_done: false,
            bot_t: 1.0,
            bot_slot: 0,
            bot_charge: 0.0,
            bot_charge_cd: 1.0,
            casts: 0,
            loose: Vec::new(),
            time: 0.0,
        }
    }

    pub(super) fn free(&mut self) {
        self.hud.free();
        self.fx.queue_free();
        self.fx_back.queue_free();
    }

    /// Decoys that pull enemies (any player's), for the enemy simulation.
    pub(super) fn decoys(&self) -> Vec<Decoy> {
        self.decoys.iter().map(|d| d.decoy).collect()
    }
}

/// Colour of an ability's wind-up.
fn ability_color(num: u8) -> Color {
    let rgb = match kit().ability_by_num(num).map(|a| a.kind) {
        Some(AbilityKind::Bolt) => (255, 140, 60),
        Some(AbilityKind::Slam) => (150, 200, 90),
        Some(AbilityKind::Blink) => (190, 240, 255),
        Some(AbilityKind::Spin) => (235, 235, 255),
        Some(AbilityKind::Guard) => (200, 165, 110),
        Some(AbilityKind::Pulse) => (255, 230, 150),
        Some(AbilityKind::Boomerang) => (210, 220, 240),
        Some(AbilityKind::Lure) => (255, 214, 110),
        Some(AbilityKind::Hymn) => (255, 220, 90),
        Some(AbilityKind::Nova) => (150, 215, 255),
        Some(AbilityKind::Cloud) => (140, 220, 80),
        None if num == WAVE_NUM => (255, 245, 200),
        None => (255, 225, 160),
    };
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, 255)
}

fn ability_name(num: u8) -> String {
    if num == MEND_NUM {
        return kit().mend.name.clone();
    }
    if num == WAVE_NUM {
        return "Brimming wave".to_owned();
    }
    if sign::is(num) {
        return sign::name(num).to_owned();
    }
    if num >= SPECIAL_NUM_BASE {
        return weapon_class_of(num - SPECIAL_NUM_BASE)
            .map_or_else(|| "special".to_owned(), |c| kit().special(c).name.clone());
    }
    kit()
        .ability_by_num(num)
        .map_or_else(|| format!("ability {num}"), |a| a.name.clone())
}

fn weapon_class_of(i: u8) -> Option<WeaponClass> {
    WeaponClass::ALL.get(usize::from(i)).copied()
}

/// The name an ability, class special or relic wave has in the effect tables.
fn art_id(num: u8) -> &'static str {
    if num == WAVE_NUM {
        return "wave";
    }
    if sign::is(num) {
        return sign::art(num);
    }
    if num >= SPECIAL_NUM_BASE {
        return weapon_class_of(num - SPECIAL_NUM_BASE).map_or("", WeaponClass::name);
    }
    kit().ability_by_num(num).map_or("", |a| a.id.as_str())
}

fn add_effects(k: &mut KitSession, e: CastEffects, mine: bool, num: u8, facing: f32) {
    let kind = kit().ability_by_num(num).map(|a| a.kind);
    let id = art_id(num);
    if let Some(art) = kit_fx::art_of(id).first() {
        for shot in e.shots {
            k.shots.push(LiveShot {
                shot,
                mine,
                blade: kind == Some(AbilityKind::Boomerang),
                art,
                by: None,
            });
        }
    }
    for area in e.areas {
        k.areas.push(LiveArea::new(area, mine, facing, id));
    }
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Character → kit
    // -----------------------------------------------------------------------------------------

    /// Re-derives everything the kit takes from the character (relics, stats, unlocks) and
    /// pushes it to the controller. Called whenever the character changes.
    pub(super) fn kit_refresh(&self, s: &mut Session) {
        let c = &self.character;
        let p = self.combat_now(s);
        let even = s.coop.duel.even();
        // Relics and bought skill-tree nodes, one aggregate (`Character::bonuses`).
        let relics = if even {
            Default::default()
        } else {
            c.bonuses()
        };
        let stats = c.stats();
        s.kit.caster = Caster {
            attack: p.attack,
            max_hp: p.max_hp,
            defence: p.defence,
            dash_pct: if even {
                0
            } else {
                stats.get(Stat::DashCooldown)
            },
        };
        s.kit
            .kindle
            .set_max(kit().kindle.max + relics.max_kindle as f32);
        let mv = &kit().movement;
        let combo = p.weapon.combo;
        let (double, wall) = (!even && c.has_double_jump(), !even && c.has_wall_jump());
        let mut pl = s.player.bind_mut();
        let ctl = pl.controller_mut();
        ctl.params.air_jumps = u8::from(double);
        ctl.params.air_jump_mul = mv.double_jump_pct / 100.0;
        ctl.params.wall_jump = wall;
        ctl.params.wall_jump_push = mv.wall_jump_push;
        ctl.params.air_dashes = (1 + relics.air_dashes).clamp(1, 3) as u8;
        ctl.params.invuln_time = 1.0 * (100 + relics.iframes_pct) as f32 / 100.0;
        ctl.params.combo_len = combo;
        ctl.refresh_air();
        drop(pl);
        // (Named gear sleeps through a duel.)
        let worn = if s.coop.duel.on() {
            Default::default()
        } else {
            c.named_worn()
        };
        s.ranged.retune(c.wielded(), &relics, &worn);
        s.magic.retune(c.wielded(), &relics);
        s.kit.relics = relics;
        self.named_refresh(s);
    }

    /// Test hooks (`--learn-all`, `--bar`, `--relics`), once per session.
    fn kit_setup(&mut self, s: &mut Session) {
        if s.kit.setup_done {
            return;
        }
        s.kit.setup_done = true;
        let learned = self.character.sync_kit();
        let o = self.opts.clone();
        if o.learn_all {
            for a in &kit().abilities {
                self.character.kit.learn(&a.id);
            }
            self.character.kit.moves.wall_jump = true;
            self.character.kit.moves.double_jump = true;
        }
        for (i, id) in o.bar.iter().enumerate().take(SLOTS) {
            self.character.kit.learn(id);
            self.character.kit.set_slot(i, Some(id));
        }
        for id in &o.relics {
            if let Some(r) = kit().relic_by_id(id) {
                let num = crate::logic::kit::RELIC_ITEM_BASE + r.num;
                if self.character.kit.relics.iter().any(|it| it.def == num) {
                    continue;
                }
                // The normal wearing rules (free slots, uniqueness, level) apply to the test
                // hook too: it used to push past the slot count. Extras go to the bag.
                let item = crate::logic::items::Item::new(num, 1);
                match crate::logic::kit::relic::can_wear(
                    &self.character.kit.relic_nums(),
                    r.num,
                    self.character.relic_slots(),
                    self.character.combat_level(),
                ) {
                    Ok(()) => self.character.kit.relics.push(item),
                    Err(e) => {
                        godot_print!(
                            "[ability] test hook: relic {id} not worn ({e:?}), to the bag"
                        );
                        let _ = self.character.bag.add(item);
                    }
                }
            }
        }
        if !learned.is_empty() {
            s.toast(format!("Learned {}", learned.join(", ")));
        }
        let bar: Vec<String> = (0..SLOTS)
            .map(|i| {
                self.character
                    .kit
                    .slot_def(i)
                    .map_or_else(|| "-".to_owned(), |d| d.name.clone())
            })
            .collect();
        let relics: Vec<String> = self
            .character
            .kit
            .relics
            .iter()
            .map(crate::logic::items::Item::display_name)
            .collect();
        godot_print!(
            "[ability] kit: bar=[{}] relics=[{}] wall_jump={} double_jump={}",
            bar.join(", "),
            relics.join(", "),
            self.character.has_wall_jump(),
            self.character.has_double_jump()
        );
        self.kit_refresh(s);
        self.save_character();
    }

    // -----------------------------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------------------------

    /// Ability / Hearthmend presses (or the kit bot).
    pub(super) fn kit_input(
        &mut self,
        s: &mut Session,
        mut input: MoveInput,
        dt: f32,
    ) -> MoveInput {
        self.kit_setup(s);
        if !s.combat.vitals.is_alive() || !s.player.bind().alive() {
            return input;
        }
        // Lantern Trials: the lantern's bearer casts nothing.
        if Self::trials_blocks_casts(s) {
            return input;
        }
        let mut casts: [bool; SLOTS] = [false; SLOTS];
        let mut mend = false;
        if self.opts.bot {
            if self.opts.kit_bot {
                let (c, m, idle) = self.kit_bot(s, dt);
                casts = c;
                mend = m;
                if idle {
                    input = MoveInput::default();
                } else {
                    // Now and then hold the swing to release a charged heavy (class special).
                    let me = s.player.bind().feet();
                    let near = s.enemies.values().any(|e| {
                        let e = e.bind();
                        e.alive() && (e.feet() - me).length() < 80.0
                    });
                    s.kit.bot_charge_cd -= dt;
                    if s.kit.bot_charge > 0.0 {
                        // Hold until the charge is complete, then let go (release = heavy).
                        s.kit.bot_charge -= dt;
                        input.attack_pressed = false;
                        if s.player.bind().controller().charged() {
                            s.kit.bot_charge = 0.0;
                        } else {
                            input.attack_held = true;
                        }
                    } else if s.kit.bot_charge_cd <= 0.0 && near {
                        s.kit.bot_charge = 2.0;
                        s.kit.bot_charge_cd = 2.5;
                        input.attack_held = true;
                        input.attack_pressed = false;
                    }
                }
            }
        } else if !self.menu_is_open()
            && !s.social.captures_input()
            && !s.lodging.captures_input()
            && !s.coop.captures_input()
            && !s.quests.dialogue_open()
            && !self.prof_busy(s)
        {
            // (Not while typing a chat line or picking an emote with the number row, in a
            // dialogue, or while a skill check has the buttons.)
            // (On a gamepad also with the ability modifier: `nodes/hands.rs`.)
            for (n, a) in ABILITY_ACTIONS.iter().enumerate() {
                casts[n] = hands::just_pressed(a);
            }
            mend = hands::just_pressed("mend");
        }
        for (slot, go) in casts.iter().enumerate() {
            if *go {
                self.kit_cast_slot(s, slot);
            }
        }
        if mend {
            self.kit_start_mend(s);
        }
        input
    }

    /// Starts the ability on bar slot `slot`: pays kindle, starts the cooldown and telegraph.
    pub(super) fn kit_cast_slot(&mut self, s: &mut Session, slot: usize) -> bool {
        let Some(def) = self.character.kit.slot_def(slot) else {
            return false;
        };
        let busy =
            s.player.bind().controller().busy() || s.kit.pending.iter().any(|p| p.who.is_none());
        if def.kind == AbilityKind::Pulse && s.duel_forbids("No mending") {
            return false;
        }
        let k = &mut s.kit;
        let (caster, relics) = (k.caster, k.relics.clone());
        if let Err(e) = ability::begin_cast(def, &caster, &relics, &mut k.kindle, &mut k.cds, busy)
        {
            if !self.opts.bot {
                audio::play(ev::UI_CANCEL);
            }
            if e == ability::CastError::Kindle && !self.opts.bot {
                s.toast(format!("{}: not enough kindle", def.name));
            }
            return false;
        }
        let (feet, facing) = {
            let p = s.player.bind();
            (p.feet(), f32::from(p.facing()))
        };
        s.kit.casts += 1;
        s.quests
            .push(crate::logic::quests::QuestEvent::Ability { id: def.id.clone() });
        // Emberlore: casting (by the kindle it cost).
        s.skills
            .trainer
            .ability_cast(ability::cost(def, &s.kit.relics));
        godot_print!(
            "[ability] cast {} (slot {}) kindle={:.0}",
            def.name,
            slot + 1,
            s.kit.kindle.cur
        );
        s.send(ClientMsg::Event(GameEvent::AbilityCast {
            ability: def.num,
            pos: feet.arr(),
            dir: [facing, 0.0],
            windup: def.windup,
        }));
        s.kit
            .rings
            .push(Ring::cast(Anchor::Me, def.windup.max(0.08), def.num));
        audio::play(ev::UI_CONFIRM);
        s.kit.pending.push(Pending {
            who: None,
            num: def.num,
            t: def.windup,
            pos: feet,
            dir: facing,
        });
        true
    }

    fn kit_start_mend(&mut self, s: &mut Session) {
        if s.duel_forbids("No mending") {
            return;
        }
        let (busy, on_floor) = {
            let p = s.player.bind();
            (p.controller().busy(), p.on_floor())
        };
        if busy || !on_floor || s.kit.mend.active() {
            return;
        }
        // Tending: cheaper / quicker Hearthmend.
        let mut tuned = kit().mend.clone();
        tuned.cost *= (100 - s.kit.relics.mend_cost_pct.clamp(0, 50)) as f32 / 100.0;
        tuned.channel *= (100 - s.kit.relics.mend_channel_pct.clamp(0, 50)) as f32 / 100.0;
        let t = &tuned;
        let k = &mut s.kit;
        match k.mend.start(&mut k.kindle, t) {
            MendStart::Started => {
                s.player.bind_mut().controller_mut().rooted = true;
                let feet = s.player.bind().feet();
                s.send(ClientMsg::Event(GameEvent::AbilityCast {
                    ability: MEND_NUM,
                    pos: feet.arr(),
                    dir: [0.0, 0.0],
                    windup: t.channel,
                }));
                audio::play(ev::UI_CONFIRM);
                godot_print!("[kindle] mend started kindle={:.0}", s.kit.kindle.cur);
            }
            MendStart::NotEnoughKindle if !self.opts.bot => {
                audio::play(ev::UI_CANCEL);
                s.toast(format!("{}: not enough kindle", t.name));
            }
            _ => {}
        }
    }

    /// Hearthmend broken (damage, stagger, death).
    pub(super) fn kit_break_mend(&mut self, s: &mut Session, why: &str) {
        if s.kit.mend.interrupt() {
            s.player.bind_mut().controller_mut().rooted = false;
            s.send(ClientMsg::Event(GameEvent::AbilityCancelled {
                ability: MEND_NUM,
            }));
            godot_print!("[kindle] mend interrupted ({why})");
        }
    }

    /// Scripted caster for tests: returns (slot presses, mend, stand still).
    fn kit_bot(&mut self, s: &mut Session, dt: f32) -> ([bool; SLOTS], bool, bool) {
        let mut casts = [false; SLOTS];
        s.kit.bot_t -= dt;
        let me = s.player.bind().feet();
        let (hp, max_hp) = {
            let p = s.player.bind();
            (p.hp, p.max_hp)
        };
        let fighting = self.opts.fight;
        let enemy_near = s.enemies.values().any(|e| {
            let e = e.bind();
            e.alive() && (e.feet() - me).length() < 90.0
        });
        let enemy_close = s.enemies.values().any(|e| {
            let e = e.bind();
            e.alive() && (e.feet() - me).length() < 48.0
        });
        // Mend when hurt and nothing is in our face.
        let mend = hp * 100 < max_hp * 70
            && s.kit.kindle.can_pay(kit().mend.cost)
            && !enemy_close
            && !s.kit.mend.active();
        if s.kit.bot_t <= 0.0 && !s.kit.mend.active() {
            // Support casts when an ally is around (or we are hurt); attacks near enemies.
            let ally_near = s
                .remotes
                .values()
                .any(|r| (r.bind().feet() - me).length() < 100.0);
            let ally_hurt = s.remotes.values().any(|r| {
                let r = r.bind();
                (r.feet() - me).length() < 100.0
                    && r.last_state()
                        .is_some_and(|st| st.hp > 0 && st.hp < st.max_hp)
            });
            for n in 0..SLOTS {
                let slot = (s.kit.bot_slot + n) % SLOTS;
                let Some(def) = self.character.kit.slot_def(slot) else {
                    continue;
                };
                let useful = match def.kind {
                    AbilityKind::Pulse => ally_hurt || hp < max_hp,
                    AbilityKind::Hymn => ally_near || enemy_near,
                    AbilityKind::Guard => enemy_near || ally_near || !fighting,
                    AbilityKind::Blink => enemy_near,
                    _ => enemy_near,
                };
                let cost = ability::cost(def, &s.kit.relics);
                if useful && s.kit.cds.ready(def.num) && s.kit.kindle.can_pay(cost) {
                    casts[slot] = true;
                    s.kit.bot_slot = slot + 1;
                    s.kit.bot_t = 0.9;
                    break;
                }
            }
        }
        (casts, mend, !fighting)
    }

    // -----------------------------------------------------------------------------------------
    // After the player's tick: swing hooks
    // -----------------------------------------------------------------------------------------

    /// Swing start (relic wave, class special), dashes (haste relic), plunge landings.
    pub(super) fn kit_after_player(&mut self, s: &mut Session, out: &TickOut) {
        let (feet, facing, hp, max_hp) = {
            let p = s.player.bind();
            (p.feet(), p.facing(), p.hp, p.max_hp)
        };
        // Soughing Gill: kindle while airborne.
        if s.kit.relics.airborne_kindle > 0
            && s.player.bind().airborne()
            && !s.player.bind().swimming()
            && s.player.bind().alive()
        {
            let dt = 1.0 / 60.0;
            s.kit.kindle.gain(s.kit.relics.airborne_kindle as f32 * dt);
        }
        if out.events.dashed && s.kit.relics.dash_haste > 0 {
            let secs = s.kit.relics.dash_haste as f32 / 10.0;
            if let Some(d) = kit().status_by_kind(StatusKind::Haste) {
                s.kit.status.apply(d, secs, 0, false);
            }
        }
        if out.events.plunge_landed
            && let Some(mut a) = s.kit.plunge_area.take()
        {
            a.center = feet + V2::new(0.0, -8.0);
            let num = a.hit.source;
            let area = LiveArea::new(a, true, f32::from(facing), art_id(num));
            s.kit.areas.push(area);
            let t = s.combat.tuning.shake.hit * 2.0;
            s.combat.camera.bind_mut().add_trauma(t);
            audio::play(ev::LAND);
        }
        let Some(dir) = out.events.attack else {
            return;
        };
        let d = match dir {
            AttackDir::Side => [facing, 0],
            AttackDir::Up => [0, -1],
            AttackDir::Down => [0, 1],
        };
        // Relic: slashes throw a wave at full health.
        if hp >= max_hp {
            Self::kit_throw_wave(s, feet, d);
        }
        let step = s.player.bind().controller().combo_step();
        if !out.events.heavy && self.character.combat().is_finisher(step) {
            self.named_finisher(s);
        }
        // Charged heavy: the weapon class's special.
        if out.events.heavy
            && let Some(class) = self.weapon_class()
        {
            let sp = kit().special(class);
            let (caster, relics) = (s.kit.caster, s.kit.relics.clone());
            let e = ability::special_effects(class, sp, &caster, &relics, feet, f32::from(facing));
            let num = SPECIAL_NUM_BASE + class as u8;
            if class == WeaponClass::Spear {
                s.player
                    .bind_mut()
                    .controller_mut()
                    .impulse(V2::new(f32::from(facing) * sp.speed, 0.0), sp.secs);
            }
            let any = !e.shots.is_empty() || !e.areas.is_empty();
            add_effects(&mut s.kit, e, true, num, f32::from(facing));
            godot_print!("[ability] special {}", sp.name);
            s.quests.push(crate::logic::quests::QuestEvent::Ability {
                id: "special".into(),
            });
            s.send(ClientMsg::Event(GameEvent::AbilityCast {
                ability: num,
                pos: feet.arr(),
                dir: [f32::from(facing), 0.0],
                windup: 0.0,
            }));
            if any {
                audio::play("class_special");
            }
        }
    }

    /// The full-health relic's wave, if worn (thrown by a slash or a shot).
    pub(super) fn kit_throw_wave(s: &mut Session, feet: V2, d: [i8; 2]) {
        if s.kit.relics.full_hp_wave <= 0 {
            return;
        }
        let shot = ability::full_hp_wave(s.kit.relics.full_hp_wave, feet, d);
        s.kit.shots.push(LiveShot {
            shot,
            mine: true,
            blade: false,
            art: "brim_wave",
            by: None,
        });
        s.send(ClientMsg::Event(GameEvent::AbilityCast {
            ability: WAVE_NUM,
            pos: feet.arr(),
            dir: [f32::from(d[0]), f32::from(d[1])],
            windup: 0.0,
        }));
    }

    pub(super) fn weapon_class(&self) -> Option<WeaponClass> {
        self.character
            .equipment
            .get(&EquipSlot::Weapon)
            .and_then(|w| w.def())
            .and_then(|d| d.weapon_class())
    }

    /// A melee hit of ours landed on an enemy: combo finisher, relic damage, kindle, relic
    /// on-hit statuses, crit heals, the dagger/scythe specials. Returns the final damage and
    /// knockback multiplier and the status to send with the hit.
    pub(super) fn kit_melee_hit(
        &mut self,
        s: &mut Session,
        damage: i32,
        crit: bool,
        dir: AttackDir,
        heavy: bool,
    ) -> (i32, f32, Option<HitStatus>) {
        let step = s.player.bind().controller().combo_step();
        let finisher = !heavy && self.character.combat().is_finisher(step);
        self.kit_blow(s, damage, crit, dir == AttackDir::Down, heavy, finisher)
    }

    /// What every weapon blow has in common, swung or shot: see [`Self::kit_melee_hit`].
    pub(super) fn kit_blow(
        &mut self,
        s: &mut Session,
        damage: i32,
        crit: bool,
        pogo: bool,
        heavy: bool,
        finisher: bool,
    ) -> (i32, f32, Option<HitStatus>) {
        self.kit_blow_worth(s, damage, crit, pogo, heavy, finisher, 1.0)
    }

    /// [`Self::kit_blow`] for one that is only `worth` part of a blow in kindle and relics'
    /// chances (burning ground bites often).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn kit_blow_worth(
        &mut self,
        s: &mut Session,
        damage: i32,
        crit: bool,
        pogo: bool,
        heavy: bool,
        finisher: bool,
        worth: f32,
    ) -> (i32, f32, Option<HitStatus>) {
        let p = self.character.combat();
        let (airborne, hp, max_hp, water, loose) = {
            let pl = s.player.bind();
            let c = pl.controller();
            let loose = c.swings(pl.velocity().y);
            (!pl.on_floor(), pl.hp, pl.max_hp, c.water, loose)
        };
        let mut damage = if finisher {
            (damage * p.weapon.finisher_pct / 100).max(1)
        } else {
            damage
        };
        let frac = hp as f32 / max_hp.max(1) as f32;
        let relics = s
            .kit
            .relics
            .damage_pct_in(airborne, frac, pogo, water, loose);
        damage = (damage * relics / 100).max(1);
        // An ally's battle aura (Kinship).
        damage = (damage * (100 + s.skills.aura_in.damage_pct) / 100).max(1);
        if pogo {
            s.quests.push(crate::logic::quests::QuestEvent::Action(
                crate::logic::quests::data::Action::Pogo,
            ));
            s.skills
                .trainer
                .acrobatics(crate::logic::skills::skills().xp.pogo);
        }
        // Kindle.
        let gain = hit_gain(
            &kit().kindle,
            HitKind {
                heavy,
                crit,
                pogo,
                ability: false,
            },
            s.kit.relics.kindle_on_hit_pct,
            s.kit.relics.pogo_kindle as f32,
        );
        s.kit.kindle.gain(gain * worth);
        // Crits heal (relic).
        if crit && s.kit.relics.crit_heal_pct > 0 {
            let amount = (max_hp * s.kit.relics.crit_heal_pct / 100).max(1);
            self.kit_heal_self(s, amount, None);
        }
        // Statuses: the dagger special, then relic chances.
        let mut status = None;
        if heavy && let Some(class) = self.weapon_class() {
            let (st, stacks, steal) = ability::special_hit_mods(
                class,
                kit().special(class),
                &s.kit.caster,
                &s.kit.relics,
            );
            if let Some(st) = st {
                status = Some(to_hit_status(st, stacks));
            }
            if steal > 0 {
                let amount = (damage * steal / 100).max(1);
                self.kit_heal_self(s, amount, None);
            }
        }
        if status.is_none() && (worth >= 1.0 || s.rng.chance((worth * 100.0) as u32)) {
            status = self.kit_roll_on_hit(s);
        }
        let knock = if finisher { 1.35 } else { 1.0 };
        if finisher {
            godot_print!("[combat] combo finisher dmg={damage}");
        }
        (damage, knock, status)
    }

    /// Relic on-hit status chances (burn, chill, poison), rolled in that order.
    fn kit_roll_on_hit(&self, s: &mut Session) -> Option<HitStatus> {
        let r = s.kit.relics.clone();
        let attack = s.kit.caster.attack;
        for (chance, kind, secs, pct) in [
            (r.on_hit_burn, StatusKind::Burn, 3.0, 15),
            (r.on_hit_chill, StatusKind::Chill, 3.0, 0),
            (r.on_hit_poison, StatusKind::Poison, 5.0, 10),
        ] {
            if chance > 0 && s.rng.chance(chance as u32) {
                let def = kit().status_by_kind(kind)?;
                let power = match kind {
                    StatusKind::Burn | StatusKind::Poison => (attack * pct / 100).max(1),
                    _ => 0,
                };
                return Some(HitStatus {
                    status: def.num,
                    secs: r.status_secs(secs),
                    power,
                    stacks: 1,
                });
            }
        }
        None
    }

    // -----------------------------------------------------------------------------------------
    // Per tick
    // -----------------------------------------------------------------------------------------

    pub(super) fn kit_tick(&mut self, s: &mut Session, dt: f32) {
        s.kit.time += dt;
        s.kit.cds.tick(dt);
        s.kit.cheat_cd = (s.kit.cheat_cd - dt).max(0.0);
        self.kit_test_hooks(s);
        self.kit_pending(s, dt);
        self.kit_mend_tick(s, dt);
        self.kit_effects(s, dt);
        self.kit_player_status(s, dt);
        if s.is_authority() {
            self.kit_enemy_status(s, dt);
        }
        self.kit_watch_remote(s);
        self.kit_draw(s, dt);
        self.kit_hud(s);
        // A soft chime when the kindle meter fills up (once per fill).
        let full = s.kit.kindle.cur + 1e-3 >= s.kit.kindle.max;
        if full && !s.kit.kindle_was_full && s.time > 1.0 {
            audio::play("kindle_full");
        }
        s.kit.kindle_was_full = full;
        // Party list: others see our Kindle (in 5% steps, so it doesn't defeat idle relay).
        let pct = ((s.kit.kindle.frac() * 20.0).round() * 5.0).clamp(0.0, 100.0) as u8;
        s.player.bind_mut().kindle_pct = pct;
    }

    fn kit_test_hooks(&mut self, s: &mut Session) {
        if self.opts.kindle_full {
            let m = s.kit.kindle.max;
            s.kit.kindle.gain(m);
        }
        if let Some(at) = self.opts.hurt_self
            && !s.kit.hurt_self_done
            && s.time >= at
        {
            s.kit.hurt_self_done = true;
            let mut p = s.player.bind_mut();
            p.hp = (p.max_hp * 40 / 100).max(1);
            let hp = p.hp;
            drop(p);
            godot_print!("[ability] test hook: dropped to {hp} HP");
        }
    }

    /// Telegraphs running out: effects go off (ours for real, others' cosmetically).
    fn kit_pending(&mut self, s: &mut Session, dt: f32) {
        let mut due = Vec::new();
        s.kit.pending.retain_mut(|p| {
            p.t -= dt;
            if p.t <= 0.0 {
                due.push((p.who, p.num, p.pos, p.dir));
                false
            } else {
                true
            }
        });
        for (who, num, pos, dir) in due {
            match who {
                None => self.kit_execute(s, num),
                Some(id) => self.kit_execute_remote(s, id, num, pos, dir),
            }
        }
    }

    /// Our cast goes off.
    fn kit_execute(&mut self, s: &mut Session, num: u8) {
        let Some(def) = kit().ability_by_num(num) else {
            return;
        };
        let (feet, facing, airborne) = {
            let p = s.player.bind();
            (p.feet(), f32::from(p.facing()), !p.on_floor())
        };
        let (caster, relics) = (s.kit.caster, s.kit.relics.clone());
        let mut e = ability::cast_effects(def, &caster, &relics, feet, facing, airborne);
        self.kit_cast_sound(def);
        s.magic.ability_cast();
        self.named_cast(s);
        if e.plunge {
            s.player.bind_mut().controller_mut().plunge(0.8);
            s.kit.plunge_area = e.areas.pop();
        }
        if def.kind == AbilityKind::Spin && airborne {
            let secs = f32::from(def.ticks) * def.interval + 0.1;
            s.player.bind_mut().controller_mut().hang(secs);
        }
        if let Some(off) = e.blink.take() {
            let moved = s.player.bind_mut().blink(off);
            s.player.bind_mut().controller_mut().ghost(e.iframes);
            let to = s.player.bind().feet();
            let mut fx = s.combat.fx.bind_mut();
            fx.play("ability_wisp_step", "leave", feet, facing);
            fx.play("ability_wisp_step", "arrive", to, facing);
            drop(fx);
            godot_print!("[ability] blink {moved:.0}px");
        }
        if let Some(d) = e.decoy.take() {
            let me = s.me();
            s.kit.decoys.push(LiveDecoy {
                owner: me,
                decoy: d,
                mine: true,
                ability: def.num,
            });
        }
        match def.kind {
            AbilityKind::Guard => {
                if let Some(st) = e.status {
                    s.kit.status.apply_num(st.num, st.secs, st.power, false);
                    godot_print!("[effect] me +{} (shell {}%)", status_id(st.num), st.power);
                }
            }
            AbilityKind::Pulse | AbilityKind::Hymn => self.kit_support(s, def, &e, feet),
            _ => {}
        }
        add_effects(&mut s.kit, e, true, def.num, facing);
    }

    fn kit_cast_sound(&self, def: &AbilityDef) {
        let e = match def.kind {
            AbilityKind::Bolt => "ability_bolt_cast",
            AbilityKind::Blink => "ability_blink",
            AbilityKind::Boomerang => "ability_boomerang",
            AbilityKind::Slam => "ability_slam",
            AbilityKind::Nova => "ability_frost",
            AbilityKind::Spin => "ability_spin",
            AbilityKind::Guard => "ability_shell",
            AbilityKind::Pulse => "ability_pulse",
            AbilityKind::Hymn => "ability_chime",
            AbilityKind::Lure => "ability_lure",
            AbilityKind::Cloud => "ability_spores",
        };
        audio::play(e);
    }

    /// Party heal / party buff: applies to us now and asks everyone in range to apply it to
    /// themselves.
    fn kit_support(&mut self, s: &mut Session, def: &AbilityDef, e: &CastEffects, feet: V2) {
        let heal_bonus =
            ((s.kit.caster.max_hp - 30).max(0) / 6).min(60) + s.kit.relics.heal_power_pct.max(0);
        let (status, secs, power) = e
            .status
            .map_or((NO_STATUS, 0.0, 0), |st| (st.num, st.secs, st.power));
        let alone = s.coop.duel.on();
        let pulse = ClientMsg::Event(GameEvent::SupportPulse {
            ability: def.num,
            pos: feet.arr(),
            radius: e.radius,
            heal_pct: if e.heal { def.heal_pct } else { 0 },
            heal_bonus_pct: heal_bonus,
            status,
            secs,
            power,
        });
        // (Nobody who watches a duel gets anything out of it, nor does the other one.)
        if !alone {
            s.send(pulse);
        }
        s.kit.rings.extend(Ring::wave(feet, &def.id));
        // Ourselves.
        if e.heal {
            let max = s.player.bind().max_hp;
            let amount = ability::heal_amount(def, &s.kit.caster, max);
            self.kit_heal_self(s, amount, None);
        }
        if status != NO_STATUS {
            s.kit.status.apply_num(status, secs, power, false);
            godot_print!("[effect] me +{} (own {})", status_id(status), def.name);
        }
    }

    /// Someone else's cast goes off: replay it cosmetically (decoys also pull enemies here).
    fn kit_execute_remote(&mut self, s: &mut Session, who: PlayerId, num: u8, pos: V2, dir: f32) {
        let feet = s.remotes.get(&who).map_or(pos, |r| r.bind().feet());
        let cosmetic = Caster {
            attack: 1,
            max_hp: 30,
            defence: 0,
            dash_pct: 0,
        };
        let relics = RelicBonuses::default();
        if num >= SPECIAL_NUM_BASE {
            if let Some(c) = weapon_class_of(num - SPECIAL_NUM_BASE) {
                let e =
                    ability::special_effects(c, kit().special(c), &cosmetic, &relics, feet, dir);
                add_effects(&mut s.kit, e, false, num, dir);
            }
            return;
        }
        if num == WAVE_NUM {
            let d = [dir.signum() as i8, 0];
            let shot = ability::full_hp_wave(1, feet, d);
            s.kit.shots.push(LiveShot {
                shot,
                mine: false,
                blade: false,
                art: "brim_wave",
                by: Some(who),
            });
            return;
        }
        let Some(def) = kit().ability_by_num(num) else {
            return;
        };
        let mut e = ability::cast_effects(def, &cosmetic, &relics, feet, dir, false);
        audio::play_at(ev::SWING, feet);
        if let Some(d) = e.decoy.take() {
            s.kit.decoys.push(LiveDecoy {
                owner: who,
                decoy: d,
                mine: false,
                ability: def.num,
            });
        }
        if e.blink.is_some() {
            let mut fx = s.combat.fx.bind_mut();
            fx.play("ability_wisp_step", "arrive", feet, dir);
        }
        if def.kind.is_support() {
            s.kit.rings.extend(Ring::wave(feet, &def.id));
        }
        e.plunge = false;
        add_effects(&mut s.kit, e, false, def.num, dir);
    }

    fn kit_mend_tick(&mut self, s: &mut Session, dt: f32) {
        if !s.kit.mend.active() {
            return;
        }
        if !s.player.bind().alive() || s.player.bind().controller().is_stunned() {
            self.kit_break_mend(s, "stopped");
            return;
        }
        if s.kit.mend.tick(dt) {
            s.player.bind_mut().controller_mut().rooted = false;
            let max = s.player.bind().max_hp;
            let amount = mend_heal(max, &kit().mend, s.kit.relics.mend_heal_pct);
            self.kit_heal_self(s, amount, None);
            self.named_mended(s);
            let feet = s.player.bind().feet();
            s.combat.fx.bind_mut().sparkle(feet);
            audio::play("mend_complete");
            godot_print!("[kindle] mend complete +{amount}");
            s.quests
                .push(crate::logic::quests::QuestEvent::Ability { id: "mend".into() });
            s.quests.push(crate::logic::quests::QuestEvent::Action(
                crate::logic::quests::data::Action::Heal,
            ));
        }
    }

    /// Heals the local player and tells everyone (`PlayerHealed`).
    pub(super) fn kit_heal_self(
        &mut self,
        s: &mut Session,
        amount: i32,
        by: Option<PlayerId>,
    ) -> i32 {
        if s.coop.duel.on() {
            return 0;
        }
        // The Sounding: Thin Air.
        let amount = (amount * Self::sounding_heal_pct(s) / 100).max(1);
        let healed = s.player.bind_mut().heal(amount);
        if healed <= 0 {
            return 0;
        }
        if by.is_none() {
            // Tending: healing ourselves.
            let max = s.player.bind().max_hp.max(1);
            s.skills
                .trainer
                .healed(healed as f32 * 100.0 / max as f32, false);
        }
        let (feet, hp) = {
            let p = s.player.bind();
            (p.feet(), p.hp)
        };
        let fb = s.combat.tuning.feedback.clone();
        s.combat.fx.bind_mut().damage_number(
            feet - V2::new(0.0, 34.0),
            healed,
            false,
            false,
            fb.damage_number_life,
            fb.damage_number_rise,
        );
        audio::play(ev::HEAL);
        s.send(ClientMsg::Event(GameEvent::PlayerHealed {
            amount: healed,
            hp,
            by,
        }));
        healed
    }

    /// Projectiles, areas, decoys: move them; ours also hit enemies.
    fn kit_effects(&mut self, s: &mut Session, dt: f32) {
        let me = s.player.bind().feet();
        let boxes: Vec<(EntityId, crate::logic::math::Rect)> = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().brain().touchable())
            .map(|(id, e)| (*id, e.bind().hurtbox()))
            .collect();
        let boxes = s.duel_bodies().unwrap_or(boxes);
        let solids = s.level.solids.clone();
        let mut hits: Vec<(EntityId, HitInfo, V2)> = Vec::new();
        // Shots.
        let mut shots = std::mem::take(&mut s.kit.shots);
        shots.retain_mut(|ls| {
            let home = match ls.by.and_then(|id| s.remotes.get(&id)) {
                Some(r) => r.bind().feet(),
                None => me,
            };
            if !ls.shot.step(dt, home + V2::new(0.0, -14.0)) {
                if ls.mine && ls.shot.hit.source == sign::HOMESICK {
                    s.ranged.home_again();
                }
                return false;
            }
            if ls.shot.solid && solids.iter().any(|r| r.intersects(&ls.shot.rect())) {
                s.combat.fx.bind_mut().shot_end(ls.shot.pos, true);
                if !ls.blade {
                    audio::play_at("ability_bolt_impact", ls.shot.pos);
                }
                return false;
            }
            if !ls.mine {
                return true;
            }
            let rect = ls.shot.rect();
            for (id, hb) in &boxes {
                if hb.intersects(&rect) && ls.shot.try_hit(*id) {
                    hits.push((*id, ls.shot.hit, ls.shot.vel));
                    if !ls.blade {
                        audio::play_at("ability_bolt_impact", ls.shot.pos);
                    }
                    if !ls.shot.pierce {
                        return false;
                    }
                }
            }
            true
        });
        s.kit.shots = shots;
        // Areas.
        let mut areas = std::mem::take(&mut s.kit.areas);
        areas.retain_mut(|la| {
            let (tick, alive) = la.area.step(dt, me);
            if tick && la.mine {
                for (id, hb) in &boxes {
                    if la.area.touches(hb) {
                        let away = hb.center() - la.area.center;
                        hits.push((*id, la.area.hit, away));
                    }
                }
            }
            // (A burst that has done its damage still plays its last frames.)
            alive || la.area.age < la.art_secs
        });
        s.kit.areas = areas;
        // Decoys: when one gutters out, ours bursts.
        let mut bursts = Vec::new();
        s.kit.decoys.retain_mut(|d| {
            if d.decoy.step(dt) {
                return true;
            }
            if d.mine {
                bursts.push((d.ability, d.decoy.pos));
            }
            false
        });
        for (num, pos) in bursts {
            if let Some(def) = kit().ability_by_num(num) {
                let a = ability::lure_burst(def, &s.kit.caster, &s.kit.relics, pos);
                s.kit.areas.push(LiveArea::new(a, true, 1.0, art_id(num)));
                audio::play_at(ev::LAND, pos);
            }
        }
        for (eid, info, push) in hits {
            self.kit_ability_hit(s, eid, info, push);
        }
    }

    /// One of our ability/special hits on an enemy: damage from our stats, status, kindle.
    fn kit_ability_hit(&mut self, s: &mut Session, eid: EntityId, info: HitInfo, push: V2) {
        if eid == super::duel::OPPONENT {
            return self.kit_duel_hit(s, info, push);
        }
        let Some(center) = s
            .enemies
            .get(&eid)
            .filter(|e| e.bind().alive())
            .map(|e| e.bind().center())
        else {
            return;
        };
        let crit_pct = self.character.combat().crit_pct;
        let crit = s.rng.chance(crit_pct);
        let (hp, max_hp, airborne, water, loose) = {
            let p = s.player.bind();
            let c = p.controller();
            let loose = c.swings(p.velocity().y);
            (p.hp, p.max_hp, !p.on_floor(), c.water, loose)
        };
        let mut damage = if info.power > 0 {
            ability::ability_damage(info.power, s.kit.caster.attack, crit)
        } else {
            0
        };
        // Class specials / relic waves train the weapon skill and use its special power;
        // abilities train Emberlore and use ability power (skill trees).
        // (A named piece's burst or ghost is worth what it says: the weapon's own share is in it.)
        let named = sign::is(info.source);
        let weapon_hit = named || info.source >= ability::WAVE_NUM;
        let tree_pct = if named {
            100
        } else if weapon_hit {
            self.character.combat().special_pct
        } else {
            100 + s.kit.relics.ability_damage_pct
        };
        damage = damage * tree_pct / 100;
        let frac = hp as f32 / max_hp.max(1) as f32;
        let relics = s
            .kit
            .relics
            .damage_pct_in(airborne, frac, false, water, loose);
        damage = damage * relics / 100;
        damage = damage * (100 + s.skills.aura_in.damage_pct) / 100;
        let damage = self.test_hit_mul(damage.max(1));
        if weapon_hit {
            self.skills_weapon_hit(s, eid, damage);
            self.challenges_weapon_landed(s, Self::in_the_air(s));
        } else {
            self.skills_ability_hit(s, eid, damage);
        }
        let dir = push.normalized();
        let k = &s.combat.tuning.combat;
        let knock = V2::new(dir.x * k.knockback_side[0].abs(), k.knockback_side[1])
            * (0.6 * info.knock.clamp(0.2, 3.0));
        let status = info
            .status
            .map(|st| to_hit_status(st, info.stacks))
            .or_else(|| self.kit_roll_on_hit(s));
        let status = if named {
            // (What shakes a foe off its feet doesn't hold a mini-boss.)
            let mini = s
                .enemies
                .get(&eid)
                .is_some_and(|e| e.bind().brain().def.is_mini());
            status.filter(|_| !mini || !sign::shakes(info.source))
        } else {
            self.named_limns(s, eid, status)
        };
        let gain = hit_gain(
            &kit().kindle,
            HitKind {
                ability: true,
                ..Default::default()
            },
            s.kit.relics.kindle_on_hit_pct,
            0.0,
        );
        s.kit.kindle.gain(gain);
        if let Some(e) = s.enemies.get_mut(&eid) {
            let mut e = e.bind_mut();
            e.flash();
            e.freeze(0.04);
        }
        audio::play(ev::HIT);
        let fb = s.combat.tuning.feedback.clone();
        let shown = self.coop_kindred_preview(s, eid, damage);
        {
            let mut fx = s.combat.fx.bind_mut();
            fx.hit_spark(center, knock, crit);
            fx.damage_number(
                center - V2::new(0.0, 10.0),
                shown,
                crit,
                false,
                fb.damage_number_life,
                fb.damage_number_rise,
            );
        }
        s.combat.last_fight_t = s.time;
        godot_print!(
            "[ability] hit e={} by {} dmg={damage}{}",
            eid.0,
            ability_name(info.source),
            status.map_or_else(String::new, |st| format!(" +{}", status_id(st.status)))
        );
        if info.lifesteal_pct > 0 {
            let amount = (damage * info.lifesteal_pct / 100).max(1);
            self.kit_heal_self(s, amount, None);
        }
        let seq = Self::next_hit_seq(s);
        self.send_enemy_hit_ex(s, seq, eid, damage, crit, knock, status);
    }

    /// An ability or a weapon's special meets the opponent of a duel.
    fn kit_duel_hit(&mut self, s: &mut Session, info: HitInfo, push: V2) {
        use crate::logic::duel::weights::{self, Kind};
        let Some(at) = s.living(super::duel::OPPONENT) else {
            return;
        };
        let from = at - push.normalized() * 20.0;
        if info.source >= SPECIAL_NUM_BASE {
            return self.duel_weapon(s, Kind::Special, 1.0, from, at);
        }
        let beats = kit()
            .ability_by_num(info.source)
            .is_some_and(|a| a.kind == AbilityKind::Cloud);
        let kind = if beats { Kind::Beat } else { Kind::Ability };
        let weight = weights::ability(info.power, beats);
        let knock = weights::knock(None, kind) * info.knock.clamp(0.5, 1.6);
        self.duel_strike(s, kind, weight, from, at, knock);
    }

    /// The local player's statuses: timers, damage over time, speed, stagger, relic shells
    /// and regeneration.
    fn kit_player_status(&mut self, s: &mut Session, dt: f32) {
        let alive = s.combat.vitals.is_alive() && s.player.bind().alive();
        if !alive {
            s.kit.status.clear();
        }
        let t = s.kit.status.tick(dt);
        for num in &t.expired {
            godot_print!("[effect] me -{}", status_id(*num));
        }
        let safe = self.opts.invulnerable || self.dev.cheats.untouchable();
        if t.dot > 0 && alive && !safe && !self.rpg.peaceful {
            // The assist options: by what lit the burn (poison only ever comes from foes).
            let harm = if s.kit.status.has(StatusKind::Poison) {
                Harm::Blow
            } else {
                s.kit.burn_from
            };
            let pct = super::assist::shares().pct(harm);
            let dot = s.kit.dot_part.tick(t.dot, pct);
            let dealt = s.player.bind_mut().take_dot(dot);
            if dealt > 0 {
                let (feet, hp) = {
                    let p = s.player.bind();
                    (p.feet(), p.hp)
                };
                let fb = s.combat.tuning.feedback.clone();
                s.combat.fx.bind_mut().damage_number(
                    feet - V2::new(0.0, 34.0),
                    dealt,
                    false,
                    true,
                    fb.damage_number_life,
                    fb.damage_number_rise,
                );
                s.send(ClientMsg::Event(GameEvent::PlayerHurt {
                    amount: dealt,
                    hp,
                    source: None,
                }));
                godot_print!("[effect] me dot {dealt} hp={hp}");
                self.challenges_deed(s, &crate::logic::challenges::Deed::Hurt);
                if hp <= 0 {
                    self.kit_break_mend(s, "down");
                    self.combat_on_lethal(s, true);
                }
            }
        }
        // Relic: a free shell every few seconds.
        if s.kit.relics.periodic_shield > 0 && alive && !s.kit.status.has(StatusKind::Shielded) {
            s.kit.shield_t += dt;
            if s.kit.shield_t >= s.kit.relics.periodic_shield as f32 {
                s.kit.shield_t = 0.0;
                if let Some(d) = kit().status_by_kind(StatusKind::Shielded) {
                    let power = ability::shield_power(d.magnitude, &s.kit.caster);
                    s.kit.status.apply(d, 30.0, power, false);
                    godot_print!("[effect] me +shielded (relic)");
                }
            }
        }
        // Relic: regeneration out of combat.
        if s.kit.relics.regen_pct > 0
            && alive
            && s.time - s.kit.last_hurt_t > REGEN_DELAY
            && s.time - s.combat.last_fight_t > REGEN_DELAY
        {
            let max = s.player.bind().max_hp;
            s.kit.regen_acc += max as f32 * s.kit.relics.regen_pct as f32 / 100.0 * dt;
            if s.kit.regen_acc >= 1.0 {
                let n = s.kit.regen_acc.floor();
                s.kit.regen_acc -= n;
                s.player.bind_mut().heal(n as i32);
            }
        }
        let mask = s.kit.status.mask();
        // Statuses (haste, chill) times skill movement (sprint, zone haste: `game/skills.rs`).
        let speed = s.kit.status.speed_mul() * s.skills.speed_factor * self.dev.cheats.speed;
        let atk = s.kit.status.attack_time_mul();
        let tint = s.kit.status.iter().next().and_then(|st| {
            kit()
                .status_by_num(st.num)
                .map(|d| Color::from_rgba8(d.color[0], d.color[1], d.color[2], 255))
        });
        let mut p = s.player.bind_mut();
        p.status_mask = mask;
        p.status_tint = tint;
        let c = p.controller_mut();
        c.status_speed = speed;
        c.attack_time_mul = atk;
        drop(p);
        if mask != s.kit.my_mask {
            s.kit.my_mask = mask;
        }
    }

    /// Authority: statuses on enemies (damage over time as our own hits, expiry logs).
    fn kit_enemy_status(&mut self, s: &mut Session, dt: f32) {
        let mut dots = Vec::new();
        for (id, e) in s.enemies.iter_mut() {
            let mut e = e.bind_mut();
            if !e.alive() {
                e.statuses.clear();
                continue;
            }
            let t = e.statuses.tick(dt);
            if t.dot > 0 {
                dots.push((*id, t.dot));
            }
            for num in t.expired {
                godot_print!("[effect] e={} -{}", id.0, status_id(num));
            }
        }
        for (id, dot) in dots {
            let dot = self.test_hit_mul(dot);
            godot_print!("[effect] dot e={} dmg={dot}", id.0);
            let center = s.enemies.get(&id).map(|e| e.bind().center());
            if let Some(c) = center {
                let fb = s.combat.tuning.feedback.clone();
                s.combat.fx.bind_mut().damage_number(
                    c - V2::new(0.0, 10.0),
                    dot,
                    false,
                    false,
                    fb.damage_number_life * 0.7,
                    fb.damage_number_rise,
                );
            }
            self.damage_enemy(s, id, dot, V2::ZERO);
        }
    }

    /// Authority: a hit carried a status — apply it to the enemy.
    pub(super) fn kit_apply_enemy_status(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        st: HitStatus,
        attacker: PlayerId,
    ) {
        let Some(e) = s.enemies.get_mut(&eid) else {
            return;
        };
        let mut e = e.bind_mut();
        if !e.alive() {
            return;
        }
        let boss = e.is_boss();
        let mut fresh = false;
        for _ in 0..st.stacks.max(1) {
            fresh |= e.statuses.apply_num(st.status, st.secs, st.power, boss);
        }
        let stagger = kit()
            .status_by_num(st.status)
            .is_some_and(|d| d.kind == StatusKind::Stagger);
        if stagger && !boss {
            e.freeze(st.secs);
        }
        let at = e.feet();
        drop(e);
        if fresh && let Some(d) = kit().status_by_num(st.status) {
            let sound = match d.kind {
                StatusKind::Burn => Some("status_burn_tick"),
                StatusKind::Poison => Some("status_poison_tick"),
                StatusKind::Chill => Some("status_chill_apply"),
                StatusKind::Stagger => Some("status_stagger"),
                _ => None,
            };
            if let Some(sound) = sound {
                audio::play_at(sound, at);
            }
        }
        godot_print!(
            "[effect] e={} +{} by #{}{}",
            eid.0,
            status_id(st.status),
            attacker.0,
            if fresh { "" } else { " (refresh)" }
        );
    }

    /// Logs status changes seen on remote players and puppet enemies (smoke tests, debugging).
    fn kit_watch_remote(&mut self, s: &mut Session) {
        for (id, r) in &s.remotes {
            let r = r.bind();
            let mask = r.last_state().map_or(0, |st| st.status);
            let prev = s.kit.remote_masks.insert(*id, mask).unwrap_or(0);
            if mask != prev {
                let added: Vec<&str> = mask_statuses(mask & !prev).map(|d| d.id.as_str()).collect();
                if !added.is_empty() {
                    godot_print!(
                        "[effect] remote {}#{} +{}",
                        r.player_name,
                        id.0,
                        added.join(",")
                    );
                }
            }
        }
        if !s.is_authority() {
            for (id, e) in &s.enemies {
                let mask = e.bind().status_mask();
                let prev = s.kit.enemy_masks.insert(*id, mask).unwrap_or(0);
                if mask != prev {
                    let added: Vec<&str> =
                        mask_statuses(mask & !prev).map(|d| d.id.as_str()).collect();
                    if !added.is_empty() {
                        godot_print!("[effect] seen e={} +{}", id.0, added.join(","));
                    }
                }
            }
        }
    }

    /// Damage about to hit the local player: Shielded absorbs, the locket saves a lethal blow.
    pub(super) fn kit_before_damage(&mut self, s: &mut Session, amount: i32, harm: Harm) -> Hit {
        if s.player.bind().controller().is_invulnerable() {
            // (It won't land.)
            return Hit {
                amount,
                after_shell: amount,
                eased: false,
                free: false,
            };
        }
        let shares = super::assist::shares();
        if shares.pct(harm) == 0 {
            // Costs nothing: it takes no shell and saves no life either.
            return Hit {
                amount: 0,
                after_shell: amount,
                eased: true,
                free: true,
            };
        }
        let (mut amount, absorbed) = s.kit.status.absorb(amount);
        if absorbed {
            godot_print!("[effect] shell absorbed a hit -> {amount}");
            audio::play("shell_break");
            let feet = s.player.bind().feet();
            s.combat
                .fx
                .bind_mut()
                .hit_spark(feet - V2::new(0.0, 16.0), V2::new(0.0, -30.0), false);
            self.named_shell_broke(s);
        }
        // The assist options come last, on what would really have hit (`logic/assist.rs`); only
        // then is it known whether it kills.
        let after_shell = amount.max(if absorbed { 0 } else { 1 });
        amount = shares.hit(harm, after_shell);
        let hp = s.player.bind().hp;
        if s.kit.relics.cheat_death > 0 && s.kit.cheat_cd <= 0.0 && amount >= hp && hp > 1 {
            amount = hp - 1;
            s.kit.cheat_cd = s.kit.relics.cheat_death as f32;
            s.toast("Second Wind!");
            godot_print!("[effect] lethal blow survived (relic)");
        }
        Hit {
            amount,
            after_shell,
            eased: shares.pct(harm) < 100,
            free: false,
        }
    }

    /// The local player was hurt (after the damage landed): breaks Hearthmend, thorns,
    /// regeneration timer.
    pub(super) fn kit_after_damage(
        &mut self,
        s: &mut Session,
        dealt: i32,
        source: Option<EntityId>,
    ) {
        s.kit.last_hurt_t = s.time;
        if !s.named.worn.has(crate::logic::named::Power::Blanket) {
            self.kit_break_mend(s, "hurt");
        }
        if source.is_some() {
            self.named_hurt(s);
        }
        if let Some(eid) = source
            && s.kit.relics.thorns_pct > 0
            && s.enemies.get(&eid).is_some_and(|e| e.bind().alive())
        {
            let dmg = (dealt * s.kit.relics.thorns_pct / 100).max(1);
            let dmg = self.test_hit_mul(dmg);
            let seq = Self::next_hit_seq(s);
            godot_print!("[ability] thorns e={} dmg={dmg}", eid.0);
            self.challenges_mark_hit(eid);
            self.send_enemy_hit_ex(s, seq, eid, dmg, false, V2::ZERO, None);
        }
    }

    /// Something of kind `key` (enemy kind or projectile key) hurt us: its status, if any
    /// (`statuses.json` `enemy_sources`).
    pub(super) fn kit_hurt_by(&mut self, s: &mut Session, key: &str, raw: i32) {
        self.minis_hurt_by(s, key, raw);
        let Some(src) = kit().enemy_sources.get(key) else {
            return;
        };
        let Some(def) = kit().status_by_id(&src.0) else {
            return;
        };
        let power = match def.kind {
            StatusKind::Burn | StatusKind::Poison => (raw * src.2 / 100).max(1),
            _ => src.2,
        };
        if def.kind == StatusKind::Burn {
            let from = if key == "steam_vent" {
                Harm::Hazard
            } else {
                Harm::Blow
            };
            let now = s.kit.status.get(StatusKind::Burn);
            let now = now.map(|b| (s.kit.burn_from, b.power));
            s.kit.burn_from = assist::burn_source(now, (from, power));
        }
        if def.kind == StatusKind::Stagger
            && s.kit.mend.active()
            && s.named.worn.has(crate::logic::named::Power::Blanket)
        {
            godot_print!("[named] the blanket holds");
            return;
        }
        s.kit.status.apply(def, src.1, power, false);
        if def.kind == StatusKind::Stagger {
            s.player.bind_mut().controller_mut().stun(src.1);
            self.kit_break_mend(s, "staggered");
        }
        godot_print!("[effect] me +{} from {key}", def.id);
    }

    // -----------------------------------------------------------------------------------------
    // Events from other players
    // -----------------------------------------------------------------------------------------

    pub(super) fn kit_handle_event(&mut self, s: &mut Session, from: PlayerId, event: GameEvent) {
        match event {
            GameEvent::AbilityCast {
                ability,
                pos,
                dir,
                windup,
            } => {
                if sign::is(ability) {
                    self.named_on_cast(s, from, ability, V2::from_arr(pos), dir);
                    return;
                }
                let name = s.remote_name(from);
                godot_print!(
                    "[ability] remote cast by #{} {name}: {}",
                    from.0,
                    ability_name(ability)
                );
                if ability == MEND_NUM {
                    s.kit.remote_mend.insert(from, (0.0, windup.max(0.1)));
                    return;
                }
                if !room_to_cast(&s.kit.pending, from) {
                    return;
                }
                if windup > 0.0 {
                    let ring = Ring::cast(Anchor::Remote(from), windup, ability);
                    s.kit.rings.push(ring);
                }
                s.kit.pending.push(Pending {
                    who: Some(from),
                    num: ability,
                    t: windup,
                    pos: V2::from_arr(pos),
                    dir: if dir[0] == 0.0 { 1.0 } else { dir[0].signum() },
                });
            }
            GameEvent::AbilityCancelled { ability } => {
                if ability == MEND_NUM {
                    s.kit.remote_mend.remove(&from);
                }
            }
            GameEvent::SupportPulse {
                ability,
                pos,
                radius,
                heal_pct,
                heal_bonus_pct,
                status,
                secs,
                power,
            } => {
                let alive = s.combat.vitals.is_alive() && s.player.bind().alive();
                let me = s.player.bind().feet();
                let close = (me - V2::from_arr(pos)).length() <= radius + 8.0;
                let who = s.remote_name(from);
                if !alive || !close || s.coop.duel.on() {
                    godot_print!("[ability] {who}'s {} out of reach", ability_name(ability));
                    return;
                }
                if heal_pct > 0 {
                    let max = s.player.bind().max_hp;
                    let pct = i64::from(heal_pct) * i64::from(100 + heal_bonus_pct);
                    let amount = (i64::from(max) * pct / 10_000).clamp(1, i64::from(max.max(1)));
                    let amount = amount as i32;
                    let healed = self.kit_heal_self(s, amount, Some(from));
                    let hp = s.player.bind().hp;
                    godot_print!("[ability] healed by #{} {who} +{healed} hp={hp}", from.0);
                }
                let fits = kit()
                    .status_by_num(status)
                    .is_some_and(|d| d.kind.on_players());
                if fits {
                    s.kit.status.apply_num(status, secs, power, false);
                    godot_print!("[effect] me +{} from #{} {who}", status_id(status), from.0);
                }
            }
            GameEvent::PlayerHealed { amount, hp, by } => {
                if let Some(r) = s.remotes.get(&from) {
                    let feet = r.bind().feet();
                    let fb = s.combat.tuning.feedback.clone();
                    s.combat.fx.bind_mut().damage_number(
                        feet - V2::new(0.0, 34.0),
                        amount,
                        false,
                        false,
                        fb.damage_number_life,
                        fb.damage_number_rise,
                    );
                    audio::play_at(ev::HEAL, feet);
                }
                s.kit.remote_mend.remove(&from);
                if by.is_some() && by == s.my_id && s.coop.credits.healed.take(s.time) {
                    // Tending + Kinship: we healed an ally.
                    let max = s
                        .remotes
                        .get(&from)
                        .and_then(|r| r.bind().last_state())
                        .map_or(100, |st| st.max_hp.max(1));
                    s.skills
                        .trainer
                        .healed((amount as f32 * 100.0 / max as f32).min(100.0), true);
                    let base = crate::logic::skills::skills().xp.ally_heal_xp;
                    self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, base);
                }
                let by = match by {
                    Some(b) if Some(b) == s.my_id => " by me".to_owned(),
                    Some(b) => format!(" by #{}", b.0),
                    None => String::new(),
                };
                godot_print!("[ability] #{} healed +{amount}{by} hp={hp}", from.0);
            }
            GameEvent::EntityHitStatus { .. } => {}
            _ => {}
        }
    }

    /// We changed zone: effects, decoys and enemy bookkeeping belonged to the old one.
    pub(super) fn kit_zone_reset(&mut self, s: &mut Session) {
        s.kit.shots.clear();
        s.kit.areas.clear();
        s.kit.decoys.clear();
        s.kit.rings.clear();
        s.named.zone_reset();
        s.kit.pending.retain(|p| p.who.is_none());
        s.kit.plunge_area = None;
        s.kit.remote_mend.clear();
        s.kit.remote_masks.clear();
        s.kit.enemy_masks.clear();
    }

    pub(super) fn kit_on_player_left(&mut self, s: &mut Session, id: PlayerId) {
        s.kit.remote_mend.remove(&id);
        s.kit.remote_masks.remove(&id);
        s.kit.pending.retain(|p| p.who != Some(id));
        s.kit.decoys.retain(|d| d.owner != id);
    }

    /// Full death / respawn: channels and statuses end.
    pub(super) fn kit_on_death(&mut self, s: &mut Session) {
        self.kit_break_mend(s, "died");
        s.kit.status.clear();
        s.kit.pending.retain(|p| p.who.is_some());
        s.kit.plunge_area = None;
    }

    // -----------------------------------------------------------------------------------------
    // Drawing + HUD
    // -----------------------------------------------------------------------------------------

    fn kit_draw(&mut self, s: &mut Session, dt: f32) {
        let me = s.player.bind().feet();
        let mut f = KitFrame {
            time: s.kit.time,
            ..Default::default()
        };
        for ls in &s.kit.shots {
            f.shots.push(FxShot {
                pos: ls.shot.pos,
                dir: ls.shot.vel,
                age: ls.shot.age,
                art: ls.art,
            });
        }
        for la in &s.kit.areas {
            f.areas.push(FxArea {
                center: la.area.center,
                facing: la.facing,
                frac: la.area.age / la.area.life.max(0.01),
                age: la.area.age,
                art: la.art,
                mine: la.mine,
            });
        }
        f.loose = std::mem::take(&mut s.kit.loose);
        Self::duel_draw(s, &mut f.loose);
        for d in &s.kit.decoys {
            if d.ability == sign::STANDIN {
                f.loose.push(kit_fx::Loose {
                    key: "named_standin",
                    at: d.decoy.pos,
                    left: false,
                    age: s.kit.time,
                    frame: None,
                    alpha: if d.decoy.secs < 0.3 { 0.5 } else { 1.0 },
                    back: true,
                });
                continue;
            }
            f.decoys.push((d.decoy.pos, d.decoy.secs, d.decoy.radius));
        }
        let remotes = &s.remotes;
        s.kit.rings.retain_mut(|r| {
            r.t += dt;
            r.t < r.total
        });
        for r in &s.kit.rings {
            let pos = match r.at {
                Anchor::Me => me + V2::new(0.0, -14.0),
                Anchor::Remote(id) => remotes
                    .get(&id)
                    .map_or(V2::ZERO, |p| p.bind().feet() + V2::new(0.0, -14.0)),
                Anchor::At(p) => p,
            };
            f.rings.push(FxRing {
                pos,
                frac: (r.t / r.total).clamp(0.0, 1.0),
                color: r.color,
                art: r.art,
            });
        }
        // Channels.
        if let Some(p) = s.kit.mend.progress() {
            f.channels.push((me, p));
        }
        for (id, (t, total)) in s.kit.remote_mend.iter_mut() {
            *t += dt;
            if let Some(r) = remotes.get(id) {
                f.channels.push((r.bind().feet(), (*t / *total).min(1.0)));
            }
        }
        s.kit.remote_mend.retain(|_, (t, total)| *t < *total + 0.3);
        // Statuses over heads and shells.
        let my_mask = s.kit.status.mask();
        if my_mask != 0 {
            f.statuses.push((me + V2::new(0.0, -40.0), my_mask));
        }
        if s.kit.status.has(StatusKind::Shielded) {
            f.shells.push(me + V2::new(0.0, -18.0));
        }
        let shield_bit = kit()
            .status_by_kind(StatusKind::Shielded)
            .map_or(0, |d| 1u16 << d.num);
        for r in remotes.values() {
            let r = r.bind();
            let mask = r.last_state().map_or(0, |st| on_players(st.status));
            if mask != 0 {
                f.statuses.push((r.feet() + V2::new(0.0, -48.0), mask));
            }
            if mask & shield_bit != 0 {
                f.shells.push(r.feet() + V2::new(0.0, -18.0));
            }
        }
        for e in s.enemies.values() {
            let e = e.bind();
            let mask = e.status_mask();
            if mask != 0 && e.alive() {
                let hb = e.hurtbox();
                f.statuses
                    .push((V2::new(hb.center().x, hb.pos.y - 29.0), mask));
            }
        }
        f.quarry = self.wev_quarry(s);
        let f = std::rc::Rc::new(f);
        s.kit.fx_back.bind_mut().set_frame(f.clone());
        s.kit.fx.bind_mut().set_frame(f);
    }

    fn kit_hud(&mut self, s: &mut Session) {
        let k = &mut s.kit;
        k.hud
            .set_resource(k.kindle.cur, k.kindle.max, k.mend.progress());
        for slot in 0..SLOTS {
            let view = self.character.kit.slot_def(slot).map(|d| AbilityView {
                icon: format!("ability_{}", d.id),
                cd_frac: k.cds.frac(d.num),
                cd_left: k.cds.left(d.num),
                affordable: k.kindle.can_pay(ability::cost(d, &k.relics)),
                key: (slot + 1).to_string(),
            });
            k.hud.set_ability(slot, view.as_ref());
        }
        let mend = AbilityView {
            icon: "ability_hearthmend".to_owned(),
            cd_frac: k.mend.progress().unwrap_or(0.0),
            cd_left: 0.0,
            affordable: k.kindle.can_pay(kit().mend.cost),
            key: "R".to_owned(),
        };
        k.hud.set_ability(SLOTS, Some(&mend));
        let list: Vec<(u8, String)> = k
            .status
            .iter()
            .filter_map(|st| kit().status_by_num(st.num).map(|d| (d.num, d.icon.clone())))
            .collect();
        k.hud.set_statuses(&list);
        k.hud.set_armed(hands::armed());
        let hidden = self.menu_is_open();
        k.hud.set_visible(!hidden);
    }
}

pub(super) fn to_hit_status(st: StatusApply, stacks: u8) -> HitStatus {
    HitStatus {
        status: st.num,
        secs: st.secs,
        power: st.power,
        stacks: stacks.max(1),
    }
}

fn status_id(num: u8) -> String {
    kit()
        .status_by_num(num)
        .map_or_else(|| format!("status{num}"), |d| d.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_player_does_not_fill_the_casts_shown() {
        let mut pending = Vec::new();
        let mut cast = |who: u32, n: usize| {
            for _ in 0..n {
                if room_to_cast(&pending, PlayerId(who)) {
                    pending.push(Pending {
                        who: Some(PlayerId(who)),
                        num: 1,
                        t: 1.0,
                        pos: V2::ZERO,
                        dir: 1.0,
                    });
                }
            }
            pending.len()
        };
        assert_eq!(cast(1, 5000), CASTS_OF_ONE);
        assert_eq!(cast(2, 3), CASTS_OF_ONE + 3);
    }
}
