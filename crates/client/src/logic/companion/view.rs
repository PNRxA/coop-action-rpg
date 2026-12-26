//! What the Companions tab, the compendium and the inspect panel say about a companion.

use super::super::account::Account;
use super::super::cosmetic_catalog::{CosExtra, Extra, catalog};
use super::super::zone::Biome;
use super::bond::{self, Bond, MAX_LEVEL, PERK_LEVEL};
use super::follow::Row;
use coop_protocol::Style;

/// Stands for the name of one not met yet (as everywhere in the compendium).
pub const UNKNOWN: &str = "???";

/// Every companion by the act its home belongs to, catalogue order within.
pub fn by_act() -> Vec<(u8, Vec<&'static CosExtra>)> {
    let mut acts: Vec<u8> = catalog().companions.iter().map(|e| e.act).collect();
    acts.sort_unstable();
    acts.dedup();
    acts.into_iter()
        .map(|a| {
            let of = catalog().companions.iter().filter(|e| e.act == a);
            (a, of.collect())
        })
        .collect()
}

/// An act and the companions whose home it is.
pub type Act = (u8, Vec<&'static CosExtra>);

/// The acts as the tab shows them, one to a row; two after each other with three companions at most
/// share one (there is room for five rows, and for seven companions in each).
pub fn act_rows() -> Vec<Vec<Act>> {
    let mut rows: Vec<Vec<Act>> = Vec::new();
    for act in by_act() {
        match rows.last_mut() {
            Some(r) if r.len() == 1 && r[0].1.len() <= 3 && act.1.len() <= 3 => r.push(act),
            _ => rows.push(vec![act]),
        }
    }
    rows
}

/// The place a companion comes from.
pub fn place(e: &CosExtra) -> &'static str {
    biome_place(e.biome.as_deref().and_then(Biome::parse))
}

/// What a biome is called (none: the hub).
pub fn biome_place(b: Option<Biome>) -> &'static str {
    match b {
        Some(Biome::Ruins) => "Mossy Ruins",
        Some(Biome::Crystal) => "Crystal Caverns",
        Some(Biome::Foundry) => "Cinderworks",
        Some(Biome::Gale) => "Galewell",
        Some(Biome::Tide) => "Slackwater",
        Some(Biome::Dusk) => "Plumbless",
        Some(Biome::Eaves) => "Eaves",
        None => "Lanternrest",
    }
}

/// "Act 1, Mossy Ruins".
pub fn home(act: u8, e: &CosExtra) -> String {
    format!("Act {act}, {}", place(e))
}

/// "Pip the Wickling", or its species if it has no name of its own.
pub fn title(name: &str, species: &str) -> String {
    if name.trim().is_empty() {
        species.to_owned()
    } else {
        format!("{} the {species}", name.trim())
    }
}

/// Another player's companion in one line: "Pip the Wickling (Rosewax, bond 5)".
pub fn card(st: &Style) -> Option<String> {
    let e = catalog()
        .extra(Extra::Companion, st.companion)
        .filter(|e| e.num != 0)?;
    let who = title(&st.companion_name, &e.name);
    let bond = st.companion_bond.clamp(1, MAX_LEVEL);
    // (An unknown colour is drawn as one of its own: `Companion::colour`.)
    let i = usize::from(st.companion_colour) % e.colours.len().max(1);
    Some(match e.colours.get(i) {
        Some(c) => format!("{who} ({}, bond {bond})", c.name),
        None => format!("{who} (bond {bond})"),
    })
}

/// How full the bond bar is, and its numbers.
pub fn progress(b: &Bond) -> (f64, String) {
    match b.progress() {
        Some((have, need)) => (
            f64::from(have) / f64::from(need.max(1)),
            format!("{have}/{need}"),
        ),
        None => (1.0, "full".into()),
    }
}

/// What the next level brings.
pub fn next(e: &CosExtra, level: u8) -> String {
    if level >= MAX_LEVEL {
        return "It knows you as well as anyone can.".into();
    }
    format!(
        "Next, at bond {}:\n{}",
        level + 1,
        bond::level_brings(e, level + 1).join(", ")
    )
}

