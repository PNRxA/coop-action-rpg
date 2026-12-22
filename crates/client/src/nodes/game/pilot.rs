//! `--pilot`: the human-like player bot (`logic/pilot`) in the game. Every frame it reads what
//! a player could see (its character, foes, friends, the trial's tracker, the menu on screen),
//! asks the pilot for the keys to hold, and presses / releases them as input events through the
//! input map (`MonkeyInput::send`), so the game reads them exactly like a keyboard's. Normal
//! damage, normal vulnerability, no teleports. A test tool: nothing here runs without `--pilot`.
//!
//! Flags: `--pilot[=competent|good|novice]`, `--pilot-seed=N`, `--pilot-level=N` (play the
//! typical character of Combat level N), `--pilot-solo-minded` (no teamwork: see
//! `logic/pilot/trial.rs`), `--pilot-wait=N` (ring a trial's bell once N players are in),
//! `--pilot-limit=SECS` (give up a trial after this long running), `--pilot-quit` (save and
//! quit once the trial is over). Logs `[pilot] ...`.

use godot::classes::Os;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::{Archetype, AttackId, EnemyBrain, Mode, beacon, roller};
use crate::logic::math::V2;
use crate::logic::pilot::nav::Nav;
use crate::logic::pilot::trial::{self, TrialView};
use crate::logic::pilot::{AROUND, Ally, Fight, Foe, Keys, Order, Pilot, Skill, Threat, View};
use crate::logic::trials::{self as tr, Phase, TrialKind};
use crate::nodes::monkey::MonkeyInput;

/// What a player reads in a foe's pose.
fn threat(b: &EnemyBrain, feet: V2) -> Threat {
    match b.n {
        AttackId::Beam if b.attacking() => Threat::Beam(beacon::lamp(b, feet).x),
        AttackId::Sweep | AttackId::Snap if b.winding_up() => Threat::Low,
        AttackId::Overhead | AttackId::Pincer if b.winding_up() => Threat::High,
        AttackId::Roll if roller::rolling(b) || b.mode == Mode::Windup => {
            Threat::Roll(f32::from(b.facing) * b.def.ai.charge_speed)
        }
        AttackId::Scuttle if b.attacking() => {
            Threat::Roll(f32::from(b.facing) * b.def.ai.boss.scuttle_speed)
        }
        _ => Threat::Strike,
    }
}

fn args() -> Vec<String> {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .map(|a| a.to_string())
        .collect()
}

fn has_flag(f: &str) -> bool {
    args().iter().any(|a| a == f)
}

fn arg(prefix: &str) -> Option<String> {
    args()
        .into_iter()
        .find_map(|a| a.strip_prefix(prefix).map(str::to_owned))
}

/// The pilot's launch options.
#[derive(Debug, Clone)]
pub(super) struct PilotOpts {
    pub skill: Skill,
    pub skill_name: String,
    pub seed: u64,
    pub level: Option<u16>,
    pub coordinated: bool,
    pub wait: usize,
    pub limit: Option<f32>,
    pub quit: bool,
    /// `--pilot-sweep=SECS`: outside the trials, hunt every foe of the zone for this long
    /// (or until a boss falls), then report and quit.
    pub sweep: Option<f32>,
    pub reversed: bool,
}

