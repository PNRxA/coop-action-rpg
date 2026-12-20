//! Layered "paper-doll" character appearance.
//!
//! An [`Appearance`] is a skin tone plus one optional [`PartRef`] per [`Slot`]. Each part is a
//! numeric id into that slot's catalogue (resolved client-side to a sprite layer, or to a
//! placeholder shape when no art exists yet) and a colour tint applied as a modulate.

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
}

impl Slot {
    /// Back-to-front order in which layers are drawn.
    pub const DRAW_ORDER: [Slot; 8] = [
        Slot::Cape,
        Slot::Body,
        Slot::Bottom,
        Slot::Top,
        Slot::Face,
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
        }
    }

    /// Whether the slot may be left empty (e.g. no hat). Body and face are always present.
    pub const fn optional(self) -> bool {
        !matches!(self, Slot::Body | Slot::Face)
    }

    /// Whether the slot's tint follows the skin tone instead of its own colour.
    pub const fn uses_skin_tone(self) -> bool {
        matches!(self, Slot::Body)
    }
}

/// One equipped/cosmetic layer: a catalogue id plus a tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PartRef {
    pub id: u16,
    pub tint: Rgba8,
}

impl PartRef {
    pub const fn new(id: u16, tint: Rgba8) -> Self {
        Self { id, tint }
    }
}

/// Full visual description of a character, as seen by every player.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Appearance {
    pub skin: Rgba8,
    /// Sorted by slot, at most one entry per slot.
    parts: Vec<(Slot, PartRef)>,
}

impl Default for Appearance {
    fn default() -> Self {
        let mut a = Self {
            skin: Rgba8::rgb(224, 172, 130),
            parts: Vec::new(),
        };
        a.set(Slot::Body, Some(PartRef::new(1, Rgba8::WHITE)));
        a.set(Slot::Face, Some(PartRef::new(1, Rgba8::WHITE)));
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
        // `parts` is kept sorted by `Slot`, whose `Ord` follows draw order.
        self.parts.iter().copied()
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
    pub fn sanitize(&mut self) {
        self.parts.sort_by_key(|(s, _)| *s);
        self.parts.dedup_by_key(|(s, _)| *s);
        for slot in [Slot::Body, Slot::Face] {
            if self.get(slot).is_none() {
                self.set(slot, Some(PartRef::new(1, Rgba8::WHITE)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_order_matches_ord() {
        let mut sorted = Slot::DRAW_ORDER;
        sorted.sort();
        assert_eq!(sorted, Slot::DRAW_ORDER);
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
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(order, sorted);
        assert_eq!(order.first(), Some(&Slot::Cape));
    }

    #[test]
    fn sanitize_fixes_bad_input() {
        let mut a = Appearance {
            skin: Rgba8::WHITE,
            parts: vec![
                (Slot::Top, PartRef::new(1, Rgba8::WHITE)),
                (Slot::Cape, PartRef::new(2, Rgba8::WHITE)),
                (Slot::Top, PartRef::new(9, Rgba8::WHITE)),
            ],
        };
        a.sanitize();
        assert_eq!(a.layers().filter(|(s, _)| *s == Slot::Top).count(), 1);
        assert!(a.get(Slot::Body).is_some() && a.get(Slot::Face).is_some());
    }
}
