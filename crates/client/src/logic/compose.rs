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
        2 => ((u / 2) + (v / 2)) % 2 == 0,                   // checks
        3 => u % 4 == 0,                                     // pinstripes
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
    for l in layers {
        if l.sheet.len() != len || l.mask.is_some_and(|m| m.len() != len) {
            continue;
        }
        let [p, s, t] = l.dyes;
        let pat = pattern_colour(p, s);
        for i in (0..len).step_by(4) {
            let a = l.sheet[i + 3];
            if a == 0 {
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
                },
                LayerIn {
                    sheet: &front,
                    mask: None,
                    dyes: [blue, blue, blue],
                    pattern: 0,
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
}
