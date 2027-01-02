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
use crate::logic::enemy_ai::champion::{self, danger};
use crate::logic::enemy_ai::{
    Archetype, AttackId, EnemyBrain, Mode, SNIPER_LOCK, beacon, douser, keeper, leaper,
    projectile_def, rebounder, roller, scales, splicer,
};
use crate::logic::math::V2;
use crate::logic::pilot::mini::marks;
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
        AttackId::Overhead | AttackId::Pincer | AttackId::Reave | AttackId::Stoop
            if b.winding_up() =>
        {
            Threat::High
        }
        // Where a thudkin comes down, a pan drops, a star-bolt goes (once its line stands still).
        AttackId::Bound => leaper::marked(b).map_or(Threat::Wait, |p| Threat::Mark(p, 17.0)),
        AttackId::Pan => scales::marked(b).map_or(Threat::Wait, |p| Threat::Mark(p, 24.0)),
        AttackId::Beat => keeper::marked(b).map_or(Threat::Wait, |p| Threat::Mark(p, 24.0)),
        AttackId::SpringClean if b.attacking() => {
            Threat::Roll(f32::from(b.facing) * keeper::clean_speed(b))
        }
        // (To a lamp: `boss_move`.)
        AttackId::Cover | AttackId::Reach | AttackId::TurnOut => Threat::Wait,
        AttackId::Glint if b.winding_up() && b.t <= SNIPER_LOCK => Threat::Mark(b.aim, 16.0),
        // (A hole folding shut is no blow yet; tying a thread neither.)
        AttackId::Glint | AttackId::Step | AttackId::Splice | AttackId::Tip => Threat::Wait,
        AttackId::Press if b.winding_up() => {
            let d = projectile_def(b.def.ai.projectile).map_or(128.0, |p| p.size[0]);
            Threat::Ring(d / 2.0)
        }
        AttackId::Whirl if b.attacking() => {
            Threat::Roll(f32::from(b.facing) * scales::whirl_speed(b))
        }
        AttackId::Tumble if b.attacking() => {
            Threat::Roll(f32::from(b.facing) * b.def.ai.charge_speed)
        }
        AttackId::Run if b.attacking() => Threat::Roll(f32::from(b.facing) * rebounder::speed(b)),
        // Where a cone comes down, a sheet, a hammer on the beat (its ring is a shot like any other).
        AttackId::Snuff => douser::marked(b).map_or(Threat::Wait, |p| Threat::Mark(p, 21.0)),
        AttackId::Billow if b.attacking() => Threat::Mark(feet, b.def.ai.strike[2] / 2.0),
        AttackId::Strike if b.attacking() => {
            Threat::Mark(feet + V2::new(27.0 * f32::from(b.facing), 0.0), 16.0)
        }
        AttackId::Pins if b.winding_up() => Threat::Ring(62.0),
        AttackId::Jab | AttackId::Shoulder if b.winding_up() => Threat::High,
        AttackId::Cap => Threat::Wait,
        AttackId::Roll if roller::rolling(b) || b.mode == Mode::Windup => {
            Threat::Roll(f32::from(b.facing) * b.def.ai.charge_speed)
        }
        AttackId::Scuttle if b.attacking() => {
            Threat::Roll(f32::from(b.facing) * b.def.ai.boss.scuttle_speed)
        }
        // (A mini-boss's marks are read as they are drawn: `logic/pilot/mini.rs`. The Ferrymaster and
        // the Assayer have none: they fight like the foes they always were.)
        _ if champion::is(b) => Threat::Wait,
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
    /// `--pilot-gear=forged`: the best forged set of the level instead of typical gear.
    pub forged: bool,
    /// `--pilot-gear=best`: that set Epic and fully upgraded (named gear of `--wear` upgraded as well).
    pub best: bool,
    /// `--pilot-gear=mixed`: typical gear, each piece with an affix of its own.
    pub mixed: bool,
    pub coordinated: bool,
    pub wait: usize,
    pub limit: Option<f32>,
    pub quit: bool,
    /// `--pilot-sweep=SECS`: outside the trials, hunt every foe of the zone for this long
    /// (or until a boss falls), then report and quit.
    pub sweep: Option<f32>,
    /// `--pilot-mini=SECS`: a sweep that seeks out the zone's mini-boss and fights it, and nothing
    /// that keeps out of the way.
    pub mini: bool,
    /// `--pilot-mini-near`: set down beside it instead of walking there.
    pub near: bool,
    /// `--pilot-perch=X,Y`: fight bosses with a ranged weapon from this standing place.
    pub perch: Option<V2>,
    pub reversed: bool,
    /// `--pilot-while=FILE`: it has the keys only while that file is there. An input script walks, and hands
    /// over for a fight.
    pub while_file: Option<String>,
}

