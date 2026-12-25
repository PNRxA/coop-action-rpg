//! Lantern Trials in play (rules: `logic/trials.rs`; design: docs/TRIALS.md).
//!
//! - **The Trial Gate** (Lanternrest) opens the trial board: open a trial (a new run id: kind,
//!   run number, your Combat level, the featured modifier), join one a party member is in, the
//!   week's featured trial, your records, the trial shop.
//! - **A run** is a zone built from its id on demand ([`Game::trials_ensure`]). Its shared state
//!   ([`Run`]) belongs to the zone's authority: it rings the countdown, runs the mechanic (the
//!   lantern's bearer, plate latches, tether windows and waves), counts falls, and sends
//!   `TrialState` every couple of seconds, on every change and when someone enters; others ask
//!   with `TrialAct`. A new authority continues from the last state it heard; a bearer who left
//!   (or whose client dropped) leaves the lantern where they were last seen.
//! - **Notices** (`TrialNotice`, world-wide) tell the hub which trials are open and how far.
//! - **Results**: every client scores the final state itself, pays itself once per run (saved),
//!   and shows the results panel (the world events' presentation).
//!
//! Test hooks: `--trial-bot` (plays any trial it is in: rings the bell once `--trial-wait=N`
//! players are here, carries the lantern, holds plates, chases tethers), `--trial-open=l|p|k`
//! (`+`: the featured modifier) opens a trial at the gate, `--trial-join` joins the first open
//! one, `--trial-leave` walks out after the results, `--trial-shots=DIR` screenshots.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{ClientMsg, GameEvent, PlayerId, TrialSnap};
use godot::classes::{
    CanvasLayer, ColorRect, Control, Label, Node2D, Os, PanelContainer, VBoxContainer,
};
use godot::prelude::*;

use super::travel::{Arrival, MenuOpt};
use super::{Game, Session};
use crate::logic::deeds::notes;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::trials::{
    self as tr, Act, LanternEvent, Outcome, Phase, Plate, Run, RunId, TrialKind,
};
use crate::logic::zone::{Cell, TILE, ZoneDef};
use crate::nodes::audio;
use crate::nodes::bead_line::BeadLine;
use crate::nodes::fx::LoopSprite;
use crate::nodes::gv;
use crate::nodes::sheet_sprite::{PROPS_MANIFEST, SheetSprite};
use crate::nodes::theme;

/// The results panel stays up this long (any confirm / back closes it sooner).
const RESULTS_SECS: f32 = 12.0;
/// Runs of others heard of at once.
const MAX_NOTICES: usize = 1024;
/// The authority repeats its notice to the world this often while a run is open.
const NOTICE_EVERY: f32 = 15.0;
/// A request to the authority is repeated after this long if the state doesn't show it.
const RETRY: f32 = 1.5;
/// Kinship (flat base XP) for co-op moments: a lock opened together, a tether felled
/// together, every 10 s of escorting the lantern with friends in its light.
const KINSHIP_LOCK: f32 = 20.0;
const KINSHIP_TETHER: f32 = 15.0;
const KINSHIP_ESCORT: f32 = 4.0;

fn arg_value(prefix: &str) -> Option<String> {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .map(|a| a.to_string())
        .find_map(|a| a.strip_prefix(prefix).map(str::to_owned))
}

fn has_arg(flag: &str) -> bool {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .any(|a| *a == flag)
}

/// Test hooks (see the module docs).
#[derive(Default)]
struct TrialBot {
    on: bool,
    /// `--trial-open=l,p,k`: trials to open at the gate, one after another (each after
    /// leaving the last); `+` = with the week's featured modifier.
    open: Vec<(TrialKind, bool)>,
    /// Seconds in the hub since the last trial.
    hub_t: f32,
    join: bool,
    leave: bool,
    /// `--trial-buy`: once every trial is done, buy the cheapest piece of the trial shop.
    buy: bool,
    /// `--trial-quit`: quit once everything is done (back in the hub).
    quit: bool,
    /// `--trial-board`: open the trial board once in the hub, then quit.
    board: bool,
    /// `--trial-week-turns`: the week moves on once a run is running (featured bonus test).
    week_turns: bool,
    /// `--trial-abandon=SECS`: leave the run this long after it started (abandoned-run test).
    abandon: Option<f32>,
    /// `--trial-seals=N`: seals to start with.
    seals: Option<u32>,
    /// Seconds since the run ended; the hub shot (at the gate) was taken.
    done_t: f32,
    gate_shot: bool,
    /// A hub choice waiting for its menu's screenshot: (what, shot name, seconds shown).
    menu_shot: Option<(HubAct, &'static str, f32)>,
    /// `--trial-bearer`: this bot takes the lantern at once (others wait a while first).
    bearer: bool,
    /// Seconds the lantern has been lying on the ground.
    lying: f32,
    wait: u32,
    shots: Option<String>,
    /// Seconds in the current trial zone / since the last bot step.
    t: f32,
    step_t: f32,
    /// Plate cycle index.
    cycle: usize,
    opened: bool,
    shot: BTreeSet<&'static str>,
    left: bool,
}

/// What the hub bot does once its menu was photographed.
#[derive(Clone)]
enum HubAct {
    Open(u8, u16),
    Join(String, PlayerId),
    Buy(String),
}

/// What the run looks like in the world (rebuilt on entering a trial zone).
struct Visuals {
    root: Gd<Node2D>,
    lantern: Option<(Gd<Node2D>, SheetSprite)>,
    altar: Option<(Gd<Node2D>, SheetSprite)>,
    /// The node, the plate, and its latch: runes that go out one after another.
    plates: Vec<(Gd<Node2D>, Option<SheetSprite>, Option<LoopSprite>)>,
    tethers: Vec<Gd<BeadLine>>,
}

pub(super) struct TrialSession {
    /// The run of the zone we are in (None outside the trials).
    pub room: Option<RunId>,
    /// Its shared state: ours as authority, else the last heard (extrapolated).
    pub run: Option<Run>,
    synced: bool,
    state_t: f32,
    notice_t: f32,
    notice_phase: Option<Phase>,
    /// Open trials heard of (zone -> kind, phase, players inside).
    notices: BTreeMap<String, (TrialKind, Phase, u8)>,
    /// Runs opened this session (part of the next run's id).
    opened_runs: u32,
    /// Seconds we were in this run while it ran (paid only with enough of it).
    present: f32,
    /// The week the run began in (its featured bonus).
    week: tr::WeekLock,
    /// The day it began by the challenges' clock, kept the same way.
    day: tr::WeekLock,
    /// The run's end was handled (paid, results shown).
    finished: bool,
    /// Falls seen in this run (ours and others'): who is down now, how many falls.
    down: BTreeSet<PlayerId>,
    falls: u16,
    was_up: bool,
    last_hp: i32,
    /// `Combat::blows` when last looked at (the bearer's hits dim the flame once each).
    last_blows: u32,
    /// Where each player in the zone was last seen (a bearer who vanishes drops it there).
    last_seen: BTreeMap<PlayerId, V2>,
    /// A request waiting for the authority's state: (act, arg, seconds until a retry).
    pending: Option<(Act, u32, f32)>,
    /// Gloom: seconds outside the light, damage accumulator.
    gloom_t: f32,
    gloom_tick: f32,
    escort_t: f32,
    /// Plates I stood on lately (lock -> seconds ago) and tethers we hit, for Kinship.
    my_plates: BTreeMap<u8, f32>,
    /// The plate I stand on now (its click plays when I step on).
    standing_plate: Option<usize>,
    /// The room's mechanic data.
    pub(super) plates: Vec<Plate>,
    pub(super) slots: Vec<Vec<u32>>,
    pub(super) altar: V2,
    /// Gates already asked to open (mask).
    gates: u32,
    visuals: Option<Visuals>,
    tracker: Gd<PanelContainer>,
    title: Gd<Label>,
    goal: Gd<Label>,
    bar: Gd<ColorRect>,
    back: Gd<ColorRect>,
    mine: Gd<Label>,
    layer: Gd<CanvasLayer>,
    results: Option<(Gd<Control>, f32)>,
    /// The last results (re-shown from the bell).
    last_results: Option<Vec<(String, Color)>>,
    log_t: f32,
    bot: TrialBot,
    /// Developer tools: the next run opened / this run goes by the rules for so many players,
    /// however many are there (on its authority).
    pub(super) dev_next_rules: Option<u32>,
    pub(super) dev_rules: Option<u32>,
}

impl TrialSession {
    /// The tracker goes on a layer with the world event tracker's (7), the results above the
    /// HUD (11), like the world events'.
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut hud = CanvasLayer::new_alloc();
        hud.set_layer(7);
        hud.set_name("TrialLayer");
        parent.add_child(&hud);
        let mut windows = CanvasLayer::new_alloc();
        windows.set_layer(11);
        windows.set_name("TrialWindowLayer");
        parent.add_child(&windows);
        let mut tracker = PanelContainer::new_alloc();
        tracker.set_theme_type_variation("ToastPanel");
        tracker.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        theme::apply(&mut tracker);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        let mk = |color: Color| {
            let mut l = Label::new_alloc();
            l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            l.add_theme_color_override("font_color", color);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(188.0, 0.0));
            l
        };
        let title = mk(theme::COL_ACCENT);
        let goal = mk(theme::text());
        let mine = mk(theme::dim());
        let mut bar_root = Control::new_alloc();
        bar_root.set_custom_minimum_size(Vector2::new(0.0, 4.0));
        bar_root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        let mut back = ColorRect::new_alloc();
        back.set_color(theme::COL_WELL);
        back.set_size(Vector2::new(188.0, 4.0));
        let mut bar = ColorRect::new_alloc();
        bar.set_color(theme::COL_PROGRESS);
        bar.set_size(Vector2::new(0.0, 4.0));
        bar_root.add_child(&back);
        bar_root.add_child(&bar);
        col.add_child(&title);
        col.add_child(&goal);
        col.add_child(&bar_root);
        col.add_child(&mine);
        tracker.add_child(&col);
        tracker.set_visible(false);
        hud.add_child(&tracker);
        let open = arg_value("--trial-open=")
            .unwrap_or_default()
            .split(',')
            .filter_map(|v| {
                // `f`: this week's featured trial (kind and modifier).
                if v == "f" {
                    return Some((tr::featured(week_now()).0, true));
                }
                let featured = v.ends_with('+');
                TrialKind::from_letter(v.trim_end_matches('+')).map(|k| (k, featured))
            })
            .collect();
        Self {
            room: None,
            run: None,
            synced: false,
            state_t: 0.0,
            notice_t: 0.0,
            notice_phase: None,
            notices: BTreeMap::new(),
            opened_runs: 0,
            present: 0.0,
            week: tr::WeekLock::default(),
            day: tr::WeekLock::default(),
            finished: false,
            down: BTreeSet::new(),
            falls: 0,
            was_up: true,
            last_hp: 0,
            last_blows: 0,
            last_seen: BTreeMap::new(),
            pending: None,
            gloom_t: 0.0,
            gloom_tick: 0.0,
            escort_t: 0.0,
            my_plates: BTreeMap::new(),
            standing_plate: None,
            plates: Vec::new(),
            slots: Vec::new(),
            altar: V2::ZERO,
            gates: 0,
            visuals: None,
            tracker,
            title,
            goal,
            bar,
            back,
            mine,
            layer: windows,
            results: None,
            last_results: None,
            log_t: 0.0,
            dev_next_rules: None,
            dev_rules: None,
            bot: TrialBot {
                on: has_arg("--trial-bot"),
                open,
                join: has_arg("--trial-join"),
                leave: has_arg("--trial-leave"),
                bearer: has_arg("--trial-bearer"),
                buy: has_arg("--trial-buy"),
                quit: has_arg("--trial-quit"),
                board: has_arg("--trial-board"),
                week_turns: has_arg("--trial-week-turns"),
                abandon: arg_value("--trial-abandon=").and_then(|v| v.parse().ok()),
                seals: arg_value("--trial-seals=").and_then(|v| v.parse().ok()),
                wait: arg_value("--trial-wait=")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1),
                shots: arg_value("--trial-shots="),
                ..Default::default()
            },
        }
    }

    /// The run's rules for foes and players (none outside the trials).
    pub fn scaling(&self) -> Option<crate::logic::sounding::Scaling> {
        self.room.map(|r| r.scaling())
    }

    /// A trial runs here (the quest tracker steps aside).
    pub fn running(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| matches!(r.phase, Phase::Countdown | Phase::Running))
    }

    /// Bottom edge of the tracker (the toast column goes under it).
    pub fn tracker_bottom(&self) -> Option<f32> {
        self.tracker
            .is_visible()
            .then(|| self.tracker.get_global_rect().end().y)
    }

    pub fn set_covered(&mut self, covered: bool) {
        let a = if covered { 0.0 } else { 1.0 };
        if (self.tracker.get_modulate().a - a).abs() > 0.01 {
            self.tracker
                .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
    }

    /// The results panel is up (hint cards wait for it).
    pub fn results_up(&self) -> bool {
        self.results.is_some()
    }

    pub fn close_results(&mut self) {
        if let Some((mut r, _)) = self.results.take() {
            r.queue_free();
        }
    }

    /// We carry the lantern (can't attack, dash or cast).
    pub fn carrying(&self, me: Option<PlayerId>) -> bool {
        me.is_some_and(|me| self.run.as_ref().is_some_and(|r| r.carrier == Some(me)))
            || (me.is_none()
                && self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.carrier == Some(PlayerId(0))))
    }
}

