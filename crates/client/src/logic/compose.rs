//! Composes a dressed character into one sheet on the CPU: every paper-doll layer (greyscale /
//! own-colour art + its optional `_dye.png` mask) is dyed and stacked back to front, giving one
//! RGBA sheet plus an emissive "glow" sheet (pixels that stay lit in the dark). The game uploads
//! the pair as two textures, so a dressed character costs two sprites however many layers it
//! wears, and identical looks share them (`nodes/appearance_rig.rs` caches by look).
//!
//! Mask channels (written by `tools/artgen/characters.py`): R = secondary-dye weight, G = trim
//! weight, B = emissive, A = pattern coordinate (`128 + u + 8 v`, u/v = pixel relative to the
//! part's anchor mod 8; 0 = no pattern here).
//!
//! Engine-free and unit-tested; mirrored by `tools/artgen/cos_preview.py` for contact sheets.

use coop_protocol::Rgba8;

/// Pattern overlays (`PartRef::pattern`). Numbers are saved and sent: append only.
pub const PATTERN_NONE: u8 = 0;
pub const PATTERN_COUNT: u8 = 6;

/// Whether pattern `kind` prints on the pixel with pattern code `code` (0..64).
pub fn pattern_on(kind: u8, code: u8) -> bool {
    let u = code & 7;
    let v = (code >> 3) & 7;
    match kind {
        1 => v % 4 < 2,                                      // stripes
        2 => ((u / 2) + (v / 2)).is_multiple_of(2),          // checks
        3 => u.is_multiple_of(4),                            // pinstripes
        4 => u % 4 == 1 && v % 4 == 1,                       // dots
        5 => (u % 4).abs_diff(2) + (v % 4).abs_diff(2) == 2, // diamonds
        6 => v == 5 || v == 6,                               // hem band
        _ => false,
    }
}

/// One layer to compose.
pub struct LayerIn<'a> {
    /// RGBA8, the sheet's full size.
    pub sheet: &'a [u8],
    /// RGBA8 `_dye.png` mask of the same size, if the part has one.
    pub mask: Option<&'a [u8]>,
    /// Primary, secondary, trim.
    pub dyes: [Rgba8; 3],
    pub pattern: u8,
    /// A hat's hair mask (`headgear_NN_hair.png`, same size): where its alpha is set, hair
    /// layers are not drawn (hair under the hat or poking through it).
    pub cut: Option<&'a [u8]>,
    /// This is a hair layer (hair, hair_back): the hat's mask applies to it.
    pub hair: bool,
}

/// Composed result: `rgba` and `glow` are RGBA8 of the sheet size.
pub struct Composed {
    pub rgba: Vec<u8>,
    pub glow: Vec<u8>,
    pub has_glow: bool,
}

fn mul(a: u8, b: u8) -> u8 {
    ((u16::from(a) * u16::from(b) + 127) / 255) as u8
}

fn lerp(a: u8, b: u8, w: u8) -> u8 {
    ((u16::from(a) * (255 - u16::from(w)) + u16::from(b) * u16::from(w) + 127) / 255) as u8
}

/// The colour a pattern prints in: the secondary dye, or the primary darkened when both are
/// the same (so a pattern always shows).
fn pattern_colour(p: Rgba8, s: Rgba8) -> [u8; 3] {
    if (p.r, p.g, p.b) == (s.r, s.g, s.b) {
        [mul(p.r, 150), mul(p.g, 150), mul(p.b, 150)]
    } else {
        [mul(s.r, 220), mul(s.g, 220), mul(s.b, 220)]
    }
}

