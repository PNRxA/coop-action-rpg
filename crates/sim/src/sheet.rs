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

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SheetDef {
    /// `res://` path of the PNG.
    pub sheet: String,
    pub cell: [u32; 2],
    pub columns: u32,
    /// Feet / pivot pixel inside a cell.
    pub anchor: [f32; 2],
    pub animations: BTreeMap<String, SheetAnim>,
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
    fn parses_enemies_manifest() {
        let (m, _) = parse_manifest(ENEMIES).unwrap();
        let grub = &m["shellgrub"];
        assert!(grub.animations.contains_key("walk"));
        // (Measured from its feet: the cell around it may grow, the body may not.)
        let [x, y, w, h] = grub.rect("hitbox").unwrap();
        let [fx, fy] = grub.anchor;
        assert_eq!([x - fx, y - fy, w, h], [-10.0, -18.0, 21.0, 18.0]);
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
