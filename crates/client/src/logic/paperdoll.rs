//! Paper-doll layout: render layers, sprite-sheet geometry, the animation manifest, palettes and
//! placeholder shapes. Engine-independent; the Godot `AppearanceRig` node consumes this.
//!
//! Art spec (see docs/ASSETS.md): each layer variant is one PNG sheet of 48x48 cells, 6 columns x
//! 33 rows (11 action rows, 11 cosmetic rows: stances, emotes, profession poses, and 11 ranged
//! rows: aiming on the ground, in the air and on the run, see docs/RANGED.md), rows =
//! animations in a fixed order, feet anchor at (24, 46), facing right. Parts with dye channels,
//! glow or pattern support have a `<stem>_dye.png` mask next to the sheet (`logic/compose.rs`).

use std::collections::BTreeMap;
use std::sync::Arc;

use coop_protocol::{AnimState, Appearance, Rgba8, Slot};
use serde::Deserialize;
use serde_json::Value;

use super::moves::ClassMoves;

pub const CELL: u32 = 48;
pub const ANCHOR: [f32; 2] = [24.0, 46.0];
pub const COLUMNS: u32 = 6;
pub const ROWS: u32 = 33;

/// Drawn layers, back to front. `Hair` slot expands into `HairBack` + `Hair`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RenderLayer {
    Cape,
    HairBack,
    Body,
    Bottom,
    Top,
    Hip,
    Face,
    Mouth,
    Brows,
    FaceAcc,
    Hair,
    Headgear,
    Weapon,
}

impl RenderLayer {
    /// Something put on (not the body, the face or the hair).
    pub fn worn(self) -> bool {
        matches!(
            self,
            Self::Cape | Self::Bottom | Self::Top | Self::Hip | Self::Headgear | Self::Weapon
        )
    }

    pub const ALL: [RenderLayer; 13] = [
        RenderLayer::Cape,
        RenderLayer::HairBack,
        RenderLayer::Body,
        RenderLayer::Bottom,
        RenderLayer::Top,
        RenderLayer::Hip,
        RenderLayer::Face,
        RenderLayer::Mouth,
        RenderLayer::Brows,
        RenderLayer::FaceAcc,
        RenderLayer::Hair,
        RenderLayer::Headgear,
        RenderLayer::Weapon,
    ];

    /// Folder / file-name stem under `assets/characters/`.
    pub const fn dir(self) -> &'static str {
        match self {
            RenderLayer::Cape => "cape",
            RenderLayer::HairBack => "hair_back",
            RenderLayer::Body => "body",
            RenderLayer::Bottom => "bottom",
            RenderLayer::Top => "top",
            RenderLayer::Face => "face",
            RenderLayer::Hair => "hair",
            RenderLayer::Headgear => "headgear",
            RenderLayer::Weapon => "weapon",
            RenderLayer::Hip => "hip",
            RenderLayer::Mouth => "mouth",
            RenderLayer::Brows => "brows",
            RenderLayer::FaceAcc => "face_acc",
        }
    }

    /// Appearance slot that drives this layer.
    pub const fn slot(self) -> Slot {
        match self {
            RenderLayer::Cape => Slot::Cape,
            RenderLayer::HairBack | RenderLayer::Hair => Slot::Hair,
            RenderLayer::Body => Slot::Body,
            RenderLayer::Bottom => Slot::Bottom,
            RenderLayer::Top => Slot::Top,
            RenderLayer::Face => Slot::Face,
            RenderLayer::Headgear => Slot::Headgear,
            RenderLayer::Weapon => Slot::Weapon,
            RenderLayer::Hip => Slot::Hip,
            RenderLayer::Mouth => Slot::Mouth,
            RenderLayer::Brows => Slot::Brows,
            RenderLayer::FaceAcc => Slot::FaceAcc,
        }
    }

    /// `res://` path of a variant's dye mask (may not exist).
    pub fn mask_path(self, variant: u16) -> String {
        format!(
            "res://assets/characters/{0}/{0}_{1:02}_dye.png",
            self.dir(),
            variant
        )
    }

    /// `res://` path of a hat's hair mask (`headgear_NN_hair.png`, may not exist: bands and
    /// circlets keep the hair whole); `None` for every other layer.
    pub fn cut_path(self, variant: u16) -> Option<String> {
        (self == RenderLayer::Headgear).then(|| {
            format!(
                "res://assets/characters/{0}/{0}_{1:02}_hair.png",
                self.dir(),
                variant
            )
        })
    }

    /// Hair layers (a hat's hair mask hides them under the hat).
    pub fn is_hair(self) -> bool {
        matches!(self, RenderLayer::Hair | RenderLayer::HairBack)
    }

    /// `res://` path of a variant's sprite sheet, e.g. `res://assets/characters/hair/hair_01.png`.
    pub fn sheet_path(self, variant: u16) -> String {
        format!(
            "res://assets/characters/{0}/{0}_{1:02}.png",
            self.dir(),
            variant
        )
    }
}

