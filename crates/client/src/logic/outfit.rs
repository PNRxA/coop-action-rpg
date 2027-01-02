//! Outfit codes: a whole look (every slot, its dyes and pattern, skin, stance, companion, badge,
//! title style) packed into a short text code friends can paste (`LB2-...`), and saved outfit
//! slots.
//!
//! Bit-packed (6-bit variants, 7-bit indices into the dye catalogue, 3-bit patterns), then
//! written in a 64-letter URL-safe alphabet with a checksum, so a typo is caught instead of
//! dressing you in something else. Colours that are not catalogue dyes snap to the nearest dye.
//!
//! A look with a part numbered above 63 is written as `LB3-...` (7-bit variants).
//! Older codes (`LB1-...`: 6-bit dye indices, from when the catalogue had 64 dyes) are still read:
//! they are in saved slots, wishlists, on mannequins and in friends' messages.

use coop_protocol::{Appearance, PartRef, Rgba8, Slot, Style};

use super::cosmetics::DYE_CATALOG;
use super::paperdoll::SKIN_TONES;

/// What new codes start with.
pub const CODE_PREFIX: &str = "LB2-";
/// Bits of a dye index in a new code.
const DYE_BITS: u32 = 7;
/// What a code starts with that shows a part numbered above 63 (the focuses' later looks): its
/// variants have a bit more. Every other look keeps the code it always had.
const WIDE_PREFIX: &str = "LB3-";
const VARIANT_BITS: u32 = 6;
const WIDE_BITS: u32 = 7;
/// Every version that can be read, with the bits of its dye indices and of its variants.
const VERSIONS: [(&str, u32, u32); 3] = [
    (CODE_PREFIX, DYE_BITS, VARIANT_BITS),
    (WIDE_PREFIX, DYE_BITS, WIDE_BITS),
    ("LB1-", 6, VARIANT_BITS),
];
/// Saved outfit slots on the account.
pub const OUTFIT_SLOTS: usize = 10;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct SavedOutfit {
    pub name: String,
    pub code: String,
}

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            acc: 0,
            n: 0,
        }
    }
    fn put(&mut self, v: u32, bits: u32) {
        for i in (0..bits).rev() {
            self.acc = (self.acc << 1) | ((v >> i) & 1);
            self.n += 1;
            if self.n == 6 {
                self.out.push(self.acc as u8);
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc << (6 - self.n)) as u8);
        }
        self.out
    }
}

struct Reader<'a> {
    six: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn get(&mut self, bits: u32) -> Option<u32> {
        let mut v = 0;
        for _ in 0..bits {
            let byte = *self.six.get(self.pos / 6)?;
            let bit = (byte >> (5 - (self.pos % 6))) & 1;
            v = (v << 1) | u32::from(bit);
            self.pos += 1;
        }
        Some(v)
    }
}

fn dist(a: Rgba8, b: Rgba8) -> i32 {
    let d = |x: u8, y: u8| (i32::from(x) - i32::from(y)).pow(2);
    d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)
}

/// Index of the nearest catalogue dye.
pub fn dye_index(c: Rgba8) -> u32 {
    DYE_CATALOG
        .iter()
        .enumerate()
        .min_by_key(|(_, d)| dist(d.rgb, c))
        .map_or(0, |(i, _)| i as u32)
}

fn skin_index(c: Rgba8) -> u32 {
    SKIN_TONES
        .iter()
        .enumerate()
        .min_by_key(|(_, s)| dist(**s, c))
        .map_or(0, |(i, _)| i as u32)
}

fn checksum(six: &[u8]) -> u32 {
    six.iter()
        .enumerate()
        .fold(7u32, |a, (i, b)| (a * 31 + u32::from(*b) + i as u32) % 4096)
}

