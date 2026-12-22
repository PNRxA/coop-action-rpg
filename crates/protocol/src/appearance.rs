//! Layered "paper-doll" character appearance.
//!
//! An [`Appearance`] is a skin tone plus one optional [`PartRef`] per [`Slot`]. Each part is a
//! numeric id into that slot's catalogue (resolved client-side to a sprite layer, or to a
//! placeholder shape when no art exists yet) and up to three dye colours (primary, secondary,
//! trim) plus an optional pattern overlay. [`Style`] carries the rest of the look: idle stance,
//! companion, nameplate badge and title style.
//!
//! Format history ([`Appearance::v`], also the save format): 0 = before the cosmetics update
//! (faces were one layer: eyes + mouth); 1 = faces split into `Face` (eyes), `Mouth` and
//! `Brows`, dye channels, patterns and [`Style`] (protocol v12). [`Appearance::sanitize`]
//! upgrades old data.

use serde::{Deserialize, Serialize};

/// 8-bit RGBA colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Components as `0.0..=1.0` floats, for engine colour types.
    pub fn to_f32(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a].map(|c| f32::from(c) / 255.0)
    }
}

/// A customisable paper-doll slot. Variants are listed in back-to-front draw order (see
/// [`Slot::DRAW_ORDER`]). Part ids are 1-based variant numbers (`hair` id 1 = `hair_01.png`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Slot {
    /// Cape / back item, drawn behind the body.
    Cape,
    Body,
    Bottom,
    Top,
    Face,
    /// Hair. Rendered as two layers: `hair_back` (behind the body) and `hair` (in front of the
    /// face); both use this part's variant and tint.
    Hair,
    Headgear,
    Weapon,
    // ---- Protocol v12 (cosmetics). Append only. ----
    /// Eyebrows (hair-tinted).
    Brows,
    /// Mouth and facial hair. Always present (like `Face`, which is now the eyes).
    Mouth,
    /// Face accessory: glasses, masks, scarves, face paint.
    FaceAcc,
    /// Hip / held accessory: pouches, a belt lantern, a tome.
    Hip,
}

impl Slot {
    /// Back-to-front order in which layers are drawn (no longer the `Ord` order: slots added
    /// later sit between the old ones).
    pub const DRAW_ORDER: [Slot; 12] = [
        Slot::Cape,
        Slot::Body,
        Slot::Bottom,
        Slot::Top,
        Slot::Hip,
        Slot::Face,
        Slot::Mouth,
        Slot::Brows,
        Slot::FaceAcc,
        Slot::Hair,
        Slot::Headgear,
        Slot::Weapon,
    ];

    /// Stable lowercase name, used for asset folders and file names.
    pub const fn as_str(self) -> &'static str {
        match self {
            Slot::Cape => "cape",
            Slot::Body => "body",
            Slot::Face => "face",
            Slot::Bottom => "bottom",
            Slot::Top => "top",
            Slot::Hair => "hair",
            Slot::Headgear => "headgear",
            Slot::Weapon => "weapon",
            Slot::Brows => "brows",
            Slot::Mouth => "mouth",
            Slot::FaceAcc => "face_acc",
            Slot::Hip => "hip",
        }
    }

    /// Slot from its [`Slot::as_str`] name.
    pub fn from_name(s: &str) -> Option<Slot> {
        Slot::DRAW_ORDER.into_iter().find(|x| x.as_str() == s)
    }

    /// Whether the slot may be left empty (e.g. no hat). Body, eyes and mouth are always
    /// present.
    pub const fn optional(self) -> bool {
        !matches!(self, Slot::Body | Slot::Face | Slot::Mouth)
    }

    /// Whether the slot's tint follows the skin tone instead of its own colour.
    pub const fn uses_skin_tone(self) -> bool {
        matches!(self, Slot::Body)
    }
}

/// One equipped/cosmetic layer: a catalogue id plus its dyes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PartRef {
    pub id: u16,
    /// Primary dye.
    pub tint: Rgba8,
    /// Secondary dye (second cloth, hair tips, eye colour, facial hair); `None` = the part's
    /// default. Protocol v12 / appearance format 1.
    #[serde(default)]
    pub dye2: Option<Rgba8>,
    /// Trim dye (belts, edges, gems, glow accents); `None` = the part's default.
    #[serde(default)]
    pub dye3: Option<Rgba8>,
    /// Pattern overlay on the primary cloth (0 = none; client-side pattern number).
    #[serde(default)]
    pub pattern: u8,
}