/// One layer to draw: which sheet variant, its primary tint and the resolved dye channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerSpec {
    pub layer: RenderLayer,
    pub variant: u16,
    pub tint: Rgba8,
    /// Primary, secondary, trim (defaults resolved).
    pub dyes: [Rgba8; 3],
    pub pattern: u8,
}

/// Eye colour when the player picked none.
pub const DEFAULT_IRIS: Rgba8 = Rgba8::rgb(70, 120, 160);
/// Horn / antenna colour of body features when none is picked.
pub const DEFAULT_FEATURE: Rgba8 = Rgba8::rgb(232, 224, 205);

fn item_default(slot: Slot, variant: u16, channel: usize) -> Option<Rgba8> {
    let it = super::cosmetic_catalog::catalog().item(slot, variant)?;
    let id = it.dyes.as_ref()?.get(channel)?;
    super::cosmetics::dye(id).map(|d| d.rgb)
}

/// Resolves an appearance into drawable layers, back to front. Unpicked secondary / trim dyes
/// fall back to the part's catalogue defaults; facial hair and brows follow the hair colour.
pub fn render_layers(app: &Appearance) -> Vec<LayerSpec> {
    let hair = app.get(Slot::Hair).map(|p| p.tint);
    RenderLayer::ALL
        .iter()
        .filter_map(|&layer| {
            let slot = layer.slot();
            let part = app.get(slot)?;
            let tint = app.tint_of(slot, part);
            let second = part.dye2.unwrap_or_else(|| match slot {
                Slot::Face => item_default(slot, part.id, 1).unwrap_or(DEFAULT_IRIS),
                Slot::Body => DEFAULT_FEATURE,
                Slot::Mouth => hair.unwrap_or(Rgba8::rgb(70, 45, 30)),
                Slot::Hair => tint,
                _ => item_default(slot, part.id, 1).unwrap_or(tint),
            });
            let trim = part
                .dye3
                .or_else(|| item_default(slot, part.id, 2))
                .unwrap_or(second);
            Some(LayerSpec {
                layer,
                variant: part.id,
                tint,
                dyes: [tint, second, trim],
                pattern: part.pattern,
            })
        })
        .collect()
}

/// One animation row of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimDef {
    pub name: String,
    pub row: u32,
    pub frames: u32,
    pub fps: f32,
    pub looping: bool,
}

/// Sheet geometry + animation table. Defaults to the spec; can be overridden by
/// `assets/characters/anim.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimSheet {
    pub cell: [u32; 2],
    pub anchor: [f32; 2],
    pub columns: u32,
    pub rows: u32,
    pub anims: Vec<AnimDef>,
    /// Attacks of the weapon classes that have their own (`logic/moves.rs`), by class key. Their cells
    /// follow the base rows in a composed look.
    pub moves: Arc<BTreeMap<String, ClassMoves>>,
}

const DEFAULT_ANIMS: [(&str, u32, f32, bool); 33] = [
    ("idle", 4, 6.0, true),
    ("run", 6, 12.0, true),
    ("jump", 2, 10.0, false),
    ("fall", 2, 10.0, true),
    ("dash", 2, 16.0, false),
    ("slash_side", 4, 16.0, false),
    ("slash_up", 4, 16.0, false),
    ("slash_down", 4, 16.0, false),
    ("hurt", 1, 1.0, false),
    ("death", 4, 8.0, false),
    ("wall_slide", 1, 1.0, true),
    ("idle_b", 4, 5.0, true),
    ("idle_c", 4, 5.0, true),
    ("sit", 4, 3.0, true),
    ("lean", 4, 3.0, true),
    ("cheer", 4, 8.0, true),
    ("wave", 4, 8.0, true),
    ("dance", 6, 10.0, true),
    ("mine", 4, 8.0, true),
    ("forage", 4, 6.0, true),
    ("fish", 4, 4.0, true),
    ("craft", 4, 8.0, true),
    ("aim_side", 4, 10.0, false),
    ("aim_up", 4, 10.0, false),
    ("aim_high", 4, 10.0, false),
    ("aim_down", 4, 10.0, false),
    ("air_side", 4, 10.0, false),
    ("air_up", 4, 10.0, false),
    ("air_high", 4, 10.0, false),
    ("air_down", 4, 10.0, false),
    ("air_low", 4, 10.0, false),
    ("run_aim", 6, 12.0, true),
    ("run_aim_up", 6, 12.0, true),
];

