//! Shared co-op combat and game feel for a play session. A child module of `game`, so it can
//! work on the private `Session`; `game.rs` only calls the `combat_*` hooks.
//!
//! Message flow (details in docs/ARCHITECTURE.md, "Shared combat"):
//! - swings: `AttackStarted` (everyone shows the arc and plays the swing);
//! - hits on enemies: attacker → `EntityHit` → authority applies → `HitResolved` (HP, kill,
//!   acknowledgement) → everyone; un-acked hits are replayed by a new authority;
//! - hits on players: victim-authoritative (`PlayerHurt`, `PlayerDowned`, `PlayerDied`...);
//! - revive: reviver channels locally → `ReviveRequest` → the downed player's client applies it.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{AnimState, EntityId, EntityState, GameEvent, PlayerId};
use godot::classes::{FileAccess, Input, InputEventJoypadButton, InputEventKey, InputMap, Node2D};
use godot::global::{JoyButton, Key};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::assist::{self, Harm};
use crate::logic::audio::{MusicDirector, StepTracker, Track, ev};
use crate::logic::coop::{
    HitLedger, HitStatus, KillBook, LifeEvent, PendingHit, ReviveChannel, ReviveUpdate, Vitals,
    life_travels, revive_candidate, revive_hp, scaled_damage, scaled_max_hp, threat_nearby,
    weapon_class,
};
use crate::logic::deeds::notes;
use crate::logic::enemy_ai::{Archetype, Around, Footing, HitResult, splicer};
use crate::logic::feel::HitStop;
use crate::logic::inbound::Answers;
use crate::logic::math::{Rect, V2};
use crate::logic::movement::{AttackDir, MoveInput};
use crate::logic::tuning::{TUNING_PATH, Tuning};
use crate::logic::zone::TILE;
use crate::nodes::audio;
use crate::nodes::camera::GameCamera;
use crate::nodes::combat_hud::{CombatHud, PartyEntry};
use crate::nodes::enemy::EnemyNode;
use crate::nodes::fx::{Dust, FxLayer};
use crate::nodes::hands;
use crate::nodes::player::{PlayerAvatar, TickOut};
use crate::nodes::prefs;

/// Reads `res://data/tuning.json` (defaults for anything missing), with the player's
/// hit-stop setting applied.
pub(super) fn load_tuning() -> Tuning {
    let mut t = if FileAccess::file_exists(TUNING_PATH) {
        let text = FileAccess::get_file_as_string(TUNING_PATH).to_string();
        Tuning::from_json(&text).unwrap_or_else(|e| {
            godot_warn!("{TUNING_PATH}: {e}; using defaults");
            Tuning::default()
        })
    } else {
        Tuning::default()
    };
    let k = crate::nodes::prefs::hitstop_scale();
    let h = &mut t.hitstop;
    for v in [&mut h.hit, &mut h.crit, &mut h.kill, &mut h.hurt] {
        *v *= k;
    }
    t
}

/// Adds the combat input actions (interact, ping) if `project.godot` doesn't define them.
pub(super) fn ensure_combat_actions() {
    let mut map = InputMap::singleton();
    for (action, key, joy) in [
        ("interact", Key::E, JoyButton::B),
        ("ping", Key::G, JoyButton::LEFT_SHOULDER),
    ] {
        if map.has_action(action) {
            continue;
        }
        map.add_action(action);
        let mut k = InputEventKey::new_gd();
        k.set_physical_keycode(key);
        map.action_add_event(action, &k);
        let mut j = InputEventJoypadButton::new_gd();
        j.set_button_index(joy);
        map.action_add_event(action, &j);
    }
}

/// `--down-after` waits this long (s) for an ally to be beside us.
const DOWN_WAIT: f32 = 10.0;

/// Per-session combat state.
pub(super) struct Combat {
    /// What the next `[combat] hurt` line names as the blow (a projectile kind, a touch and
    /// the attacker's mode): play-test logs, so the pilot's deaths can be read.
    pub(super) hurt_cause: &'static str,
    /// Blows that landed on our character this session (enemy hits, shots, hazards; not
    /// damage over time or the gloom): the lantern dims once per blow.
    pub(super) blows: u32,
    /// Enemies whose kill rewards were just granted (entity -> session time): a second death
    /// report for the same enemy (e.g. around an authority hand-over) pays nothing.
    pub(super) rewarded: std::collections::HashMap<coop_protocol::EntityId, f32>,
    pub tuning: Tuning,
    pub(super) fx: Gd<FxLayer>,
    pub(super) camera: Gd<GameCamera>,
    pub(super) hud: CombatHud,
    pub(super) vitals: Vitals,
    revive: ReviveChannel,
    ledger: HitLedger,
    /// Other players' hits we settle and answer.
    answers: Answers,
    kills: KillBook,
    hit_seq: u32,
    /// Player count enemies are scaled for (as announced by the authority).
    pub(super) scale_players: u32,
    music: MusicDirector,
    pub(super) last_fight_t: f32,
    player_stop: HitStop,
    steps: StepTracker,
    remote_steps: BTreeMap<PlayerId, StepTracker>,
    remote_anim: BTreeMap<PlayerId, AnimState>,
    remote_sliding: BTreeSet<PlayerId>,
    reviving_me: BTreeSet<PlayerId>,
    heartbeat_t: f32,
    wall_dust_t: f32,
    clank_swing: u32,
    interact_held: bool,
    /// Settings -> revive toggle: a tap latched "reviving" on.
    revive_latch: bool,
    forced_down: bool,
    shot_t: f32,
    shots_taken: u32,
    status_t: f32,
    bot_attack_t: f32,
    bot_jump_t: f32,
    /// Bot walking off a ledge to a downed ally or a foe under it (direction).
    bot_step_off: Option<f32>,
    run_fps: f32,
    run_frames: u32,
}

impl Combat {
    pub(super) fn new(
        world_root: &mut Gd<Node2D>,
        player: &mut Gd<PlayerAvatar>,
        limits: V2,
    ) -> Self {
        ensure_combat_actions();
        let tuning = load_tuning();
        let mut fx = FxLayer::new_alloc();
        fx.set_name("Fx");
        world_root.add_child(&fx);
        let mut camera = GameCamera::new_alloc();
        camera.set_name("Camera");
        world_root.add_child(&camera);
        let feet = player.bind().feet();
        {
            let mut c = camera.bind_mut();
            c.configure(tuning.camera.clone(), tuning.shake.clone(), limits);
            c.snap(feet);
        }
        player
            .bind_mut()
            .set_combat_params(tuning.combat.attack_buffer, tuning.combat.dash_iframes);
        let hud = CombatHud::new(world_root);
        audio::set_music_tuning(tuning.music.clone());
        audio::music(Some(Track::Explore));
        audio::ambience(true);
        let sheet = crate::nodes::appearance_rig::anim_sheet();
        let (run_fps, run_frames) = sheet.get("run").map_or((12.0, 6), |a| (a.fps, a.frames));
        Self {
            hurt_cause: "",
            blows: 0,
            tuning,
            fx,
            camera,
            hud,
            vitals: Vitals::default(),
            revive: ReviveChannel::default(),
            ledger: HitLedger::default(),
            answers: Answers::hits(),
            kills: KillBook::default(),
            hit_seq: 0,
            scale_players: 1,
            music: MusicDirector::default(),
            last_fight_t: -100.0,
            player_stop: HitStop::default(),
            steps: StepTracker::default(),
            remote_steps: BTreeMap::new(),
            remote_anim: BTreeMap::new(),
            remote_sliding: BTreeSet::new(),
            reviving_me: BTreeSet::new(),
            heartbeat_t: 0.0,
            wall_dust_t: 0.0,
            clank_swing: u32::MAX,
            interact_held: false,
            revive_latch: false,
            rewarded: std::collections::HashMap::new(),
            forced_down: false,
            shot_t: 0.0,
            shots_taken: 0,
            status_t: 0.0,
            bot_attack_t: 0.0,
            bot_jump_t: 0.0,
            bot_step_off: None,
            run_fps,
            run_frames,
        }
    }

    /// The fight bot may hop now (and does: the next hop waits).
    pub(super) fn bot_ready_to_hop(&mut self) -> bool {
        let ready = self.bot_jump_t <= -0.6;
        if ready {
            self.bot_jump_t = 0.8;
        }
        ready
    }

    pub(super) fn bot_hopping(&self) -> bool {
        self.bot_jump_t > 0.4
    }

    /// Knockback for a hit; `weapon_mul` is the equipped weapon class's knockback multiplier.
    fn knockback(&self, dir: AttackDir, facing: i8, crit: bool, weapon_mul: f32) -> V2 {
        let c = &self.tuning.combat;
        let k = match dir {
            AttackDir::Side => {
                V2::new(c.knockback_side[0] * f32::from(facing), c.knockback_side[1])
            }
            AttackDir::Up => V2::from_arr(c.knockback_up),
            AttackDir::Down => V2::from_arr(c.knockback_down),
        };
        let k = k * weapon_mul.clamp(0.3, 3.0);
        if crit { k * c.crit_knockback_mul } else { k }
    }
}

fn key_for(id: PlayerId) -> String {
    format!("wall_slide_{}", id.0)
}

fn dir_vec(dir: AttackDir, facing: i8) -> [i8; 2] {
    match dir {
        AttackDir::Side => [facing, 0],
        AttackDir::Up => [0, -1],
        AttackDir::Down => [0, 1],
    }
}

impl Session {
    /// Players currently in the world (1 offline).
    fn player_count(&self) -> u32 {
        if self.net.is_some() && self.my_id.is_some() {
            self.remotes.len() as u32 + 1
        } else {
            1
        }
    }

    pub(super) fn me(&self) -> PlayerId {
        self.my_id.unwrap_or(PlayerId(0))
    }

    fn allies_present(&self) -> bool {
        self.net.is_some() && !self.remotes.is_empty()
    }

