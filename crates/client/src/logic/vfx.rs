//! VFX sprite-sheet manifest (`res://assets/vfx/vfx.json`), engine-free.
//!
//! Shape: a map `effect name -> sheet`, where the sheet file is `<name>.png` unless `path` is
//! given. Each sheet is a grid of `cell`-sized frames; `rows` optionally names rows (e.g.
//! `slash_arc` has `side`/`up`/`down`), `anchor` is the pivot inside a cell, and glyph sheets
//! (`damage_digits`) list their characters in `glyphs` and the pen `advance` in pixels.

use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SheetDef {
    #[serde(default)]
    pub path: Option<String>,
    pub cell: [u32; 2],
    #[serde(default)]
    pub anchor: Option<[f32; 2]>,
    #[serde(default = "one")]
    pub frames: u32,
    #[serde(default = "default_fps")]
    pub fps: f32,
    #[serde(default, rename = "loop")]
    pub looping: bool,
    #[serde(default)]
    pub rows: HashMap<String, u32>,
    #[serde(default)]
    pub glyphs: Option<String>,
    #[serde(default)]
    pub advance: Option<f32>,
}

fn one() -> u32 {
    1
}

fn default_fps() -> f32 {
    20.0
}

impl SheetDef {
    /// Texture path for effect `name` inside `dir`.
    pub fn texture_path(&self, dir: &str, name: &str) -> String {
        self.path
            .clone()
            .unwrap_or_else(|| format!("{dir}/{name}.png"))
    }

    /// Row index for a named row (0 if unnamed/unknown).
    pub fn row(&self, name: &str) -> u32 {
        self.rows.get(name).copied().unwrap_or(0)
    }

    /// Seconds one play-through lasts.
    pub fn duration(&self) -> f32 {
        self.frames.max(1) as f32 / self.fps.max(1.0)
    }

    /// Glyph cell indices for `text` (characters missing from the sheet are skipped).
    pub fn glyph_cells(&self, text: &str) -> Vec<u32> {
        let Some(glyphs) = &self.glyphs else {
            return Vec::new();
        };
        let glyphs: Vec<char> = glyphs.chars().collect();
        text.chars()
            .filter_map(|c| glyphs.iter().position(|g| *g == c).map(|i| i as u32))
            .collect()
    }
}

/// Parses the manifest. Also accepts `{ "effects": { ... } }`. Entries that don't parse are
/// skipped (reported in the second return value) rather than failing the whole file.
pub fn parse_manifest(
    json: &str,
) -> Result<(HashMap<String, SheetDef>, Vec<String>), serde_json::Error> {
    let mut root: serde_json::Value = serde_json::from_str(json)?;
    if let Some(effects) = root.get_mut("effects").map(serde_json::Value::take) {
        root = effects;
    }
    let mut out = HashMap::new();
    let mut bad = Vec::new();
    if let Some(obj) = root.as_object() {
        for (k, v) in obj {
            match serde_json::from_value::<SheetDef>(v.clone()) {
                Ok(d) => {
                    out.insert(k.clone(), d);
                }
                Err(e) => bad.push(format!("{k}: {e}")),
            }
        }
    }
    Ok((out, bad))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_manifest_has_the_combat_effects() {
        let src = include_str!("../../../../godot/assets/vfx/vfx.json");
        let (m, bad) = parse_manifest(src).unwrap();
        assert!(bad.is_empty(), "{bad:?}");
        for name in [
            "slash_arc",
            "hit_spark",
            "dash_puff",
            "land_dust",
            "death_poof",
            "heal_aura",
            "level_up",
            "damage_digits",
        ] {
            assert!(m.contains_key(name), "missing {name}");
        }
        let slash = &m["slash_arc"];
        assert_eq!(
            (slash.row("side"), slash.row("up"), slash.row("down")),
            (0, 1, 2)
        );
        assert_eq!(
            slash.texture_path("res://v", "slash_arc"),
            "res://v/slash_arc.png"
        );
        let digits = &m["damage_digits"];
        assert_eq!(digits.glyph_cells("12!"), vec![1, 2, 12]);
        assert_eq!(digits.row("crit"), 1);
        assert!(digits.advance.is_some());
    }

    #[test]
    fn lenient_parsing() {
        let (m, bad) =
            parse_manifest(r#"{ "effects": { "a": { "cell": [8, 8] }, "b": { "frames": 2 } } }"#)
                .unwrap();
        assert_eq!(m["a"].frames, 1);
        assert_eq!(m["a"].row("x"), 0);
        assert_eq!(bad.len(), 1, "b lacks a cell size");
        assert!((m["a"].duration() - 0.05).abs() < 1e-6);
    }
}
