//! World events in play (rules and schedule: `logic/world_events.rs`; design: docs/COOP.md).
//!
//! - Every client reads the same schedule from the server's clock and announces the next
//!   event itself ("in a minute", "has begun", where), and shows a tracker line.
//! - Zones that can host the Vigil / Hunt get a pool of dormant extra copies of their own
//!   creatures (ids [`POOL_BASE`]..), built identically on every client, so the authority can
//!   wake them like boss minions and every puppet, late joiner and new authority already
//!   has them.
//! - The zone's authority runs the event (waves, the elite, progress) and sends
//!   `WorldEventState` every couple of seconds and on every change; gathering progress
//!   (Glowfall) comes from each gatherer as `WorldEventPoints`.
//! - Each player tracks their own contribution and pays themselves at the end.
//!
//! Test hook `--world-event=<kind>[@zone][:period]` (see `ScheduleCfg::from_flag`).

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId};
use godot::classes::{CanvasLayer, ColorRect, Control, Label, Os, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::{Archetype, Elite};
use crate::logic::math::V2;
use crate::logic::world_events::{
    self as we, Contribution, EventKind, POOL_BASE, POOL_SIZE, Progress, ScheduleCfg, When,
};
use crate::nodes::audio;
use crate::nodes::enemy::{EnemyNode, SpawnInfo};
use crate::nodes::gv;
use crate::nodes::sheet_sprite::SheetSprite;
use crate::nodes::theme;

use crate::nodes::sheet_sprite::PROPS_MANIFEST;
/// The results panel stays up this long (any confirm / back closes it sooner).
const RESULTS_SECS: f32 = 9.0;
/// Flyers spawn and hover this far above the event floor.
const FLYER_LIFT: f32 = 40.0;

/// The authority repeats the event state this often (late joiners, a new authority).
const STATE_EVERY: f32 = 2.0;
/// Between two vigil spawns.
const SPAWN_EVERY: f32 = 1.2;

struct Active {
    slot: u64,
    kind: EventKind,
    progress: Progress,
    mine: Contribution,
    finished: bool,
    state_t: f32,
    spawn_t: f32,
    next_pool: u32,
    glowfall: bool,
    /// Heard any state from an authority (or are one).
    synced: bool,
    /// We left the event's zone (it still pays at the end from what we did).
    away: bool,
    /// The goal was reached: pay out after this grace (s), so the kill that ended it (its
    /// `EntityDied` may arrive after the state) still counts for whoever landed it.
    finish_in: Option<f32>,
}

pub(super) struct EventSession {
    /// Tracker panel (top centre): title, goal, progress bar, your part.
    tracker: Gd<PanelContainer>,
    tracker_title: Gd<Label>,
    tracker_goal: Gd<Label>,
    tracker_bar: Gd<ColorRect>,
    tracker_bar_back: Gd<ColorRect>,
    /// How full its bar is.
    frac: f32,
    tracker_mine: Gd<Label>,
    /// That line says how to get there: it stays when room is short.
    tracker_firm: bool,
    layer: Gd<CanvasLayer>,
    /// Event ground of the current zone (beacon, spawns, the quarry's roam).
    pub(super) site: Option<we::Site>,
    beacon: Option<(Gd<Node2D>, SheetSprite)>,
    /// Pool id of the hunt's quarry (a mobile creature).
    quarry: Option<EntityId>,
    /// The quarry's current roam leg (server clock / `ROAM_SECS`), for the log.
    roam_leg: Option<u64>,
    results: Option<(Gd<Control>, f32)>,
    cfg: ScheduleCfg,
    /// (slot, stage) last announced: 1 = soon, 2 = begun.
    announced: (u64, u8),
    active: Option<Active>,
    /// Zone the pool was built for.
    pool_zone: Option<String>,
    /// The event slot we last said was already paid (logged once).
    paid_noted: Option<u64>,
    log_t: f32,
    /// The schedule's current or next event (recomputed when it can change, not per frame).
    sched: Option<std::rc::Rc<we::Scheduled>>,
    /// What the tracker shows now: its text is rebuilt only when this changes.
    tracker_key: Option<TrackerKey>,
    /// Developer tools: an event started by hand runs instead of the schedule.
    pub(super) dev: DevEvent,
}

/// What a dev event replaced.
struct Replaced {
    cfg: ScheduleCfg,
    announced: (u64, u8),
    /// Our part in the scheduled event.
    mine: Option<(we::EventKey, Contribution)>,
}

/// An event started with the `event` command.
#[derive(Default)]
pub(super) struct DevEvent {
    saved: Option<Replaced>,
    /// Start of the last one that ran here (its line, heard again, does not start it again).
    last: u64,
    /// Seconds since it was finished.
    done_t: f32,
    /// The start second last written into a line for the other clients (ours must match).
    pub line_at: std::cell::Cell<u64>,
}

impl EventSession {
    /// `layer`: the tracker (under the HUD); `windows`: the results panel (above it).
    pub fn new(layer: &mut Gd<CanvasLayer>, windows: &Gd<CanvasLayer>) -> Self {
        let cfg = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .find_map(|a| {
                a.to_string()
                    .strip_prefix("--world-event=")
                    .and_then(ScheduleCfg::from_flag)
            })
            .unwrap_or_default();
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
            // A fixed width: long lines wrap (they used to be cut mid-word), never widening
            // the panel over the HUD.
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(188.0, 0.0));
            l
        };
        let tracker_title = mk(theme::COL_ACCENT);
        let tracker_goal = mk(theme::text());
        let tracker_mine = mk(theme::dim());
        let mut bar_root = Control::new_alloc();
        bar_root.set_custom_minimum_size(Vector2::new(0.0, 4.0));
        bar_root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        let mut tracker_bar_back = ColorRect::new_alloc();
        tracker_bar_back.set_color(theme::COL_WELL);
        tracker_bar_back.set_size(Vector2::new(188.0, 4.0));
        let mut tracker_bar = ColorRect::new_alloc();
        tracker_bar.set_color(theme::COL_PROGRESS);
        tracker_bar.set_size(Vector2::new(0.0, 4.0));
        bar_root.add_child(&tracker_bar_back);
        bar_root.add_child(&tracker_bar);
        col.add_child(&tracker_title);
        col.add_child(&tracker_goal);
        col.add_child(&bar_root);
        col.add_child(&tracker_mine);
        tracker.add_child(&col);
        tracker.set_visible(false);
        layer.add_child(&tracker);
        Self {
            tracker,
            tracker_title,
            tracker_goal,
            tracker_bar,
            tracker_bar_back,
            frac: 0.0,
            tracker_mine,
            tracker_firm: false,
            layer: windows.clone(),
            site: None,
            beacon: None,
            quarry: None,
            roam_leg: None,
            results: None,
            cfg,
            announced: (u64::MAX, 0),
            active: None,
            pool_zone: None,
            paid_noted: None,
            log_t: 0.0,
            sched: None,
            tracker_key: None,
            dev: DevEvent::default(),
        }
    }
}

