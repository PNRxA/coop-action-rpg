//! Ranged weapons in play (a child module of `game`; rules in `logic/ranged.rs`, design in
//! docs/RANGED.md): input to shots, every shot in the air (ours and our friends'), what ours
//! hit, the aiming pose, sounds, the flight preview and the quiver on the HUD.
//!
//! Our client alone tests our shots against foes and enemy projectiles, once per flight step;
//! hits take the same road as slashes (`send_enemy_hit_ex`). Everyone else flies the same shot
//! from `ShotLoosed` and learns from `ShotEnded` where it stopped.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use coop_protocol::{ClientMsg, EntityId, EquipSlot, GameEvent, PlayerId};
use godot::classes::{CanvasLayer, Input, Node2D};
use godot::global::JoyAxis;
use godot::prelude::*;

use super::{Game, Session, left_button};
use crate::logic::aim::{self, Aim, Aimer, By, Click, Sources};
use crate::logic::audio::ev;
use crate::logic::coop::weapon_class;
use crate::logic::kit::ability;
use crate::logic::kit::kit;
use crate::logic::kit::relic::Bonuses;
use crate::logic::math::{Rect, V2};
use crate::logic::movement::MoveInput;
use crate::logic::named::{Power, Worn, fight};
use crate::logic::quests::QuestEvent;
use crate::logic::quests::data::Action;
use crate::logic::ranged::{
    self, Assist, End, Flight, Loose, RangedDef, STEP, Shooter, Step, Target, Trigger, Tune, phase,
};
use crate::logic::stats::WeaponClass;
use crate::nodes::audio;
use crate::nodes::lv;
use crate::nodes::player::TickOut;
use crate::nodes::prefs;
use crate::nodes::quiver_hud::{QuiverHud, QuiverView};
use crate::nodes::ranged_fx::{Dot, RangedFx, ShotView};
use crate::nodes::{display, fx};

/// Shots kept in the air per friend and in all (more than anyone can honestly have).
const MAX_PER_FRIEND: usize = 24;
const MAX_SHOTS: usize = 160;
/// How long the release and the follow-through are shown.
const LOOSE_SECS: f32 = 0.09;
const FOLLOW_SECS: f32 = 0.28;

struct Live {
    by: PlayerId,
    seq: u32,
    mine: bool,
    f: Flight,
    draw: f32,
    fleet: bool,
    /// Loosed off the ground (challenges: a hit counts by where the archer was then).
    air: bool,
    reach: f32,
    last: bool,
    /// The attack it belongs to has paid a special's kindle (shared by a Fantail's arrows).
    paid: Rc<Cell<bool>>,
    /// Foes it has hit (shared with its splinters: one Shatterstone hits a foe once).
    hits: Rc<RefCell<Vec<EntityId>>>,
}

impl Live {
    fn art(&self) -> (&'static str, bool) {
        let f = &self.f;
        match f.class {
            _ if f.shard => ("shot_shard", false),
            WeaponClass::Bow if f.full => ("shot_arrow_full", true),
            WeaponClass::Bow => ("shot_arrow", true),
            WeaponClass::Arbalest if f.full => ("shot_bolt_full", true),
            WeaponClass::Arbalest => ("shot_bolt", true),
            _ if f.full => ("shot_stone_full", false),
            _ if f.bounces > 0 => ("shot_stone_hot", false),
            _ => ("shot_stone", false),
        }
    }
}

/// The surroundings an aim is worked out in.
pub(super) struct Scene {
    /// Feet and chest of the shooter, and the side they face.
    pub feet: V2,
    pub chest: V2,
    pub facing: i8,
    pub targets: Vec<Target>,
    pub solids: Vec<Rect>,
}

pub(super) struct RangedSession {
    /// The wielded family (`None`: a melee weapon).
    class: Option<WeaponClass>,
    /// Its numbers with our skills and relics in them.
    tuned: Option<Rc<RangedDef>>,
    shooter: Shooter,
    trigger: Trigger,
    /// Where the aim points, and by what (a stick and the mouse aim freely).
    aim: Aim,
    aimer: Aimer,
    /// The left mouse button, which is Attack at the pointer.
    click: Click,
    /// Where the last shot went, if not by the keys: the pose follows it through.
    shown: Option<V2>,
    stance: bool,
    stick: bool,
    /// Seconds since the last shot left.
    since: f32,
    /// Seconds left of "just out of a dash".
    fleet: f32,
    seq: u32,
    shots: Vec<Live>,
    fx: Gd<RangedFx>,
    hud: QuiverHud,
    /// Where our shots flew this tick, for the breakables (`tick_zone`).
    pub swept: Vec<Rect>,
    /// Buffers of `ranged_fly`: solids near a shot, closed gates, foes, strikable projectiles.
    near: Vec<Rect>,
    gates: Vec<Rect>,
    foes: Vec<(EntityId, Rect)>,
    strikes: Vec<(EntityId, Rect)>,
    /// Friends whose sling whirls (its sound loop is on).
    whirling: Vec<PlayerId>,
    /// Shots made by `--shot-storm` so far.
    storm_n: u32,
    /// Test bot: next look for a line, the line, falling back, shots so far.
    bot_t: f32,
    bot_aim: Option<(f32, bool, bool)>,
    bot_flee: f32,
    bot_n: u32,
    /// Seconds without a line to the foe it is after; foes given up on until then.
    bot_lost: f32,
    bot_skip: Vec<(EntityId, f32)>,
}

impl RangedSession {
    pub(super) fn new(world_root: &mut Gd<Node2D>, layer: &mut Gd<CanvasLayer>) -> Self {
        let mut fx = RangedFx::new_alloc();
        fx.set_name("RangedFx");
        world_root.add_child(&fx);
        Self {
            class: None,
            tuned: None,
            shooter: Shooter::default(),
            trigger: Trigger::default(),
            aim: Aim::keys(V2::new(1.0, 0.0)),
            aimer: Aimer::default(),
            click: Click::default(),
            shown: None,
            stance: false,
            stick: false,
            since: 100.0,
            fleet: 0.0,
            seq: 0,
            shots: Vec::new(),
            fx,
            hud: QuiverHud::new(layer),
            swept: Vec::new(),
            near: Vec::new(),
            gates: Vec::new(),
            foes: Vec::new(),
            strikes: Vec::new(),
            whirling: Vec::new(),
            storm_n: 0,
            bot_t: 0.0,
            bot_aim: None,
            bot_flee: 0.0,
            bot_n: 0,
            bot_lost: 0.0,
            bot_skip: Vec::new(),
        }
    }

    /// Something else has the mouse or the input: what it drew and a click that waits are off.
    pub(super) fn cut_click(&mut self) {
        self.click.cut(self.aimer.pointed());
    }

    /// Shots loosed this session.
    pub(super) fn loosed(&self) -> u32 {
        self.seq
    }

    pub(super) fn free(&mut self) {
        self.hud.free();
    }

    fn def(&self) -> Option<Rc<RangedDef>> {
        self.class.and(self.tuned.clone())
    }

    /// Gear, skills or relics changed (`kit_refresh`).
    pub(super) fn retune(&mut self, class: Option<WeaponClass>, b: &Bonuses, worn: &Worn) {
        self.tuned = class
            .and_then(|c| crate::logic::ranged_build::tuned(c, b))
            .map(|mut d| {
                if worn.has(Power::RunningRepairs) {
                    d.refill_secs *= 100.0 / fight::REPAIRS_PCT as f32;
                }
                Rc::new(d)
            });
    }