impl PilotOpts {
    pub fn from_args() -> Option<Self> {
        let a = args();
        let on = a.iter().find(|x| {
            *x == "--pilot" || x.starts_with("--pilot=") || x.starts_with("--pilot-story")
        })?;
        let name = on
            .strip_prefix("--pilot=")
            .or_else(|| a.iter().find_map(|x| x.strip_prefix("--pilot=")))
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
            forged: a.iter().any(|x| x == "--pilot-gear=forged"),
            best: a.iter().any(|x| x == "--pilot-gear=best"),
            mixed: a.iter().any(|x| x == "--pilot-gear=mixed"),
            coordinated: !a.iter().any(|x| x == "--pilot-solo-minded"),
            wait: arg("--pilot-wait=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            limit: arg("--pilot-limit=").and_then(|v| v.parse().ok()),
            quit: a.iter().any(|x| x == "--pilot-quit"),
            sweep: arg("--pilot-sweep=")
                .or_else(|| arg("--pilot-mini="))
                .and_then(|v| v.parse().ok())
                .or_else(|| has_flag("--pilot-mini").then_some(300.0)),
            near: has_flag("--pilot-mini-near"),
            mini: a.iter().any(|x| x.starts_with("--pilot-mini")),
            perch: super::pilot_ranged::perch(arg("--pilot-perch=")),
            reversed: a.iter().any(|x| x == "--pilot-roles-reversed"),
            while_file: arg("--pilot-while="),
        })
    }

    /// It has the keys now (not an input script that only hands over for a fight).
    pub fn plays(&self) -> bool {
        let file = self.while_file.as_ref();
        file.is_none_or(|f| std::path::Path::new(f).exists())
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
    road: crate::logic::pilot::haul::Memory,
    menu_t: f32,
    done_t: f32,
    reported: bool,
    deaths: u32,
    was_alive: bool,
    log_t: f32,
    hits_taken: u32,
    last_hp: i32,
    sweep_t: f32,
    /// The zone a sweep hunts (a fall that respawns elsewhere walks back to it).
    sweep_zone: Option<String>,
    /// Sweep time of the last walk back into `sweep_zone`.
    back_at: Option<f32>,
    /// Walks back so far, and whether it was last seen beside a side exit of `sweep_zone`.
    backs: u32,
    by_side_exit: bool,
    /// How it fights with a ranged weapon.
    habits: super::pilot_ranged::Habits,
    /// The fight with the zone's mini-boss, for the log.
    mini: super::pilot_mini::Bout,
    /// `--pilot-story`: plays the main quests like a new player.
    pub(super) story: Option<super::pilot_story::Story>,
}

/// Walks back into a sweep's zone after being knocked out of its side exits, at most (a foe
/// camping the way in must not keep the sweep travelling for its whole time).
const MAX_BACKS: u32 = 12;