impl Default for AnimSheet {
    fn default() -> Self {
        Self {
            cell: [CELL, CELL],
            anchor: ANCHOR,
            columns: COLUMNS,
            rows: ROWS,
            anims: DEFAULT_ANIMS
                .iter()
                .enumerate()
                .map(|(row, &(name, frames, fps, looping))| AnimDef {
                    name: name.to_owned(),
                    row: row as u32,
                    frames,
                    fps,
                    looping,
                })
                .collect(),
            moves: Arc::default(),
        }
    }
}

/// Animation row name for a replicated state.
pub const fn anim_name(state: AnimState) -> &'static str {
    match state {
        AnimState::Idle => "idle",
        AnimState::Run => "run",
        AnimState::Jump => "jump",
        AnimState::Fall => "fall",
        AnimState::Dash => "dash",
        AnimState::AttackSide => "slash_side",
        AnimState::AttackUp => "slash_up",
        AnimState::AttackDown => "slash_down",
        AnimState::Hurt => "hurt",
        // Downed reuses the death row (it holds its last frame) until a dedicated row exists.
        AnimState::Dead | AnimState::Downed => "death",
        AnimState::WallSlide => "wall_slide",
        AnimState::Sit => "sit",
        AnimState::Lean => "lean",
        AnimState::Cheer => "cheer",
        AnimState::Wave => "wave",
        AnimState::Dance => "dance",
        AnimState::Mine => "mine",
        AnimState::Forage => "forage",
        AnimState::Fish => "fish",
        AnimState::Craft => "craft",
    }
}

/// Idle row for an idle stance (`Style::stance`): 0 steady, 1 hand on hip, 2 arms folded, 3 leaning on
/// nothing.
pub const fn stance_row(stance: u8) -> &'static str {
    match stance {
        1 => "idle_b",
        2 => "idle_c",
        3 => "lean",
        _ => "idle",
    }
}

impl AnimSheet {
    /// Parses a manifest leniently. Accepted shapes for `animations`: a list of
    /// `{name,row,frames,fps,loop}` objects, or a map `name -> {row,frames,fps,loop}`.
    /// Missing fields fall back to the spec defaults.
    pub fn from_json(src: &str) -> Result<Self, serde_json::Error> {
        let v: Value = serde_json::from_str(src)?;
        let mut sheet = Self::default();
        let pair = |v: &Value| -> Option<[f64; 2]> {
            let a = v.as_array()?;
            Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
        };
        if let Some([w, h]) = v.get("cell").and_then(pair) {
            sheet.cell = [w as u32, h as u32];
        } else if let Some(c) = v.get("cell_size").and_then(Value::as_u64) {
            sheet.cell = [c as u32, c as u32];
        }
        if let Some([x, y]) = v.get("anchor").and_then(pair) {
            sheet.anchor = [x as f32, y as f32];
        }
        if let Some(c) = v.get("columns").and_then(Value::as_u64) {
            sheet.columns = c as u32;
        }
        if let Some(r) = v.get("rows").and_then(Value::as_u64) {
            sheet.rows = r as u32;
        }
        let entries: Vec<(String, &Value)> = match v.get("animations") {
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(|e| Some((e.get("name")?.as_str()?.to_owned(), e)))
                .collect(),
            Some(Value::Object(map)) => map.iter().map(|(k, e)| (k.clone(), e)).collect(),
            _ => Vec::new(),
        };
        for (i, (name, e)) in entries.into_iter().enumerate() {
            let existing = sheet.anims.iter().position(|a| a.name == name);
            let base = existing.map(|i| sheet.anims[i].clone()).unwrap_or(AnimDef {
                name: name.clone(),
                row: i as u32,
                frames: 1,
                fps: 8.0,
                looping: true,
            });
            let def = AnimDef {
                name,
                row: e
                    .get("row")
                    .and_then(Value::as_u64)
                    .map_or(base.row, |r| r as u32),
                frames: e
                    .get("frames")
                    .and_then(Value::as_u64)
                    .map_or(base.frames, |f| f as u32)
                    .max(1),
                fps: e
                    .get("fps")
                    .and_then(Value::as_f64)
                    .map_or(base.fps, |f| f as f32),
                looping: e
                    .get("loop")
                    .and_then(Value::as_bool)
                    .unwrap_or(base.looping),
            };
            match existing {
                Some(i) => sheet.anims[i] = def,
                None => sheet.anims.push(def),
            }
        }
        if let Some(m) = v.get("moves") {
            sheet.moves = Arc::new(BTreeMap::deserialize(m)?);
        }
        Ok(sheet)
    }