/// The code for `look` (the parts as shown, not the gear behind them).
pub fn encode(look: &Appearance) -> String {
    let wide = Slot::DRAW_ORDER
        .iter()
        .filter_map(|s| look.get(*s))
        .any(|p| p.id >= 1 << VARIANT_BITS);
    let (prefix, variant_bits) = if wide {
        (WIDE_PREFIX, WIDE_BITS)
    } else {
        (CODE_PREFIX, VARIANT_BITS)
    };
    let mut b = Bits::new();
    b.put(skin_index(look.skin), 5);
    let mut mask = 0u32;
    for (i, s) in Slot::DRAW_ORDER.iter().enumerate() {
        if look.get(*s).is_some() {
            mask |= 1 << i;
        }
    }
    b.put(mask, Slot::DRAW_ORDER.len() as u32);
    for s in Slot::DRAW_ORDER {
        let Some(p) = look.get(s) else { continue };
        b.put(u32::from(p.id.min((1 << variant_bits) - 1)), variant_bits);
        b.put(dye_index(p.tint), DYE_BITS);
        b.put(u32::from(p.pattern.min(7)), 3);
        for d in [p.dye2, p.dye3] {
            match d {
                Some(c) => {
                    b.put(1, 1);
                    b.put(dye_index(c), DYE_BITS);
                }
                None => b.put(0, 1),
            }
        }
    }
    let st = &look.style;
    b.put(u32::from(st.stance.min(7)), 3);
    b.put(u32::from(st.companion.min(31)), 5);
    b.put(u32::from(st.badge.min(31)), 5);
    b.put(u32::from(st.plate.min(15)), 4);
    let six = b.finish();
    let sum = checksum(&six);
    let mut s = String::from(prefix);
    for v in six
        .iter()
        .copied()
        .chain([(sum >> 6) as u8, (sum & 63) as u8])
    {
        s.push(ALPHABET[usize::from(v)] as char);
    }
    s
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CodeError {
    #[error("not an outfit code")]
    Format,
    #[error("the code has a typo")]
    Checksum,
}

/// Decodes a code into a look (parts sanitised; the companion name is not part of a code).
pub fn decode(code: &str) -> Result<Appearance, CodeError> {
    let code = code.trim();
    let (body, dye_bits, variant_bits) = VERSIONS
        .iter()
        .find_map(|(prefix, dye, variant)| Some((code.strip_prefix(prefix)?, *dye, *variant)))
        .ok_or(CodeError::Format)?;
    let six: Vec<u8> = body
        .bytes()
        .map(|c| ALPHABET.iter().position(|a| *a == c).map(|i| i as u8))
        .collect::<Option<_>>()
        .ok_or(CodeError::Format)?;
    if six.len() < 3 {
        return Err(CodeError::Format);
    }
    let (data, sum) = six.split_at(six.len() - 2);
    if (u32::from(sum[0]) << 6 | u32::from(sum[1])) != checksum(data) {
        return Err(CodeError::Checksum);
    }
    let mut r = Reader { six: data, pos: 0 };
    let mut look = Appearance::default();
    let skin = r.get(5).ok_or(CodeError::Format)? as usize;
    look.skin = SKIN_TONES[skin.min(SKIN_TONES.len() - 1)];
    let mask = r
        .get(Slot::DRAW_ORDER.len() as u32)
        .ok_or(CodeError::Format)?;
    let dye = |i: u32| DYE_CATALOG.get(i as usize).map_or(Rgba8::WHITE, |d| d.rgb);
    for (i, s) in Slot::DRAW_ORDER.iter().enumerate() {
        if mask & (1 << i) == 0 {
            look.set(*s, None);
            continue;
        }
        let id = r.get(variant_bits).ok_or(CodeError::Format)? as u16;
        let tint = dye(r.get(dye_bits).ok_or(CodeError::Format)?);
        let pattern = r.get(3).ok_or(CodeError::Format)? as u8;
        let mut p = PartRef::new(id.max(1), tint);
        p.pattern = pattern;
        if r.get(1).ok_or(CodeError::Format)? == 1 {
            p.dye2 = Some(dye(r.get(dye_bits).ok_or(CodeError::Format)?));
        }
        if r.get(1).ok_or(CodeError::Format)? == 1 {
            p.dye3 = Some(dye(r.get(dye_bits).ok_or(CodeError::Format)?));
        }
        look.set(*s, Some(p));
    }
    look.style = Style {
        stance: r.get(3).ok_or(CodeError::Format)? as u8,
        companion: r.get(5).ok_or(CodeError::Format)? as u8,
        badge: r.get(5).ok_or(CodeError::Format)? as u8,
        plate: r.get(4).ok_or(CodeError::Format)? as u8,
        ..Style::default()
    };
    look.sanitize();
    Ok(look)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dressed() -> Appearance {
        let mut a = Appearance::default();
        a.skin = SKIN_TONES[15];
        let d = |i: usize| DYE_CATALOG[i].rgb;
        for (k, s) in Slot::DRAW_ORDER.iter().enumerate() {
            let mut p = PartRef::new(1 + (k as u16 * 3) % 40, d(k * 5 % DYE_CATALOG.len()));
            if k % 2 == 0 {
                p.dye2 = Some(d(k + 1));
            }
            if k % 3 == 0 {
                p.dye3 = Some(d(k + 20));
                p.pattern = (k % 7) as u8;
            }
            a.set(*s, Some(p));
        }
        a.set(Slot::FaceAcc, None);
        a.style = Style {
            stance: 2,
            companion: 5,
            badge: 9,
            plate: 3,
            ..Style::default()
        };
        a
    }

    #[test]
    fn round_trip() {
        let a = dressed();
        let code = encode(&a);
        assert!(code.starts_with(CODE_PREFIX));
        assert!(code.len() < 64, "{} chars: {code}", code.len());
        assert_eq!(decode(&code).unwrap(), a);
        // a default look is very short
        assert!(encode(&Appearance::default()).len() < 40);
        assert_eq!(
            decode(&format!("  {code}\n")).unwrap(),
            a,
            "whitespace is fine"
        );
    }

    /// Every dye survives a code as main, second and trim colour.
    #[test]
    fn every_dye_round_trips() {
        for d in DYE_CATALOG {
            let mut a = Appearance::default();
            let mut p = a.get(Slot::Top).unwrap();
            (p.tint, p.dye2, p.dye3) = (d.rgb, Some(d.rgb), Some(d.rgb));
            a.set(Slot::Top, Some(p));
            let back = decode(&encode(&a)).unwrap().get(Slot::Top).unwrap();
            assert_eq!(
                (back.tint, back.dye2, back.dye3),
                (d.rgb, Some(d.rgb), Some(d.rgb)),
                "{}",
                d.id
            );
        }
    }

    /// A dye the field can't hold would come back as another one: a new code version is due then.
    #[test]
    fn the_dye_catalogue_fits_the_code() {
        assert!(DYE_CATALOG.len() <= 1 << DYE_BITS, "{}", DYE_CATALOG.len());
    }

    /// The longest code there is still fits a mannequin's text on the wire.
    #[test]
    fn the_longest_code_fits_a_mannequin() {
        let mut a = Appearance::default();
        let last = DYE_CATALOG[DYE_CATALOG.len() - 1].rgb;
        for s in Slot::DRAW_ORDER {
            let mut p = PartRef::new(1, last);
            (p.dye2, p.dye3) = (Some(last), Some(last));
            a.set(s, Some(p));
        }
        let code = encode(&a);
        assert_eq!(code.len(), 76);
        assert!(code.len() <= coop_protocol::LODGING_MAX_TEXT);
        assert_eq!(decode(&code).unwrap(), a);
    }

    /// Every weapon look there is survives a code, and only those that need more room change its
    /// kind (the longest of them fits a mannequin too).
    #[test]
    fn looks_above_63_have_a_code_of_their_own() {
        let last = DYE_CATALOG[DYE_CATALOG.len() - 1].rgb;
        for v in [57, 63, 64, 72, 80] {
            let mut a = dressed();
            for s in Slot::DRAW_ORDER {
                let mut p = PartRef::new(if s == Slot::Weapon { v } else { 1 }, last);
                (p.dye2, p.dye3) = (Some(last), Some(last));
                a.set(s, Some(p));
            }
            let code = encode(&a);
            assert_eq!(code.starts_with(WIDE_PREFIX), v > 63, "{v}");
            assert!(code.len() <= coop_protocol::LODGING_MAX_TEXT, "{code}");
            assert_eq!(decode(&code).unwrap(), a, "{v}");
        }
    }

    /// Codes as version 1 wrote them (saved outfits, friends' messages) mean what they meant.
    #[test]
    fn old_codes_still_decode() {
        let old = "LB1-f3-CAINQQUA5Qhij2rmqCKQZAm9o9paMDlqXX8hLRbgRUmx4";
        assert_eq!(decode(old).unwrap(), dressed());
        // (A default look's trousers are no catalogue dye, so it comes back as its code says.)
        let plain = decode("LB1-FTcDAAF8AJAAYAAwABCACWAAAAF0");
        assert_eq!(plain, decode(&encode(&Appearance::default())));
        assert!(plain.is_ok());
        // The body of one version is not read as the other's.
        assert_ne!(decode(&old.replace("LB1-", "LB2-")), decode(old));
    }

    /// A code carries places of the dye list: what 0.5.2 had stays where it was (this list is its own), new ones
    /// go behind it. With the next release its new ones join this list.
    #[test]
    fn every_dye_keeps_its_place() {
        const OF_0_5_2: &str = "chalk soot loam tanbark straw brick marigold fern cornflower heather blossom pewter \
            crimson coral rust apricot buttercup olive lime pine mint teal sky navy indigo lavender \
            plum rose cocoa sand slate charcoal snow ink seafoam peach wine moss glacier magenta \
            ember_red tide_blue verdant dusk_violet amber_glow shell_bone sporebloom deepwater \
            quartzlight slagglow lantern_gold gloam prism rootheart starsteel void inkwash \
            beacon_orange wanderer_teal kiln_glow galeglass sough_breath drowned_light coral_rust \
            first_dusk tallowlight wickblue lampblack_rose cutpurse_gold hare_glass stoat_ember \
            hopper_rose shrimp_brass stray_pewter old_bell cistern_green facet_violet soot_plum \
            pennant_rose salt_crust lilac_slate paprika moonless_blue";
        let was: Vec<_> = OF_0_5_2.split_whitespace().collect();
        let is: Vec<_> = DYE_CATALOG.iter().map(|d| d.id).collect();
        assert_eq!(was.len(), 83);
        assert_eq!(was, is[..was.len()]);
        assert_eq!(is.last(), Some(&crate::logic::haul::DYE));
    }

    #[test]
    fn colours_snap_to_dyes() {
        let mut a = Appearance::default();
        let mut p = a.get(Slot::Top).unwrap();
        p.tint = Rgba8::rgb(61, 109, 171); // one off cornflower
        a.set(Slot::Top, Some(p));
        let b = decode(&encode(&a)).unwrap();
        assert_eq!(b.get(Slot::Top).unwrap().tint, Rgba8::rgb(60, 110, 170));
    }

    #[test]
    fn typos_and_junk_are_rejected() {
        let code = encode(&dressed());
        let mut bad: Vec<char> = code.chars().collect();
        let i = CODE_PREFIX.len() + 3;
        bad[i] = if bad[i] == 'A' { 'B' } else { 'A' };
        let bad: String = bad.into_iter().collect();
        assert_eq!(decode(&bad), Err(CodeError::Checksum));
        assert_eq!(decode("hello"), Err(CodeError::Format));
        assert_eq!(decode("LB1-***"), Err(CodeError::Format));
        assert_eq!(decode("LB1-"), Err(CodeError::Format));
        assert_eq!(decode("LB2-***"), Err(CodeError::Format));
        assert_eq!(decode("LB2-"), Err(CodeError::Format));
        assert_eq!(decode("LB3-***"), Err(CodeError::Format));
        assert_eq!(decode("LB3-"), Err(CodeError::Format));
        assert!(decode("LB3-AAAAAA").is_err());
        assert_eq!(decode("LB4-AAAAAA"), Err(CodeError::Format));
        assert!(decode(&code[..code.len() - 4]).is_err());
    }
}