impl PilotOpts {
    pub fn from_args() -> Option<Self> {
        let a = args();
        let on = a
            .iter()
            .find(|x| *x == "--pilot" || x.starts_with("--pilot="))?;
        let name = on
            .strip_prefix("--pilot=")
            .unwrap_or("competent")
            .to_owned();
        let skill = Skill::named(&name).unwrap_or(Skill::COMPETENT);
        Some(Self {
            skill,
            skill_name: name,
            seed: arg("--pilot-seed=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            level: arg("--pilot-level=").and_then(|v| v.parse().ok()),
            coordinated: !a.iter().any(|x| x == "--pilot-solo-minded"),
            wait: arg("--pilot-wait=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            limit: arg("--pilot-limit=").and_then(|v| v.parse().ok()),
            quit: a.iter().any(|x| x == "--pilot-quit"),
            sweep: arg("--pilot-sweep=").and_then(|v| v.parse().ok()),
            reversed: a.iter().any(|x| x == "--pilot-roles-reversed"),
        })
    }
}

/// A planner for a zone with its closed gates: (zone id, closed gate cells, planner).
type ZoneNav = (String, Vec<(i32, i32)>, Nav);

/// The pilot in play.
pub(super) struct PilotRun {
    pub opts: PilotOpts,
    pilot: Pilot,
    /// The planner for (zone, closed gates).
    nav: Option<ZoneNav>,
    held: Keys,
    mem: trial::Memory,
    menu_t: f32,
    done_t: f32,
    reported: bool,
    deaths: u32,
    was_alive: bool,
    log_t: f32,
    hits_taken: u32,
    last_hp: i32,
    sweep_t: f32,
}

impl PilotRun {
    pub fn new(opts: PilotOpts) -> Self {
        let mut pilot = Pilot::new(opts.skill, opts.seed, Default::default());
        pilot.debug = has_flag("--pilot-debug");
        Self {
            opts,
            pilot,
            nav: None,
            held: Keys::default(),
            mem: trial::Memory::default(),
            menu_t: 0.0,
            done_t: 0.0,
            reported: false,
            deaths: 0,
            was_alive: true,
            log_t: 0.0,
            hits_taken: 0,
            last_hp: 0,
            sweep_t: 0.0,
        }
    }

    /// Press / release what changed.
    fn apply(&mut self, k: Keys) {
        let pairs = [
            (self.held.left, k.left, "move_left"),
            (self.held.right, k.right, "move_right"),
            (self.held.up, k.up, "move_up"),
            (self.held.down, k.down, "move_down"),
            (self.held.jump, k.jump, "jump"),
            (self.held.attack, k.attack, "attack"),
            (self.held.dash, k.dash, "dash"),
            (self.held.interact, k.interact, "interact"),
            (self.held.potion, k.potion, "use_potion"),
            (self.held.ability[0], k.ability[0], "ability_1"),
            (self.held.ability[1], k.ability[1], "ability_2"),
            (self.held.ability[2], k.ability[2], "ability_3"),
        ];
        for (was, now, action) in pairs {
            if was != now {
                MonkeyInput::send(action, now);
            }
        }
        self.held = k;
    }
}

impl Game {
    /// `--pilot-level`: the session's character becomes the typical one of that level (a test
    /// set-up; the save is not written over by it unless the run saves).
    pub(super) fn pilot_preset(&mut self) {
        let Some(l) = self.pilot.as_ref().and_then(|p| p.opts.level) else {
            return;
        };
        crate::logic::pilot::preset::typical(&mut self.character, l);
        godot_print!(
            "[pilot] typical character of level {l}: combat {} potions {} bar {:?}",
            self.character.combat_level(),
            self.character.healing_potions(),
            self.character.kit.bar
        );
    }

    pub(super) fn pilot_install(&mut self) {
        if let Some(o) = PilotOpts::from_args() {
            godot_print!(
                "[pilot] on: skill {} seed {} level {:?} coordinated {} wait {}",
                o.skill_name,
                o.seed,
                o.level,
                o.coordinated,
                o.wait
            );
            self.pilot = Some(PilotRun::new(o));
        }
    }

    pub(super) fn pilot_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut run) = self.pilot.take() else {
            return;
        };
        self.pilot_step(s, &mut run, dt);
        self.pilot = Some(run);
    }

    fn pilot_step(&mut self, s: &mut Session, run: &mut PilotRun, dt: f32) {
        if s.zone.fade_active() || s.zone.awaiting_welcome {
            run.apply(Keys::default());
            run.pilot.reset_route();
            return;
        }
        let zone_id = s.zone.zone_id.clone();
        // Deaths and hits (for the report).
        let (alive, hp) = {
            let p = s.player.bind();
            (p.alive() && !p.downed && s.combat.vitals.is_alive(), p.hp)
        };
        if run.was_alive && !alive {
            run.deaths += 1;
            godot_print!("[pilot] down ({} so far) in {zone_id}", run.deaths);
        }
        if alive && hp < run.last_hp {
            run.hits_taken += 1;
        }
        run.was_alive = alive;
        run.last_hp = hp;
        // The planner for this zone and its closed gates.
        let closed = s
            .zone
            .props
            .as_ref()
            .map(|p| p.closed_gate_cells())
            .unwrap_or_default();
        let rebuild = run
            .nav
            .as_ref()
            .is_none_or(|(z, c, _)| *z != zone_id || *c != closed);
        if rebuild {
            let mut params = s.player.bind().controller().params;
            // Plans without double / wall jumps: executed by key events they slipped far more
            // often than single jumps (an open pilot limitation, docs/TRIALS.md); every trial
            // room and story zone is reachable without them (`reach` tests).
            params.air_jumps = 0;
            params.wall_jump = false;
            run.pilot.params = params;
            let nav = Nav::new(s.zone.zone(), params, &closed);
            run.nav = Some((zone_id.clone(), closed, nav));
            run.pilot.reset_route();
        }
        let view = self.pilot_view(s, dt, alive);
        let order = self.pilot_order(s, run, &view, dt);
        // A list menu on screen: choose like a player (Up / Down, then confirm).
        if let Some((opts, sel)) = Self::list_menu_state(s) {
            run.menu_t -= dt;
            let mut k = Keys::default();
            if run.menu_t <= 0.0
                && !run.held.up
                && !run.held.down
                && !run.held.jump
                && !run.held.dash
            {
                run.menu_t = 0.18;
                let want = order
                    .menu
                    .and_then(|m| opts.iter().position(|o| o.starts_with(m)));
                match want {
                    Some(i) if i == sel => {
                        godot_print!("[pilot] menu: {}", opts[i]);
                        k.jump = true;
                    }
                    Some(i) if i > sel => k.down = true,
                    Some(_) => k.up = true,
                    // Nothing wanted here: close it.
                    None => k.dash = true,
                }
            }
            run.apply(k);
            return;
        }
        let Some((_, _, nav)) = run.nav.as_mut() else {
            return;
        };
        let keys = run.pilot.tick(&view, nav, &order);
        for n in std::mem::take(&mut run.pilot.notes) {
            godot_print!("[pilot] {n}");
        }
        run.apply(keys);
        self.pilot_report(s, run, dt);
    }

