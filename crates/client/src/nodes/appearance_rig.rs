//! `AppearanceRig`: draws a layered paper-doll character.
//!
//! Every look is composed on the CPU into **one** sheet (`logic/compose.rs`: each layer's
//! greyscale / own-colour sheet, dyed through its `_dye.png` mask channels, stacked back to
//! front) plus an emissive glow sheet, uploaded as two textures and shared by every character
//! wearing the same look (`COMPOSED` cache, keyed by the resolved layers). A dressed character
//! therefore costs two sprites (one draw call each, the glow only when something glows) instead
//! of one per layer, which keeps a crowd of 16+ players cheap.
//!
//! Layer sheets are imported as Godot `Image` resources (no GPU round trip; works headless and
//! in exported builds). When no art exists at all it falls back to placeholder `Polygon2D`s so
//! the pipeline works before any art.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use coop_protocol::{AnimState, Appearance, Slot};
use coop_sim::weapon::WeaponClass;
use godot::classes::file_access::ModeFlags;
use godot::classes::image::Format;
use godot::classes::{
    FileAccess, Image, ImageTexture, Node2D, Polygon2D, ResourceLoader, Sprite2D,
};
use godot::prelude::*;

use super::{color, rect_points};
use crate::logic::compose::{Done, Job, JobLayer, Pixels, Pool, Src, run_job, strip_gdim};
use crate::logic::cosmetic_catalog::weapon_variant_class;
use crate::logic::moves::{ClassMoves, Move, PackIndex, Swing, Trail, is_attack};
use crate::logic::paperdoll::{
    AnimSheet, LayerSpec, RenderLayer, placeholder_rects, render_layers, stance_row,
};
use crate::logic::photo::Pose;
use crate::logic::skills::data::class_key;

/// Placeholder weapon pivot (the hand), relative to the feet anchor.
const WEAPON_HAND: Vector2 = Vector2::new(5.0, -26.0);

const MANIFEST_PATH: &str = "res://assets/characters/anim.json";
/// Decoded layer sheets kept in memory (a base sheet 1.8 MB, its part of a weapon's moves 0.2 MB).
const SHEET_CACHE: usize = 80;
/// Composed looks kept alive for reuse.
const LOOK_CACHE: usize = 64;
/// Of those, looks no character wears any more (kept for someone changing back, or the next
/// player in the same outfit). Each look is 1.2-2.4 MB of texture memory: keeping every look
/// ever seen made a long session's memory climb by ~2.4 MB per outfit change.
const UNUSED_LOOKS: usize = 8;

static LAYERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--layered-rig`: draw one sprite per layer like the old renderer (performance comparisons).
pub fn set_layered(on: bool) {
    LAYERED.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn layered() -> bool {
    LAYERED.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    static LAYER_TEX: RefCell<HashMap<String, Gd<ImageTexture>>> = RefCell::new(HashMap::new());
}

/// One texture per layer sheet (the `--layered-rig` comparison path).
fn layer_texture(path: &str) -> Option<Gd<ImageTexture>> {
    if let Some(t) = LAYER_TEX.with(|m| m.borrow().get(path).cloned()) {
        return Some(t);
    }
    let px = godot_image(path)?;
    let img = Image::create_from_data(
        px.w as i32,
        px.h as i32,
        false,
        Format::RGBA8,
        &PackedByteArray::from(px.rgba.as_slice()),
    )?;
    let tex = ImageTexture::create_from_image(&img)?;
    LAYER_TEX.with(|m| m.borrow_mut().insert(path.to_owned(), tex.clone()));
    Some(tex)
}

/// A composed look: the sheet and (if anything glows) the glow sheet.
#[derive(Clone)]
pub struct ComposedLook {
    pub sheet: Gd<ImageTexture>,
    pub glow: Option<Gd<ImageTexture>>,
    /// Layers that had art.
    pub art_layers: usize,
    /// Rows of cells: the base sheet's, then the weapon's moves.
    pub rows: u32,
}

/// Decoded RGBA8 pixels and the tick they were last used.
type CachedImage = (Pixels, u64);

thread_local! {
    static SHEET: RefCell<Option<AnimSheet>> = const { RefCell::new(None) };
    static EXISTS: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    static LOGGED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// path -> decoded pixels, with a use counter for eviction.
    static IMAGES: RefCell<HashMap<String, CachedImage>> = RefCell::new(HashMap::new());
    /// Composed looks: (textures, last use tick, frame it was finished in).
    static COMPOSED: RefCell<HashMap<u64, (ComposedLook, u64, u64)>> = RefCell::new(HashMap::new());
    /// Frames seen by `pump` (a just-finished look is kept until its rigs had a frame to take it).
    static FRAME: RefCell<u64> = const { RefCell::new(0) };
    static TICK: RefCell<u64> = const { RefCell::new(0) };
    static STATS: RefCell<(u64, u64)> = const { RefCell::new((0, 0)) };
    /// Imported file of each sheet (from its `.import` remap; `None` = read it through Godot).
    static IMPORTED: RefCell<HashMap<String, Option<String>>> = RefCell::new(HashMap::new());
    /// Background composition: the worker pool, looks being composed, looks without art.
    static POOL: RefCell<Option<Pool>> = const { RefCell::new(None) };
    static PENDING: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    /// Requested looks whose layer files are still to be read (a few per frame, by `pump`).
    static QUEUE: RefCell<std::collections::VecDeque<(u64, Vec<LayerSpec>)>> =
        const { RefCell::new(std::collections::VecDeque::new()) };
    static NO_ART: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    /// What the weapon moves' packs hold, by class key (`None`: no such pack, or not ours).
    static PACKS: RefCell<HashMap<&'static str, Option<PackIndex>>> = RefCell::new(HashMap::new());
}

/// Worker threads composing looks in the background.
const WORKERS: usize = 2;
/// Main-thread time per frame for reading queued looks' layer files and for turning finished
/// looks into textures (at least one of each per frame always goes ahead).
const UPLOAD_BUDGET_MS: f64 = 3.0;

fn tick() -> u64 {
    TICK.with(|t| {
        *t.borrow_mut() += 1;
        *t.borrow()
    })
}

/// Composition cache statistics: (looks composed, cache hits).
pub fn compose_stats() -> (u64, u64) {
    STATS.with(|s| *s.borrow())
}

/// Frees cached images and textures and stops the workers (on exit).
pub fn release() {
    IMAGES.with(|m| m.borrow_mut().clear());
    COMPOSED.with(|m| m.borrow_mut().clear());
    LAYER_TEX.with(|m| m.borrow_mut().clear());
    PENDING.with(|m| m.borrow_mut().clear());
    QUEUE.with(|m| m.borrow_mut().clear());
    // Joins the workers (they finish the job in hand).
    POOL.with(|p| p.borrow_mut().take());
}

/// Animation manifest, loaded once from `anim.json` if present (spec defaults otherwise).
pub fn anim_sheet() -> AnimSheet {
    SHEET.with(|s| {
        s.borrow_mut()
            .get_or_insert_with(|| {
                if !FileAccess::file_exists(MANIFEST_PATH) {
                    return AnimSheet::default();
                }
                let text = FileAccess::get_file_as_string(MANIFEST_PATH).to_string();
                AnimSheet::from_json(&text).unwrap_or_else(|e| {
                    godot_warn!("{MANIFEST_PATH}: {e}; using default layout");
                    AnimSheet::default()
                })
            })
            .clone()
    })
}

fn log_sheet_once(path: &str) {
    LOGGED.with(|l| {
        if l.borrow_mut().insert(path.to_owned()) {
            godot_print!("[art] using sprite sheet {path}");
        }
    });
}

pub fn resource_exists(path: &str) -> bool {
    EXISTS.with(|m| {
        *m.borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| ResourceLoader::singleton().exists(path))
    })
}

fn cached_image(path: &str) -> Option<Pixels> {
    let now = tick();
    IMAGES.with(|m| {
        m.borrow_mut().get_mut(path).map(|e| {
            e.1 = now;
            e.0.clone()
        })
    })
}

fn cache_image(path: &str, px: Pixels) {
    let now = tick();
    IMAGES.with(|m| {
        let mut m = m.borrow_mut();
        if !m.contains_key(path)
            && m.len() >= SHEET_CACHE
            && let Some(old) = m.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone())
        {
            m.remove(&old);
        }
        m.insert(path.to_owned(), (px, now));
    });
}

/// RGBA8 pixels of an image resource decoded by Godot (cached), or `None` if it does not
/// exist. The fallback when an imported file can't be read directly, and the reference the
/// composition check compares with.
fn godot_image(path: &str) -> Option<Pixels> {
    if !resource_exists(path) {
        return None;
    }
    if let Some(hit) = cached_image(path) {
        return Some(hit);
    }
    let px = godot_decode(path)?;
    cache_image(path, px.clone());
    Some(px)
}

/// PNG bytes decoded by Godot.
fn godot_png(bytes: &[u8]) -> Option<Pixels> {
    let mut img = Image::new_gd();
    let ok = img.load_png_from_buffer(&PackedByteArray::from(bytes));
    (ok == godot::global::Error::OK).then(|| rgba8(img))
}

fn godot_decode(path: &str) -> Option<Pixels> {
    let img = match godot::tools::try_load::<Image>(path) {
        Ok(i) => i,
        Err(e) => {
            godot_warn!("failed to load {path} as an Image: {e}");
            return None;
        }
    };
    Some(rgba8(img))
}

fn rgba8(mut img: Gd<Image>) -> Pixels {
    if img.get_format() != Format::RGBA8 {
        img.convert(Format::RGBA8);
    }
    Pixels {
        w: img.get_width() as u32,
        h: img.get_height() as u32,
        rgba: Arc::new(img.get_data().to_vec()),
    }
}

/// The imported `.image` file behind `path` (Godot's `GDIM` wrapper around the PNG), from
/// the `.import` remap next to it.
fn imported_file(path: &str) -> Option<String> {
    IMPORTED.with(|m| {
        m.borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| {
                let remap = format!("{path}.import");
                if !FileAccess::file_exists(&remap) {
                    return None;
                }
                let text = FileAccess::get_file_as_string(&remap).to_string();
                let line = text.lines().find(|l| l.starts_with("path="))?;
                let p = line.trim_start_matches("path=").trim_matches('"');
                (p.ends_with(".image") && FileAccess::file_exists(p)).then(|| p.to_owned())
            })
            .clone()
    })
}

/// A layer image for a job: cached pixels, else the PNG inside its imported file (decoded by
/// the job), else decoded by Godot now. `None` if it doesn't exist.
fn job_src(path: &str) -> Option<Src> {
    if !resource_exists(path) {
        return None;
    }
    if let Some(px) = cached_image(path) {
        return Some(Src::Pixels(px));
    }
    if let Some(file) = imported_file(path) {
        let bytes = FileAccess::get_file_as_bytes(&file).to_vec();
        if let Some((png, "png")) = strip_gdim(&bytes) {
            return Some(Src::Png(Arc::new(png.to_vec())));
        }
    }
    godot_image(path).map(Src::Pixels)
}

fn pack_path(class: &str) -> String {
    format!("res://assets/characters/moves/{class}.pack")
}

/// A part's picture out of a class's pack (`stem` as the base sheet's file name).
fn packed(class: &'static str, stem: &str) -> Option<Src> {
    let path = pack_path(class);
    let key = format!("{path}:{stem}");
    if let Some(px) = cached_image(&key) {
        return Some(Src::Pixels(px));
    }
    let (at, len) = PACKS.with(|m| {
        m.borrow_mut()
            .entry(class)
            .or_insert_with(|| {
                let mut f = FileAccess::open(&path, ModeFlags::READ)?;
                let mut head = f.get_buffer(PackIndex::HEAD as i64).to_vec();
                let n = PackIndex::length(&head)? as u64;
                if n > f.get_length() {
                    return None;
                }
                head.extend(f.get_buffer(n as i64).as_slice());
                PackIndex::parse(&head)
            })
            .as_ref()
            .and_then(|p| p.files.get(stem).copied())
    })?;
    let mut f = FileAccess::open(&path, ModeFlags::READ)?;
    f.seek(at);
    Some(Src::Png(Arc::new(f.get_buffer(len as i64).to_vec())))
}

/// The weapon class whose own moves a look carries: that of the weapon it shows (only on a body:
/// dress forms don't fight).
fn moves_of(specs: &[LayerSpec]) -> Option<&'static str> {
    let has = |l| specs.iter().find(|s| s.layer == l);
    has(RenderLayer::Body)?;
    let class = weapon_variant_class(has(RenderLayer::Weapon)?.variant)?;
    let key = class_key(class);
    anim_sheet().moves.contains_key(key).then_some(key)
}

/// The moves of the same layers as `layers`; none at all if a part has no pictures there (it would
/// vanish with every blow).
fn move_layers(specs: &[LayerSpec], layers: &[JobLayer]) -> Vec<JobLayer> {
    let Some(class) = moves_of(specs) else {
        return Vec::new();
    };
    let stem = |path: &str| {
        let file = path.rsplit('/').next().unwrap_or_default();
        file.trim_end_matches(".png").to_owned()
    };
    let more = layers.iter().map(|l| {
        let get = |path: &str| packed(class, &stem(path));
        let name = |path: &str| format!("{}:{}", pack_path(class), stem(path));
        let Some(sheet) = get(&l.sheet_path) else {
            godot_warn!("{}: nothing of it in the {class}'s moves", l.sheet_path);
            return None;
        };
        Some(JobLayer {
            sheet,
            mask: get(&l.mask_path),
            cut: get(&l.cut_path),
            sheet_path: name(&l.sheet_path),
            mask_path: name(&l.mask_path),
            cut_path: name(&l.cut_path),
            ..*l
        })
    });
    more.collect::<Option<Vec<_>>>().unwrap_or_default()
}

fn look_key(specs: &[LayerSpec]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    specs.hash(&mut h);
    h.finish()
}

fn job_of(key: u64, specs: &[LayerSpec]) -> Job {
    let layers: Vec<JobLayer> = specs
        .iter()
        .filter_map(|spec| {
            let sheet_path = spec.layer.sheet_path(spec.variant);
            let sheet = job_src(&sheet_path)?;
            let mask_path = spec.layer.mask_path(spec.variant);
            let mask = job_src(&mask_path);
            let cut_path = spec.layer.cut_path(spec.variant);
            let cut = cut_path.as_deref().and_then(job_src);
            Some(JobLayer {
                sheet_path,
                sheet,
                mask_path,
                mask,
                dyes: spec.dyes,
                pattern: spec.pattern,
                cut_path: cut_path.unwrap_or_default(),
                cut,
                hair: spec.layer.is_hair(),
            })
        })
        .collect();
    let moves = move_layers(specs, &layers);
    Job { key, layers, moves }
}

fn cached_look(key: u64) -> Option<ComposedLook> {
    let now = tick();
    COMPOSED.with(|m| {
        m.borrow_mut().get_mut(&key).map(|e| {
            e.1 = now;
            e.0.clone()
        })
    })
}

/// Turns a finished job into textures and caches it. Returns the look (`None`: no art).
fn finish(done: Done) -> Option<ComposedLook> {
    let t0 = std::time::Instant::now();
    PENDING.with(|p| p.borrow_mut().remove(&done.key));
    for w in &done.warnings {
        godot_warn!("{w}");
    }
    for (path, px) in done.decoded {
        cache_image(&path, px);
    }
    for path in &done.used {
        log_sheet_once(path);
    }
    let Some((out, w, h)) = done.out else {
        NO_ART.with(|n| n.borrow_mut().insert(done.key));
        return None;
    };
    let tex = |bytes: &[u8]| {
        let img = Image::create_from_data(
            w as i32,
            h as i32,
            false,
            Format::RGBA8,
            &PackedByteArray::from(bytes),
        )?;
        ImageTexture::create_from_image(&img)
    };
    let Some(sheet) = tex(&out.rgba) else {
        NO_ART.with(|n| n.borrow_mut().insert(done.key));
        return None;
    };
    let glow = if out.has_glow { tex(&out.glow) } else { None };
    let look = ComposedLook {
        sheet,
        glow,
        art_layers: done.used.len(),
        rows: h / anim_sheet().cell[1].max(1),
    };
    STATS.with(|s| s.borrow_mut().0 += 1);
    let upload_ms = t0.elapsed().as_secs_f64() * 1000.0;
    crate::logic::perf::event(crate::logic::perf::Sys::ComposeBg, done.ms);
    crate::logic::perf::event(crate::logic::perf::Sys::Compose, upload_ms);
    let now = tick();
    COMPOSED.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= LOOK_CACHE
            && let Some(old) = m.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| *k)
        {
            m.remove(&old);
        }
        // Looks only this cache holds (no sprite shows them), oldest first, beyond the few
        // worth keeping.
        let frame = FRAME.with(|f| *f.borrow());
        let mut unused: Vec<(u64, u64)> = m
            .iter()
            .filter(|(_, (l, _, born))| *born + 2 < frame && l.sheet.get_reference_count() <= 1)
            .map(|(k, (_, t, _))| (*t, *k))
            .collect();
        if unused.len() > UNUSED_LOOKS {
            unused.sort_unstable();
            for (_, k) in &unused[..unused.len() - UNUSED_LOOKS] {
                m.remove(k);
            }
        }
        m.insert(done.key, (look.clone(), now, frame));
    });
    Some(look)
}

/// The composed textures of `specs` (cached by look; `None` if no layer has art), composed
/// now on this thread if needed.
pub fn composed(specs: &[LayerSpec]) -> Option<ComposedLook> {
    let key = look_key(specs);
    if let Some(hit) = cached_look(key) {
        STATS.with(|s| s.borrow_mut().1 += 1);
        return Some(hit);
    }
    let t0 = std::time::Instant::now();
    let job = job_of(key, specs);
    let done = run_job(job);
    let look = finish(done);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    crate::logic::perf::event(crate::logic::perf::Sys::Compose, ms);
    look
}

/// Asks for the composed textures of `specs` without blocking: the cached look, or `None`
/// while it is composed on a worker thread ([`pump`] finishes it; [`look_ready`] tells).
fn request(key: u64, specs: &[LayerSpec]) -> Option<ComposedLook> {
    if let Some(hit) = cached_look(key) {
        STATS.with(|s| s.borrow_mut().1 += 1);
        return Some(hit);
    }
    if PENDING.with(|p| p.borrow_mut().insert(key)) {
        QUEUE.with(|q| q.borrow_mut().push_back((key, specs.to_vec())));
    }
    None
}

/// Reads the layer files of the next queued look and hands it to the workers.
fn submit_next() -> bool {
    let Some((key, specs)) = QUEUE.with(|q| q.borrow_mut().pop_front()) else {
        return false;
    };
    let t0 = std::time::Instant::now();
    let job = job_of(key, &specs);
    let rejected = POOL.with(|p| {
        p.borrow_mut()
            .get_or_insert_with(|| Pool::new(WORKERS))
            .submit(job)
            .err()
    });
    crate::logic::perf::event(
        crate::logic::perf::Sys::Compose,
        t0.elapsed().as_secs_f64() * 1000.0,
    );
    if let Some(job) = rejected {
        // No worker threads: compose here.
        finish(run_job(job));
    }
    true
}

/// What became of a requested look.
enum Ready {
    Look(ComposedLook),
    NoArt,
    Waiting,
}

fn look_ready(key: u64) -> Ready {
    if let Some(l) = cached_look(key) {
        return Ready::Look(l);
    }
    if NO_ART.with(|n| n.borrow().contains(&key)) {
        return Ready::NoArt;
    }
    Ready::Waiting
}

/// Once per frame: turns looks the workers finished into textures (within a small time
/// budget; rigs waiting for them pick them up in their next `advance`).
pub fn pump() {
    let _span = crate::logic::perf::span(crate::logic::perf::Sys::Compose);
    FRAME.with(|f| *f.borrow_mut() += 1);
    let t0 = std::time::Instant::now();
    let over = || t0.elapsed().as_secs_f64() * 1000.0 >= UPLOAD_BUDGET_MS;
    let mut finished = false;
    loop {
        let done = POOL.with(|p| p.borrow().as_ref().and_then(Pool::try_recv));
        let Some(done) = done else {
            break;
        };
        finish(done);
        finished = true;
        if over() {
            break;
        }
    }
    if finished && PENDING.with(|p| p.borrow().is_empty()) {
        // The burst is over: give the transient buffers' memory back.
        let t = std::time::Instant::now();
        crate::logic::perf::trim_heap();
        crate::logic::perf::event(
            crate::logic::perf::Sys::Compose,
            t.elapsed().as_secs_f64() * 1000.0,
        );
        return;
    }
    // Hand queued looks to the workers (reading their layer files), within the budget.
    let t1 = std::time::Instant::now();
    while submit_next() {
        if t1.elapsed().as_secs_f64() * 1000.0 >= UPLOAD_BUDGET_MS {
            break;
        }
    }
}

/// Composition check (`--cosmetics-test=compose-check`): composes `specs` with the layers
/// decoded by Godot (the old path) and by the job pipeline; returns whether both agree byte
/// for byte (sheet and glow).
pub fn compose_check(specs: &[LayerSpec]) -> bool {
    let via_godot = Job {
        key: 0,
        layers: specs
            .iter()
            .filter_map(|spec| {
                let sheet_path = spec.layer.sheet_path(spec.variant);
                if !resource_exists(&sheet_path) {
                    return None;
                }
                let mask_path = spec.layer.mask_path(spec.variant);
                let mask = resource_exists(&mask_path)
                    .then(|| godot_decode(&mask_path))
                    .flatten()
                    .map(Src::Pixels);
                let cut_path = spec.layer.cut_path(spec.variant).unwrap_or_default();
                let cut = (!cut_path.is_empty() && resource_exists(&cut_path))
                    .then(|| godot_decode(&cut_path))
                    .flatten()
                    .map(Src::Pixels);
                Some(JobLayer {
                    sheet: Src::Pixels(godot_decode(&sheet_path)?),
                    sheet_path,
                    mask_path,
                    mask,
                    dyes: spec.dyes,
                    pattern: spec.pattern,
                    cut_path,
                    cut,
                    hair: spec.layer.is_hair(),
                })
            })
            .collect(),
        moves: Vec::new(),
    };
    let mut via_godot = via_godot;
    via_godot.moves = move_layers(specs, &via_godot.layers);
    for l in &mut via_godot.moves {
        for src in std::iter::once(&mut l.sheet)
            .chain(&mut l.mask)
            .chain(&mut l.cut)
        {
            // (What the cache has was decoded by the pipeline: then this is no second opinion.)
            if let Src::Png(bytes) = src
                && let Some(px) = godot_png(bytes)
            {
                *src = Src::Pixels(px);
            }
        }
    }
    // The pipeline as the game runs it, from file bytes (not from the cache).
    let via_files = Job {
        key: 0,
        layers: specs
            .iter()
            .filter_map(|spec| {
                let sheet_path = spec.layer.sheet_path(spec.variant);
                let read = |p: &str| -> Option<Src> {
                    let file = imported_file(p)?;
                    let bytes = FileAccess::get_file_as_bytes(&file).to_vec();
                    let (png, _) = strip_gdim(&bytes)?;
                    Some(Src::Png(Arc::new(png.to_vec())))
                };
                let mask_path = spec.layer.mask_path(spec.variant);
                let cut_path = spec.layer.cut_path(spec.variant).unwrap_or_default();
                Some(JobLayer {
                    sheet: read(&sheet_path)?,
                    mask: read(&mask_path),
                    cut: if cut_path.is_empty() {
                        None
                    } else {
                        read(&cut_path)
                    },
                    sheet_path,
                    mask_path,
                    cut_path,
                    dyes: spec.dyes,
                    pattern: spec.pattern,
                    hair: spec.layer.is_hair(),
                })
            })
            .collect(),
        moves: Vec::new(),
    };
    let mut via_files = via_files;
    via_files.moves = move_layers(specs, &via_files.layers);
    let (a, b) = (run_job(via_godot), run_job(via_files));
    match (a.out, b.out) {
        (Some((a, aw, ah)), Some((b, bw, bh))) => {
            (aw, ah) == (bw, bh) && a.rgba == b.rgba && a.glow == b.glow && a.has_glow == b.has_glow
        }
        (None, None) => true,
        _ => false,
    }
}

/// How many variants the wardrobe offers for `slot` (the cosmetics catalogue).
pub fn variant_count(slot: Slot) -> u16 {
    crate::logic::cosmetic_catalog::catalog()
        .variants(slot)
        .max(crate::logic::paperdoll::placeholder_variants(slot))
}

/// A picture held for a photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Posed {
    pub pose: Pose,
    /// Which picture of it.
    pub moment: u32,
    /// The weapon is thrown, not drawn (`Pose::Aim`).
    pub throw: bool,
    /// `None`: as the character looks.
    pub facing: Option<i8>,
}

#[derive(Debug, Clone, Copy)]
struct Blow {
    swing: Swing,
    /// The direction, as an attack animation.
    dir: AnimState,
    t: f32,
    /// Nobody said which swing it is (yet).
    guessed: bool,
    /// Its effect has been asked for ([`AppearanceRig::take_trail`]).
    trailed: bool,
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AppearanceRig {
    base: Base<Node2D>,
    specs: Vec<LayerSpec>,
    /// Composite sprite + glow overlay (art path).
    sprite: Option<Gd<Sprite2D>>,
    glow: Option<Gd<Sprite2D>>,
    art_layers: usize,
    /// Placeholder nodes (no art at all).
    placeholders: Vec<(LayerSpec, Gd<Node2D>)>,
    sheet: AnimSheet,
    anim: AnimState,
    anim_t: f32,
    /// Rows of the look's sheet (more than the base's: it has its weapon's moves).
    rows: u32,
    /// The swing shown, and how long it has been going; it outlasts the attack while the character
    /// stands still (a heavy weapon takes its time).
    blow: Option<Blow>,
    /// The next attack animation is this swing ([`Self::swing`]).
    next: Option<Swing>,
    /// Off the ground.
    air: bool,
    /// Aiming pose over the animation (`PlayerState::aim`).
    aim: u8,
    stance: u8,
    /// Overrides the animation row (dressing-room previews of poses).
    forced_row: Option<String>,
    #[init(val = 1)]
    facing: i8,
    /// A look being composed in the background (`set_appearance_async`): its key and layers.
    pending: Option<(u64, Vec<LayerSpec>)>,
    clothes_only: bool,
    /// Settings -> Access -> Outline: you (set by the local player's own character only).
    pub outline: crate::logic::access::Outline,
    line: super::outline::SpriteOutline,
    /// An instrument in hand (`nodes/music_fx.rs`): it says which frame the body shows.
    held: Option<super::music_fx::Held>,
    /// Photo mode's pose, shown in place of everything else.
    posed: Option<Posed>,
}

#[godot_api]
impl AppearanceRig {
    /// GDScript-facing helper for tools/tests: number of layers in the look.
    #[func]
    pub fn layer_count(&self) -> i32 {
        self.pending
            .as_ref()
            .map_or(self.specs.len(), |(_, s)| s.len()) as i32
    }

    /// GDScript-facing helper: how many layers are drawn from real sprite sheets.
    #[func]
    pub fn sprite_layer_count(&self) -> i32 {
        self.art_layers as i32
    }
}

impl AppearanceRig {
    /// Rebuilds the drawing for `appearance` (cheap when the look is cached). A rig that shows
    /// nothing yet composes the look now, on this thread; a rig that already shows a look keeps
    /// it until the new one is composed in the background (a change of outfit never stalls a
    /// frame).
    pub fn set_appearance(&mut self, appearance: &Appearance) {
        if self.sprite.is_some() && !layered() {
            self.set_appearance_async(appearance);
            return;
        }
        self.sheet = anim_sheet();
        self.stance = appearance.style.stance;
        let specs = self.layers_of(appearance);
        if self.pending.is_none()
            && specs == self.specs
            && (self.sprite.is_some() || !self.placeholders.is_empty())
        {
            return;
        }
        self.pending = None;
        let look = if layered() { None } else { composed(&specs) };
        self.apply_look(specs, look);
    }

    /// Like [`Self::set_appearance`], but never composes on this thread: an uncached look is
    /// composed by the worker threads and shown once it is ready (the previous look, if any,
    /// stays until then). For other players' characters, so a crowd arriving at once never
    /// stalls a frame.
    pub fn set_appearance_async(&mut self, appearance: &Appearance) {
        if layered() {
            self.set_appearance(appearance);
            return;
        }
        let Some(specs) = self.begin_look(appearance) else {
            return;
        };
        let key = look_key(&specs);
        match request(key, &specs) {
            Some(look) => {
                self.pending = None;
                self.apply_look(specs, Some(look));
            }
            None => self.pending = Some((key, specs)),
        }
    }

    /// Whether a look is still being composed for this rig.
    pub fn look_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Shows only what an outfit is made of (no body, face or hair), standing still in the
    /// first pose: a dress form wears it.
    pub fn show_clothes_only(&mut self) {
        self.clothes_only = true;
        self.force_row(Some("idle"));
    }

    fn layers_of(&self, appearance: &Appearance) -> Vec<LayerSpec> {
        let mut specs = render_layers(appearance);
        if self.clothes_only {
            specs.retain(|s| s.layer.worn());
        }
        if self.held.is_some() {
            specs.retain(|s| s.layer != RenderLayer::Weapon);
        }
        specs
    }

    /// The layers of `appearance`, or `None` if they are what is shown (or on the way).
    fn begin_look(&mut self, appearance: &Appearance) -> Option<Vec<LayerSpec>> {
        self.sheet = anim_sheet();
        self.stance = appearance.style.stance;
        let specs = self.layers_of(appearance);
        if let Some((_, want)) = &self.pending {
            if *want == specs {
                return None;
            }
        } else if specs == self.specs && (self.sprite.is_some() || !self.placeholders.is_empty()) {
            return None;
        }
        Some(specs)
    }

    /// A pending look that is ready now.
    fn poll_pending(&mut self) {
        let Some((key, _)) = &self.pending else {
            return;
        };
        let look = match look_ready(*key) {
            Ready::Waiting => {
                // Evicted before we saw it, or never queued: ask again.
                if !PENDING.with(|p| p.borrow().contains(key)) {
                    let (key, specs) = self.pending.take().unwrap_or_default();
                    match request(key, &specs) {
                        Some(look) => self.apply_look(specs, Some(look)),
                        None => self.pending = Some((key, specs)),
                    }
                }
                return;
            }
            Ready::Look(l) => Some(l),
            Ready::NoArt => None,
        };
        if let Some((_, specs)) = self.pending.take() {
            self.apply_look(specs, look);
        }
    }

    /// Shows `specs`: the composed `look`, one sprite per layer (`--layered-rig`), or
    /// placeholders when no layer has art.
    fn apply_look(&mut self, specs: Vec<LayerSpec>, look: Option<ComposedLook>) {
        self.specs = specs;
        for (_, mut n) in self.placeholders.drain(..) {
            n.queue_free();
        }
        if layered() {
            // The old way: one tinted sprite per layer (kept for performance comparisons).
            if let Some(mut s) = self.sprite.take() {
                s.queue_free();
            }
            let anchor = Vector2::new(-self.sheet.anchor[0], -self.sheet.anchor[1]);
            let (cols, rows) = (self.sheet.columns as i32, self.sheet.rows as i32);
            self.art_layers = 0;
            for spec in self.specs.clone() {
                let Some(tex) = layer_texture(&spec.layer.sheet_path(spec.variant)) else {
                    continue;
                };
                let mut sp = Sprite2D::new_alloc();
                sp.set_texture(&tex);
                sp.set_centered(false);
                sp.set_offset(anchor);
                sp.set_hframes(cols);
                sp.set_vframes(rows);
                sp.set_self_modulate(color(spec.tint));
                self.base_mut().add_child(&sp);
                self.art_layers += 1;
                self.placeholders.push((spec, sp.upcast()));
            }
            self.apply_frame();
            return;
        }
        match look {
            Some(look) => {
                self.art_layers = look.art_layers;
                self.rows = look.rows;
                let anchor = Vector2::new(-self.sheet.anchor[0], -self.sheet.anchor[1]);
                let (cols, rows) = (self.sheet.columns as i32, look.rows as i32);
                if self.sprite.is_none() {
                    let mut s = Sprite2D::new_alloc();
                    s.set_name("look");
                    s.set_centered(false);
                    self.base_mut().add_child(&s);
                    self.sprite = Some(s);
                }
                if let Some(s) = &mut self.sprite {
                    s.set_texture(&look.sheet);
                    s.set_offset(anchor);
                    s.set_hframes(cols);
                    // (A frame beyond the new sheet would be an error: `apply_frame` sets the right one.)
                    s.set_frame(0);
                    s.set_vframes(rows);
                }
                match (&look.glow, &mut self.glow) {
                    (Some(tex), None) => {
                        let mut g = Sprite2D::new_alloc();
                        g.set_name("glow");
                        g.set_centered(false);
                        g.set_texture(tex);
                        g.set_offset(anchor);
                        g.set_hframes(cols);
                        g.set_vframes(rows);
                        g.set_material(&super::lighting::unshaded_material());
                        self.base_mut().add_child(&g);
                        self.glow = Some(g);
                    }
                    (Some(tex), Some(g)) => {
                        g.set_texture(tex);
                        g.set_frame(0);
                        g.set_vframes(rows);
                        g.set_visible(true);
                    }
                    (None, Some(g)) => g.set_visible(false),
                    (None, None) => {}
                }
            }
            None => {
                self.art_layers = 0;
                if let Some(mut s) = self.sprite.take() {
                    s.queue_free();
                }
                if let Some(mut g) = self.glow.take() {
                    g.queue_free();
                }
                for spec in self.specs.clone() {
                    let mut node = placeholder(&spec);
                    node.set_name(spec.layer.dir());
                    self.base_mut().add_child(&node);
                    self.placeholders.push((spec, node));
                }
            }
        }
        // A look that arrives later (background composition) must take the hit-flash
        // material like the owner's `inherit_material` gave the old one (the glow overlay is
        // switched back to its own material in `advance`).
        if self.base().get_material().is_some() {
            let node: Gd<godot::classes::Node> = self.base().clone().upcast();
            super::fx::inherit_material(&node);
        }
        // Under what is in the hands.
        if self.held.is_some() {
            let body = [&self.sprite, &self.glow];
            let body: Vec<Gd<Sprite2D>> = body.into_iter().flatten().cloned().collect();
            for (i, s) in body.iter().enumerate() {
                self.base_mut().move_child(s, i as i32);
            }
            let skin = self.skin();
            if let Some(h) = &mut self.held {
                h.refresh(skin);
            }
        }
        self.apply_frame();
    }

    pub fn set_anim(&mut self, anim: AnimState) {
        let next = self.next.take();
        if is_attack(anim) && (anim != self.anim || next.is_some()) {
            // The same swing, told a moment after it was seen: no second beginning.
            let known = (self.blow.as_mut()).filter(|b| b.guessed && b.dir == anim && b.t < 0.1);
            match (known, next) {
                (Some(b), Some(swing)) if anim == self.anim => {
                    (b.swing, b.guessed) = (swing, false);
                }
                _ => {
                    self.anim_t = 0.0;
                    self.blow = Some(Blow {
                        swing: next.unwrap_or_default(),
                        dir: anim,
                        t: 0.0,
                        guessed: next.is_none(),
                        trailed: false,
                    });
                }
            }
        } else if anim != self.anim {
            self.anim_t = 0.0;
            if anim != AnimState::Idle {
                self.blow = None;
            }
        }
        self.anim = anim;
    }

    /// The attack that [`Self::set_anim`] shows next is this swing (also when one is still being
    /// shown: quick weapons strike again before the last swing is over).
    pub fn swing(&mut self, swing: Swing) {
        self.next = Some(swing);
    }

    /// Whether the character is off the ground (its blows have other legs there).
    pub fn set_air(&mut self, air: bool) {
        self.air = air;
    }

    /// The blow landed: shows it now, if the wind-up is still seen (the moment is held by the
    /// hit-stop).
    pub fn strike(&mut self) {
        let Some(at) = self.blow_move().map(Move::strike_at) else {
            return;
        };
        if let Some(b) = &mut self.blow {
            b.t = b.t.max(at);
        }
    }

    /// The look has moves of its own: its swings' effects wait for the blow ([`Self::take_trail`]).
    pub fn has_moves(&self) -> bool {
        self.class_moves().is_some()
    }

    /// Once per swing, as soon as the weapon strikes in the picture: how its effect hangs on it.
    pub fn take_trail(&mut self) -> Option<Trail> {
        let m = self.blow_move()?;
        let (at, trail) = (m.strike_at(), m.trail());
        let b = self.blow.as_mut()?;
        // (As `Move::cell_at` counts.)
        if b.trailed || b.t < at - 1e-3 {
            return None;
        }
        b.trailed = true;
        Some(trail)
    }

    /// The attacks the look carries for its weapon's class.
    fn class_moves(&self) -> Option<(WeaponClass, &ClassMoves)> {
        if self.rows <= self.sheet.rows {
            return None;
        }
        let weapon = self.specs.iter().find(|s| s.layer == RenderLayer::Weapon)?;
        let class = weapon_variant_class(weapon.variant)?;
        Some((class, self.sheet.moves.get(class_key(class))?))
    }

    fn blow_move(&self) -> Option<&Move> {
        let b = self.blow?;
        self.class_moves()?.1.pick(b.dir, self.air, b.swing)
    }

    /// The frame of the sheet that shows cell `cell` of the weapon's moves.
    fn move_frame(&self, cell: u32) -> u32 {
        self.sheet.rows * self.sheet.columns + cell
    }

    /// The running swing's frame; standing still, as long as it goes on after the attack.
    fn blow_frame(&self) -> Option<u32> {
        let b = self.blow?;
        if self.forced_row.is_some() || !(is_attack(self.anim) || self.anim == AnimState::Idle) {
            return None;
        }
        let m = self.blow_move()?;
        // (Nobody stands there in the pose of a down-slash.)
        if self.anim == AnimState::Idle && (b.t >= m.length() || b.dir == AnimState::AttackDown) {
            return None;
        }
        Some(self.move_frame(m.cell_at(b.t)))
    }

    /// Attack rows called by name (previews, the photo mode): the weapon's own instead.
    fn named_attack(row: &str) -> Option<AnimState> {
        match row {
            "slash_side" => Some(AnimState::AttackSide),
            "slash_up" => Some(AnimState::AttackUp),
            "slash_down" => Some(AnimState::AttackDown),
            _ => None,
        }
    }

    fn preview_frame(&self) -> Option<u32> {
        let anim = Self::named_attack(self.forced_row.as_deref()?)?;
        let (class, m) = self.class_moves()?;
        Some(self.move_frame(m.show(class, anim, self.anim_t)?))
    }

    /// The pictures of attack row `row` in the weapon's own moves: the blow as a photo wants it.
    fn posed_move(&self, row: &str) -> Option<&Move> {
        let anim = Self::named_attack(row)?;
        self.class_moves()?.1.pick(anim, false, Swing::default())
    }

    /// The aiming pose (`PlayerState::aim`; 0 = none).
    pub fn set_aim(&mut self, aim: u8) {
        self.aim = aim;
    }

    /// Plays the named row regardless of the state (`None` = follow the state).
    pub fn force_row(&mut self, row: Option<&str>) {
        let row = row.map(str::to_owned);
        if row != self.forced_row {
            self.forced_row = row;
            self.anim_t = 0.0;
            self.apply_frame();
        }
    }

    /// Takes an instrument in hand, or puts it away. `step`: 0 at rest, else the how-manieth note
    /// is being played.
    /// (`look`: what the character wears; the weapon is put aside meanwhile.)
    pub fn set_instrument(
        &mut self,
        inst: Option<crate::logic::music::Instrument>,
        step: u32,
        look: &Appearance,
    ) {
        let had = self.held.is_some();
        let skin = self.skin();
        let rig = self.base().clone().upcast::<Node2D>();
        let changed = super::music_fx::hold(&rig, &mut self.held, inst, step, skin);
        if had != self.held.is_some() {
            // (Never composed on this thread: it may be somebody just coming into view.)
            self.set_appearance_async(look);
        }
        if changed {
            self.apply_frame();
        }
    }

    fn skin(&self) -> Color {
        let body = self.specs.iter().find(|s| s.layer == RenderLayer::Body);
        body.map_or(Color::WHITE, |s| color(s.tint))
    }

    /// The frame of an instrument's pose, unless the body does something else.
    fn held_frame(&self) -> Option<u32> {
        if self.anim != AnimState::Idle {
            return None;
        }
        let (row, frame) = self.held.as_ref()?.pose();
        let a = self.sheet.get(row)?;
        Some(a.row * self.sheet.columns + frame.min(a.frames.saturating_sub(1)))
    }

    pub fn set_facing(&mut self, facing: i8) {
        if facing != 0 && facing != self.facing {
            self.facing = facing;
            self.turn();
        }
    }

    fn turn(&mut self) {
        let facing = self.posed.and_then(|p| p.facing).unwrap_or(self.facing);
        self.base_mut()
            .set_scale(Vector2::new(f32::from(facing), 1.0));
    }

    pub fn set_photo(&mut self, posed: Option<Posed>) {
        if self.posed != posed {
            self.posed = posed;
            self.turn();
            self.apply_frame();
        }
    }

    /// The row of the sheet that shows `pose`, and its picture.
    fn pose_frame(&self, pose: Pose, moment: u32, throw: bool) -> Option<(&str, u32)> {
        use crate::logic::ranged::{POSE_THROW, pose_row};
        match pose {
            Pose::Own => None,
            Pose::Anim(AnimState::Idle) => Some((stance_row(self.stance), moment)),
            Pose::Anim(a) => Some((crate::logic::paperdoll::anim_name(a), moment)),
            Pose::Aim => {
                let aim = 1 | (moment as u8 & 3) << 3 | if throw { POSE_THROW } else { 0 };
                let p = pose_row(AnimState::Idle, aim)?;
                Some((p.row, p.frame.unwrap_or(0)))
            }
        }
    }

    /// A photo holds it.
    pub fn posed(&self) -> bool {
        self.posed.is_some()
    }

    /// How many pictures `pose` has.
    pub fn moments(&self, pose: Pose, throw: bool) -> u32 {
        let Some((row, _)) = self.pose_frame(pose, 0, throw) else {
            return 0;
        };
        match self.posed_move(row).filter(|_| pose != Pose::Aim) {
            Some(m) => m.cells.len() as u32,
            None => self.sheet.get(row).map_or(0, |a| a.frames),
        }
    }

    fn posed_frame(&self) -> Option<u32> {
        let p = self.posed?;
        let (row, frame) = self.pose_frame(p.pose, p.moment, p.throw)?;
        if let Some(m) = self.posed_move(row).filter(|_| p.pose != Pose::Aim) {
            let i = (frame as usize).min(m.cells.len().saturating_sub(1));
            return Some(self.move_frame(*m.cells.get(i)?));
        }
        let a = self.sheet.get(row)?;
        Some(a.row * self.sheet.columns + frame.min(a.frames.saturating_sub(1)))
    }

    pub fn advance(&mut self, dt: f32) {
        self.anim_t += dt;
        if let Some(b) = &mut self.blow {
            b.t += dt;
        }
        if self.pending.is_some() {
            self.poll_pending();
        }
        // `inherit_material` (hit flash) is applied to every child by the owner; the glow
        // overlay must stay unshaded.
        if let Some(g) = &mut self.glow
            && g.get_use_parent_material()
        {
            g.set_use_parent_material(false);
        }
        self.apply_frame();
    }

    fn row_name(&self) -> &str {
        if let Some(r) = &self.forced_row {
            return r;
        }
        if self.anim == AnimState::Idle {
            stance_row(self.stance)
        } else {
            crate::logic::paperdoll::anim_name(self.anim)
        }
    }

    /// The aiming pose's frame, if one is held and shows over the current animation.
    fn aim_frame(&self) -> Option<u32> {
        if self.forced_row.is_some() {
            return None;
        }
        let p = crate::logic::ranged::pose_row(self.anim, self.aim)?;
        Some(match (self.sheet.get(p.row), p.frame) {
            (Some(a), Some(f)) => a.row * self.sheet.columns + f.min(a.frames.saturating_sub(1)),
            (Some(_), None) => self.sheet.frame_index_named(p.row, self.anim_t),
            // No such row in the sheet: the slash's.
            (None, f) => {
                let row = self.sheet.get(p.slash)?;
                row.row * self.sheet.columns + f.unwrap_or(1).min(row.frames.saturating_sub(1))
            }
        })
    }

    fn apply_frame(&mut self) {
        let playing = self.anim == AnimState::Idle;
        if let Some(h) = &mut self.held {
            h.set_shown(playing);
        }
        let frame = self
            .posed_frame()
            .or_else(|| self.held_frame())
            .or_else(|| self.aim_frame())
            .or_else(|| self.preview_frame())
            .or_else(|| self.blow_frame())
            .unwrap_or_else(|| self.sheet.frame_index_named(self.row_name(), self.anim_t))
            as i32;
        if layered() && self.art_layers > 0 {
            for (_, n) in &mut self.placeholders {
                if let Ok(mut sp) = n.clone().try_cast::<Sprite2D>() {
                    sp.set_frame(frame);
                }
            }
            return;
        }
        if let Some(s) = &mut self.sprite {
            s.set_frame(frame);
            self.line.follow(s, self.outline);
            if let Some(g) = &mut self.glow {
                g.set_frame(frame);
            }
            return;
        }
        // Placeholder motion so the doll reads as animated without art.
        let bob = match self.anim {
            AnimState::Run => ((self.anim_t * 12.0).sin() * 1.0).round(),
            AnimState::Idle => ((self.anim_t * 3.0).sin() * 0.5).round(),
            _ => 0.0,
        };
        let weapon_rot = match self.anim {
            AnimState::AttackSide => -0.4 + (self.anim_t * 10.0).min(1.2),
            AnimState::AttackUp => -1.4,
            AnimState::AttackDown => 1.4,
            _ => 0.3,
        };
        let dead_rot = if matches!(self.anim, AnimState::Dead | AnimState::Downed) {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        };
        for (spec, node) in &mut self.placeholders {
            if spec.layer == RenderLayer::Weapon {
                node.set_position(WEAPON_HAND + Vector2::new(0.0, bob));
                node.set_rotation(weapon_rot);
            } else {
                node.set_position(Vector2::new(0.0, bob));
            }
        }
        if !self.placeholders.is_empty() {
            self.base_mut().set_rotation(dead_rot);
        }
    }

    /// The composed sheet texture (thumbnails, previews), if the look has art.
    pub fn sheet_texture(&self) -> Option<Gd<godot::classes::Texture2D>> {
        self.sprite.as_ref().and_then(|s| s.get_texture())
    }
}

fn placeholder(spec: &LayerSpec) -> Gd<Node2D> {
    let mut root = Node2D::new_alloc();
    for r in placeholder_rects(spec.layer, spec.variant) {
        let mut p = Polygon2D::new_alloc();
        p.set_polygon(&rect_points(r));
        p.set_color(color(spec.tint));
        root.add_child(&p);
    }
    if spec.layer == RenderLayer::Weapon {
        // Wrap in a pivot at the hand so the placeholder blade can swing.
        let mut pivot = Node2D::new_alloc();
        pivot.set_position(WEAPON_HAND);
        root.set_position(-WEAPON_HAND);
        pivot.add_child(&root);
        return pivot;
    }
    root
}