impl PilotRun {
    pub fn new(opts: PilotOpts) -> Self {
        let mut pilot = Pilot::new(opts.skill, opts.seed, Default::default());
        pilot.debug = has_flag("--pilot-debug");
        pilot.afar = has_flag("--pilot-afar");
        if opts.mini {
            // (It walks to a place it has never seen, right across the zone.)
            pilot.search = 40_000;
        }
        Self {
            opts,
            pilot,
            nav: None,
            held: Keys::default(),
            mem: trial::Memory::default(),
            road: Default::default(),
            menu_t: 0.0,
            done_t: 0.0,
            reported: false,
            deaths: 0,
            was_alive: true,
            log_t: 0.0,
            hits_taken: 0,
            last_hp: 0,
            sweep_t: 0.0,
            sweep_zone: None,
            back_at: None,
            backs: 0,
            by_side_exit: false,
            habits: Default::default(),
            mini: Default::default(),
            story: super::pilot_story::Story::from_args(),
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
            (self.held.aim, k.aim, "aim"),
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
        self.pilot_typical(l);
        let mixed = self.pilot.as_ref().filter(|p| p.opts.mixed);
        if let Some(seed) = mixed.map(|p| p.opts.seed as u32) {
            let got = crate::logic::pilot::preset::mix(&mut self.character, l, seed);
            godot_print!(
                "[pilot] mixed gear: {got} (Attack {})",
                self.character.combat().attack
            );
        }
        let forged = self.pilot.as_ref().filter(|p| p.opts.forged || p.opts.best);
        if let Some((seed, best)) = forged.map(|p| (p.opts.seed as u32, p.opts.best)) {
            let set = crate::logic::pilot::preset::forge(&mut self.character, l, seed, best);
            godot_print!("[pilot] wears {}", set.unwrap_or("no forged gear"));
        }
        godot_print!(
            "[pilot] typical character of level {l}: combat {} potions {} bar {:?} relics {:?}",
            self.character.combat_level(),
            self.character.healing_potions(),
            self.character.kit.bar,
            self.character
                .kit
                .relics
                .iter()
                .map(crate::logic::items::Item::display_name)
                .collect::<Vec<_>>()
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
        if !run.opts.plays() {
            run.apply(Keys::default());
            run.pilot.reset_route();
            run.sweep_zone = None;
            return;
        }
        if s.zone.fade_active() || s.zone.awaiting_welcome {
            run.apply(Keys::default());
            run.pilot.reset_route();
            return;
        }
        let zone_id = s.zone.zone_id.clone();
        // A sweep measures its zone and stays there: back after a respawn at a shrine
        // elsewhere, a step through an exit while chasing a foe, or a fall down a shaft into
        // the zone below (a player walks back in; the downs elsewhere are logged with the
        // zone they were in).
        if run.opts.sweep.is_some() {
            match &run.sweep_zone {
                None => run.sweep_zone = Some(zone_id.clone()),
                Some(z)
                    if *z != zone_id
                        && run.back_at.is_some_and(|t| run.sweep_t - t < 20.0)
                        && (!run.by_side_exit || run.backs >= MAX_BACKS) =>
                {
                    // Out again at once (the way back in drops it straight down the same
                    // shaft): it stays where it is, as a player would. Not after a blow that
                    // threw it out of a side exit (Cinder Gate's start is four tiles from
                    // one): a player steps back in.
                    godot_print!("[pilot] stays in {zone_id} (left {z} again at once)");
                    run.sweep_zone = Some(zone_id.clone());
                    run.back_at = None;
                }
                Some(z) if *z != zone_id => {
                    run.back_at = Some(run.sweep_t);
                    run.backs += 1;
                    let z = z.clone();
                    godot_print!("[pilot] back to {z} (from {zone_id})");
                    run.apply(Keys::default());
                    self.start_travel(s, &z, super::travel::Arrival::Spawn);
                    return;
                }
                _ => {}
            }
        }
        // Deaths and hits (for the report).
        let (alive, hp) = {
            let p = s.player.bind();
            (p.alive() && !p.downed && s.combat.vitals.is_alive(), p.hp)
        };
        if run.was_alive && !alive {
            run.deaths += 1;
            godot_print!("[pilot] down ({} so far) in {zone_id}", run.deaths);
        }
        // Back on its feet after a fall: a player tops up potions before the next attempt
        // (the typical character's count; only for `--pilot-level` measurement runs).
        if !run.was_alive && alive && run.opts.level.is_some() {
            let have = self.character.healing_potions();
            let want = u32::from(crate::logic::pilot::preset::POTIONS);
            if have < want {
                let _ = self.character.bag.add(crate::logic::items::Item::new(
                    crate::logic::items::RED_TONIC,
                    (want - have) as u16,
                ));
                godot_print!("[pilot] restocked potions: {have} -> {want}");
            }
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
            // Plans without wall jumps (docs/TRIALS.md); every trial room and story zone is
            // reachable without them (`reach` tests).
            params.wall_jump = false;
            run.pilot.params = params;
            let mut nav = Nav::new(s.zone.zone(), params, &closed);
            // (To one that lies on a basin's bed one dives.)
            let z = s.zone.zone();
            let bed = z.miniboss.as_ref().is_some_and(|(_, p)| {
                let over = |t: &crate::logic::tide::Tide| {
                    (t.x..t.x + t.w).contains(&p.x)
                        && (t.floor_y - t.high..=t.floor_y).contains(&p.y)
                };
                crate::logic::tide::tides(z).iter().any(over)
            });
            if run.opts.mini && bed {
                nav = nav.sinking();
            }
            run.nav = Some((zone_id.clone(), closed, nav));
            run.pilot.reset_route();
        }
        let view = self.pilot_view(s, dt, alive, run.opts.mini);
        let mut order = self.pilot_order(s, run, &view, dt);
        if let Some(does) = self.haul_pilot(s, &view, &mut run.road, run.opts.wait) {
            match does {
                crate::logic::pilot::haul::Does::Order(o) => order = o,
                crate::logic::pilot::haul::Does::Keys(k) => {
                    run.apply(k);
                    run.pilot.reset_route();
                    return;
                }
            }
        }
        if let Some(does) = self.lamp_pilot(s, dt) {
            match does {
                crate::logic::pilot::haul::Does::Order(o) => order = o,
                crate::logic::pilot::haul::Does::Keys(k) => {
                    run.apply(k);
                    return;
                }
            }
        }
        if let Some(mut story) = run.story.take() {
            let act = self.story_step(s, &mut story, &view, run.deaths, dt);
            run.story = Some(story);
            match act {
                super::pilot_story::Act::Keys(k) => {
                    run.apply(k);
                    return;
                }
                super::pilot_story::Act::Order(o) => order = o,
                super::pilot_story::Act::Fight => {}
            }
        }
        // A talk opened by accident (Up aims a bow, and talks beside a townsperson): leave it.
        // (Never by jump, which chooses: "Let's trade" opens a shop. `station_hotkeys` leaves those.)
        if s.quests.dialogue_open() {
            run.menu_t -= dt;
            let mut k = Keys::default();
            if run.menu_t <= 0.0 && !run.held.dash {
                run.menu_t = 0.18;
                godot_print!("[pilot] leaves a talk");
                k.dash = true;
            }
            run.apply(k);
            return;
        }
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
        if let Some(d) = s.zone.props.as_ref().and_then(|p| p.daylight()) {
            nav.see_lamps(&d.day);
        }
        let mut keys = run.pilot.tick(&view, nav, &order);
        for n in std::mem::take(&mut run.pilot.notes) {
            godot_print!("[pilot] {n}");
        }
        // A sweep measures one zone: no walking (or dashing) into a side exit while chasing.
        if run.opts.sweep.is_some() {
            let z = s.zone.zone();
            let tile = crate::logic::zone::TILE;
            run.by_side_exit = z.exits.iter().any(|e| {
                use crate::logic::zone::Side;
                matches!(e.side, Side::Left | Side::Right)
                    && e.cells.iter().any(|&(cx, cy)| {
                        let c = V2::new((cx as f32 + 0.5) * tile, (cy as f32 + 0.5) * tile);
                        (c - view.feet).length() < 5.0 * tile
                    })
            });
            for e in &z.exits {
                let near = e.cells.iter().any(|&(cx, cy)| {
                    let c = V2::new((cx as f32 + 0.5) * tile, (cy as f32 + 0.5) * tile);
                    (c.x - view.feet.x).abs() < 3.0 * tile && (c.y - view.feet.y).abs() < 3.0 * tile
                });
                match e.side {
                    crate::logic::zone::Side::Left if near && keys.left => {
                        keys.left = false;
                        keys.dash = false;
                    }
                    crate::logic::zone::Side::Right if near && keys.right => {
                        keys.right = false;
                        keys.dash = false;
                    }
                    _ => {}
                }
            }
        }
        run.habits.watch(s, &view, &run.pilot.stats, run.opts.perch);
        run.apply(keys);
        self.pilot_report(s, run, dt);
    }

    /// `sleepers`: it is after the zone's mini-boss. Otherwise it lets a sleeping one lie, as if it
    /// weren't there.
    fn pilot_view(&self, s: &Session, dt: f32, alive: bool, sleepers: bool) -> View {
        let p = s.player.bind();
        let me = p.feet();
        let day = s.zone.props.as_ref().and_then(|p| p.daylight());
        let lamp = day.and_then(|d| d.day.nearest_free(me));
        let foes = s
            .enemies
            .iter()
            .filter(|(_, e)| super::combat::bot_fights(&e.bind(), sleepers))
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
                    attacking: b.attacking() && !b.winding_up(),
                    facing: b.facing,
                    flyer: matches!(
                        b.def.archetype,
                        Archetype::Flyer
                            | Archetype::Pulser
                            | Archetype::Jetter
                            | Archetype::Sniper
                    ) || b.def.ai.mini.as_ref().is_some_and(|m| m.flies),
                    shielded: b.blocks(push),
                    untouchable: b.untouchable(),
                    hp: e.hp(),
                    max_hp: e.max_hp(),
                    boss: e.is_boss(),
                    mini: champion::is(b),
                    danger: marks(&danger(b, e.feet())),
                    attack: b.n,
                    mode_left: b.t,
                    // (The great sheet: the lamp it leaves us.)
                    aim: keeper::sheet(b).and(lamp).unwrap_or(b.aim),
                    gunner: b.summon_only
                        && matches!(
                            b.def.archetype,
                            Archetype::Jetter | Archetype::Sniper | Archetype::Lobber
                        ),
                    ranged: matches!(
                        b.def.archetype,
                        Archetype::Turret | Archetype::Lobber | Archetype::Jetter
                    ) || matches!(
                        b.n,
                        AttackId::Throw | AttackId::Barnacles | AttackId::Weights | AttackId::Shake
                    ),
                    threat: threat(b, e.feet()),
                    wind_left: if b.winding_up() { b.t } else { 0.0 },
                    // (A splicer first: its thread softens every blow on its friend.)
                    chanting: b.winding_up() && b.n == AttackId::Chant
                        || splicer::link(b)
                            .or(splicer::tying(b).map(|t| t.0))
                            .is_some(),
                    eye: b.weak_spot(e.feet()).map(|(r, _)| r.center()),
                    hidden: self.pilot_hidden(b, e.feet(), me),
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
        let shots = s
            .enc
            .shots
            .keys()
            .into_iter()
            .filter_map(|key| {
                let sh = s.enc.shots.get(&key)?;
                (!sh.p.friendly)
                    .then(|| ((u64::from(key.0.0) << 32) | u64::from(key.1), sh.p.clone()))
            })
            .collect();
        View {
            t: s.time,
            dt,
            clock: s.zone.clock,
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
            ranged: s.ranged.state(),
            magic: s.magic.state(),
            arms: self.pilot_arms(s, me),
            swinging: p.swing_age().is_some(),
            foes,
            allies,
            // (Its own companion is always there; petting it stops nothing.)
            prompt: s
                .interact
                .target
                .is_some_and(|t| t.source != crate::logic::interact::Source::Companion),
            abilities: self
                .character
                .kit
                .bar
                .iter()
                .take_while(|b| b.is_some())
                .count() as u8,
            body: p.hurtbox().size,
            shots,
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
            if run.opts.mini
                && let Some(o) = super::pilot_mini::order(s, view, run.opts.perch)
            {
                return o;
            }
            if let Some(ids) =
                crate::logic::pilot::boss_fight(&view.foes, view.feet, view.shooter().is_some())
            {
                return Order {
                    fight: Fight::Only(ids),
                    perch: run.opts.perch,
                    ..Default::default()
                };
            }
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
        // (the lantern).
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
            let left = s
                .enemies
                .values()
                .filter(|e| super::combat::bot_fights(&e.bind(), run.opts.mini))
                .count();
            let mini_down = run.opts.mini && run.mini.watch(s, run.sweep_t, run.deaths);
            if run.opts.near
                && run.was_alive
                && let Some((_, _, nav)) = &run.nav
                && let Some(at) = super::pilot_mini::Bout::beside(s, nav)
            {
                let z = s.zone.zone_id.clone();
                self.start_return(s, &z, super::travel::Arrival::Pos(at));
            } else if run.opts.mini && run.was_alive && run.mini.stuck(s, run.sweep_t) {
                let z = s.zone.zone_id.clone();
                self.start_return(s, &z, super::travel::Arrival::Spawn);
            }
            // (Whoever hands over the keys by a file also says when it is over.)
            if run.opts.while_file.is_none()
                && (run.sweep_t >= secs
                    || boss_down
                    || mini_down
                    || (left == 0 && run.sweep_t > 5.0))
                && !run.reported
            {
                run.reported = true;
                run.mini.time_up(run.sweep_t);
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
                run.habits.report(s, st);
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
            run.habits.report(s, st);
            if run.opts.quit {
                run.apply(Keys::default());
                self.save_character_now();
                self.base().get_tree().quit();
            }
        }
    }
}