    fn pilot_view(&self, s: &Session, dt: f32, alive: bool) -> View {
        let p = s.player.bind();
        let me = p.feet();
        let foes = s
            .enemies
            .iter()
            .filter(|(_, e)| e.bind().alive())
            .map(|(id, e)| {
                let e = e.bind();
                let b = e.brain();
                let push = V2::new((e.feet().x - me.x).signum() * 100.0, 0.0);
                Foe {
                    id: id.0,
                    feet: e.feet(),
                    center: e.center(),
                    half_w: e.hurtbox().size.x / 2.0,
                    alive: true,
                    aggro: e.aggro(),
                    winding: b.winding_up(),
                    flyer: matches!(
                        b.def.archetype,
                        Archetype::Flyer | Archetype::Pulser | Archetype::Jetter
                    ),
                    shielded: b.blocks(push),
                    untouchable: b.untouchable(),
                    hp: e.hp(),
                    max_hp: e.max_hp(),
                    ranged: matches!(
                        b.def.archetype,
                        Archetype::Turret | Archetype::Lobber | Archetype::Jetter
                    ) || matches!(b.n, AttackId::Throw | AttackId::Barnacles),
                    threat: threat(b, e.feet()),
                    wind_left: if b.winding_up() { b.t } else { 0.0 },
                    chanting: b.winding_up() && b.n == AttackId::Chant,
                }
            })
            .collect();
        let allies = s
            .remotes
            .iter()
            .filter(|(_, r)| r.bind().has_state())
            .map(|(id, r)| {
                let r = r.bind();
                Ally {
                    id: id.0,
                    feet: r.feet(),
                    downed: r.is_downed(),
                }
            })
            .collect();
        let params = p.controller().params;
        View {
            t: s.time,
            dt,
            feet: me,
            vel: p.velocity(),
            on_floor: p.on_floor(),
            swimming: p.swimming(),
            facing: p.facing(),
            hp: p.hp,
            max_hp: p.max_hp,
            alive,
            potions: self.character.healing_potions(),
            reach: 30.0 * params.attack_reach.clamp(0.5, 2.0),
            swinging: p.swing_age().is_some(),
            foes,
            allies,
            prompt: s.interact.target.is_some(),
            abilities: self
                .character
                .kit
                .bar
                .iter()
                .take_while(|b| b.is_some())
                .count() as u8,
        }
    }

    fn pilot_order(&self, s: &Session, run: &mut PilotRun, view: &View, dt: f32) -> Order {
        let (Some(room), Some(r)) = (s.trials.room, s.trials.run.as_ref()) else {
            // A sweep hunts the whole zone; otherwise only what comes near.
            let r = if run.opts.sweep.is_some() {
                10_000.0
            } else {
                AROUND
            };
            return Order {
                fight: Fight::Around(r),
                ..Default::default()
            };
        };
        let z = s.zone.zone();
        let me = s.me();
        let mut ids: Vec<u32> = s.remotes.keys().map(|p| p.0).collect();
        ids.push(me.0);
        ids.sort_unstable();
        // `--pilot-roles-reversed` (on every client): the last to join takes the first role
        // (the lantern), so the bearer isn't the zone's authority.
        if run.opts.reversed {
            ids.reverse();
        }
        let role = ids.iter().position(|p| *p == me.0).unwrap_or(0);
        let carried = r.carrier.is_some();
        let bearer = if carried {
            Some(Self::trials_light(s))
        } else {
            None
        };
        let timers = |i: usize| r.timers.get(i).copied().unwrap_or(0.0);
        let plates = s
            .trials
            .plates
            .iter()
            .enumerate()
            .map(|(i, p)| (p.lock, p.pos, timers(i)))
            .collect();
        let tethers = if room.kind == TrialKind::Linked && r.open & tr::SUMMONED != 0 {
            tr::wave_tethers(&s.trials.slots, r.stage, u32::from(r.size))
                .into_iter()
                .enumerate()
                .filter(|(g, _)| r.open & (1 << g) == 0)
                .map(|(g, m)| (m, timers(g)))
                .collect()
        } else {
            Vec::new()
        };
        let v = TrialView {
            kind: room.kind,
            phase: r.phase,
            role,
            party: ids.len(),
            coordinated: run.opts.coordinated,
            ring_at: run.opts.wait,
            bell: tr::bell(z).unwrap_or(z.spawn),
            feet: view.feet,
            carrying: s.trials.carrying(s.my_id),
            carried,
            item: r.item,
            altar: s.trials.altar,
            bearer,
            light_r: tr::light_radius(r.flame),
            plates,
            open: r.open,
            tethers,
            hall_mid: V2::new(z.width as f32 * crate::logic::zone::TILE * 0.55, z.spawn.y),
            foes: view.foes.clone(),
        };
        trial::order(&v, &mut run.mem, dt)
    }

