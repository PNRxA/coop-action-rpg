//! Focuses in play (a child module of `game`; rules in `logic/magic.rs`, design in
//! docs/MAGIC.md): input to casts, the wisp we steer, needles, coals, knots and burning ground
//! (ours and our friends'), what ours hit, the marks they leave, the pose, sounds and the glow
//! on the HUD.
//!
//! As with shots, our client alone tests what we cast against foes; hits take the same road as
//! slashes (`send_enemy_hit_ex`). Everyone else flies the same needle or coal from `FocusCast`,
//! learns from `FocusLit` what became of it, and sees our wisp in `PlayerState::wisp`.

use std::collections::HashMap;
use std::rc::Rc;

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId};
use godot::classes::{CanvasLayer, Node2D};
use godot::prelude::*;

use super::ranged::{Scene, right_stick};
use super::{Game, Session, left_button};
use crate::logic::audio::ev;
use crate::logic::coop::{HitStatus, weapon_class, weapon_from_id};
use crate::logic::enemy_ai::{HitResult, footing::segment_hits};
use crate::logic::hands::Body;
use crate::logic::kit::ability;
use crate::logic::kit::data::StatusKind;
use crate::logic::kit::kit;
use crate::logic::kit::relic::Bonuses;
use crate::logic::magic::{
    self, Bolt, BoltStep, Focus, Knot, LIMNS, Lit, MagicDef, NO_STATUS, STRIKES, Smoulder, THREAD,
    Trigger, Tune, Wisp, split_status,
};
use crate::logic::math::{Rect, V2};
use crate::logic::movement::MoveInput;
use crate::logic::quests::QuestEvent;
use crate::logic::quests::data::Action;
use crate::logic::ranged::{self, STEP, phase};
use crate::logic::stats::WeaponClass;
use crate::nodes::audio;
use crate::nodes::glow_hud::{GlowHud, GlowView};
use crate::nodes::lv;
use crate::nodes::magic_fx::{MagicFx, Ornament, Tied, View};
use crate::nodes::{prefs, speech};

/// Bolts kept in the air and lights kept lit per friend (more than anyone can honestly have).
const MAX_PER_FRIEND: usize = 12;
const MAX_LIGHTS: usize = 6;
/// A friend's light nobody told us the end of goes out after this long.
const FRIEND_SECS: f32 = 10.0;
/// How long the release and the follow-through are shown.
const LOOSE_SECS: f32 = 0.12;
const FOLLOW_SECS: f32 = 0.3;
/// Glow the wisp takes on when it eats an enemy's projectile.
const EATEN: f32 = 9.0;

struct LiveBolt {
    by: PlayerId,
    seq: u32,
    mine: bool,
    b: Bolt,
    /// Damage of the glow it was cast in, percent.
    pct: i32,
    /// Cast off the ground (challenges: a hit counts by where the caster was then).
    air: bool,
    /// Foes it has struck.
    hits: Vec<EntityId>,
}

/// What a friend has lit, as far as we were told.
#[derive(Default)]
struct Friend {
    knots: Vec<Knot>,
    smoulders: Vec<Smoulder>,
    /// Where we show their wisp (it glides to where they last said it was).
    wisp: Option<V2>,
    glow: u8,
    /// The focus they last cast with (their weapon's look may be hidden or another's).
    class: Option<WeaponClass>,
}

/// One hit of a focus.
struct Blow {
    /// Percent of the weapon's own hit.
    pct: i32,
    /// Which way it pushes, and how hard next to a slash.
    push: V2,
    force: f32,
    /// Share of a blow it is for kindle and relics' chances.
    worth: f32,
    /// The special (its kindle, its status).
    special: bool,
    /// Where it lands.
    at: V2,
    what: &'static str,
    status: Option<HitStatus>,
    /// Off the ground (never for what burns or echoes by itself).
    air: bool,
}

pub(super) struct MagicSession {
    /// The wielded focus (`None`: another weapon).
    class: Option<WeaponClass>,
    /// Its numbers with our skills and relics in them.
    tuned: Option<Rc<MagicDef>>,
    focus: Focus,
    trigger: Trigger,
    /// Where the aim points (unit vector); whether the keys chose it; where the wisp is steered
    /// (`None`: by its own nose).
    aim: V2,
    by_keys: bool,
    steer: Option<V2>,
    stance: bool,
    stick: bool,
    mouse: bool,
    since: f32,
    seq: u32,
    wisp: Option<Wisp>,
    bolts: Vec<LiveBolt>,
    knots: Vec<Knot>,
    smoulders: Vec<Smoulder>,
    /// Foes a smoulder bit: seconds until the next bite.
    bites: HashMap<EntityId, f32>,
    friends: HashMap<PlayerId, Friend>,
    /// Foes we limned (seconds we count it as ours).
    mine: HashMap<EntityId, f32>,
    /// Foes that can't be limned again yet (session time).
    rest: HashMap<EntityId, f32>,
    fx: Gd<MagicFx>,
    hud: GlowHud,
    /// Test bot: next look, the aim, casts so far, getting away.
    bot_t: f32,
    bot_aim: Option<(f32, bool, bool)>,
    bot_n: u32,
    bot_flee: f32,
}

impl MagicSession {
    pub(super) fn new(world_root: &mut Gd<Node2D>, layer: &mut Gd<CanvasLayer>) -> Self {
        let mut fx = MagicFx::new_alloc();
        fx.set_name("MagicFx");
        world_root.add_child(&fx);
        Self {
            class: None,
            tuned: None,
            focus: Focus::default(),
            trigger: Trigger::default(),
            aim: V2::new(1.0, 0.0),
            by_keys: true,
            steer: None,
            stance: false,
            stick: false,
            mouse: false,
            since: 100.0,
            seq: 0,
            wisp: None,
            bolts: Vec::new(),
            knots: Vec::new(),
            smoulders: Vec::new(),
            bites: HashMap::new(),
            friends: HashMap::new(),
            mine: HashMap::new(),
            rest: HashMap::new(),
            fx,
            hud: GlowHud::new(layer),
            bot_t: 0.0,
            bot_aim: None,
            bot_n: 0,
            bot_flee: 0.0,
        }
    }

    pub(super) fn free(&mut self) {
        self.hud.free();
    }

    /// Casts made this session.
    pub(super) fn casts(&self) -> u32 {
        self.seq
    }

    fn def(&self) -> Option<Rc<MagicDef>> {
        self.class.and(self.tuned.clone())
    }

    /// Gear, skills or relics changed (`kit_refresh`).
    pub(super) fn retune(&mut self, class: Option<WeaponClass>, b: &Bonuses) {
        self.tuned = class
            .and_then(|c| crate::logic::magic_build::tuned(c, b))
            .map(Rc::new);
    }

    /// A focus is in hand.
    pub(super) fn wielded(&self) -> bool {
        self.class.is_some()
    }

    /// The focus is up: aiming, casting, steering (Up is a direction then, not "use").
    pub(super) fn aiming(&self) -> bool {
        self.class.is_some()
            && (self.stance
                || self.stick
                || self.mouse
                || self.since < FOLLOW_SECS
                || self.focus.wisp_out()
                || self.trigger.held)
    }

    /// What the options for the hands need to know of the focus.
    pub(super) fn in_hand(&self, body: Body) -> Body {
        match (self.class, self.def()) {
            (Some(c), Some(d)) => self.focus.in_hand(c, &d, body),
            _ => body,
        }
    }

    /// The focus as a bot sees it.
    pub(super) fn state(&self) -> Option<magic::Wielded> {
        let (class, def) = (self.class?, self.def()?);
        let lights = match class {
            WeaponClass::Spindle => self.knots.len(),
            WeaponClass::Censer => self.smoulders.len(),
            _ => usize::from(self.wisp.is_some()),
        };
        Some(magic::Wielded {
            class,
            glow: self.focus.glow.cur,
            bright_from: def.glow.bright_from,
            dark: self.focus.glow.out(),
            charge: self.focus.charge(&def.focus),
            ready: self.focus.ready(),
            lights: lights as u8,
            capacity: class.params().combo,
            wisp: self.wisp.as_ref().filter(|w| !w.home).map(|w| w.pos),
            knots: self.knots.clone(),
            smoulders: self.smoulders.clone(),
        })
    }

    /// What of ours and our friends' is about (debug view): wisps, bolts, burning ground.
    pub(super) fn shapes(&self) -> impl Iterator<Item = (Rect, bool)> + '_ {
        let def = self.def();
        let r = def.as_ref().map_or(26.0, |d| d.focus.light_radius);
        let wisp = def.and_then(|d| self.wisp.as_ref().map(|w| (w.rect(&d.focus), true)));
        self.bolts
            .iter()
            .map(|l| (l.b.f.rect(), l.mine))
            .chain(self.smoulders.iter().map(move |s| (s.rect(r), true)))
            .chain(wisp)
    }

    /// Where burning ground lies: ours, or friend `of`'s.
    pub(super) fn hearths(&self, of: Option<PlayerId>) -> Vec<V2> {
        match of {
            None => self.smoulders.iter().map(|s| s.pos).collect(),
            Some(id) => self
                .friends
                .get(&id)
                .map(|f| f.smoulders.iter().map(|s| s.pos).collect())
                .unwrap_or_default(),
        }
    }

    /// Foe `id` takes a light of ours now (one that no focus of ours lit): it counts as ours.
    pub(super) fn lights(&mut self, id: EntityId, now: f32) -> bool {
        if self.rest.get(&id).is_some_and(|t| *t > now) {
            return false;
        }
        let secs = magic::magic(WeaponClass::Wisplamp).map_or(5.0, |d| d.limn.secs);
        self.mine.insert(id, secs + 1.0);
        true
    }

    /// An ability of ours went off: it draws glow off.
    pub(super) fn ability_cast(&mut self) {
        if let Some(d) = self.def() {
            self.focus.vent(d.glow.ability_vent);
        }
    }

    /// A made-up glow for the UI tour, which stays as it is.
    pub(super) fn tour_glow(&mut self, cur: f32, dark: f32) {
        self.focus.glow.pretend(cur, dark);
    }

    pub(super) fn focus(&self) -> &Focus {
        &self.focus
    }

    /// (Whatever was lit is out by now.)
    pub(super) fn set_focus(&mut self, f: Focus) {
        let glow = f.glow;
        self.focus = Focus::default();
        self.focus.glow = glow;
    }

    /// A cold focus, for a new round of a duel.
    pub(super) fn cool(&mut self) {
        self.focus = Focus::default();
    }

    /// The developer cheat `infinite`: it never goes out.
    pub(super) fn refill(&mut self) {
        let g = &mut self.focus.glow;
        g.dark = 0.0;
        g.cur = g.cur.min(90.0);
    }
}