/// Whether its perk works at `level`, in words.
pub fn perk_state(level: u8) -> (bool, String) {
    if level >= bond::KEEN_LEVEL {
        (true, "works, at its keenest".into())
    } else if level >= PERK_LEVEL {
        (true, "works".into())
    } else {
        (false, format!("not yet: from bond {PERK_LEVEL}"))
    }
}

/// A colour or an accessory on offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Colour index, or accessory number (0 = none).
    pub num: u8,
    pub name: &'static str,
    /// Bond level it still needs (`None`: open).
    pub needs: Option<u8>,
}

pub fn colours(e: &'static CosExtra, level: u8) -> Vec<Choice> {
    (0u8..)
        .zip(&e.colours)
        .map(|(num, c)| {
            let need = bond::colour_level(num);
            Choice {
                num,
                name: &c.name,
                needs: (level < need).then_some(need),
            }
        })
        .collect()
}

pub fn wears(e: &'static CosExtra, level: u8) -> Vec<Choice> {
    let mut v = vec![Choice {
        num: 0,
        name: "none",
        needs: None,
    }];
    v.extend(
        e.wears
            .iter()
            .zip(bond::WEAR_LEVELS)
            .filter_map(|(id, need)| {
                let a = catalog().accessory_by_id(id)?;
                Some(Choice {
                    num: a.num,
                    name: &a.name,
                    needs: (level < need).then_some(need),
                })
            }),
    );
    v
}

/// What the account has found for its companions to wear (docs/MINIBOSSES.md, "Rare foes").
pub fn wears_found(acct: &Account) -> Vec<Choice> {
    bond::wears_found(acct)
        .into_iter()
        .filter_map(|num| {
            Some(Choice {
                num,
                name: &catalog().accessory(num)?.name,
                needs: None,
            })
        })
        .collect()
}

/// [`wears`], and what the account has found besides.
pub fn wears_of(acct: &Account, e: &'static CosExtra, level: u8) -> Vec<Choice> {
    let mut v = wears(e, level);
    v.extend(wears_found(acct));
    v
}

/// Seconds between two happy moments of the portrait, and how long one lasts.
const PORTRAIT_EVERY: f32 = 6.0;
const PORTRAIT_HAPPY: f32 = 1.4;

/// Animation row and frame of a portrait after `t` seconds: idle, happy now and then, and while
/// `happy` (seconds left of it) lasts.
pub fn portrait(t: f32, happy: f32) -> (Row, i32) {
    let joy = happy > 0.0 || t.rem_euclid(PORTRAIT_EVERY) > PORTRAIT_EVERY - PORTRAIT_HAPPY;
    let row = if joy { Row::Happy } else { Row::Idle };
    (row, (t.max(0.0) * row.fps()) as i32 % 4)
}

/// Names to pick from without a keyboard.
pub const NAMES: [&str; 24] = [
    "Pip", "Button", "Wisp", "Crumb", "Tallow", "Nettle", "Bramble", "Soot", "Marzipan", "Thimble",
    "Dusk", "Pebble", "Clover", "Ember", "Biscuit", "Moss", "Tuppence", "Fennel", "Juniper",
    "Smidgen", "Lumen", "Puddle", "Rook", "Sorrel",
];

