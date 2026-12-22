//! Performance instrumentation (engine-free): per-system time spans, a Rust allocation counter
//! and frame-time statistics. Used by the perf harness (`--perf-harness`, `nodes/perf.rs`),
//! the `--perf-log` lines and the F3 debug overlay; see `docs/PERFORMANCE.md`.
//!
//! Spans cost two `Instant::now()` calls only while instrumentation is on
//! ([`set_enabled`]); otherwise a span is a thread-local flag check.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// The systems a frame's work is split into (session tick phases plus engine-side work).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sys {
    /// Draining and handling network events (decode happens on the network thread).
    Net,
    /// Input, the local player, combat after the player, skills, interaction.
    Player,
    /// Zone flow: exits, props, hazards, lighting assignment, tours.
    Zone,
    /// NPCs, dialogue and quests.
    Quests,
    /// Resource nodes and gathering.
    Prof,
    /// Enemy AI / puppets (`combat_enemies`) and contact damage.
    Enemies,
    /// Projectiles, elites, bosses (`enc_tick`).
    Encounter,
    /// Abilities, statuses, kit HUD.
    Kit,
    /// Remote player puppets (interpolation, rigs).
    Remotes,
    /// Remote audio, downed / revive, camera, music, combat HUD.
    Post,
    /// Party markers, pings, trades, world events.
    Coop,
    /// Loot, chests, potions and the HUD.
    Hud,
    /// Outgoing snapshots, social, status log.
    Send,
    /// The light pool assignment (part of `Zone`).
    Lighting,
    /// Main-thread work for looks (character sheets): gathering layers, uploading textures,
    /// or a whole composition when one is needed at once.
    Compose,
    /// Decoding and composing a look on a worker thread (events only).
    ComposeBg,
    /// Writing a save file (on whichever thread does it).
    Save,
    /// Building a zone (tiles, props, enemies) on entry.
    ZoneLoad,
    /// The whole game tick (`Game::physics_process`), everything above included.
    Tick,
}

pub const SYS_COUNT: usize = 19;

impl Sys {
    pub const ALL: [Sys; SYS_COUNT] = [
        Sys::Net,
        Sys::Player,
        Sys::Zone,
        Sys::Quests,
        Sys::Prof,
        Sys::Enemies,
        Sys::Encounter,
        Sys::Kit,
        Sys::Remotes,
        Sys::Post,
        Sys::Coop,
        Sys::Hud,
        Sys::Send,
        Sys::Lighting,
        Sys::Compose,
        Sys::ComposeBg,
        Sys::Save,
        Sys::ZoneLoad,
        Sys::Tick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Sys::Net => "net",
            Sys::Player => "player",
            Sys::Zone => "zone",
            Sys::Quests => "quests",
            Sys::Prof => "prof",
            Sys::Enemies => "enemies",
            Sys::Encounter => "encounter",
            Sys::Kit => "kit",
            Sys::Remotes => "remotes",
            Sys::Post => "post",
            Sys::Coop => "coop",
            Sys::Hud => "hud",
            Sys::Send => "send",
            Sys::Lighting => "lighting",
            Sys::Compose => "compose",
            Sys::ComposeBg => "compose_bg",
            Sys::Save => "save",
            Sys::ZoneLoad => "zone_load",
            Sys::Tick => "tick",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static ACC: RefCell<[u64; SYS_COUNT]> = const { RefCell::new([0; SYS_COUNT]) };
    /// Rust allocations made inside each system's spans (any thread meanwhile, but the
    /// network thread allocates little).
    static ALLOC_ACC: RefCell<[u64; SYS_COUNT]> = const { RefCell::new([0; SYS_COUNT]) };
}

/// Turns span timing on or off for this thread (the game thread).
pub fn set_enabled(on: bool) {
    ON.with(|c| c.set(on));
}

pub fn enabled() -> bool {
    ON.with(Cell::get)
}

/// Times its scope into `sys` (when enabled). `let _s = perf::span(Sys::Enemies);`
#[must_use = "a span measures until it is dropped"]
pub struct Span {
    sys: Sys,
    start: Option<(Instant, u64)>,
}

pub fn span(sys: Sys) -> Span {
    Span {
        sys,
        start: enabled().then(|| (Instant::now(), allocs().0)),
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some((t, a)) = self.start {
            add(self.sys, t.elapsed().as_nanos() as u64);
            let n = allocs().0 - a;
            ALLOC_ACC.with(|acc| acc.borrow_mut()[self.sys.index()] += n);
        }
    }
}

thread_local! {
    /// When this frame's game tick started and ended (hitch reports: what the engine did
    /// around it).
    static TICK_AT: Cell<Option<(Instant, Instant)>> = const { Cell::new(None) };
}

/// Records the game tick's start and end (when enabled).
pub fn tick_done(start: Instant) {
    if enabled() {
        TICK_AT.with(|c| c.set(Some((start, Instant::now()))));
    }
}

/// This frame's game tick (start, end), once.
pub fn take_tick_at() -> Option<(Instant, Instant)> {
    TICK_AT.with(Cell::take)
}

/// Allocations per system since the last call (and resets them).
pub fn take_allocs() -> [u64; SYS_COUNT] {
    ALLOC_ACC.with(|a| std::mem::replace(&mut *a.borrow_mut(), [0; SYS_COUNT]))
}

/// Adds `ns` to `sys` (when enabled).
pub fn add(sys: Sys, ns: u64) {
    if enabled() {
        ACC.with(|a| a.borrow_mut()[sys.index()] += ns);
    }
}

/// Nanoseconds per system since the last call (and resets them).
pub fn take() -> [u64; SYS_COUNT] {
    ACC.with(|a| std::mem::replace(&mut *a.borrow_mut(), [0; SYS_COUNT]))
}

// ---------------------------------------------------------------------------------------------
// One-off events (a composition, a zone load, a save) and what is in the scene
// ---------------------------------------------------------------------------------------------

/// Most recent one-off timings kept (oldest dropped).
const EVENTS_KEPT: usize = 4096;

static EVENTS: std::sync::Mutex<Vec<(Sys, f64)>> = std::sync::Mutex::new(Vec::new());

/// Records a one-off cost of `ms` milliseconds (always on: these are rare). Any thread.
pub fn event(sys: Sys, ms: f64) {
    if let Ok(mut v) = EVENTS.lock() {
        if v.len() >= EVENTS_KEPT {
            v.remove(0);
        }
        v.push((sys, ms));
    }
}

/// The recorded one-off timings of `sys` (milliseconds), oldest first.
pub fn events(sys: Sys) -> Vec<f64> {
    EVENTS.lock().map_or_else(
        |_| Vec::new(),
        |v| {
            v.iter()
                .filter(|(s, _)| *s == sys)
                .map(|(_, ms)| *ms)
                .collect()
        },
    )
}

/// What the current scene holds (written by the session every tick; read by the overlay and
/// the harness).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Scene {
    pub remotes: u32,
    pub enemies: u32,
    /// Pooled lights switched on this frame.
    pub lights: u32,
    /// Living enemies simulated or puppeted this tick (`enemies` also counts the dead ones
    /// waiting to come back and dormant boss minions).
    pub enemies_active: u32,
}