    pub fn get(&self, name: &str) -> Option<&AnimDef> {
        self.anims.iter().find(|a| a.name == name)
    }

    /// Sheet frame index (row * columns + col) for `state` after `t` seconds in it.
    pub fn frame_index(&self, state: AnimState, t: f32) -> u32 {
        self.frame_index_named(anim_name(state), t)
    }

    /// Sheet frame index for the row called `name` (the first row if unknown).
    pub fn frame_index_named(&self, name: &str, t: f32) -> u32 {
        let Some(a) = self.get(name).or_else(|| self.anims.first()) else {
            return 0;
        };
        let n = ((t.max(0.0) * a.fps) as u32).min(u32::MAX - 1);
        let col = if a.looping {
            n % a.frames
        } else {
            n.min(a.frames - 1)
        };
        a.row * self.columns + col.min(self.columns - 1)
    }
}

/// Number of variants available per slot when no art is present (placeholder catalogue).
pub const fn placeholder_variants(slot: Slot) -> u16 {
    match slot {
        Slot::Cape => 3,
        Slot::Body => 2,
        Slot::Bottom => 3,
        Slot::Top => 3,
        Slot::Face => 3,
        Slot::Hair => 4,
        Slot::Headgear => 3,
        Slot::Weapon => 3,
        Slot::Brows | Slot::Mouth | Slot::FaceAcc | Slot::Hip => 0,
    }
}

/// Skin tones offered by the creator: the first eight are the original set (old saves cycle
/// the same way), then more human tones, then non-human tints.
pub const SKIN_TONES: [Rgba8; 22] = [
    Rgba8::rgb(255, 224, 196),
    Rgba8::rgb(241, 194, 160),
    Rgba8::rgb(224, 172, 130),
    Rgba8::rgb(198, 134, 94),
    Rgba8::rgb(160, 104, 70),
    Rgba8::rgb(118, 74, 48),
    Rgba8::rgb(84, 52, 36),
    Rgba8::rgb(150, 200, 170),
    Rgba8::rgb(250, 232, 220),
    Rgba8::rgb(234, 200, 170),
    Rgba8::rgb(214, 160, 120),
    Rgba8::rgb(184, 120, 86),
    Rgba8::rgb(140, 90, 62),
    Rgba8::rgb(100, 62, 44),
    // non-human
    Rgba8::rgb(120, 160, 110),
    Rgba8::rgb(110, 140, 190),
    Rgba8::rgb(150, 150, 160),
    Rgba8::rgb(190, 110, 100),
    Rgba8::rgb(180, 160, 220),
    Rgba8::rgb(90, 150, 150),
    Rgba8::rgb(230, 225, 205),
    Rgba8::rgb(70, 70, 90),
];

/// Dye colours offered for hair / clothing / gear.
pub const DYES: [Rgba8; 12] = [
    Rgba8::rgb(240, 240, 235),
    Rgba8::rgb(40, 40, 48),
    Rgba8::rgb(70, 45, 30),
    Rgba8::rgb(150, 90, 40),
    Rgba8::rgb(230, 200, 110),
    Rgba8::rgb(200, 60, 50),
    Rgba8::rgb(230, 130, 50),
    Rgba8::rgb(90, 170, 80),
    Rgba8::rgb(60, 110, 170),
    Rgba8::rgb(110, 80, 170),
    Rgba8::rgb(220, 120, 170),
    Rgba8::rgb(200, 200, 210),
];