/// (For who reads by ear; bright and dark also have a caption and a shape on the meter.)
fn say_dark() {
    speech::say_as("glow", "The focus is dark", speech::Priority::Normal);
}

fn no_status() -> HitStatus {
    HitStatus {
        status: NO_STATUS,
        secs: 0.0,
        power: 0,
        stacks: 0,
    }
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------------------------

    /// After `ranged_input`, before the player's tick: which focus, where it points.
    pub(super) fn magic_input(&mut self, s: &mut Session, mut input: MoveInput) -> MoveInput {
        let class = self.weapon_class().filter(|c| c.is_magic());
        if class != s.magic.class {
            self.magic_wield(s, class);
        }
        if class.is_none() {
            return input;
        }
        let captured = self.weapon_captured(s);
        let bearer = Self::trials_blocks_casts(s);
        let live = !self.opts.bot && !captured && !bearer;
        // (A stick that walks doesn't aim: a layout for the right half of a gamepad.)
        if live && !prefs::right_stick_moves() {
            input.stick = ranged::stick_aim(right_stick(), s.magic.stick);
        }
        // The left mouse button casts at the pointer (`magic_click`).
        let mouse = live && self.magic_mouse(s);
        let (on_floor, facing, chest, pointer) = {
            let p = s.player.bind();
            let pointer = mouse.then(|| lv(s.player.get_global_mouse_position()));
            (p.on_floor(), p.facing(), p.chest(), pointer)
        };
        let m = &mut s.magic;
        m.mouse = mouse;
        let pushed = input.stick.is_some();
        let push = pushed && !m.stick;
        m.stick = pushed;
        m.stance = input.aim && !captured;
        m.by_keys = !pushed && pointer.is_none();
        let keyed = input.x.abs() > 0.2 || input.up || input.down;
        m.aim = pointer
            .map(|p| (p - chest).normalized())
            .filter(|d| *d != V2::ZERO)
            .or(input.stick)
            .unwrap_or_else(|| ranged::keys_aim(input.x, input.up, input.down, on_floor, facing));
        m.steer = match (pointer, &m.wisp) {
            (Some(p), Some(w)) => {
                let d = p - w.pos;
                (d.length() > 5.0).then(|| d.normalized())
            }
            _ => input.stick.or_else(|| {
                keyed.then(|| ranged::keys_aim(input.x, input.up, input.down, false, facing))
            }),
        };
        let button = input.attack_held || input.attack_pressed;
        m.trigger = Trigger {
            pressed: input.attack_pressed || push,
            held: button || pushed,
            rapid: pushed && !button,
            free: !captured && !bearer,
            lit: false,
        };
        let face = (m.stance || pushed || mouse).then(|| {
            if m.aim.x.abs() < 0.05 {
                facing
            } else if m.aim.x < 0.0 {
                -1
            } else {
                1
            }
        });
        if m.stance && on_floor {
            // Feet planted: the direction keys only aim, or steer.
            input.x = 0.0;
        }
        let charged = m.def().is_some_and(|d| m.focus.charged(&d.focus));
        let mut p = s.player.bind_mut();
        let ctl = p.controller_mut();
        // (Attack belongs to the focus; nothing swings.)
        ctl.ranged = true;
        ctl.aim_face = face;
        ctl.aim_speed = 1.0;
        ctl.drawn = charged;
        input
    }

    fn magic_mouse(&self, s: &Session) -> bool {
        s.magic.wielded() && self.mouse_free(s) && left_button()
    }

    /// The left mouse button is down with a focus in hand; whether it just went down.
    pub(super) fn magic_click(&self, s: &Session) -> Option<bool> {
        self.magic_mouse(s).then_some(!s.magic.mouse)
    }

    /// Another weapon: what we had lit goes out.
    fn magic_wield(&mut self, s: &mut Session, class: Option<WeaponClass>) {
        self.magic_put_out(s);
        s.magic.class = class;
        s.magic.retune(class, &self.character.bonuses());
        // (The glow stays: changing back and forth cools nothing.)
        let glow = s.magic.focus.glow;
        s.magic.focus = Focus::default();
        s.magic.focus.glow = glow;
        audio::set_loop("wisp_hum_me", ev::WISP_HUM, None, true);
        let shoots = s.ranged.wielded();
        let mut p = s.player.bind_mut();
        p.wisp = None;
        if class.is_none() {
            p.glow = 0;
            if !shoots {
                p.aim = 0;
                let ctl = p.controller_mut();
                ctl.ranged = false;
                ctl.aim_face = None;
                ctl.drawn = false;
            }
        }
        drop(p);
        if class.is_none() {
            s.magic.hud.set(None);
        }
    }

    /// Everything of ours goes out, and the others hear of it.
    pub(super) fn magic_put_out(&mut self, s: &mut Session) {
        if let Some(w) = s.magic.wisp.take() {
            s.magic.fx.bind_mut().once("wisp_out", "", w.pos);
        }
        for sm in std::mem::take(&mut s.magic.smoulders) {
            Self::magic_smoulder_ends(s, sm.pos);
        }
        for (foe, _) in magic::knotted(&std::mem::take(&mut s.magic.knots)) {
            Self::magic_send_lit(s, 0, V2::ZERO, Some(EntityId(foe)), Lit::Out as u8);
        }
        s.magic.bites.clear();
        let bolts = std::mem::take(&mut s.magic.bolts);
        for l in bolts {
            if l.mine {
                Self::magic_send_lit(s, l.seq, l.b.f.pos, None, Lit::Gone as u8);
            } else {
                s.magic.bolts.push(l);
            }
        }
    }

    fn magic_smoulder_ends(s: &mut Session, at: V2) {
        s.magic.fx.bind_mut().once("smoulder_out", "", at);
        Self::magic_send_lit(s, 0, at, None, Lit::Out as u8);
    }

    fn magic_send_lit(s: &mut Session, seq: u32, pos: V2, entity: Option<EntityId>, how: u8) {
        s.send(ClientMsg::Event(GameEvent::FocusLit {
            seq,
            pos: pos.arr(),
            entity,
            how,
        }));
    }

    /// After the player's tick: cadence, glow, what is cast; pose and HUD.
    pub(super) fn magic_after_player(&mut self, s: &mut Session, dt: f32) {
        let (Some(class), Some(def)) = (s.magic.class, s.magic.def()) else {
            return;
        };
        let def = &*def;
        let (free, slow) = {
            let p = s.player.bind();
            let c = p.controller();
            (
                p.alive() && s.combat.vitals.is_alive() && !c.busy(),
                c.attack_time_mul,
            )
        };
        // (Steering goes on through a dash: only a blow, a stagger or a menu breaks it.)
        let dashing = s.player.bind().controller().is_dashing();
        let free = free || (dashing && class == WeaponClass::Wisplamp && s.magic.focus.wisp_out());
        let tune = Tune::new(
            class,
            &self.combat_now(s),
            slow,
            s.combat.tuning.combat.attack_buffer * s.timing(),
        )
        .with_help(prefs::aim_assist());
        let pullable = s
            .magic
            .knots
            .iter()
            .any(|k| Self::magic_reaches(s, EntityId(k.foe)));
        let m = &mut s.magic;
        m.since += dt;
        let trigger = Trigger {
            free: free && m.trigger.free,
            lit: match class {
                WeaponClass::Spindle => pullable,
                WeaponClass::Censer => !m.smoulders.is_empty(),
                _ => m.wisp.is_some(),
            },
            ..m.trigger
        };
        // (What a cast is worth is settled before it heats the focus.)
        let pct = m.focus.glow.damage_pct(&def.glow);
        let e = m.focus.step(class, def, &tune, trigger, dt);
        let (feet, facing) = {
            let p = s.player.bind();
            (p.feet(), p.facing())
        };
        if e.ready {
            audio::play(ev::UI_MOVE);
            s.combat
                .fx
                .bind_mut()
                .play("charge_ready", "", feet, f32::from(facing));
        }
        if e.empty && !self.opts.bot {
            audio::play(ev::QUIVER_EMPTY);
        }
        if e.bright {
            audio::play(ev::GLOW_BRIGHT);
        }
        if e.cast {
            self.magic_cast(s, class, def, &tune, pct);
        }
        if e.recall
            && let Some(w) = &mut s.magic.wisp
        {
            w.home = true;
            godot_print!("[magic] wisp home from=({:.0},{:.0})", w.pos.x, w.pos.y);
        }
        if let Some((strength, bright)) = e.special {
            self.magic_special(s, class, def, strength, bright);
        }
        if e.guttered {
            godot_print!("[magic] guttered");
            audio::play(ev::GLOW_GUTTER);
            say_dark();
            let hand = focus_hand(feet, s.magic.aim, facing);
            s.magic.fx.bind_mut().once("glow_gutter", "", hand);
            if let Some(w) = s.magic.wisp.take() {
                s.magic.fx.bind_mut().once("wisp_out", "", w.pos);
            }
        }
        self.magic_pose(s, class, def);
        let m = &mut s.magic;
        let g = m.focus.glow;
        let covered = !s.rpg.hud.is_visible() || s.quests.dialogue_open();
        m.hud.set((!covered).then(|| GlowView {
            glow: g.cur / magic::MAX_GLOW,
            from: def.glow.bright_from / magic::MAX_GLOW,
            bright: g.bright(&def.glow),
            out: g.out(),
            row: match class {
                WeaponClass::Wisplamp => "wisp",
                WeaponClass::Spindle => "knot",
                _ => "coal",
            },
            lights: match class {
                WeaponClass::Wisplamp => u8::from(m.wisp.is_some()),
                WeaponClass::Spindle => m.knots.len() as u8,
                _ => m.smoulders.len() as u8,
            },
            cap: tune.lights,
        }));
    }

    /// The pose (`PlayerState::aim`, the ranged weapons' doll rows), the glow and the wisp for
    /// the others.
    fn magic_pose(&mut self, s: &mut Session, class: WeaponClass, def: &MagicDef) {
        let m = &s.magic;
        let charge = m.focus.charge(&def.focus);
        let phase = if m.since < LOOSE_SECS {
            Some(phase::LOOSE)
        } else if m.focus.wisp_out() {
            Some(phase::FULL)
        } else if let Some(c) = charge.filter(|c| *c > 0.25) {
            Some(if c >= 1.0 { phase::FULL } else { phase::RAISE })
        } else if m.since < FOLLOW_SECS {
            Some(phase::FOLLOW)
        } else {
            ((m.stance || m.stick) && class != WeaponClass::Censer).then_some(phase::RAISE)
        };
        // (The lamp points after its wisp.)
        let dir = match (&m.wisp, class) {
            (Some(w), WeaponClass::Wisplamp) => (w.pos - s.player.bind().chest()).normalized(),
            _ => m.aim,
        };
        let facing = s.player.bind().facing();
        let dir = if dir.x * f32::from(facing) < 0.0 {
            // (Behind us: the arm can't turn round, it goes up.)
            V2::new(0.0, if dir.y > 0.3 { 1.0 } else { -1.0 })
        } else {
            dir
        };
        let aim = phase.map_or(0, |p| ranged::pose(dir, p, class));
        let wisp = m.wisp.as_ref().map(|w| w.pos);
        let glow = m.focus.glow.wire();
        let mut p = s.player.bind_mut();
        p.aim = aim;
        p.glow = glow;
        p.wisp = wisp;
        if aim != 0 {
            p.pose = None;
        }
        drop(p);
        audio::set_loop("wisp_hum_me", ev::WISP_HUM, wisp, true);
    }

    // -----------------------------------------------------------------------------------------
    // Casting
    // -----------------------------------------------------------------------------------------

    /// Where and how a needle or a coal would leave now along `aim`, bent to a foe in its cone;
    /// the foe.
    fn magic_launch(
        class: WeaponClass,
        def: &MagicDef,
        scene: &Scene,
        aim: V2,
        by_keys: bool,
        reach: f32,
    ) -> Option<(Bolt, Option<u32>)> {
        let f = &def.focus;
        let grip = scene.feet + ranged::muzzle(aim, scene.facing);
        let speed = magic::throw_speed(class, f, reach);
        let mut b = Bolt::new(class, scene.chest, aim * speed, reach)?;
        // Against a wall: from the chest, never from inside the rock or beyond it.
        let blocked = [0.35, 0.7, 1.0].into_iter().any(|k| {
            b.f.pos = scene.chest.lerp(grip, k);
            b.f.touches(&scene.solids)
        });
        b.f.pos = if blocked { scene.chest } else { grip };
        let help = prefs::aim_assist();
        let bent = ranged::assist_in(&b.f, aim, f.assist_deg, &scene.targets, &scene.solids, help);
        let dir = match bent {
            Some(a) => a.dir,
            None if by_keys && aim.y.abs() < 0.1 => {
                ranged::turned(aim, -f.loft_deg * aim.x.signum())
            }
            None => aim,
        };
        b.f.vel = dir * speed;
        Some((b, bent.map(|a| a.id)))
    }

    fn magic_cast(
        &mut self,
        s: &mut Session,
        class: WeaponClass,
        def: &MagicDef,
        tune: &Tune,
        pct: i32,
    ) {
        let scene = self.ranged_scene(s, def.focus.range * tune.reach);
        let aim = s.magic.aim;
        s.magic.seq = s.magic.seq.wrapping_add(1);
        let seq = s.magic.seq;
        s.magic.since = 0.0;
        let (pos, vel) = if class == WeaponClass::Wisplamp {
            // (One that was coming home is out again from where it is.)
            // (Not through rock, though, nor from inside it.)
            let there = s.magic.wisp.take().filter(|w| {
                let body = w.rect(&def.focus);
                !w.through
                    && !Self::magic_solids(s, w.pos, 16.0)
                        .iter()
                        .any(|b| b.intersects(&body))
            });
            let from = match there {
                Some(w) => w.pos,
                None => {
                    let grip = scene.feet + ranged::muzzle(aim, scene.facing);
                    let r = def.focus.radius;
                    let in_rock = Rect::new(grip.x - r, grip.y - r, r * 2.0, r * 2.0);
                    if scene.solids.iter().any(|b| b.intersects(&in_rock)) {
                        scene.chest
                    } else {
                        grip
                    }
                }
            };
            let w = Wisp::new(from, aim, &def.focus, tune);
            let out = (w.pos, w.vel);
            s.magic.wisp = Some(w);
            godot_print!("[magic] wisp out seq={seq}");
            out
        } else {
            let by_keys = s.magic.by_keys;
            let Some((b, at)) = Self::magic_launch(class, def, &scene, aim, by_keys, tune.reach)
            else {
                return;
            };
            let out = (b.f.pos, b.f.vel);
            godot_print!(
                "[magic] cast seq={seq} {} glow={:.0}{}",
                class.name(),
                s.magic.focus.glow.cur,
                at.map_or_else(String::new, |e| format!(" at e={e}")),
            );
            s.magic.bolts.push(LiveBolt {
                by: s.my_id.unwrap_or(PlayerId(0)),
                seq,
                mine: true,
                b,
                pct,
                air: Self::in_the_air(s),
                hits: Vec::new(),
            });
            out
        };
        s.send(ClientMsg::Event(GameEvent::FocusCast {
            seq,
            cast: weapon_class(Some(class)),
            pos: pos.arr(),
            vel: vel.arr(),
        }));
        Self::magic_cast_look(s, class, pos, vel, None);
        // What a swing sets off, a cast does too.
        s.quests.push(QuestEvent::Action(Action::Slash));
        let full_hp = {
            let p = s.player.bind();
            p.hp >= p.max_hp
        };
        if full_hp {
            let d = if aim.y < -0.8 {
                [0, -1]
            } else if aim.y > 0.8 {
                [0, 1]
            } else {
                [if aim.x < 0.0 { -1 } else { 1 }, 0]
            };
            Self::kit_throw_wave(s, scene.feet, d);
        }
    }

    /// Flash and sound of a cast (`at`: a friend's, heard from there).
    fn magic_cast_look(s: &mut Session, class: WeaponClass, pos: V2, vel: V2, at: Option<V2>) {
        let (row, sound) = match class {
            WeaponClass::Wisplamp => ("wisplamp", ev::WISP_OUT),
            WeaponClass::Spindle => ("spindle", ev::NEEDLE_THROW),
            _ => ("censer", ev::COAL_LOB),
        };
        match at {
            Some(p) => audio::play_at(sound, p),
            None => audio::play(sound),
        }
        s.magic.fx.bind_mut().towards("cast_focus", row, pos, vel);
    }

    /// Our special: everything we lit goes up at once.
    fn magic_special(
        &mut self,
        s: &mut Session,
        class: WeaponClass,
        def: &MagicDef,
        strength: f32,
        bright: bool,
    ) {
        let sp = kit().special(class);
        let own = self.character.combat().special_pct;
        let glow = 100 + if bright { def.glow.bright_pct } else { 0 };
        let pct = (f64::from(sp.power * own / 100 * glow / 100) * f64::from(strength)) as i32;
        let at = s
            .magic
            .wisp
            .as_ref()
            .map_or_else(|| s.player.bind().chest(), |w| w.pos);
        s.magic.since = 0.0;
        s.magic.seq = s.magic.seq.wrapping_add(1);
        let seq = s.magic.seq;
        s.send(ClientMsg::Event(GameEvent::FocusCast {
            seq,
            cast: weapon_class(Some(class)) | 0x80,
            pos: at.arr(),
            vel: [strength, 0.0],
        }));
        let kick = 0.12 + 0.12 * strength;
        s.combat.camera.bind_mut().add_trauma(kick);
        godot_print!(
            "[magic] special {} strength={strength:.2}{}",
            sp.name,
            if bright { " bright" } else { "" }
        );
        s.quests.push(QuestEvent::Ability {
            id: "special".into(),
        });
        // (Foes caught, how many lights had them, which way they are thrown.)
        let mut paid = false;
        let mut hit =
            |g: &mut Game, s: &mut Session, id: EntityId, pct: i32, push: V2, at: V2, status| {
                let blow = Blow {
                    pct,
                    push,
                    force: 1.4,
                    worth: if paid { 0.4 } else { 1.0 },
                    special: !std::mem::replace(&mut paid, true),
                    at,
                    what: "special",
                    status,
                    air: Self::in_the_air(s),
                };
                g.magic_hit(s, id, blow);
            };
        match class {
            WeaponClass::Wisplamp => {
                s.magic.wisp = None;
                Self::magic_burst_look(s, at);
                let r = sp.radius.max(8.0);
                let solids = Self::magic_solids(s, at, r + 8.0);
                for (id, body) in self.magic_bodies(s) {
                    if ability::circle_hits_rect(at, r, &body) && magic::sees(at, &body, &solids) {
                        hit(self, s, id, pct, body.center() - at, body.center(), None);
                    }
                }
            }
            WeaponClass::Spindle => {
                // (Who hides under the floor keeps its knots.)
                let (knots, kept) = std::mem::take(&mut s.magic.knots)
                    .into_iter()
                    .partition::<Vec<Knot>, _>(|k| Self::magic_reaches(s, EntityId(k.foe)));
                s.magic.knots = kept;
                let tied: Vec<(EntityId, u8, V2)> = magic::knotted(&knots)
                    .into_iter()
                    .filter_map(|(id, n)| {
                        let id = EntityId(id);
                        Some((id, n, s.living(id)?))
                    })
                    .collect();
                audio::play(ev::THREADS_SNAP);
                let me = s.player.bind().chest();
                // Tied to each other they are pulled together, one alone comes to us.
                let mid = if tied.len() > 1 {
                    tied.iter().fold(V2::ZERO, |a, (_, _, c)| a + *c) * (1.0 / tied.len() as f32)
                } else {
                    me
                };
                // What ails one of them runs along the thread to all.
                let ill = self.magic_ailment(s, &tied);
                for (id, n, c) in &tied {
                    s.magic.fx.bind_mut().once("knot_snap", "", *c);
                    let p = pct * magic::pull_pct(*n, tied.len()) / 100;
                    let to = mid - *c;
                    let to = if to.length() < 4.0 {
                        V2::new(0.0, -1.0)
                    } else {
                        to
                    };
                    hit(self, s, *id, p, to, *c, ill);
                }
            }
            _ => {
                let lit = std::mem::take(&mut s.magic.smoulders);
                s.magic.bites.clear();
                for sm in &lit {
                    Self::magic_flare_look(s, sm.pos);
                }
                // Everyone it catches burns (`abilities.json`).
                let burn = sp
                    .status
                    .as_ref()
                    .and_then(|st| ability::resolve_status(st, s.kit.caster.attack, &s.kit.relics))
                    .map(|st| super::kit::to_hit_status(st, 1));
                let r = sp.radius.max(8.0);
                let solids: Vec<Vec<Rect>> = lit
                    .iter()
                    .map(|sm| Self::magic_solids(s, sm.pos, r + 24.0))
                    .collect();
                for (id, body) in self.magic_bodies(s) {
                    let under: Vec<&Smoulder> = lit
                        .iter()
                        .zip(&solids)
                        .filter(|(sm, near)| {
                            ability::circle_hits_rect(sm.pos, r, &body) && sm.sees(&body, near)
                        })
                        .map(|(sm, _)| sm)
                        .collect();
                    let Some(first) = under.first() else {
                        continue;
                    };
                    let p = pct * magic::stacked_pct(under.len() as u8, &def.focus) / 100;
                    let x = body.center().x - first.pos.x;
                    let push = V2::new(x.clamp(-20.0, 20.0), -40.0);
                    hit(self, s, id, p, push, body.center(), burn);
                }
            }
        }
    }

    fn magic_burst_look(s: &mut Session, at: V2) {
        s.magic.fx.bind_mut().once("wisp_burst", "", at);
        audio::play_at(ev::WISP_BURST, at);
    }

    fn magic_flare_look(s: &mut Session, at: V2) {
        s.magic.fx.bind_mut().once("smoulder_flare", "", at);
        audio::play_at(ev::SMOULDER_FLARE, at);
    }

    /// A cast of ours can touch foe `id` now.
    fn magic_reaches(s: &Session, id: EntityId) -> bool {
        if id == super::duel::OPPONENT {
            return s.living(id).is_some();
        }
        let me = s.player.bind().feet();
        s.enemies.get(&id).is_some_and(|e| {
            let e = e.bind();
            e.alive() && e.brain().shootable(e.feet(), me)
        })
    }

    /// Foe `id` takes no new light for a moment.
    fn magic_rest(s: &mut Session, id: EntityId) {
        let again = magic::magic(WeaponClass::Wisplamp).map_or(1.5, |d| d.limn.again_secs);
        s.magic.rest.insert(id, s.time + again);
    }

    /// Authority: where a friend stands whose hit bears a focus's mark, and which focus (burning
    /// ground bites long after the pose, and looks can be hidden).
    pub(super) fn magic_caster(
        &self,
        s: &Session,
        id: PlayerId,
        status: Option<HitStatus>,
    ) -> Option<(V2, WeaponClass)> {
        if id == s.me() || !status.is_some_and(|st| split_status(st.status).1) {
            return None;
        }
        let feet = s.remotes.get(&id)?.bind().feet();
        let class = s.magic.friends.get(&id).and_then(|f| f.class);
        Some((feet, class.unwrap_or(WeaponClass::Wisplamp)))
    }

    /// Foes that a cast of ours can touch now, and their bodies.
    fn magic_bodies(&self, s: &Session) -> Vec<(EntityId, Rect)> {
        if let Some(b) = s.duel_bodies() {
            return b;
        }
        let me = s.player.bind().feet();
        s.enemies
            .iter()
            .filter_map(|(id, e)| {
                let e = e.bind();
                e.brain()
                    .shootable(e.feet(), me)
                    .then(|| (*id, e.hurtbox()))
            })
            .collect()
    }

    /// The first ailment (burn, chill, poison) any of the tied foes has, for all of them.
    fn magic_ailment(&self, s: &Session, tied: &[(EntityId, u8, V2)]) -> Option<HitStatus> {
        if tied.len() < 2 {
            return None;
        }
        let mask = tied
            .iter()
            .filter_map(|(id, ..)| s.enemies.get(id))
            .fold(0u16, |m, e| m | e.bind().status_mask());
        let attack = s.kit.caster.attack;
        [
            (StatusKind::Burn, 3.0, 15),
            (StatusKind::Poison, 5.0, 10),
            (StatusKind::Chill, 3.0, 0),
        ]
        .into_iter()
        .find_map(|(kind, secs, pct)| {
            let d = kit().status_by_kind(kind)?;
            (mask & (1 << d.num) != 0).then(|| HitStatus {
                status: d.num,
                secs,
                power: if pct > 0 {
                    (attack * pct / 100).max(1)
                } else {
                    0
                },
                stacks: 1,
            })
        })
    }

    // -----------------------------------------------------------------------------------------
    // The world, every tick
    // -----------------------------------------------------------------------------------------

    pub(super) fn magic_tick(&mut self, s: &mut Session, dt: f32) {
        // (How long a light we left counts as ours.)
        s.magic.mine.retain(|_, t| {
            *t -= dt;
            *t > 0.0
        });
        if let (Some(class), Some(def)) = (s.magic.class, s.magic.def()) {
            let tune =
                Tune::new(class, &self.combat_now(s), 1.0, 0.0).with_help(prefs::aim_assist());
            if s.magic.wisp.is_some() {
                self.magic_fly_wisp(s, &def, &tune, dt);
            }
            self.magic_burn(s, &def, dt);
            self.magic_threads(s, dt);
            if !s.magic.bolts.is_empty() {
                self.magic_fly(s, &def, &tune, dt);
            }
        } else if !s.magic.bolts.is_empty() {
            // (Only friends' are left.)
            let def = *magic::magic(WeaponClass::Spindle).expect("a focus");
            let tune = Tune::new(WeaponClass::Spindle, &self.character.combat(), 1.0, 0.0);
            self.magic_fly(s, &def, &tune, dt);
        }
        self.magic_friends(s, dt);
        self.magic_draw(s, dt);
    }

    /// The solid things within `r` px of `at`, closed gates among them.
    fn magic_solids(s: &Session, at: V2, r: f32) -> Vec<Rect> {
        let area = Rect::new(at.x - r, at.y - r, r * 2.0, r * 2.0);
        let gates = s.zone.props.iter().flat_map(|p| p.closed_gate_rects());
        s.level
            .solids
            .iter()
            .copied()
            .chain(gates)
            .filter(|b| b.intersects(&area))
            .collect()
    }

    fn magic_fly_wisp(&mut self, s: &mut Session, def: &MagicDef, tune: &Tune, dt: f32) {
        let Some(mut w) = s.magic.wisp.take() else {
            return;
        };
        let f = &def.focus;
        let (feet, facing) = {
            let p = s.player.bind();
            (p.feet(), p.facing())
        };
        let lamp = focus_hand(feet, s.magic.aim, facing);
        let bodies = self.magic_bodies(s);
        let sleepers = self.opts.mini.is_some();
        let noses: Vec<V2> = bodies
            .iter()
            .filter(|(id, _)| {
                if *id == super::duel::OPPONENT {
                    return true;
                }
                // (Nor to a sleeping mini-boss, but for `--mini`, whose bot is sent for it.)
                s.enemies.get(id).is_some_and(|e| {
                    let e = e.bind();
                    let b = e.brain();
                    b.draws_aim() || sleepers && b.shows_itself()
                })
            })
            .map(|(_, b)| b.center())
            .collect();
        let solids = Self::magic_solids(s, w.pos, 80.0);
        let from = w.pos;
        if !w.step(s.magic.steer, lamp, &noses, &solids, f, tune, dt) {
            audio::play_at(ev::WISP_HOME, w.pos);
            if s.magic.focus.wisp_out() {
                s.magic.focus.wisp_lost(tune);
            }
            return;
        }
        let body = w.rect(f);
        // (On its way home through the rock it strikes and breaks nothing.)
        let clear = !w.through && !solids.iter().any(|r| r.contains(w.pos));
        if clear {
            let (a, b, m) = (from, w.pos, f.radius);
            s.ranged.swept.push(Rect::new(
                a.x.min(b.x) - m,
                a.y.min(b.y) - m,
                (a.x - b.x).abs() + 2.0 * m,
                (a.y - b.y).abs() + 2.0 * m,
            ));
            let eaten = s
                .enc
                .shots
                .strike_boxes()
                .into_iter()
                .find(|(_, r)| r.intersects(&body));
            if let Some((id, _)) = eaten
                && self.enc_shoot_down(s, id)
                && s.magic.focus.glow.add(EATEN, &def.glow)
            {
                godot_print!("[magic] guttered");
                s.magic.focus.wisp_lost(tune);
                audio::play(ev::GLOW_GUTTER);
                say_dark();
                let mut fx = s.magic.fx.bind_mut();
                fx.once("glow_gutter", "", lamp);
                fx.once("wisp_out", "", w.pos);
                return;
            }
            let pct = f.cast_pct * s.magic.focus.glow.damage_pct(&def.glow) / 100;
            for (id, hb) in &bodies {
                if !hb.intersects(&body) || !w.strike(id.0, f, tune) {
                    continue;
                }
                let blow = Blow {
                    pct,
                    push: w.vel,
                    force: 0.5,
                    worth: 1.0,
                    special: false,
                    at: w.pos,
                    what: "wisp",
                    status: None,
                    air: Self::in_the_air(s),
                };
                if !self.magic_hit(s, *id, blow) && !w.home {
                    // A guard turns it back.
                    w.vel = w.vel * -1.0;
                }
            }
        }
        s.magic.wisp = Some(w);
    }

    /// Burning ground bites everyone who stands in it.
    fn magic_burn(&mut self, s: &mut Session, def: &MagicDef, dt: f32) {
        for t in s.magic.bites.values_mut() {
            *t -= dt;
        }
        s.magic.bites.retain(|_, t| *t > 0.0);
        if s.magic.smoulders.is_empty() {
            return;
        }
        let mut over = Vec::new();
        s.magic.smoulders.retain_mut(|sm| {
            sm.left -= dt;
            if sm.left <= 0.0 {
                over.push(sm.pos);
            }
            sm.left > 0.0
        });
        for at in over {
            Self::magic_smoulder_ends(s, at);
        }
        let f = &def.focus;
        let lit = s.magic.smoulders.clone();
        for (id, body) in self.magic_bodies(s) {
            if s.magic.bites.contains_key(&id) {
                continue;
            }
            let near: Vec<&Smoulder> = lit
                .iter()
                .filter(|sm| sm.rect(f.light_radius).intersects(&body))
                .collect();
            if near.is_empty() {
                continue;
            }
            let solids = Self::magic_solids(s, near[0].pos, 100.0);
            let n = near.iter().filter(|sm| sm.sees(&body, &solids)).count();
            if n == 0 {
                continue;
            }
            s.magic.bites.insert(id, f.tick_secs);
            let pct = f.tick_pct * magic::stacked_pct(n as u8, f) / 100
                * s.magic.focus.glow.damage_pct(&def.glow)
                / 100;
            let blow = Blow {
                pct,
                push: V2::new(0.0, -1.0),
                force: 0.0,
                worth: 0.35,
                special: false,
                at: V2::new(body.center().x, body.pos.y + body.size.y - 6.0),
                what: "smoulder",
                status: None,
                air: false,
            };
            self.magic_hit(s, id, blow);
        }
    }

    /// Knots come undone: with time, with the foe, and when it gets too far away.
    fn magic_threads(&mut self, s: &mut Session, dt: f32) {
        if s.magic.knots.is_empty() {
            return;
        }
        let me = s.player.bind().chest();
        if s.named.worn.has(crate::logic::named::Power::HandMeDown) {
            Self::magic_hand_down(s);
        }
        let mut knots = std::mem::take(&mut s.magic.knots);
        knots.retain_mut(|k| {
            k.left -= dt;
            let at = s.living(EntityId(k.foe));
            k.left > 0.0 && at.is_some_and(|c| (c - me).length() < THREAD)
        });
        s.magic.knots = knots;
    }

    /// Hand-Me-Down: the knots of who fell go to the nearest foe that has none.
    fn magic_hand_down(s: &mut Session) {
        let up = |id: u32| {
            let e = s.enemies.get(&EntityId(id))?.bind();
            e.alive().then(|| e.center())
        };
        let fallen: Vec<u32> = magic::knotted(&s.magic.knots)
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| up(*id).is_none())
            .collect();
        for id in fallen {
            let Some(from) = s.enemies.get(&EntityId(id)).map(|e| e.bind().center()) else {
                continue;
            };
            let me = s.player.bind().feet();
            let next = s
                .enemies
                .iter()
                .filter_map(|(o, e)| {
                    let e = e.bind();
                    let d = (e.center() - from).length();
                    let free = !s.magic.knots.iter().any(|k| k.foe == o.0);
                    (e.alive()
                        && free
                        && e.brain().shootable(e.feet(), me)
                        && d <= crate::logic::named::fight::HAND_DOWN)
                        .then(|| (*o, d, e.center()))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((to, _, at)) = next else {
                continue;
            };
            for k in s.magic.knots.iter_mut().filter(|k| k.foe == id) {
                k.foe = to.0;
            }
            godot_print!("[named] knots handed down e={id} -> e={}", to.0);
            s.magic.fx.bind_mut().pluck(from, at);
            audio::play_at(ev::KNOT_TIE, at);
            Self::magic_send_lit(s, 0, V2::ZERO, Some(EntityId(id)), Lit::Out as u8);
            Self::magic_send_lit(s, 0, at, Some(to), Lit::Knot as u8 | 4 << 4);
        }
    }

    /// Needles and coals in the air; ours against foes and enemy projectiles.
    fn magic_fly(&mut self, s: &mut Session, def: &MagicDef, tune: &Tune, dt: f32) {
        let mine = s.magic.bolts.iter().any(|l| l.mine);
        let (bodies, mut strikes) = if mine {
            (self.magic_bodies(s), s.enc.shots.strike_boxes())
        } else {
            (Vec::new(), Vec::new())
        };
        let gates: Vec<Rect> = s
            .zone
            .props
            .iter()
            .flat_map(|p| p.closed_gate_rects())
            .collect();
        let mut near = Vec::new();
        let mut ledges = Vec::new();
        let mut bolts = std::mem::take(&mut s.magic.bolts);
        bolts.retain_mut(|l| {
            l.b.f.nearby(dt + STEP, &s.level.solids, &mut near);
            near.extend_from_slice(&gates);
            l.b.f.nearby(dt + STEP, &s.level.platforms, &mut ledges);
            l.b.f.add_time(dt);
            let from = l.b.f.pos;
            let end = loop {
                if l.mine
                    && let Some(end) = self.magic_touch(s, def, tune, l, &bodies, &mut strikes)
                {
                    break Some(end);
                }
                if !l.b.f.due() {
                    break None;
                }
                match l.b.step(&near, &ledges) {
                    BoltStep::Fly => {}
                    BoltStep::Rest(at) => {
                        l.b.f.pos = at;
                        break Some((Lit::Smoulder, None));
                    }
                    BoltStep::Hit | BoltStep::Spent => break Some((Lit::Gone, None)),
                }
            };
            if l.mine {
                let (a, b, m) = (from, l.b.f.pos, l.b.f.radius + 2.0);
                s.ranged.swept.push(Rect::new(
                    a.x.min(b.x) - m,
                    a.y.min(b.y) - m,
                    (a.x - b.x).abs() + 2.0 * m,
                    (a.y - b.y).abs() + 2.0 * m,
                ));
            }
            let Some((how, foe)) = end else {
                return true;
            };
            let at = l.b.f.pos;
            if l.mine {
                godot_print!(
                    "[magic] ended seq={} {how:?} at=({:.0},{:.0})",
                    l.seq,
                    at.x,
                    at.y
                );
                let cap = if how == Lit::Knot { tune.lights } else { 0 };
                Self::magic_send_lit(s, l.seq, at, foe, how as u8 | cap.min(15) << 4);
                if how == Lit::Smoulder {
                    self.magic_kindle_ground(s, def, tune, at);
                }
            } else if how == Lit::Smoulder {
                // (Theirs starts when they say so: `FocusLit`.)
                return true;
            }
            Self::magic_end_look(s, l.b.class, how, at, l.b.f.vel);
            false
        });
        bolts.append(&mut s.magic.bolts);
        s.magic.bolts = bolts;
    }

    /// A coal of ours came to rest: the oldest smoulder goes out for it if there are too many.
    fn magic_kindle_ground(&mut self, s: &mut Session, def: &MagicDef, tune: &Tune, at: V2) {
        while s.magic.smoulders.len() >= usize::from(tune.lights) {
            let old = s.magic.smoulders.remove(0);
            Self::magic_smoulder_ends(s, old.pos);
        }
        s.magic.smoulders.push(Smoulder {
            pos: at,
            left: def.focus.light_secs,
        });
        godot_print!(
            "[magic] smoulder at=({:.0},{:.0}) n={}",
            at.x,
            at.y,
            s.magic.smoulders.len()
        );
    }

    /// What our bolt meets where it is now. `Some`: it ends there.
    fn magic_touch(
        &mut self,
        s: &mut Session,
        def: &MagicDef,
        tune: &Tune,
        l: &mut LiveBolt,
        bodies: &[(EntityId, Rect)],
        strikes: &mut Vec<(EntityId, Rect)>,
    ) -> Option<(Lit, Option<EntityId>)> {
        let body = l.b.f.rect();
        if let Some(i) = strikes.iter().position(|(_, r)| r.intersects(&body)) {
            let (id, _) = strikes.swap_remove(i);
            if self.enc_shoot_down(s, id) {
                return Some((Lit::Gone, None));
            }
        }
        for (id, _) in bodies.iter().filter(|(_, r)| r.intersects(&body)) {
            if s.living(*id).is_none() || l.hits.contains(id) {
                continue;
            }
            l.hits.push(*id);
            let spindle = l.b.class == WeaponClass::Spindle;
            let pct = def.focus.cast_pct * l.pct / 100;
            let blow = Blow {
                pct,
                push: l.b.f.vel,
                force: if spindle { 0.5 } else { 0.8 },
                worth: 1.0,
                special: false,
                at: l.b.f.pos,
                what: if spindle { "needle" } else { "coal" },
                status: None,
                air: l.air,
            };
            if !self.magic_hit(s, *id, blow) {
                return Some((Lit::Turned, Some(*id)));
            }
            if !spindle {
                // It drops at the foe's feet.
                l.b.drop_down();
                return None;
            }
            self.magic_tie(s, def, tune, *id, pct);
            return Some((Lit::Knot, Some(*id)));
        }
        None
    }

    /// A needle of ours landed: a knot, and every other knotted foe feels it.
    fn magic_tie(&mut self, s: &mut Session, def: &MagicDef, tune: &Tune, id: EntityId, pct: i32) {
        if s.living(id).is_some() {
            magic::tie(&mut s.magic.knots, id.0, tune.lights, def.focus.light_secs);
            audio::play(ev::KNOT_TIE);
        }
        let from = s.enemies.get(&id).map(|e| e.bind().center());
        for (other, _) in magic::knotted(&s.magic.knots) {
            let other = EntityId(other);
            if other == id || !Self::magic_reaches(s, other) {
                continue;
            }
            let Some(c) = s.enemies.get(&other).map(|e| e.bind().center()) else {
                continue;
            };
            let blow = Blow {
                pct: pct * def.focus.echo_pct / 100,
                push: V2::new(0.0, -1.0),
                force: 0.0,
                worth: 0.3,
                special: false,
                at: c,
                what: "echo",
                status: None,
                air: false,
            };
            if let Some(a) = from {
                s.magic.fx.bind_mut().pluck(a, c);
            }
            self.magic_hit(s, other, blow);
        }
    }

    fn magic_end_look(s: &mut Session, class: WeaponClass, how: Lit, at: V2, dir: V2) {
        match how {
            Lit::Smoulder => {
                s.magic.fx.bind_mut().once("smoulder_light", "", at);
                audio::play_at(ev::SMOULDER_LIGHT, at);
            }
            Lit::Turned => {
                s.ranged.fx_impact("shield", at, dir);
                audio::play_at(ev::SHOT_HIT_SHIELD, at);
            }
            Lit::Gone if class == WeaponClass::Spindle => {
                s.ranged.fx_impact("stone", at, dir);
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // Hits and marks
    // -----------------------------------------------------------------------------------------

    /// One hit of a focus of ours on the opponent of a duel: as good as the glow and the lights made
    /// it, compared with a plain one.
    fn magic_duel_hit(&mut self, s: &mut Session, b: &Blow) {
        use crate::logic::duel::weights::Kind;
        let (Some(class), Some(def)) = (s.magic.class, s.magic.def()) else {
            return;
        };
        let (kind, plain) = match b.what {
            "special" => (Kind::Burst, kit().special(class).power),
            "smoulder" => (Kind::Ground, def.focus.tick_pct),
            _ => (Kind::Cast, def.focus.cast_pct),
        };
        let share = b.pct as f32 / plain.max(1) as f32;
        let from = b.at - b.push.normalized() * 20.0;
        self.duel_weapon(s, kind, share, from, b.at);
    }

    /// One hit of a focus of ours. False: a guard turned it.
    fn magic_hit(&mut self, s: &mut Session, eid: EntityId, b: Blow) -> bool {
        if eid == super::duel::OPPONENT {
            self.magic_duel_hit(s, &b);
            return true;
        }
        let me = s.player.bind().feet();
        let Some((center, feet, hide, blocked)) = s.enemies.get(&eid).map(|e| {
            let e = e.bind();
            let br = e.brain();
            let knock = b.push.normalized() * b.force.max(0.05);
            let blocked = br.blocks_shot(knock, e.feet(), me).then(|| {
                br.def
                    .sounds
                    .block
                    .clone()
                    .unwrap_or_else(|| ev::CLANK.to_owned())
            });
            (e.center(), e.feet(), br.def.cast_hide(), blocked)
        }) else {
            return true;
        };
        let (damage, weapon_knock, crit) = self.roll_hit(s);
        let (damage, more_knock, status) =
            self.kit_blow_worth(s, damage, crit, false, b.special, false, b.worth);
        let (damage, crit) = if blocked.is_some() {
            (damage, crit)
        } else {
            self.named_blow(s, eid, damage, crit, b.special, None, b.air, b.worth)
        };
        let status = b.status.or(status).or_else(|| {
            if b.worth >= 1.0 {
                self.prof_coating_hit(s)
            } else {
                None
            }
        });
        // (A boss's hide: taken off here, so the number shown is what it costs it.)
        let damage = damage * b.pct.max(1) / 100 * hide / 100;
        let damage = self.test_hit_mul(damage.max(1));
        let on = b.at + b.push.normalized() * 24.0;
        let damage = self.enc_weak_spot(s, eid, damage, true, |eye| {
            b.force > 0.0 && segment_hits(b.at, on, 6.0, eye)
        });
        Self::named_echo(s, eid, damage);
        let c = &s.combat.tuning.combat;
        let mut force =
            c.knockback_side[0].abs() * weapon_knock.clamp(0.3, 3.0) * more_knock * b.force;
        if crit {
            force *= c.crit_knockback_mul;
        }
        // (Never quite nothing: a guard looks at where it comes from.)
        let knock = b.push.normalized() * force.max(0.1);
        let seq = Self::next_hit_seq(s);
        s.combat.last_fight_t = s.time;
        if let Some(sound) = blocked {
            audio::play_at(&sound, center);
            godot_print!("[combat] blocked by e={} (shield)", eid.0);
            self.send_enemy_hit_ex(s, seq, eid, damage, crit, knock, Some(limning(None, 0)));
            return false;
        }
        Self::named_goes_on(s, eid, damage);
        let light = b.worth < 1.0 && !b.special;
        let weight = if b.special {
            1.1
        } else if light {
            0.15
        } else {
            0.6
        };
        let hs = &s.combat.tuning.hitstop;
        let stop = if crit { hs.crit } else { hs.hit } * weight;
        let sh = &s.combat.tuning.shake;
        let trauma = if crit { sh.crit } else { sh.hit } * weight * 0.7;
        self.combat_shot_stop(s, if light { 0.0 } else { stop * 0.3 });
        s.combat.camera.bind_mut().add_trauma(trauma);
        if let Some(e) = s.enemies.get_mut(&eid) {
            let mut e = e.bind_mut();
            e.flash();
            if !light {
                e.freeze(stop);
            }
        }
        if !light {
            audio::play_at(ev::CAST_HIT, center);
        }
        let fb = s.combat.tuning.feedback.clone();
        let shown = self.coop_kindred_only(s, eid, damage);
        let shown = s.enemies.get(&eid).map_or(shown, |e| {
            let e = e.bind();
            let br = e.brain();
            br.tied_damage(br.shot_damage(shown, feet, me))
        });
        {
            let mut fx = s.combat.fx.bind_mut();
            if crit || !light {
                fx.weapon_hit(center, knock, crit, s.magic.class);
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
        godot_print!("[magic] hit e={} {} dmg={damage}", eid.0, b.what);
        self.skills_weapon_hit(s, eid, damage);
        self.challenges_weapon_landed(s, b.air);
        let secs = s.magic.def().map_or(0.0, |d| d.limn.secs);
        // (While it rests from the last one, a foe takes no light.)
        if !s.magic.rest.get(&eid).is_some_and(|t| *t > s.time) {
            s.magic.mine.insert(eid, secs + 1.0);
        }
        let more = s.kit.relics.limn_pct;
        self.send_enemy_hit_ex(
            s,
            seq,
            eid,
            damage,
            crit,
            knock,
            Some(limning(status, more)),
        );
        true
    }

    /// What our blow does to a foe whose light it strikes out (for the number shown at once).
    pub(super) fn magic_strike_worth(&self, s: &Session, eid: EntityId, damage: i32) -> i32 {
        // (Struck a moment ago: what we still see of it is on its way out.)
        if s.magic.rest.get(&eid).is_some_and(|t| *t > s.time) {
            return damage;
        }
        let more = s.enemies.get(&eid).and_then(|e| e.bind().limned());
        more.map_or(damage, |(_, more)| brighter(damage, more))
    }

    /// Any hit of ours but a focus's strikes out the light of a limned foe.
    pub(super) fn magic_striking(
        s: &mut Session,
        eid: EntityId,
        status: Option<HitStatus>,
    ) -> Option<HitStatus> {
        let cast = status.is_some_and(|st| split_status(st.status).1);
        let lit = s
            .enemies
            .get(&eid)
            .is_some_and(|e| e.bind().limned().is_some());
        if cast || !lit || Self::named_just_lit(s, eid) {
            return status;
        }
        let mut st = status.unwrap_or_else(no_status);
        st.status |= STRIKES;
        // (Until the authority says so. It decides about every hit; this is for the numbers.)
        if !s.is_authority() {
            Self::magic_rest(s, eid);
        }
        Some(st)
    }

    /// Authority: the damage of a hit that strikes out a light, and whether it does.
    pub(super) fn magic_struck(
        &self,
        s: &Session,
        eid: EntityId,
        damage: i32,
        status: Option<HitStatus>,
    ) -> (i32, bool) {
        let strikes = status.is_some_and(|st| split_status(st.status).2);
        let more = s
            .enemies
            .get(&eid)
            .and_then(|e| e.bind().limned())
            .filter(|_| strikes);
        match more {
            Some((_, more)) => (brighter(damage, more), true),
            None => (damage, false),
        }
    }

    /// Authority: the light is out, and stays out for a moment.
    pub(super) fn magic_strike_out(&mut self, s: &mut Session, eid: EntityId, by: PlayerId) {
        if let Some(e) = s.enemies.get_mut(&eid) {
            e.bind_mut().statuses.remove(StatusKind::Limned);
        }
        godot_print!("[magic] light of e={} struck out by #{}", eid.0, by.0);
        if let Some(at) = s.enemies.get(&eid).map(|e| e.bind().center()) {
            Self::magic_send_lit(s, 0, at, Some(eid), Lit::Struck as u8);
            self.magic_light_struck(s, eid, at);
        }
    }

    /// Authority: limns a foe a cast landed on; what is left of the status is the hit's own.
    pub(super) fn magic_limn(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        st: HitStatus,
        attacker: PlayerId,
        result: HitResult,
    ) -> Option<HitStatus> {
        let (own, limns, _) = split_status(st.status);
        let (stacks, more) = unpack(st.stacks, limns);
        let resting = s.magic.rest.get(&eid).is_some_and(|t| *t > s.time);
        if limns
            && result == HitResult::Damaged
            && !resting
            && let Some(d) = kit().status_by_kind(StatusKind::Limned)
            && let Some(m) = magic::magic(WeaponClass::Wisplamp)
            && let Some(e) = s.enemies.get_mut(&eid)
        {
            let mut e = e.bind_mut();
            if e.statuses.apply(d, m.limn.secs, d.magnitude + more, false) {
                godot_print!("[effect] e={} +limned by #{}", eid.0, attacker.0);
            }
        }
        // (A light is only ever lit by the mark, never sent as a status.)
        let lit = kit().status_by_kind(StatusKind::Limned).map(|d| d.num);
        own.filter(|n| Some(*n) != lit).map(|status| HitStatus {
            status,
            stacks,
            ..st
        })
    }

    /// Every client, told by the authority: the light on a foe was struck out. One of ours cools
    /// our focus.
    fn magic_light_struck(&mut self, s: &mut Session, id: EntityId, at: V2) {
        // (Every client: whoever takes over the zone keeps it.)
        Self::magic_rest(s, id);
        s.magic.fx.bind_mut().once("limn_strike", "", at);
        audio::play_at(ev::LIMN_STRIKE, at);
        let ours = s.magic.mine.remove(&id).is_some();
        if ours {
            self.named_light_struck(s);
        }
        if ours && let Some(d) = s.magic.def() {
            let more = 100 + s.kit.relics.limn_pct;
            s.magic.focus.vent(d.glow.strike_vent * more as f32 / 100.0);
            godot_print!("[magic] our light on e={} struck out", id.0);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Friends
    // -----------------------------------------------------------------------------------------

    pub(super) fn magic_on_event(&mut self, s: &mut Session, from: PlayerId, ev: GameEvent) {
        match ev {
            GameEvent::FocusCast {
                seq,
                cast,
                pos,
                vel,
            } => {
                let Some(class) = weapon_from_id(cast & 0x7f).filter(|c| c.is_magic()) else {
                    return;
                };
                if !pos
                    .iter()
                    .chain(&vel)
                    .all(|v| v.is_finite() && v.abs() < 1.0e5)
                {
                    return;
                }
                let at = V2::from_arr(pos);
                let special = cast & 0x80 != 0;
                s.magic.friends.entry(from).or_default().class = Some(class);
                godot_print!(
                    "[magic] remote cast by #{} seq={seq} {}{}",
                    from.0,
                    class.name(),
                    if special { " special" } else { "" }
                );
                if special {
                    self.magic_remote_special(s, from, class, at);
                    return;
                }
                Self::magic_cast_look(s, class, at, V2::from_arr(vel), Some(at));
                let Some(b) = Bolt::remote(class, pos, vel) else {
                    return;
                };
                let theirs = |l: &LiveBolt| !l.mine && l.by == from;
                let bolts = &mut s.magic.bolts;
                if bolts.iter().any(|l| theirs(l) && l.seq == seq) {
                    return;
                }
                // Bounded, whatever arrives: the oldest makes room.
                if bolts.iter().filter(|l| theirs(l)).count() >= MAX_PER_FRIEND
                    && let Some(i) = bolts.iter().position(theirs)
                {
                    bolts.remove(i);
                }
                bolts.push(LiveBolt {
                    by: from,
                    seq,
                    mine: false,
                    b,
                    pct: 100,
                    air: false,
                    hits: Vec::new(),
                });
            }
            GameEvent::FocusLit {
                seq,
                pos,
                entity,
                how,
            } => {
                let (how, cap) = (Lit::from_u8(how), how >> 4);
                let at = V2::from_arr(pos);
                if !(at.x.is_finite() && at.y.is_finite()) || at.length() > 1.0e5 {
                    return;
                }
                if how == Lit::Struck {
                    if let Some(id) = entity {
                        self.magic_light_struck(s, id, at);
                    }
                    return;
                }
                let i = s
                    .magic
                    .bolts
                    .iter()
                    .position(|l| !l.mine && l.by == from && l.seq == seq);
                let bolt = i.map(|i| s.magic.bolts.swap_remove(i));
                let f = s.magic.friends.entry(from).or_default();
                let class = match how {
                    Lit::Smoulder => {
                        if f.smoulders.len() >= MAX_LIGHTS {
                            f.smoulders.remove(0);
                        }
                        f.smoulders.push(Smoulder {
                            pos: at,
                            left: FRIEND_SECS,
                        });
                        WeaponClass::Censer
                    }
                    Lit::Knot => {
                        if let Some(id) = entity {
                            let cap = (cap.max(1)).min(MAX_LIGHTS as u8);
                            magic::tie(&mut f.knots, id.0, cap, FRIEND_SECS);
                        }
                        WeaponClass::Spindle
                    }
                    Lit::Out => {
                        if let Some(foe) = entity {
                            f.knots.retain(|k| k.foe != foe.0);
                            return;
                        }
                        let before = f.smoulders.len();
                        f.smoulders.retain(|sm| (sm.pos - at).length() > 3.0);
                        if f.smoulders.len() < before {
                            s.magic.fx.bind_mut().once("smoulder_out", "", at);
                        }
                        return;
                    }
                    _ => bolt.as_ref().map_or(WeaponClass::Spindle, |l| l.b.class),
                };
                godot_print!("[magic] remote lit by #{} seq={seq} {how:?}", from.0);
                let dir = bolt.map_or(V2::new(1.0, 0.0), |l| l.b.f.vel);
                Self::magic_end_look(s, class, how, at, dir);
            }
            _ => {}
        }
    }

    fn magic_remote_special(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        class: WeaponClass,
        at: V2,
    ) {
        let f = s.magic.friends.entry(from).or_default();
        match class {
            WeaponClass::Wisplamp => {
                f.wisp = None;
                Self::magic_burst_look(s, at);
            }
            WeaponClass::Spindle => {
                let knots = std::mem::take(&mut f.knots);
                audio::play_at(ev::THREADS_SNAP, at);
                for (id, _) in magic::knotted(&knots) {
                    let c = s.enemies.get(&EntityId(id)).map(|e| e.bind().center());
                    if let Some(c) = c {
                        s.magic.fx.bind_mut().once("knot_snap", "", c);
                    }
                }
            }
            _ => {
                for sm in std::mem::take(&mut f.smoulders) {
                    Self::magic_flare_look(s, sm.pos);
                }
            }
        }
    }

    /// Friends' wisps glide after what they last said; their lights burn down.
    fn magic_friends(&mut self, s: &mut Session, dt: f32) {
        let mut puffs = Vec::new();
        for (id, r) in &s.remotes {
            let r = r.bind();
            let st = r.last_state();
            let glow = st.map_or(0, |st| st.glow);
            let wisp = st
                .and_then(|st| st.wisp)
                .filter(|_| r.is_visible_now())
                .map(|[x, y]| r.feet() + V2::new(f32::from(x), f32::from(y)));
            if glow == 0 && wisp.is_none() && !s.magic.friends.contains_key(id) {
                continue;
            }
            let f = s.magic.friends.entry(*id).or_default();
            if glow == magic::GUTTERED && f.glow != glow {
                puffs.push(("glow_gutter", r.feet() - V2::new(0.0, 18.0)));
                audio::play_untold(ev::GLOW_GUTTER, Some(r.feet()));
            }
            f.glow = glow;
            let was = f.wisp;
            f.wisp = match (was, wisp) {
                (Some(a), Some(b)) if (a - b).length() < 200.0 => {
                    Some(a.lerp(b, (dt * 14.0).min(1.0)))
                }
                (Some(a), None) => {
                    puffs.push(("wisp_out", a));
                    None
                }
                (_, b) => b,
            };
            if f.wisp.is_some() || was.is_some() {
                audio::set_loop(&format!("wisp_hum_{}", id.0), ev::WISP_HUM, f.wisp, false);
            }
        }
        for (id, f) in &mut s.magic.friends {
            let hand = s
                .remotes
                .get(id)
                .map(|r| r.bind().feet() - V2::new(0.0, 14.0));
            let enemies = &s.enemies;
            f.knots.retain_mut(|k| {
                k.left -= dt;
                let near = enemies
                    .get(&EntityId(k.foe))
                    .zip(hand)
                    .is_some_and(|(e, h)| {
                        let e = e.bind();
                        e.alive() && (e.center() - h).length() < THREAD + 24.0
                    });
                k.left > 0.0 && near
            });
            f.smoulders.retain_mut(|sm| {
                sm.left -= dt;
                sm.left > 0.0
            });
        }
        for (art, at) in puffs {
            s.magic.fx.bind_mut().once(art, "", at);
        }
    }

    pub(super) fn magic_on_player_left(&mut self, s: &mut Session, id: PlayerId) {
        s.magic.bolts.retain(|l| l.mine || l.by != id);
        s.magic.friends.remove(&id);
        audio::set_loop(&format!("wisp_hum_{}", id.0), ev::WISP_HUM, None, false);
    }

    /// We left the zone: everything lit stays behind.
    pub(super) fn magic_zone_reset(&mut self, s: &mut Session) {
        let m = &mut s.magic;
        m.bolts.clear();
        m.knots.clear();
        m.smoulders.clear();
        m.bites.clear();
        m.mine.clear();
        m.rest.clear();
        m.wisp = None;
        m.focus = Focus::default();
        m.fx.bind_mut().clear();
        s.player.bind_mut().wisp = None;
        let ids: Vec<PlayerId> = s.magic.friends.keys().copied().collect();
        for id in ids {
            self.magic_on_player_left(s, id);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Drawing
    // -----------------------------------------------------------------------------------------

    fn magic_draw(&mut self, s: &mut Session, dt: f32) {
        let (feet, facing) = {
            let p = s.player.bind();
            (p.feet(), p.facing())
        };
        let m = &s.magic;
        let mut fx = m.fx.clone();
        let mut fx = fx.bind_mut();
        let v = &mut fx.view;
        *v = View {
            things: std::mem::take(&mut v.things),
            tied: std::mem::take(&mut v.tied),
        };
        v.things.clear();
        v.tied.clear();
        // (`by`: a friend, whose opponent in a duel isn't ours.)
        let centre = |foe: u32, by: Option<PlayerId>| match by {
            Some(by) if EntityId(foe) == super::duel::OPPONENT => s.opponent_of(by),
            _ => s.living(EntityId(foe)),
        };
        let threads =
            |v: &mut View, from: V2, knots: &[Knot], bright: bool, by: Option<PlayerId>| {
                let mine = by.is_none();
                let foes: Vec<(V2, u8)> = magic::knotted(knots)
                    .into_iter()
                    .filter_map(|(foe, n)| Some((centre(foe, by)?, n)))
                    .collect();
                if !foes.is_empty() {
                    v.tied.push(Tied {
                        from,
                        foes,
                        bright,
                        mine,
                    });
                }
            };
        if let Some(def) = m.def() {
            let bright = m.focus.glow.bright(&def.glow);
            let hand = focus_hand(feet, m.aim, facing);
            if bright {
                v.things.push(Ornament::new("glow_bright", "", hand, true));
            }
            if let Some(w) = &m.wisp {
                let row = if bright { "bright" } else { "calm" };
                v.things.push(Ornament::new("wisp", row, w.pos, true));
            }
            for sm in &m.smoulders {
                let row = if sm.left < 1.0 { "low" } else { "fresh" };
                v.things.push(Ornament::new("smoulder", row, sm.pos, true));
            }
            threads(v, hand, &m.knots, bright, None);
        }
        for (id, f) in &m.friends {
            let bright = f.glow != magic::GUTTERED && f.glow >= 60;
            if let Some(w) = f.wisp {
                let row = if bright { "bright" } else { "calm" };
                v.things.push(Ornament::new("wisp", row, w, false));
            }
            for sm in &f.smoulders {
                v.things
                    .push(Ornament::new("smoulder", "fresh", sm.pos, false));
            }
            if let Some(r) = s.remotes.get(id) {
                let hand = r.bind().feet() - V2::new(0.0, 16.0);
                threads(v, hand, &f.knots, bright, Some(*id));
            }
        }
        for l in &m.bolts {
            let mut o = Ornament::new(
                if l.b.class == WeaponClass::Spindle {
                    "needle"
                } else {
                    "coal"
                },
                "",
                l.b.f.pos,
                l.mine,
            );
            o.dir = (l.b.class == WeaponClass::Spindle).then_some(l.b.f.vel);
            v.things.push(o);
        }
        fx.tick(dt);
    }

    // -----------------------------------------------------------------------------------------
    // The test bot
    // -----------------------------------------------------------------------------------------

    /// `--bot --fight` with a focus: keeps off, lines up one of the eight directions, casts until
    /// the glow is in the gold and pours it out. `None`: no focus, or nobody to cast at.
    pub(super) fn magic_bot(&self, s: &mut Session, dt: f32) -> Option<MoveInput> {
        let (class, def) = (s.magic.class?, s.magic.def()?);
        let tune = Tune::new(class, &self.character.combat(), 1.0, 0.0);
        let (me, on_floor, wall, vx) = {
            let p = s.player.bind();
            let v = p.velocity();
            (p.feet(), p.on_floor(), p.wall(), v.x)
        };
        let foe = s
            .enemies
            .values()
            .filter(|e| {
                let e = e.bind();
                e.brain().shootable(e.feet(), me) && e.brain().shows_itself()
            })
            .map(|e| e.bind().feet())
            .min_by(|a, b| {
                let d = |p: &V2| (p.x - me.x).abs() + (p.y - me.y).abs() * 2.0;
                d(a).total_cmp(&d(b))
            })?;
        let (dx, dy) = (foe.x - me.x, foe.y - me.y);
        let m = &mut s.magic;
        m.bot_t -= dt;
        m.bot_flee -= dt;
        let mut input = MoveInput::default();
        if m.bot_flee > 0.0 && wall == 0 {
            input.x = -dx.signum();
            input.attack_held = m.focus.wisp_out();
            return Some(input);
        }
        if dx.abs() < 40.0 && dy.abs() < 48.0 && m.bot_flee < -1.6 && on_floor {
            m.bot_flee = 0.45;
            input.x = -dx.signum();
            input.dash_pressed = true;
            input.attack_held = m.focus.wisp_out();
            return Some(input);
        }
        let glow = m.focus.glow.cur;
        // (A wisp heats steadily, casts by leaps: those are poured as soon as it shines.)
        let over = if class == WeaponClass::Wisplamp {
            22.0
        } else {
            0.0
        };
        let pour = glow >= def.glow.bright_from + over;
        if class == WeaponClass::Wisplamp {
            if let Some(w) = m.wisp.as_ref().filter(|w| !w.home) {
                // Feet planted, the keys steer.
                let to = foe - V2::new(0.0, 10.0) - w.pos;
                input.aim = true;
                input.x = if to.x.abs() > 8.0 { to.x.signum() } else { 0.0 };
                input.up = to.y < -10.0;
                input.down = to.y > 10.0;
                input.attack_held = !pour || to.length() > 40.0;
                return Some(input);
            }
            if dx.abs() < 200.0 && dy.abs() < 160.0 {
                input.x = dx.signum() * 0.3;
                input.up = dy < -40.0;
                input.attack_pressed = m.focus.ready();
                input.attack_held = true;
                return Some(input);
            }
        } else {
            if m.bot_t <= 0.0 {
                m.bot_t = 0.1;
                let scene = self.ranged_scene(s, def.focus.range * tune.reach);
                let mut best = None;
                for (x, up, down) in [
                    (dx.signum(), false, false),
                    (dx.signum(), true, false),
                    (dx.signum(), false, true),
                    (0.0, true, false),
                ] {
                    let aim = ranged::keys_aim(x, up, down, on_floor, scene.facing);
                    let shot = Self::magic_launch(class, &def, &scene, aim, true, tune.reach);
                    if shot.is_some_and(|(_, at)| at.is_some()) {
                        best = Some((x, up, down));
                        break;
                    }
                }
                s.magic.bot_aim = best;
            }
            let m = &mut s.magic;
            let lit = match class {
                WeaponClass::Spindle => m.knots.len(),
                _ => m.smoulders.len(),
            };
            // (A tap is a moment's charge too.)
            let charging = m.focus.charge(&def.focus).is_some_and(|c| c > 0.15);
            if (pour || charging) && lit > 0 {
                input.attack_held = !m.focus.charged(&def.focus);
                input.attack_pressed = !charging;
                input.aim = true;
                return Some(input);
            }
            if let Some((x, up, down)) = m.bot_aim {
                input.x = x;
                input.up = up;
                input.down = down;
                input.aim = true;
                input.attack_pressed = m.focus.ready();
                m.bot_n += u32::from(input.attack_pressed);
                return Some(input);
            }
        }
        if dx.abs() > 20.0 || dy.abs() < 30.0 {
            input.x = dx.signum();
        }
        let stuck = on_floor && vx.abs() < 5.0;
        if (dy < -20.0 || stuck) && on_floor && s.combat.bot_ready_to_hop() {
            input.jump_pressed = true;
        }
        input.jump_held = s.combat.bot_hopping();
        Some(input)
    }
}

/// A blow that strikes out a light worth `more` percent. (Bounded: it comes over the wire.)
fn brighter(damage: i32, more: i32) -> i32 {
    damage.saturating_mul(100 + more.clamp(0, 300)) / 100
}

/// A hit's status with the caster's mark on it; `more`: what the caster's relics add to the blow
/// that strikes the light out (it rides in the high half of the stacks, in tens).
pub(super) fn limning(status: Option<HitStatus>, more: i32) -> HitStatus {
    let mut st = status.unwrap_or_else(no_status);
    st.status |= LIMNS;
    st.stacks = st.stacks.min(15) | ((more / 10).clamp(0, 15) as u8) << 4;
    st
}

/// (stacks, the caster's extra) of a hit's stacks byte.
fn unpack(stacks: u8, limns: bool) -> (u8, i32) {
    if limns {
        (stacks & 15, i32::from(stacks >> 4) * 10)
    } else {
        (stacks, 0)
    }
}

/// Where the focus is held.
fn focus_hand(feet: V2, aim: V2, facing: i8) -> V2 {
    let side = f32::from(facing.signum());
    let aim = if aim.x * side < 0.0 {
        V2::new(side, 0.0)
    } else {
        aim
    };
    feet + ranged::muzzle(aim, facing)
}
