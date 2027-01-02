//! Generic sprite-sheet manifests (`props/props.json`, `enemies/enemies.json`).
//!
//! Both files share one shape per entry: `sheet`, `cell`, `columns`, `anchor` and an
//! `animations` object keyed by name (`row`, `frames`, `fps`, `loop`). Extra keys (collision,
//! hitbox, notes...) are kept as raw JSON for callers that need them. Adding a new enemy kind or
//! prop is then data-only on the visual side.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SheetAnim {
    pub row: u32,
    /// First column (packed sheets: an animation may start mid-row and run on into the next
    /// rows, frames are row-major).
    #[serde(default)]
    pub col: u32,
    pub frames: u32,
    #[serde(default = "default_fps")]
    pub fps: f32,
    #[serde(rename = "loop", default)]
    pub looping: bool,
    /// A wind-up's last frame belongs to the last so many seconds of it (0: it is simply the one that is held).
    #[serde(default)]
    pub last: f32,
}

fn default_fps() -> f32 {
    8.0
}

/// One frame of a sheet that is cut to what is on it (`tools/artgen/glow.py`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    /// Where it is kept in the file: `[x, y, w, h]`.
    pub kept: [u16; 4],
    /// Its top left corner in the cell.
    pub at: [u16; 2],
}

/// `x,y,w,h,dx,dy;...`, one piece per frame.
fn pieces<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Piece>, D::Error> {
    let text = String::deserialize(d)?;
    text.split(';')
        .map(|p| {
            let n: Vec<u16> = p.split(',').filter_map(|v| v.parse().ok()).collect();
            <[u16; 6]>::try_from(n)
                .map(|[x, y, w, h, dx, dy]| Piece {
                    kept: [x, y, w, h],
                    at: [dx, dy],
                })
                .map_err(|_| serde::de::Error::custom(format!("not a piece: {p:?}")))
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SheetDef {
    /// `res://` path of the PNG.
    pub sheet: String,
    pub cell: [u32; 2],
    pub columns: u32,
    /// Feet / pivot pixel inside a cell.
    pub anchor: [f32; 2],
    pub animations: BTreeMap<String, SheetAnim>,
    /// A glow map keeps only what is lit: where each of its frames is kept (by frame of the sheet; empty: an
    /// ordinary sheet, by its cells).
    #[serde(default, deserialize_with = "pieces")]
    pub cut: Vec<Piece>,
    /// Everything else in the entry (collision, hitbox, behaviour notes...).
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl SheetDef {
    /// Number of rows the sheet needs (max animation row + 1).
    pub fn rows(&self) -> u32 {
        let cols = self.columns.max(1);
        self.animations
            .values()
            .map(|a| (a.row * cols + a.col + a.frames.max(1) - 1) / cols + 1)
            .max()
            .unwrap_or(1)
    }

    /// Sheet frame index (row-major, `columns` per row) for `anim` after `t` seconds.
    /// Unknown animations fall back to frame 0. Non-looping animations hold their last frame.
    pub fn frame_index(&self, anim: &str, t: f32) -> u32 {
        let Some(a) = self.animations.get(anim) else {
            return 0;
        };
        let n = a.frames.max(1);
        let f = (t.max(0.0) * a.fps) as u32;
        let f = if a.looping { f % n } else { f.min(n - 1) };
        a.row * self.columns + a.col + f
    }

    /// Whether a non-looping animation has played to its end.
    pub fn finished(&self, anim: &str, t: f32) -> bool {
        self.animations
            .get(anim)
            .is_none_or(|a| !a.looping && t * a.fps >= a.frames as f32)
    }

    /// An `[x, y, w, h]` rectangle from `extra[key]` (cell-pixel coordinates), if present.
    pub fn rect(&self, key: &str) -> Option<[f32; 4]> {
        rect_value(self.extra.get(key)?)
    }

    /// An `[x, y, w, h]` rectangle from `extra[key][sub]` (e.g. breakables' per-kind collision).
    pub fn sub_rect(&self, key: &str, sub: &str) -> Option<[f32; 4]> {
        rect_value(self.extra.get(key)?.get(sub)?)
    }
}

fn rect_value(v: &Value) -> Option<[f32; 4]> {
    let a = v.as_array()?;
    if a.len() != 4 {
        return None;
    }
    let mut out = [0.0; 4];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x.as_f64()? as f32;
    }
    Some(out)
}

/// A manifest file: entry key -> sheet.
pub type SheetManifest = BTreeMap<String, SheetDef>;

/// Parses a manifest, skipping entries that don't look like sheets (so unrelated keys in the
/// file never break loading). Returns the parsed entries and a list of skipped keys.
pub fn parse_manifest(json: &str) -> Result<(SheetManifest, Vec<String>), serde_json::Error> {
    let raw: BTreeMap<String, Value> = serde_json::from_str(json)?;
    let mut out = SheetManifest::new();
    let mut skipped = Vec::new();
    for (k, v) in raw {
        // Effect sheets nested under an entry (`"fx": { "colossus_orb": {...} }`) are listed
        // as top-level keys too.
        if let Some(fx) = v.get("fx").and_then(Value::as_object) {
            for (fk, fv) in fx {
                if let Ok(d) = serde_json::from_value::<SheetDef>(fv.clone()) {
                    out.insert(fk.clone(), d);
                }
            }
        }
        match serde_json::from_value::<SheetDef>(v) {
            Ok(d) => {
                out.insert(k, d);
            }
            Err(_) => skipped.push(k),
        }
    }
    Ok((out, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROPS: &str = include_str!("../../../godot/assets/props/props.json");
    const ENEMIES: &str = include_str!("../../../godot/assets/enemies/enemies.json");

    #[test]
    fn parses_props_manifest() {
        let (m, skipped) = parse_manifest(PROPS).unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        for key in [
            "chest",
            "checkpoint_shrine",
            "gate",
            "breakables",
            "spikes",
            "moving_platform",
            "merchant",
            "signpost",
            "lever",
        ] {
            assert!(m.contains_key(key), "missing {key}");
        }
        let chest = &m["chest"];
        assert_eq!(chest.cell, [32, 32]);
        assert_eq!(chest.rect("collision"), Some([6.0, 12.0, 20.0, 19.0]));
        assert_eq!(
            m["breakables"].sub_rect("collision", "crate"),
            Some([8.0, 16.0, 16.0, 15.0])
        );
    }

    #[test]
    fn every_glow_map_has_a_piece_for_each_frame_of_its_body() {
        let (m, _) = parse_manifest(ENEMIES).unwrap();
        let mut maps = 0;
        for (k, d) in &m {
            let Some(body) = k.strip_suffix("_glow").and_then(|b| m.get(b)) else {
                assert!(d.cut.is_empty(), "{k}");
                continue;
            };
            maps += 1;
            assert_eq!((d.cell, d.columns), (body.cell, body.columns), "{k}");
            assert_eq!(d.cut.len() as u32, body.rows() * body.columns, "{k}");
            for p in &d.cut {
                assert!(p.kept[2] > 0 && p.kept[3] > 0, "{k}: {p:?}");
                assert!(u32::from(p.at[0] + p.kept[2]) <= d.cell[0], "{k}: {p:?}");
                assert!(u32::from(p.at[1] + p.kept[3]) <= d.cell[1], "{k}: {p:?}");
            }
        }
        assert!(maps > 80, "{maps}");
        // What is no piece is no sheet, and says so.
        let bad = ENEMIES.replacen("\"cut\": \"", "\"cut\": \"1,2;", 1);
        assert_ne!(parse_manifest(&bad).unwrap().0.len(), m.len());
    }

    #[test]
    fn parses_enemies_manifest() {
        let (m, _) = parse_manifest(ENEMIES).unwrap();
        let grub = &m["shellgrub"];
        assert!(grub.animations.contains_key("walk"));
        // (From its feet: the cell has room to spare round it.)
        let [x, y, w, h] = grub.rect("hitbox").unwrap();
        let [ax, ay] = grub.anchor;
        assert_eq!([x - ax, y - ay, w, h], [-10.0, -18.0, 21.0, 18.0]);
        // Nested effect sheets are reachable by their own key.
        for fx in ["bloomspitter_glob", "colossus_orb", "colossus_slam_fx"] {
            assert!(m.contains_key(fx), "{fx}");
        }
        assert!(m["colossus_slam_fx"].animations.contains_key("telegraph"));
    }

    #[test]
    fn frame_indices() {
        let (m, _) = parse_manifest(PROPS).unwrap();
        let shrine = &m["checkpoint_shrine"];
        let active = &shrine.animations["active"];
        assert_eq!(
            shrine.frame_index("active", 0.0),
            active.row * shrine.columns
        );
        // Loops.
        let period = active.frames as f32 / active.fps;
        assert_eq!(
            shrine.frame_index("active", period + 0.01),
            shrine.frame_index("active", 0.01)
        );
        // Non-looping holds the last frame.
        let gate = &m["gate"];
        let op = &gate.animations["opening"];
        assert_eq!(
            gate.frame_index("opening", 100.0),
            op.row * gate.columns + op.frames - 1
        );
        assert!(gate.finished("opening", 100.0));
        assert!(!gate.finished("opening", 0.0));
        assert_eq!(gate.frame_index("nope", 1.0), 0);
    }
}