/// Composes `layers` (back to front) of `len` bytes each (all the same size).
pub fn compose(layers: &[LayerIn<'_>], len: usize) -> Composed {
    let mut rgba = vec![0u8; len];
    let mut glow = vec![0u8; len];
    let mut has_glow = false;
    let cut = layers
        .iter()
        .find_map(|l| l.cut.filter(|c| c.len() == len && l.sheet.len() == len));
    for l in layers {
        if l.sheet.len() != len || l.mask.is_some_and(|m| m.len() != len) {
            continue;
        }
        let cut = if l.hair { cut } else { None };
        let [p, s, t] = l.dyes;
        let pat = pattern_colour(p, s);
        for i in (0..len).step_by(4) {
            let a = l.sheet[i + 3];
            if a == 0 || cut.is_some_and(|c| c[i + 3] > 0) {
                continue;
            }
            let mut c = [p.r, p.g, p.b];
            let mut lit = false;
            if let Some(m) = l.mask {
                let (wr, wg, wb, code) = (m[i], m[i + 1], m[i + 2], m[i + 3]);
                if l.pattern != PATTERN_NONE && code >= 128 && pattern_on(l.pattern, code - 128) {
                    c = pat;
                }
                if wr > 0 {
                    c = [
                        lerp(c[0], s.r, wr),
                        lerp(c[1], s.g, wr),
                        lerp(c[2], s.b, wr),
                    ];
                }
                if wg > 0 {
                    c = [
                        lerp(c[0], t.r, wg),
                        lerp(c[1], t.g, wg),
                        lerp(c[2], t.b, wg),
                    ];
                }
                lit = wb > 0;
            }
            let px = [
                mul(l.sheet[i], c[0]),
                mul(l.sheet[i + 1], c[1]),
                mul(l.sheet[i + 2], c[2]),
            ];
            if a == 255 {
                rgba[i..i + 3].copy_from_slice(&px);
                rgba[i + 3] = 255;
            } else {
                for k in 0..3 {
                    rgba[i + k] = lerp(rgba[i + k], px[k], a);
                }
                rgba[i + 3] = rgba[i + 3].max(a);
            }
            if lit {
                // Brighter on the unshaded overlay so it reads as a light source.
                for k in 0..3 {
                    glow[i + k] = (u16::from(px[k]) * 6 / 5 + 30).min(255) as u8;
                }
                glow[i + 3] = a;
                has_glow = true;
            } else if a == 255 {
                // An opaque pixel in front hides whatever glowed behind it.
                glow[i..i + 4].fill(0);
            }
        }
    }
    Composed {
        rgba,
        glow,
        has_glow,
    }
}

/// Copies the `w x h` cell at (`col`, `row`) of an RGBA sheet `sheet_w` pixels wide.
pub fn cell(sheet: &[u8], sheet_w: usize, col: usize, row: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let src = ((row * h + y) * sheet_w + col * w) * 4;
        if src + w * 4 <= sheet.len() {
            out[y * w * 4..(y + 1) * w * 4].copy_from_slice(&sheet[src..src + w * 4]);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Composition jobs: decoding and composing off the main thread
// ---------------------------------------------------------------------------------------------

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Decoded RGBA8 pixels of a layer sheet / mask, with its width and height.
#[derive(Clone)]
pub struct Pixels {
    pub rgba: Arc<Vec<u8>>,
    pub w: u32,
    pub h: u32,
}

/// Where a layer's pixels come from.
#[derive(Clone)]
pub enum Src {
    /// Already decoded (cached on the main thread).
    Pixels(Pixels),
    /// PNG file bytes to decode.
    Png(Arc<Vec<u8>>),
}

/// One layer of a [`Job`] (back to front), as `compose` takes it.
pub struct JobLayer {
    pub sheet_path: String,
    pub sheet: Src,
    pub mask_path: String,
    /// `None`: the part has no mask.
    pub mask: Option<Src>,
    pub dyes: [Rgba8; 3],
    pub pattern: u8,
    /// A hat's hair mask (see [`LayerIn::cut`]) and its path.
    pub cut_path: String,
    pub cut: Option<Src>,
    /// A hair layer (the hat's mask applies to it).
    pub hair: bool,
}

/// A look to compose: its cache key and its layers (only the ones whose sheet exists).
pub struct Job {
    pub key: u64,
    pub layers: Vec<JobLayer>,
    /// The same layers' weapon moves (`logic/moves.rs`; empty: none). They are composed alike and
    /// follow below the base sheet's rows.
    pub moves: Vec<JobLayer>,
}

/// A finished [`Job`].
pub struct Done {
    pub key: u64,
    /// `None` when no layer could be used (the caller falls back to placeholders).
    pub out: Option<(Composed, u32, u32)>,
    /// Layers that were composed, by sheet path.
    pub used: Vec<String>,
    /// Pixels decoded by this job (the main thread caches them), by path.
    pub decoded: Vec<(String, Pixels)>,
    /// Problems to report (a sheet that would not decode, a size mismatch).
    pub warnings: Vec<String>,
    /// Time spent decoding and composing (ms).
    pub ms: f64,
}

/// Strips Godot's imported-image header (`GDIM`, a length-prefixed format name such as
/// `png`) from an imported `.image` file; returns the embedded file's bytes and its format.
pub fn strip_gdim(bytes: &[u8]) -> Option<(&[u8], &str)> {
    let rest = bytes.strip_prefix(b"GDIM")?;
    let len = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    let ext = std::str::from_utf8(rest.get(4..4 + len)?).ok()?;
    Some((rest.get(4 + len..)?, ext))
}

/// Decodes a PNG into RGBA8 the way Godot's loader converts it (16-bit to 8-bit, palettes
/// expanded, grey to grey-grey-grey, missing alpha opaque).
pub fn decode_png(bytes: &[u8]) -> Option<Pixels> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let (w, h) = (info.width, info.height);
    let n = (w * h) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    (rgba.len() == n * 4).then(|| Pixels {
        rgba: Arc::new(rgba),
        w,
        h,
    })
}

/// Decodes (if needed) and composes a job. Mirrors the synchronous composition exactly: a
/// layer whose sheet can't be read or differs in size from the first is skipped; a mask is
/// used only if it matches the sheet's size.
pub fn run_job(job: Job) -> Done {
    let t0 = std::time::Instant::now();
    let mut decoded = Vec::new();
    let mut warnings = Vec::new();
    let resolve = |path: &str,
                   src: &Src,
                   decoded: &mut Vec<(String, Pixels)>,
                   warnings: &mut Vec<String>| match src {
        Src::Pixels(p) => Some(p.clone()),
        Src::Png(bytes) => {
            let p = decode_png(bytes);
            match &p {
                Some(p) => decoded.push((path.to_owned(), p.clone())),
                None => warnings.push(format!("{path}: could not decode the image")),
            }
            p
        }
    };
    let mut stack = |layers: &[JobLayer]| {
        let mut size = None;
        let mut loaded: Vec<(Pixels, Option<Pixels>, Option<Pixels>, &JobLayer)> = Vec::new();
        for l in layers {
            let Some(sheet) = resolve(&l.sheet_path, &l.sheet, &mut decoded, &mut warnings) else {
                continue;
            };
            if *size.get_or_insert((sheet.w, sheet.h)) != (sheet.w, sheet.h) {
                warnings.push(format!(
                    "{}: size {}x{} differs from the other layers; skipped",
                    l.sheet_path, sheet.w, sheet.h
                ));
                continue;
            }
            let mask = l
                .mask
                .as_ref()
                .and_then(|m| resolve(&l.mask_path, m, &mut decoded, &mut warnings))
                .filter(|m| (m.w, m.h) == (sheet.w, sheet.h));
            let cut = l
                .cut
                .as_ref()
                .and_then(|m| resolve(&l.cut_path, m, &mut decoded, &mut warnings))
                .filter(|m| (m.w, m.h) == (sheet.w, sheet.h));
            loaded.push((sheet, mask, cut, l));
        }
        let used: Vec<String> = loaded
            .iter()
            .map(|(_, _, _, l)| l.sheet_path.clone())
            .collect();
        let out = size.map(|(w, h)| {
            let layers: Vec<LayerIn<'_>> = loaded
                .iter()
                .map(|(sheet, mask, cut, l)| LayerIn {
                    sheet: sheet.rgba.as_slice(),
                    mask: mask.as_ref().map(|m| m.rgba.as_slice()),
                    dyes: l.dyes,
                    pattern: l.pattern,
                    cut: cut.as_ref().map(|m| m.rgba.as_slice()),
                    hair: l.hair,
                })
                .collect();
            (compose(&layers, (w * h * 4) as usize), w, h)
        });
        (out, used)
    };
    let (mut out, used) = stack(&job.layers);
    if let (Some((base, w, h)), (Some((more, mw, mh)), _)) = (&mut out, stack(&job.moves))
        && *w == mw
    {
        base.rgba.extend_from_slice(&more.rgba);
        base.glow.extend_from_slice(&more.glow);
        base.has_glow |= more.has_glow;
        *h += mh;
    }
    Done {
        key: job.key,
        out,
        used,
        decoded,
        warnings,
        ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}

/// A few worker threads running [`run_job`]. Results come back in completion order.
pub struct Pool {
    tx: Option<Sender<Job>>,
    rx: Receiver<Done>,
    workers: Vec<std::thread::JoinHandle<()>>,
}

impl Pool {
    pub fn new(threads: usize) -> Self {
        let (tx, jobs) = channel::<Job>();
        let (done_tx, rx) = channel::<Done>();
        let jobs = Arc::new(std::sync::Mutex::new(jobs));
        let workers = (0..threads.max(1))
            .filter_map(|i| {
                let jobs = jobs.clone();
                let done = done_tx.clone();
                std::thread::Builder::new()
                    .name(format!("compose-{i}"))
                    .spawn(move || {
                        loop {
                            let job = match jobs.lock() {
                                Ok(rx) => rx.recv(),
                                Err(_) => return,
                            };
                            let Ok(job) = job else { return };
                            if done.send(run_job(job)).is_err() {
                                return;
                            }
                        }
                    })
                    .ok()
            })
            .collect();
        Self {
            tx: Some(tx),
            rx,
            workers,
        }
    }

    /// Queues a job; `false` if the pool has no worker (run it yourself).
    pub fn submit(&self, job: Job) -> Result<(), Job> {
        match &self.tx {
            Some(tx) if !self.workers.is_empty() => tx.send(job).map_err(|e| e.0),
            _ => Err(job),
        }
    }

    /// A finished job, if any.
    pub fn try_recv(&self) -> Option<Done> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.tx = None;
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Rgba8 = Rgba8::WHITE;

    fn px(v: u8, a: u8) -> [u8; 4] {
        [v, v, v, a]
    }

    #[test]
    fn primary_multiplies_and_layers_stack() {
        let back = [px(255, 255), px(255, 255)].concat();
        let front = [px(128, 255), px(0, 0)].concat();
        let red = Rgba8::rgb(200, 0, 0);
        let blue = Rgba8::rgb(0, 0, 255);
        let out = compose(
            &[
                LayerIn {
                    sheet: &back,
                    mask: None,
                    dyes: [red, red, red],
                    pattern: 0,
                    cut: None,
                    hair: false,
                },
                LayerIn {
                    sheet: &front,
                    mask: None,
                    dyes: [blue, blue, blue],
                    pattern: 0,
                    cut: None,
                    hair: false,
                },
            ],
            8,
        );
        assert_eq!(&out.rgba[0..4], &[0, 0, 128, 255], "front pixel, tinted");
        assert_eq!(
            &out.rgba[4..8],
            &[200, 0, 0, 255],
            "back shows through the hole"
        );
        assert!(!out.has_glow);
    }

    #[test]
    fn dye_channels_patterns_and_glow() {
        let sheet = [px(255, 255), px(255, 255), px(255, 255), px(255, 255)].concat();
        // pixel 0 primary + pattern code (u=0,v=0), 1 full secondary, 2 full trim + glow, 3 half
        // secondary
        let mask = [
            [0, 0, 0, 128],
            [255, 0, 0, 0],
            [0, 255, 255, 0],
            [128, 0, 0, 0],
        ]
        .concat();
        let p = Rgba8::rgb(100, 100, 100);
        let s = Rgba8::rgb(0, 200, 0);
        let t = Rgba8::rgb(0, 0, 250);
        let l = |pattern| LayerIn {
            sheet: &sheet,
            mask: Some(&mask),
            dyes: [p, s, t],
            pattern,
            cut: None,
            hair: false,
        };
        let out = compose(&[l(0)], 16);
        assert_eq!(&out.rgba[0..3], &[100, 100, 100]);
        assert_eq!(&out.rgba[4..7], &[0, 200, 0]);
        assert_eq!(&out.rgba[8..11], &[0, 0, 250]);
        assert_eq!(&out.rgba[12..15], &[50, 150, 50]);
        assert!(out.has_glow);
        assert_eq!(out.glow[8 + 3], 255);
        assert_eq!(out.glow[3], 0, "only emissive pixels glow");
        // stripes print on (u 0, v 0) in the secondary colour
        let striped = compose(&[l(1)], 16);
        assert_eq!(&striped.rgba[0..3], &[0, 173, 0]);
        // ...and a later opaque layer hides the glow
        let cover = [px(255, 255); 4].concat();
        let covered = compose(
            &[
                l(0),
                LayerIn {
                    sheet: &cover,
                    mask: None,
                    dyes: [WHITE; 3],
                    pattern: 0,
                    cut: None,
                    hair: false,
                },
            ],
            16,
        );
        assert_eq!(covered.glow[8 + 3], 0);
    }

    #[test]
    fn every_pattern_prints_somewhere_but_not_everywhere() {
        for k in 1..=PATTERN_COUNT {
            let n = (0..64).filter(|c| pattern_on(k, *c)).count();
            assert!(n > 0 && n < 64, "pattern {k}: {n}/64");
        }
        assert!((0..64).all(|c| !pattern_on(0, c)));
    }

    #[test]
    fn size_mismatch_is_skipped() {
        let out = compose(
            &[LayerIn {
                sheet: &[1, 2, 3],
                mask: None,
                dyes: [WHITE; 3],
                pattern: 0,
                cut: None,
                hair: false,
            }],
            8,
        );
        assert!(out.rgba.iter().all(|b| *b == 0));
    }

    #[test]
    fn cells_are_cut_out() {
        // 2x1 cells of 1x1 px in a 2x1 sheet
        let sheet = [1, 1, 1, 1, 2, 2, 2, 2];
        assert_eq!(cell(&sheet, 2, 1, 0, 1, 1), vec![2, 2, 2, 2]);
    }

    fn png_bytes(w: u32, h: u32, ct: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(ct);
            e.set_depth(png::BitDepth::Eight);
            let mut wr = e.write_header().unwrap();
            wr.write_image_data(data).unwrap();
        }
        out
    }

    #[test]
    fn png_decoding_matches_godots_rgba8_conversion() {
        let rgba = [1, 2, 3, 4, 5, 6, 7, 8];
        let p = decode_png(&png_bytes(2, 1, png::ColorType::Rgba, &rgba)).unwrap();
        assert_eq!((p.w, p.h, p.rgba.as_slice()), (2, 1, &rgba[..]));
        let p = decode_png(&png_bytes(2, 1, png::ColorType::Rgb, &[9, 8, 7, 6, 5, 4])).unwrap();
        assert_eq!(p.rgba.as_slice(), &[9, 8, 7, 255, 6, 5, 4, 255]);
        let p = decode_png(&png_bytes(1, 1, png::ColorType::GrayscaleAlpha, &[50, 60])).unwrap();
        assert_eq!(p.rgba.as_slice(), &[50, 50, 50, 60]);
        assert!(decode_png(b"not a png").is_none());
        let mut gdim = b"GDIM".to_vec();
        gdim.extend(3u32.to_le_bytes());
        gdim.extend(b"png");
        gdim.extend(png_bytes(2, 1, png::ColorType::Rgba, &rgba));
        let (inner, ext) = strip_gdim(&gdim).unwrap();
        assert_eq!(ext, "png");
        assert_eq!(decode_png(inner).unwrap().rgba.as_slice(), &rgba[..]);
        assert!(strip_gdim(b"PNG...").is_none());
    }

    /// The real character sheets decode to the size the animation manifest expects.
    #[test]
    fn character_sheets_decode() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../godot/assets/characters/body");
        let f = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|x| x == "png"))
            .unwrap();
        let p = decode_png(&std::fs::read(f.path()).unwrap()).unwrap();
        assert_eq!((p.w, p.h), (288, 1584));
    }

    #[test]
    fn jobs_compose_like_the_direct_call_on_any_thread() {
        let len = 8 * 4 * 4;
        let mk = |seed: u8| -> Vec<u8> {
            (0..len)
                .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
                .collect()
        };
        let (a, am, b) = (mk(1), mk(7), mk(3));
        let dyes = [
            Rgba8::rgb(200, 10, 10),
            Rgba8::rgb(10, 200, 10),
            Rgba8::rgb(10, 10, 200),
        ];
        let direct = compose(
            &[
                LayerIn {
                    sheet: &a,
                    mask: Some(&am),
                    dyes,
                    pattern: 2,
                    cut: None,
                    hair: false,
                },
                LayerIn {
                    sheet: &b,
                    mask: None,
                    dyes,
                    pattern: 0,
                    cut: None,
                    hair: false,
                },
            ],
            len,
        );
        let px = |v: &Vec<u8>| {
            Src::Pixels(Pixels {
                rgba: Arc::new(v.clone()),
                w: 8,
                h: 4,
            })
        };
        let enc = |v: &Vec<u8>| Src::Png(Arc::new(png_bytes(8, 4, png::ColorType::Rgba, v)));
        let job = |src: &dyn Fn(&Vec<u8>) -> Src, key| Job {
            key,
            layers: vec![
                JobLayer {
                    sheet_path: "a".into(),
                    sheet: src(&a),
                    mask_path: "am".into(),
                    mask: Some(src(&am)),
                    dyes,
                    pattern: 2,
                    cut_path: String::new(),
                    cut: None,
                    hair: false,
                },
                JobLayer {
                    sheet_path: "b".into(),
                    sheet: src(&b),
                    mask_path: "bm".into(),
                    mask: None,
                    dyes,
                    pattern: 0,
                    cut_path: String::new(),
                    cut: None,
                    hair: false,
                },
            ],
            moves: vec![],
        };
        let d = run_job(job(&px, 1));
        let (c, w, h) = d.out.unwrap();
        assert_eq!((w, h), (8, 4));
        assert_eq!(
            (c.rgba, c.glow, c.has_glow),
            (direct.rgba.clone(), direct.glow.clone(), direct.has_glow)
        );
        assert!(d.decoded.is_empty());
        // Decoded from PNG bytes on a worker thread: the same pixels, and the decoded layers
        // come back for the cache.
        let pool = Pool::new(2);
        assert!(pool.submit(job(&enc, 2)).is_ok());
        let d = loop {
            if let Some(d) = pool.try_recv() {
                break d;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        assert_eq!(d.key, 2);
        assert_eq!(d.decoded.len(), 3);
        assert_eq!(d.used, vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(d.out.unwrap().0.rgba, direct.rgba);
        // A layer of another size is skipped (with a warning), as before.
        let mut j = job(&px, 3);
        j.layers[1].sheet = Src::Pixels(Pixels {
            rgba: Arc::new(vec![0; 16]),
            w: 2,
            h: 2,
        });
        let d = run_job(j);
        assert_eq!(d.used.len(), 1);
        assert_eq!(d.warnings.len(), 1);
        // The moves lie below the base rows.
        let mut j = job(&px, 5);
        j.moves = job(&enc, 0).layers;
        let (c, w, h) = run_job(j).out.unwrap();
        assert_eq!((w, h), (8, 8));
        assert_eq!(c.rgba, [&direct.rgba[..], &direct.rgba[..]].concat());
        // Nothing usable: no output.
        let d = run_job(Job {
            key: 4,
            layers: vec![],
            moves: vec![],
        });
        assert!(d.out.is_none());
    }
}