    /// An arrow that hit nobody is back (named gear).
    pub(super) fn home_again(&mut self) {
        if self.class == Some(WeaponClass::Bow) && self.shooter.quiver.give(1) > 0 {
            audio::play(ev::QUIVER_REFILL);
        }
    }

    /// A ranged weapon is in hand.
    pub(super) fn wielded(&self) -> bool {
        self.class.is_some()
    }

    /// The weapon is up: aiming, drawing or just loosed (Up is a direction then, not "use").
    pub(super) fn aiming(&self) -> bool {
        self.class.is_some()
            && (self.stance
                || self.stick
                || self.click.held()
                || self.since < FOLLOW_SECS
                || self.def().is_some_and(|d| self.shooter.draw(&d).is_some()))
    }

    /// The wielded weapon is drawn and let go (not a shot at each press).
    pub(super) fn draws(&self) -> bool {
        self.def().is_some_and(|d| d.draw_to_loose)
    }

    /// Quiver and draw of the wielded ranged weapon.
    pub(super) fn state(&self) -> Option<ranged::Wielded> {
        let (class, def) = (self.class?, self.def()?);
        Some(ranged::Wielded {
            class,
            quiver: self.shooter.quiver.cur,
            capacity: self.shooter.quiver.cap,
            draw: self.shooter.draw(&def),
            ready: self.shooter.ready(),
        })
    }

    /// Our and our friends' shots in the air (debug view).
    pub(super) fn flying(&self) -> impl Iterator<Item = (Rect, bool)> + '_ {
        self.shots.iter().map(|l| (l.f.rect(), l.mine))
    }

    /// An impact of `shot_hit` (casts use its shield and stone).
    pub(super) fn fx_impact(&mut self, row: &'static str, pos: V2, dir: V2) {
        self.fx.bind_mut().impact("shot_hit", row, pos, dir);
    }

    pub(super) fn shooter(&self) -> &Shooter {
        &self.shooter
    }

    pub(super) fn set_shooter(&mut self, s: Shooter) {
        self.shooter = s;
        self.shooter.let_down();
    }

    /// The developer cheat `infinite`: never empty. (Nor at the start of a duel's round.)
    pub(super) fn refill(&mut self) {
        let q = &mut self.shooter.quiver;
        q.give(q.cap);
    }
}

/// The right stick of whichever gamepad pushes one furthest.
pub(super) fn right_stick() -> V2 {
    let i = Input::singleton();
    let mut best = V2::ZERO;
    for pad in 0..4 {
        let v = V2::new(
            i.get_joy_axis(pad, JoyAxis::RIGHT_X),
            i.get_joy_axis(pad, JoyAxis::RIGHT_Y),
        );
        if v.length() > best.length() {
            best = v;
        }
    }
    best
}

fn deg(v: V2) -> f32 {
    (-v.y).atan2(v.x).to_degrees()
}

impl Game {
    /// Test hook `--weapon=<class | item id>[:item level]`: wields it from the start.
    pub(super) fn ranged_test_weapon(&mut self, s: &mut Session) {
        use crate::logic::items::{ITEM_DB, item_def};
        let Some((want, level)) = self.opts.weapon.clone() else {
            return;
        };
        let def = match want.parse::<u16>() {
            Ok(id) => item_def(id).filter(|d| d.weapon_class().is_some()),
            Err(_) => ITEM_DB
                .iter()
                .filter(|d| {
                    d.weapon_class()
                        .is_some_and(|c| crate::logic::skills::data::class_key(c) == want)
                })
                .min_by_key(|d| (d.level_req, d.id)),
        };
        let Some(def) = def else {
            godot_warn!("--weapon={want}: no such weapon");
            return;
        };
        let it = crate::logic::dev::content::make(def.id, None, level.unwrap_or(1), &mut s.rng);
        godot_print!("[ranged] test hook: wielding {}", it.display_name());
        self.character.equipment.insert(EquipSlot::Weapon, it);
        self.apply_character(s);
    }