    /// Progress lines, the end of a trial, `--pilot-quit`.
    fn pilot_report(&mut self, s: &mut Session, run: &mut PilotRun, dt: f32) {
        run.log_t += dt;
        if let Some(secs) = run.opts.sweep {
            run.sweep_t += dt;
            let bosses: Vec<bool> = s
                .enemies
                .values()
                .filter(|e| e.bind().is_boss())
                .map(|e| e.bind().alive())
                .collect();
            let boss_down = !bosses.is_empty() && bosses.iter().all(|a| !a);
            let left = s.enemies.values().filter(|e| e.bind().alive()).count();
            if (run.sweep_t >= secs || boss_down || (left == 0 && run.sweep_t > 5.0))
                && !run.reported
            {
                run.reported = true;
                let st = &run.pilot.stats;
                godot_print!(
                    "[pilot] sweep over: zone={} level={} secs={:.0} left={left} boss_down={boss_down} downs={} hits={} swings={} casts={} potions={} slips={}",
                    s.zone.zone_id,
                    self.character.combat_level(),
                    run.sweep_t,
                    run.deaths,
                    run.hits_taken,
                    st.swings,
                    st.casts,
                    st.potions,
                    st.slips
                );
                run.apply(Keys::default());
                self.base().get_tree().quit();
            }
        }
        let phase = s.trials.run.as_ref().map(|r| r.phase);
        if run.log_t >= 10.0 {
            run.log_t = 0.0;
            let st = &run.pilot.stats;
            let p = s.player.bind();
            godot_print!(
                "[pilot] at ({:.0},{:.0}) hp {}/{} phase {:?} casts {} swings {} dodges {} potions {} replans {} slips {} downs {} hits {}",
                p.feet().x,
                p.feet().y,
                p.hp,
                p.max_hp,
                phase,
                st.casts,
                st.swings,
                st.dodges,
                st.potions,
                st.replans,
                st.slips,
                run.deaths,
                run.hits_taken
            );
        }
        if run.log_t == 0.0 && run.pilot.debug {
            let foes: Vec<String> = s
                .enemies
                .iter()
                .filter(|(_, e)| e.bind().alive())
                .map(|(id, e)| {
                    let e = e.bind();
                    format!(
                        "{}:{}@({:.0},{:.0})hp{}{}",
                        id.0,
                        e.kind_key(),
                        e.center().x,
                        e.center().y,
                        e.hp(),
                        if e.aggro() { "!" } else { "" }
                    )
                })
                .collect();
            godot_print!("[pilot] foes {}", foes.join(" "));
        }
        let running_secs = s.trials.run.as_ref().map_or(0.0, |r| r.running_secs());
        let gave_up =
            phase == Some(Phase::Running) && run.opts.limit.is_some_and(|l| running_secs > l);
        if phase == Some(Phase::Done) || gave_up {
            run.done_t += dt;
        }
        if run.done_t > 3.0 && !run.reported {
            run.reported = true;
            let st = &run.pilot.stats;
            let r = s.trials.run.as_ref();
            godot_print!(
                "[pilot] trial over: {} cleared={} time={:.1} falls={} bonus={} party={} downs={} hits={} swings={} dodges={} potions={} replans={} slips={} level={}",
                s.trials.room.map_or("-".to_owned(), |r| r.zone_id()),
                !gave_up,
                running_secs,
                r.map_or(0, |r| r.falls),
                r.map_or(0, |r| r.bonus()),
                r.map_or(0, |r| r.party),
                run.deaths,
                run.hits_taken,
                st.swings,
                st.dodges,
                st.potions,
                st.replans,
                st.slips,
                self.character.combat_level()
            );
            if run.opts.quit {
                run.apply(Keys::default());
                self.save_character_now();
                self.base().get_tree().quit();
            }
        }
    }
}