thread_local! {
    /// The trial rooms (`res://levels/trials/*.zone`), loaded once.
    static BASES: std::cell::RefCell<BTreeMap<String, ZoneDef>> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// The base room of a trial kind.
fn base_room(kind: TrialKind) -> Option<ZoneDef> {
    let id = kind.base_zone();
    if let Some(z) = BASES.with(|b| b.borrow().get(id).cloned()) {
        return Some(z);
    }
    let path = format!("{}/{id}.zone", tr::LEVELS_DIR);
    if !godot::classes::FileAccess::file_exists(&path) {
        godot_error!("[trial] room {path} missing");
        return None;
    }
    let text = godot::classes::FileAccess::get_file_as_string(&path).to_string();
    match ZoneDef::parse(&text) {
        Ok(z) => {
            BASES.with(|b| b.borrow_mut().insert(id.to_owned(), z.clone()));
            Some(z)
        }
        Err(e) => {
            godot_error!("[trial] room {path}: {e}");
            None
        }
    }
}

/// Builds a trial run's zone from its id (None if it isn't one).
pub(super) fn build_zone(zone: &str) -> Option<ZoneDef> {
    let r = RunId::parse(zone)?;
    let base = base_room(r.kind)?;
    Some(tr::build_run(&base, &r))
}

/// The lowest standing floor (feet y) under column `x` of a zone (test bot steps).
fn floor_y(z: &ZoneDef, x: f32) -> Option<f32> {
    let cx = (x / TILE).floor() as i32;
    (1..z.height)
        .rev()
        .find(|&y| z.cell(cx, y) != Cell::Air && z.cell(cx, y - 1) == Cell::Air)
        .map(|y| y as f32 * TILE)
}

/// Test hook `--trial-week-turns`: the clock's week moves on by one once a run is running.
static WEEK_SHIFT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(super) fn week_now() -> u32 {
    tr::week_of(super::econ::server_now() as f64)
        .wrapping_add(WEEK_SHIFT.load(std::sync::atomic::Ordering::Relaxed))
}

/// Developer tools (`week`): the clock's week is `shift` weeks on (wrapping; 0: the real one).
pub(super) fn set_week_shift(shift: u32) {
    WEEK_SHIFT.store(shift, std::sync::atomic::Ordering::Relaxed);
}

impl Game {
    // -----------------------------------------------------------------------------------------
    // Zones
    // -----------------------------------------------------------------------------------------

    /// Builds a trial run's room into the local world if `zone` is one and it isn't there yet.
    pub(super) fn trials_ensure(&mut self, s: &mut Session, zone: &str) {
        if s.zone.world.zone(zone).is_some() || !tr::is_trial(zone) {
            return;
        }
        let Some(z) = build_zone(zone) else {
            return;
        };
        godot_print!("[trial] built {} ({} foes)", z.id, z.enemy_spawners().len());
        std::rc::Rc::make_mut(&mut s.zone.world)
            .zones
            .insert(z.id.clone(), z);
    }

    /// Entering any zone (before its foes spawn): the run's rules, a fresh run state.
    pub(super) fn trials_entered(&mut self, s: &mut Session, zone: &str) {
        let room = RunId::parse(zone);
        let same = room.is_some() && room == s.trials.room;
        if let Some(mut v) = s.trials.visuals.take() {
            v.root.queue_free();
        }
        if !same {
            s.trials.run = None;
            s.trials.synced = false;
            s.trials.present = 0.0;
            s.trials.week = tr::WeekLock::default();
            s.trials.day = tr::WeekLock::default();
            s.trials.finished = false;
            s.trials.falls = 0;
            s.trials.down.clear();
            s.trials.my_plates.clear();
            s.trials.notice_phase = None;
            s.trials.close_results();
            s.trials.dev_rules = s.trials.dev_next_rules.take().filter(|_| room.is_some());
        }
        s.trials.room = room;
        s.trials.pending = None;
        s.trials.gates = 0;
        s.trials.last_seen.clear();
        s.trials.bot.t = 0.0;
        s.trials.bot.done_t = 0.0;
        s.trials.was_up = true;
        let Some(r) = room else {
            return;
        };
        if let Some(rules) = s.trials.scaling() {
            crate::logic::enemy_ai::set_room_rules(Some(&rules));
        }
        let Some(z) = s.zone.world.zone(zone).cloned() else {
            return;
        };
        s.trials.plates = tr::plates(&z);
        s.trials.slots = tr::link_slots(&z);
        s.trials.altar = tr::altar(&z).unwrap_or(z.spawn);
        if s.trials.run.is_none() {
            let item = tr::lantern_start(&z).unwrap_or(z.spawn);
            s.trials.run = Some(Run::new(r.kind, item));
        }
        godot_print!(
            "[trial] entered {} ({}, level {}, plates {}, tether slots {})",
            r.zone_id(),
            r.title(),
            r.level,
            s.trials.plates.len(),
            s.trials.slots.iter().map(Vec::len).sum::<usize>()
        );
    }

    /// Our `ZoneWelcome` in a trial zone. Run ids are never reused, so a trial zone the relay
    /// remembers as left empty (`stale`: its gates were opened or foes felled) with nobody in it
    /// is a run everyone abandoned. Its state left with the last player, so it can't go on: we
    /// don't show a lobby with its old gates and foes, we go back to the Trial Gate. (A lone
    /// player whose connection breaks plays the run on, offline; Reconnect is a new session and
    /// gives it up.)
    pub(super) fn trials_on_welcome(
        &mut self,
        s: &mut Session,
        alone: bool,
        stale: bool,
        empty: f32,
    ) {
        let Some(room) = s.trials.room else {
            return;
        };
        let ours = s
            .trials
            .run
            .as_ref()
            .is_some_and(|r| r.phase != Phase::Lobby);
        if !alone || !stale || ours {
            return;
        }
        godot_print!(
            "[trial] abandoned run {} (empty for {empty:.0} s): back to the Trial Gate",
            room.zone_id()
        );
        s.toast("That trial run was abandoned. Open a new one at the Trial Gate");
        s.trials.run = None;
        self.trials_leave(s);
    }

    /// After the zone is built: the run's props in the world (lantern, altar, plates, tethers).
    pub(super) fn trials_build_visuals(&mut self, s: &mut Session, parent: &mut Gd<Node2D>) {
        let Some(room) = s.trials.room else {
            return;
        };
        let mut root = Node2D::new_alloc();
        root.set_name("TrialProps");
        root.set_z_index(crate::nodes::zone_view::z::PROPS);
        parent.add_child(&root);
        let mut v = Visuals {
            root: root.clone(),
            lantern: None,
            altar: None,
            plates: Vec::new(),
            tethers: Vec::new(),
        };
        let mut sprite_at = |key: &str, anim: &str, pos: V2, z: i32| {
            let mut sp = SheetSprite::new(PROPS_MANIFEST, key, anim)?;
            let mut node = Node2D::new_alloc();
            node.set_position(gv(pos));
            node.set_z_index(z);
            node.add_child(&sp.sprite);
            root.add_child(&node);
            sp.play(anim);
            Some((node, sp))
        };
        match room.kind {
            TrialKind::Lantern => {
                let item = s.trials.run.as_ref().map_or(V2::ZERO, |r| r.item);
                v.lantern = sprite_at("trial_lantern", "lit", item, 3);
                v.altar = sprite_at("trial_altar", "idle", s.trials.altar, 0);
            }
            TrialKind::Plates => {
                for p in &s.trials.plates {
                    let mut node = Node2D::new_alloc();
                    node.set_position(gv(p.pos));
                    let sp = SheetSprite::new(PROPS_MANIFEST, "trial_plate", "off");
                    if let Some(sp) = &sp {
                        node.add_child(&sp.sprite);
                    }
                    let latch = LoopSprite::new("plate_latch", "");
                    if let Some(l) = &latch {
                        let mut sp = l.sprite.clone();
                        sp.set_position(Vector2::new(0.0, -10.0));
                        sp.set_material(&crate::nodes::lighting::unshaded_material());
                        node.add_child(&sp);
                    }
                    root.add_child(&node);
                    v.plates.push((node, sp, latch));
                }
            }
            TrialKind::Linked => {
                for _ in 0..4 {
                    let mut line = BeadLine::new_alloc();
                    line.set_z_index(4);
                    line.set_visible(false);
                    root.add_child(&line);
                    v.tethers.push(line);
                }
            }
        }
        s.trials.visuals = Some(v);
    }

    /// Is this zone a trial (no last-zone save; `coop::life_travels` for a respawn)?
    pub(super) fn trials_is_room(zone: &str) -> bool {
        tr::is_trial(zone)
    }

    // -----------------------------------------------------------------------------------------
    // The board (Trial Gate) and the bell
    // -----------------------------------------------------------------------------------------

    /// Up at the Trial Gate: the trial board.
    pub(super) fn trials_gate_menu(&mut self, s: &mut Session) {
        let week = week_now();
        let day = super::econ::now_day();
        let rec = &self.character.trials;
        let mut opts = Vec::new();
        for k in TrialKind::ALL {
            let best = match rec.best(k) {
                Some(b) if b.rank.is_some() => format!(
                    "best {} {}",
                    b.rank.map_or("-", |r| r.name()),
                    tr::clock(b.secs)
                ),
                _ => "not cleared yet".to_owned(),
            };
            let done = if rec.cleared_today(k, day) {
                ", done today"
            } else {
                ""
            };
            opts.push((
                format!("Open: {} ({best}{done})", k.name()),
                MenuOpt::TrialOpen(k.num(), 0),
            ));
        }
        let (fk, fm) = tr::featured(week);
        let bonus = if rec.featured_week == Some(week) {
            "bonus claimed".to_owned()
        } else {
            format!("+{} seals", tr::FEATURED_SEALS)
        };
        opts.push((
            format!("Featured: {} + {} ({bonus})", fk.name(), fm.name()),
            MenuOpt::TrialOpen(fk.num(), fm.bit()),
        ));
        for (label, zone, who) in Self::trials_open_runs(s) {
            opts.push((label, MenuOpt::Ally(zone, who)));
        }
        opts.push((
            format!("Trial shop ({} seals)", rec.seals),
            MenuOpt::TrialShop,
        ));
        godot_print!(
            "[trial] board: seals={} featured={} + {} bests=[{}]",
            rec.seals,
            fk.name(),
            fm.name(),
            TrialKind::ALL
                .iter()
                .filter_map(|k| rec.best(*k).map(|b| format!(
                    "{}:{}/{}",
                    k.key(),
                    b.score,
                    b.clears
                )))
                .collect::<Vec<_>>()
                .join(", ")
        );
        self.show_list_menu(s, "The Trial Gate - Lantern Trials", opts, 0);
    }

    /// Trials a party member is in, as "Join Ann: Gloam Crossing (waiting, 2 inside)".
    fn trials_open_runs(s: &Session) -> Vec<(String, String, PlayerId)> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for m in s.zone.party.values() {
            if Some(m.id) == s.my_id || !tr::is_trial(&m.zone) || !seen.insert(m.zone.clone()) {
                continue;
            }
            let Some(r) = RunId::parse(&m.zone) else {
                continue;
            };
            let inside = s.zone.party.values().filter(|p| p.zone == m.zone).count();
            let phase = match s.trials.notices.get(&m.zone).map(|n| n.1) {
                Some(Phase::Lobby) => "waiting",
                Some(Phase::Countdown) => "starting",
                Some(Phase::Running) => "running",
                Some(Phase::Done) => "done",
                None => "open",
            };
            out.push((
                format!(
                    "Join {}: {} ({phase}, {inside} inside)",
                    m.name,
                    r.kind.name()
                ),
                m.zone.clone(),
                m.id,
            ));
        }
        out
    }

    /// Opens a new run of `kind` (with `mods`) and walks in.
    pub(super) fn trials_open(&mut self, s: &mut Session, kind: u8, mods: u16) {
        let Some(kind) = TrialKind::from_num(kind) else {
            return;
        };
        // A fresh id for every run (the second, who opens it, how many this session): a run's
        // zone is never one an earlier run left behind (the relay remembers zones for an hour).
        s.trials.opened_runs = s.trials.opened_runs.wrapping_add(1);
        let now = super::econ::server_now();
        let seed = (now as u32)
            ^ s.my_id.map_or(0, |p| p.0).wrapping_mul(0x9e37_79b9)
            ^ s.trials.opened_runs.wrapping_mul(0x85eb_ca6b)
            ^ u32::from(kind.num()) << 28
            ^ std::process::id().rotate_left(13);
        let run = (crate::logic::enemy_ai::defs::mix(seed) & 0xffff) as u16;
        let r = RunId::new(kind, run, self.character.combat_level(), mods);
        godot_print!("[trial] opened {} ({})", r.zone_id(), r.title());
        audio::play(crate::logic::audio::ev::WAYPOINT_TRAVEL);
        s.toast(format!("{} opened. Ring the bell to begin", r.title()));
        self.start_travel(s, &r.zone_id(), Arrival::Spawn);
    }

    /// Up at a trial room's bell.
    pub(super) fn trials_bell_menu(&mut self, s: &mut Session) {
        let Some(room) = s.trials.room else {
            return;
        };
        let Some(run) = s.trials.run.clone() else {
            return;
        };
        let here = s.remotes.len() + 1;
        let mut opts = Vec::new();
        match run.phase {
            Phase::Lobby => {
                opts.push((
                    format!("Begin the trial ({here} here; others can join later)"),
                    MenuOpt::TrialBegin,
                ));
                opts.push((room.kind.blurb().to_owned(), MenuOpt::Info));
            }
            Phase::Countdown => opts.push(("The trial is starting...".to_owned(), MenuOpt::Info)),
            Phase::Running => {
                opts.push((format!("Running: {}", tr::clock(run.secs)), MenuOpt::Info))
            }
            Phase::Done => {
                if s.trials.last_results.is_some() {
                    opts.push(("Show the results again".to_owned(), MenuOpt::TrialResults));
                }
            }
        }
        opts.push((
            "Leave the trial (back to Lanternrest)".to_owned(),
            MenuOpt::TrialLeave,
        ));
        self.show_list_menu(s, &room.title(), opts, 0);
    }

    /// Rings the bell: the authority starts the countdown.
    pub(super) fn trials_begin(&mut self, s: &mut Session) {
        self.trials_request(s, Act::Begin, 0);
    }

    pub(super) fn trials_leave(&mut self, s: &mut Session) {
        // A bearer leaving sets the lantern down first.
        if s.trials.carrying(s.my_id) {
            self.trials_request(s, Act::Drop, 0);
        }
        godot_print!("[trial] leaving");
        let hub = s.zone.world.start.clone();
        let at = s
            .zone
            .world
            .zone(&hub)
            .and_then(|z| {
                z.objects
                    .iter()
                    .find(|o| o.kind == crate::logic::zone::ObjKind::TrialGate)
                    .map(|o| o.feet() + V2::new(-20.0, 0.0))
            })
            .map_or(Arrival::Spawn, Arrival::Pos);
        self.start_travel(s, &hub, at);
    }

    /// The trial shop: cosmetics bought with seals.
    pub(super) fn trials_shop(&mut self, s: &mut Session, sel: usize) {
        let seals = self.character.trials.seals;
        let mut opts = Vec::new();
        let acct = self.account().clone();
        for e in crate::logic::cosmetic_catalog::trial_stock() {
            let owned = acct.cosmetics.contains(&e.key);
            let label = if owned {
                format!("{} ({}) - owned", e.name, e.what)
            } else {
                format!("{} ({}) - {} seals", e.name, e.what, e.price)
            };
            opts.push((
                label,
                if owned {
                    MenuOpt::Info
                } else {
                    MenuOpt::TrialBuy(e.key.clone())
                },
            ));
        }
        if opts.is_empty() {
            opts.push(("Nothing for sale".to_owned(), MenuOpt::Info));
        }
        self.show_list_menu(s, &format!("Trial shop - {seals} seals"), opts, sel);
    }

    pub(super) fn trials_buy(&mut self, s: &mut Session, key: &str) {
        let stock = crate::logic::cosmetic_catalog::trial_stock();
        let Some(i) = stock.iter().position(|e| e.key == key) else {
            return;
        };
        let e = &stock[i];
        if self.account().cosmetics.contains(&e.key) {
            return;
        }
        let bought = self.with_account(|c, a| {
            c.trials.spend(e.price) && crate::logic::cosmetic_catalog::grant_key(a, &e.key)
        });
        if let Err(e) = bought {
            s.toast(e);
        } else if bought == Ok(false) {
            s.toast(format!(
                "{} needs {} seals (you have {})",
                e.name, e.price, self.character.trials.seals
            ));
            audio::play(crate::logic::audio::ev::UI_LOCKED);
        } else {
            self.save_both();
            godot_print!("[trial] bought {} for {} seals", e.key, e.price);
            s.toast(format!("Unlocked: {} (see the dressing room)", e.name));
            audio::play_untold(crate::logic::audio::ev::EVENT_FANFARE, None);
        }
        self.trials_shop(s, i);
    }

    // -----------------------------------------------------------------------------------------
    // Requests and events
    // -----------------------------------------------------------------------------------------

    /// Asks the authority (or does it, as the authority).
    pub(super) fn trials_request(&mut self, s: &mut Session, act: Act, arg: u32) {
        let pos = s.player.bind().feet();
        let me = s.me();
        if s.is_authority() {
            self.trials_apply(s, me, act, arg, pos);
        } else {
            s.send(ClientMsg::Event(GameEvent::TrialAct {
                act: act.num(),
                arg,
                pos: pos.arr(),
            }));
            s.trials.pending = Some((act, arg, RETRY));
        }
    }

    /// The authority applies a request from `who`.
    fn trials_apply(&mut self, s: &mut Session, who: PlayerId, act: Act, arg: u32, pos: V2) {
        let altar = s.trials.altar;
        let Some(run) = &mut s.trials.run else {
            return;
        };
        let name = if Some(who) == s.my_id || s.net.is_none() {
            "me".to_owned()
        } else {
            format!("#{}", who.0)
        };
        let changed = match act {
            Act::Begin => {
                let ok = run.begin();
                if ok {
                    godot_print!("[trial] bell rung by {name}: countdown");
                    audio::play_at(crate::logic::audio::ev::TRIAL_BELL, pos);
                }
                ok
            }
            _ => match run.lantern_act(who, act, arg, pos, altar) {
                LanternEvent::Taken(_) => {
                    godot_print!("[trial] lantern taken by {name}");
                    audio::play_at(crate::logic::audio::ev::TRIAL_LANTERN, pos);
                    true
                }
                LanternEvent::Dropped => {
                    godot_print!(
                        "[trial] lantern set down by {name} at ({:.0},{:.0}) flame {}",
                        pos.x,
                        pos.y,
                        run.flame
                    );
                    true
                }
                LanternEvent::Dimmed(f) => {
                    godot_print!("[trial] the bearer was hit: flame {f}");
                    true
                }
                LanternEvent::Delivered => {
                    godot_print!("[trial] lantern delivered by {name}");
                    audio::play_at(crate::logic::audio::ev::TRIAL_LANTERN, pos);
                    true
                }
                LanternEvent::Refused => false,
            },
        };
        if changed {
            Self::trials_send_state(s);
        }
    }

    fn trials_send_state(s: &mut Session) {
        s.trials.state_t = 0.0;
        if let Some(run) = &s.trials.run {
            s.send(ClientMsg::Event(GameEvent::TrialState(run.to_snap())));
        }
    }

    fn trials_send_notice(s: &mut Session) {
        let (Some(room), Some(run)) = (s.trials.room, &s.trials.run) else {
            return;
        };
        s.trials.notice_t = 0.0;
        s.trials.notice_phase = Some(run.phase);
        let players = (s.remotes.len() + 1).min(255) as u8;
        s.send(ClientMsg::Event(GameEvent::TrialNotice {
            zone: room.zone_id(),
            kind: room.kind.num(),
            phase: run.phase.num(),
            players,
        }));
    }

    /// Every trial event (`TrialState`, `TrialAct`, `TrialNotice`).
    pub(super) fn trials_handle_event(&mut self, s: &mut Session, from: PlayerId, ev: GameEvent) {
        match ev {
            GameEvent::TrialState(snap) => self.trials_on_state(s, from, &snap),
            GameEvent::TrialAct { act, arg, pos } => {
                if s.is_authority()
                    && let Some(act) = Act::from_num(act)
                {
                    self.trials_apply(s, from, act, arg, V2::from_arr(pos));
                }
            }
            GameEvent::TrialNotice {
                zone,
                kind,
                phase,
                players,
            } => {
                let Some(kind) = TrialKind::from_num(kind) else {
                    return;
                };
                let phase = Phase::from_num(phase);
                if s.trials.notices.len() >= MAX_NOTICES && !s.trials.notices.contains_key(&zone) {
                    return;
                }
                let old = s
                    .trials
                    .notices
                    .insert(zone.clone(), (kind, phase, players));
                if old.is_none_or(|o| o.1 != phase) {
                    godot_print!(
                        "[trial] notice from #{}: {zone} {} {phase:?} players={players}",
                        from.0,
                        kind.name()
                    );
                    let here = s.zone.zone_id == zone;
                    if !here && phase == Phase::Lobby {
                        let who = s.remote_name_any(from);
                        s.toast(format!(
                            "{who} opened the {}: join at the Trial Gate in Lanternrest",
                            kind.name()
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    fn trials_on_state(&mut self, s: &mut Session, from: PlayerId, snap: &TrialSnap) {
        let Some(heard) = Run::from_snap(snap) else {
            return;
        };
        let Some(run) = &mut s.trials.run else {
            return;
        };
        if s.trials.room.is_none_or(|r| r.kind != heard.kind) {
            return;
        }
        let first = !s.trials.synced;
        if !run.believes(&heard, first, Some(from) == s.authority) {
            return;
        }
        s.trials.synced = true;
        let before = run.phase;
        let was = run.clone();
        run.merge(&heard);
        // (Counted on from there, should we run it one day.)
        s.trials.falls = s.trials.falls.max(run.falls);
        // The authority plays these where it applies them; everyone else hears them from the
        // state (bell, lantern taken / delivered, a tether felled).
        if !first {
            use crate::logic::audio::ev;
            let bell = tr::bell(s.zone.zone()).unwrap_or(run.item);
            if was.phase == Phase::Lobby && run.phase == Phase::Countdown {
                audio::play_at(ev::TRIAL_BELL, bell);
            }
            if was.carrier.is_none() && run.carrier.is_some()
                || run.open & 1 != 0 && was.open & 1 == 0 && run.kind == TrialKind::Lantern
            {
                audio::play_at(ev::TRIAL_LANTERN, run.item);
            }
            let cleared = if run.stage == was.stage {
                run.open & !was.open & !tr::SUMMONED != 0
            } else {
                // (The wave's last tether: the next wave started at once.)
                was.stage > 0
            };
            if run.kind == TrialKind::Linked && cleared {
                audio::play(ev::TRIAL_TETHER_SNAP);
            }
        }
        if first {
            godot_print!(
                "[trial] state from #{}: phase {:?} t={:.1} carrier={:?} open={:#x} falls={}",
                from.0,
                run.phase,
                run.secs,
                run.carrier.map(|p| p.0),
                run.open,
                run.falls
            );
        }
        if before != run.phase {
            godot_print!("[trial] phase {:?} (heard)", run.phase);
        }
    }

    /// Someone entered our zone: the authority shares the run at once.
    pub(super) fn trials_on_player_joined(&mut self, s: &mut Session) {
        if s.is_authority() && s.trials.room.is_some() {
            Self::trials_send_state(s);
        }
    }

    /// Someone else runs the zone now: they hear how the run stands, in case they came too late
    /// to know and would start it afresh.
    pub(super) fn trials_on_new_authority(&mut self, s: &mut Session) {
        if s.trials.room.is_some() && s.trials.synced {
            Self::trials_send_state(s);
        }
    }

    /// The world roster changed: the authority repeats its notice (late hub arrivals).
    pub(super) fn trials_on_party(&mut self, s: &mut Session) {
        if s.is_authority() && s.trials.room.is_some() && s.net.is_some() {
            Self::trials_send_notice(s);
        }
        // Forget notices of runs nobody is in any more.
        let zones: BTreeSet<String> = s.zone.party.values().map(|m| m.zone.clone()).collect();
        s.trials.notices.retain(|z, _| zones.contains(z));
    }

    /// Every event in the zone: falls of others.
    pub(super) fn trials_observe(&mut self, s: &mut Session, from: PlayerId, ev: &GameEvent) {
        if s.trials.room.is_none() {
            return;
        }
        let running = s
            .trials
            .run
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Running);
        match ev {
            GameEvent::PlayerDowned { .. } | GameEvent::PlayerDied => {
                if s.trials.down.insert(from) && running {
                    s.trials.falls = s.trials.falls.saturating_add(1);
                    godot_print!("[trial] #{} fell (falls {})", from.0, s.trials.falls);
                }
            }
            GameEvent::PlayerRevived { .. } | GameEvent::PlayerRespawned => {
                s.trials.down.remove(&from);
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------------------------

    /// The bearer can't attack or dash (abilities: `kit_input`).
    pub(super) fn trials_input(&mut self, s: &mut Session, mut input: MoveInput) -> MoveInput {
        if s.trials.carrying(s.my_id) {
            if s.trials.bot.on {
                // The test bot walks the lantern by steps (`trials_bot`), never back to a fight.
                return MoveInput::default();
            }
            input.attack_pressed = false;
            input.attack_held = false;
            input.aim = false;
            input.stick = None;
            input.dash_pressed = false;
        }
        input
    }

    /// The bearer casts nothing.
    pub(super) fn trials_blocks_casts(s: &Session) -> bool {
        s.trials.carrying(s.my_id)
    }

    /// Interaction candidates: the lantern (take / set down / deliver).
    pub(super) fn trials_candidates(
        &self,
        s: &Session,
        feet: V2,
        out: &mut Vec<crate::logic::interact::Candidate>,
    ) {
        use crate::logic::interact::{Candidate, Source};
        let Some(run) = &s.trials.run else {
            return;
        };
        if run.kind != TrialKind::Lantern || run.phase != Phase::Running {
            return;
        }
        if s.trials.carrying(s.my_id) {
            // Up anywhere: set it down (or on the altar when close).
            out.push(Candidate::new(Source::Trial, 0, feet, 80.0).vertical(64.0, 64.0));
        } else if run.carrier.is_none() {
            let c =
                Candidate::new(Source::Trial, 1, run.item, tr::LANTERN_REACH).vertical(24.0, 8.0);
            if c.in_reach(feet) {
                out.push(c);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The tick
    // -----------------------------------------------------------------------------------------

    pub(super) fn trials_tick(&mut self, s: &mut Session, dt: f32) {
        // (The UI tour shows a made-up tracker and results: leave them be.)
        if super::ui_tour::fake(|f| f.trial) {
            return;
        }
        self.trials_hub_bot(s, dt);
        let Some(room) = s.trials.room else {
            self.trials_draw_tracker(s, None);
            self.trials_results_tick(s, dt);
            return;
        };
        if s.zone.fade_active() {
            return;
        }
        // Who is where (a bearer who vanishes drops the lantern where last seen).
        let me = s.me();
        let my_feet = s.player.bind().feet();
        s.trials.last_seen.insert(me, my_feet);
        for (id, r) in &s.remotes {
            let r = r.bind();
            if r.has_state() {
                s.trials.last_seen.insert(*id, r.feet());
            }
        }
        // Our own falls, and the bearer's hits.
        let (alive, hp) = {
            let p = s.player.bind();
            (p.alive() && !p.downed && s.combat.vitals.is_alive(), p.hp)
        };
        let running = s
            .trials
            .run
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Running);
        if s.trials.was_up && !alive {
            if running {
                s.trials.falls += 1;
                godot_print!("[trial] I fell (falls {})", s.trials.falls);
            }
            if s.trials.carrying(s.my_id) {
                self.trials_request(s, Act::Drop, 1);
            }
        }
        // One dim per blow: a burn's or poison's ticks and the gloom are not blows (counting
        // every HP loss dimmed the flame four or five times per burning hit, so a carried
        // lantern ended at its floor of 10 in every co-op run: defect 18).
        let blows = s.combat.blows;
        if alive && s.trials.carrying(s.my_id) && blows > s.trials.last_blows && s.trials.was_up {
            self.trials_request(s, Act::BearerHit, 0);
        }
        s.trials.last_blows = blows;
        s.trials.was_up = alive;
        s.trials.last_hp = hp;
        if let Some(run) = &mut s.trials.run {
            run.falls = run.falls.max(s.trials.falls);
        }
        // Present while it runs (paid only with enough of it).
        if running {
            s.trials.present += dt;
            if s.trials.bot.week_turns && WEEK_SHIFT.load(std::sync::atomic::Ordering::Relaxed) == 0
            {
                WEEK_SHIFT.store(1, std::sync::atomic::Ordering::Relaxed);
                godot_print!(
                    "[trial] test: the week turns mid-run (now week {})",
                    week_now()
                );
            }
        }
        // The featured bonus counts in the week the run began.
        if let Some(r) = &s.trials.run {
            s.trials.week.see(r.phase, week_now());
            s.trials.day.see(r.phase, self.challenges_day());
        }
        // Retry a request the authority never answered (it may have left meanwhile).
        if let Some((act, arg, t)) = &mut s.trials.pending {
            *t -= dt;
            let (act, arg, due) = (*act, *arg, *t <= 0.0);
            let done = s.trials.run.as_ref().is_none_or(|r| match act {
                Act::Begin => r.phase != Phase::Lobby,
                Act::Take => r.carrier.is_some(),
                Act::Drop | Act::Deliver => r.carrier != Some(me),
                Act::BearerHit => true,
            });
            if done {
                s.trials.pending = None;
            } else if due {
                godot_print!("[trial] repeating {act:?}");
                self.trials_request(s, act, arg);
            }
        }
        if s.is_authority() {
            self.trials_authority(s, room, dt);
        } else if let Some(run) = &mut s.trials.run {
            // Between states: the clocks run on.
            match run.phase {
                Phase::Running => run.secs += dt,
                Phase::Countdown => run.secs = (run.secs - dt).max(0.0),
                _ => {}
            }
            for t in &mut run.timers {
                *t = (*t - dt).max(0.0);
            }
        }
        self.trials_apply_world(s, dt);
        self.trials_gloom(s, dt);
        self.trials_interact(s);
        self.trials_kinship(s, dt);
        if s.trials
            .run
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Done)
            && !s.trials.finished
        {
            s.trials.finished = true;
            self.trials_finish(s, room);
        }
        self.trials_tracker(s, room);
        self.trials_results_tick(s, dt);
        self.trials_bot(s, room, dt);
        s.trials.log_t += dt;
        let done = s
            .trials
            .run
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Done);
        if s.trials.log_t >= 5.0 && !done {
            s.trials.log_t = 0.0;
            if let Some(r) = &s.trials.run {
                godot_print!(
                    "[trial] status {:?} t={:.1} party={} carrier={:?} flame={} open={:#x} stage={} misses={} falls={} auth={}",
                    r.phase,
                    r.secs,
                    r.party,
                    r.carrier.map(|p| p.0),
                    r.flame,
                    r.open,
                    r.stage,
                    r.misses,
                    r.falls,
                    s.is_authority()
                );
            }
        }
    }

    /// The zone's authority runs the trial.
    fn trials_authority(&mut self, s: &mut Session, room: RunId, dt: f32) {
        let players = s.trials.dev_rules.unwrap_or(s.remotes.len() as u32 + 1);
        let me = s.me();
        let Some(mut run) = s.trials.run.take() else {
            return;
        };
        let before = run.clone();
        run.see_players(players);
        let started = run.tick(dt);
        let mut changed = started;
        if started {
            godot_print!("[trial] started: {} with {players} player(s)", room.title());
            audio::play_untold(crate::logic::audio::ev::EVENT_START, None);
            let main = crate::logic::sounds::Rank::Main;
            crate::nodes::captions::always("the trial begins", None, main);
        }
        match room.kind {
            TrialKind::Lantern => {
                if let Some(c) = run.carrier
                    && c != me
                    && !s.remotes.contains_key(&c)
                {
                    let at = s.trials.last_seen.get(&c).copied().unwrap_or(run.item);
                    if run.bearer_gone(at) {
                        godot_print!(
                            "[trial] the bearer #{} left: lantern dropped at ({:.0},{:.0})",
                            c.0,
                            at.x,
                            at.y
                        );
                        changed = true;
                    }
                }
            }
            TrialKind::Plates => {
                let mut feet: Vec<V2> = Vec::new();
                if s.player.bind().alive() {
                    feet.push(s.player.bind().feet());
                }
                for r in s.remotes.values() {
                    let r = r.bind();
                    if r.has_state() && !r.is_downed() {
                        feet.push(r.feet());
                    }
                }
                let pressed: Vec<bool> = s
                    .trials
                    .plates
                    .iter()
                    .map(|p| feet.iter().any(|f| tr::on_plate(p.pos, *f)))
                    .collect();
                let plates = &s.trials.plates;
                let latch_of = |lock: u8| {
                    tr::plate_latch_for(players, plates.iter().filter(|p| p.lock == lock).count())
                };
                let t = run.plates_tick_with(plates, &pressed, &latch_of, dt);
                for lock in &t.opened {
                    godot_print!("[trial] lock {lock} opened ({players} player(s))");
                    audio::play(crate::logic::audio::ev::TRIAL_LOCK);
                }
                if t.missed > 0 {
                    godot_print!("[trial] a plate's hold ran out (misses {})", run.misses);
                }
                changed |= t.changed;
            }
            TrialKind::Linked => {
                let alive = |e: u32| {
                    s.enemies
                        .get(&coop_protocol::EntityId(e))
                        .is_some_and(|n| n.bind().alive())
                };
                let wave = run.stage;
                let t = run.link_tick(&s.trials.slots, &alive, players, dt);
                if !t.summon.is_empty() {
                    godot_print!(
                        "[trial] wave {}: {} tether(s) of {} ({} foes)",
                        run.stage,
                        tr::link_groups(run.stage, u32::from(run.size)),
                        tr::link_size(u32::from(run.size)),
                        t.summon.len()
                    );
                }
                for e in &t.summon {
                    if let Some(n) = s.enemies.get_mut(&coop_protocol::EntityId(*e)) {
                        let home = n.bind().brain().home;
                        n.bind_mut().activate(home);
                        s.combat.fx.bind_mut().enemy_spawn(home);
                    }
                }
                if !t.summon.is_empty() {
                    audio::play(crate::logic::audio::ev::ENEMY_SPAWNED);
                }
                for e in &t.rise {
                    if let Some(n) = s.enemies.get_mut(&coop_protocol::EntityId(*e)) {
                        let at = n.bind().feet();
                        n.bind_mut().activate(at);
                        s.combat.fx.bind_mut().enemy_spawn(at);
                    }
                }
                if !t.rise.is_empty() {
                    godot_print!(
                        "[trial] a tether's window ran out: {} rose (misses {})",
                        t.rise.len(),
                        run.misses
                    );
                }
                for g in &t.cleared {
                    godot_print!("[trial] tether {g} felled (wave {wave})");
                    audio::play(crate::logic::audio::ev::TRIAL_TETHER_SNAP);
                }
                changed |= t.changed;
            }
        }
        if run.phase == Phase::Done && before.phase != Phase::Done {
            godot_print!(
                "[trial] finished: {} in {:.1}s falls={} bonus={} party={}",
                room.title(),
                run.secs,
                run.falls,
                run.bonus(),
                run.party
            );
        }
        let phase_changed = run.phase != before.phase;
        s.trials.run = Some(run);
        s.trials.synced = true;
        s.trials.state_t += dt;
        if changed || phase_changed || s.trials.state_t >= tr::STATE_EVERY {
            Self::trials_send_state(s);
        }
        s.trials.notice_t += dt;
        let phase = s.trials.run.as_ref().map(|r| r.phase);
        if s.net.is_some() && (s.trials.notice_phase != phase || s.trials.notice_t >= NOTICE_EVERY)
        {
            Self::trials_send_notice(s);
        }
    }

    /// The run's state in the world: gates, the lantern, plates, tethers.
    fn trials_apply_world(&mut self, s: &mut Session, dt: f32) {
        let Some(run) = s.trials.run.clone() else {
            return;
        };
        // Gates: the start gate once it runs, the vault's locks.
        let mut mask = 0u32;
        if run.phase >= Phase::Running {
            mask |= 1;
        }
        if run.kind == TrialKind::Plates {
            mask |= run.open & 0xfffe;
        }
        if mask != s.trials.gates
            && let Some(p) = &mut s.zone.props
        {
            // (A gate may have opened a moment ago already, from the shared prop state.)
            if p.set_trial_gates(mask) {
                audio::play(crate::logic::audio::ev::TRIAL_LOCK);
            }
            godot_print!(
                "[trial] gates open {mask:#x}, {} shut",
                p.trial_gates_shut()
            );
        }
        s.trials.gates = mask;
        // Where the bearer is, if anyone carries it.
        let bearer = run.carrier.and_then(|c| {
            if Some(c) == s.my_id || (s.net.is_none() && c == PlayerId(0)) {
                Some(s.player.bind().feet())
            } else {
                s.remotes.get(&c).map(|r| r.bind().feet())
            }
        });
        let Some(v) = &mut s.trials.visuals else {
            return;
        };
        if !v.root.is_instance_valid() {
            s.trials.visuals = None;
            return;
        }
        if let Some((node, sp)) = &mut v.lantern {
            let at = match bearer {
                // Held up beside the bearer's head.
                Some(p) => p + V2::new(7.0, -22.0),
                None => run.item,
            };
            node.set_position(gv(at));
            node.set_visible(run.open & 1 == 0 || run.kind != TrialKind::Lantern);
            sp.play(if run.carrier.is_some() { "held" } else { "lit" });
            sp.advance(dt);
        }
        if let Some((_, sp)) = &mut v.altar {
            sp.play(if run.open & 1 != 0 { "lit" } else { "idle" });
            sp.advance(dt);
        }
        // Plates: held / open / off, and the latch running down.
        let players = s.remotes.len() as u32 + 1;
        for (i, (_, sp, latch)) in v.plates.iter_mut().enumerate() {
            let lock = s.trials.plates.get(i).map_or(0, |p| p.lock);
            let n = s.trials.plates.iter().filter(|p| p.lock == lock).count();
            let latch_max = tr::plate_latch_for(players, n).max(0.1);
            let open = run.open & (1 << lock) != 0;
            let t = run.timers.get(i).copied().unwrap_or(0.0);
            if let Some(sp) = sp {
                sp.play(if open {
                    "open"
                } else if t > 0.0 {
                    "held"
                } else {
                    "off"
                });
                sp.advance(dt);
            }
            if let Some(l) = latch {
                l.sprite.set_visible(t > 0.0);
                l.set_step((8.0 * t / latch_max).ceil() as u32);
            }
        }
        // Tethers: a line through the standing members of each tether not yet felled.
        if run.kind == TrialKind::Linked {
            let tethers = if run.open & tr::SUMMONED != 0 {
                tr::wave_tethers(&s.trials.slots, run.stage, u32::from(run.size))
            } else {
                Vec::new()
            };
            for (g, line) in v.tethers.iter_mut().enumerate() {
                let pts: Vec<Vector2> = tethers
                    .get(g)
                    .filter(|_| run.open & (1 << g) == 0)
                    .map(|m| {
                        m.iter()
                            .filter_map(|e| s.enemies.get(&coop_protocol::EntityId(*e)))
                            .filter(|n| n.bind().alive())
                            .map(|n| gv(n.bind().center()))
                            .collect()
                    })
                    .unwrap_or_default();
                let urgent = run.timers.get(g).copied().unwrap_or(0.0) > 0.0;
                line.bind_mut().set_line(pts, urgent, dt);
            }
        }
    }

    /// The gloom (lantern trial): outside the light, HP drains after a grace.
    fn trials_gloom(&mut self, s: &mut Session, dt: f32) {
        let Some(run) = &s.trials.run else {
            return;
        };
        if run.kind != TrialKind::Lantern || run.phase != Phase::Running {
            s.trials.gloom_t = 0.0;
            return;
        }
        let feet = s.player.bind().feet();
        let z = s.zone.zone();
        if tr::in_antechamber(z, feet) || !s.player.bind().alive() {
            s.trials.gloom_t = 0.0;
            return;
        }
        let light = Self::trials_light(s);
        let r = tr::light_radius(run.flame);
        if (feet - light).length() <= r {
            if s.trials.gloom_t > 0.0 {
                s.trials.gloom_t = 0.0;
            }
            return;
        }
        s.trials.gloom_t += dt;
        // (Each player's own grace: the option stretches it like their other windows.)
        if s.trials.gloom_t < tr::GLOOM_GRACE * crate::nodes::prefs::timing() {
            return;
        }
        if crate::nodes::prefs::hazards() <= 0.0 {
            // (A bite that takes nothing would still throw the player about every second.)
            return;
        }
        s.trials.gloom_tick += dt;
        if s.trials.gloom_tick >= 1.0 {
            s.trials.gloom_tick = 0.0;
            let max = s.player.bind().max_hp;
            let dmg = ((max as f32 * tr::GLOOM_PCT / 100.0).round() as i32).max(1);
            godot_print!("[trial] the gloom bites ({dmg})");
            self.combat_damage_player_knock(s, dmg, feet.x, None, 0.0);
        }
    }

    /// Where the lantern's light is now.
    pub(super) fn trials_light(s: &Session) -> V2 {
        let Some(run) = &s.trials.run else {
            return V2::ZERO;
        };
        let bearer = run.carrier.and_then(|c| {
            if s.trials.carrying(s.my_id) {
                Some(s.player.bind().feet())
            } else {
                s.remotes.get(&c).map(|r| r.bind().feet())
            }
        });
        run.light_at(bearer)
    }

    /// Lights of the trial (the lantern, the lit altar) and whether the gloom darkens the room.
    pub(super) fn trials_lights(s: &Session) -> (Vec<crate::nodes::lighting::Source>, bool) {
        use crate::nodes::lighting::{LightSize, Source};
        let mut l = Vec::new();
        let Some(run) = &s.trials.run else {
            return (l, false);
        };
        if run.kind != TrialKind::Lantern {
            return (l, false);
        }
        let at = Self::trials_light(s) + V2::new(0.0, -14.0);
        let warm = Color::from_rgba(1.0, 0.82, 0.5, 1.0);
        l.push(
            Source::new(
                gv(at),
                warm,
                0.6 + f32::from(run.flame) / 160.0,
                LightSize::Large,
            )
            .flicker(0.05)
            .tier(0)
            .halo(0.35),
        );
        if run.open & 1 != 0 {
            l.push(
                Source::new(
                    gv(s.trials.altar + V2::new(0.0, -20.0)),
                    warm,
                    1.2,
                    LightSize::Large,
                )
                .tier(0)
                .halo(0.4),
            );
        }
        (l, run.phase == Phase::Running && run.open & 1 == 0)
    }

    /// Up on the lantern (the arbiter picked it).
    fn trials_interact(&mut self, s: &mut Session) {
        use crate::logic::interact::Source;
        let Some(i) = s.interact.of(Source::Trial) else {
            return;
        };
        let feet = s.player.bind().feet();
        let at_altar = (feet - s.trials.altar).length() <= tr::LANTERN_REACH * 3.0;
        s.zone.prompt = Some(match (i, at_altar) {
            (0, true) => "Up: set the lantern on the altar",
            (0, false) => "Up: set the lantern down",
            _ => "Up: take the lantern (you can't fight while carrying it)",
        });
        if !s.interact.pressed_on(Source::Trial, i) {
            return;
        }
        match (i, at_altar) {
            (0, true) => self.trials_request(s, Act::Deliver, 0),
            (0, false) => self.trials_request(s, Act::Drop, 0),
            _ => self.trials_request(s, Act::Take, 0),
        }
    }

    /// Kinship for co-op moments (never solo): a lock opened while we held one of its plates,
    /// a tether felled that we hit, escorting the lantern with friends in its light.
    fn trials_kinship(&mut self, s: &mut Session, dt: f32) {
        let friends = s.net.is_some() && !s.remotes.is_empty();
        let Some(run) = s.trials.run.clone() else {
            return;
        };
        if run.phase != Phase::Running && run.phase != Phase::Done {
            return;
        }
        let feet = s.player.bind().feet();
        let kin = crate::logic::skills::xp::ids::KINSHIP;
        match run.kind {
            TrialKind::Plates => {
                for v in s.trials.my_plates.values_mut() {
                    *v += dt;
                }
                let mut on = None;
                for (i, p) in s.trials.plates.iter().enumerate() {
                    if tr::on_plate(p.pos, feet) && run.open & (1 << p.lock) == 0 {
                        s.trials.my_plates.insert(p.lock, 0.0);
                        on = Some(i);
                    }
                }
                // Stepping onto a plate: its click (each client for its own feet).
                if on.is_some() && on != s.trials.standing_plate {
                    let at = s.trials.plates[on.unwrap_or(0)].pos;
                    audio::play_at(crate::logic::audio::ev::TRIAL_PLATE, at);
                }
                s.trials.standing_plate = on;
                let opened: Vec<u8> = s
                    .trials
                    .my_plates
                    .iter()
                    .filter(|(lock, t)| run.open & (1 << **lock) != 0 && **t < 4.0)
                    .map(|(l, _)| *l)
                    .collect();
                for lock in opened {
                    s.trials.my_plates.insert(lock, f32::INFINITY);
                    if friends {
                        godot_print!("[trial] kinship: lock {lock} opened together");
                        self.skills_flat(s, kin, KINSHIP_LOCK);
                    }
                }
            }
            TrialKind::Lantern => {
                if !friends || run.phase != Phase::Running {
                    return;
                }
                let light = Self::trials_light(s);
                let r = tr::light_radius(run.flame);
                let with_me = s
                    .remotes
                    .values()
                    .filter(|p| (p.bind().feet() - light).length() <= r)
                    .count();
                if (feet - light).length() <= r && with_me > 0 && run.carrier.is_some() {
                    s.trials.escort_t += dt;
                    if s.trials.escort_t >= 10.0 {
                        s.trials.escort_t = 0.0;
                        godot_print!("[trial] kinship: escorting the lantern");
                        self.skills_flat(s, kin, KINSHIP_ESCORT);
                    }
                }
            }
            TrialKind::Linked => {}
        }
    }

    /// A kill in the zone (every client): a tether felled together trains Kinship.
    pub(super) fn trials_on_kill(&mut self, s: &mut Session, eid: coop_protocol::EntityId) {
        let Some(run) = &s.trials.run else {
            return;
        };
        if run.kind != TrialKind::Linked || s.net.is_none() || s.remotes.is_empty() {
            return;
        }
        let (mine, others) = s.skills.trainer.touched(eid.0);
        let tethered = s.trials.slots.iter().flatten().any(|e| *e == eid.0);
        if tethered && mine && others {
            godot_print!("[trial] kinship: a tether foe felled together");
            self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, KINSHIP_TETHER);
        }
    }

    // -----------------------------------------------------------------------------------------
    // The end: score, records, rewards, results
    // -----------------------------------------------------------------------------------------

    fn trials_finish(&mut self, s: &mut Session, room: RunId) {
        let Some(run) = s.trials.run.clone() else {
            return;
        };
        let mut o: Outcome = run.outcome();
        if !s.is_authority() {
            o.secs = tr::told_secs(o.secs, s.trials.present);
        }
        let believable = s.is_authority() || o.secs >= tr::SHORTEST;
        let need = tr::MIN_PRESENT.min(run.secs * 0.5);
        let mut lines: Vec<(String, Color)> = vec![(
            format!("{} cleared!  {}", room.title(), o.rank().name()),
            theme::COL_ACCENT,
        )];
        lines.push((
            format!(
                "Time {}   Falls {}   {} {}%   {} player{}",
                tr::clock(o.secs),
                o.falls,
                room.kind.bonus_name(),
                o.bonus,
                o.party,
                if o.party == 1 { "" } else { "s" }
            ),
            theme::text(),
        ));
        godot_print!(
            "[trial] result {} rank={} score={} time={:.1} falls={} bonus={} party={} present={:.0}s",
            room.zone_id(),
            o.rank().name(),
            o.score(),
            o.secs,
            o.falls,
            o.bonus,
            o.party,
            s.trials.present
        );
        if !believable || s.trials.present + 0.5 < need {
            lines.push((
                format!(
                    "Score {} (you came in at the very end: no reward)",
                    o.score()
                ),
                theme::dim(),
            ));
        } else {
            let day = super::econ::now_day();
            let week = s.trials.week.see(Phase::Done, week_now());
            godot_print!("[trial] counted in week {week} (now {})", week_now());
            match self.character.trials.record(&room, &o, day, week) {
                None => {
                    godot_print!("[trial] run {} already paid", room.zone_id());
                    lines.push((
                        format!("Score {} (this run was already paid)", o.score()),
                        theme::dim(),
                    ));
                }
                Some(rec) => {
                    if o.falls == 0 {
                        notes::add("surefooted", 1);
                    }
                    let clear = crate::logic::challenges::Deed::Trial {
                        trial: room.kind.key().to_owned(),
                        began: s.trials.day.see(Phase::Done, self.challenges_day()),
                        featured: room.is_featured(week).then_some(week),
                    };
                    self.challenges_deed(s, &clear);
                    let at = s.player.bind().feet();
                    self.named_try(s, crate::logic::named::source::Source::Trials, 1, at);
                    let r = rec.reward;
                    let best = self.character.trials.best(room.kind).map_or(0, |b| b.score);
                    lines.push((
                        if rec.new_best {
                            format!("Score {}  (new personal best!)", rec.score)
                        } else {
                            format!("Score {}  (best {best})", rec.score)
                        },
                        theme::text(),
                    ));
                    self.character.earn(r.coins);
                    let allies = s.net.is_some() && o.party > 1;
                    if r.xp > 0 {
                        let main = if allies { r.xp / 2 } else { r.xp };
                        match self.weapon_skill_id() {
                            Some(sk) => self.skills_flat(s, &sk, main as f32),
                            None => self.skills_flat(
                                s,
                                crate::logic::skills::xp::ids::WAYFARING,
                                main as f32,
                            ),
                        }
                        if allies {
                            self.skills_flat(
                                s,
                                crate::logic::skills::xp::ids::KINSHIP,
                                (r.xp / 2) as f32,
                            );
                        }
                    }
                    let feet = s.player.bind().feet();
                    for _ in 0..r.loot_rolls {
                        self.on_kill_loot(s, feet, None, room.level, true);
                    }
                    let mut pay = format!("+{} seals", r.seals);
                    if r.coins > 0 {
                        pay.push_str(&format!("   +{} coins", r.coins));
                    }
                    if r.xp > 0 {
                        pay.push_str(&format!("   +{} XP", r.xp));
                    }
                    if r.loot_rolls > 0 {
                        pay.push_str(&format!("   {} trial cache", r.loot_rolls));
                    }
                    lines.push((pay, theme::COL_ACCENT));
                    let why = match (r.first_today, r.featured) {
                        (true, true) => "First clear today, and this week's featured trial!",
                        (true, false) => "First clear of this trial today: full rewards",
                        (false, true) => "This week's featured trial: bonus seals",
                        (false, false) => "Cleared again today: seals only",
                    };
                    lines.push((why.to_owned(), theme::dim()));
                    godot_print!(
                        "[trial] reward seals={} coins={} xp={} loot={} first_today={} featured={} new_best={} total_seals={}",
                        r.seals,
                        r.coins,
                        r.xp,
                        r.loot_rolls,
                        r.first_today,
                        r.featured,
                        rec.new_best,
                        self.character.trials.seals
                    );
                    if allies {
                        s.quests.push(crate::logic::quests::QuestEvent::WorldEvent {
                            kind: "trial".to_owned(),
                            allies,
                            done: true,
                        });
                    }
                }
            }
            self.sync_character(s);
            self.save_character_now();
        }
        audio::play_untold(crate::logic::audio::ev::EVENT_FANFARE, None);
        let main = crate::logic::sounds::Rank::Main;
        crate::nodes::captions::always("fanfare: the trial is won", None, main);
        s.trials.last_results = Some(lines.clone());
        Self::trials_results_show(s, &lines);
    }

    fn trials_results_show(s: &mut Session, lines: &[(String, Color)]) {
        s.trials.close_results();
        let mut root = Control::new_alloc();
        root.set_anchors_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("ToastPanel");
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        let mut all: Vec<(String, Color)> = lines.to_vec();
        all.push((
            format!(
                "{}   Bell: leave",
                super::coop::hint_line(&[("confirm", "close")])
            ),
            theme::dim(),
        ));
        for (text, color) in &all {
            let mut l = Label::new_alloc();
            l.set_text(text);
            l.add_theme_font_size_override("font_size", theme::FONT);
            l.add_theme_color_override("font_color", *color);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(296.0, 0.0));
            col.add_child(&l);
        }
        panel.add_child(&col);
        // The world events' size and place: clear of the feed (bottom left) and the quick bar.
        panel.set_custom_minimum_size(Vector2::new(312.0, 0.0));
        root.add_child(&panel);
        s.trials.layer.add_child(&root);
        panel.reset_size();
        let size = panel.get_size();
        panel.set_position(Vector2::new(
            ((640.0 - size.x) / 2.0).round(),
            // Above the interaction prompt (bottom centre).
            (286.0 - size.y).min(206.0).round(),
        ));
        s.trials.results = Some((root, crate::nodes::notices::secs(RESULTS_SECS)));
    }

    /// Re-shows the last results (the bell's menu).
    pub(super) fn trials_results_again(&mut self, s: &mut Session) {
        if let Some(lines) = s.trials.last_results.clone() {
            Self::trials_results_show(s, &lines);
        }
    }

    /// Test hook (UI tour): a running Twinlock Vault's tracker.
    pub(super) fn trials_tour_tracker(&mut self, s: &mut Session) {
        let view = (
            "Twinlock Vault - Sharp Teeth  3:12".to_owned(),
            "Locks open 2/4".to_owned(),
            Some(0.5),
            "Lock 3: 1/2 plates held".to_owned(),
        );
        self.trials_draw_tracker(s, Some(view));
    }

    /// Test hook (UI tour): a trial room's bell, as in its antechamber.
    pub(super) fn trials_tour_bell(&mut self, s: &mut Session) {
        let (room, run) = (s.trials.room, s.trials.run.clone());
        s.trials.room = Some(RunId::new(TrialKind::Lantern, 1, 12, 0));
        s.trials.run = Some(Run::new(TrialKind::Lantern, V2::ZERO));
        self.trials_bell_menu(s);
        s.trials.room = room;
        s.trials.run = run;
    }

    /// Test hook (UI tour): no made-up tracker or results left on screen.
    pub(super) fn trials_tour_clear(&mut self, s: &mut Session) {
        s.trials.close_results();
        if s.trials.room.is_none() {
            self.trials_draw_tracker(s, None);
        }
    }

    /// Test hook (UI tour): a sample results panel.
    pub(super) fn trials_results_sample(s: &mut Session) {
        let lines = vec![
            (
                "Twinlock Vault - Sharp Teeth cleared!  Gold".to_owned(),
                theme::COL_ACCENT,
            ),
            (
                "Time 4:38   Falls 1   Locks in step 88%   4 players".to_owned(),
                theme::text(),
            ),
            ("Score 880  (new personal best!)".to_owned(), theme::text()),
            (
                "+26 seals   +260 coins   +540 XP   3 trial cache".to_owned(),
                theme::COL_ACCENT,
            ),
            (
                "First clear today, and this week's featured trial!".to_owned(),
                theme::dim(),
            ),
        ];
        Self::trials_results_show(s, &lines);
    }

    fn trials_results_tick(&mut self, s: &mut Session, dt: f32) {
        let Some((_, t)) = &mut s.trials.results else {
            return;
        };
        *t -= dt;
        let i = godot::classes::Input::singleton();
        let close = *t <= 0.0
            || i.is_action_just_pressed("ui_accept")
            || i.is_action_just_pressed("ui_cancel");
        if close {
            s.trials.close_results();
        }
    }

    // -----------------------------------------------------------------------------------------
    // The tracker (top centre, the world event tracker's home)
    // -----------------------------------------------------------------------------------------

    fn trials_tracker(&mut self, s: &mut Session, room: RunId) {
        let Some(run) = s.trials.run.clone() else {
            self.trials_draw_tracker(s, None);
            return;
        };
        let here = s.remotes.len() + 1;
        let title = room.title();
        let view = match run.phase {
            Phase::Lobby => (
                title,
                format!("Ring the bell to begin ({here} here)"),
                None,
                "Friends can still come in through the Trial Gate".to_owned(),
            ),
            Phase::Countdown => (
                title,
                format!("Begins in {}", run.secs.ceil().max(1.0) as u32),
                None,
                room.kind.blurb().to_owned(),
            ),
            Phase::Done => (
                format!("{title}: cleared"),
                format!("{}  falls {}", tr::clock(run.secs), run.falls),
                Some(1.0),
                "Ring the bell to leave".to_owned(),
            ),
            Phase::Running => {
                let head = format!("{title}  {}", tr::clock(run.secs));
                match room.kind {
                    TrialKind::Lantern => {
                        let start = tr::lantern_start(s.zone.zone()).unwrap_or(V2::ZERO);
                        let light = Self::trials_light(s);
                        let span = (s.trials.altar.x - start.x).max(1.0);
                        let frac = ((light.x - start.x) / span).clamp(0.0, 1.0);
                        let who = match run.carrier {
                            Some(_) if s.trials.carrying(s.my_id) => {
                                "You carry it: no attacks".to_owned()
                            }
                            Some(c) => format!("{} carries it", s.remote_name(c)),
                            None => "The lantern is on the ground".to_owned(),
                        };
                        (
                            head,
                            format!("Bring the lantern to the altar  {:.0}%", frac * 100.0),
                            Some(frac),
                            format!("{who}. Flame {}%", run.flame),
                        )
                    }
                    TrialKind::Plates => {
                        let locks = s.trials.plates.iter().map(|p| p.lock).max().unwrap_or(1);
                        let open = (1..=locks).filter(|l| run.open & (1 << l) != 0).count();
                        let next = (1..=locks)
                            .find(|l| run.open & (1 << l) == 0)
                            .unwrap_or(locks);
                        let total = s.trials.plates.iter().filter(|p| p.lock == next).count();
                        let held = s
                            .trials
                            .plates
                            .iter()
                            .enumerate()
                            .filter(|(i, p)| {
                                p.lock == next && run.timers.get(*i).copied().unwrap_or(0.0) > 0.0
                            })
                            .count();
                        (
                            head,
                            format!("Locks open {open}/{locks}"),
                            Some(open as f32 / f32::from(locks.max(1))),
                            format!("Lock {next}: {held}/{total} plates held"),
                        )
                    }
                    TrialKind::Linked => {
                        let wave = run.stage.max(1);
                        let n = tr::link_groups(wave, u32::from(run.size));
                        let felled = (0..n).filter(|g| run.open & (1 << g) != 0).count();
                        let window = run.timers.iter().copied().fold(0.0f32, f32::max);
                        (
                            head,
                            format!(
                                "Wave {wave}/{}: tethers felled {felled}/{n}",
                                tr::link_waves(run.size)
                            ),
                            Some(
                                (f32::from(wave - 1) + felled as f32 / n.max(1) as f32)
                                    / f32::from(tr::link_waves(run.size)),
                            ),
                            if window > 0.0 {
                                format!("Fell the rest of the tether: {window:.1} s")
                            } else if run.open & tr::SUMMONED == 0 {
                                "The next tethers are coming".to_owned()
                            } else {
                                format!("Tethers of {}", tr::link_size(u32::from(run.size)))
                            },
                        )
                    }
                }
            }
        };
        self.trials_draw_tracker(s, Some(view));
    }

    fn trials_draw_tracker(
        &mut self,
        s: &mut Session,
        view: Option<(String, String, Option<f32>, String)>,
    ) {
        let dialogue = s.quests.dialogue_open();
        let t = &mut s.trials;
        let Some((title, goal, frac, mine)) = view else {
            if t.tracker.is_visible() {
                t.tracker.set_visible(false);
            }
            return;
        };
        let set = |l: &mut Gd<Label>, text: &str| {
            if l.get_text() != text {
                l.set_text(text);
            }
            l.set_visible(!text.is_empty());
        };
        set(&mut t.title, &title);
        set(&mut t.goal, &goal);
        set(&mut t.mine, &mine);
        if let Some(mut root) = t
            .bar
            .get_parent()
            .and_then(|p| p.try_cast::<Control>().ok())
        {
            root.set_visible(frac.is_some());
        }
        t.tracker.set_visible(true);
        // (All its lines at every scale: the last one is what to do next.)
        let (width, _) = crate::nodes::display::place_tracker(&mut t.tracker, dialogue);
        for l in [&mut t.title, &mut t.goal, &mut t.mine] {
            if l.get_custom_minimum_size().x != width {
                l.set_custom_minimum_size(Vector2::new(width, 0.0));
            }
        }
        t.back.set_size(Vector2::new(width, 4.0));
        let frac = frac.unwrap_or(0.0).clamp(0.0, 1.0);
        t.bar.set_size(Vector2::new(width * frac, 4.0));
        t.tracker.reset_size();
    }

    // -----------------------------------------------------------------------------------------
    // Test bots
    // -----------------------------------------------------------------------------------------

    /// In the hub: open a trial at the gate, or join one a party member is in. With
    /// `--trial-shots` each choice is shown on its menu first and photographed a moment later
    /// (once the layout settled).
    fn trials_hub_bot(&mut self, s: &mut Session, dt: f32) {
        if s.trials.room.is_some() || s.zone.fade_active() || s.zone.awaiting_welcome {
            s.trials.bot.hub_t = 0.0;
            return;
        }
        s.trials.bot.hub_t += dt;
        // `--trial-seals=N` (test set-up): start with N seals (input-script shop tests).
        if let Some(n) = s.trials.bot.seals.take() {
            self.character.trials.seals = n;
            godot_print!("[trial] test: {n} seals");
        }
        if let Some((action, name, t)) = &mut s.trials.bot.menu_shot {
            *t += dt;
            if *t < 0.6 {
                return;
            }
            let (action, name) = (action.clone(), *name);
            s.trials.bot.menu_shot = None;
            self.trials_shot(s, name);
            s.zone.close_overlay();
            self.trials_hub_act(s, action);
            return;
        }
        if s.trials.bot.hub_t < 2.0 {
            return;
        }
        // `--trial-board`: show the board (records, seals) and quit.
        if s.trials.bot.board {
            s.trials.bot.board = false;
            self.trials_gate_menu(s);
            self.save_character_now();
            self.base().get_tree().quit();
            return;
        }
        let shots = s.trials.bot.shots.is_some();
        if s.trials.bot.buy && s.trials.bot.open.is_empty() && s.trials.bot.opened {
            s.trials.bot.buy = false;
            let Some(p) = crate::logic::cosmetic_catalog::trial_stock()
                .first()
                .cloned()
            else {
                return;
            };
            self.trials_shop(s, 0);
            if shots {
                s.trials.bot.menu_shot = Some((HubAct::Buy(p.key), "trial_shop", 0.0));
            } else {
                s.zone.close_overlay();
                self.trials_hub_act(s, HubAct::Buy(p.key));
            }
            return;
        }
        if s.trials.bot.opened {
            // `--trial-quit`: everything opened was done (and bought): save and quit.
            if s.trials.bot.quit && s.trials.bot.open.is_empty() && !s.trials.bot.buy {
                s.trials.bot.quit = false;
                godot_print!("[trial] bot done: seals={}", self.character.trials.seals);
                self.save_character_now();
                self.base().get_tree().quit();
            }
            return;
        }
        if !s.trials.bot.open.is_empty() {
            // With `--trial-shots`: first stand at the Trial Gate for a picture of it.
            if shots && !s.trials.bot.gate_shot {
                if let Some(at) = s.zone.props.as_ref().and_then(|p| p.trial_spot(false)) {
                    if s.trials.bot.hub_t < 4.0 {
                        s.player.bind_mut().teleport(at + V2::new(-22.0, -2.0));
                        return;
                    }
                    self.trials_shot(s, "trial_gate_hub");
                }
                s.trials.bot.gate_shot = true;
                return;
            }
            let (kind, featured) = s.trials.bot.open.remove(0);
            s.trials.bot.opened = s.trials.bot.open.is_empty();
            s.trials.bot.left = false;
            s.trials.bot.shot.clear();
            let mods = if featured {
                tr::featured(week_now()).1.bit()
            } else {
                0
            };
            // As a player would: the board, then the choice.
            self.trials_gate_menu(s);
            let act = HubAct::Open(kind.num(), mods);
            if shots {
                s.trials.bot.menu_shot = Some((act, "trial_gate_board", 0.0));
            } else {
                s.zone.close_overlay();
                self.trials_hub_act(s, act);
            }
            return;
        }
        if s.trials.bot.join
            && let Some((_, zone, who)) = Self::trials_open_runs(s).into_iter().next()
        {
            s.trials.bot.opened = true;
            self.trials_gate_menu(s);
            let act = HubAct::Join(zone, who);
            if shots {
                s.trials.bot.menu_shot = Some((act, "trial_gate_join", 0.0));
            } else {
                s.zone.close_overlay();
                self.trials_hub_act(s, act);
            }
        }
    }

    fn trials_hub_act(&mut self, s: &mut Session, act: HubAct) {
        match act {
            HubAct::Open(kind, mods) => self.trials_open(s, kind, mods),
            HubAct::Join(zone, who) => {
                godot_print!("[trial] joining a party member in {zone}");
                self.start_travel(s, &zone, Arrival::Ally(who));
            }
            HubAct::Buy(key) => self.trials_buy(s, &key),
        }
        s.zone.close_overlay();
    }

    fn trials_shot(&mut self, s: &mut Session, name: &'static str) {
        let Some(dir) = s.trials.bot.shots.clone() else {
            return;
        };
        if s.trials.bot.shot.insert(name) {
            self.combat_screenshot(&dir, name);
        }
    }

    /// Plays the trial it is in (`--trial-bot`).
    fn trials_bot(&mut self, s: &mut Session, room: RunId, dt: f32) {
        if !s.trials.bot.on {
            return;
        }
        // Screenshots want a slower, more readable pace.
        let pace = if s.trials.bot.shots.is_some() {
            2.5
        } else {
            1.0
        };
        s.trials.bot.t += dt;
        s.trials.bot.step_t += dt / pace;
        let Some(run) = s.trials.run.clone() else {
            return;
        };
        if s.zone.awaiting_welcome || s.trials.bot.t < 1.5 {
            return;
        }
        let here = s.remotes.len() as u32 + 1;
        let me = s.me();
        // Roles: the order of player ids in the zone.
        let mut ids: Vec<PlayerId> = s.remotes.keys().copied().collect();
        ids.push(me);
        ids.sort();
        let role = ids.iter().position(|p| *p == me).unwrap_or(0);
        match run.phase {
            Phase::Lobby => {
                if here >= s.trials.bot.wait && s.trials.pending.is_none() && role == ids.len() - 1
                {
                    godot_print!("[trial] bot rings the bell ({here} here)");
                    self.trials_begin(s);
                }
                return;
            }
            Phase::Countdown => return,
            Phase::Done => {
                s.trials.bot.done_t += dt;
                if s.trials.bot.done_t > 1.0 && s.trials.results.is_some() {
                    self.trials_shot(s, "trial_results");
                }
                if s.trials.bot.leave && !s.trials.bot.left && s.trials.finished {
                    s.trials.bot.left = true;
                    s.trials.close_results();
                    self.trials_leave(s);
                }
                return;
            }
            Phase::Running => {}
        }
        if let Some(after) = s.trials.bot.abandon
            && run.secs >= after
        {
            s.trials.bot.abandon = None;
            godot_print!("[trial] bot abandons the run at {:.1} s", run.secs);
            self.trials_leave(s);
            return;
        }
        if !s.player.bind().alive() {
            return;
        }
        let feet = s.player.bind().feet();
        if run.carrier.is_none() {
            s.trials.bot.lying += dt;
        } else {
            s.trials.bot.lying = 0.0;
        }
        match room.kind {
            TrialKind::Lantern => {
                let carrying = s.trials.carrying(s.my_id);
                if carrying {
                    if (feet - s.trials.altar).length() <= tr::LANTERN_REACH * 2.0 {
                        if s.trials.pending.is_none() {
                            self.trials_request(s, Act::Deliver, 0);
                        }
                    } else if s.trials.bot.step_t >= 0.35 {
                        s.trials.bot.step_t = 0.0;
                        let x = (feet.x + 36.0).min(s.trials.altar.x);
                        let z = s.zone.zone();
                        if let Some(y) = floor_y(z, x) {
                            s.player.bind_mut().teleport(V2::new(x, y - 1.0));
                        }
                    }
                } else if run.carrier.is_none()
                    && s.trials.pending.is_none()
                    && (s.trials.bot.bearer
                        || (role == 0 && (here == 1 || s.trials.bot.lying > 6.0)))
                {
                    // The bearer takes it; otherwise the first of us once it has lain a while
                    // (on a timer, so a take can't loop on itself).
                    if s.trials.bot.step_t >= 0.6 {
                        s.trials.bot.step_t = 0.0;
                        s.player.bind_mut().teleport(run.item + V2::new(-6.0, -2.0));
                        self.trials_request(s, Act::Take, 0);
                        godot_print!("[trial] bot takes the lantern");
                    }
                } else if s.trials.bot.step_t >= 1.0 {
                    // Defenders stay in the light, beside it.
                    s.trials.bot.step_t = 0.0;
                    let light = Self::trials_light(s);
                    if here > 1
                        && run.carrier.is_some()
                        && run.secs > 8.0
                        && (feet - light).length() < 90.0
                    {
                        self.trials_shot(s, "trial_lantern_escort");
                    }
                    if (feet - light).length() > 70.0 {
                        let x = light.x - 24.0 - 10.0 * role as f32;
                        let z = s.zone.zone();
                        if let Some(y) = floor_y(z, x) {
                            s.player.bind_mut().teleport(V2::new(x, y - 1.0));
                        }
                    }
                }
            }
            TrialKind::Plates => {
                let locks = s.trials.plates.iter().map(|p| p.lock).max().unwrap_or(1);
                let Some(next) = (1..=locks).find(|l| run.open & (1 << l) == 0) else {
                    return;
                };
                let mine: Vec<V2> = s
                    .trials
                    .plates
                    .iter()
                    .filter(|p| p.lock == next)
                    .enumerate()
                    .filter(|(i, _)| i % ids.len() == role % ids.len().max(1) || ids.len() == 1)
                    .map(|(_, p)| p.pos)
                    .collect();
                let mine = if mine.is_empty() {
                    // More players than plates: stand on any.
                    s.trials
                        .plates
                        .iter()
                        .filter(|p| p.lock == next)
                        .map(|p| p.pos)
                        .collect()
                } else {
                    mine
                };
                if s.trials.bot.step_t >= 1.0 && !mine.is_empty() {
                    s.trials.bot.step_t = 0.0;
                    s.trials.bot.cycle = (s.trials.bot.cycle + 1) % mine.len();
                    let at = mine[s.trials.bot.cycle];
                    s.player.bind_mut().teleport(at + V2::new(0.0, -1.0));
                    let held = run.timers.iter().filter(|t| **t > 0.0).count();
                    if here > 1 && run.open & 2 != 0 && held >= 1 {
                        self.trials_shot(s, "trial_plates_held");
                    }
                }
            }
            TrialKind::Linked => {
                if s.trials.bot.step_t < 1.2 {
                    return;
                }
                s.trials.bot.step_t = 0.0;
                let tethers = tr::wave_tethers(&s.trials.slots, run.stage, u32::from(run.size));
                // A tether with a fallen member first, then any standing one.
                let urgent: Vec<u32> = tethers
                    .iter()
                    .enumerate()
                    .filter(|(g, _)| run.timers.get(*g).copied().unwrap_or(0.0) > 0.0)
                    .flat_map(|(_, m)| m.iter().copied())
                    .collect();
                let standing = |e: &u32| {
                    s.enemies
                        .get(&coop_protocol::EntityId(*e))
                        .is_some_and(|n| n.bind().alive())
                };
                let pool: Vec<u32> = if urgent.iter().any(standing) {
                    urgent.into_iter().filter(standing).collect()
                } else {
                    tethers.iter().flatten().copied().filter(standing).collect()
                };
                if pool.is_empty() {
                    return;
                }
                let e = pool[role % pool.len()];
                if let Some(n) = s.enemies.get(&coop_protocol::EntityId(e)) {
                    let at = n.bind().feet();
                    s.player.bind_mut().teleport(at + V2::new(-18.0, -4.0));
                }
                if here > 1 && run.stage >= 2 {
                    self.trials_shot(s, "trial_tethers");
                }
            }
        }
    }
}

impl Session {
    /// A player's name from the zone or the world roster.
    fn remote_name_any(&self, id: PlayerId) -> String {
        if let Some(r) = self.remotes.get(&id) {
            return r.bind().player_name.clone();
        }
        self.zone
            .party
            .get(&id)
            .map_or_else(|| format!("#{}", id.0), |m| m.name.clone())
    }
}