    fn auth_label(&self) -> String {
        match (self.net.is_some(), self.authority) {
            (true, Some(a)) => format!("#{}", a.0),
            _ => "solo".to_owned(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Hooks called from the session tick
// ---------------------------------------------------------------------------------------------

thread_local! {
    /// Hits held by the `--hold-hits-after` test hook.
    static HELD_HITS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Session time of the first held hit (-1: none yet).
    static HELD_FIRST: std::cell::Cell<f32> = const { std::cell::Cell::new(-1.0) };
}

impl Game {
    /// Before the local player's tick: fight bot, downed lock-out, interact/ping, hit-stop.
    pub(super) fn combat_input(
        &mut self,
        s: &mut Session,
        mut input: MoveInput,
        dt: f32,
    ) -> MoveInput {
        let frozen = s.combat.player_stop.tick(dt);
        s.player.bind_mut().frozen = frozen;
        if let Some(at) = self.opts.down_after
            && s.time >= at
            && !s.combat.forced_down
            && s.allies_present()
            && s.combat.vitals.is_alive()
            && (s.time >= at + DOWN_WAIT || self.ally_beside(s))
        {
            s.combat.forced_down = true;
            godot_print!("[combat] test hook: dropping to 0 HP");
            s.player.bind_mut().kill_now();
        }
        if let Some(cap) = self.opts.max_hp {
            let mut p = s.player.bind_mut();
            p.max_hp = p.max_hp.min(cap);
            p.hp = p.hp.min(p.max_hp);
        }
        let mut interact = false;
        if self.opts.bot && self.opts.fight {
            let (bot, hold) = self.fight_bot(s, dt);
            input = bot;
            interact = hold;
        } else if !self.opts.bot && !s.social.captures_input() {
            let i = Input::singleton();
            // Hold Interact revives; not while it means something else: Back in a menu or a
            // dialogue, an ability with the modifier, or a skill check in progress.
            let held = if crate::nodes::prefs::revive_toggle() {
                // Toggle: a tap starts reviving, a tap or moving stops it.
                if hands::just_pressed("interact") {
                    s.combat.revive_latch = !s.combat.revive_latch;
                    godot_print!("[combat] revive toggled: {}", s.combat.revive_latch);
                }
                if i.is_action_pressed("move_left")
                    || i.is_action_pressed("move_right")
                    || hands::pressed("jump")
                {
                    s.combat.revive_latch = false;
                }
                s.combat.revive_latch
            } else {
                hands::pressed("interact")
            };
            interact =
                held && !self.menu_is_open() && !s.quests.dialogue_open() && !self.prof_busy(s);
            // Tap: "here" ("help" while down); hold: the ping wheel (`game/coop.rs`).
            self.coop_ping_input(s, dt);
        }
        s.combat.interact_held = interact;
        if !s.combat.vitals.is_alive() {
            return MoveInput::default();
        }
        input
    }

    /// Right after the local player's tick: swing/move sounds + VFX, and the hits it landed.
    pub(super) fn combat_after_player(&mut self, s: &mut Session, out: &TickOut, dt: f32) {
        let (feet, facing, vel, on_floor) = {
            let p = s.player.bind();
            (p.feet(), p.facing(), p.velocity(), p.on_floor())
        };
        let fb = s.combat.tuning.feedback.clone();

        if let Some(dir) = out.events.attack {
            let weapon = weapon_class(
                self.character
                    .equipment
                    .get(&coop_protocol::EquipSlot::Weapon)
                    .and_then(|w| w.def())
                    .and_then(|d| d.weapon_class()),
            );
            let d = dir_vec(dir, facing);
            // Heavy (charged) swings are flagged in the weapon byte's top bit.
            let weapon = if out.events.heavy {
                weapon | 0x80
            } else {
                weapon
            };
            s.send(coop_protocol::ClientMsg::Event(GameEvent::AttackStarted {
                dir: d,
                weapon,
            }));
            if out.events.heavy {
                s.combat.camera.bind_mut().add_trauma(0.15);
                audio::play(ev::DASH);
            }
            audio::play(ev::SWING);
            s.combat
                .fx
                .bind_mut()
                .slash(feet, d, weapon, Color::from_rgba8(255, 255, 255, 230));
        }
        if out.events.charged {
            audio::play(ev::UI_MOVE);
            let mut fx = s.combat.fx.bind_mut();
            fx.play("charge_ready", "", feet, f32::from(facing));
        }
        if out.events.jumped {
            audio::play(if out.events.wall_jumped {
                "wall_jump"
            } else if out.events.air_jumped {
                "double_jump"
            } else {
                ev::JUMP
            });
            s.combat.fx.bind_mut().dust(feet, Dust::Jump, facing);
        }
        if out.events.kicked {
            audio::play(ev::WATER_KICK);
        }
        if out.events.dashed {
            audio::play(ev::DASH);
            s.combat.fx.bind_mut().dust(feet, Dust::Dash, facing);
        }
        if let Some(speed) = out.landed
            && speed >= fb.land_min_speed
        {
            audio::play(ev::LAND);
            s.combat.fx.bind_mut().dust(feet, Dust::Land, facing);
            if speed >= fb.hard_land_speed {
                let t = s.combat.tuning.shake.hard_land;
                s.combat.camera.bind_mut().add_trauma(t);
            }
        }
        let running = out.anim == AnimState::Run && on_floor;
        let (fps, frames) = (s.combat.run_fps, s.combat.run_frames);
        if s.combat.steps.update(running, dt, fps, frames, &[0, 3]) {
            audio::play(Self::footstep_event(s, feet));
        }
        if out.wall_sliding {
            audio::set_loop("wall_slide_me", ev::WALL_SLIDE, Some(feet), true);
            s.combat.wall_dust_t -= dt;
            if s.combat.wall_dust_t <= 0.0 {
                s.combat.wall_dust_t = fb.wall_dust_interval;
                s.combat.fx.bind_mut().dust(feet, Dust::Wall, facing);
            }
        } else {
            audio::set_loop("wall_slide_me", ev::WALL_SLIDE, None, true);
        }

        // Hits this tick.
        let mut landed_any = false;
        for (eid, dir) in out.hits.iter().copied() {
            if eid == super::duel::OPPONENT {
                landed_any = true;
                self.duel_swing(s, dir);
                continue;
            }
            if eid.0 >= crate::nodes::projectiles::PROJ_ENTITY_BASE {
                // A slash met a projectile: struck down (or deflected with good timing).
                landed_any |= self.enc_strike(s, eid, dir);
                continue;
            }
            let Some((center, alive)) = s.enemies.get(&eid).map(|e| {
                let e = e.bind();
                (e.center(), e.alive())
            }) else {
                continue;
            };
            if !alive {
                continue;
            }
            landed_any = true;
            // RPG stats: Attack x weapon class, crit chance, fury buff (`Game::roll_hit`).
            let (damage, weapon_knock, crit) = self.roll_hit(s);
            let heavy = s.player.bind().swing_heavy();
            // Combo finisher, relic damage, kindle, on-hit statuses (`game/kit.rs`).
            let (damage, combo_knock, status) = self.kit_melee_hit(s, damage, crit, dir, heavy);
            // A weapon coating's status (`game/professions.rs`) when the kit rolled none.
            let status = match status {
                Some(st) => Some(st),
                None => self.prof_coating_hit(s),
            };
            // Named gear (`game/named.rs`).
            let air = !s.player.bind().on_floor();
            let push = s.combat.knockback(dir, facing, false, weapon_knock);
            let turned = s
                .enemies
                .get(&eid)
                .is_some_and(|e| e.bind().brain().blocks(push));
            let (damage, crit) = if turned {
                (damage, crit)
            } else {
                self.named_blow(s, eid, damage, crit, heavy, Some(dir), air, 1.0)
            };
            let status = self.named_status(s, eid, dir, heavy, status);
            let damage = self.test_hit_mul(damage);
            let mut knock = s.combat.knockback(dir, facing, crit, weapon_knock) * combo_knock;
            let damage = if heavy {
                knock = knock * s.combat.tuning.combat.heavy_knock_mul;
                ((damage as f32) * s.combat.tuning.combat.heavy_damage_mul).round() as i32
            } else {
                damage
            };
            // The Counterpoise's open eye: a slash that meets it does more.
            let damage = self.enc_weak_spot(s, eid, damage, false, |eye| {
                s.player
                    .bind()
                    .attack_hitbox()
                    .is_some_and(|(r, ..)| r.intersects(eye))
            });
            Self::named_echo(s, eid, damage);
            let seq = Self::next_hit_seq(s);

            // A guard's shield turns side hits from the front aside: clank, no number (the
            // authority decides; this is the same rule on the replicated state).
            let blocked = s.enemies.get(&eid).and_then(|e| {
                let e = e.bind();
                e.brain().blocks(knock).then(|| {
                    e.brain()
                        .def
                        .sounds
                        .block
                        .clone()
                        .unwrap_or_else(|| ev::CLANK.to_owned())
                })
            });
            if let Some(sound) = blocked {
                audio::play(&sound);
                s.combat.fx.bind_mut().clank(center, knock);
                s.combat.camera.bind_mut().add_trauma(0.08);
                s.combat.last_fight_t = s.time;
                godot_print!("[combat] blocked by e={} (shield)", eid.0);
                self.send_enemy_hit(s, seq, eid, damage, crit, knock);
                continue;
            }
            Self::named_goes_on(s, eid, damage);

            // Instant local feedback (the HP change itself waits for the authority).
            let hs = &s.combat.tuning.hitstop;
            let stop = if crit { hs.crit } else { hs.hit };
            s.combat.player_stop.add(stop);
            if let Some(e) = s.enemies.get_mut(&eid) {
                let mut e = e.bind_mut();
                e.flash();
                e.freeze(stop);
            }
            // (Iron, plumage, a hand in the way: hardly anything gets through.)
            let rings = s
                .enemies
                .get(&eid)
                .is_some_and(|e| e.bind().brain().worth(100, knock) <= 30);
            audio::play(if rings { ev::CLANK } else { ev::HIT });
            if dir == AttackDir::Down {
                audio::play(ev::POGO);
            }
            let sh = &s.combat.tuning.shake;
            let trauma = if crit { sh.crit } else { sh.hit };
            s.combat.camera.bind_mut().add_trauma(trauma);
            // (With Kindred Strike's bonus, as the hit will land.)
            let shown = self.coop_kindred_preview(s, eid, damage);
            // (Tied to a splicer, a mini-boss's shell: the full damage is sent, the authority takes
            // off the same.)
            let shown = s
                .enemies
                .get(&eid)
                .map_or(shown, |e| e.bind().brain().worth(shown, knock));
            let class = self.weapon_class();
            {
                let mut fx = s.combat.fx.bind_mut();
                if rings {
                    fx.clank(center, knock);
                } else {
                    fx.weapon_hit(center, knock, crit, class);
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
            s.combat.last_fight_t = s.time;
            // The wielded weapon's skill (`game/skills.rs`).
            self.skills_weapon_hit(s, eid, damage);
            self.challenges_weapon_landed(s, Self::in_the_air(s));
            self.send_enemy_hit_ex(s, seq, eid, damage, crit, knock, status);
        }

        // Clank: a swing that meets solid level geometry without hitting an enemy.
        let hb = s.player.bind().attack_hitbox();
        if let Some((rect, _dir, swing)) = hb
            && !landed_any
            && swing != s.combat.clank_swing
            && let Some(at) = solid_contact(&s.level.solids, rect, feet)
        {
            s.combat.clank_swing = swing;
            audio::play(ev::CLANK);
            s.combat.fx.bind_mut().clank(at, at - feet);
        } else if landed_any && let Some((_, _, swing)) = hb {
            s.combat.clank_swing = swing;
        }
        let _ = vel;
    }

    /// The archer's own share of a hit-stop.
    pub(super) fn combat_shot_stop(&mut self, s: &mut Session, secs: f32) {
        s.combat.player_stop.add(secs);
    }

    /// One of our hits on an enemy: the authority applies it, everyone else asks the authority
    /// (`EntityHit`) and keeps it in the ledger until acknowledged.
    pub(super) fn send_enemy_hit(
        &mut self,
        s: &mut Session,
        seq: u32,
        eid: EntityId,
        damage: i32,
        crit: bool,
        knock: V2,
    ) {
        self.send_enemy_hit_ex(s, seq, eid, damage, crit, knock, None);
    }

    /// [`Self::send_enemy_hit`] with a status the authority applies to the enemy
    /// (`EntityHitStatus`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn send_enemy_hit_ex(
        &mut self,
        s: &mut Session,
        seq: u32,
        eid: EntityId,
        damage: i32,
        crit: bool,
        knock: V2,
        status: Option<HitStatus>,
    ) {
        // Co-op synergies (Kindred Strike) see every hit of ours first.
        let own = status.and_then(|st| crate::logic::magic::split_status(st.status).0);
        let damage = self.coop_our_hit(s, eid, damage, own);
        // A limned foe's light is struck out by any hit but a focus's.
        let status = Self::magic_striking(s, eid, status);
        let me = s.me();
        if s.is_authority() {
            self.apply_hit_ex(s, me, Some(seq), eid, damage, crit, knock, status);
        } else {
            s.combat.ledger.record(PendingHit {
                attacker: me,
                seq,
                entity: eid,
                damage,
                crit,
                knockback: knock.arr(),
                status,
                t: super::now_secs(),
            });
            let event = match status {
                None => GameEvent::EntityHit {
                    seq,
                    entity: eid,
                    damage,
                    crit,
                    knockback: knock.arr(),
                },
                Some(st) => GameEvent::EntityHitStatus {
                    seq,
                    entity: eid,
                    damage,
                    crit,
                    knockback: knock.arr(),
                    status: st.status,
                    secs: st.secs,
                    power: st.power,
                    stacks: st.stacks,
                },
            };
            s.send(coop_protocol::ClientMsg::Event(event));
        }
    }

    /// Test hook `--hit-mul`: scales our damage (fast boss runs in smoke tests). The `onehit`
    /// cheat: more than anything has.
    pub(super) fn test_hit_mul(&self, damage: i32) -> i32 {
        if self.dev.cheats.one_hit {
            return 999_999;
        }
        match self.opts.hit_mul {
            Some(m) => ((damage as f32) * m).round().max(1.0) as i32,
            None => damage,
        }
    }

    /// Next hit sequence number of ours.
    pub(super) fn next_hit_seq(s: &mut Session) -> u32 {
        s.combat.hit_seq = s.combat.hit_seq.wrapping_add(1);
        s.combat.hit_seq
    }

    /// Enemy contact/lunge damage to the local player (victim-authoritative).
    pub(super) fn combat_contact_damage(&mut self, s: &mut Session) {
        if !s.combat.vitals.is_alive() || !s.player.bind().alive() || self.rpg.peaceful {
            return;
        }
        let hb = s.player.bind().hurtbox();
        let class = self.weapon_class();
        let tuning = &s.combat.tuning.combat;
        let hit = s.enemies.iter().find_map(|(id, e)| {
            let e = e.bind();
            // A swung oar, claw or neck first (it hits harder than the body behind it).
            if let Some((_, dmg, knock)) = e.strike().filter(|(r, _, _)| r.intersects(&hb)) {
                let mode = e.brain().mode;
                return Some((*id, dmg, knock, e.feet().x, e.kind_key(), mode));
            }
            // A burst all round (a circle).
            if let Some((_, _, dmg, knock)) = e
                .burst()
                .filter(|(c, r, _, _)| (*c - hb.nearest(*c)).length() < *r)
            {
                let mode = e.brain().mode;
                return Some((*id, dmg, knock, e.center().x, e.kind_key(), mode));
            }
            if !e.alive() || !e.contact_box().intersects(&hb) {
                return None;
            }
            let (mut dmg, mut knock) = e.contact_damage()?;
            if e.is_boss() || e.brain().def.is_mini() {
                (dmg, knock) = tuning.body_blow(class, dmg, knock);
            }
            Some((*id, dmg, knock, e.feet().x, e.kind_key(), e.brain().mode))
        });
        let Some((source, base, knock, from_x, kind, mode)) = hit else {
            return;
        };
        s.combat.hurt_cause = match mode {
            crate::logic::enemy_ai::Mode::Attack => "touch:attack",
            crate::logic::enemy_ai::Mode::Windup => "touch:windup",
            _ => "touch",
        };
        let players = s.combat.scale_players.max(1);
        let amount = scaled_damage(base, players, &s.combat.tuning.coop);
        if self.combat_damage_player_knock(s, amount, from_x, Some(source), knock) {
            // Some kinds inflict a status (`statuses.json` `enemy_sources`).
            self.kit_hurt_by(s, kind, amount);
        }
    }

    /// Damage to the local player from an enemy (`source`) or a hazard (spikes): defence, hit
    /// feedback, `PlayerHurt` for everyone else, and the downed/death flow at 0 HP.
    pub(super) fn combat_damage_player(
        &mut self,
        s: &mut Session,
        raw: i32,
        from_x: f32,
        source: Option<EntityId>,
    ) {
        self.combat_damage_player_knock(s, raw, from_x, source, 1.0);
    }

    /// [`Self::combat_damage_player`] with a knockback multiplier (heavy hitters).
    pub(super) fn combat_damage_player_knock(
        &mut self,
        s: &mut Session,
        raw: i32,
        from_x: f32,
        source: Option<EntityId>,
        knock: f32,
    ) -> bool {
        // (Taken now: a blow that doesn't land must not name the next one.)
        let cause = std::mem::take(&mut s.combat.hurt_cause);
        if source.is_some() {
            self.named_dodged(s, cause);
        }
        if !s.combat.vitals.is_alive()
            || !s.player.bind().alive()
            || self.rpg.peaceful
            || self.opts.invulnerable
            || self.dev.cheats.untouchable()
        {
            return false;
        }
        // Skill trees: hazard ward (Wayfaring) and an ally's shield aura (Kinship).
        let raw = if source.is_none() {
            raw * (100 - s.kit.relics.hazard_ward_pct.clamp(0, 80)) / 100
        } else {
            raw
        };
        let raw = (raw * (100 - s.skills.aura_in.defence_pct.clamp(0, 50)) / 100).max(1);
        // The Sounding: Glass Lantern.
        let raw = (raw * Self::sounding_taken_pct(s) / 100).max(1);
        let (raw, knock) = match source {
            Some(_) => (
                self.named_guarded(s, raw),
                if Self::named_stands(s) {
                    crate::logic::movement::STANDS
                } else {
                    knock
                },
            ),
            None => (raw, knock),
        };
        // Defence from the RPG stats (CombatProfile::damage_taken), then shells / the locket.
        let amount = self.character.combat().damage_taken(raw);
        let harm = Harm::of(source);
        if source.is_some() && self.named_rewinds(s, amount) {
            return false;
        }
        let hit = self.kit_before_damage(s, amount, harm);
        if hit.after_shell < amount {
            // Barkhide: a shell took (some of) the blow.
            s.skills.trainer.guarded();
        }
        if hit.free {
            // Assist option "hazards cost nothing": only thrown back. (Nobody is told of a hurt
            // that wasn't one.)
            if !s.player.bind_mut().shoved(from_x, knock) {
                return false;
            }
            audio::play(ev::HURT);
            s.combat.last_fight_t = s.time;
            godot_print!("[assist] {harm:?}: {} -> 0", hit.after_shell);
            return false;
        }
        let dealt = s
            .player
            .bind_mut()
            .take_damage_knock(hit.amount, 0, from_x, knock);
        let Some(dealt) = dealt else {
            return false;
        };
        // What the blow was before the assist option, for what it teaches and what thorns return.
        let full = if hit.eased {
            godot_print!("[assist] {harm:?}: {} -> {dealt}", hit.after_shell);
            hit.after_shell
        } else {
            dealt
        };
        let felt = assist::felt(harm, full, dealt);
        let (feet, hp, max_hp) = {
            let p = s.player.bind();
            (p.feet(), p.hp, p.max_hp)
        };
        let fb = s.combat.tuning.feedback.clone();
        audio::play(ev::HURT);
        s.combat.player_stop.add(s.combat.tuning.hitstop.hurt);
        let t = s.combat.tuning.shake.hurt;
        s.combat.camera.bind_mut().add_trauma(t);
        s.combat.fx.bind_mut().damage_number(
            feet - V2::new(0.0, 34.0),
            dealt,
            false,
            true,
            fb.damage_number_life,
            fb.damage_number_rise,
        );
        s.combat.last_fight_t = s.time;
        s.send(coop_protocol::ClientMsg::Event(GameEvent::PlayerHurt {
            amount: dealt,
            hp,
            source,
        }));
        s.combat.blows += 1;
        self.challenges_deed(s, &crate::logic::challenges::Deed::Hurt);
        let by = source.map_or_else(|| "hazard".to_owned(), |e| format!("e={}", e.0));
        let cause = if cause.is_empty() && source.is_none() {
            "hazard"
        } else {
            cause
        };
        godot_print!("[combat] hurt by {by} dmg={dealt} hp={hp}/{max_hp} cause={cause}");
        // Barkhide: damage taken (and survived, or not).
        s.skills
            .trainer
            .hurt(felt as f32 * 100.0 / max_hp.max(1) as f32);
        self.kit_after_damage(s, felt, source);
        if hp <= 0 {
            self.combat_on_lethal(s, true);
        }
        true
    }

    /// HP hit zero: down (co-op) or dead (solo / nobody to revive). `penalty` applies the RPG
    /// death penalty on a full death (false when the caller already did).
    pub(super) fn combat_on_lethal(&mut self, s: &mut Session, penalty: bool) {
        let allies = s.allies_present();
        match s.combat.vitals.on_lethal(allies, &s.combat.tuning.coop) {
            Some(LifeEvent::Downed) => {
                s.player.bind_mut().downed = true;
                let bleed = s.combat.tuning.coop.bleed_out;
                s.send(coop_protocol::ClientMsg::Event(GameEvent::PlayerDowned {
                    bleed_out: bleed,
                }));
                audio::play(ev::DIED);
                s.toast("You're down! A teammate next to you can revive you");
                godot_print!("[combat] downed");
            }
            Some(LifeEvent::Died) => {
                s.send(coop_protocol::ClientMsg::Event(GameEvent::PlayerDied));
                audio::play(ev::DIED);
                s.toast("You fell!");
                godot_print!("[combat] died");
                if penalty {
                    // Full death: the RPG death penalty (coins dropped where you fell).
                    self.on_player_died(s);
                }
            }
            _ => {}
        }
    }

    /// Enemies: simulate (authority, with player-count scaling) or follow snapshots.
    pub(super) fn combat_enemies(&mut self, s: &mut Session, dt: f32, now: f64) {
        if s.is_authority() {
            let n = s.player_count();
            if n != s.combat.scale_players {
                let old = s.combat.scale_players;
                s.combat.scale_players = n;
                for e in s.enemies.values_mut() {
                    let base = e.bind().base_max_hp();
                    let max = scaled_max_hp(base, n, &s.combat.tuning.coop);
                    e.bind_mut().rescale(max);
                }
                s.send(coop_protocol::ClientMsg::Event(GameEvent::EnemyScale {
                    players: n.min(255) as u8,
                }));
                godot_print!("[combat] enemies scaled for {n} players (was {old})");
            }
            let mut targets = Vec::new();
            // Who is in the air (skimmers rake airborne players), same order as `targets`.
            let mut airborne = Vec::new();
            // (Who fights a friendly duel is no foe's business.)
            let feet = s.player.bind().feet();
            let spared = s.my_id.is_some_and(|me| s.coop.duel.spared(me, feet));
            if !spared && s.combat.vitals.is_alive() && s.player.bind().alive() {
                targets.push(s.player.bind().feet());
                airborne.push(s.player.bind().airborne());
            }
            for (id, r) in &s.remotes {
                let r = r.bind();
                if let Some(st) = r
                    .last_state()
                    .filter(|st| st.hp > 0 && st.anim != AnimState::Downed)
                    .filter(|_| !s.coop.duel.spared(*id, r.feet()))
                {
                    targets.push(r.feet());
                    airborne.push(matches!(
                        st.anim,
                        AnimState::Jump
                            | AnimState::Fall
                            | AnimState::Dash
                            | AnimState::AttackDown
                            | AnimState::WallSlide
                    ));
                }
            }
            // Wardens: where every living warden stands (each one's partner is the nearest).
            let wardens: Vec<(EntityId, V2)> = s
                .enemies
                .iter()
                .filter(|(_, e)| {
                    let e = e.bind();
                    e.alive()
                        && e.brain().def.archetype == crate::logic::enemy_ai::Archetype::Warden
                })
                .map(|(id, e)| (*id, e.bind().feet()))
                .collect();
            self.zone_return_rested(s);
            let windups = assist::windups(prefs::windups(), true, s.remotes.len());
            // Menders: every living foe they can heal, and whether it is hurt.
            let patients: Vec<(V2, bool)> = s
                .enemies
                .values()
                .filter_map(|e| {
                    let e = e.bind();
                    (e.alive() && crate::logic::enemy_ai::mender::can_heal(e.brain().def))
                        .then(|| (e.feet(), e.hp() < e.max_hp()))
                })
                .collect();
            // Splicers: every living foe they can tie, who ties whom already, and the terrain for
            // the kinds that look along lines or step to places (`Sense::footing`).
            let tieable: Vec<(u32, V2)> = s
                .enemies
                .iter()
                .filter_map(|(id, e)| {
                    let e = e.bind();
                    (e.alive() && splicer::can_tie(e.brain().def)).then(|| (id.0, e.feet()))
                })
                .collect();
            let lines: Vec<(EntityId, u32)> = s
                .enemies
                .iter()
                .filter_map(|(id, e)| Some((*id, splicer::link(e.bind().brain())?)))
                .collect();
            let gates = s
                .zone
                .props
                .as_ref()
                .map(|p| p.closed_gate_rects())
                .unwrap_or_default();
            let level = s.level.clone();
            let footing = Footing {
                solids: &level.solids,
                platforms: &level.platforms,
                gates: &gates,
                span: (TILE, level.pixel_size().x - TILE),
            };
            let bounds = crate::logic::enemy_ai::keep::Bounds {
                ground: footing,
                deepest: &level.deepest,
                height: level.pixel_size().y,
            };
            let hazards = if s.enemies.values().any(|e| e.bind().brain().def.is_rare()) {
                crate::logic::enemy_ai::rare::spikes(s.zone.zone())
            } else {
                Vec::new()
            };
            let mut ticks = Vec::new();
            // A sealed boss arena: enemies inside it don't see players outside the gate (a
            // player who fell and respawned at the shrine outside). Otherwise a solo wipe never
            // reset the fight: the boss kept its HP and its targets through the gate.
            let arena = Self::sealed_arena(s);
            let inside = |p: V2| arena.is_none_or(|a| a.inside(p));
            let (in_targets, in_air): (Vec<V2>, Vec<bool>) = targets
                .iter()
                .zip(airborne.iter())
                .filter(|(t, _)| inside(**t))
                .map(|(t, a)| (*t, *a))
                .unzip();
            // Lures: enemies near a decoy chase it instead of the players.
            let mut decoys = s.kit.decoys();
            decoys.extend(Self::named_lures(s));
            for (id, e) in s.enemies.iter_mut() {
                let (feet, speed, big) = {
                    let e = e.bind();
                    let d = e.brain().def;
                    let big = d.is_boss() || d.is_mini();
                    (e.feet(), e.statuses.speed_mul(), big)
                };
                let lured: Vec<V2> = decoys
                    .iter()
                    .filter(|d| d.pulls(feet) && !(d.small && big))
                    .map(|d| d.pos)
                    .take(1)
                    .collect();
                let (aim, air): (&[V2], &[bool]) = if !lured.is_empty() {
                    (&lured, &[])
                } else if arena.is_some_and(|a| a.inside(feet)) {
                    (&in_targets, &in_air)
                } else {
                    (&targets, &airborne)
                };
                let near = |a: &V2, b: &V2| (a.x - feet.x).abs().total_cmp(&(b.x - feet.x).abs());
                let mender = {
                    let e = e.bind();
                    let d = e.brain().def;
                    (d.archetype == crate::logic::enemy_ai::Archetype::Mender)
                        .then_some(d.ai.heal_range)
                };
                let (partner, wounded) = if let Some(range) = mender {
                    let close = |p: &V2, r: f32| (*p - feet).length() <= r;
                    (
                        patients
                            .iter()
                            .map(|(p, _)| *p)
                            .filter(|p| close(p, range * 2.0))
                            .min_by(near),
                        patients.iter().any(|(p, hurt)| *hurt && close(p, range)),
                    )
                } else {
                    let p = wardens
                        .iter()
                        .filter(|(wid, _)| wid != id)
                        .map(|(_, p)| *p)
                        .min_by(near);
                    (p, false)
                };
                let (ties, looks) = {
                    let e = e.bind();
                    let d = e.brain().def;
                    (d.archetype == Archetype::Splicer, d.needs_footing())
                };
                // (One line on a foe is enough: another splicer looks for someone else.)
                let allies: Vec<(u32, V2)> = if ties {
                    tieable
                        .iter()
                        .copied()
                        .filter(|(a, _)| !lines.iter().any(|(by, to)| by != id && to == a))
                        .collect()
                } else {
                    Vec::new()
                };
                let own = e.bind().brain().def.own();
                let water = (own == crate::logic::enemy_ai::defs::Own::Tide)
                    .then(|| s.zone.props.as_ref()?.tide_at(feet, s.zone.clock))
                    .flatten();
                let around = Around {
                    partner,
                    wounded,
                    allies: &allies,
                    footing: looks.then_some(footing),
                    hazards: &hazards,
                    water,
                    bounds: Some(bounds),
                };
                // Chill slows everything the enemy does (haste quickens it).
                let mut e = e.bind_mut();
                e.set_windups(windups);
                let t = e.simulate(dt * speed, aim, air, &around, n);
                drop(e);
                if !t.is_empty() {
                    ticks.push((*id, t));
                }
            }
            for (id, t) in ticks {
                if t.returned {
                    let feet = s.enemies[&id].bind().feet();
                    s.combat.fx.bind_mut().enemy_spawn(feet);
                }
                if t.respawned {
                    let feet = s.enemies[&id].bind().feet();
                    // Its next death is a new kill.
                    s.combat.rewarded.remove(&id);
                    self.forget_hits(s, Some(id));
                    self.enc_on_respawn(s, id);
                    audio::play_at(ev::ENEMY_SPAWNED, feet);
                    s.combat.fx.bind_mut().enemy_spawn(feet);
                }
                self.enc_enemy_events(s, id, t.events);
            }
        } else {
            for e in s.enemies.values_mut() {
                e.bind_mut().puppet(now, dt);
            }
        }
        self.enc_links(s, dt);
        self.assist_log(s);
        let active = s.enemies.values().filter(|e| e.bind().alive()).count() as u32;
        crate::logic::perf::update_scene(|sc| sc.enemies_active = active);
    }

    /// Applies an entity snapshot from the authority (puppets only).
    pub(super) fn combat_apply_entity_states(
        &mut self,
        s: &mut Session,
        states: &[EntityState],
        now: f64,
    ) {
        for st in states {
            self.dev_adopt_enemy(s, st);
            self.rare_adopt(s, st);
            let Some(e) = s.enemies.get_mut(&st.id) else {
                continue;
            };
            let t = e.bind_mut().apply_state(now, st);
            let feet = e.bind().feet();
            if t.returned {
                s.combat.fx.bind_mut().enemy_spawn(feet);
            }
            if t.respawned {
                self.forget_hits(s, Some(st.id));
                audio::play_at(ev::ENEMY_SPAWNED, feet);
                s.combat.fx.bind_mut().enemy_spawn(feet);
            }
        }
    }

    /// After remote puppets: remote audio, life cycle, revive, camera, music, HUD, logging.
    pub(super) fn combat_post(&mut self, s: &mut Session, dt: f32) {
        self.combat_remote_audio(s, dt);
        self.combat_life(s, dt);
        self.combat_revive(s, dt);

        // Camera + listener.
        let (feet, vel, facing, on_floor, hp, max_hp) = {
            let p = s.player.bind();
            (
                p.feet(),
                p.velocity(),
                p.facing(),
                p.on_floor(),
                p.hp,
                p.max_hp,
            )
        };
        // (The screenshot tour drives the camera itself.)
        if !s.zone.tour_active() {
            let listener = s.combat.camera.bind_mut().update(
                dt,
                s.lodging.camera_focus().unwrap_or(feet),
                vel,
                facing,
                on_floor,
            );
            audio::set_listener(listener);
        }

        // Music: combat when enemies are close or we've just been fighting.
        let mt = s.combat.tuning.music.clone();
        let threat = threat_nearby(
            feet,
            s.enemies
                .values()
                .filter(|e| {
                    let e = e.bind();
                    e.alive() && !crate::logic::enemy_ai::champion::asleep(e.brain())
                })
                .map(|e| e.bind().feet()),
            mt.threat_radius,
        ) || s.time - s.combat.last_fight_t < mt.combat_memory;
        if s.enc.boss_active {
            // The boss track is forced for the whole fight (see `game/encounter.rs`).
            s.combat.music = MusicDirector::default();
        } else if let Some(track) = s
            .combat
            .music
            .update(dt, threat, mt.enter_delay, mt.exit_delay)
        {
            audio::music(Some(track));
        }

        // Low health: vignette + heartbeat.
        let fb = s.combat.tuning.feedback.clone();
        let frac = hp as f32 / max_hp.max(1) as f32;
        let low = s.combat.vitals.is_alive() && hp > 0 && frac <= fb.low_health;
        let vignette = if s.combat.vitals.is_downed() {
            0.6
        } else if low {
            if s.combat.heartbeat_t == 0.0 {
                use crate::nodes::speech::{Priority, say_as};
                say_as("health", "Low health", Priority::Important);
            }
            s.combat.heartbeat_t -= dt;
            if s.combat.heartbeat_t <= 0.0 {
                s.combat.heartbeat_t = fb.heartbeat_interval;
                audio::play(ev::LOW_HEALTH);
            }
            let beat = (s.time * std::f32::consts::TAU / fb.heartbeat_interval).sin() * 0.5 + 0.5;
            let pulse = crate::nodes::prefs::steady(beat, 0.6);
            0.35 + 0.35 * pulse * (1.0 - frac / fb.low_health.max(0.01))
        } else {
            s.combat.heartbeat_t = 0.0;
            0.0
        };
        s.combat.hud.set_vignette(vignette);
        self.combat_hud(s);

        // `--fight --shots=DIR` (windowed): periodic combat screenshots for reviewing feel.
        if self.opts.fight
            && let Some(dir) = self.opts.shots.clone()
        {
            s.combat.shot_t -= dt;
            let (every, cap) = self.opts.shot_every.map_or((0.45, 40), |e| (e, 150));
            if s.combat.shot_t <= 0.0 && s.combat.shots_taken < cap && s.time > 2.0 {
                s.combat.shot_t = every;
                s.combat.shots_taken += 1;
                self.combat_screenshot(&dir, &format!("combat_{:03}", s.combat.shots_taken));
            }
        }

        // Ledger housekeeping + periodic status log.
        let ttl = f64::from(s.combat.tuning.coop.hit_ledger_ttl);
        s.combat.ledger.expire(super::now_secs(), ttl);
        s.combat.status_t += dt;
        if s.combat.status_t >= 2.0 {
            s.combat.status_t = 0.0;
            let hp: Vec<String> = s
                .enemies
                .iter()
                .map(|(id, e)| {
                    let e = e.bind();
                    let b = e.brain();
                    let f = e.feet();
                    format!(
                        "e{}:{}/{}:{:?}@{:.0},{:.0}",
                        id.0,
                        e.hp(),
                        e.max_hp(),
                        b.mode,
                        f.x,
                        f.y
                    )
                })
                .collect();
            godot_print!(
                "[combat-status] t={:.1} auth={} scale={} kills={} ledger={} me={}/{} life={:?} enemies=[{}]",
                s.time,
                s.auth_label(),
                s.combat.scale_players,
                s.combat.kills.total,
                s.combat.ledger.pending_len(),
                s.player.bind().hp,
                s.player.bind().max_hp,
                s.combat.vitals.life,
                hp.join(" ")
            );
            if (s.time as i32) % 10 < 2 {
                godot_print!("[audio] {}", audio::stats_line());
                godot_print!("[fx] {}", s.combat.fx.bind().spawned_summary());
            }
        }
    }

    pub(super) fn combat_screenshot(&self, dir: &str, name: &str) {
        // `--ui-check`: the layout check on every screen a shot flag captures.
        if godot::classes::Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .any(|a| *a == "--ui-check")
        {
            let root = self.base().get_tree().get_root().upcast::<Node>();
            crate::nodes::ui_check::check_and_log(root, name);
        }
        if godot::classes::DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|t| t.get_image())
        else {
            return;
        };
        std::fs::create_dir_all(dir).ok();
        let path = format!("{dir}/{name}.png");
        img.save_png(&path);
        godot_print!("[combat] screenshot {path}");
    }

    fn combat_hud(&mut self, s: &mut Session) {
        let me = s.me();
        let mut entries = vec![{
            let p = s.player.bind();
            PartyEntry {
                key: me.0,
                name: self.character.name.clone(),
                level: self.character.combat_level(),
                hp: p.hp,
                max_hp: p.max_hp,
                downed: s.combat.vitals.is_downed(),
                dead: matches!(s.combat.vitals.life, crate::logic::coop::Life::Dead { .. }),
                is_me: true,
                authority: s.net.is_some() && s.is_authority(),
                elsewhere: None,
                kindle: Some(s.kit.kindle.frac()),
                bearing: String::new(),
            }
        }];
        let my_feet = s.player.bind().feet();
        for (id, r) in &s.remotes {
            let r = r.bind();
            let st = r.last_state().unwrap_or_default();
            entries.push(PartyEntry {
                key: id.0,
                name: r.player_name.clone(),
                level: st.level,
                hp: st.hp,
                max_hp: st.max_hp,
                downed: st.anim == AnimState::Downed,
                dead: st.anim == AnimState::Dead,
                is_me: false,
                authority: s.authority == Some(*id),
                elsewhere: None,
                kindle: Some(f32::from(st.kindle) / 100.0),
                bearing: crate::logic::party::bearing(my_feet, r.feet()),
            });
        }
        // Party members in other zones of the world (from the server's roster).
        for (id, m) in &s.zone.party {
            if Some(*id) == s.my_id || s.remotes.contains_key(id) {
                continue;
            }
            if let Some(z) = Self::party_elsewhere(s, *id) {
                entries.push(PartyEntry {
                    key: id.0,
                    name: m.name.clone(),
                    level: 0,
                    hp: 0,
                    max_hp: 0,
                    downed: false,
                    dead: false,
                    is_me: false,
                    authority: false,
                    elsewhere: Some(z),
                    kindle: None,
                    bearing: String::new(),
                });
            }
        }
        super::ui_tour::fake(|f| entries.extend(f.party.iter().cloned()));
        if crate::nodes::display::tip_squeeze() > 0 {
            crate::nodes::combat_hud::fold_party(
                &mut entries,
                crate::nodes::display::tip_list_room(),
            );
        }
        s.combat.hud.set_party(&entries);
        s.combat.hud.set_party_covered(s.quests.dialogue_open());

        let rt = s.combat.tuning.coop.revive_time;
        let (text, progress) = match s.combat.vitals.life {
            crate::logic::coop::Life::Downed { remaining } => {
                let who: Vec<String> = s
                    .combat
                    .reviving_me
                    .iter()
                    .map(|id| s.remote_name(*id))
                    .collect();
                let text = if who.is_empty() && s.combat.vitals.hold_bleed {
                    "DOWN - only an ally can revive you now".to_owned()
                } else if who.is_empty() {
                    format!("DOWN - {:.0}s until you bleed out", remaining.max(0.0))
                } else {
                    format!("{} is reviving you...", who.join(", "))
                };
                (
                    text,
                    Some(remaining / s.combat.tuning.coop.bleed_out.max(0.1)),
                )
            }
            crate::logic::coop::Life::Dead { respawn_in } => (
                format!(
                    "You fell. Back at your last rest point in {:.0}s",
                    respawn_in.max(0.0).ceil()
                ),
                None,
            ),
            crate::logic::coop::Life::Alive => match s.combat.revive.target {
                Some(t) => (
                    format!("Reviving {}...", s.remote_name(t)),
                    Some(s.combat.revive.fraction(rt)),
                ),
                None => {
                    let downed_near = revive_candidate(
                        s.player.bind().feet(),
                        s.remotes
                            .iter()
                            .filter(|(_, r)| r.bind().is_downed())
                            .map(|(id, r)| (*id, r.bind().feet())),
                        s.combat.tuning.coop.revive_radius,
                    );
                    match downed_near {
                        Some(t) => (
                            format!(
                                "{} {} to revive {}",
                                revive_verb(),
                                crate::nodes::prefs::key_label("interact"),
                                s.remote_name(t)
                            ),
                            None,
                        ),
                        None => (String::new(), None),
                    }
                }
            },
        };
        s.combat.hud.set_status(&text, progress);
    }

    /// Footsteps, jumps, landings, dashes and wall slides of remote players, positional.
    fn combat_remote_audio(&mut self, s: &mut Session, dt: f32) {
        let (fps, frames) = (s.combat.run_fps, s.combat.run_frames);
        let ids: Vec<PlayerId> = s.remotes.keys().copied().collect();
        for id in ids {
            let (anim, feet, facing) = {
                let r = s.remotes[&id].bind();
                let Some(st) = r.last_state() else { continue };
                (st.anim, r.feet(), st.facing)
            };
            let prev = s.combat.remote_anim.insert(id, anim).unwrap_or(anim);
            if prev != anim {
                match anim {
                    AnimState::Jump => {
                        audio::play_at(ev::JUMP, feet);
                        s.combat.fx.bind_mut().dust(feet, Dust::Jump, facing);
                    }
                    AnimState::Dash => {
                        audio::play_at(ev::DASH, feet);
                        s.combat.fx.bind_mut().dust(feet, Dust::Dash, facing);
                    }
                    AnimState::Idle | AnimState::Run
                        if matches!(prev, AnimState::Fall | AnimState::WallSlide) =>
                    {
                        audio::play_at(ev::LAND, feet);
                        s.combat.fx.bind_mut().dust(feet, Dust::Land, facing);
                    }
                    _ => {}
                }
            }
            let steps = s.combat.remote_steps.entry(id).or_default();
            if steps.update(anim == AnimState::Run, dt, fps, frames, &[0, 3]) {
                audio::play_at(ev::FOOTSTEP, feet);
            }
            if anim == AnimState::WallSlide {
                s.combat.remote_sliding.insert(id);
                audio::set_loop(&key_for(id), ev::WALL_SLIDE, Some(feet), false);
            } else if s.combat.remote_sliding.remove(&id) {
                audio::set_loop(&key_for(id), ev::WALL_SLIDE, None, false);
            }
        }
    }

    /// Bleed-out and respawn timers of the local player.
    fn combat_life(&mut self, s: &mut Session, dt: f32) {
        // Killed by something other than enemy contact (self-test, future hazards).
        let externally_dead = {
            let p = s.player.bind();
            !p.alive() && p.hp <= 0
        };
        if externally_dead && s.combat.vitals.is_alive() {
            self.combat_on_lethal(s, false);
        }
        let allies = s.allies_present();
        s.combat.vitals.hold_bleed = s.enc.boss_active;
        let event = s.combat.vitals.tick(dt, allies, &s.combat.tuning.coop);
        match event {
            Some(LifeEvent::Died) => {
                self.kit_on_death(s);
                s.player.bind_mut().downed = false;
                s.send(coop_protocol::ClientMsg::Event(GameEvent::PlayerDied));
                s.toast(if allies {
                    "You bled out"
                } else {
                    "Nobody left to revive you"
                });
                godot_print!("[combat] died (bled out)");
                self.on_player_died(s);
            }
            Some(LifeEvent::Respawned) => {
                s.player.bind_mut().respawn_at_spawn();
                let feet = s.player.bind().feet();
                s.combat.camera.bind_mut().snap(feet);
                s.combat.fx.bind_mut().sparkle(feet);
                audio::play(ev::HEAL);
                s.send(coop_protocol::ClientMsg::Event(GameEvent::PlayerRespawned));
                godot_print!("[game] Respawned");
                godot_print!("[combat] respawned");
            }
            _ => {}
        }
        if !self.opts.stay
            && let Some((zone, at)) = event.and_then(|ev| {
                life_travels(ev, s.zone.progress.checkpoint.as_ref(), &s.zone.zone_id)
            })
        {
            self.start_travel(s, &zone, super::travel::Arrival::Pos(V2::from_arr(at)));
        }
    }

    /// The reviver's side: hold interact next to a downed teammate.
    fn combat_revive(&mut self, s: &mut Session, dt: f32) {
        let candidate = if s.combat.vitals.is_alive() {
            revive_candidate(
                s.player.bind().feet(),
                s.remotes
                    .iter()
                    .filter(|(_, r)| r.bind().is_downed())
                    .map(|(id, r)| (*id, r.bind().feet())),
                s.combat.tuning.coop.revive_radius,
            )
        } else {
            None
        };
        let holding = s.combat.interact_held;
        let rt = s.combat.tuning.coop.revive_time;
        // Relic: revive faster.
        let speed = 1.0 + s.kit.relics.revive_speed_pct.max(0) as f32 / 100.0;
        let Some(update) = s.combat.revive.update(dt * speed, holding, candidate, rt) else {
            return;
        };
        match update {
            ReviveUpdate::Started(target) => {
                s.send(coop_protocol::ClientMsg::Event(GameEvent::Reviving {
                    target,
                    active: true,
                }));
                godot_print!("[combat] reviving #{}", target.0);
            }
            ReviveUpdate::Cancelled(target) => {
                s.send(coop_protocol::ClientMsg::Event(GameEvent::Reviving {
                    target,
                    active: false,
                }));
            }
            ReviveUpdate::Completed(target) => {
                s.quests.push(crate::logic::quests::QuestEvent::Revive);
                s.send(coop_protocol::ClientMsg::Event(GameEvent::Reviving {
                    target,
                    active: false,
                }));
                s.send(coop_protocol::ClientMsg::Event(GameEvent::ReviveRequest {
                    target,
                }));
                godot_print!("[combat] revive request -> #{}", target.0);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Authority-side hit application and network handlers
// ---------------------------------------------------------------------------------------------

impl Game {
    /// Authority-local hit with no attacker swing (debug/self-test kills).
    pub(super) fn damage_enemy(&mut self, s: &mut Session, eid: EntityId, damage: i32, knock: V2) {
        s.combat.hit_seq = s.combat.hit_seq.wrapping_add(1);
        let (me, seq) = (s.me(), s.combat.hit_seq);
        self.apply_hit(s, me, Some(seq), eid, damage, false, knock);
    }

    /// Authority: applies one hit (own or relayed), broadcasts the outcome, grants kill rewards.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_hit(
        &mut self,
        s: &mut Session,
        attacker: PlayerId,
        seq: Option<u32>,
        eid: EntityId,
        damage: i32,
        crit: bool,
        knock: V2,
    ) {
        self.apply_hit_ex(s, attacker, seq, eid, damage, crit, knock, None);
    }

    /// [`Self::apply_hit`] with a status to put on the enemy if the hit lands (not a kill).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_hit_ex(
        &mut self,
        s: &mut Session,
        attacker: PlayerId,
        seq: Option<u32>,
        eid: EntityId,
        damage: i32,
        crit: bool,
        knock: V2,
        status: Option<HitStatus>,
    ) {
        if let Some(seq) = seq {
            let (own, now) = (attacker == s.me(), s.time);
            let c = &mut s.combat;
            let answers = (!own).then_some(&mut c.answers);
            if !c.ledger.admit((attacker, seq), answers, now) {
                return;
            }
        }
        if attacker != s.me() {
            // Someone else hit it too (Kinship assists).
            s.skills.trainer.other_hit(eid.0);
        }
        let (damage, struck) = self.magic_struck(s, eid, damage, status);
        // (Damage over time, without a number, comes from nowhere.)
        let shooter = seq.and_then(|_| {
            self.magic_caster(s, attacker, status)
                .or_else(|| self.shooter_at(s, attacker))
        });
        let Some(e) = s.enemies.get_mut(&eid) else {
            return;
        };
        let (result, damage) = e.bind_mut().take_hit(damage, knock, shooter);
        let events = e.bind_mut().take_events();
        let (hp, max_hp, feet, center, color, xp, kind, kind_no) = {
            let e = e.bind();
            (
                e.hp(),
                e.max_hp(),
                e.feet(),
                e.center(),
                e.body_color(),
                e.xp(),
                e.kind_key(),
                e.kind(),
            )
        };
        let applied = result != HitResult::Ignored;
        let killed = result == HitResult::Killed;
        let kill_no = if killed { s.combat.kills.next(eid) } else { 0 };
        let me = s.me();
        if let Some(seq) = seq {
            s.send(coop_protocol::ClientMsg::Event(GameEvent::HitResolved {
                attacker,
                seq,
                entity: eid,
                applied,
                damage,
                crit,
                knockback: knock.arr(),
                hp,
                max_hp,
                killed,
                kill_no,
            }));
        }
        if !applied {
            return;
        }
        // Hits can trigger boss moments (stagger, next phase).
        self.enc_enemy_events(s, eid, events);
        godot_print!(
            "[combat] hit e={} by=#{}:{} dmg={damage} hp={hp}/{max_hp} auth={}",
            eid.0,
            attacker.0,
            seq.unwrap_or(0),
            s.auth_label()
        );
        if attacker != me {
            self.remote_hit_feedback(s, attacker, eid, damage, crit, knock);
        }
        if struck && matches!(result, HitResult::Damaged | HitResult::Killed) {
            self.magic_strike_out(s, eid, attacker);
        }
        if let Some(st) = status
            && !killed
            && let Some(st) = self.magic_limn(s, eid, st, attacker, result)
        {
            self.kit_apply_enemy_status(s, eid, st, attacker);
        }
        if killed {
            godot_print!(
                "[combat] kill e={} n={kill_no} by=#{} max={max_hp} k={kind} auth={}",
                eid.0,
                attacker.0,
                s.auth_label()
            );
            self.enemy_death_feedback(s, feet, center, color, attacker == me);
            let seed = s.rng.next_u32();
            s.send(coop_protocol::ClientMsg::Event(GameEvent::EntityDied {
                entity: eid,
                pos: feet.arr(),
                xp,
                seed,
                kind: kind_no,
            }));
            self.enc_on_kill(s, eid);
            self.enc_kill_rewards(s, eid, xp, feet);
        }
    }

    /// Where a player stands who wields a ranged weapon or a focus, and which (`None`: any other weapon,
    /// unknown).
    fn shooter_at(
        &self,
        s: &Session,
        id: PlayerId,
    ) -> Option<(V2, crate::logic::stats::WeaponClass)> {
        if id == s.me() {
            let class = self.weapon_class().filter(|c| c.is_far())?;
            return Some((s.player.bind().feet(), class));
        }
        let r = s.remotes.get(&id)?.bind();
        // (By the look in their hand; one they hide shows while it aims.)
        let look = r
            .appearance
            .get(coop_protocol::Slot::Weapon)
            .and_then(|p| crate::logic::cosmetic_catalog::weapon_variant_class(p.id))
            .filter(|c| c.is_far());
        let class = look.or_else(|| {
            let aim = r.last_state().map_or(0, |st| st.aim);
            (aim != 0).then(|| crate::logic::ranged::pose_class(aim))
        })?;
        Some((r.feet(), class))
    }

    fn enemy_death_feedback(
        &mut self,
        s: &mut Session,
        feet: V2,
        center: V2,
        color: Color,
        mine: bool,
    ) {
        audio::play_at(ev::ENEMY_DIED, feet);
        s.combat.fx.bind_mut().death_burst(center, color);
        let sh = &s.combat.tuning.shake;
        let t = if mine {
            sh.kill
        } else {
            sh.kill * sh.remote_scale
        };
        s.combat.camera.bind_mut().add_trauma(t);
        if mine {
            let k = s.combat.tuning.hitstop.kill;
            s.combat.player_stop.add(k);
        }
    }

    /// Cosmetic feedback for someone else's hit on an enemy (sparks, number, sound, freeze).
    fn remote_hit_feedback(
        &mut self,
        s: &mut Session,
        attacker: PlayerId,
        eid: EntityId,
        damage: i32,
        crit: bool,
        knock: V2,
    ) {
        let hs = s.combat.tuning.hitstop.clone();
        let stop = if crit { hs.crit } else { hs.hit };
        let Some(e) = s.enemies.get_mut(&eid) else {
            return;
        };
        let center = {
            let mut e = e.bind_mut();
            e.flash();
            e.freeze(stop);
            e.center()
        };
        if let Some(r) = s.remotes.get_mut(&attacker) {
            r.bind_mut().freeze(stop);
        }
        audio::play_at(ev::HIT, center);
        let fb = s.combat.tuning.feedback.clone();
        let mut fx = s.combat.fx.bind_mut();
        fx.hit_spark(center, knock, crit);
        fx.damage_number(
            center - V2::new(0.0, 10.0),
            damage,
            crit,
            false,
            fb.damage_number_life,
            fb.damage_number_rise,
        );
    }

    /// Test hook `--wait-for-party=N`: fewer than N players share our zone. The clocks of
    /// `--hold-hits-after`, `--zone-hop-after` and `--pull-levers-after` stand still until then.
    pub(super) fn party_missing(&self, s: &Session) -> bool {
        self.opts
            .wait_for_party
            .is_some_and(|n| s.remotes.len() + 1 < n)
    }

    /// Test hook `--hold-hits-after=T`: the authority sits on other players' hits (never
    /// resolving them) from T, and leaves the world 0.6 s after the first.
    fn combat_holding_hits(&mut self, s: &mut Session, from: PlayerId, seq: u32) -> bool {
        let Some(t) = self.opts.hold_hits_after else {
            return false;
        };
        if !s.is_authority() || s.time < t {
            return false;
        }
        godot_print!("[combat] test hook: holding hit #{}:{seq}", from.0);
        HELD_HITS.with(|h| h.set(h.get() + 1));
        HELD_FIRST.with(|h| {
            if h.get() < 0.0 {
                h.set(s.time);
            }
        });
        true
    }

    /// Test hook: leave the world soon after the first held hit (well inside the ledger's
    /// time-to-live, as when an authority quits or crashes between a hit and its ack).
    pub(super) fn combat_hold_hits_tick(&mut self, s: &mut Session, dt: f32) {
        let first = HELD_FIRST.with(std::cell::Cell::get);
        if first < 0.0
            && self.party_missing(s)
            && let Some(t) = &mut self.opts.hold_hits_after
        {
            *t += dt;
        }
        if let Some(t) = self.opts.hold_hits_after
            && ((first >= 0.0 && s.time >= first + 0.6) || s.time >= t + 30.0)
            && s.net.is_some()
        {
            godot_print!("[combat] test hook: leaving with held hits");
            self.opts.hold_hits_after = None;
            self.rpg.quit_requested = true;
        }
    }

    /// We just became the authority (migration or lost connection): replay un-acked hits.
    pub(super) fn combat_on_authority(&mut self, s: &mut Session) {
        let replay = s.combat.ledger.take_for_replay();
        godot_print!(
            "[combat] took over authority: replaying {} pending hit(s); scaled for {}",
            replay.len(),
            s.combat.scale_players
        );
        // What we continue from (the smoke stages compare it with the old authority's view).
        let mut dead: Vec<u32> = s
            .enemies
            .iter()
            .filter(|(_, e)| !e.bind().alive())
            .map(|(id, _)| id.0)
            .collect();
        dead.sort_unstable();
        let dead: Vec<String> = dead.iter().map(u32::to_string).collect();
        godot_print!("[combat] took over: dead=[{}]", dead.join(","));
        for h in replay {
            let alive = s.enemies.get(&h.entity).is_some_and(|e| e.bind().alive());
            // One line per replayed hit (the smoke stage checks each in-flight hit is
            // processed exactly once: applied, or ignored because its enemy is down).
            godot_print!(
                "[combat] replay #{}:{} e={} enemy_alive={alive}",
                h.attacker.0,
                h.seq,
                h.entity.0
            );
            self.apply_hit_ex(
                s,
                h.attacker,
                Some(h.seq),
                h.entity,
                h.damage,
                h.crit,
                V2::from_arr(h.knockback),
                h.status,
            );
        }
    }

    /// We changed zone: hits, kill numbers, scaling and revive state belonged to the old one.
    pub(super) fn combat_zone_reset(&mut self, s: &mut Session) {
        s.combat.ledger = HitLedger::default();
        s.combat.kills = KillBook::default();
        s.combat.scale_players = 1;
        self.enc_zone_reset(s);
        self.kit_zone_reset(s);
        self.ranged_zone_reset(s);
        self.magic_zone_reset(s);
        if let Some(t) = s.combat.revive.target.take() {
            s.send(coop_protocol::ClientMsg::Event(GameEvent::Reviving {
                target: t,
                active: false,
            }));
        }
        s.combat.revive = ReviveChannel::default();
        s.combat.reviving_me.clear();
        s.combat.remote_steps.clear();
        s.combat.remote_anim.clear();
        for id in std::mem::take(&mut s.combat.remote_sliding) {
            audio::set_loop(&key_for(id), ev::WALL_SLIDE, None, false);
        }
    }

    /// A player left: drop their audio/revive bookkeeping.
    /// `left_world`: false when they only walked into another zone.
    pub(super) fn combat_on_player_left(
        &mut self,
        s: &mut Session,
        id: PlayerId,
        left_world: bool,
    ) {
        s.combat.remote_steps.remove(&id);
        s.combat.remote_anim.remove(&id);
        if s.combat.remote_sliding.remove(&id) {
            audio::set_loop(&key_for(id), ev::WALL_SLIDE, None, false);
        }
        s.combat.reviving_me.remove(&id);
        if left_world {
            audio::play(ev::LEFT);
        }
    }

    /// A foe came back to life (`None`: another zone, whose foes have the same numbers): who hit it
    /// before, and how, has no part in its next death. All that is kept of our hits goes here.
    pub(super) fn forget_hits(&mut self, s: &mut Session, eid: Option<EntityId>) {
        match eid {
            Some(e) => s.skills.trainer.foe_returned(e.0),
            None => s.skills.trainer.zone_changed(),
        }
        self.challenges_unmark(eid);
    }

    pub(super) fn combat_on_player_joined(&mut self, s: &mut Session) {
        audio::play(ev::JOINED);
        // Said on a change of the number too, but one may leave and another come between two
        // ticks (somebody who reconnects): the number stays, and who came doesn't know it.
        if s.is_authority() {
            s.send(coop_protocol::ClientMsg::Event(GameEvent::EnemyScale {
                players: s.player_count().min(255) as u8,
            }));
        }
    }

    pub(super) fn combat_end(&mut self, s: &mut Session) {
        godot_print!("[audio] {}", audio::stats_line());
        godot_print!("[fx] {}", s.combat.fx.bind().spawned_summary());
        audio::stop_loops();
        s.combat.hud.free();
        s.enc.free();
    }

    /// New combat events from other players.
    pub(super) fn handle_combat_event(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        event: GameEvent,
    ) {
        let fb = s.combat.tuning.feedback.clone();
        match event {
            GameEvent::AttackStarted { dir, weapon } => {
                if let Some(r) = s.remotes.get(&from) {
                    let feet = r.bind().feet();
                    audio::play_at(ev::SWING, feet);
                    let tint = if weapon & 0x80 != 0 {
                        Color::from_rgba8(255, 215, 130, 230)
                    } else {
                        Color::from_rgba8(190, 225, 255, 200)
                    };
                    s.combat.fx.bind_mut().slash(feet, dir, weapon, tint);
                }
            }
            GameEvent::EntityHit {
                seq,
                entity,
                damage,
                crit,
                knockback,
            } => {
                if self.combat_holding_hits(s, from, seq) {
                    return;
                }
                if s.is_authority() {
                    self.apply_hit(
                        s,
                        from,
                        Some(seq),
                        entity,
                        damage,
                        crit,
                        V2::from_arr(knockback),
                    );
                } else {
                    s.combat.ledger.record(PendingHit {
                        attacker: from,
                        seq,
                        entity,
                        damage,
                        crit,
                        knockback,
                        status: None,
                        t: super::now_secs(),
                    });
                }
            }
            GameEvent::EntityHitStatus {
                seq,
                entity,
                damage,
                crit,
                knockback,
                status,
                secs,
                power,
                stacks,
            } => {
                let st = HitStatus {
                    status,
                    secs,
                    power,
                    stacks,
                };
                if self.combat_holding_hits(s, from, seq) {
                    return;
                }
                if s.is_authority() {
                    self.apply_hit_ex(
                        s,
                        from,
                        Some(seq),
                        entity,
                        damage,
                        crit,
                        V2::from_arr(knockback),
                        Some(st),
                    );
                } else {
                    s.combat.ledger.record(PendingHit {
                        attacker: from,
                        seq,
                        entity,
                        damage,
                        crit,
                        knockback,
                        status: Some(st),
                        t: super::now_secs(),
                    });
                }
            }
            GameEvent::AbilityCast { .. }
            | GameEvent::AbilityCancelled { .. }
            | GameEvent::SupportPulse { .. }
            | GameEvent::PlayerHealed { .. } => self.kit_handle_event(s, from, event),
            GameEvent::HitResolved {
                attacker,
                seq,
                entity,
                applied,
                damage,
                crit,
                knockback,
                hp,
                max_hp,
                killed,
                kill_no,
            } => {
                s.combat.ledger.ack((attacker, seq));
                if !applied || s.is_authority() {
                    return;
                }
                let me = s.me();
                if attacker != me {
                    s.skills.trainer.other_hit(entity.0);
                }
                godot_print!(
                    "[combat] hit e={} by=#{}:{seq} dmg={damage} hp={hp}/{max_hp} auth=#{}",
                    entity.0,
                    attacker.0,
                    from.0
                );
                let now = super::now_secs();
                let Some(e) = s.enemies.get_mut(&entity) else {
                    return;
                };
                e.bind_mut().apply_resolved(now, hp, max_hp, killed);
                let (feet, center, color) = {
                    let e = e.bind();
                    (e.feet(), e.center(), e.body_color())
                };
                if attacker != me {
                    self.remote_hit_feedback(
                        s,
                        attacker,
                        entity,
                        damage,
                        crit,
                        V2::from_arr(knockback),
                    );
                } else {
                    s.combat.last_fight_t = s.time;
                }
                if killed && s.combat.kills.observe(entity, kill_no) {
                    let kind = s.enemies.get(&entity).map_or("?", |e| e.bind().kind_key());
                    godot_print!(
                        "[combat] kill e={} n={kill_no} by=#{} max={max_hp} k={kind} auth=#{}",
                        entity.0,
                        attacker.0,
                        from.0
                    );
                    self.enemy_death_feedback(s, feet, center, color, attacker == me);
                }
            }
            GameEvent::EnemyScale { players } => {
                if s.is_authority() {
                    return;
                }
                s.combat.scale_players = u32::from(players).max(1);
                let n = s.combat.scale_players;
                for e in s.enemies.values_mut() {
                    let base = e.bind().base_max_hp();
                    let max = scaled_max_hp(base, n, &s.combat.tuning.coop);
                    e.bind_mut().set_display_max(max);
                }
                godot_print!("[combat] authority scaled enemies for {n} players");
            }
            GameEvent::EnemyAttack { entity, .. } => {
                // Pre-v4 telegraph (kept for completeness): a short generic warning.
                if let Some(e) = s.enemies.get_mut(&entity) {
                    e.bind_mut().telegraph(0.38);
                }
            }
            GameEvent::ProjectileGone { by, seq, struck } => {
                Self::minis_shot_gone(s, from, &(by, seq), struck);
                self.enc_handle_event(s, from, event);
            }
            GameEvent::EnemyTelegraph { .. }
            | GameEvent::ProjectileFired { .. }
            | GameEvent::EnemyCue { .. } => self.enc_handle_event(s, from, event),
            GameEvent::PlayerHurt { amount, source, .. } => {
                if source.is_some() {
                    self.named_shares(s, from, amount);
                }
                if let Some(r) = s.remotes.get_mut(&from) {
                    r.bind_mut().flash(fb.flash_time);
                    let feet = r.bind().feet();
                    audio::play_at(ev::HURT, feet);
                    s.combat.fx.bind_mut().damage_number(
                        feet - V2::new(0.0, 34.0),
                        amount,
                        false,
                        true,
                        fb.damage_number_life,
                        fb.damage_number_rise,
                    );
                }
            }
            GameEvent::PlayerDowned { .. } => {
                let name = s.remote_name(from);
                if let Some(r) = s.remotes.get(&from) {
                    audio::play_at(ev::DIED, r.bind().feet());
                }
                s.toast(format!(
                    "{name} is down! {} {} next to them to revive",
                    revive_verb(),
                    crate::nodes::prefs::key_label("interact")
                ));
                let at = s.remotes.get(&from).map(|r| r.bind().feet());
                crate::nodes::captions::ally_down_at(&name, at);
            }
            GameEvent::PlayerDied => {
                let name = s.remote_name(from);
                if let Some(r) = s.remotes.get_mut(&from) {
                    r.bind_mut().being_revived = false;
                }
                s.toast(format!("{name} fell"));
            }
            GameEvent::PlayerRespawned => {
                let name = s.remote_name(from);
                s.toast(format!("{name} is back"));
            }
            GameEvent::Reviving { target, active } => {
                if Some(target) == s.my_id {
                    if active {
                        s.combat.reviving_me.insert(from);
                    } else {
                        s.combat.reviving_me.remove(&from);
                    }
                } else if let Some(r) = s.remotes.get_mut(&target) {
                    r.bind_mut().being_revived = active;
                }
            }
            GameEvent::ReviveRequest { target } => {
                if Some(target) != s.my_id {
                    return;
                }
                if s.combat.vitals.revive().is_some() {
                    let max = s.player.bind().max_hp;
                    // Relic: get up stronger.
                    let hp = revive_hp(max, &s.combat.tuning.coop)
                        + max * s.kit.relics.revive_hp_pct.max(0) / 100
                        + Self::named_got_up(s, from, max);
                    let hp = hp.min(max);
                    s.player.bind_mut().revive_in_place(hp);
                    s.combat.reviving_me.clear();
                    let feet = s.player.bind().feet();
                    s.combat.fx.bind_mut().revive(feet);
                    audio::play(ev::HEAL);
                    s.send(coop_protocol::ClientMsg::Event(GameEvent::PlayerRevived {
                        by: from,
                        hp,
                    }));
                    let name = s.remote_name(from);
                    s.toast(format!("Revived by {name}"));
                    notes::add("you_got_me", 1);
                    godot_print!("[combat] revived by #{} hp={hp}", from.0);
                }
            }
            GameEvent::PlayerRevived { by, .. } => {
                let (who, by_name) = (
                    s.remote_name(from),
                    if Some(by) == s.my_id {
                        "you".to_owned()
                    } else {
                        s.remote_name(by)
                    },
                );
                if let Some(r) = s.remotes.get_mut(&from) {
                    r.bind_mut().being_revived = false;
                    let feet = r.bind().feet();
                    audio::play_at(ev::HEAL, feet);
                    s.combat.fx.bind_mut().revive(feet);
                }
                s.toast(format!("{by_name} revived {who}"));
                godot_print!("[combat] #{} revived by #{}", from.0, by.0);
                if Some(by) == s.my_id && s.coop.credits.revived.take(s.time) {
                    // Tending + Kinship: we got an ally back up.
                    let base = crate::logic::skills::skills().xp.revive;
                    self.skills_flat(s, crate::logic::skills::xp::ids::TENDING, base);
                    self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, base);
                    self.wev_on_revive(s);
                    notes::add("got_you", 1);
                }
            }
            GameEvent::PropChanged { id, state } => {
                self.apply_shared_prop(s, &id, state);
            }
            GameEvent::HazardTriggered { id } => self.zone_remote_hazard(s, &id),
            GameEvent::WorldRested => {
                self.rest_of_other(s, from);
            }
            // Pre-existing variants are handled by `Game::handle_event`.
            _ => {}
        }
    }

    /// What the floor under `feet` sounds like: town paving in the start zone, planks /
    /// grating on one-way platforms, else the biome's ground (moss, crystal, iron).
    fn footstep_event(s: &Session, feet: V2) -> &'static str {
        use crate::logic::zone::Surface;
        let zone = s.zone.zone();
        let probe = crate::logic::math::Rect::new(feet.x - 1.0, feet.y + 1.0, 2.0, 2.0);
        let on_platform = s.level.platforms.iter().any(|r| r.intersects(&probe));
        let surface = if zone.start {
            Surface::Stone
        } else if on_platform {
            match zone.biome {
                crate::logic::zone::Biome::Foundry => Surface::Metal,
                _ => Surface::Stone,
            }
        } else {
            zone.biome.surface()
        };
        crate::logic::audio::footstep_event(surface)
    }

    /// `--down-after`: on a floor with an ally on the same one, a few steps away.
    fn ally_beside(&self, s: &Session) -> bool {
        let p = s.player.bind();
        let me = p.feet();
        p.on_floor()
            && s.remotes.values().any(|r| {
                let d = r.bind().feet() - me;
                d.x.abs() < 120.0 && d.y.abs() < 8.0
            })
    }

    /// The boss arena while its gate is sealed (`None` when there is none or it is open).
    pub(super) fn sealed_arena(s: &Session) -> Option<crate::logic::coop::Arena> {
        let props = s.zone.props.as_ref()?;
        let (_, gate) = props.sealed_boss_gate()?;
        let home = s
            .enemies
            .values()
            .find(|e| e.bind().is_boss())
            .map(|e| e.bind().brain().home)?;
        Some(crate::logic::coop::Arena::new(gate.x, home.x))
    }

    /// `--mini` put a mini-boss there for the bot, and it stands: it first, and nobody else.
    pub(super) fn bot_after_mini(&self, s: &Session) -> bool {
        let up = |e: &Gd<EnemyNode>| e.bind().alive() && e.bind().brain().def.is_mini();
        self.opts.mini.is_some() && s.enemies.values().any(up)
    }

    /// Scripted fighter for headless tests: seek the nearest enemy, slash it, revive allies.
    fn fight_bot(&mut self, s: &mut Session, dt: f32) -> (MoveInput, bool) {
        let me = s.player.bind().feet();
        let on_floor = s.player.bind().on_floor();
        s.combat.bot_attack_t -= dt;
        s.combat.bot_jump_t -= dt;
        let mut input = MoveInput::default();

        // Revive a downed teammate first.
        let downed = s
            .remotes
            .values()
            .filter(|r| r.bind().is_downed())
            .map(|r| r.bind().feet())
            .min_by(|a, b| (*a - me).length().total_cmp(&(*b - me).length()));
        // ...unless an enemy is right on top of us: clear it first (getting hit knocks the
        // reviver out of range and resets the channel).
        let threatened = s.enemies.values().any(|e| {
            let e = e.bind();
            e.alive() && (e.feet() - me).length() < 56.0
        });
        if let Some(d) = downed
            && (d - me).length() < 400.0
            && !threatened
        {
            let dx = d.x - me.x;
            let reach = s.combat.tuning.coop.revive_radius * 0.6;
            let near = s.combat.tuning.coop.revive_radius * 0.8;
            // On a ledge right over them (nothing drops through one): walk off its nearer end,
            // and on in the air until it is overhead. (Standing there in reach by x alone, the
            // bot watched its ally bleed out 48 px below.)
            if d.y - me.y <= near {
                s.combat.bot_step_off = None;
            } else if on_floor && (dx.abs() <= reach || s.combat.bot_step_off.is_some()) {
                s.combat.bot_step_off = s.level.step_off(me);
            }
            if let Some(dir) = s.combat.bot_step_off {
                input.x = dir;
                return (input, false);
            }
            // In reach only once it stands on their floor: stopping in the air beside a pit
            // drops it back in (an ally down on the lip: the channel began again with every
            // jump and never finished).
            let level = on_floor && (d.y - me.y).abs() <= 8.0;
            if dx.abs() > if level { reach } else { 2.0 } {
                input.x = dx.signum();
            }
            if d.y < me.y - 24.0 && on_floor && s.combat.bot_jump_t <= 0.0 {
                s.combat.bot_jump_t = 0.6;
                input.jump_pressed = true;
            }
            // Held until well over their floor (let go below it, the hop was cut short under
            // the ledge they lay on: up and back into the pit, over and over).
            input.jump_held = input.jump_pressed || (!on_floor && d.y < me.y + 16.0);
            let close = (d - me).length() < near;
            return (input, close);
        }
        let was_off = s.combat.bot_step_off.take();

        // `--walk-to=SECS:X`: stop fighting and walk over there (network tests).
        if let Some((after, x)) = self.opts.walk_to
            && s.time >= after
        {
            let dx = x - me.x;
            if dx.abs() > 8.0 {
                input.x = dx.signum();
                // Pressed against a wall above the way out: step back now and then, and sink
                // through updrafts instead of riding them up there again.
                if (s.time - after) % 10.0 > 8.8 {
                    input.x = -input.x;
                }
                input.down = !on_floor;
            }
            if dx.abs() > 8.0 && on_floor && s.combat.bot_jump_t <= -1.0 {
                s.combat.bot_jump_t = 0.8;
                input.jump_pressed = true;
            }
            input.jump_held = s.combat.bot_jump_t > 0.4;
            return (input, false);
        }
        // During a world event here, the event's creatures come first (players go where the
        // event is), and with none awake the bot heads for the objective.
        let objective = self.wev_objective(s);
        let pool = |id: &coop_protocol::EntityId| super::coop_event::is_pool_id(*id);
        let mini = self.bot_after_mini(s);
        let event_foes =
            objective.is_some() && s.enemies.iter().any(|(id, e)| pool(id) && e.bind().alive());
        let target = s
            .enemies
            .iter()
            .filter(|(id, _)| !event_foes || pool(id))
            // (It lets sleeping mini-bosses lie, unless `--mini` put one there for it: then that one
            // first.)
            .filter(|(_, e)| {
                let e = e.bind();
                bot_fights(&e, mini) && (!mini || e.brain().def.is_mini())
            })
            .map(|(_, e)| {
                let e = e.bind();
                let f = e.feet();
                // A shield-bearer facing us: our side slash would push it away from us.
                let push = V2::new((f.x - me.x).signum() * 100.0, 0.0);
                (f, e.brain().blocks(push), e.is_boss())
            })
            .min_by(|(a, ..), (b, ..)| {
                let da = (a.x - me.x).abs() + (a.y - me.y).abs() * 2.0;
                let db = (b.x - me.x).abs() + (b.y - me.y).abs() * 2.0;
                da.total_cmp(&db)
            })
            .or(objective.map(|(p, _)| (p, false, false)));
        // `--down-after` is due: over to the ally who is to revive us.
        let due = self.opts.down_after.is_some_and(|at| s.time >= at) && !s.combat.forced_down;
        let ally = due
            .then(|| {
                let feet = s.remotes.values().map(|r| r.bind().feet());
                feet.min_by(|a, b| (*a - me).length().total_cmp(&(*b - me).length()))
            })
            .flatten();
        let target = ally.map(|p| (p, false, false)).or(target);
        // A bow, an arbalest, a sling: from a distance (`game/ranged.rs`).
        if ally.is_none()
            && let Some(input) = self.ranged_bot(s, dt).or_else(|| self.magic_bot(s, dt))
        {
            return (input, false);
        }
        let Some((t, shielded, boss)) = target else {
            return (super::bot_input(s.time, s.time - dt), false);
        };
        let dx = t.x - me.x;
        let dy = t.y - me.y;
        // On a scaffold right over it: off the nearer end. (It stood there for good, as near as it could
        // get by x alone, where nothing awake came to it: a bloomspitter rooted under Mossgate Walk's.)
        // Not for bosses: they come by themselves, and always dropping on their heads beats them
        // before they have shown every attack.
        s.combat.bot_step_off = (!boss)
            .then(|| s.level.down_to(me, on_floor, t, was_off))
            .flatten();
        if let Some(dir) = s.combat.bot_step_off {
            input.x = dir;
            return (input, false);
        }
        // Shielded from this side: hop over it and pogo off its back.
        if shielded && dx.abs() < 44.0 && on_floor && s.combat.bot_jump_t <= 0.0 {
            s.combat.bot_jump_t = 0.9;
            input.jump_pressed = true;
        }
        if dx.abs() > 14.0 {
            input.x = dx.signum();
        } else if dx.abs() > 2.0 {
            // Face it without walking into it.
            input.x = dx.signum() * 0.3;
        }
        if dy < -20.0 && on_floor && s.combat.bot_jump_t <= 0.0 {
            s.combat.bot_jump_t = 0.8;
            input.jump_pressed = true;
        }
        // Unstick: hop now and then while chasing.
        if dx.abs() > 40.0 && on_floor && s.combat.bot_jump_t <= -1.5 {
            s.combat.bot_jump_t = 0.8;
            input.jump_pressed = true;
        }
        input.jump_held = s.combat.bot_jump_t > 0.4;
        // (Flyers hover above head height: jump and slash up at them.)
        if dx.abs() < 36.0 && dy > -70.0 && dy < 40.0 && s.combat.bot_attack_t <= 0.0 {
            s.combat.bot_attack_t = 0.36;
            input.attack_pressed = true;
            input.up = dy < -22.0;
            input.down = dy > 12.0 && !on_floor;
        }
        (input, false)
    }
}

/// Whether a test player has `e` among its foes: alive, and (unless it is after a mini-boss,
/// `sleepers`) no mini-boss asleep. One lets those lie, as most players do.
pub(super) fn bot_fights(e: &EnemyNode, sleepers: bool) -> bool {
    e.alive() && (sleepers || !crate::logic::enemy_ai::champion::asleep(e.brain()))
}

/// Where a swing hitbox first touches solid level geometry (if it does), for the clank.
fn solid_contact(solids: &[Rect], hitbox: Rect, feet: V2) -> Option<V2> {
    // Ignore the floor under the player's own feet (down-slashes onto the ground are fine).
    let probe = Rect::new(
        hitbox.pos.x,
        hitbox.pos.y,
        hitbox.size.x,
        (feet.y - 1.0 - hitbox.pos.y).max(0.0),
    );
    if probe.size.y <= 0.0 {
        return None;
    }
    let hit = solids.iter().find(|r| r.intersects(&probe));
    hit.map(|r| r.nearest(hitbox.center()))
}

/// "Hold" or "Tap" for revive prompts (Settings -> Access -> Revive).
fn revive_verb() -> &'static str {
    if crate::nodes::prefs::revive_toggle() {
        "Tap"
    } else {
        "Hold"
    }
}
