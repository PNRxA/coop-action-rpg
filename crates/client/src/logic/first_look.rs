//! A name and a look for a new character, picked by chance: what the creator opens with, so that
//! whoever only presses on still gets somebody of their own (`nodes/game/creator.rs`). Only pieces
//! and dyes every account has.
//!
//! Clothes stay on "show my gear" and get colours only: a picked cut would hide every coat found
//! later. A hat goes *under* the gear, so the first helmet replaces it.

use coop_protocol::{Appearance, PartRef, Rgba8, Slot};

use super::character::{Character, DyeExt};
use super::cosmetic_catalog::{SourceKind, catalog};
use super::cosmetics::dye;
use super::loot::Rng;
use super::paperdoll::SKIN_TONES;

/// Names are a beginning and an ending (every pair reads as a name; `cargo test first_look`
/// holds that none is one of our townsfolk's).
const STARTS: [&str; 54] = [
    "Bas", "Bel", "Ber", "Cal", "Cas", "Cor", "Dar", "Del", "Dor", "Dun", "Ed", "El", "Em", "Fal",
    "Far", "Fen", "Gar", "Gil", "Hal", "Har", "Hes", "Hob", "Hol", "Jas", "Jor", "Kel", "Ker",
    "Ket", "Lev", "Lin", "Lor", "Lud", "Mar", "Mel", "Nor", "Os", "Per", "Quil", "Ran", "Ren",
    "Ros", "Rud", "Sel", "Tam", "Thel", "Tib", "Tor", "Val", "Van", "Wes", "Wil", "Yar", "Yor",
    "Zel",
];
const ENDS: [&str; 16] = [
    "ada", "bin", "by", "dan", "den", "dra", "eth", "ina", "ita", "la", "low", "na", "or", "ric",
    "wen", "win",
];

/// Main colour, second colour, trousers (dye ids).
const CLOTHES: [[&str; 3]; 14] = [
    ["cornflower", "straw", "loam"],
    ["cornflower", "chalk", "soot"],
    ["brick", "straw", "soot"],
    ["brick", "chalk", "loam"],
    ["fern", "straw", "tanbark"],
    ["fern", "chalk", "loam"],
    ["heather", "pewter", "soot"],
    ["heather", "marigold", "loam"],
    ["marigold", "loam", "cornflower"],
    ["marigold", "chalk", "soot"],
    ["straw", "brick", "tanbark"],
    ["blossom", "chalk", "heather"],
    ["tanbark", "straw", "fern"],
    ["pewter", "cornflower", "soot"],
];
/// Hair as it grows, then as it is dyed.
const HAIR: [&str; 8] = [
    "soot", "loam", "loam", "tanbark", "tanbark", "straw", "marigold", "brick",
];
const HAIR_DYED: [&str; 6] = [
    "chalk",
    "pewter",
    "heather",
    "blossom",
    "cornflower",
    "fern",
];
/// Whether `SKIN_TONES[i]` is a person's (the others are for whoever wants to be something else).
fn human(i: usize) -> bool {
    i < 14 && i != 7
}

/// A seed nobody else has: the system's own randomness (std's hash keys), not only the clock.
pub fn fresh_seed() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.write_u128(t.as_nanos());
    }
    let h = h.finish();
    (h ^ (h >> 32)) as u32
}

fn pick<T: Copy>(rng: &mut Rng, of: &[T]) -> T {
    of[rng.below(of.len() as u32) as usize]
}

/// A name none of `taken` has (whatever its capitals).
pub fn name(rng: &mut Rng, taken: &[String]) -> String {
    let roll = |rng: &mut Rng| format!("{}{}", pick(rng, &STARTS), pick(rng, &ENDS));
    let mut n = roll(rng);
    // (Eight slots against hundreds of names: a few tries are plenty.)
    for _ in 0..50 {
        if !taken.iter().any(|t| t.trim().eq_ignore_ascii_case(&n)) {
            break;
        }
        n = roll(rng);
    }
    n
}