impl EventSession {
    /// The results panel is up (it takes confirm / back to close).
    /// Fades the tracker out while a menu or window covers the HUD (it sits on its own layer
    /// and used to peek over the character menu).
    pub fn set_covered(&mut self, covered: bool) {
        let a = if covered { 0.0 } else { 1.0 };
        if (self.tracker.get_modulate().a - a).abs() > 0.01 {
            self.tracker
                .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
    }

    /// Bottom edge of the tracker on screen (laid out last frame), when it shows.
    pub fn tracker_bottom(&self) -> Option<f32> {
        self.tracker
            .is_visible()
            .then(|| self.tracker.get_global_rect().end().y)
    }

    /// Test hook (UI tour): closes the results panel.
    pub fn close_results(&mut self) {
        if let Some((mut r, _)) = self.results.take() {
            r.queue_free();
        }
    }

    /// The tracker shows an event (announced, soon, running or just done).
    pub fn announced(&self) -> bool {
        self.tracker.is_visible()
    }

    /// A world event is running in this zone (the HUD's quest tracker steps aside).
    pub fn running_here(&self) -> bool {
        self.active.as_ref().is_some_and(|a| !a.away && !a.finished)
    }

    /// The event running in this zone.
    pub fn kind_here(&self) -> Option<EventKind> {
        let a = self.active.as_ref().filter(|a| !a.away && !a.finished)?;
        Some(a.kind)
    }

    pub fn results_open(&self) -> bool {
        self.results.is_some()
    }
}

/// What the tracker shows.
struct TrackerView {
    title: String,
    goal: String,
    /// Progress 0..1 (`None`: no bar).
    frac: Option<f32>,
    mine: String,
    /// `mine` stays when room is short (not our tally, but how to get there).
    firm: bool,
}

/// Everything the tracker's text depends on (whole seconds, whole percents): the text and the
/// panel layout are rebuilt only when this changes, so a running event allocates nothing per
/// frame (perf span `coop`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum TrackerKey {
    Running {
        kind: EventKind,
        left: u64,
        /// The hunt's quarry health in percent (rounded as shown).
        hp_pct: Option<u32>,
        progress: Progress,
        mine: (u32, u32, u32),
    },
    Complete(EventKind),
    Elsewhere {
        slot: u64,
        left: u64,
        away: Option<Progress>,
    },
    Soon {
        slot: u64,
        secs: u64,
    },
}