thread_local! {
    static SCENE: Cell<Scene> = const { Cell::new(Scene { remotes: 0, enemies: 0, lights: 0, enemies_active: 0 }) };
}

pub fn scene() -> Scene {
    SCENE.with(Cell::get)
}

pub fn update_scene(f: impl FnOnce(&mut Scene)) {
    SCENE.with(|c| {
        let mut s = c.get();
        f(&mut s);
        c.set(s);
    });
}

// ---------------------------------------------------------------------------------------------
// Allocation counter
// ---------------------------------------------------------------------------------------------

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);

/// Counts Rust heap allocations (every thread) on top of the system allocator: one relaxed
/// atomic add per allocation. Godot's own allocations are not seen.
pub struct CountingAlloc;

// The global allocator has to be an `unsafe impl`; it only forwards to `System`.
#[allow(unsafe_code)]
unsafe impl std::alloc::GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { std::alloc::System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(new as u64, Ordering::Relaxed);
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { std::alloc::System.realloc(ptr, layout, new) }
    }
}

/// Hands memory the allocator keeps after a burst of large, short-lived buffers back to the OS
/// (glibc `malloc_trim`; nothing elsewhere). Looks composed on worker threads free a few MB
/// each, and glibc's growing mmap threshold kept all of it resident (+75 MB of RSS after thirty
/// players arrived). Takes about a millisecond; called when a burst of compositions is done.
pub fn trim_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // The C library's own function, no arguments to get wrong.
        #[allow(unsafe_code)]
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        #[allow(unsafe_code)]
        // SAFETY: `malloc_trim` only releases free memory; it is thread-safe.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// Rust allocations (count, bytes) since start, every thread.
pub fn allocs() -> (u64, u64) {
    (
        ALLOCS.load(Ordering::Relaxed),
        ALLOC_BYTES.load(Ordering::Relaxed),
    )
}

// ---------------------------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------------------------

/// Distribution summary of a series (same unit as the samples).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Summary {
    pub n: usize,
    pub avg: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

impl Summary {
    pub fn of(samples: &[f64]) -> Self {
        if samples.is_empty() {
            return Self::default();
        }
        let mut v = samples.to_vec();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        let at = |q: f64| v[((n as f64 * q) as usize).min(n - 1)];
        Self {
            n,
            avg: v.iter().sum::<f64>() / n as f64,
            p50: at(0.50),
            p95: at(0.95),
            p99: at(0.99),
            max: v[n - 1],
        }
    }

    /// `{"n":..,"avg":..,...}` (values rounded to 3 decimals).
    pub fn json(&self) -> String {
        format!(
            "{{\"n\":{},\"avg\":{:.3},\"p50\":{:.3},\"p95\":{:.3},\"p99\":{:.3},\"max\":{:.3}}}",
            self.n, self.avg, self.p50, self.p95, self.p99, self.max
        )
    }
}

/// Resident set size of this process in bytes (Linux `/proc/self/statm`; 0 elsewhere).
pub fn rss_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4096)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_percentiles() {
        let v: Vec<f64> = (1..=100).map(f64::from).collect();
        let s = Summary::of(&v);
        assert_eq!(s.n, 100);
        assert!((s.avg - 50.5).abs() < 1e-9);
        assert_eq!(s.p50, 51.0);
        assert_eq!(s.p95, 96.0);
        assert_eq!(s.p99, 100.0);
        assert_eq!(s.max, 100.0);
        assert_eq!(Summary::of(&[]), Summary::default());
    }

    #[test]
    fn spans_only_count_when_enabled() {
        set_enabled(false);
        {
            let _s = span(Sys::Enemies);
            std::hint::black_box(0);
        }
        assert_eq!(take()[Sys::Enemies as usize], 0);
        set_enabled(true);
        {
            let _s = span(Sys::Enemies);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(take()[Sys::Enemies as usize] >= 1_000_000);
        assert_eq!(take()[Sys::Enemies as usize], 0);
        set_enabled(false);
        for (i, s) in Sys::ALL.iter().enumerate() {
            assert_eq!(s.index(), i);
        }
    }

    #[test]
    fn allocations_are_counted() {
        let (a, _) = allocs();
        let v: Vec<u8> = Vec::with_capacity(64);
        std::hint::black_box(&v);
        assert!(allocs().0 > a);
    }
}