impl PartRef {
    pub const fn new(id: u16, tint: Rgba8) -> Self {
        Self {
            id,
            tint,
            dye2: None,
            dye3: None,
            pattern: 0,
        }
    }
}

/// Maximum length of a companion's name, in characters.
pub const MAX_COMPANION_NAME: usize = 14;

/// The look beyond the paper-doll layers (appearance format 1). Numbers index client-side
/// catalogues (`data/cosmetics.json`); unknown numbers are ignored by the receiver.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Style {
    /// Idle stance (0 = the default idle row).
    pub stance: u8,
    /// Cosmetic companion following the player (0 = none).
    pub companion: u8,
    /// The companion's name (empty = its species name).
    pub companion_name: String,
    /// Nameplate badge (0 = none).
    pub badge: u8,
    /// Title / nameplate style (0 = plain).
    pub plate: u8,
    // ---- Protocol v19 (companions). Append only; a missing field is a plain companion. ----
    /// The companion's colour (0 = the one it comes in).
    #[serde(default)]
    pub companion_colour: u8,
    /// What it wears (accessory number, 0 = nothing).
    #[serde(default)]
    pub companion_wears: u8,
    /// Its bond level, for the inspect panel and what it does by itself (0 = just met).
    #[serde(default)]
    pub companion_bond: u8,
}

/// Current appearance format (see the module docs).
pub const APPEARANCE_FORMAT: u8 = 1;

/// Full visual description of a character, as seen by every player.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Appearance {
    pub skin: Rgba8,
    /// Sorted by slot, at most one entry per slot.
    parts: Vec<(Slot, PartRef)>,
    /// Format version (0 when loaded from data that predates the field).
    #[serde(default)]
    pub v: u8,
    #[serde(default)]
    pub style: Style,
}

impl Default for Appearance {
    fn default() -> Self {
        let mut a = Self {
            skin: Rgba8::rgb(224, 172, 130),
            parts: Vec::new(),
            v: APPEARANCE_FORMAT,
            style: Style::default(),
        };
        a.set(Slot::Body, Some(PartRef::new(1, Rgba8::WHITE)));
        a.set(Slot::Face, Some(PartRef::new(1, Rgba8::WHITE)));
        a.set(Slot::Mouth, Some(PartRef::new(1, Rgba8::WHITE)));
        a.set(Slot::Hair, Some(PartRef::new(1, Rgba8::rgb(70, 45, 30))));
        a.set(Slot::Top, Some(PartRef::new(1, Rgba8::rgb(60, 110, 170))));
        a.set(Slot::Bottom, Some(PartRef::new(1, Rgba8::rgb(60, 60, 70))));
        a.set(
            Slot::Weapon,
            Some(PartRef::new(1, Rgba8::rgb(200, 200, 210))),
        );
        a
    }
}

impl Appearance {
    /// Part in `slot`, if any.
    pub fn get(&self, slot: Slot) -> Option<PartRef> {
        self.parts
            .binary_search_by_key(&slot, |(s, _)| *s)
            .ok()
            .map(|i| self.parts[i].1)
    }

    /// Sets or clears the part in `slot`. Clearing a non-optional slot is ignored.
    pub fn set(&mut self, slot: Slot, part: Option<PartRef>) {
        match (self.parts.binary_search_by_key(&slot, |(s, _)| *s), part) {
            (Ok(i), Some(p)) => self.parts[i].1 = p,
            (Ok(i), None) if slot.optional() => {
                self.parts.remove(i);
            }
            (Ok(_), None) => {}
            (Err(i), Some(p)) => self.parts.insert(i, (slot, p)),
            (Err(_), None) => {}
        }
    }