/// The name after `now` in [`NAMES`] (from `from` on if it is none of them).
pub fn suggest(now: &str, from: usize) -> &'static str {
    let i = NAMES.iter().position(|n| *n == now).map_or(from, |i| i + 1);
    NAMES[i % NAMES.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::normalize_companion_name;

    fn by_id(id: &str) -> &'static CosExtra {
        catalog().companions.iter().find(|e| e.id == id).unwrap()
    }

    #[test]
    fn everyone_is_listed_once_under_their_act() {
        let acts = by_act();
        assert_eq!(
            acts.iter().map(|(a, _)| *a).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5, 6, 7]
        );
        let n: usize = acts.iter().map(|(_, l)| l.len()).sum();
        assert_eq!(n, catalog().companions.len());
        for (act, list) in acts {
            // (The tab has room for seven in a row.)
            assert!((1..=7).contains(&list.len()), "act {act}");
            // One act, one home: the tab's row heading names it.
            assert!(list.iter().all(|e| e.act == act));
            assert!(list.iter().all(|e| place(e) == place(list[0])));
            assert!(list.iter().all(|e| e.biome.is_some()));
        }
    }

    #[test]
    fn the_tab_has_room_for_every_act() {
        let rows = act_rows();
        assert!(rows.len() <= 5, "{} rows", rows.len());
        let flat: Vec<u8> = rows.iter().flatten().map(|(a, _)| *a).collect();
        assert_eq!(flat, by_act().iter().map(|(a, _)| *a).collect::<Vec<_>>());
    }

    #[test]
    fn everyone_can_be_described() {
        for e in &catalog().companions {
            assert!(!e.hint.is_empty() && !e.blurb.is_empty(), "{}", e.id);
            assert!(e.perk.is_some(), "{}", e.id);
            for l in 1..=MAX_LEVEL {
                assert!(!next(e, l).is_empty());
                assert_eq!((colours(e, l).len(), wears(e, l).len()), (4, 4));
            }
        }
    }

    #[test]
    fn names_and_cards() {
        assert_eq!(title("Pip", "Wickling"), "Pip the Wickling");
        assert_eq!(title(" ", "Wickling"), "Wickling");
        let mut st = Style {
            companion: by_id("wickling").num,
            companion_name: "Pip".into(),
            companion_colour: 2,
            companion_bond: 5,
            ..Style::default()
        };
        assert_eq!(card(&st).unwrap(), "Pip the Wickling (Rosewax, bond 5)");
        // Out of range, as an odd client might send it.
        (st.companion_colour, st.companion_bond) = (4, 0);
        assert_eq!(card(&st).unwrap(), "Pip the Wickling (Tallow, bond 1)");
        st.companion = 0;
        assert_eq!(card(&st), None);
        st.companion = 250;
        assert_eq!(card(&st), None);
    }

    #[test]
    fn choices_say_what_they_need() {
        let e = by_id("wickling");
        let needs = |v: Vec<Choice>| v.into_iter().map(|c| c.needs).collect::<Vec<_>>();
        assert_eq!(needs(colours(e, 1)), [None, Some(4), Some(7), Some(10)]);
        assert_eq!(needs(wears(e, 6)), [None, None, None, Some(8)]);
        assert!(needs(colours(e, 10)).iter().all(Option::is_none));
        // The view and the rules agree.
        for l in 1..=MAX_LEVEL {
            for c in colours(e, l) {
                assert_eq!(c.needs.is_none(), bond::colour_open(l, c.num));
            }
            let open: Vec<u8> = bond::wears_open(l, e).collect();
            for c in wears(e, l).into_iter().skip(1) {
                assert_eq!(c.needs.is_none(), open.contains(&c.num));
            }
        }
    }

    #[test]
    fn bond_in_words() {
        let mut b = Bond::default();
        assert_eq!(progress(&b), (0.0, "0/20".into()));
        assert!(!perk_state(b.level()).0);
        assert_eq!(
            next(by_id("wickling"), 1),
            "Next, at bond 2:\nperk: Lamplight"
        );
        b.add(u32::MAX);
        assert_eq!(progress(&b), (1.0, "full".into()));
        assert!(perk_state(b.level()).0);
    }

    #[test]
    fn a_portrait_idles_and_is_happy_now_and_then() {
        assert_eq!(portrait(0.0, 0.0).0, Row::Idle);
        assert_eq!(portrait(0.0, 1.0).0, Row::Happy);
        let (mut idle, mut happy) = (0, 0);
        for i in 0..1200 {
            let (row, col) = portrait(i as f32 / 60.0, 0.0);
            assert!((0..4).contains(&col));
            match row {
                Row::Happy => happy += 1,
                _ => idle += 1,
            }
        }
        assert!(happy > 0 && idle > 2 * happy);
    }

    #[test]
    fn suggested_names_are_valid_and_go_round() {
        for n in NAMES {
            assert_eq!(normalize_companion_name(n), n);
        }
        let mut n = suggest("", 3);
        assert_eq!(n, NAMES[3]);
        for _ in 0..NAMES.len() {
            let m = suggest(n, 3);
            assert_ne!(m, n);
            n = m;
        }
        assert_eq!(n, NAMES[3]);
    }
}