/// Placeholder geometry for a layer variant: rectangles `[x, y, w, h]` relative to the feet
/// anchor, facing right. Intentionally crude; replaced by sprite sheets when present.
pub fn placeholder_rects(layer: RenderLayer, variant: u16) -> Vec<[f32; 4]> {
    let v = variant.max(1);
    match layer {
        RenderLayer::Cape => vec![[-9.0, -31.0, 5.0, 14.0 + 4.0 * f32::from(v)]],
        RenderLayer::HairBack => match v {
            1 => vec![],
            2 => vec![[-8.0, -40.0, 4.0, 14.0]],
            3 => vec![[-8.0, -40.0, 4.0, 22.0]],
            _ => vec![[-9.0, -42.0, 5.0, 8.0], [-11.0, -36.0, 4.0, 4.0]],
        },
        RenderLayer::Body => {
            let w = if v == 2 { 12.0 } else { 10.0 };
            vec![
                [-6.0, -42.0, 12.0, 11.0],
                [-w / 2.0, -31.0, w, 15.0],
                [-5.0, -16.0, 4.0, 15.0],
                [1.0, -16.0, 4.0, 15.0],
            ]
        }
        RenderLayer::Bottom => {
            let len = [9.0, 14.0, 6.0][usize::from((v - 1) % 3)];
            vec![[-6.0, -18.0, 12.0, len]]
        }
        RenderLayer::Top => {
            let len = [14.0, 18.0, 10.0][usize::from((v - 1) % 3)];
            vec![[-6.0, -31.0, 12.0, len], [-7.0, -31.0, 2.0, 8.0]]
        }
        RenderLayer::Face => match v {
            1 => vec![[2.0, -38.0, 2.0, 2.0]],
            2 => vec![[1.0, -38.0, 3.0, 2.0], [3.0, -34.0, 2.0, 1.0]],
            _ => vec![[2.0, -39.0, 2.0, 3.0], [4.0, -36.0, 1.0, 1.0]],
        },
        RenderLayer::Hair => match v {
            1 => vec![[-7.0, -44.0, 14.0, 4.0]],
            2 => vec![[-7.0, -45.0, 14.0, 5.0], [-7.0, -41.0, 3.0, 6.0]],
            3 => vec![[-6.0, -47.0, 12.0, 6.0]],
            _ => vec![[-7.0, -44.0, 14.0, 3.0], [-3.0, -48.0, 6.0, 4.0]],
        },
        RenderLayer::Headgear => match v {
            1 => vec![[-8.0, -46.0, 16.0, 4.0], [-4.0, -49.0, 8.0, 3.0]],
            2 => vec![[-7.0, -47.0, 14.0, 9.0]],
            _ => vec![[-9.0, -45.0, 18.0, 2.0], [-5.0, -50.0, 10.0, 5.0]],
        },
        RenderLayer::Weapon => {
            let len = [14.0, 20.0, 10.0][usize::from((v - 1) % 3)];
            vec![[5.0, -26.0, len, 3.0], [4.0, -28.0, 2.0, 7.0]]
        }
        RenderLayer::Hip | RenderLayer::Mouth | RenderLayer::Brows | RenderLayer::FaceAcc => {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::PartRef;

    #[test]
    fn default_sheet_matches_spec() {
        let s = AnimSheet::default();
        assert_eq!(s.anims.len() as u32, ROWS);
        assert!(s.anims.iter().all(|a| a.frames <= COLUMNS));
        assert_eq!(s.get("slash_down").unwrap().row, 7);
        assert_eq!(s.get("wall_slide").unwrap().row, 10);
        assert_eq!(s.get("craft").unwrap().row, 21);
        // Ranged rows (docs/RANGED.md): frame = phase, so four frames, or the run's six.
        assert_eq!(s.get("aim_side").unwrap().row, 22);
        assert_eq!(s.get("air_low").unwrap().row, 30);
        assert_eq!(s.get("run_aim_up").unwrap().row, 32);
        assert!(s.anims[22..31].iter().all(|a| a.frames == 4));
        assert!(s.anims[31..].iter().all(|a| a.frames == 6 && a.looping));
        // Every replicated state has a row.
        for st in [
            AnimState::Idle,
            AnimState::Run,
            AnimState::Jump,
            AnimState::Fall,
            AnimState::Dash,
            AnimState::AttackSide,
            AnimState::AttackUp,
            AnimState::AttackDown,
            AnimState::Hurt,
            AnimState::Dead,
            AnimState::WallSlide,
            AnimState::Sit,
            AnimState::Lean,
            AnimState::Cheer,
            AnimState::Wave,
            AnimState::Dance,
            AnimState::Mine,
            AnimState::Forage,
            AnimState::Fish,
            AnimState::Craft,
        ] {
            assert!(s.get(anim_name(st)).is_some(), "{st:?}");
        }
    }

    #[test]
    fn frame_index_loops_and_clamps() {
        let s = AnimSheet::default();
        // run: row 1, 6 frames @ 12fps
        assert_eq!(s.frame_index(AnimState::Run, 0.0), COLUMNS);
        assert_eq!(s.frame_index(AnimState::Run, 0.5), COLUMNS); // 6 frames later wraps
        // death: row 9, non-looping, clamps on last frame
        assert_eq!(s.frame_index(AnimState::Dead, 100.0), 9 * COLUMNS + 3);
    }

    #[test]
    fn manifest_overrides() {
        let list = r#"{"cell":[48,48],"anchor":[24,46],"animations":[{"name":"run","row":1,"frames":6,"fps":10,"loop":true},{"name":"idle","frames":3}]}"#;
        let s = AnimSheet::from_json(list).unwrap();
        assert_eq!(s.get("run").unwrap().fps, 10.0);
        assert_eq!(s.get("idle").unwrap().frames, 3);
        assert_eq!(s.get("idle").unwrap().row, 0);
        let map = r#"{"animations":{"dash":{"row":4,"frames":2,"fps":20}}}"#;
        let s = AnimSheet::from_json(map).unwrap();
        assert_eq!(s.get("dash").unwrap().fps, 20.0);
        assert!(AnimSheet::from_json("not json").is_err());
    }

    #[test]
    fn hair_expands_to_two_layers_with_hair_tint() {
        let mut a = Appearance::default();
        let brown = Rgba8::rgb(70, 45, 30);
        a.set(Slot::Hair, Some(PartRef::new(2, brown)));
        let layers = render_layers(&a);
        let hair: Vec<_> = layers
            .iter()
            .filter(|l| l.layer.slot() == Slot::Hair)
            .collect();
        assert_eq!(hair.len(), 2);
        assert!(hair.iter().all(|l| l.tint == brown && l.variant == 2));
        // Back to front ordering.
        let order: Vec<_> = layers.iter().map(|l| l.layer).collect();
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(order, sorted);
        // Body follows skin tone.
        let body = layers
            .iter()
            .find(|l| l.layer == RenderLayer::Body)
            .unwrap();
        assert_eq!(body.tint, a.skin);
    }

    #[test]
    fn dyes_resolve_with_defaults() {
        let mut a = Appearance::default();
        let mut hair = a.get(Slot::Hair).unwrap();
        hair.dye2 = Some(Rgba8::rgb(1, 2, 3));
        a.set(Slot::Hair, Some(hair));
        let layers = render_layers(&a);
        let h = layers
            .iter()
            .find(|l| l.layer == RenderLayer::Hair)
            .unwrap();
        assert_eq!(h.dyes[1], Rgba8::rgb(1, 2, 3));
        assert_eq!(h.dyes[2], Rgba8::rgb(1, 2, 3), "trim follows the secondary");
        // facial hair follows the hair colour, eyes get a default iris
        let m = layers
            .iter()
            .find(|l| l.layer == RenderLayer::Mouth)
            .unwrap();
        assert_eq!(m.dyes[1], hair.tint);
        let e = layers
            .iter()
            .find(|l| l.layer == RenderLayer::Face)
            .unwrap();
        assert_eq!(e.dyes[1], DEFAULT_IRIS);
        // a set piece brings its catalogue dyes
        let it = crate::logic::cosmetic_catalog::catalog()
            .items
            .iter()
            .find(|i| i.dyes.is_some() && i.slot == Some(Slot::Top))
            .unwrap();
        a.set(Slot::Top, Some(PartRef::new(it.variant, Rgba8::WHITE)));
        let t = render_layers(&a)
            .into_iter()
            .find(|l| l.layer == RenderLayer::Top)
            .unwrap();
        let want = crate::logic::cosmetics::dye(&it.dyes.as_ref().unwrap()[1])
            .unwrap()
            .rgb;
        assert_eq!(t.dyes[1], want);
    }

    #[test]
    fn stances_pick_rows() {
        let s = AnimSheet::default();
        assert_eq!(s.frame_index_named(stance_row(2), 0.0), 12 * COLUMNS);
        assert_eq!(s.frame_index_named(stance_row(0), 0.0), 0);
        assert_eq!(s.frame_index_named("nope", 0.0), 0);
    }

    #[test]
    fn sheet_paths() {
        assert_eq!(
            RenderLayer::HairBack.sheet_path(1),
            "res://assets/characters/hair_back/hair_back_01.png"
        );
    }
}