/// Dresses the new character `c` by chance (whatever look it had is gone).
pub fn dress(rng: &mut Rng, c: &mut Character) {
    let rgb = |id: &str| dye(id).map_or(Rgba8::WHITE, |d| d.rgb);
    let free = |slot: Slot| -> Vec<u16> {
        catalog()
            .slot_items(slot)
            .filter(|it| it.source.kind == SourceKind::Free)
            .map(|it| it.variant)
            .collect()
    };
    let part = |rng: &mut Rng, slot: Slot, tint: Rgba8| {
        let v = free(slot);
        (!v.is_empty()).then(|| PartRef::new(pick(rng, &v), tint))
    };
    c.wardrobe.clear();
    c.dyes.clear();
    c.dye_ext.clear();
    let mut a = Appearance::default();
    a.style = c.appearance.style.clone();

    let person = !rng.chance(12);
    let tones: Vec<Rgba8> = (SKIN_TONES.iter().enumerate())
        .filter(|(i, _)| human(*i) == person)
        .map(|(_, t)| *t)
        .collect();
    a.skin = pick(rng, &tones);
    let hair = rgb(if rng.chance(20) {
        pick(rng, &HAIR_DYED)
    } else {
        pick(rng, &HAIR)
    });
    let [main, second, legs] = pick(rng, &CLOTHES).map(rgb);
    for (slot, percent, tint) in [
        (Slot::Hair, 100, hair),
        (Slot::Brows, 100, hair),
        (Slot::Face, 100, Rgba8::WHITE),
        (Slot::Mouth, 100, Rgba8::WHITE),
        (Slot::Body, 35, Rgba8::WHITE),
        (Slot::FaceAcc, 15, second),
        (Slot::Hip, 50, rgb("tanbark")),
        (Slot::Headgear, 25, second),
    ] {
        if rng.chance(percent)
            && let Some(p) = part(rng, slot, tint)
        {
            a.set(slot, Some(p));
        }
    }
    a.sanitize();
    c.appearance = a;
    c.set_tint(Slot::Top, main);
    c.set_dye_ext(
        Slot::Top,
        DyeExt {
            dye2: Some(second),
            ..DyeExt::default()
        },
    );
    c.set_tint(Slot::Bottom, legs);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn names_are_many_and_never_a_townspersons() {
        let npcs: BTreeSet<String> = crate::logic::quests::quests()
            .npcs
            .values()
            .flat_map(|n| n.name.split(' ').map(str::to_lowercase))
            .collect();
        assert!(npcs.contains("wick"));
        let mut all = BTreeSet::new();
        for s in STARTS {
            for e in ENDS {
                let n = format!("{s}{e}");
                assert_eq!(coop_protocol::normalize_player_name(&n), n);
                assert!(n.len() <= 12, "{n}: too long for a nameplate");
                assert!(!npcs.contains(&n.to_lowercase()), "{n} lives in town");
                all.insert(n);
            }
        }
        assert!(all.len() >= 800, "{} names", all.len());
        assert!(!all.contains("Wanderer"));
    }

    #[test]
    fn a_taken_name_is_not_offered() {
        let mut taken: Vec<String> = Vec::new();
        for s in 1..200 {
            let n = name(&mut Rng::new(s), &taken);
            assert!(!taken.iter().any(|t| t.eq_ignore_ascii_case(&n)), "{n}");
            taken.push(n.to_uppercase());
        }
    }

    #[test]
    fn looks_are_free_varied_and_show_the_gear_found_later() {
        let mut seen = BTreeSet::new();
        for s in 1..=2000u32 {
            let mut c = Character::new("X");
            dress(&mut Rng::new(s.wrapping_mul(0x9E37_79B9)), &mut c);
            let look = c.effective_appearance();
            assert_ne!(look, Character::new("X").effective_appearance());
            for slot in Slot::DRAW_ORDER {
                if let Some(p) = c.appearance.get(slot) {
                    assert!(c.owns_look(slot, p.id), "{slot:?} {} is not free", p.id);
                }
            }
            for d in c
                .dyes
                .values()
                .chain(c.dye_ext.values().filter_map(|e| e.dye2.as_ref()))
            {
                let known = super::super::cosmetics::free_dyes().any(|f| f.rgb == *d);
                assert!(known, "{d:?} is not a free dye");
            }
            assert!(c.wardrobe.is_empty(), "a picked cut hides gear");
            // What the look is worn over stays the starting gear.
            assert_eq!(
                look.get(Slot::Top).map(|p| p.id),
                Character::new("X")
                    .effective_appearance()
                    .get(Slot::Top)
                    .map(|p| p.id)
            );
            // It survives a save.
            let back = Character::from_json(&c.to_json()).unwrap();
            assert_eq!(back.effective_appearance(), look);
            seen.insert(crate::logic::outfit::encode(&look));
        }
        assert!(
            seen.len() >= 1995,
            "only {} different looks in 2000",
            seen.len()
        );
    }

    #[test]
    fn two_machines_do_not_share_a_seed() {
        let seeds: BTreeSet<u32> = (0..64).map(|_| fresh_seed()).collect();
        assert!(seeds.len() >= 63);
    }

    /// `cargo test print_first_names -- --ignored --nocapture`: every name, to read through.
    #[test]
    #[ignore]
    fn print_first_names() {
        for s in STARTS {
            println!("{}", ENDS.map(|e| format!("{s}{e}")).join(" "));
        }
    }
}