    /// Test hook `--shot-storm=N` (perf scene `ranged-storm`): about N shots in the air at all
    /// times, all three families, every fourth a full draw (so splinters fly too). Two thirds
    /// are ours and hit like ours; the others come in as events from made-up friends.
    fn ranged_storm(&mut self, s: &mut Session, n: usize) {
        const CLASSES: [WeaponClass; 3] =
            [WeaponClass::Bow, WeaponClass::Arbalest, WeaponClass::Sling];
        let from = s.player.bind().chest();
        // (At most so many a tick: it fills up, it doesn't loop when they all end at once.)
        for _ in 0..n.saturating_sub(s.ranged.shots.len()).min(16) {
            let k = s.ranged.storm_n;
            s.ranged.storm_n += 1;
            let class = CLASSES[k as usize % 3];
            let full = (k / 3).is_multiple_of(4);
            let Some(def) = ranged::ranged(class) else {
                continue;
            };
            // A fan over the whole upper half and a little below it.
            let turn = (k.wrapping_mul(47) % 220) as f32 - 20.0;
            let vel =
                ranged::turned(V2::new(1.0, 0.0), -turn) * ranged::launch_speed(def, 1.0, full);
            if k % 9 < 3 {
                let by = PlayerId(9100 + k % 5);
                self.ranged_on_event(
                    s,
                    by,
                    GameEvent::ShotLoosed {
                        seq: k,
                        shot: weapon_class(Some(class)) | if full { 0x80 } else { 0 },
                        pos: from.arr(),
                        vel: vel.arr(),
                        aim: 0,
                    },
                );
            } else if let Some(f) = Flight::new(class, full, from, vel, 1.0) {
                s.ranged.shots.push(Live {
                    by: s.my_id.unwrap_or(PlayerId(0)),
                    seq: k,
                    mine: true,
                    f,
                    draw: 1.0,
                    fleet: false,
                    air: false,
                    reach: 1.0,
                    last: false,
                    paid: Rc::default(),
                    hits: Rc::default(),
                });
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------------------------

    /// The left mouse button with a ranged weapon in hand; whether it just went down.
    pub(super) fn ranged_click(&self, s: &mut Session) -> Option<bool> {
        if !s.ranged.wielded() || !self.mouse_free(s) || Self::trials_blocks_casts(s) {
            s.ranged.cut_click();
            return None;
        }
        s.ranged.click.step(left_button())
    }

    /// Before the player's tick: which weapon, where it points, what the feet may do meanwhile.
    pub(super) fn ranged_input(&mut self, s: &mut Session, mut input: MoveInput) -> MoveInput {
        // (Friends' slings whirl on every screen, whatever we wield ourselves.)
        s.ranged.fx.bind_mut().frame.whirls.clear();
        let dropped = s.ranged.click.take_dropped();
        if dropped {
            s.ranged.shooter.let_down();
        }
        let class = self.weapon_class().filter(|c| c.is_ranged());
        if class != s.ranged.class {
            self.ranged_wield(s, class);
        }
        let Some(def) = s.ranged.def() else {
            return input;
        };
        let def = &*def;
        let captured = self.weapon_captured(s);
        let bearer = Self::trials_blocks_casts(s);
        let free = !captured && !bearer && !dropped;
        // (A stick that walks doesn't aim: a layout for the right half of a gamepad.)
        if !self.opts.bot && !captured && !bearer && !crate::nodes::prefs::right_stick_moves() {
            input.stick = ranged::stick_aim(right_stick(), s.ranged.stick);
        }
        let pointer = lv(s.player.get_global_mouse_position());
        let (on_floor, facing, chest) = {
            let p = s.player.bind();
            (p.on_floor(), p.facing(), p.chest())
        };
        let r = &mut s.ranged;
        let pushed = input.stick.is_some();
        let push = pushed && !r.stick;
        r.stick = pushed;
        r.stance = input.aim && !captured;
        let button = input.attack_held || input.attack_pressed;
        // (What is let go now is loosed after this: it goes where it was aimed.)
        r.aim = r.aimer.pick(&Sources {
            keys: ranged::keys_aim(input.x, input.up, input.down, on_floor, facing),
            stick: input.stick,
            pointer,
            chest,
            mouse: r.click.held() && free,
            attack: button,
            due: r.shooter.due(),
        });
        if !free {
            r.aimer.clear();
        }
        r.trigger = Trigger {
            pressed: input.attack_pressed || push,
            held: button || pushed,
            rapid: pushed && !button && !def.draw_to_loose,
            free,
            ..Trigger::default()
        };
        let drawing = r.shooter.draw(def).is_some();
        let face = (r.stance || r.aim.by != By::Keys).then(|| {
            if r.aim.dir.x.abs() < 0.05 {
                facing
            } else if r.aim.dir.x < 0.0 {
                -1
            } else {
                1
            }
        });
        if r.stance && on_floor {
            // Feet planted: the direction keys only aim. (Down would sink or drop.)
            input.x = 0.0;
        }
        let drawn = r.shooter.full(def);
        let mut p = s.player.bind_mut();
        let ctl = p.controller_mut();
        // (Every tick: getting up again starts a new controller.)
        ctl.ranged = true;
        ctl.aim_face = face;
        ctl.aim_speed = if drawing {
            def.draw_move_pct / 100.0
        } else {
            1.0
        };
        ctl.drawn = drawn;
        input
    }

    /// The wielded family changed: a full quiver, and what is in the air no longer ours to hit
    /// with (its damage was the other weapon's).
    fn ranged_wield(&mut self, s: &mut Session, class: Option<WeaponClass>) {
        let shots = std::mem::take(&mut s.ranged.shots);
        for l in shots {
            if l.mine {
                self.ranged_end(s, &l, End::Spent);
            } else {
                s.ranged.shots.push(l);
            }
        }
        s.ranged.class = class;
        let worn = self.character.named_worn();
        s.ranged.retune(class, &self.character.bonuses(), &worn);
        s.ranged.shooter = Shooter::new(self.character.combat().weapon.combo);
        s.ranged.aimer.clear();
        audio::set_loop("sling_whirl_me", ev::SLING_WHIRL, None, true);
        let mut p = s.player.bind_mut();
        p.aim = 0;
        let ctl = p.controller_mut();
        ctl.ranged = class.is_some();
        ctl.aim_face = None;
        ctl.aim_speed = 1.0;
        ctl.drawn = false;
        drop(p);
        if class.is_none() {
            s.ranged.hud.set(None);
            s.ranged.fx.bind_mut().frame.dots.clear();
        }
    }

    /// After the player's tick: cadence, draw and quiver; what it looses; pose, preview, HUD.
    pub(super) fn ranged_after_player(&mut self, s: &mut Session, out: &TickOut, dt: f32) {
        let (Some(class), Some(def)) = (s.ranged.class, s.ranged.def()) else {
            return;
        };
        let def = &*def;
        let (free, still, dashing, slow, on_floor) = {
            let p = s.player.bind();
            let c = p.controller();
            (
                p.alive() && s.combat.vitals.is_alive() && !c.busy(),
                p.on_floor() && p.velocity().x.abs() < 5.0,
                c.is_dashing(),
                c.attack_time_mul,
                p.on_floor(),
            )
        };
        let tune = Tune::new(
            class,
            &self.combat_now(s),
            slow,
            s.combat.tuning.combat.attack_buffer * s.timing(),
        );
        let r = &mut s.ranged;
        r.since += dt;
        r.fleet = if dashing || out.events.dashed {
            def.fleet_secs
        } else {
            (r.fleet - dt).max(0.0)
        };
        let trigger = Trigger {
            free: free && r.trigger.free,
            dashed: out.events.dashed,
            still,
            ..r.trigger
        };
        let e = r.shooter.step(def, &tune, trigger, dt);
        if e.began && class == WeaponClass::Bow {
            audio::play(ev::BOW_DRAW);
        }
        if e.ready {
            // (As when a heavy swing is ready.)
            audio::play(ev::UI_MOVE);
            let (feet, facing) = {
                let p = s.player.bind();
                (p.feet(), f32::from(p.facing()))
            };
            s.combat
                .fx
                .bind_mut()
                .play("charge_ready", "", feet, facing);
        }
        if e.empty && !self.opts.bot {
            audio::play(ev::QUIVER_EMPTY);
        }
        // Running Repairs: a dash cranks it.
        let cranked = out.events.dashed
            && s.named.worn.has(Power::RunningRepairs)
            && class == WeaponClass::Arbalest
            && s.ranged.shooter.quiver.give(1) > 0;
        if cranked {
            godot_print!("[named] Running Repairs");
        }
        if e.refilled || cranked {
            audio::play(if class == WeaponClass::Arbalest {
                ev::ARBALEST_READY
            } else {
                ev::QUIVER_REFILL
            });
        }
        if let Some(l) = e.loose {
            let fleet = !on_floor || s.ranged.fleet > 0.0;
            self.ranged_loose(s, class, def, &tune, l, fleet);
        }
        self.ranged_pose(s, class, def);
        self.ranged_preview(s, class, def, &tune);
        let r = &mut s.ranged;
        let q = r.shooter.quiver;
        // (Steps aside for the dialogue box, like the quest tracker.)
        let covered = !s.rpg.hud.is_visible() || s.quests.dialogue_open();
        r.hud.set((!covered).then_some(QuiverView {
            row: match class {
                WeaponClass::Bow => "arrow",
                WeaponClass::Arbalest => "bolt",
                _ => "stone",
            },
            cur: q.cur,
            cap: q.cap,
            armed: q.armed,
            progress: q.progress,
        }));
    }

    /// The aiming pose (`PlayerState::aim`) and the whirl of the sling.
    fn ranged_pose(&mut self, s: &mut Session, class: WeaponClass, def: &RangedDef) {
        let r = &mut s.ranged;
        let draw = r.shooter.draw(def);
        // (Holding the bow after a shot starts the next draw: the release shows first.)
        let phase = if r.since < LOOSE_SECS {
            Some(phase::LOOSE)
        } else if let Some(d) = draw {
            Some(if d >= 1.0 { phase::FULL } else { phase::RAISE })
        } else if r.since < FOLLOW_SECS {
            Some(phase::FOLLOW)
        } else {
            // (The sling hangs loose until it is wound up.)
            ((r.stance || r.stick || r.click.held()) && class != WeaponClass::Sling)
                .then_some(phase::RAISE)
        };
        let dir = match phase {
            Some(phase::LOOSE | phase::FOLLOW) if r.aim.by == By::Keys => r.shown,
            _ => None,
        };
        let dir = dir.unwrap_or(r.aim.dir);
        let aim = phase.map_or(0, |p| ranged::pose(dir, p, class));
        let mut p = s.player.bind_mut();
        p.aim = aim;
        if aim != 0 {
            p.pose = None;
        }
        let hand = whirl_hand(p.feet());
        drop(p);
        let whirl = class == WeaponClass::Sling && draw.is_some();
        audio::set_loop(
            "sling_whirl_me",
            ev::SLING_WHIRL,
            whirl.then_some(hand),
            true,
        );
        if whirl {
            s.ranged.fx.bind_mut().frame.whirls.push(hand);
        }
    }

    /// Friends winding up a sling: the cord and its sound.
    pub(super) fn ranged_remote_whirl(&mut self, s: &mut Session) {
        for (id, p) in &s.remotes {
            let p = p.bind();
            let aim = p.last_state().map_or(0, |st| st.aim);
            let on = aim & 0x20 != 0 && aim >> 3 & 3 <= phase::FULL && p.is_visible_now();
            let was = s.ranged.whirling.iter().position(|w| w == id);
            // (Nothing to do, and no key to build, for the many who don't whirl one.)
            if !on && was.is_none() {
                continue;
            }
            let hand = whirl_hand(p.feet());
            audio::set_loop(
                &format!("sling_whirl_{}", id.0),
                ev::SLING_WHIRL,
                on.then_some(hand),
                false,
            );
            match was {
                Some(i) if !on => {
                    s.ranged.whirling.swap_remove(i);
                }
                None => s.ranged.whirling.push(*id),
                _ => {}
            }
            if on && display::shows_others() {
                s.ranged.fx.bind_mut().frame.whirls.push(hand);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Aiming
    // -----------------------------------------------------------------------------------------

    /// Foes that can be hit and what stands in the way, around the weapon. A sleeping mini-boss draws no
    /// aim (it is only woken on purpose), but with `--mini`, whose bot is sent for it.
    pub(super) fn ranged_scene(&self, s: &Session, range: f32) -> Scene {
        let sleepers = self.opts.mini.is_some();
        let (feet, from, facing) = {
            let p = s.player.bind();
            (p.feet(), p.chest(), p.facing())
        };
        let r = range.min(480.0);
        let area = Rect::new(from.x - r, from.y - r, r * 2.0, r * 2.0);
        let targets = s
            .enemies
            .iter()
            .filter_map(|(id, e)| {
                let vel = lv(e.get_velocity());
                let e = e.bind();
                let b = e.brain();
                let seen = b.draws_aim() || sleepers && b.shows_itself();
                (b.shootable(e.feet(), feet) && seen)
                    .then(|| (id, e.hurtbox(), vel))
                    .filter(|(_, hb, _)| hb.intersects(&area))
                    .map(|(id, hb, vel)| Target {
                        id: id.0,
                        // (An open eye is what everyone aims at.)
                        center: e.weak_spot().map_or(hb.center(), |(r, _)| r.center()),
                        vel,
                    })
            })
            .collect();
        // (In a duel there is one to aim at.)
        let targets = match s.duel_bodies() {
            None => targets,
            Some(b) => b
                .iter()
                .map(|(id, r)| Target {
                    id: id.0,
                    center: r.center(),
                    vel: s.opponent_speed(),
                })
                .collect(),
        };
        let gates = s.zone.props.iter().flat_map(|p| p.closed_gate_rects());
        let solids = s
            .level
            .solids
            .iter()
            .copied()
            .chain(gates)
            .filter(|b| b.intersects(&area))
            .collect();
        Scene {
            feet,
            chest: from,
            facing,
            targets,
            solids,
        }
    }

    /// The shot as it would leave now along `aim`, bent to a foe if one is in its cone.
    fn ranged_launch(
        class: WeaponClass,
        def: &RangedDef,
        scene: &Scene,
        aim: Aim,
        (draw, full): (f32, bool),
        reach: f32,
    ) -> Option<(Flight, Option<Assist>)> {
        let speed = ranged::launch_speed(def, draw, full);
        let grip = scene.feet + ranged::muzzle(aim.dir, scene.facing);
        let mut f = Flight::new(class, full, scene.chest, aim.dir * speed, reach)?;
        f.max_bounces = def.bounces;
        // Against a wall: from the chest, never from inside the rock or beyond it.
        let blocked = [0.35, 0.7, 1.0].into_iter().any(|k| {
            f.pos = scene.chest.lerp(grip, k);
            f.touches(&scene.solids)
        });
        f.pos = if blocked { scene.chest } else { grip };
        // To the pointer from the weapon itself, high enough to come down on it.
        let sight = match aim.by {
            By::Pointer(at) => aim::sight(f.pos, at, aim.dir).map(|line| (at, line)),
            _ => None,
        };
        let line = sight.map_or(aim.dir, |(_, line)| line);
        let bent = ranged::assist(&f, line, &scene.targets, &scene.solids, prefs::aim_assist());
        let dir = match (bent, sight) {
            (Some(a), _) => a.dir,
            (None, Some((at, _))) => aim::arc(f.pos, at, speed, def.gravity),
            // A level throw leaves a little upwards.
            (None, None) if aim.by == By::Keys && line.y.abs() < 0.1 => {
                ranged::turned(line, -def.loft_deg * line.x.signum())
            }
            (None, None) => line,
        };
        f.vel = dir * speed;
        Some((f, bent))
    }

    /// Dots along the flight: in the aiming stance, with the right stick or the mouse, and always
    /// while a sling is wound up (its arc is the hard part).
    fn ranged_preview(
        &mut self,
        s: &mut Session,
        class: WeaponClass,
        def: &RangedDef,
        tune: &Tune,
    ) {
        s.ranged.fx.bind_mut().frame.dots.clear();
        let draw = s.ranged.shooter.draw(def);
        let wanted = s.ranged.stance
            || s.ranged.stick
            || s.ranged.click.held()
            || (class == WeaponClass::Sling && draw.is_some());
        if !wanted || !s.player.bind().alive() || !s.combat.vitals.is_alive() {
            return;
        }
        let power = if def.draw_to_loose {
            (draw.unwrap_or(0.0), draw == Some(1.0))
        } else {
            (1.0, false)
        };
        let scene = self.ranged_scene(s, def.range * tune.reach);
        let aim = s.ranged.aim;
        let Some((mut f, bent)) = Self::ranged_launch(class, def, &scene, aim, power, tune.reach)
        else {
            return;
        };
        let mut fx = s.ranged.fx.bind_mut();
        let dots = &mut fx.frame.dots;
        const GAP: f32 = 14.0;
        let mut next = GAP;
        loop {
            let step = f.step(&scene.solids);
            if let Some(a) = bent
                && (f.pos - a.at).length() < 7.0
            {
                // (The line leads a moving foe; the bracket marks the foe itself.)
                let on = scene.targets.iter().find(|t| t.id == a.id);
                dots.push((on.map_or(a.at, |t| t.center), Dot::Lock));
                break;
            }
            // (The line past the second bounce is a guess nobody aims by.)
            if matches!(step, Step::Hit | Step::Spent) || f.bounces > 1 || dots.len() > 34 {
                dots.push((f.pos, Dot::End));
                break;
            }
            if f.travelled >= next {
                next += GAP;
                dots.push((f.pos, Dot::Line));
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Loosing
    // -----------------------------------------------------------------------------------------

    fn ranged_loose(
        &mut self,
        s: &mut Session,
        class: WeaponClass,
        def: &RangedDef,
        tune: &Tune,
        l: Loose,
        fleet: bool,
    ) {
        let scene = self.ranged_scene(s, def.range * tune.reach);
        let aim = s.ranged.aim;
        let Some((f, bent)) =
            Self::ranged_launch(class, def, &scene, aim, (l.draw, l.full), tune.reach)
        else {
            return;
        };
        let pointed = match aim.by {
            By::Pointer(at) => format!(" to=({:.0},{:.0})", at.x, at.y),
            _ => String::new(),
        };
        let by_keys = aim.by == By::Keys;
        let aim = aim.dir;
        s.ranged.shown = (!by_keys).then_some(aim);
        s.ranged.since = 0.0;
        let air = Self::in_the_air(s);
        let id = weapon_class(Some(class)) | if l.full { 0x80 } else { 0 };
        let pose = ranged::pose(aim, phase::LOOSE, class);
        let paid: Rc<Cell<bool>> = Rc::default();
        for i in 0..l.count {
            let mut f = f.clone();
            let off = f32::from(i) - f32::from(l.count - 1) / 2.0;
            f.vel = ranged::turned(f.vel, off * def.special.spread_deg);
            s.ranged.seq = s.ranged.seq.wrapping_add(1);
            let seq = s.ranged.seq;
            s.send(ClientMsg::Event(GameEvent::ShotLoosed {
                seq,
                shot: id,
                pos: f.pos.arr(),
                vel: f.vel.arr(),
                aim: pose,
            }));
            godot_print!(
                "[ranged] loosed seq={seq} shot={} aim={:.0} draw={:.2}{}{}{pointed}",
                class.name(),
                deg(f.vel),
                l.draw,
                if l.full { " full" } else { "" },
                bent.map_or_else(String::new, |a| format!(" at e={}", a.id)),
            );
            s.ranged.shots.push(Live {
                by: s.my_id.unwrap_or(PlayerId(0)),
                seq,
                mine: true,
                f,
                draw: l.draw,
                fleet,
                air,
                reach: tune.reach,
                last: l.last,
                paid: paid.clone(),
                hits: Rc::default(),
            });
        }
        let (feet, facing) = {
            let p = s.player.bind();
            (p.feet(), p.facing())
        };
        Self::ranged_loose_look(s, class, f.pos, f.vel, None);
        if class == WeaponClass::Arbalest {
            audio::play(ev::ARBALEST_CRANK);
        }
        let kick = match class {
            WeaponClass::Arbalest => 0.12 + if l.full { 0.1 } else { 0.0 },
            _ if l.full => 0.12,
            _ => 0.0,
        };
        if kick > 0.0 {
            s.combat.camera.bind_mut().add_trauma(kick);
        }
        // What a swing sets off, a shot does too.
        s.quests.push(QuestEvent::Action(Action::Slash));
        if l.full {
            godot_print!("[ability] special {}", kit().special(class).name);
            s.quests.push(QuestEvent::Ability {
                id: "special".into(),
            });
        }
        let full_hp = {
            let p = s.player.bind();
            p.hp >= p.max_hp
        };
        if full_hp {
            let d = if aim.y < -0.8 {
                [0, -1]
            } else if aim.y > 0.8 {
                [0, 1]
            } else if aim.x.abs() > 0.05 {
                [if aim.x < 0.0 { -1 } else { 1 }, 0]
            } else {
                [facing, 0]
            };
            Self::kit_throw_wave(s, feet, d);
        }
    }

    /// Release flash and sound (`at`: a friend's, heard from there).
    fn ranged_loose_look(s: &mut Session, class: WeaponClass, pos: V2, vel: V2, at: Option<V2>) {
        let (art, sound) = match class {
            WeaponClass::Bow => ("loose_bow", ev::BOW_LOOSE),
            WeaponClass::Arbalest => ("loose_arbalest", ev::ARBALEST_LOOSE),
            _ => ("loose_sling", ev::SLING_THROW),
        };
        match at {
            Some(p) => audio::play_at(sound, p),
            None => audio::play(sound),
        }
        s.ranged
            .fx
            .bind_mut()
            .loose(art, pos + vel.normalized() * 4.0, vel);
    }

    // -----------------------------------------------------------------------------------------
    // Flight
    // -----------------------------------------------------------------------------------------

    /// Every shot in the air, one tick; ours against foes and enemy projectiles.
    pub(super) fn ranged_tick(&mut self, s: &mut Session, dt: f32) {
        if let Some(n) = self.opts.shot_storm {
            self.ranged_storm(s, n);
        }
        if !s.ranged.shots.is_empty() {
            self.ranged_fly(s, dt);
        }
        let mut fx = s.ranged.fx.clone();
        let mut fx = fx.bind_mut();
        fx.frame.shots.clear();
        let others = display::shows_others();
        let shown = s.ranged.shots.iter().filter(|l| others || l.mine);
        fx.frame.shots.extend(shown.map(|l| {
            let (art, angled) = l.art();
            ShotView {
                art,
                angled,
                pos: l.f.pos,
                dir: l.f.vel,
                age: l.f.age,
                mine: l.mine,
            }
        }));
        fx.tick(dt);
    }

    fn ranged_fly(&mut self, s: &mut Session, dt: f32) {
        let me = s.player.bind().feet();
        let any_mine = s.ranged.shots.iter().any(|l| l.mine);
        let mut gates = std::mem::take(&mut s.ranged.gates);
        let mut foes = std::mem::take(&mut s.ranged.foes);
        let mut strikes = std::mem::take(&mut s.ranged.strikes);
        gates.clear();
        foes.clear();
        strikes.clear();
        if let Some(p) = &s.zone.props {
            gates.extend(p.closed_gate_rects());
        }
        if any_mine {
            foes.extend(s.enemies.iter().filter_map(|(id, e)| {
                let e = e.bind();
                e.brain()
                    .shootable(e.feet(), me)
                    .then(|| (*id, e.hurtbox()))
            }));
            strikes.extend(s.enc.shots.strike_boxes());
            if let Some(b) = s.duel_bodies() {
                foes = b;
            }
        }
        let mut near = std::mem::take(&mut s.ranged.near);
        let mut shots = std::mem::take(&mut s.ranged.shots);
        shots.retain_mut(|l| {
            l.f.nearby(dt + STEP, &s.level.solids, &mut near);
            near.extend_from_slice(&gates);
            l.f.add_time(dt);
            let from = l.f.pos;
            let end = loop {
                if l.mine
                    && let Some(end) = self.ranged_touch(s, l, &foes, &mut strikes)
                {
                    break Some(end);
                }
                if !l.f.due() {
                    break None;
                }
                match l.f.step(&near) {
                    Step::Fly => {}
                    Step::Bounce => {
                        let row = match l.f.bounces {
                            1 => "one",
                            2 => "two",
                            _ => "three",
                        };
                        let _by = fx::by_other(!l.mine);
                        s.ranged.fx.bind_mut().puff("stone_skip", row, l.f.pos);
                        audio::play_at(ev::STONE_SKIP, l.f.pos);
                        if l.mine && !l.f.shard {
                            self.named_skipped(s, l.f.pos);
                        }
                    }
                    Step::Hit => break Some(End::Solid),
                    Step::Spent => break Some(End::Spent),
                }
            };
            if l.mine {
                let (a, b, m) = (from, l.f.pos, l.f.radius + 2.0);
                s.ranged.swept.push(Rect::new(
                    a.x.min(b.x) - m,
                    a.y.min(b.y) - m,
                    (a.x - b.x).abs() + 2.0 * m,
                    (a.y - b.y).abs() + 2.0 * m,
                ));
            }
            if let Some(how) = end {
                self.ranged_end(s, l, how);
            }
            end.is_none()
        });
        // (Splinters were born meanwhile.)
        shots.append(&mut s.ranged.shots);
        s.ranged.shots = shots;
        s.ranged.near = near;
        s.ranged.gates = gates;
        s.ranged.foes = foes;
        s.ranged.strikes = strikes;
    }

    /// What our shot meets where it is now. `Some`: it stops there.
    fn ranged_touch(
        &mut self,
        s: &mut Session,
        l: &Live,
        foes: &[(EntityId, Rect)],
        strikes: &mut Vec<(EntityId, Rect)>,
    ) -> Option<End> {
        let body = l.f.rect();
        if !l.f.shard
            && let Some(i) = strikes.iter().position(|(_, r)| r.intersects(&body))
        {
            let (id, _) = strikes.swap_remove(i);
            // (A Throughbolt goes on through.)
            if self.enc_shoot_down(s, id) && !(l.f.full && l.f.class == WeaponClass::Arbalest) {
                return Some(End::Projectile);
            }
        }
        for (id, _) in foes.iter().filter(|(_, r)| r.intersects(&body)) {
            if l.hits.borrow().contains(id) {
                continue;
            }
            if s.living(*id).is_none() {
                continue;
            }
            l.hits.borrow_mut().push(*id);
            if !self.ranged_hit(s, l, *id, l.f.vel) {
                return Some(End::Shield);
            }
            let def = ranged::ranged(l.f.class)?;
            let through = match l.f {
                Flight { shard: true, .. } => 0,
                Flight { full: true, .. } => def.special.pierce,
                _ => def.pierce,
            };
            if l.hits.borrow().len() > usize::from(through) || l.f.shard {
                return Some(End::Foe);
            }
        }
        None
    }

    /// One of our shots meets the opponent of a duel.
    fn ranged_duel_hit(&mut self, s: &mut Session, l: &Live, push: V2) {
        use crate::logic::duel::weights::Kind;
        let f = &l.f;
        let share = s.ranged.def().map_or(100, |d| {
            ranged::damage_pct(&d, l.draw, l.fleet, l.reach, f.travelled, f.bounces)
        });
        let kind = match f {
            Flight { shard: true, .. } => Kind::Shard,
            Flight { full: true, .. } => Kind::FullShot,
            _ => Kind::Shot,
        };
        let from = f.pos - push.normalized() * 20.0;
        self.duel_weapon(s, kind, share as f32 / 100.0, from, f.pos);
        // (A stone that found them off a wall comes back, as always.)
        let back = s.ranged.def().map_or(0, |d| d.bounce_refund);
        if f.bounces > 0 && !f.shard {
            s.ranged.shooter.quiver.give(back);
        }
    }

    /// What of ours is in the air ends where it is (a duel begins, or a round of it).
    pub(super) fn ranged_spend(&mut self, s: &mut Session) {
        let shots = std::mem::take(&mut s.ranged.shots);
        for l in shots {
            if l.mine {
                self.ranged_end(s, &l, End::Spent);
            } else {
                s.ranged.shots.push(l);
            }
        }
    }

    /// One of our shots hits a foe, pushing it along `push`. False: a guard turned it.
    fn ranged_hit(&mut self, s: &mut Session, l: &Live, eid: EntityId, push: V2) -> bool {
        if eid == super::duel::OPPONENT {
            self.ranged_duel_hit(s, l, push);
            return true;
        }
        let me = s.player.bind().feet();
        let (Some(def), Some((center, feet))) = (
            s.ranged.def(),
            s.enemies.get(&eid).map(|e| {
                let e = e.bind();
                (e.center(), e.feet())
            }),
        ) else {
            return true;
        };
        let def = &*def;
        let f = &l.f;
        let class = f.class;
        // One special, one special's kindle, however many of its arrows land.
        let heavy = f.full && !l.paid.replace(true);
        let (damage, weapon_knock, crit) = self.roll_hit(s);
        let (damage, more_knock, status) = self.kit_blow(s, damage, crit, false, heavy, l.last);
        let worth = if f.shard { 0.4 } else { 1.0 };
        // (A guard's side is decided by the way it flies alone.)
        let turned = s.enemies.get(&eid).is_some_and(|e| {
            let e = e.bind();
            e.brain().blocks_shot(push.normalized(), feet, me)
        });
        let (damage, crit) = if turned {
            (damage, crit)
        } else {
            self.named_blow(s, eid, damage, crit, f.full, None, l.air, worth)
        };
        let status = status.or_else(|| self.prof_coating_hit(s));
        let status = if heavy {
            self.named_limns(s, eid, status)
        } else {
            status
        };
        let mut pct = ranged::damage_pct(def, l.draw, l.fleet, l.reach, f.travelled, f.bounces);
        let mut status = status;
        if f.full {
            let sp = kit().special(class);
            let special = self.character.combat().special_pct;
            pct = pct * sp.power / 100 * special / 100;
            if let Some(st) = sp
                .status
                .as_ref()
                .and_then(|r| ability::resolve_status(r, s.kit.caster.attack, &s.kit.relics))
            {
                let own = super::kit::to_hit_status(st, sp.stacks);
                status = if heavy {
                    self.named_limns(s, eid, Some(own))
                } else {
                    Some(own)
                };
            }
        }
        if f.shard {
            pct = pct * ranged::SHARD_PCT / 100;
        }
        // (A boss's hide: taken off here, so the number shown is what it costs it.)
        let hide = s
            .enemies
            .get(&eid)
            .map_or(100, |e| e.bind().brain().def.shot_pct);
        let damage = damage * pct.max(1) / 100 * hide / 100;
        let damage = self.test_hit_mul(damage.max(1));
        // The Counterpoise's open eye: a shot on its way through it does more.
        let on = f.pos + push.normalized() * 48.0;
        let damage = self.enc_weak_spot(s, eid, damage, true, |eye| {
            crate::logic::enemy_ai::footing::segment_hits(f.pos, on, 4.0, eye)
        });
        Self::named_echo(s, eid, damage);
        // Pushed along the flight: a guard's side decides like a slash from there.
        let c = &s.combat.tuning.combat;
        let mut force = c.knockback_side[0].abs() * weapon_knock.clamp(0.3, 3.0) * more_knock;
        if crit {
            force *= c.crit_knockback_mul;
        }
        if f.full {
            force *= c.heavy_knock_mul;
        }
        if f.shard {
            force *= 0.4;
        }
        force *= 0.5 + 0.5 * l.draw;
        let knock = push.normalized() * force;
        let seq = Self::next_hit_seq(s);
        s.combat.last_fight_t = s.time;
        let blocked = s.enemies.get(&eid).and_then(|e| {
            let e = e.bind();
            e.brain().blocks_shot(knock, feet, me).then(|| {
                e.brain()
                    .def
                    .sounds
                    .block
                    .clone()
                    .unwrap_or_else(|| ev::CLANK.to_owned())
            })
        });
        if let Some(sound) = blocked {
            audio::play_at(&sound, center);
            godot_print!("[combat] blocked by e={} (shield)", eid.0);
            self.send_enemy_hit(s, seq, eid, damage, crit, knock);
            return false;
        }
        Self::named_goes_on(s, eid, damage);
        // Feedback in proportion: an arrow taps, a bolt thumps. The archer stands far off, so
        // the foe stops longer than they do.
        let weight = match class {
            _ if f.shard => 0.3,
            WeaponClass::Bow => 0.6,
            WeaponClass::Arbalest => 1.1,
            _ => 0.8,
        };
        let hs = &s.combat.tuning.hitstop;
        let stop = if crit { hs.crit } else { hs.hit } * weight;
        let sh = &s.combat.tuning.shake;
        let trauma = if crit { sh.crit } else { sh.hit } * weight * 0.8;
        self.combat_shot_stop(s, stop * 0.35);
        s.combat.camera.bind_mut().add_trauma(trauma);
        if let Some(e) = s.enemies.get_mut(&eid) {
            e.bind_mut().flash();
        }
        s.hold_foe(eid, stop);
        audio::play_at(ev::SHOT_HIT_FLESH, center);
        s.ranged
            .fx
            .bind_mut()
            .impact("shot_hit", "flesh", f.pos, push);
        let fb = s.combat.tuning.feedback.clone();
        let shown = self.coop_kindred_preview(s, eid, damage);
        // (Less behind a guard; the full damage is sent, the zone takes off the same.)
        let shown = s.enemies.get(&eid).map_or(shown, |e| {
            let e = e.bind();
            let b = e.brain();
            b.worth(b.shot_damage(shown, feet, me), knock)
        });
        {
            let mut fx = s.combat.fx.bind_mut();
            if crit {
                fx.weapon_hit(center, knock, true, Some(class));
            }
            fx.damage_number(
                center - V2::new(0.0, 10.0),
                shown,
                crit,
                false,
                fb.damage_number_life,
                fb.damage_number_rise,
            );
        }
        godot_print!(
            "[ranged] hit e={} seq={} dist={:.0} bounces={} dmg={damage}{}{}",
            eid.0,
            l.seq,
            f.travelled,
            f.bounces,
            if f.full { " full" } else { "" },
            if f.shard { " shard" } else { "" },
        );
        // A stone that found its foe off a wall comes back.
        if f.bounces > 0 && !f.shard && s.ranged.shooter.quiver.give(def.bounce_refund) > 0 {
            audio::play(ev::QUIVER_REFILL);
        }
        self.skills_weapon_hit(s, eid, damage);
        self.challenges_weapon_landed(s, l.air);
        self.send_enemy_hit_ex(s, seq, eid, damage, crit, knock, status);
        true
    }

    /// A shot is over: what it leaves, and (ours) word to the others.
    fn ranged_end(&mut self, s: &mut Session, l: &Live, how: End) {
        let _by = fx::by_other(!l.mine);
        let (pos, dir) = (l.f.pos, l.f.vel);
        if l.mine
            && l.f.class == WeaponClass::Bow
            && matches!(how, End::Solid | End::Spent)
            && l.hits.borrow().is_empty()
        {
            self.named_homesick(s, pos);
        }
        if l.mine && !l.f.shard {
            s.send(ClientMsg::Event(GameEvent::ShotEnded {
                seq: l.seq,
                pos: pos.arr(),
                how: how as u8,
            }));
            godot_print!(
                "[ranged] ended seq={} how={} at=({:.0},{:.0})",
                l.seq,
                how.name(),
                pos.x,
                pos.y
            );
        }
        {
            let mut fx = s.ranged.fx.bind_mut();
            match how {
                End::Solid => {
                    fx.impact("shot_hit", "stone", pos, dir);
                    let shaft = match l.f.class {
                        WeaponClass::Bow => Some("arrow"),
                        WeaponClass::Arbalest => Some("bolt"),
                        _ => None,
                    };
                    if let Some(row) = shaft {
                        // (The hole is where the point went in, a little further on.)
                        fx.impact("shot_stuck", row, pos + dir.normalized() * 3.0, dir);
                    }
                }
                End::Shield => fx.impact("shot_hit", "shield", pos, dir),
                // (Ours showed it with the hit.)
                End::Foe if !l.mine => fx.impact("shot_hit", "flesh", pos, dir),
                _ => {}
            }
        }
        match how {
            End::Solid if !l.f.shard => audio::play_at(ev::SHOT_HIT_STONE, pos),
            End::Shield => audio::play_at(ev::SHOT_HIT_SHIELD, pos),
            End::Foe if !l.mine => audio::play_at(ev::SHOT_HIT_FLESH, pos),
            End::Projectile => audio::play_at(ev::CLANK, pos),
            _ => {}
        }
        if l.f.full && !l.f.shard && l.f.class == WeaponClass::Sling && how != End::Spent {
            self.ranged_burst(s, l);
        }
    }

    /// The Shatterstone breaks: everything in its circle, and splinters that fly on.
    fn ranged_burst(&mut self, s: &mut Session, l: &Live) {
        let at = l.f.pos;
        s.ranged.fx.bind_mut().puff("stone_burst", "", at);
        audio::play_at(ev::STONE_SHATTER, at);
        if l.mine {
            let me = s.player.bind().feet();
            let radius = kit().special(l.f.class).radius.max(8.0);
            let one = s.duel_bodies();
            let caught: Vec<(EntityId, V2)> = s
                .enemies
                .iter()
                .filter_map(|(id, e)| {
                    let e = e.bind();
                    let hb = e.hurtbox();
                    (e.brain().shootable(e.feet(), me)
                        && !l.hits.borrow().contains(id)
                        && ability::circle_hits_rect(at, radius, &hb))
                    .then(|| (*id, hb.center() - at))
                })
                .collect();
            let caught = match one {
                None => caught,
                Some(b) => b
                    .into_iter()
                    .filter(|(id, hb)| {
                        !l.hits.borrow().contains(id) && ability::circle_hits_rect(at, radius, hb)
                    })
                    .map(|(id, hb)| (id, hb.center() - at))
                    .collect(),
            };
            for (id, away) in caught {
                l.hits.borrow_mut().push(id);
                self.ranged_hit(s, l, id, away);
            }
        }
        let n = ranged::ranged(l.f.class).map_or(0, |d| d.special.burst_shards);
        for i in 0..n {
            if let Some(mut f) = Flight::splinter(at, i, n) {
                // (As worth as the stone was.)
                f.bounces = l.f.bounces;
                f.max_bounces = l.f.bounces;
                f.full = true;
                s.ranged.shots.push(Live {
                    by: l.by,
                    seq: l.seq,
                    f,
                    hits: l.hits.clone(),
                    paid: l.paid.clone(),
                    ..*l
                });
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Friends' shots
    // -----------------------------------------------------------------------------------------

    pub(super) fn ranged_on_event(&mut self, s: &mut Session, from: PlayerId, ev: GameEvent) {
        match ev {
            GameEvent::ShotLoosed {
                seq,
                shot,
                pos,
                vel,
                ..
            } => {
                let known = |l: &Live| !l.mine && l.by == from;
                if s.ranged.shots.iter().any(|l| known(l) && l.seq == seq) {
                    return;
                }
                let Some(f) = Flight::remote(shot, pos, vel) else {
                    return;
                };
                // Bounded, whatever arrives: the oldest make room.
                let shots = &mut s.ranged.shots;
                if shots.iter().filter(|l| known(l)).count() >= MAX_PER_FRIEND {
                    if let Some(i) = shots.iter().position(known) {
                        shots.remove(i);
                    }
                } else if shots.len() >= MAX_SHOTS {
                    return;
                }
                godot_print!(
                    "[ranged] remote shot by #{} seq={seq} shot={}{}",
                    from.0,
                    f.class.name(),
                    if f.full { " full" } else { "" }
                );
                Self::ranged_loose_look(s, f.class, f.pos, f.vel, Some(f.pos));
                s.ranged.shots.push(Live {
                    by: from,
                    seq,
                    mine: false,
                    f,
                    draw: 0.0,
                    fleet: false,
                    air: false,
                    reach: 1.0,
                    last: false,
                    paid: Rc::default(),
                    hits: Rc::default(),
                });
            }
            GameEvent::ShotEnded { seq, pos, how } => {
                let how = End::from_u8(how);
                godot_print!(
                    "[ranged] remote ended by #{} seq={seq} how={}",
                    from.0,
                    how.name()
                );
                // (Unknown: it ended against a wall here already, or began before we came.)
                let Some(i) = s
                    .ranged
                    .shots
                    .iter()
                    .position(|l| !l.mine && !l.f.shard && l.by == from && l.seq == seq)
                else {
                    return;
                };
                let mut l = s.ranged.shots.swap_remove(i);
                let pos = V2::from_arr(pos);
                // Where they saw it stop, if that can be true at all.
                if pos.x.is_finite() && pos.y.is_finite() && (pos - l.f.pos).length() < 600.0 {
                    l.f.pos = pos;
                }
                self.ranged_end(s, &l, how);
            }
            _ => {}
        }
    }

    pub(super) fn ranged_on_player_left(&mut self, s: &mut Session, id: PlayerId) {
        s.ranged.shots.retain(|l| l.mine || l.by != id);
        s.ranged.whirling.retain(|w| *w != id);
        let key = format!("sling_whirl_{}", id.0);
        audio::set_loop(&key, ev::SLING_WHIRL, None, false);
    }

    /// We left the zone: every shot stays behind.
    pub(super) fn ranged_zone_reset(&mut self, s: &mut Session) {
        s.ranged.shots.clear();
        s.ranged.swept.clear();
        s.ranged.fx.bind_mut().clear();
        s.ranged.refill();
        let ids: Vec<PlayerId> = s.remotes.keys().copied().collect();
        for id in ids {
            self.ranged_on_player_left(s, id);
        }
    }

    // -----------------------------------------------------------------------------------------
    // The test bot
    // -----------------------------------------------------------------------------------------

    /// `--bot --fight` with a ranged weapon: keeps its distance, lines up one of the eight
    /// directions, draws, falls back when crowded, closes in when there is no line. `None`: no
    /// such weapon, or nobody to shoot at.
    pub(super) fn ranged_bot(&self, s: &mut Session, dt: f32) -> Option<MoveInput> {
        let (class, def) = (s.ranged.class?, s.ranged.def()?);
        let def = &*def;
        let (me, on_floor, wall, vx) = {
            let p = s.player.bind();
            let v = p.velocity();
            (p.feet(), p.on_floor(), p.wall(), v.x)
        };
        let tune = Tune::new(class, &self.character.combat(), 1.0, 0.0);
        let (crowd, far) = match class {
            WeaponClass::Bow => (48.0, 150.0),
            WeaponClass::Arbalest => (64.0, 220.0),
            _ => (48.0, 150.0),
        };
        let now = s.time;
        s.ranged.bot_skip.retain(|(_, until)| *until > now);
        let mini = self.bot_after_mini(s);
        let (id, foe) = s
            .enemies
            .iter()
            .filter(|(id, e)| {
                let e = e.bind();
                e.brain().shootable(e.feet(), me)
                    && e.brain().shows_itself()
                    && super::combat::bot_fights(&e, mini)
                    && (!mini || e.brain().def.is_mini())
                    && !s.ranged.bot_skip.iter().any(|(b, _)| b == *id)
            })
            .map(|(id, e)| (*id, e.bind().feet()))
            .min_by(|(_, a), (_, b)| {
                let d = |p: &V2| (p.x - me.x).abs() + (p.y - me.y).abs() * 2.0;
                d(a).total_cmp(&d(b))
            })?;
        s.ranged.bot_lost += dt;
        if s.ranged.bot_lost > 4.0 {
            // Down a pit, behind a wall: someone else.
            s.ranged.bot_lost = 0.0;
            s.ranged.bot_skip.push((id, now + 8.0));
        }
        let (dx, dy) = (foe.x - me.x, foe.y - me.y);
        let r = &mut s.ranged;
        r.bot_t -= dt;
        r.bot_flee -= dt;
        let mut input = MoveInput::default();
        // Crowded: a dash and a few steps back (it hands an arrow back), then shoot again.
        if r.bot_flee > 0.0 && wall == 0 {
            input.x = -dx.signum();
            return Some(input);
        }
        if dx.abs() < crowd && dy.abs() < 48.0 && r.bot_flee < -1.4 && on_floor {
            r.bot_flee = 0.45;
            input.x = -dx.signum();
            input.dash_pressed = true;
            return Some(input);
        }
        let draw = r.shooter.draw(def);
        if r.bot_t <= 0.0 {
            r.bot_t = 0.07;
            let power = if def.draw_to_loose {
                (draw.unwrap_or(0.0).max(0.8), draw == Some(1.0))
            } else {
                (1.0, false)
            };
            let scene = self.ranged_scene(s, def.range * tune.reach);
            let mut best = None;
            for (x, up, down) in [
                (dx.signum(), false, false),
                (dx.signum(), true, false),
                (dx.signum(), false, true),
                (0.0, true, false),
                (0.0, false, true),
            ] {
                let aim = Aim::keys(ranged::keys_aim(x, up, down, on_floor, scene.facing));
                let shot = Self::ranged_launch(class, def, &scene, aim, power, tune.reach);
                let Some((flight, bent)) = shot else { continue };
                if bent.is_some() {
                    best = best.or(Some((x, up, down)));
                } else if def.bounces > 0
                    && !s.ranged.bot_n.is_multiple_of(3)
                    && banks(flight, &scene, id.0)
                {
                    // Off the floor or a wall: worth more.
                    best = Some((x, up, down));
                    break;
                }
            }
            s.ranged.bot_aim = best;
        }
        let r = &mut s.ranged;
        if let Some((x, up, down)) = r.bot_aim {
            r.bot_lost = 0.0;
            input.x = x;
            input.up = up;
            input.down = down;
            input.aim = true;
            let ready = r.shooter.ready();
            if def.draw_to_loose {
                // Every other shot fully drawn.
                let want = if r.bot_n.is_multiple_of(2) { 1.0 } else { 0.8 };
                input.attack_held = draw.is_none_or(|d| d < want);
                if !input.attack_held {
                    r.bot_n += 1;
                }
            } else if draw.is_some() {
                input.attack_held = draw != Some(1.0);
            } else if ready {
                r.bot_n += 1;
                input.attack_pressed = true;
                // Now and then the Fantail.
                input.attack_held = r.bot_n.is_multiple_of(4);
            }
            return Some(input);
        }
        // No line: keep the draw and find one.
        input.attack_held = draw.is_some();
        if dx.abs() > 20.0 || dy.abs() < 30.0 {
            let back = dx.abs() < crowd;
            input.x = if back { -dx.signum() } else { dx.signum() };
        }
        let stuck = on_floor && vx.abs() < 5.0;
        let hop = dy < -20.0 || stuck || dx.abs() > far;
        if hop && on_floor && s.combat.bot_ready_to_hop() {
            input.jump_pressed = true;
        }
        input.jump_held = s.combat.bot_hopping();
        Some(input)
    }
}

/// A throw that finds foe `id` after a bounce.
fn banks(mut f: Flight, scene: &Scene, id: u32) -> bool {
    let Some(t) = scene.targets.iter().find(|t| t.id == id) else {
        return false;
    };
    while !matches!(f.step(&scene.solids), Step::Hit | Step::Spent) {
        if (f.pos - t.center).length() < 9.0 {
            return f.bounces > 0;
        }
    }
    false
}

/// Where the cord whirls: over the raised hand.
fn whirl_hand(feet: V2) -> V2 {
    feet + V2::new(0.0, -38.0)
}