fn fmt_secs(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

pub(super) fn is_pool(eid: EntityId) -> bool {
    (POOL_BASE..POOL_BASE + POOL_SIZE).contains(&eid.0)
}

/// Whether a creature is sent over the event ground instead of onto it.
fn event_flyer(a: Archetype) -> bool {
    matches!(
        a,
        Archetype::Flyer
            | Archetype::Swarm
            | Archetype::Pulser
            | Archetype::Jetter
            | Archetype::Sniper
    )
}

/// A world event's dormant pool creature, or one the developer tools spawned (summoners must
/// never wake these).
pub(super) fn is_pool_id(eid: EntityId) -> bool {
    is_pool(eid) || super::dev::is_dev_enemy(eid)
}

fn zone_name(s: &Session, id: &str) -> String {
    s.zone
        .world
        .zone(id)
        .map_or_else(|| id.to_owned(), |z| z.name.clone())
}

fn key(cfg: &ScheduleCfg, slot: u64) -> we::EventKey {
    we::EventKey {
        period: cfg.period,
        slot,
    }
}

impl Game {
    /// Builds the zone's dormant event pool (from `enter_zone`, every client the same).
    pub(super) fn wev_build_pool(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        let zone = s.zone.zone().clone();
        let hosts = EventKind::Vigil.zones().contains(&zone.id.as_str())
            || EventKind::Hunt.zones().contains(&zone.id.as_str());
        s.coop.wev.pool_zone = None;
        s.coop.wev.beacon = None;
        s.coop.wev.quarry = None;
        s.coop.wev.site = None;
        if !hosts {
            return;
        }
        s.coop.wev.site = we::site(&zone);
        if let Some(site) = &s.coop.wev.site
            && let Some(mut sp) = SheetSprite::new(PROPS_MANIFEST, "event_beacon", "lit")
        {
            let mut node = Node2D::new_alloc();
            node.set_name("EventBeacon");
            node.set_z_index(crate::nodes::zone_view::z::PROPS);
            node.set_position(gv(site.beacon));
            node.add_child(&sp.sprite);
            node.set_visible(false);
            root.add_child(&node);
            sp.play("lit");
            s.coop.wev.beacon = Some((node, sp));
        }
        let level = crate::logic::balance::balance().zone_level(&zone.id);
        // The zone's own ground / air creatures (not ceiling hangers, burrowers or minions).
        let homes: Vec<(u16, V2)> = zone
            .enemy_spawners()
            .into_iter()
            .filter(|(sp, _)| !sp.summon)
            .filter_map(|(sp, home)| {
                let id = crate::nodes::sheet_sprite::enemy_kind_id(&sp.kind)?;
                let def = crate::logic::enemy_ai::enemy_def(id);
                (!def.is_boss()
                    && !def.is_mini()
                    && !matches!(
                        def.archetype,
                        Archetype::Dropper
                            | Archetype::Burrower
                            | Archetype::Summoner
                            // (A lantern doesn't walk to the beacon; a choir alone is no foe.)
                            | Archetype::Ambusher
                            | Archetype::Mender
                            // (A splicer alone neither.)
                            | Archetype::Splicer
                    ))
                .then_some((id, home))
            })
            .collect();
        if homes.is_empty() {
            return;
        }
        // The hunt's quarry is pool creature 0: put a creature that walks first.
        let mut homes = homes;
        if let Some(i) = homes.iter().position(|(id, _)| {
            matches!(
                crate::logic::enemy_ai::enemy_def(*id).archetype,
                Archetype::Crawler
                    | Archetype::Brute
                    | Archetype::Guard
                    | Archetype::Lobber
                    | Archetype::Roller
                    | Archetype::Duelist
                    | Archetype::Leaper
                    | Archetype::Blinker
                    | Archetype::Bearer
                    | Archetype::Crusher
            )
        }) {
            homes.swap(0, i);
        }
        let w = zone.pixel_size().x;
        for i in 0..POOL_SIZE {
            let (kind, home) = homes[i as usize % homes.len()];
            let home = home + V2::new(((i / homes.len() as u32) as f32 - 1.0) * 14.0, 0.0);
            let mut e = EnemyNode::new_alloc();
            root.add_child(&e);
            let eid = EntityId(POOL_BASE + i);
            e.bind_mut().setup(
                eid,
                kind,
                home,
                SpawnInfo {
                    level,
                    ceiling: None,
                    forced_elite: false,
                    summon_only: true,
                    harm_pct: 0,
                },
            );
            e.bind_mut().set_bounds(16.0, w - 16.0);
            s.enemies.insert(eid, e);
        }
        s.coop.wev.quarry = Some(EntityId(POOL_BASE));
        s.coop.wev.pool_zone = Some(zone.id.clone());
    }

    /// Per tick: schedule, announcements, tracker, running the event in our zone.
    pub(super) fn wev_tick(&mut self, s: &mut Session, dt: f32) {
        let now = super::econ::server_now();
        // The schedule only changes at slot boundaries and an event's end: reuse it between.
        let base = now / s.coop.wev.cfg.period.max(1);
        let valid = s.coop.wev.sched.as_ref().is_some_and(|e| {
            e.slot == base && now < e.end
                || e.slot == base + 1
                || s.coop.wev.cfg.once == Some(e.slot)
        });
        if !valid {
            s.coop.wev.sched = Some(std::rc::Rc::new(we::current_or_next(now, &s.coop.wev.cfg)));
        }
        let ev = std::rc::Rc::clone(s.coop.wev.sched.as_ref().expect("set above"));
        let when = ev.when(now, &s.coop.wev.cfg);
        // News of events is for those who can get there: not during the tutorial, and alone only
        // of zones one has been to. (A test's own schedule is always told.)
        let own = s.coop.wev.cfg != ScheduleCfg::default();
        let learning = self
            .character
            .quests
            .onboarding(crate::logic::quests::quests());
        let known = s.zone.progress.discovered.contains(&ev.zone) || s.zone.party.len() > 1;
        // Nor does one start around somebody alone in the tutorial.
        let in_it = ev.zone == s.zone.zone_id;
        let (told, spared) = we::news(own, learning, known, in_it, s.net.is_none());
        // Announcements (everyone in every zone).
        let stage = match when {
            When::Soon(_) => 1,
            When::Running(_) => 2,
            _ => 0,
        };
        if stage > 0 && s.coop.wev.announced != (ev.slot, stage) {
            let first = s.coop.wev.announced.0 != ev.slot || s.coop.wev.announced.1 < stage;
            s.coop.wev.announced = (ev.slot, stage);
            if first {
                let zname = zone_name(s, &ev.zone);
                let text = match when {
                    When::Soon(secs) => {
                        format!("World event: {} in {zname} in {secs} s", ev.kind.name())
                    }
                    _ => format!(
                        "World event: {} has begun in {zname}! Anyone can join",
                        ev.kind.name()
                    ),
                };
                godot_print!(
                    "[event] announce slot={} kind={} zone={} stage={stage}",
                    ev.slot,
                    ev.kind.id(),
                    ev.zone
                );
                if told {
                    s.toast(text);
                    audio::play(if stage == 1 {
                        crate::logic::audio::ev::EVENT_HORN
                    } else {
                        crate::logic::audio::ev::EVENT_START
                    });
                }
            }
        }
        let here = ev.zone == s.zone.zone_id && s.coop.wev.pool_zone.is_some()
            || (ev.zone == s.zone.zone_id && ev.kind == EventKind::Rush);
        let here = here && !spared;
        let running = matches!(when, When::Running(_));
        let k = key(&s.coop.wev.cfg, ev.slot);
        let paid = self.character.coop.events.is_paid(k);
        let part = we::part(running, here, paid);
        // Paid already (a restart or reconnect after the finish): said once, on the first
        // tick it is true (a player who walks out at once must still know).
        if part == we::Part::AlreadyPaid
            && s.coop.wev.active.is_none()
            && s.coop.wev.paid_noted != Some(ev.slot)
        {
            s.coop.wev.paid_noted = Some(ev.slot);
            godot_print!("[event] slot={} already paid", ev.slot);
        }
        // Start / continue / end our part.
        if part == we::Part::TakePart {
            let players = s.remotes.len() as u32 + 1;
            let fresh = s.coop.wev.active.as_ref().is_none_or(|a| a.slot != ev.slot);
            if fresh {
                // A reconnect (or a restart) continues from what we did before (saved).
                let mine = self.character.coop.events.contribution(k);
                godot_print!(
                    "[event] joined slot={} kind={} zone={} players={players} t+{}s{}",
                    ev.slot,
                    ev.kind.id(),
                    ev.zone,
                    ev.elapsed(now),
                    if mine.points > 0.0 {
                        format!(" resumed points={:.0}", mine.points)
                    } else {
                        String::new()
                    }
                );
                s.coop.wev.active = Some(Active {
                    slot: ev.slot,
                    kind: ev.kind,
                    progress: Progress::new(ev.kind, players),
                    mine,
                    finished: false,
                    state_t: STATE_EVERY,
                    spawn_t: 0.0,
                    next_pool: 0,
                    glowfall: false,
                    synced: s.is_authority(),
                    away: false,
                    finish_in: None,
                });
            }
            let mut due = false;
            if let Some(a) = &mut s.coop.wev.active {
                if a.away {
                    a.away = false;
                    godot_print!("[event] back in the event zone (slot={})", a.slot);
                }
                if !a.finished {
                    a.mine.tick(dt);
                }
                if let Some(t) = &mut a.finish_in {
                    *t -= dt;
                    due = *t <= 0.0;
                }
            }
            if due {
                self.wev_finish_now(s, "goal");
            }
            if ev.kind == EventKind::Rush && s.coop.wev.active.as_ref().is_some_and(|a| !a.glowfall)
            {
                if let Some(a) = &mut s.coop.wev.active {
                    a.glowfall = true;
                }
                self.prof_glowfall(s, true);
                godot_print!("[event] glowfall: nodes replenished and rich");
            }
            if s.is_authority() {
                self.wev_authority(s, dt, players);
            }
        } else if let Some(a) = &s.coop.wev.active {
            // Time ran out, or we left the zone.
            let over = a.slot != ev.slot || !running;
            if over {
                let finished = a.finished;
                if !finished {
                    self.wev_finish(s, "time");
                }
                if s.coop.wev.active.as_ref().is_some_and(|a| a.glowfall) {
                    self.prof_glowfall(s, false);
                }
                s.coop.wev.active = None;
            } else if !here && !a.away {
                let slot = a.slot;
                let mine = a.mine;
                godot_print!("[event] left the event zone (slot={slot})");
                if s.coop.wev.active.as_ref().is_some_and(|a| a.glowfall) {
                    self.prof_glowfall(s, false);
                }
                if let Some(a) = &mut s.coop.wev.active {
                    a.away = true;
                    a.glowfall = false;
                    // Another zone's authority must not keep running it.
                    a.synced = false;
                }
                self.character
                    .coop
                    .events
                    .remember(key(&s.coop.wev.cfg, slot), mine);
                self.save_character();
            }
        }
        // The authority puts away event creatures when no event runs here.
        if s.is_authority()
            && s.coop
                .wev
                .active
                .as_ref()
                .is_none_or(|a| a.finished || a.away)
        {
            let alive: Vec<EntityId> = s
                .enemies
                .iter()
                .filter(|(id, e)| is_pool(**id) && e.bind().alive())
                .map(|(id, _)| *id)
                .collect();
            for id in alive {
                if let Some(e) = s.enemies.get_mut(&id) {
                    e.bind_mut().despawn();
                }
            }
        }
        // Tracker panel, beacon, results.
        // The hunt's bar is the quarry's health.
        let quarry_hp = s
            .coop
            .wev
            .quarry
            .and_then(|q| s.enemies.get(&q))
            .filter(|e| e.bind().alive() && e.bind().elite() != Elite::None)
            .map(|e| e.bind().hp() as f32 / e.bind().max_hp().max(1) as f32);
        let away_progress = s
            .coop
            .wev
            .active
            .as_ref()
            .filter(|a| a.away)
            .map(|a| a.progress);
        let tkey = match (&s.coop.wev.active, when) {
            (Some(a), When::Running(left)) if !a.finished && !a.away => Some(TrackerKey::Running {
                kind: a.kind,
                left,
                hp_pct: match (a.kind, quarry_hp) {
                    (EventKind::Hunt, Some(hp)) => Some((hp * 100.0).round() as u32),
                    _ => None,
                },
                progress: a.progress,
                mine: match a.kind {
                    EventKind::Rush => (a.mine.gathered, 0, 0),
                    _ => (a.mine.kills, a.mine.revives, 0),
                },
            }),
            (Some(a), _) if a.finished && !a.away => Some(TrackerKey::Complete(a.kind)),
            (_, When::Running(left)) if !paid && told => Some(TrackerKey::Elsewhere {
                slot: ev.slot,
                left,
                away: away_progress,
            }),
            (_, When::Soon(secs)) if told => Some(TrackerKey::Soon {
                slot: ev.slot,
                secs,
            }),
            _ => None,
        };
        // In a Lantern Trial its own tracker has this spot (the event is elsewhere anyway).
        let tkey = if crate::logic::trials::is_trial(&s.zone.zone_id)
            || super::ui_tour::fake(|f| f.trial)
        {
            None
        } else if super::ui_tour::fake(|f| f.event) {
            // (Laid out every tick, as a real one is.)
            Self::wev_layout_tracker(s);
            return;
        } else {
            tkey
        };
        if tkey != s.coop.wev.tracker_key {
            s.coop.wev.tracker_key = tkey;
            let view = tkey.map(|k| Self::wev_tracker_view(s, k, &ev));
            Self::wev_draw_tracker(s, view);
        } else if s.coop.wev.tracker.is_visible() {
            // Wrapped labels settle their height after the container sorts them: keep laying
            // the panel out (engine calls only, no allocation).
            Self::wev_layout_tracker(s);
        }
        self.wev_beacon_tick(s, dt);
        self.wev_results_tick(s, dt);
        s.coop.wev.log_t += dt;
        if s.coop.wev.log_t >= 5.0 {
            s.coop.wev.log_t = 0.0;
            if let Some(a) = &s.coop.wev.active
                && !a.finished
                && !a.away
            {
                let k = key(&s.coop.wev.cfg, a.slot);
                // Saved, so a crash or a dropped connection resumes from here.
                if self.character.coop.events.contribution(k) != a.mine {
                    self.character.coop.events.remember(k, a.mine);
                    self.save_character();
                }
            }
            if let Some(a) = s
                .coop
                .wev
                .active
                .as_ref()
                .filter(|a| !a.finished && !a.away)
            {
                godot_print!(
                    "[event] status slot={} {}/{} participants={} points={:.0} present={:.0}s auth={}",
                    a.slot,
                    a.progress.progress,
                    a.progress.goal,
                    a.progress.participants,
                    a.mine.points,
                    a.mine.present,
                    s.is_authority()
                );
            }
        }
    }

    /// The tracker's text for `key` (only built when the key changes).
    fn wev_tracker_view(s: &Session, key: TrackerKey, ev: &we::Scheduled) -> TrackerView {
        match key {
            TrackerKey::Running {
                kind,
                left,
                hp_pct,
                progress,
                mine,
            } => TrackerView {
                title: format!("{}  {}", kind.name(), fmt_secs(left)),
                goal: match hp_pct {
                    Some(hp) => format!("{}: {hp}% left", kind.goal_text()),
                    None => format!(
                        "{}  {}/{}",
                        kind.goal_text(),
                        progress.progress,
                        progress.goal
                    ),
                },
                frac: Some(match hp_pct {
                    Some(hp) => 1.0 - hp as f32 / 100.0,
                    None => progress.fraction(),
                }),
                mine: match kind {
                    EventKind::Rush => format!("You: {} gathered", mine.0),
                    _ => format!(
                        "You: {} kill{}{}",
                        mine.0,
                        if mine.0 == 1 { "" } else { "s" },
                        if mine.1 > 0 {
                            format!(", {} revives", mine.1)
                        } else {
                            String::new()
                        }
                    ),
                },
                firm: false,
            },
            TrackerKey::Complete(kind) => TrackerView {
                title: format!("{}: complete!", kind.name()),
                goal: String::new(),
                frac: Some(1.0),
                mine: String::new(),
                firm: false,
            },
            TrackerKey::Elsewhere { left, away, .. } => TrackerView {
                title: format!("{}  {}", ev.kind.name(), fmt_secs(left)),
                goal: format!("in {}: anyone can join", zone_name(s, &ev.zone)),
                frac: away.map(|p| p.fraction()),
                mine: if away.is_some() {
                    "You left: what you did still counts".to_owned()
                } else {
                    format!(
                        "Waypoint, or {}",
                        super::coop::hint_line(&[("party", "travel")])
                    )
                },
                firm: true,
            },
            TrackerKey::Soon { secs, .. } => TrackerView {
                title: format!("{} in {secs} s", ev.kind.name()),
                goal: format!("in {}", zone_name(s, &ev.zone)),
                frac: None,
                mine: String::new(),
                firm: false,
            },
        }
    }

    fn wev_draw_tracker(s: &mut Session, view: Option<TrackerView>) {
        let w = &mut s.coop.wev;
        let Some(v) = view else {
            if w.tracker.is_visible() {
                w.tracker.set_visible(false);
                s.skills.toasts.set_top(30.0);
            }
            return;
        };
        let set = |l: &mut Gd<Label>, t: &str| {
            if l.get_text() != t {
                l.set_text(t);
            }
            l.set_visible(!t.is_empty());
        };
        set(&mut w.tracker_title, &v.title);
        set(&mut w.tracker_goal, &v.goal);
        set(&mut w.tracker_mine, &v.mine);
        w.tracker_firm = v.firm;
        let shown = v.frac.is_some();
        if let Some(mut root) = w
            .tracker_bar
            .get_parent()
            .and_then(|p| p.try_cast::<Control>().ok())
        {
            root.set_visible(shown);
        }
        w.frac = v.frac.unwrap_or(0.0).clamp(0.0, 1.0);
        w.tracker.set_visible(true);
        Self::wev_layout_tracker(s);
    }

    /// Sizes and places the tracker panel; the toast column goes under it.
    fn wev_layout_tracker(s: &mut Session) {
        let dialogue = s.quests.dialogue_open();
        let w = &mut s.coop.wev;
        // Under the top edge, right of the player frame and clear of the connection / zone
        // lines (which grow to the left from the top-right corner).
        let (width, short) = crate::nodes::display::place_tracker(&mut w.tracker, dialogue);
        let mine =
            (!short || (w.tracker_firm && !dialogue)) && !w.tracker_mine.get_text().is_empty();
        w.tracker_mine.set_visible(mine);
        w.tracker_bar_back.set_size(Vector2::new(width, 4.0));
        w.tracker_bar.set_size(Vector2::new(width * w.frac, 4.0));
        // The bitmap font draws its glyphs a couple of pixels below an 8 px line box, so the
        // last line sat on the panel's bottom edge: give every line 2 px more.
        for l in [
            &mut w.tracker_title,
            &mut w.tracker_goal,
            &mut w.tracker_mine,
        ] {
            let h = (l.get_line_count().max(1) * (l.get_line_height() + 2)) as f32;
            let min = Vector2::new(width, h);
            if l.get_custom_minimum_size() != min {
                l.set_custom_minimum_size(min);
            }
        }
        w.tracker.reset_size();
        let size = w.tracker.get_size();
        let bottom = (2.0 + size.y + 2.0).max(30.0);
        s.skills.toasts.set_top(bottom);
    }

    /// Light of the burning beacon (`tick_lighting`).
    pub(super) fn wev_light(s: &Session) -> Option<crate::nodes::lighting::Source> {
        use crate::nodes::lighting::{LightSize, Source};
        let (node, sp) = s.coop.wev.beacon.as_ref()?;
        if !node.is_instance_valid() || !node.is_visible() {
            return None;
        }
        let energy = if sp.anim() == "triumph" { 1.0 } else { 0.8 };
        let at = node.get_position() + Vector2::new(0.0, 8.0 - sp.def.anchor[1]);
        let warm = Color::from_rgba(1.0, 0.72, 0.4, 1.0);
        Some(Source::new(at, warm, energy, LightSize::Medium).flicker(0.08))
    }

    /// The beacon is lit while an event runs here (vigil / hunt ground), bright when won.
    fn wev_beacon_tick(&mut self, s: &mut Session, dt: f32) {
        let state = s.coop.wev.active.as_ref().and_then(|a| {
            (!a.away && a.kind != EventKind::Rush).then_some(if a.finished {
                "triumph"
            } else {
                "lit"
            })
        });
        if let Some((node, sp)) = &mut s.coop.wev.beacon {
            if !node.is_instance_valid() {
                s.coop.wev.beacon = None;
                return;
            }
            node.set_visible(state.is_some());
            if let Some(st) = state {
                sp.play(st);
                sp.advance(dt);
            }
        }
    }

    /// Above the head of a running hunt's quarry (its mark).
    pub(super) fn wev_quarry(&self, s: &Session) -> Option<V2> {
        let a = s.coop.wev.active.as_ref()?;
        if a.finished || a.away || a.kind != EventKind::Hunt {
            return None;
        }
        let e = s.enemies.get(&s.coop.wev.quarry?)?.bind();
        let hb = e.hurtbox();
        e.alive().then(|| V2::new(hb.center().x, hb.pos.y - 36.0))
    }

    /// Where the event wants you (off-screen arrow): the beacon, the quarry, or the nearest
    /// glowing node; `None` when no event runs here.
    pub(super) fn wev_objective(&self, s: &Session) -> Option<(V2, &'static str)> {
        let a = s.coop.wev.active.as_ref()?;
        if a.finished || a.away {
            return None;
        }
        match a.kind {
            EventKind::Vigil => s.coop.wev.site.as_ref().map(|st| (st.beacon, "Beacon")),
            EventKind::Hunt => s
                .coop
                .wev
                .quarry
                .and_then(|q| s.enemies.get(&q))
                .filter(|e| e.bind().alive())
                .map(|e| (e.bind().feet(), "Quarry"))
                .or_else(|| s.coop.wev.site.as_ref().map(|st| (st.beacon, "Hunt"))),
            EventKind::Rush => {
                let feet = s.player.bind().feet();
                s.prof
                    .node_list()
                    .into_iter()
                    .filter(|(id, _, _)| !self.character.prof.harvested.contains_key(id))
                    .map(|(_, _, p)| p)
                    .min_by(|a, b| {
                        (*a - feet)
                            .length()
                            .partial_cmp(&(*b - feet).length())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|p| (p, "Glowing node"))
            }
        }
    }

    /// The results panel: what happened and what you earned.
    #[allow(clippy::too_many_arguments)]
    /// Test hook (UI tour): the tracker of a world event running here, or (`away`) the longest
    /// one of an event elsewhere.
    pub(super) fn wev_tour_tracker(s: &mut Session, away: bool) {
        let view = if away {
            TrackerView {
                title: "Glowfall  1:05".to_owned(),
                goal: "in The Hushed Reliquary: anyone can join".to_owned(),
                frac: Some(0.6),
                mine: "You left: what you did still counts".to_owned(),
                firm: true,
            }
        } else {
            TrackerView {
                title: "Lantern Vigil  2:41".to_owned(),
                goal: "Keep the beacon burning  60%".to_owned(),
                frac: Some(0.6),
                mine: "You: 12 kills, 2 revives".to_owned(),
                firm: false,
            }
        };
        Self::wev_draw_tracker(s, Some(view));
    }

    /// Test hook (UI tour): no made-up tracker left (the event tick draws the real one).
    pub(super) fn wev_tour_clear(s: &mut Session) {
        s.coop.wev.tracker_key = None;
        Self::wev_draw_tracker(s, None);
    }

    /// Test hook (UI tour): the results panel of a finished glowfall.
    pub(super) fn wev_results_sample(s: &mut Session) {
        let progress = crate::logic::world_events::Progress {
            progress: 40,
            goal: 40,
            participants: 3,
            done: true,
        };
        let mine = crate::logic::world_events::Contribution {
            points: 14.0,
            present: 120.0,
            kills: 0,
            gathered: 14,
            revives: 1,
        };
        let r = crate::logic::world_events::Reward {
            coins: 85,
            xp: 240,
            loot_rolls: 1,
            share: 1.1,
        };
        Self::wev_results_show(
            s,
            EventKind::Rush,
            progress,
            mine,
            Some(r),
            "+240 Foraging XP",
        );
    }

    fn wev_results_show(
        s: &mut Session,
        kind: EventKind,
        progress: Progress,
        mine: Contribution,
        r: Option<we::Reward>,
        xp_line: &str,
    ) {
        if let Some((mut old, _)) = s.coop.wev.results.take() {
            old.queue_free();
        }
        let mut root = Control::new_alloc();
        root.set_anchors_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("ToastPanel");
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 2);
        let line = |text: &str, color: Color| {
            let mut l = Label::new_alloc();
            l.set_text(text);
            l.add_theme_font_size_override("font_size", theme::FONT);
            l.add_theme_color_override("font_color", color);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l
        };
        let done = progress.done;
        col.add_child(&line(
            &format!(
                "{} {}",
                kind.name(),
                if done { "complete!" } else { "is over" }
            ),
            theme::COL_ACCENT,
        ));
        col.add_child(&line(
            &format!(
                "{} / {} with {} player{}",
                progress.progress,
                progress.goal,
                progress.participants,
                if progress.participants == 1 { "" } else { "s" }
            ),
            theme::text(),
        ));
        let what = match kind {
            EventKind::Rush => format!("{} gathered", mine.gathered),
            _ => format!("{} kills", mine.kills),
        };
        let revives = if mine.revives > 0 {
            format!(", {} revives", mine.revives)
        } else {
            String::new()
        };
        col.add_child(&line(
            &format!(
                "Your part: {what}{revives}, {}:{:02} there",
                (mine.present as u32) / 60,
                (mine.present as u32) % 60
            ),
            theme::dim(),
        ));
        match r {
            Some(r) => {
                col.add_child(&line(
                    &format!(
                        "Share {:.0}%   +{} coins   +{} XP{}",
                        r.share * 100.0,
                        r.coins,
                        r.xp,
                        if r.loot_rolls > 0 {
                            format!("   {} event cache", r.loot_rolls)
                        } else {
                            String::new()
                        }
                    ),
                    theme::COL_ACCENT,
                ));
                if !xp_line.is_empty() {
                    col.add_child(&line(xp_line, theme::dim()));
                }
            }
            None => col.add_child(&line("You took no part: no reward this time", theme::dim())),
        }
        col.add_child(&line(
            &super::coop::hint_line(&[("confirm", "close")]),
            theme::dim(),
        ));
        panel.add_child(&col);
        panel.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        root.add_child(&panel);
        s.coop.wev.layer.add_child(&root);
        panel.reset_size();
        let size = panel.get_size();
        // Low in the middle: under the player, clear of the skill toasts up top.
        panel.set_position(Vector2::new(((640.0 - size.x) / 2.0).round(), 222.0));
        s.coop.wev.results = Some((root, crate::nodes::notices::secs(RESULTS_SECS)));
    }

    fn wev_results_tick(&mut self, s: &mut Session, dt: f32) {
        let Some((_, t)) = &mut s.coop.wev.results else {
            return;
        };
        *t -= dt;
        let close = *t <= 0.0
            || godot::classes::Input::singleton().is_action_just_pressed("ui_accept")
            || godot::classes::Input::singleton().is_action_just_pressed("ui_cancel");
        if close && let Some((mut root, _)) = s.coop.wev.results.take() {
            root.queue_free();
        }
    }

    /// The authority runs the event: scaling, spawns, the hunt elite, sharing the state.
    fn wev_authority(&mut self, s: &mut Session, dt: f32, players: u32) {
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished {
            return;
        }
        let before = a.progress;
        a.progress.grow(a.kind, players);
        a.synced = true;
        let kind = a.kind;
        let want = kind.concurrent(a.progress.participants);
        let pool: Vec<EntityId> = (0..POOL_SIZE)
            .map(|i| EntityId(POOL_BASE + i))
            .filter(|id| s.enemies.contains_key(id))
            .collect();
        let alive = pool
            .iter()
            .filter(|id| s.enemies.get(id).is_some_and(|e| e.bind().alive()))
            .count() as u32;
        a.spawn_t -= dt;
        let left = a.progress.goal.saturating_sub(a.progress.progress);
        let spawn = match kind {
            // (No more than are still needed, unless nothing has fallen for a while: one stuck
            // out of reach must not stall the vigil.)
            EventKind::Vigil => {
                alive < want && (alive < left || a.spawn_t <= -15.0) && a.spawn_t <= 0.0
            }
            EventKind::Hunt => alive < want && a.spawn_t <= 0.0,
            EventKind::Rush => false,
        };
        if spawn && !pool.is_empty() {
            a.spawn_t = SPAWN_EVERY;
            let n = pool.len() as u32;
            let quarry = s.coop.wev.quarry;
            // The hunt starts with its quarry; then the next dormant one, round robin.
            let pick = if kind == EventKind::Hunt
                && let Some(q) = quarry
                && s.enemies.get(&q).is_some_and(|e| !e.bind().alive())
                && a.progress.progress == 0
            {
                Some(q)
            } else {
                (0..n)
                    .map(|k| pool[((a.next_pool + k) % n) as usize])
                    .find(|id| {
                        Some(*id) != quarry.filter(|_| kind == EventKind::Hunt)
                            && s.enemies.get(id).is_some_and(|e| !e.bind().alive())
                    })
            };
            if let Some(id) = pick {
                a.next_pool = (id.0 - POOL_BASE + 1) % n;
                let k = a.next_pool as usize;
                // On the event ground: at its ends, so they walk in to the beacon.
                let at = s.coop.wev.site.as_ref().map(|site| {
                    if kind == EventKind::Hunt && Some(id) == quarry {
                        site.beacon
                    } else {
                        site.spawns[k % site.spawns.len()]
                    }
                });
                if let Some(e) = s.enemies.get_mut(&id) {
                    let flyer = event_flyer(e.bind().brain().def.archetype);
                    let home = e.bind().brain().home;
                    let pos = at.map_or(home, |p| {
                        if flyer {
                            p - V2::new(0.0, FLYER_LIFT)
                        } else {
                            p
                        }
                    });
                    e.bind_mut().activate(pos);
                    let feet = e.bind().feet();
                    s.combat.fx.bind_mut().enemy_spawn(feet);
                    audio::play_at(crate::logic::audio::ev::ENEMY_SPAWNED, feet);
                }
                godot_print!("[event] spawned e={}", id.0);
            }
        }
        // Converge: vigil creatures head for the beacon, the hunt's quarry roams the event
        // ground (on the server clock, so a new authority continues the same way) with its
        // escort around it. Homes aren't replicated: the authority sets them every tick.
        if let Some(site) = s.coop.wev.site.clone() {
            let quarry = s.coop.wev.quarry;
            let quarry_feet = quarry
                .and_then(|q| s.enemies.get(&q))
                .filter(|e| e.bind().alive())
                .map(|e| e.bind().feet());
            let now = super::econ::server_now();
            if kind == EventKind::Hunt && quarry_feet.is_some() {
                let leg = now / we::ROAM_SECS;
                if s.coop.wev.roam_leg != Some(leg) {
                    s.coop.wev.roam_leg = Some(leg);
                    let t = we::roam_target(&site, now);
                    godot_print!("[event] quarry roams leg={leg} to x={:.0}", t.x);
                }
            }
            for id in &pool {
                let Some(e) = s.enemies.get_mut(id) else {
                    continue;
                };
                if !e.bind().alive() {
                    continue;
                }
                let flyer = event_flyer(e.bind().brain().def.archetype);
                let target = match kind {
                    EventKind::Hunt if Some(*id) == quarry => we::roam_target(&site, now),
                    EventKind::Hunt => quarry_feet.unwrap_or(site.beacon),
                    _ => site.beacon,
                };
                let target = if flyer {
                    target - V2::new(0.0, FLYER_LIFT)
                } else {
                    target
                };
                e.bind_mut().set_home(target);
            }
        }
        // The hunt's quarry: a shielded elite five times as tough.
        if kind == EventKind::Hunt
            && let Some(q) = s.coop.wev.quarry
            && let Some(e) = s.enemies.get_mut(&q)
            && e.bind().alive()
            && e.bind().elite() == Elite::None
        {
            e.bind_mut().set_elite(Elite::Shielded);
            let base = e.bind().base_max_hp();
            let players = s.combat.scale_players.max(1);
            let max = crate::logic::coop::scaled_max_hp(base, players, &s.combat.tuning.coop);
            let max = (max as f32 * kind.elite_hp_mul()) as i32;
            e.bind_mut().rescale(max);
            godot_print!("[event] hunt quarry e={} hp={max}", q.0);
        }
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        a.state_t += dt;
        if a.state_t >= STATE_EVERY || a.progress != before {
            a.state_t = 0.0;
            Self::wev_send_state(s);
        }
    }

    fn wev_send_state(s: &Session) {
        let Some(a) = &s.coop.wev.active else { return };
        s.send(ClientMsg::Event(GameEvent::WorldEventState {
            slot: a.slot,
            kind: a.kind.num(),
            progress: a.progress.progress.min(u32::from(u16::MAX)) as u16,
            goal: a.progress.goal.min(u32::from(u16::MAX)) as u16,
            participants: a.progress.participants.min(u32::from(u16::MAX)) as u16,
            done: a.progress.done,
        }));
    }

    /// Someone entered the zone: the authority shares the state at once.
    pub(super) fn wev_on_player_joined(&mut self, s: &mut Session) {
        if s.is_authority() && s.coop.wev.active.as_ref().is_some_and(|a| !a.away) {
            Self::wev_send_state(s);
        }
    }

    /// Someone else runs the zone now: they hear how far the event is, in case they came too late
    /// to know. (Whoever is further along is right: `Progress::merge`.)
    pub(super) fn wev_on_new_authority(&mut self, s: &mut Session) {
        if (s.coop.wev.active.as_ref()).is_some_and(|a| !a.away && a.synced) {
            Self::wev_send_state(s);
        }
    }

    /// The authority's state.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wev_on_state(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        slot: u64,
        kind: u8,
        progress: u16,
        goal: u16,
        participants: u16,
        done: bool,
    ) {
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.slot != slot || Some(a.kind.num()) != Some(kind) || a.away {
            return;
        }
        let first = !a.synced;
        a.synced = true;
        a.progress.merge(Progress {
            progress: u32::from(progress),
            goal: u32::from(goal),
            participants: u32::from(participants),
            done,
        });
        if first {
            godot_print!(
                "[event] state from #{}: {progress}/{goal} participants={participants}",
                from.0
            );
        }
        if a.progress.done && !a.finished {
            self.wev_finish(s, "goal");
        }
    }

    /// A gatherer's progress (Glowfall), added by the authority.
    pub(super) fn wev_on_points(&mut self, s: &mut Session, from: PlayerId, slot: u64, n: u16) {
        if !s.is_authority() {
            return;
        }
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.slot != slot || a.finished || a.away {
            return;
        }
        godot_print!("[event] +{n} from #{}", from.0);
        let done = a.progress.add(u32::from(n));
        Self::wev_send_state(s);
        if done {
            self.wev_finish(s, "goal");
        }
    }

    /// Any kill in the zone (every client, from the kill rewards): our contribution, if we
    /// hit it.
    pub(super) fn wev_on_kill(&mut self, s: &mut Session, eid: EntityId) {
        if !is_pool(eid) {
            return;
        }
        let touched = s.skills.trainer.touched(eid.0).0;
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished || a.away {
            return;
        }
        if touched {
            a.mine.kill();
        }
        godot_print!("[event] kill e={} mine={touched}", eid.0);
    }

    /// The authority saw a kill (`enc_on_kill`): event progress.
    pub(super) fn wev_authority_kill(&mut self, s: &mut Session, eid: EntityId) {
        if !is_pool(eid) {
            return;
        }
        let elite = s
            .enemies
            .get(&eid)
            .is_some_and(|e| e.bind().elite() != Elite::None);
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished || a.away {
            return;
        }
        let counts = match a.kind {
            EventKind::Vigil => true,
            EventKind::Hunt => elite,
            EventKind::Rush => false,
        };
        if counts {
            let done = a.progress.add(1);
            Self::wev_send_state(s);
            if done {
                self.wev_finish(s, "goal");
            }
        }
    }

    /// Items we gathered (Glowfall progress and our contribution).
    pub(super) fn wev_on_gathered(&mut self, s: &mut Session, n: u32) {
        let auth = s.is_authority();
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.kind != EventKind::Rush || a.finished || a.away || n == 0 {
            return;
        }
        a.mine.gather(n);
        let slot = a.slot;
        if auth {
            let done = a.progress.add(n);
            Self::wev_send_state(s);
            if done {
                self.wev_finish(s, "goal");
            }
        } else {
            s.send(ClientMsg::Event(GameEvent::WorldEventPoints {
                slot,
                amount: n.min(u32::from(u16::MAX)) as u16,
            }));
        }
    }

    /// We revived someone (counts for the event).
    pub(super) fn wev_on_revive(&mut self, s: &mut Session) {
        if let Some(a) = &mut s.coop.wev.active
            && !a.finished
            && !a.away
        {
            a.mine.revive();
        }
    }

    /// The event ended for us: time up pays at once, a reached goal after a short grace.
    fn wev_finish(&mut self, s: &mut Session, why: &str) {
        if why == "goal"
            && let Some(a) = &mut s.coop.wev.active
            && !a.finished
            && !a.away
        {
            if a.finish_in.is_none() {
                a.finish_in = Some(0.75);
                godot_print!("[event] goal reached slot={}", a.slot);
            }
            return;
        }
        self.wev_finish_now(s, why);
    }

    // -----------------------------------------------------------------------------------------
    // Developer tools (`event`)
    // -----------------------------------------------------------------------------------------

    /// The event started by hand that runs now: kind, zone, start second.
    pub(super) fn wev_dev_running(s: &Session) -> Option<(EventKind, String, u64)> {
        s.coop.wev.dev.saved.as_ref()?;
        let c = &s.coop.wev.cfg;
        Some((c.forced_kind?, c.forced_zone.clone()?, c.once?))
    }

    /// It is won or its time is up, and only the schedule isn't back yet.
    pub(super) fn wev_dev_over(s: &Session) -> bool {
        let w = &s.coop.wev;
        let won = |a: &Active| a.finished || a.progress.done;
        let end = (w.cfg.once.zip(w.cfg.forced_kind)).map(|(at, k)| at + w.cfg.duration(k));
        w.active.as_ref().is_some_and(won) || end.is_some_and(|t| super::econ::server_now() >= t)
    }

    /// When an event started by hand now begins (never the second an earlier one did: that is
    /// its id).
    pub(super) fn wev_dev_next(s: &Session) -> u64 {
        super::econ::server_now().max(s.coop.wev.dev.last + 1)
    }

    /// Runs one event from `start` instead of the schedule (every client of the zone gets the
    /// same three values, so they all see the same event). False: it already runs or ran.
    pub(super) fn wev_dev_start(
        &mut self,
        s: &mut Session,
        kind: EventKind,
        zone: &str,
        start: u64,
    ) -> bool {
        if start <= s.coop.wev.dev.last {
            return false;
        }
        self.wev_dev_stop(s);
        s.coop.wev.dev.last = start;
        s.coop.wev.dev.done_t = 0.0;
        // Our part in the scheduled event waits until this one is over.
        if let Some(a) = s.coop.wev.active.take() {
            if !a.finished {
                let k = key(&s.coop.wev.cfg, a.slot);
                self.character.coop.events.remember(k, a.mine);
            }
            if a.glowfall {
                self.prof_glowfall(s, false);
            }
        }
        let events = &mut self.character.coop.events;
        events.forget(we::DEV_PERIOD, Some(start));
        let mine = events.current.filter(|(k, _)| k.period != we::DEV_PERIOD);
        let old = std::mem::replace(&mut s.coop.wev.cfg, ScheduleCfg::dev(kind, zone, start));
        s.coop.wev.dev.saved = Some(Replaced {
            cfg: old,
            announced: s.coop.wev.announced,
            mine,
        });
        s.coop.wev.sched = None;
        godot_print!(
            "[event] dev event slot={start} kind={} zone={zone}",
            kind.id()
        );
        true
    }

    /// Ends the running dev event's time now: everyone is paid by its progress.
    pub(super) fn wev_dev_end(s: &mut Session) {
        if let Some(start) = s.coop.wev.cfg.once {
            let ran = super::econ::server_now().saturating_sub(start).max(1);
            s.coop.wev.cfg.duration = Some(ran);
            s.coop.wev.sched = None;
        }
    }

    /// A quarter of the goal, as if everyone here had done it. `None`: no event runs here.
    pub(super) fn wev_dev_advance(&mut self, s: &mut Session) -> Option<Progress> {
        let auth = s.is_authority();
        let a = s.coop.wev.active.as_mut()?;
        if a.finished || a.away {
            return None;
        }
        let n = a.progress.goal.div_ceil(4).max(1);
        match a.kind {
            EventKind::Rush => a.mine.gather(n),
            _ => (0..n).for_each(|_| a.mine.kill()),
        }
        if auth {
            let done = a.progress.add(n);
            Self::wev_send_state(s);
            if done {
                self.wev_finish(s, "goal");
            }
        }
        s.coop.wev.active.as_ref().map(|a| a.progress)
    }

    /// Per tick: once the dev event is over (or its results were up a while), the schedule
    /// comes back.
    pub(super) fn wev_dev_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(start) = s.coop.wev.dev.saved.as_ref().and(s.coop.wev.cfg.once) else {
            return;
        };
        let cfg = &s.coop.wev.cfg;
        let dur = cfg.forced_kind.map_or(0, |k| cfg.duration(k));
        let over = super::econ::server_now() >= start + dur;
        let done = match &s.coop.wev.active {
            Some(a) => a.finished,
            None => over,
        };
        if done || over {
            s.coop.wev.dev.done_t += dt;
        }
        if s.coop.wev.dev.done_t >= 3.0 {
            self.wev_dev_stop(s);
        }
    }

    /// Back to the schedule, with our part in its event as it was.
    fn wev_dev_stop(&mut self, s: &mut Session) {
        let Some(old) = s.coop.wev.dev.saved.take() else {
            return;
        };
        if s.coop.wev.active.take().is_some_and(|a| a.glowfall) {
            self.prof_glowfall(s, false);
        }
        s.coop.wev.cfg = old.cfg;
        s.coop.wev.announced = old.announced;
        s.coop.wev.sched = None;
        let events = &mut self.character.coop.events;
        events.forget(we::DEV_PERIOD, None);
        if events.current.is_none() {
            events.current = old.mine;
        }
        self.save_character();
        godot_print!("[event] dev event over: the schedule is back");
    }

    /// Pays ourselves from our contribution (once per event per character).
    fn wev_finish_now(&mut self, s: &mut Session, why: &str) {
        let Some(a) = &mut s.coop.wev.active else {
            return;
        };
        if a.finished {
            return;
        }
        a.finished = true;
        let (slot, kind, progress, mine) = (a.slot, a.kind, a.progress, a.mine);
        // Once per event per character (saved): a reconnect or a second client can't pay it
        // again.
        if !self
            .character
            .coop
            .events
            .mark_paid(key(&s.coop.wev.cfg, slot))
        {
            godot_print!("[event] finished slot={slot}: already paid");
            return;
        }
        let level = crate::logic::balance::balance().zone_level(&s.zone.zone_id);
        let allies = !s.remotes.is_empty() || progress.participants > 1;
        let dur = s.coop.wev.cfg.duration(kind) as f32;
        let reward = we::reward(kind, &progress, &mine, level, dur);
        godot_print!(
            "[event] finished slot={slot} kind={} why={why} done={} {}/{} participants={} points={:.0} present={:.0}s",
            kind.id(),
            progress.done,
            progress.progress,
            progress.goal,
            progress.participants,
            mine.points,
            mine.present
        );
        let Some(r) = reward else {
            godot_print!("[event] no reward (took no part)");
            Self::wev_results_show(s, kind, progress, mine, None, "");
            self.save_character();
            return;
        };
        self.character.earn(r.coins);
        let skill = match kind {
            EventKind::Rush => None,
            _ => self.weapon_skill_id(),
        };
        if allies {
            self.skills_flat(
                s,
                crate::logic::skills::xp::ids::KINSHIP,
                (crate::logic::party::EVENT_WITH_ALLIES_XP + r.xp / 2) as f32,
            );
        }
        let main = if allies { r.xp / 2 } else { r.xp };
        match &skill {
            Some(sk) => self.skills_flat(s, sk, main as f32),
            None => self.skills_flat(s, crate::logic::skills::xp::ids::GLEANING, main as f32),
        }
        let feet = s.player.bind().feet();
        for _ in 0..r.loot_rolls {
            self.on_kill_loot(s, feet, None, level, true);
        }
        let grant = crate::logic::cosmetic_catalog::grant_event;
        if progress.done && self.with_account(|_, a| !grant(a).is_empty()) == Ok(true) {
            self.econ_mark_dirty();
        }
        s.quests.push(crate::logic::quests::QuestEvent::WorldEvent {
            kind: kind.id().to_owned(),
            allies,
            done: progress.done,
        });
        godot_print!(
            "[event] reward coins={} xp={} loot={} share={:.2} allies={allies}",
            r.coins,
            r.xp,
            r.loot_rolls,
            r.share
        );
        let sk_name = |id: &str| {
            crate::logic::skills::data::skills()
                .skill(id)
                .map_or_else(|| id.to_owned(), |d| d.name.clone())
        };
        let main_name = sk_name(
            skill
                .as_deref()
                .unwrap_or(crate::logic::skills::xp::ids::GLEANING),
        );
        let xp_line = if allies {
            format!("XP: {main_name} and Kinship")
        } else {
            format!("XP: {main_name}")
        };
        Self::wev_results_show(s, kind, progress, mine, Some(r), &xp_line);
        audio::play(if progress.done {
            crate::logic::audio::ev::EVENT_FANFARE
        } else {
            crate::logic::audio::ev::EVENT_FAIL
        });
        self.sync_character(s);
        self.save_character();
    }
}