    /// Layers in back-to-front draw order.
    pub fn layers(&self) -> impl Iterator<Item = (Slot, PartRef)> + '_ {
        Slot::DRAW_ORDER
            .into_iter()
            .filter_map(|s| self.get(s).map(|p| (s, p)))
    }

    /// Effective tint of a layer (body follows skin tone).
    pub fn tint_of(&self, slot: Slot, part: PartRef) -> Rgba8 {
        if slot.uses_skin_tone() {
            self.skin
        } else {
            part.tint
        }
    }

    /// Restores invariants after deserialising untrusted data (sorted, unique slots,
    /// mandatory slots present). Cheap; call on anything received from the network.
    ///
    /// Also upgrades format-0 data: the old combined face N becomes eyes N + mouth N (+ the
    /// stern brows that old face 2 had), so an old character looks the same.
    pub fn sanitize(&mut self) {
        self.parts.sort_by_key(|(s, _)| *s);
        self.parts.dedup_by_key(|(s, _)| *s);
        if self.v == 0 {
            let face = self.get(Slot::Face).map_or(1, |p| p.id);
            if self.get(Slot::Mouth).is_none() {
                self.set(
                    Slot::Mouth,
                    Some(PartRef::new(face.clamp(1, 8), Rgba8::WHITE)),
                );
            }
            if face == 2 && self.get(Slot::Brows).is_none() {
                self.set(Slot::Brows, Some(PartRef::new(1, Rgba8::rgb(40, 40, 48))));
            }
            self.v = APPEARANCE_FORMAT;
        }
        for slot in [Slot::Body, Slot::Face, Slot::Mouth] {
            if self.get(slot).is_none() {
                self.set(slot, Some(PartRef::new(1, Rgba8::WHITE)));
            }
        }
        if !crate::is_companion_name(&self.style.companion_name) {
            self.style.companion_name = crate::normalize_companion_name(&self.style.companion_name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_order_has_every_slot_once() {
        let mut sorted = Slot::DRAW_ORDER.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), Slot::DRAW_ORDER.len());
        for s in Slot::DRAW_ORDER {
            assert_eq!(Slot::from_name(s.as_str()), Some(s));
        }
    }

    #[test]
    fn old_faces_are_split() {
        // A format-0 appearance as an old save stores it (no mouth, no `v`).
        let json = r#"{"skin":{"r":1,"g":2,"b":3,"a":255},"parts":[["Body",{"id":1,"tint":{"r":255,"g":255,"b":255,"a":255}}],["Face",{"id":2,"tint":{"r":255,"g":255,"b":255,"a":255}}]]}"#;
        let mut a: Appearance = serde_json::from_str(json).unwrap();
        assert_eq!(a.v, 0);
        a.sanitize();
        assert_eq!(a.v, APPEARANCE_FORMAT);
        assert_eq!(a.get(Slot::Mouth).map(|p| p.id), Some(2));
        assert_eq!(a.get(Slot::Brows).map(|p| p.id), Some(1));
        assert_eq!(a.get(Slot::Face).unwrap().dye2, None);
        // Upgrading twice changes nothing; a new appearance is not touched.
        let b = a.clone();
        a.sanitize();
        assert_eq!(a, b);
        let mut n = Appearance::default();
        n.set(Slot::Brows, None);
        n.sanitize();
        assert!(n.get(Slot::Brows).is_none());
    }

    #[test]
    fn set_get_clear() {
        let mut a = Appearance::default();
        assert!(a.get(Slot::Headgear).is_none());
        let hat = PartRef::new(3, Rgba8::rgb(1, 2, 3));
        a.set(Slot::Headgear, Some(hat));
        assert_eq!(a.get(Slot::Headgear), Some(hat));
        a.set(Slot::Headgear, None);
        assert!(a.get(Slot::Headgear).is_none());
        // Mandatory slots cannot be cleared.
        a.set(Slot::Body, None);
        assert!(a.get(Slot::Body).is_some());
    }

    #[test]
    fn layers_are_back_to_front() {
        let mut a = Appearance::default();
        a.set(Slot::Cape, Some(PartRef::new(1, Rgba8::WHITE)));
        let order: Vec<Slot> = a.layers().map(|(s, _)| s).collect();
        let pos = |s: &Slot| Slot::DRAW_ORDER.iter().position(|x| x == s).unwrap();
        assert!(order.windows(2).all(|w| pos(&w[0]) < pos(&w[1])));
        assert_eq!(order.first(), Some(&Slot::Cape));
        let mut b = Appearance::default();
        b.set(Slot::Hip, Some(PartRef::new(1, Rgba8::WHITE)));
        let order: Vec<Slot> = b.layers().map(|(s, _)| s).collect();
        let hip = order.iter().position(|s| *s == Slot::Hip).unwrap();
        let face = order.iter().position(|s| *s == Slot::Face).unwrap();
        assert!(hip < face, "hip accessories draw under the head");
    }

    #[test]
    fn wire_size_stays_small() {
        // A fully dressed look: every slot, every dye channel, a pattern, a named companion.
        let mut a = Appearance::default();
        for s in Slot::DRAW_ORDER {
            let mut p = PartRef::new(30, Rgba8::rgb(10, 20, 30));
            p.dye2 = Some(Rgba8::rgb(1, 2, 3));
            p.dye3 = Some(Rgba8::rgb(4, 5, 6));
            p.pattern = 2;
            a.set(s, Some(p));
        }
        a.style = Style {
            stance: 2,
            companion: 3,
            companion_name: "Sir Glimmer".into(),
            badge: 4,
            plate: 1,
            companion_colour: 3,
            companion_wears: 6,
            companion_bond: 10,
        };
        let full = crate::encode(&a).unwrap().len();
        let plain = crate::encode(&Appearance::default()).unwrap().len();
        assert!(full <= 240, "{full} bytes");
        assert!(plain <= 100, "{plain} bytes");
        let back: Appearance = crate::decode(&crate::encode(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }

    /// Protocol v19 appended the companion's colour, accessory and bond to the end of `Style`, the
    /// last field of the last field: what a v18 build wrote is a prefix of it, and a v18 build
    /// reads the start of what v19 writes.
    #[test]
    fn v19_companion_fields_are_appended() {
        let mut a = Appearance::default();
        a.style.companion = 13;
        a.style.companion_name = "Pip".into();
        let bytes = crate::encode(&a).unwrap();
        let (old, new) = bytes.split_at(bytes.len() - 3);
        assert_eq!(new, [0, 0, 0]);
        assert_eq!(&old[old.len() - 7..], [13, 3, b'P', b'i', b'p', 0, 0]);
        a.style.companion_colour = 2;
        a.style.companion_wears = 1;
        a.style.companion_bond = 7;
        let bytes = crate::encode(&a).unwrap();
        assert_eq!(&bytes[..old.len()], old);
        assert_eq!(bytes[old.len()..], [2, 1, 7]);
        // Saves from before have no such fields.
        let mut j = serde_json::to_value(&a).unwrap();
        let st = j["style"].as_object_mut().unwrap();
        for k in ["companion_colour", "companion_wears", "companion_bond"] {
            assert!(st.remove(k).is_some());
        }
        let back: Appearance = serde_json::from_value(j).unwrap();
        assert_eq!(back.style.companion_name, "Pip");
        assert_eq!(back.style.companion_colour, 0);
    }

    #[test]
    fn companion_names_are_cleaned_like_player_names() {
        let mut a = Appearance::default();
        a.style.companion_name = "  Sir\nGlimmer of the \u{7}Deep Well ".into();
        a.sanitize();
        assert_eq!(a.style.companion_name, "SirGlimmer of");
        let again = a.clone();
        a.sanitize();
        assert_eq!(a, again);
    }

    #[test]
    fn sanitize_fixes_bad_input() {
        let mut a = Appearance {
            skin: Rgba8::WHITE,
            v: APPEARANCE_FORMAT,
            style: Style::default(),
            parts: vec![
                (Slot::Top, PartRef::new(1, Rgba8::WHITE)),
                (Slot::Cape, PartRef::new(2, Rgba8::WHITE)),
                (Slot::Top, PartRef::new(9, Rgba8::WHITE)),
            ],
        };
        a.sanitize();
        assert_eq!(a.layers().filter(|(s, _)| *s == Slot::Top).count(), 1);
        assert!(a.get(Slot::Body).is_some() && a.get(Slot::Face).is_some());
        assert!(a.get(Slot::Mouth).is_some());
    }
}
